use plodo_core::emoji::PALETTE;
use plodo_core::motion::flight_pose;
use plodo_core::particles::{CPU_PAINTER_CAP, DEFAULT_CAP};
use rune::{App, AppSpec, Env, Runtime};

use super::*;

const SIZE: (f32, f32) = (400.0, 300.0);
const DT: f64 = 1.0 / 60.0;

fn runtime() -> Runtime<Celebration> {
    let spec = AppSpec {
        poll: Some(poll),
        ..AppSpec::new("overlay-test", SIZE, || Celebration::new(SIZE, 7), view)
    };
    let mut rt = App::new(spec).headless_runtime(SIZE, Env::new(true, 1.0));
    rt.frame(0.0);
    rt
}

fn spawn_n(rt: &mut Runtime<Celebration>, n: usize) {
    rt.update(move |c, tx| {
        for i in 0..n {
            c.spawn(PALETTE[i % PALETTE.len()].id, tx);
        }
    });
}

#[test]
fn overlay_trace_rectangles_equal_pose_every_frame() {
    let mut rt = runtime();
    spawn_n(&mut rt, 6);
    let mut models = Vec::new();
    rt.update(|c, _| models.extend(c.sprites.iter().map(|p| (p.key.clone(), p.model.clone()))));
    assert_eq!(models.len(), 6);
    let (mut checked, mut gone) = (0, std::collections::HashSet::new());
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
                    checked += 1;
                }
                (None, None) => {
                    gone.insert(key.clone());
                }
                (p, c) => panic!("frame {frame} {key}: pose {p:?} but element {c:?}"),
            }
        }
    }
    assert!(checked >= 6 * 30, "only {checked} rectangles compared");
    assert_eq!(gone.len(), 6, "all particles end within 5 s");
}

#[test]
fn overlay_trace_scale_follows_pose() {
    let mut rt = runtime();
    spawn_n(&mut rt, 3);
    for _ in 0..30 {
        rt.frame(DT);
    }
    let t = rt.clock();
    let mut seen = 0;
    rt.update(|c, _| {
        for p in &c.sprites {
            let want = flight_pose(&p.model, t).expect("alive at 0.5 s").scale as f32;
            assert!(
                (p.scale.get() - want).abs() < 0.02,
                "{} vs {want}",
                p.scale.get()
            );
            seen += 1;
        }
    });
    assert_eq!(seen, 3);
}

#[test]
fn b5_overlay_arms_no_frame_when_empty() {
    let mut rt = runtime();
    rt.frame(DT);
    assert!(rt.next_wake().is_none(), "empty: {:?}", rt.next_wake());
    spawn_n(&mut rt, 2);
    rt.frame(DT);
    assert!(rt.next_wake().is_some(), "a live particle arms a frame");
    for _ in 0..400 {
        rt.frame(DT);
    }
    let mut len = 1;
    rt.update(|c, _| len = c.len());
    assert_eq!(len, 0);
    assert!(
        rt.next_wake().is_none(),
        "after the last cull: {:?}",
        rt.next_wake()
    );
}

#[test]
fn view_is_rebuilt_only_when_the_set_changes() {
    let mut rt = runtime();
    let mut counter = None;
    rt.update(|c, _| counter = Some(c.view_build_counter()));
    let builds = counter.unwrap();
    spawn_n(&mut rt, 2);
    rt.frame(DT);
    let before = builds.get();
    assert!(before >= 1);
    for _ in 0..20 {
        rt.frame(DT);
    }
    assert_eq!(
        builds.get(),
        before,
        "20 frames with an unchanged set rebuilt the view"
    );
    for _ in 0..400 {
        rt.frame(DT);
    }
    assert!(builds.get() > before, "culling must rebuild the view");
    let after_cull = builds.get();
    for _ in 0..20 {
        rt.frame(DT);
    }
    assert_eq!(
        builds.get(),
        after_cull,
        "an empty overlay does not rebuild"
    );
}

#[test]
fn cap_keeps_the_count_and_drops_the_oldest() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        for _ in 0..DEFAULT_CAP + 25 {
            c.spawn(PALETTE[0].id, tx);
        }
        assert_eq!(c.len(), DEFAULT_CAP);
        assert_eq!(c.sprites[0].key, "celebration-25");
        c.set_cap(CPU_PAINTER_CAP);
        assert_eq!(c.len(), CPU_PAINTER_CAP);
        c.clear();
        assert!(c.is_empty());
    });
}

#[test]
fn unknown_emoji_id_does_nothing() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        assert!(!c.spawn("nope", tx));
        assert!(!c.spawn("", tx));
        assert_eq!(c.len(), 0);
    });
    rt.frame(DT);
    assert!(rt.next_wake().is_none());
}

#[test]
fn root_has_nothing_accessible_or_focusable() {
    let mut rt = runtime();
    spawn_n(&mut rt, 4);
    rt.frame(DT);
    let json = rt.accessibility_json().to_string();
    for needle in ["\"img\"", "button", "Smile", "label"] {
        assert!(!json.contains(needle), "{needle} in {json}");
    }
    assert!(rt.find("celebration-0").is_some(), "the element is drawn");
    rt.key(rune::Key::Tab.into());
    rt.frame(DT);
    assert!(
        !rt.accessibility_json().to_string().contains("\"focused\""),
        "Tab found something to focus"
    );
}

fn reduced_runtime() -> Runtime<Celebration> {
    let spec = AppSpec {
        poll: Some(poll),
        ..AppSpec::new("overlay-test", SIZE, || Celebration::new(SIZE, 7), view)
    };
    let mut rt = App::new(spec).headless_runtime(SIZE, Env::new(true, 1.0));
    rt.set_system_reduced_motion(true);
    rt.frame(0.0);
    rt
}

#[test]
fn reduced_motion_fades_in_place_and_is_gone_by_600_ms() {
    let mut rt = reduced_runtime();
    spawn_n(&mut rt, 1);
    rt.frame(DT);
    let first = rt.find("celebration-0").expect("drawn");
    let (mut peak, mut last, mut rose, mut fell) = (0.0f32, 0.0f32, false, false);
    let mut frames = 0;
    while rt.find("celebration-0").is_some() && frames < 120 {
        let now = rt.find("celebration-0").unwrap();
        assert_eq!(now, first, "frame {frames}: the sprite moved");
        let mut o = 0.0;
        rt.update(|c, _| o = c.sprites[0].opacity.get());
        assert!((0.0..=1.0).contains(&o));
        rose |= o > last && last < peak + 1e-6 && o > 0.0;
        fell |= o < peak - 0.05;
        peak = peak.max(o);
        last = o;
        let mut sc = 0.0;
        rt.update(|c, _| sc = c.sprites[0].scale.get());
        assert!((sc - 1.0).abs() < 1e-6, "scaled to {sc}");
        rt.frame(DT);
        frames += 1;
    }
    assert!(
        rose && fell && peak > 0.9,
        "rose {rose} fell {fell} peak {peak}"
    );
    assert!(
        rt.clock() <= 0.6 + 2.0 * DT + 0.02,
        "alive until {}",
        rt.clock()
    );
    rt.frame(DT);
    assert!(rt.next_wake().is_none(), "no frame armed afterwards");
    let mut len = 1;
    rt.update(|c, _| len = c.len());
    assert_eq!(len, 0);
}

#[test]
fn reduced_motion_off_keeps_full_opacity_and_motion() {
    let mut rt = runtime();
    spawn_n(&mut rt, 1);
    rt.frame(DT);
    let start = rt.find("celebration-0").expect("drawn");
    for _ in 0..10 {
        rt.frame(DT);
    }
    assert_ne!(rt.find("celebration-0").unwrap(), start);
    rt.update(|c, _| assert_eq!(c.sprites[0].opacity.get(), 1.0));
}

#[test]
fn soft_limit_applies_to_new_spawns_and_never_trims_by_itself() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        for _ in 0..50 {
            c.spawn(PALETTE[0].id, tx);
        }
        assert_eq!(c.len(), 50);
        // Lowering the limit removes nothing at once: the emoji in flight finish their flight.
        c.set_limit(20);
        assert_eq!(c.len(), 50);
        assert_eq!(c.limit(), 20);
        // The next spawn drops the oldest down to the limit.
        c.spawn(PALETTE[1].id, tx);
        assert_eq!(c.len(), 20);
        assert_eq!(
            c.sprites.last().map(|p| p.model.emoji.as_str()),
            Some(PALETTE[1].id)
        );
        // Raising it lets the count grow again.
        c.set_limit(DEFAULT_CAP);
        for _ in 0..30 {
            c.spawn(PALETTE[2].id, tx);
        }
        assert_eq!(c.len(), 50);
    });
}

#[test]
fn soft_limit_is_at_least_one_and_never_above_the_cap() {
    let mut c = Celebration::new(SIZE, 1);
    c.set_limit(0);
    assert_eq!(c.limit(), 1);
    c.set_limit(DEFAULT_CAP * 10);
    assert_eq!(c.limit(), DEFAULT_CAP);
    c.set_cap(CPU_PAINTER_CAP);
    assert_eq!(c.limit(), CPU_PAINTER_CAP);
}
