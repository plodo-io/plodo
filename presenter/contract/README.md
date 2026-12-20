# contract/: the drift guard against the .NET API

The Rust client (`plodo-api`) and the stub (`plodo-mock`) were written from `docs/migration/03-api-contract.md`, not from
the running server. This folder makes a later change of `api/` break the build.

| File | What it is |
|---|---|
| `swagger.snapshot.json` | The API's `swagger/v1/swagger.json`, exported by `export-swagger.sh`, keys sorted, 2-space indent |
| `export-swagger.sh <out>` | Builds a **copy** of `api/` in `/srv/dev/tmp/plodo-api-build`, starts it on 127.0.0.1 (free port, dummy secret), fetches swagger, stops it, writes `<out>` normalised. Prints the SDK version. Finds dotnet via `DOTNET_ROOT` or `PATH` |
| `prepare-api-copy.sh` | The copy and its patches (see findings F-versioning, F-xml); used by both scripts |
| `run-sse-tests.sh` | `prepare-api-copy.sh`, then `dotnet test SseContract.Tests` |
| `SseContract.Tests/` | xUnit, boots the API in memory (`WebApplicationFactory<Program>`) with an in-memory session repository |
| `env.sh` | .NET environment (`/srv/dev/cache/...`), sourced by the scripts |

`api/` is never built or written: not one file may appear under it (check: `git status --short --ignored api/` prints nothing).

## Commands (from `presenter/`)

- `cargo xtask drift`: offline, no .NET. The table in `xtask/src/drift.rs` (route, method, request and response field names that the client
  and the stub use) is checked against the snapshot. Exit 0 only without a difference.
- `contract/export-swagger.sh /srv/dev/tmp/fresh.json && cargo xtask drift --fresh /srv/dev/tmp/fresh.json`: the CI check: a fresh export against the snapshot.
- `contract/run-sse-tests.sh`: the stream tests. .NET 8 SDK needed (`dotnet-install.sh --channel 8.0 --install-dir /srv/dev/cache/dotnet`).

## Refreshing the snapshot

After an intended change of `api/`: `contract/export-swagger.sh contract/swagger.snapshot.json`, read `git diff`, then update the table in
`xtask/src/drift.rs`, `plodo-api` and `plodo-mock` to match, and run `cargo xtask drift`.

## When the guard fails

- `cargo xtask drift` names the route and field. Either the Rust side is wrong (fix the client/stub and the table) or the server changed on purpose (refresh the snapshot first, then the Rust side).
- `drift --fresh` lists changed paths (`removed`, `added`, `changed`, snapshot to fresh). Read them as the server's change since the snapshot.
- A failing SSE test means the stream behaviour changed. Update the fixture `plodo-api/tests/fixtures/session-stream.sse`, the stub and the client together.

## Findings about the API as it is in `api/` (reported, not fixed: `api/` is read-only for this work)

- **F-versioning**: `Program.cs` never calls `AddApiVersioning`, so the API does not start (`Lamar: no registration for IApiVersionDescriptionProvider`).
  The scripts patch the copy (one line after `AddMvc()`, only while the call is missing).
- **F-xml**: `ConfigureSwaggerExtension.cs` includes `plodo.Backend.API.xml`, but the csproj does not generate it (only `plodo.Backend.API.old` did). Starting the API throws FileNotFound. The copy gets `GenerateDocumentationFile`.
- **F-program**: `Program` is internal; the copy gets `public partial class Program { }` for the test factory.
- **F-query-auth** (documents "finding 2"): `ConfigureAuthenticationExtension.cs` tests `Request.PathBase` against `/session-stream`, which is empty, so `?access_token=` is never read.
  Observed: **query-string auth only gives 401** (`Query_string_auth_only_gives_the_observed_status`). Header auth gives 200 `text/event-stream`. No token: 401.
- Swagger has 5 operations (the five REST routes); `/health` and `/session-stream` are not in it. It lists 401/403 for DELETE and votes but not the 404 that `POST .../audience` returns (03-api-contract.md section 4.3).
- The stub names the segment `{id}` and `{version}`, swagger `{sessionId}` and `{appVersion}`. No effect on the wire.
- **Stream tests**: header auth gives 200; a vote gives `event: vote` / `data: 👍`; DELETE sends `event: terminate` while the DELETE response is held back (the repository's delete is gated), then 200.
