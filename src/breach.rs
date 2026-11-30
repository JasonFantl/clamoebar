//! The third batch: activities that hang out of the bottom of the bar, and
//! ones done to the things in it (the clock, the workspaces, the icons).
//!
//! The second kind only happen right beside one of those things, with `face`
//! toward it. Its edge is `WALL` radii away, and nothing is drawn past it.

use crate::activities::*;
use std::f32::consts::PI;

const BUCKET: Sprite = &[".ggg.", "g...g", "sssss", "sssss", ".sss."];
const BOOT: Sprite = &["bb..", "bb..", "bbbb", "kkkk"];
#[cfg(test)]
const SPRITES: &[Sprite] = &[BUCKET, BOOT];

/// How far the thing it is facing is, in radii.
pub const WALL: f32 = 2.2;

pub fn solo(act: Act, c: &Ctx) -> Option<Pose> {
    let t = c.t;
    let (r, f, cell) = (c.r, c.face, c.cell);
    let rest = (c.home, c.ground - r * 0.86);
    let edge = c.bar_h;
    let mut p = Pose::default();
    // Between its place in the bar and somewhere hanging below it.
    let between = |hang: (f32, f32), k: f32| Some((lerp(rest.0, hang.0, k), lerp(rest.1, hang.1, k)));
    match act {
        Act::Bat => {
            // Flips over and hangs from the underside, fast asleep.
            let k = smooth(seg(t, 0.2, 1.0)) * (1.0 - smooth(seg(t, 6.0, 6.7)));
            let sway = (t * 1.8).sin() * cell * k;
            p.center = between((c.home + sway, edge + r * 1.5), k);
            p.rot = Some(PI * k);
            p.wob = Some(0.05);
            if k > 0.8 {
                for side in [-1.0, 1.0] {
                    p.props.push(c.line((c.home + side * cell * 1.5, edge), (c.home + sway + side * cell, edge + r * 0.7), DARK));
                }
            }
            let asleep = t > 1.4 && t < 5.4;
            p.open = asleep.then_some(0.0);
            p.wide = (5.4..6.0).contains(&t);
            if asleep {
                let age = (t - 1.4).rem_euclid(1.3);
                p.props.push(c.spr(ZED, f * (r * 0.9 + age * cell), -(edge - c.ground) - r * (1.0 + age)).front().noflip());
            }
        }
        Act::PullUps => {
            let k = smooth(seg(t, 0.2, 0.8)) * (1.0 - smooth(seg(t, 6.2, 6.8)));
            // Four good ones, then one it only just manages.
            let mut up = 0.0;
            for n in 0..4 {
                up += pulse(seg(t, 1.0 + n as f32 * 0.8, 1.8 + n as f32 * 0.8), 1.0);
            }
            up += pulse(seg(t, 4.2, 6.0), 1.0) * (1.0 + 0.08 * (t * 30.0).sin());
            let y = edge + r * (2.5 - 1.3 * up.min(1.0));
            p.center = between((c.home, y), k);
            p.squash = -0.2 * (1.0 - up.min(1.0)) * k;
            if k > 0.7 {
                for side in [-1.0, 1.0] {
                    p.props.push(Prop::Line { a: (c.home + side * r * 0.9, edge), b: (c.home + side * r * 0.7, y - r * 0.4), color: c.body | 0xFF00_0000, front: true });
                }
            }
            p.gaze = Some((0.0, -1.0));
            if t > 4.4 && t < 6.0 {
                p.open = Some(0.5);
                let fall = ((t - 4.4) * 1.5).fract();
                p.props.push(c.spr(SWEAT, f * r * 1.3, c.ground - y - fall * r).front().noflip());
            }
        }
        Act::Drip => {
            // A drop of itself stretches down out of the bar, dangles, and
            // snaps back.
            p.center = Some(rest);
            let down = smooth(seg(t, 0.3, 2.6));
            let back = seg(t, 3.2, 3.5);
            let out = down * (1.0 - back * back);
            let bounce = if t > 2.6 && t < 3.2 { ((t - 2.6) * 16.0).sin() * 0.06 } else { 0.0 };
            let len = r * 5.5 * (out + bounce * out);
            // One unbroken strand, however far it stretches.
            if out > 0.1 {
                let color = c.body | 0xFF00_0000;
                for x in [0.0, cell] {
                    p.props.push(Prop::Line { a: c.at(x - cell * 0.5, r * 0.3), b: c.at(x - cell * 0.5, r * 0.5 - len), color, front: true });
                }
            }
            for (at, size) in [(0.12, 0.4), (0.25, 0.3), (1.0, 0.45)] {
                let grow = smooth(seg(t, 0.2, 0.8)) * (1.0 - smooth(seg(t, 3.4, 3.6)));
                let eyes = (at == 1.0 && out > 0.6).then_some((0.0, -1.0));
                p.extra.push(Extra { dx: 0.0, up: r * 0.5 - len * at, r: size * grow, eyes });
            }
            p.squash = 0.15 * out + thud(t, 3.5, 0.6);
            p.gaze = Some((0.0, if t < 3.6 { 1.0 } else { 0.0 }));
            p.wide = t > 3.45 && t < 4.0;
        }
        Act::SwingSeat => {
            // A playground swing hung from the bar.
            let k = smooth(seg(t, 0.3, 1.0)) * (1.0 - smooth(seg(t, 6.6, 7.2)));
            let going = smooth(seg(t, 1.0, 3.0)) * (1.0 - smooth(seg(t, 5.4, 6.6)));
            let angle = 0.5 * going * ((t - 1.0) * 2.0 * PI / 1.5).sin();
            let len = r * 4.0;
            let seat = (c.home + angle.sin() * len, edge + angle.cos() * len);
            p.center = between((seat.0, seat.1 - r * 0.8), k);
            p.rot = Some(-angle * k);
            let rope = seg(t, 0.0, 0.5) * (1.0 - seg(t, 7.2, 7.6));
            if rope > 0.0 {
                for side in [-1.0, 1.0] {
                    let a = (c.home + side * r * 0.9, edge);
                    let b = (seat.0 + side * r * 0.9, seat.1);
                    p.props.push(c.line(a, (lerp(a.0, b.0, rope), lerp(a.1, b.1, rope)), TAN));
                }
                if rope >= 1.0 {
                    p.props.push(Prop::Line { a: (seat.0 - r * 0.9, seat.1), b: (seat.0 + r * 0.9, seat.1), color: BROWN, front: true });
                }
            }
            p.gaze = Some((angle.signum() * going.ceil(), -0.4));
            p.open = (going > 0.8).then_some(0.5);
        }
        Act::WindowWash => {
            // Down on a platform to clean the screen, and back up.
            let low = smooth(seg(t, 0.6, 2.2)) * (1.0 - smooth(seg(t, 6.8, 8.4)));
            let floor = lerp(c.ground, edge + r * 7.0, low);
            p.center = Some((c.home, floor - r * 0.86));
            let wiping = t > 2.3 && t < 6.4;
            let w = r * 1.7;
            if t > 0.3 && t < 8.7 {
                p.props.push(Prop::Line { a: (c.home - w, floor + cell), b: (c.home + w, floor + cell), color: BROWN, front: true });
                for side in [-1.0, 1.0] {
                    p.props.push(c.line((c.home + side * w, edge.min(floor)), (c.home + side * w, floor), GREY));
                }
            }
            if wiping {
                let s = (t * 5.0).sin();
                let (x, y) = (c.home + s * r * 1.4, floor - r * 2.4);
                p.props.push(Prop::Line { a: (c.home + s * r * 0.5, floor - r), b: (x, y), color: STEEL, front: true });
                p.props.push(Prop::Line { a: (x - cell * 2.0, y), b: (x + cell * 2.0, y), color: CYAN, front: true });
                p.gaze = Some((s * 1.2, -0.8));
            }
            for (k, at) in [3.4, 4.6, 5.8, 6.5].iter().enumerate() {
                if t > *at && t < at + 0.6 {
                    let side = if k % 2 == 0 { -1.0 } else { 1.0 };
                    p.props.push(Prop::Spr { s: SPARK, x: c.home + side * r * 1.2, y: floor - r * (2.4 + 0.5 * (k % 3) as f32), flip: false, tint: WHITE, front: true });
                }
            }
            p.open = (t > 6.5 && t < 7.4).then_some(0.5);
        }
        Act::Bucket => {
            // Lowers a bucket into the screen. Who knows what is down there.
            let low = smooth(seg(t, 0.6, 2.4)) * (1.0 - smooth(seg(t, 3.4, 5.4)));
            let x = f * r * 1.7;
            let top = c.ground - r * 1.2;
            let y = lerp(c.ground, edge + r * 8.0, low);
            let pull = if t > 3.4 && t < 5.4 { ((t - 3.4) * 10.0).sin() } else { 0.0 };
            p.dx = -f * cell * pull.max(0.0);
            p.squash = 0.12 * pull;
            let find: (Sprite, u32) = [(FISH, CYAN), (STAR, YELLOW), (BOOT, GREY), (GEM, PINK), (APPLE, RED)][(c.rnd(1.0) * 5.0) as usize % 5];
            if t > 0.3 && t < 6.0 {
                let hook = y - cell * 5.0;
                p.props.push(Prop::Line { a: c.at(f * r * 0.8, r * 1.2), b: (c.home + x, top), color: BROWN, front: true });
                p.props.push(c.line((c.home + x, top), (c.home + x, hook.max(top)), TAN));
                if t > 3.0 && t < 5.4 {
                    p.props.push(Prop::Spr { s: find.0, x: c.home + x, y: y - cell * 2.0, flip: false, tint: find.1, front: false });
                }
                p.props.push(Prop::Spr { s: BUCKET, x: c.home + x, y, flip: false, tint: GREY, front: true });
            }
            p.gaze = Some((f * 1.2, if t < 5.4 { 1.0 } else { -0.8 }));
            if t > 5.4 && t < 7.2 {
                let up = smooth(seg(t, 5.4, 5.8));
                p.props.push(c.spr(find.0, x * (1.0 - up), c.head() * up + cell * up).tint(find.1).front().noflip());
                p.lift = hop(t, 5.9, 6.4, r * 0.4);
                p.wide = t < 6.3;
            }
        }
        Act::Lean => {
            // Leans on it, ever so casual, and slides off.
            let on = smooth(seg(t, 0.2, 0.9)) * (1.0 - smooth(seg(t, 3.4, 3.7)));
            p.dx = f * r * 0.85 * on;
            p.rot = Some(f * 0.35 * on);
            p.p = Some(2.6);
            let oops = smooth(seg(t, 3.4, 3.7)) * (1.0 - smooth(seg(t, 4.6, 5.0)));
            p.squash = 0.7 * oops + thud(t, 3.7, 0.15);
            if t > 1.2 && t < 3.3 {
                let age = ((t - 1.2) / 0.7).fract();
                p.props.push(c.spr(NOTE, -f * r * 0.8, c.head() + age * r * 0.5).tint(WHITE).front().noflip());
            }
            p.open = if t < 3.3 { Some(0.5) } else if (3.4..4.2).contains(&t) { Some(0.0) } else { None };
            p.wide = (3.2..3.4).contains(&t);
            // Did anyone see?
            p.gaze = Some(if t > 4.8 { ((t * 5.0).sin().signum() * 1.3, 0.0) } else { (-f * 0.8, -0.4) });
        }
        Act::Shove => {
            // It does not move. It was never going to move.
            let push = smooth(seg(t, 0.3, 0.8)) * (1.0 - smooth(seg(t, 3.8, 4.1)));
            let strain = if push > 0.9 { (t * 28.0).sin() * cell * 0.25 } else { 0.0 };
            p.dx = f * (r * 0.8 * push + strain);
            p.squash = -0.15 * push;
            p.rot = Some(f * 0.2 * push);
            p.p = Some(2.0 + push);
            p.open = (push > 0.5).then_some(0.0);
            if push > 0.9 {
                let fly = (t * 1.7).fract();
                p.props.push(c.spr(SWEAT, -f * r * (0.6 + 0.8 * fly), c.head() - fly * r * 0.4).front().noflip());
                p.props.push(c.dot(-f * r * 1.2, cell * (t * 9.0).sin().abs() * 2.0, GREY));
            }
            // Puffed out.
            let tired = smooth(seg(t, 4.0, 4.4)) * (1.0 - smooth(seg(t, 5.8, 6.2)));
            p.squash += tired * (0.5 + 0.12 * (t * 7.0).sin());
            if tired > 0.5 {
                p.open = Some(0.5);
            }
            p.gaze = Some((f * 1.3, 0.0));
        }
        Act::Knock => {
            // Knocks, listens, and something knocks back.
            let near = smooth(seg(t, 0.2, 0.7)) * (1.0 - smooth(seg(t, 4.1, 4.4)));
            p.dx = f * r * 0.7 * near;
            let wall = f * (r * WALL - cell * 3.0);
            for at in [0.9, 1.2, 1.5] {
                p.dx += f * cell * hop(t, at - 0.1, at + 0.1, 0.6);
                if t > at && t < at + 0.15 {
                    p.props.push(c.spr(SPARK, wall, r * 0.8).front().noflip());
                }
            }
            if t > 1.9 && t < 3.4 {
                p.open = Some(0.0);
                p.props.push(c.spr(QMARK, -f * cell * 2.0, c.head() + cell).front().noflip());
            }
            // Knock, knock.
            for at in [3.5, 3.8] {
                if t > at && t < at + 0.2 {
                    p.props.push(c.spr(SPARK, wall, r * 1.2).front().noflip());
                }
            }
            p.lift = hop(t, 3.9, 4.5, r * 0.7);
            p.wide = t > 3.6 && t < 5.2;
            if t > 4.0 && t < 5.0 {
                p.props.push(c.spr(EXCL, -f * cell * 2.0, c.head() + r * 0.5).front().noflip());
            }
            p.gaze = Some((f * 1.4, 0.0));
        }
        Act::Polish => {
            let near = smooth(seg(t, 0.2, 0.7)) * (1.0 - smooth(seg(t, 5.2, 5.8)));
            p.dx = f * r * 0.6 * near;
            let wall = f * (r * WALL - cell * 2.5);
            if near > 0.8 && t < 4.4 {
                let up = r * 0.9 + (t * 8.0).sin() * r * 0.6;
                p.props.push(c.spr(BALL, wall, up).tint(WHITE).front().noflip());
                p.props.push(Prop::Line { a: c.at(p.dx + f * r * 0.7, r * 0.9), b: c.at(wall - f * cell, up + cell), color: c.body | 0xFF00_0000, front: true });
                p.squash = (t * 8.0).sin() * 0.08;
                p.gaze = Some((f * 1.4, -(t * 8.0).sin()));
            } else {
                // Admire it.
                p.gaze = Some((f * 1.4, -0.4));
                p.open = (t > 4.8 && t < 5.4).then_some(0.5);
            }
            for (k, at) in [3.8, 4.2, 4.6].iter().enumerate() {
                if t > *at && t < at + 0.5 {
                    p.props.push(c.spr(SPARK, f * (r * WALL - cell * 3.0), r * (0.3 + 0.7 * k as f32)).front().noflip());
                }
            }
        }
        Act::Tick => {
            // An ear to it, nodding along.
            let near = smooth(seg(t, 0.2, 0.8)) * (1.0 - smooth(seg(t, 5.6, 6.2)));
            let beat = (t / 0.5).floor() as i32;
            let nod = if beat % 2 == 0 { 1.0 } else { -1.0 } * smooth((t / 0.5).fract() * 3.0);
            p.dx = f * r * 0.75 * near;
            p.squash = 0.12 * nod * near;
            p.open = (near > 0.5).then_some(0.0);
            if near > 0.9 {
                let side = if beat % 2 == 0 { -1.0 } else { 1.0 };
                p.props.push(c.spr(NOTE, -f * r * 0.3 + side * cell * 1.5, c.head() + cell).tint(if side > 0.0 { YELLOW } else { WHITE }).front().noflip());
            }
            p.gaze = Some((f * 1.3, 0.0));
        }
        _ => return None,
    }
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::space::act_span;

    #[test]
    fn sprites_are_rectangular() {
        for s in SPRITES {
            assert!(s.iter().all(|row| row.len() == s[0].len()), "ragged sprite {s:?}");
        }
    }

    /// Close enough to touch what they are facing, and never drawn over it.
    #[test]
    fn item_acts_touch_the_wall_and_stop_there() {
        for &act in ALL.iter().filter(|a| a.at_item()) {
            for face in [-1.0, 1.0] {
                let c = Ctx { t: 0.0, dur: act.duration(), r: 9.0, cell: 2.0, home: 0.0, ground: 29.0, bar_h: 32.0, below: 900.0, face, seed: 0.4, body: 0 };
                let (a, b) = act_span(act, &c);
                let reach = if face > 0.0 { b } else { -a };
                let wall = WALL * 9.0;
                assert!(reach > wall - 3.0 && reach <= wall + 2.1, "{act:?} reaches {reach}, the wall is at {wall}");
            }
        }
    }
}
