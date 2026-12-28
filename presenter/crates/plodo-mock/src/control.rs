//! Fault state, request log and the control API (`/__stub/*` over HTTP, and [`Control`] in Rust).
//!
//! `/__stub/*` does not exist on the real server: client code must never call it outside tests.

use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::body::{Body, to_bytes};
use axum::extract::{Path, Request, State as AxState};
use axum::http::{Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::handlers;
use crate::state::{State, StreamEvent};

type S = Arc<State>;

/// The REST routes a fault can be aimed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestRoute {
    /// `POST /v1/sessions`
    Create,
    /// `DELETE /v1/sessions/{id}`
    Delete,
    /// `DELETE /v1/sessions/{id}/install`
    Install,
    /// `POST /v1/sessions/{id}/audience`
    Join,
    /// `POST /v1/sessions/{id}/votes`
    Vote,
    /// `GET /v1/app/latest`
    App,
    /// `POST /v1/app/events`
    Events,
}

impl FromStr for RestRoute {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, String> {
        Ok(match s {
            "create" => Self::Create,
            "delete" => Self::Delete,
            "install" => Self::Install,
            "join" => Self::Join,
            "vote" => Self::Vote,
            "app" => Self::App,
            "events" => Self::Events,
            o => {
                return Err(format!(
                    "unknown route '{o}' (create|delete|install|join|vote|app|events)"
                ));
            }
        })
    }
}

impl RestRoute {
    fn of(method: &Method, path: &str) -> Option<Self> {
        let seg: Vec<&str> = path.trim_matches('/').split('/').collect();
        match (method.as_str(), seg.as_slice()) {
            ("POST", ["v1", "sessions"]) => Some(Self::Create),
            ("DELETE", ["v1", "sessions", _]) => Some(Self::Delete),
            ("DELETE", ["v1", "sessions", _, "install"]) => Some(Self::Install),
            ("POST", ["v1", "sessions", _, "audience"]) => Some(Self::Join),
            ("POST", ["v1", "sessions", _, "votes"]) => Some(Self::Vote),
            ("GET", ["v1", "app", _]) => Some(Self::App),
            ("POST", ["v1", "app", "events"]) => Some(Self::Events),
            _ => None,
        }
    }
}

/// What a forced REST response carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestBody {
    /// `application/problem+json` as the real error handler writes it.
    Problem,
    /// Status only.
    Empty,
    /// The handler runs and its normal body is sent under the forced status (e.g. 201).
    Normal,
}

/// A forced REST response. `status: None` with a delay only slows the response down.
#[derive(Clone, Debug)]
pub struct RestFault {
    pub status: Option<u16>,
    pub body: RestBody,
    pub delay: Duration,
}

impl RestFault {
    pub fn problem(status: u16) -> Self {
        Self {
            status: Some(status),
            body: RestBody::Problem,
            delay: Duration::ZERO,
        }
    }
    pub fn empty(status: u16) -> Self {
        Self {
            status: Some(status),
            body: RestBody::Empty,
            delay: Duration::ZERO,
        }
    }
    /// The normal body under another status, e.g. create answered with 201.
    pub fn normal_with_status(status: u16) -> Self {
        Self {
            status: Some(status),
            body: RestBody::Normal,
            delay: Duration::ZERO,
        }
    }
    pub fn delay(delay: Duration) -> Self {
        Self {
            status: None,
            body: RestBody::Normal,
            delay,
        }
    }
    pub fn with_delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }
}

/// How a stream connect misbehaves.
#[derive(Clone, Debug)]
pub enum ConnectFault {
    /// Answer this status (401 with `WWW-Authenticate: Bearer`, others empty).
    Status(u16),
    /// Answer 200 with this content type (not `text/event-stream`) and a short body.
    ContentType(String),
}

#[derive(Default)]
pub struct Faults {
    rest: Vec<(RestRoute, u32, RestFault)>,
    connect: Vec<(u32, ConnectFault)>,
    /// `None`: as configured; `Some(None)`: forced off at run time.
    pub keepalive: Option<Option<(Duration, String)>>,
    pub token_lifetime: Option<u64>,
}

impl Faults {
    fn take_rest(&mut self, route: RestRoute) -> Option<RestFault> {
        let i = self
            .rest
            .iter()
            .position(|(r, n, _)| *r == route && *n > 0)?;
        let fault = self.rest[i].2.clone();
        self.rest[i].1 -= 1;
        if self.rest[i].1 == 0 {
            self.rest.remove(i);
        }
        Some(fault)
    }
    pub fn take_connect(&mut self) -> Option<ConnectFault> {
        let first = self.connect.first_mut()?;
        let fault = first.1.clone();
        first.0 -= 1;
        if first.0 == 0 {
            self.connect.remove(0);
        }
        Some(fault)
    }
}

/// One request the server received.
#[derive(Clone, Debug)]
pub struct LoggedRequest {
    /// `"rest"` or `"stream"` (the second listener).
    pub listener: &'static str,
    pub method: String,
    pub path: String,
    pub query: Option<String>,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl LoggedRequest {
    /// Value of the first header with this name (case-insensitive).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
    fn to_json(&self) -> Value {
        json!({
            "listener": self.listener,
            "method": self.method,
            "path": self.path,
            "query": self.query,
            "headers": self.headers.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "body_base64": STANDARD.encode(&self.body),
        })
    }
}

/// Typed control handle (`MockHandle::control()`), the same state the `/__stub/` HTTP API drives.
#[derive(Clone)]
pub struct Control(pub(crate) S);

impl Control {
    /// The next `count` responses of `route` are forced.
    pub fn fail_rest(&self, route: RestRoute, count: u32, fault: RestFault) {
        if count > 0 {
            self.0
                .faults
                .lock()
                .unwrap()
                .rest
                .push((route, count, fault));
        }
    }
    /// The next `count` stream connects misbehave.
    pub fn fail_stream_connect(&self, count: u32, fault: ConnectFault) {
        if count > 0 {
            self.0.faults.lock().unwrap().connect.push((count, fault));
        }
    }
    fn to_streams(&self, session: &str, ev: StreamEvent) {
        let _ = self.0.group(session).send(ev);
    }
    /// Ends the open streams of a session cleanly (final chunk).
    pub fn close_streams(&self, session: &str) {
        self.to_streams(session, StreamEvent::Close);
    }
    /// Aborts the open streams of a session without the final chunk.
    pub fn cut_streams(&self, session: &str) {
        self.to_streams(session, StreamEvent::Cut);
    }
    /// Sends `bytes` as they are, split before each offset in `split_at`, with `pause` between chunks.
    pub fn send_raw(&self, session: &str, bytes: &[u8], split_at: &[usize], pause: Duration) {
        let mut cuts: Vec<usize> = split_at
            .iter()
            .copied()
            .filter(|&o| o > 0 && o < bytes.len())
            .collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut chunks = Vec::new();
        let mut from = 0;
        for c in cuts.into_iter().chain([bytes.len()]) {
            chunks.push(bytes[from..c].to_vec());
            from = c;
        }
        self.to_streams(session, StreamEvent::Raw(chunks, pause));
    }
    /// Sends a comment line (`: text`) to the open streams of a session.
    pub fn send_comment(&self, session: &str, text: &str) {
        self.to_streams(session, StreamEvent::Comment(text.to_string()));
    }
    /// Keep-alive for streams opened from now on; `None` switches it off.
    pub fn set_keepalive(&self, interval: Option<Duration>, text: Option<&str>) {
        let text = text.unwrap_or(&self.0.config.keepalive_text).to_string();
        self.0.faults.lock().unwrap().keepalive = Some(interval.map(|i| (i, text)));
    }
    /// Real lifetime of tokens issued from now on; `Some(0)` gives tokens that are already expired.
    pub fn set_token_lifetime(&self, secs: Option<u64>) {
        self.0.faults.lock().unwrap().token_lifetime = secs;
    }
    pub fn request_log(&self) -> Vec<LoggedRequest> {
        self.0.log.lock().unwrap().clone()
    }
    pub fn clear_log(&self) {
        self.0.log.lock().unwrap().clear();
    }
    /// All faults off, request log cleared. Open streams stay open.
    pub fn reset(&self) {
        *self.0.faults.lock().unwrap() = Faults::default();
        self.clear_log();
    }
}

/// Logs every request (except `/__stub/`) and applies forced REST responses (REST listener only).
pub async fn middleware(
    AxState((s, listener)): AxState<(S, &'static str)>,
    req: Request,
    next: Next,
) -> Response {
    if req.uri().path().starts_with("/__stub/") {
        return next.run(req).await;
    }
    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, 4 << 20).await.unwrap_or_default();
    s.log.lock().unwrap().push(LoggedRequest {
        listener,
        method: parts.method.to_string(),
        path: parts.uri.path().to_string(),
        query: parts.uri.query().map(str::to_string),
        headers: parts
            .headers
            .iter()
            .map(|(k, v)| {
                (
                    k.to_string(),
                    String::from_utf8_lossy(v.as_bytes()).into_owned(),
                )
            })
            .collect(),
        body: bytes.to_vec(),
    });
    let fault = if listener == "rest" {
        RestRoute::of(&parts.method, parts.uri.path())
            .and_then(|r| s.faults.lock().unwrap().take_rest(r))
    } else {
        None
    };
    let req = Request::from_parts(parts, Body::from(bytes));
    let Some(fault) = fault else {
        return next.run(req).await;
    };
    if !fault.delay.is_zero() {
        tokio::time::sleep(fault.delay).await;
    }
    let Some(code) = fault.status else {
        return next.run(req).await;
    };
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    match fault.body {
        RestBody::Problem => handlers::problem(
            &s,
            status,
            "Forced by the plodo-mock control API.",
            "A fault was set through /__stub/.".into(),
        ),
        RestBody::Empty => status.into_response(),
        RestBody::Normal => {
            let mut r = next.run(req).await;
            *r.status_mut() = status;
            r
        }
    }
}

// ---- HTTP form -------------------------------------------------------------------------------

fn bad(msg: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": msg.into() })),
    )
        .into_response()
}

fn ok() -> Response {
    Json(json!({ "ok": true })).into_response()
}

fn one() -> u32 {
    1
}

#[derive(Deserialize)]
pub struct RestFaultReq {
    route: String,
    #[serde(default = "one")]
    count: u32,
    status: Option<u16>,
    /// `problem` (default), `empty` or `normal`.
    body: Option<String>,
    #[serde(default)]
    delay_ms: u64,
}

pub async fn rest_fault(AxState(s): AxState<S>, Json(r): Json<RestFaultReq>) -> Response {
    let route = match r.route.parse::<RestRoute>() {
        Ok(x) => x,
        Err(e) => return bad(e),
    };
    let body = match r.body.as_deref().unwrap_or("problem") {
        "problem" => RestBody::Problem,
        "empty" => RestBody::Empty,
        "normal" => RestBody::Normal,
        o => return bad(format!("unknown body '{o}' (problem|empty|normal)")),
    };
    let fault = RestFault {
        status: r.status,
        body,
        delay: Duration::from_millis(r.delay_ms),
    };
    Control(s).fail_rest(route, r.count, fault);
    ok()
}

#[derive(Deserialize)]
pub struct ConnectReq {
    #[serde(default = "one")]
    count: u32,
    status: Option<u16>,
    content_type: Option<String>,
}

pub async fn stream_connect_fault(AxState(s): AxState<S>, Json(r): Json<ConnectReq>) -> Response {
    let fault = match (r.status, r.content_type) {
        (Some(st), None) => ConnectFault::Status(st),
        (None, Some(ct)) => ConnectFault::ContentType(ct),
        _ => return bad("give exactly one of status, content_type"),
    };
    Control(s).fail_stream_connect(r.count, fault);
    ok()
}

pub async fn stream_close(AxState(s): AxState<S>, Path(id): Path<String>) -> Response {
    Control(s).close_streams(&id);
    ok()
}

pub async fn stream_cut(AxState(s): AxState<S>, Path(id): Path<String>) -> Response {
    Control(s).cut_streams(&id);
    ok()
}

#[derive(Deserialize)]
pub struct RawReq {
    data_base64: String,
    #[serde(default)]
    split_at: Vec<usize>,
    #[serde(default)]
    pause_ms: u64,
}

pub async fn stream_raw(
    AxState(s): AxState<S>,
    Path(id): Path<String>,
    Json(r): Json<RawReq>,
) -> Response {
    let Ok(bytes) = STANDARD.decode(&r.data_base64) else {
        return bad("data_base64 is not base64");
    };
    Control(s).send_raw(&id, &bytes, &r.split_at, Duration::from_millis(r.pause_ms));
    ok()
}

#[derive(Deserialize)]
pub struct CommentReq {
    text: String,
}

pub async fn stream_comment(
    AxState(s): AxState<S>,
    Path(id): Path<String>,
    Json(r): Json<CommentReq>,
) -> Response {
    Control(s).send_comment(&id, &r.text);
    ok()
}

#[derive(Deserialize)]
pub struct KeepaliveReq {
    /// `null` or 0 switches keep-alive off.
    interval_ms: Option<u64>,
    text: Option<String>,
}

pub async fn keepalive(AxState(s): AxState<S>, Json(r): Json<KeepaliveReq>) -> Response {
    let interval = r.interval_ms.filter(|&m| m > 0).map(Duration::from_millis);
    Control(s).set_keepalive(interval, r.text.as_deref());
    ok()
}

#[derive(Deserialize)]
pub struct TokenReq {
    /// `null` restores the configured lifetime.
    secs: Option<u64>,
}

pub async fn token_lifetime(AxState(s): AxState<S>, Json(r): Json<TokenReq>) -> Response {
    Control(s).set_token_lifetime(r.secs);
    ok()
}

pub async fn log_get(AxState(s): AxState<S>) -> Response {
    Json(Value::Array(
        Control(s)
            .request_log()
            .iter()
            .map(LoggedRequest::to_json)
            .collect(),
    ))
    .into_response()
}

pub async fn log_clear(AxState(s): AxState<S>) -> Response {
    Control(s).clear_log();
    ok()
}

pub async fn reset(AxState(s): AxState<S>) -> Response {
    Control(s).reset();
    ok()
}
