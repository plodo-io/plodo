//! Session state machine (plan 5.3): one pure function, `step`, from machine and event to effects.
//!
//! Transition table (phase / stream state; anything not listed is ignored and changes nothing):
//!
//! | event                  | from                       | to                                              | effects                          |
//! |------------------------|----------------------------|-------------------------------------------------|----------------------------------|
//! | UserCreate             | NoSession                  | Creating                                        | Net(CreateSession)               |
//! | CreateOk               | Creating                   | Active / Connecting                             | Persist, Net(Connect)            |
//! | CreateFailed           | Creating                   | NoSession + notice                              |                                  |
//! | AppStart (live token)  | NoSession                  | Active / Connecting                             | Net(Connect)                     |
//! | AppStart (expired)     | NoSession                  | NoSession + notice (M3)                         | Persist                          |
//! | StreamOpened           | Active                     | stream Connected                                | CancelRetryTimer if retrying     |
//! | StreamProved           | Active                     | backoff reset                                   |                                  |
//! | StreamEnded            | Active                     | stream Retrying (B19)                  | StartRetryTimer                  |
//! | StreamLost             | Active, Ending             | gap flag set (B19)                              |                                  |
//! | StreamIdleTimeout      | Active                     | stream Connecting, gap flag set, no backoff step | CancelRetryTimer, Net(Connect)   |
//! | StreamRefused (live token) | Active                 | as StreamEnded (D2)                             | StartRetryTimer                  |
//! | StreamRefused (expired) | Active                    | NoSession + notice (M3, D2)                     | CancelRetryTimer, Disconnect, Persist |
//! | Tick                   | Active                     | Retrying in_secs - 1                            |                                  |
//! | RetryTimerFired        | Active         (Retrying)  | stream Connecting                               | Net(Connect)                     |
//! | Reconnect              | Active         (any stream state) | stream Connecting                         | CancelRetryTimer, Net(Connect)   |
//! | Vote (counted)         | Active                     | count + 1                                       | Persist, Spawn                   |
//! | Terminate              | Active                     | NoSession + notice "Session was closed" (B14)   | CancelRetryTimer, Disconnect, Persist |
//! | UserEnd (live token)   | Active                     | NoSession, silent: the DELETE runs behind       | Net(EndSession), CancelRetryTimer, Disconnect, Persist |
//! | UserEnd (expired)      | Active                     | NoSession + notice (M3), no DELETE              | CancelRetryTimer, Disconnect, Persist |
//! | EndFailed              | any                        | unchanged: the DELETE failed, only counted (B11)        |                                  |
//! | Other (stream event)   | any                        | unchanged (F10)                                 |                                  |

use crate::app::strings;
use crate::backoff::Backoff;
use crate::jwt;
use crate::session::{Session, VoteOption};

/// Notice shown after `terminate` (B14).
pub const NOTICE_TERMINATED: &str = "Session was closed";
// OPEN: the plan fixes no text for these two notices; the wording is mine.
/// Notice when create fails without a ProblemDetails title.
pub const NOTICE_CREATE_FAILED: &str = "Could not create the session";
/// Notice when the host token has expired (M3).
pub const NOTICE_TOKEN_EXPIRED: &str = "Session expired";

/// Where the session is in its life.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// No session.
    NoSession,
    /// Create request in flight.
    Creating,
    /// Session exists.
    Active,
}

/// State of the event stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamState {
    /// No stream wanted.
    Idle,
    /// Connecting, not yet open.
    Connecting,
    /// Open (HTTP 200, event-stream).
    Connected,
    /// Waiting to retry.
    Retrying {
        /// Seconds left until the retry.
        in_secs: u32,
    },
    /// Stream closed and not retrying.
    Closed,
}

/// What the status pill shows (B9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pill {
    /// No session.
    Ready,
    /// No session, and the server cannot be reached.
    Offline,
    /// A session is being created.
    Starting,
    /// Connecting to the stream.
    Connecting,
    /// Stream open.
    Connected,
    /// Waiting to retry.
    Reconnecting {
        /// Seconds left until the retry.
        in_secs: u32,
    },
}

impl Pill {
    /// The text on the pill.
    pub fn label(&self) -> String {
        match self {
            Pill::Ready => "Ready".to_string(),
            Pill::Offline => "No connection".to_string(),
            Pill::Starting => "Starting\u{2026}".to_string(),
            Pill::Connecting => "Connecting\u{2026}".to_string(),
            Pill::Connected => "Connected".to_string(),
            Pill::Reconnecting { in_secs } => format!("Reconnecting in {in_secs}s"),
        }
    }
}

/// A user-visible message line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// The text.
    pub text: String,
}

impl Notice {
    fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
}

/// Commands for the net thread (plan 4.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetCmd {
    /// POST a session with these emoji.
    CreateSession(Vec<String>),
    /// DELETE the session.
    EndSession,
    /// Open the event stream.
    Connect,
    /// Close the event stream.
    Disconnect,
    /// Ask whether the server can be reached; answered with [`Event::ServerChecked`].
    CheckServer,
    /// Stop the net thread.
    Shutdown,
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Whether the server answered when it was asked.
    ServerChecked {
        /// It did.
        reachable: bool,
    },
    /// The presenter has seen the warning about a gap. The next gap brings it back.
    DismissMissing,
    /// The user asks to create a session with these emoji.
    UserCreate {
        /// Chosen emoji.
        emoji_ids: Vec<String>,
    },
    /// Create succeeded.
    CreateOk {
        /// Server session id.
        session_id: String,
        /// Host JWT.
        token: String,
    },
    /// Create failed.
    CreateFailed {
        /// ProblemDetails title, if any.
        title: Option<String>,
        /// HTTP status, if any.
        status: Option<u16>,
    },
    /// App start with a restored session.
    AppStart {
        /// The restored session.
        session: Session,
        /// Its host token.
        token: String,
        /// Unix seconds.
        now: i64,
    },
    /// The stream opened.
    StreamOpened,
    /// The open stream delivered something or lasted a while: the connection is good again.
    StreamProved,
    /// The stream failed or closed.
    StreamEnded {
        /// Jitter number in [0, 1).
        jitter: f64,
    },
    /// The stream has stayed away past [`crate::app::LOST_ALERT_AFTER_S`].
    StreamLost,
    /// The stream ended by the client's own read timeout (proactive reconnect, D22): no marker, no backoff.
    ///
    /// The machine connects at once; if that connect does not open, the ordinary path applies.
    StreamIdleTimeout,
    /// The stream connect was answered 401 or 403 (decision D2).
    StreamRefused {
        /// Unix seconds.
        now: i64,
        /// Jitter number in [0, 1).
        jitter: f64,
    },
    /// The retry timer fired.
    RetryTimerFired,
    /// One second passed.
    Tick,
    /// The user presses reconnect.
    Reconnect,
    /// A `vote` stream event.
    Vote {
        /// Emoji of the vote.
        emoji: String,
    },
    /// A `terminate` stream event.
    Terminate,
    /// A stream event with any other name.
    Other {
        /// The event name.
        name: String,
    },
    /// The user asks to end the session.
    UserEnd {
        /// Unix seconds.
        now: i64,
    },
    /// The DELETE of an ended session failed (the driver may still be trying). The session stays ended.
    EndFailed {
        /// HTTP status, none for a transport error.
        status: Option<u16>,
    },
    /// The net thread is not there to take a request: only a restart helps.
    NetUnavailable,
    /// A session was saved, but it cannot be taken up again. `gone`: never, so it is forgotten; otherwise it stays saved
    /// for another launch.
    ResumeFailed { gone: bool },
    /// The user dismisses the notice.
    DismissNotice,
}

/// Something for the app to carry out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Send to the net thread.
    Net(NetCmd),
    /// Save the session (or its absence) and token.
    Persist,
    /// A counted vote: start a particle for this emoji.
    Spawn(String),
    /// Start the retry timer.
    StartRetryTimer {
        /// Seconds to wait.
        secs: u32,
    },
    /// Cancel the retry timer.
    CancelRetryTimer,
}

/// The session state machine.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionMachine {
    phase: Phase,
    stream: StreamState,
    session: Option<Session>,
    token: Option<String>,
    backoff: Backoff,
    notice: Option<Notice>,
    votes_may_be_missing: bool,
    /// The last time the server was asked, or written to, it did not answer.
    unreachable: bool,
    /// The connect after an idle timeout is the one free try: set by it, cleared by any open or end.
    free_try: bool,
    pending_options: Vec<String>,
}

impl Default for SessionMachine {
    fn default() -> Self {
        Self::new()
    }
}

impl SessionMachine {
    /// A machine with no session.
    pub fn new() -> Self {
        Self {
            phase: Phase::NoSession,
            stream: StreamState::Idle,
            session: None,
            token: None,
            backoff: Backoff::new(),
            notice: None,
            votes_may_be_missing: false,
            unreachable: false,
            free_try: false,
            pending_options: Vec::new(),
        }
    }

    /// Current phase.
    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Current stream state.
    pub fn stream(&self) -> StreamState {
        self.stream
    }

    /// The session, if any.
    pub fn session(&self) -> Option<&Session> {
        self.session.as_ref()
    }

    /// The host token, if any.
    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    /// The notice, if any.
    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    /// True while votes may have been lost in a stream gap (B19).
    pub fn votes_may_be_missing(&self) -> bool {
        self.votes_may_be_missing
    }

    /// True while a create request is in flight (B12). Ending does not wait for the server.
    pub fn is_busy(&self) -> bool {
        self.phase == Phase::Creating
    }

    /// True whenever a session exists (B9).
    pub fn can_reconnect(&self) -> bool {
        self.session.is_some()
    }

    /// What the status pill shows (B9).
    pub fn pill(&self) -> Pill {
        if self.phase == Phase::Creating {
            return Pill::Starting;
        }
        if self.session.is_none() {
            return if self.unreachable {
                Pill::Offline
            } else {
                Pill::Ready
            };
        }
        match self.stream {
            StreamState::Connected => Pill::Connected,
            StreamState::Retrying { in_secs } => Pill::Reconnecting { in_secs },
            StreamState::Closed => Pill::Reconnecting { in_secs: 0 },
            StreamState::Idle | StreamState::Connecting => Pill::Connecting,
        }
    }

    fn has_session(&self) -> bool {
        self.phase == Phase::Active
    }

    /// Back to NoSession; the effects close the stream and save the absence.
    fn drop_session(&mut self, notice: Option<Notice>) -> Vec<Effect> {
        self.phase = Phase::NoSession;
        self.stream = StreamState::Idle;
        self.session = None;
        self.token = None;
        self.backoff.reset();
        self.votes_may_be_missing = false;
        self.free_try = false;
        self.pending_options.clear();
        self.notice = notice;
        vec![
            Effect::CancelRetryTimer,
            Effect::Net(NetCmd::Disconnect),
            Effect::Persist,
        ]
    }

    fn start_session(&mut self, session: Session, token: String) -> Vec<Effect> {
        self.phase = Phase::Active;
        self.stream = StreamState::Connecting;
        self.session = Some(session);
        self.token = Some(token);
        self.backoff.reset();
        self.votes_may_be_missing = false;
        self.free_try = false;
        self.notice = None;
        vec![Effect::Net(NetCmd::Connect)]
    }
}

/// Applies one event and returns the effects to carry out. Total: never panics.
pub fn step(m: &mut SessionMachine, e: Event) -> Vec<Effect> {
    match e {
        Event::UserCreate { emoji_ids } => {
            if m.phase != Phase::NoSession {
                return vec![];
            }
            m.phase = Phase::Creating;
            m.notice = None;
            m.pending_options = emoji_ids.clone();
            vec![Effect::Net(NetCmd::CreateSession(emoji_ids))]
        }
        Event::CreateOk { session_id, token } => {
            if m.phase != Phase::Creating {
                return vec![];
            }
            let options = std::mem::take(&mut m.pending_options)
                .into_iter()
                .map(|emoji| VoteOption { emoji, count: 0 })
                .collect();
            let session = Session {
                id: session_id,
                options,
            };
            let mut fx = vec![Effect::Persist];
            fx.extend(m.start_session(session, token));
            fx
        }
        Event::CreateFailed { title, status } => {
            if m.phase != Phase::Creating {
                return vec![];
            }
            m.phase = Phase::NoSession;
            m.pending_options.clear();
            // No status and no title: the request never went out, and there is nothing to say about why.
            let text = match status {
                None if title.is_some() => strings::START_OFFLINE.to_string(),
                Some(500..) => strings::START_SERVER_TROUBLE.to_string(),
                _ => title
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| NOTICE_CREATE_FAILED.to_string()),
            };
            m.notice = Some(Notice::new(text));
            // No answer at all: the footer says so, until the server can be reached again.
            if status.is_none() {
                m.unreachable = true;
                vec![Effect::Net(NetCmd::CheckServer)]
            } else {
                vec![]
            }
        }
        Event::ServerChecked { reachable } => {
            m.unreachable = !reachable;
            vec![]
        }
        Event::DismissMissing => {
            m.votes_may_be_missing = false;
            vec![]
        }
        Event::AppStart {
            session,
            token,
            now,
        } => {
            if m.phase != Phase::NoSession {
                return vec![];
            }
            if jwt::is_expired(&token, now) {
                m.notice = Some(Notice::new(NOTICE_TOKEN_EXPIRED));
                return vec![Effect::Persist];
            }
            m.start_session(session, token)
        }
        Event::StreamOpened => {
            if !m.has_session() {
                return vec![];
            }
            let was_retrying = matches!(m.stream, StreamState::Retrying { .. });
            m.stream = StreamState::Connected;
            m.unreachable = false;
            m.free_try = false;
            if was_retrying {
                vec![Effect::CancelRetryTimer]
            } else {
                vec![]
            }
        }
        Event::StreamProved => {
            // Not on open: a server that answers and closes at once would otherwise be asked again every second.
            if m.has_session() {
                m.backoff.reset();
            }
            vec![]
        }
        Event::StreamEnded { jitter } => {
            if !m.has_session() {
                return vec![];
            }
            m.free_try = false;
            let secs = m.backoff.next_delay_secs(jitter).ceil().max(1.0) as u32;
            m.stream = StreamState::Retrying { in_secs: secs };
            vec![Effect::StartRetryTimer { secs }]
        }
        Event::StreamLost => {
            // Away for longer than the server holds reactions: some may really be gone. A shorter gap loses none.
            if m.has_session() {
                m.votes_may_be_missing = true;
            }
            vec![]
        }
        Event::StreamIdleTimeout => {
            if !m.has_session() {
                return vec![];
            }
            // Silence past the server's keep-alives: the connection was dead for a while, so votes may be lost.
            m.free_try = true;
            m.votes_may_be_missing = true;
            m.stream = StreamState::Connecting;
            vec![Effect::CancelRetryTimer, Effect::Net(NetCmd::Connect)]
        }
        Event::StreamRefused { now, jitter } => {
            if !m.has_session() {
                return vec![];
            }
            let expired = m.token.as_deref().is_none_or(|t| jwt::is_expired(t, now));
            if expired {
                m.drop_session(Some(Notice::new(NOTICE_TOKEN_EXPIRED)))
            } else {
                step(m, Event::StreamEnded { jitter })
            }
        }
        Event::Tick => {
            if let (true, StreamState::Retrying { in_secs }) = (m.has_session(), m.stream) {
                m.stream = StreamState::Retrying {
                    in_secs: in_secs.saturating_sub(1),
                };
            }
            vec![]
        }
        Event::RetryTimerFired => {
            if m.has_session() && matches!(m.stream, StreamState::Retrying { .. }) {
                m.stream = StreamState::Connecting;
                vec![Effect::Net(NetCmd::Connect)]
            } else {
                vec![]
            }
        }
        Event::Reconnect => {
            if !m.has_session() && m.unreachable {
                return vec![Effect::Net(NetCmd::CheckServer)];
            }
            if m.has_session()
                && matches!(
                    m.stream,
                    StreamState::Retrying { .. }
                        | StreamState::Closed
                        | StreamState::Connected
                        | StreamState::Connecting
                )
            {
                if m.stream == StreamState::Connected {
                    // The client ends its own stream (B9, B19): the one free try, first backoff step.
                    m.free_try = true;
                    m.backoff.reset();
                }
                m.stream = StreamState::Connecting;
                vec![Effect::CancelRetryTimer, Effect::Net(NetCmd::Connect)]
            } else {
                vec![]
            }
        }
        Event::Vote { emoji } => {
            if !m.has_session() {
                return vec![];
            }
            let counted = m.session.as_mut().is_some_and(|s| s.record_vote(&emoji));
            if counted {
                // OPEN: every counted vote gives a Persist effect (counts survive a restart, B19).
                vec![Effect::Persist, Effect::Spawn(emoji)]
            } else {
                vec![]
            }
        }
        Event::Terminate => {
            if m.has_session() {
                m.drop_session(Some(Notice::new(NOTICE_TERMINATED)))
            } else {
                vec![]
            }
        }
        Event::Other { name: _ } => vec![],
        Event::UserEnd { now } => {
            if m.phase != Phase::Active {
                return vec![];
            }
            let expired = m.token.as_deref().is_none_or(|t| jwt::is_expired(t, now));
            if expired {
                m.drop_session(Some(Notice::new(NOTICE_TOKEN_EXPIRED)))
            } else {
                // Optimistic: over for the presenter at once. The DELETE comes first, while the net thread has the token.
                let mut fx = vec![Effect::Net(NetCmd::EndSession)];
                fx.extend(m.drop_session(None));
                fx
            }
        }
        Event::EndFailed { status: _ } => vec![],
        Event::NetUnavailable => {
            if m.phase == Phase::Creating {
                m.phase = Phase::NoSession;
                m.pending_options.clear();
            }
            m.unreachable = true;
            m.notice = Some(Notice::new(strings::NEEDS_RESTART));
            vec![]
        }
        Event::ResumeFailed { gone } => {
            if m.phase != Phase::NoSession {
                return vec![];
            }
            m.notice = Some(Notice::new(strings::NOT_RESUMED));
            if gone { vec![Effect::Persist] } else { vec![] }
        }
        Event::DismissNotice => {
            m.notice = None;
            vec![]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};

    const NOW: i64 = 1_000_000;

    fn token(exp: i64) -> String {
        format!(
            "e30.{}.sig",
            URL_SAFE_NO_PAD.encode(format!("{{\"exp\":{exp}}}"))
        )
    }

    fn live() -> String {
        token(NOW + 3600)
    }

    fn emojis() -> Vec<String> {
        vec!["\u{1F44D}".into(), "\u{1F44E}".into(), "\u{1F600}".into()]
    }

    fn creating() -> SessionMachine {
        let mut m = SessionMachine::new();
        step(
            &mut m,
            Event::UserCreate {
                emoji_ids: emojis(),
            },
        );
        m
    }

    fn active() -> SessionMachine {
        let mut m = creating();
        step(
            &mut m,
            Event::CreateOk {
                session_id: "s1".into(),
                token: live(),
            },
        );
        m
    }

    fn connected() -> SessionMachine {
        let mut m = active();
        step(&mut m, Event::StreamOpened);
        m
    }

    fn ended() -> SessionMachine {
        let mut m = connected();
        step(&mut m, Event::UserEnd { now: NOW });
        m
    }

    fn count(m: &SessionMachine, i: usize) -> u64 {
        m.session().unwrap().options[i].count
    }

    #[test]
    fn b9_pill_and_reconnect() {
        let m = SessionMachine::new();
        assert_eq!(m.pill(), Pill::Ready);
        assert_eq!(m.pill().label(), "Ready");
        assert!(!m.can_reconnect());

        let mut m = active();
        assert_eq!(m.pill().label(), "Connecting\u{2026}");
        assert!(m.can_reconnect());
        step(&mut m, Event::StreamOpened);
        assert_eq!(m.pill().label(), "Connected");

        let fx = step(&mut m, Event::StreamEnded { jitter: 0.5 });
        assert_eq!(fx, vec![Effect::StartRetryTimer { secs: 1 }]);
        assert_eq!(m.pill().label(), "Reconnecting in 1s");
        assert!(m.can_reconnect());

        // Reconnect from Retrying: Connecting at once, timer cancelled.
        let fx = step(&mut m, Event::Reconnect);
        assert_eq!(
            fx,
            vec![Effect::CancelRetryTimer, Effect::Net(NetCmd::Connect)]
        );
        assert_eq!(m.stream(), StreamState::Connecting);

        // Reconnect from Closed.
        m.stream = StreamState::Closed;
        let fx = step(&mut m, Event::Reconnect);
        assert_eq!(
            fx,
            vec![Effect::CancelRetryTimer, Effect::Net(NetCmd::Connect)]
        );
        assert_eq!(m.stream(), StreamState::Connecting);

        // Reconnect from Connecting (one press, one Connect; the driver replaces the attempt).
        let fx = step(&mut m, Event::Reconnect);
        assert_eq!(
            fx,
            vec![Effect::CancelRetryTimer, Effect::Net(NetCmd::Connect)]
        );
        assert_eq!(m.stream(), StreamState::Connecting);

        // Reconnect from Open: Connecting, no marker, first backoff step.
        let mut c = connected();
        assert!(!c.votes_may_be_missing());
        let fx = step(&mut c, Event::Reconnect);
        assert_eq!(
            fx,
            vec![Effect::CancelRetryTimer, Effect::Net(NetCmd::Connect)]
        );
        assert_eq!(c.stream(), StreamState::Connecting);
        assert_eq!(c.pill().label(), "Connecting\u{2026}");
        assert!(!c.votes_may_be_missing());
        // A failed connect after it is marked, and waits the first step.
        let fx = step(&mut c, Event::StreamEnded { jitter: 0.5 });
        assert_eq!(fx, vec![Effect::StartRetryTimer { secs: 1 }]);
        assert!(!c.votes_may_be_missing(), "a short gap is not mentioned");

        // Without a session: nothing.
        let mut n = SessionMachine::new();
        assert!(step(&mut n, Event::Reconnect).is_empty());
        assert_eq!(n.stream(), StreamState::Idle);

        // Countdown (second failure waits 2 s).
        step(&mut m, Event::StreamEnded { jitter: 0.5 });
        assert_eq!(m.pill(), Pill::Reconnecting { in_secs: 2 });
        step(&mut m, Event::Tick);
        assert_eq!(m.pill().label(), "Reconnecting in 1s");
        let fx = step(&mut m, Event::RetryTimerFired);
        assert_eq!(fx, vec![Effect::Net(NetCmd::Connect)]);
        assert_eq!(m.stream(), StreamState::Connecting);
    }

    #[test]
    fn b11_ending_does_not_wait_and_a_failure_never_brings_the_session_back() {
        let mut m = connected();
        let fx = step(&mut m, Event::UserEnd { now: NOW });
        assert_eq!(
            fx,
            [
                Effect::Net(NetCmd::EndSession),
                Effect::CancelRetryTimer,
                Effect::Net(NetCmd::Disconnect),
                Effect::Persist
            ]
        );
        assert_eq!(m.phase(), Phase::NoSession);
        assert!(m.notice().is_none() && m.session().is_none() && !m.is_busy());
        for status in [Some(500), Some(400), None] {
            let before = m.clone();
            assert!(step(&mut m, Event::EndFailed { status }).is_empty());
            assert_eq!(m, before);
        }
        // Nor does a late answer disturb the next session.
        step(
            &mut m,
            Event::UserCreate {
                emoji_ids: emojis(),
            },
        );
        step(&mut m, Event::EndFailed { status: None });
        assert_eq!(m.phase(), Phase::Creating);
    }

    #[test]
    fn b12_create_busy_and_error() {
        let mut m = SessionMachine::new();
        assert!(!m.is_busy());
        let fx = step(
            &mut m,
            Event::UserCreate {
                emoji_ids: emojis(),
            },
        );
        assert_eq!(fx, vec![Effect::Net(NetCmd::CreateSession(emojis()))]);
        assert!(m.is_busy());
        let before = m.clone();
        let fx = step(
            &mut m,
            Event::UserCreate {
                emoji_ids: vec!["x".into()],
            },
        );
        assert!(fx.is_empty());
        assert_eq!(m, before);

        step(
            &mut m,
            Event::CreateFailed {
                title: Some("Invalid options".into()),
                status: Some(400),
            },
        );
        assert_eq!(m.phase(), Phase::NoSession);
        assert!(!m.is_busy());
        assert_eq!(m.notice().unwrap().text, "Invalid options");

        // No title: fixed fallback.
        step(
            &mut m,
            Event::UserCreate {
                emoji_ids: emojis(),
            },
        );
        assert!(m.notice().is_none());
        step(
            &mut m,
            Event::CreateFailed {
                title: None,
                status: None,
            },
        );
        assert_eq!(m.notice().unwrap().text, NOTICE_CREATE_FAILED);
    }

    #[test]
    fn a_failed_start_says_what_the_presenter_can_do() {
        let fail = |title: Option<&str>, status| {
            let mut m = creating();
            let title = title.map(str::to_string);
            step(&mut m, Event::CreateFailed { title, status });
            m.notice().expect("a notice").text.clone()
        };
        assert_eq!(fail(Some("x"), None), strings::START_OFFLINE);
        assert_eq!(fail(Some("x"), Some(503)), strings::START_SERVER_TROUBLE);
        assert_eq!(fail(Some("Busy"), Some(429)), "Busy");
        assert_eq!(fail(None, None), NOTICE_CREATE_FAILED);
        let mut m = creating();
        step(&mut m, Event::NetUnavailable);
        assert_eq!(m.phase(), Phase::NoSession);
        assert_eq!(m.notice().unwrap().text, strings::NEEDS_RESTART);
    }

    #[test]
    fn b14_terminate_after_end_is_silent() {
        let mut m = ended();
        let before = m.clone();
        assert!(step(&mut m, Event::Terminate).is_empty());
        assert_eq!(m, before);
    }

    #[test]
    fn b14_terminate_while_active_gives_notice() {
        for mut m in [active(), connected()] {
            step(&mut m, Event::Terminate);
            assert_eq!(m.phase(), Phase::NoSession);
            assert_eq!(m.notice().unwrap().text, "Session was closed");
            assert!(m.session().is_none());
        }
        let mut m = connected();
        step(&mut m, Event::StreamEnded { jitter: 0.0 });
        step(&mut m, Event::Terminate);
        assert_eq!(m.notice().unwrap().text, "Session was closed");
    }

    #[test]
    fn b19_gap_marker() {
        let mut m = connected();
        assert!(!m.votes_may_be_missing());
        step(
            &mut m,
            Event::Vote {
                emoji: "\u{1F44D}".into(),
            },
        );
        step(&mut m, Event::StreamEnded { jitter: 0.5 });
        assert!(!m.votes_may_be_missing(), "a drop alone says nothing");
        step(&mut m, Event::StreamLost);
        assert!(m.votes_may_be_missing());
        step(&mut m, Event::RetryTimerFired);
        step(&mut m, Event::StreamOpened);
        assert!(m.votes_may_be_missing(), "stays set after reconnect");
        assert_eq!(count(&m, 0), 1, "counts kept across reconnects");
        step(&mut m, Event::UserEnd { now: NOW });
        assert!(!m.votes_may_be_missing());
    }

    #[test]
    fn b19_idle_timeout_then_failed_connect_sets_marker() {
        let mut m = connected();
        step(&mut m, Event::StreamIdleTimeout);
        let fx = step(&mut m, Event::StreamEnded { jitter: 0.5 });
        assert!(m.votes_may_be_missing());
        assert_eq!(fx, vec![Effect::StartRetryTimer { secs: 1 }]);
        assert!(matches!(m.stream(), StreamState::Retrying { .. }));
        // A refused connect after a timeout takes the ordinary path too.
        let mut m = connected();
        step(&mut m, Event::StreamIdleTimeout);
        step(
            &mut m,
            Event::StreamRefused {
                now: NOW,
                jitter: 0.5,
            },
        );
        assert!(m.votes_may_be_missing());
        // The free try is used up: the next timeout starts a new free try, but a failure in between is marked.
        step(&mut m, Event::RetryTimerFired);
        step(&mut m, Event::StreamOpened);
        step(&mut m, Event::StreamIdleTimeout);
        assert!(m.votes_may_be_missing(), "marker stays");
    }

    #[test]
    fn b19_idle_timeouts_in_a_row_mark_but_never_grow_delay() {
        let mut m = connected();
        for _ in 0..20 {
            let fx = step(&mut m, Event::StreamIdleTimeout);
            assert!(fx.contains(&Effect::Net(NetCmd::Connect)));
            step(&mut m, Event::StreamOpened);
            step(&mut m, Event::StreamProved);
            assert!(m.votes_may_be_missing());
        }
        match step(&mut m, Event::StreamEnded { jitter: 0.5 })[..] {
            [Effect::StartRetryTimer { secs }] => assert_eq!(secs, 1),
            ref other => panic!("unexpected effects {other:?}"),
        }
    }

    #[test]
    fn m3_expired_token_drops_session() {
        let session = Session {
            id: "s".into(),
            options: vec![VoteOption {
                emoji: "\u{1F44D}".into(),
                count: 4,
            }],
        };
        // At app start: expired and undecodable tokens.
        for t in [token(NOW - 1), "garbage".to_string()] {
            let mut m = SessionMachine::new();
            let fx = step(
                &mut m,
                Event::AppStart {
                    session: session.clone(),
                    token: t,
                    now: NOW,
                },
            );
            assert_eq!(m.phase(), Phase::NoSession);
            assert!(m.session().is_none());
            assert!(m.notice().is_some());
            assert!(!fx.contains(&Effect::Net(NetCmd::EndSession)));
            assert!(!fx.contains(&Effect::Net(NetCmd::Connect)));
        }
        // At app start: live token resumes.
        let mut m = SessionMachine::new();
        let fx = step(
            &mut m,
            Event::AppStart {
                session,
                token: live(),
                now: NOW,
            },
        );
        assert_eq!(m.phase(), Phase::Active);
        assert_eq!(fx, vec![Effect::Net(NetCmd::Connect)]);
        assert_eq!(count(&m, 0), 4);

        // On end: expired token, no DELETE.
        let mut m = connected();
        let fx = step(&mut m, Event::UserEnd { now: NOW + 7200 });
        assert_eq!(m.phase(), Phase::NoSession);
        assert!(m.notice().is_some());
        assert!(!fx.contains(&Effect::Net(NetCmd::EndSession)));
        assert!(fx.contains(&Effect::Persist));
    }

    #[test]
    fn f10_audience_joined_ignored() {
        for mut m in [SessionMachine::new(), creating(), active(), connected()] {
            let before = m.clone();
            let fx = step(
                &mut m,
                Event::Other {
                    name: "audienceJoined".into(),
                },
            );
            assert!(fx.is_empty());
            assert_eq!(m, before);
        }
    }

    #[test]
    fn machine_happy_path() {
        let mut m = SessionMachine::new();
        step(
            &mut m,
            Event::UserCreate {
                emoji_ids: emojis(),
            },
        );
        let fx = step(
            &mut m,
            Event::CreateOk {
                session_id: "s1".into(),
                token: live(),
            },
        );
        assert!(fx.contains(&Effect::Persist));
        assert!(fx.contains(&Effect::Net(NetCmd::Connect)));
        assert_eq!(m.phase(), Phase::Active);
        step(&mut m, Event::StreamOpened);
        assert_eq!(m.pill(), Pill::Connected);

        for _ in 0..3 {
            let fx = step(
                &mut m,
                Event::Vote {
                    emoji: "\u{1F44D}".into(),
                },
            );
            assert!(fx.contains(&Effect::Spawn("\u{1F44D}".into())));
        }
        // Unknown vote: no count, no spawn.
        assert!(
            step(
                &mut m,
                Event::Vote {
                    emoji: "\u{1F985}".into()
                }
            )
            .is_empty()
        );
        assert_eq!(count(&m, 0), 3);

        let fx = step(&mut m, Event::UserEnd { now: NOW });
        assert_eq!(fx[0], Effect::Net(NetCmd::EndSession));
        assert_eq!(m.phase(), Phase::NoSession);
        step(&mut m, Event::Terminate);
        assert_eq!(m.phase(), Phase::NoSession);
        assert!(m.notice().is_none());
        assert_eq!(m.pill(), Pill::Ready);
        // Votes outside a session are ignored.
        assert!(
            step(
                &mut m,
                Event::Vote {
                    emoji: "\u{1F44D}".into()
                }
            )
            .is_empty()
        );
    }

    #[test]
    fn machine_backoff_sequence_and_reset() {
        let mut m = active();
        let mut secs = vec![];
        for _ in 0..8 {
            match step(&mut m, Event::StreamEnded { jitter: 0.5 })[..] {
                [Effect::StartRetryTimer { secs: s }] => secs.push(s),
                ref other => panic!("unexpected effects {other:?}"),
            }
            step(&mut m, Event::RetryTimerFired);
        }
        assert_eq!(secs, [1, 2, 4, 8, 16, 16, 16, 16]);
        // Opening alone proves nothing.
        step(&mut m, Event::StreamOpened);
        assert_eq!(
            step(&mut m, Event::StreamEnded { jitter: 0.5 }),
            [Effect::StartRetryTimer { secs: 16 }]
        );
        step(&mut m, Event::RetryTimerFired);
        step(&mut m, Event::StreamOpened);
        step(&mut m, Event::StreamProved);
        match step(&mut m, Event::StreamEnded { jitter: 0.5 })[..] {
            [Effect::StartRetryTimer { secs }] => assert_eq!(secs, 1),
            ref other => panic!("unexpected effects {other:?}"),
        }
    }

    #[test]
    fn d2_stream_refused_expired_token_drops_session() {
        let mut m = SessionMachine::new();
        step(
            &mut m,
            Event::UserCreate {
                emoji_ids: emojis(),
            },
        );
        step(
            &mut m,
            Event::CreateOk {
                session_id: "s1".into(),
                token: token(NOW + 10),
            },
        );
        let fx = step(
            &mut m,
            Event::StreamRefused {
                now: NOW + 10,
                jitter: 0.5,
            },
        );
        assert_eq!(m.phase(), Phase::NoSession);
        assert!(m.session().is_none());
        assert_eq!(
            m.notice().map(|n| n.text.as_str()),
            Some(NOTICE_TOKEN_EXPIRED)
        );
        assert_eq!(
            fx,
            [
                Effect::CancelRetryTimer,
                Effect::Net(NetCmd::Disconnect),
                Effect::Persist
            ]
        );
    }

    #[test]
    fn d2_stream_refused_valid_token_retries() {
        let mut a = active();
        let mut b = a.clone();
        let fx = step(
            &mut a,
            Event::StreamRefused {
                now: NOW,
                jitter: 0.5,
            },
        );
        assert_eq!(fx, step(&mut b, Event::StreamEnded { jitter: 0.5 }));
        assert!(matches!(fx[..], [Effect::StartRetryTimer { .. }]));
        assert_eq!(a, b);
        assert_eq!(a.phase(), Phase::Active);
        assert!(a.session().is_some() && a.notice().is_none());
        assert!(!a.votes_may_be_missing());
        // no session: ignored
        let mut n = SessionMachine::new();
        assert!(
            step(
                &mut n,
                Event::StreamRefused {
                    now: NOW,
                    jitter: 0.5
                }
            )
            .is_empty()
        );
    }

    fn all_events() -> Vec<Event> {
        let session = Session {
            id: "s".into(),
            options: vec![VoteOption {
                emoji: "\u{1F44D}".into(),
                count: 0,
            }],
        };
        vec![
            Event::UserCreate {
                emoji_ids: emojis(),
            },
            Event::CreateOk {
                session_id: "s2".into(),
                token: live(),
            },
            Event::CreateFailed {
                title: None,
                status: Some(500),
            },
            Event::AppStart {
                session,
                token: live(),
                now: NOW,
            },
            Event::StreamOpened,
            Event::StreamProved,
            Event::StreamEnded { jitter: 0.3 },
            Event::StreamEnded { jitter: f64::NAN },
            Event::StreamIdleTimeout,
            Event::RetryTimerFired,
            Event::Tick,
            Event::Reconnect,
            Event::Vote {
                emoji: "\u{1F44D}".into(),
            },
            Event::Vote {
                emoji: String::new(),
            },
            Event::Terminate,
            Event::Other { name: "x".into() },
            Event::UserEnd { now: NOW },
            Event::UserEnd {
                now: NOW + 1_000_000,
            },
            Event::EndFailed { status: None },
            Event::EndFailed { status: Some(404) },
            Event::NetUnavailable,
            Event::ResumeFailed { gone: true },
            Event::DismissNotice,
        ]
    }

    #[test]
    fn machine_total() {
        let mut retrying = connected();
        step(&mut retrying, Event::StreamEnded { jitter: 0.5 });
        let starts = [
            SessionMachine::new(),
            creating(),
            active(),
            connected(),
            retrying,
            ended(),
        ];
        for start in &starts {
            for e in all_events() {
                let mut m = start.clone();
                step(&mut m, e);
                // A second event on the result must not panic either.
                for e2 in all_events() {
                    let mut m2 = m.clone();
                    step(&mut m2, e2);
                }
            }
        }

        // Events that make no sense in a phase leave the machine equal to before.
        let ignored = [
            (
                SessionMachine::new(),
                Event::Vote {
                    emoji: "\u{1F44D}".into(),
                },
            ),
            (SessionMachine::new(), Event::Terminate),
            (SessionMachine::new(), Event::StreamOpened),
            (SessionMachine::new(), Event::Reconnect),
            (SessionMachine::new(), Event::EndFailed { status: None }),
            (
                creating(),
                Event::Vote {
                    emoji: "\u{1F44D}".into(),
                },
            ),
            (creating(), Event::Terminate),
            (
                connected(),
                Event::CreateOk {
                    session_id: "z".into(),
                    token: live(),
                },
            ),
        ];
        for (mut m, e) in ignored {
            let before = m.clone();
            assert!(step(&mut m, e).is_empty());
            assert_eq!(m, before);
        }
    }
}

#[cfg(test)]
mod reachability_tests {
    use super::*;

    #[test]
    fn the_footer_says_when_the_server_cannot_be_reached() {
        let mut m = SessionMachine::default();
        assert_eq!(m.pill(), Pill::Ready);
        step(&mut m, Event::ServerChecked { reachable: false });
        assert_eq!(m.pill(), Pill::Offline);
        // Its button asks again.
        assert_eq!(
            step(&mut m, Event::Reconnect),
            vec![Effect::Net(NetCmd::CheckServer)]
        );
        step(&mut m, Event::ServerChecked { reachable: true });
        assert_eq!(m.pill(), Pill::Ready);
        assert!(step(&mut m, Event::Reconnect).is_empty());
    }
}
