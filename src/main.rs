//! critters: one blob per Claude Code session. They live in the top bar, wobble
//! while they work, bud off small blobs for subagents, and get a green outline
//! when they want you. When a session finishes, its blob pops out for a moment
//! and goes straight back to the bar.
//!
//!   critters                 run the overlay and listen for hook events on 127.0.0.1:7357
//!   critters --demo          same, plus fake sessions acting out every state
//!   critters --mock F        render a fake desktop with blobs to a PPM image and exit
//!   critters --frames DIR    render an animation of one session's life as PPM frames and exit
//!
//! Environment:
//!   CRITTERS_PORT    listening port (default 7357)
//!   CRITTERS_BAR_H   height of your top panel in logical pixels (default 32)
//!   CRITTERS_FREE    where blobs may go along the bar, as from-to pairs: fractions of the
//!                    screen width, or pixels. By default critters asks GNOME where the
//!                    things in its top bar are, or else uses 0.18-0.445,0.555-0.91
//!   CRITTERS_BAR_R   blob radius in the bar (default: 0.28 of the panel height)
//!   CRITTERS_R       blob radius out on the screen (default 26)
//!   CRITTERS_BAR_PIXEL  logical pixels per blob pixel in the bar (default 2)
//!   CRITTERS_PIXEL   logical pixels per blob pixel out on the screen (default 3)
//!   CRITTERS_STAY    1 = same as CRITTERS_SHOWS=0
//!   CRITTERS_SOCIAL  average seconds between group activities (default 45)
//!   CRITTERS_SHOWS   0 = never leave the bar, not even for a moment on finishing
//!   CRITTERS_SHOW    always this big show: lap, banner, fireworks, knock or confetti
//!   CRITTERS_LONG    seconds of work that earn a big show instead of a quick peek (default 120)
//!   CRITTERS_NAG     seconds a prompt waits before its blob knocks on the screen (default 0: never)
//!   CRITTERS_SLEEP   seconds after finishing before a blob falls asleep (default 180)
//!   CRITTERS_LOG     1 = print each hook event received (names and ids, never prompts)
//!   CRITTERS_BACKEND auto (default), wayland (layer-shell) or x11 (GNOME, through Xwayland)
//!   CRITTERS_SCALE   x11 only: device pixels per logical pixel (default 1)
//!   CRITTERS_OPEN    shell snippet run on left click; $1 = project dir, $2 = session id

mod activities;
mod breach;
mod blob;
mod font;
mod more;
mod scene;
mod space;
mod state;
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
const DEFAULT_OPEN: &str = r#"
# From a terminal: never resume the same session a second time in VS Code.
case "$CRITTERS_HOST" in cli|sdk-*) exit 0;; esac
if [ "$CRITTERS_RAISED" != 1 ]; then
  [ -n "$1" ] && command -v code >/dev/null && code "$1" >/dev/null 2>&1
fi
sleep 0.4
xdg-open "vscode://anthropic.claude-code/open?session=$2" >/dev/null 2>&1
"#;

fn env_num<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok()).unwrap_or(default)
}

/// CRITTERS_SHOW=fireworks: any part of a show's name.
fn only_show() -> Option<activities::Show> {
    let want = std::env::var("CRITTERS_SHOW").ok().filter(|w| !w.is_empty())?.to_uppercase();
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
    if let Ok(v) = std::env::var("CRITTERS_FREE") {
        match parse(&v) {
            Some(free) => return free,
            None => eprintln!("critters: cannot read CRITTERS_FREE={v}, using the default"),
        }
    }
    vec![(0.18, 0.445), (0.555, 0.91)]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let bar_h = env_num("CRITTERS_BAR_H", 32).clamp(8, 200);
    let cfg = Config {
        bar_h,
        cell_bar: env_num("CRITTERS_BAR_PIXEL", 2).clamp(1, 8),
        cell_out: env_num("CRITTERS_PIXEL", 3).clamp(1, 12),
        free: free_stretches(),
        packed: false,
        r_bar: env_num("CRITTERS_BAR_R", bar_h as f32 * 0.28).clamp(3.0, 100.0),
        r_out: env_num("CRITTERS_R", 26.0f32).clamp(6.0, 200.0),
        social: env_num("CRITTERS_SOCIAL", 45.0f32).max(5.0),
        shows: env_num("CRITTERS_SHOWS", 1) == 1 && env_num("CRITTERS_STAY", 0) != 1,
    };
    let demo_mode = args.iter().any(|a| a == "--demo");
    let sleep_after = if demo_mode { 25 } else { env_num("CRITTERS_SLEEP", 180u64) };

    if let Some(i) = args.iter().position(|a| a == "--mock") {
        let path = args.get(i + 1).map(String::as_str).unwrap_or("mock.ppm");
        mock(path, cfg);
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--catalog") {
        catalog(args.get(i + 1).map(String::as_str).unwrap_or("catalog"));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--shows") {
        shows(args.get(i + 1).map(String::as_str).unwrap_or("shows"));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--reel") {
        reel(args.get(i + 1).map(String::as_str).unwrap_or("reel"));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--kids") {
        kids(args.get(i + 1).map(String::as_str).unwrap_or("kids"));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--tour") {
        tour(args.get(i + 1).map(String::as_str).unwrap_or("tour"));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--frames") {
        let dir = args.get(i + 1).map(String::as_str).unwrap_or("frames");
        if args.iter().any(|a| a == "--stage") {
            stage(dir);
        } else {
            frames(dir);
        }
        return;
    }

    // Bind the port first: a second copy should fail loudly, not draw twice.
    let port: u16 = env_num("CRITTERS_PORT", 7357);
    let server = match tiny_http::Server::http(("127.0.0.1", port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("critters: cannot listen on 127.0.0.1:{port}: {e} (already running?)");
            std::process::exit(1);
        }
    };

    let world = World {
        sleep_after: Duration::from_secs(sleep_after),
        long: Duration::from_secs(if demo_mode { 8 } else { env_num("CRITTERS_LONG", 120u64) }),
        nag_after: Some(env_num("CRITTERS_NAG", 0u64)).filter(|n| *n > 0).map(Duration::from_secs),
        ..World::default()
    };
    let open_cmd = std::env::var("CRITTERS_OPEN").unwrap_or_else(|_| DEFAULT_OPEN.to_string());

    // GNOME has no layer-shell. There the overlay is an X11 window instead.
    let backend = std::env::var("CRITTERS_BACKEND").unwrap_or_default();
    let wayland = if backend == "x11" { None } else { connect_layer_shell() };
    let Some((conn, globals, event_queue)) = wayland else {
        if backend == "wayland" {
            eprintln!("critters: no Wayland compositor with layer-shell here");
            std::process::exit(1);
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let hook_tx = tx.clone();
        std::thread::spawn(move || serve(server, move |v| drop(hook_tx.send(x11::Msg::Hook(v)))));
        if demo_mode {
            let demo_tx = tx.clone();
            std::thread::spawn(move || demo(move |v| drop(demo_tx.send(x11::Msg::Hook(v)))));
        }
        eprintln!("critters: X11 overlay, listening on 127.0.0.1:{port}");
        if let Err(e) = x11::run(cfg, world, open_cmd, env_num("CRITTERS_SCALE", 1).clamp(1, 4), std::env::var("CRITTERS_FREE").is_err(), tx, rx) {
            eprintln!("critters: {e}");
            std::process::exit(1);
        }
        return;
    };
    let qh = event_queue.handle();

    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("event loop");
    let handle = event_loop.handle();
    WaylandSource::new(conn.clone(), event_queue).insert(handle.clone()).expect("wayland source");

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor missing");
    let layer_shell = LayerShell::bind(&globals, &qh).expect("this compositor has no layer-shell; critters needs it");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm missing");
    let activation = ActivationState::bind(&globals, &qh).ok();

    let surface = compositor.create_surface(&qh);
    let layer = layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("critters"), None);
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
        last_damage: vec![],
        dirty: true,
        full_damage: true,
        exit: false,
        open_cmd,
    };

    app.scene.only_show = only_show();
    eprintln!("critters: layer-shell overlay, listening on 127.0.0.1:{port}");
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
        Pace::Fast => Duration::from_millis(FRAME_MS),
        Pace::Wait(secs) => Duration::from_secs_f32(secs.clamp(FRAME_MS as f32 / 1000.0, 3.0)),
    })
}

/// Tool results can be big, and an event cut short is an event lost.
const MAX_EVENT: u64 = 64 << 20;

/// Read POSTed hook JSON and forward it. Always answers 200 with an empty body,
/// which Claude Code treats as "no opinion": the action proceeds.
fn serve(server: tiny_http::Server, send: impl Fn(Value)) {
    let log = env_num("CRITTERS_LOG", 0) == 1;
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
                // Where the session runs ("cli", "claude-vscode"), from the hook's environment.
                let host = req.headers().iter().find(|h| h.field.equiv("X-Critters-Host"));
                if let (Some(h), Some(o)) = (host, v.as_object_mut()) {
                    o.insert("critters_host".into(), json!(h.value.as_str()));
                }
                if log {
                    // Never the prompt or tool input, only what drives the state.
                    let f = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("-").to_string();
                    eprintln!(
                        "{} session={:.8} host={} agent={:.8} tool={} type={} source={} cwd={}",
                        f("hook_event_name"), f("session_id"), f("critters_host"), f("agent_id"),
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
                    eprintln!("critters: could not allocate a {pw}x{ph} buffer");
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
        if let Some(s) = self.world.get(&id) {
            spawn_open(&self.open_cmd, s, false, token);
        }
    }
}

/// Run the click command for a session. `raised`: its window is already up.
fn spawn_open(open_cmd: &str, s: &state::Session, raised: bool, token: Option<String>) {
    let mut cmd = std::process::Command::new("sh");
    cmd.arg("-c").arg(open_cmd).arg("critters").arg(&s.cwd).arg(&s.id);
    cmd.env("CRITTERS_HOST", &s.host).env("CRITTERS_RAISED", if raised { "1" } else { "0" });
    if let Some(t) = token {
        cmd.env("XDG_ACTIVATION_TOKEN", &t).env("DESKTOP_STARTUP_ID", &t);
    }
    match cmd.spawn() {
        // Reap it off-thread so it does not linger as a zombie.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("critters: open failed: {e}"),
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

fn write_ppm(path: &str, buf: &[u8], w: i32, h: i32) {
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in buf.chunks_exact(4) {
        out.extend_from_slice(&[p[2], p[1], p[0]]);
    }
    std::fs::write(path, out).expect("write image");
}

fn session_event(id: &str, dir: &str, name: &str, extra: Value) -> Value {
    let mut v = json!({"session_id": id, "cwd": dir, "hook_event_name": name});
    if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
        o.extend(e.clone());
    }
    v
}

/// Paint a backdrop: dark panel on top, light desktop below.
fn backdrop(c: &mut Canvas, w: i32, h: i32, bar_h: i32) {
    c.rect(0, 0, w, h, 0xFFE9ECF1);
    c.rect(0, 0, w, bar_h, 0xFF1B1D22);
}

/// Every activity, sampled at a few moments, one PPM per frame:
/// DIR/<index>_<name>_<k>.ppm, plus DIR/names.txt.
fn catalog(dir: &str) {
    use activities::{Mood, ALL, GROUPS};
    std::fs::create_dir_all(dir).expect("catalog dir");
    let (w, h, s, bar_h) = (150, 130, 2, 44);
    let cfg = || Config { bar_h, cell_bar: 2, cell_out: 3, free: vec![(0.22, 1.0)], packed: true, r_bar: 13.0, r_out: 26.0, social: 1.0e9, shows: true };
    let samples = 6;
    let mut names = String::new();
    let mut buf = vec![0u8; (w * s * h * s * 4) as usize];
    let render = |sc: &Scene, path: String, buf: &mut Vec<u8>| {
        let mut c = Canvas { buf, w: w * s, h: h * s, s };
        backdrop(&mut c, w, h, bar_h);
        sc.draw(&mut c);
        write_ppm(&path, buf, w * s, h * s);
    };
    for (i, &act) in ALL.iter().enumerate() {
        // Show each activity in the state it suits best.
        let event = if act.weight(Mood::Working) >= act.weight(Mood::Relaxed).max(act.weight(Mood::Impatient)) {
            "UserPromptSubmit"
        } else if act.weight(Mood::Impatient) > act.weight(Mood::Relaxed) {
            "PermissionRequest"
        } else {
            "Stop"
        };
        let mut sc = Scene::new(cfg());
        sc.w = w;
        sc.h = h;
        let mut world = World::default();
        let t0 = Instant::now();
        world.apply(&session_event("a", "/w/parser", event, json!({})), t0);
        world.sessions[0].acked = true;
        sc.step(&mut world, t0, 0.0);
        sc.force_act("a", act, 1.0, 0.37);
        let dur = act.duration();
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        let mut k = 0;
        while k < samples {
            let at = (k as f32 + 0.5) / samples as f32 * dur;
            while t < at {
                sc.step(&mut world, t0, dt);
                t += dt;
            }
            render(&sc, format!("{dir}/{i:02}_{k}.ppm"), &mut buf);
            k += 1;
        }
        names.push_str(&format!("{i:02} {}\n", act.name()));
    }
    for (j, &g) in GROUPS.iter().enumerate() {
        let i = ALL.len() + j;
        let mut sc = Scene::new(cfg());
        sc.w = w;
        sc.h = h;
        let mut world = World::default();
        let t0 = Instant::now();
        let ids = ["a", "b", "c"];
        let n = if g.pair() { 2 } else { 3 };
        for (k, id) in ids.iter().take(n).enumerate() {
            world.apply(&session_event(id, ["/w/parser", "/w/site", "/w/notes"][k], "UserPromptSubmit", json!({})), t0);
        }
        sc.cfg.free = vec![(if n == 2 { 0.12 } else { 0.0 }, 1.0)];
        sc.cfg.r_bar = 11.0;
        sc.step(&mut world, t0, 0.0);
        sc.force_group(g, ids.iter().take(n).map(|s| s.to_string()).collect());
        let dur = g.duration();
        let dt = 1.0 / 30.0;
        let mut t = 0.0;
        for k in 0..samples {
            let at = (k as f32 + 0.5) / samples as f32 * dur;
            while t < at {
                sc.step(&mut world, t0, dt);
                t += dt;
            }
            render(&sc, format!("{dir}/{i:02}_{k}.ppm"), &mut buf);
        }
        names.push_str(&format!("{i:02} {} (GROUP)\n", g.name()));
    }
    std::fs::write(format!("{dir}/names.txt"), names).expect("names");
    eprintln!("critters: wrote catalog to {dir}");
}

/// Every screen-wide show, one after another, on a small fake desktop.
fn shows(dir: &str) {
    use activities::SHOWS;
    std::fs::create_dir_all(dir).expect("shows dir");
    let (w, h, s, bar_h) = (480, 270, 2, 32);
    let cfg = Config { bar_h, cell_bar: 2, cell_out: 3, free: vec![(0.55, 1.0)], packed: true, r_bar: 9.0, r_out: 22.0, social: 1.0e9, shows: true };
    let mut sc = Scene::new(cfg);
    sc.w = w;
    sc.h = h;
    let mut world = World::default();
    let t0 = Instant::now();
    world.apply(&session_event("a", "/w/parser", "Stop", json!({})), t0);
    world.apply(&session_event("b", "/w/site", "UserPromptSubmit", json!({})), t0);
    world.sessions.iter_mut().for_each(|s| s.acked = true);
    sc.step(&mut world, t0, 0.0);
    let fps = 15.0;
    let mut buf = vec![0u8; (w * s * h * s * 4) as usize];
    let mut f = 0;
    for &kind in SHOWS {
        sc.force_show("a", kind, "DONE: PARSER");
        let frames = ((kind.duration() + 1.2) * fps) as i32;
        for _ in 0..frames {
            for _ in 0..2 {
                sc.step(&mut world, t0, 1.0 / fps / 2.0);
            }
            let mut c = Canvas { buf: &mut buf, w: w * s, h: h * s, s };
            backdrop(&mut c, w, h, bar_h);
            // A window, so it reads as a desktop.
            c.rect(40, 60, 300, 180, 0xFFF7F8FA);
            c.rect(40, 60, 300, 14, 0xFFD8DEE9);
            for k in 0..8 {
                c.rect(54, 86 + k * 18, 120 + (k * 53 % 140), 6, 0xFFD5DAE1);
            }
            sc.draw(&mut c);
            scene::text(&mut c, kind.name(), 8, h - 14, 2, 0xFF5C6370);
            write_ppm(&format!("{dir}/f{f:04}.ppm"), &buf, w * s, h * s);
            f += 1;
        }
    }
    eprintln!("critters: wrote {f} frames to {dir}");
}

/// A stretch of ordinary life in the bar: four blobs in different states,
/// picking their own activities, with group activities switched on often.
fn tour(dir: &str) {
    std::fs::create_dir_all(dir).expect("tour dir");
    let (w, h, s, bar_h) = (340, 150, 2, 40);
    let cfg = Config { bar_h, cell_bar: 2, cell_out: 3, free: vec![(0.12, 1.0)], packed: true, r_bar: 11.0, r_out: 26.0, social: 9.0, shows: true };
    let mut sc = Scene::new(cfg);
    sc.w = w;
    sc.h = h;
    let mut world = World::default();
    let t0 = Instant::now();
    let who = [("a", "/w/parser", "UserPromptSubmit"), ("b", "/w/site", "UserPromptSubmit"), ("c", "/w/notes", "Stop"), ("d", "/w/infra", "UserPromptSubmit"), ("e", "/w/old", "Stop")];
    for (id, d, e) in who {
        world.apply(&session_event(id, d, e, json!({})), t0);
    }
    // One finished long ago and was left alone: it sleeps.
    world.sessions[4].status = state::Status::Asleep;
    for s in world.sessions.iter_mut() {
        s.acked = true;
    }
    let fps = 15.0;
    let n = (48.0 * fps) as i32;
    let mut buf = vec![0u8; (w * s * h * s * 4) as usize];
    for f in 0..n {
        let t = f as f32 / fps;
        let now = t0 + Duration::from_secs_f32(t);
        if f % 20 == 0 {
            world.apply(&session_event("a", "/w/parser", "PreToolUse", json!({})), now);
        }
        if f == (14.0 * fps) as i32 {
            world.apply(&session_event("b", "/w/site", "SubagentStart", json!({"agent_id": "k1"})), now);
            world.apply(&session_event("b", "/w/site", "SubagentStart", json!({"agent_id": "k2"})), now);
        }
        if f == (26.0 * fps) as i32 {
            world.apply(&session_event("b", "/w/site", "SubagentStop", json!({"agent_id": "k1"})), now);
            world.apply(&session_event("b", "/w/site", "SubagentStop", json!({"agent_id": "k2"})), now);
        }
        if f == (30.0 * fps) as i32 {
            world.apply(&session_event("d", "/w/infra", "PermissionRequest", json!({})), now);
            world.sessions.iter_mut().for_each(|s| s.acked = true);
        }
        for _ in 0..2 {
            sc.step(&mut world, now, 1.0 / fps / 2.0);
        }
        let mut c = Canvas { buf: &mut buf, w: w * s, h: h * s, s };
        backdrop(&mut c, w, h, bar_h);
        sc.draw(&mut c);
        write_ppm(&format!("{dir}/f{f:04}.ppm"), &buf, w * s, h * s);
    }
    eprintln!("critters: wrote {n} frames to {dir}");
}

/// Some of the longer activities and group acts back to back, on a small
/// desktop with room under the bar for the ones that go down into the screen.
fn reel(dir: &str) {
    use activities::{Act, Group};
    std::fs::create_dir_all(dir).expect("reel dir");
    let (w, h, s, bar_h) = (400, 225, 2, 32);
    let cfg = Config { bar_h, cell_bar: 2, cell_out: 3, free: vec![(0.3, 1.0)], packed: true, r_bar: 9.0, r_out: 22.0, social: 1.0e9, shows: true };
    let mut sc = Scene::new(cfg);
    sc.w = w;
    sc.h = h;
    let mut world = World::default();
    let t0 = Instant::now();
    let ids = ["a", "b", "c", "d"];
    for (k, id) in ids.iter().enumerate() {
        world.apply(&session_event(id, ["/w/parser", "/w/site", "/w/notes", "/w/infra"][k], "UserPromptSubmit", json!({})), t0);
    }
    for s in world.sessions.iter_mut() {
        s.acked = true;
    }
    for s in world.sessions.iter_mut().skip(1) {
        s.status = state::Status::Asleep;
    }
    enum Item {
        Solo(Act),
        Together(Group),
    }
    let items = [
        Item::Solo(Act::Tree),
        Item::Solo(Act::Treasure),
        Item::Solo(Act::Snowman),
        Item::Solo(Act::Rocket),
        Item::Solo(Act::Mitosis),
        Item::Solo(Act::Kite),
        Item::Together(Group::Campfire),
        Item::Together(Group::Tag),
        Item::Together(Group::Merge),
        Item::Together(Group::Dominoes),
    ];
    let fps = 10.0;
    let mut buf = vec![0u8; (w * s * h * s * 4) as usize];
    let mut f = 0;
    let mut now = t0;
    // Let everyone arrive in the bar and settle first.
    for _ in 0..90 {
        sc.step(&mut world, now, 1.0 / 30.0);
        now += Duration::from_secs_f32(1.0 / 30.0);
    }
    for item in &items {
        let (name, dur) = match item {
            Item::Solo(a) => (a.name(), a.duration()),
            Item::Together(g) => (g.name(), g.duration()),
        };
        match item {
            Item::Solo(a) => sc.force_act("a", *a, 1.0, 0.37),
            Item::Together(g) => {
                for s in world.sessions.iter_mut() {
                    s.status = state::Status::Working;
                }
                let members: Vec<String> = if g.pair() { vec!["a".into(), "b".into()] } else { ids.iter().map(|s| s.to_string()).collect() };
                sc.force_group(*g, members);
            }
        }
        let frames = ((dur + 0.6) * fps) as i32;
        for _ in 0..frames {
            for _ in 0..3 {
                sc.step(&mut world, now, 1.0 / fps / 3.0);
            }
            now += Duration::from_secs_f32(1.0 / fps);
            let mut c = Canvas { buf: &mut buf, w: w * s, h: h * s, s };
            backdrop(&mut c, w, h, bar_h);
            c.rect(150, 70, 230, 140, 0xFFF7F8FA);
            c.rect(150, 70, 230, 12, 0xFFD8DEE9);
            for k in 0..6 {
                c.rect(162, 94 + k * 18, 90 + (k * 53 % 110), 6, 0xFFD5DAE1);
            }
            sc.draw(&mut c);
            scene::text(&mut c, name, 8, h - 14, 2, 0xFF5C6370);
            write_ppm(&format!("{dir}/f{f:04}.ppm"), &buf, w * s, h * s);
            f += 1;
        }
    }
    eprintln!("critters: wrote {f} frames to {dir}");
}

/// One busy blob with four subagents, cycling through what they do together.
fn kids(dir: &str) {
    std::fs::create_dir_all(dir).expect("kids dir");
    let (w, h, s, bar_h) = (300, 70, 3, 44);
    let cfg = Config { bar_h, cell_bar: 2, cell_out: 3, free: vec![(0.5, 1.0)], packed: true, r_bar: 13.0, r_out: 26.0, social: 1.0e9, shows: true };
    let mut sc = Scene::new(cfg);
    sc.w = w;
    sc.h = h;
    let mut world = World::default();
    let t0 = Instant::now();
    world.apply(&session_event("a", "/w/parser", "UserPromptSubmit", json!({})), t0);
    world.sessions[0].acked = true;
    let fps = 15.0;
    let n = (40.0 * fps) as i32;
    let mut buf = vec![0u8; (w * s * h * s * 4) as usize];
    let script = [(3.0, 1u8, "ON A LEASH"), (9.5, 2, "CHOO CHOO"), (17.0, 3, "SCATTER"), (20.5, 4, "PYRAMID"), (29.0, 0, "OFF ON ERRANDS")];
    let mut caption = "";
    for f in 0..n {
        let t = f as f32 / fps;
        let now = t0 + Duration::from_secs_f32(t);
        for (k, id) in ["k1", "k2", "k3", "k4"].iter().enumerate() {
            if f == (0.1 * fps) as i32 + k as i32 * 2 {
                world.apply(&session_event("a", "/w/parser", "SubagentStart", json!({"agent_id": id})), now);
            }
        }
        for &(at, mode, name) in &script {
            if f == (at * fps) as i32 {
                sc.force_kid_mode("a", mode);
                caption = name;
            }
        }
        for _ in 0..2 {
            sc.step(&mut world, now, 1.0 / fps / 2.0);
        }
        let mut c = Canvas { buf: &mut buf, w: w * s, h: h * s, s };
        backdrop(&mut c, w, h, bar_h);
        sc.draw(&mut c);
        scene::text(&mut c, caption, 6, h - 12, 2, 0xFF5C6370);
        write_ppm(&format!("{dir}/f{f:04}.ppm"), &buf, w * s, h * s);
    }
    eprintln!("critters: wrote {n} frames to {dir}");
}

/// One working blob at full size on an empty stage, for judging the moves.
/// The "bar" here is the whole stage, so the blob has room to jump.
fn stage(dir: &str) {
    std::fs::create_dir_all(dir).expect("frames dir");
    let (w, h, s) = (380, 190, 2);
    let cfg = Config { bar_h: h, cell_bar: 3, cell_out: 3, free: vec![(0.5, 1.0)], packed: true, r_bar: 26.0, r_out: 26.0, social: 1.0e9, shows: true };
    let mut sc = Scene::new(cfg);
    sc.w = w;
    sc.h = h;
    let mut world = World::default();
    let t0 = Instant::now();
    let ev = |name: &str, extra: Value| {
        let mut v = json!({"session_id": "a", "cwd": "/w/parser", "hook_event_name": name});
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        v
    };
    world.apply(&ev("UserPromptSubmit", json!({})), t0);
    let fps = 20.0;
    let n = (19.0 * fps) as i32;
    let mut script: Vec<(f32, &str, Value)> = vec![
        (9.0, "SubagentStart", json!({"agent_id": "k1"})),
        (9.6, "SubagentStart", json!({"agent_id": "k2"})),
        (12.5, "SubagentStop", json!({"agent_id": "k2"})),
        (13.6, "SubagentStop", json!({"agent_id": "k1"})),
        (16.0, "Stop", json!({})),
    ];
    for k in 0..12 {
        script.push((0.5 + k as f32 * 1.3, "PreToolUse", json!({"tool_name": "Read"})));
    }
    script.push((6.5, "PostToolUseFailure", json!({})));
    script.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut next = 0;
    let mut buf = vec![0u8; (w * s * h * s * 4) as usize];
    for f in 0..n {
        let t = f as f32 / fps;
        let now = t0 + Duration::from_secs_f32(t);
        while next < script.len() && script[next].0 <= t {
            world.apply(&ev(script[next].1, script[next].2.clone()), now);
            next += 1;
        }
        world.tick(now);
        // The cursor wanders past near the end: eyes follow it.
        sc.pointer = (t > 17.0).then(|| (40.0 + (t - 17.0) * 150.0, 60.0));
        for _ in 0..3 {
            sc.step(&mut world, now, 1.0 / fps / 3.0);
        }
        let mut c = Canvas { buf: &mut buf, w: w * s, h: h * s, s };
        c.rect(0, 0, w, h, 0xFFE9ECF1);
        c.rect(0, h - 3, w, 3, 0xFFB8BEC8);
        if let Some((px, py)) = sc.pointer {
            // A little arrow for the cursor.
            for k in 0..6 {
                c.rect(px as i32, py as i32 + k, k + 1, 1, 0xFF1C1A22);
            }
        }
        sc.draw(&mut c);
        write_ppm(&format!("{dir}/f{f:04}.ppm"), &buf, w * s, h * s);
    }
    eprintln!("critters: wrote {n} frames to {dir}");
}

/// One session's life, close up on the bar: it works, buds three subagents,
/// takes them back one at a time, then finishes. Neighbors show the other states.
fn frames(dir: &str) {
    std::fs::create_dir_all(dir).expect("frames dir");
    let (w, h, s) = (330, 84, 3);
    let cfg = Config { bar_h: 32, cell_bar: 2, cell_out: 3, free: vec![(0.12, 1.0)], packed: true, r_bar: 9.0, r_out: 26.0, social: 1.0e9, shows: true };
    // (bar blobs use the default panel size)
    let mut sc = Scene::new(cfg);
    sc.w = w;
    sc.h = h;
    let mut world = World::default();
    let t0 = Instant::now();
    let ev = |id: &str, dir: &str, name: &str, extra: Value| {
        let mut v = json!({"session_id": id, "cwd": dir, "hook_event_name": name});
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        v
    };
    let a = ("a", "/w/parser");
    world.apply(&ev(a.0, a.1, "UserPromptSubmit", json!({"prompt": "fix the failing parser tests"})), t0);
    world.apply(&ev("b", "/w/website", "PermissionRequest", json!({})), t0);
    world.apply(&ev("c", "/w/thesis", "Stop", json!({})), t0);
    world.apply(&ev("d", "/w/dotfiles", "StopFailure", json!({})), t0);
    world.apply(&ev("e", "/w/notes", "Stop", json!({})), t0);
    for s in world.sessions.iter_mut() {
        // Everyone but the star has been seen already, so they stay home.
        s.acked = s.id != "a";
    }
    let fps = 20.0;
    let n = (13.5 * fps) as i32;
    let mut script: Vec<(f32, &str, Value)> = vec![
        (1.6, "SubagentStart", json!({"agent_id": "k1"})),
        (2.3, "SubagentStart", json!({"agent_id": "k2"})),
        (3.0, "SubagentStart", json!({"agent_id": "k3"})),
        (6.8, "SubagentStop", json!({"agent_id": "k2"})),
        (8.3, "SubagentStop", json!({"agent_id": "k1"})),
        (9.6, "SubagentStop", json!({"agent_id": "k3"})),
        (11.8, "Stop", json!({})),
    ];
    for k in 0..14 {
        script.push((0.4 + k as f32 * 0.8, "PreToolUse", json!({"tool_name": "Read"})));
    }
    script.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut next = 0;
    let mut buf = vec![0u8; (w * s * h * s * 4) as usize];
    for f in 0..n {
        let t = f as f32 / fps;
        let now = t0 + Duration::from_secs_f32(t + 40.0);
        while next < script.len() && script[next].0 <= t {
            world.apply(&ev(a.0, a.1, script[next].1, script[next].2.clone()), now);
            next += 1;
        }
        world.tick(now);
        sc.hovered = Some("a".into());
        // Several small steps per frame, like the live 30 fps loop.
        for _ in 0..3 {
            sc.step(&mut world, now, 1.0 / fps / 3.0);
        }
        let mut c = Canvas { buf: &mut buf, w: w * s, h: h * s, s };
        c.rect(0, 0, w, h, 0xFFE9ECF1);
        c.rect(0, 0, w, 32, 0xFF1B1D22);
        sc.draw(&mut c);
        write_ppm(&format!("{dir}/f{f:04}.ppm"), &buf, w * s, h * s);
    }
    eprintln!("critters: wrote {n} frames to {dir}");
}

/// A fake 1920x1080 desktop mid-demo: what the overlay would show. For checking layout.
fn mock(path: &str, cfg: Config) {
    let (w, h) = (1920, 1080);
    let bar_h = cfg.bar_h;
    let mut sc = Scene::new(cfg);
    sc.w = w;
    sc.h = h;
    let mut world = World::default();
    let t = Instant::now();
    let ev = |id: &str, dir: &str, name: &str, extra: Value| {
        let mut v = json!({"session_id": id, "cwd": dir, "hook_event_name": name});
        if let (Some(o), Some(e)) = (v.as_object_mut(), extra.as_object()) {
            o.extend(e.clone());
        }
        v
    };
    let sessions = [
        ("a", "/w/website", "make the nav bar sticky"),
        ("b", "/w/parser", "fix the failing parser tests"),
        ("c", "/w/parser", "profile the tokenizer"),
        ("d", "/w/dotfiles", "clean up my zsh config"),
        ("e", "/w/thesis", "tighten chapter 3"),
    ];
    for (id, dir, prompt) in sessions {
        world.apply(&ev(id, dir, "UserPromptSubmit", json!({"prompt": prompt})), t);
    }
    for _ in 0..5 {
        sc.step(&mut world, t, 0.033);
    }
    world.apply(&ev("a", "/w/website", "Stop", json!({})), t);
    world.apply(&ev("b", "/w/parser", "PermissionRequest", json!({"tool_name": "Bash"})), t + Duration::from_secs(1));
    world.apply(&ev("e", "/w/thesis", "Stop", json!({})), t);
    world.sessions[4].status = state::Status::Asleep;
    for k in ["k1", "k2", "k3"] {
        world.apply(&ev("c", "/w/parser", "SubagentStart", json!({"agent_id": k})), t);
    }
    world.apply(&ev("d", "/w/dotfiles", "PreToolUse", json!({})), t);
    for k in 0..70 {
        if k % 3 == 0 {
            world.apply(&ev("d", "/w/dotfiles", "PreToolUse", json!({})), t);
        }
        sc.step(&mut world, t + Duration::from_secs(95), 0.05);
    }
    sc.hovered = Some("c".into());
    sc.step(&mut world, t + Duration::from_secs(95), 0.033);

    let mut buf = vec![0u8; (w * h * 4) as usize];
    let mut c = Canvas { buf: &mut buf, w, h, s: 1 };
    // Desktop, a window, and a top panel with a clock and some applets.
    c.rect(0, 0, w, h, 0xFF2E3440);
    c.rect(120, 80, 1300, 860, 0xFFECEFF4);
    c.rect(120, 80, 1300, 34, 0xFFD8DEE9);
    for k in 0..14 {
        c.rect(160, 150 + k * 40, 500 + (k * 137 % 600), 14, 0xFFC4CAD4);
    }
    c.rect(0, 0, w, bar_h, 0xFF1B1D22);
    scene::text(&mut c, "WORKSPACES", 16, 11, 2, 0xFFB0B4BC);
    scene::text(&mut c, "MON 2:20 PM", w / 2 - 44, 11, 2, 0xFFE5E7EB);
    scene::text(&mut c, "WIFI  VOL  BAT 81", w - 150, 11, 2, 0xFFB0B4BC);
    sc.draw(&mut c);
    write_ppm(path, &buf, w, h);
    eprintln!("critters: wrote {path}");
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
                    self.scene.hovered = self.scene.hit(x, y);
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
                    self.kick();
                    if button == BTN_LEFT {
                        match (&self.activation, &self.seat) {
                            (Some(act), Some(seat)) => act.request_token(
                                qh,
                                RequestData {
                                    app_id: Some("critters".into()),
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
        let cfg = Config { bar_h: 32, cell_bar: 2, cell_out: 3, free: vec![(0.3, 1.0)], packed: true, r_bar: 9.0, r_out: 26.0, social: 1.0e9, shows: true };
        let mut sc = Scene::new(cfg);
        (sc.w, sc.h) = (480, 270);
        let mut world = World::default();
        let t0 = Instant::now();
        for id in ["a", "b", "c"].iter().take(n) {
            world.apply(&session_event(id, &format!("/w/{id}"), event, json!({})), t0);
        }
        world.sessions.iter_mut().for_each(|s| s.acked = true);
        sc.step(&mut world, t0, 0.0);
        (sc, world, t0)
    }

    /// Pictures of the ways to get around. CRITTERS_SHEET=DIR cargo test sheet
    #[test]
    fn sheet() {
        let Ok(dir) = std::env::var("CRITTERS_SHEET") else { return };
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
                if sc.critters[0].id.is_empty() {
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
        let big = std::env::temp_dir().join(format!("critters-big-{}.json", std::process::id()));
        std::fs::write(&big, json!({"session_id": "x", "hook_event_name": "Stop", "tool_response": "x".repeat(5 << 20)}).to_string()).unwrap();
        let status = std::process::Command::new("curl")
            .args(["-s", "-m", "5", "-o", "/dev/null", "-H", "Content-Type: application/json"])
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
        assert_eq!(got.unwrap()["hook_event_name"], "Stop");
    }
}
