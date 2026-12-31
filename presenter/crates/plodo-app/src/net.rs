//! Net thread: the API calls and the vote stream.
//!
//! One OS thread, `plodo-net`, owns a current-thread tokio runtime and runs the driver of `plodo-api` (plan 4.6). The
//! UI thread never blocks and never sees a future: a handler for `Group::Network` turns effects into `DriverInput`
//! sent over a channel, and every event the driver reports comes back through a `deliver` function (in the app:
//! `AppHandle::update` with `dispatch(.., Intent::Session(event), ..)`).
//!
//! The sender of the usage events runs beside the driver on the same runtime (`usage.rs`); it is quiet until the presenter says yes.

use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use plodo_api::config::Endpoints;
use plodo_api::driver::{ApiTransport, Driver, DriverInput, EventSink, SystemEnvironment};
use plodo_api::rest::Token;
use plodo_api::telemetry::{EVERY, QUIT_LIMIT, Sender, Usage};
use plodo_core::app::{AppEffect, Intent, State};
use plodo_core::machine::{Event, NetCmd};
use plodo_core::persist::PendingEnd;
use plodo_ui::screens::view_of;
use rune::Tx;
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

use crate::app::Install;
use crate::effects::{Group, Handler, dispatch, register};
use crate::{log, usage};

/// The thread's name.
pub const THREAD_NAME: &str = "plodo-net";

/// Sends to the net thread. Cheap to clone; every clone feeds the same driver.
#[derive(Debug, Clone)]
pub struct NetHandle {
    tx: UnboundedSender<DriverInput>,
    usage: Usage,
    /// Disconnects when the thread has ended.
    done: Option<Arc<Mutex<Receiver<()>>>>,
}

impl NetHandle {
    /// A handle over a bare channel (a test or a fake keeps the receiver).
    pub fn from_sender(tx: UnboundedSender<DriverInput>) -> Self {
        Self {
            tx,
            usage: Usage::default(),
            done: None,
        }
    }

    /// The usage events that wait, and the ID they go out under.
    pub fn usage(&self) -> &Usage {
        &self.usage
    }

    /// Queues one input; `false` when the thread is gone. Never blocks.
    pub fn send(&self, input: DriverInput) -> bool {
        self.tx.send(input).is_ok()
    }

    /// Tries again to end sessions whose DELETE was not answered.
    pub fn retry_ends(&self, ends: Vec<PendingEnd>) {
        for end in ends {
            self.send(DriverInput::RetryEnd {
                token: Token::new(end.token()),
                session_id: end.session_id,
            });
        }
    }

    /// Asks the driver to stop (no wait). `false` when the thread is already gone.
    pub fn shutdown(&self) -> bool {
        self.send(DriverInput::Cmd(NetCmd::Shutdown))
    }

    /// Connects this thread's `dispatch` with the net thread: its network effects and the usage events. UI thread only.
    pub fn connect(&self, answer: impl Fn(Event) + 'static) {
        register(Group::Network, self.handler_answering(answer));
        usage::register(self.usage.clone());
    }

    /// The handler for `Group::Network`, to be registered on the UI thread.
    pub fn handler(&self) -> Handler {
        self.handler_answering(|_| {})
    }

    /// The same; `answer` gets what the net thread would have said, when it is not there to take a request. It must not
    /// call `dispatch` at once.
    pub fn handler_answering(&self, answer: impl Fn(Event) + 'static) -> Handler {
        let me = self.clone();
        make_handler(move |input| {
            let answered = unsent(&input);
            let sent = me.send(input);
            if let (false, Some(event)) = (sent, answered) {
                answer(event);
            }
            sent
        })
    }

    /// For quitting: sends the usage events that wait and stops the thread, which first gives a DELETE under way a moment.
    /// Returns after `limit` at the latest.
    pub fn finish(&self, limit: Duration) {
        let end = Instant::now() + limit;
        self.usage.flush(limit);
        self.shutdown();
        if let Some(done) = &self.done {
            let done = done.lock().unwrap_or_else(|e| e.into_inner());
            let _ = done.recv_timeout(end.saturating_duration_since(Instant::now()));
        }
    }
}

/// What answers a request that cannot be handed to the net thread, so that nothing waits for ever.
fn unsent(input: &DriverInput) -> Option<Event> {
    match input {
        // A new session, or the stream of a restored one.
        DriverInput::Cmd(NetCmd::CreateSession(_) | NetCmd::Connect) => Some(Event::NetUnavailable),
        DriverInput::Cmd(NetCmd::CheckServer) => Some(Event::ServerChecked { reachable: false }),
        _ => None,
    }
}

/// Forwards each driver event to the `deliver` function.
struct Deliver<F, G>(F, G);

impl<F: Fn(Event) + Send, G: Fn(&str) + Send> EventSink for Deliver<F, G> {
    fn send(&mut self, event: Event) {
        (self.0)(event);
    }

    fn ended(&mut self, session_id: &str) {
        (self.1)(session_id);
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
    start_keeping(endpoints, app_version, deliver, |_| {})
}

/// [`start`], with `ended` told (on the net thread) each session whose DELETE the server has answered.
pub fn start_keeping(
    endpoints: &Endpoints,
    app_version: &str,
    deliver: impl Fn(Event) + Send + 'static,
    ended: impl Fn(&str) + Send + 'static,
) -> Result<NetHandle, String> {
    let transport = ApiTransport::from_endpoints(endpoints, app_version)
        .map_err(|e| format!("could not build the HTTP clients: {e}"))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("could not build the net runtime: {e}"))?;
    let (tx, rx) = unbounded_channel();
    let rest = transport.rest().clone();
    let usage = rest.usage().clone();
    let sender = Sender::new(rest, usage::about(), EVERY);
    let driver = Driver::new(transport, Deliver(deliver, ended), SystemEnvironment);
    let (stopped, done) = std::sync::mpsc::channel::<()>();
    let thread: std::io::Result<JoinHandle<()>> = std::thread::Builder::new()
        .name(THREAD_NAME.to_string())
        .spawn(move || {
            // Dropped when the thread ends.
            let _stopped = stopped;
            runtime.spawn(sender.run());
            // The sender ends with the driver.
            runtime.block_on(driver.run(rx));
        });
    thread.map_err(|e| format!("could not start the net thread: {e}"))?;
    let done = Some(Arc::new(Mutex::new(done)));
    Ok(NetHandle { tx, usage, done })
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
                        token: Token::new(token.to_string()),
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

/// Stops the driver (sends its shutdown input, does not wait).
pub fn shutdown() {
    if let Some(h) = NET.get() {
        h.shutdown();
    }
}

/// Hands the net thread the DELETEs that an earlier run did not get answered.
pub(crate) fn retry_ends(ends: Vec<PendingEnd>) {
    if let Some(h) = NET.get() {
        h.retry_ends(ends);
    }
}

/// Asks whether the server can be reached: at start, and whenever the window is opened. Nothing in a headless run.
pub fn check_server() {
    if let Some(h) = NET.get() {
        h.send(DriverInput::Cmd(NetCmd::CheckServer));
    }
}

/// For the app to call at quit: sends what waits (usage events, a DELETE under way) and stops the thread, in 2 seconds at
/// most; at once when nothing waits.
pub fn finish() {
    if let Some(h) = NET.get() {
        h.finish(QUIT_LIMIT);
        // An end that was answered during those seconds is taken off the disk.
        crate::persist::flush();
    }
}

thread_local! {
    /// The sample in which a reaction last moved the room.
    static MOVED: std::cell::Cell<Option<u64>> = const { std::cell::Cell::new(None) };
}

/// One event of the driver, on the UI thread. No input caused it, so Rune would show a toast, an alert or a screen it brings
/// without its transition unless asked to animate.
fn deliver_event(s: &mut State, event: Event, tx: &mut Tx) {
    let shown = (
        s.copied(),
        s.alert().is_some(),
        view_of(s),
        std::mem::discriminant(&s.pill()),
    );
    let vote = matches!(event, Event::Vote { .. });
    dispatch(s, Intent::Session(event), tx);
    // Reactions move the numbers and the bars at most once in a sample, however many there are.
    let moves = vote && MOVED.replace(Some(s.clock().to_bits())) != Some(s.clock().to_bits());
    if moves
        || (
            s.copied(),
            s.alert().is_some(),
            view_of(s),
            std::mem::discriminant(&s.pill()),
        ) != shown
    {
        tx.animated();
    }
}

/// Starts the net thread and registers its handler. Nothing in a headless run. Without a thread the app still opens, and a
/// request is answered as failed.
pub fn install(ctx: &Install) {
    if ctx.headless {
        return;
    }
    let app = ctx.app.clone();
    let deliver = move |event: Event| {
        app.update(move |s, tx| deliver_event(s, event, tx));
    };
    let started = Endpoints::from_env()
        .map_err(|e| e.to_string())
        .and_then(|endpoints| {
            start_keeping(
                &endpoints,
                env!("CARGO_PKG_VERSION"),
                deliver.clone(),
                crate::persist::settle_end,
            )
        });
    let handle = started.unwrap_or_else(|e| {
        log::warn(&format!("no network: {e}"));
        NetHandle::from_sender(unbounded_channel().0)
    });
    let _ = NET.set(handle.clone());
    // The registry is thread-local: register on the UI thread. The restore is started later (app.rs, INSTALLERS).
    ctx.app.update(move |_, _| handle.connect(deliver));
    check_server();
}

#[cfg(test)]
mod tests {

    use plodo_core::app::Restored;

    use plodo_core::session::{Session, VoteOption};

    use super::*;
    use plodo_core::app::apply;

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
            talk: None,
            session_lost: None,
            recap: None,
            celebrate: false,
            pinned: false,
            layout: plodo_core::layout::Layout::default(),
            glow: true,
            density: Default::default(),
            display: None,
            session: Some((session, "e30.eyJleHAiOjk5OTk5OTk5OTl9.sig".into())),
            now: 0,
            t: f64::NAN,
            tour_seen: true,
            share: plodo_core::app::Share::No,
            install: None,
            new_installation: false,
            unreadable: false,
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

    #[test]
    fn net_without_a_thread_start_is_answered_as_failed() {
        let (tx, rx) = unbounded_channel::<DriverInput>();
        drop(rx);
        let answers: std::rc::Rc<std::cell::RefCell<Vec<Event>>> = Default::default();
        let got = answers.clone();
        register(
            Group::Network,
            NetHandle::from_sender(tx).handler_answering(move |e| got.borrow_mut().push(e)),
        );
        let mut state = State::new();
        let mut ui_tx = Tx::default();
        let id = plodo_core::emoji::PALETTE[0].id.to_string();
        dispatch(&mut state, Intent::ChooseEmoji { slot: 0, id }, &mut ui_tx);
        dispatch(&mut state, Intent::Start, &mut ui_tx);
        assert!(state.is_starting());
        let answered: Vec<Event> = answers.borrow_mut().drain(..).collect();
        for e in answered {
            dispatch(&mut state, Intent::Session(e), &mut ui_tx);
        }
        assert!(!state.is_starting(), "not stuck on Starting");
        assert!(state.alert().is_some());
    }

    #[test]
    fn a_toast_from_the_network_asks_to_be_animated() {
        let mut s = State::new();
        let e = &plodo_core::emoji::PALETTE[0];
        apply(
            &mut s,
            Intent::ChooseEmoji {
                slot: 0,
                id: e.id.to_string(),
            },
        );
        apply(&mut s, Intent::Start);
        let ok = Event::CreateOk {
            session_id: "ABC-DEF".into(),
            token: "t".into(),
        };
        deliver_event(&mut s, ok, &mut Tx::default());
        let mut tx = Tx::default();
        deliver_event(&mut s, Event::StreamOpened, &mut tx);
        assert!(tx.requested().animated(), "the dot changes colour");
        let mut tx = Tx::default();
        deliver_event(&mut s, Event::StreamEnded { jitter: 0.5 }, &mut tx);
        assert_eq!(s.alert(), None, "not yet: it may be back in a moment");
        for t in 0..12 {
            apply(&mut s, Intent::Sample { t: f64::from(t) });
        }
        assert_eq!(s.alert(), Some("Connection lost"));
        let mut tx = Tx::default();
        deliver_event(&mut s, Event::StreamOpened, &mut tx);
        assert_eq!(s.alert(), None);
        assert!(tx.requested().animated());
    }

    #[test]
    fn a_new_screen_brought_by_the_network_asks_to_be_animated() {
        let mut s = State::new();
        let e = &plodo_core::emoji::PALETTE[0];
        let choose = Intent::ChooseEmoji {
            slot: 0,
            id: e.id.to_string(),
        };
        apply(&mut s, choose);
        apply(&mut s, Intent::Start);
        let asked = |s: &mut State, event| {
            let mut tx = Tx::default();
            deliver_event(s, event, &mut tx);
            tx.requested().animated()
        };
        let ok = Event::CreateOk {
            session_id: "ABC-DEF".into(),
            token: "t".into(),
        };
        assert!(asked(&mut s, ok), "the waiting screen");
        let vote = || Event::Vote {
            emoji: e.id.to_string(),
        };
        assert!(asked(&mut s, vote()), "the first reaction");
        // One in a sample moves; a flood does not animate every one of them.
        apply(&mut s, Intent::Sample { t: 1.0 });
        assert!(asked(&mut s, vote()), "the numbers move");
        assert!(!asked(&mut s, vote()), "not twice in one sample");
        apply(&mut s, Intent::Sample { t: 1.5 });
        assert!(asked(&mut s, vote()), "again in the next");
    }
}
