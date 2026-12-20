# Batch 04 — workspace tooling, gate runbook, plan fixes, release checklist and disk hygiene (4 tasks, run in parallel)

Backlog: `../PROGRESS.md`. Queue: `queue.md`. Send each fenced brief below as it is; each one is complete on its own.
Written 2026-12-20 after batch 03 (T11, T07, T20, T15, T54 done; `cargo xtask ci` and `cargo deny check licenses` pass).
No Rune code in this batch. Only T09 builds.

| task | model | backlog ids | owns (nobody else writes here) |
|---|---|---|---|
| T09 | Sonnet | M1-x2, CI-ci (the `xtask ci` half), input for M1-x1; disk rule D9.4 | `presenter/Cargo.toml`, `presenter/Cargo.lock`, `presenter/crates/*/Cargo.toml`, `presenter/xtask/`, `presenter/README.md` (one section), `presenter/target` |
| T28 | Sonnet | PREP-4, runbook halves of R5-1 and R5-6 | `docs/migration/gate-runbook.md` (new) |
| T29 | Sonnet | R5-7, plan-text halves of R5-1 to R5-6 | `docs/migration/00-migration-plan.md` |
| T53 + T55 | Haiku | CI-protect-doc, checklist half of R5-5, DISK | `docs/migration/release-protection-checklist.md` (new), one note in `docs/migration/09-spike-results.md`, `presenter/spikes/rune-linux-check/target` (cleaned), `/srv/dev/tmp/plodo-disk-survey.txt` (new) |

Changes against `queue.md` as it stood after batch 03: T09 and T29 run on Sonnet (PROGRESS.md D10). T55 is new (D12) and
rides in T53's brief. T09 also sets the debug-info profile (D9) and rebuilds `presenter/target` once.

## Who has what

- **The Rust workspace: T09 alone.** No other task of this batch runs cargo in `presenter/`. T55 runs cargo only in the
  spike folder `presenter/spikes/rune-linux-check`, which is its own workspace with its own target.
- **The plan `00-migration-plan.md`: T29 alone writes it; T28 and T53 read it at the same time.** T29 must not move a
  line (D11), so the line ranges in the other two briefs stay right. T28 and T53 take the round-5 corrections from
  `review-round-5.md` themselves and do not wait for T29.
- **`09-spike-results.md`: T55 adds one note at the end of §L0.** T28 reads the file and does not write it.
- `PROGRESS.md` and `tasks/`: PM only.

Before dispatch the PM copies nothing: T29 makes its own before-copy in `/srv/dev/tmp`.

After the batch the PM runs, in `/srv/dev/worktrees/plodo/slot-1/presenter`:
`cargo xtask ci && cargo xtask bug-table && crates/plodo-mock/smoke.sh`
then `diff /srv/dev/tmp/plodo-plan-before-T29.md /home/lars/Repos/plodo/docs/migration/00-migration-plan.md` (only the
seven findings and §24), `df -h /srv/dev`, reads `/srv/dev/tmp/plodo-disk-survey.txt`, checks the runbook against plan
lines 977–994 and the checklist against 938–945, sets M1-x1 from the bug table, updates PROGRESS.md and commits on
`rust-presenter`.

---

## T09 — workspace dependencies, lints, `xtask ci` and `xtask bug-table` (Sonnet)

```text
You are tidying the build tooling of the plodo presenter rewrite (an Electron desktop app being rewritten in Rust). The
Rust workspace has three library crates and a task runner called xtask. `cargo xtask ci` is the one command every later
piece of work is accepted with, so it has to check the right things and fail loudly. You change manifests and the xtask
crate; you do not change the behaviour of any library crate.

ENVIRONMENT
- Linux x86_64 dev box, cargo and rustc 1.99.1, cargo-deny 0.20.2 installed. No macOS or Windows machine. Do not use sudo.
- Git worktree /srv/dev/worktrees/plodo/slot-1 (branch rust-presenter), Rust workspace in its folder presenter/.
- You own for this batch: presenter/Cargo.toml, presenter/Cargo.lock, the Cargo.toml of crates/plodo-core, plodo-api and
  plodo-mock, the whole folder presenter/xtask/, and ONE new section in presenter/README.md. You are the only agent
  that builds in presenter/ during this batch.
- Do not edit any .rs file under presenter/crates/, nor deny.toml, rust-toolchain.toml, .cargo/config.toml, spikes/.
- Builds go to presenter/target: leave CARGO_TARGET_DIR unset (`unset CARGO_TARGET_DIR` if your shell has it).
  TMPDIR=/srv/dev/tmp, never /tmp. The disk is 93 % full (20 GB free): see step 2.
- Read-only for you: api/, client-app/, presenter-app/, /home/lars/Repos/plodo/docs. Do not commit or push.

READ FIRST (only these)
- presenter/Cargo.toml, the three crate manifests, presenter/xtask/src/main.rs (96 lines), presenter/README.md, deny.toml.
- /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 923-946 (CI: what the pipeline will run; you build
  the local equivalent of its Ubuntu job, nothing about GitHub).
- /home/lars/Repos/plodo/docs/migration/PROGRESS.md: the table under the heading "## G. Bug and mismatch decisions"
  (about 30 lines: the ids B1-B21, M2, M3, M5, M6, M11 and the test named for each).
- The Cargo reference for workspace dependency inheritance, `[workspace.lints]` and profile overrides
  (`[profile.dev.package."*"]`): look the exact syntax up before you write it.

BUILD
1. presenter/Cargo.toml: a `[workspace.dependencies]` table with every external crate that two or more members use, at
   the version in use today (no upgrade; if two members differ, take the higher and say so), and the three plodo crates
   by path. The members then say `name.workspace = true`, with their features kept exactly as they are (feature lists
   that differ per member stay per member; `default-features` choices keep their effect: check `cargo tree -e features`
   before and after for reqwest and tokio). The commented-out Rune pin stays commented out; change its comment to
   "RUNE-L0 passed on 2026-12-20; task T30 enables these lines". Cargo.lock must not gain or lose a package: compare
   `cargo tree --workspace --prefix none | sort -u` before and after.
2. Disk rule: add to presenter/Cargo.toml
     [profile.dev.package."*"]
     debug = false
   with a comment "dependencies without debug info: keeps target/ small (PROGRESS.md D9)". Then run `du -sh target`,
   `cargo clean` ONCE in presenter/ (first confirm that `cargo metadata --no-deps --format-version 1` names
   /srv/dev/worktrees/plodo/slot-1/presenter/target as target_directory; if it names anything else, stop and report),
   rebuild through the acceptance commands, and run `du -sh target` again. Both sizes go into the report.
3. Lints: `[workspace.lints]` with `unsafe_code = "forbid"` (rust) and `all = "warn"` (clippy, priority -1), and
   `[lints] workspace = true` in each member. You may add further lints only if the present code passes them with no
   edit to a .rs file outside xtask; a lint you wanted and had to leave out is named in the report.
4. xtask, one file per subcommand so that later tasks each edit only their own file:
   - src/ci.rs: `cargo xtask ci` runs, in this order and stopping at the first failure with its exit code:
     fmt check; clippy for the workspace with all targets and -D warnings; tests for the workspace; the Rune check;
     `cargo deny check licenses`. If cargo-deny is not installed the step fails with a line that says how to install it.
     The Rune check: (a) no workspace member except `plodo-ui` and `plodo-app` (they do not exist yet) has a package
     whose name starts with `rune` in its normal dependency tree; (b) `plodo-api` has no normal dependency on
     `plodo-mock`. The member list comes from `cargo metadata`, not from a list typed into the code. Unit-test the
     decision function with made-up dependency lists: a `rune` in plodo-core fails, a `rune` in plodo-ui passes, a crate
     named `prune` does not count.
   - src/bug_table.rs: `cargo xtask bug-table` prints one line per id of the table you read in PROGRESS.md section G
     (the id list is a constant in the code, in table order): the id, then every test function in presenter/crates
     whose name starts with the id in lower case followed by `_` (for B1: `b1_`, which must not match `b10_`), with its
     crate. Three ids have no test on purpose; give them a waiver with the reason, in a second constant: B17 ("by
     construction; reviewed in T40"), B18 ("menu model test comes with T44"), M6 ("not applicable to a native
     client"). An id with neither a test nor a waiver is printed as MISSING and makes the command exit 1. Find the
     tests by scanning the .rs files for `fn <name>` (std only, or a crate you add with `cargo add`); unit-test the
     matching rule (b1 against b10, a waiver, a missing id).
   - Placeholders: src/assets.rs, compat_yaml.rs, drift.rs, record_sse.rs, manifest.rs, each with one
     `pub fn run(args: &[String]) -> i32` that prints "not implemented yet (task Tnn)" and returns 2. Subcommand
     names and owners: `assets` (T12), `compat-yaml` (T13), `drift` (T17), `record-sse` (T18), `manifest` (T52).
   - src/main.rs: only the argument dispatch and the help text, which lists every subcommand in one line each.
   - Every dependency you add to xtask is added with `cargo add`, never with a version typed from memory, and must
     pass `cargo deny check licenses`. Prefer few: the standard library is enough for most of this.
5. presenter/README.md: one section "## Checks" (at most 15 lines) that says what `cargo xtask ci` and
   `cargo xtask bug-table` do. Change nothing else in the file.

IF IN DOUBT
- Do not invent a rule the plan does not have. Mark the spot with `// OPEN:` and name it in the report.
- If a manifest change makes a library crate fail to compile or a test fail, the manifest change is wrong: undo it.
  Never repair by editing a library source file.

ACCEPTANCE (run in /srv/dev/worktrees/plodo/slot-1/presenter; all must pass)
- cargo xtask ci                       (ends with a line that says it passed; all five steps shown)
- cargo xtask bug-table                (exit 0, no MISSING; 26 ids)
- cargo xtask --help && cargo xtask assets; echo $?        (help lists 7 subcommands; the placeholder prints its line, code 2)
- cargo test -p xtask
- crates/plodo-mock/smoke.sh
- for i in 1 2 3; do cargo test -p plodo-api --test contract_sse || break; done
- No library source changed. Before your first edit run
    find crates -name '*.rs' | sort | xargs sha256sum > /srv/dev/tmp/plodo-t09-rs-before.txt
  and at the end `sha256sum -c --quiet /srv/dev/tmp/plodo-t09-rs-before.txt` must print nothing.
- df -h /srv/dev | tail -1 ; du -sh target

REPORT BACK in at most 15 lines: files changed (names only), the workspace dependencies moved (count) and any version
you had to unify, lints set and lints left out, dependencies added to xtask with versions, the bug-table summary (ids
with tests, waived, missing), target size before and after with the free disk space, the result of each acceptance
command, every OPEN point, blockers. Never paste code in the report.
```

---

## T28 — gate runbook for the operator (Sonnet)

```text
You are writing the runbook for a hardware test of the plodo presenter rewrite (an Electron tray app with a transparent
full-screen overlay, being rewritten in Rust on the Rune UI framework). The test is called the M0a proof gate: over five
days a person (the operator) runs four small spike programs (P1 overlay, P2 tray and shell, P3 sprites, P4 bundle and
update) on a real Mac and a real Windows PC and writes down pass or fail per criterion. The result decides whether the
project stays on Rune or switches framework. The operator has not read the plan: your document is all they get.
You write one Markdown file. No code.

ENVIRONMENT
- You write exactly one file: /home/lars/Repos/plodo/docs/migration/gate-runbook.md (new). Everything else is read-only.
- No builds, no network, no commits. TMPDIR=/srv/dev/tmp if you need a scratch file, never /tmp.
- Another agent edits 00-migration-plan.md while you read it, inside existing lines only (the line numbers below stay
  right). Its edits are the corrections of review round 5; you take those corrections from review-round-5.md
  yourself (see CONTENT 2 and 6), so it does not matter whether you see the plan before or after.

READ FIRST (only these; all under /home/lars/Repos/plodo/docs/migration/)
- 00-migration-plan.md lines 167-198 (the triggers T1-T5 and the rules around them) and 967-994 (the gate: preparation,
  baseline rule, the table of P1-P4 with every exit criterion, the gate decision). Lines are very long: read them whole.
- review-round-5.md lines 77-87 (finding 1: how the 0.7.3 VM snapshot must be prepared) and 127-132 (finding 6: the
  Desktop shortcut in the P4.4 pass rule).
- PROGRESS.md: the table under the heading "## C. M0a proof gate" (rows PREP-1 to GATE: the ids P1.1 ... P4.5 you
  must use, one row each) and row Q11 in section A (the hardware).
- 09-spike-results.md (where results are recorded: its table form and the "Defects" table).

CONTENT of gate-runbook.md, in this order
1. What this is (at most 10 lines): purpose, who runs it, how long, what comes out. What the operator needs before day
   1: the machines of Q11, the items PREP-1 to PREP-4, the spike binaries.
2. Preparation, as numbered steps with a tick box each: scratch GitHub repo (PREP-1); the two Windows VM snapshots
   (PREP-2) with the corrected procedure of review finding 1, step by step: networking off, install, end the app from
   Task Manager and not with Quit, edit resources\app-update.yml to point at the scratch repo, check the version in
   Apps & features, only then take the snapshot, and one sentence saying why (0.7.3 updates itself to 1.0.1 when it has
   network); the Electron baseline app (PREP-3) and its 10-minute start check.
3. One section per item P1, P2, P3, P4. For each criterion of plan lines 977-982 one block with the PROGRESS.md id
   (P1.1 ... P4.5; P1.4a is its own block): what to do, as steps a person can follow; what counts as pass, in the
   plan's own terms and numbers; which evidence to keep (screenshot, recording, printed report, timestamp file); on
   which OS. Keep the baseline rule visible: where the plan says a case is run with the Electron baseline beside it,
   the block has two result cells (spike, baseline).
   After the criteria of each item: the column "In-Rune alternatives before a trigger" of the plan's table as an
   ordered list "if this fails, try in this order", and when the one extension day applies.
4. Result tables to fill in: per item one table with the rows = criterion ids and the columns = Windows 11, macOS,
   (Windows VM without GPU where the plan names it), evidence file, note. Use the same column order as
   09-spike-results.md so that the rows can be copied over.
5. The arithmetic sheet: for T2 (the sprite numbers N_rune and N_base under the one protocol of P3.1, and the pass rule
   `N_rune >= min(300, 0.8 * N_base)`) and for T3 (the sums R and G and the rule `R - G < -1.5`): a table with one line
   per input, an empty cell for the measured value, and the formula written out, so the operator only fills numbers.
   Take every definition from plan lines 167-198; if a term is not defined there, do not define it yourself: write
   `OPEN:` and the question.
6. P4.4 pass rule with the addition of review finding 6: the user-Desktop plodo.lnk starts 2.0 when
   `--desktop-shortcut` was forwarded; Public Desktop and taskbar pins stay with the loop breaker.
7. Defects: when and how to write a row into the "Defects" table of 09-spike-results.md (what was done, what
   happened, OS, build, trigger candidate), and the rule that a failure the baseline also shows is a product limit.
8. The gate decision (plan lines 984-992) as a decision table: outcome, condition, who decides. No Linux result counts.
9. Day plan: a suggested order over the five days and the extension days, at most 12 lines.

RULES
- Every pass criterion, number and threshold comes from the lines you read. Invent none. Where the plan is silent or
  two places disagree, write `OPEN:` with the question, and list these in your report.
- The spike programs do not exist yet. Name them by folder (presenter/spikes/p1-overlay, p2-shell, p3-sprites,
  p4-update, electron-baseline, frame-check) and where a step needs a command line, write the step and mark the
  command "(exact command: filled in when the spike is written, tasks T23-T27)". Do not make up flags.
- Plain language for a careful tester who is not a Rust developer. Short sentences, numbered steps, no plan
  cross-references the reader cannot follow (cite the plan section in brackets at the end of a block instead).
- At most 450 lines.

ACCEPTANCE
- wc -l /home/lars/Repos/plodo/docs/migration/gate-runbook.md          (at most 450)
- Coverage: for each of these ids there is a block and a result row: P1.1, P1.2, P1.3, P1.4, P1.4a, P1.5, P1.6, P1.7,
  P2.1, P2.2, P2.3, P2.4, P2.5, P3.1, P3.2, P3.3, P3.4, P4.1, P4.2, P4.3, P4.4, P4.5. Check with
  `for i in P1.1 P1.2 P1.3 P1.4 P1.4a P1.5 P1.6 P1.7 P2.1 P2.2 P2.3 P2.4 P2.5 P3.1 P3.2 P3.3 P3.4 P4.1 P4.2 P4.3 P4.4 P4.5; do printf '%s %s\n' $i $(grep -c "$i\b" gate-runbook.md); done`
  (every count at least 2).
- Every exit criterion of plan lines 977-982 is in one of the blocks: say in the report how many criteria you counted
  per item in the plan and how many blocks you wrote per item. A plan criterion with no PROGRESS.md id is named.

REPORT BACK in at most 15 lines: the line count, criteria per item in the plan against blocks written, plan criteria
that have no PROGRESS.md id (or ids with no plan criterion), every OPEN point with its question, anything you could not
do. Never paste file contents in the report.
```

---

## T29 — apply review round 5 to the plan, without moving a line (Sonnet)

```text
You are making seven small corrections to a long planning document, the migration plan of the plodo presenter rewrite
(Electron -> Rust). A review (round 5) found seven minor points and gave the fix for each. Other documents and task
briefs cite this plan by line number, so the corrections must not move any line: this is the hard rule of the job.

ENVIRONMENT
- You write exactly one file: /home/lars/Repos/plodo/docs/migration/00-migration-plan.md (1294 lines, about 200 KB,
  most paragraphs and table rows are ONE very long line each). Everything else is read-only.
- The folder is not under version control. Your FIRST action, before any edit:
    cp /home/lars/Repos/plodo/docs/migration/00-migration-plan.md /srv/dev/tmp/plodo-plan-before-T29.md
  If that copy already exists, do not overwrite it (an earlier run made it): work on, and say so in the report.
- No builds, no network, no commits. TMPDIR=/srv/dev/tmp, never /tmp.
- Two other agents read the plan while you edit it. Make each correction as one small in-place replacement; never
  rewrite or re-save the whole file from memory, never reflow or re-wrap text, never touch a line you were not told to.

READ FIRST
- /home/lars/Repos/plodo/docs/migration/review-round-5.md lines 73-147: the seven findings, each with evidence and
  "Fix". The fix text is your specification. References like `00:863` mean line 863 of the plan.
- In the plan, only the places the findings name. Find them by line number AND by their wording (search for the quoted
  words), and read the whole line before you change it: sections 2.1 (line 83 on), 4.0 (line 157), 4.2 (lines
  223-282), 11.3 (lines 855-863), 12 (lines 938-945), 13 (the "Preparation" paragraph of M0a near line 971, the P4 row
  of the table near line 982, the estimate range near line 1032), 14 (rows R7 and R8, near lines 1052-1056), and the
  last section (line 1277 on) to see the form of a revision log.

THE SEVEN CORRECTIONS (one per finding; take the wording of each fix from the review)
1. Finding 1: in the M0a preparation paragraph, the procedure for the 0.7.3 snapshot (networking off; end from Task
   Manager, not Quit; edit resources\app-update.yml to the scratch repo; check the version in Apps & features; then
   snapshot). In section 2.1 and in row R7: one sentence each that the 0.x population is limited to installs that
   have been dormant since May 2020, and that the design is unchanged.
2. Finding 2: section 4.2: one entry call (`apply::run_if_asked_with(ApplyHostConfig::new(..).with_windows(..))`) in
   place of the two calls, the note that the `win-install` feature of `rune-update` must be on, and the [S] tag on
   the builder dropped.
3. Finding 3: `product_spec()` gets `.with_publisher("Thinkability ApS")`, and its channel follows the build.
4. Finding 4: section 11.3: the channel is chosen at compile time (beta tags build with channel "beta"); a stable build
   ignores the pref; the beta cycle tests both ends. Use the first fix of the finding, not the alternative.
5. Finding 5: section 12: item 1 says that the publish job creates the draft, uploads the assets and publishes, all
   inside the protected job; the residual-risk line also names re-marking an existing release as Latest; R8 reads
   "verified by the protected job before it publishes".
6. Finding 6: the P4.4 pass rule gains "the user-Desktop `plodo.lnk` starts 2.0 when `--desktop-shortcut` was
   forwarded"; Public Desktop and taskbar pins stay with the loop breaker.
7. Finding 7: state how the range 41-63 is composed (replacements of 10 days, plus 2 extension days, plus 1); drop
   the "review round 1" remark in section 4.0.
Then append, at the very end of the file, a new section "## 24. Revision log (round 5)" in the form of section 23: one
line per finding saying what changed and where. This is the only place where lines are added.

THE LINE RULE
- Lines 1 to 1294 keep their numbers. A correction is made inside the existing line (prose and table rows are single
  lines, so a sentence more does not add a line).
- In a code block (section 4.2), where the fix would remove a line, put a comment line in its place; where it would add
  one, merge it into a neighbouring line or replace a line that goes away. If you cannot keep the count in a block,
  stop that one correction, leave the block as it was, and report it.
- Change nothing else: no typo fixes, no renumbering, no other findings.

IF IN DOUBT
- If a finding's place reads differently from what the review quotes (the plan was revised after the review), do not
  guess: leave it, and report the line and what you found.

ACCEPTANCE
- cd /home/lars/Repos/plodo/docs/migration
- diff <(grep -n '^#' /srv/dev/tmp/plodo-plan-before-T29.md) <(grep -n '^#' 00-migration-plan.md)
  (the only difference is the one new heading "## 24." after the old last line)
- diff /srv/dev/tmp/plodo-plan-before-T29.md 00-migration-plan.md | grep '^[0-9]'
  (the hunk headers: report how many there are and their line numbers. Every changed line must belong to one of the seven findings or to section 24;
  before line 1295 every header is a change of equal length on both sides, such as `863c863`: no "a", no "d".)
- grep -c 'with_publisher("Thinkability ApS")' 00-migration-plan.md      (at least 1)
- grep -n 'review round 1' 00-migration-plan.md      (no hit in section 4.0, lines 135-207)
- wc -l 00-migration-plan.md     (1294 plus the lines of section 24)

REPORT BACK in at most 15 lines: per finding the line numbers changed (no text), the number of diff hunks, the new total
line count, the result of each acceptance command, any correction you did not make and why. Never paste file contents.
```

---

## T53 + T55 — release-protection checklist, and disk hygiene (Haiku)

```text
Two small jobs for the plodo presenter rewrite (an Electron desktop app being rewritten in Rust): first free disk space
by cleaning ONE build folder, carefully, then write one checklist document. Do them in this order. The first job
deletes files: follow it to the letter and delete nothing that is not named.

ENVIRONMENT
- Linux x86_64 dev box, cargo 1.99.1. Do not use sudo. No network is needed. Do not commit or push.
- You may write exactly these: 
  /home/lars/Repos/plodo/docs/migration/release-protection-checklist.md (new),
  /home/lars/Repos/plodo/docs/migration/09-spike-results.md (ONE note added, see JOB 1 step 4),
  /srv/dev/tmp/plodo-disk-survey.txt (new),
  and you may run `cargo clean` in ONE folder: /srv/dev/worktrees/plodo/slot-1/presenter/spikes/rune-linux-check.
  Everything else on this machine is read-only for you, in particular /srv/dev/tmp/* of other projects,
  /srv/dev/worktrees/daggry, /srv/dev/worktrees/software-factory, /srv/dev/cargo-targets, /srv/dev/sccache, and
  /srv/dev/worktrees/plodo/slot-1/presenter/target (another agent is building there right now).
- Never use `rm`. The only deleting command you run is the one `cargo clean` of step 3.
- `unset CARGO_TARGET_DIR` at the start of every shell command that runs cargo. TMPDIR=/srv/dev/tmp, never /tmp.

JOB 1 (T55): disk hygiene. The disk /srv/dev is 93 % full.
1. Record the start: `df -h /srv/dev | tail -1` and
   `du -sh /srv/dev/worktrees/plodo/slot-1/presenter/spikes/rune-linux-check/target`.
2. Check that everything worth keeping from the spike lies OUTSIDE its target folder. In
   /srv/dev/worktrees/plodo/slot-1/presenter/spikes/rune-linux-check these must exist: Cargo.toml, Cargo.lock,
   rust-toolchain.toml, src/main.rs, evidence/snap.png, evidence/tree.json. And
   /home/lars/Repos/plodo/docs/migration/09-spike-results.md must have the section "## L0" with its result table.
   If any of these is missing: do NOT clean; go on with step 5 and report what is missing.
3. Check where cargo will clean, then clean:
     cd /srv/dev/worktrees/plodo/slot-1/presenter/spikes/rune-linux-check
     unset CARGO_TARGET_DIR; cargo metadata --no-deps --format-version 1 | grep -o '"target_directory":"[^"]*"'
   The answer must be exactly
     "target_directory":"/srv/dev/worktrees/plodo/slot-1/presenter/spikes/rune-linux-check/target"
   Only then run, in that folder: `unset CARGO_TARGET_DIR; cargo clean`. If the answer is any other path, do not clean
   and report the path.
4. Add ONE note at the end of section "## L0" of 09-spike-results.md, directly above the heading "### Defects", at
   most 8 lines, under the bold title "Disk and rebuild (2026-12-20, T55)": the target size before the clean; that it
   was removed with `cargo clean` to free disk; what is kept and where (sources, Cargo.lock, evidence/, the mirror
   /srv/dev/repos/rune-mirror.git of 347 MB and the checkout /srv/dev/repos/rune-src of 320 MB, both still needed);
   how to get the build back (`cargo build` in the spike folder: about 2 minutes, 3.3 GB, as rows 4 and 5a of the
   table say); and the rule "one debug build of Rune costs 3.3 GB of target; check free space before building".
   Change nothing else in that file.
5. Survey, read-only, written to /srv/dev/tmp/plodo-disk-survey.txt (plain text):
   - `df -h /srv/dev | tail -1` after the clean.
   - `du -sh /srv/dev/* 2>/dev/null | sort -h`
   - `du -sh /srv/dev/tmp/* 2>/dev/null | sort -h | tail -15` and for each of these 15 the date of last change
     (`stat -c '%y %n'`).
   - `du -sh /srv/dev/cargo-targets/* /srv/dev/worktrees/*/* 2>/dev/null | sort -h`
   - Every Rust build folder: `find /srv/dev/worktrees /srv/dev/tmp /srv/dev/cargo-targets /srv/dev/repos -maxdepth 6 -name CACHEDIR.TAG 2>/dev/null`
     and for each folder found its size (`du -sh`) and the date of last change.
   - The output of `dev-worktree list` and of `~/.local/bin/dev-disk-check` (if a command is missing, write that).
   - A last block "Candidates for the owner" listing folders larger than 1 GB that were not changed for 14 days or
     more, largest first. This is a list for a person to decide on. You delete none of them.

JOB 2 (T53): /home/lars/Repos/plodo/docs/migration/release-protection-checklist.md
Background: a published release of the app is installed without any question by old copies of the app that update
themselves, so publishing a release must need two people. The repo owner will set this up by hand in the GitHub
settings; you write the checklist they tick off.
Read (only these): /home/lars/Repos/plodo/docs/migration/00-migration-plan.md lines 923-946 (lines are very long: read
them whole; the six numbered items under "Release protection" and the lines "What this does not close" and "Secrets"
are your content), and /home/lars/Repos/plodo/docs/migration/review-round-5.md lines 116-125 (three corrections to
that text; apply all three in your checklist, even if the plan lines do not show them yet).
Write:
- Intro, 4 lines: what the checklist protects, who does it (the repo owner), when (before the first beta tag).
- "Before you start": the decisions needed first: the second approver (owner question Q10), the signing credentials
  (Q4), whether the beta repo `larsbaunwall/plodo-beta` exists (Q10).
- One section per item 1-6 of the plan, in the plan's order. In each: tick-box steps (`- [ ]`), each one action; then
  a line "Check:" saying how to see that it holds. Item 1 with the correction: the publish job creates the draft,
  uploads the assets and publishes, all inside the protected job; no person publishes a draft.
- "Secrets": the secret NAMES from the plan's "Secrets" line as a tick list (names only, never a value), and where each
  comes from in one phrase.
- "Dry run": the two tests of the backlog: a tag pushed by one person waits until another person approves; a tag that
  is not on `master` is refused. Steps and expected result for each, on a test tag, with the clean-up after.
- "What this does not close": the residual risk in the plan's words, with the correction: a person with write access
  can still create a different release by hand, or re-mark an existing release as Latest.
- Sign-off block: who, date, result of the dry run.
Rules: every item comes from the lines you read; do not add protections the plan does not name. Name each GitHub
setting as the plan names it; if you are not sure where a setting sits in the GitHub pages, write "(Settings: look up
the current place in the GitHub docs)" and do not guess a menu path. At most 120 lines.

ACCEPTANCE
- df -h /srv/dev | tail -1          (free space is about 4 GB more than at the start, if step 3 ran)
- ls /srv/dev/worktrees/plodo/slot-1/presenter/spikes/rune-linux-check       (Cargo.toml, Cargo.lock, src, evidence still there)
- grep -c 'Disk and rebuild' /home/lars/Repos/plodo/docs/migration/09-spike-results.md     (1)
- wc -l /srv/dev/tmp/plodo-disk-survey.txt /home/lars/Repos/plodo/docs/migration/release-protection-checklist.md   (checklist at most 120)
- grep -c '^- \[ \]' /home/lars/Repos/plodo/docs/migration/release-protection-checklist.md     (report the number)

REPORT BACK in at most 15 lines: free space before and after, the spike target size, whether the clean ran (if not:
why), the three largest "Candidates for the owner" with size and date, the number of tick boxes per section of the
checklist, anything you could not do. Never paste file contents in the report.
```
