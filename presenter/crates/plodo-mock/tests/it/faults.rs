//! Fault injection, control API, two listeners, demo votes. Raw bytes with reqwest, no SSE library.

use std::time::{Duration, Instant};

use plodo_mock::{Config, ConnectFault, MockHandle, RestFault, RestRoute, start};
use reqwest::{Client, Response};
use serde_json::{Value, json};

const THUMB: &str = "👍";

async fn mock_with(config: Config) -> MockHandle {
    start(config).await.unwrap()
}

async fn mock() -> MockHandle {
    mock_with(Config::default()).await
}

fn url(m: &MockHandle, path: &str) -> String {
    format!("{}{path}", m.rest_base())
}

async fn create_raw(c: &Client, m: &MockHandle) -> Response {
    c.post(url(m, "/sessions"))
        .header("content-type", "application/json")
        .body(json!({ "votingOptions": [THUMB, "❤️"] }).to_string())
        .send()
        .await
        .unwrap()
}

async fn create(c: &Client, m: &MockHandle) -> (String, String) {
    let r = create_raw(c, m).await;
    assert_eq!(r.status(), 200);
    let v: Value = r.json_value().await;
    (
        v["sessionId"].as_str().unwrap().into(),
        v["accessToken"]["token"].as_str().unwrap().into(),
    )
}

trait JsonValue {
    async fn json_value(self) -> Value;
}
impl JsonValue for Response {
    async fn json_value(self) -> Value {
        serde_json::from_slice(&self.bytes().await.unwrap()).unwrap()
    }
}

async fn open_stream_at(c: &Client, stream_url: &str, token: &str) -> Response {
    c.get(stream_url)
        .header("accept", "text/event-stream")
        .bearer_auth(token)
        .send()
        .await
        .unwrap()
}

async fn open(c: &Client, m: &MockHandle, token: &str) -> Response {
    let r = open_stream_at(c, &m.stream_url(), token).await;
    assert_eq!(r.status(), 200);
    r
}

/// Next chunk within 2 s.
async fn chunk(r: &mut Response) -> Result<Option<Vec<u8>>, reqwest::Error> {
    tokio::time::timeout(Duration::from_secs(2), r.chunk())
        .await
        .expect("no chunk within 2 s")
        .map(|o| o.map(|b| b.to_vec()))
}

#[tokio::test]
async fn forced_status_problem_and_empty_then_normal_again() {
    let m = mock().await;
    let c = Client::new();
    m.control()
        .fail_rest(RestRoute::Create, 2, RestFault::problem(503));
    for _ in 0..2 {
        let r = create_raw(&c, &m).await;
        assert_eq!(r.status(), 503);
        assert_eq!(
            r.headers()["content-type"].to_str().unwrap(),
            "application/problem+json"
        );
        let v = r.json_value().await;
        assert_eq!(v["status"], 503);
    }
    assert_eq!(create_raw(&c, &m).await.status(), 200);

    // Empty body on the other routes.
    let (id, token) = create(&c, &m).await;
    m.control()
        .fail_rest(RestRoute::Delete, 1, RestFault::empty(500));
    let r = c
        .delete(url(&m, &format!("/sessions/{id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 500);
    assert!(r.bytes().await.unwrap().is_empty());
    // The forced response did not run the handler: the session still exists, delete works now.
    let r = c
        .delete(url(&m, &format!("/sessions/{id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);

    let ctl = m.control();
    ctl.fail_rest(RestRoute::App, 1, RestFault::problem(404));
    ctl.fail_rest(RestRoute::Join, 1, RestFault::empty(502));
    ctl.fail_rest(RestRoute::Vote, 1, RestFault::problem(400));
    let r = c.get(url(&m, "/app/latest")).send().await.unwrap();
    assert_eq!(r.status(), 404);
    let r = c
        .post(url(&m, "/sessions/ABC-DEF/audience"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 502);
    let r = c
        .post(url(&m, "/sessions/ABC-DEF/votes"))
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 400);
    assert_eq!(
        c.get(url(&m, "/app/latest")).send().await.unwrap().status(),
        200
    );
    m.shutdown().await;
}

#[tokio::test]
async fn stream_connect_faults() {
    let m = mock().await;
    let c = Client::new();
    let (_, token) = create(&c, &m).await;
    let ctl = m.control();
    ctl.fail_stream_connect(1, ConnectFault::Status(401));
    ctl.fail_stream_connect(1, ConnectFault::Status(503));
    ctl.fail_stream_connect(1, ConnectFault::ContentType("text/plain".into()));
    let r = open_stream_at(&c, &m.stream_url(), &token).await;
    assert_eq!(r.status(), 401);
    assert_eq!(r.headers()["www-authenticate"], "Bearer");
    assert_eq!(
        open_stream_at(&c, &m.stream_url(), &token).await.status(),
        503
    );
    let r = open_stream_at(&c, &m.stream_url(), &token).await;
    assert_eq!(r.status(), 200);
    assert_eq!(r.headers()["content-type"], "text/plain");
    drop(r);
    // Used up: the stream is normal again.
    let r = open_stream_at(&c, &m.stream_url(), &token).await;
    assert_eq!(r.headers()["content-type"], "text/event-stream");
    m.shutdown().await;
}

#[tokio::test]
async fn clean_close_and_cut() {
    let m = mock().await;
    let c = Client::new();
    let (id, token) = create(&c, &m).await;

    let mut s = open(&c, &m, &token).await;
    m.control().close_streams(&id);
    assert_eq!(chunk(&mut s).await.unwrap(), None, "clean end of body");

    let mut s = open(&c, &m, &token).await;
    m.control().cut_streams(&id);
    assert!(chunk(&mut s).await.is_err(), "cut without the final chunk");
    m.shutdown().await;
}

#[tokio::test]
async fn raw_bytes_split_inside_an_emoji() {
    let m = mock().await;
    let c = Client::new();
    let (id, token) = create(&c, &m).await;
    let mut s = open(&c, &m, &token).await;
    let bytes = format!("event: vote\ndata: {THUMB}\n\n").into_bytes();
    let emoji_at = "event: vote\ndata: ".len();
    // Split after the first two bytes of the four-byte emoji, and once more later.
    let splits = [emoji_at + 2, emoji_at + 4];
    m.control()
        .send_raw(&id, &bytes, &splits, Duration::from_millis(80));
    let mut chunks: Vec<Vec<u8>> = Vec::new();
    while chunks.concat().len() < bytes.len() {
        chunks.push(chunk(&mut s).await.unwrap().unwrap());
    }
    assert_eq!(chunks.concat(), bytes);
    assert_eq!(chunks.len(), 3);
    assert_eq!(chunks[0].len(), emoji_at + 2);
    assert!(
        std::str::from_utf8(&chunks[0]).is_err(),
        "split inside UTF-8"
    );
    m.shutdown().await;
}

#[tokio::test]
async fn keepalive_interval_and_default_off() {
    let m = mock().await;
    let c = Client::new();
    let (_, token) = create(&c, &m).await;
    // Default: nothing arrives.
    let mut quiet = open(&c, &m, &token).await;
    assert!(
        tokio::time::timeout(Duration::from_millis(400), quiet.chunk())
            .await
            .is_err(),
        "no bytes without keep-alive"
    );
    drop(quiet);

    m.control()
        .set_keepalive(Some(Duration::from_millis(100)), Some("ka"));
    let mut s = open(&c, &m, &token).await;
    let t = Instant::now();
    for _ in 0..3 {
        assert_eq!(chunk(&mut s).await.unwrap().unwrap(), b": ka\n\n");
    }
    let el = t.elapsed();
    assert!(el >= Duration::from_millis(280), "{el:?}");
    m.shutdown().await;
}

#[tokio::test]
async fn expired_token_is_401_on_stream_and_delete() {
    let m = mock().await;
    let c = Client::new();
    m.control().set_token_lifetime(Some(0));
    let (id, token) = create(&c, &m).await;
    assert_eq!(
        open_stream_at(&c, &m.stream_url(), &token).await.status(),
        401
    );
    let r = c
        .delete(url(&m, &format!("/sessions/{id}")))
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
    // Back to the configured lifetime: a new token works.
    m.control().set_token_lifetime(None);
    let (_, token) = create(&c, &m).await;
    assert_eq!(
        open_stream_at(&c, &m.stream_url(), &token).await.status(),
        200
    );
    m.shutdown().await;
}

#[tokio::test]
async fn request_log_and_reset() {
    let m = mock().await;
    let c = Client::new();
    let (_, token) = create(&c, &m).await;
    let r = c
        .get(format!("{}?access_token=abc&x=1", m.stream_url()))
        .header("X-App-Version", "2.0.0")
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let log = m.control().request_log();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].method, "POST");
    assert_eq!(log[0].path, "/v1/sessions");
    assert_eq!(log[0].listener, "rest");
    assert!(String::from_utf8_lossy(&log[0].body).contains("votingOptions"));
    assert_eq!(log[1].path, "/session-stream");
    assert_eq!(log[1].query.as_deref(), Some("access_token=abc&x=1"));
    assert_eq!(log[1].header("x-app-version"), Some("2.0.0"));
    assert_eq!(
        log[1].header("authorization"),
        Some(format!("Bearer {token}").as_str())
    );

    // Over HTTP; the control calls themselves are not logged.
    let v: Value = c
        .get(format!("{}/__stub/log", m.api_url()))
        .send()
        .await
        .unwrap()
        .json_value()
        .await;
    assert_eq!(v.as_array().unwrap().len(), 2);
    assert_eq!(v[1]["query"], "access_token=abc&x=1");
    assert!(
        v[1]["headers"]
            .as_array()
            .unwrap()
            .iter()
            .any(|h| h[0] == "x-app-version" && h[1] == "2.0.0")
    );

    m.control()
        .fail_rest(RestRoute::Create, 5, RestFault::empty(500));
    m.control().set_token_lifetime(Some(0));
    let r = c
        .post(format!("{}/__stub/reset", m.api_url()))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(m.control().request_log().is_empty());
    assert_eq!(create_raw(&c, &m).await.status(), 200);
    let (id, token) = create(&c, &m).await;
    assert_eq!(
        open_stream_at(&c, &m.stream_url(), &token).await.status(),
        200
    );
    let _ = id;
    // DELETE /__stub/log clears the log.
    c.delete(format!("{}/__stub/log", m.api_url()))
        .send()
        .await
        .unwrap();
    assert!(m.control().request_log().is_empty());
    m.shutdown().await;
}

#[tokio::test]
async fn two_listeners() {
    let m = mock_with(Config {
        stream_port: Some(0),
        ..Config::default()
    })
    .await;
    let c = Client::new();
    let stream_addr = m.stream_addr().unwrap();
    assert_ne!(stream_addr, m.addr());
    assert_eq!(
        m.stream_url(),
        format!("http://{stream_addr}/session-stream")
    );

    let (id, host) = create(&c, &m).await;
    let r = open_stream_at(&c, &format!("{}/session-stream", m.api_url()), &host).await;
    assert_eq!(r.status(), 404);
    // The stream listener serves nothing else.
    let r = c
        .get(format!("http://{stream_addr}/health"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);

    let mut s = open(&c, &m, &host).await;
    let r = c
        .post(url(&m, &format!("/sessions/{id}/audience")))
        .send()
        .await
        .unwrap();
    let v = r.json_value().await;
    let aud = v["accessToken"]["token"].as_str().unwrap().to_string();
    let r = c
        .post(url(&m, &format!("/sessions/{id}/votes")))
        .bearer_auth(&aud)
        .header("content-type", "application/json")
        .body(json!({ "vote": THUMB }).to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(
        chunk(&mut s).await.unwrap().unwrap(),
        format!("event: vote\ndata: {THUMB}\n\n").into_bytes()
    );
    let r = c
        .delete(url(&m, &format!("/sessions/{id}")))
        .bearer_auth(&host)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(
        chunk(&mut s).await.unwrap().unwrap(),
        b"event: terminate\ndata:\n\n"
    );

    let log = m.control().request_log();
    assert!(
        log.iter()
            .any(|l| l.listener == "stream" && l.path == "/session-stream")
    );
    m.shutdown().await;
}

#[tokio::test]
async fn demo_votes_come_from_the_options() {
    let m = mock_with(Config {
        demo_votes: Some(40.0),
        ..Config::default()
    })
    .await;
    let c = Client::new();
    let (_, token) = create(&c, &m).await;
    let mut s = open(&c, &m, &token).await;
    let mut acc = Vec::new();
    let t = Instant::now();
    while String::from_utf8_lossy(&acc)
        .matches("event: vote\n")
        .count()
        < 5
    {
        assert!(t.elapsed() < Duration::from_secs(30), "too few demo votes");
        acc.extend(chunk(&mut s).await.unwrap().unwrap());
    }
    let text = String::from_utf8(acc).unwrap();
    for block in text.split("\n\n").filter(|b| !b.is_empty()) {
        let mut lines = block.lines();
        assert_eq!(lines.next(), Some("event: vote"));
        let data = lines.next().unwrap().strip_prefix("data: ").unwrap();
        assert!(data == THUMB || data == "❤️", "unexpected vote {data:?}");
    }
    m.shutdown().await;
}
