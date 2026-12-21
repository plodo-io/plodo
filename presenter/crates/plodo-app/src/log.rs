//! Log file (F15): `logs/plodo.log` under the data folder, rotated at 1 MB, no secrets in it.
//!
//! No logging crate: Rune's `rune-log` is only a facade (no file writer, not re-exported by `rune`),
//! so this module is std-only. Before `install` has run (and in a headless tooling run) every line
//! goes to stderr and the disk is never touched.

use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::panic::{self, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, Once};
use std::time::{SystemTime, UNIX_EPOCH};

use plodo_core::app::State;
use rune::App;

use crate::app::Install;

// OPEN: the size limit and the names are ours (the plan says only "file logging").
const MAX_BYTES: u64 = 1024 * 1024;
const LOG_DIR: &str = "logs";
const LOG_FILE: &str = "plodo.log";
const LOG_FILE_OLD: &str = "plodo.log.1";

/// The placeholder that replaces a token in a message.
const MASK: &str = "[token]";
// OPEN: what a session token looks like is not fixed anywhere; "three base64url parts joined by dots,
// each at least this long" keeps host names and version numbers readable.
const MIN_PART: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    const fn label(self) -> &'static str {
        match self {
            Self::Info => "INFO",
            Self::Warn => "WARN",
            Self::Error => "ERROR",
        }
    }
}

/// The open log: a folder, a size limit and the current file.
struct LogFile {
    dir: PathBuf,
    limit: u64,
    file: Option<File>,
    /// Set once the disk failed: from then on lines go to stderr.
    broken: bool,
}

impl LogFile {
    fn new(dir: PathBuf, limit: u64) -> Self {
        Self {
            dir,
            limit,
            file: None,
            broken: false,
        }
    }

    fn path(&self) -> PathBuf {
        self.dir.join(LOG_FILE)
    }

    /// Writes one finished line (with its newline). `false`: the disk refused; the caller uses stderr.
    fn write(&mut self, line: &str) -> bool {
        if self.broken {
            return false;
        }
        if self.try_write(line).is_err() {
            self.broken = true;
            self.file = None;
            return false;
        }
        true
    }

    fn try_write(&mut self, line: &str) -> std::io::Result<()> {
        if self.file.is_none() {
            fs::create_dir_all(&self.dir)?;
            self.file = Some(
                OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(self.path())?,
            );
        }
        let size = match &self.file {
            Some(f) => f.metadata()?.len(),
            None => 0,
        };
        if size > self.limit {
            self.rotate()?;
        }
        match self.file.as_mut() {
            Some(file) => file.write_all(line.as_bytes()),
            None => Ok(()),
        }
    }

    fn rotate(&mut self) -> std::io::Result<()> {
        self.file = None;
        let old = self.dir.join(LOG_FILE_OLD);
        // rename replaces an existing target on Unix only.
        let _ = fs::remove_file(&old);
        fs::rename(self.path(), &old)?;
        self.file = Some(
            OpenOptions::new()
                .create(true)
                .append(true)
                .open(self.path())?,
        );
        Ok(())
    }
}

#[cfg(not(test))]
static SINK: Mutex<Option<LogFile>> = Mutex::new(None);

#[cfg(not(test))]
fn sink() -> MutexGuard<'static, Option<LogFile>> {
    SINK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

// In tests every test thread has its own sink, so a test that logs (any test may) cannot add a line to the file another test
// is reading. The few bytes leaked per test thread are of no matter.
#[cfg(test)]
fn sink() -> MutexGuard<'static, Option<LogFile>> {
    thread_local! {
        static LOCAL: &'static Mutex<Option<LogFile>> = Box::leak(Box::new(Mutex::new(None)));
    }
    LOCAL
        .with(|m| *m)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The very first call of `run`, before anything else: a panic hook that writes the panic to the log.
pub fn init_early() {
    static ONCE: Once = Once::new();
    ONCE.call_once(install_panic_hook);
}

fn install_panic_hook() {
    let previous = panic::take_hook();
    panic::set_hook(Box::new(move |info| {
        error(&panic_text(info));
        previous(info);
    }));
}

fn panic_text(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("(no message)");
    match info.location() {
        Some(at) => format!(
            "panic: {message} at {}:{}:{}",
            at.file(),
            at.line(),
            at.column()
        ),
        None => format!("panic: {message}"),
    }
}

/// Called inside `build_app`: a panic in a handler or in `view` is caught and logged, the app runs on.
///
/// OPEN: what the user sees after a recovered panic is not decided. Rune's default is a built-in
/// fallback screen with "Reload" and "Copy details" buttons; the plan's "Report issue" link is not
/// there (it lives on the Settings screen).
#[must_use]
pub fn configure(app: App<State>) -> App<State> {
    app.on_panic(|_, report, _| {
        error(&format!(
            "recovered a panic in {:?} (count {}, repeat {}): {}",
            report.phase(),
            report.count(),
            report.is_repeat(),
            report.message()
        ));
    })
}

/// Starts logging to a file and writes one start line. A headless tooling run, or a missing data
/// folder, leaves logging on stderr.
pub fn install(ctx: &Install) {
    start(ctx.headless, ctx.data_dir.as_deref(), MAX_BYTES);
}

fn start(headless: bool, data_dir: Option<&Path>, limit: u64) {
    if headless {
        return;
    }
    let Some(base) = data_dir else { return };
    *sink() = Some(LogFile::new(base.join(LOG_DIR), limit));
    info(&format!(
        "plodo {} started, os {}, channel {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        plodo_core::channel::build_channel(env!("CARGO_PKG_VERSION")).identity()
    ));
}

/// A line for the log, at level info.
pub fn info(message: &str) {
    emit(Level::Info, message);
}

/// A problem the app survives.
pub fn warn(message: &str) {
    emit(Level::Warn, message);
}

/// A failure.
pub fn error(message: &str) {
    emit(Level::Error, message);
}

fn emit(level: Level, message: &str) {
    let line = format!(
        "{} {:<5} {}\n",
        utc_now(),
        level.label(),
        mask_tokens(message)
    );
    let written = sink().as_mut().is_some_and(|file| file.write(&line));
    if !written {
        eprint!("plodo: {line}");
    }
}

/// Replaces anything shaped like a session token (three base64url parts joined by dots) by `[token]`.
fn mask_tokens(message: &str) -> String {
    let is_token_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let mut out = String::with_capacity(message.len());
    let mut rest = message;
    while !rest.is_empty() {
        let start = rest.find(is_token_char).unwrap_or(rest.len());
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find(|c: char| !is_token_char(c)).unwrap_or(rest.len());
        let run = &rest[..end];
        rest = &rest[end..];
        // A sentence's closing dots are not part of the token.
        let word = run.trim_end_matches('.');
        if looks_like_token(word) {
            out.push_str(MASK);
            out.push_str(&run[word.len()..]);
        } else {
            out.push_str(run);
        }
    }
    out
}

fn looks_like_token(word: &str) -> bool {
    let mut parts = word.split('.');
    let (Some(a), Some(b), Some(c), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    [a, b, c].iter().all(|p| {
        p.len() >= MIN_PART
            && p.chars()
                .all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
    })
}

/// `2026-12-20T14:03:09Z`
fn utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc_stamp(secs)
}

fn utc_stamp(secs: u64) -> String {
    let days = i64::try_from(secs / 86_400).unwrap_or(0);
    let rem = secs % 86_400;
    // Days since 1970-01-01 to a civil date (H. Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    const TOKEN: &str = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c";

    fn temp_dir(name: &str) -> PathBuf {
        let base = std::env::var_os("TMPDIR").map_or_else(std::env::temp_dir, PathBuf::from);
        let dir = base.join(format!("plodo-log-test-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn read(dir: &Path, name: &str) -> String {
        fs::read_to_string(dir.join(LOG_DIR).join(name)).unwrap_or_default()
    }

    #[test]
    fn log_writes_a_line_with_time_and_level() {
        let dir = temp_dir("line");
        start(false, Some(&dir), MAX_BYTES);
        warn("something odd");
        error("something bad");
        *sink() = None;
        let text = read(&dir, LOG_FILE);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 3, "{text}");
        assert!(
            lines[0].contains("INFO  plodo ") && lines[0].contains("started, os "),
            "{text}"
        );
        assert!(lines[1].ends_with("WARN  something odd"), "{text}");
        assert!(lines[2].ends_with("ERROR something bad"), "{text}");
        assert!(
            lines[1].as_bytes()[10] == b'T' && lines[1].as_bytes()[19] == b'Z',
            "{text}"
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn log_rotates_at_the_size_limit() {
        let dir = temp_dir("rotate");
        start(false, Some(&dir), 300);
        for i in 0..20 {
            info(&format!(
                "line number {i} with some padding to fill the file"
            ));
        }
        *sink() = None;
        let current = read(&dir, LOG_FILE);
        let old = read(&dir, LOG_FILE_OLD);
        assert!(!old.is_empty(), "no rotated file");
        assert!(current.contains("line number 19"), "{current}");
        assert!(
            current.len() < 600 && old.len() < 600,
            "{} {}",
            current.len(),
            old.len()
        );
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn log_unwritable_folder_does_not_panic() {
        let dir = temp_dir("unwritable");
        // A file where the data folder should be: create_dir_all fails.
        fs::write(dir.join("blocker"), "x").unwrap();
        start(false, Some(&dir.join("blocker")), MAX_BYTES);
        info("goes to stderr");
        warn("and again");
        assert!(sink().as_ref().is_some_and(|f| f.broken));
        *sink() = None;
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn b13_log_masks_a_token_in_the_file() {
        let dir = temp_dir("mask");
        start(false, Some(&dir), MAX_BYTES);
        warn(&format!("request failed with token {TOKEN}, retrying"));
        *sink() = None;
        let text = read(&dir, LOG_FILE);
        assert!(!text.contains("eyJ") && !text.contains("SflKx"), "{text}");
        assert!(text.contains("with token [token], retrying"), "{text}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn b13_log_mask_function() {
        assert_eq!(mask_tokens(TOKEN), MASK);
        assert_eq!(mask_tokens(&format!("a {TOKEN}.")), "a [token].");
        assert_eq!(mask_tokens(&format!("t={TOKEN}&x=1")), "t=[token]&x=1");
        assert_eq!(
            mask_tokens(&format!("{TOKEN} and {TOKEN}")),
            "[token] and [token]"
        );
        // Not tokens: version numbers, host names, two parts, plain text, non-ASCII.
        for keep in [
            "version 2.0.0-beta.3",
            "api.example.com",
            "abcdefgh.ijklmnop",
            "nothing here",
            "æøå — ok",
        ] {
            assert_eq!(mask_tokens(keep), keep);
        }
        assert_eq!(mask_tokens(""), "");
    }

    /// The panic hook is process-wide: installing it in a test would swallow the message of any other test that fails at the same time. So the
    /// test runs a copy of itself as a child process (marked by the environment variable) and reads the log file the child wrote.
    #[test]
    fn log_panic_hook_writes_the_message() {
        const CHILD: &str = "PLODO_LOG_HOOK_TEST_DIR";
        if let Some(dir) = std::env::var_os(CHILD) {
            let dir = PathBuf::from(dir);
            start(false, Some(&dir), MAX_BYTES);
            install_panic_hook();
            let _ = panic::catch_unwind(|| panic!("boom from a handler"));
            *sink() = None;
            return;
        }
        let dir = temp_dir("hook");
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "log::tests::log_panic_hook_writes_the_message",
                "--test-threads=1",
            ])
            .env(CHILD, &dir)
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stdout)
        );
        let text = read(&dir, LOG_FILE);
        assert!(
            text.contains("ERROR panic: boom from a handler at "),
            "{text}"
        );
        assert!(text.contains("log.rs:"), "{text}");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn log_headless_run_writes_no_file() {
        let dir = temp_dir("headless");
        *sink() = None;
        start(true, Some(&dir), MAX_BYTES);
        info("headless line");
        assert!(sink().is_none());
        assert!(!dir.join(LOG_DIR).exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn log_utc_stamp() {
        assert_eq!(utc_stamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc_stamp(951_782_400 + 3_661), "2000-02-29T01:01:01Z");
    }
}
