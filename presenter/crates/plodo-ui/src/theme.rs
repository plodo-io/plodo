//! Design tokens of plan section 9.1, in the table's order. Light theme only.
//!
//! Colours are stored as 8-bit sRGB ([`Rgba`]) so they can be `const`; [`Rgba::color`] is the one place
//! that converts to Rune's `Color`. Every `rem` is multiplied by [`ROOT_PX`] (1 rem = 14.667 px).

/// 11 pt in CSS pixels: `plodo.scss:73` sets `$body-size` to `11pt`, so 1 rem = 14.667 px.
pub const ROOT_PX: f32 = 14.667;

/// `rem` to logical pixels.
pub const fn rem(n: f32) -> f32 {
    n * ROOT_PX
}

/// An 8-bit sRGB colour with straight alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    /// Opaque colour from `0xRRGGBB`.
    pub const fn rgb(hex: u32) -> Self {
        Self {
            r: (hex >> 16) as u8,
            g: (hex >> 8) as u8,
            b: hex as u8,
            a: 255,
        }
    }

    /// Colour from 8-bit channels and a CSS alpha in `0..=1`.
    pub const fn with_alpha(r: u8, g: u8, b: u8, alpha: f32) -> Self {
        Self {
            r,
            g,
            b,
            a: (alpha * 255.0 + 0.5) as u8,
        }
    }

    /// The only conversion to Rune's colour type.
    pub fn color(self) -> rune::Color {
        rune::Color::srgba_u8(self.r, self.g, self.b, self.a)
    }

    /// `0xRRGGBB`, alpha dropped.
    pub const fn hex(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | self.b as u32
    }
}

/// One box shadow layer (CSS `dx dy blur spread colour`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

/// All colours.
#[derive(Clone, Copy, Debug)]
pub struct Colors {
    pub primary: Rgba,
    pub secondary: Rgba,
    pub success: Rgba,
    pub danger: Rgba,
    pub highlight: Rgba,
    pub lightblue: Rgba,
    pub lightblue_darker: Rgba,
    pub bg: Rgba,
    pub surface: Rgba,
    /// Footer band, `<hr>`, session-id tag background, switch thumb.
    pub footer: Rgba,
    pub switch_off: Rgba,
    pub text: Rgba,
    /// Strong text and titles.
    pub text_strong: Rgba,
    /// Border; also the reconnect tag background.
    pub border: Rgba,
    /// Footnote links, open-in-browser icon.
    pub muted: Rgba,
    /// Footnote text (equals `switch_off`).
    pub footnote: Rgba,
    /// Focus ring: secondary at 25 %.
    pub focus_ring: Rgba,
    /// Switch focus glow: primary at 80 %.
    pub switch_glow: Rgba,
}

/// Type scale constants; `font.size` row.
pub const LINE_HEIGHT_BODY: f32 = 1.5;
pub const LINE_HEIGHT_TITLE: f32 = 1.125;
/// `.subtitle` line height is not given by the plan: Bulma 0.7.5 uses 1.25.
pub const LINE_HEIGHT_SUBTITLE: f32 = 1.25;
/// `.heading` size: `font-size: 11px` (Bulma 0.7.5 other.sass; `letter-spacing: 1px`, `margin-bottom: 5px`).
pub const HEADING_PX: f32 = 11.0;

/// Type-scale factor for text sizes (not for spacing: that stays in `rem`). The old app's body is 11 pt = 14.667 px;
/// macOS system body text is 13 pt, so on macOS every text size is scaled by 13 / 14.667. Other systems keep 1.0.
#[cfg(target_os = "macos")]
pub const TYPE_SCALE: f32 = 13.0 / 14.667;
#[cfg(not(target_os = "macos"))]
pub const TYPE_SCALE: f32 = 1.0;

/// A text size in px: `px` times [`TYPE_SCALE`], but never below `floor` (macOS small text is 10 to 11 pt; at 0.886
/// the old 0.7 to 0.75 rem sizes would fall under that). `floor` never raises a size above its unscaled `px`.
pub const fn type_px(px: f32, floor: f32) -> f32 {
    let scaled = px * TYPE_SCALE;
    let floor = if floor < px { floor } else { px };
    if scaled < floor { floor } else { scaled }
}

/// Spacing; `space` row.
#[derive(Clone, Copy, Debug)]
pub struct Space {
    pub section: f32,
    pub card_padding: f32,
    pub card_gap: f32,
    /// Footer padding, vertical.
    pub footer_y: f32,
    /// Footer padding, horizontal.
    pub footer_x: f32,
    pub tabs_top: f32,
}

/// Radii; `radius` row. The card radius is OPEN (plan: "measure", default 0–2 px) and left out.
#[derive(Clone, Copy, Debug)]
pub struct Radius {
    /// Controls, tags, dropdown menu.
    pub control: f32,
    /// Pill buttons and the switch: fully rounded.
    pub pill: f32,
}

/// `control` row: sizes are in `em` of the control's own font size, so they are functions of it.
#[derive(Clone, Copy, Debug)]
pub struct Control {
    pub height_em: f32,
    pub border: f32,
    pub pad_y_em: f32,
    pub pad_x_em: f32,
    pub hover_border: Rgba,
    pub disabled_opacity: f32,
}

impl Control {
    /// Control height for a font size in px.
    pub const fn height(&self, font_px: f32) -> f32 {
        self.height_em * font_px
    }

    /// Vertical padding: `calc(0.375em - 1px)`.
    pub const fn pad_y(&self, font_px: f32) -> f32 {
        self.pad_y_em * font_px - self.border
    }

    /// Horizontal padding: `calc(0.625em - 1px)`.
    pub const fn pad_x(&self, font_px: f32) -> f32 {
        self.pad_x_em * font_px - self.border
    }
}

/// Tab bar; `border.tab` row.
#[derive(Clone, Copy, Debug)]
pub struct TabBorder {
    pub line: f32,
    pub line_color: Rgba,
    pub pad_y_em: f32,
    pub pad_x_em: f32,
    pub text: Rgba,
    pub active_line: f32,
    pub active_color: Rgba,
}

/// Shadows.
#[derive(Clone, Copy, Debug)]
pub struct Shadows {
    pub menu: [Shadow; 2],
    pub card: [Shadow; 2],
}

/// Motion; `motion` row, durations in seconds.
#[derive(Clone, Copy, Debug)]
pub struct Motion {
    /// Bulma `$speed`, ease-out, on controls.
    pub control: f32,
    /// Switch thumb slide, ease-out. OPEN: ≈150 ms is unverified; compare with `demo-recording.gif`.
    pub switch_thumb: f32,
}

/// Content size of the window in logical points (plan section 9, intro).
#[derive(Clone, Copy, Debug)]
pub struct WindowSizes {
    /// Windows and Linux.
    pub win_linux: (f32, f32),
    pub macos: (f32, f32),
}

/// The theme: every token, readable as `T.colors.primary`.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub colors: Colors,
    pub space: Space,
    pub radius: Radius,
    pub control: Control,
    pub tab: TabBorder,
    pub shadows: Shadows,
    pub motion: Motion,
    pub window: WindowSizes,
}

const PRIMARY: Rgba = Rgba::rgb(0x1B1464);
const SECONDARY: Rgba = Rgba::rgb(0x2E3192);
const BORDER: Rgba = Rgba::rgb(0xDBDBDB);
const GREY_LIGHT: Rgba = Rgba::rgb(0xB5B5B5);
const TEXT: Rgba = Rgba::rgb(0x4A4A4A);

/// The one theme (light only).
pub const T: Theme = Theme {
    colors: Colors {
        primary: PRIMARY,
        secondary: SECONDARY,
        success: Rgba::rgb(0x22D56D),
        danger: Rgba::rgb(0xF02B5C),
        highlight: Rgba::rgb(0x97F2F1),
        lightblue: Rgba::rgb(0xE5E3F9),
        lightblue_darker: Rgba::rgb(0xD1CEF5),
        bg: Rgba::rgb(0xFAFAFA),
        surface: Rgba::rgb(0xFFFFFF),
        footer: Rgba::rgb(0xF5F5F5),
        switch_off: GREY_LIGHT,
        text: TEXT,
        text_strong: Rgba::rgb(0x363636),
        border: BORDER,
        muted: Rgba::rgb(0x7A7A7A),
        footnote: GREY_LIGHT,
        focus_ring: Rgba::with_alpha(46, 49, 146, 0.25),
        switch_glow: Rgba::with_alpha(27, 20, 100, 0.8),
    },
    space: Space {
        section: rem(1.0),
        card_padding: rem(1.0),
        card_gap: rem(0.8),
        footer_y: rem(0.5),
        footer_x: rem(1.0),
        tabs_top: rem(1.0),
    },
    radius: Radius {
        control: 4.0,
        pill: 999.0,
    },
    control: Control {
        height_em: 2.25,
        border: 1.0,
        pad_y_em: 0.375,
        pad_x_em: 0.625,
        hover_border: GREY_LIGHT,
        disabled_opacity: 0.5,
    },
    tab: TabBorder {
        line: 1.0,
        line_color: BORDER,
        pad_y_em: 0.5,
        pad_x_em: 1.0,
        text: TEXT,
        active_line: 1.0,
        active_color: SECONDARY,
    },
    shadows: Shadows {
        menu: [
            Shadow {
                dx: 0.0,
                dy: 2.0,
                blur: 3.0,
                spread: 0.0,
                color: Rgba::with_alpha(10, 10, 10, 0.1),
            },
            Shadow {
                dx: 0.0,
                dy: 0.0,
                blur: 0.0,
                spread: 1.0,
                color: Rgba::with_alpha(10, 10, 10, 0.1),
            },
        ],
        // `0 0.5em 1em -0.125em` with 1 em = 1 rem (the card sits at the body size).
        card: [
            Shadow {
                dx: 0.0,
                dy: rem(0.5),
                blur: rem(1.0),
                spread: -rem(0.125),
                color: Rgba::with_alpha(27, 20, 100, 0.10),
            },
            Shadow {
                dx: 0.0,
                dy: 0.0,
                blur: 0.0,
                spread: 1.0,
                color: Rgba::with_alpha(27, 20, 100, 0.02),
            },
        ],
    },
    motion: Motion {
        control: 0.086,
        switch_thumb: 0.15,
    },
    window: WindowSizes {
        win_linux: (382.0, 674.0),
        macos: (400.0, 715.0),
    },
};
