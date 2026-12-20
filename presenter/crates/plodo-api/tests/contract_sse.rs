//! Contract tests of the SSE stream client against plodo-mock (127.0.0.1 only).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use plodo_api::config::Endpoints;
use plodo_api::rest::{CreatedSession, RestClient, Token};
use plodo_api::stream::{
    ConnectError, EventStream, StreamClient, StreamEnd, StreamEvent, StreamSettings,
};
use plodo_core::machine::{Event, NOTICE_TERMINATED, Phase, SessionMachine, StreamState, step};
use plodo_mock::{Config, ConnectFault, MockHandle, StreamAuth, start};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const HEART: &str = "\u{2764}\u{FE0F}";
const THUMB: &str = "👍";
const APP_VERSION: &str = "2.0.0-test";
const WAIT: Duration = Duration::from_secs(2);

fn endpoints(m: &MockHandle) -> Endpoints {
    Endpoints {
        api: m.api_url(),
        stream: m.stream_url(),
    }
}

fn rest(m: &MockHandle) -> RestClient {
    RestClient::new(&endpoints(m), APP_VERSION, Duration::from_secs(5)).unwrap()
}

fn stream_client(m: &MockHandle, settings: StreamSettings) -> StreamClient {
    StreamClient::new(&endpoints(m), APP_VERSION, settings).unwrap()
}

fn opts() -> Vec<String> {
    [HEART, THUMB, "😀"].iter().map(|s| s.to_string()).collect()
}

async fn mock_with(config: Config) -> (MockHandle, CreatedSession) {
    let m = start(config).await.unwrap();
    let s = rest(&m).create_session(&opts()).await.unwrap();
    (m, s)
}

async fn mock() -> (MockHandle, CreatedSession) {
    mock_with(Config::default()).await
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

/// `next()` within 2 s of real time.
async fn next(es: &mut EventStream) -> Result<StreamEvent, StreamEnd> {
    tokio::time::timeout(WAIT, es.next())
        .await
        .expect("no event within 2 s")
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

#[tokio::test]
async fn b10_connected_after_200_event_stream() {
    let (m, s) = mock().await;
    let sc = stream_client(&m, StreamSettings::default());
    // a good connect is open: an event written afterwards arrives
    let mut es = sc.connect(&s.token).await.unwrap();
    m.control().send_raw(
        &s.session_id,
        b"event: vote\ndata: x\n\n",
        &[],
        Duration::ZERO,
    );
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote("x".into())));

    // 200 with another content type is not open
    m.control()
        .fail_stream_connect(1, ConnectFault::ContentType("text/html".into()));
    let err = sc.connect(&s.token).await.unwrap_err();
    assert_eq!(
        err,
        ConnectError::WrongContentType(Some("text/html".into()))
    );

    // 401 and 503 are failed connects with their status
    m.control()
        .fail_stream_connect(1, ConnectFault::Status(401));
    let err = sc.connect(&s.token).await.unwrap_err();
    assert_eq!(err.status(), Some(401));
    assert!(err.is_auth_failure());
    m.control()
        .fail_stream_connect(1, ConnectFault::Status(503));
    let err = sc.connect(&s.token).await.unwrap_err();
    assert_eq!(err.status(), Some(503));
    assert!(!err.is_auth_failure());

    // nothing reachable: a transport failure, told apart from the others
    let dead = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}/session-stream", l.local_addr().unwrap())
    };
    let e = Endpoints {
        api: m.api_url(),
        stream: dead,
    };
    let err = StreamClient::new(&e, APP_VERSION, StreamSettings::default())
        .unwrap()
        .connect(&s.token)
        .await
        .unwrap_err();
    assert!(matches!(err, ConnectError::Transport(_)), "{err:?}");
    m.shutdown().await;
}

#[tokio::test]
async fn connect_timeout_is_told_apart() {
    // a listener that accepts and never answers
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/session-stream", l.local_addr().unwrap());
    let hold = tokio::spawn(async move {
        let (s, _) = l.accept().await.unwrap();
        tokio::time::sleep(Duration::from_secs(5)).await;
        drop(s);
    });
    let e = Endpoints {
        api: "http://unused.invalid".into(),
        stream: url,
    };
    let settings = StreamSettings {
        connect_timeout: Duration::from_millis(200),
        read_timeout: None,
    };
    let err = StreamClient::new(&e, APP_VERSION, settings)
        .unwrap()
        .connect(&Token::new("a.b.c"))
        .await
        .unwrap_err();
    assert_eq!(err, ConnectError::ConnectTimeout);
    hold.abort();
}

#[tokio::test]
async fn b13_query_auth_never_sent() {
    let (m, s) = mock_with(Config {
        stream_auth: StreamAuth::HeaderOnly,
        ..Config::default()
    })
    .await;
    m.control().clear_log();
    let mut es = stream_client(&m, StreamSettings::default())
        .connect(&s.token)
        .await
        .expect("header auth works against a header-only mock");
    cast(&m, &s.session_id, THUMB).await;
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote(THUMB.into())));

    let log = m.control().request_log();
    let req = log
        .iter()
        .find(|r| r.path == "/session-stream")
        .expect("stream request logged");
    assert_eq!(req.method, "GET");
    assert_eq!(req.query, None, "query string must be empty");
    assert_eq!(
        req.header("authorization"),
        Some(format!("Bearer {}", s.token.expose()).as_str())
    );
    assert_eq!(req.header("x-app-version"), Some(APP_VERSION));
    assert_eq!(req.header("accept"), Some("text/event-stream"));
    assert_eq!(req.header("last-event-id"), None);
    assert!(
        log.iter().all(|r| r.query.is_none()),
        "no request carries a query string"
    );
    m.shutdown().await;
}

#[tokio::test]
async fn b14_terminate_before_delete_response() {
    let (m, s) = mock().await;
    let mut machine = SessionMachine::new();
    step(&mut machine, Event::UserCreate { emoji_ids: opts() });
    step(
        &mut machine,
        Event::CreateOk {
            session_id: s.session_id.clone(),
            token: s.token.expose().to_string(),
        },
    );
    step(&mut machine, Event::StreamOpened);
    assert_eq!(machine.phase(), Phase::Active);

    let mut es = stream_client(&m, StreamSettings::default())
        .connect(&s.token)
        .await
        .unwrap();
    step(&mut machine, Event::UserEnd { now: unix_now() });
    assert_eq!(machine.phase(), Phase::Ending);

    // The presenter's End: DELETE in flight while the stream is read. Record who finishes first.
    let seq = AtomicUsize::new(0);
    let rc = rest(&m);
    let (terminate_at, end_at) = tokio::join!(
        async {
            let ev = next(&mut es).await;
            assert_eq!(ev, Ok(StreamEvent::Terminate));
            seq.fetch_add(1, Ordering::SeqCst)
        },
        async {
            let out = rc.end_session(&s.session_id, &s.token).await.unwrap();
            assert_eq!(out, plodo_api::rest::EndOutcome::Ended);
            seq.fetch_add(1, Ordering::SeqCst)
        }
    );
    assert!(
        terminate_at < end_at,
        "terminate must arrive before the DELETE response"
    );

    // in the order observed
    step(&mut machine, Event::Terminate);
    step(&mut machine, Event::EndOk);
    assert_eq!(machine.phase(), Phase::NoSession);
    assert!(machine.notice().is_none(), "own End is silent");

    // A terminate with no End in flight gives the notice.
    let b = rest(&m).create_session(&opts()).await.unwrap();
    let mut machine = SessionMachine::new();
    step(&mut machine, Event::UserCreate { emoji_ids: opts() });
    step(
        &mut machine,
        Event::CreateOk {
            session_id: b.session_id.clone(),
            token: b.token.expose().to_string(),
        },
    );
    step(&mut machine, Event::StreamOpened);
    let mut es = stream_client(&m, StreamSettings::default())
        .connect(&b.token)
        .await
        .unwrap();
    m.control().send_raw(
        &b.session_id,
        b"event: terminate\ndata:\n\n",
        &[],
        Duration::ZERO,
    );
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Terminate));
    step(&mut machine, Event::Terminate);
    assert_eq!(machine.phase(), Phase::NoSession);
    assert_eq!(machine.stream(), StreamState::Idle);
    assert_eq!(machine.notice().unwrap().text, NOTICE_TERMINATED);
    m.shutdown().await;
}

#[tokio::test]
async fn sse_votes_in_order() {
    let (m, s) = mock().await;
    let mut es = stream_client(&m, StreamSettings::default())
        .connect(&s.token)
        .await
        .unwrap();
    let sent: Vec<&str> = (0..10)
        .map(|i| match i % 3 {
            0 => HEART,
            1 => THUMB,
            _ => "😀",
        })
        .collect();
    for e in &sent {
        cast(&m, &s.session_id, e).await;
    }
    for e in &sent {
        assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote((*e).to_string())));
    }
    // U+FE0F is kept byte for byte
    cast(&m, &s.session_id, HEART).await;
    match next(&mut es).await {
        Ok(StreamEvent::Vote(v)) => assert_eq!(v.as_bytes(), HEART.as_bytes()),
        o => panic!("{o:?}"),
    }
    m.shutdown().await;
}

#[tokio::test]
async fn sse_split_mid_codepoint() {
    let (m, s) = mock().await;
    let mut es = stream_client(&m, StreamSettings::default())
        .connect(&s.token)
        .await
        .unwrap();
    let raw = format!("event: vote\ndata: {HEART}\n\nevent: vote\ndata: {THUMB}\n\n");
    // offsets 14 and 15 are inside the 3-byte heart (bytes 13..16); 29 is inside the 4-byte thumb
    let heart_start = "event: vote\ndata: ".len();
    m.control().send_raw(
        &s.session_id,
        raw.as_bytes(),
        &[
            heart_start + 1,
            heart_start + 2,
            raw.len() - 4,
            raw.len() - 2,
        ],
        Duration::from_millis(20),
    );
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote(HEART.into())));
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote(THUMB.into())));
    m.shutdown().await;
}

#[tokio::test]
async fn sse_comments_and_keepalive_ignored() {
    let (m, s) = mock().await;
    m.control()
        .set_keepalive(Some(Duration::from_millis(30)), Some("keep-alive"));
    let mut es = stream_client(&m, StreamSettings::default())
        .connect(&s.token)
        .await
        .unwrap();
    m.control().send_comment(&s.session_id, "hello");
    tokio::time::sleep(Duration::from_millis(150)).await; // several keep-alives pass
    cast(&m, &s.session_id, THUMB).await;
    // the first thing the caller sees is the vote
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote(THUMB.into())));
    m.shutdown().await;
}

#[tokio::test]
async fn sse_unknown_event_is_other() {
    let (m, s) = mock().await;
    let mut es = stream_client(&m, StreamSettings::default())
        .connect(&s.token)
        .await
        .unwrap();
    m.control().send_raw(
        &s.session_id,
        b"event: audienceJoined\ndata: 5\n\nevent: vote\ndata: x\n\n",
        &[],
        Duration::ZERO,
    );
    assert_eq!(
        next(&mut es).await,
        Ok(StreamEvent::Other("audienceJoined".into()))
    );
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote("x".into())));
    m.shutdown().await;
}

#[tokio::test]
async fn sse_server_close_and_cut() {
    let (m, s) = mock().await;
    let sc = stream_client(&m, StreamSettings::default());

    let mut es = sc.connect(&s.token).await.unwrap();
    m.control().close_streams(&s.session_id);
    let t = std::time::Instant::now();
    assert_eq!(next(&mut es).await, Err(StreamEnd::ClosedByServer));
    assert!(t.elapsed() < Duration::from_secs(1));
    // after the end, the same end again
    assert_eq!(next(&mut es).await, Err(StreamEnd::ClosedByServer));

    let mut es = sc.connect(&s.token).await.unwrap();
    m.control().cut_streams(&s.session_id);
    let t = std::time::Instant::now();
    let end = next(&mut es).await;
    assert!(matches!(end, Err(StreamEnd::Broken(_))), "{end:?}");
    assert!(t.elapsed() < Duration::from_secs(1));
    m.shutdown().await;
}

#[tokio::test]
async fn sse_read_timeout() {
    let (m, s) = mock().await;
    // on: silence ends the stream with the timeout reason
    let on = stream_client(
        &m,
        StreamSettings {
            read_timeout: Some(Duration::from_millis(300)),
            ..StreamSettings::default()
        },
    );
    let mut es = on.connect(&s.token).await.unwrap();
    let t = std::time::Instant::now();
    assert_eq!(next(&mut es).await, Err(StreamEnd::ReadTimeout));
    assert!(t.elapsed() >= Duration::from_millis(250));

    // on, but bytes (a comment) keep arriving: no timeout, the vote comes through
    let mut es = on.connect(&s.token).await.unwrap();
    for _ in 0..3 {
        tokio::time::sleep(Duration::from_millis(150)).await;
        m.control().send_comment(&s.session_id, "ka");
    }
    cast(&m, &s.session_id, THUMB).await;
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote(THUMB.into())));

    // off (the default): the same silence does not end the stream
    let off = stream_client(&m, StreamSettings::default());
    let mut es = off.connect(&s.token).await.unwrap();
    let quiet = tokio::time::timeout(Duration::from_millis(700), es.next()).await;
    assert!(quiet.is_err(), "silence must not end the stream: {quiet:?}");
    m.shutdown().await;
}

#[tokio::test]
async fn sse_expired_token_is_401() {
    let (m, _) = mock().await;
    m.control().set_token_lifetime(Some(0));
    let expired = rest(&m).create_session(&opts()).await.unwrap();
    let err = stream_client(&m, StreamSettings::default())
        .connect(&expired.token)
        .await
        .unwrap_err();
    assert_eq!(err.status(), Some(401), "{err:?}");
    assert!(err.is_auth_failure());
    m.shutdown().await;
}

#[tokio::test]
async fn sse_two_listeners() {
    let (m, s) = mock_with(Config {
        stream_port: Some(0),
        ..Config::default()
    })
    .await;
    assert_ne!(
        m.api_url(),
        m.stream_url().trim_end_matches("/session-stream")
    );
    let sc = stream_client(&m, StreamSettings::default());
    let mut es = sc.connect(&s.token).await.unwrap();
    cast(&m, &s.session_id, THUMB).await;
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote(THUMB.into())));
    let log = m.control().request_log();
    let req = log.iter().find(|r| r.path == "/session-stream").unwrap();
    assert_eq!(req.listener, "stream");

    // the REST listener does not serve the stream, as the real REST host
    let e = Endpoints {
        api: m.api_url(),
        stream: format!("{}/session-stream", m.api_url()),
    };
    let err = StreamClient::new(&e, APP_VERSION, StreamSettings::default())
        .unwrap()
        .connect(&s.token)
        .await
        .unwrap_err();
    assert_eq!(err.status(), Some(404), "{err:?}");
    m.shutdown().await;
}

/// A hand-made server: answers the stream request, then reports whether the client closed the connection.
#[tokio::test]
async fn sse_drop_closes_connection() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/session-stream", l.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut sock, _) = l.accept().await.unwrap();
        let mut buf = [0u8; 4096];
        let mut got = Vec::new();
        while !got.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = sock.read(&mut buf).await.unwrap();
            assert!(n > 0);
            got.extend_from_slice(&buf[..n]);
        }
        sock.write_all(
            b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n",
        )
        .await
        .unwrap();
        let first = b"event: vote\ndata: x\n\n";
        sock.write_all(format!("{:x}\r\n", first.len()).as_bytes())
            .await
            .unwrap();
        sock.write_all(first).await.unwrap();
        sock.write_all(b"\r\n").await.unwrap();
        // wait for the client to hang up: a read returns 0 or an error
        let closed = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                match sock.read(&mut buf).await {
                    Ok(0) | Err(_) => return,
                    Ok(_) => {}
                }
            }
        })
        .await;
        closed.is_ok()
    });
    let e = Endpoints {
        api: "http://unused.invalid".into(),
        stream: url,
    };
    let mut es = StreamClient::new(&e, APP_VERSION, StreamSettings::default())
        .unwrap()
        .connect(&Token::new("a.b.c"))
        .await
        .unwrap();
    assert_eq!(next(&mut es).await, Ok(StreamEvent::Vote("x".into())));
    drop(es);
    assert!(
        server.await.unwrap(),
        "the server must see the connection close after the drop"
    );
}

#[tokio::test]
async fn fixture_replays() {
    let bytes = include_bytes!("fixtures/session-stream.sse");
    let expected = vec![StreamEvent::Vote(HEART.into()), StreamEvent::Terminate];

    // through the parser alone: whole, and one byte at a time
    let (events, end) = EventStream::replay([bytes.to_vec()]).await;
    assert_eq!(events, expected);
    assert_eq!(end, StreamEnd::ClosedByServer);
    let (events, _) = EventStream::replay(bytes.chunks(1).map(<[u8]>::to_vec)).await;
    assert_eq!(events, expected);

    // the same bytes served by the mock: the same events
    let (m, s) = mock().await;
    let mut es = stream_client(&m, StreamSettings::default())
        .connect(&s.token)
        .await
        .unwrap();
    m.control()
        .send_raw(&s.session_id, bytes, &[], Duration::ZERO);
    let mut served = Vec::new();
    for _ in 0..expected.len() {
        served.push(next(&mut es).await.unwrap());
    }
    assert_eq!(served, expected);
    m.shutdown().await;
}

#[tokio::test]
async fn sse_token_not_in_debug() {
    let (m, s) = mock().await;
    let secret = s.token.expose().to_string();
    let sc = stream_client(&m, StreamSettings::default());
    let es = sc.connect(&s.token).await.unwrap();
    let mut texts = vec![
        format!("{:?}", s.token),
        format!("{sc:?}"),
        format!("{es:?}"),
        format!("{:#?}", StreamSettings::default()),
    ];
    for c in [
        ConnectFault::Status(401),
        ConnectFault::Status(503),
        ConnectFault::ContentType("text/html".into()),
    ] {
        m.control().fail_stream_connect(1, c);
        let err = sc.connect(&s.token).await.unwrap_err();
        texts.push(format!("{err:?}"));
        texts.push(err.to_string());
        texts.push(err.user_message());
    }
    // a transport failure
    let e = Endpoints {
        api: m.api_url(),
        stream: "http://127.0.0.1:1/session-stream".into(),
    };
    let err = StreamClient::new(&e, APP_VERSION, StreamSettings::default())
        .unwrap()
        .connect(&s.token)
        .await
        .unwrap_err();
    texts.push(format!("{err:?}"));
    texts.push(err.to_string());
    for t in &texts {
        assert!(!t.contains(&secret), "token leaked in: {t}");
        let payload = secret.split('.').nth(1).unwrap();
        assert!(!t.contains(payload), "token payload leaked in: {t}");
    }
    m.shutdown().await;
}
