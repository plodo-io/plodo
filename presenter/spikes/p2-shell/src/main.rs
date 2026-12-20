//! P2 spike: tray, hide-to-tray, single instance (plan 4.2). A person runs it on a Mac and a
//! Windows PC and reads the status lines; on Linux without a display it only has to compile.

#![forbid(unsafe_code)]

use std::fs::OpenOptions;
use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use plodo_core::app::placement::{Os, window_origin};
use rune::tok::{self, space, type_};
use rune::{
    App, AppHandle, AppSpec, CloseResponse, Cx, El, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec,
    Tx, col, text,
};

/// Content size: 382x674 on Windows and Linux, 400x715 on macOS (plan 4.2).
const CONTENT: (f32, f32) = if cfg!(target_os = "macos") {
    (400.0, 715.0)
} else {
    (382.0, 674.0)
};
const OS: Os = if cfg!(target_os = "macos") {
    Os::MacOs
} else if cfg!(target_os = "windows") {
    Os::Windows
} else {
    Os::Linux
};
const REPORT: &str = "p2-report.txt";

struct State {
    last_event: String,
    tray_rect: String,
    origin: String,
    reopen: u32,
    second_launch: u32,
    hidden_by_close: bool,
}

impl State {
    fn new() -> Self {
        Self {
            last_event: "none".into(),
            tray_rect: "none".into(),
            origin: "not computed".into(),
            reopen: 0,
            second_launch: 0,
            hidden_by_close: false,
        }
    }

    fn lines(&self) -> [String; 6] {
        [
            format!("last tray event: {}", self.last_event),
            format!("tray rectangle: {}", self.tray_rect),
            format!("window origin: {}", self.origin),
            format!("reopen events: {}", self.reopen),
            format!("second-launch events: {}", self.second_launch),
            format!("hidden by a close: {}", self.hidden_by_close),
        ]
    }

    /// Appends a note and the six status lines to `p2-report.txt`.
    fn record(&self, note: &str) {
        let Ok(mut file) = OpenOptions::new().create(true).append(true).open(REPORT) else {
            return;
        };
        let _ = writeln!(file, "[{}] {note}", clock());
        for line in self.lines() {
            let _ = writeln!(file, "    {line}");
        }
    }
}

/// UTC time of day, `HH:MM:SS`.
fn clock() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let day = secs % 86_400;
    format!("{:02}:{:02}:{:02}Z", day / 3600, day % 3600 / 60, day % 60)
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = tok::theme(cx.system_dark());
    let mut root = col()
        .key("window")
        .w_full()
        .h_full()
        .fill(t.bg)
        .px(space::S6)
        .py(space::S6)
        .gap(space::S2)
        .child(
            text("plodo P2 spike")
                .key("title")
                .font(type_::TITLE)
                .color(t.text),
        );
    for (i, line) in s.lines().into_iter().enumerate() {
        root = root.child(
            text(line)
                .key(format!("line-{i}"))
                .font(type_::BODY)
                .color(t.text_secondary),
        );
    }
    root
}

static APP: OnceLock<AppHandle<State>> = OnceLock::new();

/// Close request: record it and let the close go ahead; `keep_running` turns it into a hide.
fn on_close_request(s: &mut State, _: &mut Tx) -> CloseResponse {
    s.hidden_by_close = true;
    s.record("close request: window hidden, app keeps running");
    CloseResponse::Close
}

/// macOS: second `open`/Finder launch. Windows and Linux: a second launch without a link, once
/// `single_instance` made this process the first. An accessory app gets no default, so the
/// window is opened here.
fn on_reopen(s: &mut State, _has_visible_windows: bool, _: &mut Tx) -> bool {
    s.reopen += 1;
    if !cfg!(target_os = "macos") {
        s.second_launch += 1; // OPEN: Windows/Linux offer no separate second-launch hook
    }
    s.last_event = format!("reopen at {}", clock());
    s.hidden_by_close = false;
    s.record("reopen: showing the window");
    if let Some(app) = APP.get() {
        app.open();
    }
    true
}

/// A second launch that carries a link (`scheme://...`); the spike registers none, so this
/// only fires for a link the operator passes on purpose.
fn on_open_url(s: &mut State, url: &str, _: &mut Tx) {
    s.second_launch += 1;
    s.last_event = format!("open-url {url} at {}", clock());
    s.record("second launch with a link");
}

/// A plain coloured disc, generated here: 32x32, straight RGBA.
fn tray_icon() -> TrayIcon {
    const SIZE: u32 = 32;
    let centre = (SIZE as f32 - 1.0) / 2.0;
    let mut pixels = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let d = ((x as f32 - centre).powi(2) + (y as f32 - centre).powi(2)).sqrt();
            let alpha = ((14.5 - d).clamp(0.0, 1.0) * 255.0).round() as u8;
            pixels.extend_from_slice(&[0x2e, 0x8b, 0xf0, alpha]);
        }
    }
    TrayIcon::rgba(SIZE, SIZE, pixels)
}

fn tray_menu() -> Vec<TrayItem> {
    vec![
        TrayItem::action("toggle", "Toggle plodo"),
        TrayItem::action("update", "Check for updates"),
        TrayItem::action("version", concat!("plodo v", env!("CARGO_PKG_VERSION"))).enabled(false),
        TrayItem::Separator,
        TrayItem::action("quit", "Quit"),
    ]
}

/// Opens the window next to the tray icon, or hides it when it shows.
fn toggle(app: &AppHandle<State>, rect: Option<[i32; 4]>, token: Option<String>) {
    if app.is_visible() {
        app.hide();
        app.update(|s, _| {
            s.record("toggle: hidden");
        });
        return;
    }
    let handle = app.clone();
    app.update(move |s, _| {
        // `displays()` answers on the UI thread only, so the placement is computed here.
        let displays = rune::displays();
        let primary = displays.iter().find(|d| d.primary).or(displays.first());
        let (work, scale) = primary.map_or(([0, 0, 1920, 1080], 1.0), |d| {
            let ((x, y), (w, h)) = d.work_area();
            ([x, y, w as i32, h as i32], d.scale)
        });
        // OPEN: the size is the content size in physical pixels; the OS frame is not added.
        let size = (
            (f64::from(CONTENT.0) * scale).round() as u32,
            (f64::from(CONTENT.1) * scale).round() as u32,
        );
        let origin = window_origin(OS, rect, size, work);
        s.tray_rect = rect.map_or("none".into(), |r| format!("{r:?}"));
        s.origin = format!("{origin:?} (work area {work:?}, size {size:?})");
        s.hidden_by_close = false;
        s.record("toggle: opening");
        handle.set_position(origin);
        match token {
            Some(token) => handle.activate(token),
            None => handle.open(),
        }
    });
}

fn main() {
    // Windows, Linux: a second launch is forwarded and returns false. macOS from a bundle: true,
    // Launch Services sends a reopen to the running app instead.
    if !rune::single_instance("io.plodo.presenter.spike-p2") {
        return;
    }
    let app = App::new(AppSpec::new("plodo P2 spike", CONTENT, State::new, view))
        .keep_running()
        .on_close_request(on_close_request)
        .on_reopen(on_reopen)
        .on_open_url(on_open_url);
    #[cfg(target_os = "macos")]
    let app = app.accessory();
    let handle = app.handle();
    let _ = APP.set(handle.clone());

    // Created here, before `run`, as Rune's examples/background does (OPEN: the plan's sketch
    // says `App::on_ready`; the example does not).
    let slot: Arc<Mutex<Option<Tray>>> = Arc::new(Mutex::new(None));
    let slot_in_cb = slot.clone();
    let cb_handle = handle.clone();
    let spec = TraySpec::new("io.plodo.presenter.spike-p2", "plodo", tray_icon())
        .tooltip("plodo P2 spike")
        .menu(tray_menu());
    let tray = Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token } => {
            let rect = slot_in_cb
                .lock()
                .ok()
                .and_then(|g| g.as_ref().and_then(Tray::rect));
            cb_handle.update(move |s, _| s.last_event = format!("Activate at {}", clock()));
            toggle(&cb_handle, rect, token);
        }
        TrayEvent::Menu(id) => match id.as_str() {
            "toggle" => {
                let rect = slot_in_cb
                    .lock()
                    .ok()
                    .and_then(|g| g.as_ref().and_then(Tray::rect));
                cb_handle.update(|s, _| s.last_event = format!("menu toggle at {}", clock()));
                toggle(&cb_handle, rect, None);
            }
            "update" => cb_handle.update(|s, _| {
                s.last_event = format!("menu update at {}", clock());
                s.record("check for updates (only a line, no network)");
            }),
            "quit" => cb_handle.quit(),
            _ => {}
        },
        _ => {}
    });
    match tray {
        Ok(tray) => *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(tray),
        Err(err) => eprintln!("p2-shell: tray unavailable: {err}"),
    }
    app.run();
    drop(slot.lock().unwrap_or_else(|e| e.into_inner()).take());
}
