//! The edge glow, after the Siri glow on Apple's systems: a bright thin rim on the screen edge with a soft bloom inwards,
//! its colour flowing along the edge, and a fainter frame round the whole screen while reactions arrive. The colours are
//! the reactions' own.

use rune::Pixels;

/// Samples along the edge and into the screen. Small: the bitmap is stretched and smooth.
const ALONG: usize = 128;
const DEPTH: usize = 48;

/// Peak opacity of the rim and of the bloom, for one reaction's glow. The slide comes first.
pub const RIM: f32 = 0.66;
pub const BLOOM: f32 = 0.29;
/// The same for the frame round the screen.
pub const FRAME_RIM: f32 = 0.56;
pub const FRAME_BLOOM: f32 = 0.17;

/// The side of the screen a band lies on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    pub const ALL: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

    /// The side a point of the screen's edge is on.
    pub fn of(at: (f32, f32), size: (f32, f32)) -> Side {
        let distances = [at.1, size.1 - at.1, at.0, size.0 - at.0];
        Side::ALL
            .into_iter()
            .zip(distances)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(Side::Bottom, |(side, _)| side)
    }

    pub fn horizontal(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }
}

/// The colour at `u` (0 to 1) of an even gradient through `colours`.
fn mix(colours: &[(u8, u8, u8)], u: f32) -> [f32; 3] {
    let rgb = |c: (u8, u8, u8)| [f32::from(c.0), f32::from(c.1), f32::from(c.2)];
    let last = colours.len().saturating_sub(1);
    let at = u.clamp(0.0, 1.0) * last as f32;
    let i = at.floor() as usize;
    let a = rgb(colours.get(i).copied().unwrap_or_default());
    let b = rgb(colours.get((i + 1).min(last)).copied().unwrap_or_default());
    let t = at - i as f32;
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// A band on `side` running through `colours`, `rim` and `bloom` opaque at most. With `fade_ends` it dies away towards
/// both ends (one reaction); without, it keeps its strength (the frame).
pub fn band(colours: &[(u8, u8, u8)], side: Side, rim: f32, bloom: f32, fade_ends: bool) -> Pixels {
    let (width, height) = if side.horizontal() {
        (ALONG, DEPTH)
    } else {
        (DEPTH, ALONG)
    };
    let mut data = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let (i, j) = match side {
                Side::Top => (x, y),
                Side::Bottom => (x, height - 1 - y),
                Side::Left => (y, x),
                Side::Right => (y, width - 1 - x),
            };
            let u = i as f32 / (ALONG - 1) as f32;
            let v = j as f32 / (DEPTH - 1) as f32;
            let ends = if fade_ends {
                (std::f32::consts::PI * u).sin().max(0.0).powf(1.6)
            } else {
                1.0
            };
            // The rim is a few points deep; the bloom reaches the whole band and ends at nothing.
            let core = (-(v / 0.09).powi(2)).exp();
            let soft = (1.0 - v).powi(3);
            let alpha = ((rim * core + bloom * soft) * ends).min(1.0);
            // The rim is lit: nearer to white than its colour.
            let lit = 0.2 * core;
            for c in mix(colours, u) {
                data.push((c + (255.0 - c) * lit).round() as u8);
            }
            data.push((alpha * 255.0).round() as u8);
        }
    }
    Pixels::from_rgba(width as u32, height as u32, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_of_the_edge_knows_its_side() {
        let size = (400.0, 300.0);
        assert_eq!(Side::of((200.0, 0.0), size), Side::Top);
        assert_eq!(Side::of((300.0, 300.0), size), Side::Bottom);
        assert_eq!(Side::of((0.0, 150.0), size), Side::Left);
        assert_eq!(Side::of((400.0, 150.0), size), Side::Right);
    }

    #[test]
    fn the_gradient_runs_through_its_colours() {
        let colours = [(0, 0, 0), (200, 100, 0)];
        assert_eq!(mix(&colours, 0.0), [0.0, 0.0, 0.0]);
        assert_eq!(mix(&colours, 0.5), [100.0, 50.0, 0.0]);
        assert_eq!(mix(&colours, 1.0), [200.0, 100.0, 0.0]);
        assert_eq!(mix(&[(7, 7, 7)], 0.6), [7.0, 7.0, 7.0]);
    }
}
