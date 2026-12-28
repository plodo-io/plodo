//! The sender of the usage events against the stub on this machine.

use std::time::{Duration, Instant};

use plodo_api::config::Endpoints;
use plodo_api::rest::{RestClient, Token};
use plodo_api::telemetry::{About, Channel, InstallId, MAX_BATCH, MAX_QUEUED, Sender, Usage};
use plodo_core::app::overlay::Capability;
use plodo_core::app::telemetry::{AppEvent, Failure, Invite};
use plodo_mock::{Config, LoggedRequest, MockHandle, RestFault, RestRoute, start};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

const ID: &str = "0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10";
const OTHER: &str = "6f0f8f0e-52a5-4d4b-8a53-0f5a4c8f1b22";
const AT: i64 = 1_798_000_000;
/// Long enough that nothing is sent a second time within a test.
const NEVER: Duration = Duration::from_secs(600);
const WAIT: Duration = Duration::from_secs(10);

struct Rig {
    mock: MockHandle,
    rest: RestClient,
    usage: Usage,
    task: JoinHandle<()>,
}

async fn rig(every: Duration) -> Rig {
    let mock = start(Config::default()).await.unwrap();
    let endpoints = Endpoints {
        api: mock.api_url(),
        stream: mock.stream_url(),
    };
    let rest = RestClient::new(&endpoints, "2.0.0-test", NEVER).unwrap();
    let about = About {
        os: "macos",
        os_version: "15.3".into(),
        channel: Channel::Direct,
    };
    let usage = rest.usage().clone();
    let task = tokio::spawn(Sender::new(rest.clone(), about, every).run());
    Rig {
        mock,
        rest,
        usage,
        task,
    }
}

fn id(text: &str) -> InstallId {
    InstallId::parse(text).unwrap()
}

fn failed(status: u16) -> AppEvent {
    AppEvent::Failed(Failure::Create {
        status: Some(status),
    })
}

impl Rig {
    fn requests(&self) -> Vec<LoggedRequest> {
        self.mock
            .control()
            .request_log()
            .into_iter()
            .filter(|r| r.path == "/v1/app/events")
            .collect()
    }

    /// Waits until `n` requests with events have arrived.
    async fn arrived(&self, n: usize) -> Vec<LoggedRequest> {
        let end = Instant::now() + WAIT;
        while self.requests().len() < n {
            assert!(Instant::now() < end, "{} of {n}", self.requests().len());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        self.requests()
    }

    /// The flush blocks, as at quit.
    async fn flush(&self, limit: Duration) -> Duration {
        let usage = self.usage.clone();
        let begun = Instant::now();
        tokio::task::spawn_blocking(move || usage.flush(limit))
            .await
            .unwrap();
        begun.elapsed()
    }
}

fn body(r: &LoggedRequest) -> Value {
    serde_json::from_slice(&r.body).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn body_and_headers() {
    let r = rig(NEVER).await;
    r.usage.share_as(Some(id(ID)));
    r.usage.record(
        AppEvent::AppOpened {
            first_run: true,
            displays: 2,
        },
        AT,
    );
    let first = r.arrived(1).await.remove(0);
    assert_eq!(first.method, "POST");
    assert_eq!(first.header("content-type"), Some("application/json"));
    assert_eq!(first.header("x-app-version"), Some("2.0.0-test"));
    for absent in ["authorization", "x-install-token", "cookie", "user-agent"] {
        assert_eq!(first.header(absent), None, "{absent}");
    }
    assert_eq!(
        body(&first),
        json!({
            "install": ID,
            "app_version": "2.0.0-test",
            "os": "macos",
            "os_version": "15.3",
            "channel": "direct",
            "events": [
                { "name": "app_opened", "props": { "first_run": true, "displays": 2 }, "at": AT },
            ],
        })
    );
    // An event without properties, and one whose kind has a value of its own.
    r.usage.record(AppEvent::RecapCopied {}, AT + 1);
    r.usage.record(failed(429), AT + 2);
    r.flush(WAIT).await;
    assert_eq!(
        body(&r.requests()[1])["events"],
        json!([
            { "name": "recap_copied", "props": {}, "at": AT + 1 },
            { "name": "failed", "props": { "what": "create", "status": 429 }, "at": AT + 2 },
        ])
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn nothing_is_taken_or_sent_without_an_id() {
    let r = rig(Duration::ZERO).await;
    r.usage.record(AppEvent::RecapCopied {}, AT);
    r.usage.share_as(None);
    r.usage.record(AppEvent::RecapCopied {}, AT);
    assert!(
        r.flush(WAIT).await < Duration::from_secs(1),
        "nothing to wait for"
    );
    // A yes afterwards does not bring them back.
    r.usage.share_as(Some(id(ID)));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert!(r.requests().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn no_install_id_header_without_a_yes() {
    let r = rig(NEVER).await;
    let ids = ["\u{1F44D}".to_string()];
    let created = r.rest.create_session(&ids).await.unwrap();
    r.usage.share_as(Some(id(ID)));
    r.rest.create_session(&ids).await.unwrap();
    // On the creation of a session only.
    let token = Token::new(created.token.expose());
    r.rest
        .end_session(&created.session_id, &token)
        .await
        .unwrap();
    r.usage.share_as(None);
    r.rest.create_session(&ids).await.unwrap();
    let sent: Vec<_> = r
        .mock
        .control()
        .request_log()
        .iter()
        .map(|r| {
            (
                r.method.clone(),
                r.header("x-install-token").map(String::from),
            )
        })
        .collect();
    let post = |id: Option<&str>| ("POST".to_string(), id.map(String::from));
    assert_eq!(
        sent,
        [
            post(None),
            post(Some(ID)),
            ("DELETE".to_string(), None),
            post(None)
        ]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn unlinking_a_session_is_a_delete_with_its_token() {
    let r = rig(NEVER).await;
    r.usage.share_as(Some(id(ID)));
    let ids = ["\u{1F44D}".to_string()];
    let s = r.rest.create_session(&ids).await.unwrap();
    r.rest
        .unlink_install(&s.session_id, &s.token)
        .await
        .unwrap();
    let last = r.mock.control().request_log().pop().unwrap();
    assert_eq!(last.method, "DELETE");
    assert_eq!(last.path, format!("/v1/sessions/{}/install", s.session_id));
    let bearer = format!("Bearer {}", s.token.expose());
    assert_eq!(last.header("authorization"), Some(bearer.as_str()));
    assert_eq!(last.header("x-app-version"), Some("2.0.0-test"));
    assert_eq!(last.header("x-install-token"), None);
    assert!(last.body.is_empty());

    r.mock
        .control()
        .fail_rest(RestRoute::Install, 1, RestFault::problem(500));
    let err = r.rest.unlink_install(&s.session_id, &s.token).await;
    assert_eq!(err.unwrap_err().status(), Some(500));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_500_changes_nothing() {
    let r = rig(Duration::ZERO).await;
    r.usage.share_as(Some(id(ID)));
    for status in [500, 429] {
        r.mock
            .control()
            .fail_rest(RestRoute::Events, 1, RestFault::problem(status));
        let before = r.requests().len();
        r.usage.record(failed(status), AT);
        r.arrived(before + 1).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(r.requests().len(), before + 1, "dropped, not sent again");
    }
    // It goes on with the next event, and that one alone.
    r.usage.record(AppEvent::RecapCopied {}, AT);
    let last = r.arrived(3).await.remove(2);
    assert_eq!(body(&last)["events"].as_array().unwrap().len(), 1);
    assert!(!r.task.is_finished());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_that_is_gone_changes_nothing() {
    let r = rig(Duration::ZERO).await;
    let usage = r.usage.clone();
    r.mock.shutdown().await;
    usage.share_as(Some(id(ID)));
    for _ in 0..3 {
        usage.record(AppEvent::RecapCopied {}, AT);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert!(!r.task.is_finished());
}

#[tokio::test(flavor = "multi_thread")]
async fn switching_off_drops_the_queue() {
    let r = rig(NEVER).await;
    r.usage.share_as(Some(id(ID)));
    r.usage.record(failed(1), AT);
    r.arrived(1).await;
    // Waits for its turn, then nobody wants it any more.
    r.usage.record(failed(2), AT);
    r.usage.share_as(None);
    r.flush(WAIT).await;
    assert_eq!(r.requests().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_id_never_gets_the_events_of_the_old_one() {
    let r = rig(NEVER).await;
    r.usage.share_as(Some(id(ID)));
    r.usage.record(failed(1), AT);
    r.arrived(1).await;
    r.usage.record(failed(2), AT);
    r.usage.share_as(None);
    r.usage.share_as(Some(id(OTHER)));
    r.usage.record(failed(3), AT);
    // The same ID again is no change.
    r.usage.share_as(Some(id(OTHER)));
    r.flush(WAIT).await;
    let last = body(&r.requests()[1]);
    assert_eq!(last["install"], OTHER);
    assert_eq!(last["events"].as_array().unwrap().len(), 1);
    assert_eq!(last["events"][0]["props"]["status"], 3);
}

/// The server never answers; the no ends the request, so the sender is free for what comes after.
#[tokio::test(flavor = "multi_thread")]
async fn switching_off_ends_a_request_under_way() {
    let r = rig(Duration::ZERO).await;
    r.mock
        .control()
        .fail_rest(RestRoute::Events, 1, RestFault::delay(NEVER));
    r.usage.share_as(Some(id(ID)));
    r.usage.record(failed(1), AT);
    r.arrived(1).await;
    r.usage.share_as(None);
    r.usage.share_as(Some(id(OTHER)));
    r.usage.record(failed(2), AT);
    let next = r.arrived(2).await.remove(1);
    assert_eq!(body(&next)["install"], OTHER);
}

#[tokio::test(flavor = "multi_thread")]
async fn sent_at_most_once_per_interval() {
    let every = Duration::from_millis(400);
    let r = rig(every).await;
    r.usage.share_as(Some(id(ID)));
    r.usage.record(failed(1), AT);
    r.arrived(1).await;
    let first = Instant::now();
    for n in 2..5 {
        r.usage.record(failed(n), AT);
    }
    let second = r.arrived(2).await.remove(1);
    // The first request left a little before it was seen.
    assert!(first.elapsed() >= every - Duration::from_millis(100));
    assert_eq!(body(&second)["events"].as_array().unwrap().len(), 3);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_queue_and_the_request_are_bounded() {
    let r = rig(Duration::ZERO).await;
    // Filled at once, before the sender gets the lock between two events: it is held off by a slow answer.
    r.mock.control().fail_rest(
        RestRoute::Events,
        1,
        RestFault::delay(Duration::from_millis(500)),
    );
    r.usage.share_as(Some(id(ID)));
    r.usage.record(failed(0), AT);
    r.arrived(1).await;
    // The longest event there is.
    let long = AppEvent::OverlayChecked {
        click_through: Capability::Unsupported,
        on_top: Capability::Unsupported,
        placement: Capability::Unsupported,
    };
    for _ in 0..MAX_QUEUED {
        r.usage.record(long.clone(), AT);
    }
    r.usage.record(AppEvent::InviteUsed { how: Invite::Qr }, AT);
    let sent = r.arrived(3).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(r.requests().len(), 3, "the 101st was not kept");
    for request in &sent[1..] {
        let events = body(request)["events"].as_array().unwrap().clone();
        assert_eq!(events.len(), MAX_BATCH);
        assert!(events.iter().all(|e| e["name"] == "overlay_checked"));
        // The endpoint takes 16 KB.
        assert!(request.body.len() < 12_000, "{}", request.body.len());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn quitting_sends_what_is_left_and_does_not_wait_long() {
    let r = rig(NEVER).await;
    r.usage.share_as(Some(id(ID)));
    r.usage.record(failed(1), AT);
    r.arrived(1).await;
    r.usage.record(failed(2), AT);
    r.flush(WAIT).await;
    assert_eq!(r.requests().len(), 2, "sent when the flush returns");

    // A server that does not answer holds the quit up for the limit, not longer.
    let r = rig(NEVER).await;
    r.mock
        .control()
        .fail_rest(RestRoute::Events, 1, RestFault::delay(NEVER));
    r.usage.share_as(Some(id(ID)));
    r.usage.record(failed(1), AT);
    let took = r.flush(Duration::from_millis(200)).await;
    assert!(took >= Duration::from_millis(200) && took < Duration::from_secs(2));
}

#[test]
fn an_install_id_is_a_uuid_and_does_not_show() {
    let made = InstallId::random();
    assert_eq!(InstallId::parse(made.expose()), Some(made.clone()));
    assert_ne!(made, InstallId::random());
    assert_eq!(id(&ID.to_uppercase()).expose(), ID);
    for bad in [
        "",
        "Lars's Mac",
        "0b8f6d5e6a1c4c559d2f3f1f0c9b7a10",
        "{0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a10}",
        "0b8f6d5e-6a1c-4c55-9d2f-3f1f0c9b7a1g",
    ] {
        assert_eq!(InstallId::parse(bad), None, "{bad}");
    }
    let usage = Usage::default();
    usage.share_as(Some(made.clone()));
    let shown = format!("{made:?} {usage:?}");
    assert!(!shown.contains(made.expose()), "{shown}");
}
