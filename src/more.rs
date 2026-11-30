//! The second batch of activities: longer stories, props with moving parts,
//! and blob-only tricks that use extra balls in the blob's own field
//! (splitting in two, reaching out a pseudopod, a tiny blob from a hat).
//! Same rules as `activities`: pure functions of time, starting and ending at
//! home, at rest.

use crate::activities::*;
use std::f32::consts::PI;

pub const TARGET: Sprite = &[".rrr.", "rwwwr", "rwrwr", "rwwwr", ".rrr.", "..b..", "..b.."];
pub const BRICKS: Sprite = &["rBr", "Brr", "rrB", "rBr", "Brr", "rrB", "rBr", "Brr"];
pub const CHEST: Sprite = &[".bbbb.", "bByyBb", "bbbbbb", "bByyBb", "bbbbbb"];
pub const CHEST_OPEN: Sprite = &["bbbbbb", "......", "bywyyb", "bByyBb", "bbbbbb"];
pub const MONITOR: Sprite = &["ddddddddd", "dkkkkkkkd", "dkkkkkkkd", "dkkkkkkkd", "dkkkkkkkd", "ddddddddd", "...ddd...", ".ddddddd."];
pub const CHECK: Sprite = &["....l", "...l.", "l.l..", ".l..."];
pub const BOARD: Sprite = &["uuuuuuu", ".k...k."];
pub const BOARD_FLIP: Sprite = &[".k...k.", "uuuuuuu"];
pub const KITE: Sprite = &["..x..", ".xxx.", "xxxxx", ".xxx.", "..x.."];
pub const CANVAS: Sprite = &["wwwwwww", "wwwwwww", "wwwwwww", "wwwwwww", "wwwwwww", "wwwwwww"];
pub const PICTURE: Sprite = &["uuuuuyy", "uuuuuyy", "uuuuuuu", "uulluuu", "lllllll", "lllllll"];
pub const PANCAKE: Sprite = &[".BBB.", "BBBBB"];
pub const DRUM: Sprite = &["rrrrrr", "wwwwww", "rrrrrr", "rrrrrr"];
pub const HAT: Sprite = &[".ddd.", ".ddd.", ".rrr.", "ddddd"];
pub const ROCKET: Sprite = &[".r.", "www", "wcw", "www", "www", "r.r"];
pub const CHUTE: Sprite = &[".rrwrr.", "rwrrwrr", "r.....r"];
pub const DONUT: Sprite = &[".pp.", "pBBp", "pBBp", ".pp."];
pub const DONUT_BITE: Sprite = &[".pp.", "pBB.", "pBB.", ".pp."];
pub const DONUT_LAST: Sprite = &[".p..", "pB..", "pB..", ".p.."];
pub const SHOWER: Sprite = &["sssss", ".s.s."];
pub const PUCK: Sprite = &["kkk"];
pub const NET: Sprite = &["www", "w.w", "www", "w.w"];
pub const FIRE_A: Sprite = &["...y...", "..yo...", "..ooy..", ".oyroo.", ".orrro.", "oorrroo", ".ooroo."];
pub const FIRE_B: Sprite = &["....y..", "...oy..", ".y.oo..", ".oorro.", "oorrryo", "oorrroo", ".ooroo."];
pub const FIRE_C: Sprite = &["..y....", "..oy.y.", "..ooo..", ".oorroo", ".orrroo", "oorrroo", ".oorro."];
pub const LOGS: Sprite = &["bB...Bb", ".bBbBb.", "Bb...bB"];
pub const SUN: Sprite = &[".y.y.", "yyyyy", ".yyy.", "yyyyy", ".y.y."];
pub const CAMERA: Sprite = &[".dd..", "ddddd", "dwkwd", "ddddd"];

const SNOW: u32 = 0xFFF8FAFF;

/// A twin, a reaching arm, a tiny blob: part of this blob's field.
fn extra(dx: f32, up: f32, r: f32, eyes: Option<(f32, f32)>) -> Extra {
    Extra { dx, up, r, eyes }
}

/// A cardboard box `w` wide and `h` tall standing at `dx`, sized to the blob.
fn crate_box(c: &Ctx, dx: f32, w: f32, h: f32) -> Vec<Prop> {
    let mut v = vec![];
    let cell = c.cell;
    let mut up = 0.0;
    while up < h {
        let color = if up + cell >= h || up < cell { BROWN } else { TAN };
        v.push(Prop::Line { a: c.at(dx - w, up), b: c.at(dx + w, up), color, front: true });
        up += cell;
    }
    for side in [-1.0, 1.0] {
        v.push(Prop::Line { a: c.at(dx + side * w, 0.0), b: c.at(dx + side * w, h), color: BROWN, front: true });
        // The flaps, open.
        v.push(Prop::Line { a: c.at(dx + side * w, h), b: c.at(dx + side * (w + cell * 3.0), h + cell * 3.0), color: TAN, front: true });
    }
    v.push(Prop::Line { a: c.at(dx - w * 0.4, h * 0.55), b: c.at(dx + w * 0.4, h * 0.55), color: BROWN, front: true });
    v
}

/// One frame of a second-batch activity, or None for the first batch.
pub fn solo(act: Act, c: &Ctx) -> Option<Pose> {
    let t = c.t;
    let (r, f, cell) = (c.r, c.face, c.cell);
    let mut p = Pose::default();
    let home_up = r * 0.86;
    match act {
        Act::Archery => {
            let target = f * r * 5.5;
            p.props.push(c.spr(TARGET, target, 0.0).noflip());
            let bow = f * r * 1.1;
            for k in 0..7 {
                // A curved bow, opening forward.
                let a = (k as f32 / 6.0 - 0.5) * 2.2;
                p.props.push(c.dot(bow + f * a.cos() * cell * 1.5 - f * cell * 1.5, r * 0.85 + a.sin() * r * 0.75, TAN));
            }
            let shots = [1.0, 3.0, 5.0];
            let mut stuck = 0;
            for (i, &at) in shots.iter().enumerate() {
                let draw = seg(t, at, at + 0.6);
                let fly = seg(t, at + 0.6, at + 0.95);
                let land = r * (0.6 + 0.25 * (i as f32 - 1.0).abs()) + if i == 2 { r * 0.12 } else { 0.0 };
                if t > at && fly < 1.0 {
                    let x0 = bow - f * draw * cell * 2.0;
                    let x = lerp(x0, target - f * cell, fly);
                    let up = lerp(r * 0.85, land, fly) + 4.0 * r * 0.4 * fly * (1.0 - fly);
                    let (a, b) = (c.at(x - f * cell * 3.0, up), c.at(x, up));
                    p.props.push(Prop::Line { a, b, color: TAN, front: true });
                    p.props.push(c.dot(x, up, STEEL));
                    p.squash = if fly == 0.0 { -0.12 * draw } else { thud(t, at + 0.6, 0.25) };
                }
                if fly >= 1.0 {
                    stuck = i + 1;
                }
            }
            for i in 0..stuck {
                let land = r * (0.6 + 0.25 * (i as f32 - 1.0).abs()) + if i == 2 { r * 0.12 } else { 0.0 };
                p.props.push(Prop::Line { a: c.at(target - f * cell * 4.0, land), b: c.at(target - f * cell, land), color: TAN, front: true });
            }
            if t > 5.95 && t < 6.8 {
                p.props.push(c.spr(BIG_STAR, target, r * 2.0).front().noflip());
                p.lift = hop(t, 6.0, 6.6, r * 0.8);
                p.open = Some(0.5);
            }
            p.gaze = Some((f * 1.4, 0.0));
        }
        Act::RollSlam => {
            // Roll as a ball into a wall that pops up, splat, see stars, walk it off.
            let wall = f * r * 7.0;
            if t > 0.3 && t < 5.2 {
                p.props.push(c.spr(BRICKS, wall + f * cell * 1.5, 0.0).noflip());
            }
            let roll = seg(t, 0.8, 2.0);
            let dist = (wall - f * r * 1.1) * roll * roll;
            let back = smooth(seg(t, 3.6, 5.6));
            p.dx = dist * (1.0 - back) - f * r * 0.3 * seg(t, 2.0, 2.3) * (1.0 - back);
            if (0.8..2.0).contains(&t) {
                // The eyes roll round with the body.
                let a = dist / r;
                p.gaze = Some((a.cos() * 1.3, a.sin()));
                p.wob = Some(0.0);
            }
            p.squash = if t < 0.8 { 0.3 * seg(t, 0.4, 0.8) } else if t < 2.0 { 0.0 } else { thud(t, 2.0, -0.7) };
            if t > 2.0 && t < 3.6 {
                for k in 0..3 {
                    let a = t * 7.0 + k as f32 * 2.1;
                    p.props.push(c.spr(STAR, p.dx + a.cos() * r * 0.9, c.head() + a.sin() * cell * 1.5).front().noflip());
                }
                p.open = Some(if t < 2.4 { 0.0 } else { 0.5 });
                p.gaze = Some(((t * 9.0).sin() * 1.2, (t * 7.0).cos() * 0.6));
            }
            if t > 3.6 {
                p.lift = (t * 8.0).sin().abs() * r * 0.2 * (1.0 - seg(t, 5.4, 5.6));
                p.gaze = Some((-f * 1.2, 0.0));
            }
            if (5.2..5.6).contains(&t) {
                p.props.push(c.spr(PUFF, wall, cell * 4.0).noflip());
            }
        }
        Act::Treasure => {
            // Dig a shaft down below the bar into the screen, find a chest, climb back.
            let shaft_x = c.home + f * r * 1.6;
            let depth = (c.below * 0.5).clamp(r * 6.0, 190.0);
            let top = c.bar_h;
            let (down, up_t) = (seg(t, 1.0, 4.2), seg(t, 6.0, 8.6));
            let dug = depth * smooth(down);
            let blob_depth = dug * (1.0 - smooth(up_t));
            let center = if t < 1.0 {
                let u = seg(t, 0.3, 1.0);
                (lerp(c.home, shaft_x, u), lerp(c.ground - home_up, top - r * 0.2, u) - hop(t, 0.3, 1.0, r * 0.6))
            } else if t < 8.6 {
                (shaft_x, top + blob_depth - r * 0.2)
            } else {
                let u = seg(t, 8.6, 9.6);
                (lerp(shaft_x, c.home, u), lerp(top - r * 0.2, c.ground - home_up, u) - hop(t, 8.6, 9.6, r * 0.8))
            };
            p.center = Some(center);
            // The shaft walls, filling back in behind it on the way up.
            let chest_y = top + depth + r * 0.8 + cell * 6.0;
            let wall = if t < 6.0 { dug + (chest_y - top - depth) * seg(t, 3.6, 4.2) } else { blob_depth + r };
            let mut y = top;
            while y < top + wall && t > 1.0 && t < 9.0 {
                for side in [-1.0, 1.0] {
                    p.props.push(Prop::Dot { x: shaft_x + side * r * 1.35, y, color: BROWN, front: false });
                }
                y += cell * 2.0;
            }
            if t > 1.0 && t < 4.2 {
                let ph = (t * 4.0).fract();
                let tip = (center.0 + f * cell * 2.0, center.1 + r * 1.2 + ph * cell * 2.0);
                p.props.push(Prop::Line { a: (center.0 + f * r * 0.6, center.1 - r * 0.2), b: tip, color: BROWN, front: true });
                for k in 0..3 {
                    let a = k as f32 * 1.7 + t * 9.0;
                    p.props.push(Prop::Dot { x: tip.0 + a.cos() * r, y: tip.1 - (a.sin().abs() + ph) * r, color: TAN, front: true });
                }
                p.gaze = Some((0.0, 1.0));
            }
            if t > 4.2 && t < 6.2 {
                let open = t > 4.9;
                p.props.push(Prop::Spr { s: if open { CHEST_OPEN } else { CHEST }, x: shaft_x + f * r * 0.2, y: chest_y, flip: false, tint: GREY, front: true });
                if open {
                    for k in 0..4 {
                        let a = t * 5.0 + k as f32 * 1.6;
                        p.props.push(Prop::Spr { s: SPARK, x: shaft_x + a.cos() * r * 1.2, y: chest_y - cell * 5.0 - a.sin().abs() * r, flip: false, tint: GREY, front: true });
                    }
                    if t > 5.3 {
                        let u = seg(t, 5.3, 5.9);
                        p.props.push(Prop::Spr { s: COIN, x: shaft_x, y: chest_y - cell * 5.0 - u * r * 1.5, flip: false, tint: GREY, front: true });
                    }
                    p.wide = t < 5.6;
                    p.open = (t > 5.9).then_some(0.5);
                }
                p.gaze = Some((f * 0.6, 0.6));
            }
            if t > 6.0 && t < 8.6 {
                p.gaze = Some((0.0, -1.0));
                p.squash = -0.2 + 0.1 * (t * 10.0).sin();
                p.scale = 1.1;
            }
        }
        Act::Computer => {
            let mx = f * (r + 5.0 * cell);
            p.props.push(c.spr(MONITOR, mx, 0.0).noflip());
            // Code scrolls up the screen; a green check when the build passes.
            let screen_top = 7.0 * cell;
            if t < 5.4 {
                for row in 0..4 {
                    let line = (t * 3.0).floor() as i32 + row;
                    let len = 2 + (line * 37 % 5);
                    let indent = line * 13 % 3;
                    for k in 0..len.min(6 - indent) {
                        let color = [CYAN, YELLOW, PINK, WHITE][(line as usize + k as usize) % 4];
                        p.props.push(c.dot(mx + (k + indent - 3) as f32 * cell, screen_top - (row as f32 + 1.0) * cell, color));
                    }
                }
                p.squash = 0.05 * (t * 20.0).sin().abs();
                p.gaze = Some((f * 1.2, 0.2));
            } else {
                p.props.push(c.spr(CHECK, mx, 3.0 * cell).tint(LEAF).front().noflip());
                p.lift = hop(t, 5.5, 6.1, r * 0.9);
                p.open = Some(0.5);
            }
        }
        Act::Snowman => {
            // Roll and stack three snowballs, decorate, then the sun melts it.
            let sx = f * r * 3.2;
            let melt = smooth(seg(t, 7.0, 10.0));
            let k = 1.0 - melt;
            let base_r = r * 0.95 * smooth(seg(t, 0.3, 2.0));
            let mid_r = r * 0.68 * (t > 2.0) as u8 as f32;
            let head_r = r * 0.48 * (t > 3.4) as u8 as f32;
            let flat = 1.0 - 0.75 * melt;
            let (bx, by) = c.at(sx, base_r * flat);
            p.props.push(Prop::Disk { x: bx, y: by, r: base_r * (1.0 + 0.4 * melt), flat, color: SNOW, front: false });
            if mid_r > 0.0 && k > 0.2 {
                let throw = seg(t, 2.0, 2.8);
                let my = base_r * 2.0 * flat + mid_r * 0.8 * k;
                let (x, y) = c.at(lerp(0.0, sx, throw), lerp(c.head(), my, throw) + 4.0 * r * throw * (1.0 - throw));
                p.props.push(Prop::Disk { x, y, r: mid_r * k, flat: 1.0, color: SNOW, front: false });
            }
            if head_r > 0.0 && k > 0.35 {
                let throw = seg(t, 3.4, 4.2);
                let hy = base_r * 2.0 * flat + mid_r * 1.6 * k + head_r * 0.8 * k;
                let (x, y) = c.at(lerp(0.0, sx, throw), lerp(c.head(), hy, throw) + 4.0 * r * throw * (1.0 - throw));
                p.props.push(Prop::Disk { x, y, r: head_r * k, flat: 1.0, color: SNOW, front: false });
                if t > 5.0 && k > 0.5 {
                    p.props.push(Prop::Dot { x: x - cell, y: y - cell, color: INK, front: true });
                    p.props.push(Prop::Dot { x: x + cell, y: y - cell, color: INK, front: true });
                    p.props.push(Prop::Line { a: (x, y), b: (x + f * cell * 2.0, y), color: ORANGE, front: true });
                    let (_, ay) = c.at(0.0, base_r * 2.0 + mid_r);
                    p.props.push(Prop::Line { a: (x - mid_r, ay), b: (x - mid_r * 2.0, ay - cell * 2.0), color: BROWN, front: true });
                    p.props.push(Prop::Line { a: (x + mid_r, ay), b: (x + mid_r * 2.0, ay - cell * 2.0), color: BROWN, front: true });
                }
            }
            p.dx = f * r * smooth(seg(t, 0.3, 1.8)) * (1.0 - smooth(seg(t, 1.8, 2.3)));
            if t < 2.0 {
                p.squash = 0.15 * seg(t, 0.0, 0.3) + 0.05 * (t * 12.0).sin();
            }
            if t > 6.4 && t < 10.5 {
                p.props.push(Prop::Spr { s: SUN, x: c.home + sx + f * r * 2.5, y: 6.0 * cell, flip: false, tint: GREY, front: false });
            }
            if melt >= 1.0 && t < 11.2 {
                let (x, y) = c.at(sx, 0.0);
                p.props.push(Prop::Line { a: (x, y - cell), b: (x + f * cell * 2.0, y - cell), color: ORANGE, front: true });
            }
            p.gaze = Some((f * 1.3, if t > 7.0 { 0.8 } else { -0.3 }));
            if t > 5.0 && t < 6.5 {
                p.open = Some(0.5);
                p.lift = hop(t, 5.2, 5.8, r * 0.7);
            }
            if t > 8.0 && t < 10.5 {
                p.squash = 0.25;
                p.open = Some(0.5);
            }
            if t > 10.6 {
                // Eats the carrot. It is fine.
                p.scale = 1.0 + 0.12 * (1.0 - seg(t, 11.2, 11.8));
                p.open = Some(0.5);
            }
        }
        Act::SpinOut => {
            let spin = smooth(seg(t, 0.2, 2.5));
            let stop = t > 2.5;
            p.p = Some(2.6);
            p.rot = Some(if !stop { f * spin * spin * 9.0 * PI } else { f * 9.0 * PI });
            p.squash = if !stop { 0.6 * spin } else if t < 4.0 { 0.6 * (1.0 - seg(t, 2.5, 2.9)) } else { thud(t, 4.15, 0.3) + 1.0 * smooth(seg(t, 4.0, 4.15)) * (1.0 - smooth(seg(t, 5.0, 5.7))) };
            p.open = Some(if !stop { 0.5 } else if t > 4.0 && t < 5.0 { 0.0 } else { 1.0 });
            if stop && t < 4.0 {
                let a = t * 10.0;
                p.gaze = Some((a.cos() * 1.2, a.sin()));
                p.dx = (t * 5.0).sin() * r * 0.4 * (1.0 - seg(t, 3.6, 4.0));
                for k in 0..3 {
                    let b = t * 6.0 + k as f32 * 2.1;
                    p.props.push(c.spr(STAR, p.dx + b.cos() * r, c.head() + b.sin() * cell * 1.5).front().noflip());
                }
            }
            if t > 4.0 {
                p.dx = f * r * 0.6 * (1.0 - smooth(seg(t, 5.0, 5.8)));
            }
        }
        Act::Tree => {
            // Plant a seed under the bar, water it, watch it grow down the screen,
            // chop it, and watch it fall away off the bottom.
            let x = c.home + f * r * 1.8;
            let top = c.bar_h;
            let lmax = c.below.max(r * 8.0) + r * 3.0;
            let grow = smooth(seg(t, 3.0, 14.0));
            let fall = if t > 17.0 { 0.5 * 2600.0 * (t - 17.0).powi(2) * r / 26.0 } else { 0.0 };
            let len = lmax * grow;
            if t > 1.2 && t < 3.2 {
                p.props.push(Prop::Dot { x, y: top + cell + fall, color: BROWN, front: false });
            }
            if len > cell && fall < c.below + lmax {
                for side in [-cell, 0.0, cell] {
                    p.props.push(Prop::Line { a: (x + side, top + fall), b: (x + side, top + len + fall), color: BROWN, front: false });
                }
                for (i, &frac) in [0.22f32, 0.34, 0.46, 0.58, 0.7, 0.82, 0.92].iter().enumerate() {
                    let at = lmax * frac;
                    if len > at {
                        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                        let grown = ((len - at) / (lmax * 0.2)).min(1.0);
                        let tip = (x + side * r * 2.2 * grown, top + at + r * 1.2 * grown + fall);
                        p.props.push(Prop::Line { a: (x, top + at + fall), b: tip, color: BROWN, front: false });
                        let leaf = r * (0.4 + 0.6 * grown);
                        p.props.push(Prop::Disk { x: tip.0, y: tip.1, r: leaf, flat: 1.0, color: LEAF, front: false });
                        p.props.push(Prop::Disk { x: tip.0 - side * leaf * 0.9, y: tip.1 - leaf * 0.5, r: leaf * 0.7, flat: 1.0, color: LEAF, front: false });
                        if t > 12.0 {
                            p.props.push(Prop::Dot { x: tip.0 + side * cell, y: tip.1 + r * 0.6, color: RED, front: false });
                        }
                    }
                }
                for (dx, dy, k) in [(0.0, 0.0, 1.1), (-0.9, -0.5, 0.8), (0.9, -0.5, 0.8), (0.0, 0.8, 0.7)] {
                    let rr = r * k * grow.max(0.2);
                    p.props.push(Prop::Disk { x: x + dx * rr, y: top + len + fall + dy * rr, r: rr, flat: 1.0, color: LEAF, front: false });
                }
            }
            if t > 1.6 && t < 9.0 {
                p.props.push(c.spr(CAN, f * r * 0.9, r * 0.3).front());
                for k in 0..3 {
                    let s = (t * 2.0 + k as f32 / 3.0).fract();
                    p.props.push(Prop::Dot { x: lerp(c.home + f * r * 1.3, x, s), y: lerp(c.ground - r * 0.3, top + len.max(cell), s), color: CYAN, front: true });
                }
            }
            if t > 14.0 && t < 17.0 {
                // Chop at the base.
                let ph = (t * 3.0).fract();
                let angle = lerp(-0.2, 1.6, if ph < 0.7 { 1.0 - ph / 0.7 } else { (ph - 0.7) / 0.3 });
                let (_, tip, handle) = c.tool(f * r * 0.6, r * 0.7, angle, r * 1.1, BROWN);
                p.props.push(handle);
                p.props.push(Prop::Line { a: (tip.0 - cell, tip.1 - cell), b: (tip.0 + cell, tip.1 + cell), color: STEEL, front: true });
                p.props.extend(debris(c, f * r * 1.8, -cell, ph * 0.4, 3, TAN, (t * 3.0).floor()));
                p.squash = if ph > 0.9 { 0.2 } else { 0.0 };
            }
            p.gaze = Some(if t < 14.0 || t > 17.0 { (f * 1.1, 1.0) } else { (f * 1.3, 0.4) });
            if (10.0..11.0).contains(&t) {
                p.lift = hop(t, 10.0, 10.6, r * 0.7);
                p.open = Some(0.5);
            }
            p.wide = (17.0..18.5).contains(&t);
            if t > 20.0 {
                p.squash = thud(t, 20.0, 0.3);
                p.open = Some(0.5);
            }
        }
        Act::Mitosis => {
            // Split into two, look at each other, merge back with a gulp.
            let apart = smooth(seg(t, 0.3, 1.3)) * (1.0 - smooth(seg(t, 3.6, 4.5)));
            let sep = r * 1.4 * apart;
            p.dx = -f * sep;
            p.scale = 1.0 - 0.18 * apart;
            let twin_up = home_up * 0.85 + hop(t, 2.0, 2.5, r * 0.6);
            if apart > 0.05 {
                p.extra.push(extra(f * sep, twin_up, 0.82 * apart.max(0.5), Some((-f * 1.2, 0.0))));
            }
            p.lift = hop(t, 1.5, 2.0, r * 0.6) + hop(t, 2.6, 3.1, r * 0.4);
            p.squash = if t < 1.3 { 0.3 * seg(t, 0.0, 0.5) * (1.0 - seg(t, 0.8, 1.3)) } else { thud(t, 4.5, 0.5) };
            p.gaze = Some((f * 1.2, 0.0));
            p.open = (t > 4.5).then_some(0.5);
        }
        Act::Reach => {
            // A pseudopod reaches out, grabs a snack, and pulls it in.
            let snack = (f * r * 4.0, r * 1.3);
            let out = smooth(seg(t, 0.6, 1.6)) * (1.0 - smooth(seg(t, 1.8, 2.9)));
            let base = (f * r * 0.9, r * 0.8);
            let tip = (lerp(base.0, snack.0, out), lerp(base.1, snack.1, out));
            for k in 1..=4 {
                let u = k as f32 / 4.0;
                if out > 0.02 {
                    p.extra.push(extra(lerp(base.0, tip.0, u), lerp(base.1, tip.1, u), 0.38 - 0.06 * k as f32, None));
                }
            }
            let held = t > 1.6 && t < 2.9;
            let food = if held { tip } else if t <= 1.6 { snack } else { (0.0, r * 0.8) };
            if t < 2.9 {
                p.props.push(c.spr(APPLE, food.0, food.1 + cell * 2.0).front().noflip());
            }
            p.gaze = Some((f * 1.4, -0.3));
            if t > 2.9 {
                p.scale = 1.0 + 0.12 * (1.0 - seg(t, 2.9, 3.8));
                p.open = Some(0.5);
                if t < 3.6 {
                    p.props.push(c.spr(SPARK, 0.0, c.head() + cell).noflip());
                }
            }
        }
        Act::Teleport => {
            let gone = |a: f32, b: f32| smooth(seg(t, a, a + 0.6)) * (1.0 - smooth(seg(t, b, b + 0.6)));
            let away = t > 1.0 && t < 3.6;
            let vis = 1.0 - gone(0.2, 1.2).max(gone(3.0, 4.0));
            p.scale = vis.max(0.0);
            p.dx = if away { f * r * 4.0 } else { 0.0 };
            for (a, b, at, leaving) in [(0.2, 0.8, 0.0, true), (1.2, 1.8, f * r * 4.0, false), (3.0, 3.6, f * r * 4.0, true), (4.0, 4.6, 0.0, false)] {
                if t > a && t < b {
                    let u = seg(t, a, b);
                    let out = if leaving { u } else { 1.0 - u };
                    for k in 0..10 {
                        let ang = k as f32 * 0.63;
                        p.props.push(c.dot(at + ang.cos() * r * (0.3 + out * 1.4), home_up + ang.sin() * r * (0.3 + out * 1.4) + out * r * 0.5, c.body));
                    }
                }
            }
            p.wide = away;
            p.gaze = Some(if away { ((t * 3.0).sin().signum() * 1.2, 0.0) } else { (0.0, 0.0) });
        }
        Act::Skate => {
            let path = (t * 2.0 * PI / 5.0).sin();
            p.dx = f * path * r * 3.5;
            let air = hop(t, 2.4, 3.2, r * 1.3);
            let on = smooth(seg(t, 0.0, 0.3)) * (1.0 - smooth(seg(t, 5.2, 5.6)));
            p.lift = cell * 1.5 * on + air;
            let flipping = air > 0.0 && ((t * 10.0) as i32) % 2 == 0;
            p.props.push(c.spr(if flipping { BOARD_FLIP } else { BOARD }, p.dx, air * 0.8).front().noflip());
            p.squash = thud(t, 3.2, 0.4) + 0.05 * (t * 9.0).sin();
            p.gaze = Some(((t * 2.0 * PI / 5.0).cos().signum() * f * 1.3, 0.0));
            p.wide = air > r * 0.5;
        }
        Act::Pogo => {
            let mut lift = 0.0;
            let mut squash = 0.0;
            for k in 0..6 {
                let a = 0.3 + k as f32 * 0.7;
                lift += hop(t, a, a + 0.65, r * 1.4);
                squash += thud(t, a + 0.65, 0.35);
            }
            let on = smooth(seg(t, 0.0, 0.3)) * (1.0 - smooth(seg(t, 4.6, 4.9)));
            p.dx = f * (t * 1.3).sin() * r * 1.5 * (1.0 - seg(t, 4.4, 4.9));
            p.lift = lift + cell * 3.0 * on;
            p.squash = squash;
            if on > 0.5 {
                let (x, y) = c.at(p.dx, p.lift);
                p.props.push(Prop::Line { a: (x, y - r * 0.9), b: (x, y + cell * 3.0), color: STEEL, front: false });
                p.props.push(Prop::Line { a: (x - r * 1.3, y - r * 0.9), b: (x + r * 1.3, y - r * 0.9), color: DARK, front: false });
                p.props.push(Prop::Line { a: (x - cell, y + cell), b: (x + cell, y + cell), color: DARK, front: true });
            }
            p.gaze = Some((0.0, -0.6));
        }
        Act::Balloon => {
            // Blow it up, puff by puff, until it pops.
            let puffs = ((t - 0.5) / 0.8).floor().clamp(0.0, 4.0);
            let size = r * (0.25 + 0.22 * puffs + 0.22 * seg((t - 0.5) % 0.8, 0.0, 0.3)).min(1.2);
            let (bx, by) = c.at(f * (r * 1.1 + size), r * 0.8 + size * 0.5);
            if t < 4.3 {
                p.props.push(Prop::Disk { x: bx, y: by, r: size, flat: 1.0, color: RED, front: true });
                p.props.push(Prop::Dot { x: bx - f * size, y: by, color: RED, front: true });
                let ph = ((t - 0.5) % 0.8) / 0.8;
                p.squash = if ph < 0.4 { -0.2 } else { 0.2 * (ph - 0.4) };
                p.gaze = Some((f * 1.3, -0.2));
            } else {
                let u = seg(t, 4.3, 4.8);
                if u < 1.0 {
                    p.props.extend(spark_ring(bx, by, size * (1.0 + u * 2.0), 10, RED, 0.2));
                }
                p.dx = -f * r * 0.8 * smooth(seg(t, 4.3, 4.6)) * (1.0 - seg(t, 5.2, 6.0));
                p.lift = hop(t, 4.3, 4.9, r * 0.9);
                p.wide = t < 5.2;
                p.open = (t < 4.45).then_some(0.0);
            }
        }
        Act::Kite => {
            // Fly a kite off the edge of the bar, out over the screen.
            let out = smooth(seg(t, 0.3, 1.8)) * (1.0 - smooth(seg(t, 6.6, 7.8)));
            let kx = c.home + f * (r * 1.5 + out * (r * 3.0 + (t * 0.8).sin() * r * 1.5));
            let ky = c.ground - r + out * (c.bar_h - c.ground + r + 50.0 + (t * 1.3).sin() * 20.0);
            p.props.push(Prop::Line { a: c.at(f * r * 0.8, r * 0.8), b: (kx, ky), color: WHITE, front: true });
            p.props.push(Prop::Spr { s: KITE, x: kx, y: ky + cell * 2.5, flip: false, tint: [RED, YELLOW, VIOLET][(c.seed * 3.0) as usize % 3], front: true });
            for k in 1..4 {
                let lag = k as f32 * 0.25;
                p.props.push(Prop::Dot { x: kx - f * k as f32 * cell * 1.5 + ((t - lag) * 4.0).sin() * cell, y: ky + cell * (3.0 + k as f32 * 1.5), color: WHITE, front: true });
            }
            p.gaze = Some((f * 1.2, 0.9));
        }
        Act::Paint => {
            let ex = f * r * 3.0;
            p.props.push(Prop::Line { a: c.at(ex - cell * 2.0, 0.0), b: c.at(ex, cell * 8.0), color: BROWN, front: false });
            p.props.push(Prop::Line { a: c.at(ex + cell * 2.0, 0.0), b: c.at(ex, cell * 8.0), color: BROWN, front: false });
            p.props.push(c.spr(CANVAS, ex, cell * 3.0).noflip());
            // The picture appears pixel by pixel, in a scrambled order.
            let shown = (seg(t, 1.0, 6.5) * 42.0) as usize;
            let (x0, y0) = c.at(ex - 3.0 * cell, cell * 9.0);
            for i in 0..shown {
                let j = (i * 23) % 42;
                let (row, col) = (j / 7, j % 7);
                let ch = PICTURE[row].as_bytes()[col];
                if let Some(color) = Prop::color_of(ch, GREY) {
                    p.props.push(Prop::Dot { x: x0 + col as f32 * cell, y: y0 + row as f32 * cell, color, front: false });
                }
            }
            if t < 6.5 {
                let (_, _, brush) = c.tool(f * r * 0.7, r, 1.0 + (t * 6.0).sin() * 0.3, r * 1.4, BROWN);
                p.props.push(brush);
                p.gaze = Some((f * 1.3, -0.2));
            } else {
                p.dx = -f * cell * 3.0 * smooth(seg(t, 6.5, 7.0));
                p.open = Some(0.5);
                p.props.push(c.spr(SPARK, ex, cell * 11.0).noflip());
            }
        }
        Act::Pancake => {
            let pan = (f * r * 1.4, r * 0.5);
            p.props.push(Prop::Line { a: c.at(pan.0 - cell * 2.0, pan.1), b: c.at(pan.0 + cell * 2.0, pan.1), color: DARK, front: true });
            p.props.push(Prop::Line { a: c.at(f * r * 0.7, r * 0.6), b: c.at(pan.0 - f * cell * 2.0, pan.1), color: DARK, front: true });
            let flips = [(1.0, 1.8, r * 1.5), (2.6, 3.4, r * 1.8)];
            let mut up = pan.1 + cell;
            let mut x = pan.0;
            for &(a, b, h) in &flips {
                up += hop(t, a, b, h);
            }
            if t > 4.2 {
                // The last flip goes too high and lands on its head.
                let u = seg(t, 4.2, 5.2);
                x = lerp(pan.0, 0.0, u);
                up = lerp(pan.1 + cell, c.head() + cell, u) + 4.0 * r * 2.0 * u * (1.0 - u);
            }
            if t < 6.2 {
                let landed = t > 5.2;
                let y = if landed { c.head() + cell } else { up };
                p.props.push(c.spr(PANCAKE, x, y).front().noflip());
            }
            p.squash = thud(t, 1.0, -0.2) + thud(t, 2.6, -0.2) + thud(t, 4.2, -0.3) + thud(t, 5.2, 0.4);
            p.gaze = Some(if t > 4.2 { (0.0, -1.0) } else { (f * 1.0, -0.6) });
            p.wide = t > 5.2 && t < 5.8;
            if t > 6.2 {
                p.scale = 1.0 + 0.1 * (1.0 - seg(t, 6.2, 6.8));
                p.open = Some(0.5);
            }
        }
        Act::Hoops => {
            let hx = f * r * 6.0;
            let rim_up = r * 2.0;
            p.props.push(Prop::Line { a: c.at(hx + f * cell * 2.0, 0.0), b: c.at(hx + f * cell * 2.0, rim_up + cell * 4.0), color: DARK, front: false });
            p.props.push(Prop::Line { a: c.at(hx + f * cell, rim_up - cell), b: c.at(hx + f * cell, rim_up + cell * 4.0), color: WHITE, front: false });
            p.props.push(Prop::Line { a: c.at(hx - f * cell * 2.0, rim_up), b: c.at(hx + f * cell * 0.5, rim_up), color: ORANGE, front: true });
            for k in 0..3 {
                p.props.push(c.dot(hx - f * cell * (k as f32 * 0.8), rim_up - cell * (1.0 + k as f32 * 0.6), WHITE));
            }
            let shots = [(1.0, true), (3.0, false), (5.0, true)];
            for &(at, swish) in &shots {
                let u = seg(t, at, at + 0.9);
                if t > at && t < at + 1.6 {
                    let (x, up) = if u < 1.0 {
                        (lerp(f * r * 0.8, hx - f * cell, u), lerp(c.head(), rim_up + cell, u) + 4.0 * r * 1.8 * u * (1.0 - u))
                    } else if swish {
                        (hx - f * cell, rim_up - seg(t, at + 0.9, at + 1.3) * rim_up)
                    } else {
                        let v = seg(t, at + 0.9, at + 1.6);
                        (hx - f * cell - f * v * r * 3.0, rim_up + hop(t, at + 0.9, at + 1.6, r) - v * rim_up)
                    };
                    p.props.push(c.spr(BALL, x, up.max(0.0)).tint(ORANGE).front().noflip());
                    p.gaze = Some((((x) / (r * 2.0)).clamp(-1.4, 1.4), -0.8));
                }
                if swish {
                    p.lift += hop(t, at + 1.0, at + 1.5, r * 0.7);
                } else if t > at + 1.0 && t < at + 1.8 {
                    p.squash = 0.2;
                    p.open = Some(0.5);
                }
                p.squash += thud(t, at, -0.25);
            }
        }
        Act::Drums => {
            p.props.push(c.spr(DRUM, f * r * 0.4, 0.0).front().noflip());
            let beat = (t / 0.25).floor() as i32;
            let ph = (t / 0.25).fract();
            for side in [-1.0f32, 1.0] {
                let mine = (beat % 2 == 0) == (side > 0.0);
                let angle = if mine { lerp(0.3, 1.5, ph) } else { 0.6 };
                let grip = (side * r * 0.7, r * 0.9);
                let a = c.at(grip.0, grip.1);
                let b = (a.0 + side * angle.sin() * r * 0.2 + f * r * 0.4, a.1 + angle.cos().abs() * r * 0.4 + r * 0.2);
                p.props.push(Prop::Line { a, b, color: TAN, front: true });
            }
            p.squash = 0.1 * (1.0 - ph);
            if beat % 4 == 0 {
                p.props.push(c.spr(NOTE, -f * r * 1.3, c.head() + ph * r).tint([WHITE, YELLOW, PINK][(beat as usize / 4) % 3]).front().noflip());
            }
            p.open = Some(0.5);
        }
        Act::MagicHat => {
            let hx = f * r * 2.5;
            if t < 5.5 {
                p.props.push(c.spr(HAT, hx, 0.0).front().noflip());
            } else {
                p.props.push(c.spr(PUFF, hx, cell * 2.0).noflip());
            }
            if t < 2.4 {
                let tap = (t / 0.6).fract();
                let (_, tip, wand) = c.tool(f * r * 0.7, r * 0.9, lerp(0.6, 1.4, if tap < 0.3 { tap / 0.3 } else { 1.0 - tap }), r * 1.4, DARK);
                p.props.push(wand);
                p.props.push(Prop::Dot { x: tip.0, y: tip.1, color: WHITE, front: true });
                if tap < 0.3 {
                    p.props.push(c.spr(SPARK, hx, cell * 6.0).noflip());
                }
            }
            if t > 2.4 && t < 4.8 {
                let rise = smooth(seg(t, 2.4, 2.9)) * (1.0 - smooth(seg(t, 4.3, 4.8)));
                let bob = hop(t, 3.2, 3.6, r * 0.4) + hop(t, 3.7, 4.1, r * 0.4);
                p.extra.push(extra(hx, cell * 2.0 + rise * r * 0.9 + bob, 0.42, Some((((t * 2.0).sin()) * 1.2, -0.4))));
                p.wide = t < 3.2;
                p.gaze = Some((f * 1.3, -0.3));
            }
            if t > 4.8 {
                p.open = Some(0.5);
            }
        }
        Act::Rocket => {
            // Build a rocket, climb in, blast off the top of the screen, and come
            // back down by parachute.
            let rx = f * r * 1.6;
            let climb = smooth(seg(t, 1.0, 1.6));
            let launch = seg(t, 2.4, 3.2);
            let ry = launch * launch * (c.ground + r * 8.0);
            if t < 3.3 {
                p.props.push(c.spr(ROCKET, rx, ry).front().noflip());
            }
            if t > 1.6 && t < 3.3 {
                for k in 0..4 {
                    let a = t * 20.0 + k as f32;
                    p.props.push(c.dot(rx + a.sin() * cell, ry - cell * (1.0 + (a * 0.7).cos().abs() * 2.0), if k % 2 == 0 { ORANGE } else { YELLOW }));
                }
                if t < 2.4 {
                    p.props.push(c.spr(PUFF, rx - cell * 3.0, 0.0).noflip());
                    p.props.push(c.spr(PUFF, rx + cell * 3.0, 0.0).noflip());
                }
            }
            if t < 1.6 {
                p.dx = rx * climb;
                p.scale = 1.0 - climb;
                p.lift = hop(t, 1.0, 1.6, r);
            } else if t < 5.0 {
                p.scale = 0.0;
            } else {
                // Floating down from above the screen.
                let u = smooth(seg(t, 5.0, 7.6));
                let sway = (t * 2.0).sin() * r * 1.2 * (1.0 - u);
                let cy = lerp(-r * 4.0, c.ground - home_up, u);
                p.center = Some((c.home + sway, cy));
                if t < 7.8 {
                    p.props.push(Prop::Spr { s: CHUTE, x: c.home + sway, y: cy - r * 1.8, flip: false, tint: GREY, front: false });
                    p.props.push(Prop::Line { a: (c.home + sway - r * 0.9, cy - r * 1.8), b: (c.home + sway - r * 0.4, cy - r * 0.5), color: WHITE, front: false });
                    p.props.push(Prop::Line { a: (c.home + sway + r * 0.9, cy - r * 1.8), b: (c.home + sway + r * 0.4, cy - r * 0.5), color: WHITE, front: false });
                }
                p.gaze = Some((0.0, 1.0));
                p.open = (t > 7.6).then_some(0.5);
            }
        }
        Act::BoxHide => {
            let in_box = smooth(seg(t, 0.6, 1.2)) * (1.0 - smooth(seg(t, 5.5, 5.9)));
            let peek = smooth(seg(t, 2.0, 2.4)) * (1.0 - smooth(seg(t, 3.6, 3.9))) + smooth(seg(t, 4.3, 4.6)) * (1.0 - smooth(seg(t, 5.3, 5.5)));
            if t > 0.3 && t < 6.0 {
                p.props.extend(crate_box(c, 0.0, r * 1.25, r * 1.2));
            }
            p.lift = -r * 2.2 * in_box + r * 2.6 * peek * in_box + hop(t, 5.5, 6.2, r * 1.2);
            p.sink = t < 5.7;
            p.gaze = Some((((t * 1.4).sin()) * 1.3, -0.4));
            p.wide = t > 5.5 && t < 6.3;
            if t > 6.0 && t < 6.4 {
                p.props.push(c.spr(PUFF, 0.0, cell * 2.0).noflip());
            }
        }
        Act::Snack => {
            let bites = [1.0, 2.0, 3.0];
            let taken = bites.iter().filter(|&&b| t > b).count();
            let sprite = [DONUT, DONUT_BITE, DONUT_LAST][taken.min(2)];
            if taken < 3 {
                p.props.push(c.spr(sprite, f * r * 1.05, r * 0.5).front());
            }
            for &b in &bites {
                p.squash += thud(t, b, 0.25);
                if t > b && t < b + 0.6 {
                    let u = seg(t, b, b + 0.6);
                    for k in 0..3 {
                        p.props.push(c.dot(f * (r * 0.9 + k as f32 * cell), r * 0.4 - u * r * 0.4, TAN));
                    }
                }
            }
            p.gaze = Some((f * 1.0, 0.5));
            if t > 3.2 {
                p.open = Some(0.5);
                if t < 4.4 {
                    p.props.push(c.spr(HEART, 0.0, c.head() + cell).front().noflip());
                }
            }
        }
        Act::Shower => {
            let on = t > 0.3 && t < 4.0;
            p.props.push(Prop::Line { a: (c.home - f * r * 0.2, 0.0), b: (c.home - f * r * 0.2, cell * 2.0), color: STEEL, front: false });
            p.props.push(Prop::Spr { s: SHOWER, x: c.home, y: cell * 4.0, flip: false, tint: GREY, front: false });
            if on {
                for k in 0..6 {
                    let s = (t * 3.0 + k as f32 * 0.17).fract();
                    p.props.push(Prop::Dot { x: c.home + (k as f32 - 2.5) * cell, y: lerp(cell * 4.0, c.ground - c.head() * 0.9, s), color: CYAN, front: true });
                }
                for k in 0..3 {
                    let a = t * 2.0 + k as f32 * 2.0;
                    p.props.push(c.spr(BUBBLE, a.cos() * r * 1.1, r * 0.9 + a.sin() * r * 0.5).front().noflip());
                }
                p.open = Some(0.0);
            }
            if t > 4.2 && t < 5.4 {
                p.dx = (t * 60.0).sin() * cell;
                for k in 0..6 {
                    let a = k as f32 * 1.05 + t * 3.0;
                    let u = (t - 4.2).fract();
                    p.props.push(c.dot(a.cos() * r * (1.0 + u * 2.0), r * 0.8 + a.sin() * r * (0.5 + u), CYAN));
                }
                p.open = Some(0.5);
            }
        }
        Act::Hula => {
            let a = t * 9.0;
            for k in 0..16 {
                let b = a + k as f32 / 16.0 * 2.0 * PI;
                let front = b.sin() > 0.0;
                let (x, y) = c.at(b.cos() * r * 1.3, r * 0.55 + b.sin() * r * 0.25);
                p.props.push(Prop::Dot { x, y, color: [PINK, YELLOW][k % 2], front });
            }
            p.dx = a.cos() * cell * 1.2;
            p.wob = Some(0.25);
            p.open = Some(0.5);
        }
        Act::Moonwalk => {
            // Glide one way while facing the other.
            let back = smooth(seg(t, 0.2, 2.2));
            let ret = smooth(seg(t, 2.8, 4.7));
            p.dx = -f * r * 3.0 * (back - ret);
            let step = (t * 5.0).sin();
            p.squash = 0.08 * step;
            p.gaze = Some((if t < 2.5 { f * 1.3 } else { -f * 1.3 }, 0.0));
            if (2.2..2.8).contains(&t) {
                p.tri = Some(0.25);
                p.rot = Some(seg(t, 2.2, 2.8) * 2.0 * PI);
                p.lift = hop(t, 2.2, 2.8, r * 0.4);
            }
        }
        Act::Tightrope => {
            // A rope strung below the bar; walk it with a balance pole.
            let y = c.bar_h + (c.below * 0.3).clamp(r * 3.0, 70.0);
            let (lx, rx) = (c.home - f * r * 4.5, c.home + f * r * 4.5);
            p.props.push(Prop::Line { a: (lx, c.bar_h), b: (lx, y), color: TAN, front: false });
            p.props.push(Prop::Line { a: (rx, c.bar_h), b: (rx, y), color: TAN, front: false });
            p.props.push(Prop::Line { a: (lx, y), b: (rx, y), color: WHITE, front: false });
            let walk = smooth(seg(t, 1.2, 7.6));
            let x = lerp(lx, rx, walk);
            let wobble = (t * 3.0).sin() * 0.3 + if (4.0..5.2).contains(&t) { (t * 8.0).sin() * 0.6 } else { 0.0 };
            let on_rope = (x, y - home_up - cell);
            let start = (c.home, c.ground - home_up);
            let center = if t < 1.2 {
                let u = seg(t, 0.2, 1.2);
                (lerp(start.0, lx, u), lerp(start.1, on_rope.1, u) - 4.0 * r * 0.5 * u * (1.0 - u))
            } else if t < 7.6 {
                (x + wobble * cell, on_rope.1)
            } else {
                let u = seg(t, 7.6, 8.8);
                (lerp(rx, start.0, u), lerp(on_rope.1, start.1, u) - 4.0 * r * 1.2 * u * (1.0 - u))
            };
            p.center = Some(center);
            if t > 1.2 && t < 7.6 {
                let (dx, dy) = (wobble.cos() * r * 2.2, wobble.sin() * r * 2.2);
                p.props.push(Prop::Line { a: (center.0 - dx, center.1 - dy), b: (center.0 + dx, center.1 + dy), color: BROWN, front: true });
            }
            p.wide = (4.0..5.2).contains(&t);
            p.gaze = Some(((wobble * 3.0).clamp(-1.3, 1.3), 0.4));
        }
        Act::Peer => {
            // Lean over the bottom edge of the bar and look down at your windows.
            let lean = smooth(seg(t, 0.3, 1.1)) * (1.0 - smooth(seg(t, 4.0, 4.8)));
            let cy = lerp(c.ground - home_up, c.bar_h + r * 0.3, lean);
            p.center = Some((c.home, cy));
            p.squash = -0.25 * lean;
            p.gaze = Some(((t * 1.2).sin() * 1.3, 1.0));
            if t > 2.0 && t < 3.6 {
                p.props.push(Prop::Spr { s: QMARK, x: c.home + f * r * 1.2, y: cy - r * 0.6, flip: false, tint: GREY, front: true });
            }
        }
        Act::Hiccups => {
            for &at in &[0.4, 1.3, 1.9, 3.0] {
                p.lift += hop(t, at, at + 0.25, r * 0.5);
                p.squash += thud(t, at + 0.25, 0.3);
                if t > at && t < at + 0.5 {
                    p.props.push(c.spr(BUBBLE, f * r * 1.1, c.head()).front().noflip());
                    p.wide = true;
                }
            }
        }
        Act::Zoomies => {
            let x = (t * 2.0 * PI / 1.3).sin() * (1.0 - seg(t, 3.4, 4.0));
            p.dx = x * r * 5.0;
            let v = (t * 2.0 * PI / 1.3).cos();
            p.squash = 0.3 * v.abs();
            p.gaze = Some((v.signum() * 1.4, 0.0));
            p.wide = true;
            p.lift = (t * 14.0).sin().abs() * cell;
            for k in 1..4 {
                p.props.push(c.dot(p.dx - v.signum() * (r + k as f32 * cell * 2.0), cell, TAN));
            }
        }
        Act::Sulk => {
            // Distraught: slumped, eyes down, a little cloud of its own.
            let slump = smooth(seg(t, 0.2, 1.0)) * (1.0 - smooth(seg(t, 5.2, 5.9)));
            p.squash = 0.35 * slump + 0.06 * (t * 1.2).sin() * slump;
            p.open = Some(lerp(1.0, 0.5, slump));
            p.gaze = Some((-f * 0.6, 1.0));
            p.dx = -f * cell * 2.0 * slump;
            if slump > 0.5 {
                // Its own little raincloud.
                let drift = (t * 0.9).sin() * cell;
                p.props.push(c.spr(CLOUD, drift, c.head() + cell * 2.0).noflip());
                for k in 0..3 {
                    let s = (t * 1.6 + k as f32 * 0.37).fract();
                    p.props.push(c.dot(drift + (k as f32 - 1.0) * cell * 2.5, c.head() + cell - s * r * 0.9, CYAN));
                }
            }
        }
        Act::Tantrum => {
            for k in 0..8 {
                let a = 0.2 + k as f32 * 0.45;
                p.lift += hop(t, a, a + 0.3, r * 0.7);
                p.squash += thud(t, a + 0.3, 0.45);
                if t > a + 0.3 && t < a + 0.45 {
                    p.props.push(c.spr(PUFF, -r * 1.2, cell).noflip());
                    p.props.push(c.spr(PUFF, r * 1.2, cell).noflip());
                }
            }
            p.open = Some(0.5);
            p.gaze = Some((0.0, -1.0));
        }
        Act::Itch => {
            let rub = (t * 18.0).sin();
            p.extra.push(extra(f * r * 0.85, r * (0.75 + 0.2 * rub), 0.32, None));
            p.open = Some(0.5);
            p.squash = 0.05 * rub;
            p.gaze = Some((f * 0.6, 0.2));
        }
        Act::StretchBack => {
            let lean = smooth(seg(t, 0.2, 0.9)) * (1.0 - smooth(seg(t, 0.9, 1.4)));
            let stretch = smooth(seg(t, 1.2, 1.9)) * (1.0 - smooth(seg(t, 2.3, 2.8)));
            p.dx = f * cell * 2.0 * lean - f * cell * 2.0 * stretch;
            p.squash = 0.25 * lean - 0.45 * stretch;
            p.open = (stretch > 0.2).then_some(0.0);
        }
        Act::Sing => {
            let sway = (t * 2.0 * PI / 1.6).sin();
            p.dx = sway * cell * 2.0;
            p.squash = 0.1 * (t * 2.0 * PI / 0.8).sin();
            p.open = Some(0.0);
            for k in 0..4 {
                let born = k as f32 * 1.1 + 0.3;
                let age = t - born;
                if (0.0..2.0).contains(&age) {
                    p.props.push(c.spr(NOTE, f * (r * 0.8 + age * r * 0.6), r + age * r * 0.6).tint([WHITE, YELLOW, PINK, CYAN][k]).front().noflip());
                }
            }
        }
        Act::PartyHorn => {
            let blow = smooth(seg(t, 0.4, 0.8)) * (1.0 - smooth(seg(t, 1.6, 2.0)));
            let base = c.at(f * r * 0.8, r * 0.6);
            let tip = (base.0 + f * r * 1.8 * blow, base.1);
            p.props.push(Prop::Line { a: base, b: tip, color: PINK, front: true });
            if blow < 0.6 {
                p.props.push(Prop::Disk { x: tip.0 + f * cell, y: tip.1, r: cell * 1.5, flat: 1.0, color: PINK, front: true });
            }
            if t > 0.8 && t < 1.6 {
                for k in 0..5 {
                    let a = k as f32 * 1.3 + t * 4.0;
                    p.props.push(Prop::Dot { x: tip.0 + a.cos() * r * 0.8, y: tip.1 + a.sin() * r * 0.8, color: [YELLOW, CYAN, PINK, VIOLET, ORANGE][k], front: true });
                }
            }
            p.squash = -0.25 * blow;
            p.open = Some(0.5);
        }
        _ => return None,
    }
    Some(p)
}

/// One frame of a second-batch group activity, or None for the first batch.
pub fn group(kind: Group, c: &Ctx, idx: usize, homes: &[f32]) -> Option<Pose> {
    let t = c.t;
    let (r, cell) = (c.r, c.cell);
    let n = homes.len();
    let mut p = Pose::default();
    let other = homes.get(1 - idx.min(1)).copied().unwrap_or(c.home);
    let toward = (other - c.home).signum();
    let gap = (other - c.home).abs();
    let mean = homes.iter().sum::<f32>() / n as f32;
    match kind {
        Group::Hockey => {
            // A rally along the bar, then a goal past the other blob.
            let (a, b) = (homes[0], homes[n - 1]);
            let goal = b + r * 3.0;
            let passes = [(0.4, a, b), (1.3, b, a), (2.2, a, b), (3.1, b, a), (4.0, a, goal)];
            let mut puck = a;
            for &(at, from, to) in &passes {
                if t > at {
                    puck = lerp(from + (to - from).signum() * r * 0.9, to - (to - from).signum() * r * 0.9, seg(t, at, at + 0.8));
                }
            }
            if idx == 0 {
                p.props.push(Prop::Spr { s: PUCK, x: puck, y: c.ground, flip: false, tint: GREY, front: true });
                p.props.push(Prop::Spr { s: NET, x: goal + r * 0.5, y: c.ground, flip: false, tint: GREY, front: false });
            }
            let me = c.home;
            p.dx = ((puck - me) * 0.15).clamp(-r, r) * (1.0 - seg(t, 5.6, 6.5));
            let stick_dir = (puck - me).signum();
            let (x, y) = c.at(p.dx + stick_dir * r * 0.6, r * 0.8);
            p.props.push(Prop::Line { a: (x, y), b: (x + stick_dir * r * 0.6, c.ground - cell), color: TAN, front: true });
            p.gaze = Some((((puck - me) / (r * 2.0)).clamp(-1.4, 1.4), 0.6));
            if t > 4.6 {
                if idx == 0 {
                    p.lift = hop(t, 4.8, 5.4, r * 1.0) + hop(t, 5.6, 6.2, r * 0.8);
                    p.open = Some(0.5);
                    if t < 6.0 {
                        p.props.push(Prop::Spr { s: BIG_STAR, x: goal, y: c.ground - r * 2.0, flip: false, tint: YELLOW, front: true });
                    }
                } else {
                    p.dx = r * 0.8 * smooth(seg(t, 4.2, 4.5)) * (1.0 - seg(t, 5.0, 6.0));
                    p.squash = 0.4 * (1.0 - seg(t, 4.6, 6.0));
                }
            }
        }
        Group::Campfire => {
            // Everyone gathers round a fire. The two beside it toast
            // marshmallows; the rest sway and warm themselves.
            let fire = mean;
            let left = n / 2;
            let (side, j) = if idx < left { (-1.0, left - 1 - idx) } else { (1.0, idx - left) };
            let spot = fire + side * (r * 1.9 + j as f32 * r * 2.4);
            let gather = smooth(seg(t, 0.3, 1.6)) * (1.0 - smooth(seg(t, 10.8, 11.8)));
            p.dx = (spot - c.home) * gather;
            p.lift = if gather > 0.02 && gather < 0.98 { (t * 9.0).sin().abs() * r * 0.25 } else { 0.0 };
            let face = -side;
            if idx == 0 && t > 1.0 && t < 11.6 {
                let frames = [FIRE_A, FIRE_B, FIRE_C];
                p.props.push(Prop::Spr { s: LOGS, x: fire, y: c.ground, flip: false, tint: GREY, front: true });
                p.props.push(Prop::Spr { s: frames[(t * 8.0) as usize % 3], x: fire, y: c.ground - cell * 2.0, flip: (t * 3.0) as i32 % 2 == 0, tint: GREY, front: true });
                for k in 0..4 {
                    let s = (t * 0.7 + k as f32 / 4.0).fract();
                    p.props.push(Prop::Dot { x: fire + (s * 9.0 + k as f32).sin() * cell * 2.0, y: c.ground - cell * 9.0 - s * r * 2.0, color: if s > 0.5 { GREY } else { ORANGE }, front: false });
                }
            }
            if gather > 0.9 && t < 9.0 && j == 0 {
                let toast = seg(t, 2.0, 8.0);
                let mallow = if toast < 0.5 { WHITE } else if toast < 0.9 { TAN } else { BROWN };
                let (sx, sy) = c.at(p.dx + face * r * 0.8, r * 0.9);
                let tip = (fire - face * cell * 1.5, c.ground - cell * 8.0);
                p.props.push(Prop::Line { a: (sx, sy), b: tip, color: BROWN, front: true });
                p.props.push(Prop::Spr { s: BALL, x: tip.0, y: tip.1 + cell, flip: false, tint: mallow, front: true });
            } else if gather > 0.9 && t < 9.0 {
                p.dx += (t * 2.0 * PI / 2.2 + j as f32).sin() * cell * 1.5;
            }
            if (9.0..10.0).contains(&t) && j == 0 {
                p.scale = 1.0 + 0.1 * (1.0 - seg(t, 9.0, 9.6));
            }
            p.squash = 0.15 * gather;
            p.open = Some(0.5);
            p.gaze = Some((face * 1.2, 0.3));
        }
        Group::Tag => {
            // Everyone runs one way with "it" behind. At the far end it tags
            // someone and the whole pack turns and runs back the other way.
            let d = c.dur - 1.0;
            let ph = (t / d).min(1.0) * 2.0 * PI;
            let e = smooth(seg(t, 0.0, 0.6)) * (1.0 - smooth(seg(t, c.dur - 1.0, c.dur - 0.2)));
            let leg = if t < d * 0.25 || t >= d * 0.75 { 0 } else { 1 };
            // The chaser is the one at the back of the pack for this leg.
            let it_idx = if leg == 0 { 0 } else { n - 1 };
            let is_it = idx == it_idx;
            let rank = if is_it { 0.0 } else if leg == 0 { idx as f32 } else { (n - 1 - idx) as f32 };
            let run = ph.cos();
            let spot = mean + ph.sin() * r * 5.0 + run * r * if is_it { -1.6 } else { 0.9 * rank } + (idx as f32 - (n as f32 - 1.0) / 2.0) * r * 0.6;
            p.dx = (spot - c.home) * e;
            p.lift = (t * 10.0 + idx as f32).sin().abs() * r * 0.3 * run.abs() * e;
            p.gaze = Some((if run >= 0.0 { 1.4 } else { -1.4 }, 0.0));
            p.wide = !is_it && e > 0.5;
            if is_it && e > 0.5 {
                p.props.push(c.spr(EXCL, p.dx, c.head() + cell * 2.0).front().noflip());
            }
            if e > 0.5 && run.abs() < 0.15 {
                // The tag.
                p.squash = 0.3;
                if is_it {
                    p.props.push(c.spr(SPARK, p.dx + run.signum() * r, c.head()).front().noflip());
                }
            }
        }
        Group::Merge => {
            // One blob climbs into the other: one big largo, then they split.
            let into = smooth(seg(t, 0.4, 1.6)) * (1.0 - smooth(seg(t, 4.2, 5.2)));
            if idx == 0 {
                p.dx = toward * gap * into;
                p.scale = 1.0 - smooth(seg(t, 1.2, 1.7)) * (1.0 - smooth(seg(t, 4.2, 4.6)));
                p.lift = hop(t, 0.9, 1.6, r * 0.8) + hop(t, 4.4, 5.2, r * 0.8);
            } else {
                let big = smooth(seg(t, 1.4, 2.0)) * (1.0 - smooth(seg(t, 4.2, 4.8)));
                p.scale = 1.0 + 0.4 * big;
                p.squash = thud(t, 1.7, 0.6) + thud(t, 4.5, -0.4);
                p.lift = hop(t, 2.6, 3.1, r * 0.6) + hop(t, 3.3, 3.8, r * 0.6);
                p.open = (big > 0.5).then_some(0.5);
                if t > 4.4 && t < 5.0 {
                    p.props.push(c.spr(SPARK, toward * -r, c.head()).noflip());
                }
            }
            p.gaze = Some((toward * 1.2, -0.2));
        }
        Group::Sumo => {
            let stomp = thud(t, 0.4, 0.4) + thud(t, 0.9, 0.4);
            let charge = smooth(seg(t, 1.2, 1.7));
            let reach = (gap / 2.0 - r * 0.95).max(0.0);
            let push = if t > 1.7 && t < 3.8 { (t * 20.0).sin() * cell * 0.5 } else { 0.0 };
            let loser = idx == 1;
            let shove = if t > 3.8 { smooth(seg(t, 3.8, 4.3)) * r * 2.0 * if loser { -1.0 } else { 0.4 } } else { 0.0 };
            p.dx = (toward * reach * charge + toward * push + toward * shove) * (1.0 - smooth(seg(t, 4.8, 5.6)));
            p.squash = stomp - 0.2 * (t > 1.7 && t < 3.8) as u8 as f32 + if loser && t > 4.0 { 0.3 } else { 0.0 };
            p.p = Some(if t > 1.7 && t < 3.8 { 3.0 } else { 2.0 });
            p.open = Some(if t > 1.7 && t < 3.8 { 0.5 } else { 1.0 });
            p.gaze = Some((toward * 1.3, 0.0));
            if t > 5.4 {
                p.squash += 0.3 * (1.0 - seg(t, 5.4, 5.9)) * seg(t, 5.3, 5.5);
            }
        }
        Group::Seesaw => {
            let w = (t * 2.0 * PI / 1.6).sin() * smooth(seg(t, 0.4, 1.0)) * (1.0 - smooth(seg(t, 6.0, 6.7)));
            let amp = r * 1.2;
            let on = smooth(seg(t, 0.0, 0.4)) * (1.0 - smooth(seg(t, 6.0, 6.7)));
            p.lift = (amp * (1.0 + if idx == 0 { w } else { -w }) * 0.5 + cell * 2.0) * on;
            if idx == 0 {
                let (ax, ay) = c.at(0.0, (amp * (1.0 + w) * 0.5 + cell * 2.0) * on - cell);
                let (bx, by) = (other, c.ground - (amp * (1.0 - w) * 0.5 + cell * 2.0) * on + cell);
                p.props.push(Prop::Line { a: (ax, ay), b: (bx, by), color: TAN, front: true });
                let mid = (ax + bx) / 2.0;
                p.props.push(Prop::Line { a: (mid, (ay + by) / 2.0), b: (mid - cell * 2.0, c.ground), color: DARK, front: false });
                p.props.push(Prop::Line { a: (mid, (ay + by) / 2.0), b: (mid + cell * 2.0, c.ground), color: DARK, front: false });
            }
            p.open = Some(0.5);
            p.gaze = Some((toward * 1.2, if (idx == 0) == (w > 0.0) { 1.0 } else { -1.0 }));
        }
        Group::JumpRope => {
            // The two ends swing a rope; everyone in between jumps it.
            let ends = idx == 0 || idx == n - 1;
            let ph = t * 2.0 * PI / 0.9;
            let on = smooth(seg(t, 0.4, 1.0)) * (1.0 - smooth(seg(t, 6.0, 6.6)));
            if idx == 0 {
                let (a, b) = (homes[0] + r * 0.8, homes[n - 1] - r * 0.8);
                for k in 0..=16 {
                    let u = k as f32 / 16.0;
                    let x = lerp(a, b, u);
                    let y = c.ground - r * 0.9 - ph.sin() * (u * PI).sin() * r * 2.0 * on;
                    p.props.push(Prop::Dot { x, y, color: WHITE, front: ph.cos() > 0.0 });
                }
            }
            if ends {
                p.squash = 0.1 * ph.sin() * on;
            } else {
                // Jump as the rope sweeps under.
                let low = (ph.sin() < -0.2) as u8 as f32;
                p.lift = (-ph.sin()).max(0.0) * r * 1.1 * on * low;
                p.squash = 0.15 * ph.sin().max(0.0) * on;
            }
            p.open = Some(0.5);
        }
        Group::HideSeek => {
            // One counts with eyes shut, the rest hide in the bar; found one by one.
            let seeker = idx == 0;
            if seeker {
                p.open = (t < 3.0).then_some(0.0);
                if t < 3.0 {
                    let shown = ((t / 0.9) as usize).min(3);
                    for k in 0..shown {
                        p.props.push(c.dot(-r + k as f32 * cell * 2.0, c.head() + cell * 2.0, WHITE));
                    }
                }
                if t > 3.0 && t < 8.0 {
                    p.gaze = Some(((t * 1.6).sin() * 1.4, 0.0));
                    p.dx = (t * 1.1).sin() * r * 1.5 * (1.0 - seg(t, 7.0, 8.0));
                }
            } else {
                let found = 4.2 + (idx - 1) as f32 * 4.0 / (n - 1).max(1) as f32;
                let hide = smooth(seg(t, 0.5, 1.4)) * (1.0 - smooth(seg(t, found, found + 0.3)));
                p.lift = -r * 2.4 * hide + hop(t, found, found + 0.6, r * 1.0);
                p.sink = t < found + 0.2;
                p.gaze = Some(((t * 0.9 + idx as f32).sin() * 1.2, -0.5));
                if t > found && t < found + 0.8 {
                    p.props.push(c.spr(EXCL, r * 1.1, c.head() + cell).front().noflip());
                    p.wide = true;
                }
            }
        }
        Group::Snowballs => {
            let throws = [(0.5, 0), (1.4, 1), (2.2, 0), (2.9, 1), (3.7, 0), (4.4, 1)];
            for &(at, who) in &throws {
                let u = seg(t, at, at + 0.6);
                if t > at && t < at + 0.6 {
                    let from = homes[who];
                    let to = homes[1 - who];
                    let x = lerp(from, to, u);
                    let y = c.ground - c.head() - 4.0 * r * 1.2 * u * (1.0 - u);
                    if idx == 0 {
                        p.props.push(Prop::Spr { s: BALL, x, y, flip: false, tint: SNOW, front: true });
                    }
                }
                if who == idx {
                    p.squash += thud(t, at, -0.3);
                } else {
                    p.squash += thud(t, at + 0.6, 0.5);
                    if t > at + 0.6 && t < at + 1.0 {
                        for k in 0..4 {
                            let a = k as f32 * 1.6;
                            p.props.push(c.dot(a.cos() * r, c.head() * 0.8 + a.sin() * r * 0.6, SNOW));
                        }
                        p.open = Some(0.0);
                    }
                }
            }
            p.dx = toward * -cell * 2.0 * (t * 3.0).sin().abs() * (1.0 - seg(t, 5.0, 5.8));
            p.gaze = Some((toward * 1.3, -0.3));
            if t > 5.4 {
                p.lift = hop(t, 5.6, 6.2, r * 0.7);
                p.open = Some(0.5);
            }
        }
        Group::Copycat => {
            // The leader does a little routine; the other copies half a beat late.
            let lag = if idx == 0 { 0.0 } else { 0.5 };
            let u = t - 0.4 - lag;
            p.lift = hop(u, 0.0, 0.5, r * 0.9) + hop(u, 2.4, 2.9, r * 1.2);
            p.squash = thud(u, 0.5, 0.4) + if (0.9..1.5).contains(&u) { 0.5 } else { 0.0 } + if (1.6..2.2).contains(&u) { -0.4 } else { 0.0 };
            if (3.2..4.0).contains(&u) {
                p.tri = Some(0.3);
                p.rot = Some(seg(u, 3.2, 4.0) * 2.0 * PI);
            }
            p.gaze = Some(if idx == 0 { (toward * 0.8, 0.0) } else { (toward * 1.3, 0.0) });
            if idx == 1 && t > 4.8 {
                p.open = Some(0.5);
            }
        }
        Group::Photo => {
            // Squeeze together, smile, flash.
            let squeeze = smooth(seg(t, 0.3, 1.2)) * (1.0 - smooth(seg(t, 4.0, 4.8)));
            p.dx = (mean - c.home) * 0.35 * squeeze;
            p.lift = hop(t, 2.3, 2.9, r * 0.6);
            p.open = (t > 2.0 && t < 4.2).then_some(0.5);
            p.gaze = Some((0.0, -0.3));
            if idx == 0 && t > 2.6 && t < 3.0 {
                p.props.extend(ring(mean, c.ground - r * 2.5, r * 2.0 + seg(t, 2.6, 3.0) * r * 3.0, 20, WHITE, 0.0));
            }
            if idx == 0 && t > 0.3 && t < 2.6 {
                p.props.push(Prop::Spr { s: CAMERA, x: mean, y: c.ground - r * 2.8, flip: false, tint: GREY, front: true });
            }
        }
        Group::Dominoes => {
            // Stand up tall and square like dominoes, topple one after another
            // with a clack, then all spring back up together.
            let ready = smooth(seg(t, 0.0, 0.5)) * (1.0 - smooth(seg(t, 5.0, 5.6)));
            let fall_at = 0.8 + idx as f32 * 0.3;
            let down = smooth(seg(t, fall_at, fall_at + 0.2)) * (1.0 - smooth(seg(t, 4.0, 4.3)));
            p.p = Some(lerp(2.0, 5.0, ready));
            p.squash = (-0.4 * (1.0 - down) + 0.75 * down) * ready + thud(t, fall_at + 0.2, 0.15);
            p.dx = r * 0.9 * down;
            p.open = (down > 0.5).then_some(0.0);
            p.wide = t > fall_at - 0.15 && t < fall_at + 0.1;
            if t > fall_at + 0.2 && t < fall_at + 0.45 && idx + 1 < n {
                p.props.push(c.spr(SPARK, r * 1.6, r * 0.6).noflip());
            }
            p.lift = hop(t, 4.1, 4.7, r * 0.9);
            if t > 4.6 {
                p.open = Some(0.5);
            }
        }
        Group::Choir => {
            // Sing together, swaying in time, each taking a note in turn.
            let sway = (t * 2.0 * PI / 1.6).sin();
            p.dx = sway * cell * 1.5;
            p.squash = 0.12 * ((t * 2.0 * PI / 0.8) + idx as f32).sin();
            p.open = Some(0.0);
            let turn = ((t / 0.6) as usize) % n;
            if turn == idx && t < 5.2 {
                let age = (t / 0.6).fract();
                p.props.push(c.spr(NOTE, r * 0.4, c.head() + age * r).tint([WHITE, YELLOW, PINK, CYAN][idx % 4]).front().noflip());
                p.scale = 1.05;
            }
            if t > 5.2 {
                p.lift = hop(t, 5.2, 5.8, r * 0.8);
                p.open = Some(0.5);
                if idx == 0 {
                    p.props.push(Prop::Spr { s: BIG_STAR, x: mean, y: c.ground - r * 2.6, flip: false, tint: YELLOW, front: true });
                }
            }
        }
        _ => return None,
    }
    Some(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(t: f32, dur: f32) -> Ctx {
        Ctx { t, dur, r: 9.0, cell: 2.0, home: 500.0, ground: 29.0, bar_h: 32.0, below: 900.0, face: 1.0, seed: 0.37, body: 0xFF5050E0 }
    }

    /// Where the blob's center is, so a jump in any form shows up.
    fn center(p: &Pose, c: &Ctx) -> (f32, f32) {
        p.center.unwrap_or((c.home + p.dx, c.ground - c.r * 0.86 - p.lift))
    }

    #[test]
    fn sprites_are_rectangular() {
        let all: &[Sprite] = &[
            TARGET, BRICKS, CHEST, CHEST_OPEN, MONITOR, CHECK, BOARD, BOARD_FLIP, KITE, CANVAS, PICTURE, PANCAKE, DRUM, HAT,
            ROCKET, CHUTE, LOGS, DONUT, DONUT_BITE, DONUT_LAST, SHOWER, PUCK, NET, FIRE_A, FIRE_B, FIRE_C, SUN, CAMERA,
        ];
        for s in all {
            let w = s[0].len();
            assert!(s.iter().all(|row| row.len() == w), "ragged sprite {:?}", s);
        }
    }

    /// No frame-to-frame jumps: the blob moves, it never teleports, unless it
    /// is invisible at the time (Teleport, Rocket).
    #[test]
    fn activities_move_smoothly() {
        let mut bad = vec![];
        for &act in ALL {
            let d = act.duration();
            for face in [1.0, -1.0] {
                let mut last: Option<((f32, f32), f32)> = None;
                let mut t = 0.0;
                while t <= d {
                    let mut c = ctx(t, d);
                    c.face = face;
                    let p = solo(act, &c).unwrap_or_else(|| crate::activities::solo(act, &c));
                    let now = center(&p, &c);
                    if let Some((prev, scale)) = last {
                        let jump = ((now.0 - prev.0).powi(2) + (now.1 - prev.1).powi(2)).sqrt();
                        let visible = scale > 0.05 && p.scale > 0.05;
                        // Fast moves are fine (a launch, a fall); a whole body width in 20 ms is not.
                        if visible && jump >= 9.0 * 1.6 {
                            bad.push(format!("{:?} jumps {jump:.1} at {t:.2} (face {face})", act));
                        }
                    }
                    last = Some((now, p.scale));
                    t += 0.02;
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }

    #[test]
    fn extras_are_finite_and_gone_at_the_end() {
        for &act in ALL {
            let d = act.duration();
            let mut t = 0.0;
            while t <= d {
                let p = crate::activities::solo(act, &ctx(t, d));
                for e in &p.extra {
                    assert!(e.dx.is_finite() && e.up.is_finite() && e.r.is_finite() && e.r >= 0.0, "{:?} at {t}", act);
                }
                t += 0.05;
            }
            let p = crate::activities::solo(act, &ctx(d, d));
            assert!(p.extra.iter().all(|e| e.r < 0.01), "{:?} leaves a piece of itself behind", act);
        }
    }

    #[test]
    fn groups_work_at_every_size_and_end_home() {
        let homes = [380.0, 440.0, 500.0, 560.0, 620.0, 680.0];
        for &g in GROUPS {
            let d = g.duration();
            let sizes: Vec<usize> = if g.pair() { vec![2] } else { (g.min()..=6).collect() };
            for n in sizes {
                let members = &homes[..n];
                for (i, &h) in members.iter().enumerate() {
                    let mut last: Option<(f32, f32)> = None;
                    let mut t = 0.0;
                    while t <= d {
                        let mut c = ctx(t, d);
                        c.home = h;
                        c.face = if i == 0 { 1.0 } else { -1.0 };
                        let p = crate::activities::group(g, &c, i, members);
                        assert!(p.dx.is_finite() && p.lift.is_finite() && p.squash.is_finite() && p.scale.is_finite(), "{:?}", g);
                        let now = center(&p, &c);
                        if let Some(prev) = last {
                            let jump = ((now.0 - prev.0).powi(2) + (now.1 - prev.1).powi(2)).sqrt();
                            assert!(jump < 9.0 * 1.6 || p.scale < 0.05, "{:?} member {i}/{n} jumps {jump:.1} at {t:.2}", g);
                        }
                        last = Some(now);
                        t += 0.02;
                    }
                    let mut c = ctx(d, d);
                    c.home = h;
                    let p = crate::activities::group(g, &c, i, members);
                    assert!(p.dx.abs() < 0.01 && p.lift.abs() < 0.01, "{:?} member {i}/{n} ends away", g);
                }
            }
        }
    }
}
