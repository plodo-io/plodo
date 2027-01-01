---
name: add-presenter-setting
description: Add or change a setting of the presenter app (a preference the user chooses and the app remembers), with every place it must be wired through so that it is saved, restored, applied and reported. Use when adding a toggle, a choice or an option to the app, a new value to an existing one, or when a chosen setting does not survive a restart.
---

# Add or change a presenter setting

Show the owner the control and the flow before building (`CLAUDE.md`, "How to work"). Which control: `docs/DESIGN.md`, "Layout and components".
Wording goes in `plodo-core/src/app/strings.rs`.

`glow` (the edge glow switch) is the example to follow: `git grep -in glow` shows its places. All paths are under
`presenter/crates/`.

| Where | What |
| --- | --- |
| `plodo-core/src/persist.rs` | field of `Prefs`, its `Default` (also what a missing key means), the key list in the doc comment, the round-trip tests |
| `plodo-core/src/app/mod.rs` | `State` field and default, the `Intent`, its arm (`SavePrefs`, then `setting(..)`), the `Restored` field and its assignment on restore |
| `plodo-app/src/persist.rs` | `PrefsJob`, `on_effect`, `write_job`, `read_restored`, **and both lists `KEYS` and `OWNED`** (raise the array lengths; keep `install` last in `OWNED`, `write_order` relies on it) |
| `plodo-ui/src/screens/` | the control (`session.rs` or `settings.rs`; a new control under `components/`) |
| `plodo-app/src/overlay_wire.rs` | only if the overlay needs it: `OverlayCmd` (in the core), `OverlayControl`, `carry_out`, also on `Show`; the fake in `plodo-app/tests/it/overlay_trace.rs` |

**The trap:** the compiler and the core's tests do not notice a key missing from `KEYS` or `OWNED` in
`plodo-app/src/persist.rs`: the setting then works until the app restarts. The app crate's test
`every_member_of_the_preferences_is_read_and_written` does (name the new field there); also write and read back the value
through the app's `Saver`.

Then run the skill `change-impact`: a setting also shows on screens, in pictures and in texts.

**Reporting it** (`setting_changed`, only after the user's yes): a `Setting` variant in `plodo-core/src/app/telemetry.rs`,
the server's `SETTINGS` list and the rest of skill `add-usage-event`.
