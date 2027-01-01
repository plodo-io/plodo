//! The logo's glint: a soft diagonal band of light that crosses the logo once in a while, like light catching glass. It
//! is the only motion of the window at rest, so it is cheap on purpose: the band is one element moved by a `Live`
//! value, frames are drawn only during the 1.3 s of the crossing, and between crossings nothing is armed but one timer.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

use rune::{Color, El, Live, Tx, WakeKey, el};

/// Seconds between the starts of two crossings.
pub const PERIOD_S: f64 = 11.0;
/// Seconds one crossing takes.
pub const SWEEP_S: f64 = 1.3;
/// Seconds before the first crossing after start, so the window does not open mid-glint.
pub const FIRST_AT_S: f64 = 3.0;
/// The timer that starts the next crossing.
const WAKE: WakeKey = WakeKey::new(2);
/// Width of the band in px, and how far it leans (radians).
const BAND_W: f32 = 16.0;
const LEAN: f32 = 0.5;

/// The logo's width in px: the band travels from before its left edge to past its right edge.
const LOGO_W: f32 = 50.0;

fn live() -> &'static Live<[f32; 2]> {
    static L: OnceLock<Live<[f32; 2]>> = OnceLock::new();
    L.get_or_init(|| Live::new(PARKED))
}

/// Where the band waits between crossings: out of the logo box (which clips it).
const PARKED: [f32; 2] = [-100.0, 0.0];

fn at(p: f32) -> [f32; 2] {
    [-BAND_W + p * (LOGO_W + 2.0 * BAND_W), 0.0]
}

/// Progress of the crossing at time `t` (seconds on the window's clock): `Some(0..1)` during a crossing, `None` between.
#[must_use]
pub fn progress(t: f64) -> Option<f32> {
    let since = t - FIRST_AT_S;
    if !since.is_finite() || since < 0.0 {
        return None;
    }
    let phase = since % PERIOD_S;
    (phase < SWEEP_S).then(|| {
        // ease in and out, so the band accelerates into view and slows out of it
        let x = (phase / SWEEP_S) as f32;
        x * x * (3.0 - 2.0 * x)
    })
}

/// Seconds from `t` to the start of the next crossing.
#[must_use]
pub fn next_start(t: f64) -> f64 {
    let since = t - FIRST_AT_S;
    if since < 0.0 {
        FIRST_AT_S
    } else {
        FIRST_AT_S + ((since / PERIOD_S).floor() + 1.0) * PERIOD_S
    }
}

static REDUCED: AtomicBool = AtomicBool::new(false);

/// Records the system's Reduce Motion, as the last view run saw it.
pub fn set_reduced(on: bool) {
    REDUCED.store(on, Ordering::Relaxed);
}

/// Frame poll: moves the band while it crosses; between crossings parks it off the logo and arms the timer for the next
/// one. Returns false (it never changes the view). With Reduce Motion on (see [`set_reduced`]) there is no glint.
pub fn poll(t: f64, tx: &mut Tx) -> bool {
    if REDUCED.load(Ordering::Relaxed) {
        live().set(PARKED);
        tx.cancel_wake(WAKE);
        return false;
    }
    match progress(t) {
        Some(p) => {
            live().set(at(p));
            tx.wake_after(std::time::Duration::ZERO);
        }
        None => {
            live().set(PARKED);
            tx.wake_at_key(WAKE, next_start(t));
        }
    }
    false
}

// ---- the join card ------------------------------------------------------------------------------------
// The same light across the floating card with the join code: wider, slower and much fainter. It is tinted blue, so that
// it shows on the white too while the modules stay dark enough for a phone.

/// Seconds between the starts of two crossings of the card, one crossing, and before the first.
const CARD_PERIOD_S: f64 = 8.0;
const CARD_SWEEP_S: f64 = 2.2;
const CARD_FIRST_S: f64 = 1.5;
const CARD_WAKE: WakeKey = WakeKey::new(3);

fn card_live() -> &'static Live<[f32; 2]> {
    static L: OnceLock<Live<[f32; 2]>> = OnceLock::new();
    L.get_or_init(|| Live::new(CARD_PARKED))
}

const CARD_PARKED: [f32; 2] = [-4000.0, 0.0];
/// How far the crossing has come, and the card's width, for the next poll (it is not told the size).
static CARD_W: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn card_progress(t: f64) -> Option<f32> {
    let since = t - CARD_FIRST_S;
    if !since.is_finite() || since < 0.0 {
        return None;
    }
    let phase = since % CARD_PERIOD_S;
    (phase < CARD_SWEEP_S).then(|| {
        let x = (phase / CARD_SWEEP_S) as f32;
        x * x * (3.0 - 2.0 * x)
    })
}

/// Frame poll of the card's window: as [`poll`], for the card.
pub fn card_poll(t: f64, tx: &mut Tx) -> bool {
    let w = f32::from_bits(CARD_W.load(Ordering::Relaxed));
    if REDUCED.load(Ordering::Relaxed) {
        card_live().set(CARD_PARKED);
        tx.cancel_wake(CARD_WAKE);
    } else if let Some(p) = card_progress(t) {
        card_live().set([-1.5 * w + p * 3.0 * w, 0.0]);
        tx.wake_after(std::time::Duration::ZERO);
    } else {
        card_live().set(CARD_PARKED);
        let since = t - CARD_FIRST_S;
        let next = if since < 0.0 {
            CARD_FIRST_S
        } else {
            CARD_FIRST_S + ((since / CARD_PERIOD_S).floor() + 1.0) * CARD_PERIOD_S
        };
        tx.wake_at_key(CARD_WAKE, next);
    }
    false
}

/// How far the card's band leans (radians): less than the logo's, as the card is tall.
const CARD_LEAN: f32 = 0.3;

/// The band's box on a card of `w` by `h` points: the part that is seen, and the room its lean takes.
fn card_band_size(w: f32, h: f32) -> (f32, f32) {
    let tall = h * 1.4;
    (w * 0.35 + CARD_LEAN.tan() * tall, tall)
}

/// The band that crosses a card of `w` by `h` points; the card clips it. Inert and hidden from assistive technology.
#[must_use]
pub fn card_band(w: f32, h: f32) -> El {
    CARD_W.store(w.to_bits(), Ordering::Relaxed);
    let (bw, bh) = card_band_size(w, h);
    let tint = |a| Color::srgba_u8(150, 175, 255, a);
    el().key("join-window-shine")
        .size(bw, bh)
        .pin(Some(0.0), Some(-0.2 * h), None, None)
        .slant(CARD_LEAN)
        .inert()
        .a11y_hidden()
        .linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [(0.0, tint(0)), (0.5, tint(38)), (1.0, tint(0))],
        )
        .live_offset(card_live())
}

/// The logo box with the glint over it: `logo` (`w` by `h` px) clipped, with the band on top, inert and hidden from
/// assistive technology. Dark appearance gets a little more white, so the sheen shows on a dark surface too.
pub fn over(logo: El, w: f32, h: f32) -> El {
    let strength = if crate::theme::dark() { 0.22 } else { 0.40 };
    let band = el()
        .key("glint")
        .size(BAND_W, h * 1.4)
        .pin(Some(0.0), Some(-0.2 * h), None, None)
        .slant(LEAN)
        .inert()
        .a11y_hidden()
        .linear_gradient(
            std::f32::consts::FRAC_PI_2,
            [
                (0.0, Color::srgba_u8(255, 255, 255, 0)),
                (
                    0.5,
                    Color::srgba_u8(255, 255, 255, (255.0 * strength) as u8),
                ),
                (1.0, Color::srgba_u8(255, 255, 255, 0)),
            ],
        )
        .live_offset(live());
    el().w(w).h(h).clip_rounded(2.0).child(logo).child(band)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glint_waits_then_crosses_once_per_period() {
        assert!(progress(0.0).is_none() && progress(FIRST_AT_S - 0.1).is_none());
        assert!(progress(FIRST_AT_S).is_some_and(|p| p.abs() < 1e-6));
        assert!(progress(FIRST_AT_S + SWEEP_S * 0.5).is_some_and(|p| (p - 0.5).abs() < 1e-6));
        assert!(progress(FIRST_AT_S + SWEEP_S + 0.01).is_none());
        assert!(
            progress(FIRST_AT_S + PERIOD_S + 0.2).is_some(),
            "again one period later"
        );
        assert!(progress(f64::NAN).is_none());
    }

    #[test]
    fn glint_progress_only_rises_within_a_crossing() {
        let ps: Vec<f32> = (0..20)
            .filter_map(|i| progress(FIRST_AT_S + SWEEP_S * f64::from(i) / 20.0))
            .collect();
        assert_eq!(ps.len(), 20);
        assert!(ps.windows(2).all(|w| w[1] >= w[0]) && ps[19] < 1.0);
    }

    #[test]
    fn the_card_s_shine_is_slower_than_the_logo_s_and_rests_between() {
        assert!(card_progress(0.0).is_none());
        assert!(card_progress(CARD_FIRST_S + CARD_SWEEP_S * 0.5).is_some());
        assert!(card_progress(CARD_FIRST_S + CARD_SWEEP_S + 0.1).is_none());
        assert!(card_progress(CARD_FIRST_S + CARD_PERIOD_S + 0.1).is_some());
    }

    #[test]
    fn the_card_s_band_is_wider_than_its_lean_at_every_size() {
        // Rune clamps a lean to the box's width: past that the band is a hairline nobody sees.
        for (w, h) in [
            (220.0_f32, 270.0_f32),
            (360.0, 440.0),
            (720.0, 880.0),
            (1400.0, 500.0),
        ] {
            let (bw, bh) = card_band_size(w, h);
            let lean = CARD_LEAN.tan() * bh;
            assert!(bw - lean >= 0.2 * w, "{w}x{h}: {bw} wide, leans {lean}");
        }
    }

    #[test]
    fn glint_next_start_is_the_next_period_boundary() {
        assert_eq!(next_start(0.0), FIRST_AT_S);
        assert_eq!(next_start(FIRST_AT_S + 1.0), FIRST_AT_S + PERIOD_S);
        assert_eq!(
            next_start(FIRST_AT_S + PERIOD_S + 0.5),
            FIRST_AT_S + 2.0 * PERIOD_S
        );
    }
}
