//! Reaction motion: how an emoji flies up the overlay when a vote arrives (owner decision, 2026-12-20: livelier than the old
//! gravity arc, in the way live-stream reaction overlays move).
//!
//! A [`Flight`] is fixed at spawn from ten random numbers; its [`FlightPose`] is a pure function of time, so any frame rate
//! draws the same path, and nothing here reads a clock, the OS or an RNG.
//!
//! ```text
//! pop      scale 0 -> overshoot -> 1 in the first 0.32 s (easeOutBack), opacity 0 -> 1 in the first 0.1 s
//! rise     p = p0 + dir * rise * (1 - (1 - u)^2)    u = age / life, the emoji slows as it goes (dir is up for the bottom layouts,
//!                                                    inward for the edge ones)
//! drift    + side * drift * u                        a slight lean, sideways to dir
//! sway     + side * amp * sin(2 pi f u + phase) * ramp(u)   starts straight, then waves like a bubble
//! tilt     rotation = tilt * cos(2 pi f u + phase) * ramp(u)   leans into the sway, up to 0.28 rad (16 degrees)
//! size     a per-emoji factor from 0.8 to 1.3
//! fade     opacity falls to 0 over the last 38 % of the life, scale eases to 0.85 over the last 20 %
//! ```

use std::f64::consts::TAU;

use crate::layout::Layout;

/// Seconds an emoji lives: the shortest and the longest.
pub const LIFE_MIN_S: f64 = 2.4;
pub const LIFE_MAX_S: f64 = 3.6;
/// Seconds of the pop-in and of the opacity fade-in.
pub const POP_S: f64 = 0.32;
pub const FADE_IN_S: f64 = 0.10;
/// Share of the life, from the end, over which the opacity falls to 0.
pub const FADE_OUT_SHARE: f64 = 0.38;
/// Share of the life, from the end, over which the scale eases to [`END_SCALE`].
pub const SHRINK_SHARE: f64 = 0.20;
pub const END_SCALE: f64 = 0.85;
/// Size factor range.
pub const SIZE_MIN: f64 = 0.8;
pub const SIZE_MAX: f64 = 1.3;
/// Seconds the edge glow of a reaction lasts, and the seconds it takes to rise to its peak. The glow is short and soft: the
/// slide is what the audience came to see.
pub const GLOW_LIFE_S: f64 = 1.1;
pub const GLOW_RISE_S: f64 = 0.18;
/// Number of random numbers a flight takes at spawn.
pub const RANDOMS: usize = 10;

/// One emoji in flight, fixed at spawn.
#[derive(Debug, Clone, PartialEq)]
pub struct Flight {
    /// The emoji (vote option id).
    pub emoji: String,
    /// Spawn time in seconds.
    pub t_spawn: f64,
    /// Start centre x and y.
    pub x0: f64,
    pub y0: f64,
    /// Unit vector the emoji travels along (up for the bottom layouts), and the point of the screen edge it comes in at.
    pub dir: (f64, f64),
    pub edge: (f64, f64),
    /// Seconds it lives.
    pub life: f64,
    /// Points it travels along `dir` over its life, and the sideways drift over its life (to the right of `dir`).
    pub rise: f64,
    pub drift: f64,
    /// Sway amplitude in points, cycles over the life, and phase in radians.
    pub sway_amp: f64,
    pub sway_cycles: f64,
    pub sway_phase: f64,
    /// Tilt amplitude in radians.
    pub tilt: f64,
    /// Size factor.
    pub size: f64,
}

/// Where and how to draw a flight.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlightPose {
    /// Centre x and y (y grows downwards), in points.
    pub x: f64,
    pub y: f64,
    /// Scale: the pop, the size factor and the end shrink together.
    pub scale: f64,
    /// Rotation in radians, clockwise.
    pub rotation: f64,
    /// Opacity in `0..=1`.
    pub opacity: f64,
}

fn unit(v: f64) -> f64 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// easeOutBack: 0 at 0, 1 at 1, overshooting about 15 % on the way.
fn ease_out_back(x: f64) -> f64 {
    const C1: f64 = 1.70158;
    const C3: f64 = C1 + 1.0;
    let x = x.clamp(0.0, 1.0) - 1.0;
    1.0 + C3 * x * x * x + C1 * x * x
}

impl Flight {
    /// A flight of `emoji` born at `t` on an overlay `w` by `h` points in `layout`, shaped by `r` (numbers in `0..=1`; anything
    /// else is clamped). The flight stays inside the band of its layout (see `layout`): the presentation comes first.
    #[must_use]
    pub fn spawn(emoji: &str, t: f64, w: f64, h: f64, layout: Layout, r: [f64; RANDOMS]) -> Self {
        let r = r.map(unit);
        // A little in from the edge, where the emoji is born.
        const INSET: f64 = 24.0;
        // r[1] places the emoji along its edge; for all sides it also picks the edge.
        let (x0, y0, dir, edge, depth, drift) = match layout {
            Layout::BottomRight => (
                w * lerp(0.74, 0.93, r[1]),
                h - INSET,
                (0.0, -1.0),
                (w * lerp(0.74, 0.93, r[1]), h),
                h / 3.0,
                w * lerp(-0.03, 0.02, r[3]),
            ),
            Layout::BottomLeft => (
                w * lerp(0.07, 0.26, r[1]),
                h - INSET,
                (0.0, -1.0),
                (w * lerp(0.07, 0.26, r[1]), h),
                h / 3.0,
                w * lerp(-0.02, 0.03, r[3]),
            ),
            Layout::FullWidth => (
                w * lerp(0.06, 0.94, r[1]),
                h - INSET,
                (0.0, -1.0),
                (w * lerp(0.06, 0.94, r[1]), h),
                h / 5.0,
                w * lerp(-0.02, 0.02, r[3]),
            ),
            Layout::AllSides => {
                let side = (r[1] * 4.0).floor().min(3.0);
                let along = (r[1] * 4.0 - side).clamp(0.0, 1.0);
                let depth = w.min(h) / 6.0;
                let drift = lerp(-0.04, 0.04, r[3]) * w.min(h);
                match side as u8 {
                    0 => {
                        let x = w * lerp(0.04, 0.96, along);
                        (x, h - INSET, (0.0, -1.0), (x, h), depth, drift)
                    }
                    1 => {
                        let x = w * lerp(0.04, 0.96, along);
                        (x, INSET, (0.0, 1.0), (x, 0.0), depth, drift)
                    }
                    2 => {
                        let y = h * lerp(0.06, 0.94, along);
                        (INSET, y, (1.0, 0.0), (0.0, y), depth, drift)
                    }
                    _ => {
                        let y = h * lerp(0.06, 0.94, along);
                        (w - INSET, y, (-1.0, 0.0), (w, y), depth, drift)
                    }
                }
            }
        };
        Self {
            emoji: emoji.to_owned(),
            t_spawn: t,
            x0,
            y0,
            dir,
            edge,
            life: lerp(LIFE_MIN_S, LIFE_MAX_S, r[0]),
            // Up to the end of the band, less the inset: the emoji fade out inside it.
            rise: (depth - INSET).max(1.0) * lerp(0.45, 0.85, r[2]),
            drift,
            sway_amp: lerp(8.0, 26.0, r[4]),
            sway_cycles: lerp(1.1, 2.1, r[5]),
            sway_phase: TAU * r[6],
            tilt: lerp(0.10, 0.28, r[9]),
            size: lerp(SIZE_MIN, SIZE_MAX, r[7]) * lerp(0.92, 1.08, r[8]),
        }
    }
}

/// Pose of `f` at time `t` (seconds); `None` before the spawn and from the end of its life on. Never panics; NaN or
/// infinite times give `None`.
#[must_use]
pub fn flight_pose(f: &Flight, t: f64) -> Option<FlightPose> {
    let age = t - f.t_spawn;
    if !age.is_finite() || age < 0.0 || age >= f.life || f.life <= 0.0 {
        return None;
    }
    let u = age / f.life;
    let climb = 1.0 - (1.0 - u) * (1.0 - u);
    let ramp = (u / 0.25).min(1.0);
    // Along `dir`, and sideways to it (to its right: `dir` up is a step to the right).
    let side = (-f.dir.1, f.dir.0);
    let along = f.rise * climb;
    let across = f.drift * u + f.sway_amp * (TAU * f.sway_cycles * u + f.sway_phase).sin() * ramp;
    let x = f.x0 + f.dir.0 * along + side.0 * across;
    let y = f.y0 + f.dir.1 * along + side.1 * across;
    let pop = if age < POP_S {
        ease_out_back(age / POP_S)
    } else {
        1.0
    };
    let shrink = lerp(
        1.0,
        END_SCALE,
        smoothstep((u - (1.0 - SHRINK_SHARE)) / SHRINK_SHARE),
    );
    let fade_in = smoothstep(age / FADE_IN_S);
    let fade_out = 1.0 - smoothstep((u - (1.0 - FADE_OUT_SHARE)) / FADE_OUT_SHARE);
    let rotation = f.tilt * (TAU * f.sway_cycles * u + f.sway_phase).cos() * ramp;
    let pose = FlightPose {
        x,
        y,
        scale: f.size * pop * shrink,
        rotation,
        opacity: fade_in * fade_out,
    };
    (pose.x.is_finite() && pose.y.is_finite()).then_some(pose)
}

/// Strength of an edge glow `age` seconds after its reaction entered, in `0..=1`; `None` before it and after its life.
#[must_use]
pub fn glow_opacity(age: f64) -> Option<f64> {
    if !age.is_finite() || age < 0.0 || age >= GLOW_LIFE_S {
        return None;
    }
    let rise = smoothstep(age / GLOW_RISE_S);
    let fall = 1.0 - smoothstep((age - GLOW_RISE_S) / (GLOW_LIFE_S - GLOW_RISE_S));
    Some(rise * fall)
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: [f64; RANDOMS] = [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.5, 0.5, 0.5];

    fn flight() -> Flight {
        Flight::spawn("🎉", 10.0, 1470.0, 956.0, Layout::BottomRight, R)
    }

    #[test]
    fn motion_lives_its_life_and_not_a_moment_more() {
        let f = flight();
        assert!(flight_pose(&f, 9.999).is_none(), "before the spawn");
        assert!(flight_pose(&f, 10.0).is_some());
        assert!(flight_pose(&f, 10.0 + f.life - 1e-6).is_some());
        assert!(flight_pose(&f, 10.0 + f.life).is_none());
        assert!(flight_pose(&f, f64::NAN).is_none());
        assert!(flight_pose(&f, f64::INFINITY).is_none());
    }

    #[test]
    fn motion_pops_in_with_an_overshoot_and_settles() {
        let f = flight();
        let at = |age: f64| flight_pose(&f, 10.0 + age).expect("alive");
        assert!(at(0.0).scale < 1e-9, "starts at nothing");
        assert!(at(0.0).opacity < 1e-9);
        let peak = (0..=32)
            .map(|i| at(f64::from(i) * POP_S / 32.0).scale)
            .fold(0.0, f64::max);
        assert!(
            peak > f.size * 1.08,
            "overshoots the size: {peak} against {}",
            f.size
        );
        assert!(
            (at(POP_S + 0.1).scale - f.size).abs() < 1e-6,
            "then rests at its size"
        );
        assert!(
            (at(FADE_IN_S + 0.01).opacity - 1.0).abs() < 1e-6,
            "fully visible after the fade-in"
        );
    }

    #[test]
    fn motion_fades_and_shrinks_at_the_end() {
        let f = flight();
        let late = flight_pose(&f, 10.0 + f.life - 1e-3).expect("alive");
        assert!(late.opacity < 0.01, "gone at the end: {}", late.opacity);
        assert!((late.scale - f.size * END_SCALE).abs() < 0.01);
        let mid = flight_pose(&f, 10.0 + f.life * 0.5).expect("alive");
        assert!(
            (mid.opacity - 1.0).abs() < 1e-9,
            "fully visible in the middle"
        );
    }

    #[test]
    fn motion_climbs_and_slows_down() {
        let f = flight();
        let ys: Vec<f64> = (0..=20)
            .map(|i| {
                flight_pose(&f, 10.0 + f.life * f64::from(i) / 20.0 * 0.999)
                    .expect("alive")
                    .y
            })
            .collect();
        assert!(ys.windows(2).all(|w| w[1] < w[0]), "always rising");
        let first = ys[0] - ys[1];
        let last = ys[19] - ys[20];
        assert!(last < first, "slower at the top: {first} then {last}");
        assert!((ys[0] - f.y0).abs() < 2.0, "starts near the bottom edge");
    }

    #[test]
    fn motion_sway_is_bounded_and_starts_straight() {
        let f = flight();
        let x_at = |u: f64| flight_pose(&f, 10.0 + f.life * u).expect("alive").x;
        assert!((x_at(0.0) - f.x0).abs() < 1e-6, "no sway at the start");
        for i in 0..100 {
            let u = f64::from(i) / 100.0;
            let straight = f.x0 + f.drift * u;
            assert!((x_at(u) - straight).abs() <= f.sway_amp + 1e-6);
        }
    }

    #[test]
    fn motion_tilts_into_the_sway_within_its_amplitude_and_starts_upright() {
        let f = flight();
        let at = |u: f64| flight_pose(&f, 10.0 + f.life * u).expect("alive");
        assert!(at(0.0).rotation.abs() < 1e-9, "upright at the start");
        for i in 0..100 {
            let r = at(f64::from(i) / 100.0).rotation;
            assert!(r.abs() <= f.tilt + 1e-9, "within the amplitude: {r}");
        }
        assert!(f.tilt <= 0.28 + 1e-9);
        assert!(
            (0..100).any(|i| at(f64::from(i) / 100.0).rotation.abs() > f.tilt * 0.5),
            "it does tilt"
        );
    }

    #[test]
    fn motion_randoms_shape_the_flight_inside_their_ranges() {
        for k in 0..=10 {
            let v = f64::from(k) / 10.0;
            let f = Flight::spawn("x", 0.0, 1000.0, 800.0, Layout::BottomRight, [v; RANDOMS]);
            assert!((LIFE_MIN_S..=LIFE_MAX_S).contains(&f.life));
            assert!((740.0..=930.0).contains(&f.x0));
            assert!(f.size >= SIZE_MIN * 0.92 - 1e-9 && f.size <= SIZE_MAX * 1.08 + 1e-9);
        }
        // Out of range and non-finite numbers are clamped, never a panic or a NaN.
        let f = Flight::spawn(
            "x",
            0.0,
            1000.0,
            800.0,
            Layout::AllSides,
            [
                f64::NAN,
                -3.0,
                9.0,
                f64::INFINITY,
                0.5,
                0.5,
                0.5,
                0.5,
                0.5,
                0.5,
            ],
        );
        assert!(f.life.is_finite() && f.x0.is_finite() && f.rise.is_finite());
    }

    /// The distance of a point of the screen to its nearest edge.
    fn edge_distance(x: f64, y: f64, w: f64, h: f64) -> f64 {
        x.min(w - x).min(y).min(h - y)
    }

    /// Every pose of the flights of `layout` over a grid of random numbers.
    fn poses(layout: Layout, w: f64, h: f64) -> Vec<(f64, f64, f64)> {
        let grid = [0.0, 0.13, 0.31, 0.5, 0.67, 0.86, 0.999];
        let mut out = Vec::new();
        for &a in &grid {
            for &b in &grid {
                for &c in &grid {
                    for &d in &grid {
                        let r = [a, b, c, d, a, b, c, d, a, b];
                        let f = Flight::spawn("x", 0.0, w, h, layout, r);
                        for i in 0..40 {
                            let t = f.life * f64::from(i) / 40.0;
                            let p = flight_pose(&f, t).expect("alive");
                            out.push((p.x, p.y, p.scale));
                        }
                    }
                }
            }
        }
        out
    }

    #[test]
    fn the_glow_rises_fast_peaks_and_is_gone_within_its_life() {
        assert_eq!(glow_opacity(0.0), Some(0.0), "starts at nothing");
        assert!(glow_opacity(-0.1).is_none() && glow_opacity(f64::NAN).is_none());
        assert!(
            (glow_opacity(GLOW_RISE_S).unwrap() - 1.0).abs() < 1e-9,
            "peaks when it has risen"
        );
        let late = glow_opacity(GLOW_LIFE_S - 0.01).unwrap();
        assert!(late < 0.01, "almost gone at the end: {late}");
        assert!(glow_opacity(GLOW_LIFE_S).is_none());
        let mut prev = 1.0;
        for i in 0..=40 {
            let o = glow_opacity(
                GLOW_RISE_S + f64::from(i) / 40.0 * (GLOW_LIFE_S - GLOW_RISE_S - 0.001),
            )
            .unwrap();
            assert!(o <= prev + 1e-12, "only falls after the peak");
            prev = o;
        }
    }

    #[test]
    fn bottom_right_stays_in_the_right_third_and_the_lower_third() {
        let (w, h) = (1470.0, 956.0);
        for (x, y, _) in poses(Layout::BottomRight, w, h) {
            assert!(x >= w * 2.0 / 3.0 - 30.0 && x <= w, "x {x}");
            assert!(y >= h * 2.0 / 3.0 && y <= h, "y {y}");
        }
    }

    #[test]
    fn bottom_left_is_the_mirror_image() {
        let (w, h) = (1470.0, 956.0);
        for (x, y, _) in poses(Layout::BottomLeft, w, h) {
            assert!(x >= 0.0 && x <= w / 3.0 + 30.0, "x {x}");
            assert!(y >= h * 2.0 / 3.0 && y <= h, "y {y}");
        }
    }

    #[test]
    fn full_width_uses_the_lower_fifth_only() {
        let (w, h) = (1470.0, 956.0);
        let ps = poses(Layout::FullWidth, w, h);
        for (x, y, _) in &ps {
            assert!(*x >= 0.0 && *x <= w, "x {x}");
            assert!(*y >= h * 0.8 && *y <= h, "y {y}");
        }
        let xs = ps.iter().map(|p| p.0);
        assert!(
            xs.clone().fold(f64::MAX, f64::min) < w * 0.1,
            "reaches the left"
        );
        assert!(xs.fold(0.0, f64::max) > w * 0.9, "reaches the right");
    }

    #[test]
    fn all_sides_stay_in_a_band_along_the_edges_and_use_all_four() {
        let (w, h) = (1470.0, 956.0);
        let ps = poses(Layout::AllSides, w, h);
        for (x, y, _) in &ps {
            assert!(
                edge_distance(*x, *y, w, h) <= h / 6.0 + 30.0,
                "{x},{y} is deep in the slide"
            );
        }
        let near = |f: fn(f64, f64) -> bool| ps.iter().any(|(x, y, _)| f(*x, *y));
        assert!(near(|_, y| y > 940.0 - 40.0), "bottom");
        assert!(near(|_, y| y < 60.0), "top");
        assert!(near(|x, _| x < 60.0), "left");
        assert!(near(|x, _| x > 1470.0 - 60.0), "right");
    }

    #[test]
    fn the_flights_of_every_layout_move_toward_the_inside_of_the_screen() {
        let (w, h) = (1470.0, 956.0);
        for layout in Layout::ALL {
            for k in 0..=10 {
                let v = f64::from(k) / 10.0;
                let f = Flight::spawn("x", 0.0, w, h, layout, [v; RANDOMS]);
                let towards =
                    |x: f64, y: f64| -> f64 { (w / 2.0 - x) * f.dir.0 + (h / 2.0 - y) * f.dir.1 };
                assert!(
                    towards(f.x0, f.y0) > 0.0,
                    "{layout:?} starts at an edge and heads for the middle"
                );
                assert!(f.edge.0 >= 0.0 && f.edge.0 <= w && f.edge.1 >= 0.0 && f.edge.1 <= h);
            }
        }
    }
}
