//! Carrying out what `apply` returns: the clipboard and the browser here, everything else by a
//! handler per group.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};

use plodo_core::app::{AppEffect, Copied, Intent, State, apply};
use rune::Tx;

use crate::{log, usage};

/// How many unhandled effects are kept for a test to read.
pub const UNHANDLED_CAP: usize = 64;

/// The groups of effects that go to a handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    /// `Net`, `StartRetryTimer`, `CancelRetryTimer`.
    Network,
    /// `Overlay`.
    Overlay,
    /// `SavePrefs`, `SaveSession`, `RememberEnd`.
    Saving,
}

/// A handler gets the effect, the state after the change, and the `Tx`.
pub type Handler = Box<dyn FnMut(&AppEffect, &State, &mut Tx)>;

#[derive(Default)]
struct Registry {
    network: Option<Handler>,
    overlay: Option<Handler>,
    saving: Option<Handler>,
    unhandled: VecDeque<AppEffect>,
    unhandled_count: usize,
}

impl Registry {
    fn slot(&mut self, group: Group) -> &mut Option<Handler> {
        match group {
            Group::Network => &mut self.network,
            Group::Overlay => &mut self.overlay,
            Group::Saving => &mut self.saving,
        }
    }
}

thread_local! {
    static REGISTRY: RefCell<Registry> = RefCell::new(Registry::default());
}

/// Registers the handler of `group`; a second registration replaces the first.
///
/// Handlers live in a thread-local: only the UI thread (the one that calls `dispatch`) may
/// register, and a handler runs on that thread only. A handler may call `dispatch` itself.
pub fn register(group: Group, handler: Handler) {
    REGISTRY.with(|r| *r.borrow_mut().slot(group) = Some(handler));
}

/// The group an effect goes to; `None` for those the dispatcher carries out itself.
pub fn group_of(effect: &AppEffect) -> Option<Group> {
    match effect {
        AppEffect::Net(_) | AppEffect::StartRetryTimer { .. } | AppEffect::CancelRetryTimer => {
            Some(Group::Network)
        }
        AppEffect::Overlay(_) => Some(Group::Overlay),
        AppEffect::SavePrefs | AppEffect::SaveSession | AppEffect::RememberEnd(_) => {
            Some(Group::Saving)
        }
        AppEffect::CopyText(_)
        | AppEffect::CopyJoinQr(_)
        | AppEffect::CopyRecapPicture
        | AppEffect::OpenUrl(_)
        | AppEffect::ShowTourWindow
        | AppEffect::Telemetry(_)
        | AppEffect::ForgetInstall
        | AppEffect::AnswerUpdate(_)
        | AppEffect::ShowJoinWindow(_) => None,
    }
}

/// How many effects found no handler since the last `clear_unhandled` (the list is bounded).
pub fn unhandled_count() -> usize {
    REGISTRY.with(|r| r.borrow().unhandled_count)
}

/// The most recent unhandled effects, oldest first, at most `UNHANDLED_CAP`.
pub fn unhandled() -> Vec<AppEffect> {
    REGISTRY.with(|r| r.borrow().unhandled.iter().cloned().collect())
}

/// Forgets the unhandled effects and their count.
pub fn clear_unhandled() {
    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        r.unhandled.clear();
        r.unhandled_count = 0;
    });
}

/// Pixels per point of the copied card: 1080 by 1350, the size social feeds take.
const PICTURE_SCALE: f32 = 1080.0 / plodo_ui::screens::recap::CARD_W;

/// Draws the recap's card on its own, at its own size whatever the window shows, and puts it on the clipboard.
fn copy_recap_picture(tx: &mut Tx) {
    let mut options = rune::SubtreeCaptureOptions::new();
    options.scale = Some(PICTURE_SCALE);
    tx.capture_subtree_with(
        "recap-picture",
        options,
        |s: &mut State, captured, tx: &mut Tx| {
            let copied = captured.and_then(|pixels| {
                let (width, height, rgba) = pixels.to_rgba().ok_or("the picture has no pixels")?;
                crate::qr::put(crate::qr::Picture {
                    width,
                    height,
                    rgba,
                })
            });
            match copied {
                Ok(()) => {
                    // No input causes this, so the toast needs asking for.
                    tx.animated();
                    dispatch(s, Intent::Copied(Copied::RecapPicture), tx);
                }
                Err(err) => log::warn(&format!("could not copy the picture: {err}")),
            }
        },
    );
}

/// Applies an intent and carries out every effect, in order. Never panics, never blocks.
pub fn dispatch(s: &mut State, intent: Intent, tx: &mut Tx) {
    let effects = apply(s, intent);
    usage::follow(s);
    for effect in effects {
        // What an effect found out goes back into the model (it asks for nothing further).
        if let Some(next) = carry_out(&effect, s, tx) {
            apply(s, next);
        }
    }
    crate::app::model_changed(s);
}

fn carry_out(effect: &AppEffect, s: &State, tx: &mut Tx) -> Option<Intent> {
    match effect {
        AppEffect::CopyText(text) => tx.copy(text.as_str()),
        AppEffect::CopyJoinQr(url) => match crate::qr::copy_to_clipboard(url) {
            Ok(()) => return Some(Intent::Copied(Copied::Qr)),
            Err(err) => log::warn(&format!("could not copy the QR code: {err}")),
        },
        AppEffect::CopyRecapPicture => copy_recap_picture(tx),
        AppEffect::OpenUrl(url) => open_url(url, tx),
        AppEffect::ShowTourWindow => crate::app::show_tour_window(),
        AppEffect::Telemetry(event) => usage::record(event),
        AppEffect::ForgetInstall => usage::forget(),
        AppEffect::ShowJoinWindow(show) => crate::join_window::set(*show),
        #[cfg(feature = "self-update")]
        AppEffect::AnswerUpdate(accept) => crate::update::answer(*accept),
        #[cfg(not(feature = "self-update"))]
        AppEffect::AnswerUpdate(_) => {}
        _ => {
            if let Some(group) = group_of(effect) {
                run_handler(group, effect, s, tx);
            }
        }
    }
    None
}

fn open_url(url: &str, tx: &mut Tx) {
    let web = url.split_once(':').is_some_and(|(scheme, _)| {
        scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
    });
    if !web {
        log::warn("refused to open a URL that is not http or https");
        return;
    }
    if let Err(err) = tx.open_url(url) {
        log::warn(&format!("could not open a URL: {err}"));
    }
}

fn run_handler(group: Group, effect: &AppEffect, s: &State, tx: &mut Tx) {
    // Taken out while it runs, so a handler that dispatches does not meet a borrowed registry.
    let taken = REGISTRY.with(|r| r.borrow_mut().slot(group).take());
    let Some(mut handler) = taken else {
        REGISTRY.with(|r| {
            let mut r = r.borrow_mut();
            r.unhandled_count += 1;
            if r.unhandled.len() == UNHANDLED_CAP {
                r.unhandled.pop_front();
            }
            r.unhandled.push_back(effect.clone());
        });
        return;
    };
    // A handler that panics loses this effect only: it is put back, and the effects after it are still carried out. The
    // panic hook has logged it by then.
    let _ = catch_unwind(AssertUnwindSafe(|| handler(effect, s, tx)));
    REGISTRY.with(|r| {
        let mut r = r.borrow_mut();
        let slot = r.slot(group);
        if slot.is_none() {
            *slot = Some(handler); // not replaced meanwhile
        }
    });
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use plodo_core::app::OverlayCmd;
    use plodo_core::machine::NetCmd;
    use rune::Env;

    use super::*;
    use crate::app::{CONTENT, build_app};

    type Seen = Rc<RefCell<Vec<AppEffect>>>;

    fn recorder(seen: &Seen) -> Handler {
        let seen = seen.clone();
        Box::new(move |e, _, _| seen.borrow_mut().push(e.clone()))
    }

    fn fresh() -> State {
        // A new registry per test: tests run on their own threads, the registry is thread-local.
        clear_unhandled();
        State::new()
    }

    fn choose_one(s: &mut State, tx: &mut Tx) {
        let id = plodo_core::emoji::PALETTE[0].id.to_string();
        dispatch(s, Intent::ChooseEmoji { slot: 0, id }, tx);
    }

    #[test]
    fn effects_network_handler_gets_the_create_command() {
        let mut s = fresh();
        let seen: Seen = Rc::default();
        register(Group::Network, recorder(&seen));
        let mut tx = Tx::default();
        choose_one(&mut s, &mut tx);
        dispatch(&mut s, Intent::Start, &mut tx);
        let seen = seen.borrow();
        assert!(
            seen.iter()
                .any(|e| matches!(e, AppEffect::Net(NetCmd::CreateSession(ids)) if ids.len() == 1)),
            "got {seen:?}"
        );
        assert_eq!(unhandled_count(), 0);
    }

    #[test]
    fn effects_saving_and_overlay_handlers_get_their_effects() {
        let mut s = fresh();
        let saving: Seen = Rc::default();
        let overlay: Seen = Rc::default();
        register(Group::Saving, recorder(&saving));
        register(Group::Overlay, recorder(&overlay));
        let mut tx = Tx::default();
        let expected = apply(&mut State::new(), Intent::SetCelebrate(true));
        dispatch(&mut s, Intent::SetCelebrate(true), &mut tx);
        assert_eq!(saving.borrow().as_slice(), [AppEffect::SavePrefs]);
        let want: Vec<AppEffect> = expected
            .into_iter()
            .filter(|e| group_of(e) == Some(Group::Overlay))
            .collect();
        assert_eq!(*overlay.borrow(), want);
        assert!(want.iter().all(|e| matches!(
            e,
            AppEffect::Overlay(
                OverlayCmd::Show | OverlayCmd::Hide | OverlayCmd::Spawn(_) | OverlayCmd::MoveTo(_)
            )
        )));
    }

    #[test]
    fn effects_without_a_handler_are_counted_and_kept() {
        let mut s = fresh();
        let mut tx = Tx::default();
        dispatch(&mut s, Intent::SetCelebrate(true), &mut tx);
        assert!(unhandled_count() >= 1);
        assert!(unhandled().contains(&AppEffect::SavePrefs));
        clear_unhandled();
        assert_eq!(unhandled_count(), 0);
    }

    #[test]
    fn effects_second_registration_replaces_the_first() {
        let mut s = fresh();
        let (first, second): (Seen, Seen) = (Rc::default(), Rc::default());
        register(Group::Saving, recorder(&first));
        register(Group::Saving, recorder(&second));
        dispatch(&mut s, Intent::SetCelebrate(true), &mut Tx::default());
        assert!(first.borrow().is_empty());
        assert!(!second.borrow().is_empty());
    }

    #[test]
    fn effects_a_panicking_handler_is_kept_and_the_other_effects_still_happen() {
        let mut s = fresh();
        let calls: Seen = Rc::default();
        let saved: Seen = Rc::default();
        let seen = calls.clone();
        register(
            Group::Overlay,
            Box::new(move |e, _, _| {
                seen.borrow_mut().push(e.clone());
                panic!("boom in a handler");
            }),
        );
        register(Group::Saving, recorder(&saved));
        let mut tx = Tx::default();
        dispatch(&mut s, Intent::SetCelebrate(false), &mut tx);
        dispatch(&mut s, Intent::SetCelebrate(true), &mut tx);
        assert!(calls.borrow().len() >= 2, "the handler is still there");
        assert_eq!(saved.borrow().len(), 2, "what came after the panic ran");
        assert_eq!(unhandled_count(), 0);
    }

    #[test]
    fn effects_copy_and_open_url_reach_the_runtime() {
        let mut rt = build_app().headless_runtime(CONTENT, Env::new(true, 1.0));
        rt.frame(0.0);
        let mut s = State::new();
        let id = |s: &mut State, tx: &mut Tx, e: AppEffect| carry_out(&e, s, tx);
        // The runtime's own update gives the Tx that the shell reads after the handler.
        rt.update(|_, tx| {
            id(&mut s, tx, AppEffect::CopyText("abc123".into()));
            id(
                &mut s,
                tx,
                AppEffect::OpenUrl("https://plodo.io/join".into()),
            );
            id(&mut s, tx, AppEffect::OpenUrl("file:///etc/passwd".into()));
            id(&mut s, tx, AppEffect::OpenUrl("javascript:alert(1)".into()));
        });
        assert_eq!(rt.take_copy_request().as_deref(), Some("abc123"));
        assert_eq!(rt.take_url_requests(), ["https://plodo.io/join"]);
    }
}
