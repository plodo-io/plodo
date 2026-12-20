use std::time::{Duration, Instant};

use base64::Engine;
use plodo_mock::{Config, MockHandle, StreamAuth, start};
use reqwest::{Client, Response, StatusCode};
use serde_json::{Value, json};

const HEART: &str = "\u{2764}\u{FE0F}";
const THUMB: &str = "👍";

async fn mock(auth: StreamAuth) -> MockHandle {
    start(Config {
        stream_auth: auth,
        ..Config::default()
    })
    .await
    .unwrap()
}

fn url(m: &MockHandle, path: &str) -> String {
    format!("{}{path}", m.rest_base())
}

async fn post_json(c: &Client, u: String, token: Option<&str>, body: &str) -> Response {
    let mut r = c
        .post(u)
        .header("content-type", "application/json")
        .body(body.to_string());
    if let Some(t) = token {
        r = r.bearer_auth(t);
    }
    r.send().await.unwrap()
}

async fn json_of(r: Response) -> Value {
    serde_json::from_slice(&r.bytes().await.unwrap()).unwrap()
}

struct Created {
    id: String,
    token: String,
}

async fn create(c: &Client, m: &MockHandle, options: &[&str]) -> Created {
    let r = post_json(
        c,
        url(m, "/sessions"),
        None,
        &json!({ "votingOptions": options }).to_string(),
    )
    .await;
    assert_eq!(r.status(), 200);
    let v = json_of(r).await;
    Created {
        id: v["sessionId"].as_str().unwrap().to_string(),
        token: v["accessToken"]["token"].as_str().unwrap().to_string(),
    }
}

async fn join(c: &Client, m: &MockHandle, id: &str) -> (String, Value) {
    let r = c
        .post(url(m, &format!("/sessions/{id}/audience")))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    let v = json_of(r).await;
    (v["accessToken"]["token"].as_str().unwrap().to_string(), v)
}

async fn open_stream(c: &Client, m: &MockHandle, token: &str) -> Response {
    let r = c
        .get(m.stream_url())
        .header("accept", "text/event-stream")
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    r
}

/// Reads chunks until `needle` has been seen in the accumulated bytes.
async fn read_until(r: &mut Response, needle: &[u8]) -> Vec<u8> {
    let mut acc = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), async {
        while !acc.windows(needle.len()).any(|w| w == needle) {
            match r.chunk().await.unwrap() {
                Some(c) => acc.extend_from_slice(&c),
                None => break,
            }
        }
    })
    .await
    .expect("timed out waiting for stream bytes");
    acc
}

fn decode_claims(token: &str) -> Value {
    let p = token.split('.').nth(1).unwrap();
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(p)
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn full_round_trip_with_exact_sse_bytes() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    let host = create(&c, &m, &[THUMB, HEART]).await;
    assert_eq!(host.id.len(), 7);
    assert_eq!(host.id.as_bytes()[3], b'-');
    let mut stream = open_stream(&c, &m, &host.token).await;
    assert_eq!(stream.headers()["content-type"], "text/event-stream");
    assert_eq!(stream.headers()["access-control-allow-origin"], "*");
    assert_eq!(stream.headers()["access-control-allow-credentials"], "true");

    let (aud, joined) = join(&c, &m, &host.id).await;
    assert_eq!(joined["votingOptions"], json!([THUMB, HEART]));
    assert_eq!(joined["accessToken"]["type"], "Bearer");
    assert_eq!(joined["accessToken"]["expires"], 3600);
    let r = post_json(
        &c,
        url(&m, &format!("/sessions/{}/votes", host.id)),
        Some(&aud),
        &json!({"vote": THUMB}).to_string(),
    )
    .await;
    assert_eq!(r.status(), 200);
    assert!(r.bytes().await.unwrap().is_empty());

    let got = read_until(&mut stream, "👍\n\n".as_bytes()).await;
    assert_eq!(got, format!("event: vote\ndata: {THUMB}\n\n").into_bytes());

    let r = c
        .delete(url(&m, &format!("/sessions/{}", host.id)))
        .bearer_auth(&host.token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert!(r.bytes().await.unwrap().is_empty());
    let got = read_until(&mut stream, b"\n\n").await;
    assert_eq!(got, b"event: terminate\ndata:\n\n");
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn terminate_is_on_the_stream_before_delete_answers() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    let host = create(&c, &m, &[THUMB]).await;
    let mut stream = open_stream(&c, &m, &host.token).await;
    let reader = tokio::spawn(async move {
        read_until(&mut stream, b"terminate").await;
        Instant::now()
    });
    let r = c
        .delete(url(&m, &format!("/sessions/{}", host.id)))
        .bearer_auth(&host.token)
        .send()
        .await
        .unwrap();
    let answered = Instant::now();
    assert_eq!(r.status(), 200);
    let seen = reader.await.unwrap();
    assert!(seen <= answered, "seen {:?} answered {:?}", seen, answered);
    assert!(
        seen <= answered,
        "terminate must arrive before the DELETE response"
    );
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn create_validation_errors() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    for body in [
        r#"{"votingOptions":["a👍"]}"#,
        r#"{}"#,
        r#"{"votingOptions":null}"#,
        r#"{"votingOptions":[""]}"#,
    ] {
        let r = post_json(&c, url(&m, "/sessions"), None, body).await;
        assert_eq!(r.status(), 400, "{body}");
        assert_eq!(r.headers()["content-type"], "application/problem+json");
        let v = json_of(r).await;
        assert_eq!(v["status"], 400);
        assert!(v["errors"]["votingOptions"].is_array());
    }
    let r = post_json(&c, url(&m, "/sessions"), None, r#"{"votingOptions":[]}"#).await;
    assert_eq!(r.status(), 200);
    let r = post_json(
        &c,
        url(&m, "/sessions"),
        None,
        r#"{"votingOptions":["\u20e3"]}"#,
    )
    .await;
    assert_eq!(r.status(), 200);
    let r = post_json(
        &c,
        url(&m, "/sessions"),
        None,
        r#"{"votingOptions":["1\u20e3"]}"#,
    )
    .await;
    assert_eq!(r.status(), 400);
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn delete_statuses() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    let a = create(&c, &m, &[THUMB]).await;
    let b = create(&c, &m, &[THUMB]).await;
    let (aud, _) = join(&c, &m, &a.id).await;
    let del = |id: String| c.delete(url(&m, &format!("/sessions/{id}")));

    let r = del(a.id.clone()).send().await.unwrap();
    assert_eq!(r.status(), 401);
    assert_eq!(r.headers()["www-authenticate"], "Bearer");
    assert!(r.bytes().await.unwrap().is_empty());

    let r = del(a.id.clone())
        .bearer_auth("garbage")
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);

    let r = del(a.id.clone()).bearer_auth(&aud).send().await.unwrap();
    assert_eq!(r.status(), 403);
    assert!(r.bytes().await.unwrap().is_empty());

    let r = del(a.id.clone())
        .bearer_auth(&b.token)
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 401);
    assert_eq!(r.headers()["content-type"], "application/problem+json");
    let v = json_of(r).await;
    assert_eq!(v["title"], "You do not have permission for this session.");
    assert!(v["type"].is_null());
    assert!(v["instance"].is_string());

    // Second DELETE of an already removed session still answers 200.
    assert_eq!(
        del(a.id.clone())
            .bearer_auth(&a.token)
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    assert_eq!(
        del(a.id.clone())
            .bearer_auth(&a.token)
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn join_unknown_session_is_404_problem() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    let r = c
        .post(url(&m, "/sessions/AAA-AAA/audience"))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 404);
    assert_eq!(r.headers()["content-type"], "application/problem+json");
    let v = json_of(r).await;
    assert_eq!(v["title"], "Session could not be found.");
    assert_eq!(v["status"], 404);
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn vote_statuses_and_unchecked_option() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    let a = create(&c, &m, &[THUMB]).await;
    let b = create(&c, &m, &[THUMB]).await;
    let (aud, _) = join(&c, &m, &a.id).await;
    let (aud_b, _) = join(&c, &m, &b.id).await;
    let vote_url = url(&m, &format!("/sessions/{}/votes", a.id));
    let body = json!({"vote": THUMB}).to_string();

    assert_eq!(
        post_json(&c, vote_url.clone(), None, &body).await.status(),
        401
    );
    assert_eq!(
        post_json(&c, vote_url.clone(), Some(&a.token), &body)
            .await
            .status(),
        403
    );
    // Audience token of another session: 401 problem+json.
    let r = post_json(&c, vote_url.clone(), Some(&aud_b), &body).await;
    assert_eq!(r.status(), 401);
    assert_eq!(r.headers()["content-type"], "application/problem+json");
    // ASCII in the vote: 400.
    assert_eq!(
        post_json(&c, vote_url.clone(), Some(&aud), r#"{"vote":"1\u20e3"}"#)
            .await
            .status(),
        400
    );
    assert_eq!(
        post_json(&c, vote_url.clone(), Some(&aud), "{}")
            .await
            .status(),
        400
    );

    // A vote that is not one of the options is still broadcast.
    let mut stream = open_stream(&c, &m, &a.token).await;
    assert_eq!(
        post_json(
            &c,
            vote_url.clone(),
            Some(&aud),
            &json!({"vote": "🦄"}).to_string()
        )
        .await
        .status(),
        200
    );
    let got = read_until(&mut stream, b"\n\n").await;
    assert_eq!(got, "event: vote\ndata: 🦄\n\n".as_bytes());

    // Non-member: a validly signed audience token of a joined id that was never registered.
    let forged = {
        let claims = decode_claims(&aud);
        assert_eq!(claims["role"], "Audience");
        // Join in another session, then use it here is covered above; here: session deleted.
        c.delete(url(&m, &format!("/sessions/{}", a.id)))
            .bearer_auth(&a.token)
            .send()
            .await
            .unwrap();
        aud.clone()
    };
    assert_eq!(
        post_json(&c, vote_url, Some(&forged), &body).await.status(),
        401
    );
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn stream_auth_modes() {
    for (mode, query_status) in [(StreamAuth::Both, 200), (StreamAuth::HeaderOnly, 401)] {
        let m = mock(mode).await;
        let c = Client::new();
        let host = create(&c, &m, &[THUMB]).await;
        // Header works in both modes.
        drop(open_stream(&c, &m, &host.token).await);
        let r = c
            .get(format!("{}?access_token={}", m.stream_url(), host.token))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), query_status, "{mode:?}");
        if query_status == 401 {
            assert!(r.bytes().await.unwrap().is_empty());
        }
        let r = c.get(m.stream_url()).send().await.unwrap();
        assert_eq!(r.status(), 401);
        assert_eq!(r.headers()["www-authenticate"], "Bearer");
        assert!(r.bytes().await.unwrap().is_empty());
        m.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn emoji_with_variation_selector_survives() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    let host = create(&c, &m, &[HEART]).await;
    let (aud, joined) = join(&c, &m, &host.id).await;
    assert_eq!(
        joined["votingOptions"][0].as_str().unwrap().as_bytes(),
        HEART.as_bytes()
    );
    let mut stream = open_stream(&c, &m, &host.token).await;
    let body = json!({"vote": HEART}).to_string();
    assert_eq!(
        post_json(
            &c,
            url(&m, &format!("/sessions/{}/votes", host.id)),
            Some(&aud),
            &body
        )
        .await
        .status(),
        200
    );
    let got = read_until(&mut stream, b"\n\n").await;
    assert_eq!(got, format!("event: vote\ndata: {HEART}\n\n").into_bytes());
    assert!(got.windows(3).any(|w| w == [0xEF, 0xB8, 0x8F]));
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn host_token_claims_and_lifetime() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    let r = post_json(
        &c,
        url(&m, "/sessions"),
        None,
        &json!({"votingOptions":[THUMB]}).to_string(),
    )
    .await;
    let v = json_of(r).await;
    assert_eq!(v["accessToken"]["expires"], 3600);
    let claims = decode_claims(v["accessToken"]["token"].as_str().unwrap());
    assert_eq!(claims["role"], "Host");
    assert_eq!(claims["session_id"], v["sessionId"]);
    assert_eq!(claims["audience_id"], v["userId"]);
    let (iat, exp) = (
        claims["iat"].as_u64().unwrap(),
        claims["exp"].as_u64().unwrap(),
    );
    assert!(claims["nbf"].is_u64());
    assert_eq!(exp - iat, 3600 * 60);
    m.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn health_app_and_unknown_route() {
    let m = mock(StreamAuth::Both).await;
    let c = Client::new();
    let r = c
        .get(format!("{}/health", m.api_url()))
        .send()
        .await
        .unwrap();
    assert_eq!(r.status(), 200);
    assert_eq!(r.text().await.unwrap(), "Healthy");
    let r = c.get(url(&m, "/app/latest")).send().await.unwrap();
    assert_eq!(r.status(), 200);
    let v = json_of(r).await;
    assert!(v["version"].is_string());
    assert!(v["windows"]["path"].is_string() && v["windows"]["releaseDate"].is_string());
    assert!(v["macOS"]["path"].is_string());
    let r = c.get(format!("{}/nope", m.api_url())).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::NOT_FOUND);
    assert!(r.bytes().await.unwrap().is_empty());
    m.shutdown().await;
}
