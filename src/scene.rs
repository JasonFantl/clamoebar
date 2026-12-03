//! Where each blob is, how it moves, and what it looks like.
//!
//! Logical coordinates, origin at the top-left of the screen. Blobs live in the
//! top bar. The only thing that takes one out of it is a show, which lasts a
//! few seconds and always ends back in the bar. Its place is marked meanwhile.
//!
//! Blobs have no fixed places. `plan` decides what each does next: an activity,
//! a trip somewhere else, or meeting others. Each claims the stretch of bar it
//! needs first (see `space`), and no two claims overlap.
//!
//! Subagents bud off their parent and leap back in to be absorbed, and for
//! those two moments share its metaball field. In between they are on their
//! own: positions, targets and sizes are in screen terms, so nothing the
//! parent does moves them, and they stay in the bar while it puts on a show.

use crate::activities::{self as acts, Act, Ctx, Group, Mood, Pose, Prop, Show, ShowCtx, BIG_SHOWS, GROUPS};
use crate::blob::{self, Ball, Eyes, Style, Wave};
use crate::font;
use crate::space::{self, hull, overlaps, Span};
use crate::travel::{self, Trip};
use crate::state::{short_duration, Fanfare, Session, Status, World};
use std::f32::consts::PI;
use std::time::{Duration, Instant};

pub const FRAME_MS: u64 = 33;
pub const GREEN: u32 = 0xFF3DDC84;
pub const RED: u32 = 0xFFE5484D;
pub const INK: u32 = 0xFF1C1A22;
pub const PAPER: u32 = 0xFFF4F1EA;

/// Gap kept between blobs and the things in the bar: just about touching.
const EDGE: f32 = 1.0;
/// What a blob at rest claims to each side, in bar radii.
const REST: f32 = 2.2;
/// How far apart blobs stand when they do something together.
const TOGETHER: f32 = 5.0;
/// What a blob with subagents claims to each side, if there is room, and the
/// least that leaves enough space for their group acts.
const KID_CLAIM: f32 = 9.0;
const KID_ACTS: f32 = 7.0;
/// Give up on a meeting if not everyone has arrived by now.
const GATHER_S: f32 = 25.0;
/// The same, when they only stroll.
const STROLL_UP_S: f32 = 45.0;

/// Calm between big things, however late the next one is.
const BREATHER_S: f32 = 8.0;
/// Average seconds between slipping past things, for everyone together.
const ROAM_S: f32 = 14.0;

/// How to set off for somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Manner {
    /// Slowly along the bar if the way is clear. If not, some low-key way past
    /// what is there.
    Roam,
    /// Slowly along the bar, or not at all.
    Stroll,
    /// On foot along the bar, or not at all.
    Walk,
    /// On foot if the way is clear. If not, some way past what is there. Only
    /// for getting somewhere it has to be.
    Plain,
    /// Any way that suits. That is a big thing in itself.
    Fancy,
}
const MAX_KIDS: usize = 6;
/// How far subagents roam from where the first one budded, in bar radii.
const KID_RANGE: f32 = 5.5;
const KID_SPEED: f32 = 40.0;
const EMERGE_S: f32 = 1.0;
const LEAP_S: f32 = 0.55;
const FADE_S: f32 = 0.8;
/// Every handoff between two poses is blended over this long.
const BLEND_S: f32 = 0.35;

/// For `Config::social`.
pub const NEVER: f32 = 1.0e9;

pub struct Config {
    /// Height of the top panel, logical pixels.
    pub bar_h: i32,
    /// Logical pixels per blob pixel, in the bar and out on the screen.
    pub cell_bar: i32,
    pub cell_out: i32,
    /// Stretches of the bar blobs may use. Up to 1 is a fraction of the
    /// screen width, more is logical pixels.
    pub free: Vec<(f32, f32)>,
    /// New blobs line up from the left instead of anywhere (for previews).
    pub packed: bool,
    /// Blob radius in the bar and out on the screen, logical pixels.
    pub r_bar: f32,
    pub r_out: f32,
    /// Average seconds between quiet moments together, or `NEVER` for no
    /// meeting up at all.
    pub social: f32,
    /// Average seconds from one big thing to the next, for everyone together,
    /// counted from start to start. With 0 they
    /// do not take turns at all, and the bar is as busy as it can be.
    pub big: f32,
    /// Put on screen-wide shows (a session finished, or a prompt was left waiting).
    pub shows: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x as f64 && py >= self.y as f64 && px < (self.x + self.w) as f64 && py < (self.y + self.h) as f64
    }
    fn from_bounds(b: (f32, f32, f32, f32)) -> Rect {
        let (x0, y0) = (b.0.floor() as i32, b.1.floor() as i32);
        Rect { x: x0, y: y0, w: b.2.ceil() as i32 - x0 + 1, h: b.3.ceil() as i32 - y0 + 1 }
    }
}

/// Anything that can be drawn on, in logical coordinates except `blend_px`.
pub trait Paint {
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, argb: u32);
    /// Blend an opaque color into one physical pixel.
    fn blend_px(&mut self, px: i32, py: i32, rgb: u32, alpha: f32);
}

/// What a parent's subagents get up to together, now and then.
#[derive(Clone, Copy, Debug, PartialEq)]
enum KidMode {
    /// Each off on its own errands.
    Wander,
    /// Out for a walk on leashes, trotting from side to side as a pack.
    Leash,
    /// Nose to tail in a line, snaking back and forth.
    Train,
    /// Bolting off in every direction, then trickling back.
    Scatter,
    /// Climbing on each other into a little pyramid.
    Pyramid,
}

impl KidMode {
    fn length(self) -> f32 {
        match self {
            KidMode::Wander => 9.0,
            KidMode::Leash => 8.0,
            KidMode::Train => 7.0,
            KidMode::Scatter => 2.6,
            KidMode::Pyramid => 7.0,
        }
    }
}

/// Where kid `rank` of `n` stands in a pyramid: column offset and row, in
/// kid widths, bottom row first.
fn pyramid_slot(rank: usize, n: usize) -> (f32, f32) {
    let rows: &[usize] = match n {
        0..=3 => &[2, 1],
        4 => &[3, 1],
        5 => &[3, 2],
        _ => &[3, 2, 1],
    };
    let mut i = rank;
    for (row, &w) in rows.iter().enumerate() {
        if i < w {
            return (i as f32 - (w as f32 - 1.0) / 2.0, row as f32);
        }
        i -= w;
    }
    (0.0, 0.0)
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum KidPhase {
    Emerge,
    Wander,
    Return,
    Leap { from_x: f32, from_lift: f32 },
    Gone,
}

struct Kid {
    id: String,
    /// Where it is on the screen. Its own, not relative to the parent.
    x: f32,
    /// Height of the kid above the ground.
    lift: f32,
    r: f32,
    phase: KidPhase,
    t: f32,
    /// Screen x it is headed for.
    target: f32,
    errands: u32,
    hop: f32,
    seed: f32,
}

/// Eye behavior: blinks on a schedule, darts between glances, and overrides
/// for whatever is going on (a bud, a cursor, a fall).
struct EyeCtl {
    gx: f32,
    gy: f32,
    tx: f32,
    ty: f32,
    dart_in: f32,
    /// Seconds into the current blink, or negative when not blinking.
    blink_t: f32,
    blink_in: f32,
    slow: bool,
    /// Seconds left squeezed shut (a splat, a failed tool call).
    squeeze: f32,
    /// Seconds left startled.
    startle: f32,
    n: u32,
}

impl EyeCtl {
    fn new(seed: f32) -> EyeCtl {
        EyeCtl { gx: 0.0, gy: 0.0, tx: 0.0, ty: 0.0, dart_in: 0.4, blink_t: -1.0, blink_in: 1.0 + seed % 2.0, slow: false, squeeze: 0.0, startle: 0.0, n: 0 }
    }

    /// Openness through a blink: close in two frames, hold, open in three.
    fn openness(&self) -> f32 {
        let t = self.blink_t / if self.slow { 2.2 } else { 1.0 };
        match t {
            t if t < 0.0 => 1.0,
            t if t < 0.035 => 0.5,
            t if t < 0.10 => 0.0,
            t if t < 0.17 => 0.5,
            _ => 1.0,
        }
    }

    fn blink_len(&self) -> f32 {
        0.2 * if self.slow { 2.2 } else { 1.0 }
    }
}

/// What a blob looks like this frame, ready to draw.
struct Render {
    balls: Vec<Ball>,
    /// Subagents out on their own: each its own little field, so two that
    /// bump into each other stay two (and can stand on each other).
    loose: Vec<Ball>,
    style: Style,
    kid_style: Style,
    body: Rect,
    label: Option<(Vec<String>, Rect)>,
    empty_slot: Option<i32>,
    fill: u32,
    light: u32,
    props: Vec<Prop>,
    cell: i32,
}

/// Enough to tell whether a blob at rest needs redrawing.
#[derive(Clone, PartialEq)]
struct Sig {
    status: Status,
    eyes: (i8, i8, i8, bool),
    x: i32,
    feet: i32,
    r: i32,
    label: Option<Vec<String>>,
    empty_slot: Option<i32>,
}

pub struct Amoeba {
    pub id: String,
    /// Where it stands. Activities and trips move it relative to this.
    x: f32,
    /// The stretch of bar it is using, and where it will land if it is on its
    /// way over or under others.
    claim: Span,
    landing: Option<Span>,
    trip: Option<TripRun>,
    /// The last few ways it got around, so it picks another.
    last_trips: Vec<Trip>,
    /// On its way to the edge of something to cross it: 1 right, -1 left.
    crossing: Option<(f32, Manner)>,
    /// Just crossed: get away from the edge, so others can use it.
    move_along: bool,
    /// What to do on arriving.
    then: Option<ActRun>,
    /// Screen y of the ground under the blob.
    feet: f32,
    r: f32,
    /// Animation clock. Runs fast while working, stops when at rest.
    clock: f32,
    /// Squash spring: positive is squished into the ground.
    sq: f32,
    sqv: f32,
    kids: Vec<Kid>,
    kid_count: u32,
    kid_mode: KidMode,
    kid_mode_t: f32,
    kid_mode_n: u32,
    /// Where the first subagent budded: they all stay around here. None
    /// without subagents.
    den: Option<f32>,
    /// Under the pointer last frame: a new hover is a poke.
    was_hovered: bool,
    /// 1 normally; shrinks to 0 as a finished session evaporates.
    fade: f32,
    seed: f32,
    sig: Option<Sig>,
    render: Option<Render>,
    // Shape, eased toward what the current activity asks for.
    shape_p: f32,
    tri: f32,
    wob: f32,
    /// Resting squash for the state (asleep, error), eased.
    squash: f32,
    rot: f32,
    eye: EyeCtl,
    eyes_out: Eyes,
    // The current activity and what it says this frame.
    act: Option<ActRun>,
    picks: u32,
    recent: Vec<Act>,
    in_group: bool,
    dx: f32,
    lift: f32,
    scale: f32,
    pose_squash: f32,
    pose_gaze: Option<(f32, f32)>,
    pose_open: Option<f32>,
    pose_wide: bool,
    props: Vec<Prop>,
    /// Extra balls of its own stuff the activity asks for.
    extras: Vec<acts::Extra>,
    /// Until the next thing to do.
    idle_left: f32,
    /// The quiet things it did lately, newest last.
    recent_quiet: Vec<Act>,
    sleep_t: f32,
    compact_t: f32,
    show: Option<ShowRun>,
    /// Blending from the previous pose: its values, time since, and source.
    blend_from: [f32; 4],
    blend_free: bool,
    blend_t: f32,
    src: u64,
    /// Hanging free (no ground under it).
    free: bool,
    last_status: Option<Status>,
}

struct ShowRun {
    kind: Show,
    t: f32,
    start: (f32, f32),
    end: (f32, f32),
    text: String,
}

#[derive(Clone, Copy)]
struct ActRun {
    id: u32,
    /// All it will reach, props included.
    span: Span,
    act: Act,
    t: f32,
    seed: f32,
    face: f32,
}

struct TripRun {
    id: u32,
    kind: Trip,
    t: f32,
    to: f32,
}

struct GroupRun {
    kind: Group,
    /// Member ids, left to right.
    members: Vec<String>,
    /// Where each of them stands, and all the act will reach.
    homes: Vec<f32>,
    span: Span,
    /// Seconds spent waiting for everyone to arrive, or None once they have.
    gathering: Option<f32>,
    /// Broken up early: seconds left for everyone to get back to their
    /// places before others may use the room.
    ending: Option<f32>,
    t: f32,
    seed: f32,
}

pub enum Pace {
    Fast,
    /// Nothing moving: sleep this many seconds, until the next blink or glance.
    Wait(f32),
}

pub struct Scene {
    pub amoebas: Vec<Amoeba>,
    pub w: i32,
    pub h: i32,
    pub cfg: Config,
    pub hovered: Option<String>,
    /// Where the cursor is, while it is over a blob or its tag.
    pub pointer: Option<(f32, f32)>,
    group: Option<GroupRun>,
    /// Until the next quiet moment together.
    group_in: f32,
    group_n: u32,
    /// Since the last big thing started, how long after it the next is due,
    /// and how much of it is left. Big things are paced for the whole bar, so
    /// that more sessions do not make it busier.
    big_ago: f32,
    big_every: f32,
    big_left: f32,
    /// Whether the next one is to do together.
    big_together: bool,
    big_n: u32,
    /// Until someone may next slip past the clock or a neighbour, how much is
    /// left of the last time, and how many there have been.
    roam_in: f32,
    roam_left: f32,
    roam_n: u32,
    /// What they did together lately, newest last.
    recent_groups: Vec<Group>,
    /// Activities started recently by anyone, so blobs do not copy each other.
    recent: Vec<Act>,
    /// Where the things in the bar are, when known. Blobs use everything in
    /// between instead of `Config::free`, and interact with them.
    pub items: Vec<Span>,
    /// Always this big show, instead of any of them.
    pub only_show: Option<Show>,
}

/// Cheap deterministic noise in [0, 1).
fn hash01(x: f32) -> f32 {
    ((x * 12.9898).sin() * 43758.547).fract().abs()
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn hsv(h: f32, s: f32, v: f32) -> u32 {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    let to = |f: f32| ((f + m) * 255.0).round().clamp(0.0, 255.0) as u32;
    0xFF00_0000 | (to(r) << 16) | (to(g) << 8) | to(b)
}

/// Color family from the project; siblings in one repo shift hue so they differ.
fn colors(s: &Session) -> (u32, u32, u32, f32) {
    let shift = match s.variant {
        0 => 0.0,
        v => (if v % 2 == 1 { 1.0 } else { -1.0 }) * 24.0 * v.div_ceil(2) as f32,
    };
    // Project hues skip red and green: those mean "error" and "ready".
    let h = (s.seed % 260) as f32 + shift;
    // So no redder than orange, nothing from lime to teal, and no redder than
    // pink: 15 to 65, and 165 to 345.
    let h = h.rem_euclid(260.0);
    let hue = if h < 80.0 { 15.0 + h * 0.625 } else { 85.0 + h };
    let sat = 0.50 + ((s.seed >> 12) % 25) as f32 / 100.0;
    let (sat, val) = match s.status {
        Status::Asleep => (sat * 0.6, 0.72),
        Status::Error => (sat * 0.25, 0.66),
        _ => (sat, 0.90),
    };
    (hsv(hue, sat, val), hsv(hue, (sat + 0.15).min(1.0), val * 0.58), hsv(hue, sat * 0.35, 0.98), hue)
}

impl Scene {
    pub fn new(cfg: Config) -> Self {
        let (group_in, cfg_big) = (cfg.social * 0.5, cfg.big);
        Scene { amoebas: vec![], w: 0, h: 0, cfg, hovered: None, pointer: None, group: None, group_in, group_n: 0, big_ago: 0.0, big_every: cfg_big * 0.5, big_left: 0.0, big_together: false, big_n: 0, roam_in: 5.0, roam_left: 0.0, roam_n: 0, recent_groups: vec![], recent: vec![], items: vec![], only_show: None }
    }

    fn bar_ground(&self) -> f32 {
        self.cfg.bar_h as f32 - 3.0
    }
    fn floor(&self) -> f32 {
        self.h as f32 - 2.0
    }
    /// Stretches of bar blobs can be in, left to right.
    fn zones(&self) -> Vec<Span> {
        if !self.items.is_empty() {
            let w = self.w as f32;
            let taken: Vec<Span> = self.items.iter().map(|i| (i.0 - EDGE, i.1 + EDGE)).collect();
            let least = 2.0 * REST * self.cfg.r_bar;
            let zones = space::spots(&[(0.0, w)], &taken, 0.0, 0.0);
            return zones.into_iter().filter(|z| z.1 - z.0 >= least).collect();
        }
        let px = |v: f32| (if v <= 1.0 { v * self.w as f32 } else { v }).min(self.w as f32);
        self.cfg.free.iter().map(|&(a, b)| (px(a), px(b))).filter(|z| z.1 > z.0).collect()
    }

    /// Places right beside something in the bar: the edge, and which way to
    /// face. Only where we know what is there.
    fn item_edges(&self) -> Vec<(f32, f32)> {
        let beside = |x: f32| self.items.iter().any(|i| (i.0 - EDGE - x).abs() < 0.5 || (i.1 + EDGE - x).abs() < 0.5);
        self.zones().iter().flat_map(|z| [(z.0, -1.0), (z.1, 1.0)]).filter(|e| beside(e.0)).collect()
    }

    /// Go over or under whatever is next in this direction (the clock, say).
    /// Goes up to its edge first, then across.
    fn cross(&mut self, i: usize, dir: f32, manner: Manner) -> bool {
        let rest = REST * self.cfg.r_bar;
        let x = self.amoebas[i].x;
        let zones = self.zones();
        let Some(k) = zones.iter().position(|z| x >= z.0 && x <= z.1) else { return false };
        let next = if dir > 0.0 { k + 1 } else { k.wrapping_sub(1) };
        let Some(&there) = zones.get(next) else { return false };
        let here = zones[k];
        let (near, far) = if dir > 0.0 { (here.1, there.0) } else { (here.0, there.1) };
        let taken = self.taken(&[&self.amoebas[i].id]);
        let from = space::nearest(&space::spots(&[here], &taken, rest, rest), near);
        let to = space::nearest(&space::spots(&[there], &taken, rest, rest), far);
        let (Some(from), Some(to)) = (from, to) else { return false };
        // With someone standing at either edge, mostly come back later. Now
        // and then, go past them too.
        let slack = rest + self.cfg.r_bar;
        if (from - near).abs() > slack || (to - far).abs() > slack {
            // Roaming is when they do get past each other.
            let odds = if manner == Manner::Roam { 0.6 } else { 0.1 };
            let off = self.roll(i) < odds && self.go(i, to, manner);
            self.amoebas[i].move_along = off;
            return off;
        }
        if (x - from).abs() < self.cfg.r_bar {
            let off = self.go(i, to, manner);
            self.amoebas[i].move_along = off;
            return off;
        }
        let off = self.go(i, from, if manner == Manner::Roam { Manner::Stroll } else { Manner::Walk });
        if off {
            self.amoebas[i].crossing = Some((dir, manner));
        }
        off
    }

    /// Walk somewhere, with nobody waiting. If that is past something like the
    /// clock, go to its edge first, so getting past it can be seen. Not past
    /// other blobs: a rocket ride just to get to something else that is big
    /// would be two big things in a row.
    fn amble(&mut self, i: usize, to: f32) -> bool {
        let x = self.amoebas[i].x;
        let zones = self.zones();
        let zone = |x: f32| zones.iter().position(|z| x >= z.0 - 0.5 && x <= z.1 + 0.5);
        if zone(x) != zone(to) {
            // It only goes as far as the other side.
            return self.cross(i, (to - x).signum(), Manner::Fancy);
        }
        self.go(i, to, Manner::Walk)
    }

    /// Everything claimed by anyone but these, plus the group's meeting place
    /// unless these are its members.
    fn taken(&self, but: &[&str]) -> Vec<Span> {
        let mut v: Vec<Span> =
            self.amoebas.iter().filter(|c| !but.contains(&c.id.as_str())).flat_map(|c| std::iter::once(c.claim).chain(c.landing)).collect();
        if let Some(g) = &self.group {
            if !but.iter().any(|id| g.members.iter().any(|m| m == id)) {
                v.push(g.span);
            }
        }
        v
    }

    fn spawn_at(&self, u: f32) -> f32 {
        let (zones, taken) = (self.zones(), self.taken(&[]));
        // With very many sessions, stand closer together rather than nowhere.
        for tight in [1.0, 0.7, 0.5] {
            let rest = REST * self.cfg.r_bar * tight;
            let spots = space::spots(&zones, &taken, rest, rest);
            let x = if self.cfg.packed { spots.first().map(|s| s.0) } else { space::anywhere(&spots, u) };
            if let Some(x) = x {
                return x;
            }
        }
        space::anywhere(&zones, u).unwrap_or(self.w as f32 / 2.0)
    }

    /// The free stretch of bar around a blob.
    fn room(&self, i: usize) -> Span {
        let c = &self.amoebas[i];
        let rest = REST * self.cfg.r_bar;
        let Some(&(mut lo, mut hi)) = self.zones().iter().find(|z| c.x >= z.0 && c.x <= z.1) else {
            return (c.x - rest, c.x + rest);
        };
        for (a, b) in self.taken(&[&c.id]) {
            if (a + b) / 2.0 <= c.x {
                lo = lo.max(b);
            } else {
                hi = hi.min(a);
            }
        }
        (lo.min(c.x - rest), hi.max(c.x + rest))
    }

    fn ctx_at(&self, x: f32, face: f32, seed: f32) -> Ctx {
        Ctx {
            t: 0.0,
            dur: 1.0,
            r: self.cfg.r_bar,
            cell: self.cfg.cell_bar as f32,
            home: x,
            ground: self.bar_ground(),
            bar_h: self.cfg.bar_h as f32,
            below: (self.h - self.cfg.bar_h).max(0) as f32,
            face,
            seed,
            body: 0,
        }
    }

    fn roll(&mut self, i: usize) -> f32 {
        let c = &mut self.amoebas[i];
        c.picks = (c.picks + 1) % 10_000;
        hash01(c.seed * 13.1 + c.picks as f32 * 7.77)
    }

    /// Set off for `to`, if there is a way. Along the bar if nothing is in the
    /// way, or over or under it if something is.
    fn go(&mut self, i: usize, to: f32, manner: Manner) -> bool {
        let unit = self.cfg.r_bar;
        let rest = REST * unit;
        let (x, last, with_kids) = {
            let c = &self.amoebas[i];
            (c.x, c.last_trips.clone(), c.den.is_some())
        };
        let radii = (to - x).abs() / unit;
        let target = (to - rest, to + rest);
        let path = hull((x - rest, x + rest), target);
        let taken = self.taken(&[&self.amoebas[i].id]);
        let nobody = !taken.iter().any(|t| overlaps(*t, path));
        let clear = nobody && self.zones().iter().any(|z| path.0 >= z.0 - 0.5 && path.1 <= z.1 + 0.5);
        if taken.iter().any(|t| overlaps(*t, target)) || (matches!(manner, Manner::Stroll | Manner::Walk) && !clear) {
            return false;
        }
        let mut ways: Vec<Trip> = vec![];
        if clear {
            ways.extend(travel::ALONG.iter().filter(|k| **k != Trip::Stroll && k.suits(radii)));
        }
        // Its subagents could not follow it out of the bar.
        if !with_kids && (!clear || radii > 14.0) {
            if nobody {
                ways.extend(travel::ACROSS.iter().filter(|k| k.suits(radii)));
            }
            // With nobody in the way, crossing in plain sight is more fun.
            if clear || ways.is_empty() || self.roll(i) < 0.2 {
                ways.extend(travel::OVER);
            }
        }
        match manner {
            Manner::Roam if clear => ways = vec![Trip::Stroll],
            Manner::Roam if with_kids => return false,
            Manner::Roam => {
                ways = if nobody { travel::SLIP.iter().filter(|k| k.suits(radii)).copied().collect() } else { vec![] };
                if ways.is_empty() {
                    ways.push(Trip::Tunnel);
                }
            }
            Manner::Stroll => ways = vec![Trip::Stroll],
            Manner::Walk => ways = vec![Trip::Walk],
            Manner::Plain if clear => ways = vec![Trip::Walk],
            // Getting past things has its own turns. These have only this one.
            Manner::Fancy if clear => {
                let along = |k: &&Trip| !matches!(k, Trip::Stroll | Trip::Walk) && k.suits(radii);
                if travel::ALONG.iter().any(|k| along(&k)) {
                    ways = travel::ALONG.iter().filter(along).copied().collect();
                }
            }
            _ => {}
        }
        if ways.iter().any(|k| !last.contains(k)) {
            ways.retain(|k| !last.contains(k));
        }
        if ways.is_empty() {
            return false;
        }
        let kind = ways[(self.roll(i) * ways.len() as f32) as usize % ways.len()];
        let c = &mut self.amoebas[i];
        if !matches!(kind, Trip::Stroll | Trip::Walk) {
            c.last_trips.push(kind);
            if c.last_trips.len() > 3 {
                c.last_trips.remove(0);
            }
        }
        c.trip = Some(TripRun { id: c.picks, kind, t: 0.0, to });
        if manner == Manner::Roam && kind != Trip::Stroll {
            let takes = kind.duration(to - x);
            self.roam_n += 1;
            self.roam_left = takes;
            self.roam_in = takes + self.roam_every() * (0.6 + 0.8 * hash01(self.roam_n as f32 * 3.31 + 0.1));
        }
        let c = &mut self.amoebas[i];
        if kind.is_over() {
            c.claim = hull(c.claim, (x - rest, x + rest));
            c.landing = Some(target);
        } else {
            c.claim = hull(c.claim, path);
        }
        true
    }

    /// Free to start something: not in the middle of a trip or a show, in a
    /// state that does things, and with nothing about to happen to it.
    fn idle(c: &Amoeba, s: &Session) -> bool {
        c.trip.is_none() && c.show.is_none() && s.fanfare.is_none() && Self::up_for_things(s)
    }

    /// The group act going on, and whether it has started or they are still
    /// on their way to it (for the log).
    pub fn group_now(&self) -> Option<(&'static str, bool)> {
        self.group.as_ref().map(|g| (g.kind.name(), g.gathering.is_none()))
    }

    fn up_for_things(s: &Session) -> bool {
        !s.hidden && !s.is_compacting() && matches!(s.status, Status::Idle | Status::Working | Status::NeedsYou | Status::Done)
    }

    /// Something big is starting, and takes this long. The next is due a set
    /// time after this one's start. If this one was late, waiting for someone
    /// to be free, the next comes sooner, so the pace is right on average.
    fn big_started(&mut self, takes: f32) {
        let late = (self.big_ago - self.big_every).clamp(0.0, self.cfg.big * 0.5);
        self.big_n += 1;
        let n = self.big_n as f32;
        self.big_ago = 0.0;
        self.big_every = (self.cfg.big * (0.7 + 0.6 * hash01(n * 2.17 + 0.3)) - late).max(0.0);
        self.big_left = takes;
        self.big_together = hash01(n * 4.91 + 0.7) < 0.35;
    }

    fn big_due(&self) -> bool {
        self.big_ago >= self.big_every && self.big_left <= -BREATHER_S.min(self.cfg.big * 0.5) && self.roam_left <= 0.0
    }

    /// Almost time for something big. Nobody should set off on anything long,
    /// or there may be no one free to do it.
    fn big_soon(&self) -> bool {
        self.cfg.big > 0.0 && self.big_every - self.big_ago < 10.0
    }

    /// A few blobs have the space to just stroll, so they do this less.
    fn roam_every(&self) -> f32 {
        ROAM_S * (4.0 / self.amoebas.len().max(1) as f32).max(1.0)
    }

    /// Nothing is going on that slipping past things would compete with.
    fn may_roam(&self) -> bool {
        let big = self.big_left > 0.0 || self.group.as_ref().is_some_and(|g| !g.kind.quiet());
        self.roam_left <= 0.0 && (!big || self.cfg.big <= 0.0)
    }

    /// Now and then some blobs meet up and do something together.
    fn plan_group(&mut self, world: &World, dt: f32) {
        self.big_ago += dt;
        self.big_left -= dt;
        self.roam_in -= dt;
        self.roam_left -= dt;
        if let Some(left) = self.group.as_mut().and_then(|g| g.ending.as_mut()) {
            *left -= dt;
            if *left <= 0.0 {
                self.group = None;
            }
            return;
        }
        if let Some(mut g) = self.group.take() {
            // Can they all still take part? Being on the way there is fine.
            let ok = |id: &String| {
                let (Some(c), Some(s)) = (self.amoebas.iter().find(|c| c.id == *id), world.get(id)) else { return false };
                let busy_elsewhere = c.show.is_some() || s.fanfare.is_some() || c.den.is_some() || !s.subagent_ids.is_empty();
                !busy_elsewhere && Self::up_for_things(s)
            };
            // Each act is planned, and its room claimed, for exactly these
            // blobs in exactly these places. Without one of them, call it off.
            let lost = !g.members.iter().all(ok);
            let mut over = lost;
            match &mut g.gathering {
                Some(wait) => {
                    *wait += dt;
                    over |= *wait > if g.kind.quiet() { STROLL_UP_S } else { GATHER_S };
                    let here = |(id, home): (&String, &f32)| {
                        self.amoebas.iter().any(|c| c.id == *id && c.trip.is_none() && c.act.is_none() && c.blend_t >= BLEND_S && (c.x - home).abs() < 0.5)
                    };
                    if g.members.iter().zip(&g.homes).all(here) {
                        g.gathering = None;
                    }
                }
                None => {
                    g.t += dt;
                    over |= g.t >= g.kind.duration();
                }
            }
            if over {
                self.group_n += 1;
                if g.kind.quiet() {
                    self.group_in = if lost { 5.0 } else { self.cfg.social * (0.6 + 0.8 * hash01(self.group_n as f32 * 1.37)) };
                } else {
                    // However long it really took.
                    self.big_left = 0.0;
                }
                for c in self.amoebas.iter_mut().filter(|c| g.members.contains(&c.id)) {
                    c.idle_left = 4.0;
                }
                if g.gathering.is_none() && g.t < g.kind.duration() {
                    g.ending = Some(BLEND_S + 0.1);
                    self.group = Some(g);
                }
            } else {
                self.group = Some(g);
            }
            return;
        }

        self.group_in -= dt;
        if self.cfg.social >= NEVER {
            self.big_together = false;
            return;
        }
        let big = self.big_together && self.big_due();
        if !big && self.group_in > 0.0 {
            return;
        }
        // Nobody has to drop what they are doing, unless it is nearly over.
        let mut free: Vec<(f32, String)> = self
            .amoebas
            .iter()
            .filter(|c| {
                let nearly = c.act.as_ref().is_none_or(|a| a.act.duration() - a.t < 4.0);
                nearly && c.then.is_none() && c.den.is_none() && world.get(&c.id).is_some_and(|s| Self::idle(c, s) && s.subagent_ids.is_empty())
            })
            .map(|c| (c.x, c.id.clone()))
            .collect();
        // Left to right, so nobody has to get past anybody.
        free.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.group_n += 1;
        if big {
            if self.meet_for_something_big(free) {
                self.big_started(GATHER_S + 15.0);
            } else {
                // Then one of them can do something big alone.
                self.big_together = false;
            }
        } else {
            self.group_in = 3.0;
            self.meet_quietly(&free);
        }
    }

    /// Something to do for up to this many, not done lately.
    fn pick_group(&self, quiet: bool, most: usize, r: f32) -> Option<Group> {
        let able: Vec<Group> = GROUPS.iter().copied().filter(|k| k.quiet() == quiet && k.min().max(2) <= most).collect();
        let latest: Vec<Group> = self.recent_groups.iter().copied().filter(|k| k.quiet() == quiet).collect();
        let kinds = acts::fresh(&able, &[&latest], if quiet { 4 } else { 6 });
        kinds.get((r * kinds.len() as f32) as usize).copied()
    }

    fn start_meeting(&mut self, kind: Group, members: Vec<String>, homes: Vec<f32>, span: Span, seed: f32) {
        self.group = Some(GroupRun { kind, members, homes, span, gathering: Some(0.0), ending: None, t: 0.0, seed });
        self.recent_groups.push(kind);
        if self.recent_groups.len() > GROUPS.len() {
            self.recent_groups.remove(0);
        }
    }

    /// Where `n` of them would stand around the middle, and the room they need.
    fn meeting_room(&self, kind: Group, n: usize, seed: f32) -> (Vec<f32>, Span) {
        let unit = self.cfg.r_bar;
        let offs: Vec<f32> = (0..n).map(|k| (k as f32 - (n as f32 - 1.0) / 2.0) * TOGETHER * unit).collect();
        let rest = REST * unit;
        let reach = space::group_span(kind, &self.ctx_at(0.0, 1.0, seed), &offs);
        let reach = hull(reach, (offs[0] - rest, offs[n - 1] + rest));
        (offs, reach)
    }

    /// Anyone can meet anyone, however far apart they are.
    fn meet_for_something_big(&mut self, mut free: Vec<(f32, String)>) -> bool {
        let r1 = hash01(self.group_n as f32 * 3.7 + 0.5);
        let Some(kind) = self.pick_group(false, free.len(), r1) else { return false };
        let most = if kind.pair() { 2 } else { 5 };
        while free.len() > most {
            let k = hash01(r1 * 9.1 + free.len() as f32) * free.len() as f32;
            free.remove(k as usize % free.len());
        }
        let seed = hash01(r1 * 5.3);
        while free.len() >= kind.min().max(2) {
            let n = free.len();
            let (offs, reach) = self.meeting_room(kind, n, seed);
            let ids: Vec<&str> = free.iter().map(|f| f.1.as_str()).collect();
            let spots = space::spots(&self.zones(), &self.taken(&ids), -reach.0, reach.1);
            let middle = free.iter().map(|f| f.0).sum::<f32>() / n as f32;
            if let Some(at) = space::nearest(&spots, middle) {
                let homes = offs.iter().map(|o| at + o).collect();
                self.start_meeting(kind, free.into_iter().map(|f| f.1).collect(), homes, (at + reach.0, at + reach.1), seed);
                return true;
            }
            // Not enough room for this many.
            free.pop();
        }
        false
    }

    /// Only neighbours with nothing between them, who can all just stroll over.
    fn meet_quietly(&mut self, free: &[(f32, String)]) -> bool {
        let zones = self.zones();
        let zone = |x: f32| zones.iter().position(|z| x >= z.0 - 0.5 && x <= z.1 + 0.5);
        // Runs of them, in the same stretch of bar, with nobody else in between.
        let mut runs: Vec<Vec<(f32, String)>> = vec![];
        for f in free {
            let together = runs.last().and_then(|run| run.last()).is_some_and(|last: &(f32, String)| {
                let between = (last.0, f.0);
                zone(last.0).is_some() && zone(last.0) == zone(f.0) && !self.taken(&[&last.1, &f.1]).iter().any(|t| overlaps(*t, between))
            });
            if together {
                runs.last_mut().unwrap().push(f.clone());
            } else {
                runs.push(vec![f.clone()]);
            }
        }
        let longest = runs.iter().map(|r| r.len()).max().unwrap_or(0);
        let r1 = hash01(self.group_n as f32 * 2.9 + 0.2);
        let Some(kind) = self.pick_group(true, longest, r1) else { return false };
        let seed = hash01(r1 * 5.3);
        let most = if kind.pair() { 2 } else { 5 };
        let mut choices = vec![];
        for n in (kind.min().max(2)..=most.min(longest)).rev() {
            let (offs, reach) = self.meeting_room(kind, n, seed);
            for who in runs.iter().flat_map(|run| run.windows(n)) {
                let ids: Vec<&str> = who.iter().map(|f| f.1.as_str()).collect();
                let here: Vec<Span> = zone(who[0].0).map(|z| zones[z]).into_iter().collect();
                let taken = self.taken(&ids);
                let spots = space::spots(&here, &taken, -reach.0, reach.1);
                let middle = who.iter().map(|f| f.0).sum::<f32>() / n as f32;
                let Some(at) = space::nearest(&spots, middle) else { continue };
                // On the way there, too.
                let span = (at + reach.0, at + reach.1);
                let way = hull(span, (who[0].0, who[n - 1].0));
                let far = who.iter().zip(&offs).any(|(f, o)| (f.0 - at - o).abs() > self.cfg.r_bar * 26.0);
                if !far && !taken.iter().any(|t| overlaps(*t, way)) {
                    choices.push((ids.iter().map(|s| s.to_string()).collect::<Vec<_>>(), offs.iter().map(|o| at + o).collect::<Vec<_>>(), span));
                }
            }
            if !choices.is_empty() {
                break;
            }
        }
        if choices.is_empty() {
            return false;
        }
        let (members, homes, span) = choices.swap_remove((hash01(r1 * 7.7) * choices.len() as f32) as usize % choices.len());
        self.start_meeting(kind, members, homes, span, seed);
        true
    }

    /// Decide what one blob does next, and claim the room for it.
    fn plan(&mut self, i: usize, world: &World, dt: f32) {
        let Some(s) = world.get(&self.amoebas[i].id) else { return };
        let unit = self.cfg.r_bar;
        let rest = REST * unit;

        // Subagents stay around where the first one budded.
        {
            let c = &mut self.amoebas[i];
            if c.kids.is_empty() && s.subagent_ids.is_empty() {
                c.den = None;
            } else if c.den.is_none() && c.trip.is_none() {
                c.den = Some(c.x);
                c.then = None;
            }
        }

        // Claim what it is using, and no more. Never let go mid-blend.
        let room = self.room(i);
        {
            let c = &mut self.amoebas[i];
            // On foot, it needs only what is still ahead, so that others can
            // use what it has left behind.
            let on_foot = c.trip.as_ref().is_some_and(|tr| matches!(tr.kind, Trip::Stroll | Trip::Walk));
            let here = if on_foot && c.blend_t >= BLEND_S { c.x + c.dx } else { c.x };
            let mut need = (here - rest, here + rest);
            if let Some(a) = &c.act {
                need = hull(need, a.span);
            }
            if let Some(tr) = c.trip.as_ref().filter(|tr| !tr.kind.is_over()) {
                need = hull(need, (tr.to - rest, tr.to + rest));
                if let Some(a) = &c.then {
                    need = hull(need, a.span);
                }
            }
            if c.blend_t < BLEND_S && c.trip.is_none() {
                need = hull(need, c.claim);
            }
            if let Some(den) = c.den {
                for k in &c.kids {
                    need = hull(need, (k.x - unit * 0.72, k.x + unit * 0.72));
                }
                let want = (den - KID_CLAIM * unit, den + KID_CLAIM * unit);
                need = hull(need, (want.0.max(room.0), want.1.min(room.1)));
            }
            c.claim = need;
        }

        let mood = match s.status {
            Status::Working => Mood::Working,
            Status::NeedsYou => Mood::Impatient,
            _ => Mood::Relaxed,
        };
        if !Self::idle(&self.amoebas[i], s) {
            let c = &mut self.amoebas[i];
            if c.trip.is_none() {
                c.act = None;
                c.then = None;
                c.crossing = None;
            }
            return;
        }

        // A rest after each thing, however small.
        let rest_for = |r: f32| if mood == Mood::Relaxed { 3.0 + 5.0 * r } else { 1.5 + 3.5 * r };

        // Finish what it is doing first.
        let r = hash01(self.amoebas[i].seed * 5.1 + self.amoebas[i].picks as f32 * 2.3);
        {
            let c = &mut self.amoebas[i];
            if let Some(a) = &mut c.act {
                a.t += dt;
                if a.t < a.act.duration() {
                    return;
                }
                c.act = None;
                c.idle_left = rest_for(r);
                return;
            }
            if c.blend_t < BLEND_S {
                return;
            }
        }

        // Off to meet the others, or already there and waiting.
        let meet = self.group.as_ref().and_then(|g| {
            let k = g.members.iter().position(|id| *id == self.amoebas[i].id)?;
            Some(g.homes[k])
        });
        if let Some(home) = meet {
            self.amoebas[i].crossing = None;
            self.amoebas[i].then = None;
            if (self.amoebas[i].x - home).abs() >= 0.5 {
                // If someone is still standing there, try again next frame.
                let quiet = self.group.as_ref().is_some_and(|g| g.kind.quiet());
                self.go(i, home, if quiet { Manner::Stroll } else { Manner::Plain });
            }
            return;
        }

        // Arrived: do what it came for, if the room is still there.
        if let Some(a) = self.amoebas[i].then.take() {
            if a.span.0 >= room.0 - 0.5 && a.span.1 <= room.1 + 0.5 {
                let c = &mut self.amoebas[i];
                c.claim = hull(c.claim, a.span);
                c.act = Some(a);
                return;
            }
        }

        let with_kids = self.amoebas[i].den.is_some();
        let zones = self.zones();
        let taken = self.taken(&[&self.amoebas[i].id]);
        let x = self.amoebas[i].x;
        // Where it may go without leaving its subagents behind.
        let near = if with_kids { self.amoebas[i].claim } else { room };
        let reach: Vec<Span> = if with_kids { vec![near] } else { zones.clone() };

        if !with_kids && !zones.iter().any(|z| x >= z.0 - 0.5 && x <= z.1 + 0.5) {
            // The screen changed under it.
            if let Some(to) = space::nearest(&space::spots(&zones, &taken, rest, rest), x) {
                if x > self.w as f32 {
                    self.amoebas[i].x = to;
                } else {
                    self.go(i, to, Manner::Plain);
                }
                return;
            }
        }

        // At the edge, ready to cross. If it is just roaming, not while there
        // is something to watch.
        if let Some((dir, manner)) = self.amoebas[i].crossing {
            if manner == Manner::Roam && !self.may_roam() {
                return;
            }
            let off = !with_kids && self.cross(i, dir, manner);
            // It may have to walk to the edge again. Once is enough.
            self.amoebas[i].crossing = None;
            if off {
                return;
            }
        }

        if std::mem::take(&mut self.amoebas[i].move_along) && !with_kids {
            let edges: Vec<f32> = zones.iter().flat_map(|z| [z.0, z.1]).collect();
            let spots = space::spots(&[room], &taken, rest, rest);
            for _ in 0..6 {
                let u = self.roll(i);
                let inland = |to: &f32| edges.iter().all(|e| (to - e).abs() > unit * 8.0);
                if space::anywhere(&spots, u).filter(inland).is_some_and(|to| self.go(i, to, Manner::Plain)) {
                    return;
                }
            }
        }

        self.amoebas[i].idle_left -= dt;
        if self.amoebas[i].idle_left > 0.0 {
            return;
        }
        self.amoebas[i].idle_left = rest_for(r);
        // With no pacing, nobody waits for anybody.
        let may_roam = !with_kids && self.roam_in <= 0.0 && !self.big_soon() && self.may_roam();
        if self.cfg.big <= 0.0 && may_roam && self.roam(i, &zones, &taken) {
            return;
        }
        let my_turn = self.cfg.big <= 0.0 || (!self.big_together && self.big_due());
        if my_turn && self.something_big(i, mood, &reach, &taken) {
            return;
        }
        // Now and then, off to somewhere it cannot just stroll to.
        if may_roam && self.roam(i, &zones, &taken) {
            return;
        }
        // Most of the time: a slow stroll, or something quiet right here.
        if self.roll(i) < 0.5 && self.stroll(i, near) {
            return;
        }
        if !self.something_quiet(i, mood, near) {
            self.stroll(i, near);
        }
    }

    /// Wander off, slowly: a little way, or anywhere it can just stroll to.
    fn stroll(&mut self, i: usize, near: Span) -> bool {
        let (unit, x) = (self.cfg.r_bar, self.amoebas[i].x);
        let rest = REST * unit;
        let far = if self.roll(i) < 0.4 || self.big_soon() { unit * 9.0 } else { f32::INFINITY };
        let (lo, hi) = ((near.0 + rest).max(x - far), (near.1 - rest).min(x + far));
        for _ in 0..3 {
            let to = lo + (hi - lo) * self.roll(i);
            if hi > lo && (to - x).abs() > unit * 1.5 && self.go(i, to, Manner::Stroll) {
                return true;
            }
        }
        false
    }

    /// Off to the other side of the clock, or past a neighbour.
    fn roam(&mut self, i: usize, zones: &[Span], taken: &[Span]) -> bool {
        let (unit, x) = (self.cfg.r_bar, self.amoebas[i].x);
        let rest = REST * unit;
        let dir = if self.roll(i) < 0.5 { -1.0 } else { 1.0 };
        let over = self.roll(i) < 0.5;
        for way in [over, !over] {
            if way {
                if self.cross(i, dir, Manner::Roam) || self.cross(i, -dir, Manner::Roam) {
                    // Nobody else sets out while it is on its way to the edge.
                    if self.amoebas[i].crossing.is_some() {
                        self.roam_in = self.roam_in.max(self.roam_every());
                    }
                    return true;
                }
                continue;
            }
            let here: Vec<Span> = zones.iter().copied().filter(|z| x >= z.0 - 0.5 && x <= z.1 + 0.5).collect();
            let spots = space::spots(&here, taken, rest, rest);
            for _ in 0..4 {
                let u = self.roll(i);
                let Some(to) = space::anywhere(&spots, u) else { break };
                let between = (x.min(to), x.max(to));
                if taken.iter().any(|t| overlaps(*t, between)) && self.go(i, to, Manner::Roam) {
                    return true;
                }
            }
        }
        false
    }

    /// Something quiet, if there is room for it right where it is.
    fn something_quiet(&mut self, i: usize, mood: Mood, near: Span) -> bool {
        let (x, rest) = (self.amoebas[i].x, REST * self.cfg.r_bar);
        let doing: Vec<Act> = self.amoebas.iter().flat_map(|c| c.act.iter().map(|a| a.act)).collect();
        for _ in 0..4 {
            let u = self.roll(i);
            let act = acts::pick(mood, true, false, &self.amoebas[i].recent_quiet, &[], &doing, u);
            let seed = self.roll(i);
            let first = if self.roll(i) < 0.5 { -1.0 } else { 1.0 };
            for face in [first, -first] {
                let span = hull(space::act_span(act, &self.ctx_at(0.0, face, seed)), (-rest, rest));
                let span = (x + span.0, x + span.1);
                if span.0 < near.0 - 0.5 || span.1 > near.1 + 0.5 {
                    continue;
                }
                let c = &mut self.amoebas[i];
                c.claim = hull(c.claim, span);
                c.act = Some(ActRun { id: c.picks, span, act, t: 0.0, seed, face });
                c.recent_quiet.push(act);
                if c.recent_quiet.len() > acts::QUIET {
                    c.recent_quiet.remove(0);
                }
                return true;
            }
        }
        false
    }

    /// It is this one's turn to do something big: go and see another part of
    /// the bar, or one of the big activities, going where there is room first.
    fn something_big(&mut self, i: usize, mood: Mood, reach: &[Span], taken: &[Span]) -> bool {
        let unit = self.cfg.r_bar;
        let rest = REST * unit;
        let x = self.amoebas[i].x;
        let with_kids = self.amoebas[i].den.is_some();
        let outing = self.roll(i);
        if !with_kids && outing < 0.2 {
            let dir = if self.roll(i) < 0.5 { -1.0 } else { 1.0 };
            if self.cross(i, dir, Manner::Fancy) || self.cross(i, -dir, Manner::Fancy) {
                // It may have to walk to the edge first.
                let walk = if self.amoebas[i].crossing.is_some() { self.trip_time(i) } else { 0.0 };
                self.big_started(walk + 10.0);
                return true;
            }
        } else if !with_kids && outing < 0.4 {
            let spots = space::spots(reach, taken, rest, rest);
            for _ in 0..4 {
                let u = self.roll(i);
                let to = space::anywhere(&spots, u).filter(|to| (to - x).abs() > unit * 12.0);
                let same = |to: &f32| self.zones().iter().any(|z| x >= z.0 - 0.5 && x <= z.1 + 0.5 && *to >= z.0 && *to <= z.1);
                if to.filter(same).is_some_and(|to| self.go(i, to, Manner::Fancy)) {
                    let takes = self.trip_time(i);
                    self.big_started(takes);
                    return true;
                }
            }
        }
        let doing: Vec<Act> = self.amoebas.iter().flat_map(|c| c.act.iter().chain(&c.then).map(|a| a.act)).collect();
        for _ in 0..6 {
            let u = self.roll(i);
            let act = acts::pick(mood, false, !self.item_edges().is_empty(), &self.amoebas[i].recent, &self.recent, &doing, u);
            let seed = self.roll(i);
            let first = if self.roll(i) < 0.5 { -1.0 } else { 1.0 };
            let mut best: Option<(f32, ActRun)> = None;
            for face in [first, -first] {
                let span = space::act_span(act, &self.ctx_at(0.0, face, seed));
                let span = hull(span, (-rest, rest));
                let mut fits = space::spots(reach, taken, -span.0, span.1);
                if act.at_item() {
                    // Exactly beside something, facing it.
                    let beside = self.item_edges().into_iter().filter(|e| e.1 == face);
                    let at: Vec<f32> = beside.map(|e| e.0 - if face > 0.0 { span.1 } else { span.0 }).collect();
                    fits = at.iter().filter(|x| fits.iter().any(|f| **x >= f.0 - 0.5 && **x <= f.1 + 0.5)).map(|x| (*x, *x)).collect();
                }
                let Some(to) = space::nearest(&fits, x) else { continue };
                if best.as_ref().is_none_or(|(b, _)| (to - x).abs() < (b - x).abs()) {
                    best = Some((to, ActRun { id: self.amoebas[i].picks, span: (to + span.0, to + span.1), act, t: 0.0, seed, face }));
                }
            }
            let Some((to, run)) = best else { continue };
            if (to - x).abs() < 0.5 {
                let c = &mut self.amoebas[i];
                c.claim = hull(c.claim, run.span);
                c.act = Some(run);
                self.big_started(act.duration());
            } else if self.amble(i, to) {
                let walk = self.trip_time(i);
                if self.amoebas[i].trip.as_ref().is_none_or(|tr| tr.to != to) {
                    // Only part of the way: getting past the clock is enough
                    // for now.
                    self.big_started(walk + 10.0);
                    return true;
                }
                // Book all the room it will need when it gets there.
                let c = &mut self.amoebas[i];
                match &mut c.landing {
                    Some(l) => *l = hull(*l, run.span),
                    None => c.claim = hull(c.claim, run.span),
                }
                c.then = Some(run);
                self.big_started(walk + act.duration());
            } else {
                continue;
            }
            self.amoebas[i].recent.push(act);
            if self.amoebas[i].recent.len() > acts::MINE {
                self.amoebas[i].recent.remove(0);
            }
            self.recent.push(act);
            if self.recent.len() > acts::EVERYONES {
                self.recent.remove(0);
            }
            return true;
        }
        false
    }

    /// How long the trip it is on takes.
    fn trip_time(&self, i: usize) -> f32 {
        let c = &self.amoebas[i];
        c.trip.as_ref().map_or(0.0, |tr| tr.kind.duration(tr.to - c.x))
    }

    /// Start a specific activity now (for previews and tests).
    /// Set what a blob's subagents are doing together, for previews:
    /// 0 wander, 1 leash, 2 train, 3 scatter, 4 pyramid.
    #[cfg(test)]
    pub fn force_kid_mode(&mut self, id: &str, mode: u8) {
        if let Some(c) = self.amoebas.iter_mut().find(|c| c.id == id) {
            c.kid_mode = [KidMode::Wander, KidMode::Leash, KidMode::Train, KidMode::Scatter, KidMode::Pyramid][mode as usize % 5];
            c.kid_mode_t = 0.0;
            c.kid_mode_n += 1;
            c.den = Some(c.x);
        }
    }

    /// Put a blob somewhere, at rest (for previews and tests).
    #[cfg(test)]
    pub fn place(&mut self, id: &str, x: f32) {
        let rest = REST * self.cfg.r_bar;
        if let Some(c) = self.amoebas.iter_mut().find(|c| c.id == id) {
            (c.x, c.dx, c.lift, c.scale) = (x, 0.0, 0.0, 1.0);
            (c.act, c.trip, c.then, c.crossing, c.landing) = (None, None, None, None, None);
            c.claim = (x - rest, x + rest);
            c.blend_t = BLEND_S;
            c.blend_from = [0.0, 0.0, 1.0, 0.0];
        }
    }

    /// Send a blob somewhere a specific way (for previews and tests).
    #[cfg(test)]
    pub fn force_trip(&mut self, id: &str, kind: Trip, to: f32) {
        if let Some(c) = self.amoebas.iter_mut().find(|c| c.id == id) {
            c.act = None;
            c.trip = Some(TripRun { id: 0, kind, t: 0.0, to });
        }
    }

    #[cfg(test)]
    pub fn force_act(&mut self, id: &str, act: Act, face: f32, seed: f32) {
        if let Some(c) = self.amoebas.iter_mut().find(|c| c.id == id) {
            let span = (c.x, c.x);
            c.act = Some(ActRun { id: 0, span, act, t: 0.0, seed, face });
            c.trip = None;
        }
    }

    /// Put on a specific show now (for previews), ending back where it started.
    #[cfg(test)]
    pub fn force_show(&mut self, id: &str, kind: Show, text: &str) {
        let bar = self.bar_ground();
        let r_bar = self.cfg.r_bar;
        if let Some(c) = self.amoebas.iter_mut().find(|c| c.id == id) {
            let start = (c.x + c.dx, c.feet - c.lift - c.r * 0.86);
            let end = (c.x, bar - r_bar * 0.86);
            c.act = None;
            c.show = Some(ShowRun { kind, t: 0.0, start, end, text: text.to_string() });
        }
    }

    /// Start a specific group activity now (for previews and tests).
    #[cfg(test)]
    pub fn force_group(&mut self, kind: Group, members: Vec<String>) {
        let homes = members.iter().map(|id| self.amoebas.iter().find(|c| c.id == *id).map_or(0.0, |c| c.x)).collect();
        self.group = Some(GroupRun { kind, members, homes, span: (0.0, 0.0), gathering: None, ending: None, t: 0.0, seed: 0.4 });
    }

    /// Advance by `dt` seconds. Returns (needs redraw, sessions that are gone).
    pub fn step(&mut self, world: &mut World, now: Instant, dt: f32) -> (bool, Vec<String>) {
        if self.w == 0 {
            return (false, vec![]);
        }
        let dt = dt.clamp(0.0, 0.1);
        for s in &world.sessions {
            if s.hidden || self.amoebas.iter().any(|c| c.id == s.id) {
                continue;
            }
            let x = self.spawn_at(hash01(s.session_seed as f32 * 7e-9));
            let rest = REST * self.cfg.r_bar;
            self.amoebas.push(Amoeba {
                id: s.id.clone(),
                x,
                claim: (x - rest, x + rest),
                landing: None,
                trip: None,
                last_trips: vec![],
                crossing: None,
                move_along: false,
                then: None,
                feet: self.bar_ground(),
                r: 0.0,
                clock: 0.0,
                sq: 0.0,
                sqv: 0.0,
                kids: vec![],
                kid_mode: KidMode::Wander,
                kid_mode_t: 0.0,
                kid_mode_n: 0,
                den: None,
                was_hovered: false,
                kid_count: 0,
                fade: 1.0,
                seed: hash01(s.session_seed as f32 * 1e-9) * 10.0,
                sig: None,
                render: None,
                shape_p: 2.0,
                tri: 0.0,
                wob: 0.0,
                squash: 0.0,
                rot: 0.0,
                eye: EyeCtl::new(hash01(s.session_seed as f32 * 1e-9) * 10.0),
                eyes_out: Eyes { gx: 0.0, gy: 0.0, open: 1.0, wide: false, tiny: false },
                act: None,
                picks: 0,
                recent: vec![],
                in_group: false,
                dx: 0.0,
                lift: 0.0,
                scale: 1.0,
                pose_squash: 0.0,
                pose_gaze: None,
                pose_open: None,
                pose_wide: false,
                props: vec![],
                extras: vec![],
                idle_left: 1.0,
                recent_quiet: vec![],
                sleep_t: 0.0,
                compact_t: 0.0,
                show: None,
                blend_from: [0.0, 0.0, 1.0, 0.0],
                blend_free: false,
                blend_t: BLEND_S,
                src: 0,
                free: false,
                last_status: None,
            });
        }
        let before = self.amoebas.len();
        // One sent off the bar fades out first, as when a session ends.
        self.amoebas.retain(|c| world.get(&c.id).is_some_and(|s| !s.hidden || c.fade > 0.0));
        // One less to draw is a change too, even if nobody is left.
        let removed = self.amoebas.len() != before;

        let (bar, floor, w_px) = (self.bar_ground(), self.floor(), self.w as f32);
        self.plan_group(world, dt);
        for i in 0..self.amoebas.len() {
            self.plan(i, world, dt);
        }
        // Only once everyone is there.
        let group_now = self.group.as_ref().filter(|g| g.gathering.is_none() && g.ending.is_none()).map(|g| (g.kind, g.t, g.seed, g.members.clone(), g.homes.clone()));
        let below_room = (self.h - self.cfg.bar_h).max(0) as f32;
        let hovered = self.hovered.clone();
        let pointer = self.pointer;
        let mut gone = vec![];
        let mut changed = removed;
        let cfg = &self.cfg;
        let only_show = self.only_show;

        for c in self.amoebas.iter_mut() {
            let Some(s) = world.sessions.iter_mut().find(|s| s.id == c.id) else { continue };

            // Waking up is startling.
            if c.last_status == Some(Status::Asleep) && s.status != Status::Asleep {
                c.eye.startle = 0.4;
                c.sqv -= 4.0;
            }
            if s.status != Status::Asleep {
                c.sleep_t = 0.0;
            }
            if !s.is_compacting() {
                c.compact_t = 0.0;
            }
            c.last_status = Some(s.status);

            // Shows: the session finished, or (if turned on) a prompt is waiting.
            // It waits until a trip is over, so the blob comes back to a place
            // that is its own. If there is new work by then, it is old news.
            if let Some(kind) = if c.trip.is_none() { s.fanfare.take() } else { None } {
                let stale = kind != Fanfare::Nag && s.status == Status::Working;
                if cfg.shows && !stale && c.show.is_none() && s.status != Status::Leaving && c.r > 0.0 {
                    c.picks += 1;
                    let pick = hash01(c.seed * 2.9 + c.picks as f32 * 1.13);
                    let show = match kind {
                        Fanfare::Finished => Show::Peek,
                        Fanfare::LongFinished if only_show.is_some() => only_show.unwrap_or(Show::Lap),
                        Fanfare::LongFinished => BIG_SHOWS[(pick * BIG_SHOWS.len() as f32) as usize % BIG_SHOWS.len()],
                        Fanfare::Nag => if pick < 0.6 { Show::Knock } else { Show::Lap },
                    };
                    let start = (c.x + c.dx, c.feet - c.lift - c.r * 0.86);
                    let end = (c.x, bar - cfg.r_bar * 0.86);
                    let mut name = s.name.clone();
                    name.make_ascii_uppercase();
                    let text = match kind {
                        Fanfare::Finished | Fanfare::LongFinished => format!("DONE: {name}"),
                        Fanfare::Nag => format!("WAITING: {name}"),
                    };
                    c.act = None;
                    c.then = None;
                    c.show = Some(ShowRun { kind: show, t: 0.0, start, end, text });
                }
            }

            c.feet = bar;
            if c.show.is_some() {
                // The show moves it.
            } else if s.status == Status::Leaving {
                c.fade -= dt / FADE_S;
                if c.fade <= 0.0 {
                    gone.push(c.id.clone());
                }
            } else if s.hidden {
                c.fade -= dt / FADE_S;
            } else if c.fade < 1.0 {
                // Called back while still fading.
                c.fade = (c.fade + dt / FADE_S).min(1.0);
            }

            // Full size for a show, shrinking again before it gets back.
            let big = c.show.as_ref().is_some_and(|sh| sh.t < sh.kind.duration() - 0.6);
            let target_r = if big { cfg.r_out } else { cfg.r_bar };
            if c.r == 0.0 {
                c.r = target_r;
            }
            c.r += (target_r - c.r) * (dt * 7.0).min(1.0);

            // Each tool call is a squish.
            if s.kicks > 0 {
                c.sqv += 3.2 * s.kicks.min(3) as f32;
                s.kicks = 0;
            }

            // Subagents: bud new ones, send finished ones home. `px` and `core`
            // are the parent's middle. Only budding off, coming back and
            // steering around it look at them.
            let unit = cfg.r_bar;
            let kr = unit * 0.48;
            let away = c.show.is_some();
            let (px, core) = (c.x + c.dx, c.lift + c.r * 0.86 - kr * 0.86);
            // They keep to what their parent has claimed.
            let den = c.den.unwrap_or(c.x);
            let (pen_lo, pen_hi) = (c.claim.0 + kr * 1.5, c.claim.1 - kr * 1.5);
            let in_pen = |x: f32| x.clamp(pen_lo, pen_hi.max(pen_lo));
            let roomy = den - c.claim.0 >= unit * KID_ACTS && c.claim.1 - den >= unit * KID_ACTS;
            // No budding halfway through a trip: it would be left behind.
            // Nor while it is away from its place for a group act.
            let can_bud = !away && !c.in_group && c.blend_t >= BLEND_S && (c.trip.is_none() || !c.kids.is_empty());
            let live: Vec<&String> = s.subagent_ids.iter().take(MAX_KIDS).collect();
            for id in &live {
                // While the parent is away at a show there is nothing to bud from.
                if can_bud && !c.kids.iter().any(|k| &&k.id == id) {
                    c.kid_count += 1;
                    let side = if c.kid_count % 2 == 0 { -1.0 } else { 1.0 };
                    c.kids.push(Kid {
                        id: (*id).clone(),
                        x: px,
                        lift: core,
                        r: 0.0,
                        phase: KidPhase::Emerge,
                        t: 0.0,
                        target: in_pen(px + side * unit * 2.3),
                        errands: 0,
                        hop: 0.0,
                        seed: hash01(c.kid_count as f32 + c.seed) * 100.0,
                    });
                }
            }
            // Now and then the subagents do something together.
            let ranks: Vec<Option<usize>> = {
                let mut n = 0;
                c.kids
                    .iter()
                    .map(|k| {
                        (k.phase == KidPhase::Wander && live.iter().any(|id| **id == k.id)).then(|| {
                            n += 1;
                            n - 1
                        })
                    })
                    .collect()
            };
            let n_wander = ranks.iter().flatten().count();
            let n_out = c.kids.iter().filter(|k| matches!(k.phase, KidPhase::Emerge | KidPhase::Wander) && live.iter().any(|id| **id == k.id)).count();
            c.kid_mode_t += dt;
            if n_out < 2 || away || !roomy {
                if c.kid_mode != KidMode::Wander {
                    c.kid_mode = KidMode::Wander;
                    c.kid_mode_t = 0.0;
                }
            } else if c.kid_mode_t > c.kid_mode.length() {
                c.kid_mode_n += 1;
                c.kid_mode_t = 0.0;
                c.kid_mode = if c.kid_mode != KidMode::Wander {
                    KidMode::Wander
                } else {
                    let mut modes = vec![KidMode::Leash, KidMode::Train, KidMode::Scatter];
                    if n_wander >= 3 {
                        modes.push(KidMode::Pyramid);
                    }
                    modes[(hash01(c.seed * 2.3 + c.kid_mode_n as f32 * 1.37) * modes.len() as f32) as usize % modes.len()]
                };
            }
            let (mode, mode_t) = (c.kid_mode, c.kid_mode_t);
            let mode_side = if hash01(c.seed + c.kid_mode_n as f32 * 0.71) < 0.5 { -1.0 } else { 1.0 };
            let mut gulps = 0;
            for (ki, k) in c.kids.iter_mut().enumerate() {
                let rank = ranks[ki];
                let alive = live.iter().any(|id| **id == k.id);
                if !alive && matches!(k.phase, KidPhase::Emerge | KidPhase::Wander) {
                    k.phase = KidPhase::Return;
                    k.t = 0.0;
                }
                if away {
                    // Never chase the parent out of the bar.
                    match k.phase {
                        KidPhase::Emerge => k.phase = KidPhase::Wander,
                        KidPhase::Leap { .. } => k.phase = KidPhase::Return,
                        _ => {}
                    }
                }
                k.t += dt;
                match k.phase {
                    KidPhase::Emerge => {
                        // Swell out of the side of the body and pinch off.
                        let u = smooth(k.t / EMERGE_S);
                        k.x = px + (k.target - px) * u;
                        k.lift = core * (1.0 - u);
                        k.r = kr * (0.5 + 0.5 * u);
                        if k.t >= EMERGE_S {
                            k.phase = KidPhase::Wander;
                            k.t = 0.0;
                        }
                    }
                    KidPhase::Wander | KidPhase::Return => {
                        k.r += (kr - k.r) * (dt * 5.0).min(1.0);
                        let returning = k.phase == KidPhase::Return;
                        let kw = kr * 2.3;
                        let mut perch = 0.0;
                        let mut pace = 0.7 + 0.6 * hash01(k.seed * 0.31);
                        let together = match (mode, rank) {
                            _ if returning => None,
                            (KidMode::Wander, _) | (_, None) => None,
                            (KidMode::Leash, Some(i)) => {
                                // The pack trots one way, then turns and trots back.
                                let side = if ((mode_t / 3.4) as i32) % 2 == 0 { mode_side } else { -mode_side };
                                pace = 1.0;
                                Some(side * (1.9 * unit + i as f32 * kw * 1.05))
                            }
                            (KidMode::Train, Some(i)) => {
                                // Nose to tail, back and forth, hopping right over the parent.
                                let lead = mode_side * (mode_t * 0.8 - 0.6).cos() * unit * 3.6;
                                pace = 1.0;
                                Some(lead - lead.signum() * i as f32 * kw * 1.1)
                            }
                            (KidMode::Scatter, Some(i)) => {
                                pace = 2.6;
                                let side = if i % 2 == 0 { mode_side } else { -mode_side };
                                Some(side * unit * (4.8 + (i / 2) as f32 * 0.7))
                            }
                            (KidMode::Pyramid, Some(i)) => {
                                let (col, row) = pyramid_slot(i, n_wander);
                                perch = row * kr * 1.7;
                                Some(mode_side * unit * 3.0 + col * kw)
                            }
                        };
                        if returning {
                            pace = 2.4;
                            k.target = if away { k.x } else { px };
                            if away {
                                // Wait here until the parent is back.
                                k.t = 0.0;
                            }
                        } else if let Some(g) = together {
                            k.target = in_pen(den + g);
                        } else {
                            // A new errand every few seconds, or sooner if the
                            // parent has wandered onto its spot.
                            let resting = (k.target - k.x).abs() <= 0.5;
                            let crowded = !away && resting && k.t > 0.6 && (k.x - px).abs() < unit * 1.4;
                            if crowded || k.t > 1.8 + 2.6 * hash01(k.seed + k.errands as f32 * 1.9) {
                                k.t = 0.0;
                                k.errands += 1;
                                let n = hash01(k.seed * 1.7 + k.errands as f32 * 3.1);
                                let mut to = den + (n * 2.0 - 1.0) * unit * KID_RANGE;
                                if !away && (to - px).abs() < unit * 2.2 {
                                    // Not in front of the parent's face.
                                    to = px + if to < px { -2.2 } else { 2.2 } * unit;
                                }
                                k.target = in_pen(to);
                            }
                        }
                        let d = k.target - k.x;
                        // Close enough to jump in, or it has been chasing too long.
                        if returning && !away && ((d.abs() < unit * 2.0 && k.t > 0.25) || k.t > 4.0) {
                            k.phase = KidPhase::Leap { from_x: k.x, from_lift: k.lift };
                            k.t = 0.0;
                        } else {
                            let mut to = perch;
                            if d.abs() > 0.5 {
                                k.x += d.signum() * d.abs().min(KID_SPEED * pace * dt);
                                k.hop += dt * 7.5 * pace.sqrt();
                                to = (k.hop * PI).sin().abs() * k.r * 0.7;
                                if mode == KidMode::Train && !returning {
                                    // Over the top of the parent, not through it.
                                    let u = ((k.x - px).abs() / (unit * 2.1)).min(1.0);
                                    to = to.max(unit * 2.0 * (1.0 - u * u));
                                }
                            }
                            // Climb and land at its own speed, never snapping.
                            let dl = to - k.lift;
                            k.lift += dl.clamp(-110.0 * dt, 220.0 * dt);
                        }
                    }
                    KidPhase::Leap { from_x, from_lift } => {
                        // Arc up and dive into the parent's middle.
                        let u = (k.t / LEAP_S).min(1.0);
                        k.x = from_x + (px - from_x) * u;
                        k.lift = from_lift + (core - from_lift) * u + unit * 1.6 * 4.0 * u * (1.0 - u);
                        if u > 0.6 {
                            k.r = kr * (1.0 - (u - 0.6) / 0.4 * 0.9);
                        }
                        if u >= 1.0 {
                            k.phase = KidPhase::Gone;
                            gulps += 1;
                        }
                    }
                    KidPhase::Gone => {}
                }
            }
            c.kids.retain(|k| k.phase != KidPhase::Gone);
            c.sqv += 3.0 * gulps as f32;

            // What it is up to right now: a show, a group act, a solo activity,
            // idling about, or sleep. Each source hands over smoothly to the next.
            let mut base = c.x;
            let base_ctx = Ctx {
                t: 0.0,
                dur: 1.0,
                r: c.r,
                cell: cfg.cell_bar as f32,
                home: base,
                ground: bar,
                bar_h: cfg.bar_h as f32,
                below: below_room,
                face: 1.0,
                seed: 0.0,
                body: colors(s).0,
            };
            let mut pose = Pose::default();
            let mut src: u64 = 1;
            let member = group_now.as_ref().and_then(|g| g.3.iter().position(|id| *id == c.id));
            c.in_group = false;
            if let Some(sh) = &mut c.show {
                sh.t += dt;
                let sctx = ShowCtx {
                    t: sh.t.min(sh.kind.duration()),
                    r: c.r,
                    cell: cfg.cell_out as f32,
                    start: sh.start,
                    end: sh.end,
                    w: w_px,
                    h: floor + 2.0,
                    floor: floor - c.r * 0.86,
                    seed: c.seed.fract(),
                    text: &sh.text,
                };
                pose = acts::show(sh.kind, &sctx);
                src = 3;
                if sh.t >= sh.kind.duration() {
                    // Back in the bar, always.
                    c.show = None;
                    base = c.x;
                }
            } else if let Some(tr) = &mut c.trip {
                // Once off, it always arrives, whatever happens to the session.
                tr.t += dt;
                let (kind, dist, to) = (tr.kind, tr.to - c.x, tr.to);
                src = 1_000_000 + tr.id as u64;
                if tr.t < kind.duration(dist) {
                    pose = travel::travel(kind, &Ctx { t: tr.t, seed: c.seed.fract(), ..base_ctx }, dist);
                } else {
                    c.trip = None;
                    // Its claim moves with it, in the same frame.
                    if let Some(l) = c.landing.take() {
                        c.claim = l;
                    }
                    // The same spot on the screen, measured from its new place.
                    c.x = to;
                    c.dx -= dist;
                    c.blend_from[0] -= dist;
                    base = to;
                }
            } else {
                match (member, &group_now) {
                    (Some(idx), Some((kind, gt, gseed, _, homes))) => {
                        c.in_group = true;
                        let face = if idx == 0 { 1.0 } else { -1.0 };
                        let ctx = Ctx { t: *gt, dur: kind.duration(), face, seed: *gseed, home: homes[idx], ..base_ctx };
                        pose = acts::group(*kind, &ctx, idx, homes);
                        pose.dx += homes[idx] - base;
                        src = 2;
                    }
                    _ if s.is_compacting() => {
                        c.compact_t += dt;
                        pose = acts::compact(&Ctx { t: c.compact_t, ..base_ctx });
                        src = 6;
                    }
                    _ if c.act.is_some() => {
                        if let Some(a) = &c.act {
                            let ctx = Ctx { t: a.t, dur: a.act.duration(), face: a.face, seed: a.seed, home: base, ..base_ctx };
                            pose = acts::solo(a.act, &ctx);
                            src = 1000 + a.id as u64;
                        }
                    }
                    _ if s.status == Status::Asleep => {
                        c.sleep_t += dt;
                        let ctx = Ctx { t: c.sleep_t, face: if c.seed.fract() < 0.5 { 1.0 } else { -1.0 }, ..base_ctx };
                        pose = acts::sleep(&ctx);
                        src = 5;
                    }
                    _ => {}
                }
            }

            let rest = match s.status {
                Status::Asleep => 0.85,
                Status::Error => 1.05,
                _ => 0.0,
            };
            let target_p = pose.p.unwrap_or(2.0);
            let target_tri = pose.tri.unwrap_or(0.0);
            let default_wob = if s.looks_busy() { 0.35 } else { 0.15 };
            let ease = |v: &mut f32, to: f32, rate: f32| *v += (to - *v) * (dt * rate).min(1.0);
            ease(&mut c.shape_p, target_p, 7.0);
            ease(&mut c.tri, target_tri, 6.0);
            ease(&mut c.wob, pose.wob.unwrap_or(default_wob), 4.0);
            let melt = if rest > c.squash { 3.0 } else { 9.0 };
            ease(&mut c.squash, rest, melt);
            if let Some(rot) = pose.rot {
                c.rot = rot;
            }
            // Where the pose puts it, relative to its spot. A free center (hanging,
            // flying) becomes an offset too, so every handoff can be blended.
            let (tdx, tlift, free) = match pose.center {
                Some((cx, cy)) => (cx - base, (c.feet - c.r * 0.86) - cy, true),
                None => (pose.dx, pose.lift, false),
            };
            if src != c.src {
                c.src = src;
                c.blend_from = [c.dx, c.lift, c.scale, c.pose_squash];
                c.blend_free = c.free;
                c.blend_t = 0.0;
            }
            c.blend_t += dt;
            let k = smooth(c.blend_t / BLEND_S);
            let mix = |a: f32, b: f32| a + (b - a) * k;
            c.dx = mix(c.blend_from[0], tdx);
            c.lift = mix(c.blend_from[1], tlift);
            c.scale = mix(c.blend_from[2], pose.scale);
            c.pose_squash = mix(c.blend_from[3], pose.squash);
            c.free = free || (k < 1.0 && c.blend_free);
            c.pose_gaze = pose.gaze;
            c.pose_open = pose.open;
            c.pose_wide = pose.wide;
            c.props = pose.props;
            c.extras = pose.extra;

            // Squash spring, a few substeps so big kicks stay stable.
            for _ in 0..4 {
                let h = dt / 4.0;
                let acc = -90.0 * c.sq - 9.0 * c.sqv;
                c.sqv += acc * h;
                c.sq += c.sqv * h;
            }
            c.sq = c.sq.clamp(-0.9, 1.4);

            // Eyes.
            let stumbling_now = s.stumble_until.is_some_and(|t| now < t);
            let eyes_shut = matches!(s.status, Status::Asleep | Status::Error | Status::Leaving);
            {
                let e = &mut c.eye;
                let rnd = |n: u32| hash01(c.seed * 7.13 + n as f32 * 0.731);
                e.squeeze -= dt;
                e.startle -= dt;
                if stumbling_now {
                    e.squeeze = e.squeeze.max(0.05);
                }
                let start_blink = |e: &mut EyeCtl, slow: bool| {
                    e.blink_t = 0.0;
                    e.slow = slow;
                };
                if e.blink_t >= 0.0 {
                    e.blink_t += dt;
                    if e.blink_t > e.blink_len() {
                        e.blink_t = -1.0;
                    }
                } else if !eyes_shut {
                    e.blink_in -= dt;
                    if e.blink_in <= 0.0 {
                        e.n += 1;
                        let calm = matches!(s.status, Status::Done | Status::Idle);
                        start_blink(e, calm);
                        let (lo, hi) = match s.status {
                            Status::Working => (2.0, 4.0),
                            Status::NeedsYou => (1.8, 3.2),
                            _ => (4.0, 7.0),
                        };
                        // About one blink in eight comes back as a double.
                        e.blink_in = if rnd(e.n * 3) < 0.125 { 0.3 } else { lo + (hi - lo) * rnd(e.n * 3 + 1) };
                    }
                }

                // Gaze: overrides first, then idle darts.
                let mut forced = None;
                if let Some((px, py)) = pointer {
                    let (dx, dy) = (px - (c.x + c.dx), py - (c.feet - c.lift - c.r));
                    let d = (dx * dx + dy * dy).sqrt().max(1.0);
                    if d < 260.0 {
                        forced = Some((dx / d * 1.4, (dy / d).clamp(-1.0, 1.0)));
                    }
                }
                if forced.is_none() {
                    forced = c.pose_gaze;
                }
                if forced.is_none() {
                    forced = c.kids.iter().find(|k| k.phase != KidPhase::Wander).map(|k| ((k.x - px).signum() * 1.4, 0.4));
                }
                if let Some((x, y)) = forced {
                    e.tx = x;
                    e.ty = y;
                } else if !eyes_shut {
                    e.dart_in -= dt;
                    if e.dart_in <= 0.0 {
                        e.n += 1;
                        let (nx, ny, wait) = {
                            let r = rnd(e.n * 5);
                            match s.status {
                                Status::Working => {
                                    let spots = [(-1.2, 0.0), (1.2, 0.0), (0.0, 0.0), (-1.0, 0.7), (1.0, 0.7), (0.0, -0.8)];
                                    let (x, y) = spots[(r * spots.len() as f32) as usize % spots.len()];
                                    (x, y, 0.6 + 1.2 * rnd(e.n * 5 + 1))
                                }
                                // Mostly looking up at you, with the odd glance away.
                                Status::NeedsYou => {
                                    let (x, y) = if r < 0.7 { (0.0, -0.8) } else { (if r < 0.85 { -1.2 } else { 1.2 }, 0.0) };
                                    (x, y, 1.4 + 1.6 * rnd(e.n * 5 + 2))
                                }
                                _ => {
                                    let (x, y) = if r < 0.6 { (0.0, 0.0) } else if r < 0.8 { (-1.0, 0.0) } else { (1.0, 0.0) };
                                    (x, y, 2.5 + 3.0 * rnd(e.n * 5 + 3))
                                }
                            }
                        };
                        // A big dart gets a blink with it.
                        if (nx - e.tx).abs() > 1.5 && e.blink_t < 0.0 {
                            start_blink(e, false);
                        }
                        e.tx = nx;
                        e.ty = ny;
                        e.dart_in = wait;
                    }
                }
                // Saccade: most of the way in one frame.
                let snap = (dt * 30.0).min(1.0);
                e.gx += (e.tx - e.gx) * snap;
                e.gy += (e.ty - e.gy) * snap;
                let open = if eyes_shut || e.squeeze > 0.0 {
                    0.0
                } else {
                    c.pose_open.map_or(e.openness(), |o| o.min(e.openness()))
                };
                let wide = e.startle > 0.0 || c.pose_wide;
                c.eyes_out = Eyes { gx: e.gx, gy: e.gy, open, wide, tiny: false };
            }

            let busy = s.looks_busy() || s.status == Status::NeedsYou;
            let settling = c.sq.abs() > 0.004 || c.sqv.abs() > 0.02 || (c.r - target_r).abs() > 0.1;
            let easing = (c.squash - rest).abs() > 0.01 || (c.shape_p - target_p).abs() > 0.05 || (c.tri - target_tri).abs() > 0.005;
            let acting = c.act.is_some() || c.in_group || c.show.is_some() || c.trip.is_some() || src == 5;
            let animating = busy || acting || c.blend_t < BLEND_S || !c.kids.is_empty() || settling || c.fade < 1.0 || easing;
            let speed = match s.status {
                _ if s.looks_busy() => 1.0,
                Status::NeedsYou => 0.7,
                _ if acting || !c.kids.is_empty() => 0.5,
                _ => 0.0,
            };
            c.clock += dt * speed;

            let is_hovered = hovered.as_deref() == Some(c.id.as_str());
            if is_hovered && !c.was_hovered {
                // Poked: a jiggle and a startled blink.
                c.sqv += 7.0;
                c.eye.startle = 0.35;
                changed = true;
            }
            c.was_hovered = is_hovered;
            let label = is_hovered.then(|| label_for(s, now));
            let at_home = c.show.is_none();
            let empty_slot = (!at_home && s.status != Status::Leaving).then_some(c.x.round() as i32);
            let eo = c.eyes_out;
            let sig = Sig {
                status: s.status,
                eyes: ((eo.gx * 2.0).round() as i8, (eo.gy * 2.0).round() as i8, (eo.open * 4.0).round() as i8, eo.wide),
                x: c.x.round() as i32,
                feet: c.feet.round() as i32,
                r: c.r.round() as i32,
                label: label.clone(),
                empty_slot,
            };
            if animating || c.sig.as_ref() != Some(&sig) || c.render.is_none() {
                changed = true;
                let stumbling = s.stumble_until.is_some_and(|t| now < t);
                c.render = Some(build(c, s, cfg, at_home, stumbling, label, empty_slot, w_px));
                c.sig = Some(sig);
            }
        }
        (changed, gone)
    }

    /// How long a frame lasts while something is moving. Things in the bar move
    /// a couple of pixels at a time. Shows cross the whole screen, briefly.
    pub fn frame(&self, fps: u32) -> Duration {
        let show = self.amoebas.iter().any(|c| c.show.is_some());
        Duration::from_millis(1000 / u64::from(if show { fps.max(30) } else { fps }))
    }

    pub fn pace(&self, world: &World) -> Pace {
        let mut wait: f32 = 3.0;
        for c in &self.amoebas {
            let Some(s) = world.get(&c.id) else { continue };
            let busy = s.looks_busy() || s.status == Status::NeedsYou;
            let settling = c.sq.abs() > 0.004 || c.sqv.abs() > 0.02;
            let rest = match s.status {
                Status::Asleep => 0.85,
                Status::Error => 1.05,
                _ => 0.0,
            };
            let easing = (c.squash - rest).abs() > 0.01 || (c.shape_p - 2.0).abs() > 0.05 || c.tri > 0.005;
            let e = &c.eye;
            let eyes_moving = e.blink_t >= 0.0 || e.squeeze > 0.0 || e.startle > 0.0 || (e.gx - e.tx).abs() > 0.05 || (e.gy - e.ty).abs() > 0.05;
            let acting = c.act.is_some()
                || c.in_group
                || c.show.is_some()
                || c.trip.is_some()
                || c.blend_t < BLEND_S
                || s.fanfare.is_some()
                || self.group.as_ref().is_some_and(|g| g.members.contains(&c.id));
            if busy || acting || !c.kids.is_empty() || settling || c.fade < 1.0 || s.kicks > 0 || easing || eyes_moving {
                return Pace::Fast;
            }
            match s.status {
                // Sleep breathes and its Z's drift, but slowly: a few frames a second.
                Status::Asleep => wait = wait.min(0.12),
                Status::Error => {}
                // Wake for the next blink, glance, wander or activity, and no sooner.
                _ => wait = wait.min(e.blink_in).min(e.dart_in).min(c.idle_left.max(0.0)),
            }
        }
        if self.group.is_none() {
            wait = wait.min(self.group_in.max(0.0));
        }
        Pace::Wait(wait.max(FRAME_MS as f32 / 1000.0))
    }

    /// Clickable areas: blobs and their labels. Everything else passes through.
    pub fn input_rects(&self) -> Vec<Rect> {
        let mut v = vec![];
        for r in self.amoebas.iter().filter_map(|c| c.render.as_ref()) {
            v.push(r.body);
            if let Some((_, l)) = &r.label {
                v.push(*l);
            }
        }
        v
    }

    pub fn hit(&self, x: f64, y: f64) -> Option<String> {
        self.amoebas.iter().rev().find_map(|c| {
            let r = c.render.as_ref()?;
            let on = r.body.contains(x, y) || r.label.as_ref().is_some_and(|(_, l)| l.contains(x, y));
            on.then(|| c.id.clone())
        })
    }

    /// Draw everything. Returns the logical rectangles touched, for damage tracking.
    pub fn draw(&self, p: &mut impl Paint) -> Vec<Rect> {
        let mut touched = vec![];
        let g = ((self.cfg.r_out / 13.0).round() as i32).max(2);
        // Bar blobs first, so anything out on the screen draws on top.
        let mut order: Vec<&Amoeba> = self.amoebas.iter().collect();
        order.sort_by(|a, b| a.r.total_cmp(&b.r));
        // Blobs doing something together share things, like a blanket, so they
        // are drawn in layers: what is behind any of them, all of them, and
        // what is in front. The order of the sessions must not matter.
        let place = |c: &Amoeba| self.group.as_ref().filter(|g| g.gathering.is_none())?.members.iter().position(|id| *id == c.id);
        let (mut crowd, alone): (Vec<&Amoeba>, Vec<&Amoeba>) = order.into_iter().partition(|c| place(c).is_some());
        crowd.sort_by_key(|c| place(c));
        self.draw_layers(p, &crowd, g, &mut touched);
        for c in alone {
            self.draw_layers(p, &[c], g, &mut touched);
        }
        touched
    }

    fn draw_layers(&self, p: &mut impl Paint, these: &[&Amoeba], g: i32, touched: &mut Vec<Rect>) {
        let these: Vec<&Render> = these.iter().filter_map(|c| c.render.as_ref()).collect();
        for r in &these {
            if let Some(sx) = r.empty_slot {
                // Three dots in its color where it lives.
                let y = (self.bar_ground() as i32 - 5).max(0);
                for k in -1..=1 {
                    p.rect(sx + k * 7 - 2, y - 2, 5, 5, INK);
                    p.rect(sx + k * 7 - 1, y - 1, 3, 3, r.fill);
                }
                touched.push(Rect { x: sx - 12, y: y - 3, w: 24, h: 7 });
            }
            for prop in r.props.iter().filter(|pr| !pr.front()) {
                draw_prop(p, prop, r.cell, touched);
            }
        }
        for r in &these {
            // Lowest first, so a kid on top of a pyramid is drawn over the ones under it.
            let mut loose: Vec<&Ball> = r.loose.iter().collect();
            loose.sort_by(|a, b| b.y.total_cmp(&a.y));
            for b in loose {
                let one = std::slice::from_ref(b);
                blob::draw(p, one, &r.kid_style);
                touched.push(Rect::from_bounds(blob::bounds(one, &r.kid_style)));
            }
            // The parent goes over them, so one walking past never hides its face.
            blob::draw(p, &r.balls, &r.style);
            touched.push(Rect::from_bounds(blob::bounds(&r.balls, &r.style)));
        }
        for r in &these {
            for prop in r.props.iter().filter(|pr| pr.front()) {
                draw_prop(p, prop, r.cell, touched);
            }
        }
        for r in &these {
            if let Some((lines, l)) = &r.label {
                p.rect(l.x, l.y, l.w, l.h, 0xEB1C1A22);
                // Color chip so the label matches its blob at a glance.
                p.rect(l.x, l.y, g, l.h, r.fill);
                for (k, line) in lines.iter().enumerate() {
                    let color = if k + 1 == lines.len() { r.light } else { PAPER };
                    text(p, line, l.x + 2 * g, l.y + g + k as i32 * 6 * g, g, color);
                }
                touched.push(*l);
            }
        }
    }
}

/// Turn a blob's state into balls, colors and boxes.
#[allow(clippy::too_many_arguments)]
fn build(
    c: &Amoeba,
    s: &Session,
    cfg: &Config,
    on_bar: bool,
    stumbling: bool,
    label: Option<Vec<String>>,
    empty_slot: Option<i32>,
    screen_w: f32,
) -> Render {
    let (fill, rim, light, _) = colors(s);
    let r = c.r * c.fade.max(0.0) * c.scale;
    let t = c.clock;
    let sd = c.seed;

    // Lobes drift around the edge at their own speeds and swell and shrink,
    // so the outline never repeats. `wob` sets how wild; `tri` adds a triangle.
    let lobes = [(2, 0.22, 1.1, 0.37), (3, 0.15, -1.6, 0.53), (5, 0.07, 2.8, 0.71)];
    let mut waves: Vec<Wave> = lobes
        .iter()
        .map(|&(k, a, w, nu)| Wave {
            k,
            amp: c.wob * a * (0.55 + 0.45 * (nu * t + sd * k as f32).sin()),
            phase: w * t + sd * (k as f32 + 1.0),
        })
        .collect();
    if c.tri > 0.01 {
        // Phase 0 points a vertex straight up; rotation spins it.
        waves.push(Wave { k: 3, amp: c.tri, phase: 0.0 });
    }
    if stumbling {
        waves.push(Wave { k: 7, amp: 0.12, phase: t * 40.0 });
    }

    // Squash: the move's pose, plus the spring, plus breathing while working.
    let breathe = if s.looks_busy() { 0.05 * (2.6 * t + sd).sin() } else { 0.0 };
    let q = c.squash + c.sq + breathe + c.pose_squash;
    let sy = (1.0 - 0.62 * q).clamp(0.3, 1.8);
    let sx = sy.powf(-0.75).min(2.4);
    let ground = c.feet;
    // Hanging from a rope or a bungee: a free center, nothing clipped.
    let mx = c.x + c.dx;
    let (my, clip) = if c.free { (ground - c.lift - c.r * 0.86, 1.0e7) } else { (ground - c.lift - r * sy * 0.86, ground) };
    let main = Ball {
        x: mx,
        y: my,
        r,
        sx,
        sy,
        p: c.shape_p,
        rot: c.rot,
        waves,
        pulse: s.looks_busy().then_some(t),
        eyes: Some(c.eyes_out),
    };

    let mut balls = vec![main];
    let mut loose = vec![];
    for k in &c.kids {
        let kr = k.r * c.fade.max(0.0);
        // Stretched in the air, squished on landing.
        let perched = c.kid_mode == KidMode::Pyramid && k.phase == KidPhase::Wander;
        let air = if perched { 0.0 } else { (k.lift / (kr * 0.7).max(0.1)).min(1.0) };
        let ksy = if matches!(k.phase, KidPhase::Wander | KidPhase::Return) { 0.92 + 0.25 * air } else { 1.0 };
        let mut kid = Ball::round(k.x, ground - kr * ksy * 0.86 - k.lift, kr);
        kid.sx = 1.0 / ksy.sqrt();
        kid.sy = ksy;
        kid.waves = vec![
            Wave { k: 2, amp: 0.08, phase: k.seed + k.t * 2.1 },
            Wave { k: 3, amp: 0.05, phase: k.seed * 0.7 - k.t * 2.9 },
        ];
        // Each subagent pulses on its own beat.
        kid.pulse = Some(k.t * 0.9 + k.seed);
        // Tiny eyes once a subagent is big enough to hold them. They look
        // where it is going, or home when it is coming back, and blink.
        if kr >= cfg.cell_bar as f32 * 3.0 {
            let heading = match k.phase {
                KidPhase::Leap { .. } => (mx - k.x).signum(),
                _ if (k.target - k.x).abs() < 0.5 => 0.0,
                _ => (k.target - k.x).signum(),
            };
            let blink = (k.t * 0.9 + k.seed).rem_euclid(3.3) < 0.13;
            let scared = c.kid_mode == KidMode::Scatter && k.phase == KidPhase::Wander;
            kid.eyes = Some(Eyes { gx: heading, gy: 0.0, open: if blink && !scared { 0.0 } else { 1.0 }, wide: scared, tiny: true });
        }
        // Part of the parent only while budding off or diving back in.
        if matches!(k.phase, KidPhase::Emerge | KidPhase::Leap { .. }) {
            balls.push(kid);
        } else {
            loose.push(kid);
        }
    }
    // Bits of itself an activity calls for: a twin, a stretchy arm, a tiny blob.
    let home = c.x;
    for (i, e) in c.extras.iter().enumerate() {
        let er = c.r * e.r * c.fade.max(0.0);
        if er < 0.5 {
            continue;
        }
        let mut b = Ball::round(home + e.dx, ground - e.up, er);
        b.waves = vec![Wave { k: 2, amp: 0.1, phase: sd + t * 1.7 + i as f32 }];
        b.pulse = s.looks_busy().then_some(t + 0.3 * i as f32);
        if let Some((gx, gy)) = e.eyes {
            let blink = (t * 0.8 + sd + i as f32).rem_euclid(3.1) < 0.12;
            b.eyes = Some(Eyes { gx, gy, open: if blink { 0.0 } else { 1.0 }, wide: false, tiny: e.r < 0.55 });
        }
        balls.push(b);
    }

    let blink = (t * 3.0) as i64 % 2 == 0;
    let outline = match s.status {
        Status::NeedsYou => blink.then_some(GREEN),
        _ if s.is_compacting() => None,
        Status::Done => Some(GREEN),
        // Only if it finished something before it fell asleep.
        Status::Asleep => s.finished.then_some(GREEN),
        Status::Error => Some(RED),
        _ => None,
    };
    let style = Style {
        fill,
        rim,
        light,
        outline,
        cell: if on_bar { cfg.cell_bar } else { cfg.cell_out },
        ground: clip,
    };
    // Always bar-sized, and never the parent's status: they are still working.
    let kid_style = Style { fill, rim, light, outline: None, cell: cfg.cell_bar, ground };

    let body = Rect::from_bounds((mx - r * 1.5, my - r * 1.6, mx + r * 1.5, my + r * 0.95));
    let g = ((cfg.r_out / 13.0).round() as i32).max(2);
    let label = label.map(|lines| {
        let chars = lines.iter().map(|l| l.len()).max().unwrap_or(1) as i32;
        let lw = chars * 4 * g + 3 * g;
        let lh = lines.len() as i32 * 6 * g + g;
        let lx = (mx as i32 - lw / 2).clamp(0, (screen_w as i32 - lw).max(0));
        let ly = if on_bar {
            cfg.bar_h + g * 2
        } else {
            (ground - r * 2.4) as i32 - lh - g * 2
        };
        (lines, Rect { x: lx, y: ly.max(0), w: lw, h: lh })
    });
    let prop_cell = if c.show.is_some() { cfg.cell_out } else { cfg.cell_bar };
    // It drops what it was holding as it evaporates.
    let mut props = if c.fade > 0.6 { c.props.clone() } else { vec![] };
    if c.kid_mode == KidMode::Leash {
        for k in c.kids.iter().filter(|k| k.phase == KidPhase::Wander) {
            let kx = k.x;
            let ky = ground - k.lift - k.r * 1.2;
            let hand = (mx + (k.x - mx).signum() * r * 0.8, my - r * 0.1);
            // A little slack: the leash sags through its middle.
            let mid = ((hand.0 + kx) / 2.0, (hand.1 + ky) / 2.0 + r * 0.25);
            props.push(Prop::Line { a: hand, b: mid, color: acts::VIOLET, front: false });
            props.push(Prop::Line { a: mid, b: (kx, ky), color: acts::VIOLET, front: false });
        }
    }
    Render { balls, loose, style, kid_style, body, label, empty_slot, fill, light, props, cell: prop_cell }
}

/// Project, what you asked it, and how long it has been in this state.
fn label_for(s: &Session, now: Instant) -> Vec<String> {
    let mut name: String = s.name.chars().take(24).collect();
    name.make_ascii_uppercase();
    let mut status = if s.is_compacting() { "COMPACTING" } else { s.status.word() }.to_string();
    match s.status {
        _ if s.is_compacting() => {}
        Status::Idle | Status::NeedsYou | Status::Done | Status::Asleep | Status::Error => {
            status.push(' ');
            status.push_str(&short_duration(now.duration_since(s.since)));
        }
        _ => {}
    }
    if !s.subagent_ids.is_empty() {
        status.push_str(&format!(" +{} AGENTS", s.subagent_ids.len()));
    }
    let mut v = vec![name];
    if !s.named.is_empty() {
        v.push(s.named.clone());
    } else if !s.title.is_empty() {
        v.push(s.title.clone());
    }
    v.push(status);
    v
}

/// Draw a prop on the blob pixel grid, and note where it went.
fn draw_prop(p: &mut impl Paint, prop: &Prop, cell: i32, touched: &mut Vec<Rect>) {
    let cf = cell as f32;
    match prop {
        Prop::Spr { s, x, y, flip, tint, .. } => {
            let (w, h) = (s[0].len() as i32, s.len() as i32);
            let col0 = (x / cf - w as f32 / 2.0).round() as i32;
            let row0 = (y / cf).round() as i32 - h;
            for (ri, row) in s.iter().enumerate() {
                for (ci, ch) in row.bytes().enumerate() {
                    let col = if *flip { w - 1 - ci as i32 } else { ci as i32 };
                    if let Some(color) = Prop::color_of(ch, *tint) {
                        p.rect((col0 + col) * cell, (row0 + ri as i32) * cell, cell, cell, color);
                    }
                }
            }
            touched.push(Rect { x: col0 * cell, y: row0 * cell, w: w * cell, h: h * cell });
        }
        Prop::Line { a, b, color, .. } => {
            // Bresenham on the cell grid: rotated tools come out properly pixelated.
            let (mut x0, mut y0) = ((a.0 / cf).floor() as i32, (a.1 / cf).floor() as i32);
            let (x1, y1) = ((b.0 / cf).floor() as i32, (b.1 / cf).floor() as i32);
            let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
            let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
            let mut err = dx + dy;
            for _ in 0..4000 {
                p.rect(x0 * cell, y0 * cell, cell, cell, *color);
                if x0 == x1 && y0 == y1 {
                    break;
                }
                let e2 = 2 * err;
                if e2 >= dy {
                    err += dy;
                    x0 += sx;
                }
                if e2 <= dx {
                    err += dx;
                    y0 += sy;
                }
            }
            let (lx, ly) = ((a.0.min(b.0) / cf).floor() as i32, (a.1.min(b.1) / cf).floor() as i32);
            let (hx, hy) = ((a.0.max(b.0) / cf).floor() as i32, (a.1.max(b.1) / cf).floor() as i32);
            touched.push(Rect { x: lx * cell, y: ly * cell, w: (hx - lx + 1) * cell, h: (hy - ly + 1) * cell });
        }
        Prop::Dot { x, y, color, .. } => {
            let (cx, cy) = ((x / cf).floor() as i32, (y / cf).floor() as i32);
            p.rect(cx * cell, cy * cell, cell, cell, *color);
            touched.push(Rect { x: cx * cell, y: cy * cell, w: cell, h: cell });
        }
        Prop::Disk { x, y, r, flat, color, .. } => {
            // A filled circle on the cell grid, squashed flat from the bottom.
            let (r, flat) = (r.max(0.0), flat.clamp(0.05, 2.0));
            let ry = r * flat;
            let (c0, c1) = (((x - r) / cf).floor() as i32, ((x + r) / cf).ceil() as i32);
            let (r0, r1) = (((y - ry) / cf).floor() as i32, ((y + ry) / cf).ceil() as i32);
            if r < cf * 0.5 {
                let (cx, cy) = ((x / cf).floor() as i32, (y / cf).floor() as i32);
                p.rect(cx * cell, cy * cell, cell, cell, *color);
                touched.push(Rect { x: cx * cell, y: cy * cell, w: cell, h: cell });
                return;
            }
            for row in r0..=r1 {
                for col in c0..=c1 {
                    let (px, py) = ((col as f32 + 0.5) * cf - x, ((row as f32 + 0.5) * cf - y) / flat);
                    if px * px + py * py <= r * r {
                        p.rect(col * cell, row * cell, cell, cell, *color);
                    }
                }
            }
            touched.push(Rect { x: c0 * cell, y: r0 * cell, w: (c1 - c0 + 1) * cell, h: (r1 - r0 + 1) * cell });
        }
        Prop::Label { text: t, x, y, fg, bg, .. } => {
            let g = cell;
            let w = t.len() as i32 * 4 * g + 3 * g;
            let h = 7 * g;
            let (lx, ly) = (*x as i32 - w / 2, *y as i32 - h / 2);
            p.rect(lx - g, ly - g, w + 2 * g, h + 2 * g, INK);
            p.rect(lx, ly, w, h, *bg);
            text(p, t, lx + 2 * g, ly + g, g, *fg);
            touched.push(Rect { x: lx - g, y: ly - g, w: w + 2 * g, h: h + 2 * g });
        }
    }
}

pub fn text(p: &mut impl Paint, s: &str, x: i32, y: i32, g: i32, argb: u32) {
    for (i, ch) in s.chars().enumerate() {
        let rows = font::glyph(ch);
        for (r, bits) in rows.iter().enumerate() {
            for b in 0..3 {
                if bits & (4 >> b) != 0 {
                    p.rect(x + (i as i32 * 4 + b) * g, y + r as i32 * g, g, g, argb);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The panel this was measured on: workspaces, clock, system icons.
    const ITEMS: [Span; 3] = [(16.0, 305.0), (897.0, 1023.0), (1776.0, 1904.0)];

    fn scene() -> Scene {
        let mut s = Scene::new(Config { bar_h: 32, cell_bar: 2, cell_out: 3, free: vec![(0.18, 0.445), (0.555, 0.91)], packed: false, r_bar: 9.0, r_out: 26.0, social: NEVER, big: 0.0, shows: true });
        s.w = 1920;
        s.h = 1080;
        s
    }

    fn run(sc: &mut Scene, w: &mut World, secs: f32) {
        let now = Instant::now();
        for _ in 0..(secs / 0.033) as usize {
            sc.step(w, now, 0.033);
        }
    }

    fn ev(name: &str, extra: serde_json::Value) -> serde_json::Value {
        let mut v = json!({"session_id": "a", "cwd": "/p/x", "hook_event_name": name});
        v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        v
    }

    #[test]
    fn only_shows_leave_the_bar() {
        // Prompts, errors and old finished sessions are never out of the bar.
        for event in ["PermissionRequest", "StopFailure", "SessionStart"] {
            let (mut sc, mut w) = (scene(), World::default());
            let t = Instant::now();
            w.apply(&ev(event, json!({})), t);
            for i in 0..300 {
                let later = t + std::time::Duration::from_secs(i);
                w.tick(later);
                sc.step(&mut w, later, 0.033);
                assert!(sc.amoebas[0].show.is_none() && sc.amoebas[0].feet <= 32.0, "{event}");
            }
        }
    }

    #[test]
    fn every_finish_is_brief_and_ends_in_the_bar() {
        for (secs, most) in [(5, 2.7), (600, 6.1)] {
            let (mut sc, mut w) = (scene(), World::default());
            let t = Instant::now();
            w.apply(&ev("UserPromptSubmit", json!({})), t);
            run(&mut sc, &mut w, 1.0);
            w.apply(&ev("Stop", json!({})), t + std::time::Duration::from_secs(secs));
            // Not until it has got where it was going.
            while sc.amoebas[0].trip.is_some() {
                sc.step(&mut w, t, 0.033);
            }
            run(&mut sc, &mut w, 0.1);
            let sh = sc.amoebas[0].show.as_ref().expect("a show started");
            assert_eq!(sh.kind == Show::Peek, secs < 120);
            run(&mut sc, &mut w, most);
            let c = &sc.amoebas[0];
            assert!(c.show.is_none(), "still out after {most} s");
            assert!(c.feet <= 32.0 && (c.r - sc.cfg.r_bar).abs() < 1.0, "small and in the bar, r={}", c.r);
            // It stays there from then on.
            for _ in 0..600 {
                sc.step(&mut w, t, 0.033);
                assert!(sc.amoebas[0].show.is_none());
            }
        }
    }

    #[test]
    fn subagents_do_not_move_with_their_parent() {
        // Two identical scenes, but in one the parent is thrown around.
        let t = Instant::now();
        let make = || {
            let (mut sc, mut w) = (scene(), World::default());
            w.apply(&ev("UserPromptSubmit", json!({})), t);
            w.apply(&ev("SubagentStart", json!({"agent_id": "k1"})), t);
            run(&mut sc, &mut w, 1.5);
            assert_eq!(sc.amoebas[0].kids[0].phase, KidPhase::Wander);
            // Far enough away that it has no reason to step aside.
            sc.amoebas[0].kids[0].target = sc.amoebas[0].kids[0].x;
            sc.amoebas[0].kids[0].t = 0.0;
            (sc, w)
        };
        let ((mut a, mut wa), (mut b, mut wb)) = (make(), make());
        for i in 0..15 {
            b.amoebas[0].x += 3.0 * if a.amoebas[0].kids[0].x > a.amoebas[0].x { -1.0 } else { 1.0 };
            b.amoebas[0].blend_from[1] = 40.0 * (i % 2) as f32;
            b.amoebas[0].r = 26.0;
            a.step(&mut wa, t, 0.033);
            b.step(&mut wb, t, 0.033);
            let (ka, kb) = (&a.amoebas[0].kids[0], &b.amoebas[0].kids[0]);
            assert_eq!((ka.x, ka.lift, ka.r), (kb.x, kb.lift, kb.r), "frame {i}");
        }
    }

    #[test]
    fn subagents_stay_in_the_bar_during_a_show() {
        for kind in BIG_SHOWS.iter().copied().chain([Show::Peek]) {
            let (mut sc, mut w) = (scene(), World::default());
            let t = Instant::now();
            w.apply(&ev("UserPromptSubmit", json!({})), t);
            for id in ["k1", "k2", "k3"] {
                w.apply(&ev("SubagentStart", json!({"agent_id": id})), t);
            }
            // One mid-bud and then one finishing while the parent is away.
            run(&mut sc, &mut w, 0.5);
            sc.force_show("a", kind, "DONE: X");
            run(&mut sc, &mut w, 0.5);
            w.apply(&ev("SubagentStop", json!({"agent_id": "k1"})), t);
            let mut last: Vec<(f32, f32)> = vec![];
            while sc.amoebas[0].show.is_some() {
                sc.step(&mut w, t, 0.033);
                let c = &sc.amoebas[0];
                if c.show.is_none() {
                    break;
                }
                assert_eq!(c.kids.len(), 3, "{kind:?}: waits for the parent to come back");
                let now: Vec<(f32, f32)> = c.kids.iter().map(|k| (k.x, k.lift)).collect();
                for (k, (x, lift)) in now.iter().enumerate() {
                    assert!((x - c.x).abs() < sc.cfg.r_bar * 8.0 && *lift < 32.0, "{kind:?}: kid {k} at {x},{lift}");
                    if let Some((lx, ll)) = last.get(k) {
                        assert!((x - lx).abs() < 6.0 && (lift - ll).abs() < 8.0, "{kind:?}: kid {k} jumped");
                    }
                }
                last = now;
            }
            run(&mut sc, &mut w, 8.0);
            assert_eq!(sc.amoebas[0].kids.len(), 2, "{kind:?}: then leaps in");
        }
    }

    /// Red and green are for status, whatever the project or sibling.
    #[test]
    fn project_colors_keep_clear_of_red_and_green() {
        let t = Instant::now();
        let mut w = World::default();
        for k in 0..400 {
            for n in 0..3 {
                let mut e = ev("UserPromptSubmit", json!({}));
                e["session_id"] = json!(format!("{k}-{n}"));
                e["cwd"] = json!(format!("/p/{k}"));
                w.apply(&e, t);
            }
        }
        for s in &w.sessions {
            let hue = colors(s).3;
            assert!((15.0..=65.0).contains(&hue) || (165.0..=345.0).contains(&hue), "{} {}: {hue}", s.cwd, s.variant);
        }
    }

    /// Working and compacting have the wave, finished is green, and waiting
    /// with nothing finished is neither.
    #[test]
    fn each_state_looks_like_itself() {
        let t = Instant::now();
        let look = |events: &[(&str, serde_json::Value)], sleep: bool| {
            let (mut sc, mut w) = (scene(), World::default());
            sc.cfg.shows = false;
            for (name, extra) in events {
                w.apply(&ev(name, extra.clone()), t);
            }
            if sleep {
                w.tick(t + crate::state::DEFAULT_SLEEP);
            }
            run(&mut sc, &mut w, 1.0);
            let r = sc.amoebas[0].render.as_ref().unwrap();
            (r.balls[0].pulse.is_some(), r.style.outline)
        };
        let new = ("SessionStart", json!({"source": "startup"}));
        let prompt = ("UserPromptSubmit", json!({}));
        let stop = ("Stop", json!({}));
        let compact = ("PreCompact", json!({"trigger": "manual"}));
        let is = |events: &[(&str, serde_json::Value)], sleep, want| assert_eq!(look(events, sleep), want, "{events:?} asleep={sleep}");
        is(&[new.clone()], false, (false, None));
        is(&[new.clone()], true, (false, None));
        is(&[prompt.clone()], false, (true, None));
        is(&[prompt.clone(), stop.clone()], false, (false, Some(GREEN)));
        is(&[prompt.clone(), stop.clone()], true, (false, Some(GREEN)));
        is(&[prompt.clone(), stop, compact.clone()], false, (true, None));
        is(&[new, compact], false, (true, None));
        is(&[prompt, ("StopFailure", json!({}))], false, (false, Some(RED)));
    }

    #[test]
    fn compacting_stays_in_its_place_and_lets_go_smoothly() {
        let (mut sc, mut w) = (scene(), World::default());
        let t = Instant::now();
        w.apply(&ev("UserPromptSubmit", json!({})), t);
        run(&mut sc, &mut w, 1.0);
        while sc.amoebas[0].trip.is_some() {
            sc.step(&mut w, t, 0.033);
        }
        w.apply(&ev("PreCompact", json!({"trigger": "auto"})), t);
        run(&mut sc, &mut w, 1.0);
        for _ in 0..900 {
            sc.step(&mut w, t, 0.033);
            let c = &sc.amoebas[0];
            assert!(c.trip.is_none() && c.act.is_none() && !c.props.is_empty());
            let pose = Pose { scale: c.scale, squash: c.pose_squash, props: c.props.clone(), ..Pose::default() };
            let (a, b) = space::pose_span(&pose, &sc.ctx_at(c.x, 1.0, 0.0)).unwrap();
            assert!(a >= c.claim.0 - 0.5 && b <= c.claim.1 + 0.5, "{a}..{b} outside {:?}", c.claim);
        }
        assert!(sc.amoebas[0].scale < 0.8, "squeezed smaller");
        let mut last = sc.amoebas[0].scale;
        w.apply(&ev("PostCompact", json!({"trigger": "auto"})), t);
        for _ in 0..15 {
            sc.step(&mut w, t, 0.033);
            assert!((sc.amoebas[0].scale - last).abs() < 0.12, "snapped back");
            last = sc.amoebas[0].scale;
        }
    }

    #[test]
    fn shows_are_smoother_than_the_bar() {
        let (mut sc, mut w) = (scene(), World::default());
        w.apply(&ev("UserPromptSubmit", json!({})), Instant::now());
        run(&mut sc, &mut w, 0.5);
        assert_eq!(sc.frame(20).as_millis(), 50);
        sc.force_show("a", Show::Peek, "DONE");
        assert_eq!(sc.frame(20).as_millis(), 33);
        assert_eq!(sc.frame(60).as_millis(), 16);
    }

    #[test]
    fn subagents_are_not_green() {
        let (mut sc, mut w) = (scene(), World::default());
        let t = Instant::now();
        w.apply(&ev("UserPromptSubmit", json!({})), t);
        w.apply(&ev("SubagentStart", json!({"agent_id": "k1"})), t);
        run(&mut sc, &mut w, 2.0);
        w.sessions[0].status = Status::Done;
        run(&mut sc, &mut w, 0.2);
        let r = sc.amoebas[0].render.as_ref().unwrap();
        assert_eq!((r.style.outline, r.kid_style.outline), (Some(GREEN), None));
    }

    #[test]
    fn subagents_bud_wander_and_are_reabsorbed() {
        let (mut sc, mut w) = (scene(), World::default());
        let t = Instant::now();
        w.apply(&ev("UserPromptSubmit", json!({})), t);
        w.apply(&ev("SubagentStart", json!({"agent_id": "k1"})), t);
        w.apply(&ev("SubagentStart", json!({"agent_id": "k2"})), t);
        run(&mut sc, &mut w, 3.0);
        let c = &sc.amoebas[0];
        assert_eq!(c.kids.len(), 2);
        assert!(c.kids.iter().all(|k| k.phase == KidPhase::Wander));
        let r = c.render.as_ref().unwrap();
        // It may have grown an arm or two for whatever it is doing.
        let arms = c.extras.iter().filter(|e| c.r * e.r * c.fade >= 0.5).count();
        assert_eq!((r.balls.len() - arms, r.loose.len()), (1, 2), "a body, and two subagents on their own");

        // The subagent finishing does not make it vanish: it walks back first.
        w.apply(&ev("SubagentStop", json!({"agent_id": "k1"})), t);
        run(&mut sc, &mut w, 0.1);
        assert_eq!(sc.amoebas[0].kids.len(), 2);
        assert!(sc.amoebas[0].kids.iter().any(|k| k.phase == KidPhase::Return));
        run(&mut sc, &mut w, 6.0);
        assert_eq!(sc.amoebas[0].kids.len(), 1, "absorbed after returning");
        assert_eq!(sc.amoebas[0].kids[0].id, "k2");
    }

    /// The last blob to go takes everything it drew with it, whatever it was
    /// in the middle of. Seen for real: a balloon left on an empty desktop.
    #[test]
    fn nothing_is_left_behind_when_the_last_session_ends() {
        for &kind in travel::ALONG.iter().chain(travel::ACROSS).chain(travel::OVER) {
            let (mut sc, mut w) = (scene(), World::default());
            let t = Instant::now();
            w.apply(&ev("UserPromptSubmit", json!({})), t);
            run(&mut sc, &mut w, 0.5);
            let to = sc.amoebas[0].x + 190.0;
            sc.force_trip("a", kind, to);
            run(&mut sc, &mut w, 1.2);
            w.apply(&ev("SessionEnd", json!({})), t);
            // Exactly what the app does: draw only when something changed.
            let mut on_screen = true;
            for _ in 0..90 {
                let (changed, gone) = sc.step(&mut w, t, 0.033);
                let any = !gone.is_empty();
                gone.iter().for_each(|id| w.remove(id));
                if changed || any {
                    on_screen = sc.amoebas.iter().any(|c| c.render.is_some());
                }
            }
            assert!(!on_screen, "{kind:?} left something on the screen");
        }
    }

    #[test]
    fn leaving_evaporates() {
        let (mut sc, mut w) = (scene(), World::default());
        let t = Instant::now();
        w.apply(&ev("UserPromptSubmit", json!({})), t);
        run(&mut sc, &mut w, 0.2);
        w.apply(&ev("SessionEnd", json!({})), t);
        let mut gone = false;
        for _ in 0..60 {
            gone |= !sc.step(&mut w, t, 0.033).1.is_empty();
        }
        assert!(gone);
    }

    /// Sent off the bar: it fades out but its session is kept, and it fades
    /// back in when called back.
    #[test]
    fn sent_away_fades_and_returns() {
        let (mut sc, mut w) = (scene(), World::default());
        let t = Instant::now();
        w.apply(&ev("SessionStart", json!({"source": "startup"})), t);
        run(&mut sc, &mut w, 0.5);
        assert!(w.dismiss("a"));
        let mut faded = false;
        for _ in 0..60 {
            let (_, gone) = sc.step(&mut w, t, 0.033);
            assert!(gone.is_empty(), "the session is kept");
            if sc.amoebas.is_empty() {
                faded = true;
                break;
            }
            assert!(sc.amoebas[0].fade < 1.0);
        }
        assert!(faded && w.get("a").is_some());
        let (changed, _) = sc.step(&mut w, t, 0.033);
        assert!(!changed, "nothing left to draw");
        w.apply(&ev("UserPromptSubmit", json!({})), t);
        run(&mut sc, &mut w, 0.2);
        assert!(sc.amoebas.len() == 1 && sc.amoebas[0].fade == 1.0);
    }

    #[test]
    fn sleep_is_slow_and_errors_are_still() {
        let (mut sc, mut w) = (scene(), World::default());
        let t = Instant::now();
        w.apply(&ev("SessionStart", json!({"source": "startup"})), t);
        w.sessions[0].status = Status::Asleep;
        run(&mut sc, &mut w, 3.0);
        match sc.pace(&w) {
            Pace::Wait(s) => assert!(s >= 0.1, "sleep redraws a few times a second, not 30"),
            Pace::Fast => panic!("sleep should not run at full frame rate"),
        }
        w.sessions[0].status = Status::Error;
        run(&mut sc, &mut w, 3.0);
        let (changed, _) = sc.step(&mut w, t, 0.033);
        assert!(!changed, "an errored blob costs nothing");
    }

    /// Several busy sessions, with everything that can happen to them
    /// happening, checked every frame.
    #[test]
    fn nobody_is_ever_drawn_over_anybody() {
        let (mut sc, mut w) = (scene(), World::default());
        sc.items = ITEMS.to_vec();
        sc.cfg.social = 12.0;
        sc.group_in = 3.0;
        let t0 = Instant::now();
        let ids = ["a", "b", "c", "d", "e", "f"];
        let send = |w: &mut World, id: &str, name: &str, extra: serde_json::Value, t: Instant| {
            let mut e = ev(name, extra);
            e["session_id"] = json!(id);
            e["cwd"] = json!(format!("/p/{id}"));
            w.apply(&e, t);
        };
        for id in ids {
            send(&mut w, id, "UserPromptSubmit", json!({}), t0);
        }
        let mut groups = 0;
        let mut trips = std::collections::HashSet::new();
        let mut at_items = std::collections::HashSet::new();
        for frame in 0..(1800.0 / 0.033) as usize {
            let now = t0 + std::time::Duration::from_millis(frame as u64 * 33);
            let id = ids[(frame / 211) % ids.len()];
            // Hectic for twenty minutes, with nobody taking turns. Then all the subagents finish, so that
            // everyone is free to meet up.
            if frame == 36_000 {
                for id in ids {
                    for k in ["k0", "k1"] {
                        send(&mut w, id, "SubagentStop", json!({"agent_id": k}), now);
                    }
                    send(&mut w, id, "UserPromptSubmit", json!({}), now);
                }
            }
            if frame % 211 == 0 && frame < 36_000 {
                match (frame / 211) % 7 {
                    0 => send(&mut w, id, "PermissionRequest", json!({}), now),
                    1 => send(&mut w, id, "PostToolUse", json!({}), now),
                    2 | 3 => send(&mut w, id, "SubagentStart", json!({"agent_id": format!("k{}", frame % 2)}), now),
                    4 => send(&mut w, id, "Stop", json!({}), now),
                    5 => send(&mut w, id, "UserPromptSubmit", json!({}), now),
                    _ => {
                        send(&mut w, id, "SubagentStop", json!({"agent_id": "k0"}), now);
                        send(&mut w, id, "SubagentStop", json!({"agent_id": "k1"}), now);
                    }
                }
            }
            w.tick(now);
            sc.step(&mut w, now, 0.033);
            if let Some(g) = sc.group.as_ref().filter(|g| g.gathering.is_none()) {
                groups += (g.t <= 0.034) as usize;
            }
            for c in &sc.amoebas {
                trips.extend(c.trip.as_ref().map(|t| format!("{:?}", t.kind)));
                if let Some(a) = c.act.filter(|a| a.act.at_item()) {
                    at_items.insert(a.act.name());
                    let near = if a.face > 0.0 { a.span.1 } else { a.span.0 };
                    let touching = ITEMS.iter().any(|i| (near - if a.face > 0.0 { i.0 } else { i.1 }).abs() <= EDGE + 0.6);
                    assert!(touching, "{} at {near} is not beside anything", a.act.name());
                }
                let what = || format!("frame {frame}: {} act {:?} trip {:?} at {} claim {:?}", c.id, c.act.map(|a| a.act), c.trip.as_ref().map(|t| t.kind), c.x, c.claim);
                // Nobody else's claim touches this one.
                for mine in std::iter::once(c.claim).chain(c.landing) {
                    for o in sc.amoebas.iter().filter(|o| o.id != c.id) {
                        for theirs in std::iter::once(o.claim).chain(o.landing) {
                            assert!(!overlaps(mine, theirs), "{} overlaps {} {theirs:?}", what(), o.id);
                        }
                    }
                }
                // And everything it draws stays inside, except during shows
                // (screen-wide), group acts (inside the group's own claim),
                // and while flying or tunnelling past others.
                for k in &c.kids {
                    assert!(k.x >= c.claim.0 - 1.0 && k.x <= c.claim.1 + 1.0, "{}: kid at {}", what(), k.x);
                }
                if c.show.is_some() || c.trip.as_ref().is_some_and(|t| t.kind.is_over()) {
                    continue;
                }
                let span = match &sc.group {
                    // Including the moment it takes to get back from one.
                    Some(g) if c.in_group || c.blend_t < BLEND_S => hull(g.span, c.claim),
                    _ => c.claim,
                };
                let middle = c.x + c.dx;
                let half = c.r * c.scale * 0.9;
                assert!(c.scale < 0.05 || (middle - half >= span.0 - 1.5 && middle + half <= span.1 + 1.5), "{}: body at {middle}, span {span:?}", what());
                let ctx = sc.ctx_at(c.x, 1.0, 0.0);
                let props = Pose { scale: 0.0, props: c.props.clone(), ..Pose::default() };
                if let Some((a, b)) = space::pose_span(&props, &ctx) {
                    assert!(a >= span.0 - 1.5 && b <= span.1 + 1.5, "{}: props {a}..{b}, span {span:?}", what());
                }
            }
        }
        assert!(groups >= 5, "only {groups} group acts happened");
        let all = travel::ALONG.len() + travel::ACROSS.len() + travel::OVER.len();
        assert!(trips.len() == all, "only used {trips:?}");
        assert!(at_items.len() >= 4, "only {at_items:?}");
    }

    #[test]
    fn blobs_get_around() {
        let (mut sc, mut w) = (scene(), World::default());
        let t = Instant::now();
        for id in ["a", "b", "c", "d"] {
            let mut e = ev("UserPromptSubmit", json!({}));
            e["session_id"] = json!(id);
            w.apply(&e, t);
        }
        sc.step(&mut w, t, 0.033);
        let mut seen = vec![(f32::MAX, f32::MIN); 4];
        for _ in 0..(300.0 / 0.033) as usize {
            sc.step(&mut w, t, 0.033);
            for (c, s) in sc.amoebas.iter().zip(&mut seen) {
                *s = (s.0.min(c.x), s.1.max(c.x));
            }
        }
        for (lo, hi) in seen {
            assert!(lo < 854.0 && hi > 1065.0, "both sides of the clock in five minutes, not just {lo}..{hi}");
        }
    }

    /// With the usual settings, most of what happens is quiet. Big things come
    /// one at a time, with a good while in between, however many blobs there
    /// are. `cargo test calm_most -- --nocapture` prints the numbers.
    #[test]
    fn calm_most_of_the_time() {
        for cosmic in [false, true] {
            calm_on(cosmic);
        }
    }

    /// On the usual layout, or a real 40 px COSMIC panel, with bigger blobs
    /// and less room.
    fn calm_on(cosmic: bool) {
        let layout = if cosmic { "COSMIC" } else { "usual" };
        let mut starts_by_count = vec![];
        for n in [1, 4, 8] {
            let (mut sc, mut w) = (scene(), World::default());
            if cosmic {
                (sc.cfg.bar_h, sc.cfg.r_bar) = (40, 40.0 * 0.28);
                sc.cfg.free = vec![(410.0, 890.0), (1030.0, 1500.0)];
            }
            let zones = sc.zones();
            let whole = zones[zones.len() - 1].1 - zones[0].0;
            (sc.cfg.big, sc.cfg.social) = (30.0, 45.0);
            (sc.big_every, sc.group_in) = (15.0, 22.0);
            let t = Instant::now();
            for k in 0..n {
                // Working, waiting for you, and just there.
                for name in ["UserPromptSubmit", ["UserPromptSubmit", "PermissionRequest", "UserPromptSubmit"][k % 3]] {
                    let mut e = ev(name, json!({}));
                    e["session_id"] = json!(format!("s{k}"));
                    e["cwd"] = json!(format!("/p/{k}"));
                    w.apply(&e, t);
                }
            }
            w.sessions.iter_mut().for_each(|s| s.acked = true);
            let (mut starts, mut busy, mut strolls, mut quiet, mut meetings, mut frames) = (0, 0, 0, 0, 0, 0);
            let (mut was_big, mut ended, mut shortest) = (false, -1000.0f32, f32::MAX);
            let mut last: Vec<(bool, bool)> = vec![(false, false); n];
            let mut met = false;
            // How far each goes, how much of the bar it sees, how often it
            // gets to the other side of the clock, and past someone.
            let mut went = vec![0.0f32; n];
            let mut seen = vec![(f32::MAX, f32::MIN); n];
            let (mut sides, mut passes) = (0, 0);
            let mut order: Vec<String> = vec![];
            let mut at: Vec<f32> = vec![];
            for f in 0..(3600.0 / 0.033) as usize {
                sc.step(&mut w, t, 0.033);
                let here: Vec<f32> = sc.amoebas.iter().map(|c| c.x).collect();
                for (i, x) in here.iter().enumerate() {
                    if let Some(was) = at.get(i) {
                        went[i] += (x - was).abs();
                        sides += ((*was < 960.0) != (*x < 960.0)) as usize;
                    }
                    seen[i] = (seen[i].0.min(*x), seen[i].1.max(*x));
                }
                at = here;
                let mut now_order: Vec<&Amoeba> = sc.amoebas.iter().collect();
                now_order.sort_by(|a, b| a.x.total_cmp(&b.x));
                let now_order: Vec<String> = now_order.iter().map(|c| c.id.clone()).collect();
                passes += (!order.is_empty() && order != now_order) as usize;
                order = now_order;
                let now = f as f32 * 0.033;
                let group = sc.group.as_ref().filter(|g| !g.kind.quiet());
                let mut big = group.is_some() as usize;
                let mut slips = 0;
                for (c, last) in sc.amoebas.iter().zip(&mut last) {
                    let member = group.is_some_and(|g| g.members.contains(&c.id));
                    let past = c.trip.as_ref().is_some_and(|tr| !matches!(tr.kind, Trip::Stroll | Trip::Walk));
                    // Roaming or big? The same trip can be either.
                    let slip = past && sc.roam_left > 0.0;
                    slips += slip as usize;
                    let fancy = past && !slip;
                    // Just arrived, starting next frame what it came for: still the same big thing.
                    let booked = c.trip.is_none() && c.then.as_ref().is_some_and(|a| !a.act.quiet());
                    let act = booked || c.act.as_ref().is_some_and(|a| !a.act.quiet());
                    big += (!member && (fancy || act)) as usize;
                    let strolling = c.trip.as_ref().is_some_and(|tr| tr.kind == Trip::Stroll);
                    let still = c.act.as_ref().is_some_and(|a| a.act.quiet());
                    strolls += (strolling && !last.0) as usize;
                    quiet += (still && !last.1) as usize;
                    *last = (strolling, still);
                }
                let meeting = sc.group.as_ref().is_some_and(|g| g.kind.quiet() && g.gathering.is_none() && g.ending.is_none());
                meetings += (meeting && !met) as usize;
                met = meeting;
                assert!(big + slips <= 1, "{big} big things and {slips} slipping past at once at {now} with {n}");
                if big > 0 && !was_big {
                    starts += 1;
                    shortest = shortest.min(now - ended);
                } else if big == 0 && was_big {
                    ended = now;
                }
                was_big = big > 0;
                busy += big;
                frames += 1;
            }
            // An hour, so that luck evens out, but told per 20 minutes.
            let [starts, strolls, quiet, meetings, sides, passes, slipped] = [starts, strolls, quiet, meetings, sides, passes, sc.roam_n as usize].map(|k| k / 3);
            let share = busy as f32 / frames as f32;
            let each = went.iter().sum::<f32>() / n as f32 / 60.0;
            let range = seen.iter().map(|s| s.1 - s.0).sum::<f32>() / n as f32;
            println!("{layout}, {n} blobs, 20 minutes: each goes {each:.0} px a minute and sees {range:.0} px of the bar, {sides} times past the clock, {passes} times past someone");
            println!("{layout}, {n} blobs, 20 minutes: {starts} big things ({:.0}% of the time, at least {shortest:.0} s apart), {strolls} strolls, {quiet} quiet things, {meetings} quiet meetings, {slipped} slipped past something", share * 100.0);
            // Every 30 seconds would be 40. A meeting takes a while to gather.
            assert!((30..=44).contains(&starts), "{starts} big things with {n}");
            assert!(share < 0.4 && shortest > BREATHER_S - 1.0, "{share} of the time, {shortest} s apart, with {n}");
            // Plenty of both, even for one that has to do every big thing.
            assert!(strolls + quiet > starts * 5 / 4 && strolls >= 25 && quiet >= 20, "{strolls} strolls, {quiet} quiet things with {n}");
            // Free to go anywhere, even with others in the way.
            assert!(range > whole * 0.7 && each > 180.0 && sides >= 10, "each of {n} goes {each} px a minute over {range} px, {sides} times past the clock");
            assert!(n < 4 || passes >= 10, "only {passes} times past someone with {n}");
            assert!(n < 4 || meetings >= 5, "only {meetings} quiet meetings with {n}");
            starts_by_count.push(starts);
        }
        let (least, most) = (starts_by_count.iter().min().unwrap(), starts_by_count.iter().max().unwrap());
        assert!(*most <= least + 10, "more blobs made it busier: {starts_by_count:?}");
    }

    /// Getting past the clock is a thing of its own, done lots of ways.
    #[test]
    fn blobs_cross_the_clock_in_many_ways() {
        let (mut sc, mut w) = (scene(), World::default());
        sc.items = ITEMS.to_vec();
        let t = Instant::now();
        for id in ["a", "b", "c"] {
            let mut e = ev("UserPromptSubmit", json!({}));
            e["session_id"] = json!(id);
            w.apply(&e, t);
        }
        let (mut crossings, mut across) = (0, 0);
        let mut ways = std::collections::HashSet::new();
        let mut last = [0u32; 3];
        for _ in 0..(600.0 / 0.033) as usize {
            sc.step(&mut w, t, 0.033);
            for (c, last) in sc.amoebas.iter().zip(&mut last) {
                let Some(tr) = c.trip.as_ref().filter(|tr| tr.id != *last) else { continue };
                *last = tr.id;
                if (c.x < 900.0) != (tr.to < 900.0) {
                    crossings += 1;
                    across += travel::ACROSS.contains(&tr.kind) as usize;
                    ways.insert(format!("{:?}", tr.kind));
                    assert!(!travel::ALONG.contains(&tr.kind), "{:?} went straight through the clock", tr.kind);
                }
            }
        }
        assert!(crossings >= 15 && ways.len() >= 8, "{crossings} crossings, {ways:?}");
        assert!(across * 2 > crossings, "only {across} of {crossings} in plain sight");
    }

    /// The clock gets wider, or another icon appears, where a blob is.
    #[test]
    fn blobs_move_out_of_the_way_of_new_items() {
        let (mut sc, mut w) = (scene(), World::default());
        sc.items = ITEMS.to_vec();
        let t = Instant::now();
        w.apply(&ev("UserPromptSubmit", json!({})), t);
        run(&mut sc, &mut w, 1.0);
        let x = sc.amoebas[0].x;
        sc.items.push((x - 30.0, x + 30.0));
        sc.items.sort_by(|a, b| a.0.total_cmp(&b.0));
        run(&mut sc, &mut w, 45.0);
        while sc.amoebas[0].trip.is_some() {
            sc.step(&mut w, t, 0.033);
        }
        let c = &sc.amoebas[0];
        assert!(sc.zones().iter().any(|z| c.x >= z.0 && c.x <= z.1), "still at {} on a new item at {x}", c.x);
    }

    #[test]
    fn groups_meet_before_they_start() {
        let (mut sc, mut w) = (scene(), World::default());
        sc.cfg.social = 8.0;
        sc.group_in = 3.0;
        let t = Instant::now();
        for id in ["a", "b", "c", "d"] {
            let mut e = ev("UserPromptSubmit", json!({}));
            e["session_id"] = json!(id);
            w.apply(&e, t);
        }
        let (mut meetings, mut started, mut far) = (0, 0, false);
        let mut before = None;
        for _ in 0..(600.0 / 0.033) as usize {
            sc.step(&mut w, t, 0.033);
            let state = sc.group.as_ref().map(|g| g.gathering.is_some());
            if let Some(g) = &sc.group {
                let at = |id: &String| sc.amoebas.iter().find(|c| c.id == *id).unwrap().x;
                if before.is_none() && state == Some(true) {
                    meetings += 1;
                    far |= g.members.iter().zip(&g.homes).any(|(id, h)| (at(id) - h).abs() > 150.0);
                }
                if state == Some(false) && before != Some(false) {
                    started += 1;
                    for (id, home) in g.members.iter().zip(&g.homes) {
                        assert!((at(id) - home).abs() < 0.5, "{id} is not there yet");
                    }
                    for pair in g.homes.windows(2) {
                        assert!((pair[1] - pair[0] - TOGETHER * sc.cfg.r_bar).abs() < 0.1);
                    }
                }
            }
            before = state;
        }
        assert!(started >= 8 && started * 10 >= meetings * 8, "{started} of {meetings} meetings worked out");
        assert!(far, "someone came a long way");
    }

    /// Some activities are wide. Every one has to fit somewhere, or it would
    /// silently never happen.
    #[test]
    fn everything_fits_somewhere() {
        let sc = scene();
        let zones = {
            let mut s = scene();
            s.w = 1920;
            s.zones()
        };
        for &act in acts::ALL {
            let widest = [-1.0, 1.0].map(|f| space::act_span(act, &sc.ctx_at(0.0, f, 0.4)));
            let ok = widest.iter().any(|s| !space::spots(&zones, &[], -s.0, s.1).is_empty());
            assert!(ok, "{} needs {widest:?}", act.name());
        }
        for &g in GROUPS {
            let homes: Vec<f32> = (0..if g.pair() { 2 } else { 5 }).map(|k| k as f32 * TOGETHER * 9.0).collect();
            let s = space::group_span(g, &sc.ctx_at(0.0, 1.0, 0.4), &homes);
            assert!(!space::spots(&zones, &[], -s.0, s.1).is_empty(), "{} needs {s:?}", g.name());
        }
    }

    /// Anything that does not fit would never be picked, without a word. This
    /// is a real 40 px COSMIC panel, with bigger blobs and less room.
    #[test]
    fn everything_fits_on_a_cosmic_panel() {
        let (r, zones) = (40.0 * 0.28, [(410.0, 890.0), (1030.0, 1500.0)]);
        let ctx = |face: f32| Ctx { t: 0.0, dur: 1.0, r, cell: 2.0, home: 0.0, ground: 37.0, bar_h: 40.0, below: 1160.0, face, seed: 0.4, body: 0 };
        let mut bad = vec![];
        for &act in acts::ALL {
            let fits = [-1.0, 1.0].iter().any(|f| {
                let s = space::act_span(act, &ctx(*f));
                !space::spots(&zones, &[], -s.0, s.1).is_empty()
            });
            if !fits {
                bad.push(act.name());
            }
        }
        for &g in GROUPS {
            let homes: Vec<f32> = (0..if g.pair() { 2 } else { 5 }).map(|k| k as f32 * TOGETHER * r).collect();
            let s = space::group_span(g, &ctx(1.0), &homes);
            if space::spots(&zones, &[], -s.0, s.1).is_empty() {
                bad.push(g.name());
            }
        }
        assert!(bad.is_empty(), "no room for {bad:?}");
    }

    #[test]
    fn a_finish_waits_for_the_trip_to_end() {
        for &kind in travel::OVER {
            let (mut sc, mut w) = (scene(), World::default());
            let t = Instant::now();
            w.apply(&ev("UserPromptSubmit", json!({})), t);
            run(&mut sc, &mut w, 0.5);
            let to = if sc.amoebas[0].x < 960.0 { 1400.0 } else { 500.0 };
            sc.force_trip("a", kind, to);
            run(&mut sc, &mut w, 1.5);
            w.apply(&ev("Stop", json!({})), t);
            run(&mut sc, &mut w, 0.2);
            assert!(sc.amoebas[0].show.is_none() && sc.amoebas[0].trip.is_some(), "{kind:?}");
            while sc.amoebas[0].trip.is_some() {
                sc.step(&mut w, t, 0.033);
            }
            run(&mut sc, &mut w, 0.1);
            assert!(sc.amoebas[0].show.is_some() && sc.amoebas[0].x == to, "{kind:?}");
        }
    }

    #[test]
    fn interruptions_never_teleport() {
        // Cancel whatever it is doing at random moments; the drawn position
        // must never jump more than a hop's worth in one frame.
        let (mut sc, mut w) = (scene(), World::default());
        let t = Instant::now();
        w.apply(&ev("UserPromptSubmit", json!({})), t);
        // Out of sight (in a rocket, underground, off the top) does not count.
        let pos = |sc: &Scene| {
            let c = &sc.amoebas[0];
            let seen = c.scale > 0.05 && c.lift > -2.0 * c.r && c.lift < 29.0 + c.r;
            seen.then_some((c.x + c.dx, c.lift))
        };
        let mut last = None;
        for i in 0..6000 {
            if i % 397 == 0 {
                // A state change that cancels activities.
                w.apply(&ev(if (i / 397) % 2 == 0 { "PermissionRequest" } else { "PostToolUse" }, json!({})), t);
                w.sessions[0].acked = true;
            }
            sc.step(&mut w, t, 0.033);
            let p = pos(&sc);
            if let (Some((x, y)), Some(p)) = (last, p) {
                let jump: f32 = ((p.0 - x) as f32).hypot(p.1 - y);
                assert!(jump < sc.cfg.r_bar * 5.0, "jumped {jump} px at frame {i}");
            }
            last = p;
        }
    }
}
