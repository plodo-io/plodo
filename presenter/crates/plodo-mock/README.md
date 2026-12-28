# plodo-mock

A local stand-in for the plodo backend (`web/`, the Cloudflare Worker). It speaks the same wire contract: the REST routes, the
event stream, problem+json errors, 401/403 shapes. The Rust client's contract tests and day-to-day development run against it.
In-memory state only. It shares no types with the client on purpose. It is simpler than the real server: it has no rate limits,
no session lifetime, and it does not check that a vote is one of the options.

## Start

    cargo run -p plodo-mock -- [--port N] [--stream-port N]
                              [--token-lifetime-secs N] [--demo-votes RATE] [--keepalive-ms N]

It prints both URLs and a line `PLODO_API=... PLODO_STREAM=...` that points a client at it. Ctrl-C shuts it down.

| flag | default | meaning |
|---|---|---|
| `--port N` | free port | listen port on 127.0.0.1 |
| `--stream-port N` | off | serve `/session-stream` only on a second listener (N=0: free port); 404 on the REST port, as the two real hosts |
| `--demo-votes RATE` | off | random `vote` events from each live session's own options, RATE per second per session |
| `--keepalive-ms N` | off | a comment line on new streams every N ms |
| `--token-lifetime-secs N` | 216000 | JWT lifetime in seconds (60 hours), also the `expires` of the bodies |

As a library: `plodo_mock::start(Config::default()).await` returns a `MockHandle` with `api_url()`, `rest_base()`,
`stream_url()`, `control()` and `shutdown()`.

## Curl round trip

    API=http://127.0.0.1:PORT
    curl -s -X POST $API/v1/sessions -H 'Content-Type: application/json' -d '{"votingOptions":["👍"]}'   # sessionId, accessToken.token
    curl -sN $API/session-stream -H "Authorization: Bearer $HOST_TOKEN" &                                 # event stream
    curl -s -X POST $API/v1/sessions/$SID/audience                                                       # audience token
    curl -s -X POST $API/v1/sessions/$SID/votes -H "Authorization: Bearer $AUD_TOKEN" \
         -H 'Content-Type: application/json' -d '{"vote":"👍"}'
    curl -s -X DELETE $API/v1/sessions/$SID -H "Authorization: Bearer $HOST_TOKEN"

`crates/plodo-mock/smoke.sh` runs this and checks the stream bytes.

## Differences from the real server

- In memory: nothing survives a restart; sessions never expire except by DELETE, and there are no rate limits or 30-day lifetime.
- `GET /v1/app/latest` returns configured values; it does not read GitHub (no 404/500 upstream cases).
- `/health` is always `Healthy`.
- No HTTPS or redirection; REST and stream share one port unless `--stream-port` is given.
- Errors are problem+json; `instance` is a made-up trace id; there is no 500 handler.
- Joining creates a new audience id each time; votes are not stored, only broadcast.
- No keep-alive by default; with `--keepalive-ms` the line is `: keep-alive`. A forced stream 503 has no body.
- `POST /v1/app/events` answers 204 to anything; it checks nothing.
- `DELETE /v1/sessions/{id}/install` checks the token and removes nothing: the mock keeps no install ID.
- `/__stub/*` (below) does not exist on the real server.

## Faults and control API

Everything is off by default. **`/__stub/*` is for tests only: no client code may call it outside tests.** Over HTTP
(JSON, on the REST listener) or in Rust through `handle.control()` (`Control`); both drive the same state.

| control | HTTP `POST /__stub/...` | Rust |
|---|---|---|
| force next `count` responses of a route (`create delete install join vote app events`) | `rest-fault` `{route,count,status,body:problem\|empty\|normal,delay_ms}` | `fail_rest` |
| same, normal body under another 2xx; or only a delay (omit `status`) | `body:"normal"`, `status:201` | `RestFault::normal_with_status`, `::delay` |
| next `count` stream connects: status, or 200 with a wrong content type | `stream-connect-fault` `{count,status}` or `{count,content_type}` | `fail_stream_connect` |
| end a session's open streams cleanly / cut without the final chunk | `streams/{id}/close`, `streams/{id}/cut` | `close_streams`, `cut_streams` |
| send exact bytes, split at offsets, pause between chunks | `streams/{id}/raw` `{data_base64,split_at,pause_ms}` | `send_raw` |
| send a comment line | `streams/{id}/comment` `{text}` | `send_comment` |
| keep-alive interval and text (new streams; null = off) | `keepalive` `{interval_ms,text}` | `set_keepalive` |
| token lifetime for tokens issued from now (0 = already expired; null = as configured) | `token-lifetime` `{secs}` | `set_token_lifetime` |
| request log (listener, method, path, query, headers, body) | `GET /__stub/log`, `DELETE /__stub/log` | `request_log`, `clear_log` |
| all faults off, log cleared (open streams stay) | `reset` | `reset` |

    curl -s -X POST $API/__stub/rest-fault -d '{"route":"create","count":2,"status":503}' -H 'Content-Type: application/json'
    curl -s -X POST $API/__stub/streams/$SID/raw -H 'Content-Type: application/json' \
         -d "{\"data_base64\":\"$(printf 'event: vote\ndata: \xf0\x9f\x91\x8d\n\n' | base64 -w0)\",\"split_at\":[20],\"pause_ms\":200}"
    curl -s $API/__stub/log
