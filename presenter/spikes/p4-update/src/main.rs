//! P4 spike: install and update entry code in the order of plan 4.2, one small window.
//!
//! Order in `main`: (1) Windows only, the legacy argument shim; (2) the ONE update-and-installer
//! entry call carrying the product (R5-2); (3) single instance; (4) the window.

#![forbid(unsafe_code)]

mod updater;
#[cfg(windows)]
mod win;

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use p4_update::{APP_ID, DISPLAY_NAME, UpdateState, VERSION, append_report, data_dir, report_line};
use rune::tok::{self, radius, space, type_};
use rune::{App, AppHandle, AppSpec, Cx, El, Tx, col, row, text};
use rune_update::apply::{ApplyHostConfig, run_if_asked_with};

struct State {
    app: Option<AppHandle<State>>,
    install_dir: String,
    update: UpdateState,
    notice: Option<String>,
    busy: bool,
    report_dir: Option<PathBuf>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn init() -> State {
    let install_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.display().to_string()))
        .unwrap_or_else(|| "unknown".to_owned());
    let report_dir = data_dir();
    // The shim leaves a marker when this install arrived through the old Electron updater.
    let notice = report_dir
        .as_deref()
        .and_then(plodo_legacy::read_and_remove_marker)
        .map(|m| {
            format!(
                "Arrived from the old app ({}).",
                if m.silent { "silent" } else { "user clicked" }
            )
        });
    State {
        app: None,
        install_dir,
        update: UpdateState::Idle,
        notice,
        busy: false,
        report_dir,
    }
}

fn start_check(s: &mut State) {
    if s.busy {
        return;
    }
    let Some(handle) = s.app.clone() else { return };
    s.busy = true;
    let dir = s.report_dir.clone();
    std::thread::spawn(move || {
        updater::run(|ev| match ev {
            updater::Event::State(state, log) => {
                if let (true, Some(dir)) = (log, dir.as_deref()) {
                    let _ = append_report(dir, &report_line(now(), &state.line()));
                }
                handle.update(move |s: &mut State, _: &mut Tx| {
                    s.busy = matches!(
                        state,
                        UpdateState::Checking
                            | UpdateState::Available(_)
                            | UpdateState::Downloading { .. }
                    );
                    s.update = state;
                });
            }
            updater::Event::Handoff { relaunch } => {
                handle.update(
                    move |_: &mut State, tx: &mut Tx| {
                        if relaunch { tx.relaunch() } else { tx.quit() }
                    },
                );
            }
        });
    });
}

fn button(
    key: &'static str,
    label: &'static str,
    t: tok::Theme,
    f: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .h(28.0)
        .px(space::S3)
        .center()
        .radius(radius::MD)
        .fill(t.card)
        .border(1.0, t.card_border)
        .on_press(f)
        .child(text(label).font(type_::LABEL).color(t.text))
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let line =
        |key: &'static str, body: String| text(body).key(key).font(type_::BODY).color(t.text);
    let mut c = col()
        .w_full()
        .h_full()
        .px(space::S3)
        .gap(space::S2)
        .fill(t.bg)
        .child(line("title", format!("{DISPLAY_NAME} P4 update spike")))
        .child(line("version", format!("Running version: v{VERSION}")))
        .child(line("folder", format!("Install folder: {}", s.install_dir)))
        .child(line(
            "state",
            format!("Last update state: {}", s.update.line()),
        ));
    if let Some(n) = &s.notice {
        c = c.child(line("notice", n.clone()));
    }
    c.child(
        row()
            .key("actions")
            .gap(space::S2)
            .child(button("check", "Check for updates", t, |s, _| {
                start_check(s)
            }))
            .child(button("quit", "Quit", t, |_, tx| tx.quit())),
    )
}

fn main() {
    // 1. Windows only: electron-updater starts our setup.exe with NSIS arguments. Re-exec with the
    //    few arguments the shim allows; exit with the child's code.
    #[cfg(windows)]
    {
        let args: Vec<String> = std::env::args().skip(1).collect();
        if let Some(code) = plodo_legacy::run_legacy_shim(&mut win::WinEnv, &args) {
            std::process::exit(code);
        }
    }
    // 2. One entry call for the installer/uninstaller and the updater apply/supervisor (R5-2). On
    //    Windows the host config carries the product (R5-3); it needs rune-update's `win-install`.
    let host = ApplyHostConfig::new(data_dir);
    #[cfg(windows)]
    let host = host.with_windows(|| rune_update::windows::supervisor::SupervisorConfig {
        product: Some(win::product_spec()),
        ..Default::default()
    });
    run_if_asked_with(host);
    // 3. One instance.
    if !rune::single_instance(APP_ID) {
        return;
    }
    // 4. The window.
    let app = App::new(AppSpec::new(DISPLAY_NAME, (460.0, 260.0), init, view));
    let handle = app.handle();
    handle.update({
        let h = handle.clone();
        move |s: &mut State, _: &mut Tx| s.app = Some(h)
    });
    app.run();
}
