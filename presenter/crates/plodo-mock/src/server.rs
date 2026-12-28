use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use axum::Router;
use axum::middleware;
use axum::routing::{delete, get, post};
use axum::serve::ListenerExt;
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::config::Config;
use crate::control::{self, Control};
use crate::demo;
use crate::handlers;
use crate::state::State;

/// A running mock server.
pub struct MockHandle {
    addr: SocketAddr,
    stream_addr: Option<SocketAddr>,
    state: Arc<State>,
    secret: Vec<u8>,
    shutdown: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl MockHandle {
    /// Origin of the server, without `/v1`: what a client calls its "api endpoint".
    pub fn api_url(&self) -> String {
        format!("http://{}", self.addr)
    }
    /// REST base including the version segment.
    pub fn rest_base(&self) -> String {
        format!("http://{}/v1", self.addr)
    }
    pub fn stream_url(&self) -> String {
        format!(
            "http://{}/session-stream",
            self.stream_addr.unwrap_or(self.addr)
        )
    }
    /// Address of the second listener, when `Config::stream_port` is set.
    pub fn stream_addr(&self) -> Option<SocketAddr> {
        self.stream_addr
    }
    /// Typed handle on the fault and request-log state (what `/__stub/` drives over HTTP).
    pub fn control(&self) -> Control {
        Control(self.state.clone())
    }
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }
    /// The HMAC secret in use (tests that need to decode or forge tokens).
    pub fn signing_secret(&self) -> &[u8] {
        &self.secret
    }
    /// Ends open streams, stops accepting, and waits for the server task.
    pub async fn shutdown(self) {
        let _ = self.shutdown.send(true);
        let _ = self.task.await;
    }
}

pub async fn start(config: Config) -> std::io::Result<MockHandle> {
    let listener = TcpListener::bind(("127.0.0.1", config.port.unwrap_or(0))).await?;
    let addr = listener.local_addr()?;
    let stream_listener = match config.stream_port {
        Some(p) => Some(TcpListener::bind(("127.0.0.1", p)).await?),
        None => None,
    };
    let stream_addr = stream_listener
        .as_ref()
        .map(TcpListener::local_addr)
        .transpose()?;
    let demo_votes = config.demo_votes;
    let secret = config.signing_secret.clone().unwrap_or_else(|| {
        let mut s = uuid::Uuid::new_v4().as_bytes().to_vec();
        s.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
        s
    });
    let (tx, rx) = watch::channel(false);
    let state = Arc::new(State {
        config,
        secret: secret.clone(),
        sessions: Default::default(),
        groups: Default::default(),
        shutdown: rx.clone(),
        trace_counter: AtomicU64::new(0),
        faults: Default::default(),
        log: Default::default(),
    });
    let mut rest = Router::new()
        .route("/v1/sessions", post(handlers::create_session))
        .route("/v1/sessions/{id}", delete(handlers::delete_session))
        .route(
            "/v1/sessions/{id}/install",
            delete(handlers::unlink_install),
        )
        .route("/v1/sessions/{id}/audience", post(handlers::join_session))
        .route("/v1/sessions/{id}/votes", post(handlers::cast_vote))
        .route("/v1/app/latest", get(handlers::app_latest))
        .route("/v1/app/events", post(handlers::app_events))
        .route("/health", get(handlers::health))
        .route("/__stub/rest-fault", post(control::rest_fault))
        .route(
            "/__stub/stream-connect-fault",
            post(control::stream_connect_fault),
        )
        .route("/__stub/streams/{id}/close", post(control::stream_close))
        .route("/__stub/streams/{id}/cut", post(control::stream_cut))
        .route("/__stub/streams/{id}/raw", post(control::stream_raw))
        .route(
            "/__stub/streams/{id}/comment",
            post(control::stream_comment),
        )
        .route("/__stub/keepalive", post(control::keepalive))
        .route("/__stub/token-lifetime", post(control::token_lifetime))
        .route(
            "/__stub/log",
            get(control::log_get).delete(control::log_clear),
        )
        .route("/__stub/reset", post(control::reset));
    let stream_route = || get(handlers::session_stream);
    let stream_app = if stream_listener.is_some() {
        Some(
            Router::new()
                .route("/session-stream", stream_route())
                .layer(middleware::from_fn_with_state(
                    (state.clone(), "stream"),
                    control::middleware,
                ))
                .with_state(state.clone()),
        )
    } else {
        rest = rest.route("/session-stream", stream_route());
        None
    };
    let rest = rest
        .layer(middleware::from_fn_with_state(
            (state.clone(), "rest"),
            control::middleware,
        ))
        .with_state(state.clone());

    async fn serve(listener: TcpListener, app: Router, mut sd: watch::Receiver<bool>) {
        // No Nagle: an SSE event must leave the socket at once, not wait for a delayed ACK.
        let listener = listener.tap_io(|tcp| {
            let _ = tcp.set_nodelay(true);
        });
        let _ = axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = sd.changed().await;
            })
            .await;
    }
    let demo = demo_votes.map(|rate| tokio::spawn(demo::run(state.clone(), rate, rx.clone())));
    let task = tokio::spawn({
        let rx = rx.clone();
        async move {
            let main = serve(listener, rest, rx.clone());
            match (stream_listener, stream_app) {
                (Some(l), Some(app)) => {
                    tokio::join!(main, serve(l, app, rx));
                }
                _ => main.await,
            }
            if let Some(d) = demo {
                let _ = d.await;
            }
        }
    });
    Ok(MockHandle {
        addr,
        stream_addr,
        state,
        secret,
        shutdown: tx,
        task,
    })
}
