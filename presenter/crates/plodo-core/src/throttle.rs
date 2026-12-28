//! How many of the audience's reactions are drawn (P3: a presentation is running, so it must not stutter).
//!
//! Load never changes how a reaction looks: its size, its flight and its glow are the same in a full hall as in an empty
//! one. The one lever is how many of the arriving reactions are picked for the screen. A [`Sampler`] lets a burst in,
//! then as many a second as its limit allows, and sees to it that no kind of reaction is crowded out. Once a second the
//! shell tells [`Throttle::observe`] how many frames were drawn and how many were late (an interval over 1.5 times the
//! refresh period). An odd late frame counts for nothing: the limit drops when lateness lasts, or is heavy, and comes
//! back after a few good seconds. Pure: no clock, no I/O.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// A frame interval longer than this many refresh periods is late (the gate's rule, runbook P3.1).
pub const LATE_FACTOR: f64 = 1.5;
/// A second with more than this share of late frames is a bad one; [`BAD_SECONDS`] in a row lower the limit.
pub const BAD_SHARE: f64 = 0.05;
pub const BAD_SECONDS: u32 = 2;
/// More than this share of late frames lowers the limit at once.
pub const HEAVY_SHARE: f64 = 0.20;
/// A second with at most this share of late frames is a clean one.
pub const CLEAN_SHARE: f64 = 0.02;
/// The limit is multiplied by this when frames are late.
pub const DECREASE: f64 = 0.8;
/// Clean seconds in a row before the limit rises.
pub const CLEAN_SECONDS: u32 = 3;
/// The limit is multiplied by this (at least one more) after the clean seconds.
pub const INCREASE: f64 = 1.15;

/// Seconds left out after the overlay had nothing to draw: its first frames back are uneven and say nothing about load.
pub const SETTLE_SECONDS: u32 = 2;
/// A pause between frames longer than this is the overlay resting, not a late frame.
pub const IDLE_GAP_MS: f64 = 500.0;
/// Roughly how long an emoji flies, a little over: the sample then leaves room on screen for the rarer kinds.
pub const MEAN_LIFE_S: f64 = 3.3;
/// A kind of reaction that has not been drawn for this long is drawn when it comes, whatever else is flooding in. This is
/// the time at the full rate; at a lower one it is longer in proportion, so that it does not undo the choice.
pub const REPRESENT_S: f64 = 2.0;
/// New emoji that may start at once, when the screen has been quiet.
pub const BURST: usize = 60;
/// The fewest reactions a second of a flood that are drawn, however the machine does. Unless the presenter chose
/// [`Density::Calm`], a small session, about five reactions a second with a round of applause of some forty now and then, is below it with
/// room to spare, so that the burst is there again for the next round: it is never sampled.
pub const FLOOR_PER_S: f64 = 8.0;

/// How calm the presenter wants the screen. [`Density::Lively`] and [`Density::Full`] change nothing in a small session;
/// [`Density::Calm`] draws fewer in every session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Density {
    Calm,
    Lively,
    #[default]
    Full,
}

impl Density {
    /// In the order of the control.
    pub const ALL: [Density; 3] = [Density::Calm, Density::Lively, Density::Full];

    /// The most reactions drawn a second in a flood that keeps going.
    #[must_use]
    pub const fn per_second(self) -> f64 {
        match self {
            Density::Calm => 4.5,
            Density::Lively => 15.0,
            Density::Full => 30.0,
        }
    }

    /// The share of the reactions that are drawn, flood or not.
    #[must_use]
    pub const fn share(self) -> f64 {
        match self {
            Density::Calm => 0.5625,
            Density::Lively | Density::Full => 1.0,
        }
    }

    /// The word for this choice.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Density::Calm => "Calm",
            Density::Lively => "Lively",
            Density::Full => "Full",
        }
    }
}

/// Picks which reactions are drawn: all of a burst, then as many a second as the screen empties and the presenter wants,
/// in the mix they arrive in, and every kind at least now and then. The rest are counted by the session but never reach
/// the overlay. Only [`Density::Calm`] samples a small session.
#[derive(Debug, Clone, PartialEq)]
pub struct Sampler {
    admission: Admission,
    limit: usize,
    density: Density,
    /// Grows by the share with each reaction; a whole one lets the next be drawn.
    credit: f64,
    /// When each kind was last drawn.
    drawn: HashMap<String, f64>,
}

impl Sampler {
    #[must_use]
    pub fn new(limit: usize) -> Self {
        Self {
            admission: Admission::new(BURST),
            limit: limit.max(1),
            density: Density::default(),
            // A whole one, so that the very first is drawn.
            credit: 1.0,
            drawn: HashMap::new(),
        }
    }

    /// The number of emoji the machine can keep in flight.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
    }

    /// What the presenter chose.
    pub fn set_density(&mut self, density: Density) {
        self.density = density;
    }

    /// The reactions a second of a flood that are drawn.
    fn rate(&self) -> f64 {
        (self.limit as f64 / MEAN_LIFE_S)
            .max(FLOOR_PER_S)
            .min(self.density.per_second())
    }

    /// Whether the reaction `kind` that came at `now` (seconds) is one to draw.
    pub fn take(&mut self, now: f64, kind: &str) -> bool {
        let rate = self.rate();
        let represent = REPRESENT_S * (Density::Full.per_second() / rate).max(1.0);
        self.credit += self.density.share();
        let wanted = self.credit >= 1.0;
        if wanted {
            self.credit -= 1.0;
        }
        let picked = (wanted && self.admission.take(now, rate))
            || self.drawn.get(kind).is_none_or(|at| now - at >= represent);
        if picked {
            self.drawn.insert(kind.to_owned(), now);
        }
        picked
    }
}

/// Paces new emoji: up to `burst` at once, then `rate` a second.
#[derive(Debug, Clone, PartialEq)]
pub struct Admission {
    tokens: f64,
    burst: f64,
    at: f64,
}

impl Admission {
    #[must_use]
    pub fn new(burst: usize) -> Self {
        let burst = burst.max(1) as f64;
        Self {
            tokens: burst,
            burst,
            at: 0.0,
        }
    }

    /// Whether one more may start at `now` (seconds), with `rate` a second coming free.
    pub fn take(&mut self, now: f64, rate: f64) -> bool {
        if now > self.at {
            self.tokens = (self.tokens + (now - self.at) * rate).min(self.burst);
            self.at = now;
        }
        // A token that is whole but for rounding counts.
        if self.tokens < 1.0 - 1e-9 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}

/// The limit and the state to move it.
#[derive(Debug, Clone, PartialEq)]
pub struct Throttle {
    limit: usize,
    min: usize,
    max: usize,
    clean: u32,
    bad: u32,
    /// Seconds still left out after a pause.
    settle: u32,
}

impl Throttle {
    /// A throttle that starts at `max` and never goes below `min` (`min` is raised to at least 1 and lowered to `max`).
    #[must_use]
    pub fn new(min: usize, max: usize) -> Self {
        let max = max.max(1);
        let min = min.clamp(1, max);
        Self {
            limit: max,
            min,
            max,
            clean: 0,
            bad: 0,
            settle: 0,
        }
    }

    /// The number of emoji the overlay may have in flight now.
    #[must_use]
    pub fn limit(&self) -> usize {
        self.limit
    }

    /// Feeds one second of observation: `frames` drawn and `late` of them late. Returns the new limit.
    ///
    /// A second with no frames at all (the overlay was idle or hidden) changes nothing.
    pub fn observe(&mut self, frames: u32, late: u32) -> usize {
        if frames == 0 {
            self.settle = SETTLE_SECONDS;
            return self.limit;
        }
        if self.settle > 0 {
            self.settle -= 1;
            return self.limit;
        }
        let share = f64::from(late) / f64::from(frames);
        if share > BAD_SHARE {
            self.clean = 0;
            self.bad += 1;
            if share > HEAVY_SHARE || self.bad >= BAD_SECONDS {
                self.bad = 0;
                self.limit = ((self.limit as f64 * DECREASE) as usize).max(self.min);
            }
        } else {
            self.bad = 0;
            if share <= CLEAN_SHARE {
                self.clean += 1;
                if self.clean >= CLEAN_SECONDS {
                    self.clean = 0;
                    self.limit = ((self.limit as f64 * INCREASE).ceil() as usize)
                        .max(self.limit + 1)
                        .min(self.max);
                }
            } else {
                // Neither good nor bad: hold, and start the clean count again.
                self.clean = 0;
            }
        }
        self.limit
    }
}

/// Counts the late frames of a list of frame timestamps in milliseconds: intervals over `LATE_FACTOR` refresh periods.
#[must_use]
pub fn late_frames(frames_ms: &[f64], refresh_hz: f64) -> u32 {
    let late_over = LATE_FACTOR * 1000.0 / refresh_hz.max(1.0);
    frames_ms
        .windows(2)
        .filter(|w| (late_over..IDLE_GAP_MS).contains(&(w[1] - w[0])))
        .count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttle_starts_at_max_and_holds_when_clean_for_less_than_the_wait() {
        let mut t = Throttle::new(20, 400);
        assert_eq!(t.limit(), 400);
        for _ in 0..CLEAN_SECONDS - 1 {
            assert_eq!(t.observe(60, 0), 400);
        }
    }

    #[test]
    fn throttle_ignores_an_odd_late_frame() {
        let mut t = Throttle::new(20, 400);
        for _ in 0..100 {
            assert_eq!(t.observe(60, 1), 400, "one hiccup a second is not load");
        }
    }

    #[test]
    fn throttle_drops_by_a_fifth_when_lateness_lasts_two_seconds() {
        let mut t = Throttle::new(20, 400);
        assert_eq!(t.observe(60, 4), 400, "one bad second may pass");
        assert_eq!(t.observe(60, 4), 320);
        assert_eq!(t.observe(60, 4), 320);
        assert_eq!(t.observe(60, 4), 256);
    }

    #[test]
    fn throttle_drops_at_once_when_a_fifth_of_the_frames_are_late() {
        let mut t = Throttle::new(20, 400);
        assert_eq!(t.observe(32, 22), 320);
    }

    #[test]
    fn throttle_comes_back_despite_odd_late_frames() {
        let mut t = Throttle::new(20, 400);
        for _ in 0..30 {
            t.observe(60, 30);
        }
        for _ in 0..200 {
            t.observe(60, 1);
        }
        assert_eq!(t.limit(), 400);
    }

    #[test]
    fn the_first_seconds_after_a_pause_do_not_count() {
        let mut t = Throttle::new(20, 100);
        t.observe(0, 0);
        assert_eq!(t.observe(2, 1), 100, "the overlay just appeared");
        assert_eq!(t.observe(30, 20), 100);
        assert_eq!(t.observe(30, 20), 80, "after that it counts");
    }

    #[test]
    fn a_pause_between_frames_is_not_a_late_frame() {
        assert_eq!(late_frames(&[0.0, 16.7, 2000.0, 2016.7, 2070.0], 60.0), 1);
    }

    #[test]
    fn a_small_session_is_never_sampled() {
        // The worst the machine and the choices that leave a small session alone can do.
        let mut s = Sampler::new(1);
        s.set_density(Density::Lively);
        // Ten minutes: five a second on average, unevenly, and a round of applause every twenty seconds.
        let mut now = 0.0;
        for i in 0..3000_u32 {
            if i % 100 == 0 {
                assert!((0..40).all(|_| s.take(now, "a")), "applause at {now}");
            }
            now += [0.02, 0.38, 0.05, 0.35][i as usize % 4];
            assert!(s.take(now, "a"), "at {now}");
        }
    }

    #[test]
    fn calm_draws_nine_of_sixteen_in_a_small_session() {
        let mut s = Sampler::new(100);
        s.set_density(Density::Calm);
        assert!(s.take(0.0, "a"), "the first is seen");
        let drawn = (1..=400)
            .filter(|i| s.take(f64::from(*i) / 2.0, "a"))
            .count();
        assert_eq!(drawn, 225);
        // Reactions far apart are calm as they are: a kind not seen for a while is drawn.
        assert!((1..=8).all(|i| s.take(200.0 + f64::from(i) * 15.0, "a")));
    }

    #[test]
    fn each_choice_draws_its_own_rate_of_a_flood() {
        for (density, expected) in [
            (Density::Calm, 4.5_f64),
            (Density::Lively, 15.0),
            (Density::Full, 30.0),
        ] {
            let mut s = Sampler::new(100);
            s.set_density(density);
            for i in 0..8000_u32 {
                s.take(f64::from(i) / 800.0, "a");
            }
            let drawn = (8000..16000_u32)
                .filter(|i| s.take(f64::from(*i) / 800.0, "a"))
                .count();
            assert!(
                (expected * 10.0 - 3.0..=expected * 10.0 + 3.0)
                    .contains(&f64::from(u32::try_from(drawn).unwrap_or(0))),
                "{density:?}: {drawn}"
            );
        }
    }

    #[test]
    fn a_flood_is_sampled_to_what_the_screen_empties() {
        let mut s = Sampler::new(99);
        let drawn = |s: &mut Sampler, from: u32| {
            (0..800)
                .filter(|i| s.take(f64::from(from) + f64::from(*i) / 800.0, "a"))
                .count()
        };
        assert!(
            (85..=92).contains(&drawn(&mut s, 0)),
            "a burst and then 30 a second"
        );
        assert!((29..=31).contains(&drawn(&mut s, 1)));
        s.set_limit(60);
        assert!((17..=20).contains(&drawn(&mut s, 2)));
    }

    #[test]
    fn the_sample_keeps_the_mix_and_the_rare_kind_is_seen() {
        let mut s = Sampler::new(99);
        let (mut common, mut second, mut rare) = (0, 0, 0);
        for i in 0..8000_u32 {
            let now = f64::from(i) / 800.0;
            // Three in four of one kind, one in four of another, and one stranger every five seconds.
            if i % 4000 == 2001 {
                rare += u32::from(s.take(now, "rare"));
            } else if i.wrapping_mul(2_654_435_761) >> 30 == 0 {
                second += u32::from(s.take(now, "second"));
            } else {
                common += u32::from(s.take(now, "common"));
            }
        }
        assert_eq!(rare, 2, "every one of the rare kind");
        let share = f64::from(second) / f64::from(common + second);
        assert!((0.15..=0.35).contains(&share), "{share}");
    }

    #[test]
    fn admission_lets_a_burst_in_and_then_paces() {
        let mut a = Admission::new(40);
        assert_eq!((0..100).filter(|_| a.take(0.0, 10.0)).count(), 40);
        assert!(!a.take(0.05, 10.0));
        assert!(a.take(0.1, 10.0));
        assert_eq!(
            (0..100).filter(|_| a.take(100.0, 10.0)).count(),
            40,
            "never more than a burst saved up"
        );
        assert!(!a.take(99.0, 10.0), "a clock that goes back gives nothing");
    }

    #[test]
    fn throttle_never_goes_below_its_floor() {
        let mut t = Throttle::new(20, 100);
        for _ in 0..50 {
            t.observe(60, 30);
        }
        assert_eq!(t.limit(), 20);
    }

    #[test]
    fn throttle_rises_slowly_after_clean_seconds_and_stops_at_max() {
        let mut t = Throttle::new(20, 100);
        for _ in 0..10 {
            t.observe(60, 30);
        }
        let low = t.limit();
        for _ in 0..CLEAN_SECONDS {
            t.observe(60, 0);
        }
        assert!(t.limit() > low && t.limit() <= (low as f64 * 1.2) as usize + 1);
        for _ in 0..1000 {
            t.observe(60, 0);
        }
        assert_eq!(t.limit(), 100);
    }

    #[test]
    fn throttle_a_late_frame_inside_the_share_restarts_the_clean_count() {
        let mut t = Throttle::new(20, 400);
        t.observe(400, 0);
        t.observe(400, 0);
        t.observe(400, 12); // 3 %: neither clean nor bad, holds
        assert_eq!(t.limit(), 400);
        for _ in 0..CLEAN_SECONDS - 1 {
            t.observe(400, 0);
        }
        assert_eq!(t.limit(), 400, "still counting after the restart");
    }

    #[test]
    fn throttle_ignores_a_second_without_frames() {
        let mut t = Throttle::new(20, 400);
        t.observe(60, 30);
        let l = t.limit();
        assert_eq!(t.observe(0, 0), l);
    }

    #[test]
    fn throttle_degenerate_bounds_are_repaired() {
        assert_eq!(Throttle::new(0, 0).limit(), 1);
        assert_eq!(Throttle::new(500, 100).limit(), 100);
    }

    #[test]
    fn late_frames_counts_intervals_over_one_and_a_half_periods() {
        // 60 Hz: 25 ms bound
        assert_eq!(late_frames(&[0.0, 16.7, 33.4, 50.1], 60.0), 0);
        assert_eq!(late_frames(&[0.0, 16.7, 50.1, 66.8], 60.0), 1);
        assert_eq!(late_frames(&[], 60.0), 0);
        assert_eq!(late_frames(&[5.0], 60.0), 0);
        // 120 Hz: 12.5 ms bound
        assert_eq!(late_frames(&[0.0, 8.3, 25.0], 120.0), 1);
    }
}
