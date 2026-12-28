//! Usage data: the presenter's answer, the events of the catalogue (`docs/superpowers/specs/2026-12-28-usage-events.md`) and
//! the rules for when one may leave the core.
//!
//! Only [`emit`] makes an [`AppEffect::Telemetry`], and only while the answer is [`Share::Yes`]. Before the answer, "the app was
//! opened" and "the guide was left" are remembered in memory: a yes sends them, a no forgets them. Everything else that
//! happens without a yes is not recorded at all.
//!
//! The events serialize as `{"name": ..., "props": {...}}`. Their values are numbers, switches and names from fixed sets: no
//! type here can carry text of the presenter's.

use std::fmt;

use serde::{Deserialize, Serialize};

use super::overlay::Capability;
use super::tour::{Page, Tour};
use super::{AppEffect, State, strings};
use crate::layout::Layout;
use crate::machine::Phase;

/// The answer to "Help improve plodo?".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Share {
    /// Not answered.
    #[default]
    Unasked,
    /// Share nothing.
    No,
    /// Share usage data.
    Yes,
}

impl Share {
    /// Whether there is no answer yet (then nothing is saved about it).
    #[must_use]
    pub fn is_unasked(&self) -> bool {
        *self == Share::Unasked
    }
}

/// The random ID of an installation as text, to show, copy and save. Its `Debug` output is redacted so that it cannot leak into
/// logs. Whether it is one is checked where it is read and sent.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SavedInstallId(String);

impl SavedInstallId {
    /// The text, for the screen, the clipboard, the settings file and the sender only.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl From<&str> for SavedInstallId {
    fn from(id: &str) -> Self {
        Self(id.to_owned())
    }
}

impl fmt::Debug for SavedInstallId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SavedInstallId(<redacted>)")
    }
}

/// Something worth counting: one variant per row of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "name", content = "props", rename_all = "snake_case")]
pub enum AppEvent {
    /// The app started, or a new UTC day began while it runs.
    AppOpened {
        /// The first event of an installation that has just been made.
        first_run: bool,
        /// Number of displays.
        displays: usize,
    },
    /// The guide was left.
    TourDone {
        /// How.
        left: TourLeft,
        /// The page it was left on (never [`Page::Question`]).
        page: Page,
    },
    /// The overlay said what it can do.
    OverlayChecked {
        /// Clicks pass through.
        click_through: Capability,
        /// It stays above other windows.
        on_top: Capability,
        /// It goes to the chosen display.
        placement: Capability,
    },
    /// A setting got another value.
    SettingChanged(Setting),
    /// The audience was invited.
    InviteUsed {
        /// With what.
        how: Invite,
    },
    /// The recap was copied.
    RecapCopied {},
    /// Something did not work.
    Failed(Failure),
    /// The presenter answered a question of the updater.
    UpdateAnswered {
        /// Which question.
        step: UpdateStep,
        /// The answer.
        accept: bool,
    },
    /// A link was opened.
    LinkOpened {
        /// Which one.
        link: Link,
    },
}

/// How the guide was left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TourLeft {
    /// Past its last page.
    Finished,
    /// Before that: "Skip", or the window was closed.
    Skipped,
}

/// A setting and its new value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "name", content = "value", rename_all = "snake_case")]
pub enum Setting {
    /// Where the reactions are shown.
    Layout(Layout),
    /// The edge glow.
    Glow(bool),
    /// The celebration.
    Celebrate(bool),
    /// The window stays on top.
    Pinned(bool),
    /// The display: that it changed, not which one.
    Display(DisplayChange),
}

/// The one thing that is said about the display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DisplayChange {
    /// Another one was chosen.
    Changed,
}

/// How the audience was invited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Invite {
    /// The session code was copied.
    Code,
    /// The QR code was copied.
    Qr,
    /// The join page was opened.
    Page,
}

/// What did not work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "what", rename_all = "snake_case")]
pub enum Failure {
    /// Creating a session.
    Create {
        /// HTTP status; none when there was no answer.
        #[serde(skip_serializing_if = "Option::is_none")]
        status: Option<u16>,
    },
    /// The event stream: it never opened, or the connection was lost.
    Stream,
    /// Ending a session.
    End {
        /// HTTP status; none when there was no answer.
        #[serde(skip_serializing_if = "Option::is_none")]
        status: Option<u16>,
    },
    /// Looking for an update.
    UpdateCheck,
    /// Downloading it.
    UpdateDownload,
    /// Installing it.
    UpdateRestart,
}

/// A question of the updater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateStep {
    /// "Update available": download it?
    Install,
    /// "Ready to update": restart now?
    Restart,
}

/// What the updater, a state machine of its own, reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOutcome {
    /// A question was answered.
    Answered {
        /// Which question.
        step: UpdateStep,
        /// The answer.
        accept: bool,
    },
    /// The check failed.
    CheckFailed,
    /// The download failed.
    DownloadFailed,
    /// The installation failed.
    RestartFailed,
}

impl From<UpdateOutcome> for AppEvent {
    fn from(outcome: UpdateOutcome) -> Self {
        match outcome {
            UpdateOutcome::Answered { step, accept } => AppEvent::UpdateAnswered { step, accept },
            UpdateOutcome::CheckFailed => AppEvent::Failed(Failure::UpdateCheck),
            UpdateOutcome::DownloadFailed => AppEvent::Failed(Failure::UpdateDownload),
            UpdateOutcome::RestartFailed => AppEvent::Failed(Failure::UpdateRestart),
        }
    }
}

/// The links of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Link {
    /// The sponsorship page.
    Support,
    /// A new issue.
    Issue,
    /// The source code.
    Source,
    /// The licences of what the app contains.
    Licences,
    /// The site.
    Site,
    /// The terms.
    Terms,
    /// The privacy policy.
    Privacy,
}

impl Link {
    /// Where it goes.
    #[must_use]
    pub const fn url(self) -> &'static str {
        match self {
            Link::Support => strings::SETUP_FOOTER_SUPPORT_URL,
            Link::Issue => strings::SETTINGS_ISSUE_URL,
            Link::Source => strings::SETTINGS_INVOLVED_URL,
            Link::Licences => strings::SETTINGS_LICENCES_URL,
            Link::Site => strings::SETUP_FOOTER_SITE_URL,
            Link::Terms => strings::SETUP_TERMS_URL,
            Link::Privacy => strings::SETTINGS_PRIVACY_URL,
        }
    }
}

/// What the rules below remember, in memory only.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Usage {
    /// The UTC day, in days since 1970; `None` until the preferences are restored.
    today: Option<i64>,
    /// The displays have been listed.
    displays_known: bool,
    /// A new installation of which nothing has been sent yet.
    first_run: bool,
    /// The day the last `app_opened` was sent for.
    opened_day: Option<i64>,
    /// How the guide was left, until there is an answer.
    tour_done: Option<AppEvent>,
    /// The present outage of the stream has been counted.
    pub(super) outage_counted: bool,
    /// A no came while a session was being created, perhaps with the ID: take it off once the session is there.
    pub(super) unlink_created: bool,
}

impl Usage {
    /// Whether the saved preferences, and so the saved answer, are known.
    pub(super) fn restored(&self) -> bool {
        self.today.is_some()
    }
}

fn day_of(now: i64) -> i64 {
    now.div_euclid(86_400)
}

/// Hands an event over, if the presenter said yes. Nothing else makes an [`AppEffect::Telemetry`].
pub(super) fn emit(state: &State, event: AppEvent, fx: &mut Vec<AppEffect>) {
    if state.share == Share::Yes {
        fx.push(AppEffect::Telemetry(event));
    }
}

/// Sends `app_opened` once per day, as soon as the preferences and the displays are known. Before the answer nothing needs to
/// be held for it: the day stays due, so a yes sends it.
fn open_if_due(state: &mut State, fx: &mut Vec<AppEffect>) {
    let Some(today) = state.usage.today else {
        return;
    };
    let due = state.usage.opened_day.is_none_or(|day| today > day);
    if state.share != Share::Yes || !state.usage.displays_known || !due {
        return;
    }
    state.usage.opened_day = Some(today);
    let first_run = std::mem::take(&mut state.usage.first_run);
    let displays = state.displays.len();
    emit(
        state,
        AppEvent::AppOpened {
            first_run,
            displays,
        },
        fx,
    );
}

/// The preferences are restored, the answer among them.
pub(super) fn restored(state: &mut State, now: i64, first_run: bool, fx: &mut Vec<AppEffect>) {
    state.usage.today = Some(day_of(now));
    state.usage.first_run = first_run;
    open_if_due(state, fx);
    // The guide may have been left before the saved answer was known.
    if !state.share.is_unasked()
        && let Some(event) = state.usage.tour_done.take()
    {
        emit(state, event, fx);
    }
}

/// The displays are listed.
pub(super) fn displays_listed(state: &mut State, fx: &mut Vec<AppEffect>) {
    state.usage.displays_known = true;
    open_if_due(state, fx);
}

/// Time has passed. Before the restore it says nothing: the answer is not known yet.
pub(super) fn clock(state: &mut State, now: i64, fx: &mut Vec<AppEffect>) {
    if let Some(today) = &mut state.usage.today {
        *today = day_of(now);
        open_if_due(state, fx);
    }
}

/// The guide was left on `page`.
pub(super) fn tour_done(state: &mut State, left: TourLeft, page: Page, fx: &mut Vec<AppEffect>) {
    let event = AppEvent::TourDone { left, page };
    if state.share.is_unasked() {
        state.usage.tour_done.get_or_insert(event);
    } else {
        emit(state, event, fx);
    }
}

/// Puts the question on the screen. From here on, leaving without an answer is a no, also by quitting: that is what gets saved.
pub(super) fn ask(state: &mut State, revealed: bool, fx: &mut Vec<AppEffect>) {
    state.tour = Some(Tour {
        index: state.tour_pages().len() - 1,
        backwards: false,
        revealed,
    });
    state.share_asked = true;
    fx.push(AppEffect::SavePrefs);
}

/// The one place where the answer changes: the question, closing the window on it, and the switch in the settings. Before the
/// restore nothing is taken: the saved answer is not known yet, and saving now would write over it.
pub(super) fn answer(state: &mut State, yes: bool, fx: &mut Vec<AppEffect>) {
    let before = state.share;
    let after = if yes { Share::Yes } else { Share::No };
    if before == after || !state.usage.restored() {
        return;
    }
    if state.asking() {
        super::leave_tour(state);
    }
    state.share = after;
    let held = state.usage.tour_done.take();
    if yes {
        // Saved first, so that whoever sends the events finds the answer in place.
        fx.push(AppEffect::SavePrefs);
        state.usage.opened_day = None;
        open_if_due(state, fx);
        if let Some(event) = held {
            emit(state, event, fx);
        }
    } else {
        state.install = None;
        if before == Share::Yes {
            fx.push(AppEffect::ForgetInstall);
        }
        fx.push(AppEffect::SavePrefs);
        match state.machine.phase() {
            Phase::NoSession => {}
            Phase::Creating => state.usage.unlink_created = true,
            Phase::Active | Phase::Ending => fx.push(AppEffect::UnlinkInstall),
        }
    }
}
