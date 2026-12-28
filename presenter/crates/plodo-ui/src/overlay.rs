//! The celebration overlay: one element per live emoji particle, moved every frame through `Live`
//! values, so the view is rebuilt only when a particle is added or removed.
//!
//! The motion is the pure model of `plodo_core::particles` (`pose`); this module is the Rune side.
//! While nothing is alive no frame is asked for (bug B5: the old app looped for ever).

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use plodo_core::layout::{Layout, glow_rgb};
use plodo_core::motion::{Flight, RANDOMS, flight_pose, glow_opacity};
use plodo_core::particles::{DEFAULT_CAP, Rng};
use plodo_core::throttle::Admission;
use rune::tok::TextStyle;
use rune::{Cx, El, Live, Pixels, SurfaceFit, Tx, el, text};

use crate::components::emoji::{emoji_pixels, native as native_emoji};
use glow::Side;

pub(crate) mod glow;

/// Edge of a particle element in points: the largest flight is 1.3 times this (the 144 px Twemoji bitmap is drawn at this size).
pub const SPRITE_PT: f32 = 34.0;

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

/// The edge glow of one reaction: a band of light on the screen edge where it entered (see `glow`).
struct Glow {
    key: String,
    t_spawn: f64,
    /// Centre of the band: a point of the screen edge.
    at: (f32, f32),
    side: Side,
    rgb: (u8, u8, u8),
    band: Pixels,
    opacity: Live<f32>,
}

/// Most glows alive at once: a burst of votes must not turn the edge into a solid band.
const MAX_GLOWS: usize = 4;
/// Seconds between the starts of two glows. They are large, see-through layers: many at once make frames late.
const GLOW_GAP_S: f64 = 0.3;
/// Length along the edge and depth of a reaction's band in points for a surface of `size`: about the room the emoji
/// takes as it comes in, not the whole edge.
fn glow_extent(size: (f32, f32)) -> (f32, f32) {
    let short = size.0.min(size.1);
    (
        (short * 0.24).clamp(150.0, 280.0),
        (short * 0.24).clamp(170.0, 300.0),
    )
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

/// New emoji that may start at once, when the screen has been quiet.
pub const BURST: usize = 40;
/// Roughly how long an emoji flies. A full screen lets a new one in this often per place, so none is pushed out.
const MEAN_LIFE_S: f64 = 3.0;

type GlowImage = (Side, (u8, u8, u8), (u8, u8, u8));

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
    /// Where the reactions come from.
    layout: Layout,
    /// Whether a reaction glows at the screen edge where it enters.
    glow: bool,
    /// Whether the machine keeps up well enough to draw it (the throttle says).
    glow_room: bool,
    glows: Vec<Glow>,
    admission: Admission,
    /// Glow images by side and colours: there are few, and making one for every reaction costs more than the reaction.
    images: HashMap<GlowImage, Pixels>,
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
            layout: Layout::default(),
            glow: true,
            glow_room: true,
            glows: Vec::new(),
            admission: Admission::new(BURST),
            images: HashMap::new(),
        }
    }

    /// Sets the layout and the edge glow for the reactions that spawn from now on.
    pub fn set_look(&mut self, layout: Layout, glow: bool) {
        self.layout = layout;
        self.glow = glow;
        if !glow {
            self.glows.clear();
        }
    }

    /// The layout in force.
    pub fn layout(&self) -> Layout {
        self.layout
    }

    /// Whether the edge glow is on.
    pub fn glow(&self) -> bool {
        self.glow
    }

    /// Number of live glows.
    pub fn glow_count(&self) -> usize {
        self.glows.len()
    }

    /// The throttle's word on whether new glows may start. Those on screen fade as they would.
    pub fn set_glow_room(&mut self, room: bool) {
        self.glow_room = room;
    }

    /// Number of glow images made so far.
    pub fn glow_images(&self) -> usize {
        self.images.len()
    }

    /// Sets reduced motion by hand. Not needed in the app: `view` reads `Cx::is_reduced_motion()`
    /// on every build, and the first build comes before the first vote.
    pub fn set_reduced_motion(&mut self, on: bool) {
        self.reduced.set(on);
    }

    /// Spawns one particle for emoji `id` at the clock of `tx` and arms the first frame.
    /// An unknown id does nothing and returns false. So does a reaction that comes when the screen is full or faster
    /// than the screen empties: what is in flight is left to finish.
    pub fn spawn(&mut self, id: &str, tx: &mut Tx) -> bool {
        if emoji_pixels(id).is_none() {
            return false;
        }
        let t = tx.clock();
        let limit = self.limit();
        if self.sprites.len() >= limit || !self.admission.take(t, limit as f64 / MEAN_LIFE_S) {
            return false;
        }
        let mut r = [0.0; RANDOMS];
        for v in &mut r {
            *v = self.rng.next_f64();
        }
        let model = Flight::spawn(
            id,
            t,
            f64::from(self.size.0),
            f64::from(self.size.1),
            self.layout,
            r,
        );
        let still = self.reduced.get();
        let (x, y, s, o, rot) = if still {
            (model.x0, model.y0, 1.0, 0.0, 0.0)
        } else {
            flight_pose(&model, t).map_or((model.x0, model.y0, 0.0, 0.0, 0.0), |p| {
                (p.x, p.y, p.scale, p.opacity, p.rotation)
            })
        };
        let glow_due = self
            .glows
            .last()
            .is_none_or(|g| t - g.t_spawn >= GLOW_GAP_S);
        if self.glow && self.glow_room && !still && glow_due {
            let (ex, ey) = (model.edge.0 as f32, model.edge.1 as f32);
            let at = (ex, ey);
            let side = Side::of(at, self.size);
            let rgb = glow_rgb(id);
            // Flows from the colour that was there into its own, so neighbours run together.
            let before = self.glows.last().map_or(rgb, |g| g.rgb);
            self.glows.push(Glow {
                key: format!("glow-{}", self.next_id),
                t_spawn: t,
                at,
                side,
                rgb,
                band: self
                    .images
                    .entry((side, before, rgb))
                    .or_insert_with(|| {
                        glow::band(&[before, rgb, rgb], side, glow::RIM, glow::BLOOM)
                    })
                    .clone(),
                opacity: Live::new(0.0),
            });
            let over = self.glows.len().saturating_sub(MAX_GLOWS);
            self.glows.drain(..over);
        }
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
        tx.wake_after(Duration::ZERO);
        true
    }

    /// Makes the newest particle `seconds` older. For posed pictures (the store screenshots), where the clock stands
    /// still and everything would otherwise have come in at once.
    pub fn backdate_last(&mut self, seconds: f64) {
        if let Some(p) = self.sprites.last_mut() {
            p.model.t_spawn -= seconds;
        }
        if let Some(g) = self.glows.last_mut() {
            g.t_spawn -= seconds;
        }
    }

    fn trim(&mut self) {
        let over = self.sprites.len().saturating_sub(self.cap);
        self.sprites.drain(..over);
    }

    /// Sets the soft limit (at least 1): no new emoji start while this many fly, and fewer a second after. Nothing
    /// vanishes at once. Never above the cap.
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
        self.glows.clear();
        self.admission = Admission::new(BURST);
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
    let (w, h) = c.size;
    let (length, depth) = glow_extent(c.size);
    for g in &c.glows {
        let (size, at) = match g.side {
            Side::Top => ((length, depth), (g.at.0 - length / 2.0, 0.0)),
            Side::Bottom => ((length, depth), (g.at.0 - length / 2.0, h - depth)),
            Side::Left => ((depth, length), (0.0, g.at.1 - length / 2.0)),
            Side::Right => ((depth, length), (w - depth, g.at.1 - length / 2.0)),
        };
        root = root.child(
            el().key(g.key.as_str())
                .size(size.0, size.1)
                .pin(Some(at.0), Some(at.1), None, None)
                .inert()
                .a11y_hidden()
                .pixels_fit(&g.band, SurfaceFit::Stretch)
                .live_opacity(&g.opacity),
        );
    }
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
    let before = c.sprites.len() + c.glows.len();
    c.glows.retain(|g| match glow_opacity(t - g.t_spawn) {
        Some(o) => {
            g.opacity.set(o as f32);
            true
        }
        None => false,
    });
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
    if !c.sprites.is_empty() || !c.glows.is_empty() {
        tx.wake_after(Duration::ZERO);
    }
    c.sprites.len() + c.glows.len() != before
}

#[cfg(test)]
mod tests;
