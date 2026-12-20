//! The loop breaker: small, reversible steps that stop an old Electron install (0.4.0-0.7.3) from
//! downloading and installing 2.0 again at every start (plan §11.6).
//!
//! Pure decision logic over [`LoopEnv`]; the Windows implementation (known folders, `IShellLink`)
//! is a later task. Nothing is ever deleted. The same function [`run`] serves both call sites
//! ("right after a successful hand-over install" and "at every start of 2.0"): the plan gives the
//! two the same steps, so there is one run and it is idempotent.

use std::io;
use std::path::{Path, PathBuf};

/// File name of the shortcuts the loop breaker looks at.
pub const SHORTCUT_NAME: &str = "plodo.lnk";
/// The old updater's config, relative to the old install folder.
pub const UPDATER_CONFIG_REL: [&str; 2] = ["resources", "app-update.yml"];
/// Suffix that disables the old updater's config.
pub const DISABLED_SUFFIX: &str = ".disabled";

/// What the logic needs from the machine. No Windows types.
pub trait LoopEnv {
    /// Does the path exist (file or folder)?
    fn exists(&self, path: &Path) -> bool;
    /// Renames a file (no overwrite is relied on).
    ///
    /// # Errors
    /// The rename failed.
    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()>;
    /// The `plodo.lnk` files directly in `folder` (empty when the folder is missing).
    ///
    /// # Errors
    /// The folder could not be listed.
    fn list_shortcuts(&self, folder: &Path) -> io::Result<Vec<PathBuf>>;
    /// Where the shortcut points.
    ///
    /// # Errors
    /// The shortcut could not be read.
    fn read_shortcut_target(&self, shortcut: &Path) -> io::Result<PathBuf>;
    /// Points an existing shortcut at `target`.
    ///
    /// # Errors
    /// The shortcut could not be changed.
    fn set_shortcut_target(&mut self, shortcut: &Path, target: &Path) -> io::Result<()>;
    /// Creates a shortcut at `shortcut` that starts `target`.
    ///
    /// # Errors
    /// The shortcut could not be created.
    fn create_shortcut(&mut self, shortcut: &Path, target: &Path) -> io::Result<()>;
}

/// The paths the caller supplies. The logic builds no path from an environment variable.
#[derive(Debug, Clone)]
pub struct LoopPaths {
    /// Old install folder (`...\Programs\plodo`).
    pub old_install_dir: PathBuf,
    /// The 2.0 exe.
    pub new_exe: PathBuf,
    /// Desktop known folder.
    pub desktop_dir: PathBuf,
    /// Public Desktop known folder.
    pub public_desktop_dir: PathBuf,
    /// `%APPDATA%\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar`.
    pub taskbar_pins_dir: PathBuf,
    /// Path of 2.0's own Start-menu shortcut.
    pub start_menu_shortcut: PathBuf,
}

/// Which step an entry belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Disabling the old updater's config.
    DisableUpdater,
    /// Re-targeting an old shortcut.
    Retarget,
    /// Creating 2.0's Start-menu shortcut.
    StartMenu,
}

/// What happened to one path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Changed something.
    Done,
    /// Left alone, with the reason.
    Skipped(&'static str),
    /// Tried and failed, with the error text.
    Failed(String),
}

/// One line of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Step.
    pub step: Step,
    /// The file or shortcut concerned.
    pub path: PathBuf,
    /// Result.
    pub outcome: Outcome,
}

/// What a run did, skipped and failed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// All entries, in the order of the steps.
    pub entries: Vec<Entry>,
}

impl Report {
    fn push(&mut self, step: Step, path: &Path, outcome: Outcome) {
        self.entries.push(Entry {
            step,
            path: path.to_path_buf(),
            outcome,
        });
    }
    /// Number of entries that changed something.
    #[must_use]
    pub fn done(&self) -> usize {
        self.count(|o| matches!(o, Outcome::Done))
    }
    /// Number of entries that failed.
    #[must_use]
    pub fn failed(&self) -> usize {
        self.count(|o| matches!(o, Outcome::Failed(_)))
    }
    /// Number of entries that were skipped.
    #[must_use]
    pub fn skipped(&self) -> usize {
        self.count(|o| matches!(o, Outcome::Skipped(_)))
    }
    fn count(&self, f: impl Fn(&Outcome) -> bool) -> usize {
        self.entries.iter().filter(|e| f(&e.outcome)).count()
    }
}

/// Path split into lower-case components; both separators count, empty parts (trailing or doubled
/// separators) vanish. Windows compares case-insensitively; so do we.
fn components(path: &Path) -> Vec<String> {
    path.to_string_lossy()
        .split(['/', '\\'])
        .filter(|c| !c.is_empty())
        .map(str::to_lowercase)
        .collect()
}

/// Is `path` the folder `dir` or inside it? Compares components, not string prefixes.
#[must_use]
pub fn is_inside(path: &Path, dir: &Path) -> bool {
    let d = components(dir);
    !d.is_empty() && components(path).starts_with(&d)
}

/// The one run, for both call sites (right after a successful hand-over install, and at every
/// start of 2.0). Never panics, never stops at a failure, deletes nothing, and a second run on
/// the result of the first changes nothing.
pub fn run<E: LoopEnv>(env: &mut E, paths: &LoopPaths) -> Report {
    let mut report = Report::default();
    if env.exists(&paths.old_install_dir) {
        disable_updater(env, paths, &mut report);
        for folder in [
            &paths.desktop_dir,
            &paths.public_desktop_dir,
            &paths.taskbar_pins_dir,
        ] {
            retarget_in(env, paths, folder, &mut report);
        }
    }
    start_menu(env, paths, &mut report);
    report
}

fn disable_updater<E: LoopEnv>(env: &mut E, paths: &LoopPaths, report: &mut Report) {
    let yml = UPDATER_CONFIG_REL
        .iter()
        .fold(paths.old_install_dir.clone(), |p, c| p.join(c));
    if !env.exists(&yml) {
        report.push(
            Step::DisableUpdater,
            &yml,
            Outcome::Skipped("no app-update.yml"),
        );
        return;
    }
    let base = format!("{}{DISABLED_SUFFIX}", yml.display());
    // OPEN: the plan is silent when `app-update.yml.disabled` already exists next to a live
    // `app-update.yml` (old app reinstalled). We keep the old `.disabled` and move the live file
    // to the first free `.disabled.N`: reversible, nothing overwritten, the updater is stopped.
    let mut target = PathBuf::from(&base);
    let mut n = 1;
    while env.exists(&target) {
        n += 1;
        target = PathBuf::from(format!("{base}.{n}"));
    }
    let outcome = match env.rename(&yml, &target) {
        Ok(()) => Outcome::Done,
        Err(e) => Outcome::Failed(e.to_string()),
    };
    report.push(Step::DisableUpdater, &yml, outcome);
}

fn retarget_in<E: LoopEnv>(env: &mut E, paths: &LoopPaths, folder: &Path, report: &mut Report) {
    let links = match env.list_shortcuts(folder) {
        Ok(l) => l,
        Err(e) => {
            report.push(Step::Retarget, folder, Outcome::Failed(e.to_string()));
            return;
        }
    };
    for link in links {
        let outcome = match env.read_shortcut_target(&link) {
            Err(e) => Outcome::Failed(e.to_string()),
            Ok(t) if !is_inside(&t, &paths.old_install_dir) => {
                Outcome::Skipped("points outside the old install")
            }
            Ok(_) => match env.set_shortcut_target(&link, &paths.new_exe) {
                Ok(()) => Outcome::Done,
                Err(e) => Outcome::Failed(e.to_string()),
            },
        };
        report.push(Step::Retarget, &link, outcome);
    }
}

fn start_menu<E: LoopEnv>(env: &mut E, paths: &LoopPaths, report: &mut Report) {
    let link = &paths.start_menu_shortcut;
    let outcome = if env.exists(link) {
        Outcome::Skipped("start-menu shortcut exists")
    } else {
        match env.create_shortcut(link, &paths.new_exe) {
            Ok(()) => Outcome::Done,
            Err(e) => Outcome::Failed(e.to_string()),
        }
    };
    report.push(Step::StartMenu, link, outcome);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    fn key(p: &Path) -> String {
        components(p).join("/")
    }

    /// Fake tree. Paths are normalised like Windows would. `fail` holds operation names
    /// (`rename`, `read`, `set`, `create`, `list`) that fail.
    #[derive(Default, Clone, PartialEq, Debug)]
    struct Fake {
        files: BTreeSet<String>,
        links: BTreeMap<String, String>,
        fail: BTreeSet<&'static str>,
        unreadable: BTreeSet<String>,
    }

    impl Fake {
        fn file(&mut self, p: &str) {
            self.files.insert(key(Path::new(p)));
        }
        fn link(&mut self, p: &str, target: &str) {
            self.links.insert(key(Path::new(p)), key(Path::new(target)));
        }
        fn target(&self, p: &str) -> Option<&String> {
            self.links.get(&key(Path::new(p)))
        }
        fn has(&self, p: &str) -> bool {
            self.files.contains(&key(Path::new(p)))
        }
        fn err(&self, op: &'static str) -> io::Result<()> {
            if self.fail.contains(op) {
                Err(io::Error::other(format!("{op} failed")))
            } else {
                Ok(())
            }
        }
    }

    impl LoopEnv for Fake {
        fn exists(&self, p: &Path) -> bool {
            let k = key(p);
            self.files.contains(&k)
                || self.links.contains_key(&k)
                || self.files.iter().any(|f| f.starts_with(&format!("{k}/")))
        }
        fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
            self.err("rename")?;
            if !self.files.remove(&key(from)) {
                return Err(io::Error::from(io::ErrorKind::NotFound));
            }
            self.files.insert(key(to));
            Ok(())
        }
        fn list_shortcuts(&self, folder: &Path) -> io::Result<Vec<PathBuf>> {
            self.err("list")?;
            let want = format!("{}/{}", key(folder), SHORTCUT_NAME);
            Ok(self
                .links
                .keys()
                .filter(|k| **k == want)
                .map(PathBuf::from)
                .collect())
        }
        fn read_shortcut_target(&self, s: &Path) -> io::Result<PathBuf> {
            self.err("read")?;
            if self.unreadable.contains(&key(s)) {
                return Err(io::Error::other("unreadable"));
            }
            self.links
                .get(&key(s))
                .map(PathBuf::from)
                .ok_or_else(|| io::ErrorKind::NotFound.into())
        }
        fn set_shortcut_target(&mut self, s: &Path, t: &Path) -> io::Result<()> {
            self.err("set")?;
            self.links.insert(key(s), key(t));
            Ok(())
        }
        fn create_shortcut(&mut self, s: &Path, t: &Path) -> io::Result<()> {
            self.err("create")?;
            self.links.insert(key(s), key(t));
            Ok(())
        }
    }

    const OLD: &str = r"C:\Users\u\AppData\Local\Programs\plodo";
    const NEW: &str = r"C:\Users\u\AppData\Local\Programs\plodo-presenter\plodo.exe";
    const DESK: &str = r"C:\Users\u\Desktop";
    const PUB: &str = r"C:\Users\Public\Desktop";
    const PINS: &str =
        r"C:\Users\u\AppData\Roaming\Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar";
    const START: &str =
        r"C:\Users\u\AppData\Roaming\Microsoft\Windows\Start Menu\Programs\plodo.lnk";
    const YML: &str = r"C:\Users\u\AppData\Local\Programs\plodo\resources\app-update.yml";
    const OLD_EXE: &str = r"C:\Users\u\AppData\Local\Programs\plodo\plodo.exe";

    fn paths() -> LoopPaths {
        LoopPaths {
            old_install_dir: OLD.into(),
            new_exe: NEW.into(),
            desktop_dir: DESK.into(),
            public_desktop_dir: PUB.into(),
            taskbar_pins_dir: PINS.into(),
            start_menu_shortcut: START.into(),
        }
    }

    fn old_install() -> Fake {
        let mut f = Fake::default();
        f.file(YML);
        f.file(OLD_EXE);
        f
    }

    fn lnk(dir: &str) -> String {
        format!(r"{dir}\plodo.lnk")
    }

    #[test]
    fn fresh_machine_without_old_folder_only_start_menu_acts() {
        let mut f = Fake::default();
        f.link(&lnk(DESK), OLD_EXE); // would be re-targeted if the old folder existed
        let r = run(&mut f, &paths());
        assert_eq!((r.done(), r.failed()), (1, 0));
        assert_eq!(r.entries.len(), 1);
        assert_eq!(f.target(START), Some(&key(Path::new(NEW))));
        assert_eq!(f.target(&lnk(DESK)), Some(&key(Path::new(OLD_EXE))));
    }

    #[test]
    fn old_073_install_with_desktop_link_and_taskbar_pin() {
        let mut f = old_install();
        f.link(&lnk(DESK), OLD_EXE);
        f.link(&lnk(PINS), &OLD_EXE.to_uppercase());
        let r = run(&mut f, &paths());
        let new = key(Path::new(NEW));
        assert!(!f.has(YML) && f.has(&format!("{YML}.disabled")));
        assert_eq!(f.target(&lnk(DESK)), Some(&new));
        assert_eq!(f.target(&lnk(PINS)), Some(&new));
        assert_eq!(f.target(START), Some(&new));
        assert_eq!((r.done(), r.failed()), (4, 0));
    }

    #[test]
    fn old_install_plus_website_installed_2_0() {
        let mut f = old_install();
        f.link(START, NEW);
        f.link(&lnk(DESK), NEW);
        let r = run(&mut f, &paths());
        assert!(f.has(&format!("{YML}.disabled")));
        assert_eq!((r.done(), r.failed()), (1, 0));
        assert_eq!(f.target(&lnk(DESK)), Some(&key(Path::new(NEW))));
    }

    #[test]
    fn second_run_is_a_no_op() {
        let mut f = old_install();
        f.link(&lnk(DESK), OLD_EXE);
        f.link(&lnk(PUB), OLD_EXE);
        run(&mut f, &paths());
        let after_first = f.clone();
        let r = run(&mut f, &paths());
        assert_eq!(f, after_first);
        assert_eq!((r.done(), r.failed()), (0, 0));
    }

    #[test]
    fn yml_already_disabled() {
        let mut f = Fake::default();
        f.file(OLD_EXE);
        f.file(&format!("{YML}.disabled"));
        f.link(START, NEW);
        let before = f.clone();
        let r = run(&mut f, &paths());
        assert_eq!(f, before);
        assert_eq!((r.done(), r.failed()), (0, 0));
    }

    #[test]
    fn both_yml_and_disabled_present_keeps_both() {
        let mut f = old_install();
        f.file(&format!("{YML}.disabled"));
        f.link(START, NEW);
        let r = run(&mut f, &paths());
        assert!(!f.has(YML));
        assert!(f.has(&format!("{YML}.disabled")) && f.has(&format!("{YML}.disabled.2")));
        assert_eq!((r.done(), r.failed()), (1, 0));
    }

    #[test]
    fn shortcut_to_another_program_is_left_alone() {
        let mut f = old_install();
        f.link(&lnk(DESK), r"C:\Program Files\Other\other.exe");
        f.link(
            &lnk(PUB),
            r"C:\Users\u\AppData\Local\Programs\plodo-presenter\plodo.exe",
        );
        let r = run(&mut f, &paths());
        assert_eq!(
            f.target(&lnk(DESK)),
            Some(&key(Path::new(r"C:\Program Files\Other\other.exe")))
        );
        assert_eq!(r.skipped(), 2);
        assert_eq!(r.failed(), 0);
    }

    #[test]
    fn shortcut_with_unreadable_target_is_reported_and_rest_runs() {
        let mut f = old_install();
        f.link(&lnk(DESK), OLD_EXE);
        f.unreadable.insert(key(Path::new(&lnk(DESK))));
        f.link(&lnk(PUB), OLD_EXE);
        let r = run(&mut f, &paths());
        assert_eq!(r.failed(), 1);
        assert_eq!(f.target(&lnk(DESK)), Some(&key(Path::new(OLD_EXE))));
        assert_eq!(f.target(&lnk(PUB)), Some(&key(Path::new(NEW))));
        assert!(f.has(&format!("{YML}.disabled")));
    }

    #[test]
    fn rename_fails_rest_still_runs() {
        let mut f = old_install();
        f.fail.insert("rename");
        f.link(&lnk(DESK), OLD_EXE);
        let r = run(&mut f, &paths());
        assert_eq!(r.failed(), 1);
        assert!(matches!(r.entries[0].outcome, Outcome::Failed(_)));
        assert!(f.has(YML));
        assert_eq!(f.target(&lnk(DESK)), Some(&key(Path::new(NEW))));
        assert_eq!(f.target(START), Some(&key(Path::new(NEW))));
    }

    #[test]
    fn list_and_create_failures_are_reported() {
        let mut f = old_install();
        f.fail.insert("list");
        f.fail.insert("create");
        let r = run(&mut f, &paths());
        assert_eq!(r.failed(), 4); // three folders and the start-menu shortcut
        assert!(f.has(&format!("{YML}.disabled")));
    }

    #[test]
    fn path_comparison_table() {
        let old = Path::new(r"C:\Users\u\Programs\plodo");
        let cases: [(&str, bool); 9] = [
            (r"C:\Users\u\Programs\plodo\plodo.exe", true),
            (r"c:\users\U\PROGRAMS\PLODO\Plodo.exe", true),
            (r"C:\Users\u\Programs\plodo\", true),
            (r"C:\Users\u\Programs\plodo", true),
            (r"C:/Users/u/Programs/plodo/resources/x", true),
            (r"C:\Users\u\Programs\plodo-presenter\plodo.exe", false),
            (r"C:\Users\u\Programs\plodo2", false),
            (r"C:\Users\u\Programs", false),
            (r"D:\Users\u\Programs\plodo\plodo.exe", false),
        ];
        for (p, want) in cases {
            assert_eq!(is_inside(Path::new(p), old), want, "{p}");
        }
        assert!(is_inside(
            Path::new(r"C:\a\plodo\x"),
            Path::new(r"C:/a/plodo/")
        ));
        assert!(!is_inside(Path::new(r"C:\a"), Path::new("")));
    }
}
