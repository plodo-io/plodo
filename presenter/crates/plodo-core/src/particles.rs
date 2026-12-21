//! Closed-form particle model of the celebration overlay (plan 7.1, 7.2; bugs B5, B6, B7).
//!
//! Each vote spawns a [`Particle`]; its pose is a pure function of time, so any frame rate
//! gives the same path. With `n = (t - t_spawn) * 60` (real-valued reference frames), `g = -0.1`:
//!
//! ```text
//! x(n) = x0 + vx * n
//! y(n) = y0 + vy * n + g * n * (n - 1) / 2     // equals the old per-frame loop at integer n
//! s(n) = 0.99^n
//! alive = s(n) >= 0.1 && y(n) >= 0
//! ```
//!
//! The old loop per frame: `translation += velocity; velocity += gravity; scale *= 0.99`
//! (CelebrationScreen.vue:34-40), so pose at frame `n` is the state after `n` such updates.
//! y grows downwards, units are logical points. No clock, OS or RNG dependency: callers pass
//! the time and the random numbers (or a seed for [`Rng`]).

use std::collections::VecDeque;

/// Reference frame rate of the original motion (frames per second).
pub const REFERENCE_FPS: f64 = 60.0;
/// Gravity in points per frame^2 (upward, so negative y). CelebrationScreen.vue:10 `Vector(0, -0.1)`.
pub const GRAVITY: f64 = -0.1;
/// Scale factor applied per frame. CelebrationScreen.vue:40 `emoji.scale * 0.99`.
pub const SCALE_PER_FRAME: f64 = 0.99;
/// A particle is culled when its scale falls below this. CelebrationScreen.vue:50.
pub const MIN_SCALE: f64 = 0.1;
/// Default cap on live particles (plan B7).
pub const DEFAULT_CAP: usize = 400;
/// Cap for machines without a GPU (plan section on CPU painters).
pub const CPU_PAINTER_CAP: usize = 100;

/// One emoji in flight.
#[derive(Debug, Clone, PartialEq)]
pub struct Particle {
    /// The emoji (vote option id).
    pub emoji: String,
    /// Spawn time in seconds.
    pub t_spawn: f64,
    /// Start centre x.
    pub x0: f64,
    /// Start centre y.
    pub y0: f64,
    /// Start velocity x, points per frame.
    pub vx: f64,
    /// Start velocity y, points per frame.
    pub vy: f64,
}

/// Where and how large to draw a particle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Centre x.
    pub x: f64,
    /// Centre y (grows downwards).
    pub y: f64,
    /// Scale, 1.0 at spawn.
    pub scale: f64,
}

/// Keeps `u` inside [0, 1); NaN becomes 0.
fn unit(u: f64) -> f64 {
    if u.is_nan() {
        0.0
    } else {
        u.clamp(0.0, 1.0 - f64::EPSILON)
    }
}

impl Particle {
    /// Spawns at time `t` on an overlay of `w` x `h` points (CelebrationScreen.vue:56-69).
    /// `u1`, `u2`, `u3` are uniform in [0, 1).
    pub fn spawn(emoji: &str, t: f64, w: f64, h: f64, u1: f64, u2: f64, u3: f64) -> Self {
        let (u1, u2, u3) = (unit(u1), unit(u2), unit(u3));
        Self {
            emoji: emoji.to_owned(),
            t_spawn: t,
            // CelebrationScreen.vue:50-52: margin 0.1 W, width W - 8 m = 0.2 W, x = u * 0.2 W + 7 m.
            x0: u1 * 0.2 * w + 0.7 * w,
            // CelebrationScreen.vue:54 `this.two.height * 1.0`.
            y0: h,
            // CelebrationScreen.vue:60 `4 * (Math.random() - 0.7)`.
            vx: 4.0 * (u2 - 0.7),
            // CelebrationScreen.vue:61 `-(Math.random() * 1)`.
            vy: -u3,
        }
    }
}

/// Pose of `p` at time `t` (seconds); `None` when culled or when `t` is before the spawn.
/// Never panics; NaN or infinite times give `None`.
pub fn pose(p: &Particle, t: f64) -> Option<Pose> {
    let n = (t - p.t_spawn) * REFERENCE_FPS;
    if !n.is_finite() || n < 0.0 {
        return None;
    }
    let scale = SCALE_PER_FRAME.powf(n);
    let x = p.x0 + p.vx * n;
    let y = p.y0 + p.vy * n + GRAVITY * n * (n - 1.0) / 2.0;
    // Written so that NaN results are culled too.
    if scale >= MIN_SCALE && y >= 0.0 && x.is_finite() {
        Some(Pose { x, y, scale })
    } else {
        None
    }
}

/// Small seeded SplitMix64 generator yielding numbers in [0, 1). Same seed, same sequence.
#[derive(Debug, Clone)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Creates a generator from a caller-supplied seed.
    pub fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next raw 64-bit value.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Next number in [0, 1) (53 random bits).
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// Live particles in insertion order (later ones are drawn on top).
#[derive(Debug, Clone)]
pub struct Particles {
    live: VecDeque<Particle>,
    cap: usize,
}

impl Default for Particles {
    fn default() -> Self {
        Self::new()
    }
}

impl Particles {
    /// Empty container with the default cap of 400.
    pub fn new() -> Self {
        Self {
            live: VecDeque::new(),
            cap: DEFAULT_CAP,
        }
    }

    /// Current cap.
    pub fn cap(&self) -> usize {
        self.cap
    }

    /// Sets the cap (100 on machines without a GPU); the oldest are dropped if over it.
    pub fn set_cap(&mut self, cap: usize) {
        self.cap = cap;
        self.trim();
    }

    fn trim(&mut self) {
        while self.live.len() > self.cap {
            self.live.pop_front();
        }
    }

    /// Adds one particle; above the cap the oldest is removed first (B7).
    pub fn spawn(&mut self, p: Particle) {
        self.live.push_back(p);
        self.trim();
    }

    /// Removes every particle whose pose is `None` at `t` (B5: call every frame).
    pub fn cull(&mut self, t: f64) {
        self.live.retain(|p| pose(p, t).is_some());
    }

    /// Emoji and pose of each live particle at `t`, in insertion order; culled ones are skipped.
    pub fn poses(&self, t: f64) -> Vec<(&str, Pose)> {
        self.live
            .iter()
            .filter_map(|p| pose(p, t).map(|po| (p.emoji.as_str(), po)))
            .collect()
    }

    /// True when nothing is live: the caller arms no frame timer (B5).
    pub fn is_empty(&self) -> bool {
        self.live.is_empty()
    }

    /// Number of live particles.
    pub fn len(&self) -> usize {
        self.live.len()
    }

    /// Removes everything.
    pub fn clear(&mut self) {
        self.live.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The per-frame loop the closed form must equal: returns the state after `n` updates.
    fn old_loop(p: &Particle, n: u32) -> (f64, f64, f64) {
        let (mut x, mut y, vx, mut vy, mut s) = (p.x0, p.y0, p.vx, p.vy, 1.0f64);
        for _ in 0..n {
            x += vx;
            y += vy;
            vy += GRAVITY;
            s *= 0.99;
        }
        (x, y, s)
    }

    #[test]
    fn b6_pose_matches_js_loop() {
        let triples = [
            (0.0, 0.0, 0.0),
            (0.5, 0.9, 0.99),
            (0.999, 0.3, 0.4),
            (0.2, 0.7, 0.01),
        ];
        for (u1, u2, u3) in triples {
            let p = Particle::spawn("🎉", 3.0, 1920.0, 1080.0, u1, u2, u3);
            let mut seen_alive = 0;
            for n in 0..=300u32 {
                let (x, y, s) = old_loop(&p, n);
                let t = p.t_spawn + f64::from(n) / 60.0;
                let got = pose(&p, t);
                let clearly_dead = s < MIN_SCALE - 1e-9 || y < -1e-9;
                let clearly_alive = s > MIN_SCALE + 1e-9 && y > 1e-9;
                if clearly_alive {
                    let g = got.expect("alive");
                    assert!((g.x - x).abs() < 1e-4, "x n={n}");
                    assert!((g.y - y).abs() < 1e-4, "y n={n}");
                    assert!((g.scale - s).abs() < 1e-4, "s n={n}");
                    seen_alive += 1;
                } else if clearly_dead {
                    assert!(got.is_none(), "n={n} should be culled");
                }
            }
            assert!(seen_alive > 10);
        }
    }

    #[test]
    fn b6_frame_rate_independent() {
        let t_end = 2.0;
        let mut results = Vec::new();
        for hz in [30u32, 60, 144] {
            let mut ps = Particles::new();
            ps.spawn(Particle::spawn("🎉", 0.0, 1000.0, 1500.0, 0.3, 0.8, 0.6));
            for k in 0..=(2 * hz) {
                if k == hz / 2 {
                    ps.spawn(Particle::spawn("🔥", 0.5, 1000.0, 1500.0, 0.6, 0.2, 0.1));
                }
                ps.cull(f64::from(k) / f64::from(hz));
            }
            results.push(
                ps.poses(t_end)
                    .into_iter()
                    .map(|(e, p)| (e.to_owned(), p))
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(results[0].len(), 2);
        assert_eq!(results[0], results[1]);
        assert_eq!(results[1], results[2]);
    }

    /// Step at 60 Hz until the first culled frame; returns its frame index.
    fn first_dead_frame(p: &Particle) -> u32 {
        (0..10_000u32)
            .find(|n| pose(p, p.t_spawn + f64::from(*n) / 60.0).is_none())
            .expect("culled eventually")
    }

    #[test]
    fn b5_cull_every_frame() {
        // Cause 1: scale. Tall overlay, y never reaches 0 first.
        let tall = Particle::spawn("🎉", 0.0, 1000.0, 1.0e6, 0.5, 0.5, 0.0);
        let n_tall = first_dead_frame(&tall);
        let (_, y_prev, s_prev) = old_loop(&tall, n_tall - 1);
        let (_, y_dead, s_dead) = old_loop(&tall, n_tall);
        assert!(s_prev >= MIN_SCALE && y_prev >= 0.0);
        assert!(s_dead < MIN_SCALE && y_dead >= 0.0);

        // Cause 2: y below 0. Short overlay, fast rise.
        let short = Particle::spawn("🎉", 0.0, 1000.0, 100.0, 0.5, 0.5, 0.99);
        let n_short = first_dead_frame(&short);
        let (_, y_prev, s_prev) = old_loop(&short, n_short - 1);
        let (_, y_dead, s_dead) = old_loop(&short, n_short);
        assert!(y_prev >= 0.0 && s_prev >= MIN_SCALE);
        assert!(y_dead < 0.0 && s_dead >= MIN_SCALE);
        assert!(n_short < n_tall);

        // Container: culled every frame, then empty; never returned after cull.
        let mut ps = Particles::new();
        ps.spawn(short);
        ps.spawn(tall);
        for k in 0..(n_tall + 5) {
            let t = f64::from(k) / 60.0;
            ps.cull(t);
            assert_eq!(ps.poses(t).len(), ps.len());
            if k >= n_short && k < n_tall {
                assert_eq!(ps.len(), 1, "frame {k}");
            }
            if k >= n_tall {
                assert!(ps.is_empty(), "frame {k}");
            }
        }
        assert!(ps.poses(100.0).is_empty());
    }

    #[test]
    fn b7_particle_cap() {
        let mut ps = Particles::new();
        for i in 0..1000 {
            ps.spawn(Particle::spawn(
                &i.to_string(),
                0.0,
                100.0,
                100.0,
                0.5,
                0.5,
                0.5,
            ));
        }
        assert_eq!(ps.len(), 400);
        let ids: Vec<String> = ps.poses(0.0).iter().map(|(e, _)| (*e).to_owned()).collect();
        let want: Vec<String> = (600..1000).map(|i: i32| i.to_string()).collect();
        assert_eq!(ids, want);

        let mut small = Particles::new();
        small.set_cap(CPU_PAINTER_CAP);
        for i in 0..1000 {
            small.spawn(Particle::spawn(
                &i.to_string(),
                0.0,
                100.0,
                100.0,
                0.5,
                0.5,
                0.5,
            ));
        }
        assert_eq!(small.len(), 100);
        small.clear();
        assert!(small.is_empty());
    }

    #[test]
    fn particles_spawn_ranges() {
        let (w, h) = (1920.0, 1080.0);
        let mut rng = Rng::new(42);
        for _ in 0..10_000 {
            let (u1, u2, u3) = (rng.next_f64(), rng.next_f64(), rng.next_f64());
            let p = Particle::spawn("🎉", 1.0, w, h, u1, u2, u3);
            assert!(p.x0 >= 0.70 * w && p.x0 < 0.90 * w);
            assert_eq!(p.y0, h);
            assert!(p.vx >= -2.8 && p.vx < 1.2);
            assert!(p.vy <= 0.0 && p.vy > -1.0);
        }
    }

    #[test]
    fn particles_seed_is_deterministic() {
        let take = |seed| {
            let mut r = Rng::new(seed);
            (0..16).map(|_| r.next_f64()).collect::<Vec<_>>()
        };
        assert_eq!(take(7), take(7));
        assert_ne!(take(7), take(8));
        assert!(take(7).iter().all(|u| (0.0..1.0).contains(u)));
    }

    #[test]
    fn particles_bad_time_no_panic() {
        let p = Particle::spawn("🎉", 5.0, 100.0, 100.0, 0.5, 0.5, 0.5);
        for t in [
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            1.0e300,
            -1.0e300,
            4.99,
            0.0,
        ] {
            assert!(pose(&p, t).is_none(), "t={t}");
        }
        let bad = Particle::spawn("🎉", f64::NAN, f64::NAN, f64::INFINITY, f64::NAN, 2.0, -1.0);
        assert!(pose(&bad, 1.0).is_none());
        let mut ps = Particles::new();
        ps.spawn(p);
        ps.cull(f64::NAN);
        assert!(ps.is_empty());
    }
}
