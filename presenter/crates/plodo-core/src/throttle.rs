//! Adaptive limit on the number of emoji in flight (P3: a presentation is running, so CPU, memory and dropped frames
//! matter more than the number of emoji).
//!
//! The overlay cannot cap its frame rate (Rune ignores frame caps for overlays), so the one lever is how many emoji it
//! draws. Once a second the shell tells [`Throttle::observe`] how many frames were drawn and how many were late (an
//! interval over 1.5 times the refresh period). The limit drops fast when frames are late and rises slowly when they
//! are not. Pure: no clock, no I/O.

/// A frame interval longer than this many refresh periods is late (the gate's rule, runbook P3.1).
pub const LATE_FACTOR: f64 = 1.5;
/// More than this share of late frames in the last second lowers the limit.
pub const LATE_SHARE: f64 = 0.01;
/// The limit is multiplied by this when frames are late.
pub const DECREASE: f64 = 0.8;
/// Clean seconds in a row before the limit rises.
pub const CLEAN_SECONDS: u32 = 5;
/// The limit is multiplied by this (at least one more) after the clean seconds.
pub const INCREASE: f64 = 1.1;

/// The limit and the state to move it.
#[derive(Debug, Clone, PartialEq)]
pub struct Throttle {
    limit: usize,
    min: usize,
    max: usize,
    clean: u32,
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
            return self.limit;
        }
        let share = f64::from(late) / f64::from(frames);
        if share > LATE_SHARE {
            self.clean = 0;
            self.limit = ((self.limit as f64 * DECREASE) as usize).max(self.min);
        } else if late == 0 {
            self.clean += 1;
            if self.clean >= CLEAN_SECONDS {
                self.clean = 0;
                self.limit = ((self.limit as f64 * INCREASE).ceil() as usize)
                    .max(self.limit + 1)
                    .min(self.max);
            }
        } else {
            // A little lateness within the share: hold, and start the clean count again.
            self.clean = 0;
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
        .filter(|w| w[1] - w[0] > late_over)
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
    fn throttle_drops_by_a_fifth_when_more_than_one_percent_is_late() {
        let mut t = Throttle::new(20, 400);
        assert_eq!(
            t.observe(60, 1),
            320,
            "1 of 60 is 1.7 %, over the 1 % bound"
        );
        assert_eq!(t.observe(60, 2), 256);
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
        t.observe(400, 2); // 0.5 %: inside the share, holds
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
