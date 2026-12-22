//! The copy and paste animations (`terminal.copy_animation`, `terminal.paste_animation`, SPEC
//! §7.6): a soft band of light sweeps over the copied selection or the pasted text from left to
//! right and lights up its outline. This is only the geometry; the terminal element paints it
//! behind the text.

use std::time::{Duration, Instant};

use gpui::{Bounds, Pixels, point, px, size};

/// How long one sweep takes.
pub const DURATION: Duration = Duration::from_millis(300);

/// Half width of the band, as a fraction of the text's width.
const BAND: f32 = 0.2;
/// The band is at least this wide (half width), so it reads as a glow on a short word too.
const MIN_BAND: f32 = 24.;
/// The outline is lit this much further out than the band.
const RIM_REACH: f32 = 2.2;
const BAND_ALPHA: f32 = 0.45;
const RIM_ALPHA: f32 = 0.8;
/// Linear gradients used to approximate each half of the bell-shaped falloff.
const STEPS: i16 = 8;

/// A rectangle whose opacity goes linearly from `from` (left edge) to `to` (right edge).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glint {
    pub bounds: Bounds<Pixels>,
    pub from: f32,
    pub to: f32,
}

/// Progress (0–1) at `now` of a sweep begun at `started`; `None` once it is over.
#[must_use]
pub fn progress(started: Instant, now: Instant) -> Option<f32> {
    let t = now.saturating_duration_since(started).as_secs_f32() / DURATION.as_secs_f32();
    (t < 1.).then_some(t)
}

/// What to paint at progress `t` over the visible `rows` of the text (top to bottom).
/// `scale` is the window's scale factor: edges are snapped to device pixels so that neighbouring
/// gradients don't leave seams.
#[must_use]
pub fn glints(rows: &[Bounds<Pixels>], t: f32, scale: f32) -> Vec<Glint> {
    let mut out = Vec::new();
    let left = rows.iter().map(|r| f32::from(r.left())).fold(f32::INFINITY, f32::min);
    let right = rows.iter().map(|r| f32::from(r.right())).fold(f32::NEG_INFINITY, f32::max);
    if left >= right {
        return out;
    }
    let half = ((right - left) * BAND).max(MIN_BAND);
    let reach = half * RIM_REACH;
    // Starts and ends just out of sight.
    let center = (left - reach) + (right - left + reach * 2.) * t;
    let band = Light { center, half, peak: BAND_ALPHA, scale };
    let rim = Light { center, half: reach, peak: RIM_ALPHA, scale };

    for (i, row) in rows.iter().enumerate() {
        let (x0, x1) = (f32::from(row.left()), f32::from(row.right()));
        band.strip(x0, x1, row.top(), row.size.height, &mut out);

        // The outline: only the parts of the edges that don't touch the row above / below.
        let above = i.checked_sub(1).and_then(|i| rows.get(i)).filter(|r| touch(r, row));
        let below = rows.get(i + 1).filter(|r| touch(row, r));
        for (a, b) in uncovered(x0, x1, above) {
            rim.strip(a, b, row.top(), px(1.), &mut out);
        }
        for (a, b) in uncovered(x0, x1, below) {
            rim.strip(a, b, row.bottom() - px(1.), px(1.), &mut out);
        }
        for x in [x0, x1 - 1.] {
            let a = rim.alpha(x);
            if a > 0. {
                let bounds = Bounds::new(point(px(x), row.top()), size(px(1.), row.size.height));
                out.push(Glint { bounds, from: a, to: a });
            }
        }
    }
    out
}

/// Whether `lower` directly follows `upper` (pasted text can have blank lines in between).
fn touch(upper: &Bounds<Pixels>, lower: &Bounds<Pixels>) -> bool {
    (lower.top() - upper.bottom()).abs() < px(1.)
}

struct Light {
    center: f32,
    half: f32,
    peak: f32,
    scale: f32,
}

impl Light {
    fn alpha(&self, x: f32) -> f32 {
        let d = ((x - self.center) / self.half).clamp(-1., 1.);
        self.peak * f32::midpoint(1., (d * std::f32::consts::PI).cos())
    }

    /// The part of this light that falls on `x0..x1`.
    fn strip(&self, x0: f32, x1: f32, y: Pixels, h: Pixels, out: &mut Vec<Glint>) {
        let edge = |step: i16| {
            let x = self.center + self.half * f32::from(step) / f32::from(STEPS);
            ((x * self.scale).round() / self.scale).clamp(x0, x1)
        };
        for step in -STEPS..STEPS {
            let (a, b) = (edge(step), edge(step + 1));
            if a < b {
                out.push(Glint {
                    bounds: Bounds::new(point(px(a), y), size(px(b - a), h)),
                    from: self.alpha(a),
                    to: self.alpha(b),
                });
            }
        }
    }
}

/// The parts of `x0..x1` that `neighbour` doesn't cover.
fn uncovered(x0: f32, x1: f32, neighbour: Option<&Bounds<Pixels>>) -> impl Iterator<Item = (f32, f32)> {
    let (n0, n1) = neighbour.map_or((x1, x1), |n| (f32::from(n.left()), f32::from(n.right())));
    [(x0, x1.min(n0)), (x0.max(n1), x1)].into_iter().filter(|(a, b)| a < b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(x0: f32, x1: f32, y: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x0), px(y)), size(px(x1 - x0), px(20.)))
    }

    /// Opacity-weighted center of the glints as tall as a row (the band, without the outline).
    fn band_center(glints: &[Glint]) -> f32 {
        let (mut sum, mut weight) = (0., 0.);
        for g in glints.iter().filter(|g| g.bounds.size.height == px(20.) && g.bounds.size.width > px(1.)) {
            let w = (g.from + g.to) * f32::from(g.bounds.size.width);
            sum += w * f32::from(g.bounds.center().x);
            weight += w;
        }
        sum / weight
    }

    #[test]
    fn progress_ends_after_the_duration() {
        let start = Instant::now();
        assert_eq!(progress(start, start), Some(0.));
        let mid = progress(start, start + DURATION / 2).unwrap();
        assert!((mid - 0.5).abs() < 1e-3);
        assert_eq!(progress(start, start + DURATION), None);
    }

    #[test]
    fn sweeps_left_to_right_inside_the_selection() {
        let rows = [row(100., 500., 0.)];
        let mut last = 0.;
        for t in [0.3, 0.4, 0.5, 0.6, 0.7] {
            let g = glints(&rows, t, 2.);
            let c = band_center(&g);
            assert!(c > last, "moves right: {c} after {last}");
            last = c;
            for g in &g {
                assert!(g.bounds.left() >= px(100.) && g.bounds.right() <= px(500.), "{g:?}");
                assert!((0. ..=RIM_ALPHA).contains(&g.from) && (0. ..=RIM_ALPHA).contains(&g.to), "{g:?}");
            }
        }
        assert!((band_center(&glints(&rows, 0.5, 2.)) - 300.).abs() < 1.);
    }

    #[test]
    fn starts_and_ends_dark() {
        let rows = [row(0., 400., 0.)];
        for t in [0., 1.] {
            assert!(glints(&rows, t, 1.).iter().all(|g| g.from < 0.01 && g.to < 0.01), "t = {t}");
        }
        assert!(glints(&[], 0.5, 1.).is_empty());
    }

    #[test]
    fn neighbouring_gradients_meet_without_gaps() {
        let g = glints(&[row(0., 1000., 0.)], 0.47, 2.);
        let band: Vec<_> =
            g.iter().filter(|g| g.bounds.size.height == px(20.) && g.bounds.size.width > px(1.)).collect();
        assert_eq!(band.len(), 2 * STEPS as usize);
        for w in band.windows(2) {
            assert!((f32::from(w[0].bounds.right()) - f32::from(w[1].bounds.left())).abs() < 1e-3);
            assert!((w[0].to - w[1].from).abs() < 1e-3);
        }
    }

    #[test]
    fn rows_apart_have_their_own_outline() {
        let edges = |y| {
            let g = glints(&[row(0., 100., 0.), row(0., 100., y)], 0.5, 1.);
            g.iter().filter(|g| g.bounds.size.height == px(1.)).count()
        };
        assert_eq!(edges(40.), 2 * edges(20.));
    }

    #[test]
    fn the_outline_skips_edges_shared_by_rows() {
        let above = row(50., 100., 0.);
        assert_eq!(uncovered(0., 100., None).collect::<Vec<_>>(), [(0., 100.)]);
        assert_eq!(uncovered(0., 100., Some(&above)).collect::<Vec<_>>(), [(0., 50.)]);
        assert_eq!(uncovered(0., 120., Some(&above)).collect::<Vec<_>>(), [(0., 50.), (100., 120.)]);
        assert_eq!(uncovered(60., 90., Some(&above)).count(), 0);
        assert_eq!(uncovered(200., 300., Some(&above)).collect::<Vec<_>>(), [(200., 300.)], "no overlap");
    }
}
