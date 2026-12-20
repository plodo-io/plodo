//! P3 spike, Rune side: floating emoji in a transparent full-screen overlay, one timestamp per drawn
//! frame, written to a file that `frame-check` reads. See README.md.

use p3_sprites::{Sprites, file_text, header_line, mean_lifetime_s, poll, setup, view};
use rune::{
    App, AppSpec, DisplayTarget, FrameOutcome, KeyPolicy, OverlayInput, OverlayLevel,
    OverlayOptions, OverlayPlacement, OverlaySpec, RunOptions, WindowOptions, WindowSpec, el,
};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// `--out` must be written `--out=<file>`: Rune reads a bare `--out` as its own headless-render flag.
const USAGE: &str = "usage: p3-sprites [--sprites=<1..400>] [--seconds=<n>] [--display=<index>] [--out=<file>]\n\
                     \x20                 [--idle] [--pool] [--adaptive] [--refresh=<hz>] [--wake-ms=<n>] [--seed=<n>]\n\
                     (every option also takes its value as the next argument, except --out)";

struct Args {
    sprites: u32,
    seconds: u64,
    display: Option<usize>,
    out: Option<String>,
    idle: bool,
    refresh_hz: f64,
    wake_ms: u64,
    seed: u64,
    pool: bool,
    adaptive: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        sprites: 300,
        seconds: 40,
        display: None,
        out: None,
        idle: false,
        refresh_hz: 60.0,
        wake_ms: 0,
        seed: 1,
        pool: false,
        adaptive: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(raw) = it.next() {
        // `--name=value` is split here; a value taken from the next argument comes from `it`.
        let (arg, mut inline) = match raw.split_once('=') {
            Some((name, v)) if name.starts_with("--") => (name.to_owned(), Some(v.to_owned())),
            _ => (raw, None),
        };
        let has_inline = inline.is_some();
        let mut value = |name: &str| {
            inline
                .take()
                .or_else(|| it.next())
                .ok_or_else(|| format!("{name} needs a value"))
        };
        let bad = |name: &str, v: &str| format!("{name}: bad value `{v}`");
        match arg.as_str() {
            "--sprites" => {
                let v = value("--sprites")?;
                a.sprites = v.parse().map_err(|_| bad("--sprites", &v))?;
                if !(1..=400).contains(&a.sprites) {
                    return Err(format!("--sprites must be 1 to 400, got {v}"));
                }
            }
            "--seconds" => {
                let v = value("--seconds")?;
                a.seconds = v
                    .parse()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| bad("--seconds", &v))?;
            }
            "--display" => {
                let v = value("--display")?;
                a.display = Some(v.parse().map_err(|_| bad("--display", &v))?);
            }
            "--out" => {
                if !has_inline {
                    return Err(
                        "write --out=<file>: Rune reads a bare `--out` as its own flag".into(),
                    );
                }
                a.out = Some(value("--out")?);
            }
            "--pool" => a.pool = true,
            "--adaptive" => {
                a.adaptive = true;
                a.pool = true;
            }
            "--idle" => a.idle = true,
            "--refresh" => {
                let v = value("--refresh")?;
                a.refresh_hz = v
                    .parse()
                    .ok()
                    .filter(|n: &f64| n.is_finite() && *n > 0.0)
                    .ok_or_else(|| bad("--refresh", &v))?;
            }
            "--wake-ms" => {
                let v = value("--wake-ms")?;
                a.wake_ms = v.parse().map_err(|_| bad("--wake-ms", &v))?;
            }
            "--seed" => {
                let v = value("--seed")?;
                a.seed = v.parse().map_err(|_| bad("--seed", &v))?;
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    Ok(a)
}

/// Timestamps of the drawn frames, in ms from `t0`.
struct Recorder {
    t0: rune::time::Instant,
    frames_ms: Vec<f64>,
    /// Per drawn frame: update ms, encode ms, ms from encoded to present returned, GPU us, draw calls, damage %.
    detail: Vec<String>,
}

fn main() {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("p3-sprites: {e}");
            }
            eprintln!("{USAGE}");
            std::process::exit(if e.is_empty() { 0 } else { 2 });
        }
    };
    let recorder = Arc::new(Mutex::new(Recorder {
        t0: rune::time::now(),
        frames_ms: Vec::new(),
        detail: Vec::new(),
    }));
    let out_path = args.out.clone().unwrap_or_else(|| {
        if args.idle {
            "rune-frames-idle.txt".into()
        } else {
            format!("rune-frames-{}.txt", args.sprites)
        }
    });

    rune::run_windows_with(RunOptions { accessory: true }, move |displays| {
        let Some(display) = (match args.display {
            Some(i) => displays.get(i),
            None => displays
                .iter()
                .find(|d| d.primary)
                .or_else(|| displays.first()),
        }) else {
            eprintln!(
                "p3-sprites: no display{}",
                args.display
                    .map_or(String::new(), |i| format!(" with index {i}"))
            );
            std::process::exit(1);
        };
        let scale = if display.scale > 0.0 {
            display.scale
        } else {
            1.0
        };
        let (w, h) = (display.size.0 as f64 / scale, display.size.1 as f64 / scale);
        eprintln!(
            "p3-sprites: display {:?} {}x{} px, scale {scale}, {w:.0}x{h:.0} pt",
            display.name, display.size.0, display.size.1
        );

        let mut app = App::new(AppSpec::new(
            "p3-sprites",
            (200.0, 120.0),
            || (),
            |_: &(), _| el(),
        ))
        .windowless();
        let target = display
            .id
            .clone()
            .map_or(DisplayTarget::Primary, DisplayTarget::Id);
        let rec = recorder.clone();
        // Experiment: `P3_REGION=0.65` covers only the right 65 % of the display (the area the emoji use).
        let share = std::env::var("P3_REGION").ok().and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
        let full_w = w;
        let (w, placement) = if share < 1.0 {
            let rw = full_w * share;
            (
                rw,
                OverlayPlacement::Rect {
                    x: (full_w - rw) as f32,
                    y: 0.0,
                    width: rw as f32,
                    height: h as f32,
                },
            )
        } else {
            (w, OverlayPlacement::FullScreen)
        };
        let spec = OverlaySpec::new("p3-sprites", (w as f32, h as f32), view)
            .options(OverlayOptions {
                display: target,
                placement: Some(placement),
                level: OverlayLevel::AboveStatus,
                input: OverlayInput::None,
                keys: KeyPolicy::None,
                ..Default::default()
            })
            .poll(poll)
            .setup(setup)
            // The instrument: one timestamp per `Drawn` frame (plan line 981).
            .on_frame_encoded(move |ev| {
                if ev.outcome() == FrameOutcome::Drawn {
                    let mut r = rec
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let ms = ev.at().saturating_duration_since(r.t0).as_secs_f64() * 1000.0;
                    r.frames_ms.push(ms);
                    let present_ms = ev.present_returned().map_or(f64::NAN, |p| {
                        p.saturating_duration_since(ev.at()).as_secs_f64() * 1000.0
                    });
                    let (gpu_us, draws, dmg, whole) =
                        ev.gpu_stats().map_or((None, 0, 0, None), |g| {
                            (g.gpu_us, g.draw_calls, g.damage_pct, g.whole_why)
                        });
                    r.detail.push(format!(
                        "{ms:.3},{:.3},{:.3},{present_ms:.3},{},{draws},{dmg},{}",
                        ev.update_ms().unwrap_or(f64::NAN),
                        ev.encode_ms().unwrap_or(f64::NAN),
                        gpu_us.map_or(String::from("nan"), |u| u.to_string()),
                        whole.unwrap_or("-")
                    ));
                }
            });
        let wake = Duration::from_millis(args.wake_ms);
        let state = if args.pool {
            Sprites::new_pooled((w as f32, h as f32), args.seed, wake)
        } else {
            Sprites::new((w as f32, h as f32), args.seed, wake)
        };
        let overlay = app.overlay(spec, state);
        if std::env::var_os("P3_NOSHOW").is_none() {
            overlay.show();
        }
        if std::env::var_os("P3_HIDE_AFTER").is_some() {
            let h = overlay.clone();
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(4));
                h.hide();
            });
        }

        // Feeder: keeps `sprites` particles alive by spawning at the steady rate that holds the count.
        if !args.idle {
            let handle = overlay.clone();
            let target = args.sprites as usize;
            let mut return_after_fill = false;
            let rate = f64::from(args.sprites) / mean_lifetime_s(h as f32);
            if args.pool {
                // Pool mode: one update fills the pool, sprites then restart on their own in `poll`.
                handle.update(move |s, tx| s.feed(0, target, tx));
                return_after_fill = true;
            }
            if !return_after_fill {
                std::thread::spawn(move || {
                    let start = Instant::now();
                    let mut spawned = 0u64;
                    loop {
                        std::thread::sleep(Duration::from_millis(4));
                        let due = (rate * start.elapsed().as_secs_f64()) as u64;
                        if due > spawned {
                            let n = (due - spawned) as usize;
                            spawned = due;
                            handle.update(move |s, tx| s.feed(n, target, tx));
                        }
                    }
                });
            }
        }

        // Reporter: once a second the diagnostics and the P3.2 / P3.4 lines; at the end the file.
        let app_handle = app.handle();
        let stats_handle = overlay.clone();
        let rec = recorder.clone();
        let header = header_line(
            "rune-p3",
            if args.idle { 0 } else { args.sprites },
            w,
            h,
            scale,
        );
        let (seconds, idle, refresh_hz, out_path) =
            (args.seconds, args.idle, args.refresh_hz, out_path.clone());
        let adaptive = args.adaptive;
        let mut throttle = plodo_core::throttle::Throttle::new(20, args.sprites as usize);
        std::thread::spawn(move || {
            let start = Instant::now();
            let mut presents: Vec<u64> = Vec::new();
            for sec in 1..=seconds {
                let due = start + Duration::from_secs(sec);
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                let stats = stats_handle.surface_stats();
                println!("[{sec:>3}s] {}", stats.summary());
                println!("[{sec:>3}s] hot: {}", p3_sprites::HOT.take_summary());
                if adaptive && !idle {
                    let (frames, late) = {
                        let r = rec
                            .lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        let now_ms = r.t0.elapsed().as_secs_f64() * 1000.0;
                        let recent: Vec<f64> = r
                            .frames_ms
                            .iter()
                            .copied()
                            .filter(|t| now_ms - t <= 1000.0)
                            .collect();
                        (
                            recent.len() as u32,
                            plodo_core::throttle::late_frames(&recent, refresh_hz),
                        )
                    };
                    let before = throttle.limit();
                    let now_limit = throttle.observe(frames, late);
                    println!(
                        "[{sec:>3}s] adaptive: {frames} frames, {late} late, limit {now_limit}"
                    );
                    if now_limit != before {
                        stats_handle.update(move |s, _| s.set_target(now_limit));
                    }
                }
                presents.push(stats.totals.presents);
                if idle && presents.len() > 10 {
                    let delta = stats.totals.presents - presents[presents.len() - 11];
                    println!("[{sec:>3}s] P3.2 presents in the last 10 s: {delta} (criterion: 0)");
                }
                if !idle && sec > 2 {
                    let r = rec
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    let now_ms = r.t0.elapsed().as_secs_f64() * 1000.0;
                    let recent: Vec<f64> = r
                        .frames_ms
                        .iter()
                        .copied()
                        .filter(|t| now_ms - t <= 1000.0)
                        .collect();
                    let period_ms = 1000.0 / refresh_hz;
                    let avg = if recent.len() >= 2 {
                        (recent[recent.len() - 1] - recent[0]) / (recent.len() - 1) as f64
                    } else {
                        f64::INFINITY
                    };
                    if avg > 2.0 * period_ms {
                        println!(
                            "P3.4 TOO SLOW: average frame interval {avg:.1} ms in the last second (refresh period {period_ms:.1} ms, {} frames)",
                            recent.len()
                        );
                    }
                }
            }
            let frames = {
                let r = rec
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                r.frames_ms.clone()
            };
            let detail = {
                let r = rec
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                r.detail.join("\n")
            };
            let _ = std::fs::write(
                format!("{out_path}.detail.csv"),
                format!(
                    "ms,update_ms,encode_ms,present_ms,gpu_us,draws,damage_pct,whole_why\n{detail}\n"
                ),
            );
            let text = file_text(&header, &frames);
            match std::fs::write(&out_path, text) {
                Ok(()) => println!("wrote {} frames to {out_path}", frames.len()),
                Err(e) => eprintln!("p3-sprites: cannot write {out_path}: {e}"),
            }
            app_handle.quit();
        });

        vec![WindowSpec::from_app("p3", app).options(WindowOptions::default().transparent(true))]
    });
}
