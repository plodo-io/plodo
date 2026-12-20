//! `cargo xtask pins`: the Rune git pin is one rev, everywhere (plan section 4.1, risk R2).
//!
//! The rev below is the one recorded in the plan and PROGRESS.md. Every Rune dependency in the manifests
//! of `presenter/` and of `presenter/spikes/` must name exactly this rev, and so must every Rune source
//! line of both `Cargo.lock` files. Any other rev, a branch or a tag, a Rune dependency without a rev, or a
//! file with no Rune pin at all (a typo in the URL would hide it) fails the check. The `rune` CLI is not
//! needed.

use std::fs;
use std::path::{Path, PathBuf};

use crate::ci::workspace_root;

/// The pinned Rune rev (plan 4.1). Changing it is a decision: change this line, the manifests and the locks together.
pub const PINNED_REV: &str = "eb4f479589ca25ded8e15c0324ee300c4e393581";
const URL: &str = "github.com/anomalyco/rune";

const USAGE: &str = "Usage: cargo xtask pins\n\n  Fails unless every Rune git dependency and lock entry names the pinned rev.";

/// The text between `key` and the next `"` after it, when `key` ends with an opening quote.
fn quoted_after<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = &line[line.find(key)? + key.len()..];
    rest.split('"').next()
}

/// Problems of one manifest (`Cargo.toml`) text; `name` is for the messages.
pub fn manifest_problems(name: &str, text: &str, expected: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pins = 0;
    for (i, line) in text.lines().enumerate() {
        let code = line.split('#').next().unwrap_or("");
        if !code.contains(URL) {
            continue;
        }
        pins += 1;
        match quoted_after(code, "rev = \"") {
            Some(rev) if rev == expected => {}
            Some(rev) => out.push(format!(
                "{name}:{}: Rune rev is {rev}, expected {expected}",
                i + 1
            )),
            None => out.push(format!(
                "{name}:{}: Rune dependency without `rev` (a branch or tag is not a pin)",
                i + 1
            )),
        }
    }
    if pins == 0 {
        out.push(format!("{name}: no Rune git dependency found"));
    }
    out
}

/// Problems of one lock file text.
pub fn lock_problems(name: &str, text: &str, expected: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut pins = 0;
    for (i, line) in text.lines().enumerate() {
        if !(line.starts_with("source = \"git+") && line.contains(URL)) {
            continue;
        }
        pins += 1;
        let at = i + 1;
        let query = quoted_after(line, &format!("{URL}?rev=")).and_then(|q| q.split('#').next());
        let resolved = line.split('#').nth(1).and_then(|r| r.split('"').next());
        match (query, resolved) {
            (Some(q), Some(r)) if q == expected && r == expected => {}
            (Some(q), Some(r)) => out.push(format!(
                "{name}:{at}: lock names rev {q} resolved to {r}, expected {expected}"
            )),
            _ => out.push(format!(
                "{name}:{at}: Rune source without a rev pin: {line}"
            )),
        }
    }
    if pins == 0 {
        out.push(format!("{name}: no Rune source found"));
    }
    out
}

/// The files to check under `root` (`presenter/`): manifests with a Rune pin and the two locks.
fn files(root: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mut manifests = vec![root.join("Cargo.toml"), root.join("spikes/Cargo.toml")];
    if let Ok(dir) = fs::read_dir(root.join("spikes")) {
        let mut subs: Vec<PathBuf> = dir
            .flatten()
            .map(|e| e.path().join("Cargo.toml"))
            .filter(|p| {
                fs::read_to_string(p)
                    .map(|t| t.contains(URL))
                    .unwrap_or(false)
            })
            .collect();
        subs.sort();
        manifests.extend(subs);
    }
    let locks = vec![root.join("Cargo.lock"), root.join("spikes/Cargo.lock")];
    (manifests, locks)
}

/// All problems under `root`; an unreadable file is a problem.
pub fn check(root: &Path, expected: &str) -> Vec<String> {
    let (manifests, locks) = files(root);
    let mut out = Vec::new();
    let name = |p: &Path| p.strip_prefix(root).unwrap_or(p).display().to_string();
    for (paths, is_lock) in [(manifests, false), (locks, true)] {
        for p in paths {
            match fs::read_to_string(&p) {
                Ok(t) if is_lock => out.extend(lock_problems(&name(&p), &t, expected)),
                Ok(t) => out.extend(manifest_problems(&name(&p), &t, expected)),
                Err(e) => out.push(format!("{}: {e}", name(&p))),
            }
        }
    }
    out
}

pub fn run(args: &[String]) -> i32 {
    if !args.is_empty() {
        println!("{USAGE}");
        return 2;
    }
    let problems = check(&workspace_root(), PINNED_REV);
    if problems.is_empty() {
        println!("pins: ok, Rune is pinned to {PINNED_REV} in every manifest and lock file");
        0
    } else {
        for p in &problems {
            eprintln!("pins: {p}");
        }
        eprintln!("pins: {} problem(s)", problems.len());
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OTHER: &str = "0123456789abcdef0123456789abcdef01234567";

    fn manifest(rev: &str) -> String {
        format!("rune = {{ git = \"https://{URL}\", rev = \"{rev}\" }}\n")
    }

    fn lock(query: &str, resolved: &str) -> String {
        format!(
            "[[package]]\nname = \"rune\"\nsource = \"git+https://{URL}?rev={query}#{resolved}\"\n"
        )
    }

    #[test]
    fn a_manifest_with_the_pin_passes() {
        assert!(manifest_problems("m", &manifest(PINNED_REV), PINNED_REV).is_empty());
    }

    #[test]
    fn a_manifest_with_another_rev_fails_with_its_line() {
        let p = manifest_problems("m", &manifest(OTHER), PINNED_REV);
        assert_eq!(p.len(), 1);
        assert!(p[0].starts_with("m:1:") && p[0].contains(OTHER), "{p:?}");
    }

    #[test]
    fn a_branch_or_tag_is_not_a_pin() {
        let text = format!("rune = {{ git = \"https://{URL}\", branch = \"main\" }}\n");
        assert_eq!(manifest_problems("m", &text, PINNED_REV).len(), 1);
    }

    #[test]
    fn a_comment_that_names_the_url_is_ignored() {
        let text = format!("# see {URL}\n{}", manifest(PINNED_REV));
        assert!(manifest_problems("m", &text, PINNED_REV).is_empty());
    }

    #[test]
    fn a_manifest_without_any_pin_fails() {
        assert_eq!(manifest_problems("m", "[package]\n", PINNED_REV).len(), 1);
    }

    #[test]
    fn a_lock_with_the_pin_passes() {
        assert!(lock_problems("l", &lock(PINNED_REV, PINNED_REV), PINNED_REV).is_empty());
    }

    #[test]
    fn a_lock_with_another_rev_or_resolution_fails() {
        assert_eq!(lock_problems("l", &lock(OTHER, OTHER), PINNED_REV).len(), 1);
        assert_eq!(
            lock_problems("l", &lock(PINNED_REV, OTHER), PINNED_REV).len(),
            1
        );
    }

    #[test]
    fn a_lock_source_without_a_rev_fails() {
        let text = format!("source = \"git+https://{URL}?branch=main#{PINNED_REV}\"\n");
        assert_eq!(lock_problems("l", &text, PINNED_REV).len(), 1);
    }

    #[test]
    fn a_lock_without_rune_fails() {
        assert_eq!(lock_problems("l", "", PINNED_REV).len(), 1);
    }

    #[test]
    fn the_real_workspace_is_pinned() {
        let problems = check(&workspace_root(), PINNED_REV);
        assert!(problems.is_empty(), "{problems:#?}");
    }

    #[test]
    fn the_real_workspace_fails_for_another_rev() {
        assert!(!check(&workspace_root(), OTHER).is_empty());
    }
}
