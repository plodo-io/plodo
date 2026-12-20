//! Net thread: the API calls and the vote stream.
//!
//! One OS thread, `plodo-net`, owns a current-thread tokio runtime and runs the driver of `plodo-api` (plan 4.6). The
//! UI thread never blocks and never sees a future: a handler for `Group::Network` turns effects into `DriverInput`
//! sent over a channel, and every event the driver reports comes back through a `deliver` function (in the app:
//! `AppHandle::update` with `dispatch(.., Intent::Session(event), ..)`).

use std::sync::OnceLock;
use std::thread::JoinHandle;

use plodo_api::config::Endpoints;
use plodo_api::driver::{ApiTransport, Driver, DriverInput, EventSink, SystemEnvironment};
use plodo_core::app::{AppEffect, Intent, State};
use plodo_core::machine::{Event, NetCmd};
use rune::Tx;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::app::Install;
use crate::effects::{Group, Handler, dispatch, register};
use crate::log;

/// The thread's name.
pub const THREAD_NAME: &str = "plodo-net";

/// Sends to the net thread. Cheap to clone; every clone feeds the same driver.
#[derive(Debug, Clone)]
pub struct NetHandle {
    tx: UnboundedSender<DriverInput>,
}

impl NetHandle {
    /// A handle over a bare channel (a test or a fake keeps the receiver).
    pub fn from_sender(tx: UnboundedSender<DriverInput>) -> Self {
        Self { tx }
    }

    /// Queues one input; `false` when the thread is gone. Never blocks.
    pub fn send(&self, input: DriverInput) -> bool {
        self.tx.send(input).is_ok()
    }

    /// Asks the driver to stop (no wait). `false` when the thread is already gone.
    pub fn shutdown(&self) -> bool {
        self.send(DriverInput::Cmd(NetCmd::Shutdown))
    }

    /// The handler for `Group::Network`, to be registered on the UI thread.
    pub fn handler(&self) -> Handler {
        let me = self.clone();
        make_handler(move |input| me.send(input))
    }
}

/// Forwards each driver event to the `deliver` function.
struct Deliver<F>(F);

impl<F: Fn(Event) + Send> EventSink for Deliver<F> {
    fn send(&mut self, event: Event) {
        (self.0)(event);
    }
}

/// Starts the thread `plodo-net` and returns the handle that feeds it.
///
/// `deliver` is called on the net thread, in order, once per event of the driver; it must not block.
/// Fails (with a message that holds no secret) when the HTTP clients, the runtime or the thread cannot be built.
pub fn start(
    endpoints: &Endpoints,
    app_version: &str,
    deliver: impl Fn(Event) + Send + 'static,
) -> Result<NetHandle, String> {
    let transport = ApiTransport::from_endpoints(endpoints, app_version)
        .map_err(|e| format!("could not build the HTTP clients: {e}"))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("could not build the net runtime: {e}"))?;
    let (tx, rx) = unbounded_channel();
    let driver = Driver::new(transport, Deliver(deliver), SystemEnvironment);
    let thread: std::io::Result<JoinHandle<()>> = std::thread::Builder::new()
        .name(THREAD_NAME.to_string())
        .spawn(move || runtime.block_on(driver.run(rx)));
    thread.map_err(|e| format!("could not start the net thread: {e}"))?;
    Ok(NetHandle { tx })
}

/// The handler: effects to driver inputs. A restored session's id and token go first (D21, "Restore before
/// Connect"), once per session id; they come from the state the handler is given and never reach the log.
fn make_handler(send: impl Fn(DriverInput) -> bool + 'static) -> Handler {
    let mut restored_id: Option<String> = None;
    Box::new(move |effect: &AppEffect, state: &State, _tx: &mut Tx| {
        let input = match effect {
            AppEffect::Net(cmd) => {
                if matches!(cmd, NetCmd::Connect)
                    && let (Some(session), Some(token)) =
                        (state.machine.session(), state.machine.token())
                    && restored_id.as_deref() != Some(session.id.as_str())
                {
                    let restore = DriverInput::Restore {
                        session_id: session.id.clone(),
                        token: plodo_api::rest::Token::new(token.to_string()),
                    };
                    if send(restore) {
                        restored_id = Some(session.id.clone());
                    }
                }
                DriverInput::Cmd(cmd.clone())
            }
            AppEffect::StartRetryTimer { secs } => DriverInput::StartRetryTimer { secs: *secs },
            AppEffect::CancelRetryTimer => DriverInput::CancelRetryTimer,
            _ => return,
        };
        if !send(input) {
            log::warn("the net thread is gone: a network effect was dropped");
        }
    })
}

static NET: OnceLock<NetHandle> = OnceLock::new();

/// Stops the driver (sends its shutdown input, does not wait). Nobody calls it yet.
pub fn shutdown() {
    if let Some(h) = NET.get() {
        h.shutdown();
    }
}

/// Starts the net thread and registers its handler. Nothing in a headless run.
pub fn install(ctx: &Install) {
    if ctx.headless {
        return;
    }
    let endpoints = match Endpoints::from_env() {
        Ok(e) => e,
        Err(e) => {
            log::warn(&format!("no network: {e}"));
            return;
        }
    };
    let app = ctx.app.clone();
    let deliver = move |event: Event| {
        app.update(move |s, tx| dispatch(s, Intent::Session(event), tx));
    };
    let handle = match start(&endpoints, env!("CARGO_PKG_VERSION"), deliver) {
        Ok(h) => h,
        Err(e) => {
            log::warn(&format!("no network: {e}"));
            return;
        }
    };
    let _ = NET.set(handle.clone());
    // The registry is thread-local: register on the UI thread, in call order before the restore lands.
    ctx.app
        .update(move |_, _| register(Group::Network, handle.handler()));
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::sync::mpsc::{Receiver, channel};
    use std::time::{Duration, Instant};

    use plodo_core::app::Restored;
    use plodo_core::machine::{Phase, Pill};
    use plodo_core::session::{Session, VoteOption};

    use super::*;

    const WAIT: Duration = Duration::from_secs(5);

    /// A std-only HTTP/1.1 call to the stub on localhost (`url` is `http://127.0.0.1:port`).
    fn http_post(url: &str, path: &str, bearer: Option<&str>, body: &str) -> (u16, String) {
        let addr = url.trim_start_matches("http://");
        let mut s = TcpStream::connect(addr).expect("connect to the stub");
        s.set_read_timeout(Some(WAIT)).unwrap();
        let auth = bearer.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
        let req = format!(
            "POST {path} HTTP/1.1\r\nHost: {addr}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        s.write_all(req.as_bytes()).unwrap();
        let mut out = String::new();
        let _ = s.read_to_string(&mut out);
        let status = out
            .split(' ')
            .nth(1)
            .and_then(|c| c.parse().ok())
            .unwrap_or(0);
        let body = out
            .split_once("\r\n\r\n")
            .map_or("", |(_, b)| b)
            .to_string();
        (status, body)
    }

    /// The test's stand-in for the UI thread: events arrive on a channel, this thread dispatches them.
    struct Ui {
        state: State,
        tx: Tx,
        rx: Receiver<Event>,
    }

    impl Ui {
        fn pump_until(&mut self, what: &str, done: impl Fn(&State) -> bool) {
            let end = Instant::now() + WAIT;
            while !done(&self.state) {
                assert!(Instant::now() < end, "timed out waiting for: {what}");
                if let Ok(ev) = self.rx.recv_timeout(Duration::from_millis(20)) {
                    dispatch(&mut self.state, Intent::Session(ev), &mut self.tx);
                }
            }
        }
    }

    fn flow_once() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let mock = rt
            .block_on(plodo_mock::start(plodo_mock::Config::default()))
            .unwrap();
        let ep = Endpoints {
            api: mock.api_url(),
            stream: mock.stream_url(),
        };
        let (etx, erx) = channel();
        let etx = std::sync::Mutex::new(etx);
        let handle = start(&ep, "0.0.0-test", move |e| {
            let _ = etx.lock().unwrap().send(e);
        })
        .unwrap();
        // Handlers are thread-local: this test thread is the UI thread.
        register(Group::Network, handle.handler());
        let mut ui = Ui {
            state: State::new(),
            tx: Tx::default(),
            rx: erx,
        };
        let id = plodo_core::emoji::PALETTE[0].id.to_string();
        dispatch(
            &mut ui.state,
            Intent::ChooseEmoji { slot: 0, id },
            &mut ui.tx,
        );
        dispatch(&mut ui.state, Intent::Start, &mut ui.tx);
        ui.pump_until("route Session and pill Connected", |s| {
            s.route == plodo_core::app::Route::Session && s.pill() == Pill::Connected
        });
        let session_id = ui.state.session().unwrap().id.clone();
        // An audience member joins and votes through the stub's REST API.
        let (st, body) = http_post(
            &mock.api_url(),
            &format!("/v1/sessions/{session_id}/audience"),
            None,
            "",
        );
        assert_eq!(st, 200, "join: {body}");
        let tok = body
            .split_once("\"token\":\"")
            .and_then(|(_, r)| r.split('"').next())
            .expect("an audience token")
            .to_string();
        let emoji = ui.state.session().unwrap().options[0].emoji.clone();
        let (st, _) = http_post(
            &mock.api_url(),
            &format!("/v1/sessions/{session_id}/votes"),
            Some(&tok),
            &format!("{{\"vote\":\"{emoji}\"}}"),
        );
        assert!((200..300).contains(&st), "vote status {st}");
        ui.pump_until("the count rises", |s| {
            s.session().is_some_and(|x| x.options[0].count == 1)
        });
        dispatch(&mut ui.state, Intent::EndSession { now: 0 }, &mut ui.tx);
        ui.pump_until("back to Setup", |s| {
            s.machine.phase() == Phase::NoSession && s.route == plodo_core::app::Route::Setup
        });
        handle.shutdown();
        rt.block_on(mock.shutdown());
    }

    #[test]
    fn net_flow_against_the_stub() {
        flow_once();
    }

    #[test]
    fn net_restored_session_sends_the_token_before_connect() {
        let (tx, mut rx) = unbounded_channel();
        let handle = NetHandle::from_sender(tx);
        register(Group::Network, handle.handler());
        let mut state = State::new();
        let mut ui_tx = Tx::default();
        let session = Session {
            id: "sess-1".into(),
            options: vec![VoteOption {
                emoji: "\u{1F44D}".into(),
                count: 0,
            }],
        };
        let restored = Restored {
            celebrate: false,
            display: None,
            session: Some((session, "e30.eyJleHAiOjk5OTk5OTk5OTl9.sig".into())),
            now: 0,
            t: f64::NAN,
        };
        dispatch(&mut state, Intent::Restore(restored), &mut ui_tx);
        let mut got = Vec::new();
        while let Ok(i) = rx.try_recv() {
            got.push(i);
        }
        let restore = got.iter().position(
            |i| matches!(i, DriverInput::Restore { session_id, .. } if session_id == "sess-1"),
        );
        let connect = got
            .iter()
            .position(|i| matches!(i, DriverInput::Cmd(NetCmd::Connect)));
        let (r, c) = (
            restore.expect("Restore sent"),
            connect.expect("Connect sent"),
        );
        assert!(r < c, "Restore must come before Connect: {got:?}");
        assert!(
            !format!("{got:?}").contains("eyJleHAi"),
            "a token reached a Debug string"
        );
    }

    #[test]
    fn net_dropped_thread_does_not_panic() {
        // The dropped-effect warning goes to the process-wide log sink the log tests assert on.
        let _g = crate::log::tests::serial();
        let (tx, rx) = unbounded_channel::<DriverInput>();
        drop(rx);
        let handle = NetHandle::from_sender(tx);
        assert!(!handle.shutdown());
        register(Group::Network, handle.handler());
        let mut state = State::new();
        let mut ui_tx = Tx::default();
        let id = plodo_core::emoji::PALETTE[0].id.to_string();
        dispatch(&mut state, Intent::ChooseEmoji { slot: 0, id }, &mut ui_tx);
        dispatch(&mut state, Intent::Start, &mut ui_tx);
    }
}
