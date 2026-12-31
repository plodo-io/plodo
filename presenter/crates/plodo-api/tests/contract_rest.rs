use std::time::Duration;

use plodo_api::config::Endpoints;
use plodo_api::error::ApiError;
use plodo_api::rest::{CreatedSession, EndOutcome, RestClient, Token};
use plodo_core::jwt;
use plodo_mock::{Config, MockHandle, start};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

const HEART: &str = "\u{2764}\u{FE0F}";
const TIMEOUT: Duration = Duration::from_secs(5);

fn client_for(api: String, timeout: Duration) -> RestClient {
    let e = Endpoints {
        api,
        stream: "http://unused.invalid/session-stream".into(),
    };
    RestClient::new(&e, "2.0.0-test", timeout).unwrap()
}

async fn mock_client() -> (MockHandle, RestClient) {
    let m = start(Config::default()).await.unwrap();
    let c = client_for(m.api_url(), TIMEOUT);
    (m, c)
}

fn opts(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

// ---- canned-response listener -------------------------------------------------------------------

/// Answers the first request with `reply` and returns the raw request bytes it received.
async fn canned(reply: &'static [u8]) -> (String, JoinHandle<Vec<u8>>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let h = tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            let n = s.read(&mut chunk).await.unwrap();
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                let head = String::from_utf8_lossy(&buf[..end]).to_ascii_lowercase();
                let len = head
                    .lines()
                    .find_map(|l| l.strip_prefix("content-length:"))
                    .map(|v| v.trim().parse::<usize>().unwrap())
                    .unwrap_or(0);
                if buf.len() >= end + 4 + len {
                    break;
                }
            }
        }
        s.write_all(reply).await.unwrap();
        let _ = s.shutdown().await;
        buf
    });
    (url, h)
}

fn split_request(raw: &[u8]) -> (String, Vec<(String, String)>, Vec<u8>) {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = std::str::from_utf8(&raw[..end]).unwrap();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap().to_string();
    let headers = lines
        .map(|l| {
            let (k, v) = l.split_once(':').unwrap();
            (k.trim().to_ascii_lowercase(), v.trim().to_string())
        })
        .collect();
    (request_line, headers, raw[end + 4..].to_vec())
}

fn header<'a>(h: &'a [(String, String)], name: &str) -> Option<&'a str> {
    h.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

fn reply(status: &str, body: &str) -> &'static [u8] {
    let r = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    Box::leak(r.into_bytes().into_boxed_slice())
}

const CREATED_BODY: &str = r#"{"sessionId":"ABC-DEF","userId":"u","accessToken":{"token":"a.b.c","type":"Bearer","expires":3600},"extra":true}"#;

// ---- against plodo-mock ---------------------------------------------------------------------------

#[tokio::test]
async fn create_and_end_round_trip_with_mock() {
    let (m, c) = mock_client().await;
    let created = c.create_session(&opts(&[HEART, "👎", "😀"])).await.unwrap();
    let claims = jwt::decode(created.token.expose()).unwrap();
    assert_eq!(claims.role.as_deref(), Some("Host"));
    assert_eq!(
        claims.session_id.as_deref(),
        Some(created.session_id.as_str())
    );

    assert_eq!(
        c.end_session(&created.session_id, &created.token)
            .await
            .unwrap(),
        EndOutcome::Ended
    );
    // the server does not check existence: ending again is still 200
    assert_eq!(
        c.end_session(&created.session_id, &created.token)
            .await
            .unwrap(),
        EndOutcome::Ended
    );
    m.shutdown().await;
}

#[tokio::test]
async fn end_with_other_sessions_host_token_is_gone_401_with_title() {
    let (m, c) = mock_client().await;
    let a = c.create_session(&opts(&["👍"])).await.unwrap();
    let b = c.create_session(&opts(&["👍"])).await.unwrap();
    let out = c.end_session(&a.session_id, &b.token).await.unwrap();
    match out {
        EndOutcome::Gone { status, problem } => {
            assert_eq!(status, 401);
            assert_eq!(
                problem.unwrap().title.as_deref(),
                Some("You do not have permission for this session.")
            );
        }
        other => panic!("{other:?}"),
    }
    m.shutdown().await;
}

#[tokio::test]
async fn create_with_ascii_option_is_400_with_validation_title() {
    let (m, c) = mock_client().await;
    let err = c.create_session(&opts(&["a"])).await.unwrap_err();
    assert_eq!(err.status(), Some(400));
    assert_eq!(
        err.user_message(),
        "One or more validation errors occurred."
    );
    m.shutdown().await;
}

// ---- canned server: exact bytes and failure shapes -----------------------------------------------

#[tokio::test]
async fn create_request_bytes_are_exact() {
    let (url, h) = canned(reply("201 Created", CREATED_BODY)).await;
    let c = client_for(url, TIMEOUT);
    c.create_session(&opts(&[HEART, "👎", "😀"])).await.unwrap();
    let (line, headers, body) = split_request(&h.await.unwrap());
    assert_eq!(line, "POST /v1/sessions HTTP/1.1");
    assert_eq!(header(&headers, "x-app-version"), Some("2.0.0-test"));
    assert_eq!(header(&headers, "content-type"), Some("application/json"));
    assert_eq!(header(&headers, "authorization"), None);
    assert_eq!(
        body,
        "{\"votingOptions\":[\"\u{2764}\u{FE0F}\",\"👎\",\"😀\"]}".as_bytes()
    );
}

#[tokio::test]
async fn end_request_bytes_are_exact_and_id_is_percent_encoded() {
    let (url, h) =
        canned(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
    let c = client_for(url, TIMEOUT);
    let out = c
        .end_session("A/B C", &Token::new("tok.en.x"))
        .await
        .unwrap();
    assert_eq!(out, EndOutcome::Ended);
    let (line, headers, body) = split_request(&h.await.unwrap());
    assert_eq!(line, "DELETE /v1/sessions/A%2FB%20C HTTP/1.1");
    assert_eq!(header(&headers, "authorization"), Some("Bearer tok.en.x"));
    assert_eq!(header(&headers, "x-app-version"), Some("2.0.0-test"));
    assert!(body.is_empty());
}

#[tokio::test]
async fn b12_create_error_carries_problem_title() {
    let (url, _h) = canned(reply(
        "500 Internal Server Error",
        r#"{"title":"An error occured on our side.","status":500,"x":1234}"#,
    ))
    .await;
    let err = client_for(url, TIMEOUT)
        .create_session(&opts(&["👍"]))
        .await
        .unwrap_err();
    assert_eq!(err.status(), Some(500));
    assert_eq!(err.user_message(), "An error occured on our side.");

    // 500 with an empty body: not an error of its own, the fixed text is used
    let (url, _h) = canned(
        b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    )
    .await;
    let err = client_for(url, TIMEOUT)
        .create_session(&opts(&["👍"]))
        .await
        .unwrap_err();
    assert!(matches!(
        err,
        ApiError::Status {
            status: 500,
            problem: None
        }
    ));
    assert_eq!(
        err.user_message(),
        "The server could not complete the request."
    );
}

#[tokio::test]
async fn end_500_is_an_error_not_gone() {
    let (url, _h) = canned(
        b"HTTP/1.1 500 Internal Server Error\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
    )
    .await;
    let err = client_for(url, TIMEOUT)
        .end_session("S", &Token::new("t"))
        .await
        .unwrap_err();
    assert_eq!(err.status(), Some(500));
}

#[tokio::test]
async fn b11_end_gone_on_401_403_404() {
    for (status, reply) in [
        (
            401u16,
            &b"HTTP/1.1 401 Unauthorized\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"[..],
        ),
        (
            403,
            b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        ),
        (
            404,
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        ),
    ] {
        let (url, _h) = canned(Box::leak(reply.to_vec().into_boxed_slice())).await;
        let out = client_for(url, TIMEOUT)
            .end_session("S", &Token::new("t"))
            .await
            .unwrap();
        assert_eq!(
            out,
            EndOutcome::Gone {
                status,
                problem: None
            }
        );
    }
}

#[tokio::test]
async fn ok_with_non_json_body_is_unreadable() {
    let (url, _h) = canned(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: 6\r\nConnection: close\r\n\r\n<html>",
    )
    .await;
    let err = client_for(url, TIMEOUT)
        .create_session(&opts(&["👍"]))
        .await
        .unwrap_err();
    assert!(matches!(err, ApiError::Unreadable(_)), "{err:?}");
}

#[tokio::test]
async fn silent_server_times_out() {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    let _hold = tokio::spawn(async move {
        let (s, _) = l.accept().await.unwrap();
        tokio::time::sleep(Duration::from_secs(30)).await;
        drop(s);
    });
    let started = std::time::Instant::now();
    let err = client_for(url, Duration::from_millis(300))
        .create_session(&opts(&["👍"]))
        .await
        .unwrap_err();
    assert!(matches!(err, ApiError::Timeout), "{err:?}");
    assert!(started.elapsed() < Duration::from_secs(1));
}

/// An address that refuses the connection. Port 1 is never handed out to a server that asks for any free port, so no other
/// test can turn up there. (A port that was bound and then freed could be: it happened in CI.)
const CLOSED_PORT: &str = "http://127.0.0.1:1";

#[tokio::test]
async fn closed_port_is_transport_error() {
    let err = client_for(CLOSED_PORT.into(), TIMEOUT)
        .create_session(&opts(&["👍"]))
        .await
        .unwrap_err();
    assert!(matches!(err, ApiError::Transport(_)), "{err:?}");
    assert_eq!(err.user_message(), "Could not reach the server.");
}

#[tokio::test]
async fn b13_token_never_in_url_or_debug() {
    const SECRET: &str = "sEcReT.tOkEn.vAlUe";
    // Debug of the token and of a created session
    assert!(!format!("{:?}", Token::new(SECRET)).contains(SECRET));
    let created = CreatedSession {
        session_id: "S".into(),
        token: Token::new(SECRET),
    };
    assert!(!format!("{created:?}").contains(SECRET));
    // Debug of every outcome/error/client type after a real call, and the request target
    let (url, h) =
        canned(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n").await;
    let c = client_for(url, TIMEOUT);
    assert!(!format!("{c:?}").contains(SECRET));
    let out = c.end_session("S", &Token::new(SECRET)).await.unwrap();
    assert!(!format!("{out:?}").contains(SECRET));
    let (line, headers, _) = split_request(&h.await.unwrap());
    assert!(!line.contains(SECRET), "token in request line: {line}");
    assert_eq!(
        header(&headers, "authorization"),
        Some(format!("Bearer {SECRET}").as_str())
    );
    // errors: transport failure while carrying the token
    let err = client_for(CLOSED_PORT.into(), TIMEOUT)
        .end_session("S", &Token::new(SECRET))
        .await
        .unwrap_err();
    assert!(!format!("{err:?} {err}").contains(SECRET));
}

// ---- a busy server ----------------------------------------------------------------------------------

/// Answers one connection after another with the given replies, and counts the requests.
async fn in_turn(
    replies: Vec<&'static [u8]>,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let seen = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let count = seen.clone();
    tokio::spawn(async move {
        for reply in replies {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = [0u8; 4096];
            let _ = socket.read(&mut buf).await.unwrap();
            count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            socket.write_all(reply).await.unwrap();
            socket.shutdown().await.unwrap();
        }
    });
    (url, seen)
}

fn quick(url: String) -> plodo_api::rest::RestClient {
    client_for(url, TIMEOUT).with_retry_waits(vec![Duration::from_millis(1); 2])
}

#[tokio::test]
async fn a_busy_server_is_tried_again_and_the_presenter_sees_nothing() {
    let busy = reply("429 Too Many Requests", "");
    let (url, seen) = in_turn(vec![
        busy,
        reply("503 Service Unavailable", ""),
        reply("200 OK", CREATED_BODY),
    ])
    .await;
    let created = quick(url).create_session(&opts(&["👍"])).await.unwrap();
    assert_eq!(created.session_id, "ABC-DEF");
    assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 3);

    let (url, seen) = in_turn(vec![busy, reply("200 OK", "")]).await;
    let out = quick(url).end_session("S", &Token::new("t")).await.unwrap();
    assert_eq!(out, EndOutcome::Ended);
    assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_server_that_stays_busy_is_reported_after_three_tries() {
    let busy = reply("429 Too Many Requests", r#"{"title":"Busy."}"#);
    let (url, seen) = in_turn(vec![busy; 4]).await;
    let err = quick(url).create_session(&opts(&["👍"])).await.unwrap_err();
    assert_eq!(err.status(), Some(429));
    assert_eq!(err.user_message(), "Busy.");
    assert_eq!(seen.load(std::sync::atomic::Ordering::SeqCst), 3);
}
