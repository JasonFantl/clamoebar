//! Room on the bar. Blobs roam the free stretches of the bar, and each claims
//! the interval it is using. Claims never overlap, which is what keeps blobs,
//! their props and their subagents from being drawn over each other.

use crate::activities::{self as acts, Act, Ctx, Group, Pose, Prop};

pub type Span = (f32, f32);

pub fn hull(a: Span, b: Span) -> Span {
    (a.0.min(b.0), a.1.max(b.1))
}

pub fn overlaps(a: Span, b: Span) -> bool {
    a.0 < b.1 - 0.01 && b.0 < a.1 - 0.01
}

/// Every position where something reaching `left` and `right` of itself fits
/// in a zone without touching anything taken, as intervals.
pub fn spots(zones: &[Span], taken: &[Span], left: f32, right: f32) -> Vec<Span> {
    let mut taken = taken.to_vec();
    taken.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut out = vec![];
    for &(lo, hi) in zones {
        let mut from = lo;
        for &(a, b) in taken.iter().chain([&(hi, hi)]) {
            let to = a.min(hi);
            if to - from >= left + right {
                out.push((from + left, to - right));
            }
            from = from.max(b);
        }
    }
    out
}

/// The position nearest to `x` in any of these intervals.
pub fn nearest(spots: &[Span], x: f32) -> Option<f32> {
    spots.iter().map(|s| x.clamp(s.0, s.1)).min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
}

/// A position picked evenly from all of these intervals, `u` in [0, 1).
pub fn anywhere(spots: &[Span], u: f32) -> Option<f32> {
    let total: f32 = spots.iter().map(|s| s.1 - s.0).sum();
    let mut left = u * total;
    for s in spots {
        if left <= s.1 - s.0 {
            return Some(s.0 + left);
        }
        left -= s.1 - s.0;
    }
    spots.last().map(|s| s.1)
}

fn prop_span(p: &Prop, cell: f32) -> Option<Span> {
    let (x, half, y) = match p {
        Prop::Spr { s, x, y, .. } => (*x, (s[0].len() as f32 / 2.0 + 0.5) * cell, *y),
        Prop::Line { a, b, .. } => return Some((a.0.min(b.0) - cell, a.0.max(b.0) + cell)),
        Prop::Dot { x, y, .. } => (*x, cell, *y),
        Prop::Label { text, x, y, .. } => (*x, (text.len() as f32 * 2.0 + 3.0) * cell, *y),
        Prop::Disk { x, y, r, .. } => (*x, r + cell, y + r),
    };
    // Off the top of the screen, nobody can see it.
    (y >= 0.0).then_some((x - half, x + half))
}

/// Everything this pose draws, left to right.
pub fn pose_span(p: &Pose, c: &Ctx) -> Option<Span> {
    let mut span: Option<Span> = None;
    let mut add = |s: Span| span = Some(span.map_or(s, |t| hull(t, s)));
    if p.scale > 0.05 {
        let (x, y) = p.center.unwrap_or((c.home + p.dx, c.ground - c.r * 0.86 - p.lift));
        let sy = (1.0 - 0.62 * p.squash).clamp(0.3, 1.8);
        let half = c.r * p.scale * sy.powf(-0.75).min(2.4) * 1.1 + c.cell;
        if y > -c.r * 2.0 {
            add((x - half, x + half));
        }
    }
    for e in &p.extra {
        let half = c.r * e.r * 1.15 + c.cell;
        add((c.home + e.dx - half, c.home + e.dx + half));
    }
    p.props.iter().filter_map(|p| prop_span(p, c.cell)).for_each(add);
    span
}

/// Fine enough to catch fast props, with a margin for what falls between.
const STEP: f32 = 1.0 / 60.0;

fn sample(dur: f32, mut pose: impl FnMut(f32) -> Option<Span>) -> Option<Span> {
    (0..=(dur / STEP) as usize).filter_map(|k| pose((k as f32 * STEP).min(dur))).reduce(hull).map(|s| (s.0 - 2.0, s.1 + 2.0))
}

/// How far a solo activity reaches, absolute, including its props.
pub fn act_span(act: Act, c: &Ctx) -> Span {
    sample(act.duration(), |t| {
        let c = Ctx { t, dur: act.duration(), ..*c };
        pose_span(&acts::solo(act, &c), &c)
    })
    .unwrap_or((c.home, c.home))
}

/// How far a whole group activity reaches, absolute.
pub fn group_span(kind: Group, c: &Ctx, homes: &[f32]) -> Span {
    sample(kind.duration(), |t| {
        (0..homes.len())
            .filter_map(|i| {
                let face = if i == 0 { 1.0 } else { -1.0 };
                let c = Ctx { t, dur: kind.duration(), home: homes[i], face, ..*c };
                pose_span(&acts::group(kind, &c, i, homes), &c)
            })
            .reduce(hull)
    })
    .unwrap_or((homes[0], homes[homes.len() - 1]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spots_avoid_everything_taken() {
        let zones = [(0.0, 100.0), (200.0, 300.0)];
        assert_eq!(spots(&zones, &[], 10.0, 10.0), vec![(10.0, 90.0), (210.0, 290.0)]);
        // Unsorted, overlapping, straddling an edge, and covering a whole zone.
        let taken = [(60.0, 70.0), (20.0, 40.0), (30.0, 65.0), (190.0, 310.0)];
        assert_eq!(spots(&zones, &taken, 10.0, 10.0), vec![(10.0, 10.0), (80.0, 90.0)]);
        assert!(spots(&zones, &[], 60.0, 60.0).is_empty());
    }

    #[test]
    fn picks_land_inside_the_spots() {
        let s = [(10.0, 20.0), (50.0, 90.0)];
        for k in 0..100 {
            let x = anywhere(&s, k as f32 / 100.0).unwrap();
            assert!(s.iter().any(|s| x >= s.0 && x <= s.1));
        }
        assert_eq!(nearest(&s, 30.0), Some(20.0));
        assert_eq!(nearest(&s, 60.0), Some(60.0));
        assert_eq!(anywhere(&[], 0.5), None);
    }
}
