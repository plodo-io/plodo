//! Reconnect backoff (plan B16): 1, 2, 4, 8, 16 s, stays at 16 (64 until 2026-12-28: too long in the middle of a talk), reset when a stream proves alive,
//! with +-10 % jitter from a caller-supplied number so the crate needs no RNG.

/// Longest base delay in seconds.
pub const MAX_SECS: u32 = 16;

/// Backoff state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backoff {
    next_secs: u32,
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

impl Backoff {
    /// Starts at 1 s.
    pub fn new() -> Self {
        Self { next_secs: 1 }
    }

    /// Base delay (seconds) of the next retry, then doubles (capped at 16).
    /// Wait, then double.
    pub fn next_base_secs(&mut self) -> u32 {
        let now = self.next_secs;
        self.next_secs = (now * 2).min(MAX_SECS);
        now
    }

    /// Delay in seconds with jitter: `base * (0.9 + 0.2 * unit)`, `unit` in [0, 1) (clamped).
    pub fn next_delay_secs(&mut self, unit: f64) -> f64 {
        let base = f64::from(self.next_base_secs());
        let unit = if unit.is_nan() {
            0.5
        } else {
            unit.clamp(0.0, 1.0)
        };
        base * (0.9 + 0.2 * unit)
    }

    /// The stream proved alive: back to 1 s (ApiService.js:139).
    pub fn reset(&mut self) {
        self.next_secs = 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b16_backoff_sequence() {
        // ApiService.js:104-111, 139: 1,2,4..16, stays at 16; reset once a stream proves alive (not merely on open).
        let mut b = Backoff::new();
        let seq: Vec<u32> = (0..9).map(|_| b.next_base_secs()).collect();
        assert_eq!(seq, [1, 2, 4, 8, 16, 16, 16, 16, 16]);
        b.reset();
        assert_eq!(b.next_base_secs(), 1);
        // Jitter +-10 %.
        let mut b = Backoff::new();
        assert!((b.next_delay_secs(0.0) - 0.9).abs() < 1e-9);
        assert!((b.next_delay_secs(0.5) - 2.0).abs() < 1e-9);
        assert!((b.next_delay_secs(0.999_999) - 4.4).abs() < 1e-3);
    }
}
