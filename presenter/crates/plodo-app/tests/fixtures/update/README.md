Test manifests for `plodo-app` (`src/update.rs`, tests `update_manifest_*`). The key below is a throw-away TEST key that signs nothing real; its public half is `TEST_PUBKEY` in `update.rs`.

Regenerate (payload: any 2048-byte file named `plodo-2.1.0-win.zip`; stable uses `--version 2.1.0 --channel stable`, beta `--version 2.1.0-beta.1 --channel beta`):
`PLODO_UPDATE_ED25519_KEY=HyAhIiMkJSYnKCkqKywtLi8wMTIzNDU2Nzg5Ojs8PT4= cargo run -p xtask -- manifest write --version 2.1.0 --channel stable --sequence 7 --base-url https://example.invalid/plodo/releases --payload windows-x86_64=plodo-2.1.0-win.zip --out crates/plodo-app/tests/fixtures/update/latest-stable.json --notes "test fixture"`
