//! Sunburst fill: straight rays out from a centre (the middle of the shape's bounds, moved by the
//! sunburst settings), `row_spacing` apart at the shape's far edge, clipped to the area (even-odd,
//! so holes stay empty).
//!
//! Rays are sewn one after another, alternately outwards and inwards, so each ray starts where the
//! last one stopped and the needle never jumps. Penetrations along a ray sit `stitch_length` apart;
//! near the centre the rays crowd together, which is what a sunburst looks like, and further out
//! they open up. Underlay is the fill's sparse tatami at right angles, sewn before the rays.

use std::f64::consts::TAU;

use kurbo::{Point, Vec2};

use crate::fill::{self, Region};
use crate::geometry::Polyline;
use crate::settings::{FillSettings, SunburstSettings};
use crate::{MAX_STITCHES, Stitch, StitchKind};

/// Rays are capped so a tiny spacing round a big shape can't run away.
const MAX_RAYS: usize = 20_000;
/// A piece of a ray shorter than this is not sewn, mm.
const MIN_RAY: f64 = 0.2;
/// Penetrations per ray are capped.
const MAX_PER_RAY: usize = 100_000;
/// Rays stop this far short of the centre (mm), so the needle doesn't sew every ray into one hole.
const HUB: f64 = 0.6;

/// Sunburst fill of the area inside `rings` (outer rings and holes).
pub fn sunburst(rings: &[Polyline], s: &FillSettings, c: &SunburstSettings) -> Vec<Stitch> {
    let mut out = vec![];
    fill::underlay(rings, s, &mut out);

    let pts: Vec<Point> = rings.iter().flat_map(|r| r.points.iter()).filter(|p| p.x.is_finite() && p.y.is_finite()).copied().collect();
    if pts.len() < 3 {
        return out;
    }
    let first = pts.first().copied().unwrap_or_default();
    let bounds = pts.iter().fold(kurbo::Rect::from_points(first, first), |r, p| r.union_pt(*p));
    let off = |v: f64| if v.is_finite() { v } else { 0.0 };
    let centre = bounds.center() + Vec2::new(off(c.center_x), off(c.center_y));
    let region = Region::new(rings);

    let spacing = if s.row_spacing.is_finite() && s.row_spacing > 0.05 { s.row_spacing } else { 0.4 };
    let length = if s.stitch_length.is_finite() && s.stitch_length > 0.2 { s.stitch_length } else { 3.0 };
    let pc = if s.pull_compensation.is_finite() { s.pull_compensation } else { 0.0 };
    let reach = pts.iter().map(|p| p.distance(centre)).fold(0.0, f64::max);
    if !(reach.is_finite() && reach > MIN_RAY) {
        return out;
    }

    // One ray for every `spacing` mm of the circle the farthest point sits on.
    let rays = ((TAU * reach / spacing).floor() as usize).clamp(1, MAX_RAYS);
    let mut forward = true;
    for k in 0..rays {
        if out.len() >= MAX_STITCHES {
            break;
        }
        let t = TAU * k as f64 / rays as f64;
        let dir = Vec2::new(t.cos(), t.sin());
        for (a, b) in spans(rings, &region, centre, dir, reach, pc) {
            let (from, to) = if forward { (a, b) } else { (b, a) };
            forward = !forward;
            sew(centre, dir, from, to, length, &mut out);
        }
    }
    out
}

/// The penetrations along one ray, from distance `from` to `to` out from `c` (either way).
fn sew(c: Point, dir: Vec2, from: f64, to: f64, length: f64, out: &mut Vec<Stitch>) {
    let len = (to - from).abs();
    if !(len.is_finite() && len >= MIN_RAY) {
        return;
    }
    // Both ends start on the hub's circle rather than in the centre's single hole.
    let (from, to) = (if from < HUB && to >= 2.0 * HUB { HUB } else { from }, if to < HUB && from >= 2.0 * HUB { HUB } else { to });
    let n = ((len / length).ceil() as usize).clamp(1, MAX_PER_RAY);
    for m in 0..=n {
        let d = from + (to - from) * m as f64 / n as f64;
        out.push(Stitch::new(c + dir * d, StitchKind::Top));
    }
}

/// The stretches of the ray from `c` along `dir` (out to `reach`) that are inside the area,
/// lengthened by the pull compensation at both ends.
fn spans(rings: &[Polyline], region: &Region, c: Point, dir: Vec2, reach: f64, pc: f64) -> Vec<(f64, f64)> {
    let mut cuts: Vec<f64> = vec![];
    for ring in rings {
        let pts: Vec<Point> = ring.points.iter().filter(|p| p.x.is_finite() && p.y.is_finite()).copied().collect();
        if pts.len() < 3 {
            continue;
        }
        for (i, p) in pts.iter().enumerate() {
            let q = pts[(i + 1) % pts.len()];
            let (e, f) = (q - *p, *p - c);
            let den = dir.x * e.y - dir.y * e.x;
            if den.abs() < 1e-12 {
                continue;
            }
            let u = (f.x * e.y - f.y * e.x) / den;
            let v = (f.x * dir.y - f.y * dir.x) / den;
            if (0.0..1.0).contains(&v) && (0.0..=reach).contains(&u) {
                cuts.push(u);
            }
        }
    }
    cuts.sort_by(f64::total_cmp);
    cuts.dedup_by(|a, b| (*a - *b).abs() < 1e-9);

    let mut edges: Vec<f64> = vec![0.0];
    edges.extend(cuts);
    edges.push(reach);
    let mut out: Vec<(f64, f64)> = vec![];
    for w in edges.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b - a < 1e-9 || !region.contains(c + dir * ((a + b) / 2.0)) {
            continue;
        }
        // Pull compensation runs the ray on past the outline, but never past the shape's reach.
        let (a, b) = ((a - pc).max(0.0), (b + pc).min(reach));
        match out.last_mut() {
            Some(last) if a <= last.1 + 1e-9 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(size: f64) -> Polyline {
        Polyline::new(vec![Point::new(0.0, 0.0), Point::new(size, 0.0), Point::new(size, size), Point::new(0.0, size)], true)
    }

    fn plain() -> FillSettings {
        FillSettings { row_spacing: 1.0, underlay: false, pull_compensation: 0.0, ..Default::default() }
    }

    fn top(st: &[Stitch]) -> Vec<Point> {
        st.iter().filter(|p| p.kind == StitchKind::Top).map(Stitch::point).collect()
    }

    #[test]
    fn rays_run_out_from_the_middle_and_stay_inside() {
        let st = sunburst(&[square(20.0)], &plain(), &SunburstSettings::default());
        let pts = top(&st);
        assert!(pts.len() > 200, "{}", pts.len());
        assert!(pts.iter().all(|p| p.x > -1e-6 && p.x < 20.0 + 1e-6 && p.y > -1e-6 && p.y < 20.0 + 1e-6));
        // The corner furthest from the middle is reached.
        assert!(pts.iter().any(|p| p.distance(Point::new(20.0, 20.0)) < 1.5));
        // Stitches are no longer than a fill stitch.
        for w in st.windows(2) {
            let d = w[0].point().distance(w[1].point());
            assert!(d <= plain().stitch_length + 1e-6, "{d}");
        }
        assert!(st.iter().all(|s| s.kind != StitchKind::Jump), "the rays join up: no jumps");
    }

    #[test]
    fn the_centre_moves_and_holes_stay_empty() {
        let s = plain();
        let moved = sunburst(&[square(20.0)], &s, &SunburstSettings { center_x: -10.0, center_y: -10.0 });
        let pts = top(&moved);
        assert!(pts.first().is_some_and(|p| p.to_vec2().hypot() < HUB + 1e-6), "{pts:?}");
        assert!(pts.iter().take(3).all(|p| p.to_vec2().hypot() < 7.0), "{pts:?}");

        let holed = sunburst(
            &[
                square(30.0),
                Polyline::new(vec![Point::new(10.0, 10.0), Point::new(20.0, 10.0), Point::new(20.0, 20.0), Point::new(10.0, 20.0)], true),
            ],
            &s,
            &SunburstSettings::default(),
        );
        let inside = |p: Point, m: f64| p.x > 10.0 + m && p.x < 20.0 - m && p.y > 10.0 + m && p.y < 20.0 - m;
        assert!(top(&holed).iter().all(|p| !inside(*p, 1e-6)));
    }

    #[test]
    fn empty_and_broken_shapes_sew_nothing_bad() {
        assert!(sunburst(&[], &plain(), &SunburstSettings::default()).is_empty());
        let line = Polyline::new(vec![Point::new(0.0, 0.0), Point::new(10.0, 0.0), Point::new(10.0, 0.0)], true);
        assert!(top(&sunburst(&[line], &plain(), &SunburstSettings::default())).is_empty());
        let nan = Polyline::new(vec![Point::new(f64::NAN, 0.0), Point::new(1.0, 0.0), Point::new(1.0, 1.0), Point::new(0.0, 1.0)], true);
        assert!(sunburst(&[nan], &plain(), &SunburstSettings::default()).iter().all(|p| p.x.is_finite() && p.y.is_finite()));
    }
}
