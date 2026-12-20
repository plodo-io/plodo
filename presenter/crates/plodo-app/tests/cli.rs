//! The built binary's headless flags: the scene list, `--snap` and `--tree`, and the overlay's
//! own trace (`--window plodo-celebration --trace`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use plodo_app::overlay_wire::DEFAULT_SIZE;
use plodo_app::scenes::OVERLAY_SCENES;
use plodo_core::motion::{Flight, RANDOMS, flight_pose};
use plodo_core::particles::Rng;
use plodo_ui::overlay::{Celebration, SPRITE_PT};

/// The binary with a folder of its own for preferences: nothing of the user's is touched.
fn plodo(dir: &std::path::Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_plodo"));
    c.env("RUNE_PREFS_DIR", dir.join("prefs"));
    c
}

fn work_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(name);
    std::fs::create_dir_all(&dir).expect("work dir");
    dir
}

#[test]
fn cli_list_scenes_prints_the_six_names() {
    let out = Command::new(env!("CARGO_BIN_EXE_plodo"))
        .arg("--list-scenes")
        .output()
        .expect("the binary runs");
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).expect("utf-8");
    let names: Vec<&str> = text.lines().collect();
    assert_eq!(
        names,
        [
            "setup-empty",
            "setup-3",
            "session-live",
            "session-reconnecting",
            "settings",
            "overlay-burst"
        ]
    );
}

#[test]
fn cli_tree_and_snap_run() {
    let dir = work_dir("plodo-cli-snap");
    let (png, tree) = (dir.join("setup-3.png"), dir.join("setup-3.json"));
    let out = plodo(&dir)
        .arg("--snap")
        .arg(&png)
        .arg("--tree")
        .arg(&tree)
        .args(["--scene", "setup-3", "--scale", "1", "--size", "382x674"])
        .output()
        .expect("the binary runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for file in [&png, &tree] {
        let len = std::fs::metadata(file).expect("file written").len();
        assert!(len > 0, "{} is empty", file.display());
    }
    let json: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&tree).expect("tree")).expect("tree is JSON");
    assert!(json.is_object() || json.is_array());
}

/// The seed of a tooling run (`--window`, `--trace`, ...): `overlay_wire` fixes it at 1.
const TRACE_SEED: u64 = 1;
/// Frames of the run.
const FRAMES: usize = 60;
/// The tolerance, in points, of `tests/overlay_trace.rs`.
const TOLERANCE: f64 = 0.5;
/// Frame rates of the trace; the virtual clock of a line is its frame over the rate.
const RATES: [u32; 3] = [10, 60, 120];

/// Runs the overlay's own trace of `overlay-burst` and returns the lines after the header.
fn run_trace(name: &str, fps: u32) -> Vec<serde_json::Value> {
    let dir = work_dir(name);
    let trace = dir.join("overlay-burst.jsonl");
    let out = plodo(&dir)
        .args(["--window", "plodo-celebration", "--scene", "overlay-burst"])
        .arg("--trace")
        .arg(&trace)
        .args(["--frames", &FRAMES.to_string(), "--fps", &fps.to_string()])
        .output()
        .expect("the binary runs");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(&trace).expect("trace written");
    let mut lines = text
        .lines()
        .map(|l| serde_json::from_str::<serde_json::Value>(l).expect("JSON line"));
    let header = lines.next().expect("header line");
    assert_eq!(header["type"], "header");
    lines.collect()
}

/// The overlay's own trace of `overlay-burst`: at every frame, the rectangles of its sprites
/// equal `pose()` at the `t` of that frame, at 10, 60 and 120 frames a second.
///
/// The trace file has, per frame, `t` (milliseconds of the virtual clock) and `e`, the rectangles
/// `[id, x, y, w, h, ..]` of the elements that changed; `m` names them. The first frame is at
/// t = 0, so no sprite has flown yet.
#[test]
fn cli_overlay_trace_equals_pose() {
    // The scene's own particle count, and the models from the seed it spawns on.
    let mut c = Celebration::new(DEFAULT_SIZE, TRACE_SEED);
    (OVERLAY_SCENES[0].1)(&mut c);
    let count = c.len();
    assert!(count >= 3, "the scene spawns {count}");
    let mut rng = Rng::new(TRACE_SEED);
    let models: Vec<Flight> = (0..count)
        .map(|_| {
            let mut r = [0.0; RANDOMS];
            for v in &mut r {
                *v = rng.next_f64();
            }
            let (w, h) = (f64::from(DEFAULT_SIZE.0), f64::from(DEFAULT_SIZE.1));
            Flight::spawn("x", 0.0, w, h, r)
        })
        .collect();
    let sprite = f64::from(SPRITE_PT);

    for fps in RATES {
        let lines = run_trace(&format!("plodo-cli-trace-{fps}"), fps);
        assert_eq!(lines.len(), FRAMES, "one line per frame at {fps} fps");
        let mut sprite_of_id: BTreeMap<u64, usize> = BTreeMap::new();
        let mut seen = BTreeMap::new();
        let mut compared = 0;
        for (k, line) in lines.iter().enumerate() {
            let t = line["t"].as_f64().expect("t") / 1000.0;
            assert!(
                (t - k as f64 / f64::from(fps)).abs() < 1e-3,
                "frame {k} at {fps} fps has t = {t}"
            );
            for m in line["m"].as_array().into_iter().flatten() {
                let name = m["nm"].as_str().expect("name");
                if let Some(n) = name
                    .rsplit("celebration-")
                    .next()
                    .and_then(|n| n.parse().ok())
                {
                    sprite_of_id.insert(m["id"].as_u64().expect("id"), n);
                }
            }
            for e in line["e"].as_array().into_iter().flatten() {
                let r: Vec<f64> = e.as_array().expect("rect")[..5]
                    .iter()
                    .map(|v| v.as_f64().expect("number"))
                    .collect();
                let Some(&n) = sprite_of_id.get(&(r[0] as u64)) else {
                    continue;
                };
                assert!(n < count, "sprite {n} is not of the scene");
                // Past its life a sprite has no pose: the last rectangle is the culling's.
                let Some(p) = flight_pose(&models[n], t) else {
                    continue;
                };
                let (cx, cy) = (r[1] + r[3] / 2.0, r[2] + r[4] / 2.0);
                assert!(
                    (cx - p.x).abs() <= TOLERANCE && (cy - p.y).abs() <= TOLERANCE,
                    "{fps} fps frame {k} sprite {n}: centre ({cx}, {cy}) vs pose ({}, {})",
                    p.x,
                    p.y
                );
                // A turned sprite reports the upright box around it: a square of side s turned by θ is s (|cos θ| + |sin θ|).
                let want = sprite * p.scale * (p.rotation.cos().abs() + p.rotation.sin().abs());
                assert!(
                    (r[3] - want).abs() <= TOLERANCE && (r[4] - want).abs() <= TOLERANCE,
                    "{fps} fps frame {k} sprite {n}: size {}x{} vs {want}",
                    r[3],
                    r[4],
                );
                seen.insert(n, ());
                compared += 1;
            }
        }
        assert_eq!(
            seen.len(),
            count,
            "every sprite is in the trace at {fps} fps"
        );
        assert!(
            compared >= count * 3,
            "only {compared} rectangles compared at {fps} fps"
        );
    }
}

/// The same trace twice gives the same rectangles at the same times: the overlay's clock is the
/// trace's, not the wall's.
#[test]
fn cli_overlay_trace_repeats() {
    let key = |l: &serde_json::Value| (l["t"].clone(), l["e"].clone());
    let a: Vec<_> = run_trace("plodo-cli-repeat-a", 60)
        .iter()
        .map(key)
        .collect();
    let b: Vec<_> = run_trace("plodo-cli-repeat-b", 60)
        .iter()
        .map(key)
        .collect();
    assert_eq!(a, b);
}
