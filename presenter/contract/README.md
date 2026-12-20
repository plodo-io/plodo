# contract/: the API snapshot

`swagger.snapshot.json` is the swagger file of the .NET API as it was when that API was retired (keys sorted, 2-space indent).
The Rust client (`plodo-api`) and the stub (`plodo-mock`) were written against it, and the `web/` Worker answers the same contract.

`cargo xtask drift` (offline, no .NET) checks the table in `xtask/src/drift.rs` (route, method, request and response field names that
the client and the stub use) against the snapshot. Exit 0 only without a difference. Run it from `presenter/`; CI runs it too.

The API itself is tested in `web/test/worker` (REST and the event stream, black box). When the contract changes on purpose, change
the Worker, its tests, the snapshot and the table in `drift.rs` together.
