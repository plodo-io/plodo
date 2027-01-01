//! The app: `run()` follows plan 4.2: the one update and installer entry call,
//! single instance, then the app (window, tray, hide-to-tray).
//!
//! Without the feature `self-update` (a store build) there is no updater: no entry call, no installer step, no tray item.

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use plodo_core::app::placement::{Os, fit, window_origin};
use plodo_core::app::{DisplayInfo, Intent, State};
use rune::{
    App, AppHandle, AppSpec, CloseResponse, Display, Tray, TrayEvent, TraySpec, Tx, WakeKey,
    WindowOptions,
};
#[cfg(feature = "self-update")]
use rune_update::apply::{ApplyHostConfig, run_if_asked_with};

use crate::effects::dispatch;
use crate::tray::{self, Presence, ToggleAction, ToggleInput, UpdateMenuState};
use crate::{early, log, scenes, view};

/// Single-instance name and update application id.
pub(crate) const APP_ID: &str = "io.plodo.presenter";
/// Folder name under the user's data folder.
pub(crate) const DATA_FOLDER: &str = "plodo-presenter";
/// The tray icon. A placeholder disc made for this task: the brand folder holds only SVG.
const TRAY_ICON_PNG: &[u8] = include_bytes!("../assets/tray.png");
/// The same with a dot: a newer version waits.
#[cfg(feature = "self-update")]
const TRAY_UPDATE_ICON_PNG: &[u8] = include_bytes!("../assets/tray-update.png");
/// Height of the macOS title bar band.
#[cfg(target_os = "macos")]
const TITLEBAR_HEIGHT: f32 = 28.0;

/// Content size in logical points, inside the OS frame on Windows and Linux (`view::sizing`).
pub const CONTENT: (f32, f32) = crate::view::sizing(OS).0;
pub(crate) const OS: Os = if cfg!(target_os = "macos") {
    Os::MacOs
} else if cfg!(target_os = "windows") {
    Os::Windows
} else {
    Os::Linux
};

static APP: OnceLock<AppHandle<State>> = OnceLock::new();

/// The live tray, once `start_tray` made it (never in a headless run).
static TRAY: OnceLock<Arc<Mutex<Option<Tray>>>> = OnceLock::new();

#[cfg(feature = "self-update")]
type UpdateAction = Arc<dyn Fn() + Send + Sync>;
/// What the tray item `tray::ID_UPDATE` runs; none until the update task sets one.
#[cfg(feature = "self-update")]
static UPDATE_ACTION: Mutex<Option<UpdateAction>> = Mutex::new(None);

/// Set once the quit path has written what is pending.
static FLUSHED: AtomicBool = AtomicBool::new(false);

/// Time between two sample ticks, in seconds on Rune's clock.
const SAMPLE_INTERVAL: f64 = 0.5;
/// The keyed wake of the sample tick.
const SAMPLE_WAKE: WakeKey = WakeKey::new(1);

thread_local! {
    /// When the last sample tick ran (UI thread only); `None` while no session exists.
    static LAST_SAMPLE: Cell<Option<f64>> = const { Cell::new(None) };
}

/// Sets what the tray item `tray::ID_UPDATE` runs. Callable from any thread, at any time.
#[cfg(feature = "self-update")]
pub fn set_tray_update_action(action: Box<dyn Fn() + Send + Sync>) {
    *UPDATE_ACTION.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::from(action));
}

/// Runs the action of `slot`, if one is set. The lock is not held while it runs.
#[cfg(feature = "self-update")]
fn run_update_action(slot: &Mutex<Option<UpdateAction>>) {
    let action = slot.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if let Some(action) = action {
        action();
    }
}

/// Replaces the menu of the tray. Callable from any thread; does nothing before the tray exists
/// and in a headless run.
#[cfg(feature = "self-update")]
pub fn set_tray_menu(items: &[tray::MenuItem]) {
    let Some(slot) = TRAY.get() else { return };
    if let Some(tray) = slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        tray.set_menu(tray::to_rune(items));
    }
}

/// Marks the tray icon while a newer version waits. Does nothing before the tray exists and in a headless run.
#[cfg(feature = "self-update")]
pub fn set_tray_update_icon(waiting: bool) {
    let Some(slot) = TRAY.get() else { return };
    let icon = if waiting {
        crate::tray::update_icon(TRAY_UPDATE_ICON_PNG)
    } else {
        crate::tray::icon(TRAY_ICON_PNG)
    };
    if let Some(tray) = slot.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && let Err(err) = icon.and_then(|icon| tray.set_icon(icon))
    {
        log::warn(&format!("could not change the tray icon: {err}"));
    }
}

/// Opens the window by the primary display's work area, as a tray click does. From the UI thread.
#[cfg(feature = "self-update")]
pub(crate) fn show_window() {
    let Some(app) = APP.get() else { return };
    let handle = app.clone();
    app.update(move |_, _| {
        window_shown(true);
        open_at(&handle, None, None);
    });
}

/// The running app, once `run` has built it.
pub(crate) fn handle() -> Option<&'static AppHandle<State>> {
    APP.get()
}

/// Writes what is pending, then stops the net thread, once per quit: both run the first time only.
fn flush_once(done: &AtomicBool, flush: fn(), stop_net: fn()) {
    if !done.swap(true, Ordering::AcqRel) {
        flush();
        stop_net();
    }
}

/// What quitting writes and sends, in this order: the settings matter more, and the sending can take a while.
const QUIT_STEPS: &[(&str, fn())] = &[
    ("settings", crate::persist::flush),
    ("network", crate::net::finish),
];

fn flush() {
    for (_, step) in QUIT_STEPS {
        step();
    }
}

/// Rune's quit hook: every quit that does not start in the tray (OS quit, Cmd+Q, logout).
fn on_quit(_: &mut State, _: &mut Tx) {
    flush_once(&FLUSHED, flush, crate::net::shutdown);
}

/// Quits the app after writing what is pending (the tray's Quit item).
pub fn quit(app: &AppHandle<State>) {
    flush_once(&FLUSHED, flush, crate::net::shutdown);
    app.quit();
}

/// How long a toast that comes by itself stays ("Connected again"): longer than the answer to a press.
const NEWS_SECONDS: f64 = 4.0;

/// How long "Code copied" stays.
const COPY_NOTICE_SECONDS: f64 = 1.6;
const COPY_WAKE: WakeKey = WakeKey::new(3);

thread_local! {
    /// The copy the notice is for, and when it goes.
    static COPY_NOTICE: Cell<Option<(u32, f64)>> = const { Cell::new(None) };
}

/// Takes the copy notice down when its time is up; a new copy starts the time again. True when it took it down.
fn expire_copy_notice(s: &mut State, t: f64, tx: &mut Tx) -> bool {
    let Some((what, n)) = s.copied() else {
        COPY_NOTICE.with(|c| c.set(None));
        tx.cancel_wake(COPY_WAKE);
        return false;
    };
    let due = match COPY_NOTICE.with(Cell::get) {
        Some((seen, due)) if seen == n => due,
        _ if matches!(
            what,
            plodo_core::app::Copied::ConnectedAgain | plodo_core::app::Copied::SlowStart
        ) =>
        {
            t + NEWS_SECONDS
        }
        _ => t + COPY_NOTICE_SECONDS,
    };
    COPY_NOTICE.with(|c| c.set(Some((n, due))));
    if t >= due {
        dispatch(s, Intent::CopyExpired, tx);
        true
    } else {
        tx.wake_at_key(COPY_WAKE, due);
        false
    }
}

/// Rune's poll hook, at the start of every frame: while a session exists, the sample tick runs
/// every half second; with none, nothing is armed.
fn poll(s: &mut State, t: f64, tx: &mut Tx) -> bool {
    // The logo's glint runs with or without a session; it needs no state.
    plodo_ui::components::glint::poll(t, tx);
    // The totals of the recap while they count up, and its share button asking to be seen.
    plodo_ui::screens::recap::poll(s.recap.is_some() && s.session().is_none(), t, tx);
    let expired = expire_copy_notice(s, t, tx);
    // The tick also times a Start that is slow to be answered.
    if s.session().is_none() && !s.is_starting() {
        LAST_SAMPLE.with(|l| l.set(None));
        tx.cancel_wake(SAMPLE_WAKE);
        return expired;
    }
    let due = LAST_SAMPLE
        .with(Cell::get)
        .map_or(t, |last| last + SAMPLE_INTERVAL);
    let ran = t >= due;
    let next = if ran {
        let told = (s.alert().is_some(), s.copied());
        dispatch(s, Intent::Sample { t }, tx);
        // An alert or a toast can come from a tick, which no input caused.
        if (s.alert().is_some(), s.copied()) != told {
            tx.animated();
        }
        LAST_SAMPLE.with(|l| l.set(Some(t)));
        t + SAMPLE_INTERVAL
    } else {
        due
    };
    tx.wake_at_key(SAMPLE_WAKE, next);
    ran || expired
}

/// The user's data folder for plodo: `LOCALAPPDATA` on Windows, `~/.local/share` elsewhere.
pub(crate) fn data_dir() -> Option<PathBuf> {
    if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join(DATA_FOLDER))
    } else {
        std::env::var_os("HOME").map(|d| PathBuf::from(d).join(".local/share").join(DATA_FOLDER))
    }
}

/// The state at launch, joining on the site of the backend this build talks to.
fn new_state() -> State {
    let mut s = State::new();
    // App Review guideline 3.1.1: no link that asks for money outside the store's own purchases. The store build of macOS
    // is the Mac App Store's.
    s.support_link = !(cfg!(target_os = "macos") && !cfg!(feature = "self-update"));
    if let Ok(endpoints) = plodo_api::config::Endpoints::from_env() {
        s.site = endpoints.site().to_string();
    }
    s
}

/// The display list of the app model from Rune's.
fn display_infos(displays: &[Display]) -> Vec<DisplayInfo> {
    displays
        .iter()
        .map(|d| DisplayInfo {
            name: d.name.clone().unwrap_or_default(),
            title: crate::screen_names::of(d.name.as_deref(), d.position),
            position: d.position,
            size: d.size,
            scale: d.scale,
            primary: d.primary,
        })
        .collect()
}

/// Whether the arguments ask Rune for a headless run (no tray, no single instance).
fn is_tooling_invocation(args: &[String]) -> bool {
    const FLAGS: [&str; 10] = [
        "--snap",
        "--tree",
        "--script",
        "--trace",
        "--strip",
        "--video",
        "--html",
        "--desktop",
        "--list-scenes",
        "--list-windows",
    ];
    args.iter().any(|a| FLAGS.contains(&a.as_str()))
}

/// Whether the main window has the keyboard.
static FOCUSED: AtomicBool = AtomicBool::new(false);

/// What decides the Dock icon.
static PRESENCE: Mutex<Presence> = Mutex::new(Presence::new());

/// macOS: applies a change of `PRESENCE`. Elsewhere Rune ignores it.
fn update_dock_icon(change: impl FnOnce(&mut Presence) -> Option<bool>) {
    let changed = change(&mut PRESENCE.lock().unwrap_or_else(|e| e.into_inner()));
    if let (Some(visible), Some(app)) = (changed, APP.get()) {
        app.set_dock_icon(visible);
        reapply_pin(app.clone());
    }
}

/// How long macOS gets to finish switching the Dock icon before the window's settings are applied again.
const POLICY_SETTLE: Duration = Duration::from_millis(300);

/// A pinned window only joins other apps' full-screen Spaces when it is set up after the Dock icon is gone.
fn reapply_pin(app: AppHandle<State>) {
    if crate::pin::is_pinned() {
        std::thread::spawn(move || {
            std::thread::sleep(POLICY_SETTLE);
            app.update(|_, _| crate::pin::reapply());
        });
    }
}

/// The window is about to be opened or hidden.
fn window_shown(shown: bool) {
    update_dock_icon(|p| p.window(shown));
    if shown {
        crate::net::check_server();
    }
    // After a restart the pin is restored before there is a window, and opening it changes no icon.
    if shown && let Some(app) = APP.get() {
        reapply_pin(app.clone());
        // The hourly clock stands still while the machine sleeps: whoever opens the window is here today.
        app.update(tell_time);
    }
}

/// Called after every change of the model.
pub(crate) fn model_changed(s: &State) {
    // First the switch, so that `reapply_pin` sees it.
    crate::pin::set(s.pinned);
    update_dock_icon(|p| p.session(s.session().is_some()));
    update_dock_icon(|p| p.pinned(s.pinned));
}

/// Close hides the window: with `keep_running` the app stays.
fn on_close_request(s: &mut State, tx: &mut Tx) -> CloseResponse {
    // Closing the window leaves the tour, and on the question about usage data it is a no; hiding it from the tray does not, so
    // that "click the icon" can be tried.
    if s.tour.is_some() {
        dispatch(s, Intent::EndTour, tx);
    }
    window_shown(false);
    CloseResponse::Close
}

/// macOS: second launch or Finder double-click. Windows and Linux: a second launch, once the
/// first process owns the single-instance name. An accessory app has no default: open here.
fn on_reopen(_: &mut State, _has_visible_windows: bool, _: &mut Tx) -> bool {
    if let Some(app) = APP.get() {
        window_shown(true);
        app.open();
    }
    true
}

/// Seconds from opening the window to bringing the tour's content in: its first frame has been drawn by then.
const REVEAL_AFTER: std::time::Duration = std::time::Duration::from_millis(250);

/// Brings the tour's content in. No input caused this change, so Rune would show it whole unless asked to animate it.
fn reveal_tour(s: &mut State, tx: &mut Tx) {
    tx.animated();
    dispatch(s, Intent::RevealTour, tx);
}

/// A new installation: opens the window in the middle of the screen, then reveals the tour.
pub(crate) fn show_tour_window() {
    let Some(app) = APP.get() else {
        return;
    };
    let handle = app.clone();
    // `displays()` answers on the UI thread only, so the placement is computed there.
    app.update(move |_, _| {
        window_shown(true);
        open_at(&handle, None, None);
    });
    let handle = app.clone();
    let started = rune::task::spawn("plodo-tour", move || {
        std::thread::sleep(REVEAL_AFTER);
        handle.update(reveal_tour);
    });
    if let Err(e) = started {
        log::warn(&format!("could not reveal the tour: {e}"));
        app.update(reveal_tour);
    }
}

/// How often the app model is told the time.
const CLOCK_INTERVAL: Duration = Duration::from_secs(60 * 60);

/// Tells the app model the time, so that it notices a new day: also with the window closed and without a session, when no
/// frame is drawn. Nothing in a headless run.
fn install_clock(ctx: &Install) {
    if !ctx.headless {
        clock_later(ctx.app.clone());
    }
}

fn clock_later(app: AppHandle<State>) {
    let started = rune::task::spawn_after("plodo-clock", CLOCK_INTERVAL, move || {
        app.update(tell_time);
        clock_later(app);
    });
    if let Err(e) = started {
        log::warn(&format!("the clock stopped: {e}"));
    }
}

fn tell_time(s: &mut State, tx: &mut Tx) {
    let now = crate::persist::unix_now();
    dispatch(s, Intent::Clock { now }, tx);
}

/// The app without a tray and without the display hook: what `run` runs and the tests start.
pub fn build_app() -> App<State> {
    let app = App::new(AppSpec {
        scenes: scenes::SCENES,
        fonts: plodo_ui::fonts::FONTS,
        families: plodo_ui::fonts::FAMILIES,
        poll: Some(poll),
        ..AppSpec::new(view::APP_NAME, CONTENT, new_state, view::view)
    })
    .keep_running() // closing the window does not quit (tray app)
    .window_options(
        WindowOptions::default()
            .resizable(false)
            // macOS: the window is see-through so the system materials (Liquid Glass) can show the desktop behind it.
            .transparent(cfg!(target_os = "macos")),
    )
    .on_close_request(on_close_request)
    .on_quit(on_quit)
    .on_reopen(on_reopen)
    .on_window_focus(|e| {
        FOCUSED.store(e.focused(), Ordering::Release);
        crate::pin::refresh();
    });
    let app = log::configure(app);
    // macOS: starts without a Dock icon (`Presence` adds it); hidden title bar with the traffic lights inset, drawn by the view.
    // Windows and Linux keep the standard OS frame.
    #[cfg(target_os = "macos")]
    let app = app
        .accessory()
        .titlebar(rune::Titlebar::new(TITLEBAR_HEIGHT).traffic_lights(16.0, 8.0));
    app
}

/// Window origin for a tray click, next to the icon or centred in the primary work area, and the content size that fits
/// there: on a screen too short for the window, it and everything in it are drawn smaller.
fn placement_for(anchor: Option<[i32; 4]>) -> ((i32, i32), (f32, f32)) {
    let displays = rune::displays();
    let primary = displays.iter().find(|d| d.primary).or(displays.first());
    let (work, scale) = primary.map_or(([0, 0, 1920, 1080], 1.0), |d| {
        let ((x, y), (w, h)) = d.work_area();
        ([x, y, w as i32, h as i32], d.scale)
    });
    let (origin, k) = place_in(anchor, work, scale);
    crate::view::set_fit(k);
    (origin, (CONTENT.0 * k, CONTENT.1 * k))
}

/// The arithmetic of `placement_for`: the window's origin in desktop pixels, and how large it is drawn on a screen with
/// this work area and scale.
fn place_in(anchor: Option<[i32; 4]>, work: [i32; 4], scale: f64) -> ((i32, i32), f32) {
    let k = fit(CONTENT.1, work[3].try_into().unwrap_or(0), scale);
    // OPEN: the size is the content size in physical pixels; the OS frame is not added.
    let size = (
        (f64::from(CONTENT.0 * k) * scale).round() as u32,
        (f64::from(CONTENT.1 * k) * scale).round() as u32,
    );
    (window_origin(OS, anchor, size, work), k)
}

/// Shows the window next to the tray icon, or hides it when it shows.
fn toggle_window(
    app: &AppHandle<State>,
    ready: &AtomicBool,
    tray_rect: Option<[i32; 4]>,
    token: Option<String>,
) {
    let window_exists = ready.load(Ordering::Acquire);
    let input = ToggleInput {
        window_exists,
        visible: window_exists && app.is_visible(),
        // On Windows and Linux a click on the tray takes the focus away first, so it says nothing there.
        // A pinned window cannot be covered, so a click on the tray hides it, unless it is minimized.
        focused: !cfg!(target_os = "macos")
            || FOCUSED.load(Ordering::Acquire)
            || (crate::pin::is_pinned() && app.is_minimized() != Some(true)),
        tray_rect,
    };
    match tray::toggle(input) {
        ToggleAction::Hide => {
            window_shown(false);
            app.hide();
        }
        ToggleAction::Open { anchor } => {
            let handle = app.clone();
            // `displays()` answers on the UI thread only, so the placement is computed there.
            app.update(move |_, _| {
                window_shown(true);
                open_at(&handle, anchor, token);
            });
        }
    }
}

/// Places the window and opens it. Call it on the UI thread.
fn open_at(app: &AppHandle<State>, anchor: Option<[i32; 4]>, token: Option<String>) {
    let (origin, content) = placement_for(anchor);
    app.set_position(origin);
    match token {
        Some(token) => app.activate(token),
        None => app.open(),
    }
    // Once the window is there: on the first opening it is only made now.
    app.update(move |_, tx| tx.resize_window(content));
}

/// The tray menu before anything is known.
fn startup_menu() -> Vec<tray::MenuItem> {
    let update = cfg!(feature = "self-update").then_some(UpdateMenuState::Idle);
    tray::menu_items(update.as_ref(), env!("CARGO_PKG_VERSION"))
}

/// Creates the tray; `None` (reported on stderr) when the OS offers none.
fn start_tray(app: &AppHandle<State>, ready: &Arc<AtomicBool>) -> Option<Arc<Mutex<Option<Tray>>>> {
    let icon = match crate::tray::icon(TRAY_ICON_PNG) {
        Ok(icon) => icon,
        Err(err) => {
            eprintln!("plodo: tray icon unusable: {err}");
            return None;
        }
    };
    let menu = startup_menu();
    let spec = TraySpec::new(APP_ID, view::APP_NAME, icon)
        .tooltip(view::APP_NAME)
        .menu(tray::to_rune(&menu));
    let slot: Arc<Mutex<Option<Tray>>> = Arc::new(Mutex::new(None));
    let _ = TRAY.set(slot.clone());
    let (slot_in_cb, app, ready) = (slot.clone(), app.clone(), ready.clone());
    let rect_of = move || {
        slot_in_cb
            .lock()
            .ok()
            .and_then(|g| g.as_ref().and_then(Tray::rect))
    };
    let created = Tray::new(spec, move |event| match event {
        TrayEvent::Activate { token } => toggle_window(&app, &ready, rect_of(), token),
        TrayEvent::Menu(id) => match id.as_str() {
            tray::ID_TOGGLE => toggle_window(&app, &ready, rect_of(), None),
            #[cfg(feature = "self-update")]
            tray::ID_UPDATE => run_update_action(&UPDATE_ACTION),
            tray::ID_QUIT => quit(&app),
            _ => {}
        },
        _ => {}
    });
    match created {
        Ok(tray) => {
            *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(tray);
            Some(slot)
        }
        Err(err) => {
            eprintln!("plodo: tray unavailable: {err}");
            None
        }
    }
}

/// What the later tasks need when they start (log, saving, network, updates, overlay).
pub struct Install {
    /// The app handle: `update` brings background results back to the UI thread.
    pub app: AppHandle<State>,
    /// The data folder, when the OS tells one.
    pub data_dir: Option<PathBuf>,
    /// A tooling run (`--snap`, `--tree`, ...): no tray, no single instance, so no net, no files.
    pub headless: bool,
}

/// One step of the start-up order.
type Installer = (&'static str, fn(&Install));

/// The order `run` calls them in.
const INSTALLERS: &[Installer] = &[
    ("log", log::install),
    ("persist", crate::persist::install),
    ("net", crate::net::install),
    #[cfg(feature = "self-update")]
    ("update", crate::update::install),
    ("overlay_wire", crate::overlay_wire::install),
    ("clock", install_clock),
    // Last: what it reads goes to the handlers the steps above register.
    ("restore", crate::persist::restore),
];

/// Calls each step of `steps`, in order.
fn install_in_order(ctx: &Install, steps: &[Installer]) {
    for (_, step) in steps {
        step(ctx);
    }
}

/// Answers the arguments of the installer and of the updater's apply and supervisor processes; those end here. On Windows
/// the host config carries the product (R5-3); it needs rune-update's `win-install`.
#[cfg(feature = "self-update")]
fn run_self_update_entry() {
    let host = ApplyHostConfig::new(data_dir);
    #[cfg(windows)]
    let host = host.with_windows(|| rune_update::windows::supervisor::SupervisorConfig {
        product: Some(crate::win::product_spec()),
        ..Default::default()
    });
    run_if_asked_with(host);
}

/// Runs the app: the entry point of the `plodo` binary.
pub fn run() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // 0. The updater's questions to a new download end here, before the log and everything else (see `early`).
    rune::handoff::stage_warm_macos_if_asked(None);
    if let Some(banner) = early::version_banner(&args, env!("CARGO_PKG_VERSION")) {
        // Ignored: a closed pipe is not an error here.
        let _ = std::io::Write::write_all(&mut std::io::stdout(), format!("{banner}\n").as_bytes());
        return;
    }
    log::init_early();
    // 1. One entry call for the installer/uninstaller and the updater apply/supervisor (R5-2).
    #[cfg(feature = "self-update")]
    run_self_update_entry();
    // `--list-scenes` is answered here, one name per line (Rune's own answer is JSON).
    if args.iter().any(|a| a == "--list-scenes") {
        print!("{}", scenes::list());
        return;
    }
    let tooling = is_tooling_invocation(&args);
    // 2. One instance. Windows and Linux: a second launch is forwarded and returns false. macOS
    //    from a bundle: true, Launch Services sends a reopen to the running app instead.
    if !tooling && !rune::single_instance(APP_ID) {
        return;
    }
    // 3. The app.
    let ready = Arc::new(AtomicBool::new(false));
    #[allow(unused_mut, reason = "the next wave attaches the overlay here")]
    let mut app = build_app();
    let handle = app.handle();
    let _ = APP.set(handle.clone());
    install_in_order(
        &Install {
            app: handle.clone(),
            data_dir: data_dir(),
            headless: tooling,
        },
        INSTALLERS,
    );
    crate::overlay_wire::attach(&mut app);
    let on_ready_flag = ready.clone();
    let app = app.on_ready(move |_| {
        on_ready_flag.store(true, Ordering::Release);
        // Development and screenshots: open the window at launch instead of waiting for a tray click.
        if let (Some(_), Some(app)) = (std::env::var_os("PLODO_SHOW_WINDOW"), APP.get()) {
            window_shown(true);
            app.open();
        }
        let list = display_infos(&rune::displays());
        if let Some(app) = APP.get() {
            app.update(move |s, tx| dispatch(s, Intent::DisplaysChanged(list), tx));
        }
    });
    let displays_handle = handle.clone();
    let app = app.on_displays(move |_, displays| {
        let list = display_infos(displays);
        displays_handle.update(move |s, tx| dispatch(s, Intent::DisplaysChanged(list), tx));
    });
    // Created before `run`, as Rune's examples/background does (OPEN: the plan's sketch says
    // `App::on_ready`; the example does not). A click before the window exists is answered by
    // `tray::toggle`.
    let tray = if tooling {
        None
    } else {
        start_tray(&handle, &ready)
    };
    app.run();
    drop(tray);
}

#[cfg(test)]
mod tests {
    use super::*;

    use plodo_core::machine::Event;
    use rune::Env;

    #[test]
    fn app_a_short_screen_gets_a_smaller_window_inside_it() {
        // Room enough: the usual size.
        assert_eq!(super::place_in(None, [0, 0, 1920, 1032], 1.0).1, 1.0);
        // 1080p less the taskbar at 200 %: drawn smaller, and wholly inside the work area.
        let ((_, y), k) = super::place_in(None, [0, 0, 1920, 1032], 2.0);
        let height = (f64::from(super::CONTENT.1 * k) * 2.0).round() as i32;
        assert!(k < 1.0 && y >= 0 && y + height <= 1032, "{k} {y}");
    }

    #[test]
    fn only_the_mac_store_build_leaves_out_the_support_link() {
        let mac_store = cfg!(target_os = "macos") && !cfg!(feature = "self-update");
        assert_eq!(new_state().support_link, !mac_store);
    }

    /// The settings matter more than the last usage events, which can take the time there is.
    #[test]
    fn app_quit_saves_before_it_sends() {
        let names: Vec<_> = QUIT_STEPS.iter().map(|(name, _)| *name).collect();
        assert_eq!(names, ["settings", "network"]);
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    /// What is restored goes to the handlers as effects, and an effect without a handler is dropped: the restore must start after
    /// every installer that registers one. It once started with the saving, and the saved layout, glow, display and session were
    /// lost whenever the read was quicker than the rest of the start.
    #[test]
    fn app_restores_only_after_every_handler_is_registered() {
        let names: Vec<_> = INSTALLERS.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.last(), Some(&"restore"), "{names:?}");
    }

    /// A store build (`--no-default-features`) has nothing of the self-updater: the store updates the app.
    #[test]
    fn app_updates_itself_only_with_the_feature() {
        let own = cfg!(feature = "self-update");
        let installed = INSTALLERS.iter().any(|(name, _)| *name == "update");
        assert_eq!(installed, own, "the update installer");
        let item = startup_menu()
            .iter()
            .any(|i| matches!(i, tray::MenuItem::Action { id, .. } if *id == tray::ID_UPDATE));
        assert_eq!(item, own, "the update item of the tray");
    }

    #[test]
    fn app_tooling_flags_are_recognised() {
        assert!(is_tooling_invocation(&args(&["--snap", "a.png"])));
        assert!(is_tooling_invocation(&args(&["--list-scenes"])));
        assert!(!is_tooling_invocation(&args(&[])));
        assert!(!is_tooling_invocation(&args(&["--apply-update"])));
    }

    fn pose(rt: &mut rune::Runtime<State>, scene: &str) {
        let f = scenes::SCENES
            .iter()
            .find(|(n, _)| *n == scene)
            .map(|(_, f)| *f)
            .expect("scene exists");
        f(&mut rt.state);
    }

    /// Frames of 1/30 s up to `seconds` of virtual time.
    fn run_for(rt: &mut rune::Runtime<State>, seconds: f64) {
        for _ in 0..(seconds * 30.0) as usize {
            rt.frame(1.0 / 30.0);
        }
    }

    #[test]
    fn app_tick_is_not_armed_without_a_session() {
        let mut rt = build_app().headless_runtime(CONTENT, Env::new(true, 1.0));
        let before = rt.state.clone();
        run_for(&mut rt, 2.0);
        assert_eq!(rt.state, before, "an idle app samples nothing");
        assert!(rt.state.histories.is_empty());
    }

    #[test]
    fn app_tick_samples_while_a_session_exists() {
        let mut rt = build_app().headless_runtime(CONTENT, Env::new(true, 1.0));
        rt.frame(0.0);
        // Not the `session-live` scene: it feeds samples up to t = 59.5 s of its own clock, and a
        // history ignores a time that goes backwards, so the runtime's 0..2 s would not show.
        pose(&mut rt, "setup-3");
        for intent in [
            Intent::Start,
            Intent::Session(Event::CreateOk {
                session_id: "ZIT-JH7".into(),
                token: "e30.eyJleHAiOjQxMDI0NDQ4MDB9.sig".into(),
            }),
            Intent::Session(Event::StreamOpened),
        ] {
            plodo_core::app::apply(&mut rt.state, intent);
        }
        assert!(rt.state.session().is_some(), "a session exists");
        let before = rt.state.histories.clone();
        run_for(&mut rt, 2.0);
        assert_ne!(rt.state.histories, before, "the sample clock advanced");
        assert!(
            rt.state.histories.iter().all(|h| h.len() >= 3),
            "about 4 ticks in 2 s"
        );
    }

    #[test]
    fn app_copy_notice_goes_away_by_itself() {
        let mut rt = build_app().headless_runtime(CONTENT, Env::new(true, 1.0));
        rt.frame(0.0);
        plodo_core::app::apply(&mut rt.state, Intent::Copied(plodo_core::app::Copied::Qr));
        run_for(&mut rt, 1.0);
        assert!(rt.state.copied().is_some(), "still there after a second");
        run_for(&mut rt, 2.0);
        assert!(rt.state.copied().is_none());
    }

    #[test]
    fn app_copy_notice_leaves_the_screen_with_and_without_a_session() {
        for scene in ["setup-empty", "session-live"] {
            let mut rt = build_app().headless_runtime(CONTENT, Env::new(true, 1.0));
            rt.frame(0.0);
            pose(&mut rt, scene);
            plodo_core::app::apply(&mut rt.state, Intent::Copied(plodo_core::app::Copied::Qr));
            let shown = |rt: &rune::Runtime<State>| {
                rt.elements()
                    .iter()
                    .any(|e| !e.exiting && e.text.as_deref() == Some("QR code copied"))
            };
            rt.invalidate();
            run_for(&mut rt, 0.5);
            assert!(shown(&rt), "{scene}: shown");
            run_for(&mut rt, 2.0);
            assert!(!shown(&rt), "{scene}: gone");
        }
    }

    #[test]
    fn app_quit_flushes_and_stops_net_once() {
        use std::sync::atomic::AtomicUsize;
        static FLUSHES: AtomicUsize = AtomicUsize::new(0);
        static STOPS: AtomicUsize = AtomicUsize::new(0);
        fn counting() {
            FLUSHES.fetch_add(1, Ordering::SeqCst);
        }
        fn stopping() {
            // The flush came first.
            assert_eq!(FLUSHES.load(Ordering::SeqCst), 1);
            STOPS.fetch_add(1, Ordering::SeqCst);
        }
        let done = AtomicBool::new(false);
        flush_once(&done, counting, stopping);
        flush_once(&done, counting, stopping);
        assert_eq!(FLUSHES.load(Ordering::SeqCst), 1);
        assert_eq!(STOPS.load(Ordering::SeqCst), 1);
    }

    thread_local! {
        static TRACE: std::cell::RefCell<Vec<&'static str>> = const { std::cell::RefCell::new(Vec::new()) };
    }
}

#[cfg(test)]
mod news_tests {
    use plodo_core::emoji::PALETTE;

    use super::*;

    /// No input causes what a tick finds out, so Rune would not animate it by itself.
    #[test]
    fn an_alert_or_toast_from_a_tick_asks_to_be_animated() {
        let mut s = State::new();
        let choose = Intent::ChooseEmoji {
            slot: 0,
            id: PALETTE[0].id.to_string(),
        };
        plodo_core::app::apply(&mut s, choose);
        plodo_core::app::apply(&mut s, Intent::Start);
        let mut animated = Vec::new();
        for half_second in 0..24 {
            let mut tx = Tx::default();
            poll(&mut s, f64::from(half_second) / 2.0, &mut tx);
            if tx.requested().animated() {
                animated.push(s.copied().map(|c| c.0));
            }
        }
        assert_eq!(animated, [Some(plodo_core::app::Copied::SlowStart)]);
    }
}

#[cfg(test)]
mod tour_tests {
    use super::*;

    fn touring() -> State {
        let mut s = State::new();
        plodo_core::app::apply(&mut s, Intent::ShowTour);
        plodo_core::app::apply(&mut s, Intent::TourNext);
        s
    }

    /// No input causes the reveal, so Rune would show the first page whole: this is what makes it animate.
    #[test]
    fn the_reveal_asks_to_be_animated() {
        let mut s = touring();
        s.tour = s.tour.map(|t| plodo_core::app::Tour {
            revealed: false,
            ..t
        });
        let mut tx = Tx::default();
        reveal_tour(&mut s, &mut tx);
        assert!(s.tour.is_some_and(|t| t.revealed));
        assert!(tx.requested().animated());
    }

    /// The picture of the last page is the guide as "Show the tour" plays it, without the question behind it.
    #[test]
    fn the_scene_of_the_last_page_ends_the_tour() {
        let mut rt = build_app().headless_runtime(CONTENT, rune::Env::new(true, 1.0));
        // The Mac App Store build has a page less.
        let last = plodo_core::app::tour::pages(rt.state.support_link, false).len();
        let name = format!("tour-{last}");
        let (_, pose) = scenes::SCENES.iter().find(|(n, _)| *n == name).unwrap();
        pose(&mut rt.state);
        rt.frame(0.0);
        let done = plodo_core::app::strings::TOUR_DONE;
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.text.as_deref() == Some(done))
        );
    }

    #[test]
    fn closing_the_window_on_the_question_is_a_no() {
        let mut s = State::new();
        plodo_core::app::apply(
            &mut s,
            Intent::Restore(plodo_core::app::Restored::default()),
        );
        plodo_core::app::apply(&mut s, Intent::SkipTour);
        assert!(s.asking());
        on_close_request(&mut s, &mut Tx::default());
        assert_eq!((s.tour, s.share), (None, plodo_core::app::Share::No));
    }

    #[test]
    fn closing_the_window_leaves_the_tour() {
        let mut s = touring();
        let response = on_close_request(&mut s, &mut Tx::default());
        assert!(matches!(response, CloseResponse::Close));
        assert_eq!(s.tour, None);
    }
}
