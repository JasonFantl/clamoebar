//! Pixel blobs: a metaball field sampled on a coarse grid.
//!
//! Every ball adds a smooth bump of field that falls to zero at twice its
//! radius. A grid cell is part of the blob when the summed field at its center
//! crosses a threshold. Two balls far apart are two blobs; bring them close and
//! their fields add up between them, so a neck forms and they merge; pull them
//! apart and the neck pinches off. Budding and re-absorbing need no special code.
//!
//! Shape: each ball measures distance with a superellipse norm (p = 2 is a
//! circle, larger p is squarer), can be rotated, and its radius varies with
//! angle as a sum of a few waves (a strong 3-lobe wave is a triangle).
//!
//! The grid is fixed to the screen, not the blob, so pixels never shimmer:
//! a moving blob steps from cell to cell like a sprite.

use crate::scene::Paint;

/// Field of a single ball at its own radius: (1 - 0.5^2)^3.
const THRESHOLD: f32 = 0.421_875;
const INK: u32 = 0xFF1C1A22;
/// The working wave. Light, so it stands out on every body color and on the
/// black bar, where mid-grey all but vanished.
const WAVE: u32 = 0xFFDDE2EA;
/// Seconds from one wave to the next.
const WAVE_EVERY: f32 = 1.1;
/// The part of that spent crossing the body. For the rest, the outline is lit.
const WAVE_INSIDE: f32 = 0.68;
const WHITE: u32 = 0xFFFFFFFF;

#[derive(Clone, Copy, Debug)]
pub struct Wave {
    /// Lobes around the edge: 2 is an oval, 3 a triangle, 5+ a ripple.
    pub k: u32,
    /// Fraction of the radius.
    pub amp: f32,
    /// Where the lobes point, radians.
    pub phase: f32,
}

/// Two white pixel eyes on a ball.
#[derive(Clone, Copy, Debug)]
pub struct Eyes {
    /// Gaze, in cells: -1 is left (or up), 1 is right (or down).
    pub gx: f32,
    pub gy: f32,
    /// 1 open, about 0.5 half-lidded, 0 shut.
    pub open: f32,
    /// Startled: one cell taller.
    pub wide: bool,
    /// Tiny eyes for subagents: one cell each.
    pub tiny: bool,
}

#[derive(Clone, Debug)]
pub struct Ball {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    /// Squash and stretch: sx > 1 is wide, sy < 1 is flat.
    pub sx: f32,
    pub sy: f32,
    /// Superellipse exponent: 2 is round, 6 is nearly square.
    pub p: f32,
    /// Shape rotation, radians.
    pub rot: f32,
    pub waves: Vec<Wave>,
    /// Pulse clock in seconds. When set, light waves run out from the center
    /// and light up the outline: this is how "working" reads at a glance.
    pub pulse: Option<f32>,
    pub eyes: Option<Eyes>,
}

pub struct Style {
    pub fill: u32,
    /// Darker edge cells inside the blob.
    pub rim: u32,
    /// Highlight cells.
    pub light: u32,
    /// One-cell outline. None is plain ink.
    pub outline: Option<u32>,
    /// Logical pixels per cell.
    pub cell: i32,
    /// No cell below this y is drawn: blobs sit flat on the ground.
    pub ground: f32,
}

impl Ball {
    pub fn round(x: f32, y: f32, r: f32) -> Ball {
        Ball { x, y, r, sx: 1.0, sy: 1.0, p: 2.0, rot: 0.0, waves: vec![], pulse: None, eyes: None }
    }

    /// Largest distance from the center the surface can reach.
    fn reach(&self) -> f32 {
        let wob: f32 = self.waves.iter().map(|w| w.amp.abs()).sum();
        // A square's corner is sqrt(2) further out than its side.
        let corner = if self.p > 2.5 { 1.42 } else { 1.0 };
        2.0 * self.r * (1.0 + wob) * self.sx.max(self.sy) * corner
    }
}

/// Per-frame constants for one ball.
struct Prepared {
    x: f32,
    y: f32,
    inv_sx: f32,
    inv_sy: f32,
    cos_r: f32,
    sin_r: f32,
    p: f32,
    reach2: f32,
    inv_2r: f32,
    waves: Vec<(u32, f32, f32, f32)>,
}

impl Prepared {
    fn new(b: &Ball) -> Prepared {
        let reach = b.reach();
        // A square of half-width r is bigger than a circle of radius r; shrink it a little.
        let squareness = ((b.p - 2.0) / 4.0).clamp(0.0, 1.0);
        let r = b.r * (1.0 - 0.12 * squareness);
        Prepared {
            x: b.x,
            y: b.y,
            inv_sx: 1.0 / b.sx.max(0.05),
            inv_sy: 1.0 / b.sy.max(0.05),
            cos_r: b.rot.cos(),
            sin_r: b.rot.sin(),
            p: b.p.max(1.0),
            reach2: reach * reach,
            inv_2r: 1.0 / (2.0 * r.max(0.01)),
            waves: b.waves.iter().map(|w| (w.k, w.amp, w.phase.cos(), w.phase.sin())).collect(),
        }
    }

    fn field(&self, px: f32, py: f32) -> f32 {
        let (rx, ry) = (px - self.x, py - self.y);
        if rx * rx + ry * ry > self.reach2 {
            return 0.0;
        }
        let (sx, sy) = (rx * self.inv_sx, ry * self.inv_sy);
        // Into the shape's own frame.
        let dx = sx * self.cos_r + sy * self.sin_r;
        let dy = -sx * self.sin_r + sy * self.cos_r;
        let d = if (self.p - 2.0).abs() < 1e-3 {
            (dx * dx + dy * dy).sqrt()
        } else {
            (dx.abs().powf(self.p) + dy.abs().powf(self.p)).powf(1.0 / self.p)
        };
        let mut scale = 1.0;
        if !self.waves.is_empty() && d > 1e-4 {
            let theta = dy.atan2(dx);
            for &(k, amp, cp, sp) in &self.waves {
                let a = k as f32 * theta;
                // sin(a + phase)
                scale += amp * (a.sin() * cp + a.cos() * sp);
            }
        }
        let t = (d * self.inv_2r / scale.max(0.1)).powi(2);
        if t >= 1.0 {
            0.0
        } else {
            let u = 1.0 - t;
            u * u * u
        }
    }
}

impl Ball {
    /// How far out the wave is: 0 at the middle, 1 at the edge. None while it
    /// is out on the outline, or if there is none.
    fn wave_at(&self) -> Option<f32> {
        let u = self.pulse?.rem_euclid(WAVE_EVERY) / WAVE_EVERY;
        (u < WAVE_INSIDE).then_some(u / WAVE_INSIDE)
    }

    fn outline_lit(&self) -> bool {
        self.pulse.is_some() && self.wave_at().is_none()
    }
}

/// Distance from a ball's middle as a fraction of the way to its edge, along
/// its real shape (square, triangle, squashed), from its field there.
fn fraction_out(field: f32) -> f32 {
    2.0 * (1.0 - field.max(0.0).cbrt()).max(0.0).sqrt()
}

/// Logical bounding box of everything `draw` could touch, snapped to the grid.
pub fn bounds(balls: &[Ball], style: &Style) -> (f32, f32, f32, f32) {
    let c = style.cell as f32;
    let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for ball in balls {
        let reach = ball.reach() * 0.75 + 2.0 * c;
        b.0 = b.0.min(ball.x - reach);
        b.1 = b.1.min(ball.y - reach);
        b.2 = b.2.max(ball.x + reach);
        b.3 = b.3.max(ball.y + reach);
    }
    b.3 = b.3.min(style.ground + c);
    ((b.0 / c).floor() * c, (b.1 / c).floor() * c, (b.2 / c).ceil() * c, (b.3 / c).ceil() * c)
}

/// Draw one creature: all its balls share one field, so they merge.
pub fn draw(p: &mut impl Paint, balls: &[Ball], style: &Style) {
    if balls.iter().all(|b| b.r <= 0.5) {
        return;
    }
    // A ball shrunk to nothing (teleporting, inside a rocket) adds no field.
    let kept: Vec<Ball>;
    let balls = if balls.iter().any(|b| b.r <= 0.5) {
        kept = balls.iter().filter(|b| b.r > 0.5).cloned().collect();
        &kept[..]
    } else {
        balls
    };
    let prepared: Vec<Prepared> = balls.iter().map(Prepared::new).collect();
    let c = style.cell.max(1);
    let cf = c as f32;
    let (x0, y0, x1, y1) = bounds(balls, style);
    let (gx0, gy0) = ((x0 / cf) as i32, (y0 / cf) as i32);
    let (gw, gh) = (((x1 - x0) / cf) as i32 + 1, ((y1 - y0) / cf) as i32 + 1);
    if gw <= 0 || gh <= 0 || gw * gh > 400_000 {
        return;
    }
    let ground_row = (style.ground / cf).floor() as i32;

    // Pass 1: which cells are inside, and which ball owns each.
    let n = (gw * gh) as usize;
    let mut owner = vec![u8::MAX; n];
    for gy in 0..gh {
        let row = gy0 + gy;
        if row >= ground_row {
            break;
        }
        let ly = (row as f32 + 0.5) * cf;
        for gx in 0..gw {
            let lx = ((gx0 + gx) as f32 + 0.5) * cf;
            let (mut f, mut best, mut best_f) = (0.0, 0usize, 0.0);
            for (i, b) in prepared.iter().enumerate() {
                let g = b.field(lx, ly);
                f += g;
                if g > best_f {
                    best_f = g;
                    best = i;
                }
            }
            if f >= THRESHOLD {
                owner[(gy * gw + gx) as usize] = best.min(254) as u8;
            }
        }
    }
    let inside = |gx: i32, gy: i32| gx >= 0 && gy >= 0 && gx < gw && gy < gh && owner[(gy * gw + gx) as usize] != u8::MAX;

    // Pass 2: paint.
    let outline = style.outline.unwrap_or(INK);
    // A status outline always wins over the wave.
    let any_lit = style.outline.is_none() && balls.iter().any(Ball::outline_lit);
    // What was under each cell the wave painted, so the eyes can clear it.
    let mut under: Vec<Option<u32>> = vec![None; n];
    for gy in 0..gh {
        for gx in 0..gw {
            let (lx, ly) = ((gx0 + gx) * c, (gy0 + gy) * c);
            let edge_n = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().filter(|(dx, dy)| !inside(gx + dx, gy + dy)).count();
            if !inside(gx, gy) {
                // Outline: an outside cell touching the blob. Never below the ground.
                if gy0 + gy < ground_row && 4 - edge_n > 0 {
                    let (cx, cy) = (lx as f32 + cf / 2.0, ly as f32 + cf / 2.0);
                    let lit = any_lit && {
                        let fields = prepared.iter().map(|b| b.field(cx, cy));
                        let nearest = fields.enumerate().max_by(|a, b| a.1.total_cmp(&b.1));
                        nearest.is_some_and(|(i, _)| balls[i].outline_lit())
                    };
                    p.rect(lx, ly, c, c, if lit { WAVE } else { outline });
                }
                continue;
            }
            let at = (gy * gw + gx) as usize;
            let b = &balls[owner[at] as usize];
            let (cx, cy) = (lx as f32 + cf / 2.0, ly as f32 + cf / 2.0);
            let mut color = style.fill;
            // Rim: inside cells on the edge, darker, but not on the ground line.
            let on_ground = gy0 + gy == ground_row - 1;
            let rim_n = [(1, 0), (-1, 0), (0, -1)].iter().filter(|(dx, dy)| !inside(gx + dx, gy + dy)).count()
                + usize::from(!on_ground && !inside(gx, gy + 1));
            if rim_n > 0 {
                color = style.rim;
            } else if b.r >= cf * 6.0 && b.eyes.is_some_and(|e| !e.tiny) {
                // Highlight: a small patch up and to the left of the center. Only on
                // big blobs; on small ones it would read as a third eye.
                let (hx, hy) = (cx - (b.x - b.r * 0.38 * b.sx), cy - (b.y - b.r * 0.45 * b.sy));
                if hx * hx + hy * hy < (b.r * 0.24).max(cf * 0.8).powi(2) {
                    color = style.light;
                }
            }
            // The wave: a ring in the shape of the body, about two cells thick,
            // less on small ones, where that would be most of the body.
            if let Some(ring) = b.wave_at() {
                let half = (cf * 1.05).min(b.r * 0.24).max(b.r * 0.1) / b.r;
                let out = fraction_out(prepared[owner[at] as usize].field(cx, cy));
                if (out - ring).abs() < half || (rim_n > 0 && ring > 1.0 - half) {
                    under[at] = Some(color);
                    color = WAVE;
                }
            }
            p.rect(lx, ly, c, c, color);
        }
    }

    // Pass 3: eyes, only where there is blob under them.
    for (i, b) in balls.iter().enumerate() {
        let Some(e) = b.eyes else { continue };
        let paint_cell = |p: &mut dyn FnMut(i32, i32, u32), col: i32, row: i32, color: u32| {
            let (gx, gy) = (col - gx0, row - gy0);
            if inside(gx, gy) && owner[(gy * gw + gx) as usize] as usize == i {
                p(col, row, color);
            }
        };
        let mut put = |col: i32, row: i32, color: u32| p.rect(col * c, row * c, c, c, color);
        // Eyes sit a bit above center, spread with the body, and shift with the gaze.
        // They grow with the body: one cell wide on a normal blob, more on a giant.
        let ew = if e.tiny { 1 } else { ((b.r / cf / 9.0).round() as i32).max(1) };
        let (gzx, gzy) = (e.gx.clamp(-1.5, 1.5) * cf * ew as f32, e.gy.clamp(-1.0, 1.0) * cf * ew as f32);
        let sep = (b.r * 0.34 * b.sx).max(cf * (1.0 + ew as f32));
        let ey = b.y - b.r * 0.12 * b.sy + gzy;
        let left = ((b.x + gzx - sep) / cf).floor() as i32 - (ew - 1) / 2;
        let right = (((b.x + gzx + sep) / cf).floor() as i32 - (ew - 1) / 2).max(left + ew + 1);
        let bottom = (ey / cf).floor() as i32;
        let tall = if e.tiny || b.sy < 0.55 { 1 } else if e.wide { 3 } else { 2 };
        // White eyes would vanish into a light wave: keep a margin of body
        // color around them. Subagents are too small to spare one.
        if !e.tiny {
            for col in [left, right] {
                for x in col - 1..=col + ew {
                    for y in bottom - tall * ew..=bottom + 1 {
                        let (gx, gy) = (x - gx0, y - gy0);
                        let corner = (x < col || x >= col + ew) && (y > bottom || y <= bottom - tall * ew);
                        if !corner && inside(gx, gy) {
                            if let Some(color) = under[(gy * gw + gx) as usize] {
                                put(x, y, color);
                            }
                        }
                    }
                }
            }
        }
        for col in [left, right] {
            for dx in 0..ew {
                if e.open >= 0.75 {
                    for k in 0..tall * ew {
                        paint_cell(&mut put, col + dx, bottom - k, WHITE);
                    }
                } else if e.open >= 0.25 {
                    for k in 0..ew {
                        paint_cell(&mut put, col + dx, bottom - k, WHITE);
                    }
                } else {
                    // Shut: a dark lid line.
                    paint_cell(&mut put, col + dx, bottom, INK);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn single_ball_surface_is_at_its_radius() {
        let b = Prepared::new(&Ball::round(0.0, 0.0, 10.0));
        assert!((b.field(10.0, 0.0) - THRESHOLD).abs() < 1e-4);
        assert!(b.field(9.0, 0.0) > THRESHOLD);
        assert!(b.field(11.0, 0.0) < THRESHOLD);
        assert_eq!(b.field(20.5, 0.0), 0.0);
    }

    /// Counts cells of each color.
    #[derive(Default)]
    struct Cells(std::collections::HashMap<(i32, i32), u32>);

    impl Paint for Cells {
        fn rect(&mut self, x: i32, y: i32, _: i32, _: i32, argb: u32) {
            self.0.insert((x, y), argb);
        }
        fn blend_px(&mut self, _: i32, _: i32, _: u32, _: f32) {}
    }

    impl Cells {
        fn count(&self, color: u32) -> usize {
            self.0.values().filter(|c| **c == color).count()
        }
    }

    fn drawn(pulse: Option<f32>, outline: Option<u32>, shape: impl Fn(&mut Ball)) -> Cells {
        let mut b = Ball::round(50.0, 50.0, 9.0);
        b.pulse = pulse;
        b.eyes = Some(Eyes { gx: 0.0, gy: 0.0, open: 1.0, wide: false, tiny: false });
        shape(&mut b);
        let mut cells = Cells::default();
        draw(&mut cells, &[b], &Style { fill: 1, rim: 2, light: 3, outline, cell: 2, ground: 1.0e6 });
        cells
    }

    /// "Working" has to be readable at bar size at any moment, whatever shape
    /// the blob is in, and "done" must never look like it.
    #[test]
    fn the_working_wave_is_always_visible() {
        let shapes: [(&str, fn(&mut Ball)); 4] = [
            ("round", |_| {}),
            ("flat", |b| (b.sx, b.sy) = (1.5, 0.55)),
            ("square", |b| (b.p, b.rot) = (6.0, 0.4)),
            ("triangle", |b| b.waves = vec![Wave { k: 3, amp: 0.3, phase: 0.0 }]),
        ];
        for (name, shape) in shapes {
            let (mut lit, mut frames) = (0, 0);
            for k in 0..66 {
                let cells = drawn(Some(k as f32 / 60.0), None, shape);
                frames += 1;
                lit += usize::from(cells.count(WAVE) >= 4);
                // Both eyes stay readable: white, with none of the wave touching their sides.
                let eyes: Vec<(i32, i32)> = cells.0.iter().filter(|c| *c.1 == WHITE).map(|c| *c.0).collect();
                assert!(eyes.len() >= 2, "{name} {k}: eyes gone");
                if name == "round" {
                    for (x, y) in eyes {
                        assert!([-2, 2].iter().all(|dx| cells.0.get(&(x + dx, y)) != Some(&WAVE)), "{name} {k}: wave against an eye");
                    }
                }
            }
            assert!(lit * 100 >= frames * 85, "{name}: only visible in {lit} of {frames} frames");
            // The whole outline lights up at the end of each wave.
            let end = drawn(Some(WAVE_EVERY * 0.9), None, shape);
            assert!(end.count(WAVE) >= 16 && end.count(INK) == 0, "{name}: outline not fully lit");
            // Done and asking never show it, even with a pulse (a subagent
            // budding from a finished parent).
            assert_eq!(drawn(None, Some(5), shape).count(WAVE), 0);
            assert_eq!(drawn(Some(WAVE_EVERY * 0.9), Some(5), shape).count(WAVE), 0, "{name}: status outline hidden");
        }
    }

    #[test]
    fn close_balls_merge_and_far_balls_split() {
        let mid = |gap: f32| {
            let a = Prepared::new(&Ball::round(0.0, 0.0, 10.0));
            let b = Prepared::new(&Ball::round(gap, 0.0, 6.0));
            a.field(gap * 0.55, 0.0) + b.field(gap * 0.55, 0.0)
        };
        assert!(mid(16.0) > THRESHOLD, "a bud next to the body is joined by a neck");
        assert!(mid(40.0) < THRESHOLD, "a bud far away is separate");
    }

    #[test]
    fn square_reaches_its_corners() {
        let mut sq = Ball::round(0.0, 0.0, 10.0);
        sq.p = 8.0;
        let (round, square) = (Prepared::new(&Ball::round(0.0, 0.0, 10.0)), Prepared::new(&sq));
        // The point at 45 degrees, 10.5 out: outside a circle, inside a square.
        let corner = 10.0 / 2f32.sqrt() * 1.05;
        assert!(round.field(corner, corner) < THRESHOLD);
        assert!(square.field(corner, corner) > THRESHOLD);
    }

    #[test]
    fn triangle_points_up() {
        let mut tri = Ball::round(0.0, 0.0, 10.0);
        tri.waves = vec![Wave { k: 3, amp: 0.3, phase: 0.0 }];
        let b = Prepared::new(&tri);
        // Screen y grows down: the top vertex is at negative y.
        assert!(b.field(0.0, -12.0) > THRESHOLD, "vertex up");
        assert!(b.field(0.0, 9.0) < THRESHOLD, "flat side down");
    }
}

