//! The celebration overlay: one element per live emoji particle, moved every frame through `Live`
//! values, so the view is rebuilt only when a particle is added or removed.
//!
//! The motion is the pure model of `plodo_core::particles` (`pose`); this module is the Rune side.
//! While nothing is alive no frame is asked for (bug B5: the old app looped for ever).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use plodo_core::motion::{Flight, RANDOMS, flight_pose};
use plodo_core::particles::{DEFAULT_CAP, Rng};
use rune::tok::TextStyle;
use rune::{Cx, El, Live, Tx, el, text};

use crate::components::emoji::{emoji_pixels, native as native_emoji};

/// Edge of a particle element in points: the largest flight is 1.3 times this (the 144 px Twemoji bitmap is drawn at this size).
pub const SPRITE_PT: f32 = 56.0;

/// Share of a sprite's box that its native emoji font takes (see `components::emoji`).
const NATIVE_FONT_SHARE: f32 = 1.1;

/// One live particle: the model and the two live values its element is bound to.
struct Sprite {
    key: String,
    model: Flight,
    offset: Live<[f32; 2]>,
    scale: Live<f32>,
    opacity: Live<f32>,
    rotation: Live<f32>,
    /// Reduced motion when it spawned: the particle stays at its spawn point and only fades.
    still: bool,
}

/// Seconds a reduced-motion emoji lives (fade in to half, fade out to the end).
// OPEN: the plan gives only the cap of 600 ms; the linear in-and-out curve is chosen here.
pub const REDUCED_LIFE_S: f64 = 0.6;

/// Opacity of a still emoji `age` seconds after spawn; `None` once it is gone.
fn still_opacity(age: f64) -> Option<f32> {
    if !(0.0..REDUCED_LIFE_S).contains(&age) {
        return None;
    }
    let half = REDUCED_LIFE_S / 2.0;
    Some((1.0 - (age - half).abs() / half) as f32)
}

/// State of the overlay.
pub struct Celebration {
    sprites: Vec<Sprite>,
    cap: usize,
    /// Soft limit under the cap (the adaptive throttle moves it): applies to new spawns, never trims by itself.
    limit: usize,
    next_id: u64,
    rng: Rng,
    size: (f32, f32),
    builds: Rc<Cell<u32>>,
    /// The reduced-motion setting as `view` last saw it (or `set_reduced_motion` set it).
    reduced: Cell<bool>,
}

impl Celebration {
    /// An empty overlay of `size` points; `seed` fixes the random source.
    pub fn new(size: (f32, f32), seed: u64) -> Self {
        Self {
            sprites: Vec::new(),
            cap: DEFAULT_CAP,
            limit: DEFAULT_CAP,
            next_id: 0,
            rng: Rng::new(seed),
            size,
            builds: Rc::new(Cell::new(0)),
            reduced: Cell::new(false),
        }
    }

    /// Sets reduced motion by hand. Not needed in the app: `view` reads `Cx::is_reduced_motion()`
    /// on every build, and the first build comes before the first vote.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced.set(on);
    }

    /// Spawns one particle for emoji `id` at the clock of `tx` and arms the first frame.
    /// An unknown id does nothing and returns false. Above the cap the oldest particle goes (B7).
    pub fn spawn(&mut self, id: &str, tx: &mut Tx) -> bool {
        if emoji_pixels(id).is_none() {
            return false;
        }
        let t = tx.clock();
        let mut r = [0.0; RANDOMS];
        for v in &mut r {
            *v = self.rng.next_f64();
        }
        let model = Flight::spawn(id, t, f64::from(self.size.0), f64::from(self.size.1), r);
        let still = self.reduced.get();
        let (x, y, s, o, rot) = if still {
            (model.x0, model.y0, 1.0, 0.0, 0.0)
        } else {
            flight_pose(&model, t).map_or((model.x0, model.y0, 0.0, 0.0, 0.0), |p| {
                (p.x, p.y, p.scale, p.opacity, p.rotation)
            })
        };
        self.sprites.push(Sprite {
            key: format!("celebration-{}", self.next_id),
            model,
            offset: Live::new(top_left(x, y)),
            scale: Live::new(s as f32),
            opacity: Live::new(o as f32),
            rotation: Live::new(rot as f32),
            still,
        });
        self.next_id += 1;
        self.trim();
        let over = self.sprites.len().saturating_sub(self.limit());
        self.sprites.drain(..over);
        tx.wake_after(Duration::ZERO);
        true
    }

    fn trim(&mut self) {
        let over = self.sprites.len().saturating_sub(self.cap);
        self.sprites.drain(..over);
    }

    /// Sets the soft limit (at least 1): while particles live the next spawns drop the oldest above it, so a lowered
    /// limit takes effect as new votes arrive and nothing vanishes at once. Never above the cap.
    pub fn set_limit(&mut self, limit: usize) {
        self.limit = limit.max(1);
    }

    /// The soft limit in force (the lower of it and the cap).
    pub fn limit(&self) -> usize {
        self.limit.min(self.cap)
    }

    /// Sets the size of the surface in points (affects particles spawned from now on).
    pub fn set_size(&mut self, size: (f32, f32)) {
        self.size = size;
    }

    /// Sets the cap (`DEFAULT_CAP`, or `CPU_PAINTER_CAP` without a GPU); the oldest go if over it.
    pub fn set_cap(&mut self, cap: usize) {
        self.cap = cap;
        self.trim();
    }

    /// Removes every particle.
    pub fn clear(&mut self) {
        self.sprites.clear();
    }

    /// Number of live particles.
    pub fn len(&self) -> usize {
        self.sprites.len()
    }

    /// True when no particle is alive.
    pub fn is_empty(&self) -> bool {
        self.sprites.is_empty()
    }

    /// A shared counter of how many times `view` ran; reading it does not disturb the runtime
    /// (tests count rebuilds with it).
    pub fn view_build_counter(&self) -> Rc<Cell<u32>> {
        Rc::clone(&self.builds)
    }
}

fn top_left(x: f64, y: f64) -> [f32; 2] {
    [x as f32 - SPRITE_PT / 2.0, y as f32 - SPRITE_PT / 2.0]
}

/// The view: a transparent root filling the surface and one pinned 72 pt element per particle,
/// bound to its `Live` offset and scale. Nothing in it is focusable, hit-testable or accessible.
pub fn view(c: &Celebration, cx: &mut Cx<Celebration>) -> El {
    c.builds.set(c.builds.get() + 1);
    c.reduced.set(cx.is_reduced_motion());
    let mut root = el().w_full().h_full().inert().a11y_hidden();
    for p in &c.sprites {
        let mut sprite = el()
            .key(p.key.as_str())
            .size(SPRITE_PT, SPRITE_PT)
            .pin(Some(0.0), Some(0.0), None, None)
            .live_offset(&p.offset)
            .live_scale(&p.scale)
            .live_opacity(&p.opacity)
            .live_rotation(&p.rotation);
        if native_emoji() {
            // The platform's own colour emoji, one large glyph scaled down by the element's live scale.
            sprite = sprite.items_center().justify_center().child(
                text(p.model.emoji.clone())
                    .font(TextStyle::new(SPRITE_PT * NATIVE_FONT_SHARE, 400.0))
                    .nowrap(),
            );
        } else if let Some(pixels) = emoji_pixels(&p.model.emoji) {
            sprite = sprite.pixels(pixels);
        }
        root = root.child(sprite);
    }
    root
}

/// Frame poll: culls the particles past their end, moves the others to their pose at `t`, and asks
/// for the next frame only while some are alive. Returns true only when a particle was removed
/// (the view must be rebuilt); additions are the caller's: `spawn` runs inside an update.
pub fn poll(c: &mut Celebration, t: f64, tx: &mut Tx) -> bool {
    let before = c.sprites.len();
    c.sprites.retain(|p| {
        if p.still {
            return match still_opacity(t - p.model.t_spawn) {
                Some(o) => {
                    p.opacity.set(o);
                    true
                }
                None => false,
            };
        }
        match flight_pose(&p.model, t) {
            Some(po) => {
                p.offset.set(top_left(po.x, po.y));
                p.scale.set(po.scale as f32);
                p.opacity.set(po.opacity as f32);
                p.rotation.set(po.rotation as f32);
                true
            }
            None => false,
        }
    });
    if !c.sprites.is_empty() {
        tx.wake_after(Duration::ZERO);
    }
    c.sprites.len() != before
}

#[cfg(test)]
mod tests;
