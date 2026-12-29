//! Sending the usage events, once the presenter has said yes.
//!
//! [`Usage`] is the shared part: the app's UI thread says under which installation ID to share (or not to), and records events; it
//! never waits. [`Sender`] is one task on the net runtime that takes them from there. Without an ID nothing is taken, so nothing can
//! be sent; taking the ID away empties the queue and ends a request that is under way. A batch goes out under the ID its events were
//! recorded under. Whatever the server answers, a batch is sent once: a failure drops it.

use std::collections::VecDeque;
use std::fmt;
use std::panic::AssertUnwindSafe;
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use futures_util::FutureExt;
use plodo_core::app::AppEvent;
use serde::{Serialize, Serializer};
use tokio::sync::{Notify, watch};
use tokio::time::Instant;
use uuid::Uuid;

use crate::rest::RestClient;

/// Most events that wait; a newer one is not kept.
pub const MAX_QUEUED: usize = 100;
/// Most events in one request.
pub const MAX_BATCH: usize = 50;
/// The least time between two requests.
pub const EVERY: Duration = Duration::from_secs(30);
/// How long quitting waits for the last request.
pub const QUIT_LIMIT: Duration = Duration::from_secs(2);

/// The random ID of an installation that shares usage data. Its `Debug` output is redacted so that it cannot leak into logs.
#[derive(Clone, PartialEq, Eq)]
pub struct InstallId(String);

impl InstallId {
    /// A new one, from the system's random numbers.
    #[must_use]
    pub fn random() -> Self {
        Self(Uuid::new_v4().to_string())
    }

    /// A saved one: a UUID in its usual form with hyphens, or nothing.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let id = Uuid::try_parse(text).ok()?.to_string();
        id.eq_ignore_ascii_case(text).then_some(Self(id))
    }

    /// The ID as text: for the request, the preferences and the Settings screen only.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for InstallId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InstallId(<redacted>)")
    }
}

impl Serialize for InstallId {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0)
    }
}

/// Where this copy of the app came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// Downloaded from us; it updates itself.
    Direct,
    /// Installed by a store.
    Store,
}

/// What is said about the app and the machine with every request, beside the app's version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct About {
    /// `macos`, `windows` or `linux`.
    pub os: &'static str,
    /// `major.minor`.
    pub os_version: String,
    /// Where the app came from.
    pub channel: Channel,
}

/// An event and when it happened.
#[derive(Debug, Clone, Serialize)]
struct Stamped {
    #[serde(flatten)]
    event: AppEvent,
    /// Unix seconds.
    at: i64,
}

/// The body of `POST /v1/app/events`.
#[derive(Serialize)]
pub(crate) struct Body<'a> {
    install: &'a InstallId,
    app_version: &'a str,
    #[serde(flatten)]
    about: &'a About,
    events: &'a [Stamped],
}

#[derive(Default)]
struct Inner {
    install: Option<InstallId>,
    queue: VecDeque<Stamped>,
    /// A batch is on its way.
    sending: bool,
    /// Somebody waits in [`Usage::flush`]: told once everything is out. The sender ends then.
    quitting: Option<mpsc::Sender<()>>,
}

#[derive(Default)]
struct Shared {
    inner: Mutex<Inner>,
    /// Wakes the sender.
    changed: Notify,
    /// Counts the changes of the ID: a request made before the last one is given up.
    epoch: watch::Sender<u64>,
}

/// The events that wait, and the ID they are sent under. Cheap to clone; every clone is the same one.
#[derive(Clone, Default)]
pub struct Usage(Arc<Shared>);

impl fmt::Debug for Usage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Usage(..)")
    }
}

/// What one request carries.
struct Batch {
    install: InstallId,
    events: Vec<Stamped>,
    epoch: u64,
}

impl Usage {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.0.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Shares from now on under `install`, or no longer. A change drops what waits and gives up what is being sent.
    pub fn share_as(&self, install: Option<InstallId>) {
        let mut g = self.lock();
        if g.install != install {
            g.install = install;
            g.queue.clear();
            self.0.epoch.send_modify(|n| *n += 1);
        }
    }

    /// The ID to share under, while sharing.
    pub(crate) fn install(&self) -> Option<InstallId> {
        self.lock().install.clone()
    }

    /// Queues an event that happened `at` (Unix seconds). Without an ID it is forgotten.
    pub fn record(&self, event: AppEvent, at: i64) {
        let mut g = self.lock();
        if g.install.is_some() && g.queue.len() < MAX_QUEUED {
            g.queue.push_back(Stamped { event, at });
            self.0.changed.notify_one();
        }
    }

    /// Sends one last batch of what waits and returns when that is done, after `limit` at the latest. For quitting: the sender ends with it. Returns
    /// at once when there is nothing to send.
    pub fn flush(&self, limit: Duration) {
        let (done, finished) = mpsc::channel();
        {
            let mut g = self.lock();
            if g.queue.is_empty() && !g.sending {
                return;
            }
            g.quitting = Some(done);
        }
        self.0.changed.notify_one();
        let _ = finished.recv_timeout(limit);
    }

    /// Whether events wait, and whether the app is quitting.
    fn waiting(&self) -> (bool, bool) {
        let g = self.lock();
        (!g.queue.is_empty(), g.quitting.is_some())
    }

    /// The next batch; it counts as being sent until [`Usage::sent`].
    fn take(&self) -> Option<Batch> {
        let mut g = self.lock();
        let install = g.install.clone()?;
        let n = g.queue.len().min(MAX_BATCH);
        if n == 0 {
            return None;
        }
        g.sending = true;
        Some(Batch {
            install,
            events: g.queue.drain(..n).collect(),
            epoch: *self.0.epoch.borrow(),
        })
    }

    fn sent(&self) {
        self.lock().sending = false;
    }

    /// Runs the sending of a taken batch. A panic in it loses the batch, not the sender.
    async fn deliver(&self, send: impl Future<Output = ()>) {
        // The panic hook has already written it down.
        let _ = AssertUnwindSafe(send).catch_unwind().await;
        self.sent();
    }
}

/// The task that sends.
pub struct Sender {
    rest: RestClient,
    about: About,
    every: Duration,
}

impl Sender {
    /// Sends what `rest.usage()` holds, at most once per `every`.
    #[must_use]
    pub fn new(rest: RestClient, about: About, every: Duration) -> Self {
        Self { rest, about, every }
    }

    /// Runs until [`Usage::flush`] has been served.
    pub async fn run(self) {
        let usage = self.rest.usage().clone();
        let mut not_before: Option<Instant> = None;
        loop {
            let (events, quitting) = usage.waiting();
            // At quit the last batch does not wait for its turn.
            if !quitting {
                match not_before.filter(|t| *t > Instant::now()) {
                    _ if !events => {
                        usage.0.changed.notified().await;
                        continue;
                    }
                    Some(turn) => {
                        tokio::select! {
                            () = tokio::time::sleep_until(turn) => {}
                            () = usage.0.changed.notified() => {}
                        }
                        continue;
                    }
                    None => {}
                }
            }
            if let Some(batch) = usage.take() {
                not_before = Some(Instant::now() + self.every);
                usage.deliver(self.send(&usage, &batch)).await;
            }
            if quitting {
                if let Some(done) = usage.lock().quitting.take() {
                    let _ = done.send(());
                }
                return;
            }
        }
    }

    /// One request, given up when the presenter changes the answer. What the server says makes no difference.
    async fn send(&self, usage: &Usage, batch: &Batch) {
        let mut epoch = usage.0.epoch.subscribe();
        let body = Body {
            install: &batch.install,
            app_version: self.rest.app_version(),
            about: &self.about,
            events: &batch.events,
        };
        tokio::select! {
            // First, so that a request is not even begun after a no.
            biased;
            _ = epoch.wait_for(|now| *now != batch.epoch) => {}
            _ = self.rest.send_events(&body) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_an_id_an_event_is_not_even_kept() {
        let usage = Usage::default();
        let queued = |u: &Usage| u.lock().queue.len();
        usage.record(AppEvent::RecapCopied {}, 1);
        assert_eq!(queued(&usage), 0);
        usage.share_as(Some(InstallId::random()));
        usage.record(AppEvent::RecapCopied {}, 1);
        assert_eq!(queued(&usage), 1);
        usage.share_as(None);
        assert_eq!(queued(&usage), 0);
    }

    #[tokio::test]
    async fn a_panic_while_sending_leaves_the_sender_usable() {
        let usage = Usage::default();
        usage.lock().sending = true;
        usage.deliver(async { panic!("boom") }).await;
        assert!(!usage.lock().sending);
    }
}
