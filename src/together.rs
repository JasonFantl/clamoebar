//! The second batch of things blobs do together: pairs, then groups. Same
//! rules as the rest, and ANIMATIONS.md lists what each one does.
//!
//! They stay in order from left to right, so that nobody has to get through
//! anybody. Anything shared is drawn by the first of them.

use crate::activities::*;
use crate::more::{FIRE_A, FIRE_B, FIRE_C};
use crate::stories::{bar, held, put, steps, track};
use std::f32::consts::PI;

const PEEL: Sprite = &[".yy..", "yy.yy", "y...y"];
const BANANA: Sprite = &["b...", "yy..", ".yyy", "..yy"];
const GIFT: Sprite = &["rryrr", "rryrr", "yyyyy", "rryrr"];
const GIFT_LID: Sprite = &[".y.y.", "yyyyy"];
const CAKE: Sprite = &["..r...", "pppppp", "BBBBBB", "wwwwww", "BBBBBB"];
const CAKE_2: Sprite = &["..r.", "pppp", "BBBB", "wwww", "BBBB"];
const CAKE_1: Sprite = &["pp", "BB", "ww", "BB"];
const CUP: Sprite = &["sss", "sgs", "sss"];
const DRAGON: Sprite = &["y..y...", "rrrrr..", "rrwkrrr", "rrrrrrr", "yrrrwww", ".yrrr.."];
const PAIL: Sprite = &["scccs", "sssss", ".sss."];
const CHAIR: Sprite = &["b....", "b....", "bBBBB", "b...b", "b...b"];
const PINATA: Sprite = &["..p..p.", "..yyyy.", "cccccc.", "pppppp.", "yyyyyy.", "c.c.c.."];
#[cfg(test)]
const SPRITES: &[Sprite] = &[PEEL, BANANA, GIFT, GIFT_LID, CAKE, CAKE_2, CAKE_1, CUP, DRAGON, PAIL, CHAIR, PINATA];

const BRIGHT: [u32; 6] = [RED, YELLOW, CYAN, PINK, VIOLET, ORANGE];
const HALO: u32 = 0xFFF5E6A8;

/// Where the `i`th of `n` stands when they line up this close, around `mid`.
fn slot(i: usize, n: usize, mid: f32, apart: f32) -> f32 {
    mid + (i as f32 - (n as f32 - 1.0) / 2.0) * apart
}

/// Which side of something in the middle to stand on, and how far back.
fn sides(idx: usize, n: usize) -> (f32, usize) {
    let left = n / 2;
    if idx < left { (-1.0, left - 1 - idx) } else { (1.0, idx - left) }
}

pub fn group(kind: Group, c: &Ctx, idx: usize, homes: &[f32]) -> Option<Pose> {
    let t = c.t;
    let (r, cell) = (c.r, c.cell);
    let n = homes.len();
    let first = idx == 0;
    let mut p = Pose::default();
    let other = homes.get(1 - idx.min(1)).copied().unwrap_or(c.home);
    let toward = (other - c.home).signum();
    let gap = (other - c.home).abs();
    let mean = homes.iter().sum::<f32>() / n as f32;
    let floor = c.ground;
    let last = homes[n - 1];
    let body = c.body | 0xFF00_0000;
    // How far to the middle, for a pair that should end up this far from it.
    let meet = |from_middle: f32| toward * (gap / 2.0 - from_middle);
    match kind {
        // ---- Pairs ----
        Group::Fencing => {
            let ready = held(t, 0.3, 1.0, 5.6, 6.6);
            let lunges = [(1.2, 0), (2.0, 1), (2.8, 0), (3.4, 1), (4.2, 0)];
            let mut reach = 0.0;
            for (at, who) in lunges {
                let go = held(t, at, at + 0.15, at + 0.25, at + 0.5);
                if who == idx {
                    reach = go.max(reach);
                } else if at < 4.0 {
                    p.dx -= toward * cell * 2.0 * go;
                }
                if first && at < 4.0 && (at + 0.12..at + 0.32).contains(&t) {
                    p.props.push(put(SPARK, mean, floor - r * 0.8, WHITE));
                }
            }
            p.dx += meet(r * 1.9) * ready + toward * r * 0.45 * reach;
            p.squash = -0.15 * reach;
            let touched = idx == 1 && t > 4.35;
            let hand = c.at(p.dx + toward * r * 0.8, r * 0.7);
            let len = r * (0.75 + 0.15 * reach);
            let lift = if touched { r * 0.8 } else { (t * 5.0 + idx as f32 * 2.0).sin() * cell * 1.5 };
            if ready > 0.5 && t < 5.8 {
                p.props.push(bar(hand, (hand.0 + toward * len, hand.1 - lift), STEEL));
                p.props.push(Prop::Dot { x: hand.0, y: hand.1, color: YELLOW, front: true });
            }
            if touched {
                p.dx -= toward * r * 0.8 * held(t, 4.35, 4.5, 5.4, 6.2);
                p.squash += thud(t, 4.35, 0.4);
                p.wide = t < 5.0;
                if t < 5.0 {
                    p.props.push(c.spr(STAR, p.dx, c.head() + cell).front().noflip());
                }
            }
            p.squash += 0.35 * held(t, 5.1, 5.35, 5.5, 5.8);
            p.gaze = Some((toward * 1.3, 0.0));
        }
        Group::Waltz => {
            let near = held(t, 0.3, 1.3, 6.8, 7.8);
            let beat = (t * 2.0 * PI / 2.4).sin();
            let dance = held(t, 1.2, 1.8, 6.0, 6.6);
            let twirl = seg(t, 3.7, 4.6);
            let dip = held(t, 5.1, 5.6, 6.2, 6.7);
            p.dx = meet(r * 1.15) * near + beat * r * 1.5 * dance * (1.0 - dip);
            p.lift = (t * 2.0 * PI / 1.2).sin().abs() * cell * dance * (1.0 - dip);
            if first {
                p.rot = Some(0.35 * dip);
                p.dx += toward * cell * dip;
                p.props.push(c.spr(BALL, p.dx - toward * r * 0.2, c.head() + p.lift).tint(RED).front().noflip());
                p.props.push(c.dot(p.dx - toward * (r * 0.2 + cell * 2.0), c.head() + p.lift, LEAF));
            } else {
                p.lift += hop(t, 3.7, 4.6, r * 0.5);
                p.rot = Some(twirl * 4.0 * PI - 0.9 * toward * dip);
                p.tri = (twirl > 0.0 && twirl < 1.0).then_some(0.2);
                p.squash = 0.35 * dip;
                p.dx -= toward * cell * 2.0 * dip;
            }
            p.p = Some(2.5);
            p.open = (dance > 0.5).then_some(0.5);
            p.gaze = Some((toward * 1.2, if dip > 0.5 && first { 0.6 } else { 0.0 }));
        }
        Group::TinCans => {
            let side = r * 1.4;
            let back = held(t, 0.2, 0.9, 6.0, 6.8);
            p.dx = -toward * cell * 2.0 * back;
            let says = [(1.2, 0), (3.2, 1)];
            if t > 0.5 && t < 6.6 {
                let (x, y) = c.at(p.dx + toward * side, r * 0.6);
                p.props.push(put(CUP, x, y, GREY));
            }
            if first && t > 0.8 && t < 6.4 {
                let (a, b) = (homes[0] - cell * 2.0 * back + side, homes[1] + cell * 2.0 * back - side);
                let mut prev = (a, floor - r * 0.9);
                for k in 1..=18 {
                    let u = k as f32 / 18.0;
                    let bump: f32 = says
                        .iter()
                        .map(|&(at, who)| {
                            let s = seg(t, at, at + 1.2);
                            let s = if who == 0 { s } else { 1.0 - s };
                            let live = t > at && t < at + 1.2;
                            if live { (-((u - s) * 9.0).powi(2)).exp() } else { 0.0 }
                        })
                        .sum();
                    let next = (lerp(a, b, u), floor - r * (0.9 + 0.6 * bump));
                    p.props.push(bar(prev, next, if bump > 0.3 { YELLOW } else { WHITE }));
                    prev = next;
                }
            }
            for (at, who) in says {
                if who == idx {
                    p.squash += thud(t, at, -0.25);
                } else {
                    // Got it.
                    let got = at + 1.2;
                    p.squash += thud(t, got, 0.2);
                    if (got..got + 0.7).contains(&t) {
                        p.props.push(c.spr(if at < 2.0 { QMARK } else { HEART }, p.dx - toward * r * 0.4, c.head() + cell).front().noflip());
                    }
                    if (at..got).contains(&t) {
                        p.open = Some(0.0);
                    }
                }
            }
            if t > 5.0 {
                p.open = Some(0.5);
                p.lift = hop(t, 5.1, 5.6, r * 0.5);
            }
            p.gaze = Some((toward * 1.3, 0.2));
        }
        Group::RockPaperScissors => {
            // 0 is rock, 1 paper, 2 scissors. First a tie, then one each way.
            let rounds: [(f32, [usize; 2], Option<usize>); 3] = [(0.2, [1, 1], None), (2.4, [0, 2], Some(0)), (4.6, [1, 0], Some(0))];
            p.dx = meet(r * 1.9) * held(t, 0.0, 0.6, 6.8, 7.6);
            for (at, shapes, won) in rounds {
                for k in 0..2 {
                    let a = at + 0.3 + k as f32 * 0.3;
                    p.lift += hop(t, a, a + 0.28, r * 0.45);
                    p.squash += thud(t, a + 0.28, 0.2);
                }
                let show = held(t, at + 0.85, at + 1.0, at + 1.9, at + 2.1);
                if show > 0.0 {
                    match shapes[idx] {
                        0 => p.p = Some(2.0 + 4.0 * show),
                        1 => p.squash += 0.65 * show,
                        _ => {
                            p.tri = Some(0.36 * show);
                            p.squash -= 0.1 * show;
                        }
                    }
                    p.wob = Some(0.05);
                    if t > at + 1.2 && t < at + 1.9 {
                        match won {
                            Some(w) if w == idx => {
                                p.props.push(c.spr(BIG_STAR, p.dx, c.head() + cell * 2.0).front().noflip());
                                p.open = Some(0.5);
                            }
                            Some(_) => p.open = Some(0.5),
                            None => p.wide = true,
                        }
                    }
                }
            }
            if idx == 1 {
                p.squash += 0.3 * held(t, 6.7, 6.9, 7.1, 7.4);
            } else {
                p.lift += hop(t, 6.7, 7.2, r * 0.7);
            }
            p.gaze = Some((toward * 1.3, 0.0));
        }
        Group::BananaPeel => {
            let drop = r * 2.2;
            let slip = 3.2;
            let thrown = seg(t, 1.7, 2.2);
            let peel = homes[0] + lerp(r, drop, thrown);
            if first {
                if t < 1.7 {
                    let bite = seg(t, 0.4, 1.5);
                    p.props.push(c.spr(if bite > 0.7 { PEEL } else { BANANA }, r * 1.1, r * 0.5).front().noflip());
                    p.squash = 0.1 * (t * 9.0).sin().abs() * held(t, 0.3, 0.5, 1.4, 1.6);
                } else if t < 6.9 {
                    // It slides off when it is stepped on.
                    let x = peel - r * 1.2 * smooth(seg(t, 5.2, 5.5));
                    p.props.push(put(PEEL, x, floor - hop(t, 1.7, 2.2, r * 0.8), GREY));
                }
                // Ha ha ha. Oh.
                let laugh = held(t, 3.7, 3.9, 4.4, 4.6);
                p.squash += 0.15 * (t * 18.0).sin() * laugh;
                p.dx = track(t, &[(4.6, 0.0), (5.2, r * 1.9), (5.5, r * 0.6), (6.2, r * 0.6), (7.2, 0.0)]);
                p.lift = steps(t, (4.7..5.2).contains(&t), cell) + hop(t, 5.2, 5.8, r * 1.4);
                p.rot = Some(-2.0 * PI * seg(t, 5.2, 5.8));
                p.squash += 0.8 * held(t, 5.8, 5.85, 6.2, 6.6);
                p.open = (laugh > 0.5 || (5.8..6.3).contains(&t)).then_some(if laugh > 0.5 { 0.5 } else { 0.0 });
                p.wide = (5.2..5.8).contains(&t);
            } else {
                let to = homes[0] + drop - c.home;
                p.dx = track(t, &[(2.3, 0.0), (slip, to), (slip + 0.7, to + r * 1.7), (4.6, to + r * 1.7), (5.6, 0.0)]);
                p.lift = steps(t, (2.4..slip).contains(&t) || (4.7..5.5).contains(&t), cell) + hop(t, slip, slip + 0.7, r * 1.6) + hop(t, 6.0, 6.5, r * 0.5);
                p.rot = Some(2.0 * PI * seg(t, slip, slip + 0.7));
                p.squash = 0.8 * held(t, slip + 0.7, slip + 0.75, 4.3, 4.7) + 0.15 * (t * 18.0).sin() * held(t, 5.9, 6.0, 6.6, 6.8);
                p.wide = (slip..slip + 0.7).contains(&t);
                p.open = if (slip + 0.7..4.4).contains(&t) { Some(0.0) } else if t > 5.9 { Some(0.5) } else { None };
                if (slip + 0.7..4.5).contains(&t) {
                    let a = t * 7.0;
                    p.props.push(c.spr(STAR, p.dx + a.cos() * r, r * 1.2 + a.sin() * cell).front().noflip());
                }
            }
            p.gaze = Some((toward * 1.3, 0.2));
        }
        Group::Present => {
            let give = smooth(seg(t, 0.5, 1.7));
            let open = 3.0;
            let x = lerp(homes[0] + r * 1.7, homes[1] - r * 1.8, give);
            if first {
                p.dx = r * 1.0 * held(t, 0.4, 1.6, 1.9, 2.6);
                p.lift = hop(t, 3.3, 3.8, r * 0.5);
                if t < 6.8 {
                    p.props.push(put(GIFT, x, floor, GREY));
                    let up = seg(t, open, open + 0.7);
                    if up < 1.0 {
                        p.props.push(put(GIFT_LID, x + up * r * 1.6, floor - cell * 4.0 - 4.0 * r * 0.9 * up * (1.0 - up) + cell * 4.0 * up * up, GREY));
                    }
                    for k in 0..3 {
                        let at = open + 0.15 + k as f32 * 0.25;
                        let u = seg(t, at, at + 2.6);
                        if u > 0.0 && u < 1.0 {
                            let side = k as f32 - 1.0;
                            let fx = x + side * u * r * 2.0 + (t * 3.0 + k as f32).sin() * cell * 2.0;
                            let fy = floor - cell * 4.0 - u * r * 1.6;
                            p.props.push(put(if (t * 8.0 + k as f32).fract() < 0.5 { FLY_OPEN } else { FLY_SHUT }, fx, fy, [PINK, CYAN, YELLOW][k]));
                        }
                    }
                }
            } else {
                p.squash = thud(t, 1.7, 0.15) - 0.15 * held(t, 2.4, 2.8, 2.9, 3.1);
                p.lift = hop(t, open, open + 0.5, r * 0.8);
                p.wide = t > open && t < open + 1.4;
            }
            // Over the box and into a hug.
            let hug = held(t, 4.6, 5.2, 5.9, 6.7);
            p.dx += meet(r * 0.98) * hug;
            p.lift += hop(t, 4.6, 5.2, r * 1.0) + hop(t, 6.0, 6.6, r * 0.6);
            p.squash -= 0.2 * hug;
            if first && hug > 0.9 {
                p.props.push(put(HEART, mean, floor - c.head() - cell, RED));
            }
            p.open = (hug > 0.6).then_some(0.0);
            p.gaze = Some((toward * 1.2, if t > open && t < 4.4 { -0.6 } else { 0.3 }));
        }
        Group::Chess => {
            let flip = 6.2;
            let moves = [(1.2, 0), (2.4, 1), (4.0, 0), (5.4, 1)];
            p.dx = meet(r * 2.4) * held(t, 0.2, 0.8, 7.8, 8.6);
            if first && t > 0.4 {
                let up = seg(t, flip, flip + 0.8);
                let tilt = if up > 0.0 { (up * 3.0 * PI).sin() } else { 0.0 };
                let high = cell * 4.0 * (1.0 - up * up) + 4.0 * r * 0.9 * up * (1.0 - up);
                let half = cell * 5.0;
                let sq = |k: usize| mean - half + (k as f32 + 0.5) * cell * 1.67;
                if t < 8.4 {
                    if up < 1.0 {
                        p.props.push(Prop::Line { a: (mean, floor), b: (mean, floor - cell * 3.0), color: BROWN, front: false });
                    }
                    for k in 0..6 {
                        let y = floor - high - tilt * (k as f32 - 2.5) * cell;
                        p.props.push(bar((sq(k) - cell * 0.5, y), (sq(k) + cell * 0.5, y), [TAN, BROWN][k % 2]));
                    }
                }
                for k in 0..4 {
                    let side = if k < 2 { 0 } else { 1 };
                    let start = if side == 0 { k as f32 } else { 5.0 - (k - 2) as f32 };
                    let dir = if side == 0 { 1.0 } else { -1.0 };
                    let moved: f32 = moves.iter().enumerate().filter(|(m, v)| v.1 == side && (m / 2 == k % 2)).map(|(_, v)| smooth(seg(t, v.0, v.0 + 0.3))).sum();
                    let sx = mean - half + (start + dir * moved * 0.6 + 0.5) * cell * 1.67;
                    let fly = seg(t, flip, flip + 0.9);
                    if fly < 1.0 {
                        let out = (k as f32 - 1.5) * r * 1.3 * fly;
                        let y = floor - cell * 5.0 * (1.0 - fly * fly) - 4.0 * r * 1.2 * fly * (1.0 - fly);
                        p.props.push(bar((sx + out, y), (sx + out, y - cell), if side == 0 { WHITE } else { VIOLET }));
                    }
                }
            }
            for (at, who) in moves {
                if who == idx {
                    let lean = held(t, at - 0.2, at, at + 0.3, at + 0.6);
                    p.dx += toward * r * 0.5 * lean;
                }
            }
            if !first && (2.9..3.8).contains(&t) || first && (4.5..5.3).contains(&t) {
                p.props.push(c.spr(DOTS, p.dx, c.head() + cell * 2.0).tint(WHITE).front().noflip());
                p.open = Some(0.5);
            }
            if !first {
                p.squash = thud(t, flip, -0.4) + 0.1 * (t * 25.0).sin() * held(t, 5.7, 5.9, 6.1, flip);
                p.lift = hop(t, flip - 0.1, flip + 0.4, r * 0.6);
                p.open = p.open.or((t > 5.7 && t < 6.8).then_some(0.5));
                p.squash += 0.3 * held(t, 7.0, 7.3, 7.7, 8.2);
            } else {
                p.wide = t > flip && t < flip + 1.2;
                p.lift = hop(t, flip + 0.1, flip + 0.5, r * 0.4);
            }
            p.gaze = Some((toward * 1.2, if t < flip { 0.6 } else { 0.0 }));
        }
        Group::Tandem => {
            let on = held(t, 0.4, 1.3, 6.8, 7.7);
            let ride = r * 2.4 * (2.0 * PI * seg(t, 1.5, 6.6)).sin();
            let seat = cell * 4.0;
            let pedal = t * 9.0 * held(t, 1.4, 1.9, 6.2, 6.7);
            p.dx = meet(r * 1.35) * on + ride;
            p.lift = seat * on + hop(t, 0.4, 1.3, r * 0.5) + hop(t, 6.8, 7.7, r * 0.5);
            p.squash = 0.07 * (t * 18.0).sin() * held(t, 1.6, 2.0, 6.0, 6.6);
            if first && on > 0.4 {
                let x = mean + ride;
                for side in [-1.0, 1.0] {
                    let hub = (x + side * r * 2.2, floor - cell * 2.0);
                    for k in 0..8 {
                        let a = k as f32 / 8.0 * 2.0 * PI;
                        p.props.push(Prop::Dot { x: hub.0 + a.cos() * cell * 2.0, y: hub.1 + a.sin() * cell * 2.0, color: STEEL, front: true });
                    }
                    let a = ride / (cell * 2.0);
                    p.props.push(bar(hub, (hub.0 + a.cos() * cell * 1.6, hub.1 + a.sin() * cell * 1.6), GREY));
                    let crank = (x + side * r * 1.0, floor - cell * 2.0);
                    p.props.push(bar(crank, (crank.0 + pedal.cos() * cell, crank.1 + pedal.sin() * cell), WHITE));
                }
                p.props.push(bar((x - r * 2.2, floor - cell * 3.0), (x + r * 2.2, floor - cell * 3.0), RED));
            }
            let v = (2.0 * PI * seg(t, 1.5, 6.6)).cos();
            p.gaze = Some((if on > 0.8 { v.signum() * 1.3 } else { toward * 1.2 }, 0.0));
            p.open = (2.4..6.4).contains(&t).then_some(0.5);
        }
        Group::SharedScarf => {
            let cold = held(t, 0.2, 0.8, 3.4, 4.0);
            let near = held(t, 2.2, 3.3, 6.4, 7.4);
            if first {
                for k in 0..8 {
                    let kf = k as f32;
                    let s = (t * 0.45 + kf * 0.137).fract();
                    if t > 0.1 && t < 7.2 {
                        let x = mean + (kf - 3.5) * r * 0.9 + (t * 1.5 + kf).sin() * cell * 2.0;
                        p.props.push(Prop::Dot { x, y: lerp(0.0, floor, s), color: WHITE, front: true });
                    }
                }
                p.dx = toward * (gap - r * 2.05) * near;
                p.lift = steps(t, near > 0.02 && near < 0.98, cell);
            } else {
                p.dx = (t * 44.0).sin() * cell * 0.5 * cold;
                p.squash = 0.12 * cold;
            }
            let wrapped = t > 3.6 && t < 6.5;
            if first || wrapped {
                for up in [0.0, cell] {
                    p.props.push(bar(c.at(p.dx - r * 0.95, r * 0.35 + up), c.at(p.dx + r * 0.95, r * 0.35 + up), if up == 0.0 { RED } else { PINK }));
                }
            }
            if first && !wrapped {
                // The end of it, blowing about.
                for k in 0..4 {
                    let x = p.dx - toward * (r + k as f32 * cell);
                    p.props.push(c.dot(x, r * 0.4 + (t * 6.0 - k as f32).sin() * cell, RED));
                }
            }
            if wrapped {
                p.squash += 0.08 * (t * 2.0).sin();
                p.open = Some(if t > 4.2 { 0.0 } else { 0.5 });
                if !first && t > 4.4 && t < 6.2 {
                    p.props.push(c.spr(HEART, -r, c.head() + cell + (t * 2.0).sin() * cell * 0.5).front().noflip());
                }
            }
            p.wide = !first && (3.2..3.7).contains(&t);
            p.gaze = Some((toward * 1.2, 0.0));
        }
        Group::Opposites => {
            // Pushed away, twice. One turns round, and then there is no escape.
            let apart = gap / 2.0;
            let want = track(t, &[(0.3, 0.0), (1.0, 0.45), (1.25, -0.25), (1.7, -0.25), (2.3, 0.5), (2.55, -0.35), (3.6, -0.35), (3.8, 1.0), (5.5, 1.0), (5.8, -0.3), (6.5, 0.0)]);
            p.dx = toward * (apart - r * 0.95) * want;
            let hum = held(t, 0.8, 1.0, 1.0, 1.1) + held(t, 2.0, 2.3, 2.3, 2.4) + held(t, 3.2, 3.6, 3.6, 3.8);
            p.dx += (t * 60.0).sin() * cell * 0.4 * hum;
            p.squash = thud(t, 3.8, -0.5) - 0.2 * held(t, 4.4, 4.7, 5.3, 5.5) + thud(t, 5.8, 0.3);
            if idx == 1 {
                p.lift = hop(t, 2.8, 3.3, r * 0.6);
                p.rot = Some(PI * 2.0 * smooth(seg(t, 2.8, 3.3)));
                p.p = Some(3.0);
            }
            if first && (3.8..4.2).contains(&t) {
                p.props.push(put(SPARK, mean, floor - c.head(), WHITE));
            }
            if first && hum > 0.3 && t < 3.0 {
                for up in [0.4, 0.8, 1.2] {
                    p.props.push(Prop::Dot { x: mean + (t * 40.0).sin() * cell, y: floor - r * up, color: CYAN, front: true });
                }
            }
            // Pull!
            p.dx += (t * 34.0).sin() * cell * 0.5 * held(t, 4.5, 4.8, 5.3, 5.5);
            p.open = if (4.4..5.5).contains(&t) { Some(0.0) } else { None };
            p.wide = (1.0..1.8).contains(&t) || (2.4..3.0).contains(&t) || (3.7..4.4).contains(&t) || t > 5.5 && t < 6.1;
            p.gaze = Some((toward * 1.3, 0.0));
        }
        Group::Sticky => {
            let keys = [(0.2, 0.0), (1.0, 1.0), (1.4, 1.0), (2.4, 0.25), (2.6, 0.25), (2.8, 1.0), (3.3, 1.0), (5.0, 0.1), (5.2, 0.1), (5.35, -0.15), (6.2, 0.0)];
            let apart = |t: f32| gap / 2.0 - (gap / 2.0 - r * 0.95) * track(t, &keys);
            p.dx = toward * (gap / 2.0 - apart(t));
            let pulling = held(t, 1.6, 2.2, 2.5, 2.7).max(held(t, 3.6, 4.4, 5.1, 5.2));
            p.dx += (t * 30.0).sin() * cell * 0.4 * pulling;
            p.squash = thud(t, 1.0, -0.3) + thud(t, 2.8, -0.5) + 0.15 * pulling + thud(t, 5.4, 0.4);
            if first && t > 1.2 && t < 5.2 {
                let (a, b) = (homes[0] + p.dx + r * 0.8, homes[1] - (gap / 2.0 - apart(t)) - r * 0.8);
                let wide = ((b - a) / (gap - r * 1.6)).clamp(0.0, 1.0);
                for (k, up) in [0.5, 0.9, 1.25].iter().enumerate() {
                    // They go one by one.
                    if k == 0 || t < 3.9 + k as f32 * 0.4 {
                        let mut prev = (a, floor - r * up);
                        for j in 1..=8 {
                            let u = j as f32 / 8.0;
                            let next = (lerp(a, b, u), floor - r * up + (PI * u).sin() * cell * 2.0 * (1.0 - wide));
                            p.props.push(bar(prev, next, body));
                            prev = next;
                        }
                    }
                }
            }
            if first {
                let since = t - 5.2;
                if (0.0..0.6).contains(&since) {
                    for k in 0..5 {
                        let x = mean + (k as f32 - 2.0) * (cell * 2.0 + since * r * 2.0);
                        p.props.push(Prop::Dot { x, y: floor - r * (0.6 + 2.4 * since) + since * since * r * 7.0, color: body, front: true });
                    }
                }
            }
            p.open = (pulling > 0.5).then_some(0.0);
            p.wide = (1.3..1.7).contains(&t) || (2.7..3.4).contains(&t);
            p.lift = hop(t, 5.5, 6.0, r * 0.4);
            p.gaze = Some((toward * 1.3, 0.0));
        }
        Group::SnackThief => {
            let cake = homes[0] + r * 2.4;
            let bites = [1.6, 3.4, 5.2];
            let eaten = bites.iter().filter(|b| t > **b).count();
            if first {
                if eaten < 3 {
                    // Each bite takes a slice off the thief's side.
                    p.props.push(put([CAKE, CAKE_2, CAKE_1][eaten], cake - cell * eaten as f32, floor, GREY));
                }
                let look: f32 = bites.iter().map(|b| held(t, b - 1.0, b - 0.8, b + 0.35, b + 0.5)).sum();
                p.gaze = Some((lerp(1.3, -1.3, look.min(1.0)), 0.1));
                if (2.3..2.9).contains(&t) || (4.1..4.6).contains(&t) || (5.8..7.0).contains(&t) {
                    p.props.push(c.spr(if t > 5.8 { EXCL } else { QMARK }, 0.0, c.head() + cell).front().noflip());
                }
                p.wide = t > 5.8 && t < 7.0;
                p.squash = thud(t, 5.8, -0.2);
            } else {
                let reach = cake + r * 1.5 - c.home;
                let sneak: f32 = bites.iter().map(|b| held(t, b - 0.7, b - 0.1, b + 0.1, b + 0.5)).sum();
                p.dx = reach * sneak;
                p.squash = 0.25 * held(sneak, 0.02, 0.2, 0.8, 0.98) + bites.iter().map(|b| thud(t, *b, 0.25)).sum::<f32>();
                let full = eaten as f32;
                p.scale = 1.0 + 0.08 * full * (1.0 - smooth(seg(t, 7.0, 7.7)));
                if sneak < 0.3 && (2.2..3.0).contains(&t) || (6.0..7.2).contains(&t) {
                    // Who, me?
                    p.props.push(c.spr(NOTE, r * 1.2, c.head() + (t * 2.0).fract() * cell * 2.0).tint(WHITE).front().noflip());
                    p.gaze = Some((1.2, -0.8));
                } else {
                    p.gaze = Some((-1.3, 0.2));
                }
                p.open = (t > 5.6 && t < 7.4).then_some(0.5);
            }
        }
        Group::TrustFall => {
            let falls = [1.8, 5.0];
            if first {
                // The one who falls, backwards, with its eyes shut.
                p.dx = r * 1.4 * held(t, 0.2, 0.9, 6.8, 7.6);
                for (k, at) in falls.iter().enumerate() {
                    let down = held(t, *at, at + 0.5, at + 1.0, at + 1.6);
                    p.rot = Some(p.rot.unwrap_or(0.0) + 1.2 * down);
                    p.dx += r * 0.8 * down;
                    p.squash += (if k == 0 { 0.65 } else { 0.1 }) * down;
                    p.lift += if k == 0 { 0.0 } else { r * 0.2 * down };
                    if (at - 0.6..at + 1.0).contains(&t) {
                        p.open = Some(0.0);
                    }
                }
                p.p = Some(2.6);
                if (2.3..3.0).contains(&t) {
                    p.props.push(c.spr(STAR, p.dx + r * 0.5, r * 1.3).front().noflip());
                }
                p.gaze = Some((if (3.2..4.0).contains(&t) || t > 6.6 { 1.4 } else { -1.2 }, 0.0));
            } else {
                let catch = held(t, 4.5, 5.0, 6.2, 7.0);
                p.dx = -r * 0.45 * catch;
                p.squash = 0.2 * held(t, 5.4, 5.5, 6.0, 6.4) + thud(t, 5.45, 0.2);
                // Oh, look!
                let fly = seg(t, 0.8, 3.0);
                if fly > 0.0 && fly < 1.0 {
                    let s = if (t * 8.0).fract() < 0.5 { FLY_OPEN } else { FLY_SHUT };
                    p.props.push(c.spr(s, r * (0.6 + 3.0 * fly), c.head() * 0.8 + (t * 5.0).sin() * cell * 2.0).tint(CYAN).front().noflip());
                }
                p.gaze = Some(if (0.9..2.3).contains(&t) { (1.4, -0.6) } else { (-1.3, 0.2) });
                p.wide = (2.3..3.6).contains(&t);
                p.open = (t > 5.6 && t < 7.2).then_some(0.5);
                if (5.6..6.6).contains(&t) {
                    p.props.push(c.spr(HEART, p.dx, c.head() + cell).front().noflip());
                }
            }
        }
        // ---- Groups ----
        Group::Cradle => {
            let in_line = held(t, 0.2, 1.0, 6.2, 7.0);
            let x = slot(idx, n, mean, r * 2.05);
            p.dx = (x - c.home) * in_line;
            p.lift = steps(t, in_line > 0.02 && in_line < 0.98, cell);
            let live = held(t, 1.2, 1.7, 5.4, 6.0);
            let s = ((t - 1.2) * 2.0 * PI / 1.5).sin();
            let out = if first { (-s).max(0.0) } else if idx == n - 1 { s.max(0.0) } else { 0.0 };
            let side = if first { -1.0 } else { 1.0 };
            p.dx += side * out * r * 2.2 * live;
            p.lift += out * out * r * 0.9 * live;
            p.rot = Some(-side * out * 0.5 * live);
            p.p = Some(2.3);
            let knock = (1.0 - (s.abs() * 5.0).min(1.0)) * live;
            p.squash = -0.2 * knock;
            if in_line > 0.95 {
                let top = c.at(x - c.home, floor);
                p.props.push(c.line((top.0, 0.0), c.at(p.dx, p.lift + r * 1.5), GREY));
            }
            p.wide = out > 0.4;
            p.open = (knock > 0.5).then_some(0.0);
            p.gaze = Some((if s > 0.0 { 1.2 } else { -1.2 }, 0.0));
        }
        Group::ShellSwap => {
            // There is one shell to spare, at the right. One by one, from the
            // right, everyone moves into the next one along, which is bigger.
            let spare = last + (homes[1] - homes[0]);
            let shell_x = |j: usize| if j < n { homes[j] } else { spare };
            let on = held(t, 0.1, 0.7, 7.8, 8.6);
            if first && on > 0.05 {
                for j in 0..=n {
                    let size = r * (1.25 + 0.2 * j as f32 / n as f32) * on;
                    let (x, y) = (shell_x(j), floor - size * 0.75);
                    p.props.push(Prop::Disk { x, y, r: size, flat: 0.85, color: [TAN, PINK][j % 2], front: false });
                    for k in 0..3 {
                        let a = PI * (0.25 + 0.25 * k as f32);
                        p.props.push(c.line((x, y - size * 0.1), (x + a.cos() * size * 0.8, y - a.sin() * size * 0.7), BROWN));
                    }
                }
            }
            let go = 1.6 + (n - 1 - idx) as f32 * 0.65;
            let u = smooth(seg(t, go, go + 0.6));
            let home_again = 6.4 + idx as f32 * 0.08;
            let back = smooth(seg(t, home_again, home_again + 0.9));
            p.dx = (shell_x(idx + 1) - c.home) * u * (1.0 - back);
            p.lift = hop(t, go, go + 0.6, r * 1.1) + hop(t, home_again, home_again + 0.9, r * 1.2);
            p.squash = thud(t, go + 0.6, 0.35) + thud(t, home_again + 0.9, 0.3) + 0.15 * held(t, 0.3, 0.8, go - 0.3, go);
            p.scale = 1.0 - 0.15 * held(t, 0.2, 0.8, go, go + 0.6);
            p.wide = (go - 0.4..go + 0.5).contains(&t);
            p.open = (go + 0.8..6.3).contains(&t).then_some(0.5);
            p.gaze = Some((if t < go + 0.6 { 1.3 } else if t > 6.2 { -1.0 } else { 0.0 }, 0.2));
        }
        Group::DragonDance => {
            let on = held(t, 0.3, 1.2, 7.8, 8.6);
            let apart = r * 3.6;
            let sway = (t * 2.0 * PI / 3.6).sin() * r * 1.0 * on;
            let up = |i: usize| (0.5 + 0.5 * (t * 4.2 + (n - i) as f32 * -1.1).sin()) * r * 0.75 * on;
            let x = |i: usize| lerp(homes[i], slot(i, n, mean, apart), on) + sway;
            p.dx = x(idx) - c.home;
            p.lift = up(idx);
            if on > 0.6 {
                if idx + 1 < n {
                    // Its share of the cloth, up to the next one.
                    let (a, b) = ((x(idx), floor - up(idx) - r * 1.75), (x(idx + 1), floor - up(idx + 1) - r * 1.75));
                    for k in 0..4 {
                        let off = k as f32 * cell;
                        p.props.push(bar((a.0, a.1 + off), (b.0, b.1 + off), [YELLOW, RED, RED, ORANGE][k]));
                    }
                    let m = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                    p.props.push(bar((m.0, m.1 - cell * 2.0), (m.0, m.1), YELLOW));
                } else {
                    let (hx, hy) = c.at(p.dx + r * 0.9, p.lift + r * 0.75);
                    p.props.push(put(DRAGON, hx, hy, GREY));
                    let chase = c.at(p.dx + r * 3.1, p.lift * 0.7 + r * (0.9 + 0.25 * (t * 5.0).sin()));
                    p.props.push(Prop::Disk { x: chase.0, y: chase.1, r: cell * 1.5, flat: 1.0, color: CYAN, front: true });
                }
                if first {
                    p.props.push(bar(c.at(p.dx, p.lift + r * 1.7), c.at(p.dx - r * 1.4, p.lift + r * (1.3 + 0.3 * (t * 8.0).sin())), YELLOW));
                }
            }
            p.squash = 0.12 * (t * 8.4 + idx as f32).sin() * on;
            p.gaze = Some((1.2, 0.0));
            p.open = (on > 0.8).then_some(0.5);
        }
        Group::Rowing => {
            let on = held(t, 0.3, 1.3, 6.6, 7.6);
            let apart = r * 2.5;
            let stroke = t * 2.0 * PI / 1.3;
            let row = held(t, 1.6, 2.0, 6.0, 6.5);
            let drift = r * 1.2 * (seg(t, 1.6, 6.4) * 2.0 * PI).sin() + stroke.sin() * cell * 0.8 * row;
            p.dx = (slot(idx, n, mean, apart) - c.home) * on + drift;
            p.lift = cell * on + hop(t, 0.3, 1.3, r * 0.5) + hop(t, 6.6, 7.6, r * 0.5);
            p.rot = Some(-0.3 * stroke.sin() * row);
            p.p = Some(2.5);
            p.squash = 0.15 * stroke.cos() * row;
            if on > 0.8 {
                let grip = c.at(p.dx + stroke.cos() * cell * 2.0 * row, r * 0.9);
                let blade = c.at(p.dx - stroke.cos() * r * 0.8 * row - cell, -cell * 0.5 + (stroke.sin().max(0.0)) * cell * 2.0);
                p.props.push(bar(grip, blade, BROWN));
                p.props.push(Prop::Dot { x: blade.0, y: blade.1, color: TAN, front: true });
            }
            if first && on > 0.5 {
                let half = (n as f32 - 1.0) / 2.0 * apart + r * 1.4;
                let x = mean + drift;
                for k in 0..3 {
                    let k = k as f32;
                    let w = half + k * cell * 1.2;
                    p.props.push(bar((x - w, floor - k * cell), (x + w, floor - k * cell), if k == 1.0 { YELLOW } else { RED }));
                }
                for side in [-1.0, 1.0] {
                    let w = half + cell * 2.4;
                    p.props.push(bar((x + side * w, floor - cell * 2.0), (x + side * (w + cell * 2.0), floor - cell * 4.0), RED));
                }
                for k in 0..10 {
                    let s = (k as f32 / 10.0 + t * 0.2).fract();
                    p.props.push(Prop::Dot { x: lerp(x - half - r, x + half + r, s), y: floor + cell * 0.5 - (t * 5.0 + k as f32).sin() * cell * 0.5, color: CYAN, front: true });
                }
            }
            p.open = (stroke.cos() > 0.3 && row > 0.5).then_some(0.5);
            p.gaze = Some((1.0, 0.0));
        }
        Group::Huddle => {
            let close = r * 1.85;
            let in_tight = held(t, 0.4, 1.4, 7.4, 8.3);
            // The one on the cold end goes over everybody to the far end, they
            // all shuffle along, and later it goes back.
            let over = track(t, &[(2.6, 0.0), (3.8, 1.0), (5.8, 1.0), (7.0, 0.0)]);
            let shuffle = held(t, 3.0, 3.8, 5.8, 6.6);
            let place = if first { over * (n as f32 - 1.0) } else { idx as f32 - shuffle };
            let x = mean + (place - (n as f32 - 1.0) / 2.0) * close;
            p.dx = (x - c.home) * in_tight;
            if first {
                let air = (PI * over).sin();
                p.lift = air * r * 2.1;
                p.squash = thud(t, 3.8, 0.4) + thud(t, 7.0, 0.4) - 0.15 * air;
                p.wide = air > 0.3;
            } else {
                p.squash = 0.12 * held(t, 3.1, 3.3, 3.5, 3.8);
            }
            p.lift += steps(t, in_tight > 0.02 && in_tight < 0.98, cell);
            let shiver = in_tight * if first && over < 0.1 { 0.6 } else { 0.25 };
            p.dx += (t * 42.0 + idx as f32).sin() * cell * shiver;
            if !p.wide {
                p.open = (in_tight > 0.9).then_some(if first && over < 0.1 { 1.0 } else { 0.5 });
            }
            if first && t < 8.0 {
                for k in 0..12 {
                    let kf = k as f32;
                    let s = (t * 0.6 + kf * 0.0833).fract();
                    let x = mean + (kf - 5.5) * r * 0.9 + s * r * 1.2;
                    p.props.push(Prop::Dot { x, y: lerp(0.0, floor, (s + kf * 0.37).fract()), color: WHITE, front: true });
                }
            }
            p.gaze = Some((if first && over < 0.1 { 1.3 } else { 0.0 }, 0.0));
        }
        Group::Blink => {
            // Everyone to their own beat, until they find the same one.
            let together = smooth(seg(t, 1.5, 4.6));
            let own = c.rnd(idx as f32 * 3.1 + 1.0) * (1.0 - together);
            let beat = (t / 0.9 + own).fract();
            let glow = (1.0 - beat * 2.2).max(0.0) * held(t, 0.2, 0.6, 6.8, 7.3);
            if glow > 0.05 {
                let size = r * (1.15 + 0.3 * glow);
                let (x, y) = c.at(0.0, size - cell);
                p.props.push(Prop::Disk { x, y, r: size, flat: 1.0, color: if glow > 0.5 { HALO } else { 0xFF6B6330 }, front: false });
            }
            p.scale = 1.0 + 0.06 * glow;
            p.wob = Some(0.1);
            p.open = if together >= 1.0 { Some(0.5) } else { None };
            p.wide = (4.4..5.0).contains(&t);
            p.gaze = Some((if together < 1.0 { (t * 1.3 + idx as f32 * 2.0).sin() * 1.3 } else { 0.0 }, 0.0));
        }
        Group::Maypole => {
            let (side, j) = sides(idx, n);
            let on = held(t, 0.3, 1.4, 7.8, 8.7);
            let wind = seg(t, 1.6, 7.0);
            let step = 0.5 + 0.5 * (t * 2.0 * PI / 1.8 + if idx % 2 == 0 { 0.0 } else { PI }).sin();
            let dance = held(t, 1.4, 1.9, 7.0, 7.6);
            let spot = mean + side * (r * (2.1 + 3.0 * j as f32) + r * 0.7 * step * dance);
            p.dx = (spot - c.home) * on;
            p.lift = (t * 2.0 * PI / 0.9).sin().abs() * cell * 2.0 * dance;
            let top = floor - cell * 13.0;
            if first && on > 0.3 {
                p.props.push(Prop::Line { a: (mean, floor), b: (mean, top), color: WHITE, front: false });
                // The ribbons, winding down the pole.
                let rows = (wind * 9.0) as usize;
                for k in 0..rows {
                    let y = top + (k as f32 + 1.0) * cell;
                    p.props.push(bar((mean - cell * 0.5, y), (mean + cell * 0.5, y), BRIGHT[k % n.min(6)]));
                }
                p.props.push(Prop::Disk { x: mean, y: top, r: cell * 1.3, flat: 1.0, color: YELLOW, front: true });
            }
            if on > 0.7 {
                let from = (mean, top + wind * 9.0 * cell);
                p.props.push(bar(from, c.at(p.dx - side * r * 0.4, p.lift + r * 1.5), BRIGHT[idx % 6]));
            }
            p.open = (dance > 0.5).then_some(0.5);
            p.gaze = Some((-side * 1.2, -0.3));
        }
        Group::Brigade => {
            let fire = last + r * 3.4;
            let pass = 1.5 / (n as f32 - 1.0);
            let starts = [0.8, 2.6, 4.4];
            let splash = |k: usize| starts[k] + pass * (n as f32 - 1.0) + 0.5;
            let hits = (0..3).filter(|k| t > splash(*k)).count();
            if first {
                if t > 0.1 && hits < 3 {
                    let frames = [FIRE_A, FIRE_B, FIRE_C];
                    for k in 0..3 - hits {
                        let x = fire + (k as f32 - (2 - hits) as f32 / 2.0) * cell * 3.0;
                        p.props.push(put(frames[((t * 8.0) as usize + k) % 3], x, floor, GREY));
                    }
                }
                for (k, &start) in starts.iter().enumerate() {
                    let along = (t - start) / pass;
                    if along >= 0.0 && t < splash(k) - 0.4 {
                        // From hand to hand.
                        let i = (along as usize).min(n - 2);
                        let u = smooth((along - i as f32).clamp(0.0, 1.0));
                        let x = lerp(homes[i] + r * 0.9, homes[i + 1] - r * 0.2 + r * 1.1 * (i + 2 == n) as u8 as f32, u);
                        p.props.push(put(PAIL, x, floor - r * 0.5 - 4.0 * cell * 2.0 * u * (1.0 - u), GREY));
                    }
                    let wet = seg(t, splash(k) - 0.4, splash(k));
                    if wet > 0.0 && wet < 1.0 {
                        for j in 0..5 {
                            let v = (wet - j as f32 * 0.06).max(0.0);
                            p.props.push(Prop::Dot { x: lerp(last + r, fire, v), y: floor - r * 0.9 - 4.0 * r * 0.7 * v * (1.0 - v) + (j as f32 - 2.0) * cell * 0.7, color: CYAN, front: true });
                        }
                    }
                    let steam = seg(t, splash(k), splash(k) + 0.8);
                    if steam > 0.0 && steam < 1.0 {
                        p.props.push(put(PUFF, fire, floor - cell * 3.0 - steam * r, GREY));
                    }
                }
            }
            for start in starts {
                let here = start + pass * idx as f32;
                let lean = held(t, here - 0.2, here, here + 0.1, here + 0.35);
                p.squash += 0.12 * lean;
                p.dx += r * 0.3 * held(t, here, here + 0.2, here + 0.25, here + 0.5);
                if idx == n - 1 {
                    p.dx += r * 0.4 * held(t, here + 0.1, here + 0.3, here + 0.35, here + 0.6);
                }
            }
            p.lift = hop(t, 6.9 + idx as f32 * 0.06, 7.4 + idx as f32 * 0.06, r * 0.8);
            p.open = (t > splash(2)).then_some(0.5);
            p.wide = t < 0.8;
            p.gaze = Some((1.3, 0.2));
        }
        Group::Parachute => {
            let on = held(t, 0.3, 1.0, 7.0, 7.6);
            let puff = 0.5 - 0.5 * (t * 2.0 * PI / 1.5).cos();
            let puff = puff * held(t, 0.9, 1.4, 6.6, 7.1);
            let hands = floor - r * (1.95 + 0.25 * puff);
            p.squash = -0.2 * puff;
            if first && on > 0.2 {
                let (a, b) = (homes[0] - r * 0.6, last + r * 0.6);
                let (a, b) = (lerp(mean, a, on), lerp(mean, b, on));
                let at = |u: f32| (lerp(a, b, u), hands + (PI * u).sin() * cell * (0.5 - 3.0 * puff));
                let parts = 4 * n;
                for k in 0..parts {
                    let (from, to) = (at(k as f32 / parts as f32), at((k as f32 + 1.0) / parts as f32));
                    for j in 0..2 {
                        let j = j as f32 * cell;
                        p.props.push(bar((from.0, from.1 + j), (to.0, to.1 + j), BRIGHT[(k / 2) % 6]));
                    }
                }
                if t > 1.2 && t < 6.9 {
                    let roll = 0.5 + 0.22 * (t * 1.9).sin();
                    let (x, y) = at(roll);
                    p.props.push(put(BALL, x, y - cell - (t * 2.0 * PI / 1.5 - 1.2).sin().max(0.0) * cell * 4.0, WHITE));
                }
            }
            p.gaze = Some((((mean - c.home) / (r * 4.0)).clamp(-1.2, 1.2), -1.0));
            p.open = (puff > 0.6).then_some(0.5);
        }
        Group::RedLight => {
            // The one at the right has its back to them, most of the time.
            let looks = [(2.0, 3.2), (4.6, 5.8)];
            let looking = looks.iter().any(|l| t > l.0 && t < l.1);
            let end = 7.0;
            if idx == n - 1 {
                p.gaze = Some((if looking || (end - 0.1..8.2).contains(&t) { -1.4 } else { 1.4 }, 0.0));
                p.squash = looks.iter().map(|l| thud(t, l.0, 0.3)).sum::<f32>() + thud(t, end, -0.4);
                p.lift = hop(t, end, end + 0.5, r * 0.8);
                p.wide = looking || (end..8.0).contains(&t);
                if looking {
                    p.props.push(c.spr(EXCL, -r * 0.4, c.head() + cell).front().noflip());
                }
            } else {
                let caught = idx == 0;
                let tagger = idx + 2 == n;
                let room = (last - homes[n - 2] - r * 2.0).min(r * 3.0);
                let mut keys = vec![(0.6, 0.0), (1.9, 0.35), (3.3, 0.35), (4.5, 0.7), (5.9, 0.7)];
                if caught {
                    keys.truncate(3);
                    keys.extend([(3.6, 0.35), (4.5, 0.0)]);
                } else if tagger {
                    keys.extend([(end, 1.0), (7.5, 1.0), (8.6, 0.0)]);
                } else {
                    keys.extend([(6.8, 0.85), (7.5, 0.85), (8.6, 0.0)]);
                }
                p.dx = room * track(t, &keys);
                let moving = !looking && ((0.6..1.9).contains(&t) || (!caught && ((3.3..4.5).contains(&t) || (5.9..end).contains(&t) || (7.5..8.5).contains(&t))) || caught && (3.6..4.5).contains(&t));
                p.lift = steps(t + idx as f32 * 0.1, moving, cell);
                p.squash = if moving && !caught { 0.12 } else { 0.0 };
                if looking {
                    // As still as anything. Except for one of them.
                    p.wob = Some(0.0);
                    p.p = Some(3.0);
                    p.wide = true;
                    if caught && t < 3.2 {
                        p.rot = Some((t * 13.0).sin() * 0.3);
                        p.dx += (t * 13.0).sin() * cell;
                    }
                }
                if caught && t > 3.4 && t < 6.6 {
                    p.open = Some(0.5);
                }
                if tagger && (end - 0.1..end + 0.6).contains(&t) {
                    p.props.push(c.spr(SPARK, p.dx + r, c.head()).front().noflip());
                }
                p.gaze = Some((1.3, 0.0));
            }
        }
        Group::Whispers => {
            // It starts as a heart. It does not stay one.
            let step = 4.6 / (n as f32 - 1.0);
            let hears = 0.6 + (idx as f32 - 1.0) * step;
            let says = 0.6 + idx as f32 * step;
            let thinks = [HEART, APPLE, STAR, NOTE, BULB][idx.min(4)];
            let thinks = if idx == n - 1 { FISH } else { thinks };
            if idx + 1 < n {
                let lean = held(t, says, says + 0.3, says + step * 0.6, says + step * 0.6 + 0.3);
                p.dx = r * 1.3 * lean;
                p.squash = -0.08 * lean + 0.05 * (t * 24.0).sin() * lean;
                p.rot = Some(0.3 * lean);
                p.p = Some(2.4);
                if lean > 0.8 && (t * 6.0).fract() < 0.6 {
                    p.props.push(c.dot(p.dx + r * 1.3, r * 1.2, WHITE));
                    p.props.push(c.dot(p.dx + r * 1.5, r * 1.5, GREY));
                }
                p.gaze = Some((1.4, 0.0));
            }
            if idx > 0 && t > hears && t < hears + step * 0.9 {
                p.gaze = Some((-1.3, 0.0));
                p.open = Some(0.5);
            }
            let got = if first { 0.2 } else { hears + step * 0.6 };
            if t > got && t < got + 1.3 || idx == n - 1 && (got..7.2).contains(&t) {
                p.props.push(put(thinks, c.home + p.dx, floor - c.head() - cell * 1.5, if idx == n - 1 { ORANGE } else { YELLOW }));
            }
            // What?
            let end = 0.6 + (n as f32 - 2.0) * step + step * 0.6;
            let laugh = held(t, end + 0.8, end + 1.0, 7.4, 7.7);
            p.lift = hop(t, end + 0.4, end + 0.9, r * 0.5);
            p.squash += 0.12 * (t * 17.0 + idx as f32).sin() * laugh;
            p.wide = (end + 0.3..end + 0.8).contains(&t);
            if laugh > 0.5 {
                p.open = Some(0.5);
                p.gaze = Some((if idx == n - 1 { -1.0 } else { 1.3 }, -0.2));
            }
        }
        Group::Chairs => {
            let stop = 4.0;
            let out = n / 2;
            let chair = |k: usize| (homes[k] + homes[k + 1]) / 2.0;
            if first && t > 0.2 && t < 8.6 {
                for k in 0..n - 1 {
                    p.props.push(Prop::Spr { s: CHAIR, x: chair(k), y: floor, flip: k % 2 == 1, tint: GREY, front: false });
                }
            }
            let music = held(t, 0.4, 0.8, stop - 0.1, stop);
            let beat = t / 0.45;
            p.dx = (beat * PI).sin() * cell * 2.0 * music;
            p.lift = (beat * PI).sin().abs() * cell * 2.5 * music;
            if music > 0.5 && (beat as usize) % n == idx {
                p.props.push(c.spr(NOTE, p.dx, c.head() + cell * 2.0 + beat.fract() * cell * 2.0).tint(BRIGHT[idx % 6]).front().noflip());
            }
            let late = 0.05 * idx as f32;
            if idx == out {
                // Too late: that one is taken.
                let to = chair(idx - 1) - c.home;
                p.dx += to * 0.2 * held(t, stop, stop + 0.4, 5.0, 5.8);
                p.squash = 0.4 * held(t, 5.2, 5.7, 7.2, 7.9);
                p.wide = (stop..5.2).contains(&t);
                p.open = (5.2..7.6).contains(&t).then_some(0.5);
                p.gaze = Some((if t > 5.4 { 0.0 } else { (t * 9.0).sin().signum() * 1.3 }, if t > 5.4 { 0.8 } else { 0.0 }));
            } else {
                let seat = if idx < out { idx } else { idx - 1 };
                let sit = held(t, stop + late, stop + 0.5 + late, 7.4, 8.4);
                p.dx += (chair(seat) - c.home) * sit;
                p.lift += cell * 3.0 * sit + hop(t, stop + late, stop + 0.5 + late, r * 0.7) + hop(t, 7.4, 8.4, r * 0.5);
                p.squash = thud(t, stop + 0.5 + late, 0.4) + 0.08 * (t * 12.0).sin() * held(t, 5.0, 5.2, 6.8, 7.2);
                p.open = (4.9..7.4).contains(&t).then_some(0.5);
                p.gaze = Some((((homes[out] - c.home) / (r * 4.0)).clamp(-1.3, 1.3), 0.2));
            }
        }
        Group::MovieNight => {
            let screen = last + r * 4.0;
            let scare = 5.0;
            let on = t > 0.5 && t < 8.0;
            if first && t > 0.2 && t < 8.3 {
                let (w, h) = (cell * 5.0, cell * 9.0);
                let frame = (t * 2.5).floor();
                let light = if !on { 0xFF3A3644 } else if (scare - 0.1..scare + 0.6).contains(&t) { RED } else { [CYAN, HALO, BLUE, LEAF][(c.rnd(frame) * 4.0) as usize % 4] };
                for k in 0..9 {
                    let y = floor - cell * 3.0 - k as f32 * cell;
                    p.props.push(Prop::Line { a: (screen - w, y), b: (screen + w, y), color: light, front: false });
                }
                for side in [-1.0, 1.0] {
                    p.props.push(Prop::Line { a: (screen + side * w, floor), b: (screen + side * w, floor - cell * 3.0 - h), color: GREY, front: true });
                }
                if on {
                    let x = screen + (t * 1.7).sin() * cell * 3.0;
                    let tall = if light == RED { 6.0 } else { 3.0 };
                    p.props.push(bar((x, floor - cell * 4.0), (x, floor - cell * (4.0 + tall)), INK));
                }
            }
            // Popcorn, one piece at a time, then all of it at once.
            let mine = (t * 0.9 + idx as f32 * 0.37).fract();
            if t > 1.0 && t < scare - 0.2 && mine < 0.4 {
                let u = mine / 0.4;
                p.props.push(c.dot(lerp(r * 1.2, r * 0.7, u), lerp(r * 0.2, r * 0.8, u) + cell * 4.0 * u * (1.0 - u), HALO));
            }
            let since = t - scare;
            if (0.0..0.9).contains(&since) {
                for k in 0..5 {
                    let a = PI * (0.15 + 0.17 * k as f32);
                    let up = r * 1.0 + a.sin() * r * 3.2 * since - since * since * r * 4.0;
                    p.props.push(c.dot(a.cos() * r * 1.8 * since, up.max(0.0), HALO));
                }
            }
            p.lift = hop(t, scare, scare + 0.5, r * 1.1);
            p.squash = 0.18 * held(t, 0.4, 1.0, scare - 0.1, scare) + thud(t, scare + 0.5, 0.4);
            p.dx = -cell * 3.0 * held(t, scare, scare + 0.3, 6.0, 7.0);
            p.wide = (scare - 0.4..6.4).contains(&t);
            p.open = (t > 6.6).then_some(0.5);
            p.gaze = Some((1.3, -0.2));
        }
        Group::Limbo => {
            // The pole comes to them, twice, lower the second time.
            let (a, b) = (homes[0] - r * 2.6, last + r * 2.6);
            let runs = [(0.6, 3.8, a, b, 1.35), (4.6, 7.8, b, a, 0.85)];
            let last_one = 0;
            for (k, &(from, to, x0, x1, high)) in runs.iter().enumerate() {
                let x = lerp(x0, x1, seg(t, from, to));
                let near = (1.0 - ((x - c.home).abs() / (r * 1.9)).min(1.0)) * (t > from && t < to) as u8 as f32;
                let duck = smooth((near * 2.2).min(1.0));
                let bonk = k == 1 && idx == last_one;
                if bonk {
                    let hit = from + (to - from) * (c.home + r * 1.0 - x0) / (x1 - x0);
                    p.squash += thud(t, hit, 0.8);
                    p.dx -= r * 0.5 * held(t, hit, hit + 0.15, hit + 0.5, hit + 0.9);
                    p.wide = (hit - 0.5..hit).contains(&t);
                    if t > hit && t < hit + 0.9 {
                        p.open = Some(0.0);
                        let s = t * 8.0;
                        p.props.push(c.spr(STAR, p.dx + s.cos() * r * 0.8, c.head() * 0.9 + s.sin() * cell).front().noflip());
                    }
                } else {
                    p.squash += duck * if high > 1.0 { 0.55 } else { 0.95 };
                    p.open = if duck > 0.5 { Some(0.5) } else { p.open };
                }
                if first && t > from - 0.4 && t < to + 0.2 {
                    let y = floor - r * high;
                    for side in [-1.0, 1.0] {
                        p.props.push(Prop::Line { a: (x + side * r * 1.3, floor), b: (x + side * r * 1.3, floor - r * 1.7), color: GREY, front: false });
                    }
                    for j in 0..4 {
                        let j = j as f32;
                        let w = r * 0.65;
                        p.props.push(bar((x - r * 1.3 + j * w, y), (x - r * 1.3 + (j + 1.0) * w, y), if j as usize % 2 == 0 { ORANGE } else { YELLOW }));
                    }
                }
            }
            p.lift = hop(t, 8.0 + 0.05 * idx as f32, 8.5 + 0.05 * idx as f32, r * 0.7);
            let pole = if t < 4.2 { lerp(a, b, seg(t, 0.6, 3.8)) } else { lerp(b, a, seg(t, 4.6, 7.8)) };
            p.gaze = Some((((pole - c.home) / (r * 2.0)).clamp(-1.3, 1.3), -0.2));
        }
        Group::Pinata => {
            let (side, j) = sides(idx, n);
            let on = held(t, 0.3, 1.3, 7.8, 8.7);
            let spot = mean + side * r * (2.7 + 2.3 * j as f32);
            p.dx = (spot - c.home) * on;
            p.lift = steps(t, on > 0.02 && on < 0.98, cell);
            let swings = [(1.8, -1.0, false), (3.2, 1.0, true), (4.6, -1.0, true)];
            let burst = 4.85;
            let mut sway = 0.0;
            for (at, who, hit) in swings {
                if hit && t > at + 0.25 && t < burst {
                    let age = t - at - 0.25;
                    sway -= who * (age * 7.0).sin() * (-age * 1.6).exp() * r * 0.6;
                }
                if j == 0 && side == who {
                    let up = held(t, at - 0.5, at - 0.1, at, at + 0.2);
                    let go = held(t, at, at + 0.25, at + 0.5, at + 0.9);
                    if (at - 0.6..at + 0.9).contains(&t) {
                        p.open = Some(0.0);
                        let angle = lerp(0.9, lerp(-0.6, 1.5, go), up.max(go));
                        let hand = c.at(p.dx - side * r * 0.7, r * 0.9);
                        p.props.push(bar(hand, (hand.0 - side * angle.sin() * r * 1.1, hand.1 - angle.cos() * r * 0.8), BROWN));
                    }
                    p.dx -= side * r * 0.3 * go;
                    if !hit {
                        // Nothing there.
                        p.rot = Some(-side * 2.0 * PI * smooth(seg(t, at + 0.2, at + 0.8)));
                        p.p = Some(2.4);
                    }
                }
            }
            if first && t > 0.6 {
                let x = mean + sway;
                let y = floor - r * 0.55;
                if t < burst {
                    p.props.push(Prop::Line { a: (mean, 0.0), b: (x, y - cell * 5.0), color: GREY, front: false });
                    p.props.push(put(PINATA, x, y, GREY));
                } else if t < 7.6 {
                    if t < burst + 0.3 {
                        p.props.push(put(BIG_STAR, mean, floor - r, YELLOW));
                    }
                    for k in 0..14 {
                        let kf = k as f32;
                        let u = seg(t, burst, burst + 0.6 + 0.3 * c.rnd(kf));
                        let out = (c.rnd(kf + 20.0) * 2.0 - 1.0) * r * 2.6;
                        let up = (1.0 - u * u) * r + 4.0 * r * 0.8 * u * (1.0 - u);
                        if t < 6.2 + kf * 0.1 {
                            p.props.push(Prop::Dot { x: mean + out * u, y: floor - up - cell * 0.5, color: BRIGHT[k % 6], front: true });
                        }
                    }
                }
            }
            for at in [5.0, 5.6] {
                let at = at + 0.07 * idx as f32;
                p.lift += hop(t, at, at + 0.5, r * 0.8);
                p.squash += thud(t, at + 0.5, 0.2);
            }
            p.wide = (burst..5.8).contains(&t);
            p.open = p.open.or((6.2..7.6).contains(&t).then_some(0.5));
            p.gaze = Some((-side * 1.3, if t > burst { 0.4 } else { -0.2 }));
        }
        Group::Blanket => {
            let apart = lerp(r * 2.2, r * 1.85, smooth(seg(t, 5.4, 6.1)));
            let on = held(t, 0.2, 1.1, 7.6, 8.5);
            p.dx = (slot(idx, n, mean, apart) - c.home) * on;
            p.lift = steps(t, on > 0.02 && on < 0.98, cell);
            // To the left, to the right, and then enough for everyone.
            let pull = track(t, &[(2.0, 0.0), (2.4, -1.0), (3.5, -1.0), (3.9, 1.0), (5.2, 1.0), (5.9, 0.0)]);
            let half = (n as f32 - 1.0) / 2.0 * apart + r * 0.9;
            let shift = pull * r * 1.8;
            let up = held(t, 1.0, 1.6, 7.0, 7.6);
            if first && up > 0.1 {
                for k in 0..5 {
                    if k as f32 <= up * 4.0 {
                        let y = floor - k as f32 * cell;
                        let (a, b) = (mean - half + shift, mean + half + shift);
                        p.props.push(bar((a, y), (b, y), if k == 4 { WHITE } else if k % 2 == 0 { BLUE } else { VIOLET }));
                    }
                }
            }
            let bare = (first && pull > 0.5) || (idx == n - 1 && pull < -0.5);
            let pulling = (first && (2.0..2.5).contains(&t)) || (idx == n - 1 && (3.4..4.0).contains(&t));
            p.squash = 0.3 * on + 0.06 * (t * 1.9 + idx as f32).sin() * on;
            if bare {
                p.dx += (t * 44.0).sin() * cell * 0.5;
                p.wide = true;
                p.squash -= 0.15;
            } else {
                p.open = (on > 0.8 && !pulling && t < 7.4).then_some(0.0);
            }
            if idx == n / 2 && !bare && t > 1.4 && t < 7.0 {
                let age = ((t - 1.4) / 1.3).fract();
                p.props.push(c.spr(ZED, r * 0.5 + age * cell * 2.0, c.head() * 0.85 + age * r * 0.5).front().noflip());
            }
            p.gaze = Some((if first { 1.0 } else { -1.0 }, 0.2));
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
    fn nobody_stands_in_the_middle_of_things() {
        for n in 2..=6 {
            let places: Vec<(f32, usize)> = (0..n).map(|i| sides(i, n)).collect();
            assert!(places.iter().any(|p| *p == (-1.0, 0)) && places.iter().any(|p| *p == (1.0, 0)), "{places:?}");
            // Still in order from left to right.
            assert!(places.windows(2).all(|w| w[0].0 * (1.0 + w[0].1 as f32) < w[1].0 * (1.0 + w[1].1 as f32)), "{places:?}");
        }
    }
}
