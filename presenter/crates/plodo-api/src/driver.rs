//! The net driver: carries out the session machine's network commands and reports what happens as machine events.
//!
//! The driver is one async task. It has no state machine inside and never calls `step`: commands come in as
//! [`DriverInput`], events go out through an [`EventSink`]. It computes no backoff and holds no retry loop (D1): one
//! `Connect` is one connection attempt, and the machine decides, through `StartRetryTimer`, when to connect again.
//!
//! `Tick` (one second passed, it moves the "Reconnecting in Ns" pill): the driver sends it once per second, and only
//! while a retry timer runs. A timer of `secs` seconds gives `secs - 1` ticks, then `RetryTimerFired`.
//!
//! Everything slow (REST calls, a connect, the open stream, the timer) is polled in one `select!`, so a command is
//! served at any moment: a stream full of votes cannot delay an `EndSession`.

use std::collections::hash_map::RandomState;
use std::future::Future;
use std::hash::{BuildHasher, Hasher};
use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
    /// Hand over the id and token of a session restored at app start (`NetCmd::Connect` carries none).
    Restore {
        /// Server session id.
        session_id: String,
        /// Host token.
        token: Token,
    },
    /// Have the server take the installation ID off this session. Tried again until it is done, refused, or the session is
    /// over; no event tells how it went.
    UnlinkInstall {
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
    /// `DELETE /v1/sessions/{id}/install`.
    fn unlink(&self, session_id: String, token: Token) -> BoxFuture<'static, Result<(), ApiError>>;
    /// One stream connection attempt.
    fn connect(&self, token: Token)
    -> BoxFuture<'static, Result<Box<dyn NetStream>, ConnectError>>;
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

    fn unlink(&self, session_id: String, token: Token) -> BoxFuture<'static, Result<(), ApiError>> {
        let rest = self.rest.clone();
        Box::pin(async move { rest.unlink_install(&session_id, &token).await })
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

/// What an in-flight REST request brings back.
enum Done {
    Created(Result<CreatedSession, ApiError>),
    Ended(Result<EndOutcome, ApiError>),
}

type Requests = FuturesUnordered<BoxFuture<'static, Done>>;
type Connecting =
    Pin<Box<dyn Future<Output = Result<Box<dyn NetStream>, ConnectError>> + Send + 'static>>;

/// The wait after the first failed try to unlink; it doubles up to [`UNLINK_MAX_WAIT`].
const UNLINK_FIRST_WAIT: Duration = Duration::from_secs(2);
const UNLINK_MAX_WAIT: Duration = Duration::from_secs(300);

/// Tries until the server has done it or refuses. No answer, a fault of the server's and "too many" may pass; anything else
/// (401: the token is no longer good) will not.
async fn unlink<T: Transport>(transport: Arc<T>, session_id: String, token: Token) {
    let mut wait = UNLINK_FIRST_WAIT;
    while let Err(e) = transport.unlink(session_id.clone(), token.clone()).await {
        if e.status().is_some_and(|s| s < 500 && s != 429) {
            return;
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(UNLINK_MAX_WAIT);
    }
}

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
        let mut creds: Option<(String, Token)> = None;
        let mut timer: Option<Timer> = None;
        let mut stream: Option<Box<dyn NetStream>> = None;
        let mut connecting: Option<Connecting> = None;
        let mut requests: Requests = FuturesUnordered::new();
        let mut unlinking: Option<BoxFuture<'static, ()>> = None;

        loop {
            // `biased` keeps the order of events reproducible: commands first.
            tokio::select! {
                biased;
                input = rx.recv() => {
                    let Some(input) = input else { return };
                    match input {
                        DriverInput::Cmd(NetCmd::Shutdown) => return,
                        DriverInput::Cmd(NetCmd::CreateSession(ids)) => {
                            let fut = self.transport.create(ids);
                            requests.push(Box::pin(async move { Done::Created(fut.await) }));
                        }
                        DriverInput::Cmd(NetCmd::EndSession) => match creds.clone() {
                            Some((id, token)) => {
                                let fut = self.transport.end(id, token);
                                requests.push(Box::pin(async move { Done::Ended(fut.await) }));
                            }
                            // OPEN: the machine sends EndSession only with a session, so a token is always
                            // there; if not, answer "failed" so that the machine does not wait in Ending.
                            None => self.sink.send(Event::EndFailed { status: None }),
                        },
                        DriverInput::Cmd(NetCmd::Connect) => {
                            // One Connect, one attempt; a still open stream or attempt is replaced.
                            stream = None;
                            connecting = None;
                            match creds.as_ref() {
                                Some((_, token)) => {
                                    connecting = Some(self.transport.connect(token.clone()));
                                }
                                None => {
                                    let jitter = self.env.jitter();
                                    self.sink.send(Event::StreamEnded { jitter });
                                }
                            }
                        }
                        DriverInput::Cmd(NetCmd::Disconnect) => {
                            // The machine sends it only after it dropped the session: nothing is expected back.
                            stream = None;
                            connecting = None;
                            unlinking = None;
                        }
                        DriverInput::StartRetryTimer { secs } => {
                            timer = Some(Timer { start: Instant::now(), secs, ticks_sent: 0 });
                        }
                        DriverInput::CancelRetryTimer => timer = None,
                        DriverInput::Restore { session_id, token } => {
                            creds = Some((session_id, token));
                        }
                        DriverInput::UnlinkInstall { session_id, token } => {
                            unlinking = Some(Box::pin(unlink(self.transport.clone(), session_id, token)));
                        }
                    }
                }
                () = async { tokio::time::sleep_until(timer.as_ref().expect("guarded").next_wake()).await },
                    if timer.is_some() =>
                {
                    if let Some(t) = timer.as_mut() {
                        if t.ticks_sent + 1 < t.secs {
                            t.ticks_sent += 1;
                            self.sink.send(Event::Tick);
                        } else {
                            timer = None;
                            self.sink.send(Event::RetryTimerFired);
                        }
                    }
                }
                Some(done) = requests.next(), if !requests.is_empty() => match done {
                    Done::Created(Ok(c)) => {
                        let token = c.token.expose().to_string();
                        creds = Some((c.session_id.clone(), c.token));
                        self.sink.send(Event::CreateOk { session_id: c.session_id, token });
                    }
                    Done::Created(Err(e)) => {
                        let title = match &e {
                            ApiError::Status { problem: Some(p), .. } => p.title.clone(),
                            _ => None,
                        };
                        self.sink.send(Event::CreateFailed { title, status: e.status() });
                    }
                    Done::Ended(Ok(EndOutcome::Ended)) => self.sink.send(Event::EndOk),
                    Done::Ended(Ok(EndOutcome::Gone { status, .. })) => {
                        self.sink.send(Event::EndFailed { status: Some(status) });
                    }
                    Done::Ended(Err(e)) => self.sink.send(Event::EndFailed { status: e.status() }),
                },
                () = async { unlinking.as_mut().expect("guarded").await }, if unlinking.is_some() => unlinking = None,
                result = async { connecting.as_mut().expect("guarded").await }, if connecting.is_some() => {
                    connecting = None;
                    match result {
                        Ok(s) => {
                            stream = Some(s);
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
                item = async { stream.as_mut().expect("guarded").next().await }, if stream.is_some() => {
                    match item {
                        Ok(StreamEvent::Vote(emoji)) => self.sink.send(Event::Vote { emoji }),
                        Ok(StreamEvent::Terminate) => self.sink.send(Event::Terminate),
                        Ok(StreamEvent::Other(name)) => self.sink.send(Event::Other { name }),
                        Err(StreamEnd::ReadTimeout) => {
                            // The client's own read timeout: reconnect at once, no marker (D22).
                            stream = None;
                            self.sink.send(Event::StreamIdleTimeout);
                        }
                        Err(_end) => {
                            stream = None;
                            let jitter = self.env.jitter();
                            self.sink.send(Event::StreamEnded { jitter });
                        }
                    }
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
    use std::sync::Mutex;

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
        /// Offsets of every unlink call, and the statuses they answer (0: no answer at all; none left: done).
        unlinks: Arc<Mutex<Vec<Duration>>>,
        unlink_answers: Arc<Mutex<VecDeque<u16>>>,
    }

    impl Fake {
        fn new() -> Self {
            Self {
                t0: Instant::now(),
                connects: Default::default(),
                script: Default::default(),
                end_delay: Duration::ZERO,
                ends: Default::default(),
                unlinks: Default::default(),
                unlink_answers: Default::default(),
            }
        }
        fn push(&self, c: Connect) {
            self.script.lock().unwrap().push_back(c);
        }
        fn attempts(&self) -> Vec<Duration> {
            self.connects.lock().unwrap().clone()
        }
    }

    impl Transport for Fake {
        fn create(
            &self,
            _ids: Vec<String>,
        ) -> BoxFuture<'static, Result<CreatedSession, ApiError>> {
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
            let (d, ends) = (self.end_delay, self.ends.clone());
            Box::pin(async move {
                tokio::time::sleep(d).await;
                *ends.lock().unwrap() += 1;
                Ok(EndOutcome::Ended)
            })
        }
        fn unlink(&self, id: String, token: Token) -> BoxFuture<'static, Result<(), ApiError>> {
            assert_eq!((id.as_str(), token.expose()), ("s1", "T"));
            self.unlinks.lock().unwrap().push(self.t0.elapsed());
            let answer = self.unlink_answers.lock().unwrap().pop_front();
            Box::pin(async move {
                match answer {
                    None => Ok(()),
                    Some(0) => Err(ApiError::Transport("fake: offline".into())),
                    Some(status) => Err(ApiError::Status {
                        status,
                        problem: None,
                    }),
                }
            })
        }
        fn connect(
            &self,
            _token: Token,
        ) -> BoxFuture<'static, Result<Box<dyn NetStream>, ConnectError>> {
            self.connects.lock().unwrap().push(self.t0.elapsed());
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
        assert_eq!(delays[6..], [64, 64, 64]);
        let mut expect = vec![s(0)];
        for d in &delays[..8] {
            expect.push(*expect.last().unwrap() + s(*d));
        }
        tokio::time::sleep_until(t0 + *expect.last().unwrap() + Duration::from_millis(1)).await;
        assert_eq!(fake.attempts(), expect);

        // The next attempt opens a stream that ends at once: after the reset the delay is the first one again.
        fake.push(Connect::Open(vec![], Some(StreamEnd::ClosedByServer)));
        let opened = *expect.last().unwrap() + s(delays[8]);
        let retry = opened + s(machine_delays(1)[0]);
        tokio::time::sleep_until(t0 + retry + Duration::from_millis(1)).await;
        let at = fake.attempts();
        assert_eq!(at[expect.len()..], [opened, retry]);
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
    async fn read_timeout_reconnects_at_once_without_marker_or_backoff() {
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
        assert!(!h.state.lock().unwrap().0.votes_may_be_missing());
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

    fn unlink() -> DriverInput {
        DriverInput::UnlinkInstall {
            session_id: "s1".into(),
            token: Token::new("T"),
        }
    }

    /// A connected session with these answers to the unlinking, which has just been asked for.
    async fn unlinking(answers: impl IntoIterator<Item = u16>) -> (Fake, Harness) {
        let fake = Fake::new();
        fake.push(Connect::Open(vec![], None));
        fake.unlink_answers.lock().unwrap().extend(answers);
        let h = harness(fake.clone());
        h.create();
        tokio::time::sleep(Duration::from_millis(1)).await;
        h.tx.send(unlink()).unwrap();
        (fake, h)
    }

    fn unlinks(fake: &Fake) -> Vec<Duration> {
        fake.unlinks.lock().unwrap().clone()
    }

    #[tokio::test(start_paused = true)]
    async fn unlinking_is_tried_again_and_the_session_hears_nothing() {
        let (fake, h) = unlinking([500, 0, 429, 503, 0, 0, 0, 0, 0, 0]).await;
        let before = h.events().len();
        tokio::time::sleep(s(24 * 3600)).await;
        let at = unlinks(&fake);
        let gaps: Vec<u64> = at.windows(2).map(|w| (w[1] - w[0]).as_secs()).collect();
        assert_eq!(gaps, [2, 4, 8, 16, 32, 64, 128, 256, 300, 300]);
        assert_eq!(h.events().len(), before);
        assert_eq!(h.phase(), Phase::Active);
        assert_eq!(h.stream_state(), StreamState::Connected);
        // Done, so a later no is a new request.
        h.tx.send(unlink()).unwrap();
        tokio::time::sleep(s(1)).await;
        assert_eq!(unlinks(&fake).len(), at.len() + 1);
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn unlinking_stops_when_refused() {
        for status in [401, 403, 404, 405] {
            let (fake, h) = unlinking([status]).await;
            tokio::time::sleep(s(3600)).await;
            assert_eq!(unlinks(&fake).len(), 1, "{status}");
            h.shutdown().await;
        }
    }

    /// Asked again while it waits: at once, and one series of tries, not two.
    #[tokio::test(start_paused = true)]
    async fn a_second_no_replaces_the_first() {
        let (fake, h) = unlinking([0, 0, 0]).await;
        tokio::time::sleep(s(3)).await;
        assert_eq!(unlinks(&fake).len(), 2);
        h.tx.send(unlink()).unwrap();
        tokio::time::sleep(s(3600)).await;
        assert_eq!(unlinks(&fake).len(), 4);
        h.shutdown().await;
    }

    #[tokio::test(start_paused = true)]
    async fn unlinking_ends_with_the_session_and_holds_up_nothing() {
        let (fake, h) = unlinking([0; 100]).await;
        tokio::time::sleep(s(3)).await;
        h.user(Event::UserEnd { now: NOW });
        tokio::time::sleep(Duration::from_millis(1)).await;
        assert_eq!(h.phase(), Phase::NoSession);
        let tries = unlinks(&fake).len();
        tokio::time::sleep(s(3600)).await;
        assert_eq!(unlinks(&fake).len(), tries);
        h.shutdown().await;

        let (_, h) = unlinking([0; 100]).await;
        tokio::time::sleep(s(3)).await;
        let begun = Instant::now();
        h.shutdown().await;
        assert_eq!(begun.elapsed(), Duration::ZERO);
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
        let r = DriverInput::UnlinkInstall {
            session_id: "s".into(),
            token: Token::new("SECRET-TOKEN"),
        };
        assert!(!format!("{r:?}").contains("SECRET"));
        let j = SystemEnvironment.jitter();
        assert!((0.0..1.0).contains(&j));
    }
}
