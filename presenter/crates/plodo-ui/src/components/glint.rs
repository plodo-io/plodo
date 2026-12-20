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
    fn glint_next_start_is_the_next_period_boundary() {
        assert_eq!(next_start(0.0), FIRST_AT_S);
        assert_eq!(next_start(FIRST_AT_S + 1.0), FIRST_AT_S + PERIOD_S);
        assert_eq!(
            next_start(FIRST_AT_S + PERIOD_S + 0.5),
            FIRST_AT_S + 2.0 * PERIOD_S
        );
    }
}
