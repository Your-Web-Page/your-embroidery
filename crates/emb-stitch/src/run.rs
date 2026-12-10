//! Running stitches: single, double and triple (bean).

use kurbo::Vec2;

use crate::geometry::{Polyline, resample};
use crate::settings::{DoubleSettings, RunSettings};
use crate::{Stitch, StitchKind};

/// Turns sharper than this keep a penetration exactly on the corner.
pub const CORNER_DEG: f64 = 25.0;

/// One pass along the path, a penetration about every `length` mm and on every sharp corner.
pub fn single(path: &Polyline, s: &RunSettings) -> Vec<Stitch> {
    resample(&path.vertices(), s.length, CORNER_DEG).into_iter().map(|p| Stitch::new(p, StitchKind::Top)).collect()
}

/// Bean stitch: every stitch of a single run sewn forward, back and forward again, so the line
/// is three threads thick.
pub fn triple(path: &Polyline, s: &RunSettings) -> Vec<Stitch> {
    let base = single(path, s);
    let Some(first) = base.first().copied() else { return vec![] };
    let mut out = vec![first];
    for w in base.windows(2) {
        out.extend([w[1], w[0], w[1]]);
    }
    out
}

/// Double run: the path sewn out along one side of itself and back along the other, `s.width` mm
/// apart, so the line is two threads side by side in one pass (out and back with one turn).
pub fn double(path: &Polyline, r: &RunSettings, s: &DoubleSettings) -> Vec<Stitch> {
    let pts = resample(&path.vertices(), r.length, CORNER_DEG);
    if pts.len() < 2 {
        return vec![];
    }
    let half = if s.width.is_finite() { s.width.clamp(0.0, 5.0) } else { 0.8 } / 2.0;
    let at = |i: usize| pts.get(i).copied().unwrap_or_default();
    let unit = |v: Vec2| {
        let len = v.hypot();
        if len.is_finite() && len > 1e-12 { v / len } else { Vec2::ZERO }
    };
    // Left of travel (y down) at each point: the average of the segments either side of it.
    let normals: Vec<Vec2> = (0..pts.len())
        .map(|i| {
            let prev = unit(at(i) - at(i.saturating_sub(1)));
            let next = unit(at((i + 1).min(pts.len() - 1)) - at(i));
            let sum = prev + next;
            let t = if unit(sum) == Vec2::ZERO { next } else { unit(sum) };
            Vec2::new(t.y, -t.x)
        })
        .collect();
    let mut out: Vec<Stitch> = pts.iter().zip(&normals).map(|(p, n)| Stitch::new(*p + *n * half, StitchKind::Top)).collect();
    out.extend(pts.iter().zip(&normals).rev().map(|(p, n)| Stitch::new(*p - *n * half, StitchKind::Top)));
    out
}

/// A running stitch along a chain of points, kind as given (used for underlay and travel).
pub fn along(pts: &[kurbo::Point], length: f64, kind: StitchKind) -> Vec<Stitch> {
    resample(pts, length, CORNER_DEG).into_iter().map(|p| Stitch::new(p, kind)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Point;

    #[test]
    fn single_spaces_stitches_and_closes_rings() {
        let ring = Polyline::new(vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(10.0, 10.0), Point::new(0.0, 10.0)], true);
        let st = single(&ring, &RunSettings::default());
        assert_eq!(st.first().map(|s| s.point()), st.last().map(|s| s.point()));
        for w in st.windows(2) {
            let d = w[0].point().distance(w[1].point());
            assert!(d > 2.0 && d < 3.0, "{d}");
        }
    }

    #[test]
    fn double_sews_out_and_back_two_threads_wide() {
        let line = Polyline::new(vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)], false);
        let one = single(&line, &RunSettings::default());
        let st = double(&line, &RunSettings::default(), &DoubleSettings::default());
        assert_eq!(st.len(), 2 * one.len());
        // Half the stitches are 0.4 mm above the line, half 0.4 mm below it.
        let above = st.iter().filter(|s| (s.y + 0.4).abs() < 1e-9).count();
        assert_eq!(above, one.len());
        assert_eq!(st.iter().filter(|s| (s.y - 0.4).abs() < 1e-9).count(), one.len());
        // Out along the top, back along the bottom: the passes run opposite ways.
        assert!(st.first().is_some_and(|s| s.x == 0.0) && st.last().is_some_and(|s| s.x == 0.0));
        assert!(st.iter().all(|s| s.kind == StitchKind::Top));
        assert!(double(&Polyline::new(vec![Point::new(0.0, 0.0)], false), &RunSettings::default(), &DoubleSettings::default()).is_empty());
    }

    #[test]
    fn triple_has_three_threads_per_stitch() {
        let line = Polyline::new(vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0)], false);
        let one = single(&line, &RunSettings::default()).len();
        assert_eq!(triple(&line, &RunSettings::default()).len(), 1 + 3 * (one - 1));
    }
}
