//! The scripted end-to-end run, written once for `e2e_stub.rs` (against plodo-mock) and `live.rs` (against QA).
//!
//! The host side goes through the driver with a real `SessionMachine`. The audience side is plain reqwest in this
//! file: the presenter has no audience client and must not get one. Every wait has a deadline and a failure message
//! that names the step. No message holds a token.

#![allow(dead_code)] // each test crate uses a different part of this module

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use plodo_api::config::Endpoints;
use plodo_api::driver::{ApiTransport, Driver, DriverInput, EventSink, SystemEnvironment};
use plodo_core::machine::{Event, NetCmd, Phase, SessionMachine, StreamState, step};
use serde_json::{Value, json};
use tokio::sync::mpsc::UnboundedSender;

/// The three options of the scripted run.
pub const EMOJI: [&str; 3] = ["\u{1F44D}", "\u{1F44E}", "\u{1F600}"];
/// Votes per option in the scripted run: ten in all, spread over the three options.
pub const VOTES: [u64; 3] = [4, 3, 3];

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

struct Shared {
    machine: SessionMachine,
    /// A token-free line per event, for the failure message.
    log: Vec<String>,
    terminates: usize,
}

struct MachineSink {
    state: Arc<Mutex<Shared>>,
    tx: UnboundedSender<DriverInput>,
}

fn describe(e: &Event) -> String {
    match e {
        // Never print the token of CreateOk.
        Event::CreateOk { session_id, .. } => format!("CreateOk(session {session_id})"),
        Event::AppStart { .. } => "AppStart".to_string(),
        other => format!("{other:?}"),
    }
}

impl EventSink for MachineSink {
    fn send(&mut self, event: Event) {
        let mut g = self.state.lock().unwrap();
        g.log.push(describe(&event));
        if matches!(event, Event::Terminate) {
            g.terminates += 1;
        }
        for i in step(&mut g.machine, event)
            .into_iter()
            .filter_map(DriverInput::from_effect)
        {
            let _ = self.tx.send(i);
        }
    }
}

/// The host: a driver task, a machine, and the waits of the script.
pub struct Host {
    state: Arc<Mutex<Shared>>,
    tx: UnboundedSender<DriverInput>,
    task: tokio::task::JoinHandle<()>,
    step_deadline: Duration,
}

impl Host {
    /// Starts the driver for these endpoints. `step_deadline` is the time every single wait may take.
    pub fn start(endpoints: &Endpoints, step_deadline: Duration) -> Result<Self, String> {
        let transport = ApiTransport::from_endpoints(endpoints, "2.0.0-e2e")
            .map_err(|e| format!("setup: could not build the clients: {e}"))?;
        let state = Arc::new(Mutex::new(Shared {
            machine: SessionMachine::new(),
            log: vec![],
            terminates: 0,
        }));
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let sink = MachineSink {
            state: state.clone(),
            tx: tx.clone(),
        };
        let task = tokio::spawn(Driver::new(transport, sink, SystemEnvironment).run(rx));
        Ok(Self {
            state,
            tx,
            task,
            step_deadline,
        })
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

    pub fn with<R>(&self, f: impl FnOnce(&SessionMachine) -> R) -> R {
        f(&self.state.lock().unwrap().machine)
    }

    /// Counts per option, in option order (empty without a session).
    pub fn counts(&self) -> Vec<u64> {
        self.with(|m| {
            m.session()
                .map_or(vec![], |s| s.options.iter().map(|o| o.count).collect())
        })
    }

    pub fn terminates(&self) -> usize {
        self.state.lock().unwrap().terminates
    }

    /// What happened so far, for a failure message.
    fn history(&self) -> String {
        let g = self.state.lock().unwrap();
        let (phase, stream) = (g.machine.phase(), g.machine.stream());
        let notice = g.machine.notice().map(|n| n.text.clone());
        format!(
            "machine: phase {phase:?}, stream {stream:?}, notice {notice:?}; events so far: [{}]",
            g.log.join(", ")
        )
    }

    /// Waits until `f` holds; on the deadline returns an error naming `step` and `hint`.
    pub async fn until(&self, step: &str, hint: &str, f: impl Fn() -> bool) -> Result<(), String> {
        let end = Instant::now() + self.step_deadline;
        while !f() {
            if Instant::now() >= end {
                return Err(format!(
                    "step `{step}` timed out after {:?}. Look at: {hint}. {}",
                    self.step_deadline,
                    self.history()
                ));
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        Ok(())
    }

    /// Step 1: create a session with the three emoji and wait until the stream is open. Returns the session id.
    pub async fn create_and_connect(&self) -> Result<String, String> {
        self.user(Event::UserCreate {
            emoji_ids: EMOJI.iter().map(|s| s.to_string()).collect(),
        });
        self.until(
            "create session",
            "POST /v1/sessions on the API host: its HTTP status and problem title are in the events (CreateFailed)",
            || self.with(|m| m.phase() != Phase::Creating),
        )
        .await?;
        if self.with(|m| m.phase()) != Phase::Active {
            return Err(format!(
                "step `create session` failed. Look at: POST /v1/sessions on the API host (CreateFailed holds status and title). {}",
                self.history()
            ));
        }
        self.until(
            "open the stream",
            "GET /session-stream on the stream host: its status, content type and the auth header (StreamRefused/StreamEnded)",
            || self.with(|m| m.stream() == StreamState::Connected),
        )
        .await?;
        Ok(self
            .with(|m| m.session().map(|s| s.id.clone()))
            .unwrap_or_default())
    }

    /// Step 3: wait until the machine counts exactly `expected` per option.
    pub async fn wait_counts(&self, expected: &[u64]) -> Result<(), String> {
        self.until(
            &format!("count votes (expected {expected:?})"),
            "the votes POSTed to /v1/sessions/{id}/votes and the `vote` events on the stream host",
            || self.counts() == expected,
        )
        .await
        .map_err(|e| format!("{e} Counts seen: {:?}.", self.counts()))
    }

    /// Step 4: end the session; `terminate` must have been seen and the machine ends silently in NoSession.
    pub async fn end(&self) -> Result<(), String> {
        self.user(Event::UserEnd { now: unix_now() });
        self.until(
            "end session",
            "DELETE /v1/sessions/{id} (host token) and the `terminate` event on the stream",
            || self.with(|m| m.phase() == Phase::NoSession),
        )
        .await?;
        if self.terminates() != 1 {
            return Err(format!(
                "step `end session`: expected one `terminate` event, saw {}. Look at: the stream host after the DELETE. {}",
                self.terminates(),
                self.history()
            ));
        }
        if let Some(n) = self.with(|m| m.notice().map(|n| n.text.clone())) {
            return Err(format!(
                "step `end session`: unexpected notice {n:?}. {}",
                self.history()
            ));
        }
        Ok(())
    }

    pub async fn shutdown(self) {
        let _ = self.tx.send(NetCmd::Shutdown.into());
        let _ = self.task.await;
    }
}

/// One audience member: plain REST calls, as the phone web page does.
pub struct Audience {
    http: reqwest::Client,
    rest_base: String,
    session_id: String,
    token: String,
}

impl Audience {
    /// `POST /v1/sessions/{id}/audience`.
    pub async fn join(endpoints: &Endpoints, session_id: &str) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| format!("setup: reqwest: {e}"))?;
        let rest_base = format!("{}/v1", endpoints.api.trim_end_matches('/'));
        let resp = http
            .post(format!("{rest_base}/sessions/{session_id}/audience"))
            .send()
            .await
            .map_err(|e| {
                format!(
                    "step `join`: no answer from the API host: {}",
                    e.without_url()
                )
            })?;
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(format!(
                "step `join`: HTTP {status}, problem title {:?}. Look at: POST /v1/sessions/{{id}}/audience",
                title_of(&body)
            ));
        }
        let v: Value = serde_json::from_str(&body)
            .map_err(|e| format!("step `join`: the answer is not JSON ({e})"))?;
        let token = v["accessToken"]["token"]
            .as_str()
            .ok_or("step `join`: the answer has no accessToken.token")?
            .to_string();
        Ok(Self {
            http,
            rest_base,
            session_id: session_id.to_string(),
            token,
        })
    }

    /// `POST /v1/sessions/{id}/votes`.
    pub async fn vote(&self, emoji: &str) -> Result<(), String> {
        let resp = self
            .http
            .post(format!(
                "{}/sessions/{}/votes",
                self.rest_base, self.session_id
            ))
            .bearer_auth(&self.token)
            .json(&json!({ "vote": emoji }))
            .send()
            .await
            .map_err(|e| {
                format!(
                    "step `vote`: no answer from the API host: {}",
                    e.without_url()
                )
            })?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(format!(
                "step `vote`: HTTP {status}, problem title {:?}. Look at: POST /v1/sessions/{{id}}/votes",
                title_of(&body)
            ));
        }
        Ok(())
    }
}

fn title_of(body: &str) -> Option<String> {
    serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v["title"].as_str().map(str::to_string))
}

/// The whole script: create, wait for the stream, join, 10 votes (4/3/3), wait for the counts, end.
pub async fn scripted_run(endpoints: &Endpoints, step_deadline: Duration) -> Result<(), String> {
    let host = Host::start(endpoints, step_deadline)?;
    let result = async {
        let id = host.create_and_connect().await?;
        let audience = Audience::join(endpoints, &id).await?;
        for (emoji, n) in EMOJI.iter().zip(VOTES) {
            for _ in 0..n {
                audience.vote(emoji).await?;
            }
        }
        host.wait_counts(&VOTES).await?;
        host.end().await
    }
    .await;
    host.shutdown().await;
    result
}
