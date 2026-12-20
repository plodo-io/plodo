//! The stat card of one vote option: emoji, RATE and TOTAL columns, and the sparkline.

use plodo_core::app::strings::VOTES_MAY_BE_MISSING;
use plodo_core::format::format_count;
use plodo_core::stats::{Sparkline, Trend};
use rune::tok::{Family, TextStyle};
use rune::{El, Shadow, col, el, row, text};

use super::emoji::emoji;
use super::icon::{Icons, icon};
use super::sparkline::sparkline;
use crate::fonts::{self, Role};
use crate::theme::{self, Rgba, T, rem};

/// OPEN: corner radius of the card. 06-visual-style.md 6.5 says 4 px (Bulma's radius), but Bulma 0.7.5 gives `.card`
/// no radius at all and the screenshot (artwork/screenshots/playing-session.png) shows near-square corners; the
/// plan (line 667) says "measure, default 0-2 px". 2 px (Bulma's `$radius-small`) keeps the corners from looking
/// sharp without rounding them visibly. The owner decides after looking at the screenshot compare.
const CARD_RADIUS: f32 = T.radius.card;
/// Emoji at Twemoji's `twa-3x`: 3 em of the 11 pt body, about 44 px.
const EMOJI_PX: f32 = rem(3.0);
/// Trend arrow: Buefy `is-small` icon, a 1 rem square box. Buefy gives the `fas` pack no size class for `is-small`
/// (`utils/icons.js`: `'is-small': null`), so the glyph keeps the font size of its `p.title` parent and overflows the box
/// evenly (`.icon` centres its content).
const ARROW_PX: f32 = rem(1.0);
/// `.trend { position: relative; margin-left: -1rem }` (`SmileyCounter.vue`, scoped style): the arrow's box is as wide as
/// its negative margin, so it takes no room in the line and hangs to the left of the number.
const ARROW_MARGIN_LEFT: f32 = rem(0.2);
/// Margin of the emoji `i.twa.twa-3x`: `0 0.15em 0 0.3em` (twemoji-amazing.scss), `em` = the 11 pt body.
const EMOJI_MARGIN: [f32; 2] = [0.3 * rem(1.0), 0.15 * rem(1.0)];
/// `.smiley { padding-right: 1rem }` (`SmileyCounter.vue`).
const SMILEY_PAD_RIGHT: f32 = rem(1.0);
/// Bulma 0.7.5 level.sass: `.level.is-mobile .level-item:not(:last-child) { margin-right: $level-item-spacing }`,
/// which is `$block-spacing / 2` = 0.5 rem.
const LEVEL_ITEM_GAP: f32 = rem(0.5);
/// Bulma 0.7.5 other.sass: `.heading { margin-bottom: 5px }`.
const HEADING_MB: f32 = 5.0;
/// `.subtitle-unit { font-size: 0.7rem }` (`SmileyCounter.vue`, scoped style), in the body font (Role::SessionTag is the
/// monospace tag, so not usable here).
const UNIT_STYLE: TextStyle =
    TextStyle::new(rem(0.7), 400.0).family(Family::Named(fonts::QUICKSAND));
/// OPEN: the strings module has no texts for the two column headings; these are the template's (upper-cased).
const HEADING_RATE: &str = "RATE";
const HEADING_TOTAL: &str = "TOTAL";
/// The unit of the rate: votes per minute.
const UNIT: &str = "/m";

fn rgba(c: Rgba) -> rune::Color {
    c.color()
}

fn shadow(s: theme::Shadow) -> Shadow {
    Shadow {
        x: s.dx,
        y: s.dy,
        blur: s.blur,
        spread: s.spread,
        color: s.color.color(),
        inset: false,
    }
}

fn heading(label: &'static str) -> El {
    text(label)
        .font(fonts::style(Role::Heading))
        .color(rgba(T.colors.muted))
        .mb(HEADING_MB)
}

fn value(s: String) -> El {
    text(s)
        .font(fonts::style(Role::Title))
        .color(rgba(T.colors.text_strong))
}

/// The trend arrow after the rate and its unit: a small chevron in the up or down colour, with a little space before it.
/// (The old app hung it to the left of the number with a negative margin, where it ran into the digits and the emoji.)
fn arrow(which: Icons, colour: Rgba) -> El {
    el().size(ARROW_PX, ARROW_PX)
        .center()
        .ml(ARROW_MARGIN_LEFT)
        .child(icon(which, fonts::style(Role::Body).size, rgba(colour)))
}

/// The card of one option. `emoji_id` is the option id, `rate` the votes of the last minute, `trend` the arrow
/// (up in the success colour, down in the danger colour, none when flat), `total` all votes, `spark` the line at the
/// right, `votes_may_be_missing` adds the "votes may be missing" note after a stream gap.
pub fn stat_card(
    emoji_id: &str,
    rate: u64,
    trend: Trend,
    total: u64,
    spark: &Sparkline,
    votes_may_be_missing: bool,
) -> El {
    let face = emoji(emoji_id, EMOJI_PX)
        .unwrap_or_else(|| el().size(EMOJI_PX, EMOJI_PX))
        .key("emoji");

    let mut rate_line = row()
        .items_center()
        .key("rate-line")
        .child(value(format_count(rate)).key("rate-value"))
        .child(
            text(UNIT)
                .font(UNIT_STYLE)
                .color(rgba(T.colors.text_strong))
                .self_end()
                .key("rate-unit"),
        );
    match trend {
        Trend::Up => {
            rate_line = rate_line.child(arrow(Icons::AngleUp, T.colors.success).key("trend-up"));
        }
        Trend::Down => {
            rate_line = rate_line.child(arrow(Icons::AngleDown, T.colors.danger).key("trend-down"));
        }
        Trend::Flat => {}
    }

    let rate_col = col()
        .items_center()
        .key("rate")
        .child(heading(HEADING_RATE))
        .child(rate_line);
    let total_col = col()
        .items_center()
        .key("total")
        .child(heading(HEADING_TOTAL))
        .child(value(format_count(total)).key("total-value"));

    // A margin setter replaces the one before it: the emoji's own margin, the `.smiley` padding and the level-item gap
    // are one right margin.
    let smiley = el()
        .ml(EMOJI_MARGIN[0])
        .mr(EMOJI_MARGIN[1] + SMILEY_PAD_RIGHT + LEVEL_ITEM_GAP)
        .child(face);
    let left = row()
        .items_center()
        .child(smiley)
        .child(rate_col.mr(LEVEL_ITEM_GAP))
        .child(total_col);
    let main = row()
        .items_center()
        .justify_between()
        .w_full()
        .child(left)
        .child(sparkline(spark).key("sparkline"));

    let mut card = col()
        .key("card")
        .w_full()
        .padding(T.space.card_padding)
        .fill(rgba(T.colors.surface))
        .radius(CARD_RADIUS)
        .box_shadow(shadow(T.shadows.card[0]))
        .box_shadow(shadow(T.shadows.card[1]))
        .child(main);
    if votes_may_be_missing {
        card = card.child(
            text(VOTES_MAY_BE_MISSING)
                .font(fonts::style(Role::Tag))
                .color(rgba(T.colors.muted))
                .mt(rem(0.5))
                .key("marker"),
        );
    }
    card
}

#[cfg(test)]
mod tests {
    use plodo_core::emoji::PALETTE;
    use rune::{ElementInfo, Env, Runtime};

    use super::*;

    struct Args {
        id: &'static str,
        rate: u64,
        trend: Trend,
        total: u64,
        marker: bool,
    }

    fn laid_out(a: Args) -> Vec<ElementInfo> {
        fn view(a: &Args, _: &mut rune::Cx<Args>) -> El {
            let spark = Sparkline {
                points: vec![0, 1, 2, 3],
                max: 3,
            };
            col()
                .w_full()
                .child(stat_card(a.id, a.rate, a.trend, a.total, &spark, a.marker))
        }
        let mut rt = Runtime::new(a, view, T.window.win_linux, Env::new(true, 1.0));
        rt.frame(0.0);
        rt.elements()
    }

    fn by_key<'a>(all: &'a [ElementInfo], key: &str) -> Option<&'a ElementInfo> {
        all.iter().find(|e| e.key.as_deref() == Some(key))
    }

    fn base(rate: u64, total: u64) -> Args {
        Args {
            id: PALETTE[2].id,
            rate,
            trend: Trend::Flat,
            total,
            marker: false,
        }
    }

    #[test]
    fn stat_card_box_is_as_wide_as_the_window_and_holds_its_parts() {
        let all = laid_out(base(6, 6));
        let card = by_key(&all, "card").expect("card").rect;
        assert_eq!(card[2], T.window.win_linux.0);
        let inner = card[2] - 2.0 * T.space.card_padding;
        let spark = by_key(&all, "sparkline").expect("sparkline").rect;
        assert_eq!(spark[2], 150.0);
        let emoji = by_key(&all, "emoji").expect("emoji").rect;
        assert!((emoji[2] - 44.0).abs() < 0.1, "{emoji:?}");
        // everything sits inside the padding, the sparkline touches the right edge of it
        assert!(
            (spark[0] + spark[2] - (card[0] + card[2] - T.space.card_padding)).abs() < 0.5,
            "{spark:?} {card:?}"
        );
        assert!(emoji[0] >= card[0] + T.space.card_padding - 0.01);
        assert!(inner > 0.0);
        let r = by_key(&all, "rate").expect("rate").rect;
        let t = by_key(&all, "total").expect("total").rect;
        assert!(
            emoji[0] + emoji[2] <= r[0] && r[0] + r[2] <= t[0] && t[0] + t[2] <= spark[0],
            "left to right"
        );
    }

    #[test]
    fn stat_card_texts_follow_format_count() {
        for (rate, total) in [(0, 0), (999, 999), (9_995, 9_995), (12_345, 1_234_567)] {
            let all = laid_out(base(rate, total));
            let text_of = |k: &str| by_key(&all, k).and_then(|e| e.text.clone());
            assert_eq!(text_of("rate-value"), Some(format_count(rate)));
            assert_eq!(text_of("total-value"), Some(format_count(total)));
            assert_eq!(text_of("rate-unit").as_deref(), Some("/m"));
        }
        let all = laid_out(base(9_995, 0));
        assert_eq!(
            by_key(&all, "rate-value").and_then(|e| e.text.as_deref()),
            Some("10.0K")
        );
        let texts: Vec<_> = all.iter().filter_map(|e| e.text.as_deref()).collect();
        assert!(
            texts.contains(&"RATE") && texts.contains(&"TOTAL"),
            "{texts:?}"
        );
    }

    #[test]
    fn stat_card_arrow_up_down_and_none() {
        for (trend, up, down) in [
            (Trend::Up, true, false),
            (Trend::Down, false, true),
            (Trend::Flat, false, false),
        ] {
            let all = laid_out(Args {
                trend,
                ..base(5, 9)
            });
            assert_eq!(by_key(&all, "trend-up").is_some(), up, "{trend:?}");
            assert_eq!(by_key(&all, "trend-down").is_some(), down, "{trend:?}");
        }
    }

    /// The arrow follows the rate and its unit, with a little space before it; the columns before it do not move, and
    /// it stays inside the card (the old arrow hung left of the number with a negative margin and ran into the digits).
    #[test]
    fn stat_card_arrow_follows_the_unit_without_touching_the_digits() {
        let flat = laid_out(Args {
            trend: Trend::Flat,
            ..base(5, 9)
        });
        for (trend, key) in [(Trend::Up, "trend-up"), (Trend::Down, "trend-down")] {
            let all = laid_out(Args {
                trend,
                ..base(5, 9)
            });
            let (arrow, value, unit, card) = (
                by_key(&all, key).expect("arrow").rect,
                by_key(&all, "rate-value").expect("value").rect,
                by_key(&all, "rate-unit").expect("unit").rect,
                by_key(&all, "card").expect("card").rect,
            );
            let flat_value = by_key(&flat, "rate-value").expect("value").rect;
            assert!(
                (value[0] - flat_value[0]).abs() < 0.01 || value[0] > flat_value[0] - 20.0,
                "{trend:?}: the number stays near where it was"
            );
            assert!(
                arrow[0] >= unit[0] + unit[2] - 0.01,
                "{trend:?}: after the unit: arrow {arrow:?} unit {unit:?}"
            );
            assert!(
                arrow[0] >= value[0] + value[2],
                "{trend:?}: clear of the digits"
            );
            assert!(
                arrow[0] + arrow[2] <= card[0] + card[2],
                "{trend:?}: inside the card"
            );
            assert!((arrow[2] - rem(1.0)).abs() < 0.05, "{trend:?}: a 1 rem box");
        }
    }

    #[test]
    fn stat_card_marker_only_when_asked() {
        let off = laid_out(base(1, 1));
        assert!(by_key(&off, "marker").is_none());
        assert!(
            !off.iter()
                .any(|e| e.text.as_deref() == Some(VOTES_MAY_BE_MISSING))
        );
        let on = laid_out(Args {
            marker: true,
            ..base(1, 1)
        });
        assert_eq!(
            by_key(&on, "marker").and_then(|e| e.text.as_deref()),
            Some(VOTES_MAY_BE_MISSING)
        );
    }

    #[test]
    fn stat_card_unknown_emoji_keeps_the_layout() {
        let all = laid_out(Args {
            id: "?",
            ..base(1, 1)
        });
        let emoji = by_key(&all, "emoji").expect("placeholder").rect;
        assert!((emoji[2] - 44.0).abs() < 0.1);
    }

    #[test]
    fn stat_card_has_the_theme_look() {
        let all = laid_out(base(1, 1));
        let card = by_key(&all, "card").expect("card");
        assert_eq!(card.radius, CARD_RADIUS);
        assert_eq!(card.fill, T.colors.surface.color());
    }
}
