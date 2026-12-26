//! P3 spike: the Rune side of the sprite-animation measurement (plan 7.3, gate row P3).
//!
//! One absolutely positioned element per live particle, each bound to `Live` offset and scale
//! values that `poll` moves from `plodo_core::particles::pose`. The view is rebuilt only when a
//! particle is added or culled. While particles live `poll` asks for the next frame with
//! `Tx::wake_after`; with none alive nothing is armed and the overlay draws nothing.

use plodo_core::emoji::PALETTE;
use plodo_core::particles::{Particle, Rng, pose};
use rune::{Cx, El, Image, ImageCache, Live, Tx, Waker, el};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Timing of the two hot functions, read and reset once a second by the reporter (diagnostic only).
pub struct HotStats {
    pub view_count: AtomicU64,
    pub view_total_ns: AtomicU64,
    pub view_max_ns: AtomicU64,
    pub poll_count: AtomicU64,
    pub poll_total_ns: AtomicU64,
    pub poll_max_ns: AtomicU64,
}
pub static HOT: HotStats = HotStats {
    view_count: AtomicU64::new(0),
    view_total_ns: AtomicU64::new(0),
    view_max_ns: AtomicU64::new(0),
    poll_count: AtomicU64::new(0),
    poll_total_ns: AtomicU64::new(0),
    poll_max_ns: AtomicU64::new(0),
};

impl HotStats {
    fn add(count: &AtomicU64, total: &AtomicU64, max: &AtomicU64, ns: u64) {
        count.fetch_add(1, Ordering::Relaxed);
        total.fetch_add(ns, Ordering::Relaxed);
        max.fetch_max(ns, Ordering::Relaxed);
    }
    /// One line for the last second, then reset.
    pub fn take_summary(&self) -> String {
        let g = |a: &AtomicU64| a.swap(0, Ordering::Relaxed);
        let (vc, vt, vm) = (
            g(&self.view_count),
            g(&self.view_total_ns),
            g(&self.view_max_ns),
        );
        let (pc, pt, pm) = (
            g(&self.poll_count),
            g(&self.poll_total_ns),
            g(&self.poll_max_ns),
        );
        let ms = |ns: u64| ns as f64 / 1e6;
        format!(
            "view {vc}x mean {:.2} max {:.2} ms; poll {pc}x mean {:.3} max {:.2} ms",
            if vc > 0 { ms(vt) / vc as f64 } else { 0.0 },
            ms(vm),
            if pc > 0 { ms(pt) / pc as f64 } else { 0.0 },
            ms(pm)
        )
    }
}

/// Experiment: native emoji text (`P3_NATIVE=1`) and animated opacity (`P3_OPACITY=1`).
fn flag(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// Experiment only: `P3_SCALE_MULT` multiplies every sprite's scale (pool mode), to tell fill-rate from other costs.
fn scale_mult() -> f32 {
    static M: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *M.get_or_init(|| {
        std::env::var("P3_SCALE_MULT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0)
    })
}

/// Edge of a sprite element in points (the 144 px Twemoji bitmap is drawn at 72 pt).
pub const SPRITE_PT: f32 = 72.0;

/// The eight palette bitmaps, embedded at compile time, in `PALETTE` order.
static PNGS: [&[u8]; 8] = [
    include_bytes!("../../../assets/twemoji/png144/1f44d.png"),
    include_bytes!("../../../assets/twemoji/png144/2764.png"),
    include_bytes!("../../../assets/twemoji/png144/1f44f.png"),
    include_bytes!("../../../assets/twemoji/png144/1f389.png"),
    include_bytes!("../../../assets/twemoji/png144/1f602.png"),
    include_bytes!("../../../assets/twemoji/png144/1f92f.png"),
    include_bytes!("../../../assets/twemoji/png144/1f914.png"),
    include_bytes!("../../../assets/twemoji/png144/1f44e.png"),
];

/// One live particle: the model plus the two live values its element is bound to.
pub struct Sprite {
    pub key: String,
    /// Index into `PALETTE` and the bitmap list.
    pub emoji: usize,
    pub model: Particle,
    pub offset: Live<[f32; 2]>,
    pub scale: Live<f32>,
    /// Experiment: animated opacity (`P3_OPACITY=1`).
    pub opacity: Live<f32>,
    /// Experiment: tilt (`P3_ROTATE=1`).
    pub rotation: Live<f32>,
}

/// State of the overlay.
pub struct Sprites {
    pub sprites: Vec<Sprite>,
    next_id: u64,
    rng: Rng,
    /// Overlay size in points.
    pub size: (f32, f32),
    /// Delay of the next timed poll while particles live (`ZERO` = next frame).
    pub wake: Duration,
    cache: Option<ImageCache>,
    images: Vec<Image>,
    /// Pool mode: the elements are built once and a finished sprite restarts in place, so the view never changes after the
    /// first frame (no per-frame rebuild and commit of hundreds of nodes).
    pub pool: bool,
    /// Pool mode: how many sprites the pool holds (the adaptive throttle moves it).
    pub target: usize,
    /// Experiment: time of the last update of the live values (`P3_HZ`).
    pub last_update: f64,
}

impl Sprites {
    pub fn new(size: (f32, f32), seed: u64, wake: Duration) -> Self {
        Self {
            sprites: Vec::new(),
            next_id: 0,
            rng: Rng::new(seed),
            size,
            wake,
            cache: None,
            images: Vec::new(),
            pool: false,
            target: 0,
            last_update: f64::NEG_INFINITY,
        }
    }

    /// Pool mode: sets the number of sprites; `poll` adds or drops sprites to match (the view re-runs once).
    pub fn set_target(&mut self, target: usize) {
        self.target = target;
    }

    /// `new` in pool mode.
    pub fn new_pooled(size: (f32, f32), seed: u64, wake: Duration) -> Self {
        Self {
            pool: true,
            ..Self::new(size, seed, wake)
        }
    }

    /// Number of live sprites.
    pub fn len(&self) -> usize {
        self.sprites.len()
    }

    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
    }

    /// Spawns one particle at time `t` (the overlay clock) with the next three random numbers.
    pub fn spawn(&mut self, t: f64) {
        let (u0, u1, u2, u3) = (
            self.rng.next_f64(),
            self.rng.next_f64(),
            self.rng.next_f64(),
            self.rng.next_f64(),
        );
        let emoji = ((u0 * PALETTE.len() as f64) as usize).min(PALETTE.len() - 1);
        let model = Particle::spawn(
            PALETTE[emoji].id,
            t,
            f64::from(self.size.0),
            f64::from(self.size.1),
            u1,
            u2,
            u3,
        );
        let start = pose(&model, t);
        let (x, y, s) = start.map_or((model.x0, model.y0, 1.0), |p| (p.x, p.y, p.scale));
        let sprite = Sprite {
            key: format!("s{}", self.next_id),
            emoji,
            model,
            offset: Live::new([x as f32 - SPRITE_PT / 2.0, y as f32 - SPRITE_PT / 2.0]),
            scale: Live::new(s as f32),
            opacity: Live::new(1.0),
            rotation: Live::new(0.0),
        };
        self.next_id += 1;
        self.sprites.push(sprite);
    }

    /// The feeder's job: tops the overlay up to `target` sprites with `n` new ones at most, and
    /// starts the frame loop. Runs inside `OverlayHandle::update`.
    pub fn feed(&mut self, n: usize, target: usize, tx: &mut Tx) {
        if self.pool {
            self.target = target;
            if self.sprites.is_empty() {
                // Fill the pool once, each sprite a random way through its flight, so they do not die in one wave.
                let life = mean_lifetime_s(self.size.1);
                let t = tx.clock();
                for _ in 0..target {
                    let back = self.rng.next_f64() * life;
                    self.spawn(t - back);
                }
            }
            tx.wake_after(Duration::ZERO);
            return;
        }
        let room = target.saturating_sub(self.sprites.len());
        let t = tx.clock();
        for _ in 0..n.min(room) {
            self.spawn(t);
        }
        if !self.sprites.is_empty() {
            tx.wake_after(Duration::ZERO);
        }
    }
}

/// `AppSpec::setup` / `OverlaySpec::setup`: decodes the bitmaps (off the UI thread; the waker draws
/// the frame when one is ready).
pub fn setup(s: &mut Sprites, waker: Waker) {
    let cache = ImageCache::new(waker);
    s.images = PNGS.iter().map(|bytes| cache.load(*bytes)).collect();
    s.cache = Some(cache);
}

/// The view of plan 7.3: no fill on the root (stays transparent), one element per particle.
pub fn view(s: &Sprites, _: &mut Cx<Sprites>) -> El {
    let started = Instant::now();
    let el = view_inner(s);
    HotStats::add(
        &HOT.view_count,
        &HOT.view_total_ns,
        &HOT.view_max_ns,
        started.elapsed().as_nanos() as u64,
    );
    el
}

fn view_inner(s: &Sprites) -> El {
    let mut root = el().w_full().h_full();
    for p in &s.sprites {
        let mut sprite = el()
            .key(p.key.as_str())
            .size(SPRITE_PT, SPRITE_PT)
            .pin(Some(0.0), Some(0.0), None, None)
            .live_offset(&p.offset)
            .live_scale(&p.scale);
        if flag("P3_OPACITY") {
            sprite = sprite.live_opacity(&p.opacity);
        }
        if flag("P3_ROTATE") {
            sprite = sprite.live_rotation(&p.rotation);
        }
        if flag("P3_NATIVE") {
            sprite = sprite.items_center().justify_center().child(
                rune::text(PALETTE[p.emoji].id.to_string())
                    .font(rune::tok::TextStyle::new(SPRITE_PT * 1.1, 400.0))
                    .nowrap(),
            );
        } else if let Some(image) = s.images.get(p.emoji) {
            sprite = sprite.pixels(image.pixels());
        }
        root = root.child(sprite);
    }
    root
}

/// `poll`: moves every sprite to its pose at `t`, drops the ones past their end, and arms the next
/// wake only while some are left. Returns true when the list changed (the view must re-run).
pub fn poll(s: &mut Sprites, t: f64, tx: &mut Tx) -> bool {
    let started = Instant::now();
    let changed = poll_inner(s, t, tx);
    HotStats::add(
        &HOT.poll_count,
        &HOT.poll_total_ns,
        &HOT.poll_max_ns,
        started.elapsed().as_nanos() as u64,
    );
    changed
}

fn poll_inner(s: &mut Sprites, t: f64, tx: &mut Tx) -> bool {
    if s.pool {
        // Experiment: update the live values only every 1/P3_HZ seconds; in between nothing changes, so no frame is
        // drawn, and the next wake is set for the moment the next update is due.
        if let Some(hz) = std::env::var("P3_HZ").ok().and_then(|v| v.parse::<f64>().ok()) {
            let interval = 1.0 / hz;
            if t - s.last_update < interval - 0.002 {
                tx.wake_after(Duration::from_secs_f64((interval - (t - s.last_update)).max(0.001)));
                return false;
            }
            s.last_update = t;
        }
        let (w, h) = (f64::from(s.size.0), f64::from(s.size.1));
        let before = s.sprites.len();
        if s.target > 0 && s.sprites.len() > s.target {
            s.sprites.truncate(s.target);
        }
        while s.target > 0 && s.sprites.len() < s.target && !s.sprites.is_empty() {
            let back = s.rng.next_f64() * mean_lifetime_s(s.size.1);
            s.spawn(t - back);
        }
        let changed = s.sprites.len() != before;
        for p in &mut s.sprites {
            let pose_now = match pose(&p.model, t) {
                Some(pose) => Some(pose),
                None => {
                    // Finished: restart in place with a new flight.
                    let (u1, u2, u3) = (s.rng.next_f64(), s.rng.next_f64(), s.rng.next_f64());
                    p.model = Particle::spawn(PALETTE[p.emoji].id, t, w, h, u1, u2, u3);
                    pose(&p.model, t)
                }
            };
            if let Some(pose) = pose_now {
                p.offset.set([
                    pose.x as f32 - SPRITE_PT / 2.0,
                    pose.y as f32 - SPRITE_PT / 2.0,
                ]);
                p.scale.set(pose.scale as f32 * scale_mult());
                if flag("P3_ROTATE") {
                    p.rotation.set(((t * 2.1 + p.model.x0).sin() * 0.2) as f32);
                }
                if flag("P3_OPACITY") {
                    p.opacity.set((1.0 - (t * 0.37 + p.model.x0).sin().abs() * 0.5) as f32);
                }
            }
        }
        if !s.sprites.is_empty() {
            tx.wake_after(s.wake);
        }
        return changed;
    }
    let before = s.sprites.len();
    s.sprites.retain(|p| match pose(&p.model, t) {
        Some(pose) => {
            p.offset.set([
                pose.x as f32 - SPRITE_PT / 2.0,
                pose.y as f32 - SPRITE_PT / 2.0,
            ]);
            p.scale.set(pose.scale as f32);
            true
        }
        None => false,
    });
    if !s.sprites.is_empty() {
        tx.wake_after(s.wake);
    }
    s.sprites.len() != before
}

/// Seconds a mean sprite lives on an overlay of height `h` points: `y` falls from `h` with
/// `vy = -0.5` and gravity `-0.1` per frame^2 until it leaves the top, or until `scale < 0.1`
/// (229 frames), whichever comes first. The feeder spawns `target / lifetime` sprites a second.
pub fn mean_lifetime_s(h: f32) -> f64 {
    use plodo_core::particles::{MIN_SCALE, REFERENCE_FPS, SCALE_PER_FRAME};
    let h = f64::from(h);
    // h - 0.5 n - 0.05 n^2 = 0
    let n_top = (-0.5 + (0.25 + 0.2 * h).sqrt()) / 0.1;
    let n_scale = MIN_SCALE.ln() / SCALE_PER_FRAME.ln();
    n_top.min(n_scale) / REFERENCE_FPS
}

/// First line of a timestamp file.
pub fn header_line(app: &str, sprites: u32, width: f64, height: f64, scale: f64) -> String {
    format!(
        "# plodo-frames v1 app={app} sprites={sprites} width={width} height={height} scale={scale}"
    )
}

/// The whole timestamp file: header, then one line per drawn frame.
pub fn file_text(header: &str, frames_ms: &[f64]) -> String {
    let mut out = String::with_capacity(header.len() + frames_ms.len() * 10 + 2);
    out.push_str(header);
    out.push('\n');
    for t in frames_ms {
        out.push_str(&format!("{t:.3}\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{App, AppSpec, Env, Runtime};

    const SIZE: (f32, f32) = (400.0, 300.0);
    const DT: f64 = 1.0 / 60.0;

    fn spec() -> AppSpec<Sprites> {
        AppSpec {
            setup: Some(setup),
            poll: Some(poll),
            ..AppSpec::new(
                "p3-sprites-test",
                SIZE,
                || Sprites::new((400.0, 300.0), 7, Duration::ZERO),
                view,
            )
        }
    }

    fn runtime() -> Runtime<Sprites> {
        let mut rt = App::new(spec()).headless_runtime(SIZE, Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    /// Where the runtime puts the sprite with `key` (centre, in points).
    fn centre(rt: &Runtime<Sprites>, key: &str) -> Option<(f32, f32)> {
        rt.find(key)
    }

    #[test]
    fn five_sprites_sit_where_the_model_says_and_end_when_it_ends() {
        let mut rt = runtime();
        // five particles spawn at the clock of this update (t = 0)
        rt.update(|s, tx| s.feed(5, 5, tx));
        let mut models: Vec<(String, Particle)> = Vec::new();
        rt.update(|s, _| models.extend(s.sprites.iter().map(|p| (p.key.clone(), p.model.clone()))));
        assert_eq!(models.len(), 5);

        let mut checked = 0;
        let mut gone = std::collections::HashSet::new();
        for frame in 1..=300 {
            rt.frame(DT);
            let t = rt.clock();
            for (key, model) in &models {
                match (pose(model, t), centre(&rt, key)) {
                    (Some(p), Some((x, y))) => {
                        assert!(
                            (f64::from(x) - p.x).abs() <= 0.5 && (f64::from(y) - p.y).abs() <= 0.5,
                            "frame {frame} {key}: runtime ({x}, {y}) vs model ({}, {})",
                            p.x,
                            p.y
                        );
                        checked += 1;
                    }
                    (None, None) => {
                        gone.insert(key.clone());
                    }
                    (Some(p), None) => {
                        // the poll culls at the first frame whose pose is None; a model that is alive
                        // here must still have an element
                        panic!(
                            "frame {frame} {key}: model alive at ({}, {}) but no element",
                            p.x, p.y
                        )
                    }
                    (None, Some(c)) => {
                        panic!("frame {frame} {key}: model ended but the element is at {c:?}")
                    }
                }
            }
        }
        assert!(checked >= 5 * 30, "only {checked} positions compared");
        assert_eq!(
            gone.len(),
            5,
            "every particle past its end must be gone after 5 s"
        );
    }

    #[test]
    fn scale_follows_the_model_too() {
        // the element grows or shrinks about its centre: compare the scale Live value itself
        let mut rt = runtime();
        rt.update(|s, tx| s.feed(3, 3, tx));
        for _ in 0..30 {
            rt.frame(DT);
        }
        let t = rt.clock();
        let mut seen = 0;
        rt.update(|s, _| {
            for p in &s.sprites {
                let want = pose(&p.model, t).map(|p| p.scale as f32);
                if let Some(want) = want {
                    // 30 frames in, the last poll ran at most one frame ago
                    assert!(
                        (p.scale.get() - want).abs() < 0.02,
                        "{} vs {want}",
                        p.scale.get()
                    );
                    seen += 1;
                }
            }
        });
        assert!(seen > 0);
    }

    #[test]
    fn no_wake_is_armed_when_the_list_is_empty() {
        let mut rt = runtime();
        rt.frame(DT);
        assert!(
            rt.next_wake().is_none(),
            "empty overlay must arm nothing: {:?}",
            rt.next_wake()
        );
        // feed a few: a wake appears
        rt.update(|s, tx| s.feed(2, 2, tx));
        rt.frame(DT);
        assert!(rt.next_wake().is_some(), "a live sprite must arm a wake");
        // run until they are culled: the wake disappears again
        for _ in 0..400 {
            rt.frame(DT);
        }
        assert!(rt.find("s0").is_none() && rt.find("s1").is_none());
        assert!(
            rt.next_wake().is_none(),
            "after the last cull nothing is armed: {:?}",
            rt.next_wake()
        );
    }

    #[test]
    fn feed_keeps_the_target_and_no_more() {
        let mut rt = runtime();
        rt.update(|s, tx| s.feed(100, 40, tx));
        rt.update(|s, tx| {
            assert_eq!(s.len(), 40);
            s.feed(10, 40, tx);
            assert_eq!(s.len(), 40);
        });
    }

    #[test]
    fn lifetime_matches_the_baseline_estimate() {
        // baseline README: about 150 frames on 1080 px, capped at 230 by the scale rule
        let n = mean_lifetime_s(1080.0) * 60.0;
        assert!((140.0..160.0).contains(&n), "{n}");
        assert!((mean_lifetime_s(100_000.0) * 60.0 - 229.1).abs() < 1.0);
    }

    #[test]
    fn written_file_is_read_by_frame_check() {
        let header = header_line("rune-p3", 300, 1920.0, 1080.0, 1.0);
        let text = file_text(&header, &[10.0, 26.7, 43.3]);
        let rec = frame_check::parse(&text).expect("frame-check parses what p3-sprites writes");
        assert_eq!(rec.header.app, "rune-p3");
        assert_eq!(rec.header.sprites, 300);
        assert_eq!(rec.header.width, 1920.0);
        assert_eq!(rec.frames_ms, vec![10.0, 26.7, 43.3]);
    }

    #[test]
    fn all_eight_bitmaps_decode() {
        let mut rt = runtime();
        let mut sizes = Vec::new();
        rt.update(|s, _| {
            sizes.extend(
                s.images
                    .iter()
                    .map(|i| i.wait().map_err(|e| format!("{e:?}"))),
            )
        });
        assert_eq!(sizes.len(), 8);
        assert!(sizes.iter().all(|r| *r == Ok([144, 144])), "{sizes:?}");
    }
}
