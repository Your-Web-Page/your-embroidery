//! Tatami stroke: the band along a path, `width` mm wide, filled with tatami rows that run across
//! it. It is what a running stitch would be if the stroke had a body: a column sewn as a fill, so
//! a wide stroke drapes like fabric instead of lying like a cord.
//!
//! The band is the path offset half the width to each side, joined into one closed ring (flat ends).
//! Rows run at right angles to the path's overall direction, `spacing` mm apart, and are sewn by
//! the tatami fill ([`crate::fill::tatami`]), with its underlay.

use kurbo::{Point, Vec2};

use crate::Stitch;
use crate::fill;
use crate::geometry::Polyline;
use crate::settings::{FillSettings, TatamiStrokeSettings};

/// The band along `path`: `width` mm wide, as one closed ring (the left side, then the right back).
fn band(path: &Polyline, width: f64) -> Option<Polyline> {
    let mut pts: Vec<Point> = path.vertices().into_iter().filter(|p| p.x.is_finite() && p.y.is_finite()).collect();
    pts.dedup_by(|a, b| a.distance(*b) < 1e-9);
    if pts.len() < 2 {
        return None;
    }
    let width = if width.is_finite() { width.clamp(0.1, 40.0) } else { 3.0 };
    let half = width / 2.0;
    let n = pts.len();
    let at = |i: usize| pts.get(i).or_else(|| pts.last()).copied().unwrap_or_default();
    let unit = |v: Vec2| {
        let len = v.hypot();
        if len.is_finite() && len > 1e-12 { v / len } else { Vec2::ZERO }
    };
    // Left of travel (y down) at each point: the average of the segments either side of it.
    let normals: Vec<Vec2> = (0..n)
        .map(|i| {
            let sum = unit(at(i + 1) - at(i.saturating_sub(1)));
            let t = if sum.hypot() > 1e-9 { sum } else { unit(at(1) - at(0)) };
            Vec2::new(t.y, -t.x)
        })
        .collect();
    let left: Vec<Point> = pts.iter().zip(&normals).map(|(p, nrm)| *p + *nrm * half).collect();
    let mut ring = left;
    ring.extend(pts.iter().zip(&normals).rev().map(|(p, nrm)| *p - *nrm * half));
    (ring.len() >= 4).then(|| Polyline::new(ring, true))
}

/// Tatami stroke of `path`: rows across the band, from the fill settings.
pub fn tatami_stroke(path: &Polyline, f: &FillSettings, s: &TatamiStrokeSettings) -> Vec<Stitch> {
    let Some(ring) = band(path, s.width) else { return vec![] };
    // The path's overall direction, from its first point to its last; rows cross it.
    let pts = &ring.points;
    let (first, last) = (pts.first().copied().unwrap_or_default(), pts.last().copied().unwrap_or_default());
    let dir = last - first;
    let angle = if dir.hypot() > 1e-9 { 90.0 - dir.y.atan2(dir.x).to_degrees() } else { f.angle + 90.0 };
    let spacing = if s.spacing.is_finite() && s.spacing > 0.05 { s.spacing } else { 0.8 };
    let settings = FillSettings { angle, row_spacing: spacing, ..f.clone() };
    fill::tatami(&[ring], &settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{StitchKind, settings::FillSettings};

    fn line(from: (f64, f64), to: (f64, f64)) -> Polyline {
        Polyline::new(vec![Point::new(from.0, from.1), Point::new(to.0, to.1)], false)
    }

    fn plain() -> FillSettings {
        FillSettings { underlay: false, pull_compensation: 0.0, ..Default::default() }
    }

    #[test]
    fn the_band_is_as_wide_as_asked_and_stays_near_the_path() {
        let s = TatamiStrokeSettings { width: 4.0, spacing: 1.0 };
        let st = tatami_stroke(&line((0.0, 0.0), (20.0, 0.0)), &plain(), &s);
        assert!(st.len() > 20, "{}", st.len());
        // 4 mm wide, inside the pull compensation's slack.
        assert!(st.iter().all(|p| p.y >= -2.0 - 1e-9 && p.y <= 2.0 + 1e-9), "{:?}", st.first());
        // The whole length is covered.
        let xs: Vec<f64> = st.iter().map(|p| p.x).collect();
        assert!(xs.iter().cloned().fold(f64::MIN, f64::max) > 19.0);
        assert!(xs.iter().cloned().fold(f64::MAX, f64::min) < 1.0);
        assert!(st.iter().all(|p| p.kind != StitchKind::Jump || p.x.is_finite()));
    }

    #[test]
    fn rows_run_across_the_band() {
        // A vertical path: its rows are horizontal.
        let s = TatamiStrokeSettings { width: 4.0, spacing: 1.0 };
        let st = tatami_stroke(&line((0.0, 0.0), (0.0, 20.0)), &plain(), &s);
        let mut ys: Vec<i64> = st.iter().map(|p| (p.y * 100.0).round() as i64).collect();
        ys.dedup();
        assert!(ys.len() > 15, "{ys:?}");
        let xs: Vec<f64> = st.iter().map(|p| p.x).collect();
        assert!(xs.iter().cloned().fold(f64::MIN, f64::max) - xs.iter().cloned().fold(f64::MAX, f64::min) <= 4.0 + 1e-9);
    }

    #[test]
    fn a_point_and_a_broken_path_sew_nothing() {
        let s = TatamiStrokeSettings::default();
        assert!(tatami_stroke(&Polyline::new(vec![Point::new(1.0, 1.0)], false), &plain(), &s).is_empty());
        assert!(tatami_stroke(&Polyline::new(vec![], false), &plain(), &s).is_empty());
        let nan = Polyline::new(vec![Point::new(f64::NAN, 0.0), Point::new(5.0, 0.0)], false);
        assert!(tatami_stroke(&nan, &plain(), &s).iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }
}
