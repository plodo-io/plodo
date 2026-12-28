//! A slider with a few fixed stops, between a word for each end, looking as the system's own: pressed or dragged, or
//! stepped with the arrow keys.

use rune::{El, Phase, Shadow, Tx, el, row, text};

use super::glass::ink;

use crate::fonts::{self, Role};
use crate::theme::{T, rem};

const TRACK_W: f32 = 96.0;
const LINE_H: f32 = 4.0;
const THUMB: f32 = 18.0;

/// Left edge of the thumb inside the track, at stop `i` of `stops`.
pub fn thumb_x(i: usize, stops: usize) -> f32 {
    (TRACK_W - THUMB) * i as f32 / (stops.max(2) - 1) as f32
}

/// The stop nearest to the point `x` of a track `w` wide.
pub fn stop_at(x: f32, w: f32, stops: usize) -> usize {
    let last = stops.max(2) - 1;
    let share = ((x - THUMB / 2.0) / (w - THUMB).max(1.0)).clamp(0.0, 1.0);
    (share * last as f32).round() as usize
}

/// What a slider says and where it is.
pub struct Slider<'a> {
    pub key: &'a str,
    /// Accessible name.
    pub name: &'a str,
    pub tooltip: &'a str,
    /// The words at the two ends.
    pub ends: (&'a str, &'a str),
    /// The words for the stops, one each; their number is the number of stops.
    pub stops: &'a [&'a str],
    pub at: usize,
    pub enabled: bool,
}

fn end(t: &str) -> El {
    text(t.to_string())
        .font(fonts::style(Role::Tag))
        .color(T.colors.muted.color())
        .nowrap()
        .a11y_hidden()
}

/// The slider. `on_change` runs with the stop pressed, dragged to or stepped to, which may be the one it is at.
pub fn slider<S: 'static>(
    s: Slider<'_>,
    on_change: impl Fn(&mut S, usize, &mut Tx) + Clone + 'static,
) -> El {
    let n = s.stops.len().max(2);
    let at = s.at.min(n - 1);
    let top = (THUMB - LINE_H) / 2.0;
    let line = |w: f32, fill| {
        el().size(w, LINE_H)
            .absolute(0.0, top)
            .radius(T.radius.pill)
            .fill(fill)
            .a11y_hidden()
    };
    let mut track = el()
        .key(s.key.to_string())
        .role("slider")
        .label(s.name.to_string())
        .help(s.tooltip.to_string())
        .range_value(at as f64, 0.0, (n - 1) as f64)
        .range_step(1.0)
        .a11y_value(s.stops.get(at).copied().unwrap_or_default().to_string())
        .size(TRACK_W, THUMB)
        .radius(T.radius.pill)
        .child(line(TRACK_W, T.colors.switch_off.color()))
        .child(line(
            thumb_x(at, n) + THUMB / 2.0,
            T.colors.secondary.color(),
        ))
        // The system's knob: white in both appearances, lifted by a soft shadow.
        .child(
            el().key(format!("{}-thumb", s.key))
                .size(THUMB, THUMB)
                .absolute(thumb_x(at, n), 0.0)
                .radius(T.radius.pill)
                .fill(ink((255, 255, 255, 255), (229, 229, 234, 255)))
                .border(1.0, ink((0, 0, 0, 30), (0, 0, 0, 60)))
                .box_shadow(Shadow {
                    x: 0.0,
                    y: 1.0,
                    blur: 3.0,
                    spread: 0.0,
                    color: ink((0, 0, 0, 60), (0, 0, 0, 110)),
                    inset: false,
                })
                .a11y_hidden(),
        );
    if !s.enabled {
        track = track.disabled(true).opacity(T.control.disabled_opacity);
    } else {
        let (step, drag) = (on_change.clone(), on_change);
        track = track
            .focusable(true)
            .focus_ring(2.0, 1.0, T.colors.focus_ring.color())
            .on_step(move |state: &mut S, by: i32, tx: &mut Tx| {
                let to = (at as i32).saturating_add(by).clamp(0, n as i32 - 1) as usize;
                if to != at {
                    step(state, to, tx);
                }
            })
            .on_drag(move |state: &mut S, d, tx: &mut Tx| {
                let to = stop_at(d.x, d.w, n);
                if !matches!(d.phase, Phase::Up) {
                    drag(state, to, tx);
                }
            });
    }
    row()
        .items_center()
        .gap(rem(0.5))
        .child(end(s.ends.0))
        .child(track)
        .child(end(s.ends.1))
}

#[cfg(test)]
mod tests {
    use rune::{Env, Key, KeyEvent, Mods, Runtime, col};

    use super::*;

    fn view(at: &usize, _: &mut rune::Cx<usize>) -> El {
        col().w_full().h_full().child(slider(
            Slider {
                key: "s",
                name: "Amount",
                tooltip: "How much",
                ends: ("Less", "More"),
                stops: &["Less", "Medium", "More"],
                at: *at,
                enabled: true,
            },
            |at: &mut usize, to, _| *at = to,
        ))
    }

    #[test]
    fn a_point_on_the_track_is_the_nearest_stop() {
        for (x, stop) in [
            (-5.0, 0),
            (20.0, 0),
            (30.0, 1),
            (48.0, 1),
            (80.0, 2),
            (200.0, 2),
        ] {
            assert_eq!(stop_at(x, TRACK_W, 3), stop, "{x}");
        }
    }

    #[test]
    fn the_arrow_keys_step_and_stop_at_the_ends() {
        let mut rt = Runtime::new(2_usize, view, T.window.win_linux, Env::new(true, 1.0));
        rt.frame(0.0);
        let press = |rt: &mut Runtime<usize>, key| {
            rt.key(KeyEvent {
                key,
                mods: Mods::default(),
            });
            rt.frame(0.0);
        };
        press(&mut rt, Key::Tab);
        for (key, at) in [
            (Key::Right, 2),
            (Key::Left, 1),
            (Key::Left, 0),
            (Key::Left, 0),
            (Key::Right, 1),
        ] {
            press(&mut rt, key.clone());
            assert_eq!(rt.state, at, "{key:?}");
        }
    }

    #[test]
    fn a_press_and_a_drag_move_it_and_back_again() {
        let mut rt = Runtime::new(2_usize, view, T.window.win_linux, Env::new(true, 1.0));
        rt.frame(0.0);
        let [x, y, w, h] = rt
            .elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("s"))
            .expect("the slider")
            .rect;
        let (left, right, mid) = (x + 2.0, x + w - 2.0, y + h / 2.0);
        // A click on the left end.
        rt.pointer_down(left, mid);
        rt.pointer_up(left, mid);
        rt.frame(0.0);
        assert_eq!(rt.state, 0);
        // One gesture: from there to the right end, back to the left and right again.
        rt.pointer_down(left, mid);
        for (px, at) in [(right, 2), (left, 0), (right, 2)] {
            rt.pointer_move(px, mid);
            rt.frame(0.0);
            assert_eq!(rt.state, at);
        }
        rt.pointer_up(right, mid);
        rt.frame(0.0);
        assert_eq!(rt.state, 2);
    }
}
