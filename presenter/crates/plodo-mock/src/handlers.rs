use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{Path, State as AxState};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::stream;
use serde_json::{Value, json};
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};

use crate::auth::{self, Claims, Role};
use crate::control::ConnectFault;
use crate::state::{Session, State, StreamEvent};

type S = Arc<State>;

const ALPHABET: &[u8] = b"123456789ABCDEFGHIJKLMNPQRSTUVWXYZ";

fn empty(status: StatusCode) -> Response {
    status.into_response()
}

fn unauthorized() -> Response {
    let mut r = empty(StatusCode::UNAUTHORIZED);
    r.headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    r
}

fn json_response(status: StatusCode, content_type: &'static str, body: Value) -> Response {
    let mut r = (status, body.to_string()).into_response();
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    r
}

fn trace_id(s: &State) -> String {
    let n = s.trace_counter.fetch_add(1, Ordering::Relaxed) + 1;
    format!("0HMOCK{:08X}:{n:08X}", std::process::id())
}

pub(crate) fn problem(s: &State, status: StatusCode, title: &str, detail: String) -> Response {
    json_response(
        status,
        "application/problem+json",
        json!({
            "type": null,
            "title": title,
            "status": status.as_u16(),
            "detail": detail,
            "instance": trace_id(s),
        }),
    )
}

fn not_authorized_for_session(s: &State, session_id: &str) -> Response {
    problem(
        s,
        StatusCode::UNAUTHORIZED,
        "You do not have permission for this session.",
        format!("You do not have permission for session '{session_id}'."),
    )
}

fn validation_problem(s: &State, field: &str, message: &str) -> Response {
    json_response(
        StatusCode::BAD_REQUEST,
        "application/problem+json",
        json!({
            "type": "https://tools.ietf.org/html/rfc9110#section-15.5.1",
            "title": "One or more validation errors occurred.",
            "status": 400,
            "errors": { field: [message] },
            "traceId": format!("00-{}-01", trace_id(s)),
        }),
    )
}

/// `^[^\u0000-\u007F]+$`: non-empty, every character non-ASCII.
fn all_non_ascii(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| !c.is_ascii())
}

fn bearer_from_headers(headers: &HeaderMap) -> Option<String> {
    let v = headers.get(header::AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = v.split_once(' ')?;
    scheme
        .eq_ignore_ascii_case("bearer")
        .then(|| token.trim().to_string())
}

fn authenticate(s: &State, headers: &HeaderMap) -> Result<Claims, Response> {
    let token = bearer_from_headers(headers).ok_or_else(unauthorized)?;
    auth::verify(&s.secret, &token).ok_or_else(unauthorized)
}

pub(crate) fn random_bytes(n: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(n + 16);
    while out.len() < n {
        out.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    out.truncate(n);
    out
}

fn new_session_id() -> String {
    let mut chars = Vec::with_capacity(6);
    while chars.len() < 6 {
        for b in random_bytes(16) {
            // Rejection sampling: 238 = 34 * 7, so no modulo bias.
            if b < 238 && chars.len() < 6 {
                chars.push(ALPHABET[(b % 34) as usize] as char);
            }
        }
    }
    format!(
        "{}-{}",
        chars[..3].iter().collect::<String>(),
        chars[3..].iter().collect::<String>()
    )
}

fn token_response(s: &State, session_id: &str, user_id: &str, role: Role) -> Value {
    let lifetime = s
        .faults
        .lock()
        .unwrap()
        .token_lifetime
        .unwrap_or(s.config.token_lifetime_secs);
    let token = auth::issue(&s.secret, lifetime, session_id, user_id, role);
    json!({ "token": token, "type": "Bearer", "expires": s.config.token_lifetime_secs })
}

/// Usage events: taken as they are (the request log has them).
pub async fn app_events() -> Response {
    empty(StatusCode::NO_CONTENT)
}

pub async fn create_session(AxState(s): AxState<S>, body: Bytes) -> Response {
    const MSG: &str = "The field VotingOptions is invalid.";
    let parsed: Option<Value> = serde_json::from_slice(&body).ok();
    let options: Option<Vec<String>> = parsed
        .as_ref()
        .and_then(|v| v.get("votingOptions"))
        .and_then(Value::as_array)
        .and_then(|a| a.iter().map(|x| x.as_str().map(str::to_string)).collect());
    let Some(options) = options else {
        return validation_problem(&s, "votingOptions", MSG);
    };
    if !options.iter().all(|o| all_non_ascii(o)) {
        return validation_problem(&s, "votingOptions", MSG);
    }
    let options: Vec<String> = options.iter().map(|o| o.to_lowercase()).collect();

    let host_id = uuid::Uuid::new_v4().to_string();
    let session_id = {
        let mut sessions = s.sessions.lock().unwrap();
        let id = loop {
            let id = new_session_id();
            if !sessions.contains_key(&id) {
                break id;
            }
        };
        sessions.insert(
            id.clone(),
            Session {
                options,
                audience: Default::default(),
            },
        );
        id
    };
    let access_token = token_response(&s, &session_id, &host_id, Role::Host);
    json_response(
        StatusCode::OK,
        "application/json",
        json!({ "sessionId": session_id, "userId": host_id, "accessToken": access_token }),
    )
}

/// Nothing, or the refusal, when the request does not come from the session's presenter.
fn refuse_all_but_the_host(s: &State, headers: &HeaderMap, session_id: &str) -> Option<Response> {
    let claims = match authenticate(s, headers) {
        Ok(c) => c,
        Err(r) => return Some(r),
    };
    if claims.role != Role::Host {
        return Some(empty(StatusCode::FORBIDDEN));
    }
    (claims.session_id != session_id).then(|| not_authorized_for_session(s, session_id))
}

/// The mock keeps no install ID (the request log has it), so there is nothing to remove.
pub async fn unlink_install(
    AxState(s): AxState<S>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    refuse_all_but_the_host(&s, &headers, &session_id)
        .unwrap_or_else(|| empty(StatusCode::NO_CONTENT))
}

pub async fn delete_session(
    AxState(s): AxState<S>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Some(refused) = refuse_all_but_the_host(&s, &headers, &session_id) {
        return refused;
    }
    // The real server sends `terminate` first, then deletes, then answers.
    let tx = s.group(&session_id);
    let receivers = tx.receiver_count();
    let _ = tx.send(StreamEvent::Terminate);
    if receivers > 0 {
        // Let the stream tasks write the event to their sockets before we answer.
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    s.sessions.lock().unwrap().remove(&session_id);
    empty(StatusCode::OK)
}

pub async fn join_session(AxState(s): AxState<S>, Path(session_id): Path<String>) -> Response {
    let options = {
        let sessions = s.sessions.lock().unwrap();
        sessions.get(&session_id).map(|x| x.options.clone())
    };
    let Some(options) = options else {
        return problem(
            &s,
            StatusCode::NOT_FOUND,
            "Session could not be found.",
            format!("The session '{session_id}' does not exist."),
        );
    };
    let audience_id = uuid::Uuid::new_v4().to_string();
    if let Some(sess) = s.sessions.lock().unwrap().get_mut(&session_id) {
        sess.audience.insert(audience_id.clone());
    }
    let access_token = token_response(&s, &session_id, &audience_id, Role::Audience);
    json_response(
        StatusCode::OK,
        "application/json",
        json!({ "votingOptions": options, "userId": audience_id, "accessToken": access_token }),
    )
}

pub async fn cast_vote(
    AxState(s): AxState<S>,
    Path(session_id): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let claims = match authenticate(&s, &headers) {
        Ok(c) => c,
        Err(r) => return r,
    };
    if claims.role != Role::Audience {
        return empty(StatusCode::FORBIDDEN);
    }
    let vote = serde_json::from_slice::<Value>(&body)
        .ok()
        .and_then(|v| v.get("vote").and_then(Value::as_str).map(str::to_string));
    let Some(vote) = vote.filter(|v| all_non_ascii(v)) else {
        return validation_problem(&s, "vote", "The field Vote is invalid.");
    };
    if claims.session_id != session_id {
        return not_authorized_for_session(&s, &session_id);
    }
    let is_member = s
        .sessions
        .lock()
        .unwrap()
        .get(&session_id)
        .is_some_and(|x| x.audience.contains(&claims.audience_id));
    if !is_member {
        return not_authorized_for_session(&s, &session_id);
    }
    // Not checked against the session options (mismatch M4).
    let _ = s
        .group(&session_id)
        .send(StreamEvent::Vote(vote.to_lowercase()));
    empty(StatusCode::OK)
}

enum Step {
    Bytes(Bytes),
    Sleep(Duration),
    End,
    Cut,
}

struct StreamState {
    rx: broadcast::Receiver<StreamEvent>,
    sd: watch::Receiver<bool>,
    queue: VecDeque<Step>,
    keepalive: Option<(Duration, String)>,
}

fn steps_of(ev: StreamEvent) -> Vec<Step> {
    match ev {
        StreamEvent::Close => vec![Step::End],
        StreamEvent::Cut => vec![Step::Cut],
        StreamEvent::Raw(chunks, pause) => {
            let n = chunks.len();
            let mut out = Vec::new();
            for (i, c) in chunks.into_iter().enumerate() {
                out.push(Step::Bytes(Bytes::from(c)));
                if i + 1 < n && !pause.is_zero() {
                    out.push(Step::Sleep(pause));
                }
            }
            out
        }
        other => vec![Step::Bytes(Bytes::from(other.to_bytes()))],
    }
}

pub async fn session_stream(AxState(s): AxState<S>, headers: HeaderMap) -> Response {
    let forced = s.faults.lock().unwrap().take_connect();
    match forced {
        Some(ConnectFault::Status(401)) => return unauthorized(),
        // INFERRED: a forced 503 (front end overloaded) carries no body.
        Some(ConnectFault::Status(code)) => {
            return empty(StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_GATEWAY));
        }
        Some(ConnectFault::ContentType(ct)) => {
            let mut r = Response::new(Body::from("not an event stream"));
            if let Ok(v) = HeaderValue::from_str(&ct) {
                r.headers_mut().insert(header::CONTENT_TYPE, v);
            }
            return r;
        }
        None => {}
    }
    let claims = match authenticate(&s, &headers) {
        Ok(c) => c,
        Err(r) => return r,
    };
    let keepalive = s
        .faults
        .lock()
        .unwrap()
        .keepalive
        .clone()
        .unwrap_or_else(|| {
            s.config
                .keepalive
                .map(|i| (i, s.config.keepalive_text.clone()))
        });
    let st = StreamState {
        rx: s.group(&claims.session_id).subscribe(),
        sd: s.shutdown.clone(),
        queue: VecDeque::new(),
        keepalive,
    };
    let body = Body::from_stream(stream::unfold(st, |mut st| async move {
        loop {
            if let Some(step) = st.queue.pop_front() {
                match step {
                    Step::Bytes(b) => return Some((Ok::<_, std::io::Error>(b), st)),
                    Step::Sleep(d) => tokio::time::sleep(d).await,
                    Step::End => return None,
                    Step::Cut => {
                        return Some((Err(std::io::Error::other("cut by control API")), st));
                    }
                }
                continue;
            }
            let ka = async {
                match &st.keepalive {
                    Some((d, _)) => tokio::time::sleep(*d).await,
                    None => std::future::pending().await,
                }
            };
            tokio::select! {
                ev = st.rx.recv() => match ev {
                    Ok(ev) => st.queue.extend(steps_of(ev)),
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return None,
                },
                _ = st.sd.changed() => return None,
                _ = ka => {
                    let text = st.keepalive.as_ref().map(|k| k.1.clone()).unwrap_or_default();
                    st.queue.extend(steps_of(StreamEvent::Comment(text)));
                }
            }
        }
    }));
    let mut r = Response::new(body);
    let h = r.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    h.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static("*"),
    );
    h.insert(
        header::ACCESS_CONTROL_ALLOW_CREDENTIALS,
        HeaderValue::from_static("true"),
    );
    r
}

pub async fn health() -> Response {
    let mut r = (StatusCode::OK, "Healthy").into_response();
    r.headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static("text/plain"));
    r
}

pub async fn app_latest(AxState(s): AxState<S>) -> Response {
    // The real server reads `downloads.json` of the latest GitHub release; the mock answers with the configured values.
    let a = &s.config.app_info;
    json_response(
        StatusCode::OK,
        "application/json",
        json!({
            "version": a.version,
            "windows": { "path": a.windows_path, "releaseDate": a.release_date },
            "macOS": { "path": a.macos_path, "releaseDate": a.release_date },
        }),
    )
}
