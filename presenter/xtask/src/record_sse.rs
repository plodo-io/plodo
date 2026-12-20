//! `cargo xtask record-sse --out <file> [--api <url>] [--stream <url>]`
//!
//! Records the raw bytes of a real session stream, for the contract fixture `tests/fixtures/session-stream.sse` of
//! plodo-api. It creates a session, opens the stream with header auth, joins as audience, casts one vote, deletes the
//! session, and writes every byte the stream delivered, unchanged, to the file. It stops when the server closes the
//! stream or 10 s after the DELETE. It uses reqwest directly (the bytes must not pass through the parser).
//! Defaults: QA, with the same `PLODO_API` and `PLODO_STREAM` overrides as the client. No token is ever printed.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use plodo_api::config::{ENV_API, ENV_STREAM, Endpoints};
use serde_json::{Value, json};

/// How long to wait for the stream to end after the DELETE.
const AFTER_DELETE: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const VOTE: &str = "\u{1F44D}";

const USAGE: &str = "usage: cargo xtask record-sse --out <file> [--api <url>] [--stream <url>]\n\
  defaults: QA; environment overrides PLODO_API and PLODO_STREAM; --api and --stream win over the environment";

struct Args {
    out: PathBuf,
    endpoints: Endpoints,
}

fn parse(args: &[String]) -> Result<Args, String> {
    let (mut out, mut api, mut stream) = (None, None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let slot = match a.as_str() {
            "--out" => &mut out,
            "--api" => &mut api,
            "--stream" => &mut stream,
            other => return Err(format!("unknown argument `{other}`")),
        };
        *slot = Some(
            it.next()
                .ok_or_else(|| format!("`{a}` needs a value"))?
                .clone(),
        );
    }
    let out = out.ok_or("--out <file> is required")?;
    // QA defaults whatever the build profile of xtask is; env first, then the flags.
    let endpoints = Endpoints::resolve(true, |k| match k {
        ENV_API => api.clone().or_else(|| std::env::var(k).ok()),
        ENV_STREAM => stream.clone().or_else(|| std::env::var(k).ok()),
        _ => None,
    })
    .map_err(|e| e.to_string())?;
    Ok(Args {
        out: out.into(),
        endpoints,
    })
}

pub fn run(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return 0;
    }
    let args = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("record-sse: {e}\n{USAGE}");
            return 2;
        }
    };
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("record-sse: no runtime: {e}");
            return 1;
        }
    };
    match rt.block_on(record(&args.endpoints, &args.out)) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("record-sse: {e}");
            1
        }
    }
}

/// What a recording gives back.
#[derive(Debug)]
pub struct Recorded {
    pub status: u16,
    pub content_type: String,
    pub bytes: usize,
}

fn net(step: &str, e: reqwest::Error) -> String {
    format!("{step}: {}", e.without_url())
}

async fn problem(step: &str, resp: reqwest::Response) -> String {
    let status = resp.status();
    let body = resp.text().await.unwrap_or_default();
    let title = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|v| v["title"].as_str().map(str::to_string));
    format!("{step}: HTTP {status}, problem title {title:?}")
}

/// The whole recording. Prints the status, the content type and the byte count.
pub async fn record(endpoints: &Endpoints, out: &std::path::Path) -> Result<(), String> {
    let r = record_inner(endpoints, out, AFTER_DELETE).await?;
    println!("stream response: HTTP {}", r.status);
    println!("content-type: {}", r.content_type);
    println!("bytes written: {} to {}", r.bytes, out.display());
    Ok(())
}

async fn record_inner(
    endpoints: &Endpoints,
    out: &std::path::Path,
    after_delete: Duration,
) -> Result<Recorded, String> {
    let http = reqwest::Client::builder()
        .connect_timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|e| net("client", e))?;
    let rest = format!("{}/v1", endpoints.api.trim_end_matches('/'));
    let timeout = |b: reqwest::RequestBuilder| b.timeout(REQUEST_TIMEOUT);

    let resp = timeout(http.post(format!("{rest}/sessions")))
        .json(&json!({ "votingOptions": [VOTE] }))
        .send()
        .await
        .map_err(|e| net("create session", e))?;
    if !resp.status().is_success() {
        return Err(problem("create session", resp).await);
    }
    let v: Value = resp.json().await.map_err(|e| net("create session", e))?;
    let session = v["sessionId"]
        .as_str()
        .ok_or("create session: no sessionId")?
        .to_string();
    let host_token = v["accessToken"]["token"]
        .as_str()
        .ok_or("create session: no accessToken.token")?
        .to_string();

    // From here on the session exists: always try to delete it.
    let result = with_session(
        &http,
        endpoints,
        &rest,
        &session,
        &host_token,
        out,
        after_delete,
    )
    .await;
    if result.is_err() {
        let _ = timeout(http.delete(format!("{rest}/sessions/{session}")))
            .bearer_auth(&host_token)
            .send()
            .await;
    }
    result
}

async fn with_session(
    http: &reqwest::Client,
    endpoints: &Endpoints,
    rest: &str,
    session: &str,
    host_token: &str,
    out: &std::path::Path,
    after_delete: Duration,
) -> Result<Recorded, String> {
    let stream = http
        .get(&endpoints.stream)
        .header("Accept", "text/event-stream")
        .bearer_auth(host_token)
        .send()
        .await
        .map_err(|e| net("open stream", e))?;
    let status = stream.status().as_u16();
    let content_type = stream
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("(none)")
        .to_string();
    let buf = Arc::new(Mutex::new(Vec::<u8>::new()));
    let reader = {
        let buf = buf.clone();
        let mut stream = stream;
        tokio::spawn(async move {
            while let Ok(Some(chunk)) = stream.chunk().await {
                buf.lock().unwrap().extend_from_slice(&chunk);
            }
        })
    };

    let steps = async {
        let resp = http
            .post(format!("{rest}/sessions/{session}/audience"))
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .map_err(|e| net("join", e))?;
        if !resp.status().is_success() {
            return Err(problem("join", resp).await);
        }
        let v: Value = resp.json().await.map_err(|e| net("join", e))?;
        let aud = v["accessToken"]["token"]
            .as_str()
            .ok_or("join: no accessToken.token")?;
        let resp = http
            .post(format!("{rest}/sessions/{session}/votes"))
            .timeout(REQUEST_TIMEOUT)
            .bearer_auth(aud)
            .json(&json!({ "vote": VOTE }))
            .send()
            .await
            .map_err(|e| net("vote", e))?;
        if !resp.status().is_success() {
            return Err(problem("vote", resp).await);
        }
        let resp = http
            .delete(format!("{rest}/sessions/{session}"))
            .timeout(REQUEST_TIMEOUT)
            .bearer_auth(host_token)
            .send()
            .await
            .map_err(|e| net("delete session", e))?;
        if !resp.status().is_success() {
            return Err(problem("delete session", resp).await);
        }
        Ok::<(), String>(())
    }
    .await;

    if status == 200 && steps.is_ok() {
        // Until the server closes the stream, or 10 s after the DELETE.
        let mut reader = reader;
        if tokio::time::timeout(after_delete, &mut reader)
            .await
            .is_err()
        {
            reader.abort();
        }
    } else {
        reader.abort();
    }
    let bytes = buf.lock().unwrap().clone();
    std::fs::write(out, &bytes).map_err(|e| format!("write {}: {e}", out.display()))?;
    if status != 200 {
        return Err(format!(
            "open stream: HTTP {status}, content-type {content_type}; {} body bytes written to {}",
            bytes.len(),
            out.display()
        ));
    }
    steps?;
    Ok(Recorded {
        status,
        content_type,
        bytes: bytes.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use plodo_api::stream::{EventStream, StreamEnd, StreamEvent};
    use plodo_mock::{Config, start};

    fn strings(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn record_sse_args() {
        assert!(parse(&strings(&[])).is_err());
        assert!(parse(&strings(&["--out"])).is_err());
        assert!(parse(&strings(&["--out", "f", "--bogus", "x"])).is_err());
        let a = parse(&strings(&[
            "--out",
            "f.sse",
            "--api",
            "http://127.0.0.1:1/",
            "--stream",
            "http://127.0.0.1:2/session-stream",
        ]))
        .unwrap();
        assert_eq!(a.out, PathBuf::from("f.sse"));
        assert_eq!(a.endpoints.api, "http://127.0.0.1:1");
        assert_eq!(a.endpoints.stream, "http://127.0.0.1:2/session-stream");
        assert!(parse(&strings(&["--out", "f", "--api", "ftp://x"])).is_err());
    }

    #[tokio::test]
    async fn record_sse_against_the_stub_records_vote_and_terminate_and_replays() {
        let m = start(Config::default()).await.unwrap();
        let endpoints = Endpoints {
            api: m.api_url(),
            stream: m.stream_url(),
        };
        let out = std::env::temp_dir().join(format!("plodo-record-sse-{}.sse", std::process::id()));
        let r = record_inner(&endpoints, &out, Duration::from_secs(1)).await;
        m.shutdown().await;
        let r = r.unwrap();
        let bytes = std::fs::read(&out).unwrap();
        let _ = std::fs::remove_file(&out);
        assert_eq!(r.status, 200);
        assert!(
            r.content_type.starts_with("text/event-stream"),
            "{}",
            r.content_type
        );
        assert_eq!(r.bytes, bytes.len());
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(
            text.contains(&format!("event: vote\ndata: {VOTE}")),
            "{text:?}"
        );
        assert!(text.contains("event: terminate"), "{text:?}");
        let (events, end) = EventStream::replay([bytes]).await;
        assert_eq!(
            events,
            vec![StreamEvent::Vote(VOTE.to_string()), StreamEvent::Terminate]
        );
        assert_eq!(end, StreamEnd::ClosedByServer);
    }
}
