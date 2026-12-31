//! What a talk left behind, shown after it has ended: totals per reaction, its biggest bursts, and a way to copy it.

use plodo_core::app::strings as st;
use plodo_core::app::{Intent, Recap, State};
use plodo_core::format::format_count;
use plodo_core::timeline::clock;
use rune::{Cx, El, col, el, row, text};

use super::session::{name_of, picture};
use super::{Dispatch, go};
use crate::components::button::{PillVariant, pill_button};
use crate::components::feel;
use crate::components::list::{grouped, list_row, section_header};
use crate::fonts::{self, Role};
use crate::theme::{T, rem};

fn words(t: impl Into<String>, role: Role, strong: bool) -> El {
    let colour = if strong {
        T.colors.text_strong.color()
    } else {
        T.colors.muted.color()
    };
    text(t.into())
        .font(fonts::style(role))
        .color(colour)
        .nowrap()
}

pub fn view(r: &Recap, cx: &mut Cx<State>, dispatch: Dispatch) -> El {
    let total: u64 = r.options.iter().map(|(_, n)| n).sum();
    let minutes = r.timeline.elapsed.div_ceil(60).max(1);
    let plural =
        |n: u64, one: &str| format!("{} {one}{}", format_count(n), if n == 1 { "" } else { "s" });

    let mut share = row().w_full().py(rem(1.25));
    for (i, (emoji, n)) in r.options.iter().enumerate() {
        let percent = (*n * 100 + total / 2).checked_div(total).unwrap_or(0);
        share = share.child(
            col()
                .key(format!("recap-share{i}"))
                .grow(1.0)
                .items_center()
                .role("group")
                .label(format!("{}: {n}, {percent}%", name_of(emoji)))
                .child(picture(emoji, 40.0))
                .child(words(format_count(*n), Role::Title, true))
                .child(words(format!("{percent}%"), Role::Tag, false)),
        );
    }

    let moments: Vec<El> = r
        .options
        .iter()
        .enumerate()
        .filter_map(|(i, (emoji, _))| {
            let m = r.timeline.moment(Some(i))?;
            Some(list_row(
                row()
                    .items_center()
                    .gap(rem(0.75))
                    .child(picture(emoji, 28.0))
                    .child(
                        col()
                            .child(words(st::RECAP_BURST, Role::Strong, true))
                            .child(words(
                                format!("{} into the talk", clock(m.at)),
                                Role::Tag,
                                false,
                            )),
                    ),
                words(format_count(m.count.into()), Role::Title5, true),
            ))
        })
        .collect();

    let mut c = col()
        .key("recap")
        .w_full()
        .min_h(super::content_height(cx))
        .child(el().grow(1.0))
        .child(
            col()
                .w_full()
                .items_center()
                .child(words(st::RECAP_TITLE, Role::Title, true))
                .child(words(
                    format!(
                        "{} · {}",
                        plural(minutes, "minute"),
                        plural(total, "reaction")
                    ),
                    Role::Body,
                    false,
                )),
        )
        .child(share);
    if !moments.is_empty() {
        c = c
            .child(section_header("recap-h-moments", st::RECAP_MOMENTS))
            .child(grouped("recap-moments", moments));
    }
    c.child(el().grow(1.0)).child(
        col()
            .w_full()
            .items_center()
            .gap(rem(0.5))
            .pt(rem(1.0))
            .child(pill_button(
                "recap-new",
                PillVariant::Primary,
                st::RECAP_NEW,
                None,
                true,
                go(dispatch, Intent::CloseRecap),
            ))
            .child(
                feel::quiet(row())
                    .key("recap-copy")
                    .px(rem(1.0))
                    .py(rem(0.4))
                    .radius(T.radius.control)
                    .role("button")
                    .label(st::RECAP_COPY)
                    .help(st::RECAP_COPY_TOOLTIP)
                    .focusable(true)
                    .press_on_return()
                    .focus_ring(2.0, 0.0, T.colors.focus_ring.color())
                    .on_press(go(dispatch, Intent::CopyRecap))
                    .child(
                        text(st::RECAP_COPY)
                            .font(fonts::style(Role::Strong))
                            .color(T.colors.secondary.color())
                            .nowrap()
                            .a11y_hidden(),
                    ),
            ),
    )
}
