//! clamoebar: one blob per Claude Code session. They live in the top bar, wobble
//! while they work, bud off small blobs for subagents, and get a green outline
//! when they want you. When a session finishes, its blob pops out for a moment
//! and goes straight back to the bar.
//!
//!   clamoebar                 run the overlay and listen for hook events on 127.0.0.1:7357
//!   clamoebar --demo          same, plus fake sessions acting out every state
//!
//! Environment (the old CRITTERS_ names work too):
//!   CLAMOEBAR_PORT    listening port (default 7357)
//!   CLAMOEBAR_BAR_H   height of your top panel in logical pixels (default 32)
//!   CLAMOEBAR_FREE    where blobs may go along the bar, as from-to pairs: fractions of the
//!                     screen width, or pixels. By default clamoebar asks GNOME where the
//!                     things in its top bar are, or else uses 0.18-0.445,0.555-0.91
//!   CLAMOEBAR_BAR_R   blob radius in the bar (default: 0.28 of the panel height)
//!   CLAMOEBAR_R       blob radius out on the screen (default 26)
//!   CLAMOEBAR_BAR_PIXEL  logical pixels per blob pixel in the bar (default 2)
//!   CLAMOEBAR_PIXEL   logical pixels per blob pixel out on the screen (default 3)
//!   CLAMOEBAR_STAY    1 = same as CLAMOEBAR_SHOWS=0
//!   CLAMOEBAR_BIG     average seconds from the start of one big animation to the next, for
//!                     all the blobs together (default 30; 0 = no limit, so a very busy bar)
//!   CLAMOEBAR_SOCIAL  average seconds between quiet moments together (default 45; 0 = they
//!                     never meet up, not for big things either)
//!   CLAMOEBAR_SHOWS   0 = never leave the bar, not even for a moment on finishing
//!   CLAMOEBAR_FPS     frames a second in the bar, 5 to 60 (default 20). Shows always get
//!                     at least 30. This is most of the CPU use, mainly in the compositor
//!   CLAMOEBAR_SHOW    always this big show: lap, banner, fireworks, knock or confetti
//!   CLAMOEBAR_LONG    seconds of work that earn a big show instead of a quick peek (default 120)
//!   CLAMOEBAR_NAG     seconds a prompt waits before its blob knocks on the screen (default 0: never)
//!   CLAMOEBAR_SLEEP   seconds after finishing before a blob falls asleep (default 180)
//!   CLAMOEBAR_FORGET  seconds asleep before a blob leaves the bar, until its session does
//!                     something again (default 3600; 0 = never)
//!   CLAMOEBAR_LOG     1 = print each hook event received (names and ids, never prompts)
//!   CLAMOEBAR_BACKEND auto (default), wayland (layer-shell) or x11 (GNOME, through Xwayland)
//!   CLAMOEBAR_SCALE   x11 only: device pixels per logical pixel (default 1)
//!   CLAMOEBAR_OPEN    shell snippet run on left click; $1 = project dir, $2 = session id

mod activities;
mod breach;
mod blob;
mod calm;
mod cosmic;
mod font;
mod more;
mod scene;
mod space;
mod state;
mod stories;
mod together;
mod transcript;
mod travel;
mod x11;

use scene::{Config, Pace, Paint, Rect, Scene, FRAME_MS};
use state::World;

use smithay_client_toolkit::{
    activation::{ActivationHandler, ActivationState, RequestData},
    compositor::{CompositorHandler, CompositorState, Region},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{
            self,
            timer::{TimeoutAction, Timer},
            EventLoop, LoopHandle, RegistrationToken,
        },
        calloop_wayland_source::WaylandSource,
        client::{
            globals::{registry_queue_init, GlobalList},
            protocol::{wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
            Connection, EventQueue, QueueHandle,
        },
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
        Capability, SeatHandler, SeatState,
    },
    shell::{
        wlr_layer::{Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface, LayerSurfaceConfigure},
        WaylandSurface,
    },
    shm::{
        slot::{Buffer, SlotPool},
        Shm, ShmHandler,
    },
};
use serde_json::{json, Value};
use std::io::Read;
use std::time::{Duration, Instant};

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const DEFAULT_OPEN: &str = r#"
# From a terminal or the desktop app: never resume the same session a second
# time in VS Code. On COSMIC, cosmic.rs brings up its window instead.
case "$CLAMOEBAR_HOST" in cli|sdk-*|claude-desktop*) exit 0;; esac
if [ "$CLAMOEBAR_RAISED" != 1 ]; then
  [ -n "$1" ] && command -v code >/dev/null && code "$1" >/dev/null 2>&1
fi
sleep 0.4
xdg-open "vscode://anthropic.claude-code/open?session=$2" >/dev/null 2>&1
"#;

/// A setting. This was called critters until 0.2, so CRITTERS_ names still work.
fn setting(name: &str) -> Option<String> {
    setting_from(name, |n| std::env::var(n).ok())
}

fn setting_from(name: &str, get: impl Fn(&str) -> Option<String>) -> Option<String> {
    get(name).or_else(|| get(&name.replacen("CLAMOEBAR_", "CRITTERS_", 1)))
}

fn env_num<T: std::str::FromStr>(name: &str, default: T) -> T {
    setting(name).and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

/// How smooth the bar is. GNOME's share of the work goes with it.
fn fps() -> u32 {
    env_num("CLAMOEBAR_FPS", 20).clamp(5, 60)
}

/// CLAMOEBAR_SHOW=fireworks: any part of a show's name.
fn only_show() -> Option<activities::Show> {
    let want = setting("CLAMOEBAR_SHOW").filter(|w| !w.is_empty())?.to_uppercase();
    activities::BIG_SHOWS.iter().copied().find(|s| s.name().contains(&want))
}

/// Stretches of the bar with nothing in them. The default fits GNOME: between
/// the workspaces and the clock, and between the clock and the system icons.
fn free_stretches() -> Vec<(f32, f32)> {
    let parse = |v: &str| -> Option<Vec<(f32, f32)>> {
        v.split(',')
            .map(|part| {
                let (a, b) = part.split_once('-')?;
                let (a, b): (f32, f32) = (a.trim().parse().ok()?, b.trim().parse().ok()?);
                (a >= 0.0 && b > a).then_some((a, b))
            })
            .collect()
    };
    if let Some(v) = setting("CLAMOEBAR_FREE") {
        match parse(&v) {
            Some(free) => return free,
            None => eprintln!("clamoebar: cannot read CLAMOEBAR_FREE={v}, using the default"),
        }
    }
    vec![(0.18, 0.445), (0.555, 0.91)]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bar_h = env_num("CLAMOEBAR_BAR_H", 32).clamp(8, 200);
    let cfg = Config {
        bar_h,
        cell_bar: env_num("CLAMOEBAR_BAR_PIXEL", 2).clamp(1, 8),
        cell_out: env_num("CLAMOEBAR_PIXEL", 3).clamp(1, 12),
        free: free_stretches(),
        packed: false,
        r_bar: env_num("CLAMOEBAR_BAR_R", bar_h as f32 * 0.28).clamp(3.0, 100.0),
        r_out: env_num("CLAMOEBAR_R", 26.0f32).clamp(6.0, 200.0),
        social: Some(env_num("CLAMOEBAR_SOCIAL", 45.0f32)).filter(|s| *s > 0.0).map_or(scene::NEVER, |s| s.max(5.0)),
        big: env_num("CLAMOEBAR_BIG", 30.0f32).max(0.0),
        shows: env_num("CLAMOEBAR_SHOWS", 1) == 1 && env_num("CLAMOEBAR_STAY", 0) != 1,
    };
    let demo_mode = args.iter().any(|a| a == "--demo");
    let sleep_after = if demo_mode { 25 } else { env_num("CLAMOEBAR_SLEEP", 180u64) };

    // Bind the port first: a second copy should fail loudly, not draw twice.
    let port: u16 = env_num("CLAMOEBAR_PORT", 7357);
    let server = match tiny_http::Server::http(("127.0.0.1", port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("clamoebar: cannot listen on 127.0.0.1:{port}: {e} (already running?)");
            std::process::exit(1);
        }
    };

    let world = World {
        sleep_after: Duration::from_secs(sleep_after),
        leave_after: Some(env_num("CLAMOEBAR_FORGET", 3600u64)).filter(|n| *n > 0).map(Duration::from_secs),
        long: Duration::from_secs(if demo_mode { 8 } else { env_num("CLAMOEBAR_LONG", 120u64) }),
        nag_after: Some(env_num("CLAMOEBAR_NAG", 0u64)).filter(|n| *n > 0).map(Duration::from_secs),
        ..World::default()
    };
    let open_cmd = setting("CLAMOEBAR_OPEN").unwrap_or_else(|| DEFAULT_OPEN.to_string());

    // GNOME has no layer-shell. There the overlay is an X11 window instead.
    let backend = setting("CLAMOEBAR_BACKEND").unwrap_or_default();
    let wayland = if backend == "x11" { None } else { connect_layer_shell() };
    let Some((conn, globals, event_queue)) = wayland else {
        if backend == "wayland" {
            eprintln!("clamoebar: no Wayland compositor with layer-shell here");
            std::process::exit(1);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let hook_tx = tx.clone();
        std::thread::spawn(move || serve(server, move |v| drop(hook_tx.send(x11::Msg::Hook(v)))));
        if demo_mode {
            let demo_tx = tx.clone();
            std::thread::spawn(move || demo(move |v| drop(demo_tx.send(x11::Msg::Hook(v)))));
        }
        eprintln!("clamoebar: X11 overlay, listening on 127.0.0.1:{port}");
        if let Err(e) = x11::run(cfg, world, open_cmd, env_num("CLAMOEBAR_SCALE", 1).clamp(1, 4), setting("CLAMOEBAR_FREE").is_none(), tx, rx) {
            eprintln!("clamoebar: {e}");
            std::process::exit(1);
        }
        return;
    };
    let qh = event_queue.handle();

    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("event loop");
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue).insert(handle.clone()).expect("wayland source");

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor missing");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("this compositor has no layer-shell; clamoebar needs it");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm missing");
    let activation = ActivationState::bind(&globals, &qh).ok();

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("clamoebar"), None);
    layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    layer.set_size(0, 0);
    // -1: cover the whole screen, panel included, so creatures can sit in the bar.
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    // Clicks pass through everywhere until there is a creature to click.
    if let Ok(r) = Region::new(&compositor) {
        layer.wl_surface().set_input_region(Some(r.wl_region()));
    }
    layer.commit();

    // Hook events arrive on a background thread and are handed to the loop.
    let (tx, rx) = calloop::channel::channel::<Value>();
    {
        let tx = tx.clone();
        std::thread::spawn(move || serve(server, move |v| drop(tx.send(v))));
    }
    if demo_mode {
        std::thread::spawn(move || demo(move |v| drop(tx.send(v))));
    }
    handle
        .insert_source(rx, |ev, _, app: &mut App| {
            if let calloop::channel::Event::Msg(v) = ev {
                if app.world.apply(&v, Instant::now()) {
                    app.kick();
                }
            }
        })
        .expect("channel source");

    let timer = handle.insert_source(Timer::immediate(), on_timer).expect("timer");

    let mut app = App {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        shm,
        pool: SlotPool::new(1 << 20, &Shm::bind(&globals, &qh).unwrap()).expect("pool"),
        compositor,
        layer,
        activation,
        seat: None,
        pointer: None,
        handle,
        timer,
        configured: false,
        scale: 1,
        bufs: vec![],
        last_step: Instant::now(),
        world,
        transcripts: Default::default(),
        scene: Scene::new(cfg),
        fps: fps(),
        last_damage: vec![],
        dirty: true,
        full_damage: true,
        exit: false,
        open_cmd,
    };

    app.scene.only_show = only_show();
    eprintln!("clamoebar: layer-shell overlay, listening on 127.0.0.1:{port}");
    while !app.exit {
        event_loop.dispatch(None, &mut app).expect("dispatch");
    }
}

/// Connect to Wayland, if there is a compositor and it has layer-shell.
fn connect_layer_shell() -> Option<(Connection, GlobalList, EventQueue<App>)> {
    let conn = Connection::connect_to_env().ok()?;
    let (globals, queue) = registry_queue_init(&conn).ok()?;
    let found = globals.contents().with_list(|l| l.iter().any(|g| g.interface == "zwlr_layer_shell_v1"));
    found.then_some((conn, globals, queue))
}

fn on_timer(_: Instant, _: &mut (), app: &mut App) -> TimeoutAction {
    let now = Instant::now();
    let dt = now.duration_since(app.last_step).as_secs_f32();
    app.last_step = now;
    let mut changed = app.world.tick(now);
    changed |= app.transcripts.poll(&mut app.world, now);
    let (moved, gone) = app.scene.step(&mut app.world, now, dt);
    for id in gone {
        app.world.remove(&id);
        changed = true;
    }
    if changed || moved {
        app.dirty = true;
    }
    app.draw();
    TimeoutAction::ToDuration(match app.scene.pace(&app.world) {
        Pace::Fast => app.scene.frame(app.fps),
        Pace::Wait(secs) => Duration::from_secs_f32(secs.clamp(FRAME_MS as f32 / 1000.0, 3.0)),
    })
}

/// Tool results can be big, and an event cut short is an event lost.
const MAX_EVENT: u64 = 64 << 20;

/// Read POSTed hook JSON and forward it. Always answers 200 with an empty body,
/// which Claude Code treats as "no opinion": the action proceeds.
fn serve(server: tiny_http::Server, send: impl Fn(Value)) {
    let log = env_num("CLAMOEBAR_LOG", 0) == 1;
    for mut req in server.incoming_requests() {
        // Browsers always say where a POST comes from, and curl never does. So
        // no website can send us made-up events.
        if req.headers().iter().any(|h| h.field.equiv("Origin")) {
            let _ = req.respond(tiny_http::Response::empty(403));
            continue;
        }
        if *req.method() == tiny_http::Method::Post {
            let mut body = String::new();
            let _ = req.as_reader().take(MAX_EVENT).read_to_string(&mut body);
            if let Ok(mut v) = serde_json::from_str::<Value>(&body) {
                // Where the session runs ("cli", "claude-vscode", "claude-desktop"), from the hook's environment.
                // Sessions from before the new name still send the old header.
                let host = req.headers().iter().find(|h| h.field.equiv("X-Clamoebar-Host") || h.field.equiv("X-Critters-Host"));
                if let (Some(h), Some(o)) = (host, v.as_object_mut()) {
                    o.insert("clamoebar_host".into(), json!(h.value.as_str()));
                }
                let term = req.headers().iter().find(|h| h.field.equiv("X-Clamoebar-Term"));
                if let (Some(t), Some(o)) = (term, v.as_object_mut()) {
                    o.insert("clamoebar_term".into(), json!(t.value.as_str()));
                }
                if log {
                    // Never the prompt or tool input, only what drives the state.
                    let f = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("-").to_string();
                    eprintln!(
                        "{} session={:.8} host={} term={} agent={:.8} tool={} type={} source={} cwd={}",
                        f("hook_event_name"), f("session_id"), f("clamoebar_host"), f("clamoebar_term"), f("agent_id"),
                        f("tool_name"), f("notification_type"), f("source"), f("cwd"),
                    );
                }
                send(v);
            }
        }
        let _ = req.respond(tiny_http::Response::empty(200));
    }
}

/// Fake sessions acting out every state, so you can learn the vocabulary.
/// Two of them share a project, to show how siblings differ.
fn demo(tx: impl Fn(Value)) {
    let send = |id: &str, dir: &str, name: &str, extra: Value| {
        let mut v = json!({"session_id": id, "cwd": dir, "hook_event_name": name});
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        tx(v);
    };
    let wait = |s: f32| std::thread::sleep(Duration::from_secs_f32(s));
    let a = ("demo-a", "/demo/website", "make the nav bar sticky");
    let b = ("demo-b", "/demo/parser", "fix the failing parser tests");
    let c = ("demo-c", "/demo/parser", "profile the tokenizer");
    let d = ("demo-d", "/demo/dotfiles", "clean up my zsh config");
    let all = [a, b, c, d];
    loop {
        for (id, dir, _) in all {
            send(id, dir, "SessionStart", json!({"source": "startup"}));
            wait(0.6);
        }
        wait(2.0);
        for (id, dir, prompt) in all {
            send(id, dir, "UserPromptSubmit", json!({"prompt": prompt}));
        }
        for i in 0..12 {
            send(a.0, a.1, "PreToolUse", json!({"tool_name": "Read"}));
            if i % 2 == 0 {
                send(b.0, b.1, "PreToolUse", json!({"tool_name": "Bash"}));
            }
            if i == 3 {
                for k in ["x1", "x2", "x3"] {
                    send(c.0, c.1, "SubagentStart", json!({"agent_id": k}));
                }
            }
            if i == 5 {
                send(a.0, a.1, "PostToolUseFailure", json!({"tool_name": "Bash"}));
            }
            send(c.0, c.1, "PreToolUse", json!({"tool_name": "Grep"}));
            send(d.0, d.1, "PreToolUse", json!({"tool_name": "Edit"}));
            wait(1.0);
        }
        // b is blocked on you: it blinks green, in the bar.
        send(b.0, b.1, "PermissionRequest", json!({"tool_name": "Bash"}));
        wait(6.0);
        // a finishes: it comes out for a moment, then goes back to the bar.
        send(a.0, a.1, "Stop", json!({}));
        for k in ["x1", "x2", "x3"] {
            send(c.0, c.1, "SubagentStop", json!({"agent_id": k}));
        }
        wait(6.0);
        // c dies on an API error.
        send(c.0, c.1, "StopFailure", json!({}));
        wait(8.0);
        // You approve b's command elsewhere: it keeps working.
        send(b.0, b.1, "PostToolUse", json!({}));
        send(d.0, d.1, "Stop", json!({}));
        wait(30.0);
        for (id, dir, _) in all {
            send(id, dir, "SessionEnd", json!({}));
            wait(0.7);
        }
        wait(6.0);
    }
}

struct App {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    compositor: CompositorState,
    layer: LayerSurface,
    activation: Option<ActivationState>,
    seat: Option<wl_seat::WlSeat>,
    pointer: Option<wl_pointer::WlPointer>,
    handle: LoopHandle<'static, App>,
    timer: RegistrationToken,
    configured: bool,
    scale: i32,
    /// Reused shm buffers, each with what was drawn into it last time,
    /// so a frame only clears and redraws where blobs were and are.
    bufs: Vec<(Buffer, Vec<Rect>)>,
    last_step: Instant,
    world: World,
    transcripts: transcript::Watcher,
    scene: Scene,
    fps: u32,
    last_damage: Vec<Rect>,
    dirty: bool,
    full_damage: bool,
    exit: bool,
    open_cmd: String,
}

impl App {
    /// Something happened: tick now instead of waiting out a slow timer.
    fn kick(&mut self) {
        self.handle.remove(self.timer);
        self.timer = self.handle.insert_source(Timer::immediate(), on_timer).expect("timer");
    }

    fn draw(&mut self) {
        if !self.configured || !self.dirty || self.scene.w == 0 {
            return;
        }
        let sc = self.scale;
        let (pw, ph) = (self.scene.w * sc, self.scene.h * sc);
        if self.full_damage {
            // New size or scale: start over with fresh buffers.
            self.bufs.clear();
        }
        let slot = match self.bufs.iter().position(|(b, _)| self.pool.canvas(b).is_some()) {
            Some(i) => i,
            None if self.bufs.len() < 3 => {
                let Ok((buffer, canvas)) = self.pool.create_buffer(pw, ph, pw * 4, wl_shm::Format::Argb8888) else {
                    eprintln!("clamoebar: could not allocate a {pw}x{ph} buffer");
                    return;
                };
                canvas.fill(0);
                self.bufs.push((buffer, vec![]));
                self.bufs.len() - 1
            }
            // The compositor still holds every buffer. Try again next tick.
            None => return,
        };
        self.dirty = false;
        let (buffer, old) = &mut self.bufs[slot];
        let Some(buf) = self.pool.canvas(buffer) else { return };
        let mut canvas = Canvas { buf, w: pw, h: ph, s: sc };
        for r in old.iter() {
            canvas.clear(*r);
        }
        let now_rects = self.scene.draw(&mut canvas);
        *old = now_rects.clone();

        let surface = self.layer.wl_surface();
        if self.full_damage {
            surface.damage_buffer(0, 0, pw, ph);
            self.full_damage = false;
        } else {
            for r in self.last_damage.iter().chain(now_rects.iter()) {
                surface.damage_buffer(r.x * sc, r.y * sc, r.w * sc, r.h * sc);
            }
        }
        self.last_damage = now_rects;

        if let Ok(region) = Region::new(&self.compositor) {
            for r in self.scene.input_rects() {
                region.add(r.x, r.y, r.w, r.h);
            }
            surface.set_input_region(Some(region.wl_region()));
        }
        if buffer.attach_to(surface).is_err() {
            return;
        }
        self.layer.commit();
    }

    fn open(&mut self, id: String, token: Option<String>) {
        let Some(s) = self.world.get(&id) else { return };
        // Your own click command always wins.
        if self.open_cmd == DEFAULT_OPEN && matches!(s.host.as_str(), "cli" | "claude-desktop") {
            let (host, term, cwd, transcript) = (s.host.clone(), s.term.clone(), s.cwd.clone(), s.transcript.clone());
            // Off-thread, as it reads a file and waits for the compositor.
            std::thread::spawn(move || {
                let Some(target) = cosmic::Target::of(&host, &term, &cwd, &transcript) else { return };
                match cosmic::focus(&target) {
                    Ok(true) => {}
                    Ok(false) => eprintln!("clamoebar: not clear which window that session is in"),
                    Err(e) => eprintln!("clamoebar: cannot bring up its window: {e}"),
                }
            });
        } else {
            spawn_open(&self.open_cmd, s, false, token);
        }
    }
}

/// Run the click command for a session. `raised`: its window is already up.
fn spawn_open(open_cmd: &str, s: &state::Session, raised: bool, token: Option<String>) {
    let mut cmd = std::process::Command::new("sh");
    cmd.arg("-c").arg(open_cmd).arg("clamoebar").arg(&s.cwd).arg(&s.id);
    // The old names too, for click commands written for critters.
    for old_or_new in ["CLAMOEBAR", "CRITTERS"] {
        cmd.env(format!("{old_or_new}_HOST"), &s.host).env(format!("{old_or_new}_RAISED"), if raised { "1" } else { "0" });
    }
    if let Some(t) = token {
        cmd.env("XDG_ACTIVATION_TOKEN", &t).env("DESKTOP_STARTUP_ID", &t);
    }
    match cmd.spawn() {
        // Reap it off-thread so it does not linger as a zombie.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("clamoebar: open failed: {e}"),
    }
}

/// Software canvas over the shm buffer: ARGB8888, little-endian, premultiplied.
struct Canvas<'a> {
    buf: &'a mut [u8],
    w: i32,
    h: i32,
    s: i32,
}

impl Canvas<'_> {
    /// Make a logical rectangle fully transparent again.
    fn clear(&mut self, r: Rect) {
        let (x0, y0) = ((r.x * self.s).max(0), (r.y * self.s).max(0));
        let (x1, y1) = (((r.x + r.w) * self.s).min(self.w), ((r.y + r.h) * self.s).min(self.h));
        for py in y0..y1 {
            let row = (py * self.w) as usize * 4;
            if x1 > x0 {
                self.buf[row + x0 as usize * 4..row + x1 as usize * 4].fill(0);
            }
        }
    }
}

impl Paint for Canvas<'_> {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, argb: u32) {
        let (x0, y0) = ((x * self.s).max(0), (y * self.s).max(0));
        let (x1, y1) = (((x + w) * self.s).min(self.w), ((y + h) * self.s).min(self.h));
        let a = (argb >> 24) as f32 / 255.0;
        for py in y0..y1 {
            for px in x0..x1 {
                self.blend_px(px, py, argb, a);
            }
        }
    }

    fn blend_px(&mut self, px: i32, py: i32, rgb: u32, alpha: f32) {
        if px < 0 || py < 0 || px >= self.w || py >= self.h {
            return;
        }
        let i = (py * self.w + px) as usize * 4;
        let a = alpha.clamp(0.0, 1.0);
        let src = [(rgb & 0xFF) as f32 * a, ((rgb >> 8) & 0xFF) as f32 * a, ((rgb >> 16) & 0xFF) as f32 * a, 255.0 * a];
        let px = &mut self.buf[i..i + 4];
        for k in 0..4 {
            px[k] = (src[k] + px[k] as f32 * (1.0 - a)).round().min(255.0) as u8;
        }
    }
}

#[cfg(test)]
fn write_ppm(path: &str, buf: &[u8], w: i32, h: i32) {
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in buf.chunks_exact(4) {
        out.extend_from_slice(&[p[2], p[1], p[0]]);
    }
    std::fs::write(path, out).expect("write image");
}

#[cfg(test)]
fn session_event(id: &str, dir: &str, name: &str, extra: Value) -> Value {
    let mut v = json!({"session_id": id, "cwd": dir, "hook_event_name": name});
    if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    v
}

/// Paint a backdrop: dark panel on top, light desktop below.
#[cfg(test)]
fn backdrop(c: &mut Canvas, w: i32, h: i32, bar_h: i32) {
    c.rect(0, 0, w, h, 0xFFE9ECF1);
    c.rect(0, 0, w, bar_h, 0xFF1B1D22);
}

// ---- Wayland plumbing ----

impl CompositorHandler for App {
    fn scale_factor_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface, factor: i32) {
        if factor != self.scale && factor > 0 {
            self.scale = factor;
            surface.set_buffer_scale(factor);
            self.dirty = true;
            self.full_damage = true;
            self.draw();
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: wl_output::Transform) {}
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: &wl_output::WlOutput) {}
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }
    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface, cfg: LayerSurfaceConfigure, _: u32) {
        let (w, h) = (cfg.new_size.0 as i32, cfg.new_size.1 as i32);
        if w > 0 && h > 0 && (w, h) != (self.scene.w, self.scene.h) {
            self.scene.w = w;
            self.scene.h = h;
            self.full_damage = true;
        }
        self.configured = true;
        self.dirty = true;
        self.draw();
    }
}

impl SeatHandler for App {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
    fn new_capability(&mut self, _: &Connection, qh: &QueueHandle<Self>, seat: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
            self.seat = Some(seat);
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat, cap: Capability) {
        if cap == Capability::Pointer {
            if let Some(p) = self.pointer.take() {
                p.release();
            }
        }
    }
    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl PointerHandler for App {
    fn pointer_frame(&mut self, _: &Connection, qh: &QueueHandle<Self>, _: &wl_pointer::WlPointer, events: &[PointerEvent]) {
        for ev in events {
            if &ev.surface != self.layer.wl_surface() {
                continue;
            }
            let (x, y) = ev.position;
            match ev.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    // Eyes follow the cursor, so any movement is worth a frame.
                    self.scene.pointer = Some((x as f32, y as f32));
                    let hit = self.scene.hit(x, y);
                    if let Some(id) = hit.as_ref().filter(|h| self.scene.hovered.as_ref() != Some(h)) {
                        self.transcripts.name(&mut self.world, id);
                    }
                    self.scene.hovered = hit;
                    self.kick();
                }
                PointerEventKind::Leave { .. } => {
                    self.scene.pointer = None;
                    if self.scene.hovered.take().is_some() {
                        self.kick();
                    }
                }
                PointerEventKind::Press { button, serial, .. } => {
                    let Some(id) = self.scene.hit(x, y) else { continue };
                    // Either click means "seen it": the creature goes home to the bar.
                    if let Some(s) = self.world.sessions.iter_mut().find(|s| s.id == id) {
                        s.acked = true;
                    }
                    // Right-click sends it off the bar until it does something.
                    if button == BTN_RIGHT {
                        self.world.dismiss(&id);
                    }
                    self.kick();
                    if button == BTN_LEFT {
                        match (&self.activation, &self.seat) {
                            (Some(act), Some(seat)) => act.request_token(
                                qh,
                                RequestData {
                                    app_id: Some("clamoebar".into()),
                                    seat_and_serial: Some((seat.clone(), serial)),
                                    surface: Some(self.layer.wl_surface().clone()),
                                    udata: id,
                                },
                            ),
                            _ => self.open(id, None),
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

impl ActivationHandler for App {
    type RequestUdata = String;
    fn new_token(&mut self, token: String, data: &RequestData<String>) {
        self.open(data.udata.clone(), Some(token));
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(App);

#[cfg(test)]
mod tests {
    use super::*;

    /// Both backends erase only the rectangles `draw` reports, so anything
    /// drawn outside them would stay on the screen as a trail.
    fn check_no_trails(sc: &mut Scene, world: &mut World, t0: Instant, secs: f32, what: &str) {
        let (w, h) = (sc.w, sc.h);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        for f in 0..(secs * 15.0) as i32 {
            sc.step(world, t0, 1.0 / 15.0);
            let mut c = Canvas { buf: &mut buf, w, h, s: 1 };
            for r in sc.draw(&mut c) {
                c.clear(r);
            }
            if let Some(i) = buf.iter().position(|b| *b != 0) {
                let px = i as i32 / 4;
                panic!("{what} frame {f}: pixel left at {},{}", px % w, px / w);
            }
        }
    }

    fn trail_scene(n: usize, event: &str) -> (Scene, World, Instant) {
        let cfg = Config { bar_h: 32, cell_bar: 2, cell_out: 3, free: vec![(0.3, 1.0)], packed: true, r_bar: 9.0, r_out: 26.0, social: scene::NEVER, big: 0.0, shows: true };
        let mut sc = Scene::new(cfg);
        (sc.w, sc.h) = (480, 270);
        let mut world = World::default();
        let t0 = Instant::now();
        for id in ["a", "b", "c", "d", "e"].iter().take(n) {
            world.apply(&session_event(id, &format!("/w/{id}"), event, json!({})), t0);
        }
        world.sessions.iter_mut().for_each(|s| s.acked = true);
        sc.step(&mut world, t0, 0.0);
        (sc, world, t0)
    }

    /// Pictures of the ways to get around. CLAMOEBAR_SHEET=DIR cargo test sheet
    #[test]
    fn sheet() {
        let Ok(dir) = std::env::var("CLAMOEBAR_SHEET") else { return };
        let (w, h) = (300, 120);
        let picture = |sc: &Scene, name: String| {
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let mut c = Canvas { buf: &mut buf, w, h, s: 1 };
            backdrop(&mut c, w, h, 32);
            scene::text(&mut c, "NOV 30 4:55 PM", 94, 11, 2, 0xFFE5E7EB);
            sc.draw(&mut c);
            write_ppm(&format!("{dir}/{name}.ppm"), &buf, w, h);
        };
        let setup = |x: f32| {
            let (mut sc, mut world, t0) = trail_scene(1, "UserPromptSubmit");
            (sc.w, sc.h) = (w, h);
            sc.force_trip("a", travel::Trip::Walk, x);
            for _ in 0..200 {
                sc.step(&mut world, t0, 0.1);
                if sc.amoebas[0].id.is_empty() {
                    break;
                }
            }
            (sc, world, t0)
        };
        for (k, &kind) in travel::ACROSS.iter().chain(travel::OVER).chain(&[travel::Trip::Golf, travel::Trip::Skate]).enumerate() {
            let (mut sc, mut world, t0) = setup(60.0);
            sc.place("a", 60.0);
            sc.force_trip("a", kind, 240.0);
            let n = (kind.duration(180.0) * 30.0) as usize;
            for f in 0..n {
                sc.step(&mut world, t0, 1.0 / 30.0);
                for (j, at) in [0.2, 0.4, 0.55, 0.8].iter().enumerate() {
                    if f == (n as f32 * at) as usize {
                        picture(&sc, format!("trip{k:02}_{j}"));
                    }
                }
            }
        }
        let (mut sc, mut world, t0) = setup(60.0);
        sc.place("a", 60.0);
        world.apply(&session_event("a", "/w/a", "PreCompact", json!({"trigger": "manual"})), t0);
        for f in 0..240 {
            sc.step(&mut world, t0, 1.0 / 30.0);
            if [12, 50, 59, 72, 140, 149, 160, 230].contains(&f) {
                picture(&sc, format!("compact_{f:03}"));
            }
        }
        for (k, &act) in activities::ALL.iter().rev().take(11).rev().enumerate() {
            let (mut sc, mut world, t0) = setup(60.0);
            let at = if act.at_item() { 93.0 - breach::WALL * 9.0 } else { 60.0 };
            sc.place("a", at);
            sc.force_act("a", act, 1.0, 0.37);
            let n = (act.duration() * 30.0) as usize;
            for f in 0..n {
                sc.step(&mut world, t0, 1.0 / 30.0);
                for (j, at) in [0.2, 0.4, 0.6, 0.8].iter().enumerate() {
                    if f == (n as f32 * at) as usize {
                        picture(&sc, format!("act{k:02}_{j}"));
                    }
                }
            }
        }
    }

    /// Something they share goes in front of all of them (or behind them all),
    /// whatever order their sessions started in.
    #[test]
    fn shared_things_are_in_front_of_everyone() {
        for ids in [["a", "b", "c"], ["c", "a", "b"], ["c", "b", "a"]] {
            let (mut sc, mut world, t0) = trail_scene(3, "SessionStart");
            for (k, id) in ids.iter().enumerate() {
                sc.place(id, 150.0 + k as f32 * 45.0);
            }
            sc.force_group(activities::Group::Blanket, ids.map(String::from).to_vec());
            for _ in 0..195 {
                sc.step(&mut world, t0, 1.0 / 30.0);
            }
            let (w, h) = (sc.w, sc.h);
            let mut buf = vec![0u8; (w * h * 4) as usize];
            sc.draw(&mut Canvas { buf: &mut buf, w, h, s: 1 });
            let is = |x: i32, y: i32, color: u32| buf[((y * w + x) * 4) as usize..][..4] == color.to_le_bytes();
            // In front of their bodies, a row that is blanket from end to end.
            // Below them, on the ground, nothing would ever cover it.
            let full = (20..28).any(|y| (172..=218).all(|x| is(x, y, activities::BLUE) || is(x, y, activities::VIOLET)));
            assert!(full, "someone is on top of the blanket with {ids:?}");
        }
    }

    /// Eight moments of every activity and group act, on a 40 px bar.
    /// GALLERY=DIR cargo test gallery. With GALLERY_ONLY=TEXT, only the ones
    /// with that in their names.
    #[test]
    fn gallery() {
        let Ok(dir) = std::env::var("GALLERY") else { return };
        let only = std::env::var("GALLERY_ONLY").unwrap_or_default().to_uppercase();
        const FRAMES: usize = 8;
        let film = |name: &str, n: usize, x0: f32, (w, h): (i32, i32), dur: f32, start: &dyn Fn(&mut Scene)| {
            if !name.contains(&only) {
                return;
            }
            let (_, mut world, t0) = trail_scene(n, "SessionStart");
            let cfg = Config { bar_h: 40, cell_bar: 2, cell_out: 3, free: vec![(0.0, 1.0)], packed: true, r_bar: 11.2, r_out: 26.0, social: scene::NEVER, big: 0.0, shows: true };
            let mut sc = Scene::new(cfg);
            (sc.w, sc.h) = (w, h.max(400));
            sc.step(&mut world, t0, 0.0);
            for (k, id) in ["a", "b", "c", "d", "e"].iter().take(n).enumerate() {
                sc.place(id, x0 + k as f32 * 56.0);
            }
            start(&mut sc);
            // Four across, with a gap between them.
            let (gw, gh) = (w + 4, h + 4);
            let (tw, th) = (gw * 4, gh * ((FRAMES as i32 + 3) / 4));
            let mut all = vec![0x60u8; (tw * th * 4) as usize];
            let total = (dur * 60.0) as usize;
            let mut shot = 0;
            for f in 0..total {
                sc.step(&mut world, t0, 1.0 / 60.0);
                if shot < FRAMES && f >= (total as f32 * (shot as f32 + 0.7) / (FRAMES as f32 + 0.4)) as usize {
                    let mut buf = vec![0u8; (w * h * 4) as usize];
                    let mut c = Canvas { buf: &mut buf, w, h, s: 1 };
                    c.rect(0, 0, w, h, 0xFF46536B);
                    c.rect(0, 0, w, 40, 0xFF1B1B1B);
                    sc.draw(&mut c);
                    let (ox, oy) = (shot as i32 % 4 * gw, shot as i32 / 4 * gh);
                    for y in 0..h {
                        let (from, to) = ((y * w * 4) as usize, (((oy + y) * tw + ox) * 4) as usize);
                        all[to..to + (w * 4) as usize].copy_from_slice(&buf[from..from + (w * 4) as usize]);
                    }
                    shot += 1;
                }
            }
            write_ppm(&format!("{dir}/{}.ppm", name.replace(' ', "_").replace('\'', "")), &all, tw, th);
        };
        for &act in activities::ALL {
            let cfg_r = 11.2;
            let c = activities::Ctx { t: 0.0, dur: act.duration(), r: cfg_r, cell: 2.0, home: 0.0, ground: 37.0, bar_h: 40.0, below: 360.0, face: 1.0, seed: 0.37, body: 0 };
            let hangs = (0..60).any(|k| {
                let p = activities::solo(act, &activities::Ctx { t: act.duration() * k as f32 / 60.0, ..c });
                p.center.is_some_and(|at| at.1 > 45.0) || p.props.iter().any(|q| matches!(q, activities::Prop::Line { b, .. } if b.1 > 60.0) || matches!(q, activities::Prop::Disk { y, .. } | activities::Prop::Dot { y, .. } | activities::Prop::Spr { y, .. } if *y > 60.0))
            });
            let size = if hangs { (240, 240) } else { (240, 46) };
            film(act.name(), 1, if hangs { 110.0 } else { 80.0 }, size, act.duration(), &|sc| sc.force_act("a", act, 1.0, 0.37));
        }
        for &g in activities::GROUPS {
            let n = if g.pair() { 2 } else { 4 };
            let (w, x0) = if g.pair() { (240, 92.0) } else { (330, 70.0) };
            let ids: Vec<String> = ["a", "b", "c", "d"].iter().take(n).map(|s| s.to_string()).collect();
            film(g.name(), n, x0, (w, 46), g.duration(), &|sc| sc.force_group(g, ids.clone()));
        }
    }

    /// Working next to done, at real size. WAVE_SHEET=FILE.ppm cargo test wave_sheet
    #[test]
    fn wave_sheet() {
        let Ok(out) = std::env::var("WAVE_SHEET") else { return };
        let (w, h) = (470, 34 * 4);
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let mut c = Canvas { buf: &mut buf, w, h, s: 1 };
        c.rect(0, 0, w, h, 0xFF000000);
        // Four colors; nine moments of working, a gap, then done.
        for (row, (fill, rim, light)) in [(0xFFE6C04A, 0xFF947014, 0xFFFAF2D8), (0xFF5C9CE6, 0xFF1B4E94, 0xFFD8E8FA), (0xFFE65CB4, 0xFF941B68, 0xFFFAD8EE), (0xFFA46CE6, 0xFF5B2594, 0xFFE8D8FA)].iter().enumerate() {
            for k in 0..12 {
                if k == 10 { continue; }
                let done = k == 11;
                let mut b = blob::Ball::round(20.0 + k as f32 * 39.0, row as f32 * 34.0 + 21.0, 9.0);
                b.pulse = (!done).then_some(k as f32 * 0.11 + 0.02);
                match row { 1 => (b.p, b.rot) = (6.0, 0.4), 2 => b.waves = vec![blob::Wave { k: 3, amp: 0.3, phase: 0.0 }], 3 => (b.sx, b.sy) = (1.4, 0.65), _ => {} }
                b.eyes = Some(blob::Eyes { gx: 0.0, gy: 0.0, open: 1.0, wide: false, tiny: false });
                let style = blob::Style { fill: *fill, rim: *rim, light: *light, outline: done.then_some(scene::GREEN), cell: 2, ground: row as f32 * 34.0 + 30.0 };
                blob::draw(&mut c, &[b], &style);
                if !done {
                    let mut kid = blob::Ball::round(38.0 + k as f32 * 39.0, row as f32 * 34.0 + 26.0, 4.3);
                    kid.pulse = Some(k as f32 * 0.11 + 0.4);
                    kid.eyes = Some(blob::Eyes { gx: 0.0, gy: 0.0, open: 1.0, wide: false, tiny: true }).filter(|_| kid.r >= 4.0 && row % 2 == 0);
                    blob::draw(&mut c, &[kid], &style);
                }
            }
        }
        write_ppm(&out, &buf, w, h);
    }

    #[test]
    fn nothing_leaves_a_trail() {
        for &act in activities::ALL {
            let (mut sc, mut world, t0) = trail_scene(1, "UserPromptSubmit");
            sc.force_act("a", act, 1.0, 0.37);
            check_no_trails(&mut sc, &mut world, t0, act.duration(), act.name());
        }
        for &g in activities::GROUPS {
            let n = if g.pair() { 2 } else { 3 };
            let (mut sc, mut world, t0) = trail_scene(n, "UserPromptSubmit");
            sc.force_group(g, ["a", "b", "c"].iter().take(n).map(|s| s.to_string()).collect());
            check_no_trails(&mut sc, &mut world, t0, g.duration(), g.name());
        }
        for &kind in travel::ALONG.iter().chain(travel::ACROSS).chain(travel::OVER) {
            let (mut sc, mut world, t0) = trail_scene(1, "UserPromptSubmit");
            sc.force_trip("a", kind, 360.0);
            check_no_trails(&mut sc, &mut world, t0, kind.duration(200.0) + 1.0, &format!("{kind:?}"));
        }
        for &show in activities::SHOWS {
            let (mut sc, mut world, t0) = trail_scene(1, "Stop");
            sc.force_show("a", show, "DONE: PARSER");
            check_no_trails(&mut sc, &mut world, t0, show.duration() + 1.0, show.name());
        }
        for mode in 0..5 {
            let (mut sc, mut world, t0) = trail_scene(1, "UserPromptSubmit");
            for k in ["k1", "k2", "k3"] {
                world.apply(&session_event("a", "/w/a", "SubagentStart", json!({"agent_id": k})), t0);
            }
            check_no_trails(&mut sc, &mut world, t0, 1.0, "subagents budding");
            sc.force_kid_mode("a", mode);
            check_no_trails(&mut sc, &mut world, t0, 6.0, "subagents");
        }
    }

    #[test]
    fn server_forwards_posted_json() {
        server_forwards("X-Clamoebar-Host: cli");
        // From hooks installed before the new name.
        server_forwards("X-Critters-Host: cli");
    }

    #[test]
    fn old_setting_names_still_work() {
        let get = |env: &[(&str, &str)], name: &str| setting_from(name, |n| env.iter().find(|e| e.0 == n).map(|e| e.1.to_string()));
        let old = ("CRITTERS_BAR_H", "40");
        let new = ("CLAMOEBAR_BAR_H", "48");
        assert_eq!(get(&[old], "CLAMOEBAR_BAR_H").as_deref(), Some("40"));
        assert_eq!(get(&[old, new], "CLAMOEBAR_BAR_H").as_deref(), Some("48"), "the new name wins");
        assert_eq!(get(&[old], "CLAMOEBAR_BAR_R"), None);
    }

    fn server_forwards(header: &str) {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let addr = server.server_addr().to_ip().unwrap();
        let (tx, rx) = super::calloop::channel::channel();
        std::thread::spawn(move || super::serve(server, move |v| drop(tx.send(v))));
        // A web page cannot get anything through.
        let code = std::process::Command::new("curl")
            .args(["-s", "-m", "2", "-o", "/dev/null", "-w", "%{http_code}", "-H", "Origin: https://example.com"])
            .args(["--data-binary", r#"{"session_id":"x","hook_event_name":"SessionEnd"}"#])
            .arg(format!("http://{addr}/hook"))
            .output()
            .unwrap();
        assert_eq!(code.stdout, b"403");
        // A big one gets through whole.
        let big = std::env::temp_dir().join(format!("clamoebar-big-{}.json", std::process::id()));
        std::fs::write(&big, json!({"session_id": "x", "hook_event_name": "Stop", "tool_response": "x".repeat(5 << 20)}).to_string()).unwrap();
        let status = std::process::Command::new("curl")
            .args(["-s", "-m", "5", "-o", "/dev/null", "-H", "Content-Type: application/json", "-H", header, "-H", "X-Clamoebar-Term: vscode"])
            .args(["--data-binary", &format!("@{}", big.display())])
            .arg(format!("http://{addr}/hook"))
            .status()
            .unwrap();
        std::fs::remove_file(&big).unwrap();
        assert!(status.success());
        let mut el: super::EventLoop<Option<serde_json::Value>> = super::EventLoop::try_new().unwrap();
        el.handle()
            .insert_source(rx, |e, _, got| {
                if let super::calloop::channel::Event::Msg(v) = e {
                    *got = Some(v);
                }
            })
            .unwrap();
        let mut got = None;
        el.dispatch(std::time::Duration::from_secs(2), &mut got).unwrap();
        let got = got.unwrap();
        assert_eq!(got["hook_event_name"], "Stop");
        assert_eq!(got["clamoebar_host"], "cli", "from {header}");
        assert_eq!(got["clamoebar_term"], "vscode");
    }
}
