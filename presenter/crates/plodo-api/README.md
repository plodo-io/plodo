# plodo-api

Network crate of the plodo presenter. Today: endpoint configuration (`config`), the error model (`error`), the REST
client (`rest`: create and end a session), the SSE stream client (`stream`), the net driver that runs both for the state
machine (`driver`) and the latest-release lookup (`latest`).

TLS certificate verification is always on. Tokens are redacted in `Debug` and never put in a URL.

## Endpoints

Defaults: QA hosts in a debug build, production hosts in a release build. Override each on its own:

- `PLODO_API`: REST origin without `/v1`, e.g. `http://127.0.0.1:8080`
- `PLODO_STREAM`: full stream URL, e.g. `http://127.0.0.1:8080/session-stream`

A value that is not an http(s) URL is an error naming the variable. A trailing slash is tolerated.

## Against plodo-mock

    cargo run -p plodo-mock            # prints a line PLODO_API=... PLODO_STREAM=...
    cargo test -p plodo-api            # unit tests, plus tests/contract_rest.rs which starts the mock itself

In a test: `plodo_mock::start(Config::default())`, then `Endpoints { api: mock.api_url(), stream: mock.stream_url() }`.

## Stream client

`StreamClient::new(&endpoints, app_version, StreamSettings)`, then `connect(&token).await` opens ONE connection:
`GET {PLODO_STREAM}` with `Accept`, `Authorization: Bearer` and `X-App-Version` (header auth only, no query string).
It is open only after HTTP 200 with `text/event-stream` (B10); otherwise `ConnectError` tells a status (401/403 via
`is_auth_failure()`), a wrong content type, a connect timeout and a transport failure apart.

`EventStream::next().await` returns `Ok(StreamEvent)` (`Vote(emoji)`, `Terminate`, `Other(name)`) or, once, `Err(StreamEnd)`:
`ClosedByServer`, `Broken`, `ReadTimeout`. Dropping the `EventStream` closes the connection. There is no reconnect loop: the
state machine in plodo-core decides when to connect again. The read timeout is off by default (the server sends a keep-alive comment every 20 s).

The parser is `eventsource-stream` over reqwest's byte stream; `EventStream::from_byte_stream` and `EventStream::replay`
reach it without a network. Fixture `tests/fixtures/session-stream.sse` is synthetic, not a recording of the server.
