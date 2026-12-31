//! A segmented control, as the system draws it: a few named choices side by side, the chosen one raised. Pressed, or
//! moved through with the arrow keys.

use rune::{El, Shadow, Tx, el, row, text};

use super::feel;
use super::glass::ink;
use super::tabs::SELECTED_DARK;
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

/// Height of a segment, and the space between the segments and the track around them.
const SEG_H: f32 = 24.0;
const INSET: f32 = 2.0;
const RADIUS: f32 = 8.0;

/// What a segmented control says and which segment is chosen.
pub struct Segmented<'a> {
    /// Names it; the segments are `{key}-{i}`.
    pub key: &'a str,
    /// Accessible name.
    pub name: &'a str,
    pub tooltip: &'a str,
    pub labels: &'a [&'a str],
    pub chosen: usize,
    pub enabled: bool,
}

/// The control. `on_choose` runs with the segment pressed or moved to, which may be the chosen one.
pub fn segmented<S: 'static>(
    s: Segmented<'_>,
    on_choose: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
) -> El {
    let mut track = row()
        .key(s.key.to_string())
        .role("radiogroup")
        .label(s.name.to_string())
        .px(INSET)
        .py(INSET)
        .radius(RADIUS)
        .fill(ink((118, 118, 128, 30), (118, 118, 128, 60)))
        .focus_group()
        .focus_follows();
    for (i, label) in s.labels.iter().enumerate() {
        let chosen = i == s.chosen;
        let mut segment = row()
            .key(format!("{}-{i}", s.key))
            .h(SEG_H)
            .px(rem(0.6))
            .items_center()
            .justify_center()
            .radius(RADIUS - INSET)
            .role("radio")
            .label((*label).to_string())
            .help(s.tooltip.to_string())
            .checked(chosen)
            // Tab comes in at the chosen one, so that Space or Return there changes nothing.
            .focus_selected(chosen);
        // The raised face is its own element, one for the control, so that it glides to the next choice.
        if chosen {
            segment = segment.child(
                el().key(format!("{}-pill-{i}", s.key))
                    .matched(format!("{}-pill", s.key))
                    .matched_in_place()
                    .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(RADIUS - INSET)
                    .fill(ink((255, 255, 255, 255), SELECTED_DARK))
                    .box_shadow(Shadow {
                        x: 0.0,
                        y: 1.0,
                        blur: 3.0,
                        spread: 0.0,
                        color: ink((20, 20, 60, 45), (0, 0, 0, 90)),
                        inset: false,
                    }),
            );
        } else {
            // Above the chosen one, so that its pill passes under these words.
            segment = segment.paint_order(1);
            if s.enabled {
                segment = feel::quiet(segment);
            }
        }
        segment = segment.child(
            text((*label).to_string())
                // Keyed: the pill comes and goes ahead of it, and unkeyed it would fade in anew.
                .key(format!("{}-words-{i}", s.key))
                .font(fonts::style(Role::Tag))
                .color(T.colors.text_strong.color())
                .nowrap()
                .a11y_hidden(),
        );
        if s.enabled {
            let choose = on_choose.clone();
            segment = segment
                .focusable(true)
                .press_on_return()
                .press_scale(0.94)
                .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
                .on_press(move |state: &mut S, tx: &mut Tx| choose(state, i, tx));
        } else {
            segment = segment.disabled(true);
        }
        track = track.child(segment);
    }
    if !s.enabled {
        track = track.opacity(T.control.disabled_opacity);
    }
    track
}

#[cfg(test)]
mod tests {
    use rune::{Env, Key, KeyEvent, Mods, Runtime, col};

    use super::*;

    fn view(chosen: &usize, _: &mut rune::Cx<usize>) -> El {
        col().w_full().h_full().child(segmented(
            Segmented {
                key: "s",
                name: "Amount",
                tooltip: "How much",
                labels: &["One", "Two", "Three"],
                chosen: *chosen,
                enabled: true,
            },
            |chosen: &mut usize, i, _| *chosen = i,
        ))
    }

    fn rt() -> Runtime<usize> {
        let mut rt = Runtime::new(2_usize, view, T.window.win_linux, Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn a_click_chooses_a_segment() {
        let mut rt = rt();
        for i in [0, 1, 2] {
            rt.click(&format!("s-{i}"));
            rt.frame(0.0);
            assert_eq!(rt.state, i);
        }
    }

    #[test]
    fn tab_comes_in_at_the_chosen_segment() {
        let mut rt = rt();
        for key in [Key::Tab, Key::Enter] {
            rt.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            rt.frame(0.0);
        }
        assert_eq!(rt.state, 2);
    }

    #[test]
    fn the_arrow_keys_move_the_choice() {
        let mut rt = rt();
        let press = |rt: &mut Runtime<usize>, key| {
            rt.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            rt.frame(0.0);
        };
        rt.click("s-2");
        rt.frame(0.0);
        for (key, at) in [(Key::Left, 1), (Key::Left, 0), (Key::Right, 1)] {
            press(&mut rt, key.clone());
            assert_eq!(rt.state, at, "{key:?}");
        }
    }
}
