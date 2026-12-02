//! What blobs do in the bar while they work or wait.
//!
//! Every activity is a pure function of time: given how many seconds in it is,
//! it says where the blob is, what shape it is easing toward, where its eyes
//! look, and which props (pixel sprites, lines, dots) are on screen. Pure
//! functions keep each activity self-contained and easy to test: any frame can
//! be computed without replaying the ones before it.
//!
//! Coordinates are logical pixels. `home` is the blob's bar slot and `ground`
//! the bar's floor line; "up" is toward the top of the screen. Activities may
//! hang below the bar into the screen, or leap off the top of the screen.

use crate::stories::held;
use std::f32::consts::PI;

// Prop palette.
pub const INK: u32 = 0xFF1C1A22;
pub const WHITE: u32 = 0xFFFFFFFF;
pub const GREY: u32 = 0xFF9AA0AA;
pub const DARK: u32 = 0xFF5C6370;
pub const BROWN: u32 = 0xFF8B5A2B;
pub const TAN: u32 = 0xFFC08A4F;
pub const STEEL: u32 = 0xFFC9D1D9;
pub const YELLOW: u32 = 0xFFF2D24B;
pub const ORANGE: u32 = 0xFFF08A3C;
pub const RED: u32 = 0xFFE5484D;
pub const PINK: u32 = 0xFFF49AC1;
pub const LEAF: u32 = 0xFF5BAA4A;
pub const CYAN: u32 = 0xFF5BC8F5;
pub const BLUE: u32 = 0xFF4A7BD9;
pub const VIOLET: u32 = 0xFF9B6BDF;

fn palette(ch: u8, tint: u32) -> Option<u32> {
    Some(match ch {
        b'k' => INK,
        b'w' => WHITE,
        b'g' => GREY,
        b'd' => DARK,
        b'b' => BROWN,
        b'B' => TAN,
        b's' => STEEL,
        b'y' => YELLOW,
        b'o' => ORANGE,
        b'r' => RED,
        b'p' => PINK,
        b'l' => LEAF,
        b'c' => CYAN,
        b'u' => BLUE,
        b'v' => VIOLET,
        b'x' => tint,
        _ => return None,
    })
}

pub type Sprite = &'static [&'static str];

// Pixel art, one character per blob pixel. '.' is transparent, 'x' takes a tint.
pub const ROCK: Sprite = &["..ddd..", ".dgggd.", "dggxggd", "dgggdgd", "dgxgggd", "ddddddd"];
pub const BOULDER: Sprite = &["...ddd...", ".ddgggdd.", "dgggggggd", "dggdggggd", "dgggggdgd", "dgggggggd", ".ddddddd."];
pub const GEM: Sprite = &[".w.", "xxx", ".x."];
pub const COIN: Sprite = &[".yy.", "ywyy", "yyyy", ".yy."];
pub const ANVIL: Sprite = &["ddddddd", ".ddddd.", "..ddd..", ".ddddd."];
pub const INGOT: Sprite = &["oyo"];
pub const LAPTOP: Sprite = &[".ddddd.", ".dcccd.", ".dcccd.", ".ddddd.", "sssssss"];
pub const BLOCK: Sprite = &["xxx", "xkx", "xxx"];
pub const LOG: Sprite = &["bbbbbbbB", "bbbbbbbo", "bbbbbbbB"];
pub const HALF_LOG: Sprite = &["bbbB", "bbbo", "bbbB"];
pub const CAULDRON: Sprite = &["kkkkkkk", ".ddddd.", ".ddddd.", "..ddd..", ".d...d."];
pub const BARBELL: Sprite = &["d.......d", "dsssssssd", "d.......d"];
pub const BOOK: Sprite = &["uwwwwwu", "uwwwwwu", "uuuuuuu"];
pub const BOOK_FLIP: Sprite = &["...w...", "uwwwwwu", "uuuuuuu"];
pub const NOTE: Sprite = &[".xx", ".x.", "xx.", "xx."];
pub const HEART: Sprite = &["rr.rr", "rrrrr", ".rrr.", "..r.."];
pub const STAR: Sprite = &[".y.", "yyy", ".y."];
pub const BIG_STAR: Sprite = &["..y..", "yyyyy", ".yyy.", ".y.y."];
pub const SPARK: Sprite = &[".w.", "w.w", ".w."];
pub const ZED: Sprite = &["ggg", ".g.", "ggg"];
pub const SWEAT: Sprite = &[".c", "cc", "cc"];
pub const BULB: Sprite = &[".y.", "yyy", ".y.", ".g."];
pub const BUBBLE: Sprite = &[".c.", "c.c", ".c."];
pub const EXCL: Sprite = &["w", "w", "w", ".", "w"];
pub const QMARK: Sprite = &["ww.", "..w", ".w.", "...", ".w."];
pub const DOTS: Sprite = &["w.w.w"];
pub const PLANE: Sprite = &["w....", "wwww.", ".www.", "..w.."];
pub const FISH: Sprite = &[".xxx.x", "xkxxxx", ".xxx.x"];
pub const APPLE: Sprite = &[".b.", "rrr", "rrr", ".r."];
pub const CLOUD: Sprite = &["..ggg...", ".gwwwgg.", "gggggggg"];
pub const UMBRELLA: Sprite = &["..rrr..", ".rrrrr.", "r.r.r.r"];
pub const FLY_OPEN: Sprite = &["x.x", "xkx"];
pub const FLY_SHUT: Sprite = &[".x.", ".k."];
pub const BIRD_UP: Sprite = &["u..u.", ".uuuo", ".uu.."];
pub const BIRD_DOWN: Sprite = &[".uu..", "uuuuo", ".u.u."];
pub const SPIDER: Sprite = &["g.g.g", ".vvv.", "g.g.g"];
pub const WATCH: Sprite = &[".y.", "ywy", "ywy", ".y."];
pub const MUG: Sprite = &["www.", "wwwk", "www."];
pub const YARN: Sprite = &[".pp.", "pppp", ".pp."];
pub const GUITAR: Sprite = &["oo.......", "ooobbbbbk", "oo......."];
pub const TRAMPOLINE: Sprite = &["uuuuuuuuu", "d.......d"];
pub const POT: Sprite = &["oooo", ".oo.", ".oo."];
pub const CAN: Sprite = &["s..ss", "sssss", "ssss."];
pub const SIGN: Sprite = &["wwwww", "ww.ww", "ww.ww", "wwwww", "ww.ww", "wwwww"];
pub const BALL: Sprite = &["xx", "xx"];
pub const PUFF: Sprite = &[".g.", "ggg", ".g."];

#[derive(Clone, Debug)]
pub enum Prop {
    /// Sprite with its bottom-center at (x, y).
    Spr { s: Sprite, x: f32, y: f32, flip: bool, tint: u32, front: bool },
    Line { a: (f32, f32), b: (f32, f32), color: u32, front: bool },
    Dot { x: f32, y: f32, color: u32, front: bool },
    /// Pixel-font text on a filled box, centered at (x, y).
    Label { text: String, x: f32, y: f32, fg: u32, bg: u32, front: bool },
    /// A filled circle (snowballs, leaves, balloons), optionally squashed flat.
    Disk { x: f32, y: f32, r: f32, flat: f32, color: u32, front: bool },
}

impl Prop {
    pub fn front(&self) -> bool {
        match self {
            Prop::Spr { front, .. } | Prop::Line { front, .. } | Prop::Dot { front, .. } | Prop::Label { front, .. } | Prop::Disk { front, .. } => *front,
        }
    }
    /// Pixel color for a sprite character.
    pub fn color_of(ch: u8, tint: u32) -> Option<u32> {
        palette(ch, tint)
    }
}

/// Everything an activity says about one frame.
#[derive(Clone, Debug)]
pub struct Pose {
    /// Offset from home, and height above the ground (negative: below it).
    pub dx: f32,
    pub lift: f32,
    /// Absolute center, for blobs hanging in mid-air. No ground clipping.
    pub center: Option<(f32, f32)>,
    /// Clip at the ground even when below it: sinking into a hole.
    pub sink: bool,
    /// Shape targets: superellipse exponent, triangle, wobble. Eased.
    pub p: Option<f32>,
    pub tri: Option<f32>,
    pub wob: Option<f32>,
    /// Shape rotation, set directly.
    pub rot: Option<f32>,
    /// Extra squash, set directly: positive flattens, negative stretches tall.
    pub squash: f32,
    /// Size multiplier: puffed up with air.
    pub scale: f32,
    pub gaze: Option<(f32, f32)>,
    pub open: Option<f32>,
    pub wide: bool,
    pub props: Vec<Prop>,
    /// Extra balls in the blob's own field: a twin, a pseudopod, a tiny blob.
    pub extra: Vec<Extra>,
}

/// A ball of the blob's own stuff, `dx` across from home and centered `up`
/// above the ground, `r` as a fraction of the blob's radius.
#[derive(Clone, Copy, Debug)]
pub struct Extra {
    pub dx: f32,
    pub up: f32,
    pub r: f32,
    /// Eyes, looking this way, if it has any.
    pub eyes: Option<(f32, f32)>,
}

impl Default for Pose {
    fn default() -> Self {
        Pose {
            dx: 0.0,
            lift: 0.0,
            center: None,
            sink: false,
            p: None,
            tri: None,
            wob: None,
            rot: None,
            squash: 0.0,
            scale: 1.0,
            gaze: None,
            open: None,
            wide: false,
            props: vec![],
            extra: vec![],
        }
    }
}

/// What an activity knows about its blob and surroundings.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub t: f32,
    pub dur: f32,
    pub r: f32,
    pub cell: f32,
    pub home: f32,
    pub ground: f32,
    pub bar_h: f32,
    /// Room below the bar, in logical pixels.
    pub below: f32,
    /// Which side the activity happens on: 1 right, -1 left.
    pub face: f32,
    /// Random number in [0, 1) fixed for this run of the activity.
    pub seed: f32,
    /// The blob's body color, for props made of its own stuff.
    pub body: u32,
}

impl Ctx {
    /// Absolute point `dx` across and `up` above the blob's home ground.
    pub(crate) fn at(&self, dx: f32, up: f32) -> (f32, f32) {
        (self.home + dx, self.ground - up)
    }
    pub(crate) fn head(&self) -> f32 {
        self.r * 1.8
    }
    /// A random number in [0, 1) derived from the seed.
    pub(crate) fn rnd(&self, k: f32) -> f32 {
        ((self.seed * 91.7 + k * 12.9898).sin() * 43758.547).fract().abs()
    }
    pub(crate) fn spr(&self, s: Sprite, dx: f32, up: f32) -> Prop {
        let (x, y) = self.at(dx, up);
        Prop::Spr { s, x, y, flip: self.face < 0.0, tint: GREY, front: false }
    }
    pub(crate) fn line(&self, a: (f32, f32), b: (f32, f32), color: u32) -> Prop {
        Prop::Line { a, b, color, front: false }
    }
    pub(crate) fn dot(&self, dx: f32, up: f32, color: u32) -> Prop {
        let (x, y) = self.at(dx, up);
        Prop::Dot { x, y, color, front: true }
    }
    /// A tool held at the blob's side: from the grip along an angle measured
    /// from straight up, positive toward the blob's facing side.
    pub(crate) fn tool(&self, grip_dx: f32, grip_up: f32, angle: f32, len: f32, color: u32) -> ((f32, f32), (f32, f32), Prop) {
        let a = self.at(grip_dx, grip_up);
        let b = (a.0 + self.face * angle.sin() * len, a.1 - angle.cos() * len);
        (a, b, Prop::Line { a, b, color, front: true })
    }
}

pub(crate) trait Tint {
    fn tint(self, c: u32) -> Self;
    fn front(self) -> Self;
    fn noflip(self) -> Self;
}

impl Tint for Prop {
    fn tint(mut self, c: u32) -> Self {
        if let Prop::Spr { tint, .. } = &mut self {
            *tint = c;
        }
        self
    }
    fn front(mut self) -> Self {
        match &mut self {
            Prop::Spr { front, .. } | Prop::Line { front, .. } | Prop::Dot { front, .. } | Prop::Label { front, .. } | Prop::Disk { front, .. } => *front = true,
        }
        self
    }
    fn noflip(mut self) -> Self {
        if let Prop::Spr { flip, .. } = &mut self {
            *flip = false;
        }
        self
    }
}

/// 0 before `a`, 1 after `b`, linear in between.
pub(crate) fn seg(t: f32, a: f32, b: f32) -> f32 {
    ((t - a) / (b - a)).clamp(0.0, 1.0)
}

pub(crate) fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A hop of height `h` between `a` and `b`.
pub(crate) fn hop(t: f32, a: f32, b: f32, h: f32) -> f32 {
    if t <= a || t >= b {
        0.0
    } else {
        let u = seg(t, a, b);
        4.0 * h * u * (1.0 - u)
    }
}

/// A quick squish that fades: a landing or an impact at time `at`.
pub(crate) fn thud(t: f32, at: f32, amount: f32) -> f32 {
    if t < at {
        0.0
    } else {
        let d = t - at;
        amount * (-d * 9.0).exp() * (d * 30.0).cos()
    }
}

/// A sinusoidal swing in [0, 1] bumps of `period` seconds.
pub(crate) fn pulse(t: f32, period: f32) -> f32 {
    0.5 - 0.5 * (2.0 * PI * t / period).cos()
}

pub(crate) fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Bits of debris flying from a point: `n` dots on little arcs.
pub(crate) fn debris(c: &Ctx, from_dx: f32, from_up: f32, since: f32, n: usize, color: u32, k: f32) -> Vec<Prop> {
    if !(0.0..0.5).contains(&since) {
        return vec![];
    }
    (0..n)
        .map(|i| {
            let a = c.rnd(k + i as f32) * PI;
            let v = c.r * (1.0 + c.rnd(k + i as f32 + 0.5));
            let dx = from_dx + a.cos() * v * since * 2.0;
            let up = from_up + a.sin() * v * since * 2.5 - 60.0 * since * since * c.r / 10.0;
            c.dot(dx, up, color)
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    // Out of the bottom of the bar (breach.rs).
    Bat,
    PullUps,
    Drip,
    SwingSeat,
    WindowWash,
    Bucket,
    // Done to the things in the bar (breach.rs).
    Lean,
    Shove,
    Knock,
    Polish,
    Tick,
    // Shape play.
    Wobble,
    Square,
    Triangle,
    Bounce,
    Puddle,
    // Work.
    Mine,
    Hammer,
    Dig,
    Juggle,
    Type,
    Tower,
    Boulder,
    Saw,
    Stir,
    Lift,
    Wheel,
    Telescope,
    Trampoline,
    Inhale,
    Puff,
    Kick,
    Plane,
    Water,
    // Off the edge of the bar.
    Fish,
    Rope,
    Bungee,
    YoYo,
    Peek,
    // Things that happen to it.
    RockRoll,
    Apple,
    Rain,
    Butterfly,
    Bird,
    Spider,
    // Waiting, relaxed.
    Coffee,
    Read,
    Bubbles,
    Guitar,
    Knit,
    Meditate,
    Yawn,
    LookAround,
    Sneeze,
    Nap,
    // Waiting on you.
    Watch,
    Tap,
    JumpWave,
    Sign,
    Pace,
    // The second batch, in `more`.
    Archery,
    RollSlam,
    Treasure,
    Computer,
    Snowman,
    SpinOut,
    Tree,
    Mitosis,
    Reach,
    Teleport,
    Skate,
    Pogo,
    Balloon,
    Kite,
    Paint,
    Pancake,
    Hoops,
    Drums,
    MagicHat,
    Rocket,
    BoxHide,
    Snack,
    Shower,
    Hula,
    Moonwalk,
    Tightrope,
    Peer,
    Hiccups,
    Zoomies,
    Sulk,
    Tantrum,
    Itch,
    StretchBack,
    Sing,
    PartyHorn,
    // The fourth batch, in `stories`.
    Slinky,
    LavaLamp,
    Periscope,
    Frozen,
    InvisibleBox,
    Headwind,
    Boomerang,
    Magnet,
    Rewind,
    Plates,
    Cannonball,
    Unicycle,
    Fireflies,
    Ducklings,
    CatNap,
    FlySnack,
    ShadowPuppets,
    Mirror,
    ChainReaction,
    Spotlight,
    JackBox,
    Vending,
    ClawMachine,
    Conveyor,
    Pottery,
    PuzzleCube,
    BugHunt,
    Moles,
    Traffic,
    TrainSet,
    Sandcastle,
    DeepDive,
    HangGlider,
    Hammock,
    Chimes,
    HighDive,
    Sunbathe,
    Measure,
    WallBall,
    Poster,
    Hourglass,
    Cobwebs,
    Flare,
    Semaphore,
    Megaphone,
    Daisy,
    DeskBell,
    // Quiet ones, in `calm`.
    Rocking,
    Bobbing,
    DeepBreath,
    Daydream,
    SlowBlink,
    Settle,
    TallLook,
    NodOff,
    LittleWave,
    SwingFeet,
    HeadTilt,
    Mote,
}

/// Which mood an activity suits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    Working,
    Relaxed,
    Impatient,
}

use Act::*;

pub const ALL: &[Act] = &[
    Wobble, Square, Triangle, Bounce, Puddle, Mine, Hammer, Dig, Juggle, Type, Tower, Boulder, Saw, Stir, Lift, Wheel,
    Telescope, Trampoline, Inhale, Puff, Kick, Plane, Water, Fish, Rope, Bungee, YoYo, Peek, RockRoll, Apple, Rain,
    Butterfly, Bird, Spider, Coffee, Read, Bubbles, Guitar, Knit, Meditate, Yawn, LookAround, Sneeze, Nap, Watch, Tap,
    JumpWave, Sign, Pace, Archery, RollSlam, Treasure, Computer, Snowman, SpinOut, Tree, Mitosis, Reach, Teleport, Skate, Pogo, Balloon, Kite, Paint, Pancake, Hoops, Drums, MagicHat, Rocket, BoxHide, Snack, Shower, Hula, Moonwalk, Tightrope, Peer, Hiccups, Zoomies, Sulk, Tantrum, Itch, StretchBack, Sing, PartyHorn,
    Bat, PullUps, Drip, SwingSeat, WindowWash, Bucket, Lean, Shove, Knock, Polish, Tick,
    Slinky, LavaLamp, Periscope, Frozen, InvisibleBox, Headwind, Boomerang, Magnet,
    Rewind, Plates, Cannonball, Unicycle, Fireflies, Ducklings, CatNap, FlySnack,
    ShadowPuppets, Mirror, ChainReaction, Spotlight, JackBox, Vending, ClawMachine, Conveyor,
    Pottery, PuzzleCube, BugHunt, Moles, Traffic, TrainSet, Sandcastle, DeepDive,
    HangGlider, Hammock, Chimes, HighDive, Sunbathe, Measure, WallBall, Poster,
    Hourglass, Cobwebs, Flare, Semaphore, Megaphone, Daisy, DeskBell,    Rocking, Bobbing, DeepBreath, Daydream, SlowBlink, Settle, TallLook, NodOff, LittleWave, SwingFeet, HeadTilt, Mote,
];

impl Act {
    pub fn duration(self) -> f32 {
        match self {
            Bat => 7.0,
            PullUps => 7.2,
            Drip => 4.6,
            SwingSeat => 8.0,
            WindowWash => 9.0,
            Bucket => 7.8,
            Lean => 6.2,
            Shove => 6.6,
            Knock => 5.8,
            Polish => 6.2,
            Tick => 6.6,
            Wobble => 2.4,
            Square | Triangle => 1.8,
            Bounce => 2.2,
            Puddle => 3.4,
            Mine => 7.0,
            Hammer => 5.0,
            Dig => 6.0,
            Juggle => 6.0,
            Type => 5.0,
            Tower => 8.0,
            Boulder => 6.0,
            Saw => 5.0,
            Stir => 6.0,
            Lift => 5.0,
            Wheel => 6.0,
            Telescope => 5.0,
            Trampoline => 6.0,
            Inhale => 6.0,
            Puff => 6.0,
            Kick => 5.0,
            Plane => 6.0,
            Water => 7.0,
            Fish => 9.0,
            Rope => 8.0,
            Bungee => 6.0,
            YoYo => 5.0,
            Peek => 5.0,
            RockRoll => 5.0,
            Apple => 6.0,
            Rain => 6.0,
            Butterfly => 6.0,
            Bird => 6.0,
            Spider => 5.0,
            Coffee => 5.0,
            Read => 6.0,
            Bubbles => 6.0,
            Guitar => 6.0,
            Knit => 6.0,
            Meditate => 6.0,
            Yawn => 4.0,
            LookAround => 4.6,
            Sneeze => 3.0,
            Nap => 7.0,
            Watch => 4.0,
            Tap => 4.0,
            JumpWave => 4.0,
            Sign => 4.0,
            Pace => 5.0,
            Archery => 7.0,
            RollSlam => 6.0,
            Treasure => 10.0,
            Computer => 7.0,
            Snowman => 12.0,
            SpinOut => 6.0,
            Tree => 22.0,
            Mitosis => 5.0,
            Reach => 5.0,
            Teleport => 5.0,
            Skate => 6.0,
            Pogo => 5.0,
            Balloon => 6.0,
            Kite => 8.0,
            Paint => 8.0,
            Pancake => 7.0,
            Hoops => 7.0,
            Drums => 5.0,
            MagicHat => 6.0,
            Rocket => 9.0,
            BoxHide => 7.0,
            Snack => 5.0,
            Shower => 6.0,
            Hula => 5.0,
            Moonwalk => 5.0,
            Tightrope => 9.0,
            Peer => 5.0,
            Hiccups => 4.0,
            Zoomies => 4.0,
            Sulk => 6.0,
            Tantrum => 4.0,
            Itch => 3.0,
            StretchBack => 3.0,
            Sing => 5.0,
            PartyHorn => 3.0,
            Slinky => 6.0,
            LavaLamp => 6.6,
            Periscope => 6.2,
            Frozen => 6.6,
            InvisibleBox => 8.0,
            Headwind => 7.0,
            Boomerang => 7.0,
            Magnet => 6.2,
            Rewind => 8.0,
            Plates => 8.2,
            Cannonball => 7.8,
            Unicycle => 6.8,
            Fireflies => 7.8,
            Ducklings => 8.2,
            CatNap => 9.2,
            FlySnack => 5.6,
            ShadowPuppets => 7.8,
            Mirror => 7.2,
            ChainReaction => 7.2,
            Spotlight => 7.0,
            JackBox => 6.8,
            Vending => 8.8,
            ClawMachine => 7.8,
            Conveyor => 9.2,
            Pottery => 7.8,
            PuzzleCube => 7.4,
            BugHunt => 7.6,
            Moles => 7.8,
            Traffic => 7.4,
            TrainSet => 7.8,
            Sandcastle => 9.2,
            DeepDive => 10.0,
            HangGlider => 7.6,
            Hammock => 9.0,
            Chimes => 7.2,
            HighDive => 8.8,
            Sunbathe => 8.2,
            Measure => 6.0,
            WallBall => 6.4,
            Poster => 6.6,
            Hourglass => 5.4,
            Cobwebs => 6.2,
            Flare => 5.4,
            Semaphore => 5.6,
            Megaphone => 5.0,
            Daisy => 6.4,
            DeskBell => 5.2,
            Rocking => 8.0,
            Bobbing => 7.6,
            DeepBreath => 6.2,
            Daydream => 8.0,
            SlowBlink => 5.0,
            Settle => 7.4,
            TallLook => 7.0,
            NodOff => 7.0,
            LittleWave => 5.2,
            SwingFeet => 7.8,
            HeadTilt => 6.0,
            Mote => 8.4,
        }
    }

    /// Small and slow enough to do at any time. The rest are big: one at a
    /// time on the whole bar, with a good while in between.
    pub fn quiet(self) -> bool {
        matches!(self, LookAround | Yawn | StretchBack | Nap | Read | Coffee)
            || matches!(self, Rocking | Bobbing | DeepBreath | Daydream | SlowBlink | Settle | TallLook | NodOff | LittleWave | SwingFeet | HeadTilt | Mote)
    }

    /// Only right beside something in the bar, facing it.
    pub fn at_item(self) -> bool {
        matches!(self, Lean | Shove | Knock | Polish | Tick | Measure | WallBall | Poster)
    }

    /// Moods an activity fits, and how often to pick it there.
    pub fn weight(self, mood: Mood) -> f32 {
        use Mood::*;
        let (w, r, i) = match self {
            Bat => (0.3, 1.4, 0.2),
            PullUps | WindowWash => (1.4, 0.4, 0.0),
            Drip => (1.0, 1.0, 0.8),
            SwingSeat | Bucket => (1.0, 1.2, 0.0),
            // Often, since these need a place beside something.
            Lean => (1.2, 1.8, 0.8),
            Shove => (1.8, 0.5, 1.2),
            Knock => (1.4, 1.2, 1.6),
            Polish => (1.6, 1.4, 0.0),
            Tick => (0.8, 1.8, 1.2),
            Wobble | Square | Triangle | Bounce | Puddle => (1.0, 0.0, 0.0),
            Mine | Hammer | Dig | Juggle | Type | Tower | Boulder | Saw | Stir | Lift | Wheel | Trampoline => (1.0, 0.0, 0.0),
            Telescope | Inhale | Puff | Kick | Plane | Water => (1.0, 0.6, 0.0),
            Fish | Rope | Bungee | YoYo => (0.8, 0.8, 0.0),
            Peek => (0.5, 0.8, 0.0),
            RockRoll | Apple | Butterfly | Spider => (0.6, 0.6, 0.2),
            Rain | Bird => (0.3, 0.8, 0.2),
            Coffee | Read | Bubbles | Guitar | Knit | Meditate | Nap => (0.0, 1.0, 0.0),
            Yawn => (0.2, 1.0, 0.3),
            LookAround | Sneeze => (0.4, 0.6, 0.4),
            Watch | Tap | JumpWave | Sign | Pace => (0.0, 0.0, 1.0),
            Archery => (1.0, 0.5, 0.0),
            RollSlam => (0.8, 0.4, 0.2),
            Treasure => (1.0, 0.3, 0.0),
            Computer => (1.0, 0.0, 0.0),
            Snowman => (0.4, 1.0, 0.0),
            SpinOut => (1.0, 0.4, 0.2),
            Tree => (0.5, 1.0, 0.0),
            Mitosis => (1.0, 0.3, 0.0),
            Reach => (0.6, 0.8, 0.0),
            Teleport => (0.8, 0.4, 0.2),
            Skate => (0.8, 0.6, 0.0),
            Pogo => (0.8, 0.4, 0.3),
            Balloon => (0.6, 0.8, 0.0),
            Kite => (0.3, 1.0, 0.0),
            Paint => (0.6, 1.0, 0.0),
            Pancake => (0.6, 0.8, 0.0),
            Hoops => (0.8, 0.6, 0.0),
            Drums => (0.8, 0.5, 0.3),
            MagicHat => (0.6, 0.6, 0.0),
            Rocket => (0.8, 0.5, 0.0),
            BoxHide => (0.3, 0.8, 0.3),
            Snack => (0.3, 1.0, 0.0),
            Shower => (0.0, 0.8, 0.0),
            Hula => (0.6, 0.6, 0.0),
            Moonwalk => (0.6, 0.6, 0.2),
            Tightrope => (0.6, 0.6, 0.0),
            Peer => (0.3, 0.5, 0.8),
            Hiccups => (0.4, 0.5, 0.3),
            Zoomies => (0.8, 0.3, 0.3),
            Sulk => (0.0, 0.0, 0.8),
            Tantrum => (0.0, 0.0, 0.6),
            Itch => (0.4, 0.6, 0.2),
            StretchBack => (0.5, 0.6, 0.2),
            Sing => (0.3, 1.0, 0.0),
            PartyHorn => (0.3, 0.5, 0.4),
            Slinky => (1.0, 0.8, 0.2),
            LavaLamp => (0.3, 1.2, 0.2),
            Periscope => (0.6, 0.6, 1.0),
            Frozen => (0.5, 0.7, 0.5),
            InvisibleBox => (0.7, 0.8, 0.7),
            Headwind => (1.0, 0.5, 0.4),
            Boomerang => (0.6, 1.0, 0.0),
            Magnet => (1.0, 0.5, 0.0),
            Rewind => (0.8, 0.8, 0.0),
            Plates => (1.2, 0.4, 0.0),
            Cannonball => (0.9, 0.6, 0.0),
            Unicycle => (0.8, 0.7, 0.0),
            Fireflies => (0.2, 1.3, 0.0),
            Ducklings => (0.4, 1.2, 0.0),
            CatNap => (0.3, 1.3, 0.5),
            FlySnack => (0.5, 1.0, 0.6),
            ShadowPuppets => (0.4, 1.1, 0.0),
            Mirror => (0.4, 1.0, 0.3),
            ChainReaction => (1.2, 0.6, 0.0),
            Spotlight => (0.6, 0.8, 0.4),
            JackBox => (0.6, 0.8, 0.2),
            Vending => (0.6, 1.0, 0.3),
            ClawMachine => (0.7, 0.8, 0.3),
            Conveyor => (1.4, 0.0, 0.0),
            Pottery => (1.1, 0.7, 0.0),
            PuzzleCube => (1.2, 0.6, 0.3),
            BugHunt => (1.6, 0.3, 0.0),
            Moles => (1.3, 0.5, 0.0),
            Traffic => (1.1, 0.4, 0.0),
            TrainSet => (0.5, 1.2, 0.0),
            Sandcastle => (0.8, 1.0, 0.0),
            DeepDive => (1.0, 0.9, 0.0),
            HangGlider => (0.8, 0.9, 0.0),
            Hammock => (0.0, 1.4, 0.0),
            Chimes => (0.4, 1.2, 0.0),
            HighDive => (0.8, 0.8, 0.0),
            Sunbathe => (0.0, 1.4, 0.0),
            Measure => (1.7, 0.6, 0.6),
            WallBall => (1.0, 1.2, 1.6),
            Poster => (1.5, 1.0, 0.4),
            Hourglass => (0.0, 0.0, 1.0),
            Cobwebs => (0.0, 0.0, 1.0),
            Flare => (0.0, 0.0, 0.9),
            Semaphore => (0.0, 0.0, 1.0),
            Megaphone => (0.0, 0.0, 1.0),
            Daisy => (0.0, 0.4, 1.0),
            DeskBell => (0.0, 0.0, 1.0),
            Rocking => (1.0, 1.0, 1.0),
            Bobbing => (1.0, 1.0, 1.0),
            DeepBreath => (0.8, 1.0, 0.8),
            Daydream => (0.5, 1.2, 0.0),
            SlowBlink => (0.6, 1.0, 0.6),
            Settle => (0.5, 1.2, 0.4),
            TallLook => (0.9, 0.7, 1.2),
            NodOff => (0.0, 1.0, 0.4),
            LittleWave => (0.2, 0.4, 1.2),
            SwingFeet => (0.5, 1.0, 0.8),
            HeadTilt => (0.9, 0.8, 1.0),
            Mote => (0.5, 1.0, 0.4),
        };
        match mood {
            Working => w,
            Relaxed => r,
            Impatient => i,
        }
    }

    #[cfg(test)]
    pub fn name(self) -> &'static str {
        match self {
            Bat => "BAT",
            PullUps => "PULL-UPS",
            Drip => "DRIP",
            SwingSeat => "SWING SEAT",
            WindowWash => "WINDOW WASHER",
            Bucket => "BUCKET",
            Lean => "LEAN",
            Shove => "SHOVE",
            Knock => "KNOCK KNOCK",
            Polish => "POLISH",
            Tick => "TICK TOCK",
            Wobble => "WOBBLE",
            Square => "SQUARE",
            Triangle => "TRIANGLE SPIN",
            Bounce => "BOUNCE",
            Puddle => "PUDDLE LAUNCH",
            Mine => "MINING",
            Hammer => "ANVIL",
            Dig => "DIGGING",
            Juggle => "JUGGLING",
            Type => "TYPING",
            Tower => "BLOCK TOWER",
            Boulder => "BOULDER PUSH",
            Saw => "SAWING",
            Stir => "CAULDRON",
            Lift => "WEIGHTLIFTING",
            Wheel => "HAMSTER WHEEL",
            Telescope => "STARGAZING",
            Trampoline => "TRAMPOLINE",
            Inhale => "INHALE AND SPIT",
            Puff => "PUFF UP",
            Kick => "KICK THE BALL",
            Plane => "PAPER PLANE",
            Water => "GARDENING",
            Fish => "FISHING",
            Rope => "ROPE SWING",
            Bungee => "BUNGEE",
            YoYo => "YO-YO",
            Peek => "PEEKABOO",
            RockRoll => "JUMP THE ROCK",
            Apple => "APPLE BONK",
            Rain => "RAIN CLOUD",
            Butterfly => "BUTTERFLY",
            Bird => "BIRD VISIT",
            Spider => "SPIDER",
            Coffee => "COFFEE",
            Read => "READING",
            Bubbles => "BUBBLES",
            Guitar => "GUITAR",
            Knit => "KNITTING",
            Meditate => "MEDITATING",
            Yawn => "YAWN",
            LookAround => "LOOK AROUND",
            Sneeze => "SNEEZE",
            Nap => "NAP",
            Watch => "CHECKS WATCH",
            Tap => "FOOT TAP",
            JumpWave => "JUMP FOR ATTENTION",
            Sign => "HOLDS UP A SIGN",
            Pace => "PACING",
            Archery => "ARCHERY",
            RollSlam => "ROLL INTO A WALL",
            Treasure => "BURIED TREASURE",
            Computer => "COMPUTER",
            Snowman => "SNOWMAN",
            SpinOut => "SPIN TILL DIZZY",
            Tree => "PLANT A TREE",
            Mitosis => "SPLIT IN TWO",
            Reach => "STRETCHY ARM",
            Teleport => "TELEPORT",
            Skate => "SKATEBOARD",
            Pogo => "POGO STICK",
            Balloon => "BALLOON POP",
            Kite => "KITE",
            Paint => "PAINTING",
            Pancake => "PANCAKES",
            Hoops => "BASKETBALL",
            Drums => "DRUMS",
            MagicHat => "MAGIC HAT",
            Rocket => "ROCKET",
            BoxHide => "HIDE IN A BOX",
            Snack => "DONUT",
            Shower => "SHOWER",
            Hula => "HULA HOOP",
            Moonwalk => "MOONWALK",
            Tightrope => "TIGHTROPE",
            Peer => "PEERS DOWN AT YOU",
            Hiccups => "HICCUPS",
            Zoomies => "ZOOMIES",
            Sulk => "SULKING",
            Tantrum => "TANTRUM",
            Itch => "SCRATCH AN ITCH",
            StretchBack => "STRETCH",
            Sing => "SINGING",
            PartyHorn => "PARTY HORN",
            Slinky => "SLINKY",
            LavaLamp => "LAVA LAMP",
            Periscope => "PERISCOPE",
            Frozen => "FROZEN",
            InvisibleBox => "INVISIBLE BOX",
            Headwind => "HEADWIND",
            Boomerang => "BOOMERANG",
            Magnet => "MAGNET",
            Rewind => "REWIND",
            Plates => "SPINNING PLATES",
            Cannonball => "CANNONBALL",
            Unicycle => "UNICYCLE",
            Fireflies => "FIREFLY JAR",
            Ducklings => "DUCKLINGS",
            CatNap => "CAT NAP",
            FlySnack => "FLY SNACK",
            ShadowPuppets => "SHADOW PUPPETS",
            Mirror => "MIRROR",
            ChainReaction => "CHAIN REACTION",
            Spotlight => "SPOTLIGHT",
            JackBox => "JACK IN THE BOX",
            Vending => "VENDING MACHINE",
            ClawMachine => "CLAW MACHINE",
            Conveyor => "CONVEYOR BELT",
            Pottery => "POTTERY",
            PuzzleCube => "PUZZLE CUBE",
            BugHunt => "BUG HUNT",
            Moles => "WHACK A MOLE",
            Traffic => "TRAFFIC",
            TrainSet => "TRAIN SET",
            Sandcastle => "SANDCASTLE",
            DeepDive => "DEEP DIVE",
            HangGlider => "HANG GLIDER",
            Hammock => "HAMMOCK",
            Chimes => "WIND CHIMES",
            HighDive => "HIGH DIVE",
            Sunbathe => "SUNBATHING",
            Measure => "MEASURE",
            WallBall => "WALL BALL",
            Poster => "POSTER",
            Hourglass => "HOURGLASS",
            Cobwebs => "COBWEBS",
            Flare => "FLARE",
            Semaphore => "FLAG SIGNALS",
            Megaphone => "MEGAPHONE",
            Daisy => "DAISY",
            DeskBell => "DESK BELL",
            Rocking => "ROCKING",
            Bobbing => "BOBBING",
            DeepBreath => "DEEP BREATH",
            Daydream => "DAYDREAM",
            SlowBlink => "SLOW BLINK",
            Settle => "SETTLE IN",
            TallLook => "TALL LOOK",
            NodOff => "NODDING OFF",
            LittleWave => "LITTLE WAVE",
            SwingFeet => "SWINGS ITS FEET",
            HeadTilt => "HEAD TILT",
            Mote => "SPECK OF DUST",
        }
    }
}

/// How many quiet activities a blob remembers doing.
pub const QUIET: usize = 6;
/// How many big activities a blob remembers doing, and all of them together.
pub const MINE: usize = 30;
pub const EVERYONES: usize = 45;
/// How many things with no room nearby it can be left with, and still find one.
const CHOICE: usize = 8;

/// Everything from `all` that is not one of the latest. If that leaves too few
/// to choose from, the oldest are forgotten, one at a time: from the first list
/// until it is used up, then the next. A blob's own list goes first. It reaches
/// back further, and the rest of it is in everyone's anyway.
pub fn fresh<T: Copy + PartialEq>(all: &[T], latest: &[&[T]], choice: usize) -> Vec<T> {
    let longest: usize = latest.iter().map(|l| l.len()).sum();
    (0..=longest)
        .map(|mut forget| {
            let mut left = all.to_vec();
            for l in latest {
                let gone = forget.min(l.len());
                forget -= gone;
                left.retain(|x| !l[gone..].contains(x));
            }
            left
        })
        .find(|v| v.len() >= choice.min(all.len()))
        .unwrap_or_default()
}

/// Choose the next activity for a mood, weighted by fit: nothing any blob is
/// doing now, and nothing this blob, or any blob, did lately. Without `items`
/// there is nothing in the bar to do things to. Those would never be done, so
/// never be recent, and would crowd out the rest.
pub fn pick(mood: Mood, quiet: bool, items: bool, mine: &[Act], others: &[Act], doing: &[Act], r: f32) -> Act {
    let fits: Vec<Act> = ALL.iter().copied().filter(|a| a.quiet() == quiet && a.weight(mood) > 0.0 && (items || !a.at_item())).collect();
    let free: Vec<Act> = fits.iter().copied().filter(|a| !doing.contains(a)).collect();
    let pool = fresh(if free.is_empty() { &fits } else { &free }, &[mine, others], CHOICE);
    let total: f32 = pool.iter().map(|a| a.weight(mood)).sum();
    let mut x = r.clamp(0.0, 0.9999) * total;
    for a in &pool {
        x -= a.weight(mood);
        if x <= 0.0 {
            return *a;
        }
    }
    *pool.last().unwrap()
}

/// One frame of a solo activity.
pub fn solo(act: Act, c: &Ctx) -> Pose {
    let t = c.t;
    let (r, f, cell) = (c.r, c.face, c.cell);
    let mut p = Pose::default();
    // Activities ease out in their last 0.3 s, so they always end at home, at rest.
    let end = 1.0 - seg(t, c.dur - 0.3, c.dur);
    if let Some(q) = crate::more::solo(act, c).or_else(|| crate::breach::solo(act, c)).or_else(|| crate::stories::solo(act, c)).or_else(|| crate::calm::solo(act, c)) {
        p = q;
    } else {
    match act {
        Wobble => {
            p.wob = Some(1.0);
        }
        Square => {
            p.p = Some(7.0);
            p.wob = Some(0.1);
            p.rot = Some(smooth(seg(t, 0.2, 1.4)) * PI / 2.0 * f);
        }
        Triangle => {
            p.tri = Some(0.36);
            p.wob = Some(0.1);
            p.rot = Some(smooth(seg(t, 0.1, 1.3)) * 2.0 * PI * f);
            p.open = (t < 1.3).then_some(0.5);
            if t > 1.3 {
                // Dizzy: eyes swing side to side.
                p.gaze = Some(((t * 16.0).sin().signum() * 1.2, 0.0));
            }
        }
        Bounce => {
            for k in 0..3 {
                let a = 0.1 + k as f32 * 0.6;
                p.lift += hop(t, a, a + 0.5, r * 1.2);
                p.squash += thud(t, a + 0.5, 0.4);
            }
            p.wob = Some(0.45);
        }
        Puddle => {
            // Melt, crouch, then spring back so hard it leaves the screen.
            let melt = smooth(seg(t, 0.0, 0.9));
            let crouch = smooth(seg(t, 0.9, 1.2));
            let air = if t > 1.25 { hop(t, 1.25, 2.6, r * 5.0) } else { 0.0 };
            p.squash = if t < 1.25 { melt * 1.0 + crouch * 0.2 } else { -0.5 * (1.0 - seg(t, 1.25, 1.6)) + thud(t, 2.6, 0.7) };
            p.lift = air;
            p.wob = Some(if t < 0.9 { 0.6 } else { 0.2 });
            p.wide = t > 1.2 && t < 2.0;
            p.open = (t > 2.6 && t < 2.8).then_some(0.0);
        }
        Mine => {
            let rock_dx = f * (r + 6.0 * cell);
            let strikes = ((t - 0.8) / 0.7).floor().clamp(0.0, 6.0);
            let broken = t > 5.0;
            let gem_tint = [CYAN, PINK, VIOLET, YELLOW][(c.seed * 4.0) as usize % 4];
            if !broken {
                p.props.push(c.spr(ROCK, rock_dx, 0.0).tint(gem_tint).noflip());
                for k in 0..strikes as usize {
                    // Cracks spreading over the rock.
                    let kk = k as f32;
                    p.props.push(c.dot(rock_dx + (kk * 1.7).sin() * 2.0 * cell, cell * (2.0 + (kk * 2.3).cos() * 1.5), INK));
                }
            }
            if t > 0.5 && t < 4.9 {
                // Pickaxe: slow raise, fast strike.
                let ph = ((t - 0.8).max(0.0) % 0.7) / 0.7;
                let angle = if ph < 0.7 { lerp(1.7, -0.5, smooth(ph / 0.7)) } else { lerp(-0.5, 1.7, (ph - 0.7) / 0.3) };
                let (_, tip, handle) = c.tool(f * r * 0.6, r * 1.1, angle, r * 1.3, BROWN);
                p.props.push(handle);
                // The head sits across the end of the handle.
                let (nx, ny) = (angle.cos(), f * angle.sin());
                p.props.push(Prop::Line {
                    a: (tip.0 - nx * r * 0.5, tip.1 - ny * r * 0.5),
                    b: (tip.0 + nx * r * 0.5, tip.1 + ny * r * 0.5),
                    color: STEEL,
                    front: true,
                });
                if ph > 0.95 || ph < 0.1 {
                    p.squash += 0.2;
                }
                if t > 1.5 {
                    let since = (t - 0.8) % 0.7;
                    p.props.extend(debris(c, rock_dx, cell * 4.0, since, 3, GREY, strikes));
                }
            }
            if broken {
                p.props.extend(debris(c, rock_dx, cell * 2.0, t - 5.0, 8, GREY, 50.0));
                if t < 5.7 {
                    let u = seg(t, 5.0, 5.7);
                    let gdx = lerp(rock_dx, 0.0, u);
                    let gup = cell * 2.0 + hop(t, 5.0, 5.7, r * 1.5) + u * r;
                    p.props.push(c.spr(GEM, gdx, gup).tint(gem_tint).front());
                    p.wide = true;
                } else {
                    p.squash += thud(t, 5.7, 0.5);
                    p.open = Some(0.5);
                    if t < 6.4 {
                        p.props.push(c.spr(SPARK, 0.0, c.head() + cell));
                    }
                }
            }
            p.gaze = p.gaze.or(Some((f * 1.3, 0.4)));
        }
        Hammer => {
            let anvil_dx = f * (r + 6.0 * cell);
            p.props.push(c.spr(ANVIL, anvil_dx, 0.0));
            p.props.push(c.spr(INGOT, anvil_dx, cell * 4.0).front());
            let ph = (t % 0.5) / 0.5;
            let angle = if ph < 0.7 { lerp(1.5, -0.3, smooth(ph / 0.7)) } else { lerp(-0.3, 1.5, (ph - 0.7) / 0.3) };
            if t < c.dur - 0.4 {
                let (_, tip, handle) = c.tool(f * r * 0.6, r, angle, r * 1.1, BROWN);
                p.props.push(handle);
                p.props.push(Prop::Line { a: (tip.0 - cell, tip.1 - cell), b: (tip.0 + cell, tip.1 + cell), color: DARK, front: true });
                if ph < 0.15 {
                    for k in 0..3 {
                        let a = k as f32 * 1.1 + t * 7.0;
                        p.props.push(c.dot(anvil_dx + a.cos() * cell * 3.0, cell * 5.0 + a.sin().abs() * cell * 3.0, YELLOW));
                    }
                    p.squash += 0.15;
                }
            }
            p.gaze = Some((f * 1.2, 0.5));
        }
        Dig => {
            // Dig down into the bar, vanish, pop out with treasure.
            let depth = smooth(seg(t, 0.4, 2.8)) * r * 1.3;
            let pop = hop(t, 3.4, 4.2, r * 1.6);
            p.lift = if t < 3.4 { -depth } else { -depth * (1.0 - seg(t, 3.4, 3.6)) + pop };
            p.sink = t < 3.6;
            if t < 2.8 {
                let ph = (t * 3.0) % 1.0;
                let (_, _, shovel) = c.tool(f * r * 0.5, r * 0.9 - depth, lerp(2.4, 1.2, ph), r * 1.1, BROWN);
                p.props.push(shovel);
                p.props.extend(debris(c, -f * r * 0.8, 0.0, ph * 0.5, 3, BROWN, (t * 3.0).floor()));
            }
            if t > 3.4 && t < 5.2 {
                p.props.push(c.spr(COIN, 0.0, p.lift + r * 2.2).front());
                p.wide = true;
            }
            if t > 5.2 {
                p.open = Some(0.5);
                p.squash += thud(t, 5.2, 0.4);
            }
            p.squash += thud(t, 4.2, 0.6);
        }
        Juggle => {
            let h = r * 2.0;
            let w = r * 0.9;
            for i in 0..3 {
                let phase = t * 1.6 + i as f32 / 3.0;
                let s = phase.fract();
                let leg = phase.floor() as i32 % 2;
                let x = if leg == 0 { lerp(-w, w, s) } else { lerp(w, -w, s) };
                let up = c.head() * 0.8 + 4.0 * h * s * (1.0 - s);
                p.props.push(c.spr(BALL, x, up).tint([RED, YELLOW, BLUE][i]).front().noflip());
            }
            p.squash = 0.06 * (t * 9.6).sin();
            p.gaze = Some(((t * 3.2).sin() * 0.8, -1.0));
        }
        Type => {
            p.props.push(c.spr(LAPTOP, f * r * 0.7, 0.0).front());
            p.squash = 0.05 * (t * 22.0).sin().abs();
            p.gaze = Some((f * 0.7, 0.8));
            for k in 0..3 {
                if c.rnd((t * 12.0).floor() + k as f32) > 0.5 {
                    p.props.push(c.dot(f * r * 0.7 + (k as f32 - 1.0) * cell * 2.0, cell, WHITE));
                }
            }
            if t > 3.2 && t < 4.2 {
                p.props.push(c.spr(BULB, -f * r * 0.8, c.head()).front());
                p.wide = true;
                p.gaze = Some((0.0, -1.0));
            }
        }
        Tower => {
            let base = f * (r + 5.0 * cell);
            let colors = [RED, YELLOW, BLUE, ORANGE];
            let placed = ((t - 0.4) / 1.4).floor().clamp(0.0, 4.0) as usize;
            let toppling = t > 6.2;
            for k in 0..placed.min(4) {
                let (mut dx, mut up) = (base, k as f32 * 3.0 * cell);
                if toppling {
                    let u = seg(t, 6.2, 7.4);
                    dx += f * u * (k as f32 + 1.0) * cell * 3.0;
                    up = (up - u * u * r * 4.0).max(0.0);
                }
                p.props.push(c.spr(BLOCK, dx, up).tint(colors[k]).noflip());
            }
            if !toppling && placed < 4 {
                // The block in flight, from head to stack top.
                let u = ((t - 0.4) / 1.4).fract();
                if t > 0.4 {
                    let dx = lerp(0.0, base, u);
                    let up = lerp(c.head(), placed as f32 * 3.0 * cell, u) + 4.0 * r * u * (1.0 - u);
                    p.props.push(c.spr(BLOCK, dx, up).tint(colors[placed]).front().noflip());
                }
                p.squash = 0.15 * (1.0 - u);
            }
            if toppling {
                p.wide = t < 7.0;
                if t > 6.6 {
                    p.props.push(c.spr(SWEAT, -f * r * 0.9, c.head() * 0.9).front());
                }
            }
            p.gaze = Some((f * 1.2, if toppling { 0.6 } else { -0.4 }));
        }
        Boulder => {
            let push = smooth(seg(t, 0.8, 4.2));
            let roll = seg(t, 4.2, 5.6);
            let bdx = f * (r + 6.0 * cell + push * r * 2.5 + roll * r * 8.0);
            if roll < 1.0 {
                p.props.push(c.spr(BOULDER, bdx, 0.0).noflip());
            }
            p.dx = f * push * r * 2.5 * (1.0 - seg(t, 4.4, 5.6));
            p.squash = if t > 0.8 && t < 4.2 { -0.15 + 0.08 * (t * 9.0).sin() } else { 0.0 };
            p.p = Some(if t > 0.8 && t < 4.2 { 3.5 } else { 2.0 });
            if t > 1.5 && t < 4.2 {
                p.props.push(c.spr(SWEAT, -f * r * 0.8, c.head() * 0.9).front());
            }
            p.open = (t > 0.8 && t < 4.2).then_some(0.5);
            p.gaze = Some((f * 1.3, 0.0));
        }
        Saw => {
            let log_dx = f * (r + 6.0 * cell);
            if t < 3.8 {
                p.props.push(c.spr(LOG, log_dx, 0.0));
                let stroke = (t * 7.0).sin() * cell * 2.0;
                let depth = seg(t, 0.4, 3.8) * cell * 2.0;
                let y = cell * 3.5 - depth;
                p.props.push(Prop::Line { a: c.at(log_dx + stroke - cell * 3.0, y + cell), b: c.at(log_dx + stroke + cell * 3.0, y), color: STEEL, front: true });
                p.props.push(c.dot(log_dx + stroke * 0.5, (t * 5.0).fract() * -cell, TAN));
                p.squash = 0.06 * (t * 14.0).sin();
            } else {
                let u = seg(t, 3.8, 4.4);
                p.props.push(c.spr(HALF_LOG, log_dx - f * cell * (2.0 + u * 2.0), 0.0));
                p.props.push(c.spr(HALF_LOG, log_dx + f * cell * (2.0 + u * 2.0), 0.0));
                p.lift = hop(t, 4.0, 4.6, r * 0.8);
                p.open = Some(0.5);
            }
            p.gaze = Some((f * 1.2, 0.6));
        }
        Stir => {
            let pot_dx = f * (r + 6.0 * cell);
            p.props.push(c.spr(CAULDRON, pot_dx, 0.0));
            let a = t * 5.0;
            let tip = c.at(pot_dx + a.cos() * cell * 2.0, cell * 4.5);
            p.props.push(Prop::Line { a: tip, b: (tip.0 - f * cell * 2.0, tip.1 - cell * 5.0), color: BROWN, front: true });
            for k in 0..4 {
                let life = (t * 0.9 + k as f32 * 0.25).fract();
                p.props.push(c.dot(pot_dx + (k as f32 - 1.5) * cell * 1.5, cell * (5.0 + life * 6.0), if life > 0.8 { WHITE } else { LEAF }));
            }
            if t > 4.4 && t < 5.4 {
                let u = seg(t, 4.4, 5.4);
                for k in 0..6 {
                    let a = k as f32 * PI / 3.0;
                    p.props.push(c.spr(PUFF, pot_dx + a.cos() * u * r * 1.2, cell * 6.0 + a.sin().abs() * u * r * 1.5).front().noflip());
                }
                p.wide = true;
                p.squash = thud(t, 4.6, 0.4);
            }
            p.gaze = Some((f * 1.2, 0.5));
        }
        Lift => {
            let up_u = smooth(seg(t, 1.0, 2.2));
            let dropped = t > 3.6;
            let bar_up = if dropped { lerp(c.head() + cell, 0.0, seg(t, 3.6, 3.9)) } else { lerp(cell * 1.5, c.head() + cell, up_u) };
            if t < c.dur - 0.5 {
                p.props.push(c.spr(BARBELL, 0.0, bar_up).front().noflip());
            }
            p.squash = if t < 1.0 { 0.35 * seg(t, 0.3, 1.0) } else if !dropped { -0.25 * up_u + 0.05 * (t * 30.0).sin() } else { thud(t, 3.7, 0.5) };
            p.open = (t > 1.0 && !dropped).then_some(0.0);
            if t > 2.4 && !dropped {
                p.props.push(c.spr(SWEAT, f * r, c.head() * 0.8).front());
            }
            p.wide = dropped && t < 4.2;
        }
        Wheel => {
            let speed = smooth(seg(t, 0.3, 1.5)) * (1.0 - smooth(seg(t, 4.6, 5.6)));
            let spin = t * 7.0 * speed;
            let cy = r * 0.95;
            let rad = r * 1.45 * smooth(seg(t, 0.0, 0.4)) * (1.0 - seg(t, 5.6, 5.9));
            for k in 0..24 {
                let a = k as f32 / 24.0 * 2.0 * PI;
                p.props.push(c.dot(a.cos() * rad, cy + a.sin() * rad, STEEL));
            }
            for k in 0..4 {
                let a = spin + k as f32 * PI / 2.0;
                p.props.push(Prop::Line { a: c.at(0.0, cy), b: c.at(a.cos() * rad, cy + a.sin() * rad), color: DARK, front: false });
            }
            p.squash = 0.12 * (t * 18.0 * speed.max(0.2)).sin() * speed;
            p.dx = f * speed * cell;
            p.gaze = Some((f * 1.3, 0.0));
        }
        Telescope => {
            let tdx = f * (r + 2.0 * cell);
            p.props.push(Prop::Line { a: c.at(tdx, 0.0), b: c.at(tdx - cell * 2.0, cell * 4.0), color: BROWN, front: false });
            p.props.push(Prop::Line { a: c.at(tdx + cell * 2.0, 0.0), b: c.at(tdx, cell * 4.0), color: BROWN, front: false });
            let lean = smooth(seg(t, 0.5, 1.2)) * (1.0 - smooth(seg(t, 4.2, 4.8)));
            p.dx = f * lean * cell * 2.0;
            let base = c.at(tdx - f * cell, cell * 4.0);
            let tip = (base.0 + f * cell * 5.0, base.1 - cell * 6.0);
            p.props.push(Prop::Line { a: base, b: tip, color: STEEL, front: true });
            p.props.push(Prop::Line { a: (base.0 + cell, base.1), b: (tip.0 + cell, tip.1), color: DARK, front: true });
            if t > 2.0 && t < 4.2 && (t * 4.0).fract() < 0.6 {
                p.props.push(Prop::Spr { s: STAR, x: tip.0 + f * cell * 3.0, y: tip.1 - cell * 2.0, flip: false, tint: YELLOW, front: true });
            }
            p.gaze = Some((f * 1.5, -1.0));
            p.open = (lean > 0.9 && t > 2.0).then_some(0.5);
        }
        Trampoline => {
            p.props.push(c.spr(TRAMPOLINE, 0.0, 0.0).front().noflip());
            let hops = [(0.3, 1.0, r * 1.2), (1.0, 1.9, r * 2.2), (1.9, 3.0, r * 3.5), (3.0, 4.6, r * 9.0)];
            for &(a, b, h) in &hops {
                p.lift += hop(t, a, b, h);
                p.squash += thud(t, b, 0.5);
            }
            // The last one goes off the top of the screen; it spins on the way.
            if t > 3.0 && t < 4.6 {
                p.tri = Some(0.25);
                p.rot = Some(seg(t, 3.0, 4.6) * 4.0 * PI * f);
                p.wide = true;
            }
            p.lift += 2.0 * cell;
        }
        Inhale => {
            let thing = [(APPLE, RED), (STAR, YELLOW), (FISH, ORANGE)][(c.seed * 3.0) as usize % 3];
            let pull = smooth(seg(t, 1.0, 2.4));
            let start = f * r * 4.0;
            if t < 2.4 {
                let dx = lerp(start, 0.0, pull);
                p.props.push(c.spr(thing.0, dx, r * 0.6).tint(thing.1).front());
                if t > 0.6 {
                    for k in 0..4 {
                        let s = (t * 3.0 + k as f32 * 0.25).fract();
                        p.props.push(c.dot(lerp(start * 1.1, r * f, s), r * (0.3 + 0.4 * (k as f32 * 1.7).sin().abs()), GREY));
                    }
                }
                p.squash = -0.1;
                p.p = Some(2.0);
                p.dx = f * cell * pull;
                p.open = Some(0.0);
            } else if t < 3.6 {
                p.scale = 1.0 + 0.25 * smooth(seg(t, 2.4, 2.7));
                p.squash = thud(t, 2.4, 0.3);
                p.open = Some(0.5);
            } else {
                let u = seg(t, 3.6, 4.6);
                p.scale = 1.25 - 0.25 * smooth(seg(t, 3.6, 3.8));
                p.squash = thud(t, 3.6, -0.4);
                if u < 1.0 {
                    p.props.push(Prop::Spr { s: BIG_STAR, x: c.home + f * (r + u * r * 8.0), y: c.ground - r * 0.6, flip: false, tint: YELLOW, front: true });
                }
                p.wide = t < 4.0;
            }
            p.gaze = Some((f * 1.4, 0.0));
        }
        Puff => {
            let swell = smooth(seg(t, 0.2, 1.2)) * (1.0 - smooth(seg(t, 4.6, 5.0)));
            p.scale = 1.0 + 0.45 * swell;
            p.lift = swell * (r * 0.8 + (t * 3.0).sin() * r * 0.3);
            p.dx = swell * (t * 1.5).sin() * r * 0.8;
            p.wob = Some(0.1);
            p.p = Some(2.0);
            p.open = Some(if swell > 0.5 { 0.5 } else { 1.0 });
            if t > 4.6 && t < 5.4 {
                let u = seg(t, 4.6, 5.4);
                for k in 0..3 {
                    p.props.push(c.spr(PUFF, -f * (r + u * r * 2.0 + k as f32 * cell * 2.0), r).noflip());
                }
                p.squash = thud(t, 5.0, 0.5);
            }
        }
        Kick => {
            // A ball rolls in; it gets booted off over the screen.
            let roll = seg(t, 0.0, 1.6);
            let kicked = t > 1.8;
            let (bdx, bup) = if !kicked {
                (lerp(f * r * 10.0, f * (r + cell * 2.0), smooth(roll)), 0.0)
            } else {
                let u = seg(t, 1.8, 3.6);
                (f * (r + cell * 2.0 + u * r * 14.0), hop(t, 1.8, 3.6, r * 3.0) - u * u * c.below * 0.6)
            };
            if t < 3.6 {
                p.props.push(c.spr(BALL, bdx, bup).tint(WHITE).front().noflip());
            }
            p.dx = f * hop(t, 1.4, 2.0, cell * 3.0);
            p.squash = if t > 1.4 && t < 1.8 { 0.3 } else { thud(t, 1.8, -0.3) };
            p.gaze = Some((if kicked { f * 1.4 } else { (bdx / (r * 4.0)).clamp(-1.4, 1.4) }, if kicked { -0.6 } else { 0.4 }));
            p.wide = kicked && t < 2.6;
        }
        Plane => {
            if t < 1.0 {
                p.props.push(c.spr(PLANE, f * r * 0.5, c.head()).front());
                p.squash = 0.2 * seg(t, 0.4, 1.0);
            } else {
                let u = seg(t, 1.0, 5.4);
                let x = f * (r + u * r * 12.0);
                let up = c.head() - u * (c.bar_h + c.below * 0.5) + (u * 2.0 * PI * 1.5).sin() * r * 1.5;
                if u < 1.0 {
                    p.props.push(c.spr(PLANE, x, up).front());
                }
                p.squash = thud(t, 1.0, -0.3);
                p.gaze = Some((f * 1.4, (u * 3.0).min(1.0)));
            }
        }
        Water => {
            let pot_dx = f * (r + 5.0 * cell);
            p.props.push(c.spr(POT, pot_dx, 0.0).noflip());
            let grow = smooth(seg(t, 1.2, 5.2));
            let stem = (grow * 5.0).round() as i32;
            for k in 0..stem {
                p.props.push(c.dot(pot_dx, cell * (3.5 + k as f32), LEAF));
            }
            if stem >= 3 {
                p.props.push(c.dot(pot_dx - cell, cell * 5.5, LEAF));
                p.props.push(c.dot(pot_dx + cell, cell * 6.5, LEAF));
            }
            if t > 5.2 {
                p.props.push(c.spr(STAR, pot_dx, cell * (3.0 + stem as f32)).tint(PINK).noflip());
                p.lift = hop(t, 5.4, 6.0, r * 0.7);
                p.open = Some(0.5);
            } else if t > 0.6 {
                p.props.push(c.spr(CAN, f * r * 0.9, r * 1.4).front());
                for k in 0..3 {
                    let s = (t * 2.5 + k as f32 / 3.0).fract();
                    p.props.push(c.dot(lerp(f * (r * 1.3), pot_dx, s), lerp(r * 1.3, cell * 3.0, s), CYAN));
                }
            }
            p.gaze = Some((f * 1.2, 0.4));
        }
        Fish => {
            // Cast off the edge of the bar into the screen, wait, catch, eat.
            let depth = c.bar_h - c.ground + c.below.min(160.0) * 0.55;
            let rod_grip = (f * r * 0.7, r * 0.9);
            let bite = t > 5.0 && t < 5.6;
            let yank = seg(t, 5.6, 5.9);
            let angle = if t < 0.8 { lerp(-0.4, 0.9, seg(t, 0.2, 0.8)) } else { lerp(0.9, -0.2, yank) };
            let (_, tip, rod) = c.tool(rod_grip.0, rod_grip.1, angle, r * 1.6, TAN);
            if t < 7.6 {
                p.props.push(rod);
            }
            let fish_tint = [ORANGE, PINK, CYAN, YELLOW][(c.seed * 4.0) as usize % 4];
            if t > 0.8 && t < 5.6 {
                let cast = smooth(seg(t, 0.8, 1.6));
                let bob = if bite { (t * 30.0).sin() * cell } else { (t * 2.0).sin() * cell * 0.5 };
                let float = (tip.0 + f * r * 0.8, tip.1 + cast * (depth + r) + bob);
                p.props.push(Prop::Line { a: tip, b: float, color: GREY, front: true });
                p.props.push(Prop::Dot { x: float.0, y: float.1, color: RED, front: true });
                p.props.push(Prop::Dot { x: float.0, y: float.1 - cell, color: WHITE, front: true });
                p.gaze = Some((f * 1.2, 1.0));
                if bite {
                    p.wide = true;
                }
            }
            if t > 5.6 && t < 7.0 {
                // The fish arcs up out of the screen and into the blob.
                let u = seg(t, 5.6, 7.0);
                let from = (tip.0 + f * r * 0.8, tip.1 + depth);
                let x = lerp(from.0, c.home, u);
                let y = lerp(from.1, c.ground - r, u) - 4.0 * r * 2.0 * u * (1.0 - u);
                p.props.push(Prop::Spr { s: FISH, x, y, flip: f > 0.0, tint: fish_tint, front: true });
                p.gaze = Some(((x - c.home).signum() * 1.2, -1.0));
                p.wide = true;
            }
            if t > 7.0 {
                p.squash = thud(t, 7.0, 0.5);
                p.scale = 1.0 + 0.15 * (1.0 - seg(t, 7.0, 8.0));
                p.open = Some(0.5);
                if t > 7.4 && t < 8.4 {
                    p.props.push(c.spr(HEART, 0.0, c.head() + cell).front().noflip());
                }
            }
        }
        Rope => {
            // A rope drops from the bar; slide down, swing, climb back.
            let anchor = (c.home + f * r * 0.5, c.bar_h);
            let len = (c.below * 0.5).clamp(r * 3.0, r * 7.0);
            let unroll = smooth(seg(t, 0.0, 0.6)) * (1.0 - smooth(seg(t, 7.4, 8.0)));
            let down = smooth(seg(t, 0.6, 1.4)) * (1.0 - smooth(seg(t, 6.0, 7.2)));
            let amp = 0.9 * smooth(seg(t, 1.4, 2.4)) * (1.0 - smooth(seg(t, 5.2, 6.0)));
            let theta = amp * (2.0 * PI * (t - 1.4) / 1.6).sin();
            let along = lerp(0.0, len, down);
            let end = (anchor.0 + along * theta.sin(), anchor.1 + along * theta.cos());
            let rope_end = (anchor.0 + len * unroll * theta.sin(), anchor.1 + len * unroll * theta.cos());
            p.props.push(Prop::Line { a: anchor, b: rope_end, color: TAN, front: false });
            if down > 0.0 {
                // Hop from the bar onto the rope rather than appearing on it.
                let k = smooth((down / 0.3).min(1.0));
                let on_bar = (c.home, c.ground - r * 0.86);
                p.center = Some((lerp(on_bar.0, end.0, k), lerp(on_bar.1, end.1 + r * 0.7, k)));
                p.squash = -0.15 - 0.15 * (theta.abs() / 0.9);
                p.wide = theta.abs() > 0.7;
                p.gaze = Some(((theta * 2.0).clamp(-1.4, 1.4), 0.3));
                p.open = (theta.abs() < 0.2 && amp > 0.5).then_some(0.5);
            } else {
                p.gaze = Some((f * 0.6, 0.8));
            }
        }
        Bungee => {
            let anchor = (c.home, c.bar_h);
            let depth = c.below.min(200.0) * 0.55;
            let fall = seg(t, 0.6, 1.2);
            let spring_t = (t - 1.2).max(0.0);
            let bounce = if t < 1.2 { fall * fall } else { 1.0 - 0.45 * (-spring_t * 1.4).exp() * (spring_t * 7.0).sin().abs() };
            let reel = smooth(seg(t, 4.4, 5.6));
            let below = depth * bounce * (1.0 - reel);
            if t > 0.5 && t < 5.6 {
                let center = (anchor.0, anchor.1 + below.max(0.0) - r * 0.2);
                p.center = Some(center);
                p.props.push(Prop::Line { a: anchor, b: (center.0, center.1 - r * 0.8), color: VIOLET, front: false });
                p.squash = if t < 1.2 { -0.4 } else { 0.25 * (spring_t * 7.0).cos() * (-spring_t * 1.4).exp() };
                p.wide = t < 1.8;
                p.open = (t > 2.0 && t < 4.4).then_some(0.5);
                p.gaze = Some((0.0, 1.0));
            } else {
                p.lift = hop(t, 0.1, 0.6, r * 0.6);
            }
            p.squash += thud(t, 5.6, 0.4);
        }
        YoYo => {
            let hand = c.at(f * r * 0.7, r * 0.6);
            let depth = (c.bar_h - c.ground + c.below.min(120.0) * 0.5) * pulse(t - 0.3, 1.2) * (t > 0.3 && t < c.dur - 0.5) as u8 as f32;
            let yo = (hand.0, hand.1 + depth + cell * 2.0);
            p.props.push(Prop::Line { a: hand, b: yo, color: WHITE, front: true });
            p.props.push(Prop::Spr { s: BALL, x: yo.0, y: yo.1 + cell, flip: false, tint: RED, front: true });
            p.squash = 0.15 * (2.0 * PI * (t - 0.3) / 1.2).cos().max(0.0);
            p.gaze = Some((f * 0.8, 1.0));
        }
        Peek => {
            let down = smooth(seg(t, 0.2, 1.0));
            let peek = smooth(seg(t, 2.0, 2.6));
            let boo = hop(t, 3.6, 4.3, r * 1.4);
            p.lift = if t < 3.6 { -r * 2.4 * down + r * 1.3 * peek } else { boo + lerp(-r * 1.1, 0.0, seg(t, 3.6, 3.75)) };
            p.sink = t < 3.75;
            p.gaze = Some(((t * 1.7).sin() * 1.3, -0.2));
            p.wide = t > 3.6 && t < 4.4;
            if t > 3.7 && t < 4.4 {
                p.props.push(c.spr(EXCL, f * r * 1.1, c.head() + boo).front().noflip());
            }
        }
        RockRoll => {
            let x = lerp(f * r * 10.0, -f * r * 10.0, seg(t, 0.2, 3.6));
            let spin = t * 8.0;
            p.props.push(c.spr(ROCK, x, 0.0).tint(DARK).front().noflip());
            p.props.push(c.dot(x + spin.cos() * cell * 1.5, cell * 3.0 + spin.sin() * cell * 1.5, INK));
            let jump_at = 1.9 - 0.25;
            p.squash = if t > jump_at - 0.3 && t < jump_at { 0.35 } else { thud(t, jump_at + 0.6, 0.45) };
            p.lift = hop(t, jump_at, jump_at + 0.6, r * 1.6);
            p.wide = t > 1.0 && t < jump_at + 0.6;
            p.gaze = Some((((x / (r * 3.0)).clamp(-1.4, 1.4)), 0.5));
        }
        Apple => {
            let fall = seg(t, 0.6, 1.0);
            let head_up = c.head() + cell;
            if t < 1.0 {
                p.props.push(c.spr(APPLE, 0.0, lerp(c.ground + 2.0 * cell, head_up, fall * fall)).front().noflip());
            } else if t < 4.0 {
                let roll = seg(t, 1.0, 1.5);
                p.props.push(c.spr(APPLE, f * (r + cell * 2.0) * roll, hop(t, 1.0, 1.5, r * 0.8) + head_up * (1.0 - roll)).front().noflip());
            } else if t < 4.6 {
                let u = seg(t, 4.0, 4.6);
                p.props.push(c.spr(APPLE, f * (r + cell * 2.0) * (1.0 - u), r * 0.6 * u).front().noflip());
            }
            p.squash = thud(t, 1.0, 0.8) + thud(t, 4.6, 0.3);
            if t > 1.0 && t < 3.0 {
                for k in 0..3 {
                    let a = t * 6.0 + k as f32 * 2.0 * PI / 3.0;
                    p.props.push(c.spr(STAR, a.cos() * r * 0.9, c.head() * 0.85 + a.sin() * cell * 1.5).front().noflip());
                }
                p.open = Some(0.0);
            }
            if t > 3.0 && t < 4.6 {
                p.gaze = Some((f * 1.3, 0.4));
            }
            if t > 4.6 {
                p.open = Some(0.5);
                p.scale = 1.0 + 0.1 * (1.0 - seg(t, 4.6, 5.4));
            }
        }
        Rain => {
            let drift = seg(t, 4.8, 5.8);
            let cloud_x = f * drift * r * 6.0;
            p.props.push(Prop::Spr { s: CLOUD, x: c.home + cloud_x, y: 3.0 * cell, flip: false, tint: GREY, front: false });
            let umbrella = t > 1.4 && t < 5.4;
            if drift < 0.6 {
                for k in 0..5 {
                    let s = (t * 2.5 + k as f32 * 0.21).fract();
                    let x = cloud_x + (k as f32 - 2.0) * cell * 1.6;
                    let stop = if umbrella { c.head() + cell * 3.0 } else { c.head() * 0.8 };
                    let y = lerp(c.ground - 3.0 * cell, c.ground - stop, s);
                    p.props.push(Prop::Dot { x: c.home + x, y, color: CYAN, front: true });
                }
            }
            if umbrella {
                p.props.push(c.spr(UMBRELLA, 0.0, c.head() + cell * 2.0).front().noflip());
                p.props.push(Prop::Line { a: c.at(0.0, c.head() + cell * 2.0), b: c.at(f * cell, c.head() * 0.6), color: DARK, front: true });
                p.gaze = Some((0.0, -1.0));
            } else if t > 0.6 {
                p.wob = Some(0.2);
                p.squash = 0.15 + 0.05 * (t * 40.0).sin();
                p.open = Some(0.0);
            }
        }
        Butterfly => {
            let leaving = seg(t, 4.2, 6.0);
            let bx = (t * 1.3).sin() * r * 2.5 + f * leaving * r * 8.0;
            let by = c.head() + cell * 2.0 + (t * 2.7).sin() * cell * 2.0 + leaving * r * 3.0;
            let sprite = if (t * 8.0).fract() < 0.5 { FLY_OPEN } else { FLY_SHUT };
            p.props.push(c.spr(sprite, bx, by).tint(PINK).front().noflip());
            let lunge = hop(t, 3.4, 4.2, r * 1.6);
            p.lift = lunge;
            p.dx = if t > 3.4 && t < 4.6 { bx.clamp(-r * 2.0, r * 2.0) * smooth(seg(t, 3.4, 3.8)) * (1.0 - seg(t, 4.2, 4.6)) } else { 0.0 };
            p.squash = thud(t, 4.2, 0.4);
            let rel = bx - p.dx;
            p.gaze = Some(((rel / (r * 1.2)).clamp(-1.4, 1.4), -1.0));
            p.wide = t > 3.3 && t < 4.3;
        }
        Bird => {
            let arrive = smooth(seg(t, 0.3, 1.5));
            let leave = seg(t, 4.6, 5.8);
            let bx = lerp(f * r * 6.0, 0.0, arrive) - f * leave * r * 7.0;
            let by = lerp(c.head() + r * 1.5, c.head(), arrive) + leave * r * 2.5 + hop(t, 2.4, 2.7, cell * 2.0) + hop(t, 3.0, 3.3, cell * 2.0);
            let flying = arrive < 1.0 || leave > 0.0;
            let sprite = if flying && (t * 8.0).fract() < 0.5 { BIRD_UP } else { BIRD_DOWN };
            p.props.push(Prop::Spr { s: sprite, x: c.home + bx, y: c.ground - by, flip: if leave > 0.0 { f > 0.0 } else { f < 0.0 }, tint: BLUE, front: true });
            if t > 3.6 && t < 4.4 {
                p.props.push(c.spr(NOTE, f * r * 1.4, c.head() + cell * 3.0).tint(WHITE).front().noflip());
            }
            p.gaze = Some(((bx / r).clamp(-1.2, 1.2), -1.0));
            p.wide = t > 1.3 && t < 2.0;
            p.squash = thud(t, 1.5, 0.25);
        }
        Spider => {
            let drop = smooth(seg(t, 0.3, 1.5)) * (1.0 - smooth(seg(t, 3.4, 4.4)));
            let sx = f * r * 1.1;
            let sy = lerp(0.0, c.ground - r * 1.1, drop) + (t * 4.0).sin() * cell * drop;
            p.props.push(Prop::Line { a: (c.home + sx, 0.0), b: (c.home + sx, sy), color: WHITE, front: true });
            p.props.push(Prop::Spr { s: SPIDER, x: c.home + sx, y: sy + 2.0 * cell, flip: false, tint: GREY, front: true });
            let startle = smooth(seg(t, 1.4, 1.6)) * (1.0 - smooth(seg(t, 4.2, 4.8)));
            p.dx = -f * startle * r * 0.8;
            p.lift = hop(t, 1.4, 1.8, r * 0.8);
            p.wide = t > 1.4 && t < 3.8;
            p.gaze = Some((f * 1.3, if t < 1.4 { -1.0 } else { 0.0 }));
            p.squash = thud(t, 4.8, 0.3);
        }
        Coffee => {
            let sip = |a: f32| smooth(seg(t, a, a + 0.4)) * (1.0 - smooth(seg(t, a + 1.0, a + 1.4)));
            let s = sip(1.2).max(sip(3.0));
            let mug = (f * lerp(r * 1.2, r * 0.75, s), lerp(r * 0.4, r * 0.9, s));
            p.props.push(c.spr(MUG, mug.0, mug.1).front());
            if s < 0.3 {
                for k in 0..3 {
                    let life = (t * 0.8 + k as f32 / 3.0).fract();
                    p.props.push(c.dot(mug.0 + (life * 8.0 + k as f32).sin() * cell, mug.1 + cell * (3.0 + life * 5.0), WHITE));
                }
            }
            p.open = Some(if s > 0.5 { 0.0 } else if t > 2.6 { 0.5 } else { 1.0 });
            p.squash = 0.1 * s;
            p.gaze = Some((f * 0.8, 0.3));
        }
        Read => {
            let flip_page = (t > 2.4 && t < 2.7) || (t > 4.4 && t < 4.7);
            // Held off to the side, so the face stays visible while it reads.
            p.props.push(c.spr(if flip_page { BOOK_FLIP } else { BOOK }, f * (r + cell * 2.0), 0.0).front().noflip());
            let line = (t / 0.9).fract();
            p.gaze = Some((f * lerp(0.6, 1.4, line), 0.8 + 0.2 * ((t / 0.9).floor() % 2.0)));
            p.squash = 0.05;
        }
        Bubbles => {
            p.props.push(c.line(c.at(f * r * 0.6, r * 0.6), c.at(f * r * 1.3, r * 1.2), BROWN).front());
            p.props.push(c.spr(BUBBLE, f * r * 1.4, r * 1.2).front());
            for k in 0..5 {
                let birth = k as f32 * 0.9 + 0.3;
                let age = t - birth;
                if (0.0..1.8).contains(&age) {
                    let x = f * (r * 1.4 + age * r * 1.4) + (age * 5.0 + k as f32).sin() * cell;
                    let up = r * 1.2 + age * r * 0.6 - age * age * r * 0.9;
                    let sprite = if age > 1.6 { SPARK } else { BUBBLE };
                    p.props.push(c.spr(sprite, x, up).front().noflip());
                }
                if (0.0..0.2).contains(&age) {
                    p.scale = 1.06;
                }
            }
            p.gaze = Some((f * 1.3, -0.2));
        }
        Guitar => {
            p.props.push(c.spr(GUITAR, f * r * 0.2, r * 0.5).front());
            let beat = (t / 0.4).fract();
            p.squash = 0.12 * (1.0 - beat) * (1.0 - beat);
            p.open = Some(0.5);
            for k in 0..3 {
                let birth = (t / 1.2).floor() * 1.2 - k as f32 * 1.2;
                let age = t - birth;
                if birth >= 0.0 && age < 2.4 {
                    let tint = [WHITE, YELLOW, PINK][((birth / 1.2) as usize) % 3];
                    p.props.push(c.spr(NOTE, -f * (r + age * r * 0.6), r + age * r * 0.4).tint(tint).front().noflip());
                }
            }
        }
        Knit => {
            let click = (t * 5.0).sin();
            let base = c.at(0.0, r * 0.7);
            p.props.push(Prop::Line { a: (base.0 - r * 0.8, base.1 - r * 0.4 * click), b: (base.0 + r * 0.6, base.1 + cell), color: STEEL, front: true });
            p.props.push(Prop::Line { a: (base.0 + r * 0.8, base.1 + r * 0.4 * click), b: (base.0 - r * 0.6, base.1 + cell), color: STEEL, front: true });
            let rows = (seg(t, 0.5, 5.6) * 6.0) as i32;
            for k in 0..rows {
                for j in -1..=1 {
                    p.props.push(Prop::Dot { x: base.0 + j as f32 * cell, y: base.1 + cell * (2.0 + k as f32), color: if k % 2 == 0 { PINK } else { RED }, front: true });
                }
            }
            p.props.push(c.spr(YARN, -f * (r + cell * 2.0), 0.0));
            p.gaze = Some((0.0, 1.0));
        }
        Meditate => {
            p.lift = smooth(seg(t, 0.4, 1.4)) * (1.0 - smooth(seg(t, 5.0, 5.8))) * (r * 0.6 + (t * 2.0).sin() * cell);
            p.open = Some(0.0);
            p.wob = Some(0.05);
            p.p = Some(2.0);
            for k in 0..3 {
                let a = t * 1.5 + k as f32 * 2.0 * PI / 3.0;
                p.props.push(c.spr(SPARK, a.cos() * r * 1.5, p.lift + r * 0.9 + a.sin() * cell * 2.0).noflip());
            }
        }
        Yawn => {
            let stretch = smooth(seg(t, 0.2, 1.4)) * (1.0 - smooth(seg(t, 2.2, 2.8)));
            p.squash = -0.45 * stretch + thud(t, 2.8, 0.3);
            p.open = Some(if stretch > 0.3 { 0.0 } else if t > 2.8 { 0.5 } else { 1.0 });
            p.wob = Some(0.15);
        }
        LookAround => {
            let g = crate::stories::track(t, &[(0.3, 0.0), (0.9, 1.4), (1.8, 1.4), (2.6, -1.4), (3.6, -1.4), (4.2, 0.0)]);
            p.gaze = Some((g * c.face, -0.2));
            p.dx = g * c.face * cell * 0.7;
        }
        Sneeze => {
            let build = smooth(seg(t, 0.0, 1.3));
            if t < 1.4 {
                p.squash = -0.4 * build;
                p.open = Some(lerp(1.0, 0.25, build));
                p.dx = -f * build * cell;
            } else {
                p.squash = thud(t, 1.4, 0.8);
                p.dx = f * cell * 2.0 * (1.0 - seg(t, 1.4, 2.2));
                p.open = (t < 1.8).then_some(0.0);
                let u = seg(t, 1.4, 2.0);
                if u < 1.0 {
                    for k in 0..4 {
                        p.props.push(c.dot(f * (r + u * r * (1.5 + k as f32 * 0.4)), r * (0.5 + k as f32 * 0.15) - u * r * 0.3, CYAN));
                    }
                }
            }
        }
        Nap => {
            let doze = smooth(seg(t, 0.2, 1.4));
            p.squash = 0.4 * doze * (1.0 - seg(t, 6.0, 6.3)) + 0.05 * (t * 1.8).sin() * doze;
            p.open = Some(if t < 6.0 { 1.0 - doze } else { 1.0 });
            p.wob = Some(0.05);
            for k in 0..3 {
                let age = (t - 1.4 - k as f32 * 1.1).rem_euclid(3.3);
                if t > 1.4 + k as f32 * 1.1 && t < 6.0 {
                    p.props.push(c.spr(ZED, f * (r * 0.8 + age * r * 0.5), r + age * r * 0.4).front().noflip());
                }
            }
            p.wide = t > 6.0 && t < 6.5;
            p.lift = hop(t, 6.0, 6.5, r * 0.2);
        }
        Watch => {
            let raise = smooth(seg(t, 0.2, 0.6)) * (1.0 - smooth(seg(t, 2.0, 2.3)));
            if raise > 0.05 {
                p.props.push(c.spr(WATCH, f * (r + cell), r * lerp(0.4, 1.2, raise)).front().noflip());
            }
            p.gaze = Some(if t < 2.1 { (f * 1.3, 0.0) } else { (0.0, -1.0) });
            p.lift = hop(t, 2.8, 3.2, r * 0.5) + hop(t, 3.3, 3.7, r * 0.5);
            p.squash = thud(t, 3.2, 0.3) + thud(t, 3.7, 0.3);
        }
        Tap => {
            let beat = (t / 0.3).floor() as i32;
            p.dx = if beat % 2 == 0 { cell * 0.5 } else { -cell * 0.5 };
            p.squash = 0.15 * (1.0 - (t / 0.3).fract());
            p.gaze = Some((0.0, -1.0));
            if t > 2.0 {
                p.props.push(c.spr(SWEAT, f * r * 0.9, c.head() * 0.85).front());
            }
        }
        JumpWave => {
            for k in 0..6 {
                let a = 0.2 + k as f32 * 0.6;
                p.lift += hop(t, a, a + 0.45, r * 1.0);
                p.squash += thud(t, a + 0.45, 0.35);
            }
            p.gaze = Some((0.0, -1.0));
            p.wide = true;
            if (t * 4.0).fract() < 0.6 {
                p.props.push(c.spr(EXCL, f * r * 1.2, c.head() * 0.7 + p.lift).front().noflip());
            }
        }
        Sign => {
            let up = smooth(seg(t, 0.2, 0.6)) * (1.0 - smooth(seg(t, 3.4, 3.8)));
            if up > 0.05 {
                let sy = r * 0.4 + up * r * 0.8 + (t * 6.0).sin().abs() * cell;
                p.props.push(c.line(c.at(f * (r + cell * 2.5), r * 0.2), c.at(f * (r + cell * 2.5), sy), BROWN).front());
                p.props.push(c.spr(SIGN, f * (r + cell * 2.5), sy).front().noflip());
            }
            p.gaze = Some((0.0, -1.0));
        }
        Pace => {
            let x = (t * 2.0 * PI / 2.4).sin();
            p.dx = x * r * 1.2;
            let v = (t * 2.0 * PI / 2.4).cos();
            p.lift = (t * 8.0).sin().abs() * cell;
            p.gaze = Some(if v.abs() < 0.2 { (0.0, -1.0) } else { (v.signum() * 1.3, 0.0) });
        }
        _ => {}
    }
    }
    // Ease every displacement back to zero at the very end.
    for e in &mut p.extra {
        e.r *= end;
    }
    p.dx *= end;
    p.lift *= end;
    p.squash *= end;
    p.scale = 1.0 + (p.scale - 1.0) * end;
    if end < 1.0 {
        if let Some(center) = p.center {
            // A hanging pose hands back to the bar by blending its center home.
            let home = (c.home, c.ground - r * 0.86);
            p.center = Some((lerp(home.0, center.0, end), lerp(home.1, center.1, end)));
        }
    }
    p
}

/// Compacting: pressed smaller and smaller between two plates, for as long
/// as it takes, with bits of it squeezed out of the top.
pub fn compact(c: &Ctx) -> Pose {
    let (t, r, cell) = (c.t, c.r, c.cell);
    let mut p = Pose::default();
    let on = smooth(seg(t, 0.0, 0.4));
    // Quick to squeeze, slow to let go.
    let beat = (t / 1.5).fract();
    let press = on * if beat < 0.3 { smooth(beat / 0.3) } else { 1.0 - smooth((beat - 0.3) / 0.7) };
    let small = 1.0 - 0.28 * smooth(t / 8.0);
    p.scale = small * (1.0 - 0.1 * press);
    p.squash = -0.35 * press;
    p.p = Some(2.0 + 2.5 * press);
    p.wob = Some(0.05);
    p.open = (press > 0.5).then_some(0.0);
    p.gaze = Some((0.0, 0.0));
    let gap = r * lerp(1.75, small * 0.95, press) + cell * 0.5;
    for side in [-1.0, 1.0] {
        let x = side * gap;
        for k in 0..2 {
            let dx = x + side * k as f32 * cell * 0.5;
            p.props.push(Prop::Line { a: c.at(dx, cell * 0.5), b: c.at(dx, r * 1.5 * on), color: if k == 0 { STEEL } else { GREY }, front: true });
        }
    }
    if beat > 0.25 && beat < 0.7 && t > 1.0 {
        let u = (beat - 0.25) / 0.45;
        for k in [-1.0, 0.0, 1.0] {
            p.props.push(c.dot(k * r * (0.2 + 0.5 * u), r * 1.7 * small + hop(u, 0.0, 1.0, r * 0.6), c.body | 0xFF00_0000));
        }
    }
    p
}

/// Asleep: slow breathing, Z's drifting up, a snore bubble now and then, and
/// the odd roll-over. `t` keeps counting for as long as it sleeps.
pub fn sleep(c: &Ctx) -> Pose {
    let t = c.t;
    let (r, f, cell) = (c.r, c.face, c.cell);
    let mut p = Pose::default();
    p.squash = 0.09 * (2.0 * PI * t / 3.4).sin();
    p.open = Some(0.0);
    p.wob = Some(0.05);
    p.gaze = Some((0.0, 0.5));
    for k in 0..3 {
        let born = k as f32 * 1.15;
        if t > born {
            let age = (t - born).rem_euclid(3.45);
            let dx = f * (r * 0.6 + age * r * 0.35 + (age * 2.6).sin() * cell);
            p.props.push(c.spr(ZED, dx, r * 0.5 + age * r * 0.6).front().noflip());
        }
    }
    // Snore bubble: grows from the side of the mouth, then pops.
    let snore = t.rem_euclid(11.0);
    if (6.0..9.0).contains(&snore) {
        let grow = seg(snore, 6.0, 8.8);
        let rad = r * (0.15 + 0.45 * grow);
        let (cx, cy) = (f * (r * 0.9 + rad), r * 0.4);
        for k in 0..12 {
            let a = k as f32 / 12.0 * 2.0 * PI;
            p.props.push(c.dot(cx + a.cos() * rad, cy + a.sin() * rad, CYAN));
        }
    } else if (9.0..9.4).contains(&snore) {
        p.props.push(c.spr(SPARK, f * r * 1.4, r * 0.6).noflip());
        p.squash += thud(snore, 9.0, 0.2);
    }
    // Roll over, now and then.
    let roll = t.rem_euclid(17.0);
    if (14.0..15.4).contains(&roll) {
        let u = seg(roll, 14.0, 15.4);
        p.dx = (u * PI).sin() * r * 0.5 * -f;
        p.squash += 0.15 * (u * PI).sin();
    }
    p
}

/// Big screen-wide shows: a session that worked a long time and just finished,
/// or a prompt you have left waiting. Short, and over in a few seconds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Show {
    /// Pop out just under the bar with a name tag, hop, and go straight back.
    Peek,
    /// Bounce across the bottom of the screen and back.
    Lap,
    /// Fly across the screen towing a banner with the project name.
    Banner,
    /// Launch fireworks that burst over the middle of the screen.
    Fireworks,
    /// Grow huge in the middle of the screen and knock on the glass.
    Knock,
    /// Confetti rains over the whole screen while it spins.
    Confetti,
}

/// For long stretches of work.
pub const BIG_SHOWS: &[Show] = &[Show::Lap, Show::Banner, Show::Fireworks, Show::Knock, Show::Confetti];
/// All of them.
#[cfg(test)]
pub const SHOWS: &[Show] = &[Show::Peek, Show::Lap, Show::Banner, Show::Fireworks, Show::Knock, Show::Confetti];

impl Show {
    pub fn duration(self) -> f32 {
        match self {
            Show::Peek => 2.6,
            Show::Lap => 4.4,
            Show::Banner => 6.0,
            Show::Fireworks => 5.0,
            Show::Knock => 4.4,
            Show::Confetti => 4.4,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Show::Peek => "PEEK",
            Show::Lap => "VICTORY LAP",
            Show::Banner => "BANNER FLYBY",
            Show::Fireworks => "FIREWORKS",
            Show::Knock => "KNOCK ON THE GLASS",
            Show::Confetti => "CONFETTI",
        }
    }
}

pub struct ShowCtx<'a> {
    pub t: f32,
    pub r: f32,
    pub cell: f32,
    /// Blob center at the start and where it must be at the end.
    pub start: (f32, f32),
    pub end: (f32, f32),
    pub w: f32,
    pub h: f32,
    /// Center height of a blob resting on the floor.
    pub floor: f32,
    pub seed: f32,
    pub text: &'a str,
}

impl ShowCtx<'_> {
    pub(crate) fn rnd(&self, k: f32) -> f32 {
        ((self.seed * 91.7 + k * 12.9898).sin() * 43758.547).fract().abs()
    }
}

/// A jump from a to b that rises `h` above the straight line between them.
pub(crate) fn arc(a: (f32, f32), b: (f32, f32), u: f32, h: f32) -> (f32, f32) {
    let u = u.clamp(0.0, 1.0);
    (lerp(a.0, b.0, u), lerp(a.1, b.1, u) - 4.0 * h * u * (1.0 - u))
}

pub(crate) fn ring(cx: f32, cy: f32, rad: f32, n: usize, color: u32, phase: f32) -> Vec<Prop> {
    (0..n)
        .map(|k| {
            let a = phase + k as f32 / n as f32 * 2.0 * PI;
            Prop::Dot { x: cx + a.cos() * rad, y: cy + a.sin() * rad, color, front: true }
        })
        .collect()
}

/// A ring of chunky two-by-two sparks: bolder than dots, for fireworks.
pub(crate) fn spark_ring(cx: f32, cy: f32, rad: f32, n: usize, color: u32, phase: f32) -> Vec<Prop> {
    (0..n)
        .map(|k| {
            let a = phase + k as f32 / n as f32 * 2.0 * PI;
            Prop::Spr { s: BALL, x: cx + a.cos() * rad, y: cy + a.sin() * rad, flip: false, tint: color, front: true }
        })
        .collect()
}

pub fn show(kind: Show, c: &ShowCtx) -> Pose {
    let t = c.t;
    let r = c.r;
    let dur = kind.duration();
    let mut p = Pose::default();
    let dir = if c.start.0 < c.w / 2.0 { 1.0 } else { -1.0 };
    let clampx = |x: f32| x.clamp(r * 2.5, c.w - r * 2.5);
    let mid = (c.w / 2.0, c.h * 0.45);
    let center;
    match kind {
        Show::Peek => {
            let spot = (clampx(c.start.0), c.start.1 + r * 3.0);
            center = if t < 0.5 {
                arc(c.start, spot, smooth(t / 0.5), 0.0)
            } else if t < 2.0 {
                (spot.0, spot.1 - hop((t - 0.5).rem_euclid(0.75), 0.0, 0.5, r * 0.7))
            } else {
                arc(spot, c.end, smooth(seg(t, 2.0, dur)), 0.0)
            };
            if t > 0.5 && t < 2.0 {
                p.props.push(Prop::Label { text: c.text.to_string(), x: spot.0, y: spot.1 + r * 2.0, fg: INK, bg: WHITE, front: true });
            }
            p.gaze = Some((0.0, 0.3));
        }
        Show::Lap => {
            let xa = clampx(c.start.0 + dir * c.w * 0.18);
            let xb = clampx(xa + dir * c.w * 0.25);
            let xc = clampx(xb + dir * c.w * 0.2);
            let keys = [c.start, (xa, c.floor), (xb, c.floor), (xc, c.floor), c.end];
            let heights = [c.h * 0.08, c.h * 0.3, c.h * 0.36, c.h * 0.3];
            let seg_len = 0.95;
            let pos = |t: f32| {
                let i = ((t / seg_len) as usize).min(3);
                arc(keys[i], keys[i + 1], (t - i as f32 * seg_len) / seg_len, heights[i])
            };
            center = pos(t);
            for k in 1..=5 {
                let back = pos((t - k as f32 * 0.05).max(0.0));
                p.props.push(Prop::Dot { x: back.0, y: back.1, color: if k % 2 == 0 { YELLOW } else { WHITE }, front: false });
            }
            for i in 1..4 {
                p.squash += thud(t, i as f32 * seg_len, 0.6);
            }
            if t > seg_len * 2.0 && t < seg_len * 3.0 {
                p.tri = Some(0.25);
                p.rot = Some(seg(t, seg_len * 2.0, seg_len * 3.0) * 2.0 * PI * dir);
            }
            p.wide = true;
        }
        Show::Banner => {
            let fly_y = c.h * 0.25;
            let x_in = c.start.0;
            let x_out = clampx(c.w / 2.0 + dir * c.w * 0.35);
            let bob = (t * 4.0).sin() * r * 0.3;
            center = if t < 1.0 {
                arc(c.start, (x_in, fly_y), t / 1.0, -c.h * 0.05)
            } else if t < 4.6 {
                (lerp(x_in, x_out, smooth(seg(t, 1.0, 4.6))), fly_y + bob)
            } else {
                arc((x_out, fly_y), c.end, seg(t, 4.6, dur), c.h * 0.05)
            };
            let puffed = smooth(seg(t, 0.6, 1.2)) * (1.0 - smooth(seg(t, 4.4, 4.9)));
            p.scale = 1.0 + 0.35 * puffed;
            if t > 1.1 && t < 4.7 {
                let len = c.text.len() as f32 * 4.0 * c.cell + 4.0 * c.cell;
                let travel = if t < 4.6 { x_out - x_in } else { 0.0 };
                let heading = if travel >= 0.0 { 1.0 } else { -1.0 };
                let bx = center.0 - heading * (r * 2.2 + len / 2.0);
                let by = center.1 + (t * 4.0 - 0.8).sin() * r * 0.3;
                p.props.push(Prop::Line { a: (center.0 - heading * r, center.1), b: (bx + heading * len / 2.0, by), color: WHITE, front: false });
                p.props.push(Prop::Label { text: c.text.to_string(), x: bx, y: by, fg: INK, bg: WHITE, front: false });
            }
            p.gaze = Some((dir * 1.3, 0.0));
            p.open = (puffed > 0.5).then_some(0.5);
        }
        Show::Fireworks => {
            let launch = (clampx(c.start.0), c.floor);
            center = if t < 0.8 { arc(c.start, launch, t / 0.8, c.h * 0.06) } else if t < 4.2 { launch } else { arc(launch, c.end, seg(t, 4.2, dur), c.h * 0.1) };
            let colors = [RED, YELLOW, CYAN, PINK];
            for k in 0..3 {
                let fire = 1.0 + k as f32 * 0.6;
                let burst = (c.w * (0.28 + 0.22 * k as f32), c.h * (0.22 + 0.08 * (k % 2) as f32));
                if t > fire && t < fire + 0.6 {
                    let u = seg(t, fire, fire + 0.6);
                    let x = lerp(launch.0, burst.0, u);
                    let y = lerp(launch.1 - r, burst.1, u * (2.0 - u));
                    p.props.push(Prop::Dot { x, y, color: WHITE, front: false });
                    p.props.push(Prop::Dot { x, y: y + c.cell * 2.0, color: ORANGE, front: false });
                    p.gaze = Some((((burst.0 - center.0) / r).clamp(-1.4, 1.4), -1.0));
                }
                if t > fire + 0.6 && t < fire + 1.6 {
                    let u = seg(t, fire + 0.6, fire + 1.6);
                    let rad = r * 4.5 * smooth(u * 1.4);
                    let drop = u * u * r * 1.5;
                    let color = colors[(k + (c.seed * 4.0) as usize) % 4];
                    p.props.extend(spark_ring(burst.0, burst.1 + drop, rad, 18, color, 0.0));
                    if u < 0.7 {
                        p.props.extend(spark_ring(burst.0, burst.1 + drop, rad * 0.6, 12, colors[(k + 1) % 4], 0.26));
                        p.props.extend(ring(burst.0, burst.1 + drop, rad * 0.3, 8, WHITE, 0.1));
                    }
                }
                p.squash += thud(t, fire, -0.4);
            }
            p.wide = t > 1.4 && t < 3.6;
        }
        Show::Knock => {
            center = if t < 0.7 { arc(c.start, mid, t / 0.7, c.h * 0.05) } else if t < 3.6 { mid } else { arc(mid, c.end, seg(t, 3.6, dur), c.h * 0.05) };
            let big = smooth(seg(t, 0.7, 1.1)) * (1.0 - smooth(seg(t, 3.2, 3.6)));
            p.scale = 1.0 + 2.2 * big;
            for (i, knock) in [1.5, 1.9, 2.6].iter().enumerate() {
                p.scale += 0.18 * big * (-(t - knock).abs() * 14.0).exp();
                p.squash += thud(t, *knock, 0.12);
                if t > *knock && t < knock + 0.6 {
                    let u = seg(t, *knock, knock + 0.6);
                    p.props.extend(ring(mid.0, mid.1, r * (3.3 + u * 3.0), 32, if i % 2 == 0 { DARK } else { GREY }, u));
                    if u < 0.5 {
                        p.props.extend(ring(mid.0, mid.1, r * (3.0 + u * 2.0), 24, GREY, u + 0.1));
                    }
                }
            }
            p.gaze = Some((0.0, 0.0));
            p.wide = big > 0.5;
            p.p = (big > 0.5).then_some(2.6);
        }
        Show::Confetti => {
            let perch = (c.w / 2.0, c.h * 0.62);
            center = if t < 0.6 { arc(c.start, perch, t / 0.6, c.h * 0.05) } else if t < 3.6 { (perch.0, perch.1 - hop(t.rem_euclid(0.7), 0.0, 0.5, r * 1.2)) } else { arc(perch, c.end, seg(t, 3.6, dur), c.h * 0.05) };
            if t > 0.6 && t < 3.6 {
                p.tri = Some(0.25);
                p.rot = Some((t - 0.6) * 3.0 * PI);
            }
            let colors = [RED, YELLOW, CYAN, PINK, VIOLET, ORANGE, WHITE];
            let fall = (t - 0.5).max(0.0);
            for i in 0..70 {
                let x = c.w * c.rnd(i as f32) + (fall * 3.0 + i as f32).sin() * c.cell * 4.0;
                let y = -c.h * 0.4 * c.rnd(i as f32 + 0.5) + fall * c.h * (0.25 + 0.2 * c.rnd(i as f32 + 0.25));
                if y > 0.0 && y < c.h && fall > 0.0 && t < dur - 0.2 {
                    p.props.push(Prop::Dot { x, y, color: colors[i % colors.len()], front: false });
                }
            }
            p.open = Some(0.5);
        }
    }
    p.center = Some(center);
    // Land exactly where it should, in its own shape, at the end.
    let end = 1.0 - seg(t, dur - 0.25, dur);
    p.scale = 1.0 + (p.scale - 1.0) * end;
    p.squash *= end;
    if t >= dur {
        p.center = Some(c.end);
    }
    p
}

/// Activities several blobs do together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Dance,
    Wave,
    Conga,
    Catch,
    Bump,
    Leapfrog,
    Stack,
    Chat,
    Tug,
    Hockey,
    Campfire,
    Tag,
    Merge,
    Sumo,
    Seesaw,
    JumpRope,
    HideSeek,
    Snowballs,
    Copycat,
    Photo,
    Dominoes,
    Choir,
    // The second batch, in `together`: pairs, then groups.
    Fencing,
    Waltz,
    TinCans,
    RockPaperScissors,
    BananaPeel,
    Present,
    Chess,
    Tandem,
    SharedScarf,
    Opposites,
    Sticky,
    SnackThief,
    TrustFall,
    Cradle,
    ShellSwap,
    DragonDance,
    Rowing,
    Huddle,
    Blink,
    Maypole,
    Brigade,
    Parachute,
    RedLight,
    Whispers,
    Chairs,
    MovieNight,
    Limbo,
    Pinata,
    Blanket,
    // Quiet ones, in `calm`: pairs, then groups.
    LeanTogether,
    Nudge,
    Cushion,
    LookTogether,
    BreatheTogether,
    WaveHello,
    Boop,
    HoldHands,
    BackToBack,
    SoftRipple,
    HeadsTurn,
    PassNudge,
}

impl Group {
    pub fn duration(self) -> f32 {
        match self {
            Group::Dance => 8.0,
            Group::Wave => 5.0,
            Group::Conga => 8.0,
            Group::Catch => 7.0,
            Group::Bump => 4.0,
            Group::Leapfrog => 5.0,
            Group::Stack => 11.0,
            Group::Chat => 6.0,
            Group::Tug => 6.0,
            Group::Hockey => 7.0,
            Group::Campfire => 12.0,
            Group::Tag => 9.0,
            Group::Merge => 6.0,
            Group::Sumo => 6.0,
            Group::Seesaw => 7.0,
            Group::JumpRope => 7.0,
            Group::HideSeek => 10.0,
            Group::Snowballs => 6.5,
            Group::Copycat => 5.5,
            Group::Photo => 5.5,
            Group::Dominoes => 6.0,
            Group::Choir => 6.5,
            Group::Fencing => 7.2,
            Group::Waltz => 8.2,
            Group::TinCans => 7.2,
            Group::RockPaperScissors => 8.0,
            Group::BananaPeel => 7.6,
            Group::Present => 7.2,
            Group::Chess => 9.0,
            Group::Tandem => 8.2,
            Group::SharedScarf => 7.8,
            Group::Opposites => 7.0,
            Group::Sticky => 6.8,
            Group::SnackThief => 8.2,
            Group::TrustFall => 8.0,
            Group::Cradle => 7.4,
            Group::ShellSwap => 9.2,
            Group::DragonDance => 9.0,
            Group::Rowing => 8.0,
            Group::Huddle => 8.8,
            Group::Blink => 7.6,
            Group::Maypole => 9.2,
            Group::Brigade => 8.2,
            Group::Parachute => 8.0,
            Group::RedLight => 9.2,
            Group::Whispers => 8.2,
            Group::Chairs => 9.0,
            Group::MovieNight => 8.6,
            Group::Limbo => 9.2,
            Group::Pinata => 9.2,
            Group::Blanket => 9.0,
            Group::LeanTogether => 9.6,
            Group::Nudge => 8.4,
            Group::Cushion => 11.4,
            Group::LookTogether => 8.2,
            Group::BreatheTogether => 9.6,
            Group::WaveHello => 6.0,
            Group::Boop => 6.6,
            Group::HoldHands => 9.0,
            Group::BackToBack => 9.6,
            Group::SoftRipple => 8.0,
            Group::HeadsTurn => 8.4,
            Group::PassNudge => 9.8,
        }
    }
    /// See `Act::quiet`. These are only for neighbours, who stroll over.
    pub fn quiet(self) -> bool {
        matches!(self, Group::Bump | Group::Stack | Group::Chat)
            || matches!(self, Group::LeanTogether | Group::Nudge | Group::Cushion | Group::LookTogether | Group::BreatheTogether | Group::WaveHello | Group::Boop | Group::HoldHands | Group::BackToBack | Group::SoftRipple | Group::HeadsTurn | Group::PassNudge)
    }
    /// Two neighbours only, rather than everyone who is free.
    pub fn pair(self) -> bool {
        matches!(self, Group::LeanTogether | Group::Nudge | Group::Cushion | Group::LookTogether | Group::BreatheTogether | Group::WaveHello | Group::Boop | Group::HoldHands | Group::BackToBack)
            || matches!(self, Group::Catch | Group::Bump | Group::Leapfrog | Group::Stack | Group::Chat | Group::Tug | Group::Hockey | Group::Merge | Group::Sumo | Group::Seesaw | Group::Snowballs | Group::Copycat)
            || matches!(self, Group::Fencing | Group::Waltz | Group::TinCans | Group::RockPaperScissors | Group::BananaPeel | Group::Present | Group::Chess | Group::Tandem | Group::SharedScarf | Group::Opposites | Group::Sticky | Group::SnackThief | Group::TrustFall)
    }
    /// Fewest blobs it takes.
    pub fn min(self) -> usize {
        let three = matches!(self, Group::SoftRipple | Group::HeadsTurn | Group::PassNudge | Group::Cradle | Group::ShellSwap | Group::DragonDance | Group::Rowing | Group::Huddle | Group::Maypole | Group::Brigade | Group::Parachute | Group::RedLight | Group::Whispers | Group::Chairs);
        if three || matches!(self, Group::JumpRope | Group::HideSeek | Group::Dominoes) { 3 } else { 2 }
    }
    pub fn name(self) -> &'static str {
        match self {
            Group::Dance => "DANCE PARTY",
            Group::Wave => "STADIUM WAVE",
            Group::Conga => "CONGA",
            Group::Catch => "CATCH",
            Group::Bump => "HIGH FIVE",
            Group::Leapfrog => "LEAPFROG",
            Group::Stack => "STACK",
            Group::Chat => "CHAT",
            Group::Tug => "TUG OF WAR",
            Group::Hockey => "HOCKEY",
            Group::Campfire => "CAMPFIRE",
            Group::Tag => "TAG",
            Group::Merge => "MERGE",
            Group::Sumo => "SUMO",
            Group::Seesaw => "SEESAW",
            Group::JumpRope => "JUMP ROPE",
            Group::HideSeek => "HIDE AND SEEK",
            Group::Snowballs => "SNOWBALL FIGHT",
            Group::Copycat => "COPYCAT",
            Group::Photo => "GROUP PHOTO",
            Group::Dominoes => "DOMINOES",
            Group::Choir => "CHOIR",
            Group::Fencing => "FENCING",
            Group::Waltz => "WALTZ",
            Group::TinCans => "TIN CAN PHONE",
            Group::RockPaperScissors => "ROCK PAPER SCISSORS",
            Group::BananaPeel => "BANANA PEEL",
            Group::Present => "PRESENT",
            Group::Chess => "CHESS",
            Group::Tandem => "TANDEM BIKE",
            Group::SharedScarf => "SHARED SCARF",
            Group::Opposites => "OPPOSITES ATTRACT",
            Group::Sticky => "STUCK TOGETHER",
            Group::SnackThief => "SNACK THIEF",
            Group::TrustFall => "TRUST FALL",
            Group::Cradle => "NEWTON'S CRADLE",
            Group::ShellSwap => "SHELL SWAP",
            Group::DragonDance => "DRAGON DANCE",
            Group::Rowing => "ROWING",
            Group::Huddle => "HUDDLE",
            Group::Blink => "BLINK IN TIME",
            Group::Maypole => "MAYPOLE",
            Group::Brigade => "BUCKET BRIGADE",
            Group::Parachute => "PARACHUTE",
            Group::RedLight => "RED LIGHT GREEN LIGHT",
            Group::Whispers => "WHISPERS",
            Group::Chairs => "MUSICAL CHAIRS",
            Group::MovieNight => "MOVIE NIGHT",
            Group::Limbo => "LIMBO",
            Group::Pinata => "PINATA",
            Group::Blanket => "ONE BLANKET",
            Group::LeanTogether => "LEAN TOGETHER",
            Group::Nudge => "NUDGE",
            Group::Cushion => "CUSHION",
            Group::LookTogether => "LOOK TOGETHER",
            Group::BreatheTogether => "BREATHE TOGETHER",
            Group::WaveHello => "WAVE HELLO",
            Group::Boop => "BOOP",
            Group::HoldHands => "HOLD HANDS",
            Group::BackToBack => "BACK TO BACK",
            Group::SoftRipple => "SOFT RIPPLE",
            Group::HeadsTurn => "HEADS TURN",
            Group::PassNudge => "PASS A NUDGE",
        }
    }
}

pub const GROUPS: &[Group] = &[
    Group::Dance, Group::Wave, Group::Conga, Group::Catch, Group::Bump, Group::Leapfrog, Group::Stack, Group::Chat, Group::Tug,
    Group::Hockey, Group::Campfire, Group::Tag, Group::Merge, Group::Sumo, Group::Seesaw, Group::JumpRope, Group::HideSeek, Group::Snowballs, Group::Copycat, Group::Photo, Group::Dominoes, Group::Choir,
    Group::Fencing, Group::Waltz, Group::TinCans, Group::RockPaperScissors, Group::BananaPeel, Group::Present, Group::Chess, Group::Tandem,
    Group::SharedScarf, Group::Opposites, Group::Sticky, Group::SnackThief, Group::TrustFall, Group::Cradle, Group::ShellSwap, Group::DragonDance,
    Group::Rowing, Group::Huddle, Group::Blink, Group::Maypole, Group::Brigade, Group::Parachute, Group::RedLight, Group::Whispers,
    Group::Chairs, Group::MovieNight, Group::Limbo, Group::Pinata, Group::Blanket,    Group::LeanTogether, Group::Nudge, Group::Cushion, Group::LookTogether, Group::BreatheTogether, Group::WaveHello, Group::Boop, Group::HoldHands, Group::BackToBack, Group::SoftRipple, Group::HeadsTurn, Group::PassNudge,
];

/// One frame of a group activity for member `idx` of `homes.len()`, sorted left to right.
pub fn group(kind: Group, c: &Ctx, idx: usize, homes: &[f32]) -> Pose {
    let t = c.t;
    let (r, cell) = (c.r, c.cell);
    let n = homes.len();
    let mut p = Pose::default();
    let end = 1.0 - seg(t, c.dur - 0.3, c.dur);
    // For pairs: which way the partner is, and how far.
    let other = homes.get(1 - idx.min(1)).copied().unwrap_or(c.home);
    let toward = (other - c.home).signum();
    let gap = (other - c.home).abs();
    if let Some(q) = crate::more::group(kind, c, idx, homes).or_else(|| crate::together::group(kind, c, idx, homes)).or_else(|| crate::calm::group(kind, c, idx, homes)) {
        p = q;
    } else {
    match kind {
        Group::Dance => {
            let b = t / 0.5;
            let beat = b.floor() as i32;
            let s = b.fract();
            match beat {
                0..=3 | 8..=11 => {
                    p.dx = if beat % 2 == 0 { -1.0 } else { 1.0 } * cell * 2.0 * smooth(s * 2.0);
                    p.lift = hop(s, 0.0, 0.8, r * 0.6);
                    p.squash = thud(s, 0.8, 0.3);
                }
                4 | 5 => {
                    p.tri = Some(0.3);
                    p.rot = Some((t - 2.0) * 2.0 * PI);
                }
                6 | 7 => p.squash = (2.0 * PI * s).sin() * 0.45,
                12 | 13 => {
                    p.p = Some(6.0);
                    p.rot = Some(((beat - 12) as f32 + smooth(s)) * PI / 2.0);
                }
                _ => {
                    p.lift = hop(t, 7.0, 7.7, r * 1.6);
                    p.wide = true;
                    if t > 7.3 {
                        p.props.push(c.spr(BIG_STAR, 0.0, c.head() + r).front().noflip());
                    }
                }
            }
            p.open = (s < 0.25).then_some(0.5);
            if (b * 0.5).fract() < 0.5 {
                let tint = [WHITE, YELLOW, PINK, CYAN][(idx + beat as usize) % 4];
                p.props.push(c.spr(NOTE, (idx as f32 - n as f32 / 2.0).signum() * r * 1.2, c.head() + s * r).tint(tint).front().noflip());
            }
        }
        Group::Wave => {
            let first = 0.4 + idx as f32 * 0.25;
            let second = 0.4 + n as f32 * 0.25 + 0.8 + (n - 1 - idx) as f32 * 0.25;
            p.lift = hop(t, first, first + 0.55, r * 1.4) + hop(t, second, second + 0.55, r * 1.4);
            p.squash = thud(t, first + 0.55, 0.4) + thud(t, second + 0.55, 0.4);
            p.wide = p.lift > r * 0.7;
            p.gaze = Some((if t < second - 0.3 { 1.2 } else { -1.2 }, -0.3));
        }
        Group::Conga => {
            let phase = t / 2.0 - idx as f32 * 0.15;
            p.dx = (2.0 * PI * phase).sin() * r * 1.4;
            p.lift = hop((t * 2.0 - idx as f32 * 0.3).rem_euclid(1.0), 0.0, 0.5, cell * 3.0);
            p.gaze = Some(((2.0 * PI * phase).cos().signum() * 1.3, 0.0));
            if idx == 0 && (t * 2.0).fract() < 0.5 {
                p.props.push(c.spr(NOTE, 0.0, c.head() + cell * 2.0).tint(YELLOW).front().noflip());
            }
        }
        Group::Catch => {
            // A ball arcs back and forth; everyone watches it.
            let throws = 5;
            let k = ((t - 0.5) / 1.2).floor().clamp(0.0, throws as f32 - 1.0) as usize;
            let u = ((t - 0.5) / 1.2 - k as f32).clamp(0.0, 1.0);
            let (from, to) = if k % 2 == 0 { (homes[0], homes[n - 1]) } else { (homes[n - 1], homes[0]) };
            let bx = lerp(from, to, u);
            let by = c.ground - c.head() - 4.0 * r * 2.0 * u * (1.0 - u);
            let in_play = t > 0.5 && t < 0.5 + throws as f32 * 1.2;
            if in_play && idx == 0 {
                p.props.push(Prop::Spr { s: BALL, x: bx, y: by, flip: false, tint: RED, front: true });
            }
            let me_catching = (to - c.home).abs() < 1.0 && u > 0.92;
            let me_throwing = (from - c.home).abs() < 1.0 && u < 0.1;
            p.squash = if me_catching { 0.35 } else if me_throwing { -0.25 } else { 0.0 };
            p.gaze = Some((((bx - c.home) / (r * 2.0)).clamp(-1.4, 1.4), if in_play { -0.8 } else { 0.0 }));
            if !in_play && t > 6.0 {
                p.open = Some(0.5);
            }
        }
        Group::Bump => {
            let reach = (gap / 2.0 - r * 0.8).max(0.0);
            let go = smooth(seg(t, 0.2, 1.2)) * (1.0 - smooth(seg(t, 1.6, 2.6)));
            p.dx = toward * reach * go;
            p.lift = hop(t, 0.6, 1.3, r * 0.3) + hop(t, 2.0, 2.6, r * 0.15);
            p.squash = if t > 1.2 && t < 1.6 { -0.2 } else { 0.0 };
            p.p = (t > 1.2 && t < 1.6).then_some(3.0);
            if idx == 0 && t > 1.25 && t < 1.9 {
                p.props.push(Prop::Spr { s: STAR, x: (c.home + other) / 2.0, y: c.ground - r * 1.8, flip: false, tint: YELLOW, front: true });
            }
            p.gaze = Some((toward * 1.3, 0.0));
            p.open = (t > 2.6).then_some(0.5);
        }
        Group::Leapfrog => {
            let jumper = idx == 0;
            if jumper {
                let out = smooth(seg(t, 0.6, 1.6));
                let back = smooth(seg(t, 2.6, 3.6));
                p.dx = toward * gap * 2.0 * (out - back);
                p.lift = hop(t, 0.6, 1.6, r * 2.6) + hop(t, 2.6, 3.6, r * 2.6);
                p.squash = thud(t, 1.6, 0.4) + thud(t, 3.6, 0.4) + if (t > 0.3 && t < 0.6) || (t > 2.3 && t < 2.6) { 0.3 } else { 0.0 };
                p.wide = p.lift > r;
                p.gaze = Some((if t < 2.2 { toward } else { -toward } * 1.3, 0.0));
            } else {
                // The one jumped over ducks.
                let duck = |a: f32| smooth(seg(t, a, a + 0.2)) * (1.0 - smooth(seg(t, a + 0.6, a + 0.8)));
                p.squash = 0.5 * duck(0.8).max(duck(2.8));
                p.open = (p.squash > 0.2).then_some(0.0);
                p.gaze = Some((-toward * 1.0, -1.0));
            }
        }
        Group::Stack => {
            let climber = idx == 0;
            if climber {
                let on = smooth(seg(t, 0.5, 3.7));
                let off = smooth(seg(t, 7.3, 10.5));
                let there = on - off;
                p.dx = toward * gap * there;
                p.lift = r * 1.25 * smooth(seg(there, 0.3, 0.8)) + (t * 2.0).sin() * cell * 0.4 * held(t, 3.7, 4.2, 6.8, 7.3);
                p.squash = 0.1 * there;
                p.gaze = Some(((t * 1.0).sin() * 1.1, -0.5));
            } else {
                let load = held(t, 2.4, 3.6, 7.4, 8.6);
                p.squash = 0.42 * load + 0.04 * (t * 2.0).sin() * load;
                p.gaze = Some((0.0, -1.0));
                p.open = (load > 0.5).then_some(0.5);
            }
        }
        Group::Chat => {
            let lean = smooth(seg(t, 0.2, 0.8)) * (1.0 - smooth(seg(t, 5.2, 5.8)));
            p.dx = toward * lean * cell * 3.0;
            p.gaze = Some((toward * 1.3, 0.0));
            let lines: [(f32, f32, usize, Sprite); 4] = [(0.6, 1.6, 0, DOTS), (1.7, 2.7, 1, QMARK), (2.8, 3.7, 0, EXCL), (3.9, 5.4, 2, HEART)];
            for (a, b, who, s) in lines {
                if t > a && t < b && (who == 2 || who == idx) {
                    p.props.push(Prop::Spr { s, x: c.home + p.dx + toward * r * 0.4, y: c.ground - c.head() - cell * 2.0, flip: false, tint: WHITE, front: true });
                    p.squash = thud(t, a, 0.2);
                }
            }
            p.open = (t > 3.9).then_some(0.5);
        }
        Group::Tug => {
            let snapped = t > 4.2;
            let strain = (t * 6.0).sin();
            p.dx = if !snapped { -toward * (cell * 2.0 + strain.abs() * cell) } else { -toward * cell * 2.0 * (1.0 + 3.0 * seg(t, 4.2, 4.5)) * (1.0 - seg(t, 5.0, 5.6)) };
            p.squash = if !snapped { -0.15 } else { thud(t, 4.4, 0.7) };
            p.p = Some(if snapped { 2.0 } else { 3.0 });
            p.open = Some(if snapped && t < 5.0 { 0.0 } else { 0.5 });
            if idx == 0 && !snapped && t > 0.3 {
                let a = c.at(p.dx + toward * r * 0.8, r * 0.8);
                let mid = (c.home + other) / 2.0 + (t * 1.7).sin() * cell * 2.0;
                let b = (c.home + toward * gap - toward * (cell * 2.0) - toward * r * 0.8, a.1);
                p.props.push(Prop::Line { a, b, color: TAN, front: true });
                p.props.push(Prop::Spr { s: BALL, x: mid, y: a.1 + cell, flip: false, tint: RED, front: true });
            }
            if snapped && t < 5.0 {
                p.props.push(c.spr(STAR, -toward * r, c.head()).front().noflip());
            }
            if t > 5.0 {
                p.lift = hop(t, 5.1, 5.6, r * 0.6);
            }
        }
        _ => {}
    }
    }
    p.dx *= end;
    p.lift *= end;
    p.squash *= end;
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(t: f32, dur: f32) -> Ctx {
        Ctx { t, dur, r: 9.0, cell: 2.0, home: 500.0, ground: 29.0, bar_h: 32.0, below: 900.0, face: 1.0, seed: 0.37, body: 0xFF5050E0 }
    }

    #[test]
    fn every_activity_starts_and_ends_at_home() {
        for &act in ALL {
            let d = act.duration();
            for face in [1.0, -1.0] {
                let mut end = ctx(d, d);
                end.face = face;
                let p = solo(act, &end);
                assert!(p.dx.abs() < 0.01 && p.lift.abs() < 0.01, "{:?} ends away from home", act);
                if let Some((x, y)) = p.center {
                    assert!((x - 500.0).abs() < 0.5 && (y - (29.0 - 9.0 * 0.86)).abs() < 0.5, "{:?} ends hanging", act);
                }
            }
        }
    }

    #[test]
    fn every_activity_is_finite_throughout() {
        for &act in ALL {
            let d = act.duration();
            let mut t = 0.0;
            while t <= d {
                let p = solo(act, &ctx(t, d));
                assert!(p.dx.is_finite() && p.lift.is_finite() && p.squash.is_finite() && p.scale.is_finite(), "{:?} at {t}", act);
                for prop in &p.props {
                    match prop {
                        Prop::Spr { x, y, .. } | Prop::Dot { x, y, .. } => assert!(x.is_finite() && y.is_finite(), "{:?} prop at {t}", act),
                        Prop::Line { a, b, .. } => assert!(a.0.is_finite() && a.1.is_finite() && b.0.is_finite() && b.1.is_finite()),
                        Prop::Label { x, y, .. } | Prop::Disk { x, y, .. } => assert!(x.is_finite() && y.is_finite()),
                    }
                }
                t += 0.05;
            }
        }
    }

    #[test]
    fn every_activity_has_a_mood() {
        for &act in ALL {
            let any = [Mood::Working, Mood::Relaxed, Mood::Impatient].iter().any(|m| act.weight(*m) > 0.0);
            assert!(any, "{:?} never gets picked", act);
        }
    }

    #[test]
    fn groups_end_at_home() {
        let homes = [440.0, 470.0, 500.0, 530.0, 560.0];
        for &g in GROUPS {
            let d = g.duration();
            let members = if g.pair() { &homes[..2] } else { &homes[..] };
            for (i, &h) in members.iter().enumerate() {
                let mut c = ctx(d, d);
                c.home = h;
                let p = group(g, &c, i, members);
                assert!(p.dx.abs() < 0.01 && p.lift.abs() < 0.01, "{:?} member {i} ends away", g);
            }
        }
    }

    #[test]
    fn picking_rarely_repeats() {
        let mut mine: Vec<Act> = vec![];
        let mut seen = std::collections::HashSet::new();
        for i in 0..200 {
            let r = ((i as f32 * 12.9898).sin() * 43758.547).fract().abs();
            let a = pick(Mood::Working, false, true, &mine, &[], &[], r);
            assert!(!mine.contains(&a), "repeated {:?} within ten picks", a);
            seen.insert(a);
            mine.push(a);
            if mine.len() > 10 {
                mine.remove(0);
            }
        }
        assert!(seen.len() >= 25, "only {} different working activities came up", seen.len());
    }

    /// In every mood, with the longer memory, and several blobs at it.
    #[test]
    fn nothing_comes_round_again_soon() {
        let moods = [Mood::Working, Mood::Relaxed, Mood::Impatient];
        for (mood, items) in moods.into_iter().flat_map(|m| [(m, true), (m, false)]) {
            let fits = ALL.iter().filter(|a| !a.quiet() && a.weight(mood) > 0.0 && (items || !a.at_item())).count();
            let (mut mine, mut all): (Vec<Vec<Act>>, Vec<Act>) = (vec![vec![]; 3], vec![]);
            for i in 0..600 {
                let r = ((i as f32 * 12.9898).sin() * 43758.547).fract().abs();
                let a = pick(mood, false, items, &mine[i % 3], &all, &[], r);
                assert!(items || !a.at_item(), "{a:?} with nothing to do it to");
                // With this many to choose from, it is at least this long.
                let gap = EVERYONES.min(fits - CHOICE);
                assert!(!all[all.len().saturating_sub(gap)..].contains(&a), "{a:?} again within {gap} of {fits}");
                all.push(a);
                mine[i % 3].push(a);
                if all.len() > EVERYONES {
                    all.remove(0);
                }
                if mine[i % 3].len() > MINE {
                    mine[i % 3].remove(0);
                }
            }
        }
    }

    #[test]
    fn the_oldest_are_forgotten_first() {
        let all = [1, 2, 3, 4, 5];
        assert_eq!(fresh(&all, &[&[], &[]], 2), all);
        assert_eq!(fresh(&all, &[&[1, 2], &[3]], 2), [4, 5]);
        // Too few left, so the oldest come back: 1, then 2.
        assert_eq!(fresh(&all, &[&[1, 2, 3, 4], &[]], 2), [1, 5]);
        assert_eq!(fresh(&all, &[&[1, 2, 3, 4, 5]], 2), [1, 2]);
        assert_eq!(fresh(&[7], &[&[7]], 8), [7], "better than nothing");
        // Its own, older ones come back before anything everyone did lately.
        assert_eq!(fresh(&all, &[&[1, 2, 4], &[3, 4, 5]], 2), [1, 2]);
        assert_eq!(fresh(&all, &[&[1, 4], &[2, 3, 4, 5]], 2), [1, 2]);
    }

    /// ANIMATIONS.md lists everything once, and no two are the same thing.
    #[test]
    fn every_animation_is_in_the_table_and_unlike_the_others() {
        let table = include_str!("../ANIMATIONS.md");
        let section = |from: &str, to: &str| -> Vec<Vec<&str>> {
            let part = table.split(&format!("\n## {from}\n")).nth(1).unwrap().split(&format!("\n## {to}\n")).next().unwrap();
            let rows = part.lines().filter(|l| l.starts_with("| ") && !l.starts_with("| Animation "));
            rows.map(|l| l.trim_matches('|').split('|').map(str::trim).collect()).collect()
        };
        let (solos, pairs, groups) = (section("Solo", "Pairs"), section("Pairs", "Groups"), section("Groups", "Other animations"));
        let names = |rows: &[Vec<&str>]| {
            let mut v: Vec<String> = rows.iter().map(|r| r[0].to_string()).collect();
            v.sort();
            v
        };
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        assert_eq!(names(&solos), sorted(ALL.iter().map(|a| a.name().to_string()).collect()));
        assert_eq!(names(&pairs), sorted(GROUPS.iter().filter(|g| g.pair()).map(|g| g.name().to_string()).collect()));
        assert_eq!(names(&groups), sorted(GROUPS.iter().filter(|g| !g.pair()).map(|g| g.name().to_string()).collect()));
        let mut seen = std::collections::HashMap::new();
        for row in solos.iter().chain(&pairs).chain(&groups) {
            assert!(row.len() == 4 && row.iter().all(|cell| !cell.is_empty()), "{row:?}");
            if let Some(other) = seen.insert((row[1], row[2]), row[0]) {
                panic!("{} and {other} move the same way with the same things", row[0]);
            }
            if let Some(other) = seen.insert(("story", row[3]), row[0]) {
                panic!("{} and {other} have the same story", row[0]);
            }
        }
    }

    #[test]
    fn shows_start_where_the_blob_is_and_end_where_asked() {
        for &k in SHOWS {
            let mk = |t: f32| ShowCtx { t, r: 26.0, cell: 3.0, start: (900.0, 20.0), end: (1500.0, 1050.0), w: 1920.0, h: 1080.0, floor: 1050.0, seed: 0.3, text: "DONE: PARSER" };
            let a = show(k, &mk(0.0)).center.unwrap();
            assert!((a.0 - 900.0).abs() < 1.0 && (a.1 - 20.0).abs() < 1.0, "{:?} starts at {:?}", k, a);
            let b = show(k, &mk(k.duration())).center.unwrap();
            assert_eq!(b, (1500.0, 1050.0), "{:?}", k);
            let mut t = 0.0;
            while t < k.duration() {
                let p = show(k, &mk(t));
                let (x, y) = p.center.unwrap();
                assert!(x.is_finite() && y.is_finite() && p.scale.is_finite());
                t += 0.05;
            }
        }
    }

    #[test]
    fn sleep_stays_home() {
        let mut t = 0.0;
        while t < 40.0 {
            let p = sleep(&ctx(t, 1.0));
            assert!(p.dx.abs() <= 9.0 * 0.5 + 0.01 && p.lift == 0.0);
            t += 0.1;
        }
    }

    #[test]
    fn sprites_are_rectangular() {
        let all: &[Sprite] = &[
            ROCK, BOULDER, GEM, COIN, ANVIL, INGOT, LAPTOP, BLOCK, LOG, HALF_LOG, CAULDRON, BARBELL, BOOK, BOOK_FLIP, NOTE,
            HEART, STAR, BIG_STAR, SPARK, ZED, SWEAT, BULB, BUBBLE, EXCL, QMARK, DOTS, PLANE, FISH, APPLE, CLOUD,
            UMBRELLA, FLY_OPEN, FLY_SHUT, BIRD_UP, BIRD_DOWN, SPIDER, WATCH, MUG, YARN, GUITAR, TRAMPOLINE, POT, CAN,
            SIGN, BALL, PUFF,
        ];
        for s in all {
            let w = s[0].len();
            assert!(s.iter().all(|row| row.len() == w), "ragged sprite {:?}", s);
        }
    }
}
