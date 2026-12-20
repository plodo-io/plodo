//! `--demo-votes`: random votes from each live session's own options, for UI work without an audience.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;

use crate::handlers::random_bytes;
use crate::state::{State, StreamEvent};

const TICK: Duration = Duration::from_millis(50);

fn unit() -> f64 {
    let b = random_bytes(4);
    f64::from(u32::from_le_bytes([b[0], b[1], b[2], b[3]])) / (f64::from(u32::MAX) + 1.0)
}

pub async fn run(s: Arc<State>, rate: f64, mut sd: watch::Receiver<bool>) {
    let mut interval = tokio::time::interval(TICK);
    let expected = rate.max(0.0) * TICK.as_secs_f64();
    loop {
        tokio::select! {
            _ = interval.tick() => {}
            _ = sd.changed() => return,
        }
        let sessions: Vec<(String, Vec<String>)> = s
            .sessions
            .lock()
            .unwrap()
            .iter()
            .map(|(id, x)| (id.clone(), x.options.clone()))
            .collect();
        for (id, options) in sessions {
            if options.is_empty() {
                continue;
            }
            let mut n = expected.floor() as usize;
            if unit() < expected.fract() {
                n += 1;
            }
            let tx = s.group(&id);
            for _ in 0..n {
                let pick = (unit() * options.len() as f64) as usize % options.len();
                let _ = tx.send(StreamEvent::Vote(options[pick].clone()));
            }
        }
    }
}
