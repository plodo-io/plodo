//! The driver against plodo-mock (127.0.0.1 only), in real time, with a real `SessionMachine` between them.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use plodo_api::config::Endpoints;
use plodo_api::driver::{
    ApiTransport, Driver, DriverInput, Environment, EventSink, SystemEnvironment,
};
use plodo_core::machine::{
    Event, NOTICE_TOKEN_EXPIRED, NetCmd, Phase, SessionMachine, StreamState, step,
};
use plodo_mock::{Config, ConnectFault, MockHandle, start};
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

const EMOJI: [&str; 3] = ["\u{1F44D}", "\u{1F44E}", "\u{1F600}"];

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

/// Jitter 0.5 and a clock that can run ahead (to see a live token as expired without waiting).
struct Env {
    ahead: i64,
}
impl Environment for Env {
    fn now_unix(&mut self) -> i64 {
        unix_now() + self.ahead
    }
    fn jitter(&mut self) -> f64 {
        0.5
    }
}

struct Shared {
    machine: SessionMachine,
    log: Vec<(Duration, Event)>,
}

struct Harness {
    t0: Instant,
    state: Arc<Mutex<Shared>>,
    tx: UnboundedSender<DriverInput>,
    task: tokio::task::JoinHandle<()>,
}

struct MachineSink {
    t0: Instant,
    state: Arc<Mutex<Shared>>,
    tx: UnboundedSender<DriverInput>,
}

impl EventSink for MachineSink {
    fn send(&mut self, event: Event) {
        let mut g = self.state.lock().unwrap();
        g.log.push((self.t0.elapsed(), event.clone()));
        for i in step(&mut g.machine, event)
            .into_iter()
            .filter_map(DriverInput::from_effect)
        {
            let _ = self.tx.send(i);
        }
    }
}

impl Harness {
    fn new(m: &MockHandle, ahead: i64) -> Self {
        let endpoints = Endpoints {
            api: m.api_url(),
            stream: m.stream_url(),
        };
        let transport = ApiTransport::from_endpoints(&endpoints, "2.0.0-test").unwrap();
        let t0 = Instant::now();
        let state = Arc::new(Mutex::new(Shared {
            machine: SessionMachine::new(),
            log: vec![],
        }));
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let sink = MachineSink {
            t0,
            state: state.clone(),
            tx: tx.clone(),
        };
        let task = tokio::spawn(Driver::new(transport, sink, Env { ahead }).run(rx));
        Self {
            t0,
            state,
            tx,
            task,
        }
    }

    fn user(&self, e: Event) {
        let mut g = self.state.lock().unwrap();
        for i in step(&mut g.machine, e)
            .into_iter()
            .filter_map(DriverInput::from_effect)
        {
            let _ = self.tx.send(i);
        }
    }

    fn create(&self) {
        self.user(Event::UserCreate {
            emoji_ids: EMOJI.iter().map(|s| s.to_string()).collect(),
        });
    }

    fn with<R>(&self, f: impl FnOnce(&SessionMachine) -> R) -> R {
        f(&self.state.lock().unwrap().machine)
    }

    fn session_id(&self) -> String {
        self.with(|m| m.session().unwrap().id.clone())
    }

    fn votes(&self) -> u64 {
        self.with(|m| {
            m.session()
                .map_or(0, |s| s.options.iter().map(|o| o.count).sum())
        })
    }

    fn count(&self, f: impl Fn(&Event) -> bool) -> usize {
        self.state
            .lock()
            .unwrap()
            .log
            .iter()
            .filter(|(_, e)| f(e))
            .count()
    }

    fn time_of(&self, f: impl Fn(&Event) -> bool) -> Vec<Duration> {
        let g = self.state.lock().unwrap();
        g.log
            .iter()
            .filter(|(_, e)| f(e))
            .map(|(t, _)| *t)
            .collect()
    }

    /// Waits (at most 3 s) until the machine satisfies `f`.
    async fn until(&self, what: &str, f: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(3);
        while !f() {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    async fn shutdown(self) {
        self.tx.send(NetCmd::Shutdown.into()).unwrap();
        self.task.await.unwrap();
    }
}

fn connected(m: &SessionMachine) -> bool {
    m.stream() == StreamState::Connected
}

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

#[tokio::test]
async fn create_connect_three_votes_end() {
    let m = start(Config::default()).await.unwrap();
    let h = Harness::new(&m, 0);
    h.create();
    h.until("connected", || h.with(connected)).await;
    let id = h.session_id();
    for e in EMOJI {
        cast(&m, &id, e).await;
    }
    h.until("three votes", || h.votes() == 3).await;
    // The mock sends `terminate` before it answers the DELETE: the end is silent.
    h.user(Event::UserEnd { now: unix_now() });
    h.until("session gone", || h.with(|m| m.phase() == Phase::NoSession))
        .await;
    assert!(h.with(|m| m.notice().is_none()));
    assert_eq!(h.count(|e| matches!(e, Event::Terminate)), 1);
    h.shutdown().await;
    m.shutdown().await;
}

#[tokio::test]
async fn server_closes_the_stream_one_reconnect_after_about_a_second() {
    let m = start(Config::default()).await.unwrap();
    let h = Harness::new(&m, 0);
    h.create();
    h.until("connected", || h.with(connected)).await;
    let id = h.session_id();
    m.control().close_streams(&id);
    h.until("stream ended", || {
        h.count(|e| matches!(e, Event::StreamEnded { .. })) == 1
    })
    .await;
    let ended = h.time_of(|e| matches!(e, Event::StreamEnded { .. }))[0];
    h.until("connected again", || {
        h.with(connected) && h.count(|e| matches!(e, Event::StreamOpened)) == 2
    })
    .await;
    let reopened = h.time_of(|e| matches!(e, Event::StreamOpened))[1];
    let gap = reopened - ended;
    assert!(
        gap >= Duration::from_millis(950) && gap < Duration::from_millis(1600),
        "gap {gap:?}"
    );
    assert_eq!(h.count(|e| matches!(e, Event::RetryTimerFired)), 1);
    cast(&m, &id, EMOJI[0]).await;
    h.until("vote counted", || h.votes() == 1).await;
    assert!(h.t0.elapsed() < Duration::from_secs(5));
    h.shutdown().await;
    m.shutdown().await;
}

#[tokio::test]
async fn stream_401_with_a_valid_token_schedules_a_retry_and_keeps_the_session() {
    let m = start(Config::default()).await.unwrap();
    m.control()
        .fail_stream_connect(1, ConnectFault::Status(401));
    let h = Harness::new(&m, 0);
    h.create();
    h.until("retrying", || {
        h.with(|m| matches!(m.stream(), StreamState::Retrying { .. }))
    })
    .await;
    assert_eq!(h.count(|e| matches!(e, Event::StreamRefused { .. })), 1);
    assert_eq!(h.with(|m| m.phase()), Phase::Active);
    assert!(h.with(|m| m.session().is_some() && m.notice().is_none()));
    // the retry then succeeds
    h.until("connected", || h.with(connected)).await;
    h.shutdown().await;
    m.shutdown().await;
}

#[tokio::test]
async fn stream_401_with_an_expired_token_drops_the_session() {
    let m = start(Config::default()).await.unwrap();
    m.control()
        .fail_stream_connect(1, ConnectFault::Status(401));
    // The driver's clock runs far ahead of the token's lifetime (216000 s by default).
    let h = Harness::new(&m, 1_000_000);
    h.create();
    h.until("session dropped", || {
        h.with(|m| m.phase() == Phase::NoSession)
    })
    .await;
    assert_eq!(
        h.with(|m| m.notice().map(|n| n.text.clone())).as_deref(),
        Some(NOTICE_TOKEN_EXPIRED)
    );
    assert_eq!(h.count(|e| matches!(e, Event::StreamRefused { .. })), 1);
    assert_eq!(h.count(|e| matches!(e, Event::RetryTimerFired)), 0);
    h.shutdown().await;
    m.shutdown().await;
}

#[test]
fn default_environment_gives_time_and_jitter() {
    let mut e = SystemEnvironment;
    assert!((e.now_unix() - unix_now()).abs() <= 1);
    let js: Vec<f64> = (0..50).map(|_| e.jitter()).collect();
    assert!(js.iter().all(|j| (0.0..1.0).contains(j)));
    assert!(js.windows(2).any(|w| w[0] != w[1]));
}
