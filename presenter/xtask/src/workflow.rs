//! Tests of `.github/workflows/presenter.yml`, `ci/plan.sh` and `ci/check-site.sh`: what would otherwise first show when a run on master goes wrong
//! or a release is approved.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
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
            printed.contains("::error::") && printed.contains(why),
            "{printed}"
        );
        assert_eq!(requests, 6);
    }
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

/// A small repository with a release, then a commit that changes `path`; `plan.sh` is run on it as `event` would.
fn plan(event: &str, dry_run: bool, git_ref: &str, path: &str) -> Option<BTreeMap<String, String>> {
    let dir = std::env::temp_dir()
        .join(format!("plodo-plan-{}", std::process::id()))
        .join(format!(
            "{event}-{dry_run}-{}",
            format!("{git_ref}-{path}").replace('/', "_")
        ));
    let _ = fs::remove_dir_all(&dir);
    let write = |file: &str, content: &str| {
        let file = dir.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    };
    for script in ["plan.sh", "next-version.sh", "release-summary.sh"] {
        let to = dir.join("presenter/ci").join(script);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(crate::ci::workspace_root().join("ci").join(script), to).unwrap();
    }
    write(
        "presenter/Cargo.toml",
        "version = \"2.0.0-dev.0\"\nrune = { rev = \"abc123\" }\n",
    );
    let key = format!("const PUBLIC_KEY_HEX: &str = \"{}\";\n", "a".repeat(64));
    write("presenter/crates/plodo-app/src/update.rs", &key);
    let git = |args: &[&str]| git(&dir, args);
    git(&["init", "-q", "-b", "master"]);
    git(&["add", "-A"]);
    git(&["commit", "-qm", "released"]);
    git(&["tag", "v2.0.4"]);
    write(path, "changed\n");
    git(&["add", "-A"]);
    git(&["commit", "-qm", "change"]);

    let ran = Command::new("bash")
        .arg("presenter/ci/plan.sh")
        .current_dir(&dir)
        .env("EVENT", event)
        .env("DRY_RUN", dry_run.to_string())
        .env("GITHUB_REF", git_ref)
        .env("GITHUB_OUTPUT", dir.join(".out"))
        .env("GITHUB_STEP_SUMMARY", dir.join(".summary"))
        .env("RUNNER_TEMP", &dir)
        .env("SIGNING_VARS", ",,,,")
        .env("MAC_SIGNING", "true")
        .env("MS_STORE_PUBLISH", "")
        .env("MAC_STORE_PUBLISH", "")
        .output()
        .unwrap();
    let outputs = ran.status.success().then(|| {
        let text = fs::read_to_string(dir.join(".out")).unwrap();
        let summary = fs::read_to_string(dir.join(".summary")).unwrap_or_default();
        text.lines()
            .filter_map(|l| l.split_once('='))
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .chain([("summary".to_string(), summary)])
            .collect()
    });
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
        ("presenter/packaging/x", "true", "true"),
    ] {
        let got = pr(path);
        assert_plan(&got, &off);
        assert_plan(&got, &[("test", test), ("run", run)]);
    }
}
