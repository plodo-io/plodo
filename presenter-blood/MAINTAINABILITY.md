# Maintainability: presenter in Rust and in Blood

Independent review by reading the code. Nothing was compiled or run, so every behaviour claim below is traced in the source,
not observed. Build and test times are measured elsewhere. Paths starting `core/`, `api/`, `app/` are under
`presenter-blood/`; others are from the repository root.

## Verdict

**Do not move plodo to Blood now. Look again when it has a compatibility promise (1.0, or months without breaking releases).**

- The language reads well. The pure core and the network worker came across clearly, and effects make dependencies visible.
- The port is a convincing demo, not a replacement: the shell around the core lost safety behaviour, and has no tests that
  would show it.
- The blocker is the ecosystem (three weeks public, breaking releases every few days, Windows experimental), not the syntax.

## Side by side

| Piece | Judgement |
|---|---|
| State machine (`core/machine.blood`, `plodo-core/src/machine.rs`) | Near 1:1, equally readable. The Blood tests carry the Rust test names and assertions in the parts compared. Blood rightly dropped `free_try`, which Rust only writes and never reads (`machine.rs:263`). |
| Persistence rules (`core/persist.blood`) | Clean. `fails { Lost }` and `needs { CredentialStore }` say more than the Rust signatures, and `provide { CredentialStore.Memory }` makes test doubles cheap. |
| Saving in the shell (`app/store.blood`, `plodo-app/src/persist.rs`) | 126 lines against a large module. Shorter mostly because behaviour is missing (below). |
| Network worker (`api/worker.blood`) | The best part: one loop, channels, a `Backend` service faked in tests. `scope`/`fork` is pleasant. One compiler workaround (`worker.blood:453`). |
| UI view (`app/session.blood`, `app/root.blood`) | Readable builder closures. Layout is full of long one-line literals and inline colours (`session.blood:92-105`). |
| Overlay (`app/overlay.blood`) | Small and clear. Motion, sampling and throttle stayed pure in the core, as in Rust. |
| Tests | 161 `test` blocks against 565 Rust `#[test]`/`#[tokio::test]` attributes. Much of the gap is features not ported (updater, usage data, tour, mock server); the shell gap is real. |

## Language: help and burden

Help:
- `needs` lists show what a function can touch; tests swap services without traits or generics plumbing.
- `fails` with `?`/`catch` is compact; `std.Redacted` keeps tokens out of output.
- Ownership without lifetimes; exhaustive `match`.

Burden:
- Effect lists repeat and spread: `needs { Mac, CredentialStore, Fs, Clock, Stdio }` recurs down `app/update.blood`, and
  `run` needs twelve (`app/main.blood:219`). A new effect deep down edits every caller.
- `move`, `view`, `.clone()` noise, including `.clone()` on string constants (`core/machine.blood:311`).
- `try { ... }` into an `Option` discards the error; the port does this for every storage failure (`app/store.blood:18-26, 46-49`).
  Partly habit of this port, but the language makes it easy.
- A struct literal may omit defaulted fields (`app/app.blood`, `App.new`). `Restored` and `Prefs` default everything, so
  forgetting `glow: prefs.glow` at `app/store.blood:116` compiles. Rust's literal would not (no `..default` there).
- Names are written in full (`plodo_core.persist.CredentialStore`) and each package is one flat namespace across its files,
  so files give little encapsulation. This is how the port is written; I did not check what else Blood offers.

## Adding one setting (`glow` as the example)

Blood: `core/persist.blood` (`Prefs`), `core/app.blood` (`State`), `core/app_intent.blood` (`Intent`, `Restored`, maybe
`OverlayCmd`), `core/app_apply.blood` (arm and restore), `core/strings.blood`, `app/settings.blood`, `app/update.blood:76`
(copy into prefs) and `app/store.blood:116` (copy out). The last two compile if forgotten, and no test covers them.

Rust: the same core and screen places plus `PrefsJob`, `on_effect`, `write_job`, `read_restored`, `KEYS`, `OWNED` and
telemetry (skill `add-presenter-setting`). That is more places, but a test catches the classic miss
(`every_member_of_the_preferences_is_read_and_written`). Blood's shorter list comes partly from not using Rune's per-key
prefs, not only from the language.

## Honesty of the port: behaviour lost, traced

1. **Every counted vote rewrites the Keychain and the settings file on the UI thread.** `core/machine.blood:458` emits
   `.Persist`, `core/app_apply.blood:252` maps it to `.SaveSession`, `app/update.blood:81` runs it inline, and
   `app/store.blood:35-63` does a Keychain set (`SecItemDelete` then `SecItemAdd`, `app/mac.m:329-334`) and a full file write.
   Rust uses a writer thread that coalesces writes (`persist.rs:79`, `persist_ten_quick_session_saves_give_one_or_two_writes`).
   In a burst this is the most likely thing to stutter the overlay. It also leaves a moment with no token stored on every vote.
2. **A reaction summary is lost when the token is gone at start.** Rust builds the recap from the saved talk
   (`persist.rs`, `read_restored`; test at `:1241`). `app/store.blood:121` passes only `prefs.recap`.
3. **An unreadable Keychain can erase the saved session.** `core/persist.blood:199-203` clears `prefs.session`, and the shell
   keeps that mutated copy and later writes it whole (`app/store.blood:63`), so any settings change removes a session that
   "another launch may manage". `app/mac.m:305-311` expects exactly this failure after a rebuild. Rust writes only changed keys.
4. **A corrupt or newer settings file is silently replaced by defaults** on the next save, pending session ends included
   (`app/store.blood:6-13`). No log line. Rust logs and salvages `ending`.
5. **Ended sessions never expire.** `Ending` is saved without `expires` (`app/store.blood:74`) and `retry_ends` does not check
   it. An entry whose token cannot be found stays forever. Rust drops expired ones (`read_ends`).
6. **No credential fallback** (Rust `FallbackStore`), no guard against resuming an already ended session after a crash.
7. **Screens plugged or unplugged are not noticed** while running: `DisplaysChanged` is sent only at start and when the window
   is toggled (`app/main.blood:257`, `app/update.blood:126`). Rust subscribes (`app.rs:671`). For a presenter app this matters.
8. Not ported: updater, usage data, tour, single instance, log file, Windows, Linux.

## Tests

- The core tests compared are faithful ports, not watered down.
- `api/mock_tests.blood:70,152` return early, and **pass without testing anything**, unless `PLODO_API`/`PLODO_STREAM` are
  set. The file says so, but the pass count does not.
- The shell has 10 tests (`app/app_tests.blood`) and **none** for `update`, `carry_out`, `store.blood` or the Keychain layer,
  which is where findings 1 to 6 are. Rust has 34 tests in that one persistence file.
- "the QR picture has finder patterns" checks a length and one white margin pixel, no finder pattern (`app_tests.blood:70`).

## Leftovers, safety and FFI

- **Debug hook in the app:** `PLODO_BLOOD_DRIVE` runs commands from a file, including `end` and `quit`
  (`app/drive.blood`, `app/main.blood:229,276`). `layout 9` indexes out of bounds and traps. Remove before any use.
- The recap is copied via a screenshot written to the fixed path `/private/tmp/plodo-blood-recap.png`
  (`app/main.blood:161-172`), then cropped by guessing the card from its navy pixels (`app/mac.m:200-235`). A hack; a
  predictable path in a shared directory.
- The "local server only" guard is `url.contains(...)` (`app/main.blood:192`), so a remote URL with `://localhost:` later in
  it passes, and `from_env(true)` allows plain HTTP. Only reachable by setting the variables. `allow_http: true` is also
  hard-coded (`api/live.blood:18`).
- `app/mac.m` is 341 lines of hand-written Objective-C. It looks sound under ARC on a read (bounds checked on the out
  buffers), but it disables Keychain UI for the whole process with a deprecated call (`:307-311`). The Rust workspace sets
  `unsafe_code = "forbid"` (`presenter/Cargo.toml:36`).
- Blood ships `ui.desktop` with Keychain and Windows Credential Manager storage, clipboard PNG and URL opening. The port
  wrote its own macOS-only versions instead, which also costs portability. Tray, window levels and QR have no package that I
  found.
- The toolchain is not pinned in the project: `run.sh` uses `.toolchain/`, which is git-ignored and 222 MB. A fresh clone
  needs the right compiler version from elsewhere.

## Whose fault

| Cause | Items |
|---|---|
| Language | Effect-list spread; ownership noise; defaulted fields hide omissions; immaturity (compiler workaround) |
| Ecosystem | No tray, window-level or QR package; Windows experimental; AWS-LC wrapper unaudited; no updater |
| This quick port (about an hour) | Findings 1 to 7, drive hook, screenshot hack, own Keychain code, missing shell tests |
| In Rust's favour from age | Crash ordering, write coalescing, fallbacks: lessons that would have to be learned again |

## Newcomers and coding agents

Blood looks like Rust but is not, so habits mislead (`mut` arguments, views, services, `.Variant`). Models and people have
almost no prior knowledge of it; the bundled skill, guide and signature files are necessary, not optional. Compiler limits
surface as odd refusals (`worker.blood:453`). Rust has the opposite profile; what is hard in this app is Rune, which is also
young and niche.

## Ecosystem risk (clone and `gh api`, 2027-01-02)

- **Age:** repository created 12 December 2026; 7,977 commits since. Very fast, largely unsettled.
- **Releases:** 12 compiler releases (v0.0.19 to v0.0.30) from 22 December to 1 January.
- **Breaking changes:** "no backward compatibility before 1.0" (`README.md`). v0.0.27 removed 41 and changed 297
  signatures; v0.0.29 shipped 365 migration rules; v0.0.30 raised the minimum Clang. Migration tooling
  (`blood rewrite --to`) is good, but is work on every upgrade. Dependencies are locked to a commit (`package.lock`).
- **Licence:** MIT. Fine with plodo's AGPL.
- **Platforms:** macOS 15+ Apple silicon and Linux supported; **Windows experimental throughout 0.x**; Intel macOS is
  cross-compile only with no CI (`docs/targets.md`). The UI package lists no screen reader support on Linux.
- **TLS and crypto:** AWS-LC (audited) through a wrapper the README calls new and not separately audited; the pure-Blood TLS
  is unaudited.
- **Bus factor:** one person has about 65% of listed contributions (kitlangton 5,170; next 1,089). Outside pull requests are
  not accepted (`CONTRIBUTING.md`), so a blocking bug cannot be fixed by us upstream. It does have a company (Anomaly)
  behind it and much attention (about 35,800 stars), which is not the same as stability.

## If the experiment continues

In order: move saving off the vote path, fix findings 2 to 5 with shell tests, delete the drive hook, use `ui.desktop`, pin
the toolchain, then try Windows. Windows is the real go/no-go for plodo.
