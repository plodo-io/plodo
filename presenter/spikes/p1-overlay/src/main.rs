//! P1 spike: a control window plus one transparent, click-through, topmost, full-screen overlay.

#![forbid(unsafe_code)]

use std::io::Write;

use rune::tok::{self, radius, space, type_};
use rune::{
    App, AppHandle, AppSpec, Color, Cx, Display, DisplayEvent, DisplayTarget, El, KeyPolicy,
    OverlayCapabilities, OverlayHandle, OverlayInput, OverlayLevel, OverlayOptions,
    OverlayPlacement, OverlaySpec, Tx, col, el, row, text,
};

const REPORT: &str = "p1-report.txt";
const SQUARE: f32 = 72.0;

/// Print a line and append it to `p1-report.txt` in the current folder.
fn log(line: &str) {
    eprintln!("{line}");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(REPORT)
    {
        let _ = writeln!(f, "{line}");
    }
}

fn describe(d: &Display, i: usize) -> String {
    format!(
        "display {i}: name={:?} position={:?} size={:?} scale={} primary={}",
        d.name, d.position, d.size, d.scale, d.primary
    )
}

fn arg_value(flag: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == flag)
        .and_then(|i| args.get(i + 1).cloned())
}

fn has_flag(flag: &str) -> bool {
    std::env::args().any(|a| a == flag)
}

// ---- overlay: six fixed squares on a fully transparent background --------------------------

#[derive(Default)]
struct Squares;

fn square(letter: &'static str, c: Color) -> El {
    el().key(letter)
        .size(SQUARE, SQUARE)
        .radius(8.0)
        .fill(c)
        .center()
        .child(text(letter).font(type_::TITLE).color(Color {
            r: 1.0,
            g: 1.0,
            b: 1.0,
            a: 1.0,
        }))
}

fn overlay_view(_: &Squares, _: &mut Cx<Squares>) -> El {
    let c = |r: f32, g: f32, b: f32| Color { r, g, b, a: 1.0 };
    let m = 24.0;
    // No fill on the root: the background stays fully transparent.
    el().key("overlay-root")
        .w_full()
        .h_full()
        .child(square("A", c(0.9, 0.2, 0.2)).pin(Some(m), Some(m), None, None))
        .child(square("B", c(0.2, 0.7, 0.3)).pin(None, Some(m), Some(m), None))
        .child(square("C", c(0.2, 0.4, 0.9)).pin(Some(m), None, None, Some(m)))
        .child(square("D", c(0.9, 0.7, 0.1)).pin(None, None, Some(m), Some(m)))
        .child(
            col()
                .key("centre")
                .w_full()
                .h_full()
                .center()
                .child(square("E", c(0.7, 0.2, 0.8))),
        )
        .child(square("F", c(0.1, 0.7, 0.8)).pin_frac(Some(0.2), Some(0.3), None, None))
}

fn overlay_spec() -> OverlaySpec<Squares> {
    OverlaySpec::new("plodo-p1-overlay", (1.0, 1.0), overlay_view).options(OverlayOptions {
        placement: Some(OverlayPlacement::FullScreen),
        display: DisplayTarget::Primary,
        input: OverlayInput::None,
        keys: KeyPolicy::None,
        level: OverlayLevel::AboveOverlays,
        exclude_from_capture: false,
        ..OverlayOptions::default()
    })
}

// ---- control window --------------------------------------------------------------------------

struct Control {
    displays: Vec<Display>,
    chosen: usize,
    shown: bool,
    overlay: Option<OverlayHandle<Squares>>,
    last: String,
}

fn init() -> Control {
    let displays = rune::displays();
    let chosen = arg_value("--display")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let chosen = if chosen < displays.len() { chosen } else { 0 };
    Control {
        displays,
        chosen,
        shown: false,
        overlay: None,
        last: String::new(),
    }
}

impl Control {
    fn target(&self) -> DisplayTarget {
        match self.displays.get(self.chosen).and_then(|d| d.id.clone()) {
            Some(id) => DisplayTarget::Id(id),
            None => DisplayTarget::Primary,
        }
    }

    fn report(&mut self, why: &str) {
        let mut lines = vec![format!(
            "--- {why} | os={} arch={}",
            std::env::consts::OS,
            std::env::consts::ARCH
        )];
        for (i, d) in self.displays.iter().enumerate() {
            lines.push(describe(d, i));
        }
        lines.push(format!("chosen display: {}", self.chosen));
        match &self.overlay {
            Some(o) => {
                lines.push(format!(
                    "overlay: shown={} availability={:?} failure={:?}",
                    self.shown,
                    o.availability(),
                    o.failure()
                ));
                lines.push(format!(
                    "overlay surface: {:?} window_number={:?}",
                    o.surface_description(),
                    o.window_number()
                ));
                lines.extend(capability_lines(&o.capabilities()));
            }
            None => lines.push("overlay: not created".into()),
        }
        for l in &lines {
            log(l);
        }
        self.last = format!(
            "{why}: {} display(s), chosen {}",
            self.displays.len(),
            self.chosen
        );
    }

    fn apply_display(&mut self) {
        let target = self.target();
        if let Some(o) = &self.overlay {
            o.set_display(target);
        }
    }
}

fn capability_lines(c: &OverlayCapabilities) -> Vec<String> {
    vec![
        format!("capability capture_exclusion = {:?}", c.capture_exclusion),
        format!("capability nonactivating_keys = {:?}", c.nonactivating_keys),
        format!("capability global_pointer = {:?}", c.global_pointer),
        format!("capability placement = {:?}", c.placement),
        format!("capability always_on_top = {:?}", c.always_on_top),
        format!("capability click_through = {:?}", c.click_through),
        format!("capability idle_inhibit = {:?}", c.idle_inhibit),
        format!("capability shortcuts_inhibit = {:?}", c.shortcuts_inhibit),
        format!("capability outside = {:?}", c.outside),
    ]
}

fn button(
    key: &'static str,
    label: &'static str,
    f: impl Fn(&mut Control, &mut Tx) + 'static,
) -> El {
    let t = tok::theme(true);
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

fn view(s: &Control, _: &mut Cx<Control>) -> El {
    let t = tok::theme(true);
    let mut list = col().key("displays").gap(space::S1);
    for (i, d) in s.displays.iter().enumerate() {
        let mark = if i == s.chosen { "(*)" } else { "( )" };
        let label = format!(
            "{mark} {i}: {} {}x{} @{} {}",
            d.name.clone().unwrap_or_else(|| "?".into()),
            d.size.0,
            d.size.1,
            d.scale,
            if d.primary { "primary" } else { "" }
        );
        let key: &'static str = Box::leak(format!("display-{i}").into_boxed_str());
        list = list.child(
            row()
                .key(key)
                .role("button")
                .label(label.clone())
                .h(26.0)
                .px(space::S2)
                .radius(radius::MD)
                .fill(t.card)
                .on_press(move |s: &mut Control, _: &mut Tx| {
                    s.chosen = i;
                    s.apply_display();
                    s.report("display chosen");
                })
                .child(text(label).font(type_::LABEL).color(t.text)),
        );
    }
    col()
        .key("window")
        .w_full()
        .h_full()
        .fill(t.bg)
        .padding(space::S3)
        .gap(space::S3)
        .child(text("P1 overlay spike").font(type_::TITLE).color(t.text))
        .child(
            row()
                .gap(space::S2)
                .child(button("show", "Show overlay", |s, _| {
                    if let Some(o) = &s.overlay {
                        o.show();
                    }
                    s.shown = true;
                    s.report("show");
                }))
                .child(button("hide", "Hide overlay", |s, _| {
                    if let Some(o) = &s.overlay {
                        o.hide();
                    }
                    s.shown = false;
                    s.report("hide");
                }))
                .child(button("caps", "Log capabilities", |s, _| {
                    s.report("capabilities")
                })),
        )
        .child(
            text("Display (re-read on change):")
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
        .child(list)
        .child(
            text("Re-assert topmost (P1.7, in order):")
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
        .child(
            row()
                .gap(space::S2)
                .child(button("reassert-1", "1 hide then show", |s, _| {
                    if let Some(o) = &s.overlay {
                        let again = o.clone();
                        o.after_hidden(move |_, _| again.show());
                        o.hide();
                    }
                    s.shown = true;
                    s.report("re-assert 1: hide then show");
                }))
                .child(button("reassert-2", "2 macOS level 1000", |s, _| {
                    if let Some(o) = &s.overlay {
                        o.set_macos_level(1000);
                    }
                    s.report("re-assert 2: set_macos_level(1000) (no-op off macOS)");
                })),
        )
        .child(
            text(s.last.clone())
                .font(type_::LABEL)
                .color(t.text_secondary),
        )
}

fn on_displays(app: &AppHandle<Control>, list: &[Display]) {
    let list = list.to_vec();
    app.update(move |s, _| {
        s.displays = list;
        if s.chosen >= s.displays.len() {
            s.chosen = 0;
        }
        s.apply_display();
        s.report("display change");
    });
}

fn main() {
    let mut app = App::new(AppSpec::<Control>::new(
        "p1-overlay",
        (520.0, 420.0),
        init,
        view,
    ));
    let overlay = app.overlay(overlay_spec(), Squares);
    let handle = app.handle();
    let show = has_flag("--show");
    let startup = overlay.clone();
    handle.update(move |s, _| {
        s.overlay = Some(startup.clone());
        s.apply_display();
        if show {
            startup.show();
            s.shown = true;
        }
        s.report("start");
    });
    let for_events = app.handle();
    app = app.on_displays(move |event, list| {
        match event {
            DisplayEvent::Added(d) => log(&format!("display added: {:?}", d.name)),
            DisplayEvent::Removed(d) => log(&format!("display removed: {:?}", d.name)),
            DisplayEvent::Changed(d) => log(&format!("display changed: {:?}", d.name)),
        }
        on_displays(&for_events, list);
    });
    app.run();
}
