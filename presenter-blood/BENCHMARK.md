# Benchmark: plodo presenter, Rust vs Blood (2027-01-02)

Times are wall-clock seconds, median (min to max). The two apps are **not equal in scope**: read "Asymmetries" with every table.

## Headline

| Measurement | Rust | Blood | n |
|---|---|---|---|
| Cold build, dev | 140.7 (137.7 to 173.1) | 15.5 (15.5 to 16.5) | 3 |
| Cold build, release | 532.6 (526.8 to 537.9) | 27.7 (27.3 to 27.8) | 3 |
| No-op rebuild, dev | 0.35 (0.35 to 0.43) | 0.21 (0.20 to 0.24) | 5 |
| Core edit → dev app built | 4.45 (3.78 to 5.03) | 1.60 (1.45 to 1.97) | 5 |
| View edit → dev app built | 3.66 (3.49 to 4.41) | 1.71 (1.63 to 1.81) | 5 |
| Core edit → affected tests | 1.89 (1.50 to 4.73), 170 tests | 0.98 (0.91 to 1.09), 5 run of 117 | 5 |
| View edit → affected tests | 43.7 (42.8 to 49.2), 131 tests | 4.31 (4.20 to 4.36), 10 run of 10 | 5 |
| Full suite, cold | 280.0 (279.9 to 280.7), 545 tests | 29.6 (28.4 to 31.7), 161 tests | 3 |
| Full suite, warm | 77.9 (76.9 to 77.9), 545 run | 6.45 (6.35 to 6.52), 31 run, 130 cached | 3 |
| Release binary, stripped | 48.1 MiB | 5.2 MiB | |
| Build output after a cold dev build | 2.3 GiB | 135 MiB | |

## Asymmetries (what makes this unfair, and to whom)

**Favour Blood**
- **Less app.** No updater, usage data, tour, log file, store variant, headless snapshots, accessibility checks or logo glint; screen transitions and other polish are reduced or absent. macOS only (the Rust crates also carry Windows and Linux code).
- **Fewer tests:** 161 against 545. The view layer has 10 tests against 131 in `plodo-ui` plus those in `plodo-app`. Test times compare two different suites, not two test runners.
- **AWS-LC is prebuilt.** `blood pkg fetch` downloads it as static libraries (not counted). Cargo compiles it from C (`aws-lc-sys` build script: 70 s in the dev build, 155 s in release, overlapping other jobs, so not simply subtractable).
- **UI framework size.** Rune is about 50 crates and dominates the Rust builds (`rune-runtime` alone: 58 s dev, 385 s release). Blood's `ui` is much smaller. This measures the two frameworks as much as the two compilers.
- **Memory pressure.** The machine has 16 GB and had about 11 of 12 GB swap in use (measured during and after the builds, not before). Rust release builds pushed the load average to 66-110. Rust wall times, release above all, are probably inflated; on a machine with more RAM the gap would likely be smaller.

**Favour Rust**
- Blood release keeps overflow checks; Rust release does not (`opt-level=3`, no LTO, 16 codegen units; the repository sets no release profile).
- Rust dev builds of this workspace carry full debug info for the five workspace crates (a 209 MiB binary), which costs link time. This one cuts both ways: it is extra work Rust does.
- Rust ships a precompiled std. Blood ships a prebuilt std *check* store with the toolchain, but its cold build still generates code for the std parts it uses (166 objects, included in the time).

**Not controlled**
- One core was taken the whole time by an unrelated browser process. Other apps were open.
- The first Rust dev repetition was slower (173 s) than the other two (138, 141 s).

## Method

- Apple M2, 8 cores (4 performance + 4 efficiency), 16 GB, macOS 27.0.1, Apple clang 21.
- Rust 1.99.1 (`presenter/rust-toolchain.toml`). Blood 0.0.30 (`presenter-blood/.toolchain`, `--frozen --offline`).
- Dependencies were fetched first and are not counted.
- Rust builds `-p plodo-app` with default features (includes self-update), `--target-dir` outside the checkout; `presenter/target` was not touched. Blood builds `build app --dev|--release`.
- Blood ran on a byte-identical copy of the workspace outside the checkout, with `BLOOD_CACHE_DIR` and `BLOOD_PKG_CACHE` there too. Cold means an empty cache or target folder. Cold builds of the two alternated.
- Full suite: Rust `cargo test -p plodo-core -p plodo-api -p plodo-ui -p plodo-app`; Blood `blood test`.
- Edits: **core** adds a new early return with a new constant to `format_count` (same change in both). **View** changes one spacing value on the recap card (`recap.rs` / `recap.blood`), a new value each time. So nothing came from a content cache.
- Before each timed incremental command, the same command ran untimed on the original source, so the timed run saw one edit. Each command got its own edit (a build never reused the check's work). Order of Rust and Blood alternated between repetitions.
- Every edit was restored; `git diff --stat` is empty for `presenter/`.
- A deliberate type error was caught by both `blood check core` and `blood check`, so the fast check times are real checks.

## Cold and no-op

| | Rust wall | Rust CPU s | Blood wall | Blood CPU s |
|---|---|---|---|---|
| Cold dev | 140.7 | 601 | 15.5 | 52 |
| Cold release | 532.6 | 2561 | 27.7 | 104 |
| Cold full suite | 280.0 (compile 182) | 1007 | 29.6 | 72 |
| Warm full suite | 77.9 (compile 0.6) | 174 | 6.45 | 6 |
| No-op dev build | 0.35 | 0.3 | 0.21 | 0.2 |
| No-op release build | 0.60 (0.56 to 0.80) | 0.4 | 0.21 (0.20 to 1.65) | 0.2 |
| No-op check | 0.46 (`check -p plodo-app`) | 0.4 | 0.10 (`check`) | 0.1 |
| No-op tests, one crate/package | 0.48 (core) | 0.5 | 1.92 (core: 4 run, 113 cached) | 2.4 |
| No-op tests, all | 77.1 | 172 | 7.42 (31 run, 130 cached) | 7.6 |

Blood's `test` reruns some tests every time (those that touch the network, files and so on) and reuses the rest.

## Incremental (5 repetitions each)

### Core logic edit

| Step | Rust command | Rust | Blood command | Blood |
|---|---|---|---|---|
| Check, edited unit | `clippy -p plodo-core` | 0.86 (0.82-1.06) | `check core` | 0.19 (0.16-0.31) |
| Check, whole app | `check -p plodo-app` | 1.16 (1.10-1.62) | `check` | 0.12 (0.12-0.14) |
| Build app | `build -p plodo-app` | 4.45 (3.78-5.03) | `build app --dev` | 1.60 (1.45-1.97) |
| Affected tests | `test -p plodo-core` | 1.89 (1.50-4.73), compile 1.1 | `test core` | 0.98 (0.91-1.09) |
| All tests | four crates | 123.0 (115.1-147.0), compile 19 | `test` | 7.49 (7.39-8.20), 32 of 161 run |

### View edit

| Step | Rust command | Rust | Blood command | Blood |
|---|---|---|---|---|
| Check, edited unit | `clippy -p plodo-ui` | 0.74 (0.74-0.93) | `check app` | 0.22 (0.21-0.22) |
| Check, whole app | `check -p plodo-app` | 0.96 (0.84-1.20) | `check` | 0.16 (0.16-0.17) |
| Build app | `build -p plodo-app` | 3.66 (3.49-4.41) | `build app --dev` | 1.71 (1.63-1.81) |
| Affected tests | `test -p plodo-ui` | 43.7 (42.8-49.2), compile 2.4 | `test app` | 4.31 (4.20-4.36) |
| All tests | four crates | 113.7 (112.1-126.0), compile 18 | `test` | 7.71 (7.63-8.40), 40 of 161 run |

`clippy` also lints; `blood check` is type and ownership checking only (`blood lint` was not timed).

Rust test times are mostly **running** tests, not compiling: several integration and UI tests take real time (one `plodo-ui` binary alone about 38 s). That is a property of this suite, and could be improved without changing language.

## Binary size

| | Rust | Blood |
|---|---|---|
| Dev | 208.8 MiB (stripped 126.9) | 10.2 MiB (stripped 8.2) |
| Release | 60.5 MiB (stripped 48.1) | 5.2 MiB (stripped 5.2) |
| Dynamic libraries linked | 28 | 16 |

Most of the size gap is unexplained here: Rune, the updater, fonts and assets are in the Rust binary; the Blood app reads assets from `presenter/assets` at run time (`PLODO_BLOOD_ASSETS`), so they may not be embedded. Do not read this as a language difference.

## Disk

| | Rust | Blood |
|---|---|---|
| After cold dev build | 2352 MiB | 135 MiB |
| After cold release build | 1163 MiB | 134 MiB |
| After cold full suite | 4892 MiB | 168 MiB |
| After the incremental session | 8487 MiB (test folder) | 420 MiB (dev cache) |
| Toolchain | 1692 MiB | 222 MiB |
| Fetched packages | in the shared cargo registry, not isolated | 73 MiB |

## Code size

Non-blank, non-comment lines; `plodo-mock` and `xtask` not counted. Rust `#[cfg(test)]` blocks, `tests/` and `tests.rs` count as test. "Ported scope" drops whole files only.

| Layer | Rust total prod / test | Rust ported scope prod / test | Blood prod / test |
|---|---|---|---|
| core | 3333 / 4334 | 2978 / 4280 | 2183 / 2036 |
| api | 1411 / 2838 | 1198 / 2487 | 977 / 648 |
| ui + app | 9422 / 8128 | 7184 / 6392 | 2233 / 87 |
| native Objective-C | 0 / 0 | 0 / 0 | 284 / 0 |
| **All** | **14166 / 15300** | **11360 / 13159** | **5677 / 2771** |

Non-whitespace characters, production, ported scope (less sensitive to line style): core 65646 vs 52206 (1.26×), api 27577 vs 25995 (1.06×), ui+app 159187 vs 65354 + 9922 ObjC (2.1×).

- **Core** is the closest like-for-like comparison of the languages: Rust has 1.36× the production lines and 1.26× the characters of Blood.
- The api and core layers are close in characters. The large ui+app gap is mostly missing features and polish still counted on the Rust side, because only whole files were excluded. It is not evidence that Blood UI code is 2-3× shorter.

Excluded from the Rust side (prod / test lines):

| Excluded | Files | Lines |
|---|---|---|
| Updater | `app/update.rs`, `dialog.rs`, `early.rs` | 814 / 743 |
| Telemetry | `core/app/telemetry.rs`, `api/telemetry.rs`, `app/usage.rs`, two test files | 573 / 723 |
| Tour | `core/app/tour.rs`, `ui/screens/tour.rs` | 619 / 0 |
| Headless snapshot and accessibility tooling | `app/scenes.rs`, `tests/cli.rs`, `tests/tree.rs` | 342 / 408 |
| Log file | `app/log.rs` | 237 / 160 |
| Logo glint | `ui/components/glint.rs` | 147 / 53 |
| Store/update channel | `core/channel.rs` | 42 / 54 |
| Windows only | `app/win.rs`, `build.rs` | 32 / 0 |

Still inside "ported scope" although not (fully) ported: telemetry, tour and updater code inside mixed files (`app.rs`, `rest.rs`, `screens/mod.rs`), Windows and Linux branches, screen transitions, glass surfaces.

## Dependencies

| | Rust | Blood |
|---|---|---|
| Third-party units in the app (macOS) | 212 crates (206 without self-update), about 50 of them Rune | 18 locked packages |
| Lock file entries | 395 crates (all members and platforms) | 18 |
| Sources | crates.io and one Rune git revision | one git repository at one commit (the Blood monorepo) |
| Native code | AWS-LC built from source | AWS-LC and Argon2 as downloaded binaries; own `mac.m` |

A Blood package and a Rust crate are not the same unit. All Blood packages come from the same pre-alpha project as the compiler, so 18 packages still means one supplier for language, std, UI, HTTP and TLS.
