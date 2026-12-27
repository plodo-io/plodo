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

thread_local! {
    /// Dark appearance for the view being built (set by `screens::root` from the system, `PLODO_FORCE_DARK` for tests).
    static DARK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Sets dark appearance for the colours built from now on.
pub fn set_dark(on: bool) {
    DARK.with(|d| d.set(on));
}

/// Whether colours are being built in dark appearance.
pub fn dark() -> bool {
    DARK.with(std::cell::Cell::get)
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

    /// The only conversion to Rune's colour type. In dark appearance the token is mapped to its dark equivalent
    /// ([`Rgba::in_dark`]); a colour that must stay the same in both (white text on a green button) is `rune::Color`
    /// itself, not a token.
    pub fn color(self) -> rune::Color {
        let c = if dark() { self.in_dark() } else { self };
        rune::Color::srgba_u8(c.r, c.g, c.b, c.a)
    }

    /// The colour as it is, without the dark mapping: for a colour that was mapped already when the element was built
    /// (a canvas closure runs at paint time, on another thread, where the appearance flag is not set).
    pub fn raw_color(self) -> rune::Color {
        rune::Color::srgba_u8(self.r, self.g, self.b, self.a)
    }

    /// The colour the view being built shows this token in: [`Rgba::in_dark`] in dark appearance, itself otherwise.
    pub fn resolved(self) -> Self {
        if dark() { self.in_dark() } else { self }
    }

    /// The dark-appearance equivalent of this light-theme colour, alpha kept. The tokens map to hand-picked values
    /// (the neutral greys of the system for backgrounds and text, light blues for accents; see the CVI in CLAUDE.md); a colour that is none of them is a neutral grey turned over, or
    /// kept when it has a hue.
    pub fn in_dark(self) -> Self {
        let mapped = match self.hex() {
            0xFFFFFF => 0x2C2C2E, // surface
            0xFAFAFA => 0x1C1C1E, // bg
            0xF5F5F5 => 0x38383A, // tag backgrounds, switch track
            0x4A4A4A => 0xE5E5EA, // text
            0x363636 => 0xF5F5F7, // strong text
            0x7A7A7A => 0xA1A1A6, // muted
            0x6E6E73 => 0xA1A1A6, // placeholder
            0x86868B => 0x98989D, // footnote
            0xDBDBDB => 0x48484A, // border
            0xB5B5B5 => 0x636366, // switch off, hover border
            0x06064F => 0xC3D3FF, // primary
            0x0000CD => 0xC3D3FF, // secondary
            0x0C8A50 => 0x35D98A, // good words
            0xD12A52 => 0xFF6B8B, // ending words
            0xE6EFFF => 0x1C305E, // lightblue
            0xD0DEFB => 0x2B4788, // lightblue_darker
            _ => {
                let (r, g, b) = (i32::from(self.r), i32::from(self.g), i32::from(self.b));
                let neutral = (r - g).abs() < 12 && (g - b).abs() < 12;
                if neutral {
                    let v = (255 - (r + g + b) / 3) as u8;
                    return Self {
                        r: v,
                        g: v,
                        b: v,
                        a: self.a,
                    };
                }
                return self;
            }
        };
        Self {
            r: (mapped >> 16) as u8,
            g: (mapped >> 8) as u8,
            b: mapped as u8,
            a: self.a,
        }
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
    /// Words for "more than before".
    pub good_text: Rgba,
    /// Words that end something.
    pub danger_text: Rgba,
    /// Border.
    pub border: Rgba,
    /// Footnote links, open-in-browser icon.
    pub muted: Rgba,
    /// Footnote text (equals `switch_off`).
    pub footnote: Rgba,
    /// Placeholder of an empty input or select.
    pub placeholder: Rgba,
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
    /// Inputs and the grouped buttons: concentric with the card (card 16 minus 6 padding).
    pub control: f32,
    /// Cards (the content layer).
    pub card: f32,
    /// Square option buttons (the emoji slots).
    pub tile: f32,
    /// Popovers and menus (glass).
    pub popover: f32,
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

const PRIMARY: Rgba = Rgba::rgb(0x06064F);
const SECONDARY: Rgba = Rgba::rgb(0x0000CD);
const BORDER: Rgba = Rgba::rgb(0xDBDBDB);
const GREY_LIGHT: Rgba = Rgba::rgb(0xB5B5B5);
/// Footnotes over a translucent surface need more contrast than `GREY_LIGHT`.
const FOOTNOTE: Rgba = Rgba::rgb(0x86868B);
/// Placeholder text has to be read: 4.5 to 1 on a card (the grey of `GREY_LIGHT` is for borders and tracks).
const PLACEHOLDER: Rgba = Rgba::rgb(0x6E6E73);
const TEXT: Rgba = Rgba::rgb(0x4A4A4A);

/// The one theme (light only).
pub const T: Theme = Theme {
    colors: Colors {
        primary: PRIMARY,
        secondary: SECONDARY,
        success: Rgba::rgb(0x22D56D),
        danger: Rgba::rgb(0xF02B5C),
        highlight: Rgba::rgb(0x97F2F1),
        lightblue: Rgba::rgb(0xE6EFFF),
        lightblue_darker: Rgba::rgb(0xD0DEFB),
        bg: Rgba::rgb(0xFAFAFA),
        surface: Rgba::rgb(0xFFFFFF),
        footer: Rgba::rgb(0xF5F5F5),
        switch_off: GREY_LIGHT,
        text: TEXT,
        text_strong: Rgba::rgb(0x363636),
        good_text: Rgba::rgb(0x0C8A50),
        danger_text: Rgba::rgb(0xD12A52),
        border: BORDER,
        muted: Rgba::rgb(0x7A7A7A),
        footnote: FOOTNOTE,
        placeholder: PLACEHOLDER,
        focus_ring: Rgba::with_alpha(0, 0, 205, 0.25),
        switch_glow: Rgba::with_alpha(6, 6, 79, 0.8),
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
        control: 10.0,
        card: 16.0,
        tile: 14.0,
        popover: 16.0,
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
                color: Rgba::with_alpha(6, 6, 79, 0.10),
            },
            Shadow {
                dx: 0.0,
                dy: 0.0,
                blur: 0.0,
                spread: 1.0,
                color: Rgba::with_alpha(6, 6, 79, 0.06),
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
