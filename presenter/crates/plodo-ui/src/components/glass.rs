//! Glass surfaces: the controls-and-navigation layer of the window (HIG "Materials": Liquid Glass floats above the
//! content and is used sparingly; the content layer stays plain).
//!
//! - **macOS:** the native material behind the Rune surface (`NSGlassEffectView`, Liquid Glass, on macOS 26; the popover
//!   material before), in a see-through window. The element's own fill is only the fallback.
//! - **Windows and Linux:** an opaque window, and the same look drawn in the window: a translucent fill over Rune's own
//!   backdrop blur, a hairline and a soft shadow. (Windows 11 Acrylic could replace this behind Rune's
//!   `windows-system-material` feature; not enabled, not tried.)
//! - **Reduce Transparency** (`Cx::system_reduced_transparency`): no blur, a nearly opaque fill.

use rune::{Color, El, Shadow, SystemMaterial};

use std::cell::Cell;

thread_local! {
    /// Reduce Transparency as the last `root` saw it, for the surfaces built far from the `Cx` (menus).
    static REDUCED: Cell<bool> = const { Cell::new(false) };
}

/// Records the system's Reduce Transparency for this view run.
pub fn set_reduced(on: bool) {
    REDUCED.with(|r| r.set(on));
}

/// Reduce Transparency as the last `root` recorded it.
pub fn reduced_now() -> bool {
    REDUCED.with(Cell::get)
}

/// Corner radius of a floating bar (fully rounded for a bar of this height).
pub fn capsule_radius(height: f32) -> f32 {
    height / 2.0
}

/// Whether the platform draws the glass itself (a native material in a see-through window).
pub const fn native() -> bool {
    cfg!(target_os = "macos")
}

/// The white tint of a glass surface over a light backdrop, and its hairline and shadow.
fn tint(reduced: bool) -> Color {
    ink(
        (255, 255, 255, if reduced { 246 } else { 150 }),
        (44, 44, 48, if reduced { 246 } else { 150 }),
    )
}

fn hairline() -> Color {
    ink((255, 255, 255, 190), (255, 255, 255, 34))
}

/// `light` or `dark` as an RGBA colour, by the appearance of the view being built.
pub fn ink(light: (u8, u8, u8, u8), dark: (u8, u8, u8, u8)) -> Color {
    let (r, g, b, a) = if crate::theme::dark() { dark } else { light };
    Color::srgba_u8(r, g, b, a)
}

/// A floating glass surface of `radius`: a bar, a capsule, a popover. Put the content inside it.
pub fn glass(el: El, radius: f32, reduced: bool) -> El {
    let el = el
        .radius(radius)
        .continuous_corners()
        .fill(tint(reduced))
        .border(1.0, hairline())
        .box_shadow(Shadow {
            x: 0.0,
            y: 6.0,
            blur: 22.0,
            spread: -4.0,
            color: ink((20, 20, 60, 46), (0, 0, 0, 120)),
            inset: false,
        });
    if reduced {
        return el;
    }
    if native() {
        el.system_material(SystemMaterial::Glass)
    } else {
        el.backdrop_blur(18.0)
    }
}

/// The window's own background: the popover material on macOS, a plain light surface elsewhere.
pub fn window_surface(el: El, fallback: Color, reduced: bool) -> El {
    let el = el.fill(fallback);
    if native() && !reduced {
        el.system_material(SystemMaterial::Popover)
    } else {
        el
    }
}

/// A pale veil over the window material (macOS only), behind the content: the native material alone lets the wallpaper
/// show through too strongly for text to sit on. Nothing elsewhere: those windows are opaque.
pub fn veil(reduced: bool) -> Option<El> {
    (native() && !reduced).then(|| {
        rune::el()
            .key("veil")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .inert()
            .a11y_hidden()
            .fill(ink((250, 250, 252, 120), (20, 20, 24, 130)))
    })
}

/// A popover or menu that opens over the window's own content: Rune's backdrop blur of that content under a nearly
/// opaque white fill, on every platform. (A native material blurs the desktop behind the window, not the app's content,
/// so the content would show through unblurred.)
pub fn popover(el: El, radius: f32, reduced: bool) -> El {
    let el = el
        .radius(radius)
        .continuous_corners()
        .fill(ink(
            (255, 255, 255, if reduced { 255 } else { 236 }),
            (44, 44, 46, if reduced { 255 } else { 238 }),
        ))
        .border(1.0, ink((60, 60, 90, 38), (255, 255, 255, 30)))
        .box_shadow(Shadow {
            x: 0.0,
            y: 10.0,
            blur: 30.0,
            spread: -6.0,
            color: ink((20, 20, 60, 70), (0, 0, 0, 150)),
            inset: false,
        });
    if reduced { el } else { el.backdrop_blur(24.0) }
}
