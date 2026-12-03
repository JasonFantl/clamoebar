//! The overlay for compositors without layer-shell, GNOME above all.
//!
//! GNOME gives Wayland clients no way to sit above the panel, but it stacks
//! X11 override-redirect windows (the kind menus use) above everything. So
//! this is one transparent 32-bit override-redirect window, shown through
//! Xwayland, whose input shape is limited to the blobs.
//!
//! The window is one pixel shorter than the monitor on purpose: Mutter treats
//! an override-redirect window of exactly the monitor's size as a fullscreen
//! app, and hides the panel.

use crate::scene::{Config, Pace, Rect, Scene, FRAME_MS};
use crate::state::World;
use crate::{spawn_open, Canvas};
use serde_json::Value;
use std::error::Error;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use x11rb::connection::{Connection, RequestConnection};
use x11rb::protocol::randr::{self, ConnectionExt as _};
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{self, ConnectionExt as _, *};
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

/// When to map the window a second time. See `wait_for_wm`.
const REMAP: Duration = Duration::from_secs(3);

type Res<T> = Result<T, Box<dyn Error>>;

pub enum Msg {
    Hook(Value),
    X(Event),
    /// Where the things in the top bar are now.
    Items(Vec<(f32, f32)>),
    /// The X connection died.
    Gone(String),
}

struct Overlay {
    conn: Arc<RustConnection>,
    root: Window,
    win: Window,
    gc: Gcontext,
    /// Device pixels per logical pixel.
    scale: i32,
    /// Where the window starts on the desktop, in device pixels.
    left: i32,
    /// Window size in device pixels.
    pw: i32,
    ph: i32,
    buf: Vec<u8>,
    /// What the last frame drew, so the next one can clear it.
    drawn: Vec<Rect>,
    input: Vec<Rect>,
    scene: Scene,
    world: World,
    transcripts: crate::transcript::Watcher,
    open_cmd: String,
}

pub fn run(cfg: Config, world: World, open_cmd: String, scale: i32, find_items: bool, tx: Sender<Msg>, rx: Receiver<Msg>) -> Res<()> {
    let (conn, screen_num) = x11rb::connect(None)?;
    let conn = Arc::new(conn);
    let screen = conn.setup().roots[screen_num].clone();
    let root = screen.root;
    let visual = screen
        .allowed_depths
        .iter()
        .filter(|d| d.depth == 32)
        .flat_map(|d| &d.visuals)
        .find(|v| v.class == VisualClass::TRUE_COLOR && v.red_mask == 0xFF0000)
        .ok_or("the X server has no 32-bit visual, so no transparency")?
        .visual_id;
    conn.extension_information(shape::X11_EXTENSION_NAME)?.ok_or("the X server has no SHAPE extension")?;

    wait_for_wm(&conn, root)?;
    let (x, y, pw, ph) = monitor(&conn, root)?;
    if find_items {
        watch_items(cfg.bar_h, tx.clone());
    }
    let colormap = conn.generate_id()?;
    conn.create_colormap(ColormapAlloc::NONE, colormap, root, visual)?;
    let win = conn.generate_id()?;
    let aux = CreateWindowAux::new()
        .override_redirect(1)
        .background_pixel(0)
        .border_pixel(0)
        .colormap(colormap)
        .event_mask(
            EventMask::EXPOSURE
                | EventMask::POINTER_MOTION
                | EventMask::ENTER_WINDOW
                | EventMask::LEAVE_WINDOW
                | EventMask::BUTTON_PRESS,
        );
    conn.create_window(32, win, root, x, y, pw as u16, ph as u16, 0, WindowClass::INPUT_OUTPUT, visual, &aux)?.check()?;
    conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_CLASS, AtomEnum::STRING, b"clamoebar\0clamoebar\0")?;
    conn.change_property8(PropMode::REPLACE, win, AtomEnum::WM_NAME, AtomEnum::STRING, b"clamoebar")?;
    // Clicks pass through everywhere until there is a blob to click. This has
    // to happen before the window is shown.
    set_input(&conn, win, &[])?;
    let gc = conn.generate_id()?;
    conn.create_gc(gc, win, &CreateGCAux::new().graphics_exposures(0))?;
    conn.map_window(win)?;
    // Hear about resolution and monitor changes.
    conn.change_window_attributes(root, &ChangeWindowAttributesAux::new().event_mask(EventMask::STRUCTURE_NOTIFY))?;
    conn.randr_select_input(root, randr::NotifyMask::SCREEN_CHANGE | randr::NotifyMask::CRTC_CHANGE)?;
    conn.flush()?;

    {
        let conn = conn.clone();
        std::thread::spawn(move || loop {
            match conn.wait_for_event() {
                Ok(ev) => {
                    if tx.send(Msg::X(ev)).is_err() {
                        return;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Msg::Gone(e.to_string()));
                    return;
                }
            }
        });
    }

    let mut scene = Scene::new(cfg);
    scene.only_show = crate::only_show();
    (scene.w, scene.h) = (pw / scale, ph / scale);
    let buf = vec![0; (pw * ph * 4) as usize];
    let mut o = Overlay { conn, root, win, gc, scale, left: x as i32, pw, ph, buf, drawn: vec![], input: vec![], scene, world, transcripts: Default::default(), open_cmd };

    let log = crate::env_num("CLAMOEBAR_LOG", 0) == 1;
    let mut logged = std::collections::HashMap::new();
    let mut logged_group = None;
    let fps = crate::fps();
    let mut last = Instant::now();
    let mut next = last;
    let mut remap = Some(last + REMAP);
    loop {
        if remap.is_some_and(|at| Instant::now() >= at) {
            remap = None;
            // Being exposed again redraws it.
            o.conn.unmap_window(o.win)?;
            o.conn.map_window(o.win)?;
            o.conn.flush()?;
        }
        // Handle everything that has arrived, then draw at most once a frame,
        // however fast the mouse reports.
        match rx.recv_timeout(next.saturating_duration_since(Instant::now())) {
            Ok(msg) => {
                let wake = match msg {
                    Msg::Hook(v) => o.world.apply(&v, Instant::now()),
                    Msg::X(ev) => o.event(ev)?,
                    Msg::Items(items) => {
                        let left = (o.left / o.scale) as f32;
                        o.scene.items = items.iter().map(|i| (i.0 - left, i.1 - left)).filter(|i| i.1 > 0.0 && i.0 < o.scene.w as f32).collect();
                        true
                    }
                    Msg::Gone(e) => return Err(format!("lost the X connection: {e}").into()),
                };
                if wake {
                    next = next.min(last + o.scene.frame(fps));
                }
                if Instant::now() < next {
                    continue;
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        let now = Instant::now();
        let dt = now.duration_since(last).as_secs_f32();
        last = now;
        let mut changed = o.world.tick(now);
        changed |= o.transcripts.poll(&mut o.world, now);
        let (moved, gone) = o.scene.step(&mut o.world, now, dt);
        for id in gone {
            o.world.remove(&id);
            changed = true;
        }
        if log {
            for s in &o.world.sessions {
                let state = (s.status, s.subagent_ids.len(), s.is_compacting());
                if logged.insert(s.id.clone(), state) != Some(state) {
                    let word = if state.2 { "COMPACTING" } else { state.0.word() };
                    eprintln!("STATUS session={:.8} {word} subagents={}", s.id, state.1);
                }
            }
            logged.retain(|id, _| o.world.get(id).is_some());
            let group = o.scene.group_now();
            if group != logged_group {
                match group {
                    Some((name, started)) => eprintln!("GROUP {name} {}", if started { "started" } else { "gathering" }),
                    None => eprintln!("GROUP over"),
                }
                logged_group = group;
            }
        }
        if changed || moved {
            o.draw()?;
        }
        next = now
            + match o.scene.pace(&o.world) {
                Pace::Fast => o.scene.frame(fps),
                Pace::Wait(secs) => Duration::from_secs_f32(secs.clamp(FRAME_MS as f32 / 1000.0, 3.0)),
            };
    }
}

/// Wait until the window manager is managing X11 windows. GNOME starts
/// Xwayland for its first client, which at login can be us. It never shows a
/// window mapped too early, so we would run unseen. It sets this property a
/// little before it is really ready, hence the extra wait. In case that is
/// still too soon, `run` also maps the window again after `REMAP`.
fn wait_for_wm(conn: &RustConnection, root: Window) -> Res<()> {
    let check = conn.intern_atom(false, b"_NET_SUPPORTING_WM_CHECK")?.reply()?.atom;
    for _ in 0..100 {
        let found = conn.get_property(false, root, check, AtomEnum::WINDOW, 0, 1)?.reply()?;
        if found.value_len > 0 {
            std::thread::sleep(Duration::from_millis(500));
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    eprintln!("clamoebar: no window manager after 10 s, going ahead anyway");
    Ok(())
}

/// Keep asking GNOME where the things in its top bar are. They move: the clock
/// gets wider, icons come and go. Needs python3-gobject, which Fedora's GNOME
/// comes with. Without it, or on another desktop, blobs keep to Config::free.
fn watch_items(bar_h: i32, tx: Sender<Msg>) {
    use std::io::BufRead;
    use std::process::{Command, Stdio};
    std::thread::spawn(move || {
        let child = Command::new("python3")
            .args(["-c", include_str!("panel_items.py"), &bar_h.to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else {
            eprintln!("clamoebar: no python3, so not looking for the things in the bar");
            return;
        };
        for line in std::io::BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
            eprintln!("clamoebar: things in the bar: {line}");
            if tx.send(Msg::Items(parse_items(&line))).is_err() {
                break;
            }
        }
        let _ = child.kill();
        let _ = child.wait();
    });
}

/// "16-305,897-1023", skipping anything that makes no sense.
fn parse_items(line: &str) -> Vec<(f32, f32)> {
    let one = |part: &str| {
        let (a, b) = part.split_once('-')?;
        let (a, b): (f32, f32) = (a.parse().ok()?, b.parse().ok()?);
        (b > a).then_some((a, b))
    };
    line.trim().split(',').filter_map(one).collect()
}

/// Where the overlay goes: the primary monitor, minus one row (see the top).
fn monitor(conn: &RustConnection, root: Window) -> Res<(i16, i16, i32, i32)> {
    let mons = conn.randr_get_monitors(root, true)?.reply()?.monitors;
    if let Some(m) = mons.iter().find(|m| m.primary).or(mons.first()) {
        return Ok((m.x, m.y, m.width as i32, m.height as i32 - 1));
    }
    let g = conn.get_geometry(root)?.reply()?;
    Ok((0, 0, g.width as i32, g.height as i32 - 1))
}

fn set_input(conn: &RustConnection, win: Window, rects: &[Rectangle]) -> Res<()> {
    conn.shape_rectangles(shape::SO::SET, shape::SK::INPUT, ClipOrdering::UNSORTED, win, 0, 0, rects)?;
    Ok(())
}

/// Join rectangles that overlap or nearly touch, so a frame is a few uploads
/// and no pixel is sent twice.
fn merge(rects: impl Iterator<Item = Rect>, w: i32, h: i32) -> Vec<Rect> {
    const NEAR: i32 = 8;
    let mut out: Vec<Rect> = vec![];
    for r in rects {
        let (x0, y0) = (r.x.max(0), r.y.max(0));
        let (x1, y1) = ((r.x + r.w).min(w), (r.y + r.h).min(h));
        if x1 <= x0 || y1 <= y0 {
            continue;
        }
        let mut r = Rect { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
        while let Some(i) = out.iter().position(|o| {
            r.x < o.x + o.w + NEAR && o.x < r.x + r.w + NEAR && r.y < o.y + o.h + NEAR && o.y < r.y + r.h + NEAR
        }) {
            let o = out.swap_remove(i);
            let (x, y) = (r.x.min(o.x), r.y.min(o.y));
            r = Rect { x, y, w: (r.x + r.w).max(o.x + o.w) - x, h: (r.y + r.h).max(o.y + o.h) - y };
        }
        out.push(r);
    }
    out
}

impl Overlay {
    fn draw(&mut self) -> Res<()> {
        let mut canvas = Canvas { buf: &mut self.buf, w: self.pw, h: self.ph, s: self.scale };
        for r in &self.drawn {
            canvas.clear(*r);
        }
        let now = self.scene.draw(&mut canvas);
        let dirty = merge(self.drawn.iter().chain(&now).copied(), self.scene.w, self.scene.h);
        self.drawn = now;
        for r in dirty {
            let s = self.scale;
            self.upload(Rect { x: r.x * s, y: r.y * s, w: r.w * s, h: r.h * s })?;
        }
        let input = self.scene.input_rects();
        if input != self.input {
            let s = self.scale;
            let rects: Vec<Rectangle> = input
                .iter()
                .filter(|r| r.w > 0 && r.h > 0)
                .map(|r| Rectangle {
                    x: (r.x * s) as i16,
                    y: (r.y * s) as i16,
                    width: (r.w * s) as u16,
                    height: (r.h * s) as u16,
                })
                .collect();
            set_input(&self.conn, self.win, &rects)?;
            self.input = input;
        }
        self.conn.flush()?;
        Ok(())
    }

    /// Send one rectangle of the buffer, in device pixels. Clearing and
    /// drawing both happened in the buffer, so nothing flickers.
    fn upload(&self, r: Rect) -> Res<()> {
        let row = r.w as usize * 4;
        let rows_max = ((self.conn.maximum_request_bytes() - 64) / row).max(1);
        let mut data = Vec::with_capacity(row * r.h as usize);
        for y in r.y..r.y + r.h {
            let i = (y * self.pw + r.x) as usize * 4;
            data.extend_from_slice(&self.buf[i..i + row]);
        }
        for (k, part) in data.chunks(rows_max * row).enumerate() {
            self.conn.put_image(
                ImageFormat::Z_PIXMAP,
                self.win,
                self.gc,
                r.w as u16,
                (part.len() / row) as u16,
                r.x as i16,
                (r.y as usize + k * rows_max) as i16,
                0,
                32,
                part,
            )?;
        }
        Ok(())
    }

    /// Returns true if it is worth a frame now.
    fn event(&mut self, ev: Event) -> Res<bool> {
        let logical = |x: i16, y: i16| (x as f64 / self.scale as f64, y as f64 / self.scale as f64);
        match ev {
            Event::EnterNotify(e) => Ok(self.point(logical(e.event_x, e.event_y))),
            Event::MotionNotify(e) => Ok(self.point(logical(e.event_x, e.event_y))),
            Event::LeaveNotify(_) => {
                self.scene.pointer = None;
                self.scene.hovered = None;
                Ok(true)
            }
            Event::ButtonPress(e) if e.detail == 1 || e.detail == 3 => {
                let (x, y) = logical(e.event_x, e.event_y);
                let Some(id) = self.scene.hit(x, y) else { return Ok(false) };
                // Either click means "seen it": the blob goes home to the bar.
                if let Some(s) = self.world.sessions.iter_mut().find(|s| s.id == id) {
                    s.acked = true;
                }
                if e.detail == 1 {
                    self.focus(&id, e.time)?;
                } else {
                    // Right-click sends it off the bar until it does something.
                    self.world.dismiss(&id);
                }
                Ok(true)
            }
            Event::Expose(e) if e.count == 0 => {
                self.upload(Rect { x: 0, y: 0, w: self.pw, h: self.ph })?;
                self.conn.flush()?;
                Ok(false)
            }
            Event::ConfigureNotify(e) if e.window == self.root => self.refit(),
            Event::RandrScreenChangeNotify(_) | Event::RandrNotify(_) => self.refit(),
            Event::Error(e) => {
                eprintln!("clamoebar: X error: {e:?}");
                Ok(false)
            }
            _ => Ok(false),
        }
    }

    fn point(&mut self, (x, y): (f64, f64)) -> bool {
        self.scene.pointer = Some((x as f32, y as f32));
        let hit = self.scene.hit(x, y);
        if let Some(id) = hit.as_ref().filter(|h| self.scene.hovered.as_ref() != Some(h)) {
            self.transcripts.name(&mut self.world, id);
        }
        self.scene.hovered = hit;
        true
    }

    /// The monitors changed: cover the primary one again.
    fn refit(&mut self) -> Res<bool> {
        let (x, y, w, h) = monitor(&self.conn, self.root)?;
        self.left = x as i32;
        let aux = ConfigureWindowAux::new()
            .x(x as i32)
            .y(y as i32)
            .width(w as u32)
            .height(h as u32)
            .stack_mode(StackMode::ABOVE);
        self.conn.configure_window(self.win, &aux)?;
        if (w, h) != (self.pw, self.ph) {
            (self.pw, self.ph) = (w, h);
            (self.scene.w, self.scene.h) = (w / self.scale, h / self.scale);
            self.buf = vec![0; (w * h * 4) as usize];
            self.drawn.clear();
            self.conn.clear_area(false, self.win, 0, 0, 0, 0)?;
        }
        self.draw()?;
        Ok(true)
    }

    fn focus(&self, id: &str, time: Timestamp) -> Res<()> {
        let Some(s) = self.world.get(id) else { return Ok(()) };
        // Raise its VS Code window ourselves when it is an X11 window. GNOME
        // honors this because it carries the time of a real click.
        let raised = match self.find_window(&s.cwd)? {
            Some(w) => {
                let active = self.atom("_NET_ACTIVE_WINDOW")?;
                let msg = ClientMessageEvent::new(32, w, active, [2, time, 0, 0, 0]);
                let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
                self.conn.send_event(false, self.root, mask, msg)?;
                self.conn.flush()?;
                true
            }
            None => false,
        };
        spawn_open(&self.open_cmd, s, raised, None);
        Ok(())
    }

    fn atom(&self, name: &str) -> Res<Atom> {
        Ok(self.conn.intern_atom(false, name.as_bytes())?.reply()?.atom)
    }

    /// The VS Code window whose title names this directory, or the nearest
    /// parent of it (a session can run in a subfolder of the workspace).
    fn find_window(&self, cwd: &str) -> Res<Option<Window>> {
        let list = self.atom("_NET_CLIENT_LIST")?;
        let (name, utf8) = (self.atom("_NET_WM_NAME")?, self.atom("UTF8_STRING")?);
        let reply = self.conn.get_property(false, self.root, list, AtomEnum::WINDOW, 0, 4096)?.reply()?;
        let mut windows = vec![];
        for w in reply.value32().into_iter().flatten() {
            // A window can close while we look; skip it then.
            let class = self.conn.get_property(false, w, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)?.reply();
            let title = self.conn.get_property(false, w, name, utf8, 0, 1024)?.reply();
            if let (Ok(class), Ok(title)) = (class, title) {
                // "code" from the rpm, "code_code" from the snap.
                let class = String::from_utf8_lossy(&class.value).to_lowercase();
                if class.split('\0').any(|c| c == "code" || c == "code_code") {
                    windows.push((w, String::from_utf8_lossy(&title.value).into_owned()));
                }
            }
        }
        Ok(match_title(&windows, cwd))
    }
}

/// Which of these VS Code titles name this directory, or else the nearest
/// parent that any of them names. Titles look like "file - folder - Visual
/// Studio Code". Only a whole part counts, and nothing at or above home.
pub fn titles_for(titles: &[&str], cwd: &str) -> Vec<usize> {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::Path::new(cwd)
        .ancestors()
        .take_while(|p| !std::path::Path::new(&home).starts_with(p))
        .filter_map(|p| p.file_name()?.to_str())
        .map(|dir| {
            let named = |t: &str| t.split(" - ").any(|part| part.trim() == dir || part.trim().starts_with(&format!("{dir} (")));
            (0..titles.len()).filter(|i| named(titles[*i])).collect::<Vec<_>>()
        })
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

fn match_title(windows: &[(xproto::Window, String)], cwd: &str) -> Option<xproto::Window> {
    let titles: Vec<&str> = windows.iter().map(|(_, t)| t.as_str()).collect();
    titles_for(&titles, cwd).first().map(|i| windows[*i].0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merged_rects_cover_everything_and_never_overlap() {
        let r = |x, y, w, h| Rect { x, y, w, h };
        let input = [r(-5, -5, 20, 20), r(10, 10, 10, 10), r(500, 10, 5, 5), r(90, 95, 50, 50), r(300, 300, 4, 4)];
        let out = merge(input.iter().copied(), 400, 100);
        assert_eq!(out, vec![r(0, 0, 20, 20), r(90, 95, 50, 5)]);
    }

    #[test]
    fn reads_item_positions() {
        assert_eq!(parse_items("16-305,897-1023\n"), vec![(16.0, 305.0), (897.0, 1023.0)]);
        assert_eq!(parse_items("nonsense,9-3,5-8,-4-2"), vec![(5.0, 8.0)]);
    }

    #[test]
    fn finds_the_right_vscode_window() {
        let w = vec![
            (1, "main.rs - clamoebar - Visual Studio Code".to_string()),
            (2, "clamoebar-old - Visual Studio Code".to_string()),
            (3, "research - Visual Studio Code".to_string()),
        ];
        assert_eq!(match_title(&w, "/p/clamoebar"), Some(1));
        assert_eq!(match_title(&w, "/p/clamoebar-old"), Some(2));
        assert_eq!(match_title(&w, "/p/research/deep/inside"), Some(3));
        assert_eq!(match_title(&w, "/p/other"), None);
        assert_eq!(match_title(&w, ""), None);
    }
}
