//! The net driver: carries out the session machine's network commands and reports what happens as machine events.
//!
//! The driver is one async task. It has no state machine inside and never calls `step`: commands come in as
//! [`DriverInput`], events go out through an [`EventSink`]. It computes no backoff (D1): one `Connect` is one connection
//! attempt, and the machine decides, through `StartRetryTimer`, when to connect again. The one retry loop of its own is
//! for `EndSession`: the machine has forgotten the session by then, so the DELETE is tried again here, quietly, for as long
//! as the app runs. [`EventSink::ended`] says when the server has heard it; until then the app keeps it on disk, and hands it
//! back with [`DriverInput::RetryEnd`] at its next start.
//!
//! A panic in the loop does not end it: the request or stream that was in flight gets its failure event, and it goes on.
//!
//! `Tick` (one second passed, it moves the "Reconnecting in Ns" pill): the driver sends it once per second, and only
//! while a retry timer runs. A timer of `secs` seconds gives `secs - 1` ticks, then `RetryTimerFired`.
//!
//! Everything slow (REST calls, a connect, the open stream, the timer) is polled in one `select!`, so a command is
//! served at any moment: a stream full of votes cannot delay an `EndSession`.

use std::collections::hash_map::RandomState;
use std::future::Future;
use std::hash::{BuildHasher, Hasher};
use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::FutureExt;
use futures_util::future::BoxFuture;
use futures_util::stream::{FuturesUnordered, StreamExt};
use plodo_core::machine::{Effect, Event, NetCmd};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::config::Endpoints;
use crate::error::ApiError;
use crate::rest::{CreatedSession, EndOutcome, RestClient, Token};
use crate::stream::{ConnectError, EventStream, StreamClient, StreamEnd, StreamEvent};

/// What the driver accepts. `Debug` never shows a token (see [`Token`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriverInput {
    /// A network command of the machine.
    Cmd(NetCmd),
    /// Start the retry timer; a running timer is replaced.
    StartRetryTimer {
        /// Seconds until `RetryTimerFired`.
        secs: u32,
    },
    /// Stop the retry timer; nothing fires.
    CancelRetryTimer,
    /// The DELETE of a session ended in an earlier run, which the server has not answered yet.
    RetryEnd {
        /// Server session id.
        session_id: String,
        /// Host token.
        token: Token,
    },
    /// Hand over the id and token of a session restored at app start (`NetCmd::Connect` carries none).
    Restore {
        /// Server session id.
        session_id: String,
        /// Host token.
        token: Token,
    },
}

impl From<NetCmd> for DriverInput {
    fn from(c: NetCmd) -> Self {
        Self::Cmd(c)
    }
}

impl DriverInput {
    /// The driver's share of a machine effect: `Net`, `StartRetryTimer` and `CancelRetryTimer`.
    /// `Persist` and `Spawn` are not for the driver and give `None`.
    pub fn from_effect(e: Effect) -> Option<Self> {
        match e {
            Effect::Net(c) => Some(Self::Cmd(c)),
            Effect::StartRetryTimer { secs } => Some(Self::StartRetryTimer { secs }),
            Effect::CancelRetryTimer => Some(Self::CancelRetryTimer),
            Effect::Persist | Effect::Spawn(_) => None,
        }
    }
}

/// Where the driver's events go (the app forwards them to its UI thread; a test collects them).
pub trait EventSink: Send {
    /// Delivers one machine event. Called from the driver task, in order; must not block.
    fn send(&mut self, event: Event);

    /// The server has heard that this session is over (or no longer knows it): nothing is left to try.
    fn ended(&mut self, session_id: &str) {
        let _ = session_id;
    }
}

impl EventSink for UnboundedSender<Event> {
    fn send(&mut self, event: Event) {
        // A closed receiver means the app is gone: nobody is left to tell.
        let _ = UnboundedSender::send(self, event);
    }
}

/// Unix time and jitter, supplied from outside so that tests can fix them.
pub trait Environment: Send {
    /// Unix seconds.
    fn now_unix(&mut self) -> i64;
    /// A number in [0, 1).
    fn jitter(&mut self) -> f64;
}

/// The real clock and an OS-seeded random number (std only, no RNG crate).
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemEnvironment;

impl Environment for SystemEnvironment {
    fn now_unix(&mut self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as i64)
    }

    fn jitter(&mut self) -> f64 {
        // A fresh `RandomState` has fresh random keys; hashing nothing gives a random u64.
        let bits = RandomState::new().build_hasher().finish() >> 11;
        bits as f64 / (1u64 << 53) as f64
    }
}

/// An open stream, as the driver sees it. `EventStream` implements it.
pub trait NetStream: Send {
    /// The next event, or how the stream ended (once; the driver drops the stream then).
    fn next(&mut self) -> BoxFuture<'_, Result<StreamEvent, StreamEnd>>;
}

impl NetStream for EventStream {
    fn next(&mut self) -> BoxFuture<'_, Result<StreamEvent, StreamEnd>> {
        Box::pin(EventStream::next(self))
    }
}

/// The network as the driver sees it. [`ApiTransport`] is the real one; tests give a fake.
pub trait Transport: Send + Sync + 'static {
    /// `POST /v1/sessions`.
    fn create(
        &self,
        option_ids: Vec<String>,
    ) -> BoxFuture<'static, Result<CreatedSession, ApiError>>;
    /// `DELETE /v1/sessions/{id}`.
    fn end(
        &self,
        session_id: String,
        token: Token,
    ) -> BoxFuture<'static, Result<EndOutcome, ApiError>>;
    /// One stream connection attempt.
    fn connect(&self, token: Token)
    -> BoxFuture<'static, Result<Box<dyn NetStream>, ConnectError>>;
    /// Whether the server answers. A fake that does not care never says.
    fn health(&self) -> BoxFuture<'static, bool> {
        Box::pin(std::future::pending())
    }
}

/// [`RestClient`] and [`StreamClient`] as a [`Transport`].
#[derive(Debug, Clone)]
pub struct ApiTransport {
    rest: RestClient,
    stream: StreamClient,
}

impl ApiTransport {
    /// Joins the two clients.
    pub fn new(rest: RestClient, stream: StreamClient) -> Self {
        Self { rest, stream }
    }

    /// The REST client.
    pub fn rest(&self) -> &RestClient {
        &self.rest
    }

    /// Builds both clients for these endpoints, with the default timeouts.
    pub fn from_endpoints(endpoints: &Endpoints, app_version: &str) -> Result<Self, ApiError> {
        Ok(Self::new(
            RestClient::new(endpoints, app_version, crate::rest::DEFAULT_TIMEOUT)?,
            StreamClient::new(endpoints, app_version, Default::default())?,
        ))
    }
}

impl Transport for ApiTransport {
    fn health(&self) -> BoxFuture<'static, bool> {
        let rest = self.rest.clone();
        Box::pin(async move { rest.health().await })
    }

    fn create(
        &self,
        option_ids: Vec<String>,
    ) -> BoxFuture<'static, Result<CreatedSession, ApiError>> {
        let rest = self.rest.clone();
        Box::pin(async move { rest.create_session(&option_ids).await })
    }

    fn end(
        &self,
        session_id: String,
        token: Token,
    ) -> BoxFuture<'static, Result<EndOutcome, ApiError>> {
        let rest = self.rest.clone();
        Box::pin(async move { rest.end_session(&session_id, &token).await })
    }

    fn connect(
        &self,
        token: Token,
    ) -> BoxFuture<'static, Result<Box<dyn NetStream>, ConnectError>> {
        let stream = self.stream.clone();
        Box::pin(async move {
            let es = stream.connect(&token).await?;
            Ok(Box::new(es) as Box<dyn NetStream>)
        })
    }
}

/// The running retry timer: `secs` seconds from `start`, with a tick at every full second before that.
struct Timer {
    start: Instant,
    secs: u32,
    ticks_sent: u32,
}

impl Timer {
    fn next_wake(&self) -> Instant {
        let s = if self.ticks_sent + 1 < self.secs {
            self.ticks_sent + 1
        } else {
            self.secs
        };
        self.start + Duration::from_secs(u64::from(s))
    }
}

/// How long an open stream that delivers nothing has to last to count as good.
const PROVED_AFTER: Duration = Duration::from_secs(5);

/// The DELETE of an ended session: the waits between tries (doubled up to the longest), and after how many tries without an
/// answer the failure is reported. It is tried on after that, so that it goes out when the connection returns.
const END_ATTEMPTS: u32 = 20;
const END_FIRST_WAIT: Duration = Duration::from_secs(1);
const END_LONGEST_WAIT: Duration = Duration::from_secs(60);

/// How long a `Shutdown` waits for a DELETE that is still under way.
pub const QUIT_GRACE: Duration = Duration::from_secs(2);

/// Whether another attempt may do better.
fn may_pass(e: &ApiError) -> bool {
    e.status().is_none_or(|s| matches!(s, 408 | 429 | 500..))
}

/// One DELETE that is being tried, and how it went.
struct EndRun {
    session_id: String,
    token: Token,
    /// The failure has been reported already.
    reported: bool,
    result: Result<(), Option<ApiError>>,
}

/// Tries to end the session until the server has heard it, it is no use, or it has been tried [`END_ATTEMPTS`] times.
async fn end_patiently<T: Transport>(
    transport: Arc<T>,
    session_id: String,
    token: Token,
    reported: bool,
) -> EndRun {
    // Tried before: no quick tries again.
    let mut wait = if reported {
        END_LONGEST_WAIT
    } else {
        END_FIRST_WAIT
    };
    if reported {
        tokio::time::sleep(wait).await;
    }
    let mut attempt = 1;
    let result = loop {
        match transport.end(session_id.clone(), token.clone()).await {
            // Ended, or already gone.
            Ok(_) => break Ok(()),
            Err(e) if attempt >= END_ATTEMPTS || !may_pass(&e) => break Err(Some(e)),
            Err(_) => {}
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(END_LONGEST_WAIT);
        attempt += 1;
    };
    EndRun {
        session_id,
        token,
        reported,
        result,
    }
}

type Ending = FuturesUnordered<BoxFuture<'static, EndRun>>;

/// What the loop holds. It lives outside the loop, so that a panic there loses none of it.
#[derive(Default)]
struct Held {
    creds: Option<(String, Token)>,
    timer: Option<Timer>,
    stream: Option<Box<dyn NetStream>>,
    /// Since when the open stream has been waiting to prove itself.
    unproved: Option<Instant>,
    connecting: Option<Connecting>,
    creating: Option<Creating>,
    ending: Ending,
    checking: Option<BoxFuture<'static, bool>>,
    recheck: Option<Instant>,
}

/// How often a server that did not answer is asked again. One that answers is not asked until something calls for it.
const HEALTH_RECHECK: Duration = Duration::from_secs(30);

type Creating = BoxFuture<'static, Result<CreatedSession, ApiError>>;
type Connecting =
    Pin<Box<dyn Future<Output = Result<Box<dyn NetStream>, ConnectError>> + Send + 'static>>;

/// The driver. Build it, then [`run`](Driver::run) it or [`spawn`](Driver::spawn) it.
pub struct Driver<T, S, E> {
    transport: Arc<T>,
    sink: S,
    env: E,
}

impl<T: Transport, S: EventSink, E: Environment> Driver<T, S, E> {
    /// A driver over this transport, event sink and clock/jitter source.
    pub fn new(transport: T, sink: S, env: E) -> Self {
        Self {
            transport: Arc::new(transport),
            sink,
            env,
        }
    }

    /// Runs on the current runtime in a new task. Needs a tokio runtime.
    pub fn spawn(self) -> DriverHandle
    where
        S: 'static,
        E: 'static,
    {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let task = tokio::spawn(self.run(rx));
        DriverHandle { tx, task }
    }

    /// The driver loop. Ends on `NetCmd::Shutdown` or when every sender of `rx` is gone.
    pub async fn run(mut self, mut rx: UnboundedReceiver<DriverInput>) {
        let mut held = Held::default();
        while AssertUnwindSafe(self.serve(&mut held, &mut rx))
            .catch_unwind()
            .await
            .is_err()
        {
            self.recover(&mut held);
        }
    }

    /// After a panic: what was in flight is dropped and answered as failed; the credentials and the DELETEs stay.
    fn recover(&mut self, held: &mut Held) {
        held.checking = None;
        held.recheck = None;
        held.unproved = None;
        let streaming = held.stream.is_some() || held.connecting.is_some() || held.timer.is_some();
        held.stream = None;
        held.connecting = None;
        held.timer = None;
        if held.creating.take().is_some() {
            self.sink.send(Event::CreateFailed {
                title: None,
                status: None,
            });
        }
        if streaming {
            let jitter = self.env.jitter();
            self.sink.send(Event::StreamEnded { jitter });
        }
    }

    /// Tells the machine that the open stream is good, once.
    fn proved(&mut self, held: &mut Held) {
        if held.unproved.take().is_some() {
            self.sink.send(Event::StreamProved);
        }
    }

    fn end(&mut self, held: &mut Held, session_id: String, token: Token, reported: bool) {
        let transport = self.transport.clone();
        held.ending.push(Box::pin(end_patiently(
            transport, session_id, token, reported,
        )));
    }

    async fn serve(&mut self, held: &mut Held, rx: &mut UnboundedReceiver<DriverInput>) {
        loop {
            // `biased` keeps the order of events reproducible: commands first.
            tokio::select! {
                biased;
                input = rx.recv() => {
                    let Some(input) = input else { return };
                    match input {
                        DriverInput::Cmd(NetCmd::Shutdown) => {
                            let (ending, sink) = (&mut held.ending, &mut self.sink);
                            let all = async {
                                while let Some(run) = ending.next().await {
                                    if run.result.is_ok() {
                                        sink.ended(&run.session_id);
                                    }
                                }
                            };
                            let _ = tokio::time::timeout(QUIT_GRACE, all).await;
                            return;
                        }
                        DriverInput::Cmd(NetCmd::CheckServer) => {
                            held.recheck = None;
                            held.checking.get_or_insert_with(|| self.transport.health());
                        }
                        DriverInput::Cmd(NetCmd::CreateSession(ids)) => {
                            // In place before the transport is asked, so that a panic there is answered too.
                            held.creating = Some(Box::pin(std::future::pending()));
                            held.creating = Some(self.transport.create(ids));
                        }
                        DriverInput::Cmd(NetCmd::EndSession) => match held.creds.take() {
                            Some((id, token)) => self.end(held, id, token, false),
                            // The machine sends EndSession only with a session, so a token is always there.
                            None => self.sink.send(Event::EndFailed { status: None }),
                        },
                        DriverInput::Cmd(NetCmd::Connect) => {
                            // One Connect, one attempt; a still open stream or attempt is replaced.
                            held.stream = None;
                            held.unproved = None;
                            held.connecting = None;
                            match held.creds.as_ref() {
                                Some((_, token)) => {
                                    let token = token.clone();
                                    held.connecting = Some(Box::pin(std::future::pending()));
                                    held.connecting = Some(self.transport.connect(token));
                                }
                                None => {
                                    let jitter = self.env.jitter();
                                    self.sink.send(Event::StreamEnded { jitter });
                                }
                            }
                        }
                        DriverInput::Cmd(NetCmd::Disconnect) => {
                            // The machine sends it only after it dropped the session: nothing is expected back.
                            held.stream = None;
                            held.unproved = None;
                            held.connecting = None;
                        }
                        DriverInput::StartRetryTimer { secs } => {
                            held.timer = Some(Timer { start: Instant::now(), secs, ticks_sent: 0 });
                        }
                        DriverInput::CancelRetryTimer => held.timer = None,
                        DriverInput::RetryEnd { session_id, token } => {
                            self.end(held, session_id, token, false);
                        }
                        DriverInput::Restore { session_id, token } => {
                            held.creds = Some((session_id, token));
                        }
                    }
                }
                () = async { tokio::time::sleep_until(held.timer.as_ref().expect("guarded").next_wake()).await },
                    if held.timer.is_some() =>
                {
                    if let Some(t) = held.timer.as_mut() {
                        if t.ticks_sent + 1 < t.secs {
                            t.ticks_sent += 1;
                            self.sink.send(Event::Tick);
                        } else {
                            held.timer = None;
                            self.sink.send(Event::RetryTimerFired);
                        }
                    }
                }
                reachable = async { held.checking.as_mut().expect("guarded").await }, if held.checking.is_some() => {
                    held.checking = None;
                    held.recheck = (!reachable).then(|| Instant::now() + HEALTH_RECHECK);
                    self.sink.send(Event::ServerChecked { reachable });
                }
                () = async { tokio::time::sleep_until(held.recheck.expect("guarded")).await }, if held.recheck.is_some() => {
                    held.recheck = None;
                    held.checking.get_or_insert_with(|| self.transport.health());
                }
                result = async { held.creating.as_mut().expect("guarded").await }, if held.creating.is_some() => {
                    held.creating = None;
                    match result {
                        Ok(c) => {
                            let token = c.token.expose().to_string();
                            held.creds = Some((c.session_id.clone(), c.token));
                            self.sink.send(Event::CreateOk { session_id: c.session_id, token });
                        }
                        Err(e) => {
                            // The server's own words, or why there are none (offline, too slow).
                            let title = Some(e.user_message());
                            self.sink.send(Event::CreateFailed { title, status: e.status() });
                        }
                    }
                }
                Some(run) = held.ending.next(), if !held.ending.is_empty() => {
                    // Nobody is shown this; a failure is only counted, once.
                    match run.result {
                        Ok(()) => self.sink.ended(&run.session_id),
                        Err(e) => {
                            if !run.reported {
                                self.sink.send(Event::EndFailed { status: e.as_ref().and_then(ApiError::status) });
                            }
                            // A refusal that stands is left for the next start.
                            if e.as_ref().is_some_and(may_pass) {
                                self.end(held, run.session_id, run.token, true);
                            }
                        }
                    }
                }
                result = async { held.connecting.as_mut().expect("guarded").await }, if held.connecting.is_some() => {
                    held.connecting = None;
                    match result {
                        Ok(s) => {
                            held.stream = Some(s);
                            held.unproved = Some(Instant::now());
                            self.sink.send(Event::StreamOpened);
                        }
                        Err(e) if e.is_auth_failure() => {
                            let (now, jitter) = (self.env.now_unix(), self.env.jitter());
                            self.sink.send(Event::StreamRefused { now, jitter });
                        }
                        Err(_) => {
                            let jitter = self.env.jitter();
                            self.sink.send(Event::StreamEnded { jitter });
                        }
                    }
                }
                item = async { held.stream.as_mut().expect("guarded").next().await }, if held.stream.is_some() => {
                    match item {
                        Ok(event) => {
                            self.proved(held);
                            self.sink.send(match event {
                                StreamEvent::Vote(emoji) => Event::Vote { emoji },
                                StreamEvent::Terminate => Event::Terminate,
                                StreamEvent::Other(name) => Event::Other { name },
                            });
                        }
                        Err(end) => {
                            held.stream = None;
                            // It lived long enough, though the timer below had no turn.
                            if held.unproved.is_some_and(|t| t.elapsed() >= PROVED_AFTER) {
                                self.proved(held);
                            }
                            held.unproved = None;
                            if end == StreamEnd::ReadTimeout {
                                // The client's own read timeout (no keep-alive either): reconnect at once, and say that
                                // votes may be lost.
                                self.sink.send(Event::StreamIdleTimeout);
                            } else {
                                let jitter = self.env.jitter();
                                self.sink.send(Event::StreamEnded { jitter });
                            }
                        }
                    }
                }
                () = async { tokio::time::sleep_until(held.unproved.expect("guarded") + PROVED_AFTER).await },
                    if held.unproved.is_some() && held.stream.is_some() =>
                {
                    self.proved(held);
                }
            }
        }
    }
}

/// A driver running in its own task.
#[derive(Debug)]
pub struct DriverHandle {
    tx: UnboundedSender<DriverInput>,
    task: JoinHandle<()>,
}

impl DriverHandle {
    /// Sends one input. `false` when the driver has ended.
    pub fn send(&self, input: impl Into<DriverInput>) -> bool {
        self.tx.send(input.into()).is_ok()
    }

    /// Sends the driver's share of the effects of one `step` (the others are skipped).
    pub fn forward(&self, effects: impl IntoIterator<Item = Effect>) {
        for input in effects.into_iter().filter_map(DriverInput::from_effect) {
            self.send(input);
        }
    }

    /// A sender for more producers.
    pub fn sender(&self) -> UnboundedSender<DriverInput> {
        self.tx.clone()
    }

    /// Waits until the task has ended (after `Shutdown`).
    pub async fn join(self) {
        let _ = self.task.await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plodo_core::machine::{Phase, SessionMachine, StreamState, step};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    // ---- fake transport -------------------------------------------------------------------------------

    /// What a connect attempt does.
    enum Connect {
        Fail(ConnectError),
        /// Opens; the stream gives these events, then ends with this, or stays quiet for ever (`None`).
        Open(Vec<StreamEvent>, Option<StreamEnd>),
    }

    struct FakeStream {
        events: VecDeque<StreamEvent>,
        end: Option<StreamEnd>,
    }

    impl NetStream for FakeStream {
        fn next(&mut self) -> BoxFuture<'_, Result<StreamEvent, StreamEnd>> {
            Box::pin(async move {
                if let Some(e) = self.events.pop_front() {
                    return Ok(e);
                }
                match self.end.take() {
                    Some(end) => Err(end),
                    None => std::future::pending().await,
                }
            })
        }
    }

    #[derive(Clone)]
    struct Fake {
        t0: Instant,
        /// Offsets (since t0) of every connect call.
        connects: Arc<Mutex<Vec<Duration>>>,
        /// Scripted connects; an empty script fails with a transport error.
        script: Arc<Mutex<VecDeque<Connect>>>,
        /// How long an end request takes.
        end_delay: Duration,
        ends: Arc<Mutex<u32>>,
        /// How many end requests fail first, with this status (none: no answer).
        end_fails: Arc<Mutex<(u32, Option<u16>)>>,
        /// How many calls of `create` or `connect` panic first.
        panics: Arc<Mutex<u32>>,
        /// Answers to health checks; with none left, a check never answers.
        health: Arc<Mutex<VecDeque<bool>>>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                t0: Instant::now(),
                connects: Default::default(),
                script: Default::default(),
                end_delay: Duration::ZERO,
                ends: Default::default(),
                end_fails: Default::default(),
                panics: Default::default(),
                health: Default::default(),
            }
        }
        fn push(&self, c: Connect) {
            self.script.lock().unwrap().push_back(c);
        }
        fn maybe_panic(&self) {
            let mut left = self.panics.lock().unwrap();
            if *left > 0 {
                *left -= 1;
                drop(left);
                panic!("fake: a panic in the net thread");
            }
        }
        fn attempts(&self) -> Vec<Duration> {
            self.connects.lock().unwrap().clone()
        }
    }

    impl Transport for Fake {
        fn health(&self) -> BoxFuture<'static, bool> {
            match self.health.lock().unwrap().pop_front() {
                Some(answer) => Box::pin(async move { answer }),
                None => Box::pin(std::future::pending()),
            }
        }

        fn create(
            &self,
            _ids: Vec<String>,
        ) -> BoxFuture<'static, Result<CreatedSession, ApiError>> {
            self.maybe_panic();
            Box::pin(async {
                Ok(CreatedSession {
                    session_id: "s1".into(),
                    token: Token::new("e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig"),
                })
            })
        }
        fn end(
            &self,
            _id: String,
            _token: Token,
        ) -> BoxFuture<'static, Result<EndOutcome, ApiError>> {
            let (d, ends, fails) = (self.end_delay, self.ends.clone(), self.end_fails.clone());
            Box::pin(async move {
                tokio::time::sleep(d).await;
                *ends.lock().unwrap() += 1;
                let mut fails = fails.lock().unwrap();
                if fails.0 > 0 {
                    fails.0 -= 1;
                    return Err(match fails.1 {
                        Some(status) => ApiError::Status {
                            status,
                            problem: None,
                        },
                        None => ApiError::Unreadable("fake: no answer".into()),
                    });
                }
                Ok(EndOutcome::Ended)
            })
        }
        fn connect(
            &self,
            _token: Token,
        ) -> BoxFuture<'static, Result<Box<dyn NetStream>, ConnectError>> {
            self.connects.lock().unwrap().push(self.t0.elapsed());
            self.maybe_panic();
            let next = self.script.lock().unwrap().pop_front();
            Box::pin(async move {
                match next {
                    None => Err(ConnectError::Transport("fake: refused".into())),
                    Some(Connect::Fail(e)) => Err(e),
                    Some(Connect::Open(events, end)) => Ok(Box::new(FakeStream {
                        events: events.into(),
                        end,
                    })
                        as Box<dyn NetStream>),
                }
            })
        }
    }

    // ---- harness: a real machine between driver and test ----------------------------------------------

    struct Env {
        now: i64,
        jitter: f64,
    }
    impl Environment for Env {
        fn now_unix(&mut self) -> i64 {
            self.now
        }
        fn jitter(&mut self) -> f64 {
            self.jitter
        }
    }

    type Shared = Arc<Mutex<(SessionMachine, Vec<(Duration, Event)>)>>;

    struct Harness {
        state: Shared,
        tx: UnboundedSender<DriverInput>,
        task: JoinHandle<()>,
    }

    /// Every event goes into `step`; every effect goes back to the driver.
    struct MachineSink {
        t0: Instant,
        state: Shared,
        tx: UnboundedSender<DriverInput>,
    }
    impl EventSink for MachineSink {
        fn send(&mut self, event: Event) {
            let mut g = self.state.lock().unwrap();
            g.1.push((self.t0.elapsed(), event.clone()));
            let fx = step(&mut g.0, event);
            for i in fx.into_iter().filter_map(DriverInput::from_effect) {
                let _ = self.tx.send(i);
            }
        }
    }

    const JITTER: f64 = 0.5;
    /// Unix time well before the fake token's expiry (year 2100).
    const NOW: i64 = 4_102_444_800 - 1_000_000;

    fn harness(fake: Fake) -> Harness {
        harness_at(fake, NOW)
    }

    /// The same, with the clock at `now` (Unix seconds).
    fn harness_at(fake: Fake, now: i64) -> Harness {
        let state: Shared = Arc::new(Mutex::new((SessionMachine::new(), vec![])));
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let sink = MachineSink {
            t0: fake.t0,
            state: state.clone(),
            tx: tx.clone(),
        };
        let env = Env {
            now,
            jitter: JITTER,
        };
        let task = tokio::spawn(Driver::new(fake, sink, env).run(rx));
        Harness { state, tx, task }
    }

    impl Harness {
        /// Feeds a user event into the machine, like the app does.
        fn user(&self, e: Event) {
            let mut g = self.state.lock().unwrap();
            for i in step(&mut g.0, e)
                .into_iter()
                .filter_map(DriverInput::from_effect)
            {
                let _ = self.tx.send(i);
            }
        }
        fn create(&self) {
            self.user(Event::UserCreate {
                emoji_ids: vec!["a".into(), "b".into()],
            });
        }
        fn phase(&self) -> Phase {
            self.state.lock().unwrap().0.phase()
        }
        fn stream_state(&self) -> StreamState {
            self.state.lock().unwrap().0.stream()
        }
        fn events(&self) -> Vec<(Duration, Event)> {
            self.state.lock().unwrap().1.clone()
        }
        fn count(&self, f: impl Fn(&Event) -> bool) -> usize {
            self.events().iter().filter(|(_, e)| f(e)).count()
        }
        async fn shutdown(self) {
            self.tx.send(NetCmd::Shutdown.into()).unwrap();
            self.task.await.unwrap();
        }
    }

    /// The delays the machine itself gives for repeated stream failures with this jitter.
    fn machine_delays(n: usize) -> Vec<u64> {
        let mut m = SessionMachine::new();
        step(&mut m, Event::UserCreate { emoji_ids: vec![] });
        step(
            &mut m,
            Event::CreateOk {
                session_id: "x".into(),
                token: "t".into(),
            },
        );
        (0..n)
            .map(|_| {
                let fx = step(&mut m, Event::StreamEnded { jitter: JITTER });
                step(&mut m, Event::RetryTimerFired);
                match fx[..] {
                    [Effect::StartRetryTimer { secs }] => u64::from(secs),
                    ref o => panic!("{o:?}"),
                }
            })
            .collect()
    }

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    // ---- tests ---------------------------------------------------------------------------------------

    #[tokio::test(start_paused = true)]
    async fn attempts_follow_the_machines_delays_and_reset_after_open() {
        let fake = Fake::new();
        let t0 = fake.t0;
        let h = harness(fake.clone());
        h.create();
        // Every connect fails: attempts at 0 and after each of the machine's delays.
        let delays = machine_delays(9);
        assert_eq!(delays[..2], [1, 2]);
        assert_eq!(delays[6..], [16, 16, 16]);
        let mut expect = vec![s(0)];
        for d in &delays[..8] {
            expect.push(*expect.last().unwrap() + s(*d));
        }
        tokio::time::sleep_until(t0 + *expect.last().unwrap() + Duration::from_millis(1)).await;
        assert_eq!(fake.attempts(), expect);

        // A stream that opens and ends at once proves nothing: the wait stays long.
        fake.push(Connect::Open(vec![], Some(StreamEnd::ClosedByServer)));
        // One that delivers something does: after it the delay is the first one again.
        fake.push(Connect::Open(
            vec![StreamEvent::Vote("a".into())],
            Some(StreamEnd::ClosedByServer),
        ));
        let empty = *expect.last().unwrap() + s(delays[8]);
        let good = empty + s(16);
        let retry = good + s(machine_delays(1)[0]);
        tokio::time::sleep_until(t0 + retry + Duration::from_millis(1)).await;
        let at = fake.attempts();
        assert_eq!(at[expect.len()..], [empty, good, retry]);
        h.shutdown().await;
    }

    /// The fake token expires in the year 2100: a clock past that is a presenter left running for the token's whole life.
    const AFTER_EXPIRY: i64 = 4_102_444_800 + 1;

    #[tokio::test(start_paused = true)]
    async fn a_refusal_after_the_token_expired_ends_the_session_and_stops_retrying() {
        let fake = Fake::new();
        // The stream is cut (the server closes it when the token expires), and the reconnect is refused with 401.
        fake.push(Connect::Open(vec![], Some(StreamEnd::ClosedByServer)));
        fake.push(Connect::Fail(ConnectError::Status {
            status: 401,
            problem: None,
        }));
        let h = harness_at(fake.clone(), AFTER_EXPIRY);
        h.create();
        tokio::time::sleep(Duration::from_secs(600)).await;
        assert_eq!(h.phase(), Phase::NoSession, "the session is over");
        assert_eq!(
            h.state.lock().unwrap().0.notice().map(|n| n.text.clone()),
            Some(plodo_core::machine::NOTICE_TOKEN_EXPIRED.to_string()),
            "the user is told why"
        );
        assert_eq!(
            fake.attempts().len(),
            2,
            "no third attempt, however long we wait"
        );
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_refusal_with_a_live_token_is_retried_like_any_failure() {
        let fake = Fake::new();
        fake.push(Connect::Fail(ConnectError::Status {
            status: 401,
            problem: None,
        }));
        fake.push(Connect::Open(vec![], None));
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep(Duration::from_secs(30)).await;
        assert_eq!(fake.attempts().len(), 2, "the second attempt came");
        assert_eq!(h.stream_state(), StreamState::Connected);
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn read_timeout_reconnects_at_once_with_the_marker_and_no_backoff() {
        let fake = Fake::new();
        let t0 = fake.t0;
        fake.push(Connect::Open(vec![], Some(StreamEnd::ReadTimeout)));
        fake.push(Connect::Open(vec![], None));
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep_until(t0 + Duration::from_millis(100)).await;
        // Second connect in the same instant as the first: no backoff step waited.
        assert_eq!(fake.attempts(), [s(0), s(0)]);
        assert_eq!(h.count(|e| *e == Event::StreamIdleTimeout), 1);
        assert_eq!(h.count(|e| matches!(e, Event::StreamEnded { .. })), 0);
        assert_eq!(h.stream_state(), StreamState::Connected);
        assert!(h.state.lock().unwrap().0.votes_may_be_missing());
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn ticks_once_a_second_only_while_the_timer_runs() {
        let fake = Fake::new();
        let t0 = fake.t0;
        let h = harness(fake.clone());
        h.create();
        // Attempt at 0 fails: 1 s timer (no tick, it fires at 1). Attempt at 1 fails: 2 s timer, a tick at 2,
        // attempt at 3.
        tokio::time::sleep_until(t0 + Duration::from_millis(2500)).await;
        let ticks: Vec<Duration> = h
            .events()
            .into_iter()
            .filter(|(_, e)| *e == Event::Tick)
            .map(|(t, _)| t)
            .collect();
        assert_eq!(ticks, [s(2)]);
        // While the stream is open no timer runs, so no tick.
        fake.push(Connect::Open(vec![], None));
        tokio::time::sleep_until(t0 + s(10)).await;
        assert_eq!(h.stream_state(), StreamState::Connected);
        tokio::time::sleep(s(60)).await;
        assert_eq!(h.count(|e| *e == Event::Tick), 1);
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn manual_reconnect_connects_at_once_and_the_old_timer_never_fires() {
        let fake = Fake::new();
        let t0 = fake.t0;
        let h = harness(fake.clone());
        h.create();
        // Attempts at 0 and 1 fail; the 2 s timer started at 1 would fire at 3.
        tokio::time::sleep_until(t0 + Duration::from_millis(1500)).await;
        assert_eq!(fake.attempts().len(), 2);
        assert!(matches!(h.stream_state(), StreamState::Retrying { .. }));
        fake.push(Connect::Open(vec![], None));
        h.user(Event::Reconnect);
        tokio::time::sleep(Duration::from_millis(10)).await;
        let at = fake.attempts();
        assert_eq!(at.len(), 3);
        assert_eq!(at[2], Duration::from_millis(1500));
        assert_eq!(h.stream_state(), StreamState::Connected);
        tokio::time::sleep(s(120)).await;
        assert_eq!(fake.attempts().len(), 3);
        // only the 1 s timer ever fired
        assert_eq!(h.count(|e| *e == Event::RetryTimerFired), 1);
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn no_attempt_after_end_session_or_shutdown() {
        // EndSession while a retry timer runs.
        let fake = Fake::new();
        let t0 = fake.t0;
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep_until(t0 + Duration::from_millis(1500)).await;
        assert!(matches!(h.stream_state(), StreamState::Retrying { .. }));
        h.user(Event::UserEnd { now: NOW });
        tokio::time::sleep(s(300)).await;
        assert_eq!(h.phase(), Phase::NoSession);
        assert_eq!(fake.attempts().len(), 2, "{:?}", fake.attempts());
        h.shutdown().await;

        // Shutdown while a retry timer runs.
        let fake = Fake::new();
        let t0 = fake.t0;
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep_until(t0 + Duration::from_millis(1500)).await;
        h.shutdown().await;
        tokio::time::sleep(s(300)).await;
        assert_eq!(fake.attempts().len(), 2);
    }

    #[tokio::test(start_paused = true)]
    async fn end_session_is_answered_while_a_stream_is_open() {
        let mut fake = Fake::new();
        fake.end_delay = Duration::from_millis(50);
        let votes: Vec<StreamEvent> = (0..500).map(|_| StreamEvent::Vote("a".into())).collect();
        fake.push(Connect::Open(votes, None));
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(h.stream_state(), StreamState::Connected);
        h.user(Event::UserEnd { now: NOW });
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(h.phase(), Phase::NoSession);
        assert_eq!(*fake.ends.lock().unwrap(), 1);
        assert!(h.count(|e| matches!(e, Event::Vote { .. })) > 0);
        h.shutdown().await;
    }

    #[test]
    fn effects_convert_and_tokens_stay_out_of_debug() {
        assert_eq!(DriverInput::from_effect(Effect::Persist), None);
        assert_eq!(DriverInput::from_effect(Effect::Spawn("a".into())), None);
        assert_eq!(
            DriverInput::from_effect(Effect::StartRetryTimer { secs: 3 }),
            Some(DriverInput::StartRetryTimer { secs: 3 })
        );
        assert_eq!(
            DriverInput::from_effect(Effect::Net(NetCmd::Connect)),
            Some(DriverInput::Cmd(NetCmd::Connect))
        );
        let r = DriverInput::Restore {
            session_id: "s".into(),
            token: Token::new("SECRET-TOKEN"),
        };
        assert!(!format!("{r:?}").contains("SECRET"));
        let j = SystemEnvironment.jitter();
        assert!((0.0..1.0).contains(&j));
    }

    #[tokio::test(start_paused = true)]
    async fn a_quiet_stream_proves_itself_by_lasting() {
        let fake = Fake::new();
        fake.push(Connect::Open(vec![], None));
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep(s(4)).await;
        assert_eq!(h.count(|e| *e == Event::StreamProved), 0);
        tokio::time::sleep(s(60)).await;
        assert_eq!(h.count(|e| *e == Event::StreamProved), 1);
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn the_delete_is_tried_again_quietly_and_a_new_session_does_not_wait_for_it() {
        for status in [None, Some(500), Some(429)] {
            let fake = Fake::new();
            *fake.end_fails.lock().unwrap() = (3, status);
            fake.push(Connect::Open(vec![], None));
            fake.push(Connect::Open(vec![], None));
            let h = harness(fake.clone());
            h.create();
            tokio::time::sleep(s(1)).await;
            h.user(Event::UserEnd { now: NOW });
            assert_eq!(h.phase(), Phase::NoSession, "at once");
            h.create();
            tokio::time::sleep(Duration::from_millis(10)).await;
            assert_eq!(h.stream_state(), StreamState::Connected);
            tokio::time::sleep(s(60)).await;
            assert_eq!(*fake.ends.lock().unwrap(), 4, "{status:?}");
            assert_eq!(h.count(|e| matches!(e, Event::EndFailed { .. })), 0);
            assert_eq!(h.stream_state(), StreamState::Connected);
            h.shutdown().await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_delete_is_reported_once_and_only_one_without_an_answer_is_tried_on() {
        for (status, tries) in [(Some(400), 1..=1), (None, END_ATTEMPTS + 30..=100)] {
            let fake = Fake::new();
            *fake.end_fails.lock().unwrap() = (u32::MAX, status);
            let h = harness(fake.clone());
            h.create();
            tokio::time::sleep(s(1)).await;
            h.user(Event::UserEnd { now: NOW });
            tokio::time::sleep(s(3600)).await;
            let ends = *fake.ends.lock().unwrap();
            assert!(tries.contains(&ends), "{ends}");
            assert_eq!(h.count(|e| matches!(e, Event::EndFailed { .. })), 1);
            assert_eq!(h.phase(), Phase::NoSession);
            h.shutdown().await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn shutdown_gives_a_delete_in_flight_two_seconds_and_no_more() {
        for (delay, heard) in [(1, 1), (30, 0)] {
            let mut fake = Fake::new();
            fake.end_delay = s(delay);
            let h = harness(fake.clone());
            h.create();
            tokio::time::sleep(Duration::from_millis(10)).await;
            h.user(Event::UserEnd { now: NOW });
            let t0 = Instant::now();
            h.shutdown().await;
            assert!(t0.elapsed() <= QUIT_GRACE);
            assert_eq!(*fake.ends.lock().unwrap(), heard);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn a_panic_answers_what_was_in_flight_and_the_driver_goes_on() {
        // In the create: Start gets its answer, and the next press works.
        let fake = Fake::new();
        *fake.panics.lock().unwrap() = 1;
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep(s(1)).await;
        assert_eq!(h.phase(), Phase::NoSession, "not stuck creating");
        fake.push(Connect::Open(vec![], None));
        h.create();
        tokio::time::sleep(s(1)).await;
        assert_eq!(h.stream_state(), StreamState::Connected);
        // In a connect: the session is not left "Connecting".
        *fake.panics.lock().unwrap() = 1;
        fake.push(Connect::Open(vec![], None));
        h.user(Event::Reconnect);
        tokio::time::sleep(s(30)).await;
        assert_eq!(h.stream_state(), StreamState::Connected);
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn hours_without_a_server_stay_calm_and_it_comes_back_by_itself() {
        let fake = Fake::new();
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep(s(3 * 3600)).await;
        let at = fake.attempts();
        assert!(at.len() < 3 * 3600 / 14, "{}", at.len());
        assert!(
            at.windows(2)
                .skip(5)
                .all(|w| w[1] - w[0] >= s(14) && w[1] - w[0] <= s(18))
        );
        fake.push(Connect::Open(vec![], None));
        tokio::time::sleep(s(20)).await;
        assert_eq!(h.stream_state(), StreamState::Connected);
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_server_that_does_not_answer_is_asked_again_until_it_does() {
        let fake = Fake::new();
        let t0 = fake.t0;
        fake.health.lock().unwrap().extend([false, true, false]);
        let h = harness(fake.clone());
        h.tx.send(DriverInput::Cmd(NetCmd::CheckServer)).unwrap();
        let asked = |ok| h.count(move |e| *e == Event::ServerChecked { reachable: ok });
        tokio::time::sleep_until(t0 + Duration::from_secs(29)).await;
        assert_eq!((asked(false), asked(true)), (1, 0));
        tokio::time::sleep_until(t0 + Duration::from_secs(31)).await;
        assert_eq!((asked(false), asked(true)), (1, 1));
        // Once it answers it is left alone.
        tokio::time::sleep_until(t0 + Duration::from_secs(300)).await;
        assert_eq!(fake.health.lock().unwrap().len(), 1);
        h.shutdown().await;
    }
}
