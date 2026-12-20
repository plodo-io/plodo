//! Reaction motion: how an emoji flies up the overlay when a vote arrives (owner decision, 2026-12-20: livelier than the old
//! gravity arc, in the way live-stream reaction overlays move).
//!
//! A [`Flight`] is fixed at spawn from ten random numbers; its [`FlightPose`] is a pure function of time, so any frame rate
//! draws the same path, and nothing here reads a clock, the OS or an RNG.
//!
//! ```text
//! pop      scale 0 -> overshoot -> 1 in the first 0.32 s (easeOutBack), opacity 0 -> 1 in the first 0.1 s
//! rise     y = y0 - rise * (1 - (1 - u)^2)          u = age / life, the emoji slows as it climbs
//! drift    x = x0 + drift * u                        a lean to the left, as the old overlay had
//! sway     + amp * sin(2 pi f u + phase) * ramp(u)   starts straight, then waves like a bubble
//! tilt     rotation = tilt * cos(2 pi f u + phase) * ramp(u)   leans into the sway, up to 0.28 rad (16 degrees)
//! size     a per-emoji factor from 0.8 to 1.3
//! fade     opacity falls to 0 over the last 38 % of the life, scale eases to 0.85 over the last 20 %
//! ```

use std::f64::consts::TAU;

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
    /// Seconds it lives.
    pub life: f64,
    /// Points it climbs over its life, and the sideways drift over its life (negative is left).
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
    /// A flight of `emoji` born at `t` on an overlay `w` by `h` points, shaped by `r` (nine numbers in `0..=1`; anything
    /// else is clamped).
    #[must_use]
    pub fn spawn(emoji: &str, t: f64, w: f64, h: f64, r: [f64; RANDOMS]) -> Self {
        let r = r.map(unit);
        Self {
            emoji: emoji.to_owned(),
            t_spawn: t,
            // The right side of the screen, a little above the bottom edge (where the old overlay launched them).
            x0: w * lerp(0.70, 0.90, r[1]),
            y0: h - 24.0,
            life: lerp(LIFE_MIN_S, LIFE_MAX_S, r[0]),
            rise: h * lerp(0.45, 0.80, r[2]),
            drift: w * lerp(-0.14, 0.02, r[3]),
            sway_amp: lerp(10.0, 36.0, r[4]),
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
    let x = f.x0 + f.drift * u + f.sway_amp * (TAU * f.sway_cycles * u + f.sway_phase).sin() * ramp;
    let y = f.y0 - f.rise * climb;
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

#[cfg(test)]
mod tests {
    use super::*;

    const R: [f64; RANDOMS] = [0.5, 0.5, 0.5, 0.5, 0.5, 0.5, 0.0, 0.5, 0.5, 0.5];

    fn flight() -> Flight {
        Flight::spawn("🎉", 10.0, 1470.0, 956.0, R)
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
    fn motion_is_deterministic_and_frame_rate_independent() {
        let a = Flight::spawn(
            "❤️",
            3.0,
            1000.0,
            700.0,
            [0.1, 0.9, 0.3, 0.7, 0.2, 0.8, 0.4, 0.6, 0.5, 0.3],
        );
        let b = a.clone();
        for hz in [30.0_f64, 60.0, 144.0] {
            let t = 3.0 + (1.7 * hz).round() / hz; // a moment every rate lands on
            assert_eq!(flight_pose(&a, t), flight_pose(&b, t));
        }
        assert_eq!(flight_pose(&a, 4.7), flight_pose(&b, 4.7));
    }

    #[test]
    fn motion_randoms_shape_the_flight_inside_their_ranges() {
        for k in 0..=10 {
            let v = f64::from(k) / 10.0;
            let f = Flight::spawn("x", 0.0, 1000.0, 800.0, [v; RANDOMS]);
            assert!((LIFE_MIN_S..=LIFE_MAX_S).contains(&f.life));
            assert!((700.0..=900.0).contains(&f.x0));
            assert!(f.size >= SIZE_MIN * 0.92 - 1e-9 && f.size <= SIZE_MAX * 1.08 + 1e-9);
        }
        // Out of range and non-finite numbers are clamped, never a panic or a NaN.
        let f = Flight::spawn(
            "x",
            0.0,
            1000.0,
            800.0,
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
}
