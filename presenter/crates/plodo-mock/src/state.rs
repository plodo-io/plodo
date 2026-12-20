use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::sync::atomic::AtomicU64;
use std::time::Duration;

use tokio::sync::{broadcast, watch};

use crate::config::Config;
use crate::control::{Faults, LoggedRequest};

/// One SSE event of a session group.
#[derive(Clone, Debug)]
pub enum StreamEvent {
    Vote(String),
    Terminate,
    /// Control: end the stream cleanly (final chunk).
    Close,
    /// Control: abort the connection without the final chunk.
    Cut,
    /// Control: exact bytes in chunks, with a pause between them.
    Raw(Vec<Vec<u8>>, Duration),
    /// Control: a comment line.
    Comment(String),
}

impl StreamEvent {
    /// Wire framing: `event:` + `data:` lines, blank line; no `id:`, no `retry:`.
    pub fn to_bytes(&self) -> Vec<u8> {
        let (name, data) = match self {
            Self::Vote(v) => ("vote", v.as_str()),
            Self::Terminate => ("terminate", ""),
            Self::Comment(t) => return format!(": {t}\n\n").into_bytes(),
            Self::Close | Self::Cut | Self::Raw(..) => return Vec::new(),
        };
        let mut out = format!("event: {name}\n");
        if data.is_empty() {
            out.push_str("data:\n");
        } else {
            for line in data.split('\n') {
                out.push_str("data: ");
                out.push_str(line);
                out.push('\n');
            }
        }
        out.push('\n');
        out.into_bytes()
    }
}

pub struct Session {
    pub options: Vec<String>,
    pub audience: HashSet<String>,
}

pub struct State {
    pub config: Config,
    pub secret: Vec<u8>,
    pub sessions: Mutex<HashMap<String, Session>>,
    pub groups: Mutex<HashMap<String, broadcast::Sender<StreamEvent>>>,
    pub shutdown: watch::Receiver<bool>,
    pub trace_counter: AtomicU64,
    pub faults: Mutex<Faults>,
    pub log: Mutex<Vec<LoggedRequest>>,
}

impl State {
    pub fn group(&self, session_id: &str) -> broadcast::Sender<StreamEvent> {
        let mut groups = self.groups.lock().unwrap();
        groups
            .entry(session_id.to_string())
            .or_insert_with(|| broadcast::channel(1024).0)
            .clone()
    }
}
