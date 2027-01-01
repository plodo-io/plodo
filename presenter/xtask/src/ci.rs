//! `cargo xtask ci`: the local equivalent of the Ubuntu job (plan section 12).
//!
//! Steps, in order, stopping at the first failure with its exit code:
//! fmt check, clippy (`-D warnings`), tests, a check of the app with only the features it ships with, the same for the store
//! build of the app (no self-updater, and nothing of it linked or in the binary), the Rune check, `cargo deny check licenses`, and that `THIRD_PARTY_LICENSES.txt` is up to date.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::path::PathBuf;
use std::process::Command;

use serde_json::Value;

/// Members that may depend on Rune (they do not exist yet).
const RUNE_ALLOWED: [&str; 2] = ["plodo-ui", "plodo-app"];

/// Workspace root: the directory that holds `xtask/`, i.e. `presenter/`.
pub fn workspace_root() -> PathBuf {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .map(PathBuf::from)
        .unwrap_or(manifest_dir)
}

fn cargo_bin() -> String {
    env::var("CARGO").unwrap_or_else(|_| "cargo".to_string())
}

/// Runs one cargo invocation in the workspace root. Returns the exit code to propagate on failure.
fn run_step(label: &str, args: &[&str]) -> Result<(), i32> {
    println!("==> {label}: cargo {}", args.join(" "));
    let status = match Command::new(cargo_bin())
        .args(args)
        .current_dir(workspace_root())
        .status()
    {
        Ok(status) => status,
        Err(err) => {
            eprintln!("xtask: failed to start cargo: {err}");
            return Err(1);
        }
    };
    if status.success() {
        Ok(())
    } else {
        let code = status.code().unwrap_or(1);
        eprintln!("xtask: step `{label}` failed with exit code {code}");
        Err(code)
    }
}

/// One workspace member with the names of every package in its normal dependency tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberDeps {
    pub name: String,
    pub normal_deps: Vec<String>,
}

/// The decision of the Rune check; returns one message per violation (empty means pass).
/// (a) Only `RUNE_ALLOWED` members may have a package whose name starts with `rune`.
/// (b) `plodo-api` has no normal dependency on `plodo-mock`.
pub fn rune_violations(members: &[MemberDeps]) -> Vec<String> {
    let mut out = Vec::new();
    for m in members {
        if !RUNE_ALLOWED.contains(&m.name.as_str()) {
            for d in m.normal_deps.iter().filter(|d| d.starts_with("rune")) {
                out.push(format!(
                    "{} depends on `{d}`; only plodo-ui and plodo-app may use Rune",
                    m.name
                ));
            }
        }
        if m.name == "plodo-api" && m.normal_deps.iter().any(|d| d == "plodo-mock") {
            out.push("plodo-api has a normal dependency on plodo-mock".to_string());
        }
    }
    out
}

/// Reads `cargo metadata` output into the normal-dependency closure of every workspace member.
pub fn members_from_metadata(meta: &Value) -> Result<Vec<MemberDeps>, String> {
    let bad = |what: &str| format!("unexpected `cargo metadata` output: {what}");
    let mut names = BTreeMap::new();
    for p in meta["packages"].as_array().ok_or_else(|| bad("packages"))? {
        let id = p["id"].as_str().ok_or_else(|| bad("package id"))?;
        let name = p["name"].as_str().ok_or_else(|| bad("package name"))?;
        names.insert(id.to_string(), name.to_string());
    }
    let mut edges: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for n in meta["resolve"]["nodes"]
        .as_array()
        .ok_or_else(|| bad("resolve.nodes"))?
    {
        let id = n["id"].as_str().ok_or_else(|| bad("node id"))?;
        let mut normal = Vec::new();
        for d in n["deps"].as_array().ok_or_else(|| bad("node deps"))? {
            let is_normal = d["dep_kinds"]
                .as_array()
                .ok_or_else(|| bad("dep_kinds"))?
                .iter()
                .any(|k| k["kind"].is_null());
            if is_normal {
                normal.push(d["pkg"].as_str().ok_or_else(|| bad("dep pkg"))?.to_string());
            }
        }
        edges.insert(id.to_string(), normal);
    }
    let mut members = Vec::new();
    for id in meta["workspace_members"]
        .as_array()
        .ok_or_else(|| bad("workspace_members"))?
    {
        let id = id.as_str().ok_or_else(|| bad("member id"))?;
        let mut seen = BTreeSet::new();
        let mut stack = edges.get(id).cloned().unwrap_or_default();
        while let Some(next) = stack.pop() {
            if seen.insert(next.clone()) {
                stack.extend(edges.get(&next).cloned().unwrap_or_default());
            }
        }
        let name = names.get(id).ok_or_else(|| bad("member name"))?.clone();
        let normal_deps = seen.iter().filter_map(|i| names.get(i).cloned()).collect();
        members.push(MemberDeps { name, normal_deps });
    }
    Ok(members)
}

/// What a store build must not link, given its `cargo tree --prefix none` output (empty means pass).
pub fn store_violations(tree: &str) -> Vec<String> {
    if !tree.lines().any(|l| l.starts_with("plodo-app ")) {
        return vec!["no dependency tree of plodo-app to look at".to_string()];
    }
    tree.lines()
        .filter(|l| l.starts_with("rune-update "))
        .map(|_| "the store build of plodo-app links rune-update".to_string())
        .collect()
}

/// The updater's strings found in a binary (empty means pass).
pub fn updater_strings(binary: &[u8]) -> Vec<&'static str> {
    crate::macapp::UPDATER_STRINGS
        .into_iter()
        .filter(|s| binary.windows(s.len()).any(|w| w == s.as_bytes()))
        .collect()
}

/// The store build (`--no-default-features`): no updater in the dependency tree of any platform, clippy, tests, and none of the
/// updater's strings in the binary the tests left behind.
fn store_build() -> Result<(), i32> {
    const APP: [&str; 3] = ["-p", "plodo-app", "--no-default-features"];
    println!("==> store: cargo tree, no updater");
    let tree = Command::new(cargo_bin())
        .args([
            "tree", "--target", "all", "-e", "normal", "--prefix", "none",
        ])
        .args(APP)
        .current_dir(workspace_root())
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let problems = store_violations(&tree);
    if let Some(problem) = problems.first() {
        eprintln!("xtask: store check: {problem}");
        return Err(1);
    }
    let [p, name, no_default] = APP;
    run_step(
        "store clippy",
        &[
            "clippy",
            p,
            name,
            no_default,
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_step("store test", &["test", p, name, no_default])?;
    let target = env::var_os("CARGO_TARGET_DIR")
        .map_or_else(|| workspace_root().join("target"), PathBuf::from);
    let binary = target
        .join("debug")
        .join(format!("plodo{}", env::consts::EXE_SUFFIX));
    let found = match std::fs::read(&binary) {
        Ok(bytes) => updater_strings(&bytes),
        Err(err) => {
            eprintln!("xtask: store check: {}: {err}", binary.display());
            return Err(1);
        }
    };
    if !found.is_empty() {
        eprintln!("xtask: store check: the store build contains {found:?}");
        return Err(1);
    }
    Ok(())
}

fn rune_check() -> Result<(), i32> {
    println!("==> rune: members from cargo metadata, normal dependency trees");
    let output = Command::new(cargo_bin())
        .args(["metadata", "--format-version", "1"])
        .current_dir(workspace_root())
        .output();
    let output = match output {
        Ok(o) if o.status.success() => o,
        Ok(o) => {
            eprintln!(
                "xtask: cargo metadata failed:\n{}",
                String::from_utf8_lossy(&o.stderr)
            );
            return Err(o.status.code().unwrap_or(1));
        }
        Err(err) => {
            eprintln!("xtask: failed to start cargo: {err}");
            return Err(1);
        }
    };
    let members = serde_json::from_slice::<Value>(&output.stdout)
        .map_err(|e| e.to_string())
        .and_then(|v| members_from_metadata(&v))
        .map_err(|e| {
            eprintln!("xtask: {e}");
            1
        })?;
    let problems = rune_violations(&members);
    for p in &problems {
        eprintln!("xtask: rune check: {p}");
    }
    if problems.is_empty() {
        println!("    {} members checked, no violation", members.len());
        Ok(())
    } else {
        eprintln!("xtask: step `rune` failed");
        Err(1)
    }
}

fn deny_check() -> Result<(), i32> {
    let installed = Command::new(cargo_bin())
        .args(["deny", "--version"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !installed {
        eprintln!("xtask: cargo-deny is not installed: run `cargo install cargo-deny --locked`");
        return Err(1);
    }
    run_step("deny", &["deny", "check", "licenses"])
}

pub fn run(_args: &[String]) -> i32 {
    match ci() {
        Ok(()) => 0,
        Err(code) => code,
    }
}

fn ci() -> Result<(), i32> {
    run_step("fmt", &["fmt", "--all", "--check"])?;
    run_step(
        "clippy",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_step("test", &["test", "--workspace"])?;
    // Tests and `--all-targets` build with the dev-dependencies' features (Rune's `test-support`). This alone sees the app as it
    // ships: product code that uses something for tests only fails here, and not first in a release build on master.
    run_step(
        "shipped features",
        &["check", "-p", "plodo-app", "--locked"],
    )?;
    store_build()?;
    rune_check()?;
    run_step("pins", &["xtask", "pins"])?;
    deny_check()?;
    println!("==> notices: cargo xtask notices --check");
    match crate::notices::run(&["--check".to_string()]) {
        0 => {}
        code => return Err(code),
    }
    println!(
        "xtask: ci passed (fmt, clippy, test, shipped features, store, rune, pins, deny, notices)"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(name: &str, deps: &[&str]) -> MemberDeps {
        MemberDeps {
            name: name.into(),
            normal_deps: deps.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn rune_in_core_fails() {
        let v = rune_violations(&[m("plodo-core", &["serde", "rune-kit"])]);
        assert_eq!(v.len(), 1);
        assert!(v[0].contains("plodo-core") && v[0].contains("rune-kit"));
    }

    #[test]
    fn rune_in_ui_and_app_passes() {
        assert!(
            rune_violations(&[m("plodo-ui", &["rune"]), m("plodo-app", &["rune-update"])])
                .is_empty()
        );
    }

    #[test]
    fn prune_is_not_rune() {
        assert!(rune_violations(&[m("plodo-core", &["prune", "serde"])]).is_empty());
    }

    #[test]
    fn api_must_not_depend_on_mock() {
        assert_eq!(rune_violations(&[m("plodo-api", &["plodo-mock"])]).len(), 1);
        assert!(rune_violations(&[m("plodo-mock", &["plodo-mock"])]).is_empty());
    }

    #[test]
    fn a_store_build_links_no_updater() {
        assert!(
            store_violations("plodo-app v2.0.0 (/x)\nrune v0.0.1\nrune-update-free v1\n")
                .is_empty()
        );
        let v = store_violations("plodo-app v2.0.0\nrune-update v0.0.1 (https://x)\n");
        assert_eq!(v.len(), 1);
        assert!(v[0].contains("rune-update"));
        assert_eq!(store_violations("").len(), 1, "no tree, no proof");
    }

    #[test]
    fn a_store_binary_holds_nothing_of_the_updater() {
        assert!(updater_strings(b"https://plodo.io/v1/app/other").is_empty());
        assert_eq!(updater_strings(b"\0x/latest.json\0"), ["latest.json"]);
    }

    #[test]
    fn metadata_closure_follows_normal_edges_only() {
        let meta = serde_json::json!({
            "packages": [
                {"id": "a", "name": "plodo-api"}, {"id": "b", "name": "mid"},
                {"id": "c", "name": "rune"}, {"id": "d", "name": "plodo-mock"}
            ],
            "workspace_members": ["a"],
            "resolve": {"nodes": [
                {"id": "a", "deps": [
                    {"pkg": "b", "dep_kinds": [{"kind": null}]},
                    {"pkg": "d", "dep_kinds": [{"kind": "dev"}]}
                ]},
                {"id": "b", "deps": [{"pkg": "c", "dep_kinds": [{"kind": null}]}]},
                {"id": "c", "deps": []}, {"id": "d", "deps": []}
            ]}
        });
        let members = members_from_metadata(&meta).unwrap();
        assert_eq!(members, vec![m("plodo-api", &["mid", "rune"])]);
    }
}
