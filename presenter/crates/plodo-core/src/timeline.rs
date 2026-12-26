//! When the reactions came, over the whole talk: counts per ten seconds and per option. It feeds the session screen's
//! lanes, "biggest moment" and the recap, and is saved with the session so that a restart does not lose the talk.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Seconds in one bucket.
pub const BUCKET_S: u64 = 10;
/// Buckets in a moment: thirty seconds.
pub const MOMENT: u64 = 3;
/// A moment has at least this many reactions.
pub const MOMENT_MIN: u32 = 3;
/// Bars a lane shows at most, and at least: a young talk fills them from the left.
pub const BARS: u64 = 28;
const MIN_BARS: u64 = 14;

/// The reactions of one talk.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Timeline {
    /// Seconds the talk has lasted.
    pub elapsed: u64,
    /// Count per option, by bucket number. Quiet buckets are not stored.
    pub buckets: BTreeMap<u64, Vec<u32>>,
}

/// The busiest thirty seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    /// Seconds into the talk.
    pub at: u64,
    /// Reactions in it.
    pub count: u32,
    /// The option that had most of them.
    pub option: usize,
}

impl Timeline {
    /// The talk is `elapsed` seconds old; time never runs backwards.
    pub fn advance(&mut self, elapsed: u64) {
        self.elapsed = self.elapsed.max(elapsed);
    }

    /// One reaction for option `option` of `options`, now.
    pub fn record(&mut self, option: usize, options: usize) {
        let counts = self.buckets.entry(self.elapsed / BUCKET_S).or_default();
        counts.resize(options.max(option + 1).max(counts.len()), 0);
        counts[option] = counts[option].saturating_add(1);
    }

    fn sum(&self, from: u64, to: u64, option: Option<usize>) -> u32 {
        if from >= to {
            return 0;
        }
        self.buckets
            .range(from..to)
            .map(|(_, c)| match option {
                Some(o) => c.get(o).copied().unwrap_or(0),
                None => c.iter().sum(),
            })
            .fold(0, u32::saturating_add)
    }

    /// Buckets one bar covers, so that the talk so far fits in [`BARS`] bars.
    pub fn buckets_per_bar(&self) -> u64 {
        (self.elapsed / BUCKET_S + 1).div_ceil(BARS).max(1)
    }

    /// The bars of one option: the talk so far from the left, up to [`BARS`] of them.
    pub fn bars(&self, option: usize) -> Vec<u32> {
        let per = self.buckets_per_bar();
        (0..(self.elapsed / BUCKET_S + 1).div_ceil(per).max(MIN_BARS))
            .map(|i| self.sum(i * per, (i + 1) * per, Some(option)))
            .collect()
    }

    /// Reactions in the last minute, and in the minute before it (`None` until the talk is two minutes old).
    pub fn last_minutes(&self) -> (u32, Option<u32>) {
        let end = self.elapsed / BUCKET_S + 1;
        let minute = 60 / BUCKET_S;
        let last = self.sum(end.saturating_sub(minute), end, None);
        let before = (self.elapsed >= 120).then(|| {
            self.sum(
                end.saturating_sub(2 * minute),
                end.saturating_sub(minute),
                None,
            )
        });
        (last, before)
    }

    /// The busiest thirty seconds of `option`, or of all of them together; `None` below [`MOMENT_MIN`].
    pub fn moment(&self, option: Option<usize>) -> Option<Moment> {
        let mut best: Option<Moment> = None;
        // Every window that holds a reaction starts at most two buckets before one.
        for &b in self.buckets.keys() {
            for from in b.saturating_sub(MOMENT - 1)..=b {
                let count = self.sum(from, from + MOMENT, option);
                if count >= MOMENT_MIN && best.is_none_or(|m| count > m.count) {
                    let options = self.buckets[&b].len();
                    let top = option.unwrap_or_else(|| {
                        (0..options)
                            .max_by_key(|&o| self.sum(from, from + MOMENT, Some(o)))
                            .unwrap_or(0)
                    });
                    best = Some(Moment {
                        at: from * BUCKET_S,
                        count,
                        option: top,
                    });
                }
            }
        }
        best
    }
}

/// `m:ss` into the talk.
pub fn clock(seconds: u64) -> String {
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: &mut Timeline, seconds: u64, option: usize, n: u32) {
        t.advance(seconds);
        for _ in 0..n {
            t.record(option, 2);
        }
    }

    #[test]
    fn bars_cover_the_whole_talk_and_get_wider_as_it_grows() {
        let mut t = Timeline::default();
        at(&mut t, 5, 0, 2);
        at(&mut t, 25, 1, 1);
        assert_eq!(t.buckets_per_bar(), 1);
        assert_eq!(t.bars(0)[..3], [2, 0, 0]);
        assert_eq!(t.bars(1)[..3], [0, 0, 1]);
        t.advance(600);
        assert_eq!(t.buckets_per_bar(), 3);
        assert_eq!(t.bars(0)[0], 2);
        assert_eq!(t.bars(0).len(), 21);
        t.advance(10);
        assert_eq!(t.elapsed, 600, "time does not run backwards");
    }

    #[test]
    fn the_last_minute_is_compared_once_there_is_one_before_it() {
        let mut t = Timeline::default();
        at(&mut t, 40, 0, 4);
        assert_eq!(t.last_minutes(), (4, None));
        at(&mut t, 70, 0, 1);
        at(&mut t, 125, 1, 6);
        assert_eq!(t.last_minutes(), (7, Some(4)));
    }

    #[test]
    fn the_biggest_moment_needs_enough_reactions() {
        let mut t = Timeline::default();
        at(&mut t, 5, 0, 2);
        assert_eq!(t.moment(None), None);
        at(&mut t, 100, 0, 2);
        at(&mut t, 115, 1, 3);
        let m = t.moment(None).expect("a moment");
        assert_eq!((m.at, m.count, m.option), (90, 5, 1));
        assert_eq!(t.moment(Some(0)), None, "two are not a moment");
        assert_eq!(clock(m.at), "1:30");
    }

    #[test]
    fn it_survives_being_saved() {
        let mut t = Timeline::default();
        at(&mut t, 75, 1, 2);
        let text = serde_json::to_string(&t).expect("writes");
        assert_eq!(serde_json::from_str::<Timeline>(&text).expect("reads"), t);
    }
}
