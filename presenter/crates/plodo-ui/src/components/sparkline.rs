//! Sparkline of a stat card: a 2 px line through the rate samples, faint at the left and solid at the right.
//!
//! Rune's `Shape` has no gradient stroke, so the line is drawn as one short round-capped segment per sample pair,
//! each in the colour the gradient has at its x position (white to the secondary colour, left to right). The
//! samples come 1.25 px apart, so the line reads as the stepped curve of the old `vuetrend` (smoothing radius 100).

use plodo_core::stats::Sparkline;
use rune::{Color, El, LineCap, Shape, canvas_with};

use crate::theme::{Rgba, T};

/// Width of the sparkline in px.
pub const WIDTH: f32 = 150.0;
/// Stroke width in px.
pub const STROKE: f32 = 2.0;
/// Height in px. `SmileyCounter.vue` gives only the width; the card is as tall as its tallest `level-item` plus the
/// `1 rem` padding, and the screenshot's cards are 104.3 to 105 px tall, so the trend is 75 px tall (the ink of a
/// full-height line, 61 px, is `75 - 2 x 8 + 2`, which the screenshot shows).
pub const HEIGHT: f32 = 75.0;
/// The chart's own padding on every side (`vuetrend` default `padding: 8`; the ink of the screenshot ends 8 px
/// inside the 150 px box, see `reference/session-live.boxes.json`).
pub const PADDING: f32 = 8.0;

/// Mix of `a` (t = 0) and `b` (t = 1).
fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let m = |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t + 0.5) as u8;
    Rgba {
        r: m(a.r, b.r),
        g: m(a.g, b.g),
        b: m(a.b, b.b),
        a: 255,
    }
}

/// Points of the line in a `w` x `h` box: x spread evenly, y scaled to the series maximum (0 at the bottom edge).
/// An empty series gives no points; a flat or all-zero series gives a flat line along the bottom.
pub fn line_points(spark: &Sparkline, w: f32, h: f32) -> Vec<[f32; 2]> {
    let n = spark.points.len();
    if n == 0 || !(w > 0.0 && h > 0.0) {
        return Vec::new();
    }
    let top = PADDING.min(h / 2.0);
    let bottom = (h - PADDING).max(top);
    let max = spark
        .points
        .iter()
        .copied()
        .max()
        .unwrap_or(0)
        .max(spark.max);
    let x_of = |i: usize| {
        let left = PADDING.min(w / 2.0);
        if n == 1 {
            w - left
        } else {
            left + (w - 2.0 * left) * i as f32 / (n - 1) as f32
        }
    };
    spark
        .points
        .iter()
        .enumerate()
        .map(|(i, &p)| {
            let frac = if max == 0 { 0.0 } else { p as f32 / max as f32 };
            [x_of(i), bottom - (bottom - top) * frac]
        })
        .collect()
}

/// The shape of the line for a box of `w` x `h` px.
fn shape(spark: &Sparkline, w: f32, h: f32, ends: (Rgba, Rgba)) -> Shape {
    let pts = line_points(spark, w, h);
    let mut s = Shape::new();
    if pts.len() == 1 {
        let p = pts[0];
        return s.line(
            [0.0, p[1]],
            p,
            STROKE,
            LineCap::Round,
            color_at(w, p[0], ends),
        );
    }
    for pair in pts.windows(2) {
        let mid = (pair[0][0] + pair[1][0]) / 2.0;
        s = s.line(
            pair[0],
            pair[1],
            STROKE,
            LineCap::Round,
            color_at(w, mid, ends),
        );
    }
    s
}

/// Gradient colour at `x`: white at the left end of the line, the secondary colour at its right end (an SVG
/// gradient on a path spans the path's own bounding box, which is the box less the padding).
fn color_at(w: f32, x: f32, ends: (Rgba, Rgba)) -> Color {
    let left = PADDING.min(w / 2.0);
    let span = (w - 2.0 * left).max(f32::EPSILON);
    mix(ends.0, ends.1, ((x - left) / span).clamp(0.0, 1.0)).raw_color()
}

/// The sparkline of `spark` (the rate of the last minute, oldest first), [`WIDTH`] px wide and [`HEIGHT`] px high.
pub fn sparkline(spark: &Sparkline) -> El {
    let spark = spark.clone();
    // The ends of the gradient as this view shows them (dark appearance maps them), fixed here: the canvas closure runs
    // later, on the paint side.
    let ends = (
        Rgba::rgb(0xFFFFFF).resolved(),
        T.colors.secondary.resolved(),
    );
    canvas_with(move |size, _scale| shape(&spark, size[0], size[1], ends))
        .size(WIDTH, HEIGHT)
        .a11y_hidden()
}

#[cfg(test)]
mod tests {

    use super::*;

    fn spark(points: Vec<u64>) -> Sparkline {
        let max = points.iter().copied().max().unwrap_or(0);
        Sparkline { points, max }
    }

    #[test]
    fn sparkline_empty_flat_and_single_do_not_panic_or_divide_by_zero() {
        for s in [
            spark(vec![]),
            spark(vec![0]),
            spark(vec![5]),
            spark(vec![0; 120]),
            spark(vec![7; 120]),
        ] {
            let pts = line_points(&s, WIDTH, HEIGHT);
            assert_eq!(pts.len(), s.points.len());
            assert!(
                pts.iter().all(|p| p[0].is_finite() && p[1].is_finite()),
                "{pts:?}"
            );
            let _ = shape(&s, WIDTH, HEIGHT, (Rgba::rgb(0xFFFFFF), T.colors.secondary));
            // a zero-sized box too
            assert!(line_points(&s, 0.0, 0.0).is_empty());
        }
        // all-zero: flat along the bottom
        let pts = line_points(&spark(vec![0; 10]), WIDTH, HEIGHT);
        assert!(pts.iter().all(|p| p[1] == pts[0][1]));
        // a series with a `max` of 0 but non-zero points (inconsistent input) still stays inside the box
        let odd = Sparkline {
            points: vec![4, 9],
            max: 0,
        };
        assert!(
            line_points(&odd, WIDTH, HEIGHT)
                .iter()
                .all(|p| p[1] >= 0.0 && p[1] <= HEIGHT)
        );
    }
}
