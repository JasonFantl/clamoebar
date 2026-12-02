//! Quiet things to do, alone and together. These are what blobs do most of the
//! time, so they must not catch your eye: slow, small, in the bar, and with
//! next to nothing but the blobs themselves. The tests hold them to that.

use crate::activities::*;
use crate::stories::{held, track};
use std::f32::consts::PI;

pub fn solo(act: Act, c: &Ctx) -> Option<Pose> {
    let t = c.t;
    let (r, f, cell) = (c.r, c.face, c.cell);
    let mut p = Pose::default();
    match act {
        Act::Rocking => {
            let s = (t * 2.0 * PI / 2.8).sin() * held(t, 0.2, 1.4, 6.6, 7.8);
            p.dx = s * r * 0.25;
            p.rot = Some(s * 0.25);
            p.p = Some(2.5);
            p.wob = Some(0.1);
        }
        Act::Bobbing => {
            let on = held(t, 0.0, 1.0, 6.4, 7.4);
            let s = pulse(t, 2.5) * on;
            p.lift = s * r * 0.22;
            p.squash = (0.06 - 0.14 * s) * on;
        }
        Act::DeepBreath => {
            let full = held(t, 0.5, 2.6, 3.1, 5.0);
            // No bigger, or it gets a highlight, which pops.
            p.scale = 1.0 + 0.06 * full;
            p.squash = -0.14 * full + 0.14 * held(t, 3.6, 4.8, 5.0, 5.9);
            p.open = (full > 0.6 || (4.2..5.4).contains(&t)).then_some(0.5);
        }
        Act::Daydream => {
            let up = held(t, 0.3, 1.6, 6.4, 7.6);
            p.gaze = Some((f * track(t, &[(0.4, 0.0), (2.0, 1.1), (4.2, 1.1), (6.2, 0.2)]), -up));
            p.rot = Some(f * 0.15 * up);
            p.p = Some(2.4);
            p.squash = 0.05 * (t * 1.4).sin() * up;
        }
        Act::SlowBlink => {
            let shut = held(t, 0.8, 1.4, 1.8, 2.4).max(held(t, 3.0, 3.6, 4.0, 4.6));
            p.open = Some(1.0 - shut);
            p.squash = 0.04 * shut;
            p.gaze = Some((0.0, 0.0));
        }
        Act::Settle => {
            // A bit of a wiggle, and comfortable.
            p.dx = (t * 5.0).sin() * cell * 0.7 * held(t, 0.3, 0.8, 1.6, 2.2);
            p.squash = 0.3 * held(t, 1.2, 2.6, 5.8, 7.0);
            p.open = (2.4..6.0).contains(&t).then_some(0.5);
        }
        Act::TallLook => {
            p.squash = -0.3 * held(t, 0.4, 1.7, 5.2, 6.6);
            p.gaze = Some((f * track(t, &[(1.5, 0.0), (2.2, 1.3), (3.2, 1.3), (4.0, -1.3), (5.0, -1.3), (5.6, 0.0)]), -0.4));
        }
        Act::NodOff => {
            // Down, and up again. Down, and up again.
            let nod = held(t, 0.8, 2.2, 2.5, 3.0).max(held(t, 3.6, 5.2, 6.0, 6.5));
            p.squash = 0.24 * nod;
            p.rot = Some(f * 0.2 * nod);
            p.p = Some(2.4);
            p.open = Some(1.0 - nod);
            p.gaze = Some((0.0, 0.6 * nod));
        }
        Act::LittleWave => {
            let up = held(t, 0.4, 1.1, 3.8, 4.6);
            p.extra.push(Extra { dx: f * r * 1.08, up: r * (0.8 + 0.3 * up) + (t * 4.5).sin() * r * 0.18 * up, r: 0.28 * up, eyes: None });
            p.gaze = Some((0.0, -0.8));
            p.open = (2.4..4.2).contains(&t).then_some(0.5);
        }
        Act::SwingFeet => {
            // Sits up a little, with two small feet going to and fro.
            let up = held(t, 0.2, 1.2, 6.4, 7.4);
            p.lift = r * 0.3 * up;
            let swing = (t * 2.0 * PI / 1.9).sin() * r * 0.2 * up;
            for (side, way) in [(-1.0, 1.0), (1.0, -1.0)] {
                p.extra.push(Extra { dx: side * r * 0.55 + swing * way, up: r * 0.28, r: 0.3 * up, eyes: None });
            }
            p.gaze = Some((f * 0.6, 0.3));
            p.wob = Some(0.1);
        }
        Act::HeadTilt => {
            let tilt = track(t, &[(0.4, 0.0), (1.2, 1.0), (2.5, 1.0), (3.5, -1.0), (4.6, -1.0), (5.4, 0.0)]);
            p.rot = Some(f * 0.35 * tilt);
            p.dx = f * tilt * cell;
            p.p = Some(2.7);
            p.wob = Some(0.1);
            p.gaze = Some((f * tilt * 0.9, -0.2));
        }
        Act::Mote => {
            // A speck of dust drifts down. Its eyes go with it.
            let u = seg(t, 0.4, 8.0);
            let x = f * r * (1.5 - 2.6 * u + 0.35 * (t * 1.2).sin());
            let up = r * lerp(2.5, 0.1, u);
            if u > 0.0 && u < 1.0 {
                p.props.push(c.dot(x, up, GREY));
            }
            p.gaze = Some(((x / r).clamp(-1.2, 1.2), ((r - up) / r).clamp(-1.0, 1.0)));
        }
        _ => return None,
    }
    Some(p)
}

pub fn group(kind: Group, c: &Ctx, idx: usize, homes: &[f32]) -> Option<Pose> {
    let t = c.t;
    let r = c.r;
    let n = homes.len();
    let first = idx == 0;
    let mut p = Pose::default();
    let other = homes.get(1 - idx.min(1)).copied().unwrap_or(c.home);
    let toward = (other - c.home).signum();
    let gap = (other - c.home).abs();
    let mean = homes.iter().sum::<f32>() / n as f32;
    let meet = |from_middle: f32| toward * (gap / 2.0 - from_middle);
    match kind {
        // ---- Pairs ----
        Group::LeanTogether => {
            let near = held(t, 0.3, 2.8, 6.8, 9.2);
            let lean = held(t, 2.8, 3.8, 6.0, 6.8);
            p.dx = meet(r * 0.98) * near;
            p.rot = Some(toward * 0.25 * lean);
            p.p = Some(2.4);
            p.squash = (0.1 + 0.04 * (t * 1.8).sin()) * lean;
            p.open = (lean > 0.5).then_some(if t > 4.6 { 0.0 } else { 0.5 });
            p.gaze = Some((toward * 0.9, 0.0));
        }
        Group::Nudge => {
            p.dx = meet(r * 1.02) * held(t, 0.3, 2.6, 5.8, 8.0);
            // Both move: one is pushed, then the other.
            let push = held(t, 3.0, 3.4, 3.6, 4.2) - held(t, 4.5, 4.9, 5.1, 5.7);
            p.dx += r * 0.3 * push;
            p.gaze = Some((toward * 1.2, 0.0));
            p.open = (t > 5.2 && t < 7.4).then_some(0.5);
        }
        Group::Cushion => {
            // One makes itself soft. The other has a little lie down on it.
            let on = held(t, 0.8, 4.4, 7.4, 11.0);
            if first {
                p.dx = toward * gap * on;
                let up = smooth(seg(on, 0.35, 0.85));
                p.lift = r * 1.05 * up;
                p.squash = 0.2 * held(t, 4.2, 5.0, 6.9, 7.5);
                p.open = (4.8..7.3).contains(&t).then_some(0.0);
                p.gaze = Some((toward * 0.8, 0.5));
            } else {
                p.squash = 0.45 * held(t, 0.6, 2.2, 9.4, 10.8) + 0.03 * (t * 1.8).sin() * held(t, 4.0, 5.0, 7.0, 7.6);
                p.open = (2.0..9.6).contains(&t).then_some(0.5);
                p.gaze = Some((toward * 0.6, -0.4));
            }
        }
        Group::LookTogether => {
            // One has seen something. After a while, so has the other.
            let see = if first { (0.8, 5.2) } else { (2.6, 5.6) };
            let look = held(t, see.0, see.0 + 0.7, see.1, see.1 + 0.6);
            let each_other = held(t, 5.9, 6.4, 7.4, 7.9).max(if first { 0.0 } else { held(t, 1.4, 1.8, 2.2, 2.6) });
            p.gaze = Some((1.2 * look + toward * 1.2 * each_other, -0.8 * look));
            p.squash = -0.1 * look;
            p.open = (6.4..7.6).contains(&t).then_some(0.5);
        }
        Group::BreatheTogether => {
            p.dx = meet(r * 1.5) * held(t, 0.3, 2.4, 7.0, 9.0);
            let late = (1.0 - smooth(seg(t, 2.0, 5.0))) * if first { 0.0 } else { PI };
            let breath = (t * 2.0 * PI / 2.6 + late).sin() * held(t, 0.5, 1.5, 8.0, 9.2);
            p.scale = 1.0 + 0.05 * breath;
            p.squash = -0.05 * breath;
            p.open = (t > 4.6 && t < 8.2).then_some(0.5);
            p.gaze = Some((toward * 0.8, 0.0));
        }
        Group::WaveHello => {
            let (a, b) = if first { (0.5, 3.0) } else { (2.2, 4.8) };
            let up = held(t, a, a + 0.7, b, b + 0.8);
            p.extra.push(Extra { dx: toward * r * 1.08, up: r * (0.8 + 0.3 * up) + (t * 4.5).sin() * r * 0.18 * up, r: 0.28 * up, eyes: None });
            p.gaze = Some((toward * 1.2, 0.0));
            p.open = (up > 0.8).then_some(0.5);
        }
        Group::Boop => {
            p.dx = meet(r * 0.97) * track(t, &[(0.4, 0.0), (1.8, 0.75), (2.4, 0.75), (3.4, 1.0), (4.0, 1.0), (6.2, 0.0)]);
            let touch = held(t, 3.3, 3.5, 3.9, 4.3);
            p.squash = -0.1 * touch;
            p.open = Some(1.0 - touch);
            p.gaze = Some((if (4.6..6.2).contains(&t) { -toward * 0.6 } else { toward * 1.2 }, 0.0));
        }
        Group::HoldHands => {
            let near = held(t, 0.3, 2.2, 6.8, 8.6);
            let hold = held(t, 2.2, 3.2, 5.9, 6.8);
            p.dx = meet(r * 1.75) * near;
            let swing = (t * 2.0 * PI / 2.4).sin() * r * 0.18 * hold;
            for k in 1..=3 {
                let k = k as f32 / 3.0;
                p.extra.push(Extra { dx: p.dx + toward * r * lerp(0.9, 1.65, k), up: r * 0.7 + swing * k, r: 0.27 * hold, eyes: None });
            }
            p.gaze = Some((toward * 0.8, 0.1));
            p.open = (hold > 0.8).then_some(0.5);
        }
        Group::BackToBack => {
            let near = held(t, 0.3, 2.8, 6.8, 9.2);
            let sit = held(t, 2.8, 3.8, 6.0, 6.8);
            p.dx = meet(r * 0.98) * near;
            p.squash = 0.15 * sit;
            // Each looks out its own way.
            let out = held(t, 2.4, 3.2, 6.4, 7.0);
            p.gaze = Some((toward * (1.0 - 2.2 * out), -0.2 * out));
        }
        // ---- Groups ----
        Group::SoftRipple => {
            for at in [0.5 + idx as f32 * 0.5, 4.2 + (n - 1 - idx) as f32 * 0.5] {
                let up = held(t, at, at + 0.7, at + 0.7, at + 1.4);
                p.lift += r * 0.28 * up;
                p.squash -= 0.1 * up;
            }
            p.gaze = Some((if t < 3.8 { 0.9 } else { -0.9 }, 0.0));
        }
        Group::HeadsTurn => {
            let (there, back) = (0.6 + idx as f32 * 0.45, 4.0 + (n - 1 - idx) as f32 * 0.45);
            let look = track(t, &[(there, 0.0), (there + 0.6, 1.3), (back, 1.3), (back + 0.8, -1.3), (7.4, -1.3), (8.0, 0.0)]);
            p.gaze = Some((look, -0.2));
            p.dx = look * r * 0.1;
        }
        Group::PassNudge => {
            let near = held(t, 0.3, 3.2, 6.6, 9.4);
            let x = mean + (idx as f32 - (n as f32 - 1.0) / 2.0) * r * 2.05;
            p.dx = (x - c.home) * near;
            let at = 3.4 + idx as f32 * 0.5;
            let push = held(t, at, at + 0.4, at + 0.5, at + 1.1);
            p.dx += r * 0.2 * push;
            p.rot = Some(0.2 * push);
            p.p = Some(2.4);
            p.gaze = Some((if t < at { -0.9 } else { 0.9 }, 0.0));
        }
        _ => return None,
    }
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Nothing here may be fast, big, out of the bar, or full of things.
    const FASTEST: f32 = 3.5;
    const R: f32 = 9.0;

    fn ctx(t: f32, dur: f32, home: f32, face: f32) -> Ctx {
        Ctx { t, dur, r: R, cell: 2.0, home, ground: 29.0, bar_h: 32.0, below: 900.0, face, seed: 0.37, body: 0xFF5050E0 }
    }

    fn check(name: &str, dur: f32, pose: &dyn Fn(f32) -> Pose) {
        let mut last: Option<Pose> = None;
        for k in 0..=(dur * 60.0) as usize {
            let t = k as f32 / 60.0;
            let p = pose(t);
            assert!(p.center.is_none() && !p.sink && p.lift >= 0.0 && p.lift < R * 1.9, "{name} leaves its place at {t}: lift {}", p.lift);
            assert!(p.props.len() <= 4, "{name} has {} things at {t}", p.props.len());
            assert!((p.scale - 1.0).abs() < 0.16, "{name} is {} times its size at {t}", p.scale);
            if let Some(l) = &last {
                let speed = (p.dx - l.dx).hypot(p.lift - l.lift) * 60.0 / R;
                assert!(speed < FASTEST, "{name} moves {speed:.1} radii a second at {t:.2}");
                let turn = (p.rot.unwrap_or(0.0) - l.rot.unwrap_or(0.0)).abs() * 60.0;
                assert!(turn < 2.0, "{name} turns {turn:.1} radians a second at {t:.2}");
            }
            last = Some(p);
        }
    }

    #[test]
    fn quiet_things_are_quiet() {
        for &act in ALL.iter().filter(|a| a.quiet()) {
            for face in [1.0, -1.0] {
                let d = act.duration();
                check(act.name(), d, &|t| crate::activities::solo(act, &ctx(t, d, 500.0, face)));
            }
        }
        for &g in GROUPS.iter().filter(|g| g.quiet()) {
            let d = g.duration();
            for n in if g.pair() { 2..=2 } else { g.min()..=5 } {
                let homes: Vec<f32> = (0..n).map(|k| 400.0 + k as f32 * R * 5.0).collect();
                for i in 0..n {
                    check(g.name(), d, &|t| crate::activities::group(g, &ctx(t, d, homes[i], 1.0), i, &homes));
                }
            }
        }
    }

    /// Enough of them in every mood that they do not get old either.
    #[test]
    fn there_is_always_something_quiet_to_do() {
        for mood in [Mood::Working, Mood::Relaxed, Mood::Impatient] {
            let many = ALL.iter().filter(|a| a.quiet() && !a.at_item() && a.weight(mood) > 0.0).count();
            assert!(many >= 12, "only {many} quiet things for {mood:?}");
        }
        assert!(GROUPS.iter().filter(|g| g.quiet() && g.pair()).count() >= 10);
    }
}
