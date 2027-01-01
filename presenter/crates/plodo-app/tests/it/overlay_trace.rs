//! The celebration overlay in motion, through the wire: spawn commands go through the handler of
//! `plodo_app::overlay_wire`, and every sprite's rectangle must equal `flight_pose()` of plodo-core in
//! every frame (plan section 11, "Overlay motion").
//!
//! Rune's headless runtime of an overlay belongs to the headless run (`--window`); at this rev
//! no public call hands the test the runtime of an overlay that `App::overlay` added. So the
//! overlay runs as an app of its own, built from `overlay_wire::spec()`'s own `view` and `poll`,
//! behind an `OverlayControl` that forwards to that runtime.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use plodo_app::overlay_wire::{self, Env, OverlayControl, Reported};
use plodo_core::app::{AppEffect, OverlayCmd, OverlayReport, State};
use plodo_core::emoji::PALETTE;
use plodo_core::layout::Layout;
use plodo_core::motion::{Flight, RANDOMS, flight_pose};
use plodo_core::particles::Rng;
use plodo_ui::overlay::Celebration;
use rune::{AppSpec, DisplayTarget, Env as RuneEnv, Runtime, Tx};

const SIZE: (f32, f32) = (400.0, 300.0);
const SEED: u64 = 7;
const DT: f64 = 1.0 / 60.0;

/// The overlay's own runtime behind the wire's trait.
struct InProcess(Rc<RefCell<Runtime<Celebration>>>);

impl OverlayControl for InProcess {
    fn show(&self, reported: Reported) {
        reported(OverlayReport::ALL_SUPPORTED);
    }
    fn hide(&self) {}
    fn set_display(&self, _: DisplayTarget) {}
    fn set_size(&self, size: (f32, f32)) {
        self.0.borrow_mut().update(move |c, _| c.set_size(size));
    }
    fn set_cap(&self, cap: usize) {
        self.0.borrow_mut().update(move |c, _| c.set_cap(cap));
    }
    fn set_density(&self, _: plodo_core::throttle::Density) {}
    fn set_look(&self, layout: Layout, glow: bool) {
        self.0
            .borrow_mut()
            .update(move |c, _| c.set_look(layout, glow));
    }
    fn spawn(&self, id: &str) {
        let id = id.to_owned();
        self.0.borrow_mut().update(move |c, tx| {
            c.spawn(&id, tx);
        });
    }
}

#[test]
fn overlay_trace_rectangles_equal_pose_in_every_frame() {
    trace(Layout::BottomRight);
}

#[test]
fn overlay_trace_follows_the_pose_in_every_other_layout_too() {
    for layout in [Layout::BottomLeft, Layout::FullWidth, Layout::AllSides] {
        trace(layout);
    }
}

fn trace(layout: Layout) {
    // The app side: the overlay is attached to the real app, which still starts.
    let mut app = plodo_app::build_app();
    overlay_wire::attach(&mut app);
    let mut main = app.headless_runtime(plodo_app::CONTENT, RuneEnv::new(true, 1.0));
    main.frame(0.0);

    // The overlay side, from the wire's own spec.
    let wire = overlay_wire::spec();
    let spec = AppSpec {
        poll: wire.poll,
        ..AppSpec::new(
            overlay_wire::NAME,
            SIZE,
            || Celebration::new(SIZE, SEED),
            wire.view,
        )
    };
    let mut rt = rune::App::new(spec).headless_runtime(SIZE, RuneEnv::new(true, 1.0));
    rt.frame(0.0);
    let rt = Rc::new(RefCell::new(rt));
    rt.borrow_mut()
        .update(move |c, _| c.set_look(layout, false));

    // Three spawns through the handler.
    let mut handler = overlay_wire::handler(
        Rc::new(InProcess(rt.clone())),
        Env {
            displays: Box::new(Vec::new),
            report: Arc::new(|_| {}),
        },
    );
    let state = State::new();
    let mut tx = Tx::default();
    let ids: Vec<String> = PALETTE.iter().take(3).map(|e| e.id.to_string()).collect();
    for id in &ids {
        handler(
            &AppEffect::Overlay(OverlayCmd::Spawn(id.clone())),
            &state,
            &mut tx,
        );
    }

    // The expected motion, from the same seed and the same clock, independent of the overlay.
    let t0 = rt.borrow().clock();
    let mut rng = Rng::new(SEED);
    let models: Vec<(String, Flight)> = ids
        .iter()
        .enumerate()
        .map(|(n, id)| {
            let mut r = [0.0; RANDOMS];
            for v in &mut r {
                *v = rng.next_f64();
            }
            let model = Flight::spawn(id, t0, f64::from(SIZE.0), f64::from(SIZE.1), layout, r);
            (format!("celebration-{n}"), model)
        })
        .collect();

    let mut rt = rt.borrow_mut();
    let (mut compared, mut gone) = (0, std::collections::HashSet::new());
    for frame in 1..=300 {
        rt.frame(DT);
        let t = rt.clock();
        for (key, model) in &models {
            match (flight_pose(model, t), rt.find(key)) {
                (Some(p), Some((x, y))) => {
                    assert!(
                        (f64::from(x) - p.x).abs() <= 0.5 && (f64::from(y) - p.y).abs() <= 0.5,
                        "frame {frame} {key}: ({x}, {y}) vs ({}, {})",
                        p.x,
                        p.y
                    );
                    compared += 1;
                }
                (None, None) => {
                    gone.insert(key.clone());
                }
                (p, found) => panic!("frame {frame} {key}: pose {p:?} but element {found:?}"),
            }
        }
    }
    assert!(compared >= 3 * 30, "only {compared} rectangles compared");
    assert_eq!(gone.len(), 3, "every particle ends within five seconds");

    // After the last particle: no frame is armed (bug B5).
    rt.frame(DT);
    assert!(rt.next_wake().is_none(), "armed: {:?}", rt.next_wake());
}
