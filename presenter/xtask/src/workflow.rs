//! Tests of `.github/workflows/presenter.yml`, `ci/plan.sh` and `ci/check-site.sh`: what would otherwise first show when a run on master goes wrong
//! or a release is approved.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

fn repository() -> PathBuf {
    crate::ci::workspace_root().join("..")
}

/// The jobs of the workflow: name to the text under it.
fn jobs() -> BTreeMap<String, String> {
    let text = fs::read_to_string(repository().join(".github/workflows/presenter.yml")).unwrap();
    let mut jobs = BTreeMap::new();
    let mut name = None;
    for line in text.split_once("\njobs:\n").unwrap().1.lines() {
        match line.strip_prefix("  ").and_then(|l| l.strip_suffix(':')) {
            Some(job) if !job.starts_with([' ', '#']) => name = Some(job.to_string()),
            _ => {
                if let Some(name) = &name {
                    let body: &mut String = jobs.entry(name.clone()).or_default();
                    body.push_str(line);
                    body.push('\n');
                }
            }
        }
    }
    jobs
}

fn needs(job: &str) -> Vec<&str> {
    let line = job.lines().find_map(|l| l.strip_prefix("    needs: "));
    line.unwrap_or_default()
        .trim_matches(['[', ']'])
        .split(", ")
        .collect()
}

/// The job's own `if:`, without the conditions of its steps.
fn condition(job: &str) -> String {
    let lines = job.lines().skip_while(|l| !l.starts_with("    if:"));
    lines
        .enumerate()
        .take_while(|(n, l)| *n == 0 || l.starts_with("      "))
        .map(|(_, l)| l)
        .collect()
}

#[test]
fn macos_jobs_never_run_on_a_pull_request() {
    // `mac` is false and `mac_sign` is off master on a pull request (see the plan test); the store follows a release.
    let gates = [
        ("build-mac", "needs.plan.outputs.mac == 'true'"),
        ("mac-store", "needs.publish.result == 'success'"),
        ("sign-mac", "needs.plan.outputs.mac_sign == 'true'"),
    ];
    let jobs = jobs();
    let macos: Vec<&str> = jobs
        .iter()
        .filter(|(_, job)| job.contains("macos-latest") || job.contains("runs-on: macos"))
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(
        macos,
        gates.map(|(name, _)| name),
        "a macOS job came or went"
    );
    for (name, gate) in gates {
        assert!(condition(&jobs[name]).contains(gate), "{name}: {gate}");
    }
}

#[test]
fn a_release_waits_for_every_build_test_and_signature() {
    let jobs = jobs();
    let ready = needs(&jobs["ready"]);
    for job in [
        "lint",
        "ubuntu",
        "windows",
        "build-mac",
        "build-windows",
        "signer",
        "sign-setup",
        "sign-mac",
    ] {
        assert!(ready.contains(&job), "ready does not wait for {job}");
    }
    assert!(needs(&jobs["publish"]).contains(&"ready"));
    // The GitHub release takes the version number, so nothing is published before it.
    for store in ["store", "mac-store"] {
        assert!(needs(&jobs[store]).contains(&"publish"), "{store}");
    }
}

#[test]
fn nothing_is_published_before_the_site_is_asked() {
    // In the job itself, after its approval: a job before it would have asked before the approval, and only once.
    let jobs = jobs();
    for (name, publishes) in [
        ("publish", "gh release create"),
        ("store", "msstore publish"),
        ("mac-store", "altool --upload-package"),
    ] {
        let job = &jobs[name];
        let at = |text: &str| {
            job.lines()
                .position(|l| !l.trim_start().starts_with('#') && l.contains(text))
        };
        let asks = at("run: presenter/ci/check-site.sh").expect(name);
        assert!(asks < at(publishes).expect(name), "{name}");
        assert!(at("actions/checkout@").expect(name) < asks, "{name}");
        assert!(!job.contains("continue-on-error"), "{name}");
    }
}

/// Runs `check-site.sh` against a server that gives these answers, the last one for good. Whether it passed, what it printed and
/// how many requests came.
fn check_site(answers: &'static [&'static str]) -> (bool, String, usize) {
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = server.local_addr().unwrap();
    let serve = thread::spawn(move || {
        for n in 0.. {
            let (mut client, _) = server.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") && client.read(&mut byte).unwrap_or(0) == 1 {
                request.push(byte[0]);
            }
            if request.starts_with(b"STOP") {
                return n;
            }
            // GET would be counted as a download.
            assert!(request.starts_with(b"HEAD /go/macos "));
            // An empty answer is a connection that is cut.
            let status = answers[n.min(answers.len() - 1)];
            if !status.is_empty() {
                let head =
                    format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                client.write_all(head.as_bytes()).unwrap();
            }
        }
        unreachable!()
    });
    let ran = Command::new("bash")
        .arg(crate::ci::workspace_root().join("ci/check-site.sh"))
        .arg(format!("http://{address}/go/macos"))
        .env("CHECK_SITE_PAUSE", "0")
        .env("NO_PROXY", "*")
        .output()
        .unwrap();
    let mut stop = std::net::TcpStream::connect(address).unwrap();
    stop.write_all(b"STOP\r\n\r\n").unwrap();
    let requests = serve.join().unwrap();
    let printed = String::from_utf8_lossy(&ran.stdout).into_owned();
    (ran.status.success(), printed, requests)
}

#[test]
fn a_site_with_the_join_links_lets_a_release_through() {
    let (passed, _, requests) = check_site(&["302 Found"]);
    assert!(passed);
    assert_eq!(requests, 1, "no waiting when all is well");
    let (passed, printed, requests) = check_site(&["503 Busy", "", "302 Found"]);
    assert!(passed, "a short outage: {printed}");
    assert_eq!(requests, 3);
}

#[test]
fn an_older_or_silent_site_stops_a_release_and_says_why() {
    for (answers, why) in [
        (&["200 OK"] as &[&str], "older than this app"),
        (&["503 Busy"], "503 instead of 302"),
        (&[""], "000 instead of 302"),
    ] {
        let (passed, printed, requests) = check_site(answers);
        assert!(!passed, "{answers:?}");
        assert!(
            printed.contains("::error ") && printed.contains(why),
            "{printed}"
        );
        assert_eq!(requests, 6);
    }
}

/// `smoke.sh` on an archive whose `plodo` is the shell script `program`.
#[cfg(unix)]
fn smoke(name: &str, program: &str) -> (bool, String) {
    let dir = std::env::temp_dir().join(format!("plodo-smoke-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    write(&dir, "app/plodo", program);
    let zipped = Command::new("zip")
        .args(["-qj", "plodo.zip", "app/plodo"])
        .current_dir(&dir)
        .status()
        .unwrap();
    assert!(zipped.success());
    let ran = Command::new("bash")
        .arg(crate::ci::workspace_root().join("ci/smoke.sh"))
        .arg(&dir)
        .arg("2.0.7")
        .env("SMOKE_SECONDS", "2")
        .env("SMOKE_SETTLE", "1")
        .output()
        .unwrap();
    let _ = fs::remove_dir_all(&dir);
    (
        ran.status.success(),
        String::from_utf8_lossy(&ran.stdout).into_owned(),
    )
}

/// A stand-in for the built app: `version` is what `--version` prints, `run` what the app does when started.
#[cfg(unix)]
fn fake_app(version: &str, run: &str) -> String {
    format!(
        "#!/bin/sh\nif [ \"$1\" = --version ]; then echo '{version}'; exit 0; fi\n[ \"$1\" = --stage-warm ] && exit 0\n{run}\n"
    )
}

#[cfg(unix)]
#[test]
fn a_built_app_that_does_not_start_stops_the_run() {
    let banner = "plodo 2.0.7 (stable)";
    let receipt = |source: &str| {
        format!("echo '{{\"source\":\"{source}\"}}' > \"$RUNE_READY_DIR/plodo.$$\"\n")
    };
    let up = format!("{}exec sleep 30", receipt("presented"));
    let (passed, printed) = smoke("good", &fake_app(banner, &up));
    assert!(passed, "{printed}");
    for (name, version, run) in [
        ("other", "plodo 2.0.6 (stable)", up.clone()),
        ("dies", banner, "exit 134".to_string()),
        ("never-draws", banner, "exec sleep 30".to_string()),
        (
            "no-window",
            banner,
            format!("{}exec sleep 30", receipt("windowless_turn")),
        ),
        (
            "crashes-after",
            banner,
            format!("{}exit 1", receipt("presented")),
        ),
    ] {
        let (passed, printed) = smoke(name, &fake_app(version, &run));
        assert!(!passed && printed.contains("::error "), "{name}: {printed}");
    }
    // Every build that can be released is started, and a failure is never waved through.
    for job in ["build-mac", "build-windows", "package-signed", "msix"] {
        let text = &jobs()[job];
        let step = text
            .split("      - ")
            .find(|step| step.contains("run: ci/smoke.sh "))
            .unwrap_or_else(|| panic!("{job} does not start what it built"));
        assert!(
            !step.contains("continue-on-error") && !step.contains("if:"),
            "{job}: {step}"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_site_that_is_not_in_production_stops_a_release() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("plodo-waiting-{}", std::process::id()));
    for (last, passes) in [
        ("completed success", true),
        ("", true),
        ("waiting ", false),
        ("in_progress ", false),
        ("completed failure", false),
        ("completed cancelled", false),
    ] {
        write(&dir, "gh", &format!("#!/bin/sh\necho '{last}'\n"));
        fs::set_permissions(dir.join("gh"), fs::Permissions::from_mode(0o755)).unwrap();
        let path = format!("{}:{}", dir.display(), std::env::var("PATH").unwrap());
        let ran = Command::new("bash")
            .arg(crate::ci::workspace_root().join("ci/check-deploy.sh"))
            .env("PATH", path)
            .env("GITHUB_REPOSITORY", "o/r")
            .output()
            .unwrap();
        assert_eq!(ran.status.success(), passes, "{last}");
    }
    let _ = fs::remove_dir_all(&dir);
    assert!(jobs()["publish"].contains("presenter/ci/check-deploy.sh"));
}

#[test]
fn signing_certificates_are_not_in_a_job_that_builds() {
    let jobs = jobs();
    for name in ["sign-exe", "sign-setup", "sign-mac", "mac-store", "store"] {
        for tool in ["cargo ", "rune bundle", "build-mac.sh"] {
            let runs = jobs[name]
                .lines()
                .filter(|l| !l.trim_start().starts_with('#'));
            assert!(
                runs.into_iter().all(|l| !l.contains(tool)),
                "{name} runs {tool}"
            );
        }
    }
}

#[test]
fn a_rerun_of_a_failed_job_can_upload_again() {
    for (name, job) in jobs() {
        assert_eq!(
            job.matches("uses: actions/upload-artifact@").count(),
            job.matches("overwrite: true").count(),
            "{name}: an upload without overwrite"
        );
    }
}

fn write(dir: &Path, file: &str, content: &str) {
    let file = dir.join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, content).unwrap();
}

fn commit(dir: &Path, path: &str, content: &str) {
    write(dir, path, content);
    git(dir, &["add", "-A"]);
    git(dir, &["commit", "-qm", path]);
}

/// A small repository with `plan.sh` and one release, in a directory of its own.
fn released_repository(name: &str) -> PathBuf {
    // Tests run side by side, and two may ask for the same name: each gets a folder of its own.
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir()
        .join(format!("plodo-plan-{}", std::process::id()))
        .join(format!(
            "{}-{}",
            NEXT.fetch_add(1, Ordering::Relaxed),
            name.replace('/', "_")
        ));
    let _ = fs::remove_dir_all(&dir);
    for script in ["plan.sh", "next-version.sh", "release-summary.sh"] {
        let to = dir.join("presenter/ci").join(script);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(crate::ci::workspace_root().join("ci").join(script), to).unwrap();
    }
    write(
        &dir,
        "presenter/Cargo.toml",
        "version = \"2.0.0-dev.0\"\nrune = { rev = \"abc123\" }\n",
    );
    let key = format!("const PUBLIC_KEY_HEX: &str = \"{}\";\n", "a".repeat(64));
    write(&dir, "presenter/crates/plodo-app/src/update.rs", &key);
    git(&dir, &["init", "-q", "-b", "master"]);
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "released"]);
    git(&dir, &["tag", "v2.0.4"]);
    dir
}

/// Runs `plan.sh` in `dir` as `event` would, with `env` on top. The outputs and the summary; `None` when it failed.
fn run_plan(
    dir: &Path,
    event: &str,
    dry_run: bool,
    git_ref: &str,
    env: &[(&str, String)],
) -> Option<BTreeMap<String, String>> {
    let ran = Command::new("bash")
        .arg("presenter/ci/plan.sh")
        .current_dir(dir)
        .env("EVENT", event)
        .env("DRY_RUN", dry_run.to_string())
        .env("GITHUB_REF", git_ref)
        .env("GITHUB_OUTPUT", dir.join(".out"))
        .env("GITHUB_STEP_SUMMARY", dir.join(".summary"))
        .env("RUNNER_TEMP", dir)
        .env("SIGNING_VARS", ",,,,")
        .env("MAC_SIGNING", "true")
        .env("MS_STORE_PUBLISH", "")
        .env("MAC_STORE_PUBLISH", "")
        .env("BEFORE", "")
        .envs(env.iter().map(|(k, v)| (k, v)))
        .output()
        .unwrap();
    ran.status.success().then(|| {
        let text = fs::read_to_string(dir.join(".out")).unwrap();
        let summary = fs::read_to_string(dir.join(".summary")).unwrap_or_default();
        text.lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .chain([("summary".to_string(), summary)])
            .collect()
    })
}

/// A release, then a commit that changes `path`; `plan.sh` is run on it as `event` would.
fn plan(event: &str, dry_run: bool, git_ref: &str, path: &str) -> Option<BTreeMap<String, String>> {
    plan_with(event, dry_run, git_ref, path, &[])
}

fn plan_with(
    event: &str,
    dry_run: bool,
    git_ref: &str,
    path: &str,
    env: &[(&str, String)],
) -> Option<BTreeMap<String, String>> {
    let vars: String = env.iter().map(|(k, v)| format!("-{k}{v}")).collect();
    let dir = released_repository(&format!("{event}-{dry_run}-{git_ref}-{path}{vars}"));
    commit(&dir, path, "changed\n");
    let outputs = run_plan(&dir, event, dry_run, git_ref, env);
    let _ = fs::remove_dir_all(&dir);
    outputs
}

fn git(dir: &Path, args: &[&str]) {
    let done = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(done.success(), "git {args:?}");
}

fn assert_plan(plan: &BTreeMap<String, String>, expected: &[(&str, &str)]) {
    for (key, value) in expected {
        assert_eq!(plan[*key], *value, "{key} in {plan:?}");
    }
}

#[test]
fn plan_of_a_merge_builds_and_offers_the_next_version() {
    let got = plan("push", false, "refs/heads/master", "presenter/x.rs").unwrap();
    let expected = [
        ("test", "true"),
        ("run", "true"),
        ("mac", "true"),
        ("publish", "true"),
    ];
    assert_plan(&got, &expected);
    assert_plan(&got, &[("version", "2.0.5"), ("mac_sign", "true")]);
    assert!(got["summary"].contains("**Site first:**"));
    let docs = plan("push", false, "refs/heads/master", "presenter/x.md").unwrap();
    assert_plan(&docs, &[("run", "false"), ("mac", "false")]);
}

#[test]
fn plan_releases_only_from_master() {
    assert!(plan("workflow_dispatch", false, "refs/heads/x", "presenter/x.rs").is_none());
    let dry = plan("workflow_dispatch", true, "refs/heads/x", "presenter/x.rs").unwrap();
    let expected = [("publish", "false"), ("mac", "true"), ("mac_sign", "false")];
    assert_plan(&dry, &expected);
    assert!(!dry["summary"].contains("Site first"));
}

#[test]
fn plan_of_a_pull_request_takes_no_macos_and_publishes_nothing() {
    let pr = |path| plan("pull_request", true, "refs/pull/1/merge", path).unwrap();
    let off = [
        ("mac", "false"),
        ("mac_sign", "false"),
        ("publish", "false"),
    ];
    for (path, test, run) in [
        ("web/x.ts", "false", "false"),
        ("presenter/x.rs", "true", "false"),
        // No release build, whatever changed: a dry run started by hand does that.
        ("presenter/packaging/x", "true", "false"),
    ] {
        let got = pr(path);
        assert_plan(&got, &off);
        assert_plan(&got, &[("test", test), ("run", run)]);
    }
}

#[test]
fn store_packages_are_built_only_when_they_can_be_wanted() {
    let merge = |path: &str| plan("push", false, "refs/heads/master", path).unwrap();
    for (path, ms, mac) in [
        ("presenter/x.rs", "false", "false"),
        ("presenter/Cargo.lock", "false", "false"),
        ("presenter/packaging/msix/x", "true", "false"),
        ("presenter/xtask/src/msix.rs", "true", "false"),
        ("presenter/packaging/macos/x", "false", "true"),
        ("presenter/ci/build-mac.sh.new", "false", "false"),
        ("presenter/xtask/src/macapp.rs", "false", "true"),
        ("presenter/crates/plodo-app/Cargo.toml", "true", "true"),
        ("presenter/rust-toolchain.toml", "true", "true"),
    ] {
        assert_plan(&merge(path), &[("ms_store", ms), ("mac_store", mac)]);
    }
    let plain = merge("presenter/x.rs");
    assert!(
        plain["summary"].contains("no package built") && !plain["summary"].contains("store-msix")
    );
    let dry = plan("workflow_dispatch", true, "refs/heads/x", "presenter/x.rs").unwrap();
    assert_plan(&dry, &[("ms_store", "true"), ("mac_store", "true")]);
    assert!(dry["summary"].contains("store-msix") && dry["summary"].contains("store-mac"));
    let on = [("MS_STORE_PUBLISH", "true".to_string())];
    let published = plan_with("push", false, "refs/heads/master", "presenter/x.rs", &on).unwrap();
    assert_plan(&published, &[("ms_store", "true"), ("mac_store", "false")]);
    // A pull request builds no release, and so no store package.
    let pr = plan(
        "pull_request",
        true,
        "refs/pull/1/merge",
        "presenter/crates/plodo-app/Cargo.toml",
    )
    .unwrap();
    assert_plan(&pr, &[("ms_store", "false"), ("mac_store", "false")]);
}

/// What the pull request and GitHub say about the merge that is pushed.
struct Merge {
    /// The file the pull request changes.
    path: &'static str,
    /// The conclusion of each of the two check runs.
    linux: &'static str,
    windows: &'static str,
    /// The operating systems whose Rust cache master has.
    caches: &'static str,
    /// master got a commit whose content the branch has too: the trees match, but the branch does not have master's commit.
    behind: bool,
    /// The push is not a merge commit (a squash, or a direct push).
    squashed: bool,
    gh_fails: bool,
}

const TESTED: Merge = Merge {
    path: "presenter/x.rs",
    linux: "success",
    windows: "success",
    caches: "ubuntu windows",
    behind: false,
    squashed: false,
    gh_fails: false,
};

/// `plan.sh` on the push of a merged pull request, with a `gh` that answers from `merge`. Its `--jq` filter runs for real.
fn tested(name: &str, merge: Merge) -> BTreeMap<String, String> {
    let dir = released_repository(&format!("tested-{name}"));
    let before = |dir: &Path| {
        let out = Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(dir)
            .output()
            .unwrap();
        String::from_utf8(out.stdout).unwrap().trim().to_string()
    };
    git(&dir, &["checkout", "-qb", "change"]);
    commit(&dir, merge.path, "changed\n");
    if merge.behind {
        commit(&dir, "web/x.ts", "same\n");
    }
    git(&dir, &["checkout", "-q", "master"]);
    if merge.behind {
        commit(&dir, "web/x.ts", "same\n");
    }
    let master = before(&dir);
    if merge.squashed {
        git(&dir, &["merge", "-q", "--squash", "change"]);
        git(&dir, &["commit", "-qm", "squashed"]);
    } else {
        git(&dir, &["merge", "-q", "--no-ff", "-m", "merge", "change"]);
    }
    let gh = r#"#!/usr/bin/env bash
[[ -z "$FAKE_FAILS" ]] || exit 1
url="$2"; filter="$4"
hash="$(openssl dgst -sha256 -binary presenter/Cargo.toml | openssl dgst -sha256 | sed 's/.* //')"
case "$url" in
  *check-runs*Linux*) conclusion="$FAKE_LINUX" ;;
  *check-runs*Windows*) conclusion="$FAKE_WINDOWS" ;;
  *actions/caches*)
    for os in $FAKE_CACHES; do echo "v0-rust-rune-$hash-$os-x64-1"; done
    exit 0 ;;
  *) exit 1 ;;
esac
runs=''
[[ "$conclusion" == missing ]] || runs="{\"app\":{\"id\":15368},\"conclusion\":\"$conclusion\"}"
echo "{\"check_runs\":[$runs]}" | jq "$filter"
"#;
    // Outside the repository: plan.sh is told where it is by PATH.
    let bin = dir.with_extension("bin");
    write(&bin, "gh", gh);
    let chmod = Command::new("chmod").arg("+x").arg(bin.join("gh")).status();
    assert!(chmod.unwrap().success());
    let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap());
    let env = [
        ("PATH", path),
        ("BEFORE", master),
        ("GITHUB_REPOSITORY", "o/r".to_string()),
        ("FAKE_LINUX", merge.linux.to_string()),
        ("FAKE_WINDOWS", merge.windows.to_string()),
        ("FAKE_CACHES", merge.caches.to_string()),
        (
            "FAKE_FAILS",
            if merge.gh_fails { "1" } else { "" }.to_string(),
        ),
    ];
    let outputs = run_plan(&dir, "push", false, "refs/heads/master", &env);
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&bin);
    outputs.expect("plan.sh succeeds whatever GitHub answers")
}

#[test]
fn a_merge_of_tested_content_is_not_tested_again() {
    let got = tested("yes", TESTED);
    assert_plan(
        &got,
        &[("test", "true"), ("tested", "true"), ("run", "true")],
    );
    assert!(got["summary"].contains("not run again"));
}

#[test]
fn any_doubt_means_the_tests_run() {
    #[rustfmt::skip]
    let doubts = [
        ("skipped", Merge { linux: "skipped", ..TESTED }),
        ("failed", Merge { windows: "failure", ..TESTED }),
        ("absent", Merge { linux: "missing", ..TESTED }),
        ("no-cache", Merge { caches: "ubuntu", ..TESTED }),
        ("behind", Merge { behind: true, ..TESTED }),
        ("squashed", Merge { squashed: true, ..TESTED }),
        ("gh-error", Merge { gh_fails: true, ..TESTED }),
        ("manifest", Merge { path: "presenter/crates/plodo-ui/Cargo.toml", ..TESTED }),
        ("lock", Merge { path: "presenter/Cargo.lock", ..TESTED }),
        ("cargo-config", Merge { path: "presenter/.cargo/config.toml", ..TESTED }),
        ("workflow", Merge { path: ".github/workflows/presenter.yml", ..TESTED }),
    ];
    // Side by side: each makes a repository and runs the script, about a second.
    thread::scope(|scope| {
        for (name, merge) in doubts {
            scope.spawn(move || assert_eq!(tested(name, merge)["tested"], "false", "{name}"));
        }
    });
}

#[test]
fn the_macos_tests_switch_every_optimised_crate_off() {
    let presenter = crate::ci::workspace_root();
    let manifest = fs::read_to_string(presenter.join("Cargo.toml")).unwrap();
    let optimised = manifest.matches("[profile.test.package.").count();
    let ran = Command::new("bash")
        .arg(presenter.join("ci/test-mac.sh"))
        .env("CARGO", "echo")
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&ran.stdout).into_owned();
    assert!(ran.status.success() && optimised > 0, "{printed}");
    assert_eq!(
        printed.matches(".opt-level=0").count(),
        optimised,
        "{printed}"
    );
    assert!(jobs()["build-mac"].contains("run: ci/test-mac.sh"));
}

#[test]
fn the_actions_tab_reads_well() {
    let dir = crate::ci::workspace_root().join("../.github/workflows");
    for file in fs::read_dir(dir).unwrap() {
        let text = fs::read_to_string(file.unwrap().path()).unwrap();
        // Every job says what it is: without a name GitHub shows its id.
        let jobs = text.split_once("\njobs:\n").unwrap().1;
        let is_job = |l: &str| {
            l.starts_with("  ")
                && !l.starts_with("   ")
                && l.ends_with(':')
                && !l.starts_with("  #")
        };
        let named = jobs.lines().filter(|l| l.starts_with("    name: ")).count();
        assert_eq!(
            jobs.lines().filter(|l| is_job(l)).count(),
            named,
            "a job without a name in {jobs:.200}"
        );
        // Without a name GitHub shows the command, or the action and its commit.
        for line in text.lines() {
            if line.starts_with("      - ") && !line.starts_with("      - name: ") {
                // A list item elsewhere (paths under `on:`) is quoted.
                assert!(
                    line.starts_with("      - '"),
                    "a step without a name: {line}"
                );
            }
            // A skipped job shows its name as written, expressions and all.
            if let Some(name) = line.strip_prefix("    name: ") {
                let dynamic = name.contains("${{") && !name.contains("matrix.");
                assert!(!dynamic, "a job name with an expression: {name}");
            }
        }
    }
}

#[test]
fn a_release_accepts_skipped_tests_only_when_the_plan_says_they_were_run() {
    let jobs = jobs();
    let ready = condition(&jobs["ready"]);
    for (job, name) in [("ubuntu", "Linux tests"), ("windows", "Windows tests")] {
        // plan.sh looks the pull request's checks up by these names.
        assert!(jobs[job].contains(&format!("    name: {name}\n")), "{job}");
        assert!(condition(&jobs[job]).contains("needs.plan.outputs.tested != 'true'"));
        let accepts = format!(
            "(needs.{job}.result == 'success' || (needs.{job}.result == 'skipped' && needs.plan.outputs.tested == 'true'))"
        );
        assert!(ready.contains(&accepts), "{job}: {ready}");
    }
}
