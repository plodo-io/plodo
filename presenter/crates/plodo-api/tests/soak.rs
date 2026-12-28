//! Soak tests of the event stream: what the client does in long silences and after a drop.
//!
//! Part A (paused tokio clock, no sockets): a transport fed from the test, the real `EventStream` parser with its
//! read timeout, the real driver and a real `SessionMachine` in the loop. Part B (real time, plodo-mock on
//! 127.0.0.1): a cut stream, votes cast while the stream is down, a stream connect answered 503.

use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use bytes::Bytes;
use futures_util::future::BoxFuture;
use futures_util::stream;
use plodo_api::config::Endpoints;
use plodo_api::driver::{
    ApiTransport, Driver, DriverInput, Environment, EventSink, NetStream, Transport,
};
use plodo_api::error::ApiError;
use plodo_api::rest::{CreatedSession, EndOutcome, Token};
use plodo_api::stream::{ConnectError, EventStream, read_timeout_for_idle_limit};
use plodo_core::machine::{Effect, Event, NetCmd, Phase, SessionMachine, StreamState, step};
use plodo_mock::{Config, ConnectFault, MockHandle, start};
use serde_json::{Value, json};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use tokio::task::JoinHandle;
use tokio::time::Instant;

const EMOJI: [&str; 3] = ["\u{1F44D}", "\u{1F44E}", "\u{1F600}"];
const VOTE: &[u8] = "event: vote\ndata: \u{1F44D}\n\n".as_bytes();
const COMMENT: &[u8] = b": keep-alive\n\n";
/// A unix time well before the expiry (year 2100) of the fake token below.
const NOW: i64 = 4_102_444_800 - 1_000_000;
const FAKE_TOKEN: &str = "e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig";

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}

fn mins(n: u64) -> Duration {
    Duration::from_secs(n * 60)
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

// ---- harness: real driver, real machine -------------------------------------------------------------------

struct Env {
    /// A fixed unix time; `None` = the system clock.
    now: Option<i64>,
}

impl Environment for Env {
    fn now_unix(&mut self) -> i64 {
        self.now.unwrap_or_else(unix_now)
    }
    fn jitter(&mut self) -> f64 {
        0.5
    }
}

struct Shared {
    machine: SessionMachine,
    /// Every event that went into `step`, with its offset from the harness start.
    log: Vec<(Duration, Event)>,
    /// The `secs` of every `StartRetryTimer` effect the machine produced, in order.
    delays: Vec<u32>,
}

type State = Arc<Mutex<Shared>>;

/// One event into the machine; its effects back to the driver.
fn feed(state: &State, t0: Instant, tx: &UnboundedSender<DriverInput>, event: Event) {
    let mut guard = state.lock().unwrap();
    let g = &mut *guard;
    g.log.push((t0.elapsed(), event.clone()));
    let effects = step(&mut g.machine, event);
    for e in &effects {
        if let Effect::StartRetryTimer { secs } = e {
            g.delays.push(*secs);
        }
    }
    for i in effects.into_iter().filter_map(DriverInput::from_effect) {
        let _ = tx.send(i);
    }
}

struct MachineSink {
    t0: Instant,
    state: State,
    tx: UnboundedSender<DriverInput>,
}

impl EventSink for MachineSink {
    fn send(&mut self, event: Event) {
        feed(&self.state, self.t0, &self.tx, event);
    }
}

struct Harness {
    t0: Instant,
    state: State,
    tx: UnboundedSender<DriverInput>,
    task: JoinHandle<()>,
}

impl Harness {
    fn new<T: Transport>(transport: T, now: Option<i64>) -> Self {
        let t0 = Instant::now();
        let state: State = Arc::new(Mutex::new(Shared {
            machine: SessionMachine::new(),
            log: vec![],
            delays: vec![],
        }));
        let (tx, rx) = unbounded_channel();
        let sink = MachineSink {
            t0,
            state: state.clone(),
            tx: tx.clone(),
        };
        let task = tokio::spawn(Driver::new(transport, sink, Env { now }).run(rx));
        Self {
            t0,
            state,
            tx,
            task,
        }
    }

    fn user(&self, e: Event) {
        feed(&self.state, self.t0, &self.tx, e);
    }

    fn create(&self) {
        self.user(Event::UserCreate {
            emoji_ids: EMOJI.iter().map(|s| s.to_string()).collect(),
        });
    }

    fn with<R>(&self, f: impl FnOnce(&SessionMachine) -> R) -> R {
        f(&self.state.lock().unwrap().machine)
    }

    fn connected(&self) -> bool {
        self.with(|m| m.stream() == StreamState::Connected)
    }

    fn votes(&self) -> u64 {
        self.with(|m| {
            m.session()
                .map_or(0, |s| s.options.iter().map(|o| o.count).sum())
        })
    }

    fn missing(&self) -> bool {
        self.with(|m| m.votes_may_be_missing())
    }

    fn times(&self, f: impl Fn(&Event) -> bool) -> Vec<Duration> {
        let g = self.state.lock().unwrap();
        g.log
            .iter()
            .filter(|(_, e)| f(e))
            .map(|(t, _)| *t)
            .collect()
    }

    fn delays(&self) -> Vec<u32> {
        self.state.lock().unwrap().delays.clone()
    }

    /// Waits (real time, at most `limit`) until `f` holds.
    async fn until(&self, what: &str, limit: Duration, f: impl Fn(&Harness) -> bool) {
        let end = Instant::now() + limit;
        while !f(self) {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn shutdown(self) {
        self.tx.send(NetCmd::Shutdown.into()).unwrap();
        self.task.await.unwrap();
    }
}

fn is_ended(e: &Event) -> bool {
    matches!(e, Event::StreamEnded { .. })
}

fn is_opened(e: &Event) -> bool {
    matches!(e, Event::StreamOpened)
}

/// Lets every ready task run, without moving the paused clock.
async fn settle() {
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
}

/// `actual` within 50 ms of `expected` (the timer wheel of tokio has 1 ms steps).
fn near(actual: Duration, expected: Duration) -> bool {
    let d = actual.abs_diff(expected);
    d < Duration::from_millis(50)
}

// ---- part A: a transport fed from the test ----------------------------------------------------------------

#[derive(Default)]
struct Wire {
    /// Offsets (since the harness start) of every connect call.
    connects: Vec<Duration>,
    /// The byte pipe of the newest stream; dropping it is the server closing the stream.
    current: Option<UnboundedSender<Bytes>>,
}

#[derive(Clone)]
struct Fed {
    t0: Instant,
    read_timeout: Option<Duration>,
    wire: Arc<Mutex<Wire>>,
}

impl Transport for Fed {
    fn create(
        &self,
        _option_ids: Vec<String>,
    ) -> BoxFuture<'static, Result<CreatedSession, ApiError>> {
        Box::pin(async {
            Ok(CreatedSession {
                session_id: "s1".into(),
                token: Token::new(FAKE_TOKEN),
            })
        })
    }

    fn end(
        &self,
        _session_id: String,
        _token: Token,
    ) -> BoxFuture<'static, Result<EndOutcome, ApiError>> {
        Box::pin(async { Ok(EndOutcome::Ended) })
    }

    fn unlink(
        &self,
        _session_id: String,
        _token: Token,
    ) -> BoxFuture<'static, Result<(), ApiError>> {
        Box::pin(async { Ok(()) })
    }

    fn connect(
        &self,
        _token: Token,
    ) -> BoxFuture<'static, Result<Box<dyn NetStream>, ConnectError>> {
        let (tx, rx) = unbounded_channel::<Bytes>();
        {
            let mut w = self.wire.lock().unwrap();
            w.connects.push(self.t0.elapsed());
            w.current = Some(tx);
        }
        let bytes = stream::unfold(rx, |mut rx| async move {
            rx.recv().await.map(|b| (Ok::<_, Infallible>(b), rx))
        });
        let es = EventStream::from_byte_stream(bytes, self.read_timeout);
        Box::pin(async move { Ok(Box::new(es) as Box<dyn NetStream>) })
    }
}

impl Fed {
    fn send(&self, bytes: &'static [u8]) {
        let w = self.wire.lock().unwrap();
        w.current
            .as_ref()
            .expect("an open stream")
            .send(Bytes::from_static(bytes))
            .expect("the stream is still read");
    }

    /// The server closes the stream cleanly.
    fn close(&self) {
        self.wire.lock().unwrap().current = None;
    }

    fn connects(&self) -> Vec<Duration> {
        self.wire.lock().unwrap().connects.clone()
    }
}

/// A session created and its stream open, at virtual time 0.
async fn open_fed(read_timeout: Option<Duration>) -> (Harness, Fed) {
    let t0 = Instant::now();
    let fed = Fed {
        t0,
        read_timeout,
        wire: Arc::default(),
    };
    let h = Harness::new(fed.clone(), Some(NOW));
    h.create();
    settle().await;
    assert!(h.connected(), "the stream is open after create");
    assert_eq!(fed.connects().len(), 1);
    assert!(!h.missing());
    (h, fed)
}

#[tokio::test(start_paused = true)]
async fn a_timeout_off_stream_survives_silent_gaps_of_5_10_and_20_minutes() {
    let (h, fed) = open_fed(None).await;
    for (i, gap) in [5, 10, 20].into_iter().enumerate() {
        tokio::time::sleep(mins(gap)).await;
        assert!(
            h.times(is_ended).is_empty(),
            "no StreamEnded after {gap} min"
        );
        assert_eq!(fed.connects().len(), 1, "no second connect");
        assert!(h.connected());
        fed.send(VOTE);
        settle().await;
        assert_eq!(h.votes(), i as u64 + 1, "the vote after {gap} min counts");
        assert!(!h.missing(), "marker stays false");
    }
    assert!(near(h.t0.elapsed(), mins(35)));
    h.shutdown().await;
}

#[tokio::test(start_paused = true)]
async fn b_timeout_192s_reconnects_again_and_again_in_20_minutes_of_silence() {
    let limit = read_timeout_for_idle_limit(mins(4));
    assert_eq!(limit, secs(192));
    let (h, fed) = open_fed(Some(limit)).await;
    tokio::time::sleep(mins(20)).await;

    // A read timeout is not a failure: no retry timer, no backoff step, no marker; the reconnect follows at once.
    assert!(h.delays().is_empty(), "no retry timer: {:?}", h.delays());
    let cycle = secs(192);

    // Timeout k at k*192; its reconnect in the same instant.
    let connects = fed.connects();
    let expected_reconnects = (mins(20).as_secs() / cycle.as_secs()) as usize;
    assert!(
        expected_reconnects >= 5,
        "the case is meant to reconnect again and again"
    );
    assert_eq!(connects.len(), 1 + expected_reconnects);
    let idle = h.times(|e| matches!(e, Event::StreamIdleTimeout));
    assert_eq!(idle.len(), expected_reconnects);
    assert!(h.times(is_ended).is_empty(), "no ordinary end");
    for k in 1..=expected_reconnects as u64 {
        let i = (k - 1) as usize;
        assert!(near(idle[i], secs(k * 192)), "timeout {k} at {:?}", idle[i]);
        assert!(
            near(connects[i + 1], secs(k * 192)),
            "reconnect {k} at {:?}",
            connects[i + 1]
        );
    }
    assert!(h.connected());
    assert!(!h.missing(), "silence alone sets no marker");
    // The vote after the silence is counted.
    fed.send(VOTE);
    settle().await;
    assert_eq!(h.votes(), 1);
    assert!(!h.missing());
    h.shutdown().await;
}

#[tokio::test(start_paused = true)]
async fn c_comment_lines_every_60s_keep_a_192s_timeout_stream_open_for_20_minutes() {
    let (h, fed) = open_fed(Some(secs(192))).await;
    for _ in 0..20 {
        tokio::time::sleep(secs(60)).await;
        fed.send(COMMENT);
        settle().await;
        assert!(h.connected());
    }
    assert!(near(h.t0.elapsed(), mins(20)));
    assert!(h.times(is_ended).is_empty());
    assert_eq!(fed.connects().len(), 1);
    assert!(!h.missing());
    fed.send(VOTE);
    settle().await;
    assert_eq!(h.votes(), 1);
    // And the silence after the last comment still ends the stream after 192 s, not earlier.
    let is_idle = |e: &Event| matches!(e, Event::StreamIdleTimeout);
    tokio::time::sleep(secs(191)).await;
    assert!(h.times(is_idle).is_empty());
    tokio::time::sleep(secs(2)).await;
    assert_eq!(h.times(is_idle).len(), 1);
    assert!(!h.missing(), "a read timeout sets no marker");
    h.shutdown().await;
}

#[tokio::test(start_paused = true)]
async fn d_server_closes_after_4_minutes_of_silence_timeout_off() {
    let (h, fed) = open_fed(None).await;
    tokio::time::sleep(mins(4)).await;
    assert!(h.times(is_ended).is_empty());
    fed.close();
    settle().await;
    let ended = h.times(is_ended);
    assert_eq!(ended.len(), 1, "the driver reports the close");
    assert!(near(ended[0], mins(4)));
    assert!(h.missing(), "the marker is set at the close");
    assert!(matches!(
        h.with(|m| m.stream()),
        StreamState::Retrying { .. }
    ));

    // One backoff step later the stream is open again, well under 5 s after the close.
    let d = h.delays();
    assert_eq!(d.len(), 1);
    tokio::time::sleep(secs(u64::from(d[0])) + Duration::from_millis(100)).await;
    assert!(h.connected());
    let opened = h.times(is_opened);
    assert_eq!(opened.len(), 2);
    let recovery = opened[1] - ended[0];
    assert!(
        near(recovery, secs(u64::from(d[0]))),
        "recovery {recovery:?}"
    );
    assert!(recovery < secs(5));
    assert_eq!(fed.connects().len(), 2);

    // Exactly as the machine has it today: the marker survives the reconnect and a counted vote; only the end of
    // the session (or its drop) clears it.
    assert!(h.missing(), "marker stays after the reconnect");
    fed.send(VOTE);
    settle().await;
    assert_eq!(h.votes(), 1);
    assert!(h.missing(), "a counted vote does not clear the marker");
    h.user(Event::UserEnd { now: NOW });
    settle().await;
    assert_eq!(h.with(|m| m.phase()), Phase::NoSession);
    assert!(!h.missing(), "ending the session clears the marker");
    h.shutdown().await;
}

// ---- part B: real time against plodo-mock -----------------------------------------------------------------

/// Casts a vote as the audience does: join, then POST the vote with the audience token.
async fn cast(m: &MockHandle, session_id: &str, emoji: &str) {
    let http = reqwest::Client::new();
    let v: Value = http
        .post(format!("{}/sessions/{session_id}/audience", m.rest_base()))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let aud = v["accessToken"]["token"].as_str().unwrap().to_string();
    let r = http
        .post(format!("{}/sessions/{session_id}/votes", m.rest_base()))
        .bearer_auth(aud)
        .json(&json!({ "vote": emoji }))
        .send()
        .await
        .unwrap();
    assert!(r.status().is_success(), "vote answered {}", r.status());
}

fn mock_harness(m: &MockHandle) -> Harness {
    let endpoints = Endpoints {
        api: m.api_url(),
        stream: m.stream_url(),
    };
    let transport = ApiTransport::from_endpoints(&endpoints, "2.0.0-test").unwrap();
    Harness::new(transport, None)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b1_cut_stream_opens_again_in_under_5s_and_votes_in_the_gap_are_lost() {
    let m = start(Config::default()).await.unwrap();
    let h = mock_harness(&m);
    h.create();
    h.until("connected", secs(3), Harness::connected).await;
    let id = h.with(|m| m.session().unwrap().id.clone());
    assert!(!h.missing());

    let cut_at = Instant::now();
    m.control().cut_streams(&id);
    h.until("stream ended", secs(3), |h| !h.times(is_ended).is_empty())
        .await;
    // Two votes while the stream is down.
    cast(&m, &id, EMOJI[0]).await;
    cast(&m, &id, EMOJI[1]).await;
    assert!(
        matches!(h.with(|m| m.stream()), StreamState::Retrying { .. }),
        "both votes were cast while the stream was down"
    );
    h.until("open again", secs(5), |h| {
        h.connected() && h.times(is_opened).len() == 2
    })
    .await;
    let recovery = cut_at.elapsed();
    println!("soak: stream cut -> open again in {recovery:?}");
    assert!(recovery < secs(5), "recovery {recovery:?}");
    assert_eq!(h.times(|e| matches!(e, Event::RetryTimerFired)).len(), 1);

    // The two votes are not delivered later and not counted; the marker is set.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(h.votes(), 0, "votes cast during the gap are lost");
    assert!(h.missing());
    // A vote after the reconnect is counted.
    cast(&m, &id, EMOJI[2]).await;
    h.until("vote counted", secs(3), |h| h.votes() == 1).await;
    assert!(h.missing(), "the marker stays until the session ends");
    h.shutdown().await;
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn b2_stream_connect_503_twice_gives_two_backoff_steps_then_open() {
    let m = start(Config::default()).await.unwrap();
    m.control()
        .fail_stream_connect(2, ConnectFault::Status(503));
    let h = mock_harness(&m);
    h.create();
    h.until("connected", secs(6), Harness::connected).await;
    assert_eq!(h.times(is_ended).len(), 2, "two refused connects");
    // The machine's steps with jitter 0.5: 1 s, then 2 s.
    assert_eq!(h.delays(), vec![1, 2]);
    // The first two refusals are 1 s and 2 s apart: the stream opens no sooner than 3 s in (no upper bound: a slow machine is fine).
    let opened = h.times(is_opened)[0];
    assert!(
        opened >= Duration::from_millis(2900),
        "open after {opened:?}"
    );
    assert!(h.missing(), "a failed connect is a gap too");
    assert_eq!(h.with(|m| m.phase()), Phase::Active);
    h.shutdown().await;
    m.shutdown().await;
}
