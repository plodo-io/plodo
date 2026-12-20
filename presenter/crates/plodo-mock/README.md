# plodo-mock

A local stand-in for the plodo backend (the .NET API, which is offline). It speaks the wire contract of
`docs/migration/03-api-contract.md` exactly, including its odd corners (403 vs 401 shapes, `expires: 3600` for a token that
lives 3600 minutes, a vote that need not be one of the options). The Rust client's contract tests and day-to-day development
run against it. In-memory state only. It shares no types with the client on purpose.

## Start

    cargo run -p plodo-mock -- [--port N] [--stream-port N] [--stream-auth both|header-only]
                              [--token-lifetime-secs N] [--demo-votes RATE] [--keepalive-ms N]

It prints both URLs and a line `PLODO_API=... PLODO_STREAM=...` that points a client at it. Ctrl-C shuts it down.

| flag | default | meaning |
|---|---|---|
| `--port N` | free port | listen port on 127.0.0.1 |
| `--stream-port N` | off | serve `/session-stream` only on a second listener (N=0: free port); 404 on the REST port, as the two real hosts |
| `--demo-votes RATE` | off | random `vote` events from each live session's own options, RATE per second per session |
| `--keepalive-ms N` | off | a comment line on new streams every N ms |
| `--stream-auth` | `both` | `both`: header or `?access_token=`; `header-only`: the query token is ignored (net8 build without the fix) |
| `--token-lifetime-secs N` | 216000 | real JWT lifetime (3600 minutes); `expires` in bodies stays 3600 |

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

- In memory: no Cassandra, nothing survives a restart; sessions never expire except by DELETE.
- `GET /v1/app/{version}` returns configured values for any version; it does not fetch GitHub (no 404/500 upstream cases).
- `/health` is always `Healthy`; there is no `Unhealthy` 503.
- No HTTPS, HSTS or redirection; REST and stream share one port unless `--stream-port` is given.
- Errors are problem+json as in the contract; `instance` is a made-up trace id; the 500 handler does not exist.
- Rejoining creates a new audience id each time (as the real server); votes are not stored, only broadcast.
- No keep-alive by default (the real server sends none in a container); the bytes it would send are unknown: the default
  text `: keep-alive` is INFERRED. A forced stream 503 has no body (INFERRED).
- `/__stub/*` (below) does not exist on the real server.

## Faults and control API

Everything is off by default. **`/__stub/*` is for tests only: no client code may call it outside tests.** Over HTTP
(JSON, on the REST listener) or in Rust through `handle.control()` (`Control`); both drive the same state.

| control | HTTP `POST /__stub/...` | Rust |
|---|---|---|
| force next `count` responses of a route (`create delete join vote app`) | `rest-fault` `{route,count,status,body:problem\|empty\|normal,delay_ms}` | `fail_rest` |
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
