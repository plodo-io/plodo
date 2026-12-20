//! Rate, trend and sparkline history for one voting option (plan §9.4, B4, B21).
//!
//! The caller owns the clock: `t` is seconds as `f64`. It calls [`RateHistory::sample`] twice a second
//! from a timer and [`RateHistory::on_vote`] at once for each vote, so the step edge is sharp. Nothing
//! here depends on a view; the value lives in app state and survives route changes (B21).
//!
//! Bound (B4): time is cut into half-second slots. A sample that falls in the same slot as the newest
//! one REPLACES it (the later time and count win), so a burst of 10 000 votes in one second adds at
//! most two samples. Samples older than 60 s are dropped, except one anchor at or before `t - 60`
//! that `rate()` still needs. A slot holds one sample, so the window needs at most 122 samples;
//! [`CAPACITY`] is 128 and is also enforced as a hard limit.
//!
//! Definitions (plan lines 726-744):
//! * `rate()` = count now minus count 60 s ago (the newest sample at or before `t - 60`; 0 when
//!   there is none, i.e. before the first sample of the session).
//! * `trend()` = sign of `rate` now minus `rate` 5 s ago (same lookup, 0 when none).
//! * `sparkline()` = the RATE of every sample of the last 60 s, oldest first, zero-padded on the left
//!   to [`SPARK_POINTS`] points, with the maximum alongside.
//!
//! A restored session (rule): [`RateHistory::starting_at`] begins the history at the restored count
//! with rate 0, so the card does not show rate = total for a minute after a restart. A history that
//! starts empty (a new session) still gives a first sample with a non-zero count the baseline 0.

use std::collections::VecDeque;

/// Hard upper bound of the sample buffer (60 s of 2 Hz slots plus the anchor and headroom).
pub const CAPACITY: usize = 128;
/// Number of points of a sparkline: 60 s at 2 Hz.
pub const SPARK_POINTS: usize = 120;

const SLOT_SECONDS: f64 = 0.5;
const RATE_WINDOW: f64 = 60.0;
const TREND_WINDOW: f64 = 5.0;

/// Direction of the rate over the last 5 s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trend {
    Up,
    Down,
    Flat,
}

/// One sample: time (s), running count, rate at that time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub t: f64,
    pub count: u64,
    pub rate: u64,
}

/// Sparkline points (rate per sample, oldest first) and their maximum, for y-scaling.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sparkline {
    pub points: Vec<u64>,
    pub max: u64,
}

/// Bounded history of one option.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RateHistory {
    samples: VecDeque<Sample>,
}

fn slot(t: f64) -> i64 {
    (t / SLOT_SECONDS).floor() as i64
}

impl RateHistory {
    pub fn new() -> Self {
        Self::default()
    }

    /// A history for a restored session that already has `count` votes at time `t`: an anchor sample
    /// one rate window before `t` holds `count`, so the rate reads 0 until new votes arrive.
    pub fn starting_at(t: f64, count: u64) -> Self {
        let mut h = Self::default();
        if t.is_finite() {
            h.samples.push_back(Sample {
                t: t - RATE_WINDOW,
                count,
                rate: 0,
            });
        }
        h
    }

    /// Forgets everything (new session).
    pub fn reset(&mut self) {
        self.samples.clear();
    }

    /// Number of stored samples; never above [`CAPACITY`].
    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    /// Timer sample, twice a second.
    pub fn sample(&mut self, t: f64, count: u64) {
        self.push(t, count);
    }

    /// A vote arrived: sample at once so the step edge is sharp.
    pub fn on_vote(&mut self, t: f64, count: u64) {
        self.push(t, count);
    }

    fn push(&mut self, t: f64, count: u64) {
        if !t.is_finite() {
            return;
        }
        if self.samples.back().is_some_and(|last| t < last.t) {
            return; // time went backwards: ignored
        }
        let rate = count.saturating_sub(self.at_or_before(t - RATE_WINDOW).map_or(0, |s| s.count));
        let s = Sample { t, count, rate };
        match self.samples.back_mut() {
            Some(last) if slot(last.t) == slot(t) => *last = s,
            _ => self.samples.push_back(s),
        }
        let cutoff = t - RATE_WINDOW;
        while self.samples.len() >= 2 && self.samples[1].t <= cutoff {
            self.samples.pop_front();
        }
        while self.samples.len() > CAPACITY {
            self.samples.pop_front();
        }
    }

    /// Newest sample at or before `t`.
    fn at_or_before(&self, t: f64) -> Option<&Sample> {
        let n = self.samples.partition_point(|s| s.t <= t);
        n.checked_sub(1).map(|i| &self.samples[i])
    }

    /// Votes in the last 60 s.
    pub fn rate(&self) -> u64 {
        self.samples.back().map_or(0, |s| s.rate)
    }

    /// Direction of the rate over the last 5 s.
    pub fn trend(&self) -> Trend {
        let Some(last) = self.samples.back() else {
            return Trend::Flat;
        };
        let then = self
            .at_or_before(last.t - TREND_WINDOW)
            .map_or(0, |s| s.rate);
        match last.rate.cmp(&then) {
            std::cmp::Ordering::Greater => Trend::Up,
            std::cmp::Ordering::Less => Trend::Down,
            std::cmp::Ordering::Equal => Trend::Flat,
        }
    }

    /// Rate of every sample of the last 60 s, oldest first, zero-padded on the left.
    pub fn sparkline(&self) -> Sparkline {
        let mut tail: Vec<u64> = match self.samples.back() {
            Some(last) => self
                .samples
                .iter()
                .filter(|s| s.t > last.t - RATE_WINDOW)
                .map(|s| s.rate)
                .collect(),
            None => Vec::new(),
        };
        if tail.len() > SPARK_POINTS {
            tail.drain(..tail.len() - SPARK_POINTS);
        }
        let mut points = vec![0; SPARK_POINTS - tail.len()];
        points.extend(tail);
        let max = points.iter().copied().max().unwrap_or(0);
        Sparkline { points, max }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Time of tick `k` at 2 Hz.
    fn tick(k: u32) -> f64 {
        f64::from(k) / 2.0
    }

    #[test]
    fn stats_first_minute_line_equals_total() {
        // Plan §9.4 golden 1; SmileyCounter.vue:101-107 (rate equals total in the first minute).
        let mut h = RateHistory::new();
        let mut count = 0;
        let mut totals = Vec::new();
        for k in 0..=118 {
            let t = tick(k);
            if [5.0, 10.0, 20.0].contains(&t) {
                count += 1;
                h.on_vote(t, count);
            }
            h.sample(t, count);
            totals.push(count);
            assert_eq!(h.rate(), count, "t={t}");
            let line = h.sparkline();
            let tail = &line.points[SPARK_POINTS - totals.len()..];
            assert_eq!(tail, &totals[..], "t={t}");
            assert!(
                line.points[..SPARK_POINTS - totals.len()]
                    .iter()
                    .all(|&p| p == 0)
            );
        }
    }

    #[test]
    fn stats_voting_stopped_decays() {
        // Plan §9.4 golden 2; SmileyCounter.vue:101-107.
        let mut h = RateHistory::new();
        let mut count = 0;
        for k in 0..=200 {
            let t = tick(k); // 0..=100 s
            if (1.0..=10.0).contains(&t) && t.fract() == 0.0 {
                count += 1;
                h.on_vote(t, count);
            }
            h.sample(t, count);
            if (10.0..=60.0).contains(&t) {
                assert_eq!(h.rate(), 10, "holds at t={t}");
            }
            if t >= 70.0 {
                assert_eq!(h.rate(), 0, "zero at t={t}");
                assert_eq!(h.sparkline().points.last(), Some(&0));
            }
        }
        assert_eq!(
            h.sparkline().max,
            10,
            "the last 60 s still hold the plateau"
        );
    }

    #[test]
    fn stats_trend_arrow() {
        // Plan §9.4 golden 3; arrow rule SmileyCounter.vue:109-114.
        let mut h = RateHistory::new();
        let mut count = 0;
        for k in 0..=240 {
            let t = tick(k); // 0..=120 s
            if (10.0..20.0).contains(&t) && k % 2 == 0 {
                count += 1; // burst: one vote per second
                h.on_vote(t, count);
            }
            h.sample(t, count);
            if t == 0.0 {
                assert_eq!(h.trend(), Trend::Flat);
            }
            if t == 15.0 {
                assert_eq!(h.trend(), Trend::Up, "during the burst");
            }
            if t == 40.0 {
                assert_eq!(h.trend(), Trend::Flat, "nothing changes");
            }
            if t == 75.0 {
                assert_eq!(h.trend(), Trend::Down, "window drains");
            }
            if t == 100.0 {
                assert_eq!(h.trend(), Trend::Flat, "drained");
            }
        }
    }

    #[test]
    fn stats_restored_session_starts_at_rate_zero() {
        let mut h = RateHistory::starting_at(100.0, 50);
        assert_eq!(h.rate(), 0);
        h.sample(100.0, 50);
        assert_eq!(h.rate(), 0);
        h.sample(100.5, 50);
        assert_eq!(h.rate(), 0);
        h.on_vote(101.0, 51);
        assert_eq!(h.rate(), 1);
        assert_eq!(h.trend(), Trend::Up);
        for k in 0..400 {
            let t = 101.5 + f64::from(k) / 2.0;
            h.sample(t, 51);
            assert!(h.len() <= CAPACITY);
            if t >= 101.0 + 60.0 {
                assert_eq!(h.rate(), 0, "the vote leaves the window, t={t}");
            }
        }
        // a non-finite time gives an empty history, not a panic
        assert!(RateHistory::starting_at(f64::NAN, 5).is_empty());
    }

    #[test]
    fn b4_buffer_bounded_after_10_min() {
        // Plan B4 / §9.4 golden 4: 10 minutes at 2 Hz plus bursts.
        let mut h = RateHistory::new();
        let mut count = 0u64;
        let mut votes_at: Vec<(f64, u64)> = Vec::new(); // (t, n)
        for k in 0..=1200 {
            let t = tick(k);
            // A burst of 10 000 votes inside one second (t = 100.0 .. 101.0).
            if k == 200 {
                for i in 0..10_000 {
                    count += 1;
                    h.on_vote(100.0 + f64::from(i) / 10_000.0, count);
                    assert!(h.len() <= CAPACITY);
                }
                votes_at.push((100.5, 10_000));
            }
            // Small bursts of 3 votes every 7 s, and two more inside the last minute.
            if k % 14 == 1 || k == 1120 || k == 1160 {
                for _ in 0..3 {
                    count += 1;
                    h.on_vote(t + 0.1, count);
                }
                votes_at.push((t + 0.1, 3));
            }
            h.sample(t, count);
            assert!(h.len() <= CAPACITY, "len {} at t={t}", h.len());
        }
        // Truth over (540, 600]: the votes in the last 60 s.
        let truth: u64 = votes_at
            .iter()
            .filter(|(t, _)| *t > 540.0 && *t <= 600.0)
            .map(|(_, n)| n)
            .sum();
        assert!(truth > 0);
        assert_eq!(h.rate(), truth);
        assert_eq!(h.sparkline().points.len(), SPARK_POINTS);
    }

    #[test]
    fn b21_history_survives_route_change() {
        // Plan B21: sampling continues while nothing reads the output (SmileyCounter.vue:88-97 reset it).
        let mut h = RateHistory::new();
        let mut count = 0;
        for k in 0..60 {
            let t = tick(k); // 30 s, nobody reads
            if k % 6 == 0 {
                count += 1;
                h.on_vote(t, count);
            }
            h.sample(t, count);
        }
        let line = h.sparkline();
        assert_eq!(line.max, count);
        assert_eq!(h.rate(), count);
        let distinct: std::collections::BTreeSet<_> = line.points.iter().collect();
        assert!(distinct.len() > 2, "history is real, not flat: {line:?}");
    }

    #[test]
    fn stats_time_backwards_ignored() {
        let mut h = RateHistory::new();
        h.sample(10.0, 5);
        let before = h.clone();
        h.sample(9.0, 7);
        h.on_vote(1.0, 8);
        h.sample(f64::NAN, 9);
        assert_eq!(h, before);
        assert_eq!(h.rate(), 5);
    }

    #[test]
    fn stats_idle_output_is_equal_and_reset_clears() {
        let mut h = RateHistory::new();
        for k in 0..130 {
            h.sample(tick(k), 0);
        }
        let (r, tr, sp) = (h.rate(), h.trend(), h.sparkline());
        h.sample(tick(130), 0);
        assert_eq!((r, tr, sp), (h.rate(), h.trend(), h.sparkline()));
        h.on_vote(70.0, 1);
        h.reset();
        assert!(h.is_empty());
        assert_eq!(h.rate(), 0);
        assert_eq!(h.sparkline().points, vec![0; SPARK_POINTS]);
    }
}
