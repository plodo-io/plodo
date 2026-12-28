use plodo_core::emoji::PALETTE;
use plodo_core::layout::{Layout, glow_rgb};
use plodo_core::motion::flight_pose;
use plodo_core::particles::{CPU_PAINTER_CAP, DEFAULT_CAP};
use rune::{App, AppSpec, Env, Runtime};

use std::cell::Cell;
use std::rc::Rc;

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

/// Spawns every `every` seconds of the clock for `seconds`; returns how many were let in.
fn pour(rt: &mut Runtime<Celebration>, seconds: f64, per_second: usize) -> usize {
    let mut let_in = 0;
    for _ in 0..(seconds / DT) as usize {
        let n = Rc::new(Cell::new(0));
        let count = Rc::clone(&n);
        rt.update(move |c, tx| {
            for i in 0..per_second / 60 {
                count.set(count.get() + usize::from(c.spawn(PALETTE[i % PALETTE.len()].id, tx)));
            }
        });
        rt.frame(DT);
        let_in += n.get();
    }
    let_in
}

#[test]
fn a_burst_is_let_in_at_once_up_to_the_burst_size() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        let let_in = (0..500).filter(|_| c.spawn(PALETTE[0].id, tx)).count();
        assert_eq!(let_in, BURST);
        assert_eq!(c.len(), BURST);
        assert_eq!(
            c.sprites[0].key, "celebration-0",
            "nothing in flight was removed"
        );
    });
}

#[test]
fn a_flood_is_paced_so_that_every_emoji_flies_its_whole_life() {
    let mut rt = runtime();
    let limit = DEFAULT_CAP;
    let first = pour(&mut rt, 1.0, 600);
    assert!(first < BURST + limit / 3 + 5, "{first} in the first second");
    let mut oldest = String::new();
    rt.update(|c, _| oldest = c.sprites[0].key.clone());
    pour(&mut rt, 1.0, 600);
    rt.update(|c, _| assert_eq!(c.sprites[0].key, oldest, "the oldest still flies"));
    // Long after the start the screen keeps filling and never goes over.
    for _ in 0..8 {
        let in_this_second = pour(&mut rt, 1.0, 600);
        assert!(
            in_this_second > limit / 5,
            "a steady stream, not waves: {in_this_second}"
        );
        rt.update(|c, _| assert!(c.len() <= limit));
    }
}

#[test]
fn a_lower_limit_removes_nothing_and_lets_fewer_in() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        for _ in 0..BURST {
            c.spawn(PALETTE[0].id, tx);
        }
        c.set_limit(20);
        assert_eq!(c.len(), BURST);
        assert!(
            !c.spawn(PALETTE[1].id, tx),
            "full: the new one waits its turn out"
        );
        assert_eq!(c.len(), BURST);
    });
    let let_in = pour(&mut rt, 10.0, 600);
    assert!(let_in <= 20 * 4, "{let_in} at a limit of 20");
}

#[test]
fn a_lower_cap_drops_the_oldest_at_once() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        for _ in 0..BURST {
            c.spawn(PALETTE[0].id, tx);
        }
        c.set_cap(10);
        assert_eq!(c.len(), 10);
        c.clear();
        assert!(c.is_empty());
    });
}

#[test]
fn a_glow_image_is_made_once_and_used_again() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        c.set_look(Layout::BottomLeft, true);
        for _ in 0..30 {
            c.spawn(PALETTE[0].id, tx);
        }
        assert_eq!(c.glow_images(), 1, "one side and one colour");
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
fn soft_limit_is_at_least_one_and_never_above_the_cap() {
    let mut c = Celebration::new(SIZE, 1);
    c.set_limit(0);
    assert_eq!(c.limit(), 1);
    c.set_limit(DEFAULT_CAP * 10);
    assert_eq!(c.limit(), DEFAULT_CAP);
    c.set_cap(CPU_PAINTER_CAP);
    assert_eq!(c.limit(), CPU_PAINTER_CAP);
}

#[test]
fn layout_decides_where_new_reactions_start_and_the_glow_follows_the_edge() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        c.set_look(Layout::BottomLeft, false);
        for _ in 0..40 {
            c.spawn(PALETTE[0].id, tx);
        }
        assert!(
            c.sprites
                .iter()
                .all(|s| s.model.x0 < f64::from(SIZE.0) / 3.0),
            "all start in the left third"
        );
        assert_eq!(c.glow_count(), 0, "no glow unless it is on");
        c.clear();
        c.set_look(Layout::BottomRight, true);
        c.spawn(PALETTE[2].id, tx);
        assert_eq!(c.glow_count(), 1);
        let g = &c.glows[0];
        assert_eq!(
            g.rgb,
            glow_rgb(PALETTE[2].id),
            "the glow wears the emoji's colour"
        );
        assert!((g.at.1 - SIZE.1).abs() < 1.0, "on the bottom edge");
        assert!(g.at.0 > SIZE.0 * 2.0 / 3.0, "under the right third");
    });
}

#[test]
fn glows_are_few_short_and_gone_without_a_trace() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        c.set_look(Layout::FullWidth, true);
        for i in 0..BURST {
            c.spawn(PALETTE[i % PALETTE.len()].id, tx);
        }
        assert_eq!(c.glow_count(), 1, "a burst makes one glow, not a pile");
    });
    let mut most = 0;
    for _ in 0..90 {
        rt.update(|c, tx| {
            c.spawn(PALETTE[0].id, tx);
        });
        rt.frame(DT);
        rt.update(|c, _| assert!(c.glow_count() <= MAX_GLOWS));
        most += 1;
    }
    assert_eq!(most, 90);
    // Mid-glow the opacity is below one and never above the strength the element draws at.
    for _ in 0..30 {
        rt.frame(DT);
    }
    rt.update(|c, _| {
        assert!(
            c.glows
                .iter()
                .all(|g| g.opacity.get() > 0.0 && g.opacity.get() <= 1.0)
        );
    });
    for _ in 0..(1.3 / DT) as usize {
        rt.frame(DT);
    }
    rt.update(|c, _| assert_eq!(c.glow_count(), 0, "the glows ended before the emoji did"));
    rt.update(|c, _| assert!(!c.is_empty(), "the emoji still fly"));
}

#[test]
fn no_room_means_no_new_glow() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        c.set_glow_room(false);
        assert!(c.spawn(PALETTE[0].id, tx));
        assert_eq!(c.glow_count(), 0);
        c.set_glow_room(true);
        c.spawn(PALETTE[0].id, tx);
        assert_eq!(c.glow_count(), 1);
    });
}

#[test]
fn the_glow_is_on_from_the_start() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        assert!(c.glow());
        c.spawn(PALETTE[0].id, tx);
        assert_eq!(c.glow_count(), 1);
    });
}

#[test]
fn turning_the_glow_off_clears_the_glows_and_reduced_motion_has_none() {
    let mut rt = runtime();
    rt.update(|c, tx| {
        c.set_look(Layout::AllSides, true);
        c.spawn(PALETTE[0].id, tx);
        assert_eq!(c.glow_count(), 1);
        c.set_look(Layout::AllSides, false);
        assert_eq!(c.glow_count(), 0);
        c.set_look(Layout::AllSides, true);
        c.set_reduced_motion(true);
        c.spawn(PALETTE[1].id, tx);
        assert_eq!(
            c.glow_count(),
            0,
            "no pulses for someone who asked for less motion"
        );
    });
}

#[test]
fn overlay_backdating_makes_the_newest_reaction_older() {
    let mut rt = runtime();
    // Nothing on the surface: nothing to make older.
    rt.update(|c, _| c.backdate_last(1.0));
    spawn_n(&mut rt, 2);
    rt.update(|c, _| {
        let spawned = c.sprites[1].model.t_spawn;
        let glowed = c.glows.last().expect("a glow").t_spawn;
        c.backdate_last(1.5);
        assert_eq!(c.sprites[0].model.t_spawn, spawned, "only the newest");
        assert_eq!(c.sprites[1].model.t_spawn, spawned - 1.5);
        assert_eq!(c.glows.last().expect("a glow").t_spawn, glowed - 1.5);
    });
}
