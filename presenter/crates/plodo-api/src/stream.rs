//! SSE stream client: one connection per call, no reconnect loop (the session state machine owns retry timing).
//!
//! `StreamClient::connect` opens the stream; the result counts as open only after HTTP 200 with a
//! `text/event-stream` content type (B10). `EventStream::next` then delivers `vote` and `terminate`
//! events in order and, once, how the stream ended. Dropping the `EventStream` closes the connection.
//! Auth is by header only (B13): the token never goes into a URL.

use std::fmt;
use std::pin::Pin;
use std::time::{Duration, SystemTime};

use bytes::Bytes;
use eventsource_stream::{EventStreamError, Eventsource};
use futures_util::{Stream, StreamExt, stream};
use reqwest::header::{ACCEPT, CONTENT_TYPE};

use crate::config::Endpoints;
use crate::error::{ApiError, ProblemDetails};
use crate::rest::Token;

/// Default for [`StreamSettings::connect_timeout`].
// OPEN: the plan names no value; 10 s covers a TCP + TLS handshake and the response head on a slow link.
pub const DEFAULT_CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The server sends a keep-alive every 20 s (`web/src/worker/session-object.ts`), so this much silence means the connection is
/// dead: Wi-Fi gone, the computer back from sleep. Without it the app kept saying "Connected" while nothing arrived.
pub const DEFAULT_READ_TIMEOUT: Duration = Duration::from_secs(30);

/// How often silence is measured, so that a computer that wakes from sleep notices a dead stream within seconds.
const SILENCE_SLICE: Duration = Duration::from_secs(1);

/// At most this much of an error body is read on a failed connect.
const ERROR_BODY_LIMIT: usize = 64 * 1024;

/// Timeouts of the stream client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamSettings {
    /// Time allowed to establish the connection and receive the response head.
    pub connect_timeout: Duration,
    /// Silence (no bytes at all, keep-alive comments included) after which an open stream is ended. `None` = never.
    pub read_timeout: Option<Duration>,
}

impl Default for StreamSettings {
    fn default() -> Self {
        Self {
            connect_timeout: DEFAULT_CONNECT_TIMEOUT,
            read_timeout: Some(DEFAULT_READ_TIMEOUT),
        }
    }
}

/// Share of a measured server idle limit that the proactive-reconnect read timeout takes (80 %, plan spike S3).
const PROACTIVE_NUMERATOR: u32 = 4;
const PROACTIVE_DENOMINATOR: u32 = 5;

/// The read timeout for a measured idle limit of the server: 80 % of it, so that the client ends a quiet stream and
/// reconnects before the server (or the cloud front end) cuts it. Not used by default
/// ([`DEFAULT_READ_TIMEOUT`] is, D3); whoever builds the [`StreamClient`] puts the result into [`StreamSettings::read_timeout`] once the limit is
/// measured. A reconnect caused by it is an ordinary [`StreamEnd::ReadTimeout`].
pub fn read_timeout_for_idle_limit(idle_limit: Duration) -> Duration {
    idle_limit / PROACTIVE_DENOMINATOR * PROACTIVE_NUMERATOR
}

/// An event of the stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamEvent {
    /// `vote`: the emoji exactly as received (U+FE0F kept).
    Vote(String),
    /// `terminate`: the server closed the session (its data is empty).
    Terminate,
    /// Any other event name (the name is carried; the data is dropped).
    Other(String),
}

/// How an open stream ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamEnd {
    /// The server finished the body cleanly.
    ClosedByServer,
    /// A transport error or a cut in the middle of the body (or bytes that cannot be parsed).
    Broken(String),
    /// No bytes arrived within [`StreamSettings::read_timeout`].
    ReadTimeout,
}

/// Why a connect failed. The token never appears in any variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConnectError {
    /// The server answered a status other than 200.
    Status {
        /// HTTP status code.
        status: u16,
        /// Parsed body, when it was problem+json (401/403 usually have none).
        problem: Option<ProblemDetails>,
    },
    /// 200, but not `text/event-stream`.
    WrongContentType(Option<String>),
    /// No response head within the connect timeout.
    ConnectTimeout,
    /// No response: connection refused, DNS, TLS, reset.
    Transport(String),
}

impl ConnectError {
    /// HTTP status, for the `Status` kind.
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Status { status, .. } => Some(*status),
            _ => None,
        }
    }

    /// 401 or 403: the token is not accepted (the caller treats this differently from a plain failure).
    pub fn is_auth_failure(&self) -> bool {
        matches!(self.status(), Some(401 | 403))
    }

    /// Text for the user.
    pub fn user_message(&self) -> String {
        match self {
            Self::Status {
                problem: Some(ProblemDetails { title: Some(t), .. }),
                ..
            } => t.clone(),
            Self::Status { .. } => "The server refused the event stream.".to_string(),
            Self::WrongContentType(_) => "The server did not offer an event stream.".to_string(),
            Self::ConnectTimeout => "The server did not answer in time.".to_string(),
            Self::Transport(_) => "Could not reach the server.".to_string(),
        }
    }
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Status { status, .. } => write!(f, "stream connect answered HTTP {status}"),
            Self::WrongContentType(Some(ct)) => {
                write!(f, "stream connect answered content type {ct:?}")
            }
            Self::WrongContentType(None) => {
                f.write_str("stream connect answered without a content type")
            }
            Self::ConnectTimeout => f.write_str("stream connect timed out"),
            Self::Transport(e) => write!(f, "stream connect failed: {e}"),
        }
    }
}

impl std::error::Error for ConnectError {}

/// Client for `GET {stream}`. Has its own reqwest client: the REST client's whole-request timeout would cut a stream.
#[derive(Debug, Clone)]
pub struct StreamClient {
    http: reqwest::Client,
    url: String,
    app_version: String,
    settings: StreamSettings,
}

impl StreamClient {
    /// Builds a client. `endpoints.stream` is the full stream URL.
    pub fn new(
        endpoints: &Endpoints,
        app_version: impl Into<String>,
        settings: StreamSettings,
    ) -> Result<Self, ApiError> {
        // TLS certificate verification stays at its default (on) in every build. No whole-request timeout.
        // No idle connections are kept: after a sleep or a change of network, a new stream must not go over the old,
        // dead HTTP/2 connection.
        let http = reqwest::Client::builder()
            .pool_max_idle_per_host(0)
            .connect_timeout(settings.connect_timeout)
            .build()
            .map_err(ApiError::from_reqwest)?;
        Ok(Self {
            http,
            url: endpoints.stream.clone(),
            app_version: app_version.into(),
            settings,
        })
    }

    /// Opens one connection: `GET {stream}` with `Accept`, `Authorization: Bearer` and `X-App-Version`.
    /// No query string, no `Last-Event-ID`. Open only after 200 with a `text/event-stream` content type (B10).
    pub async fn connect(&self, token: &Token) -> Result<EventStream, ConnectError> {
        let send = self
            .http
            .get(&self.url)
            .header(ACCEPT, "text/event-stream")
            .header("X-App-Version", &self.app_version)
            .bearer_auth(token.expose())
            .send();
        let resp = match tokio::time::timeout(self.settings.connect_timeout, send).await {
            Err(_) => return Err(ConnectError::ConnectTimeout),
            Ok(Err(e)) => return Err(connect_error(e)),
            Ok(Ok(r)) => r,
        };
        let status = resp.status();
        if status.as_u16() != 200 {
            let problem = read_problem(resp, self.settings.connect_timeout).await;
            return Err(ConnectError::Status {
                status: status.as_u16(),
                problem,
            });
        }
        let content_type = resp
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(str::to_string);
        let is_stream = content_type.as_deref().is_some_and(|ct| {
            ct.trim_start()
                .to_ascii_lowercase()
                .starts_with("text/event-stream")
        });
        if !is_stream {
            return Err(ConnectError::WrongContentType(content_type));
        }
        Ok(EventStream::from_byte_stream(
            resp.bytes_stream(),
            self.settings.read_timeout,
        ))
    }
}

fn connect_error(e: reqwest::Error) -> ConnectError {
    // Drop the URL: it keeps messages free of anything but the cause.
    let e = e.without_url();
    if e.is_timeout() {
        ConnectError::ConnectTimeout
    } else {
        ConnectError::Transport(e.to_string())
    }
}

/// Reads up to 64 KiB of an error body within `limit` and parses problem+json from it.
async fn read_problem(mut resp: reqwest::Response, limit: Duration) -> Option<ProblemDetails> {
    let read = async {
        let mut body = Vec::new();
        while body.len() < ERROR_BODY_LIMIT {
            match resp.chunk().await {
                Ok(Some(c)) => body.extend_from_slice(&c),
                _ => break,
            }
        }
        body
    };
    let body = tokio::time::timeout(limit, read).await.ok()?;
    ProblemDetails::parse(&body)
}

/// Why the byte layer stopped (before the parser maps it to a [`StreamEnd`]).
enum ByteError {
    Broken(String),
    Timeout,
}

impl fmt::Display for ByteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Broken(e) => f.write_str(e),
            Self::Timeout => f.write_str("read timeout"),
        }
    }
}

type ByteStream = Pin<Box<dyn Stream<Item = Result<Bytes, ByteError>> + Send>>;
type EventSource = Pin<
    Box<dyn Stream<Item = Result<eventsource_stream::Event, EventStreamError<ByteError>>> + Send>,
>;

/// An open stream. Dropping it closes the connection.
pub struct EventStream {
    events: EventSource,
    ended: Option<StreamEnd>,
}

impl fmt::Debug for EventStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventStream")
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

impl EventStream {
    /// The parser on its own: bytes in, events out, no network. `read_timeout` ends the stream after that much
    /// silence on `bytes`. Used by [`StreamClient::connect`] and by tests that replay recorded bytes.
    pub fn from_byte_stream<S, E>(bytes: S, read_timeout: Option<Duration>) -> Self
    where
        S: Stream<Item = Result<Bytes, E>> + Send + 'static,
        E: fmt::Display + Send + 'static,
    {
        let mapped: ByteStream =
            Box::pin(bytes.map(|r| r.map_err(|e| ByteError::Broken(e.to_string()))));
        let bytes: ByteStream = match read_timeout {
            None => mapped,
            Some(d) => Box::pin(with_read_timeout(mapped, d, SystemTime::now)),
        };
        Self {
            events: Box::pin(bytes.eventsource()),
            ended: None,
        }
    }

    /// Parses a recording held in memory, each chunk as one read. Returns the events and how it ended.
    pub async fn replay<I>(chunks: I) -> (Vec<StreamEvent>, StreamEnd)
    where
        I: IntoIterator<Item = Vec<u8>>,
        I::IntoIter: Send + 'static,
    {
        let s = stream::iter(
            chunks
                .into_iter()
                .map(|c| Ok::<_, std::convert::Infallible>(Bytes::from(c))),
        );
        let mut es = Self::from_byte_stream(s, None);
        let mut out = Vec::new();
        loop {
            match es.next().await {
                Ok(ev) => out.push(ev),
                Err(end) => return (out, end),
            }
        }
    }

    /// The next event, or how the stream ended. After the end, every call returns the same end.
    pub async fn next(&mut self) -> Result<StreamEvent, StreamEnd> {
        if let Some(end) = &self.ended {
            return Err(end.clone());
        }
        let end = match self.events.next().await {
            Some(Ok(ev)) => {
                return Ok(match ev.event.as_str() {
                    "vote" => StreamEvent::Vote(ev.data),
                    "terminate" => StreamEvent::Terminate,
                    _ => StreamEvent::Other(ev.event),
                });
            }
            None => StreamEnd::ClosedByServer,
            Some(Err(EventStreamError::Transport(ByteError::Timeout))) => StreamEnd::ReadTimeout,
            Some(Err(e)) => StreamEnd::Broken(e.to_string()),
        };
        self.ended = Some(end.clone());
        Err(end)
    }
}

/// Wraps a byte stream: after `limit` without a chunk, yields one `Timeout` error and stops.
///
/// Silence is the longer of two clocks: the monotonic one, which stands still while a computer sleeps, and the wall clock,
/// which does not (but can be set back).
fn with_read_timeout(
    inner: ByteStream,
    limit: Duration,
    wall: impl Fn() -> SystemTime + Send + Clone + 'static,
) -> impl Stream<Item = Result<Bytes, ByteError>> + Send {
    stream::unfold(Some(inner), move |state| {
        let wall = wall.clone();
        async move {
            let mut inner = state?;
            let (started, started_wall) = (tokio::time::Instant::now(), wall());
            loop {
                let asleep = wall().duration_since(started_wall).unwrap_or_default();
                let silent = started.elapsed().max(asleep);
                if silent >= limit {
                    return Some((Err(ByteError::Timeout), None));
                }
                let slice = (limit - silent).min(SILENCE_SLICE);
                // Dropping an unfinished `next` loses nothing.
                return match tokio::time::timeout(slice, inner.next()).await {
                    Err(_) => continue,
                    Ok(Some(Ok(b))) => Some((Ok(b), Some(inner))),
                    Ok(Some(Err(e))) => Some((Err(e), None)),
                    Ok(None) => None,
                };
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The computer sleeps: the wall clock jumps, the monotonic one does not.
    #[tokio::test(start_paused = true)]
    async fn silence_across_a_sleep_ends_the_stream_within_seconds() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU64, Ordering};
        let slept = Arc::new(AtomicU64::new(0));
        let clock = slept.clone();
        let wall =
            move || SystemTime::UNIX_EPOCH + Duration::from_secs(clock.load(Ordering::Relaxed));
        let inner: ByteStream = Box::pin(stream::pending());
        let mut bytes = Box::pin(with_read_timeout(inner, DEFAULT_READ_TIMEOUT, wall));
        let t0 = tokio::time::Instant::now();
        let wake = async {
            tokio::time::sleep(Duration::from_millis(2500)).await;
            slept.store(3600, Ordering::Relaxed);
        };
        let (end, ()) = tokio::join!(bytes.next(), wake);
        assert!(matches!(end, Some(Err(ByteError::Timeout))));
        assert!(t0.elapsed() <= Duration::from_secs(4), "{:?}", t0.elapsed());
    }

    async fn replay(chunks: &[&[u8]]) -> (Vec<StreamEvent>, StreamEnd) {
        EventStream::replay(chunks.iter().map(|c| c.to_vec()).collect::<Vec<_>>()).await
    }

    #[tokio::test]
    async fn parser_framing_cases() {
        let heart = "\u{2764}\u{FE0F}";
        let raw = format!(
            ": hello\r\nevent: vote\r\ndata: {heart}\r\n\r\n: ka\n\nevent: terminate\ndata:\n\nevent: audienceJoined\ndata: x\n\n"
        );
        let (events, end) = replay(&[raw.as_bytes()]).await;
        assert_eq!(
            events,
            vec![
                StreamEvent::Vote(heart.to_string()),
                StreamEvent::Terminate,
                StreamEvent::Other("audienceJoined".to_string())
            ]
        );
        assert_eq!(end, StreamEnd::ClosedByServer);
    }

    #[tokio::test]
    async fn parser_split_inside_codepoint_and_multi_data() {
        let bytes = "event: vote\ndata: 👍\n\nevent: vote\ndata: a\ndata: b\n\n".as_bytes();
        // cut inside the 4-byte emoji, and again between every byte
        let (a, b) = bytes.split_at(18);
        let (events, _) = replay(&[a, b]).await;
        assert_eq!(events[0], StreamEvent::Vote("👍".into()));
        assert_eq!(events[1], StreamEvent::Vote("a\nb".into()));
        let single: Vec<&[u8]> = bytes.chunks(1).collect();
        let (events2, _) = replay(&single).await;
        assert_eq!(events, events2);
    }
}
