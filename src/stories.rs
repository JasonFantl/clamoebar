//! The fourth batch of solo activities. Same rules as `activities`: pure
//! functions of time, starting and ending at home, at rest. ANIMATIONS.md
//! lists what each one does, so that no two are too much alike.

use crate::activities::*;
use crate::breach::WALL;
use std::f32::consts::PI;

const MAGNET: Sprite = &["s...s", "r...r", "r...r", ".rrr."];
const VASE: Sprite = &[".c.", "ccc", "cwc", "ccc", ".c."];
const REWIND: Sprite = &["..c...c", ".cc..cc", "ccc.ccc", ".cc..cc", "..c...c"];
const CANNON: Sprite = &["....sgg", "..ggggg", "ggggggg", "gggggg.", ".BB.BB."];
const JAR: Sprite = &["sssss", "g...g", "g...g", "g...g", "ggggg"];
const DUCK: Sprite = &["..yyo", "yyyy.", ".yy..", "..o.."];
const CAT_A: Sprite = &["o....o.o", "o....ooo", ".ooooowo", ".oooooo.", ".o.oo.o."];
const CAT_B: Sprite = &["o....o.o", "o....ooo", ".ooooowo", ".oooooo.", "..oo.oo."];
const CAT_CURL: Sprite = &["o.o.....", "ooooooo.", "owwooooo"];
const RABBIT: Sprite = &["k.k..", "k.k..", ".kkk.", "kkkk.", ".kkk."];
const SWAN: Sprite = &["..kk.", "...k.", "k..k.", "kkkk.", ".kk.."];
const MONSTER: Sprite = &["k...k", "kkkkk", "k.k.k", "kkkkk", "k.k.k"];
const TOY_BOX: Sprite = &["yyyyyy", "uuyyuu", "uyuuyu", "uuyyuu", "yyyyyy"];
const VENDING: Sprite = &[
    "rrrrrrrr", "rccccrrr", "rcyclrwr", "rccccrwr", "rcpocrrr", "rccccrgr", "rcucyrrr", "rrrrrrrr", "rkkkkrrr", "rkkkkrrr", "rrrrrrrr",
];
const CRATE: Sprite = &["BBBB", "BbbB", "BBBB"];
const BUG: Sprite = &["l..l", ".ll.", "llll"];
const MOLE: Sprite = &[".BBB.", "BkBkB", "BBpBB"];
const MOLE_LOW: Sprite = &[".BBB."];
const CAR: Sprite = &["..xxx..", ".xcxcx.", "xxxxxxx", ".g...g."];
const ENGINE: Sprite = &["r..d", "rrrr", "g.g."];
const WAGON: Sprite = &["xxx", "xxx", "g.g"];
const HOURGLASS: Sprite = &["BBBBB", "g...g", ".g.g.", "..g..", ".g.g.", "g...g", "BBBBB"];
const POSTER: Sprite = &["wwww", "wrrw", "wrrw", "wwww"];
const FLAG: Sprite = &["xxx", "xyy", "yyy"];
const BELL: Sprite = &["..s..", ".yyy.", "yyyyy", "ddddd"];
#[cfg(test)]
const SPRITES: &[Sprite] = &[
    MAGNET, VASE, REWIND, CANNON, JAR, DUCK, CAT_A, CAT_B, CAT_CURL, RABBIT, SWAN, MONSTER, TOY_BOX, VENDING, CRATE, BUG, MOLE, MOLE_LOW,
    CAR, ENGINE, WAGON, HOURGLASS, POSTER, FLAG, BELL,
];

const GLOW: u32 = 0xFFF5E6A8;

/// Up to 1 between `a` and `b`, there until `c`, and back to 0 by `d`.
pub fn held(t: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    smooth(seg(t, a, b)) * (1.0 - smooth(seg(t, c, d)))
}

/// Smoothly from one (time, value) to the next.
pub fn track(t: f32, keys: &[(f32, f32)]) -> f32 {
    for w in keys.windows(2) {
        if t < w[1].0 {
            return lerp(w[0].1, w[1].1, smooth(seg(t, w[0].0, w[1].0)));
        }
    }
    keys[keys.len() - 1].1
}

/// Little steps, for as long as `going`.
pub fn steps(t: f32, going: bool, h: f32) -> f32 {
    if going { (t * 10.0).sin().abs() * h } else { 0.0 }
}

/// A sprite at a place on the screen, rather than next to the blob.
pub fn put(s: Sprite, x: f32, y: f32, tint: u32) -> Prop {
    Prop::Spr { s, x, y, flip: false, tint, front: true }
}

/// A line in front of everything.
pub fn bar(a: (f32, f32), b: (f32, f32), color: u32) -> Prop {
    Prop::Line { a, b, color, front: true }
}

/// Dots around a circle (or an oval, if `flat` is not 1).
fn hoop(x: f32, y: f32, r: f32, flat: f32, n: usize, color: u32) -> Vec<Prop> {
    (0..n)
        .map(|k| {
            let a = k as f32 / n as f32 * 2.0 * PI;
            Prop::Dot { x: x + a.cos() * r, y: y + a.sin() * r * flat, color, front: true }
        })
        .collect()
}

pub fn solo(act: Act, c: &Ctx) -> Option<Pose> {
    let t = c.t;
    let (r, f, cell) = (c.r, c.face, c.cell);
    let home_up = r * 0.86;
    let rest = (c.home, c.ground - home_up);
    let edge = c.bar_h;
    let body = c.body | 0xFF00_0000;
    let mut p = Pose::default();
    match act {
        // ---- Its own body ----
        Act::Slinky => {
            // Pours itself over in an arch, one end after the other.
            let hops = [(0.4, 0.0, 2.4), (1.6, 2.4, 4.8), (3.0, 4.8, 2.4), (4.2, 2.4, 0.0)];
            let (at, from, to) = *hops.iter().rev().find(|h| t >= h.0).unwrap_or(&hops[0]);
            let lead = smooth(seg(t, at, at + 0.7));
            let tail = smooth(seg(t, at + 0.35, at + 1.05));
            let place = |u: f32| (f * r * (lerp(from, to, 0.5) - (to - from) * 0.5 * (PI * u).cos()), (PI * u).sin() * r * 1.3);
            let (x, up) = place(lead);
            p.dx = x;
            p.lift = up;
            p.scale = 1.0 - 0.25 * smooth((lead - tail) * 3.0);
            for k in 0..6 {
                let (x, up) = place(lerp(tail, lead, k as f32 / 6.0));
                let size = 0.52 * smooth((lead - tail) * 4.0);
                if size > 0.01 {
                    p.extra.push(Extra { dx: x, up: up + home_up * 0.7, r: size, eyes: None });
                }
            }
            p.squash = thud(t, at + 1.05, 0.3);
            p.gaze = Some((f * (to - from).signum() * 1.2, 0.3));
        }
        Act::LavaLamp => {
            p.squash = 0.2 * held(t, 0.0, 0.8, 5.6, 6.2);
            p.wob = Some(0.2);
            for k in 0..4 {
                let born = 0.3 + k as f32 * 0.95;
                let u = seg(t, born, born + 2.8);
                if u > 0.0 && u < 1.0 {
                    let side = [-0.5, 0.45, 0.05, -0.3][k];
                    let size = 0.4 * smooth(u * 4.0) * smooth((1.0 - u) * 4.0);
                    p.extra.push(Extra { dx: side * r + (t * 1.3 + k as f32).sin() * cell, up: home_up + (PI * u).sin() * r * 1.65, r: size, eyes: None });
                }
            }
            p.open = Some(0.5);
            p.gaze = Some(((t * 0.9).sin() * 0.8, -1.0));
        }
        Act::Periscope => {
            let up = held(t, 0.4, 1.3, 4.6, 5.4);
            let look = track(t, &[(1.3, 0.0), (1.8, -1.3), (2.6, -1.3), (3.2, 1.3), (4.4, 1.3), (4.6, 0.0)]);
            let top = r * (1.3 + 1.0 * up);
            if up > 0.02 {
                for k in 0..4 {
                    let u = k as f32 / 4.0;
                    p.extra.push(Extra { dx: look * cell * u, up: lerp(r * 1.2, top, u), r: 0.3 * up, eyes: None });
                }
                p.extra.push(Extra { dx: look * cell, up: top, r: 0.62 * up, eyes: (up > 0.7).then_some((look, 0.0)) });
            }
            p.open = (up > 0.3).then_some(0.0);
            p.squash = 0.2 * up + thud(t, 5.4, 0.3);
            if t > 3.6 && t < 4.5 {
                p.props.push(c.spr(EXCL, r * 1.5, r * 1.8).front().noflip());
            }
            p.wide = t > 5.4;
        }
        Act::Frozen => {
            let cold = t < 1.5;
            let solid = t > 1.5 && t < 4.4;
            if t < 1.8 {
                for k in 0..7 {
                    let s = (t * 1.3 + k as f32 * 0.15).fract();
                    p.props.push(c.dot(f * lerp(r * 3.0, -r * 3.0, s), r * (0.2 + 1.6 * c.rnd(k as f32)), WHITE));
                }
            }
            if cold {
                p.dx = (t * 45.0).sin() * cell * 0.4 * seg(t, 0.3, 0.8);
            }
            if solid {
                (p.p, p.wob, p.wide) = (Some(6.0), Some(0.0), true);
                p.gaze = Some((f * 1.0, 0.0));
                let (w, h) = (r * 1.35, r * 2.0);
                for (a, b) in [((-w, 0.0), (-w, h)), ((w, 0.0), (w, h)), ((-w, h), (w, h))] {
                    p.props.push(bar(c.at(a.0, a.1), c.at(b.0, b.1), CYAN));
                }
                p.props.push(bar(c.at(-w + cell * 1.5, h * 0.6), c.at(-w + cell * 1.5, h * 0.8), WHITE));
                let crack = seg(t, 3.2, 4.3);
                let zig = [(-0.2, 1.0), (0.1, 0.75), (-0.1, 0.5), (0.25, 0.25), (0.0, 0.0)];
                for w2 in zig.windows(2).take((crack * 4.0).ceil() as usize) {
                    p.props.push(bar(c.at(w2[0].0 * w * 2.0, w2[0].1 * h), c.at(w2[1].0 * w * 2.0, w2[1].1 * h), WHITE));
                }
                p.dx = if t > 3.8 { (t * 50.0).sin() * cell * 0.3 } else { 0.0 };
            }
            p.props.extend(debris(c, -r, r, t - 4.4, 5, CYAN, 3.0));
            p.props.extend(debris(c, r, r, t - 4.4, 5, WHITE, 11.0));
            if t > 4.4 {
                p.squash = thud(t, 4.4, 0.5);
                p.dx = (t * 45.0).sin() * cell * 0.5 * (1.0 - seg(t, 5.2, 6.0));
                p.open = (t < 5.8).then_some(0.5);
            }
        }
        Act::InvisibleBox => {
            // Pressed flat against nothing at all: one side, the other, the lid.
            let x = track(t, &[(0.3, 0.0), (0.9, 1.5), (1.7, 1.5), (2.4, -1.5), (3.1, -1.5), (3.6, 0.0), (4.8, 0.0), (5.2, 1.5), (5.7, 1.5), (6.1, 3.0), (6.6, 3.0), (7.6, 0.0)]);
            p.dx = f * r * x;
            let press = held(t, 0.8, 1.0, 1.6, 1.8).max(held(t, 2.3, 2.5, 3.0, 3.2)).max(held(t, 5.1, 5.3, 5.6, 5.8));
            p.squash = -0.3 * press + thud(t, 6.1, 0.4);
            p.p = Some(2.0 + 2.5 * press);
            for at in [3.7, 4.2] {
                // Bumps its head.
                p.lift += held(t, at, at + 0.15, at + 0.25, at + 0.4) * r * 0.6;
                p.squash += held(t, at + 0.1, at + 0.16, at + 0.25, at + 0.35) * 0.5;
            }
            p.lift += steps(t, t > 6.7 && t < 7.5, cell);
            p.gaze = Some(if t > 3.5 && t < 4.8 { (0.0, -1.0) } else if t > 6.2 && t < 6.8 { (-f * 1.4, 0.0) } else if t < 1.8 || (t > 4.8 && t < 6.2) { (f * 1.4, 0.0) } else { (-f * 1.4, 0.0) });
            p.wide = (3.2..4.8).contains(&t) || (6.1..6.8).contains(&t);
        }
        Act::Headwind => {
            let blow = held(t, 0.2, 0.8, 4.4, 5.0);
            p.dx = f * r * track(t, &[(0.4, 0.0), (2.8, 1.8), (3.0, 1.8), (3.9, -2.8), (4.8, -2.8), (6.6, 0.0)]) + (t * 23.0).sin() * cell * 0.3 * blow;
            let tumble = seg(t, 3.0, 3.9);
            p.rot = Some(if t < 3.0 { f * 0.5 * blow } else { -f * 2.0 * PI * tumble });
            p.p = Some(2.0 + 0.8 * blow);
            p.squash = if t < 3.0 { -0.2 * blow } else { thud(t, 3.9, 0.4) };
            p.lift = hop(t, 3.0, 3.9, r * 0.8) + steps(t, (5.0..6.4).contains(&t), cell);
            if blow > 0.1 {
                for k in 0..6 {
                    let s = (t * (1.1 + 0.2 * (k % 3) as f32) + k as f32 * 0.19).fract();
                    let x = f * lerp(r * 4.5, -r * 4.5, s);
                    let up = r * (0.3 + 0.35 * k as f32);
                    if k % 3 == 0 {
                        p.props.push(c.dot(x, up + (t * 9.0 + k as f32).sin() * cell * 2.0, if k == 0 { LEAF } else { ORANGE }));
                    } else {
                        p.props.push(c.line(c.at(x, up), c.at(x + f * cell * 4.0, up), GREY));
                    }
                }
            }
            p.open = (t < 3.0).then_some(0.5);
            p.wide = (3.0..4.2).contains(&t);
            p.gaze = Some((f * 1.4, 0.0));
        }
        // ---- Little stories ----
        Act::Boomerang => {
            // Out along the bar, down, and back from below. Twice.
            let hand = (f * r * 1.1, r * 1.2);
            for at in [0.8, 3.4] {
                let u = seg(t, at, at + 1.9);
                if t < at && t > at - 0.6 {
                    p.props.push(c.line(c.at(hand.0, hand.1), c.at(hand.0 + f * cell * 3.0, hand.1 + cell * 2.0), TAN).front());
                    p.squash = 0.25 * seg(t, at - 0.6, at);
                } else if u > 0.0 && u < 1.0 {
                    let (x0, y0) = c.at(hand.0 * (1.0 - u) + f * r * 6.0 * (PI * u).sin(), lerp(hand.1, c.head() * 0.9, u));
                    let y = y0 + 34.0 * r * u * u * (1.0 - u);
                    let a = t * 22.0;
                    for turn in [0.0, 1.9] {
                        let tip = (x0 + (a + turn).cos() * cell * 3.5, y + (a + turn).sin() * cell * 3.5);
                        p.props.push(bar((x0, y), tip, ORANGE));
                        p.props.push(bar((x0, y + cell), (tip.0, tip.1 + cell), TAN));
                    }
                    p.gaze = Some((((x0 - c.home) / (r * 2.0)).clamp(-1.4, 1.4), 0.6));
                }
                p.squash += thud(t, at, -0.25);
            }
            // It ducks the first. It has forgotten the second.
            p.squash += 0.6 * held(t, 2.4, 2.6, 2.8, 3.0);
            if t > 4.4 && t < 5.3 {
                p.gaze = Some((-f * 1.3, -0.4));
                p.open = Some(0.5);
            }
            p.squash += thud(t, 5.3, 0.7);
            if t > 5.3 && t < 6.4 {
                p.open = Some(0.0);
                for k in 0..3 {
                    let a = t * 7.0 + k as f32 * 2.1;
                    p.props.push(c.spr(STAR, a.cos() * r * 0.9, c.head() * 0.9 + a.sin() * cell).front().noflip());
                }
            }
        }
        Act::Magnet => {
            let on = t > 0.2 && t < 5.0;
            if on {
                p.props.push(c.spr(MAGNET, f * r * 1.1, r * 0.8).front().noflip());
            }
            for k in 0..7 {
                let at = 0.9 + k as f32 * 0.4;
                let fly = seg(t, at, at + 0.35);
                let off = seg(t, 5.1, 5.7);
                let a = 0.2 + k as f32 * 0.45;
                let stuck = (a.cos() * r * 1.05, home_up + a.sin() * r * 0.95);
                let from = (f * r * (3.4 + 0.5 * (k % 3) as f32), 0.0);
                if t > 0.4 && off < 1.0 {
                    let x = lerp(from.0, stuck.0, fly * fly) + a.cos() * r * 2.2 * off;
                    let up = (lerp(from.1, stuck.1, fly * fly) + (4.0 * off * (1.0 - off) - off) * r).max(0.0);
                    p.props.push(bar(c.at(x - cell, up), c.at(x, up), if k % 2 == 0 { STEEL } else { GREY }));
                }
                p.squash += thud(t, at + 0.35, 0.12);
            }
            if t > 4.5 && t < 5.4 {
                p.dx = (t * 40.0).sin() * cell * 1.2 * held(t, 4.5, 4.7, 5.2, 5.4);
                p.open = Some(0.0);
            }
            p.wide = t > 2.2 && t < 4.4;
            p.gaze = Some(if t < 4.4 { (f * 1.3, 0.2) } else { (0.0, 0.0) });
        }
        Act::Rewind => {
            // Knocks over a vase, runs time backwards, and is careful this time.
            let back = t > 3.2 && t < 5.0;
            let s = if t < 3.2 { t } else { lerp(3.2, 0.4, seg(t, 3.2, 5.0)) };
            let stand = f * r * 3.2;
            p.dx = f * r * 1.6 * held(s, 0.5, 1.1, 1.5, 2.1);
            if t > 5.0 {
                p.dx = f * r * 0.8 * held(t, 5.1, 5.9, 6.8, 7.5);
            }
            p.lift = steps(s, p.dx.abs() > cell && p.dx.abs() < r * 1.4, cell);
            p.props.push(c.line(c.at(stand, 0.0), c.at(stand, cell * 3.0), BROWN));
            p.props.push(c.line(c.at(stand - cell * 2.0, cell * 3.0), c.at(stand + cell * 2.0, cell * 3.0), TAN));
            let fall = seg(s, 1.1, 1.7);
            if fall < 1.0 {
                let slide = f * r * 1.5 * fall;
                p.props.push(c.spr(VASE, stand + slide, cell * 4.0 * (1.0 - fall * fall)).noflip());
                if t > 6.0 {
                    p.props.push(c.spr(SPARK, stand, cell * 9.0).noflip());
                }
            } else {
                // The pieces land a little apart.
                let out = seg(s, 1.7, 2.1);
                for k in 0..6 {
                    let x = stand + f * r * 1.5 + (k as f32 - 2.5) * cell * 2.0 * out;
                    p.props.push(c.dot(x, hop(s, 1.7, 2.1, cell * (2 + k % 3) as f32) + cell * 0.5, if k % 2 == 0 { CYAN } else { WHITE }));
                }
            }
            if back && (t * 5.0).fract() < 0.7 {
                p.props.push(c.spr(REWIND, -f * r * 1.9, r * 0.8).noflip());
            }
            p.squash = if back { 0.0 } else { thud(t, 1.1, 0.2) };
            p.wide = (1.1..3.2).contains(&s) && t < 5.0;
            p.open = (t > 5.9 && t < 7.2).then_some(0.5);
            p.gaze = Some((f * 1.3, if s > 1.6 { 0.7 } else { 0.0 }));
        }
        Act::Plates => {
            // Each plate wobbles more and more until it is spun again.
            let at = [2.0, 3.9, 5.8];
            let visits = [(0.9, 0), (1.8, 1), (2.7, 2), (3.8, 0), (4.8, 1)];
            let keys: Vec<(f32, f32)> = [(0.2, 0.0)]
                .into_iter()
                .chain(visits.iter().flat_map(|&(when, k)| [(when, at[k] - 1.2), (when + 0.2, at[k] - 1.2)]))
                .chain([(5.6, 4.6), (6.6, 4.6), (7.8, 0.0)])
                .collect();
            let x = track(t, &keys);
            p.dx = f * r * x;
            p.lift = steps(t, t < 5.6 || (6.7..7.7).contains(&t), cell);
            for k in 0..3 {
                let Some(&(since, _)) = visits.iter().rev().find(|v| v.1 == k && v.0 <= t) else { continue };
                let (px, top) = (f * r * at[k], cell * 11.0);
                let drop = if k == 2 { seg(t, 5.2, 5.6) } else { 0.0 };
                if t < 7.6 {
                    p.props.push(c.line(c.at(px, 0.0), c.at(px, top), BROWN));
                }
                if drop < 1.0 && t < 7.4 {
                    let tilt = (t * 11.0 + k as f32).sin() * ((t - since) * 1.1).min(3.0) * cell * 0.6;
                    let up = top * (1.0 - drop * drop);
                    p.props.push(bar(c.at(px - cell * 3.0, up - tilt), c.at(px + cell * 3.0, up + tilt), [WHITE, CYAN, PINK][k]));
                }
            }
            p.props.extend(debris(c, f * r * at[2], cell, t - 5.6, 7, PINK, 5.0));
            p.squash = thud(t, 5.6, 0.3);
            p.open = (t > 5.6 && t < 6.2).then_some(0.0);
            p.wide = t > 4.6 && t < 5.6;
            p.gaze = Some((if t < 6.6 { f * 1.3 } else { -f * 1.3 }, -0.8));
        }
        Act::Cannonball => {
            let muzzle = r * 3.1;
            let boom = 2.7;
            if t < 6.8 {
                let kick = -f * cell * 2.0 * held(t, boom, boom + 0.08, boom + 0.1, boom + 0.8);
                p.props.push(c.spr(CANNON, f * r * 2.4 + kick, 0.0).front());
            }
            if t < 1.7 {
                let u = smooth(seg(t, 0.8, 1.6));
                p.dx = f * r * 2.4 * u;
                p.lift = hop(t, 0.8, 1.6, r * 0.9);
                p.scale = 1.0 - smooth(seg(t, 1.2, 1.6));
            } else if t < boom {
                p.scale = 0.0;
                p.dx = f * muzzle;
                let burn = seg(t, 1.7, boom);
                p.props.push(c.spr(SPARK, f * lerp(r * 0.9, r * 1.7, burn), cell * 3.0).front().noflip());
            } else {
                let u = seg(t, boom, 3.9);
                let walk = smooth(seg(t, 5.0, 7.3));
                p.scale = seg(t, boom, boom + 0.1);
                p.dx = f * lerp(muzzle, r * 9.0, u) * (1.0 - walk);
                p.lift = cell * 4.0 * (1.0 - u) + 4.0 * r * 1.9 * u * (1.0 - u) + steps(t, (5.1..7.2).contains(&t), cell);
                p.squash = if u < 1.0 { -0.3 } else { 1.0 * held(t, 3.9, 3.95, 4.5, 4.9) };
                p.wide = u < 1.0;
                p.open = (3.9..4.6).contains(&t).then_some(0.0);
                if t < boom + 0.5 {
                    let k = seg(t, boom, boom + 0.5);
                    for j in 0..3 {
                        p.props.push(c.spr(PUFF, f * (muzzle + k * r * (1.0 + j as f32 * 0.6)), cell * (3.0 + j as f32)).noflip());
                    }
                }
                p.gaze = Some((if t < 4.9 { f * 1.3 } else { -f * 1.3 }, 0.0));
            }
        }
        Act::Unicycle => {
            let on = held(t, 0.1, 0.5, 5.9, 6.4);
            let x = (t * 2.0 * PI / 3.2).sin();
            p.dx = f * x * r * 2.4 * on;
            let wheel = cell * 2.5;
            p.lift = wheel * 2.0 * on;
            // About to tip over, every time it turns round.
            let tip = (t * 2.0 * PI / 1.6).sin() * 0.3 * on + (t * 17.0).sin() * 0.25 * held(t, 3.6, 3.9, 4.6, 4.9);
            p.rot = Some(tip);
            p.p = Some(2.5);
            if on > 0.6 {
                let (wx, wy) = c.at(p.dx, wheel);
                p.props.extend(hoop(wx, wy, wheel, 1.0, 24, STEEL));
                let a = p.dx / wheel;
                p.props.push(bar((wx - a.cos() * wheel, wy - a.sin() * wheel), (wx + a.cos() * wheel, wy + a.sin() * wheel), RED));
            }
            // Arms out.
            for side in [-1.0, 1.0] {
                p.extra.push(Extra { dx: p.dx + side * r * 1.15, up: p.lift + r * (0.95 + side * tip * 1.5), r: 0.26 * on, eyes: None });
            }
            p.wide = (3.6..4.8).contains(&t);
            p.gaze = Some((f * (t * 2.0 * PI / 3.2).cos().signum() * 1.2, 0.4));
        }
        Act::Fireflies => {
            let caught = [1.6, 2.8, 4.0];
            let jar = (f * r * 1.7, 0.0);
            let free = 5.4;
            let mut inside = 0;
            for k in 0..4 {
                let kf = k as f32;
                let wander = (f * r * (2.6 + 1.2 * kf / 3.0 + (t * 1.1 + kf * 1.7).sin() * 1.1), r * (1.1 + 0.5 * (t * 1.7 + kf * 2.3).sin()));
                let mut at = wander;
                if let Some(&when) = caught.get(k) {
                    let u = held(t, when, when + 0.4, free, free + 0.9);
                    let home = (jar.0 + (t * 3.0 + kf).sin() * cell, jar.1 + cell * (2.0 + kf * 0.6));
                    at = (lerp(wander.0, home.0, u), lerp(wander.1, home.1, u));
                    inside += (u > 0.9) as usize;
                }
                if (t * 1.4 + kf * 0.31).fract() < 0.65 && t > 0.2 && t < 7.4 {
                    p.props.push(c.dot(at.0, at.1, YELLOW));
                    p.props.push(c.dot(at.0 + cell, at.1, GLOW));
                }
            }
            if inside > 0 {
                let (x, y) = c.at(jar.0, cell * 2.0);
                p.props.push(Prop::Disk { x, y, r: cell * (0.6 + 0.5 * inside as f32), flat: 1.0, color: 0xFF6B6330, front: false });
            }
            p.props.push(c.spr(JAR, jar.0, jar.1).front().noflip());
            for when in caught {
                p.lift += hop(t, when - 0.1, when + 0.4, r * 0.5);
                p.squash += thud(t, when + 0.4, 0.2);
            }
            p.open = (t > free + 0.2).then_some(0.5);
            p.wide = inside > 2;
            p.gaze = Some((f * 1.2, if t > 4.4 && t < free { 0.7 } else { -0.6 }));
        }
        Act::Ducklings => {
            let walk = |t: f32| r * track(t, &[(0.4, 0.0), (3.2, 4.4), (5.6, 4.4), (7.8, 0.0)]);
            p.dx = f * walk(t);
            p.lift = steps(t, (0.5..3.1).contains(&t) || (5.7..7.7).contains(&t), cell * 1.2);
            for k in 0..4 {
                let kf = k as f32;
                // The last one stops to look at something, then runs to catch up.
                let late = if k == 3 { held(t, 1.6, 2.6, 3.4, 4.3) * r * 1.6 } else { 0.0 };
                let enter = (1.0 - smooth(seg(t, 0.0, 1.0))) * r * 2.0;
                let leave = smooth(seg(t, 5.0, 6.6)) * r * 4.5;
                let x = walk((t - 0.2 * (kf + 1.0)).min(5.0)) - r * 1.7 - kf * cell * 5.5 - late - enter - leave;
                let going = t < 3.6 || t > 5.0 || (k == 3 && t < 4.3);
                let up = steps(t + kf * 0.4, going, cell);
                if t < 6.6 {
                    let (px, py) = c.at(f * x, up);
                    p.props.push(Prop::Spr { s: DUCK, x: px, y: py, flip: (f < 0.0) != (t > 5.0), tint: GREY, front: true });
                }
            }
            if (4.4..5.0).contains(&t) {
                p.lift += hop(t, 4.4, 4.9, r * 0.4);
                p.props.push(c.spr(HEART, p.dx, c.head() + cell).front().noflip());
            }
            p.gaze = Some((if (3.2..6.6).contains(&t) { -f * 1.4 } else if t < 3.2 { f * 1.2 } else { -f }, 0.4));
            p.open = (4.3..5.2).contains(&t).then_some(0.5);
        }
        Act::CatNap => {
            let head = c.head() * 0.93;
            let away = f * r * 6.0;
            let on = t > 2.7 && t < 7.2;
            let x = if t < 2.1 { lerp(away, f * r * 2.2, seg(t, 0.2, 1.9)) } else if t < 7.2 { f * r * 2.2 * (1.0 - smooth(seg(t, 2.1, 2.7))) } else { lerp(0.0, -away, seg(t, 7.2, 8.8)) };
            let up = head * smooth(seg(t, 2.1, 2.5)) * (1.0 - smooth(seg(t, 7.3, 7.8))) + hop(t, 2.1, 2.7, r * 0.3);
            let asleep = t > 3.2 && t < 6.6;
            let cat = if asleep { CAT_CURL } else if !on && (t * 7.0).fract() < 0.5 { CAT_B } else { CAT_A };
            if t < 8.8 {
                let (px, py) = c.at(x, up);
                p.props.push(Prop::Spr { s: cat, x: px, y: py, flip: f > 0.0, tint: GREY, front: true });
            }
            if asleep {
                let age = ((t - 3.2) / 1.1).fract();
                p.props.push(c.spr(ZED, f * r * (1.0 + 0.5 * age), c.head() + age * r * 0.4).front().noflip());
            }
            // It wants to move. It must not move.
            p.squash = 0.2 * held(t, 2.6, 2.8, 7.2, 7.4) + thud(t, 2.7, 0.2);
            p.dx = (t * 36.0).sin() * cell * 0.25 * held(t, 5.2, 5.5, 6.2, 6.5);
            p.wide = (2.6..3.4).contains(&t) || (5.2..6.4).contains(&t);
            p.gaze = Some(if on { (0.0, -1.0) } else { ((x / r).clamp(-1.4, 1.4), 0.3) });
        }
        Act::FlySnack => {
            let fly = |t: f32| (f * r * (3.4 + (t * 2.3).sin() * 1.1 + (t * 7.1).sin() * 0.3), r * (1.1 + (t * 3.7).sin() * 0.45));
            let mouth = (f * r * 0.8, r * 0.7);
            let caught = 4.1;
            for at in [1.3, 2.7, 4.0] {
                let out = seg(t, at, at + 0.1) * (1.0 - seg(t, at + 0.25, at + 0.55));
                if out > 0.0 {
                    // Too late the first two times: it goes where the fly was.
                    let aim = if at > 3.0 { fly(caught) } else { fly(at - 0.45) };
                    let tip = (lerp(mouth.0, aim.0, out), lerp(mouth.1, aim.1, out));
                    p.props.push(bar(c.at(mouth.0, mouth.1), c.at(tip.0, tip.1), PINK));
                    p.props.push(c.spr(BALL, tip.0, tip.1 - cell).tint(PINK).front().noflip());
                    if at > 3.0 && t > caught {
                        p.props.push(c.dot(tip.0, tip.1 + cell, WHITE));
                    }
                }
                p.squash += thud(t, at, -0.2);
            }
            if t < caught {
                let (x, up) = fly(t);
                p.props.push(c.dot(x, up, WHITE));
                let wing = if (t * 14.0).fract() < 0.5 { cell } else { 0.0 };
                p.props.push(c.dot(x - cell, up + wing, GREY));
                p.props.push(c.dot(x + cell, up + wing, GREY));
                p.gaze = Some((f * 1.4, ((r * 0.9 - up) / r * 2.0).clamp(-1.0, 1.0)));
                p.wide = [1.3, 2.7, 4.0].iter().any(|a| t > a - 0.4 && t < *a);
            } else {
                p.open = (t > 4.4).then_some(0.5);
                p.squash += thud(t, 4.4, 0.3);
            }
        }
        Act::ShadowPuppets => {
            let on = t > 0.5 && t < 7.2;
            let screen = c.at(f * r * 5.2, cell * 6.5);
            let lamp = c.at(f * r * 1.6, cell * 2.0);
            if on {
                p.props.push(Prop::Disk { x: screen.0, y: screen.1, r: cell * 6.0, flat: 1.0, color: GLOW, front: false });
                for up in [-5.0, 5.0] {
                    p.props.push(c.line(lamp, (screen.0 - f * cell * 5.0, screen.1 + up * cell), 0xFF6B6330));
                }
                let (s, at) = if t < 2.6 { (RABBIT, 0.9) } else if t < 4.4 { (SWAN, 2.8) } else { (MONSTER, 4.6) };
                if t > at && t < 6.2 {
                    let sway = (t * 5.0).sin() * cell;
                    p.props.push(Prop::Spr { s, x: screen.0 + sway, y: screen.1 + cell * 2.5, flip: f < 0.0, tint: GREY, front: true });
                }
            }
            p.props.push(c.spr(BALL, f * r * 1.6, cell).tint(if on { YELLOW } else { GREY }).front().noflip());
            let hand = held(t, 0.6, 1.0, 5.2, 5.5);
            p.extra.push(Extra { dx: f * r * 1.15, up: r * (1.1 + 0.15 * (t * 8.0).sin()), r: 0.3 * hand, eyes: None });
            p.dx = -f * r * 1.4 * held(t, 5.2, 5.5, 6.6, 7.3);
            p.lift = hop(t, 5.2, 5.6, r * 0.9);
            p.squash = thud(t, 5.6, 0.3);
            p.wide = t > 5.0 && t < 6.6;
            p.open = (t < 4.4 && t > 1.2).then_some(0.5);
            p.gaze = Some((f * 1.4, -0.1));
        }
        Act::Mirror => {
            let mx = f * r * 3.0;
            let (w, h) = (r * 1.05, cell * 11.0);
            let hops = hop(t, 0.8, 1.3, r * 0.5) + hop(t, 3.0, 3.5, r * 0.5);
            let duck = 0.5 * held(t, 1.7, 1.9, 2.3, 2.5);
            p.lift = hops + hop(t, 5.0, 5.5, r * 0.9);
            p.dx = f * r * 0.6 * held(t, 3.8, 4.3, 4.8, 5.0) - f * r * 1.5 * held(t, 5.0, 5.4, 6.2, 6.8);
            p.squash = duck + thud(t, 1.3, 0.2) + thud(t, 3.5, 0.2) + thud(t, 5.5, 0.3);
            for side in [-1.0, 1.0] {
                p.props.push(bar(c.at(mx + side * w, 0.0), c.at(mx + side * w, h), TAN));
            }
            p.props.push(bar(c.at(mx - w, h), c.at(mx + w, h), TAN));
            // It copies, until it does not.
            let own = hop(t, 0.8, 1.3, r * 0.4) + hop(t, 4.4, 4.9, r * 0.5);
            let flat = 1.0 - duck * 0.8;
            let size = r * 0.68;
            let (x, y) = c.at(mx, size * flat + cell + own);
            p.props.push(Prop::Disk { x, y, r: size, flat, color: body, front: false });
            let blink = (5.2..5.4).contains(&t);
            for side in [-1.0, 1.0] {
                if !blink {
                    p.props.push(Prop::Dot { x: x - f * cell * 0.5 + side * cell * 1.2, y: y - cell * 0.5, color: WHITE, front: true });
                }
            }
            if (3.4..4.2).contains(&t) {
                p.props.push(c.spr(QMARK, 0.0, c.head() + cell).front().noflip());
            }
            p.wide = t > 4.5 && t < 6.4;
            p.gaze = Some((f * 1.4, 0.0));
        }
        Act::ChainReaction => {
            let top = (f * r * 2.0, cell * 9.0);
            let foot = (f * r * 4.2, cell);
            let lever = f * r * 8.4;
            p.props.push(c.line(c.at(top.0, top.1 - cell), c.at(foot.0, 0.0), TAN));
            p.props.push(c.line(c.at(top.0, 0.0), c.at(top.0, top.1 - cell), BROWN));
            let roll = seg(t, 1.0, 1.9);
            let on = seg(t, 1.9, 2.2);
            let ball = (lerp(top.0, foot.0, roll * roll) + f * cell * 2.0 * on, lerp(top.1, foot.1, roll * roll) - cell * 0.5 * on);
            p.props.push(c.spr(BALL, ball.0, ball.1).tint(RED).front().noflip());
            for k in 0..5 {
                let x = foot.0 + f * cell * (4.0 + k as f32 * 3.0);
                let down = seg(t, 2.2 + k as f32 * 0.22, 2.42 + k as f32 * 0.22);
                let a = down * down * 1.25;
                p.props.push(bar(c.at(x, 0.0), c.at(x + f * a.sin() * cell * 4.0, a.cos() * cell * 4.0), [YELLOW, CYAN, PINK, ORANGE, VIOLET][k]));
            }
            let tip = smooth(seg(t, 3.4, 3.6));
            let tilt = lerp(-1.0, 1.0, tip) * cell * 1.5;
            p.props.push(bar(c.at(lever - f * cell * 4.0, cell * 2.0 - tilt), c.at(lever + f * cell * 4.0, cell * 2.0 + tilt), STEEL));
            p.props.push(c.dot(lever, cell * 0.5, GREY));
            let fly = seg(t, 3.5, 5.0);
            let from = (lever + f * cell * 4.0, cell * 2.0);
            if fly < 1.0 {
                let x = lerp(from.0, f * r * 0.5, fly);
                let up = lerp(from.1, r * 0.7, fly) + 4.0 * r * 1.6 * fly * (1.0 - fly);
                p.props.push(c.spr(crate::more::DONUT, x, up).front().noflip());
            }
            p.dx = f * cell * 2.0 * held(t, 0.6, 0.9, 1.0, 1.4);
            p.scale = 1.0 + 0.12 * held(t, 5.0, 5.2, 5.8, 6.6);
            p.squash = thud(t, 5.0, 0.4);
            p.wide = fly > 0.5 && fly < 1.0;
            p.open = (t > 5.2).then_some(0.5);
            p.gaze = Some((f * 1.4, if fly > 0.0 && fly < 1.0 { -0.8 } else { 0.4 }));
        }
        Act::Spotlight => {
            let x = track(t, &[(0.3, 5.5), (1.4, -2.5), (2.6, 3.8), (3.6, 1.6), (4.0, 1.6), (6.2, 0.0)]);
            let on = t > 0.3 && t < 6.5;
            p.dx = f * r * track(t, &[(0.6, 0.0), (1.4, 2.2), (1.8, 2.2), (2.6, -0.8), (3.0, -0.8), (3.6, 1.6), (4.0, 1.6), (6.2, 0.0)]);
            if on {
                let lx = f * r * x;
                let (gx, gy) = c.at(lx, cell * 0.5);
                p.props.push(Prop::Disk { x: gx, y: gy, r: r * 1.7, flat: 0.25, color: 0xFF6B6330, front: false });
                for side in [-1.0, 1.0] {
                    p.props.push(c.line((gx + side * cell, 0.0), (gx + side * r * 1.6, gy), GLOW));
                }
            }
            let found = t > 3.6 && t < 6.4;
            p.squash = 0.3 * held(t, 0.6, 0.8, 3.2, 3.5) + 0.5 * held(t, 5.5, 5.8, 6.1, 6.4);
            if (4.1..5.4).contains(&t) {
                // The show must go on.
                let beat = ((t - 4.1) / 0.32).fract();
                p.squash += 0.2 * (1.0 - beat);
                p.lift = hop(beat, 0.0, 0.8, r * 0.45);
                p.rot = Some(seg(t, 4.7, 5.3) * 2.0 * PI);
                p.tri = Some(0.2);
            }
            if (5.5..6.4).contains(&t) {
                p.props.push(c.spr(BIG_STAR, p.dx - f * r * 1.5, r * 1.2).front().noflip());
            }
            p.wide = t > 3.5 && t < 4.1;
            p.open = (found && t > 4.1).then_some(0.5);
            p.gaze = Some((if found { 0.0 } else { (f * x - p.dx / r).clamp(-1.4, 1.4) }, if found { 0.3 } else { -0.4 }));
        }
        Act::JackBox => {
            let bx = f * r * 2.5;
            let pop = 3.1;
            let out = seg(t, pop, pop + 0.12) * (1.0 - smooth(seg(t, 5.4, 5.9)));
            let h = r * 1.1 * out * (1.0 + 0.2 * ((t - pop) * 14.0).sin() * (-(t - pop).max(0.0) * 2.0).exp());
            p.props.push(c.spr(TOY_BOX, bx, 0.0).noflip());
            if t < pop {
                let a = t * 6.0;
                let hand = c.at(bx - f * cell * 4.0 + a.cos() * cell, cell * 3.0 + a.sin() * cell);
                p.props.push(bar(c.at(f * r * 0.8, r * 0.6), hand, body));
                if (t / 0.7).fract() < 0.6 {
                    p.props.push(c.spr(NOTE, bx, cell * 6.0 + (t / 0.7).fract() * r * 0.4).tint([WHITE, YELLOW, PINK, CYAN][(t / 0.7) as usize % 4]).front().noflip());
                }
                p.squash = 0.06 * (t * 6.0).sin();
            }
            if out > 0.02 {
                let sway = (t * 6.0).sin() * cell;
                for k in 0..4 {
                    let (a, b) = (k as f32 / 4.0, (k as f32 + 1.0) / 4.0);
                    let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                    p.props.push(bar(c.at(bx - side * cell * 1.5, cell * 5.0 + h * a), c.at(bx + side * cell * 1.5 + sway * b, cell * 5.0 + h * b), STEEL));
                }
                let (hx, hy) = c.at(bx + sway, cell * 6.0 + h);
                p.props.push(Prop::Disk { x: hx, y: hy, r: cell * 2.2, flat: 1.0, color: YELLOW, front: true });
                p.props.push(Prop::Dot { x: hx - cell, y: hy, color: INK, front: true });
                p.props.push(Prop::Dot { x: hx + cell, y: hy, color: INK, front: true });
            }
            p.dx = -f * r * 1.8 * held(t, pop, pop + 0.4, 4.0, 4.9) + f * r * 1.5 * held(t, 5.0, 5.4, 5.8, 6.4);
            p.lift = hop(t, pop, pop + 0.5, r) + hop(t, 5.0, 5.5, r * 0.8);
            p.squash += thud(t, pop + 0.5, 0.4) + thud(t, 5.5, 0.4);
            p.wide = t > pop && t < 4.6;
            p.open = (t > 4.7).then_some(0.5);
            p.gaze = Some((f * 1.4, 0.0));
        }
        Act::Vending => {
            let mx = f * r * 3.4;
            let hits = [3.6, 4.5, 5.4];
            let shake = hits.iter().map(|h| thud(t, *h, 1.0)).sum::<f32>();
            p.props.push(c.spr(VENDING, mx + shake * cell, 0.0).noflip());
            let coin = seg(t, 0.8, 1.5);
            if t > 0.4 && coin < 1.0 {
                p.props.push(c.spr(COIN, lerp(f * r, mx + cell * 2.0, coin), lerp(r, cell * 7.0, coin) + 4.0 * r * 0.5 * coin * (1.0 - coin)).front().noflip());
            }
            // Half way down, and stuck.
            let drop = seg(t, 1.8, 2.2) * cell * 3.0;
            if t > 1.6 && t < hits[2] {
                p.props.push(c.spr(BALL, mx - cell * 2.0 + shake * cell, cell * 7.0 - drop).tint(ORANGE).front().noflip());
            }
            p.dx = f * r * 1.0 * hits.iter().map(|h| held(t, h - 0.3, *h, *h, h + 0.4)).sum::<f32>();
            p.squash = hits.iter().map(|h| thud(t, *h, -0.4)).sum::<f32>();
            if t > hits[2] {
                for k in 0..5 {
                    let at = hits[2] + k as f32 * 0.13;
                    let u = seg(t, at, at + 0.7);
                    let eaten = t > 6.6 + k as f32 * 0.25;
                    if u > 0.0 && !eaten {
                        let x = lerp(mx - f * cell * 2.0, f * r * (1.2 + 0.18 * k as f32), u);
                        p.props.push(c.spr(BALL, x, cell * 2.0 * (1.0 - u) + hop(t, at, at + 0.7, r * 0.7)).tint([ORANGE, PINK, CYAN, YELLOW, VIOLET][k]).front().noflip());
                    }
                }
            }
            if (2.4..3.2).contains(&t) {
                p.props.push(c.spr(DOTS, 0.0, c.head() + cell * 2.0).tint(WHITE).front().noflip());
            }
            p.scale = 1.0 + 0.15 * held(t, 6.6, 7.8, 8.0, 8.5);
            p.wide = t > hits[2] && t < 6.4;
            p.open = if (2.4..3.4).contains(&t) || t > 6.5 { Some(0.5) } else { None };
            p.gaze = Some((f * 1.4, if t > 5.6 { 0.6 } else { -0.2 }));
        }
        Act::ClawMachine => {
            let carry = f * r * 4.0;
            let x = track(t, &[(0.2, -carry), (1.0, 0.0), (3.0, 0.0), (4.4, carry), (5.0, carry), (6.0, carry * 1.6)]);
            let grabbed = held(t, 2.2, 3.0, 4.8, 4.8001);
            let lift = r * 0.75 * grabbed;
            let reach = c.ground - c.head() - cell;
            let y = reach * held(t, 1.0, 1.7, 5.0, 5.8) - r * 0.75 * held(t, 2.2, 3.0, 4.8, 5.4);
            let shut = held(t, 1.8, 2.1, 4.6, 4.8);
            if t < 6.0 {
                let cx = c.home + x;
                p.props.push(c.line((cx, 0.0), (cx, y.max(cell)), GREY));
                for side in [-1.0, 1.0] {
                    let elbow = (cx + side * r * lerp(1.1, 0.95, shut), y + cell * 1.5);
                    p.props.push(bar((cx, y), elbow, STEEL));
                    p.props.push(bar(elbow, (cx + side * r * lerp(1.2, 0.75, shut), y + cell * 5.0), STEEL));
                }
            }
            // Let go of, it falls the rest of the way.
            let fall = seg(t, 4.8, 5.0);
            p.lift = if t < 4.8 { lift } else { r * 0.75 * (1.0 - fall * fall) } + steps(t, (6.0..7.3).contains(&t), cell);
            p.dx = if t < 5.0 { x * (t > 3.0) as u8 as f32 } else { carry * (1.0 - smooth(seg(t, 5.9, 7.4))) };
            p.rot = Some((t * 5.0).sin() * 0.25 * grabbed);
            p.p = Some(2.4);
            p.squash = -0.25 * grabbed + thud(t, 5.0, 0.6);
            p.wide = t > 1.5 && t < 5.2;
            p.open = (5.2..5.9).contains(&t).then_some(0.5);
            p.gaze = Some(if t < 2.0 { ((x / r).clamp(-1.2, 1.2), -1.0) } else if t < 5.0 { (f * 0.6, 0.8) } else { (-f * 1.2, -0.3) });
        }
        // ---- Work ----
        Act::Conveyor => {
            // A box to stamp, then another, quicker and quicker.
            let start = f * r * 1.7;
            let end = f * r * 8.0;
            let on = t < 6.6;
            let run = t.min(6.6);
            let moved = r * (1.0 * run + 0.22 * run * run);
            p.props.push(bar(c.at(start, cell), c.at(end, cell), DARK));
            for k in 0..8 {
                let x = start + f * ((k as f32 * r - moved).rem_euclid(r * 6.2));
                p.props.push(c.dot(x, 0.0, GREY));
            }
            let gap = r * 2.1;
            let press = r * 2.6;
            let mut strike: f32 = 0.0;
            for k in 0..9 {
                let x = r * 8.0 + k as f32 * gap - moved;
                if x < r * 7.6 && x > r * 2.0 {
                    p.props.push(c.spr(CRATE, f * x, cell * 2.0).noflip());
                    if x < press {
                        p.props.push(c.dot(f * x, cell * 3.5, RED));
                    }
                }
                strike = strike.max(1.0 - ((x - press).abs() / (r * 0.5)).min(1.0));
            }
            if on {
                let up = lerp(cell * 9.0, cell * 5.0, strike);
                p.props.push(bar(c.at(f * r * 0.8, r), c.at(f * press, up + cell), BROWN));
                p.props.push(c.spr(BALL, f * press, up).tint(RED).front().noflip());
                p.squash = 0.2 * strike;
                p.wide = t > 4.4;
                if t > 3.6 {
                    p.props.push(c.spr(SWEAT, -f * r, c.head() * 0.9 - (t * 2.0).fract() * r * 0.5).front().noflip());
                }
            } else {
                for k in 0..3 {
                    let s = ((t - 6.6) * 0.9 + k as f32 / 3.0).fract();
                    p.props.push(c.spr(PUFF, f * r * (4.0 + k as f32), cell * 4.0 + s * r).noflip());
                }
                p.squash = 0.5 * held(t, 7.0, 7.5, 8.2, 8.7);
                p.open = Some(0.5);
            }
            p.gaze = Some((f * 1.4, 0.5));
        }
        Act::Pottery => {
            let x = f * r * 2.4;
            p.props.push(c.line(c.at(x, 0.0), c.at(x, cell * 2.0), BROWN));
            p.props.push(bar(c.at(x - cell * 3.5, cell * 2.0), c.at(x + cell * 3.5, cell * 2.0), DARK));
            let grow = smooth(seg(t, 0.8, 4.2));
            let flop = smooth(seg(t, 5.0, 5.5));
            let rows = lerp(lerp(2.0, 8.0, grow), 3.0, flop).round() as usize;
            let shake = (t * 13.0).sin() * cell * 1.6 * held(t, 4.0, 4.9, 5.0, 5.4);
            for k in 0..rows {
                let u = k as f32 / rows.max(1) as f32;
                let vase = 1.6 + 1.1 * (u * PI * 1.6).sin() * grow;
                let wide = lerp(lerp(3.0, vase, grow), 1.6 + 2.2 * u, flop);
                let lean = shake * u;
                let up = cell * (3.0 + k as f32);
                p.props.push(bar(c.at(x - wide * cell + lean, up), c.at(x + wide * cell + lean, up), TAN));
                // A mark going round shows that it spins.
                if t < 5.0 {
                    p.props.push(c.dot(x + (t * 9.0 + k as f32 * 0.4).sin() * wide * cell * 0.8 + lean, up, BROWN));
                }
            }
            let hand = held(t, 0.4, 0.8, 4.9, 5.1);
            p.extra.push(Extra { dx: f * r * 1.15, up: cell * (4.0 + 3.0 * grow) + (t * 3.0).sin() * cell, r: 0.28 * hand, eyes: None });
            p.squash = 0.06 * (t * 3.0).sin() + thud(t, 5.4, 0.2);
            p.wide = (4.4..6.2).contains(&t);
            if t > 6.4 {
                p.open = Some(0.5);
                p.props.push(c.spr(SPARK, x, cell * 7.0).noflip());
            }
            p.gaze = Some((f * 1.4, 0.1));
        }
        Act::PuzzleCube => {
            let x = f * r * 2.3;
            let turn = (t / 0.28).floor();
            let solved = (4.4..5.8).contains(&t);
            let wrong = if solved { 0 } else if t > 5.8 { 3 } else { (9.0 * (1.0 - seg(t, 0.5, 4.4))).ceil() as usize };
            let bump = if solved { 0.0 } else { cell * 0.8 * (1.0 - (t / 0.28).fract()) };
            for k in 0..9 {
                let (col, row) = (k % 3, k / 3);
                let mixed = (k * 4 + 2) % 9 < wrong;
                let color = if mixed { [RED, YELLOW, BLUE, WHITE, ORANGE][(c.rnd(turn + k as f32) * 5.0) as usize % 5] } else { CYAN };
                let slide = if row == turn as usize % 3 && (t < 4.4 || (5.8..6.1).contains(&t)) { bump } else { 0.0 };
                let (px, py) = (x + (col as f32 - 1.0) * cell * 3.0 + slide, cell * (1.0 + row as f32 * 3.0));
                p.props.push(c.spr(BALL, px, py).tint(color).front().noflip());
            }
            let hands = held(t, 0.0, 0.4, 6.8, 7.1);
            p.extra.push(Extra { dx: f * r * 1.05, up: cell * 3.0 + bump * 0.5, r: 0.24 * hands, eyes: None });
            p.squash = if t < 4.4 { 0.05 * (t * 22.0).sin() } else { thud(t, 5.3, 0.3) };
            p.lift = hop(t, 4.7, 5.3, r * 0.8);
            if solved {
                p.props.push(c.spr(SPARK, x, cell * 11.0).front().noflip());
            }
            // It just had to try one more.
            p.wide = (5.8..6.5).contains(&t);
            p.open = if solved || t > 6.5 { Some(0.5) } else { None };
            p.gaze = Some((f * 1.3, 0.5));
        }
        Act::BugHunt => {
            let pounce = 4.4;
            let bug = |t: f32| r * (4.6 + (t * 1.7).sin() * 0.9 + (t * 4.1).sin() * 0.3);
            p.dx = f * r * track(t, &[(0.4, 0.0), (1.4, 0.8), (2.0, 0.8), (3.0, 1.5), (pounce, 1.5), (pounce + 0.6, 4.2), (6.0, 4.2), (7.3, 0.0)]);
            p.lift = hop(t, pounce, pounce + 0.6, r * 1.2) + steps(t, (6.1..7.2).contains(&t), cell);
            p.squash = 0.3 * held(t, 3.6, 4.2, 4.3, pounce) + thud(t, pounce + 0.6, 0.6);
            if t < pounce {
                let glass = c.at(p.dx + f * r * 1.7, r * 1.0 + (t * 2.0).sin() * cell);
                p.props.extend(hoop(glass.0, glass.1, cell * 2.5, 1.0, 28, STEEL));
                p.props.push(bar((glass.0 - f * cell * 2.0, glass.1 + cell * 2.0), (glass.0 - f * cell * 4.0, glass.1 + cell * 4.0), BROWN));
            }
            if t < pounce + 0.4 {
                p.props.push(c.spr(BUG, f * bug(t), 0.0).front().noflip());
            } else if t > 5.4 {
                // Found it.
                let off = seg(t, 6.6, 7.3);
                p.props.push(c.spr(BUG, p.dx + f * off * r * 3.0, p.lift + c.head() * (1.0 - off * off) + hop(t, 6.6, 7.0, r * 0.5)).front().noflip());
            }
            if (5.0..5.9).contains(&t) {
                p.props.push(c.spr(QMARK, p.dx - f * r * 1.4, c.head() * 0.8).front().noflip());
            }
            p.open = (pounce + 0.5..5.0).contains(&t).then_some(0.5);
            p.wide = t > 5.9 && t < 6.6;
            p.gaze = Some(if t < pounce { (f * 1.4, 0.5) } else if t < 5.8 { ((t * 7.0).sin().signum() * 1.3, 0.6) } else { (0.0, -1.0) });
        }
        Act::Moles => {
            let holes = [2.4, 4.6, 6.8];
            let slams = [(1.0, 2), (2.4, 0), (3.8, 1)];
            let mut keys = vec![(0.4, 0.0)];
            for (at, k) in slams {
                keys.extend([(at, *keys.last().map(|k: &(f32, f32)| &k.1).unwrap()), (at + 0.6, holes[k])]);
            }
            keys.extend([(5.8, holes[1]), (7.3, 0.0)]);
            p.dx = f * r * track(t, &keys);
            for (at, _) in slams {
                p.lift += hop(t, at, at + 0.6, r * 1.4);
                p.squash += thud(t, at + 0.6, 0.8);
            }
            p.lift += hop(t, 6.0, 6.6, r * 1.2) + hop(t, 6.6, 7.2, r * 1.2);
            for (k, hole) in holes.iter().enumerate() {
                let x = f * r * hole;
                p.props.push(c.line(c.at(x - cell * 3.0, 0.0), c.at(x + cell * 3.0, 0.0), BROWN));
                // Up until just before it lands. Then, once it has given up, the other two.
                let hit = slams.iter().find(|s| s.1 == k).unwrap().0;
                let up = held(t, hit - 0.7, hit - 0.5, hit + 0.3, hit + 0.45).max(if k != 1 { held(t, 4.8, 5.0, 6.2, 6.4) } else { 0.0 });
                if up > 0.1 {
                    p.props.push(c.spr(if up > 0.6 { MOLE } else { MOLE_LOW }, x, cell).noflip());
                }
            }
            p.open = (4.6..5.0).contains(&t).then_some(0.5);
            p.wide = t > 5.2 && t < 6.0;
            p.gaze = Some((if t < 4.4 { f * 1.2 } else if t > 6.0 { -f * 1.2 } else { (t * 6.0).sin().signum() * 1.4 }, 0.5));
        }
        Act::Traffic => {
            let go = 3.4;
            for k in 0..3 {
                let kf = k as f32;
                let slot = r * (2.6 + 2.2 * kf);
                let arrive = smooth(seg(t, 0.2 + kf * 0.4, 1.5 + kf * 0.4));
                let leave = go + kf * 0.95;
                let drive = seg(t, leave, leave + 1.4);
                let x = lerp(r * 9.0, slot, arrive) - (slot + r * 4.5) * drive;
                if arrive > 0.0 && drive < 1.0 {
                    p.props.push(c.spr(CAR, f * x, 0.0).tint([RED, YELLOW, VIOLET][k]).front());
                }
                let under = leave + 1.4 * slot / (slot + r * 4.5);
                p.lift += hop(t, under - 0.4, under + 0.4, r * 1.35);
                p.squash += thud(t, under + 0.4, 0.2);
                if k < 2 && (2.3 + kf * 0.5..2.7 + kf * 0.5).contains(&t) {
                    p.props.push(c.spr(EXCL, f * slot, cell * 6.0).front().noflip());
                }
            }
            let hold = held(t, 0.3, 0.6, go - 0.2, go);
            if hold > 0.1 {
                let top = c.at(f * r * 1.4, r * (0.4 + 1.0 * hold));
                p.props.push(bar(c.at(f * r * 1.2, r * 0.4), top, BROWN));
                p.props.push(Prop::Disk { x: top.0, y: top.1, r: cell * 2.2, flat: 1.0, color: RED, front: true });
                p.props.push(bar((top.0 - cell, top.1), (top.0 + cell, top.1), WHITE));
            }
            p.wide = p.lift > r * 0.5;
            p.open = (t > 6.8).then_some(0.5);
            p.gaze = Some((f * 1.4, 0.4));
        }
        Act::TrainSet => {
            // Round and round on an oval track: behind it, then in front.
            let on = held(t, 0.2, 0.8, 6.8, 7.4);
            let (rx, ry) = (r * 3.6, cell * 3.0);
            let mid = cell * 3.5;
            for k in 0..30 {
                let a = k as f32 / 30.0 * 2.0 * PI;
                if k as f32 / 30.0 < on {
                    let (x, y) = c.at(a.cos() * rx, mid + a.sin() * ry);
                    p.props.push(Prop::Dot { x, y, color: DARK, front: a.sin() < 0.0 });
                }
            }
            let spin = f * t * 2.2;
            if on >= 1.0 {
                for k in 0..4 {
                    let a = spin - f * k as f32 * 0.5;
                    let near = a.sin() < 0.0;
                    let (x, y) = c.at(a.cos() * rx, mid + a.sin() * ry);
                    let right = -a.sin() * f > 0.0;
                    let (s, tint) = if k == 0 { (ENGINE, GREY) } else { (WAGON, [YELLOW, BLUE, ORANGE][k - 1]) };
                    p.props.push(Prop::Spr { s, x, y, flip: right, tint, front: near });
                    if k == 0 {
                        for j in 0..2 {
                            let s = (t * 1.5 + j as f32 * 0.5).fract();
                            p.props.push(Prop::Dot { x: x - (if right { 1.0 } else { -1.0 }) * s * r, y: y - cell * (4.0 + s * 4.0), color: WHITE, front: near });
                        }
                    }
                }
            }
            p.gaze = Some((spin.cos() * 1.4, if spin.sin() < 0.0 { 0.7 } else { -0.4 }));
            p.squash = 0.08 * (t * 8.0).sin() * on;
            p.lift = hop(t, 5.9, 6.4, r * 0.5);
            p.open = (t > 5.8).then_some(0.5);
        }
        Act::Sandcastle => {
            let x = f * r * 2.9;
            let built = seg(t, 0.5, 4.2);
            let wash = smooth(seg(t, 5.6, 6.4));
            let tide = held(t, 4.9, 6.1, 6.5, 7.8);
            let top = lerp(1.0, 0.0, wash);
            for k in 0..6 {
                if built * 6.0 > k as f32 && top * 6.0 > k as f32 {
                    let up = cell * k as f32;
                    if k < 4 {
                        p.props.push(bar(c.at(x - cell * 4.0, up), c.at(x + cell * 4.0, up), TAN));
                    } else {
                        for j in [-4.0, 0.0, 4.0] {
                            p.props.push(c.dot(x + j * cell, up, TAN));
                        }
                    }
                }
            }
            if built >= 1.0 && wash < 0.2 {
                p.props.push(bar(c.at(x, cell * 6.0), c.at(x, cell * 8.0), BROWN));
                p.props.push(c.dot(x + cell, cell * 8.0, RED));
            }
            if tide > 0.02 {
                let shore = lerp(r * 7.5, -r * 1.4, tide);
                for k in 0..3 {
                    let a = f * (shore + k as f32 * cell * 1.5 + (t * 5.0 + k as f32).sin() * cell);
                    p.props.push(bar(c.at(a, cell * k as f32), c.at(f * r * 8.0, cell * k as f32), if k == 2 { CYAN } else { BLUE }));
                }
                p.props.push(c.dot(f * shore, cell * 3.0, WHITE));
            }
            let afloat = held(t, 5.8, 6.2, 6.8, 7.4);
            p.lift = afloat * (r * 0.35 + (t * 6.0).sin() * cell);
            p.dx = f * r * 0.7 * held(t, 0.3, 0.6, 4.0, 4.4) - f * cell * 3.0 * afloat;
            if t < 4.0 {
                // Pat, pat.
                let pat = (t * 2.0 * PI / 0.6).sin().max(0.0);
                p.extra.push(Extra { dx: p.dx + f * r * 1.0, up: cell * (3.0 + 2.0 * pat), r: 0.28 * held(t, 0.4, 0.7, 3.6, 4.0), eyes: None });
                p.squash = 0.08 * pat;
            }
            if t > 7.4 {
                let up = smooth(seg(t, 7.6, 8.1));
                p.props.push(c.spr(BIG_STAR, lerp(x, 0.0, up), c.head() * up).tint(ORANGE).front().noflip());
                p.squash += thud(t, 8.1, 0.2);
                p.open = (t > 8.1).then_some(0.5);
            }
            p.wide = (4.9..6.6).contains(&t);
            p.gaze = Some((f * 1.4, if t > 7.6 { -0.6 } else { 0.3 }));
        }
        // ---- Out of the bottom of the bar ----
        Act::DeepDive => {
            let k = smooth(seg(t, 0.8, 4.0)) * (1.0 - smooth(seg(t, 6.4, 9.2)));
            let deep = edge + (c.below * 0.5).clamp(r * 4.0, r * 13.0);
            let x = c.home + (t * 1.1).sin() * r * 0.8 * k;
            let y = lerp(rest.1, deep, k);
            p.center = Some((x, y));
            let on = t > 0.4 && t < 9.6;
            if on {
                p.props.extend(hoop(x, y, r * 1.4, 1.0, 64, YELLOW));
                p.props.push(bar((x - r * 0.8, y + r * 1.15), (x + r * 0.8, y + r * 1.15), BROWN));
            }
            if k > 0.05 {
                // The hose bends as it sways.
                let (mut last, n) = ((c.home, edge), 8);
                for j in 1..=n {
                    let u = j as f32 / n as f32;
                    let next = (lerp(c.home, x, u) + (t * 1.4 + u * 5.0).sin() * r * 0.4 * (PI * u).sin(), lerp(edge, (y - r * 1.4).max(edge), u));
                    p.props.push(c.line(last, next, YELLOW));
                    last = next;
                }
                for j in 0..4 {
                    let s = (t * 0.7 + j as f32 * 0.25).fract();
                    let up = y - r * 1.5 - s * r * 3.0;
                    if up > edge {
                        p.props.push(put(BUBBLE, x + r * 0.9 + (s * 9.0 + j as f32).sin() * cell, up, CYAN));
                    }
                }
            }
            let swim = seg(t, 3.8, 6.6);
            if swim > 0.0 && swim < 1.0 {
                let fx = c.home + f * lerp(r * 5.0, -r * 5.0, swim);
                let fy = deep - r * 0.3 + (t * 4.0).sin() * cell * 2.0;
                p.props.push(Prop::Spr { s: FISH, x: fx, y: fy, flip: f < 0.0, tint: ORANGE, front: true });
                p.gaze = Some((((fx - x) / r).clamp(-1.4, 1.4), 0.0));
                p.wide = swim < 0.5;
                p.open = (swim > 0.5).then_some(0.5);
            } else {
                p.gaze = Some((0.0, if t < 4.0 { 1.0 } else { -1.0 }));
            }
            p.wob = Some(0.2);
        }
        Act::HangGlider => {
            // One wide loop down over the screen, and back up to where it was.
            let u = smooth(seg(t, 1.0, 6.8));
            let a = 2.0 * PI * u;
            let deep = (c.below * 0.5).min(r * 10.0);
            let x = c.home + f * a.sin() * r * 5.0;
            let y = rest.1 + (1.0 - a.cos()) * 0.5 * (edge - rest.1 + deep);
            p.center = Some((x, y));
            let flying = held(t, 1.0, 1.4, 6.4, 6.8);
            p.rot = Some(f * a.sin() * 0.5 * flying);
            p.p = Some(2.4);
            let open = held(t, 0.3, 0.9, 6.8, 7.3);
            if open > 0.1 {
                let tilt = f * a.cos() * cell * 1.5 * flying;
                let (l, m, rr) = ((x - r * 2.0 * open, y - r * 1.1 + tilt), (x, y - r * 1.9), (x + r * 2.0 * open, y - r * 1.1 - tilt));
                for (a, b, color) in [(l, m, RED), (m, rr, ORANGE), (l, rr, YELLOW)] {
                    p.props.push(c.line(a, b, color));
                }
                for side in [l, rr] {
                    p.props.push(c.line((lerp(x, side.0, 0.4), lerp(m.1, side.1, 0.7)), (x, y - r * 0.4), GREY));
                }
            }
            p.squash = 0.3 * held(t, 0.5, 0.9, 0.95, 1.2) - 0.1 * flying + thud(t, 6.9, 0.35);
            p.wide = t > 1.2 && t < 2.6;
            p.open = (t > 3.2 && t < 6.4).then_some(0.5);
            p.gaze = Some((f * a.cos().signum() * 1.2, 0.5));
        }
        Act::Hammock => {
            let k = held(t, 0.4, 1.4, 7.4, 8.4);
            let swing = (t * 2.4).sin() * held(t, 1.2, 2.2, 4.6, 5.2);
            let low = edge + r * 2.6;
            let x = c.home + swing * r * 0.8;
            // Over it goes, and down, held up by one thread of itself.
            let out = held(t, 5.2, 5.7, 6.5, 7.3);
            let bounce = (t - 5.7).max(0.0);
            let drop = r * 3.4 * out * (1.0 + 0.2 * (bounce * 9.0).sin() * (-bounce * 1.8).exp());
            let lying = (x, low - r * 0.5);
            p.center = Some((lerp(rest.0, lying.0, k), lerp(rest.1, lying.1, k) + drop));
            p.rot = Some(f * (swing * 0.2 + 2.0 * PI * smooth(seg(t, 5.2, 5.8))));
            p.squash = 0.35 * held(t, 1.0, 1.6, 4.8, 5.2) - 0.25 * out;
            let up = seg(t, 0.0, 0.4) * (1.0 - seg(t, 8.2, 8.6));
            if up > 0.1 {
                let sag = if (1.4..5.2).contains(&t) { low + r * 0.2 } else { low - r * 0.8 };
                let mut last = (c.home - r * 3.2, edge);
                for j in 1..=10 {
                    let u = j as f32 / 10.0;
                    let dip = (PI * u).sin();
                    let next = (lerp(c.home - r * 3.2, c.home + r * 3.2, u) + (x - c.home) * dip, edge + (sag - edge) * dip * up);
                    p.props.push(bar(last, next, [PINK, WHITE][j % 2]));
                    last = next;
                }
                if out > 0.3 {
                    let (px, py) = p.center.unwrap();
                    p.props.push(bar((px, py - r * 0.8), (x, sag), body));
                }
            }
            if (2.0..4.8).contains(&t) {
                let age = ((t - 2.0) / 1.2).fract();
                p.props.push(put(ZED, x + r * (0.8 + age * 0.6), low - r * (1.0 - age * 0.3), WHITE));
                p.open = Some(0.0);
            }
            p.wide = (5.2..7.0).contains(&t);
            p.gaze = Some((0.0, if out > 0.3 { -1.0 } else { 0.0 }));
        }
        Act::Chimes => {
            let pipes = 5;
            let at = |k: usize| (k as f32 - 2.0) * r * 0.85;
            let hits = [(1.2, 0), (1.8, 1), (2.4, 2), (3.0, 4), (3.6, 3), (4.5, 1), (5.1, 2)];
            let on = held(t, 0.1, 0.7, 6.2, 6.8);
            for k in 0..pipes {
                let swing: f32 = hits.iter().filter(|h| h.1 == k && t > h.0).map(|h| ((t - h.0) * 9.0).sin() * (-(t - h.0) * 1.5).exp()).sum();
                let x = c.home + at(k);
                let len = r * (2.2 + 0.45 * k as f32) * on;
                let end = (x + swing * r * 0.5, edge + cell * 2.0 + len);
                let knot = (lerp(x, end.0, 0.2), edge + cell * 2.0);
                p.props.push(c.line((x, edge), knot, GREY));
                for j in [0.0, cell] {
                    p.props.push(c.line((knot.0 + j, knot.1), (end.0 + j, end.1), [STEEL, CYAN, STEEL, VIOLET, STEEL][k]));
                }
            }
            let keys: Vec<(f32, f32)> = [(0.4, -2.6)].into_iter().chain(hits.iter().map(|h| (h.0, at(h.1) / r - 0.35))).chain([(6.2, 0.0)]).collect();
            let reach = track(t, &keys) * r;
            if t > 0.5 && t < 6.2 {
                p.props.push(bar(c.at(p.dx, r * 0.5), (c.home + reach, edge + r * 1.6), BROWN));
                p.props.push(Prop::Disk { x: c.home + reach, y: edge + r * 1.6, r: cell * 1.5, flat: 1.0, color: RED, front: true });
            }
            for (k, h) in hits.iter().enumerate() {
                let age = t - h.0;
                if (0.0..1.0).contains(&age) {
                    p.props.push(put(NOTE, c.home + at(h.1) + r * 0.4, edge + r * (3.4 + age), [WHITE, YELLOW, PINK, CYAN][k % 4]));
                }
                p.squash += thud(t, h.0, 0.12);
            }
            p.dx = reach * 0.15 * on;
            p.gaze = Some(((reach / r).clamp(-1.2, 1.2), 1.0));
            p.open = (t > 5.4).then_some(0.5);
        }
        Act::HighDive => {
            let tip = f * r * 3.4;
            let jump = 4.2;
            let pool = edge + (c.below * 0.5).clamp(r * 4.0, r * 9.0);
            let shown = held(t, 0.0, 0.4, 8.2, 8.6);
            let bend = if t > jump { ((t - jump) * 22.0).sin() * (-(t - jump) * 3.0).exp() * cell * 2.0 } else { 0.0 };
            let board = lerp(0.0, tip + f * r * 0.8, shown);
            if t < 5.2 {
                p.props.push(bar(c.at(0.0, -cell * 0.5), c.at(board, -cell * 0.5 - bend), CYAN));
            }
            if t > 0.3 && t < 8.2 {
                p.props.push(Prop::Disk { x: c.home + tip + f * r, y: pool + cell * 3.0, r: r * 2.3, flat: 0.25, color: BLUE, front: false });
                p.props.push(c.line((c.home + tip + f * r - r * 2.0, pool + cell * 2.0), (c.home + tip + f * r + r * 2.0, pool + cell * 2.0), CYAN));
            }
            // Out to the end. No. Yes.
            let x = tip * track(t, &[(0.4, 0.0), (1.5, 1.0), (2.2, 1.0), (2.9, 0.1), (3.3, 0.1), (4.0, 1.0)]);
            let water = (c.home + tip + f * r, pool);
            let dive = seg(t, jump, jump + 1.1);
            let rise = smooth(seg(t, 6.0, 7.4));
            if t < jump {
                p.dx = x;
                p.lift = steps(t, (0.5..1.4).contains(&t) || (2.3..4.0).contains(&t), cell);
                p.squash = 0.35 * held(t, 4.0, 4.15, 4.15, 4.2);
                p.wide = (1.5..2.9).contains(&t);
                p.gaze = Some(if (1.5..2.2).contains(&t) || t > 3.9 { (f * 0.8, 1.0) } else if t < 2.9 && t > 2.2 { (-f * 1.3, 0.0) } else { (f * 1.3, 0.0) });
            } else if t < 6.0 {
                let from = (c.home + tip, rest.1);
                p.center = Some((lerp(from.0, water.0, dive), lerp(from.1, water.1, dive * dive) - 4.0 * r * 0.5 * dive * (1.0 - dive)));
                p.rot = Some(f * dive * 2.0 * PI);
                p.p = Some(2.4);
                p.squash = -0.35 * dive;
                p.scale = if t < 5.4 { 1.0 - seg(t, 5.25, 5.35) } else { seg(t, 5.8, 6.0) };
            } else {
                let y = lerp(water.1, rest.1, rise) - 4.0 * r * 0.4 * rise * (1.0 - rise);
                let px = lerp(water.0, rest.0, smooth(seg(t, 6.9, 7.9)));
                p.center = Some((px, y));
                if rise < 0.95 {
                    for j in -1..=1 {
                        p.props.push(c.line((water.0 + j as f32 * cell, y + r * 0.7), (water.0 + j as f32 * cell * 1.5, water.1), if j == 0 { WHITE } else { CYAN }));
                    }
                }
                p.squash = 0.2 * (1.0 - rise) + thud(t, 7.9, 0.3);
                p.wide = rise < 0.8;
                p.open = (t > 7.4).then_some(0.5);
            }
            for at in [5.3, 6.0] {
                let u = seg(t, at, at + 0.6);
                if u > 0.0 && u < 1.0 {
                    for k in 0..8 {
                        let a = PI * (0.1 + 0.8 * k as f32 / 7.0);
                        let (dx, dy) = (a.cos() * r * 2.4 * u, a.sin() * r * 4.0 * u * (1.0 - u) * 2.0);
                        p.props.push(Prop::Dot { x: water.0 + dx, y: water.1 - dy, color: if k % 2 == 0 { WHITE } else { CYAN }, front: true });
                    }
                }
            }
        }
        // ---- Relaxing ----
        Act::Sunbathe => {
            let lie = held(t, 0.5, 1.1, 7.0, 7.7);
            let flip = smooth(seg(t, 4.0, 4.6));
            for k in 0..8 {
                let w = r * 0.5;
                let x = (k as f32 - 4.0) * w;
                if lie > 0.3 {
                    p.props.push(bar(c.at(x, 0.0), c.at(x + w, 0.0), [PINK, WHITE][k % 2]));
                }
            }
            p.props.push(Prop::Spr { s: crate::more::SUN, x: c.home + f * r * 2.8, y: cell * 6.0, flip: false, tint: GREY, front: false });
            p.squash = 0.55 * lie * (1.0 - hop(t, 4.0, 4.6, 1.0)) + thud(t, 4.6, 0.25);
            p.lift = hop(t, 4.0, 4.6, r * 0.9);
            p.rot = Some(f * flip * 2.0 * PI);
            p.p = Some(2.4);
            p.wob = Some(0.05);
            let shades = lie > 0.9 && !(3.9..4.7).contains(&t);
            if shades {
                let up = r * 0.75;
                p.props.push(bar(c.at(-r * 0.75, up), c.at(r * 0.75, up), INK));
                for side in [-1.0, 1.0] {
                    p.props.push(bar(c.at(side * r * 0.5 - cell, up - cell), c.at(side * r * 0.5 + cell * 0.5, up - cell), INK));
                }
                p.open = Some(0.0);
            }
            if (5.2..6.6).contains(&t) {
                let age = ((t - 5.2) / 0.7).fract();
                p.props.push(c.spr(NOTE, -f * r * 1.3, r * (1.0 + age * 0.5)).tint(YELLOW).front().noflip());
            }
        }
        // ---- Done to the things in the bar ----
        Act::Measure => {
            let near = held(t, 0.2, 0.7, 3.8, 4.1);
            let wall = f * (r * WALL - cell * 2.0);
            p.dx = f * r * 0.5 * near - f * r * 0.6 * held(t, 4.1, 4.3, 4.8, 5.4);
            let tall = cell * 11.0 * smooth(seg(t, 0.8, 2.2)) * (1.0 - seg(t, 3.8, 3.9));
            if t > 0.7 && t < 3.9 {
                p.props.push(bar(c.at(wall, 0.0), c.at(wall, tall), YELLOW));
                for k in 0..4 {
                    if tall > cell * (2.0 + k as f32 * 3.0) {
                        p.props.push(c.dot(wall, cell * (1.5 + k as f32 * 3.0), INK));
                    }
                }
                p.props.push(c.spr(BALL, wall - f * cell, 0.0).tint(ORANGE).front().noflip());
            }
            if (2.6..3.6).contains(&t) {
                p.props.push(c.spr(DOTS, -f * r * 0.8, c.head() + cell * 2.0).tint(WHITE).front().noflip());
            }
            if (3.9..4.4).contains(&t) {
                p.props.push(c.spr(STAR, -f * r * 0.6, c.head() * 0.95).front().noflip());
                p.open = Some(0.0);
            }
            p.squash = -0.25 * held(t, 1.4, 2.2, 3.4, 3.8) + thud(t, 3.9, 0.6);
            p.gaze = Some((f * 1.4, track(t, &[(0.8, 0.8), (2.2, -1.0), (3.6, -1.0), (4.6, 0.0)])));
            p.wide = t > 4.4 && t < 5.2;
        }
        Act::WallBall => {
            // Faster each time, from a couple of steps back.
            let back = held(t, 0.2, 0.8, 5.2, 5.9);
            p.dx = -f * r * 1.8 * back;
            let wall = r * WALL - cell * 2.5;
            let hand = -r * 0.5;
            let beats = [1.0, 1.9, 2.7, 3.4, 4.0, 4.5];
            let mut ball = None;
            for (k, w) in beats.windows(2).enumerate() {
                if t >= w[0] && t < w[1] {
                    let u = seg(t, w[0], w[1]);
                    let there = 1.0 - (2.0 * u - 1.0).abs();
                    ball = Some((lerp(hand, wall, there), r * 0.7 + 4.0 * r * 0.35 * there * (1.0 - there)));
                    if (0.5..0.62).contains(&u) && k < 5 {
                        p.props.push(c.dot(f * (wall - cell), r * 1.2, WHITE));
                    }
                }
                p.squash += thud(t, w[0], -0.2);
            }
            if t > 0.5 && t < 1.0 {
                ball = Some((hand, r * 0.7));
            }
            if (4.5..5.1).contains(&t) {
                // That one it did not catch.
                let u = seg(t, 4.5, 5.1);
                ball = Some((lerp(hand, -r * 4.5, u), r * 0.7 * (1.0 - u) + 4.0 * r * 0.9 * u * (1.0 - u)));
                p.open = Some(0.0);
            }
            if let Some((x, up)) = ball {
                p.props.push(c.spr(BALL, f * x, up).tint(LEAF).front().noflip());
                p.gaze = Some((f * 1.3, 0.0));
            }
            p.squash += thud(t, 4.5, 0.6);
            p.lift = steps(t, (5.3..5.8).contains(&t), cell);
        }
        Act::Poster => {
            let near = held(t, 0.3, 0.8, 1.9, 2.4).max(held(t, 3.0, 3.4, 3.8, 4.2));
            p.dx = f * r * 0.4 * near - f * r * 0.9 * held(t, 2.1, 2.6, 2.7, 3.1) - f * r * 0.9 * held(t, 4.0, 4.5, 5.4, 6.0);
            let wall = f * (r * WALL - cell * 3.0);
            let straight = smooth(seg(t, 3.4, 3.6));
            let fall = seg(t, 4.9, 5.7);
            if t > 0.7 && fall < 1.0 {
                // Crooked, so one corner sits lower.
                let up = lerp(cell * 5.0, cell * 6.0, straight) * (1.0 - fall);
                let x = wall - f * ((fall * 9.0).sin().abs() * cell * 3.0);
                p.props.push(c.spr(POSTER, x, up).front().noflip());
                if straight < 0.5 {
                    p.props.push(c.dot(x - f * cell * 1.5, up - cell * 0.5, WHITE));
                }
            }
            for at in [1.1, 1.5, 3.6] {
                p.squash += thud(t, at, -0.25);
                p.lift += hop(t, at - 0.15, at + 0.15, r * 0.25);
            }
            p.open = (4.2..4.9).contains(&t).then_some(0.5);
            p.wide = t > 4.9 && t < 5.8;
            p.gaze = Some((f * 1.4, if t > 5.0 { 0.8 } else { -0.4 }));
        }
        // ---- Waiting on you ----
        Act::Hourglass => {
            let x = f * r * 2.0;
            let turned = t > 3.6;
            let flip = seg(t, 3.3, 3.6);
            let run = if turned { seg(t, 3.7, 7.5) } else { seg(t, 0.2, 2.8) };
            if flip <= 0.0 || flip >= 1.0 {
                p.props.push(c.spr(HOURGLASS, x, 0.0).front().noflip());
                let left = 3 - (run * 3.0).round() as i32;
                for k in -1i32..=1 {
                    if k.abs() < left.min(2) {
                        p.props.push(c.dot(x + k as f32 * cell, cell * 5.5, YELLOW));
                    }
                    if k.abs() < (3 - left).min(2) {
                        p.props.push(c.dot(x + k as f32 * cell, cell * 1.5, YELLOW));
                    }
                }
                if run < 1.0 && (t * 5.0).fract() < 0.6 {
                    p.props.push(c.dot(x, cell * 2.5, YELLOW));
                }
            } else {
                // On its side, half way over.
                for up in [2.0, 5.0] {
                    p.props.push(bar(c.at(x - cell * 3.0, cell * up), c.at(x + cell * 3.0, cell * (7.0 - up)), GREY));
                }
                for side in [-3.0, 3.0] {
                    p.props.push(bar(c.at(x + side * cell, cell), c.at(x + side * cell, cell * 6.0), TAN));
                }
            }
            p.dx = f * r * 0.5 * held(t, 3.0, 3.3, 3.7, 4.1);
            p.squash = 0.15 * held(t, 0.5, 1.0, 2.6, 3.0) + thud(t, 3.6, 0.2);
            p.open = (0.8..2.8).contains(&t).then_some(0.5);
            p.gaze = Some(if (4.0..4.8).contains(&t) { (0.0, -1.0) } else { (f * 1.4, 0.2) });
        }
        Act::Cobwebs => {
            let grow = seg(t, 0.4, 3.4);
            let gone = t > 4.6;
            if !gone {
                for side in [-1.0, 1.0] {
                    let from = c.at(side * r * 0.5, r * 1.4);
                    let corner = (c.home + side * r * 2.2, c.ground - r * 2.2);
                    for (k, end) in [(corner.0, corner.1), (corner.0, c.ground - r * 1.0), (c.home + side * r * 1.1, corner.1)].iter().enumerate() {
                        let u = seg(grow, k as f32 * 0.15, 0.4 + k as f32 * 0.15);
                        if u > 0.0 {
                            p.props.push(bar(from, (lerp(from.0, end.0, u), lerp(from.1, end.1, u)), GREY));
                        }
                    }
                    if grow > 0.75 {
                        let mid = |e: (f32, f32)| (lerp(from.0, e.0, 0.6), lerp(from.1, e.1, 0.6));
                        let (a, b, d) = (mid((corner.0, c.ground - r)), mid(corner), mid((c.home + side * r * 1.1, corner.1)));
                        p.props.push(bar(a, b, STEEL));
                        p.props.push(bar(b, d, STEEL));
                    }
                }
                for k in 0..5 {
                    let s = (t * 0.35 + k as f32 * 0.2).fract();
                    p.props.push(c.dot((k as f32 - 2.0) * r * 0.5, c.head() + r * 0.7 * (1.0 - s), GREY));
                }
            }
            let droop = held(t, 0.6, 3.0, 4.0, 4.3);
            p.squash = 0.3 * droop + thud(t, 5.3, 0.2);
            p.open = Some(if t < 4.2 { lerp(1.0, 0.25, droop) } else if t < 5.2 { 0.0 } else { 1.0 });
            p.dx = (t * 42.0).sin() * cell * 1.2 * held(t, 4.4, 4.6, 5.0, 5.3);
            p.props.extend(debris(c, 0.0, r * 1.6, t - 4.6, 9, GREY, 2.0));
            p.gaze = Some((0.0, if t > 5.2 { -1.0 } else { 0.2 }));
        }
        Act::Flare => {
            let fire = 1.2;
            let (gx, gy) = (f * r * 1.2, r * 0.7);
            if t < 4.4 {
                p.props.push(bar(c.at(gx - f * cell, gy - cell * 2.0), c.at(gx - f * cell, gy), BROWN));
                p.props.push(bar(c.at(gx - f * cell, gy), c.at(gx + f * cell * 2.0, gy + cell * 0.5), ORANGE));
            }
            // Out over the edge, then it hangs there glowing.
            let u = smooth(seg(t, fire, fire + 0.9));
            let to = (c.home + f * r * 3.6, edge + (c.below * 0.4).min(r * 4.5));
            let from = c.at(gx + f * cell * 3.0, gy);
            if t > fire && t < 4.8 {
                let at = |u: f32| (lerp(from.0, to.0, u), lerp(from.1, to.1, u * u));
                if u < 1.0 {
                    for k in 0..4 {
                        let (x, y) = at((u - k as f32 * 0.06).max(0.0));
                        p.props.push(Prop::Dot { x, y, color: [WHITE, YELLOW, ORANGE, RED][k], front: true });
                    }
                } else {
                    let age = t - fire - 0.9;
                    let y = to.1 + age * r * 0.4;
                    let size = cell * (1.6 + 0.5 * (t * 25.0).sin()) * (1.0 - seg(age, 2.0, 2.7));
                    p.props.push(Prop::Disk { x: to.0, y, r: size.max(0.5) + cell, flat: 1.0, color: RED, front: true });
                    p.props.push(Prop::Disk { x: to.0, y, r: size.max(0.5), flat: 1.0, color: YELLOW, front: true });
                    for k in 0..3 {
                        let s = (t * 0.8 + k as f32 / 3.0).fract();
                        p.props.push(Prop::Dot { x: to.0 + (s * 6.0 + k as f32).sin() * cell, y: y - cell * 3.0 - s * r, color: GREY, front: true });
                    }
                }
            }
            p.dx = -f * cell * 3.0 * held(t, fire, fire + 0.1, fire + 0.2, fire + 0.8);
            p.squash = 0.25 * held(t, 0.5, 1.0, 1.1, fire) + thud(t, fire, -0.35);
            p.open = (fire - 0.2..fire + 0.2).contains(&t).then_some(0.0);
            p.gaze = Some(if t > 4.2 { (0.0, -1.0) } else { (f * 1.2, 0.9) });
        }
        Act::Semaphore => {
            // Arms straight out, snapping from one position to the next.
            let poses = [(2.6, 2.6), (1.6, 1.6), (0.6, 1.6), (1.6, 0.6), (0.6, 0.6), (2.2, 0.9), (0.9, 2.2), (1.6, 1.6)];
            let k = ((t - 0.4) / 0.55).floor().clamp(0.0, 7.0) as usize;
            let u = smooth(((t - 0.4) / 0.55 - k as f32).clamp(0.0, 1.0) * 4.0);
            let prev = poses[k.max(1) - 1];
            let on = held(t, 0.0, 0.4, 4.9, 5.3);
            for (side, from, to) in [(-1.0, prev.0, poses[k].0), (1.0, prev.1, poses[k].1)] {
                let a = lerp(from, to, u);
                let shoulder = c.at(side * r * 0.8, r * 0.9);
                let hand = (shoulder.0 + side * a.sin() * r * 1.1 * on, shoulder.1 - a.cos() * r * 0.9 * on);
                if on > 0.3 {
                    p.props.push(bar(shoulder, hand, body));
                    p.props.push(put(FLAG, hand.0 + side * cell * 1.5, hand.1 + cell, RED));
                }
            }
            p.squash = -0.12 * on + thud(t, 0.4 + k as f32 * 0.55, 0.12);
            p.gaze = Some((0.0, -1.0));
        }
        Act::Megaphone => {
            let base = (f * r * 0.9, r * 0.8);
            if t < 4.6 {
                for k in 0..4 {
                    let x = base.0 + f * cell * k as f32;
                    let h = cell * (0.5 + 0.7 * k as f32);
                    p.props.push(bar(c.at(x, base.1 - h), c.at(x, base.1 + h), if k == 3 { WHITE } else { ORANGE }));
                }
            }
            for at in [0.6, 1.3, 2.0] {
                let u = seg(t, at, at + 0.9);
                if u > 0.0 && u < 1.0 {
                    for k in 0..7 {
                        let a = (k as f32 / 6.0 - 0.5) * 1.5;
                        let far = cell * 5.0 + u * r * 2.6;
                        p.props.push(c.dot(base.0 + f * a.cos() * far, base.1 + a.sin() * far * 0.8, if u < 0.5 { WHITE } else { GREY }));
                    }
                }
                p.scale += 0.16 * held(t, at - 0.1, at, at + 0.2, at + 0.5);
                p.dx -= f * cell * held(t, at, at + 0.05, at + 0.1, at + 0.4);
            }
            // Anyone?
            if (3.0..4.4).contains(&t) {
                p.props.push(c.spr(DOTS, -f * r * 0.6, c.head() + cell * 2.0).tint(WHITE).front().noflip());
            }
            p.rot = Some(-f * 0.3 * held(t, 2.9, 3.2, 4.2, 4.5));
            p.p = Some(2.4);
            p.open = (t < 2.6).then_some(0.5);
            p.gaze = Some(if t > 2.9 { (0.0, -1.0) } else { (f * 1.2, -0.6) });
        }
        Act::Daisy => {
            let (x, top) = (f * r * 1.8, cell * 8.0);
            let petals = 6;
            let picks = |k: usize| 0.9 + k as f32 * 0.7;
            p.props.push(bar(c.at(x, 0.0), c.at(x, top), LEAF));
            p.props.push(c.dot(x + cell, cell * 3.0, LEAF));
            for k in 0..petals {
                let a = k as f32 / petals as f32 * 2.0 * PI + 0.5;
                let fall = seg(t, picks(k), picks(k) + 1.1);
                if fall < 1.0 {
                    let dx = a.cos() * cell * 2.0 + (fall * 8.0).sin() * cell * 2.0;
                    let up = lerp(top + a.sin() * cell * 2.0, 0.0, fall * fall);
                    p.props.push(c.dot(x + dx, up, if k % 2 == 0 { WHITE } else { PINK }));
                }
                // Will they, or will they not?
                if (picks(k)..picks(k) + 0.5).contains(&t) {
                    let s = if k % 2 == 0 { QMARK } else { HEART };
                    p.props.push(c.spr(s, -f * r * 0.8, c.head() + cell).front().noflip());
                }
                p.squash += thud(t, picks(k), 0.12);
            }
            p.props.push(c.spr(BALL, x, top - cell).tint(YELLOW).front().noflip());
            let pull = (0..petals).map(|k| held(t, picks(k) - 0.3, picks(k), picks(k), picks(k) + 0.25)).fold(0.0, f32::max);
            p.extra.push(Extra { dx: f * r * (0.9 + 0.35 * pull), up: r * 1.0 + pull * cell * 2.0, r: 0.25 * held(t, 0.2, 0.6, 5.0, 5.4), eyes: None });
            p.lift = hop(t, 5.0, 5.5, r * 0.6);
            p.open = (t > 5.0).then_some(0.5);
            p.gaze = Some((f * 1.3, if t > 5.4 { -1.0 } else { -0.2 }));
        }
        Act::DeskBell => {
            let x = f * r * 1.9;
            let dings = [0.8, 2.0, 3.0, 3.2, 3.4, 3.6, 3.8, 4.0];
            let mut press: f32 = 0.0;
            for at in dings {
                press = press.max(held(t, at - 0.09, at, at, at + 0.1));
                let age = t - at;
                if (0.0..0.35).contains(&age) {
                    for k in 0..3 {
                        let a = PI * (0.25 + 0.25 * k as f32);
                        let near = cell * 4.0 + age * r * 2.0;
                        p.props.push(bar(c.at(x + a.cos() * near, cell * 2.0 + a.sin() * near), c.at(x + a.cos() * (near + cell * 2.0), cell * 2.0 + a.sin() * (near + cell * 2.0)), YELLOW));
                    }
                }
            }
            p.props.push(c.spr(BELL, x, 0.0).noflip());
            let arm = held(t, 0.2, 0.6, 4.2, 4.6);
            let hand = (x - f * cell, lerp(cell * 8.0, cell * 5.0, press));
            if arm > 0.0 {
                p.extra.push(Extra { dx: lerp(f * r * 0.8, hand.0, 0.4 * arm), up: lerp(r, hand.1, 0.5), r: 0.26 * arm, eyes: None });
                p.extra.push(Extra { dx: lerp(f * r * 0.8, hand.0, arm), up: hand.1, r: 0.28 * arm, eyes: None });
            }
            p.squash = 0.12 * press + if t > 2.9 && t < 4.1 { 0.06 * (t * 30.0).sin() } else { 0.0 };
            p.wide = t > 2.9 && t < 4.1;
            p.open = (t > 4.3).then_some(0.5);
            p.gaze = Some(if press > 0.1 { (f * 1.3, 0.3) } else { (0.0, -1.0) });
        }
        _ => return None,
    }
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_are_rectangular() {
        for s in SPRITES {
            assert!(s.iter().all(|row| row.len() == s[0].len()), "ragged sprite {s:?}");
        }
    }

    #[test]
    fn held_and_track_go_where_they_should() {
        for (t, want) in [(0.0, 0.0), (1.0, 0.0), (2.0, 1.0), (3.0, 1.0), (4.0, 0.0), (9.0, 0.0)] {
            assert_eq!(held(t, 1.0, 2.0, 3.0, 4.0), want, "at {t}");
        }
        let keys = [(1.0, 5.0), (2.0, 7.0), (3.0, 7.0), (4.0, 0.0)];
        for (t, want) in [(0.0, 5.0), (1.5, 6.0), (2.5, 7.0), (3.5, 3.5), (9.0, 0.0)] {
            assert_eq!(track(t, &keys), want, "at {t}");
        }
    }
}
