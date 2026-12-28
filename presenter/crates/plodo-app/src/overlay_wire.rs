//! The wire to the celebration overlay: the overlay itself (`spec`, `attach`) and the handler that
//! carries out `AppEffect::Overlay` (`handler`, `install`).
//!
//! The handler talks to the overlay through the small trait `OverlayControl`, so that tests use a
//! recording fake or an in-process runtime, never a window.

use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use plodo_core::app::display::{self, DisplayInfo};
use plodo_core::app::{
    AppEffect, Capability, DisplayKey, Intent, OverlayCmd, OverlayReport, State,
};
use plodo_core::layout::Layout;
use plodo_core::particles::{CPU_PAINTER_CAP, DEFAULT_CAP};
use plodo_core::throttle::{Density, Sampler, Throttle, late_frames};
use plodo_ui::overlay::{Celebration, poll as fly, view};
use rune::{
    App, Display, DisplayTarget, KeyPolicy, OverlayCapabilities, OverlayHandle, OverlayInput,
    OverlayLevel, OverlayOptions, OverlayPlacement, OverlaySpec, OverlaySupport, Tx, el,
};
use rune::{FrameOutcome, time::Instant};

use crate::app::Install;
use crate::effects::{self, Group, Handler};
use crate::log;

/// Name of the overlay: its window title, and the name `--window` selects in a headless run.
pub const NAME: &str = "plodo-celebration";
/// The size, in points, the overlay state starts with, until a display tells its own.
pub const DEFAULT_SIZE: (f32, f32) = (1280.0, 720.0);

/// What the wire hears back after a show: the three capabilities, as the app model wants them.
pub type Reported = Box<dyn FnOnce(OverlayReport) + Send>;

/// What the wire does with an overlay.
pub trait OverlayControl {
    /// Shows the overlay; once its surface exists and a frame is out, calls `reported` exactly
    /// once with its capabilities (never, when the show was overtaken by a hide).
    fn show(&self, reported: Reported);
    /// Hides the overlay.
    fn hide(&self);
    /// Moves the overlay to a display.
    fn set_display(&self, target: DisplayTarget);
    /// Tells the overlay state how big its surface is, in points.
    fn set_size(&self, size: (f32, f32));
    /// Sets the cap of live particles.
    fn set_cap(&self, cap: usize);
    /// Starts a particle for the emoji `id`.
    fn spawn(&self, id: &str);
    /// Sets where the next particles come from and whether they glow at the screen edge.
    fn set_look(&self, layout: Layout, glow: bool);
    /// Sets how many reactions are drawn.
    fn set_density(&self, density: Density);
}

/// The overlay: full screen on one display, no input, no keys, above everything Rune offers,
/// and visible in screen sharing.
pub fn spec() -> OverlaySpec<Celebration> {
    spec_with_log(None)
}

/// [`spec`], recording the time of every frame it draws into `log` (the adaptive throttle reads it).
fn spec_with_log(log: Option<Arc<Mutex<FrameLog>>>) -> OverlaySpec<Celebration> {
    let spec = OverlaySpec::new(NAME, (1.0, 1.0), view)
        .options(OverlayOptions {
            placement: Some(OverlayPlacement::FullScreen),
            display: DisplayTarget::Primary,
            input: OverlayInput::None,
            keys: KeyPolicy::None,
            level: OverlayLevel::AboveOverlays,
            exclude_from_capture: false,
            ..OverlayOptions::default()
        })
        .poll(poll)
        .scenes(crate::scenes::OVERLAY_SCENES);
    let spec = survive_panics(spec);
    match log {
        Some(log) => spec.on_frame_encoded(move |ev| {
            if ev.outcome() == FrameOutcome::Drawn {
                log.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .record(ev.at(), ev.refresh_hz());
            }
        }),
        None => spec,
    }
}

/// A panic in the overlay must neither end the app nor put Rune's "Reload" screen over the slides: what is in flight is
/// dropped, nothing is drawn in that frame, and the next reaction is drawn again. A panic that comes straight back leaves
/// the overlay empty. (The app's own panic hook does not reach overlays.)
fn survive_panics(mut spec: OverlaySpec<Celebration>) -> OverlaySpec<Celebration> {
    spec.runtime.recover_panics = true;
    spec.runtime.panic_fallback = Some(Rc::new(|_, _, _| el()));
    spec.runtime.on_panic = Some(Rc::new(|c: &mut Celebration, report, tx: &mut Tx| {
        log::error(&format!(
            "recovered a panic in the overlay: {}",
            report.message()
        ));
        c.clear();
        if !report.is_repeat() {
            tx.recover_panic();
        }
    }));
    spec
}

/// Times of the frames the overlay drew lately, for the adaptive throttle.
struct FrameLog {
    t0: Instant,
    frames_ms: Vec<f64>,
    /// Time of the last drawn frame, kept when the list is pruned.
    last_ms: Option<f64>,
    refresh_hz: f64,
}

impl FrameLog {
    fn new() -> Self {
        Self {
            t0: Instant::now(),
            frames_ms: Vec::new(),
            last_ms: None,
            refresh_hz: 60.0,
        }
    }

    fn record(&mut self, at: Instant, refresh_hz: Option<f64>) {
        let ms = at.saturating_duration_since(self.t0).as_secs_f64() * 1000.0;
        self.frames_ms.push(ms);
        self.last_ms = Some(ms);
        if let Some(hz) = refresh_hz.filter(|h| h.is_finite() && *h > 1.0) {
            self.refresh_hz = hz;
        }
        // Keep about two seconds: the throttle looks at the last one.
        let keep_from = ms - 2000.0;
        if self.frames_ms.first().is_some_and(|f| *f < keep_from) {
            self.frames_ms.retain(|f| *f >= keep_from);
        }
    }

    /// Seconds since the last drawn frame, or since the log was made when none was drawn yet.
    fn idle_s(&self) -> f64 {
        let now = self.t0.elapsed().as_secs_f64() * 1000.0;
        let last = self.last_ms.unwrap_or(0.0);
        ((now - last) / 1000.0).max(0.0)
    }

    /// Frames drawn in the last second and how many of them were late, then forgets the older ones.
    fn last_second(&mut self) -> (u32, u32) {
        let now = self.t0.elapsed().as_secs_f64() * 1000.0;
        self.frames_ms.retain(|f| now - *f <= 1000.0);
        (
            self.frames_ms.len() as u32,
            late_frames(&self.frames_ms, self.refresh_hz),
        )
    }
}

/// Runs `tick` after every `pause`, for ever. A tick that panics is skipped: this thread must not end, or the idle
/// overlay stays up and the limit on reactions stands still.
fn every(pause: std::time::Duration, mut tick: impl FnMut()) -> ! {
    loop {
        std::thread::sleep(pause);
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut tick));
    }
}

/// Once a second: reads the frames of the last second, feeds the throttle and gives its limit to the sampler. The
/// overlay cannot cap its frame rate, so under load fewer reactions are picked for the screen (P3).
fn start_throttle(handle: OverlayHandle<Celebration>, log: Arc<Mutex<FrameLog>>) {
    std::thread::Builder::new()
        .name("overlay-throttle".into())
        .spawn(move || {
            let mut throttle = Throttle::new(60, DEFAULT_CAP);
            // The frames of the launch are uneven: start as after a pause.
            throttle.observe(0, 0);
            every(std::time::Duration::from_secs(1), move || {
                let (frames, late) = log
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .last_second();
                // Nothing drawn for a while: hide the window; the next spawn shows it again.
                if log
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .idle_s()
                    > IDLE_HIDE_S
                    && !AUTO_HIDDEN.swap(true, Ordering::Relaxed)
                {
                    handle.hide();
                }
                let before = throttle.limit();
                let limit = throttle.observe(frames, late);
                if limit != before {
                    sampler().set_limit(limit);
                }
            });
        })
        .ok();
}

/// Set while the overlay window is hidden only because nothing has flown for a while (it comes back with the next
/// spawn). A hidden full-screen overlay holds about 20 MB less than a shown, idle one (measured, P3).
static AUTO_HIDDEN: AtomicBool = AtomicBool::new(false);

/// Which reactions are drawn. The throttle thread moves its limit; `spawn` asks it before anything reaches the overlay's
/// thread, so that a flood costs nothing there.
static SAMPLER: LazyLock<Mutex<Sampler>> = LazyLock::new(|| Mutex::new(Sampler::new(DEFAULT_CAP)));
static SAMPLER_T0: LazyLock<Instant> = LazyLock::new(Instant::now);

fn sampler() -> MutexGuard<'static, Sampler> {
    SAMPLER
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Seconds without a drawn frame after which the idle overlay is hidden.
const IDLE_HIDE_S: f64 = 3.0;

/// Where `attach` keeps the handle, so that the handler finds it.
struct Slot(Mutex<Option<OverlayHandle<Celebration>>>);

impl Slot {
    fn lock(&self) -> MutexGuard<'_, Option<OverlayHandle<Celebration>>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

static SLOT: Slot = Slot(Mutex::new(None));

/// True when the arguments ask Rune for a headless tooling run.
fn tooling_run() -> bool {
    const FLAGS: [&str; 7] = [
        "--window",
        "--trace",
        "--strip",
        "--snap",
        "--desktop",
        "--script",
        "--video",
    ];
    std::env::args().any(|a| FLAGS.contains(&a.as_str()))
}

/// The frame rate of a tooling run, from its `--fps` (Rune's default is 60). None for a live run.
fn tooling_fps() -> Option<f64> {
    static FPS: OnceLock<Option<f64>> = OnceLock::new();
    *FPS.get_or_init(|| {
        let args: Vec<String> = std::env::args().collect();
        tooling_run().then(|| fps_of(&args))
    })
}

/// `--fps N` of the arguments: a positive, finite N, else 60.
fn fps_of(args: &[String]) -> f64 {
    args.windows(2)
        .find(|w| w[0] == "--fps")
        .and_then(|w| w[1].parse::<f64>().ok())
        .filter(|f| f.is_finite() && *f > 0.0)
        .unwrap_or(60.0)
}

/// The overlay's time at frame `frame_id` (1 for the first frame) of a run at `fps`: frame k is
/// at k / fps, as the `t` of a trace line is.
fn virtual_t(frame_id: u64, fps: f64) -> f64 {
    frame_id.saturating_sub(1) as f64 / fps
}

/// Rune's poll hook of the overlay. In a tooling run the clock Rune hands the overlay follows the
/// wall time of the process (a trace of the same scene then differs from run to run), so the
/// time comes from the frame number and `--fps`, the virtual clock of the trace. Live, it is
/// Rune's clock.
fn poll(c: &mut Celebration, t: f64, tx: &mut Tx) -> bool {
    let t = tooling_fps().map_or(t, |fps| virtual_t(tx.frame_id(), fps));
    fly(c, t, tx)
}

/// The seed of the random source: fixed in a tooling run (a trace must repeat), else the clock.
fn seed() -> u64 {
    if tooling_run() {
        return 1;
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(1, |d| d.as_nanos() as u64)
}

/// Adds the overlay to the app and keeps its handle for the handler. A second call adds nothing.
/// `build_app()` does not call this; `run()` does.
pub fn attach(app: &mut App<State>) {
    let mut held = SLOT.lock();
    if held.is_some() {
        return;
    }
    let log = Arc::new(Mutex::new(FrameLog::new()));
    let handle = app.overlay(
        spec_with_log(Some(Arc::clone(&log))),
        Celebration::new(DEFAULT_SIZE, seed()),
    );
    start_throttle(handle.clone(), log);
    *held = Some(handle);
}

#[cfg(test)]
fn attach_into(app: &mut App<State>, slot: &Slot, seed: u64) {
    let mut held = slot.lock();
    if held.is_some() {
        return;
    }
    *held = Some(app.overlay(spec(), Celebration::new(DEFAULT_SIZE, seed)));
}

// ---- the real overlay -------------------------------------------------------------------------

/// `OverlayControl` over the handle `attach` stored. A command before `attach` is logged once and
/// dropped.
struct Live {
    slot: &'static Slot,
}

static WARNED: AtomicBool = AtomicBool::new(false);

impl Live {
    fn with(&self, f: impl FnOnce(&OverlayHandle<Celebration>)) {
        let handle = self.slot.lock().clone();
        match handle {
            Some(h) => f(&h),
            None => {
                if !WARNED.swap(true, Ordering::Relaxed) {
                    log::warn("overlay command before the overlay was attached: dropped");
                }
            }
        }
    }
}

impl OverlayControl for Live {
    fn show(&self, reported: Reported) {
        AUTO_HIDDEN.store(false, Ordering::Relaxed);
        self.with(|h| {
            h.show();
            let again = h.clone();
            h.after_presented(move |_, outcome, _| {
                if !outcome.is_presented() {
                    return;
                }
                // The surface exists now: before it does, every capability reads `Unknown`.
                reported(report_of(&again.capabilities()));
            });
        });
    }
    fn hide(&self) {
        AUTO_HIDDEN.store(false, Ordering::Relaxed);
        self.with(OverlayHandle::hide);
    }
    fn set_display(&self, target: DisplayTarget) {
        self.with(|h| h.set_display(target));
    }
    fn set_size(&self, size: (f32, f32)) {
        self.with(|h| h.update(move |c, _| c.set_size(size)));
    }
    fn set_cap(&self, cap: usize) {
        self.with(|h| h.update(move |c, _| c.set_cap(cap)));
    }
    fn set_look(&self, layout: Layout, glow: bool) {
        self.with(|h| h.update(move |c, _| c.set_look(layout, glow)));
    }
    fn set_density(&self, density: Density) {
        sampler().set_density(density);
    }
    fn spawn(&self, id: &str) {
        if !sampler().take(SAMPLER_T0.elapsed().as_secs_f64(), id) {
            return;
        }
        let id = id.to_owned();
        self.with(|h| {
            if AUTO_HIDDEN.swap(false, Ordering::Relaxed) {
                h.show();
            }
            h.update(move |c, tx| {
                c.spawn(&id, tx);
            });
        });
    }
}

/// The cap for the painter in use. OPEN: Rune offers no way to ask an overlay whether it draws on
/// the CPU (`surface_description` is free text, meant for logs), so nothing calls this with
/// `Some(true)` yet and every overlay keeps the GPU cap.
pub fn cap_for(cpu_painter: Option<bool>) -> usize {
    if cpu_painter == Some(true) {
        CPU_PAINTER_CAP
    } else {
        DEFAULT_CAP
    }
}

/// The app model's view of what Rune reports.
///
/// `Unknown` (no surface yet) counts as failed: the overlay is not shown on a guess.
pub fn report_of(caps: &OverlayCapabilities) -> OverlayReport {
    let one = |s: OverlaySupport| match s {
        OverlaySupport::Supported | OverlaySupport::Requested => Capability::Supported,
        OverlaySupport::Unsupported => Capability::Unsupported,
        _ => Capability::Failed,
    };
    OverlayReport {
        click_through: one(caps.click_through),
        always_on_top: one(caps.always_on_top),
        placement: one(caps.placement),
    }
}

// ---- the handler ------------------------------------------------------------------------------

/// What the handler needs besides the overlay.
pub struct Env {
    /// Rune's displays (UI thread only; the real one is `rune::displays`).
    pub displays: Box<dyn Fn() -> Vec<Display>>,
    /// Takes a report to the app model: the real one brings it to the UI thread and dispatches
    /// `Intent::OverlayReported`.
    pub report: Arc<dyn Fn(OverlayReport) + Send + Sync>,
}

/// The model's display list from Rune's (the same conversion as the app's).
fn infos(displays: &[Display]) -> Vec<DisplayInfo> {
    displays
        .iter()
        .map(|d| DisplayInfo {
            name: d.name.clone().unwrap_or_default(),
            title: None,
            position: d.position,
            size: d.size,
            scale: d.scale,
            primary: d.primary,
        })
        .collect()
}

/// The display a key stands for; a display that is gone means the primary one.
pub fn find_display<'a>(key: Option<&DisplayKey>, displays: &'a [Display]) -> Option<&'a Display> {
    let list = infos(displays);
    let index = key
        .and_then(|k| display::resolve(k, &list))
        .or_else(|| display::primary_index(&list))?;
    displays.get(index)
}

/// Points of a display's surface: its physical size over its scale.
// OPEN: Display.size is physical pixels (plan 4.4); on macOS Rune may report points, then this
// shrinks the surface by the scale. Not checkable on this box.
fn points(d: &Display) -> (f32, f32) {
    let scale = if d.scale.is_finite() && d.scale > 0.0 {
        d.scale
    } else {
        1.0
    };
    (
        (f64::from(d.size.0) / scale) as f32,
        (f64::from(d.size.1) / scale) as f32,
    )
}

fn move_to(key: Option<&DisplayKey>, ctl: &dyn OverlayControl, env: &Env) {
    let all = (env.displays)();
    match find_display(key, &all) {
        Some(d) => {
            ctl.set_display(
                d.id.clone()
                    .map_or(DisplayTarget::Primary, DisplayTarget::Id),
            );
            ctl.set_size(points(d));
        }
        None => ctl.set_display(DisplayTarget::Primary),
    }
}

/// Carries out one overlay command.
pub fn carry_out(cmd: &OverlayCmd, state: &State, ctl: &dyn OverlayControl, env: &Env) {
    match cmd {
        OverlayCmd::Show => {
            // The overlay appears on the chosen display, at that display's size, looking as it was set.
            ctl.set_look(state.layout, state.glow);
            ctl.set_density(state.density);
            move_to(state.chosen_display(), ctl, env);
            let report = Arc::clone(&env.report);
            ctl.show(Box::new(move |r| report(r)));
        }
        OverlayCmd::Hide => ctl.hide(),
        OverlayCmd::Spawn(id) => ctl.spawn(id),
        OverlayCmd::MoveTo(key) => move_to(Some(key), ctl, env),
        OverlayCmd::Look { layout, glow } => ctl.set_look(*layout, *glow),
        OverlayCmd::Density(d) => ctl.set_density(*d),
    }
}

/// The handler of `Group::Overlay` for an overlay and its environment.
pub fn handler(ctl: Rc<dyn OverlayControl>, env: Env) -> Handler {
    Box::new(move |effect, state, _| {
        if let AppEffect::Overlay(cmd) = effect {
            carry_out(cmd, state, ctl.as_ref(), &env);
        }
    })
}

/// Registers the handler. A tooling run (`--window plodo-celebration --trace`, `--strip`) gets the
/// same handler as a real one: it reads no files and opens no network, so nothing differs except
/// the fixed seed `attach` takes.
pub fn install(ctx: &Install) {
    let app = ctx.app.clone();
    // The registry is thread-local: register on the UI thread (the way persist does).
    ctx.app.update(move |_, _| {
        let report_app = app.clone();
        let env = Env {
            displays: Box::new(rune::displays),
            report: Arc::new(move |r| {
                report_app.update(move |s, tx| {
                    effects::dispatch(s, Intent::OverlayReported(r), tx);
                });
            }),
        };
        effects::register(Group::Overlay, handler(Rc::new(Live { slot: &SLOT }), env));
    });
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use plodo_core::app::OverlayStatus;
    use plodo_core::emoji::PALETTE;
    use rune::DisplayId;

    use super::*;
    use crate::app::build_app;

    #[test]
    fn the_throttle_thread_outlives_a_panicking_tick() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut n = 0;
            every(std::time::Duration::from_millis(1), move || {
                n += 1;
                let _ = tx.send(n);
                assert!(n != 1, "boom in a tick");
            });
        });
        let wait = std::time::Duration::from_secs(5);
        assert_eq!(rx.recv_timeout(wait), Ok(1));
        assert_eq!(rx.recv_timeout(wait), Ok(2));
    }

    #[test]
    fn tooling_time_is_the_frame_over_the_fps() {
        let args = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(fps_of(&args(&["plodo", "--trace", "t"])), 60.0);
        assert_eq!(fps_of(&args(&["plodo", "--fps", "10"])), 10.0);
        for bad in ["0", "-5", "x", "inf"] {
            assert_eq!(fps_of(&args(&["plodo", "--fps", bad])), 60.0, "{bad}");
        }
        assert_eq!(virtual_t(0, 10.0), 0.0);
        assert_eq!(virtual_t(1, 10.0), 0.0);
        assert!((virtual_t(7, 10.0) - 0.6).abs() < 1e-12);
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Call {
        Show,
        Hide,
        Display(DisplayTarget),
        Size((f32, f32)),
        Spawn(String),
        Look(Layout, bool),
    }

    /// Records every call; a show reports the caps it was given at once.
    struct Fake {
        calls: RefCell<Vec<Call>>,
        densities: RefCell<Vec<Density>>,
        caps: OverlayCapabilities,
    }

    impl Fake {
        fn new(caps: OverlayCapabilities) -> Rc<Self> {
            Rc::new(Self {
                calls: RefCell::default(),
                densities: RefCell::default(),
                caps,
            })
        }
        fn calls(&self) -> Vec<Call> {
            self.calls.borrow().clone()
        }
    }

    impl OverlayControl for Fake {
        fn show(&self, reported: Reported) {
            self.calls.borrow_mut().push(Call::Show);
            reported(report_of(&self.caps));
        }
        fn hide(&self) {
            self.calls.borrow_mut().push(Call::Hide);
        }
        fn set_display(&self, t: DisplayTarget) {
            self.calls.borrow_mut().push(Call::Display(t));
        }
        fn set_size(&self, s: (f32, f32)) {
            self.calls.borrow_mut().push(Call::Size(s));
        }
        fn set_cap(&self, _: usize) {}
        fn spawn(&self, id: &str) {
            self.calls.borrow_mut().push(Call::Spawn(id.to_owned()));
        }
        fn set_density(&self, d: Density) {
            self.densities.borrow_mut().push(d);
        }
        fn set_look(&self, layout: Layout, glow: bool) {
            self.calls.borrow_mut().push(Call::Look(layout, glow));
        }
    }

    fn good() -> OverlayCapabilities {
        OverlayCapabilities::placed(
            OverlaySupport::Unsupported,
            OverlaySupport::Unsupported,
            OverlaySupport::Unsupported,
        )
    }

    fn display(raw: u64, name: &str, x: i32, primary: bool, scale: f64) -> Display {
        Display {
            id: Some(DisplayId::from_raw(raw)),
            name: Some(name.into()),
            position: (x, 0),
            size: (1920, 1080),
            scale,
            primary,
        }
    }

    struct Rig {
        fake: Rc<Fake>,
        reports: Arc<Mutex<Vec<OverlayReport>>>,
        displays: Rc<RefCell<Vec<Display>>>,
        state: State,
    }

    /// The fake behind the real handler, registered on this test's own thread.
    fn rig(caps: OverlayCapabilities) -> Rig {
        let fake = Fake::new(caps);
        let reports: Arc<Mutex<Vec<OverlayReport>>> = Arc::default();
        let displays = Rc::new(RefCell::new(vec![
            display(1, "A", 0, true, 1.0),
            display(2, "B", 1920, false, 2.0),
        ]));
        let (sink, shown) = (reports.clone(), displays.clone());
        let env = Env {
            displays: Box::new(move || shown.borrow().clone()),
            report: Arc::new(move |r| sink.lock().unwrap().push(r)),
        };
        effects::register(Group::Overlay, handler(fake.clone(), env));
        let mut state = State::new();
        let list = infos(&displays.borrow());
        effects::dispatch(
            &mut state,
            Intent::DisplaysChanged(list),
            &mut Tx::default(),
        );
        Rig {
            fake,
            reports,
            displays,
            state,
        }
    }

    impl Rig {
        fn send(&mut self, intent: Intent) {
            effects::dispatch(&mut self.state, intent, &mut Tx::default());
        }
        fn key(&self, i: usize) -> DisplayKey {
            infos(&self.displays.borrow())[i].key()
        }
        /// Brings the reports the fake produced back to the model, as the real sink does.
        fn deliver(&mut self) {
            let all: Vec<_> = self.reports.lock().unwrap().drain(..).collect();
            for r in all {
                self.send(Intent::OverlayReported(r));
            }
        }
    }

    #[test]
    fn overlay_wire_look_reaches_the_overlay_and_a_show_applies_the_current_look() {
        let r = rig(good());
        let env = Env {
            displays: Box::new(Vec::new),
            report: Arc::new(|_| {}),
        };
        let mut st = State::new();
        let ctl = r.fake.clone();
        carry_out(
            &OverlayCmd::Look {
                layout: Layout::FullWidth,
                glow: true,
            },
            &st,
            ctl.as_ref(),
            &env,
        );
        let looks = |r: &Rig| -> Vec<Call> {
            r.fake
                .calls()
                .into_iter()
                .filter(|c| matches!(c, Call::Look(..)))
                .collect()
        };
        assert_eq!(looks(&r), [Call::Look(Layout::FullWidth, true)]);
        // The overlay may have been created after the setting was made: a show sends the look again.
        st.layout = Layout::AllSides;
        st.glow = true;
        carry_out(&OverlayCmd::Show, &st, ctl.as_ref(), &env);
        assert_eq!(
            looks(&r),
            [
                Call::Look(Layout::FullWidth, true),
                Call::Look(Layout::AllSides, true)
            ]
        );
    }

    #[test]
    fn overlay_wire_a_show_applies_the_saved_number_of_reactions() {
        let r = rig(good());
        let env = Env {
            displays: Box::new(Vec::new),
            report: Arc::new(|_| {}),
        };
        let mut st = State::new();
        st.density = Density::Calm;
        carry_out(&OverlayCmd::Show, &st, r.fake.as_ref(), &env);
        carry_out(
            &OverlayCmd::Density(Density::Lively),
            &st,
            r.fake.as_ref(),
            &env,
        );
        assert_eq!(*r.fake.densities.borrow(), [Density::Calm, Density::Lively]);
    }

    #[test]
    fn overlay_wire_each_command_reaches_the_overlay() {
        let r = rig(good());
        let id = PALETTE[0].id.to_string();
        let env = Env {
            displays: Box::new(Vec::new),
            report: Arc::new(|_| {}),
        };
        let st = State::new();
        let ctl = r.fake.clone();
        carry_out(&OverlayCmd::Spawn(id.clone()), &st, ctl.as_ref(), &env);
        carry_out(&OverlayCmd::Hide, &st, ctl.as_ref(), &env);
        carry_out(&OverlayCmd::Show, &st, ctl.as_ref(), &env);
        carry_out(&OverlayCmd::MoveTo(r.key(1)), &st, ctl.as_ref(), &env);
        let calls = r.fake.calls();
        assert!(calls.contains(&Call::Spawn(id)));
        assert!(calls.contains(&Call::Hide));
        assert!(calls.contains(&Call::Show));
        assert!(calls.contains(&Call::Display(DisplayTarget::Primary)));
    }

    #[test]
    fn overlay_wire_show_reports_exactly_once_on_the_chosen_display() {
        let mut r = rig(good());
        let b = r.key(1);
        r.send(Intent::ChooseDisplay(b));
        r.send(Intent::SetCelebrate(true));
        let calls = r.fake.calls();
        assert_eq!(calls.iter().filter(|c| **c == Call::Show).count(), 1);
        assert_eq!(r.reports.lock().unwrap().len(), 1);
        let id2 = DisplayTarget::Id(DisplayId::from_raw(2));
        assert!(calls.contains(&Call::Display(id2)), "{calls:?}");
        // display B: 1920x1080 physical at scale 2 is 960x540 points
        assert!(calls.contains(&Call::Size((960.0, 540.0))));
        r.deliver();
        assert_eq!(r.state.overlay_status, OverlayStatus::Ok);
        assert_eq!(
            r.fake.calls().iter().filter(|c| **c == Call::Hide).count(),
            0
        );
    }

    #[test]
    fn overlay_wire_degraded_report_makes_the_model_hide() {
        let mut caps = good();
        caps.click_through = OverlaySupport::Unsupported;
        let mut r = rig(caps);
        r.send(Intent::SetCelebrate(true));
        assert!(!r.fake.calls().contains(&Call::Hide));
        r.deliver();
        assert!(r.fake.calls().contains(&Call::Hide));
        assert_ne!(r.state.overlay_status, OverlayStatus::Ok);
    }

    #[test]
    fn overlay_wire_capabilities_map_to_the_report() {
        assert_eq!(report_of(&good()), OverlayReport::ALL_SUPPORTED);
        let unknown = report_of(&OverlayCapabilities::default());
        assert_eq!(unknown.placement, Capability::Failed);
        let mut c = good();
        c.always_on_top = OverlaySupport::Unsupported;
        assert_eq!(report_of(&c).always_on_top, Capability::Unsupported);
        c.always_on_top = OverlaySupport::Requested;
        assert_eq!(report_of(&c).always_on_top, Capability::Supported);
    }

    #[test]
    fn overlay_wire_removed_display_moves_to_the_primary_one() {
        let mut r = rig(good());
        let b = r.key(1);
        r.send(Intent::ChooseDisplay(b));
        r.fake.calls.borrow_mut().clear();
        // B is unplugged: app.rs sends the new list, the model answers with MoveTo(primary)
        r.displays.borrow_mut().truncate(1);
        let list = infos(&r.displays.borrow());
        r.send(Intent::DisplaysChanged(list));
        let calls = r.fake.calls();
        let id1 = DisplayTarget::Id(DisplayId::from_raw(1));
        assert!(calls.contains(&Call::Display(id1)), "{calls:?}");
        // a key that stands for nothing at all also lands on the primary one
        let gone = DisplayKey {
            name: "Z".into(),
            position: (9, 9),
            size: (1, 1),
        };
        let all = r.displays.borrow().clone();
        assert_eq!(
            find_display(Some(&gone), &all).map(|d| d.primary),
            Some(true)
        );
        assert!(find_display(None, &[]).is_none());
    }

    /// The saved screen, layout and glow reach the overlay at start, whether the screens are listed before or after the restore.
    #[test]
    fn overlay_wire_restore_ends_on_the_saved_screen_with_the_saved_look() {
        for screens_first in [false, true] {
            let mut r = rig(good());
            r.state = State::new();
            r.fake.calls.borrow_mut().clear();
            let list = infos(&r.displays.borrow());
            let restore = Intent::Restore(plodo_core::app::Restored {
                session_lost: None,
                recap: None,
                tour_seen: true,
                share: plodo_core::app::Share::No,
                install: None,
                new_installation: false,
                unreadable: false,
                celebrate: true,
                pinned: false,
                layout: Layout::AllSides,
                glow: true,
                density: Default::default(),
                display: Some(r.key(1)),
                session: None,
                talk: None,
                now: 0,
                t: f64::NAN,
            });
            if screens_first {
                r.send(Intent::DisplaysChanged(list));
                r.send(restore);
            } else {
                r.send(restore);
                r.send(Intent::DisplaysChanged(list));
            }
            let calls = r.fake.calls();
            let last = |f: fn(&Call) -> bool| calls.iter().rfind(|c| f(c)).cloned();
            assert!(calls.contains(&Call::Show), "{calls:?}");
            assert_eq!(
                last(|c| matches!(c, Call::Display(_))),
                Some(Call::Display(DisplayTarget::Id(DisplayId::from_raw(2)))),
                "screens first: {screens_first}, {calls:?}"
            );
            assert_eq!(
                last(|c| matches!(c, Call::Look(..))),
                Some(Call::Look(Layout::AllSides, true))
            );
        }
    }

    #[test]
    fn overlay_wire_command_before_attach_does_not_panic() {
        static EMPTY: Slot = Slot(Mutex::new(None));
        let env = Env {
            displays: Box::new(Vec::new),
            report: Arc::new(|_| {}),
        };
        effects::register(Group::Overlay, handler(Rc::new(Live { slot: &EMPTY }), env));
        let mut s = State::new();
        let mut tx = Tx::default();
        let key = DisplayKey {
            name: "A".into(),
            position: (0, 0),
            size: (1, 1),
        };
        for intent in [
            Intent::SetCelebrate(true),
            Intent::SetCelebrate(false),
            Intent::ChooseDisplay(key),
        ] {
            effects::dispatch(&mut s, intent, &mut tx);
        }
        let live = Live { slot: &EMPTY };
        live.spawn("x");
        live.set_cap(1);
        live.set_size((1.0, 1.0));
        live.show(Box::new(|_| panic!("no overlay, no report")));
    }

    #[test]
    fn overlay_wire_attach_twice_adds_one_overlay() {
        static LOCAL: Slot = Slot(Mutex::new(None));
        let mut app = build_app();
        assert_eq!(app.overlays.len(), 0);
        attach_into(&mut app, &LOCAL, 3);
        attach_into(&mut app, &LOCAL, 4);
        assert_eq!(app.overlays.len(), 1);
        assert!(LOCAL.lock().is_some());
    }

    #[test]
    fn overlay_wire_spec_is_click_through_and_topmost() {
        let spec = spec();
        let o = &spec.options;
        assert_eq!(o.input, OverlayInput::None);
        assert_eq!(o.keys, KeyPolicy::None);
        assert_eq!(o.level, OverlayLevel::AboveOverlays);
        assert_eq!(o.placement, Some(OverlayPlacement::FullScreen));
        assert!(!o.exclude_from_capture);
        assert_eq!(spec.name, NAME);
    }

    #[test]
    fn a_panic_in_the_overlay_leaves_it_empty_and_usable() {
        use std::sync::atomic::AtomicBool;

        use rune::{App, AppSpec, Env};

        static BROKEN: AtomicBool = AtomicBool::new(false);
        fn flaky(c: &Celebration, cx: &mut rune::Cx<Celebration>) -> rune::El {
            assert!(!BROKEN.swap(false, Ordering::SeqCst), "boom");
            view(c, cx)
        }
        let size = (400.0, 300.0);
        let app = AppSpec::new(
            "overlay-panic",
            size,
            || Celebration::new((400.0, 300.0), 7),
            flaky,
        );
        let mut rt = App::new(app).headless_runtime(size, Env::new(true, 1.0));
        rt.configure(spec().runtime);
        rt.frame(0.0);
        BROKEN.store(true, Ordering::SeqCst);
        rt.update(|c, tx| {
            c.spawn(PALETTE[0].id, tx);
        });
        rt.frame(0.1);
        rt.frame(0.1);
        rt.update(|c, tx| {
            assert_eq!(c.len(), 0, "what was in flight is dropped");
            assert!(c.spawn(PALETTE[0].id, tx));
        });
        rt.frame(0.1);
        rt.update(|c, _| assert_eq!(c.len(), 1));
        assert!(!BROKEN.load(Ordering::SeqCst), "the view did panic");
    }
}
