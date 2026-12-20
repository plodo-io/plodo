//! Session data and vote recording (plan B1, B20).

use crate::emoji::strip_vs16;
use serde::{Deserialize, Serialize};

/// One vote option and its count.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VoteOption {
    /// Emoji exactly as sent to the server.
    pub emoji: String,
    /// Votes so far.
    #[serde(default)]
    pub count: u64,
}

/// A voting session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    /// Server session id.
    pub id: String,
    /// The options, in display order.
    pub options: Vec<VoteOption>,
}

impl Session {
    /// Counts a vote for the option whose emoji equals `emoji` after stripping U+FE0F on both
    /// sides. Returns false and changes nothing for any other vote.
    pub fn record_vote(&mut self, emoji: &str) -> bool {
        let wanted = strip_vs16(emoji);
        match self
            .options
            .iter_mut()
            .find(|o| strip_vs16(&o.emoji) == wanted)
        {
            Some(o) => {
                o.count += 1;
                true
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session() -> Session {
        let opt = |e: &str| VoteOption {
            emoji: e.into(),
            count: 0,
        };
        Session {
            id: "s".into(),
            options: vec![opt("\u{2764}\u{FE0F}"), opt("\u{1F44D}")],
        }
    }

    #[test]
    fn b1_unknown_vote_ignored() {
        // Old recordVote threw on unknown ids (store/index.js:42-50).
        let mut s = session();
        let before = s.clone();
        assert!(!s.record_vote("\u{1F985}"));
        assert_eq!(s, before);
        assert!(s.record_vote("\u{1F44D}"));
        assert_eq!(s.options[1].count, 1);
    }

    #[test]
    fn b20_non_option_vote_ignored() {
        // A palette emoji that is not an option of this session does not count (plan B20).
        let mut s = session();
        let before = s.clone();
        assert!(!s.record_vote("\u{1F600}"));
        assert!(!s.record_vote(""));
        assert_eq!(s, before);
    }

    #[test]
    fn vote_without_fe0f_matches_option_with_it() {
        let mut s = session();
        assert!(s.record_vote("\u{2764}"));
        assert!(s.record_vote("\u{2764}\u{FE0F}"));
        assert_eq!(s.options[0].count, 2);
    }
}
