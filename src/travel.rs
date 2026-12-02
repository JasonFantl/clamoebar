//! Ways to get from one place on the bar to another. Like activities, each is
//! a pure function of time. It starts at home, at rest, and ends `dist` away,
//! at rest.
//!
//! Some go along the bar. Some go across: out of the bar and past something
//! like the clock, over or under it, in plain sight, so no blob may be in
//! between. The rest get past anything, blobs too.

use crate::activities::*;
use crate::more::{BOARD, BOARD_FLIP};
use std::f32::consts::PI;

const FLAG: Sprite = &["srr.", "srrr", "srr.", "s...", "s...", "s...", "s..."];
/// Lying on its side, nose to the right. Low enough to pass over heads.
const SIDE_ROCKET: Sprite = &["r.wwww..", ".wwwccwr", ".wwwccwr", "r.wwww.."];
const CANNON: Sprite = &[".ddddd.", ".dkkkd.", ".ddddd.", ".ddddd.", "bbdddbb", "bb...bb"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Trip {
    /// Slow and even. How blobs get about most of the time.
    Stroll,
    /// Little hops.
    Walk,
    /// Turn into a square and tumble.
    Roll,
    /// Skateboard, with an ollie on the way.
    Skate,
    /// Tee off at a flag, then run over and pick up the ball.
    Golf,
    /// Hand over hand along the underside of the bar.
    Monkey,
    /// Upside down along the underside, one sticky step at a time.
    Gecko,
    /// One big swing on a rope.
    Swing,
    /// Down a sagging zipline strung under the bar.
    Zipline,
    /// Hop off the edge with a balloon and drift across.
    Drift,
    /// Flatten out and ooze over the top.
    Ooze,
    /// Pole vault.
    Vault,
    /// Climb into a little rocket and fly over everyone's heads.
    Rocket,
    /// Shot off the top of the screen, and down again with a splat.
    Cannon,
    /// Dig down, and pop up somewhere else.
    Tunnel,
}

pub const ALONG: &[Trip] = &[Trip::Stroll, Trip::Walk, Trip::Roll, Trip::Skate, Trip::Golf];
pub const ACROSS: &[Trip] = &[Trip::Monkey, Trip::Gecko, Trip::Swing, Trip::Zipline, Trip::Drift, Trip::Ooze, Trip::Vault];
/// The slower, quieter ways across, for when they are just roaming.
pub const SLIP: &[Trip] = &[Trip::Monkey, Trip::Gecko, Trip::Ooze];
pub const OVER: &[Trip] = &[Trip::Rocket, Trip::Cannon, Trip::Tunnel];

/// Getting out of the bar, and back in.
const DROP: f32 = 0.7;
const SWING: f32 = 1.0;
const LIFTOFF: f32 = 1.2;
const CLIMB: f32 = 0.7;
const BOOM: f32 = 1.5;
const DIG: f32 = 1.0;

impl Trip {
    pub fn is_over(self) -> bool {
        OVER.contains(&self)
    }

    /// Worth it for a trip this long, in blob radii?
    pub fn suits(self, radii: f32) -> bool {
        match self {
            Trip::Stroll => true,
            Trip::Walk => radii < 16.0,
            Trip::Golf => radii > 14.0,
            Trip::Roll | Trip::Skate => radii > 7.0,
            Trip::Swing => (12.0..30.0).contains(&radii),
            Trip::Vault => (12.0..28.0).contains(&radii),
            Trip::Monkey | Trip::Gecko | Trip::Ooze => (12.0..40.0).contains(&radii),
            Trip::Zipline | Trip::Drift => (12.0..60.0).contains(&radii),
            Trip::Rocket | Trip::Cannon | Trip::Tunnel => true,
        }
    }

    /// Seconds spent covering the distance itself.
    fn cruise(self, dist: f32) -> f32 {
        let d = dist.abs();
        match self {
            Trip::Stroll => 1.2 + d / 22.0,
            Trip::Walk => 0.3 + d / 42.0,
            Trip::Roll => 0.4 + d / 85.0,
            Trip::Skate => 0.5 + d / 110.0,
            Trip::Golf => 0.4 + d / 90.0,
            Trip::Monkey => 0.4 + d / 55.0,
            Trip::Gecko => 0.4 + d / 45.0,
            Trip::Swing => 0.8 + d / 160.0,
            Trip::Zipline => 0.6 + d / 130.0,
            Trip::Drift => 0.8 + d / 60.0,
            Trip::Ooze => 0.6 + d / 60.0,
            Trip::Vault => 0.5 + d / 280.0,
            Trip::Rocket => 0.3 + d / 150.0,
            Trip::Cannon => 0.3 + d / 700.0,
            Trip::Tunnel => 0.3 + d / 400.0,
        }
    }

    pub fn duration(self, dist: f32) -> f32 {
        self.cruise(dist)
            + match self {
                Trip::Stroll | Trip::Walk => 0.0,
                Trip::Roll => 0.3,
                Trip::Monkey | Trip::Gecko | Trip::Swing | Trip::Zipline | Trip::Drift | Trip::Ooze => DROP * 2.0 + 0.4,
                Trip::Vault => 1.6,
                Trip::Skate => 0.6,
                Trip::Golf => SWING + flight(dist) * 0.6 + 1.2,
                Trip::Rocket => LIFTOFF + CLIMB * 2.0 + 0.8,
                Trip::Cannon => BOOM + 0.3 + 0.5 + 0.9,
                Trip::Tunnel => DIG + 1.0,
            }
    }
}

/// Seconds a golf ball is in the air.
fn flight(dist: f32) -> f32 {
    0.6 + dist.abs() / 300.0
}

pub fn travel(kind: Trip, c: &Ctx, dist: f32) -> Pose {
    let f = if dist < 0.0 { -1.0 } else { 1.0 };
    let c = &Ctx { face: f, ..*c };
    let (t, r, cell) = (c.t, c.r, c.cell);
    let cruise = kind.cruise(dist);
    let mut p = Pose::default();
    p.gaze = Some((f * 1.3, 0.0));
    // For the ones that hang out of the bar: how far across, and how far out.
    let across = smooth(seg(t, DROP, DROP + cruise));
    let out = smooth(seg(t, 0.0, DROP)) * (1.0 - smooth(seg(t, DROP + cruise, DROP * 2.0 + cruise)));
    let edge = c.bar_h;
    let x = c.home + dist * across;
    let in_bar = c.ground - r * 0.86;
    let hang = |x: f32, y: f32| Some((x, lerp(in_bar, y, out)));
    match kind {
        Trip::Monkey => {
            // One hand holds on while the other reaches for the next hold.
            let holds = (dist.abs() / (r * 2.4)).ceil().max(1.0);
            let s = across * holds;
            let (k, u) = (s.floor().min(holds - 1.0), s - s.floor().min(holds - 1.0));
            let y = edge + r * (2.3 + 0.4 * (u * PI).sin());
            p.center = hang(x, y);
            p.rot = Some(f * 0.35 * (u * 2.0 * PI).sin() * out);
            if out > 0.6 {
                for hold in [k, k + 1.0] {
                    let hx = c.home + dist * hold / holds;
                    p.props.push(Prop::Line { a: (hx, edge), b: (x + (hx - x) * 0.25, y - r * 0.6), color: c.body | 0xFF00_0000, front: true });
                }
            }
            p.gaze = Some((f * 1.3, -0.8));
        }
        Trip::Gecko => {
            let step = (across * (dist.abs() / (r * 1.2)).ceil() * PI).sin().abs();
            p.center = hang(x, edge + r * 0.95);
            p.rot = Some(PI * out * f);
            p.squash = (0.1 + 0.15 * step) * out;
            if out > 0.9 {
                for side in [-1.0, 1.0] {
                    p.props.push(c.line((x + side * r * (0.5 + 0.3 * step), edge), (x + side * r * 0.4, edge + r * 0.4), DARK));
                }
            }
            p.gaze = Some((f * 1.3, 0.6));
        }
        Trip::Swing => {
            let (mid, half) = (c.home + dist / 2.0, dist.abs() / 2.0);
            let low = r * 2.2;
            let len = half.hypot(low);
            let start = half.atan2(low);
            let a = f * start * (2.0 * across - 1.0);
            let at = (mid + a.sin() * len, edge + a.cos() * len);
            p.center = Some((at.0, if out < 1.0 { lerp(in_bar, at.1, out) } else { at.1 }));
            if out > 0.6 {
                p.props.push(c.line((mid, edge), (at.0, p.center.unwrap().1 - r * 0.6), TAN));
            }
            p.squash = -0.25 * (across * PI).sin();
            p.wide = across > 0.05 && across < 0.95;
            p.gaze = Some((f * 1.3, if across < 0.5 { 0.8 } else { -0.8 }));
        }
        Trip::Zipline => {
            let sag = (dist.abs() * 0.1).min(r * 3.0) * 4.0 * across * (1.0 - across);
            let wheel = (x, edge + cell + sag);
            p.center = hang(x, wheel.1 + r * 1.6);
            p.rot = Some(-f * 0.3 * (across * PI).sin());
            let strung = seg(t, 0.0, DROP * 0.8) * (1.0 - seg(t, DROP * 1.2 + cruise, DROP * 2.0 + cruise));
            if strung > 0.0 {
                let (a, b) = ((c.home, edge), (c.home + dist, edge));
                let far = if across > 0.0 { 1.0 } else { strung };
                p.props.push(c.line(a, if across > 0.0 { wheel } else { (lerp(a.0, b.0, far), edge) }, STEEL));
                if across > 0.0 {
                    p.props.push(c.line(wheel, b, STEEL));
                }
                if out > 0.8 {
                    p.props.push(Prop::Line { a: wheel, b: (x, wheel.1 + r * 0.8), color: DARK, front: true });
                }
            }
            p.wide = across > 0.02 && across < 0.98;
        }
        Trip::Drift => {
            let bob = (t * 2.2).sin() * cell * (across * PI).sin();
            let y = edge + r * 4.6 + bob;
            p.center = hang(x, y);
            p.rot = Some((t * 1.7).sin() * 0.15 * out);
            let blown = smooth(seg(t, 0.05, DROP)) * (1.0 - seg(t, DROP * 1.2 + cruise, DROP * 1.3 + cruise));
            if blown > 0.05 {
                let body = p.center.unwrap().1;
                let top = body - r * 2.6;
                p.props.push(c.line((x, body - r * 0.8), (x, top + r * blown), DARK));
                p.props.push(Prop::Disk { x, y: top, r: r * 0.95 * blown, flat: 1.1, color: RED, front: true });
            }
            let pop = DROP * 1.3 + cruise;
            if t > pop && t < pop + 0.3 {
                p.props.push(Prop::Spr { s: SPARK, x, y: edge + r * 0.6, flip: false, tint: WHITE, front: true });
            }
            p.gaze = Some((f * 0.8, -1.0));
        }
        Trip::Ooze => {
            // Up and over, thin enough to fit between the top of the screen
            // and the text. Only flat away from the ends, where there is room.
            let from_end = across.min(1.0 - across) * dist.abs();
            let flat = smooth(from_end / (r * 3.0));
            p.dx = dist * across;
            p.lift = (c.ground - cell * 4.0) * out;
            p.squash = 1.0 * flat + 0.06 * (t * 7.0).sin() * flat;
            p.wob = Some(0.2 + 0.4 * flat);
            p.gaze = Some((f * 1.3, 0.5));
        }
        Trip::Vault => {
            let jump = 0.8;
            let land = jump + cruise;
            let u = seg(t, jump, land);
            let up = c.ground + r * 6.0;
            p.dx = dist * u;
            p.lift = 4.0 * up * u * (1.0 - u);
            // Plant the pole, bend it, let go.
            if t > 0.1 && u < 0.3 {
                let foot = c.at(f * r * 1.7, 0.0);
                let grip = c.at(p.dx + f * r * 0.5, p.lift + r * 1.2 + r * 1.2 * (1.0 - seg(t, 0.4, jump)));
                p.props.push(Prop::Line { a: foot, b: grip, color: TAN, front: true });
            }
            p.squash = 0.35 * hop(t, 0.3, jump, 1.0) - 0.25 * (u * PI).sin() + thud(t, land, 0.45);
            p.rot = Some(f * smooth(u) * 2.0 * PI);
            p.wide = u > 0.0 && u < 1.0;
            if t > land + 0.1 && t < land + 0.6 {
                p.props.push(c.spr(STAR, dist, c.head() + cell).front().noflip());
            }
        }
        Trip::Stroll => {
            let u = seg(t, 0.0, cruise);
            // Off gently, then at an even pace, so a long way is no faster.
            let ease = (1.0 / cruise).min(0.4);
            let v = 1.0 / (1.0 - ease);
            let at = |u: f32| if u < ease { v * u * u / (2.0 * ease) } else { v * (u - ease / 2.0) };
            let across = if u > 0.5 { 1.0 - at(1.0 - u) } else { at(u) };
            p.dx = dist * across;
            let on = (u * 6.0).min((1.0 - u) * 6.0).min(1.0);
            p.squash = 0.05 * (across * dist.abs() / r * 2.6).sin() * on;
            p.gaze = Some((f * 0.9, 0.0));
        }
        Trip::Walk => {
            let u = seg(t, 0.0, cruise);
            p.dx = dist * smooth(u);
            let step = (u * (cruise * 2.2).ceil() * PI).sin().abs();
            p.lift = step * r * 0.3;
            p.squash = (0.12 * (1.0 - step) - 0.06) * (u * 8.0).min((1.0 - u) * 8.0).min(1.0);
        }
        Trip::Roll => {
            let u = smooth(seg(t, 0.2, 0.2 + cruise));
            p.dx = dist * u;
            // Whole quarter turns, so it ends flat side down.
            let turns = (dist.abs() / (r * PI / 2.0)).round().max(1.0);
            p.p = Some(if t < 0.2 + cruise { 5.0 } else { 2.0 });
            p.wob = Some(0.05);
            p.rot = Some(f * u * turns * PI / 2.0);
            p.lift = (u * turns * PI).sin().abs() * r * 0.25;
            p.gaze = None;
        }
        Trip::Skate => {
            let u = smooth(seg(t, 0.3, 0.3 + cruise));
            p.dx = dist * u;
            let on = smooth(seg(t, 0.0, 0.3)) * (1.0 - smooth(seg(t, 0.3 + cruise, 0.6 + cruise)));
            let mid = 0.3 + cruise / 2.0;
            let air = hop(t, mid - 0.35, mid + 0.35, r * 0.9);
            p.lift = cell * 1.5 * on + air;
            if on > 0.2 {
                let board = if air > r * 0.3 && (t * 10.0) as i32 % 2 == 0 { BOARD_FLIP } else { BOARD };
                p.props.push(c.spr(board, p.dx, air * 0.8).front().noflip());
            }
            p.squash = thud(t, mid + 0.35, 0.3);
            p.wide = air > r * 0.4;
        }
        Trip::Golf => {
            let air = flight(dist);
            let run = SWING + air * 0.6;
            let there = run + cruise;
            let (tee, hole) = (f * r * 1.4, dist + f * r * 1.2);
            p.dx = dist * smooth(seg(t, run, there));
            let running = t > run && t < there;
            if t > 0.1 && t < there + 1.0 {
                p.props.push(c.spr(FLAG, dist + f * r * 1.6, 0.0).noflip());
            }
            // The ball sits, flies, and waits by the flag to be picked up.
            if t < there + 0.8 {
                let u = seg(t, SWING, SWING + air);
                let high = (c.ground - cell * 4.0).min(r + dist.abs() * 0.25);
                let held = smooth(seg(t, there, there + 0.3));
                let x = lerp(lerp(tee, hole, u), dist, held);
                let up = hop(u, 0.0, 1.0, high) + (c.head() + cell) * held;
                p.props.push(c.spr(BALL, x, up).tint(WHITE).front().noflip());
            }
            if t < run {
                // Wind up, swing through.
                let back = smooth(seg(t, 0.3, 0.8));
                let hit = smooth(seg(t, 0.85, SWING));
                let angle = PI * 0.85 + back * PI * 0.6 - hit * PI * 0.75;
                let (_, _, club) = c.tool(f * r * 0.7, r * 1.1, angle, r * 1.1, STEEL);
                p.props.push(club);
                p.squash = thud(t, SWING, -0.25);
                p.gaze = Some((f * 1.3, if t < SWING { 0.8 } else { -0.8 }));
            }
            if running {
                p.lift = (t * 11.0).sin().abs() * r * 0.3 * (seg(t, run, run + 0.2)).min(1.0 - seg(t, there - 0.2, there));
            }
            if t > there {
                p.lift = hop(t, there + 0.3, there + 0.8, r * 0.5);
                p.gaze = Some((0.0, -0.8));
                p.open = (t > there + 0.8).then_some(0.5);
            }
        }
        Trip::Rocket => {
            // Short enough to fit between the top of the screen and the heads below.
            let cruise_up = (c.ground - cell * 5.0).max(0.0);
            let (fly, down) = (LIFTOFF + CLIMB, LIFTOFF + CLIMB + cruise);
            let landed = down + CLIMB;
            let up = cruise_up * (smooth(seg(t, LIFTOFF, fly)) - smooth(seg(t, down, landed)));
            let x = dist * smooth(seg(t, fly, down));
            p.dx = x;
            let inside = smooth(seg(t, 0.5, 1.0)) * (1.0 - smooth(seg(t, landed, landed + 0.4)));
            p.scale = 1.0 - inside;
            p.lift = hop(t, 0.4, 1.0, r * 0.7) + hop(t, landed, landed + 0.6, r * 0.8);
            if t > 0.1 && t < landed + 0.6 {
                p.props.push(c.spr(SIDE_ROCKET, x, up).front());
            }
            if t > LIFTOFF - 0.3 && t < landed {
                for k in 0..5 {
                    let a = (t * 24.0 + k as f32 * 1.7).sin();
                    let back = cell * (4.5 + k as f32 * 0.8);
                    p.props.push(c.dot(x - f * back, up + cell * (1.8 + a * 0.6), if k < 3 { YELLOW } else { ORANGE }));
                }
            }
            if t > landed + 0.4 && t < landed + 0.8 {
                p.props.push(c.spr(PUFF, x, cell).front().noflip());
            }
        }
        Trip::Cannon => {
            let off = BOOM + 0.3;
            let fall = off + cruise;
            let land = fall + 0.5;
            let sky = c.ground + r * 3.0;
            // Only ever sideways while off the top of the screen.
            p.dx = dist * smooth(seg(t, off, fall));
            let drop = seg(t, fall, land);
            p.lift = if t < BOOM {
                hop(t, 0.3, 0.9, r * 1.2)
            } else {
                sky * (seg(t, BOOM, off) - drop * drop)
            };
            p.scale = 1.0 - 0.45 * smooth(seg(t, 0.6, 0.9)) * (1.0 - seg(t, off, fall));
            if t > 0.1 && t < off + 0.4 {
                p.props.push(c.spr(CANNON, 0.0, 0.0).front().noflip());
            }
            if t > 0.9 && t < BOOM {
                p.props.push(c.spr(SPARK, cell * 4.0, cell * (6.0 - 4.0 * seg(t, 0.9, BOOM))).front().noflip());
            }
            if t > BOOM && t < BOOM + 0.5 {
                for k in [-1.0, 0.0, 1.0] {
                    p.props.push(c.spr(PUFF, k * cell * 3.0, cell * 6.0 + (t - BOOM) * r).front().noflip());
                }
            }
            p.squash = if t > BOOM && t < land { -0.3 } else { thud(t, land, 0.6) };
            p.wide = t > 0.9 && t < land;
            p.gaze = Some((0.0, if t < fall { -1.0 } else { 1.0 }));
            if t > land && t < land + 0.7 {
                let a = (t - land) * 9.0;
                p.props.push(c.spr(STAR, dist + a.cos() * r, c.head()).front().noflip());
                p.open = Some(0.5);
            }
        }
        Trip::Tunnel => {
            let up = DIG + cruise;
            let under = smooth(seg(t, 0.3, DIG)) * (1.0 - smooth(seg(t, up, up + 0.35)));
            p.dx = dist * smooth(seg(t, DIG, up));
            p.lift = -r * 2.8 * under + hop(t, up + 0.3, up + 0.8, r * 0.8);
            p.sink = true;
            p.squash = thud(t, up + 0.8, 0.3);
            p.gaze = Some((0.0, if t < DIG { 1.0 } else { -0.6 }));
            // Dirt, where it goes in and where it comes out.
            for (at, dx) in [(0.3, 0.0), (0.6, 0.0), (up - 0.2, dist), (up + 0.1, dist)] {
                if t > at && t < at + 0.6 {
                    for k in 0..5 {
                        let side = k as f32 / 2.0 - 1.0;
                        let u = (t - at) / 0.6;
                        p.props.push(c.dot(dx + side * r * (0.5 + 0.8 * u), hop(u, 0.0, 1.0, r * 0.9), if k % 2 == 0 { BROWN } else { TAN }));
                    }
                }
            }
        }
    }
    // Everything ends at rest, exactly where it was going.
    let dur = kind.duration(dist);
    let end = 1.0 - seg(t, dur - 0.2, dur);
    p.lift *= end;
    p.squash *= end;
    p.scale = 1.0 + (p.scale - 1.0) * end;
    p
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::pose_span;

    /// Where it is, from where it started: across, and up off the ground.
    fn at(p: &Pose, c: &Ctx) -> (f32, f32) {
        p.center.map_or((p.dx, p.lift), |(x, y)| (x - c.home, c.ground - c.r * 0.86 - y))
    }

    fn each(mut check: impl FnMut(Trip, f32, &mut dyn FnMut(f32) -> (Pose, Ctx))) {
        for &kind in ALONG.iter().chain(ACROSS).chain(OVER) {
            for dist in [-900.0, -190.0, -40.0, 40.0, 190.0, 900.0] {
                if !kind.suits(f32::abs(dist) / 9.0) {
                    continue;
                }
                check(kind, dist, &mut |t| {
                    let c = Ctx { t, dur: 1.0, r: 9.0, cell: 2.0, home: 1000.0, ground: 29.0, bar_h: 32.0, below: 1000.0, face: 1.0, seed: 0.4, body: 0 };
                    (travel(kind, &c, dist), c)
                });
            }
        }
    }

    #[test]
    fn start_here_end_there_and_never_jump() {
        each(|kind, dist, at| {
            let dur = kind.duration(dist);
            let mut see = |t: f32| {
                let (p, c) = at(t);
                let hidden = p.scale < 0.05 || (p.center.is_none() && (p.lift > 40.0 || p.lift < -20.0));
                (super::tests::at(&p, &c), p.scale, hidden)
            };
            let (a, b) = (see(0.0), see(dur));
            assert!(a.0.0.abs() < 0.1 && a.0.1.abs() < 0.1 && (a.1 - 1.0).abs() < 0.01, "{kind:?} starts at rest: {a:?}");
            assert!((b.0.0 - dist).abs() < 0.1 && b.0.1.abs() < 0.1 && (b.1 - 1.0).abs() < 0.01, "{kind:?} ends at rest: {b:?}");
            let mut last = a;
            for k in 1..=(dur * 30.0) as usize {
                let now = see(k as f32 / 30.0);
                let d = (now.0.0 - last.0.0).hypot(now.0.1 - last.0.1);
                assert!(last.2 || d < 20.0, "{kind:?} {dist}: jumped {d} at {k}");
                last = now;
            }
        });
    }

    #[test]
    fn stay_between_here_and_there() {
        each(|kind, dist, at| {
            let (lo, hi) = (1000.0 + dist.min(0.0) - 2.2 * 9.0, 1000.0 + dist.max(0.0) + 2.2 * 9.0);
            for k in 0..=(kind.duration(dist) * 30.0) as usize {
                let (p, c) = at(k as f32 / 30.0);
                if let Some((a, b)) = pose_span(&p, &c) {
                    assert!(a >= lo - 0.5 && b <= hi + 0.5, "{kind:?} {dist} frame {k}: {a}..{b} outside {lo}..{hi}");
                }
            }
        });
    }

    /// Crossing means over or under: past the ends, nothing is ever level with
    /// the clock's text, which is in the middle of the bar.
    #[test]
    fn crossing_keeps_off_the_clock() {
        each(|kind, dist, at| {
            if !ACROSS.contains(&kind) {
                return;
            }
            let near = |x: f32| (x - 1000.0).abs() < 2.2 * 9.0 + 0.5 || (x - 1000.0 - dist).abs() < 2.2 * 9.0 + 0.5;
            for k in 0..=(kind.duration(dist) * 30.0) as usize {
                let (p, c) = at(k as f32 / 30.0);
                let (dx, up) = super::tests::at(&p, &c);
                if near(1000.0 + dx) {
                    continue;
                }
                let y = c.ground - c.r * 0.86 - up;
                let sy = (1.0 - 0.62 * p.squash).clamp(0.3, 1.8);
                // Drawn from its feet up when it is not hanging.
                let (top, bottom) = if p.center.is_some() { (y - c.r * sy, y + c.r * sy) } else { (f32::MIN, c.ground - p.lift) };
                assert!(bottom <= 10.0 || top >= 28.0, "{kind:?} frame {k}: {top}..{bottom} at {dx}");
            }
        });
    }

    /// Going over means over: away from both ends, nothing is drawn low
    /// enough to touch a blob sitting on the bar.
    #[test]
    fn over_means_over() {
        each(|kind, dist, at| {
            if !kind.is_over() {
                return;
            }
            let near = |x: f32| (x - 1000.0).abs() < 2.2 * 9.0 + 0.5 || (x - 1000.0 - dist).abs() < 2.2 * 9.0 + 0.5;
            let head = 29.0 - 9.0 * 1.86;
            for k in 0..=(kind.duration(dist) * 30.0) as usize {
                let (p, c) = at(k as f32 / 30.0);
                let body_seen = p.scale > 0.05 && p.lift > -2.4 * c.r && c.ground - p.lift > 0.0;
                assert!(!body_seen || near(c.home + p.dx), "{kind:?} {dist} frame {k}: body at {} lift {}", p.dx, p.lift);
                for prop in &p.props {
                    let (x, y) = match prop {
                        Prop::Spr { x, y, .. } | Prop::Dot { x, y, .. } => (*x, *y),
                        _ => panic!("unexpected prop"),
                    };
                    assert!(near(x) || y <= head + 0.5, "{kind:?} {dist} frame {k}: prop at {x},{y}");
                }
            }
        });
    }
}
