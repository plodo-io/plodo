//! The celebration overlay: one element per live emoji particle, moved every frame through `Live`
//! values, so the view is rebuilt only when a particle is added or removed.
//!
//! The motion is the pure model of `plodo_core::particles` (`pose`); this module is the Rune side.
//! While nothing is alive no frame is asked for (bug B5: the old app looped for ever).

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use plodo_core::layout::{Layout, glow_rgb};
use plodo_core::motion::{Flight, GLOW_LIFE_S, RANDOMS, flight_pose, glow_opacity};
use plodo_core::particles::{DEFAULT_CAP, Rng};
use rune::tok::TextStyle;
use rune::{Cx, El, Live, Pixels, SurfaceFit, Tx, el, text};

use crate::components::emoji::{emoji_pixels, native as native_emoji};
use glow::Side;

mod glow;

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
    /// The band slides along its edge while it lives.
    drift: Live<[f32; 2]>,
}

/// Most glows alive at once: a burst of votes must not turn the edge into a solid band.
const MAX_GLOWS: usize = 12;
/// Colours the frame round the screen flows through at most.
const FRAME_COLOURS: usize = 4;
/// How far a band slides along its edge, in points.
const DRIFT_PT: f32 = 90.0;

/// Depth of a reaction's band in points for a surface of `size`.
fn glow_depth(size: (f32, f32)) -> f32 {
    (size.0.min(size.1) * 0.15).clamp(96.0, 200.0)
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
    /// Where the reactions come from.
    layout: Layout,
    /// Whether a reaction glows at the screen edge where it enters.
    glow: bool,
    glows: Vec<Glow>,
    /// The frame round the screen while there are glows: a band for each side, and its strength.
    frame: Vec<(Side, Pixels)>,
    frame_opacity: Live<f32>,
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
            glow: false,
            glows: Vec::new(),
            frame: Vec::new(),
            frame_opacity: Live::new(0.0),
        }
    }

    /// Sets the layout and the edge glow for the reactions that spawn from now on.
    pub fn set_look(&mut self, layout: Layout, glow: bool) {
        self.layout = layout;
        self.glow = glow;
        if !glow {
            self.clear_glows();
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
        if self.glow && !still {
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
                band: glow::band(&[before, rgb, rgb], side, glow::RIM, glow::BLOOM, true),
                opacity: Live::new(0.0),
                drift: Live::new([0.0, 0.0]),
            });
            let over = self.glows.len().saturating_sub(MAX_GLOWS);
            self.glows.drain(..over);
            self.light_frame();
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
        self.trim();
        let over = self.sprites.len().saturating_sub(self.limit());
        self.sprites.drain(..over);
        tx.wake_after(Duration::ZERO);
        true
    }

    /// Colours the frame with the latest reactions, newest first.
    fn light_frame(&mut self) {
        let mut colours = Vec::new();
        for g in self.glows.iter().rev() {
            if !colours.contains(&g.rgb) && colours.len() < FRAME_COLOURS {
                colours.push(g.rgb);
            }
        }
        // The soft blue closes the loop when there is only one colour to flow.
        if colours.len() == 1 {
            colours.push(glow_rgb(""));
        }
        let back: Vec<_> = colours.iter().rev().copied().collect();
        self.frame = Side::ALL
            .into_iter()
            .map(|side| {
                // Opposite sides run against each other, so the colours go round.
                let run = match side {
                    Side::Top | Side::Right => &colours,
                    Side::Bottom | Side::Left => &back,
                };
                let band = glow::band(run, side, glow::FRAME_RIM, glow::FRAME_BLOOM, false);
                (side, band)
            })
            .collect();
    }

    fn clear_glows(&mut self) {
        self.glows.clear();
        self.frame.clear();
        self.frame_opacity.set(0.0);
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
        self.clear_glows();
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
    let depth = glow_depth(c.size);
    for (side, band) in &c.frame {
        let thin = depth * 0.3;
        let (size, at) = match side {
            Side::Top => ((w, thin), (0.0, 0.0)),
            Side::Bottom => ((w, thin), (0.0, h - thin)),
            Side::Left => ((thin, h), (0.0, 0.0)),
            Side::Right => ((thin, h), (w - thin, 0.0)),
        };
        root = root.child(
            el().key(format!("glow-frame-{side:?}"))
                .size(size.0, size.1)
                .pin(Some(at.0), Some(at.1), None, None)
                .inert()
                .a11y_hidden()
                .pixels_fit(band, SurfaceFit::Stretch)
                .live_opacity(&c.frame_opacity),
        );
    }
    for g in &c.glows {
        let length = if g.side.horizontal() { w } else { h } * 0.45;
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
                .live_offset(&g.drift)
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
    let size = c.size;
    let mut strongest = 0.0f32;
    c.glows.retain(|g| match glow_opacity(t - g.t_spawn) {
        Some(o) => {
            g.opacity.set(o as f32);
            strongest = strongest.max(o as f32);
            // Towards the middle of its edge, slowing down.
            let life = ((t - g.t_spawn) / GLOW_LIFE_S).clamp(0.0, 1.0) as f32;
            let slide = DRIFT_PT * (1.0 - (1.0 - life).powi(3));
            g.drift.set(if g.side.horizontal() {
                [slide.copysign(size.0 / 2.0 - g.at.0), 0.0]
            } else {
                [0.0, slide.copysign(size.1 / 2.0 - g.at.1)]
            });
            true
        }
        None => false,
    });
    c.frame_opacity.set(strongest);
    if c.glows.is_empty() {
        c.frame.clear();
    }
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
