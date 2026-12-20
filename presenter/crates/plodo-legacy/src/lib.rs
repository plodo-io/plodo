//! Argument shim for updates coming from the old Electron app.
//!
//! Old copies of the app start the new setup program with the arguments of the OLD installer
//! (`--updated`, plus `/S` when silent, plus `--force-run` to relaunch, possibly
//! `--package-file=<path>`). The new exe does not know them, so it first decides here whether
//! the call is a legacy call and, if so, which few new arguments it passes on to itself.
//! Everything in this crate is pure decision logic or portable `std`; no Windows API, no `unsafe`.

pub mod loop_breaker;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Argument that marks a legacy call (spelling from the migration plan, line 905).
pub const ARG_UPDATED: &str = "--updated";
/// Old silent flag. Matched exactly, case-sensitive.
// OPEN: is `/s` (lower case) ever passed by the old updater? Plan line 905 says `/S`; we match only that.
pub const ARG_SILENT_OLD: &str = "/S";
/// Old relaunch flag.
pub const ARG_FORCE_RUN: &str = "--force-run";
/// New flag: install without a window.
pub const ARG_QUIET: &str = "--quiet";
/// New flag: do not start the app after installing.
pub const ARG_NO_LAUNCH: &str = "--no-launch";
/// New flag: create a Desktop shortcut.
pub const ARG_DESKTOP_SHORTCUT: &str = "--desktop-shortcut";

// OPEN: the plan names neither a file name nor a format for the marker; these are our choice.
/// File name of the hand-over marker inside the marker folder.
pub const MARKER_FILE_NAME: &str = "legacy-handover.marker";
const MARKER_HEADER: &str = "plodo-legacy-handover 1";

/// Maps the arguments (without the program name) of this process to the argument list for the
/// re-executed process, or `None` when this is not a legacy call.
///
/// A legacy call has `--updated` among the arguments. The result holds only, in this order:
/// `--quiet` if `/S` was given, `--no-launch` unless `--force-run` was given, and
/// `--desktop-shortcut` if `desktop_link_exists`. All else is dropped; `--updated` never appears.
// OPEN: an argument given twice counts as given once; `--updated=...` or other spellings are not
// recognised and so do not make a legacy call.
#[must_use]
pub fn map_legacy_args<S: AsRef<str>>(
    args: &[S],
    desktop_link_exists: bool,
) -> Option<Vec<String>> {
    if !has(args, ARG_UPDATED) {
        return None;
    }
    let mut out = Vec::new();
    if has(args, ARG_SILENT_OLD) {
        out.push(ARG_QUIET.to_owned());
    }
    if !has(args, ARG_FORCE_RUN) {
        out.push(ARG_NO_LAUNCH.to_owned());
    }
    if desktop_link_exists {
        out.push(ARG_DESKTOP_SHORTCUT.to_owned());
    }
    Some(out)
}

fn has<S: AsRef<str>>(args: &[S], flag: &str) -> bool {
    args.iter().any(|a| a.as_ref() == flag)
}

/// What the marker file records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marker {
    /// The old app called with `/S`: the user saw nothing.
    pub silent: bool,
}

/// Writes the marker into `dir` (created if missing).
///
/// # Errors
/// Returns the I/O error of creating the folder or writing the file.
pub fn write_marker(dir: &Path, marker: Marker) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let body = format!("{MARKER_HEADER}\nsilent={}\n", marker.silent);
    fs::write(dir.join(MARKER_FILE_NAME), body)
}

/// Reads the marker in `dir` and removes the file. Missing, unreadable or garbled marker gives
/// `None` ("did not arrive this way"); never an error. A readable but garbled file is removed too.
#[must_use]
pub fn read_and_remove_marker(dir: &Path) -> Option<Marker> {
    let path = dir.join(MARKER_FILE_NAME);
    let text = fs::read_to_string(&path).ok()?;
    let _ = fs::remove_file(&path);
    parse_marker(&text)
}

fn parse_marker(text: &str) -> Option<Marker> {
    let mut lines = text.lines();
    if lines.next()? != MARKER_HEADER {
        return None;
    }
    let silent = match lines.next()?.strip_prefix("silent=")? {
        "true" => true,
        "false" => false,
        _ => return None,
    };
    if lines.next().is_some() {
        return None;
    }
    Some(Marker { silent })
}

/// What the run sequence needs from the machine, so that it runs in tests on Linux.
///
/// The Windows implementation of [`LegacyEnv::desktop_link_exists`] (known-folder and shortcut
/// APIs for the Desktop and Public Desktop) is NOT part of this crate; a later task takes it
/// from the UI framework.
pub trait LegacyEnv {
    /// Is there a Desktop link (`plodo.lnk`) into the old install?
    fn desktop_link_exists(&self) -> bool;
    /// Starts the current exe again with `args` and returns the child's exit code.
    ///
    /// # Errors
    /// The child could not be started.
    fn reexec(&mut self, args: &[String]) -> io::Result<i32>;
    /// Folder that holds the marker file.
    fn marker_dir(&self) -> PathBuf;
    /// Hook after a successful hand-over install (the loop breaker of a later task).
    fn after_successful_install(&mut self);
}

/// Runs the shim. `None`: not a legacy call, nothing was touched and the app starts normally.
/// `Some(code)`: the caller exits with `code`.
///
/// On child exit code 0 the marker is written (a write failure is ignored: the install
/// succeeded) and the hook is called. If the child cannot be started: no marker, no hook, code 1.
pub fn run_legacy_shim<E: LegacyEnv, S: AsRef<str>>(env: &mut E, args: &[S]) -> Option<i32> {
    if !has(args, ARG_UPDATED) {
        return None;
    }
    let new_args = map_legacy_args(args, env.desktop_link_exists())?;
    let Ok(code) = env.reexec(&new_args) else {
        return Some(1);
    };
    if code == 0 {
        let silent = has(args, ARG_SILENT_OLD);
        let _ = write_marker(&env.marker_dir(), Marker { silent });
        env.after_successful_install();
    }
    Some(code)
}

/// Re-executes the current exe with `args` and returns its exit code (1 if it ended without one,
/// e.g. by a signal).
///
/// # Errors
/// The current exe path is unknown or the child could not be started.
pub fn reexec_current_exe(args: &[String]) -> io::Result<i32> {
    let exe = std::env::current_exe()?;
    let status = std::process::Command::new(exe).args(args).status()?;
    Ok(status.code().unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| (*s).to_owned()).collect()
    }

    fn map(a: &[&str], link: bool) -> Option<Vec<String>> {
        map_legacy_args(a, link)
    }

    #[test]
    fn table_all_combinations_with_extras() {
        let extras: [&[&str]; 3] = [
            &[],
            &["--package-file=C:\\x\\y.7z", "--unknown"],
            &["--weird", "--package-file=C:\\x\\y.7z"],
        ];
        for silent in [false, true] {
            for force in [false, true] {
                for link in [false, true] {
                    let mut want = Vec::new();
                    if silent {
                        want.push("--quiet");
                    }
                    if !force {
                        want.push("--no-launch");
                    }
                    if link {
                        want.push("--desktop-shortcut");
                    }
                    for (i, extra) in extras.iter().enumerate() {
                        let mut args = vec!["--updated"];
                        if silent {
                            args.push("/S");
                        }
                        if force {
                            args.push("--force-run");
                        }
                        args.extend_from_slice(extra);
                        if i == 2 {
                            args.reverse();
                        }
                        assert_eq!(map(&args, link), Some(v(&want)), "{args:?} link={link}");
                    }
                }
            }
        }
    }

    #[test]
    fn old_1_0_1_user_started() {
        let a = ["--updated", "--force-run"];
        assert_eq!(map(&a, false), Some(vec![]));
        assert_eq!(map(&a, true), Some(v(&["--desktop-shortcut"])));
    }

    #[test]
    fn old_0x_silent() {
        let a = ["--updated", "/S"];
        assert_eq!(map(&a, false), Some(v(&["--quiet", "--no-launch"])));
        assert_eq!(
            map(&a, true),
            Some(v(&["--quiet", "--no-launch", "--desktop-shortcut"]))
        );
    }

    #[test]
    fn not_legacy_without_updated() {
        let lists: [&[&str]; 7] = [
            &[],
            &["/S"],
            &["--force-run"],
            &["/S", "--force-run"],
            &["--quiet"],
            &["--package-file=x"],
            &["--Updated", "/s", "--updated=1"],
        ];
        for l in lists {
            assert_eq!(map(l, true), None, "{l:?}");
            assert_eq!(map(l, false), None, "{l:?}");
        }
    }

    #[test]
    fn lowercase_s_is_not_silent() {
        assert_eq!(map(&["--updated", "/s"], false), Some(v(&["--no-launch"])));
    }

    #[test]
    fn duplicates_count_once() {
        let a = ["--updated", "--updated", "/S", "/S"];
        assert_eq!(map(&a, false), Some(v(&["--quiet", "--no-launch"])));
    }

    #[test]
    fn result_is_never_legacy_again() {
        for silent in [false, true] {
            for force in [false, true] {
                for link in [false, true] {
                    let mut a = vec!["--updated"];
                    if silent {
                        a.push("/S");
                    }
                    if force {
                        a.push("--force-run");
                    }
                    let out = map(&a, link).unwrap();
                    assert_eq!(map_legacy_args(&out, link), None);
                    assert_eq!(map_legacy_args(&out, !link), None);
                }
            }
        }
    }

    #[derive(Default)]
    struct Fake {
        link: bool,
        exit: Option<i32>, // None: cannot start
        dir: PathBuf,
        log: Vec<String>,
        marker_present_at_hook: Option<bool>,
    }

    impl LegacyEnv for Fake {
        fn desktop_link_exists(&self) -> bool {
            self.link
        }
        fn reexec(&mut self, args: &[String]) -> io::Result<i32> {
            self.log.push(format!("reexec {}", args.join(" ")));
            self.exit.ok_or_else(|| io::Error::other("no start"))
        }
        fn marker_dir(&self) -> PathBuf {
            self.dir.clone()
        }
        fn after_successful_install(&mut self) {
            self.marker_present_at_hook = Some(self.dir.join(MARKER_FILE_NAME).exists());
            self.log.push("hook".to_owned());
        }
    }

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let base = std::env::var_os("TMPDIR")
                .map_or_else(|| PathBuf::from("/srv/dev/tmp"), PathBuf::from);
            let p = base.join(format!("plodo-legacy-test-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&p);
            fs::create_dir_all(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn run_success_writes_marker_then_hook() {
        let t = TempDir::new("ok");
        let mut f = Fake {
            link: true,
            exit: Some(0),
            dir: t.0.clone(),
            ..Fake::default()
        };
        let r = run_legacy_shim(&mut f, &["--updated", "/S", "--package-file=x"]);
        assert_eq!(r, Some(0));
        assert_eq!(
            f.log,
            ["reexec --quiet --no-launch --desktop-shortcut", "hook"]
        );
        assert_eq!(f.marker_present_at_hook, Some(true));
        assert_eq!(read_and_remove_marker(&t.0), Some(Marker { silent: true }));
    }

    #[test]
    fn run_not_silent_marker() {
        let t = TempDir::new("loud");
        let mut f = Fake {
            exit: Some(0),
            dir: t.0.clone(),
            ..Fake::default()
        };
        assert_eq!(
            run_legacy_shim(&mut f, &["--updated", "--force-run"]),
            Some(0)
        );
        assert_eq!(f.log, ["reexec ", "hook"]);
        assert_eq!(read_and_remove_marker(&t.0), Some(Marker { silent: false }));
    }

    #[test]
    fn run_nonzero_passes_code_no_marker_no_hook() {
        let t = TempDir::new("fail");
        let mut f = Fake {
            exit: Some(3),
            dir: t.0.clone(),
            ..Fake::default()
        };
        assert_eq!(run_legacy_shim(&mut f, &["--updated"]), Some(3));
        assert_eq!(f.log.len(), 1);
        assert_eq!(read_and_remove_marker(&t.0), None);
    }

    #[test]
    fn run_child_cannot_start() {
        let t = TempDir::new("nostart");
        let mut f = Fake {
            exit: None,
            dir: t.0.clone(),
            ..Fake::default()
        };
        let r = run_legacy_shim(&mut f, &["--updated"]).unwrap();
        assert_ne!(r, 0);
        assert_eq!(f.log.len(), 1);
        assert_eq!(f.marker_present_at_hook, None);
        assert_eq!(read_and_remove_marker(&t.0), None);
    }

    #[test]
    fn run_normal_start_touches_nothing() {
        let t = TempDir::new("normal");
        let mut f = Fake {
            link: true,
            exit: Some(0),
            dir: t.0.clone(),
            ..Fake::default()
        };
        assert_eq!(run_legacy_shim(&mut f, &["/S", "--force-run"]), None);
        assert!(f.log.is_empty());
        assert_eq!(fs::read_dir(&t.0).unwrap().count(), 0);
    }

    #[test]
    fn marker_roundtrip_and_second_read_empty() {
        let t = TempDir::new("rt");
        let dir = t.0.join("sub");
        write_marker(&dir, Marker { silent: true }).unwrap();
        assert_eq!(read_and_remove_marker(&dir), Some(Marker { silent: true }));
        assert_eq!(read_and_remove_marker(&dir), None);
        assert!(!dir.join(MARKER_FILE_NAME).exists());
    }

    #[test]
    fn marker_missing_dir_and_garbage() {
        let t = TempDir::new("garbage");
        assert_eq!(read_and_remove_marker(&t.0.join("nope")), None);
        for bad in [
            "",
            "hello",
            "plodo-legacy-handover 1\n",
            "plodo-legacy-handover 1\nsilent=maybe\n",
            "plodo-legacy-handover 1\nsilent=true\nextra\n",
            "plodo-legacy-handover 2\nsilent=true\n",
        ] {
            fs::write(t.0.join(MARKER_FILE_NAME), bad).unwrap();
            assert_eq!(read_and_remove_marker(&t.0), None, "{bad:?}");
        }
        fs::write(t.0.join(MARKER_FILE_NAME), [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read_and_remove_marker(&t.0), None);
        // a directory in place of the file is unreadable, not an error
        fs::remove_file(t.0.join(MARKER_FILE_NAME)).ok();
        fs::create_dir(t.0.join(MARKER_FILE_NAME)).unwrap();
        assert_eq!(read_and_remove_marker(&t.0), None);
    }

    #[test]
    fn reexec_runs_the_current_exe() {
        // the test binary can be started again with `--list`, which exits 0
        assert_eq!(reexec_current_exe(&v(&["--list"])).unwrap(), 0);
    }
}
