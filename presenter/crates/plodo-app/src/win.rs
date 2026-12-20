//! Windows only (not compiled on Linux): the product for the installer and the updater (R5-3),
//! and the Windows side of `plodo_legacy::LegacyEnv` and `plodo_legacy::loop_breaker::LoopEnv`.
//! Shape taken from spikes/p4-update/src/win.rs. No `unsafe`: every call goes through a helper
//! of `rune_update::win_install`.

use std::io;
use std::path::{Path, PathBuf};

use plodo_legacy::LegacyEnv;
use plodo_legacy::loop_breaker::{self, LoopEnv, LoopPaths};
use rune_update::win_install::{ProductSpec, folders, shortcut};

use crate::app::{APP_ID, DATA_FOLDER, data_dir};

const EXE_NAME: &str = "plodo.exe";
const PUBLISHER: &str = "Thinkability ApS";
const FEED_APP: &str = "plodo";
const FEED_ARTIFACT: &str = "plodo";

/// One `ProductSpec` for the installer entry and for the update dispatch (R5-3): folder not
/// "plodo" (the Electron app's), publisher set, scheme empty, channel of the build.
pub fn product_spec() -> ProductSpec {
    let channel = plodo_core::channel::build_channel(env!("CARGO_PKG_VERSION")).identity();
    ProductSpec::new("plodo", APP_ID, EXE_NAME, env!("CARGO_PKG_VERSION"))
        .with_folder(DATA_FOLDER)
        .with_publisher(PUBLISHER)
        .with_scheme("")
        .with_app_artifact(FEED_APP, FEED_ARTIFACT)
        .with_channels(channel, channel)
}

/// The machine, for both traits.
pub struct WinEnv;

fn old_install_dir() -> Option<PathBuf> {
    folders::user_programs().map(|p| p.join("plodo"))
}

// OPEN: rune-update has no helper for FOLDERID_PublicDesktop; stand-in: %PUBLIC%\Desktop.
fn public_desktop() -> Option<PathBuf> {
    std::env::var_os("PUBLIC").map(|p| PathBuf::from(p).join("Desktop"))
}

fn links_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    rd.filter_map(Result::ok)
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(loop_breaker::SHORTCUT_NAME)
        })
        .map(|e| e.path())
        .collect()
}

fn start_menu_shortcut() -> Option<PathBuf> {
    let name = product_spec().shortcut_file_name().ok()?;
    folders::programs().map(|p| p.join(name))
}

fn loop_paths() -> Option<LoopPaths> {
    Some(LoopPaths {
        old_install_dir: old_install_dir()?,
        // The INSTALLED exe, not current_exe(): the shim runs from the old updater's cache folder.
        new_exe: folders::user_programs()?.join(DATA_FOLDER).join(EXE_NAME),
        desktop_dir: folders::desktop()?,
        public_desktop_dir: public_desktop()?,
        taskbar_pins_dir: folders::taskbar_pins()?,
        start_menu_shortcut: start_menu_shortcut()?,
    })
}

impl LegacyEnv for WinEnv {
    fn desktop_link_exists(&self) -> bool {
        let Some(old) = old_install_dir() else {
            return false;
        };
        [folders::desktop(), public_desktop()]
            .into_iter()
            .flatten()
            .flat_map(|d| links_in(&d))
            .any(|l| shortcut::target_of(&l).is_some_and(|t| loop_breaker::is_inside(&t, &old)))
    }

    fn reexec(&mut self, args: &[String]) -> io::Result<i32> {
        plodo_legacy::reexec_current_exe(args)
    }

    fn marker_dir(&self) -> PathBuf {
        data_dir().unwrap_or_else(std::env::temp_dir)
    }

    fn after_successful_install(&mut self) {
        let Some(paths) = loop_paths() else { return };
        // The loop breaker report goes to the log (Debug text; OPEN: Windows only, not compiled on Linux).
        crate::log::info(&format!(
            "loop breaker: {:?}",
            loop_breaker::run(self, &paths)
        ));
    }
}

fn link_with_target(link: &Path, target: &Path) -> io::Result<()> {
    let workdir = folders::profile()
        .or_else(|| target.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    shortcut::create(link, target, APP_ID, None, "plodo", &workdir).map_err(io::Error::other)
}

impl LoopEnv for WinEnv {
    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }
    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        std::fs::rename(from, to)
    }
    fn list_shortcuts(&self, folder: &Path) -> io::Result<Vec<PathBuf>> {
        Ok(links_in(folder))
    }
    fn read_shortcut_target(&self, link: &Path) -> io::Result<PathBuf> {
        shortcut::target_of(link).ok_or_else(|| io::Error::other("shortcut target not readable"))
    }
    fn set_shortcut_target(&mut self, link: &Path, target: &Path) -> io::Result<()> {
        link_with_target(link, target)
    }
    fn create_shortcut(&mut self, link: &Path, target: &Path) -> io::Result<()> {
        link_with_target(link, target)
    }
}
