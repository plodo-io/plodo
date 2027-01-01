//! The app model (plan 5.2): one `State` for the main window, the `Intent`s that can happen to it
//! and the pure function `apply` that changes the state and returns the effects to carry out.
//! No UI, no network, no clock, no RNG: time comes in through intents.
//!
//! Session, stream, busy state, pill and notice live in the [`SessionMachine`] and are read from
//! it, never copied.

pub mod display;
pub mod overlay;
pub mod placement;
pub mod strings;
pub mod telemetry;
#[cfg(test)]
mod tests;
pub mod tour;

use crate::emoji::{PALETTE, PaletteEmoji};
use crate::layout::Layout;
use crate::machine::{self, Event, NetCmd, Notice, Phase, Pill, SessionMachine, StreamState};
use crate::persist::PendingEnd;
use crate::session::{Session, VoteOption};
use crate::stats::RateHistory;
use crate::throttle::Density;
use crate::timeline::Timeline;
pub use display::{DisplayInfo, DisplayKey};
pub use overlay::{Capability, OverlayReport, OverlayStatus};
pub use telemetry::{AppEvent, Link, SavedInstallId, Share, UpdateOutcome, UpdateStep};
use telemetry::{DisplayChange, Failure, Invite, Setting, TourLeft, Usage, emit};
pub use tour::Tour;

/// Most emoji one session can have.
pub const MAX_OPTIONS: usize = 3;

/// The three screens of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// Set up a new session.
    Setup,
    /// The running session.
    Session,
    /// Settings.
    Settings,
}

/// The setup screen's choice: up to three slots and the dropdown that is open.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SetupDraft {
    /// Palette index in each slot.
    slots: [Option<usize>; MAX_OPTIONS],
    /// Slot whose dropdown is open.
    open: Option<usize>,
}

impl SetupDraft {
    /// Palette index in each slot.
    pub fn slots(&self) -> &[Option<usize>; MAX_OPTIONS] {
        &self.slots
    }

    /// The slot whose dropdown is open.
    pub fn open_slot(&self) -> Option<usize> {
        self.open
    }

    /// The chosen emoji in slot order, as palette ids (byte for byte what the server gets).
    pub fn chosen_ids(&self) -> Vec<String> {
        self.slots
            .iter()
            .flatten()
            .map(|&i| PALETTE[i].id.to_string())
            .collect()
    }

    /// Number of chosen emoji.
    pub fn chosen_count(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// What the open dropdown offers: the palette minus the chosen ones.
    pub fn dropdown(&self) -> Vec<&'static PaletteEmoji> {
        PALETTE
            .iter()
            .enumerate()
            .filter(|(i, _)| !self.slots.contains(&Some(*i)))
            .map(|(_, e)| e)
            .collect()
    }
}

/// What the short notice above the footer says: what a copy put on the clipboard, or thanks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    /// The recap's card, as a picture.
    RecapPicture,
    /// The session code.
    Code,
    /// The link to the join page.
    Link,
    /// The picture of the join QR code.
    Qr,
    /// The installation ID.
    InstallId,
    /// Nothing was copied: thanks for the yes to the question about usage data.
    Thanks,
    /// Nothing was copied: it is back.
    ConnectedAgain,
    /// Nothing was copied: Start is taking a while.
    SlowStart,
}

/// What is left of a talk that has ended. Saved until it is closed or a new session starts, so that quitting does not lose it.
#[derive(Debug, Clone, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Recap {
    /// The reactions of the session and how often each came.
    pub options: Vec<(String, u64)>,
    /// When they came.
    pub timeline: Timeline,
}

impl Recap {
    /// A talk nobody reacted to has nothing to tell.
    pub fn of(options: &[VoteOption], timeline: Timeline) -> Option<Self> {
        options.iter().any(|o| o.count > 0).then(|| Self {
            options: options.iter().map(|o| (o.emoji.clone(), o.count)).collect(),
            timeline,
        })
    }
}

/// Seconds a lost stream has to stay away before the presenter is told.
pub const LOST_ALERT_AFTER_S: f64 = 10.0;

/// Seconds a new session may be without its first stream, and Start without its answer, before the presenter is told.
pub const SLOW_AFTER_S: f64 = 8.0;

/// Something the presenter waits for without being told, for a while: a lost stream (from the loss until a new one has
/// proved good), a new session's first stream, or the answer to Start.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Outage {
    /// The first stream of the session: nothing was lost.
    first: bool,
    /// Seconds of sample ticks it has lasted.
    waited: f64,
    /// The last tick counted.
    seen: Option<f64>,
    /// The stream is open again, but has not proved good yet.
    open: bool,
    /// The alert was raised.
    shown: bool,
    /// The presenter put the alert away.
    dismissed: bool,
    /// "Connected again" was said.
    said: bool,
}

impl Outage {
    /// One sample tick. A step is capped, so that a computer that slept does not raise the alert on waking.
    fn tick(&mut self, t: f64) {
        let after = if self.first {
            SLOW_AFTER_S
        } else {
            LOST_ALERT_AFTER_S
        };
        if self.open {
            self.seen = None;
            return;
        }
        self.waited += self.seen.map_or(0.0, |was| (t - was).clamp(0.0, 1.0));
        self.seen = Some(t);
        self.shown |= self.waited >= after;
    }
}

/// What can be done about a newer version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateStage {
    /// It installs in place.
    Ready,
    /// This install cannot replace itself: the download page is opened.
    Download,
    /// Being fetched, in percent.
    Downloading(u8),
    /// Fetched; a restart installs it.
    Restart,
}

/// A newer version of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateOffer {
    /// The version offered.
    pub version: String,
    /// How far it is.
    pub stage: UpdateStage,
}

/// The state of the main window.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// The screen shown.
    pub route: Route,
    /// The setup choice.
    pub setup: SetupDraft,
    /// The session logic (session, stream, busy, pill, notice).
    pub machine: SessionMachine,
    /// One rate history per option of the session, same order (B21).
    pub histories: Vec<RateHistory>,
    /// When the reactions of the running session came.
    pub timeline: Timeline,
    /// The talk that just ended, until it is dismissed.
    pub recap: Option<Recap>,
    /// The join code is on screen in a window of its own.
    pub join_window: bool,
    /// A newer version of the app, as the updater reports it.
    pub update: Option<UpdateOffer>,
    /// The version whose line the presenter put away.
    pub update_dismissed: Option<String>,
    /// The site the audience joins on: the backend's, which is not the production one in a QA or local build.
    pub site: String,
    /// Whether the app links to the project's sponsorship page. The Mac App Store version may not.
    pub support_link: bool,
    /// The guide, while it is up: it takes the whole window.
    pub tour: Option<Tour>,
    /// Whether the guide has been shown to this installation (saved).
    pub tour_seen: bool,
    /// Whether usage data may be shared.
    pub share: Share,
    /// Whether the question about it has been on the screen: from then on, no answer is a no ([`State::share_to_save`]).
    pub share_asked: bool,
    /// The random ID of this installation, while usage data is shared: to show, to copy and to save.
    install: Option<SavedInstallId>,
    /// What the usage events need to remember.
    usage: Usage,
    /// The sample clock's time at which the talk began; `None` until the first sample of a new session.
    talk_origin: Option<f64>,
    /// The sample clock's time of the first sample of these histories: after a restart, later than the talk's start.
    live_since: Option<f64>,
    /// Show the celebration.
    pub celebrate: bool,
    /// Whether the main window stays on top of other windows.
    pub pinned: bool,
    /// Where the reactions are shown on the screen.
    pub layout: Layout,
    /// The soft glow in the emoji's colour at the screen edge where a reaction enters.
    pub glow: bool,
    /// How many reactions are drawn.
    pub density: Density,
    /// Whether the overlay can be used.
    pub overlay_status: OverlayStatus,
    /// It cannot, but it may another time: something failed, nothing is unsupported.
    overlay_retry: bool,
    /// What the short notice says, and the count of notices so far.
    copied: Option<Copied>,
    /// The running session has no stream that has proved good: none yet, or it was lost.
    lost: Option<Outage>,
    /// Start is waiting for the server.
    starting: Option<Outage>,
    copies: u32,
    displays: Vec<DisplayInfo>,
    /// The stored choice; kept while its display is unplugged.
    preferred: Option<DisplayKey>,
    /// The display in use: the stored choice if present, else the primary one.
    chosen: Option<DisplayKey>,
    /// Time of the last sample tick, for `on_vote`.
    // OPEN: a vote event carries no time; the vote is stamped with the last sample time (at most
    // half a second old).
    clock: f64,
}

impl Default for State {
    fn default() -> Self {
        Self::new()
    }
}

impl State {
    /// Seconds on the clock of the last sample: what moves at most once a sample goes by it.
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// The state at launch: setup screen, nothing chosen, celebration off.
    pub fn new() -> Self {
        Self {
            route: Route::Setup,
            setup: SetupDraft::default(),
            machine: SessionMachine::new(),
            histories: Vec::new(),
            timeline: Timeline::default(),
            recap: None,
            join_window: false,
            update: None,
            update_dismissed: None,
            site: strings::SITE_URL.to_string(),
            support_link: true,
            tour: None,
            tour_seen: false,
            share: Share::Unasked,
            share_asked: false,
            install: None,
            usage: Usage::default(),
            talk_origin: None,
            live_since: None,
            celebrate: true,
            pinned: false,
            layout: Layout::default(),
            glow: true,
            density: Density::default(),
            overlay_status: OverlayStatus::Ok,
            overlay_retry: false,
            copied: None,
            lost: None,
            starting: None,
            copies: 0,
            displays: Vec::new(),
            preferred: None,
            chosen: None,
            clock: 0.0,
        }
    }

    /// The update to tell about now: never over a talk or another alert, and not again once put away.
    pub fn update_shown(&self) -> Option<&UpdateOffer> {
        let u = self.update.as_ref()?;
        let put_away = self.update_dismissed.as_deref() == Some(u.version.as_str())
            && !matches!(u.stage, UpdateStage::Downloading(_));
        (self.session().is_none() && self.alert().is_none() && !put_away).then_some(u)
    }

    /// Reactions in the last minute, and in the minute before it once two whole minutes have been watched.
    pub fn pace(&self) -> (u64, Option<u64>) {
        let last = self.histories.iter().map(RateHistory::rate).sum();
        let watched = self.live_since.map_or(0.0, |t| self.clock - t);
        let before = (watched >= 120.0).then(|| {
            self.histories
                .iter()
                .filter_map(RateHistory::previous_rate)
                .sum()
        });
        (last, before)
    }

    /// The join page of the running session.
    pub fn join_url(&self) -> Option<String> {
        self.machine
            .session()
            .map(|s| format!("{}/start/{}", self.site, s.id))
    }

    /// The site as people type it: no scheme and no `www.`.
    pub fn site_name(&self) -> &str {
        let host = self
            .site
            .split_once("://")
            .map_or(self.site.as_str(), |(_, h)| h);
        host.strip_prefix("www.").unwrap_or(host)
    }

    /// What the short notice says (usually what was copied), with a number that changes on every notice.
    pub fn copied(&self) -> Option<(Copied, u32)> {
        self.copied.map(|what| (what, self.copies))
    }

    /// The alert at the top of the window: the machine's notice, else that the running session's connection is lost.
    pub fn alert(&self) -> Option<&str> {
        match self.notice() {
            Some(n) => Some(&n.text),
            None => self
                .lost
                .filter(|o| o.shown && !o.open && !o.dismissed)
                .map(|o| {
                    if o.first {
                        strings::NOT_CONNECTED_YET
                    } else {
                        strings::CONNECTION_LOST
                    }
                }),
        }
    }

    fn note_copy(&mut self, what: Copied) {
        self.copied = Some(what);
        self.copies = self.copies.wrapping_add(1);
    }

    /// The known displays.
    pub fn displays(&self) -> &[DisplayInfo] {
        &self.displays
    }

    /// The display the dropdown shows as chosen.
    pub fn chosen_display(&self) -> Option<&DisplayKey> {
        self.chosen.as_ref()
    }

    /// The stored choice (what is persisted).
    pub fn preferred_display(&self) -> Option<&DisplayKey> {
        self.preferred.as_ref()
    }

    /// The notice to show.
    pub fn notice(&self) -> Option<&Notice> {
        self.machine.notice()
    }

    /// The pill in the footer.
    pub fn pill(&self) -> Pill {
        // A blip is not shown: it has no real effect, and the app looks steady (owner). The dot turns when the alert comes.
        match &self.lost {
            Some(o) if !o.first && !o.shown && self.machine.session().is_some() => Pill::Connected,
            _ => self.machine.pill(),
        }
    }

    /// The session, if any.
    pub fn session(&self) -> Option<&Session> {
        self.machine.session()
    }

    /// Start is possible with 1 to 3 chosen emoji and nothing in flight.
    pub fn can_start(&self) -> bool {
        (1..=MAX_OPTIONS).contains(&self.setup.chosen_count())
            && self.machine.phase() == Phase::NoSession
    }

    /// A session is being created.
    pub fn is_starting(&self) -> bool {
        self.machine.phase() == Phase::Creating
    }

    /// The pages of the tour, the question included while it is not answered. Whether it is, is known after the restore.
    pub fn tour_pages(&self) -> &'static [tour::Page] {
        let ask = self.share.is_unasked() && self.usage.restored();
        tour::pages(self.support_link, ask)
    }

    /// The page of the tour that is up.
    pub fn tour_page(&self) -> Option<tour::Page> {
        let index = self.tour?.index;
        self.tour_pages().get(index).copied()
    }

    /// Whether the question about usage data is up.
    pub fn asking(&self) -> bool {
        self.tour_page() == Some(tour::Page::Question)
    }

    /// Whether the saved preferences are known. Before that, a new answer about usage data is not taken.
    pub fn prefs_known(&self) -> bool {
        self.usage.restored()
    }

    /// The answer to save: quitting on the question counts as a no.
    pub fn share_to_save(&self) -> Share {
        if self.share.is_unasked() && self.share_asked {
            Share::No
        } else {
            self.share
        }
    }

    /// The random ID of this installation; `None` unless usage data is shared.
    pub fn install_id(&self) -> Option<&str> {
        self.install
            .as_ref()
            .filter(|_| self.share == Share::Yes)
            .map(SavedInstallId::expose)
    }

    fn overlay_ok(&self) -> bool {
        self.overlay_status == OverlayStatus::Ok
    }
}

/// Everything that can happen to the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    /// Put the palette emoji `id` into an empty slot.
    ChooseEmoji {
        /// Slot 0 to 2.
        slot: usize,
        /// Palette id.
        id: String,
    },
    /// Press a slot: a chosen one is unselected.
    PressSlot(usize),
    /// Clear all slots.
    ResetDraft,
    /// Open the dropdown of an empty slot.
    OpenDropdown(usize),
    /// Close the open dropdown.
    CloseDropdown,
    /// Start the session with the chosen emoji.
    Start,
    /// Copy the session id.
    CopySessionId,
    /// Copy the join QR code (a picture) to the clipboard.
    CopyJoinQr,
    /// Something reached the clipboard: say so.
    Copied(Copied),
    /// The notice has been up long enough.
    CopyExpired,
    /// Copy the link to the join page.
    CopyJoinLink,
    /// Copy the recap of the talk as text.
    /// Copies the recap's card as a picture.
    CopyRecapPicture,
    /// Leave the recap for a new session.
    CloseRecap,
    /// The celebration switch.
    SetCelebrate(bool),
    /// Keep the main window on top, or not.
    SetPinned(bool),
    /// Choose where the reactions are shown.
    SetLayout(Layout),
    /// Switch the edge glow on or off (for every layout).
    SetGlow(bool),
    /// How many reactions are drawn.
    SetDensity(Density),
    /// Choose a display.
    ChooseDisplay(DisplayKey),
    /// End the session.
    EndSession {
        /// Unix seconds.
        now: i64,
    },
    /// Reconnect the stream.
    Reconnect,
    /// Go to a tab. `Setup` and `Session` are one tab: it shows the session when there is one.
    GoTab(Route),
    /// Dismiss the notice.
    DismissNotice,
    /// Put away the warning that votes may be missing.
    DismissMissing,
    /// The display list changed.
    DisplaysChanged(Vec<DisplayInfo>),
    /// The overlay reported its capabilities after `show()`.
    OverlayReported(OverlayReport),
    /// An event from the network or a timer.
    Session(Event),
    /// The half-second sample tick.
    Sample {
        /// Seconds on the caller's clock.
        t: f64,
    },
    /// Preferences and session restored at start.
    Restore(Restored),
    /// Show the guide again, from its first page.
    ShowTour,
    /// The window of a new installation is open: bring the guide's content in.
    RevealTour,
    /// The next page of the guide; after the last one, the question or out.
    TourNext,
    /// The page before.
    TourBack,
    /// "Skip": to the question, or out if it is answered.
    SkipTour,
    /// The window was closed: leave the guide. On the question that is a no; on a page before it the question stays open.
    EndTour,
    /// An answer to the question about usage data. Ignored when the question is not up (a second press while it leaves).
    AnswerShare(bool),
    /// The switch in the settings: an answer too.
    SetShare(bool),
    /// The ID the app layer made for this installation, after a yes. Not taken without one.
    InstallId(Option<SavedInstallId>),
    /// Copy that ID.
    CopyInstallId,
    /// Time passed; it comes about once an hour, with or without a window or a session.
    Clock {
        /// Unix seconds.
        now: i64,
    },
    /// Open one of the app's links in the browser.
    OpenLink(Link),
    /// The updater reports.
    UpdateOutcome(UpdateOutcome),
    /// The updater has something to offer, or no longer.
    UpdateOffered(Option<UpdateOffer>),
    /// Show the join code in its own window, or take it away.
    ToggleJoinWindow,
    /// The presenter closed that window.
    JoinWindowClosed,
    /// The presenter pressed *Update* (or *Download*, or *Restart*).
    TakeUpdate,
    /// The presenter put the update line away.
    DismissUpdate,
}

/// What is read back at start.
#[derive(Debug, Clone, PartialEq)]
pub struct Restored {
    /// Saved celebration switch.
    pub celebrate: bool,
    /// Saved "stay on top" switch.
    pub pinned: bool,
    /// Saved layout of the reactions.
    pub layout: Layout,
    /// Saved edge glow switch.
    pub glow: bool,
    /// Saved choice of how many reactions are drawn.
    pub density: Density,
    /// Saved display choice.
    pub display: Option<DisplayKey>,
    /// Saved session and its token.
    pub session: Option<(Session, String)>,
    /// The saved talk of that session.
    pub talk: Option<crate::persist::SavedTalk>,
    /// The recap that was up, or that of a saved session which cannot be resumed. Boxed: an intent stays small.
    pub recap: Option<Box<Recap>>,
    /// Unix seconds, for the token check (M3).
    pub now: i64,
    /// Seconds on the sample clock, where the rate histories start.
    pub t: f64,
    /// Whether the guide has been shown before.
    pub tour_seen: bool,
    /// The saved answer about usage data.
    pub share: Share,
    /// The saved ID that goes with a yes.
    pub install: Option<SavedInstallId>,
    /// A session was saved, but it cannot be resumed.
    pub session_lost: Option<crate::persist::Lost>,
    /// Nothing at all has been saved yet.
    pub new_installation: bool,
    /// There is a settings file, but it could not be read: the rest are defaults (except an answer that could be read).
    pub unreadable: bool,
}

impl Default for Restored {
    /// What a new installation starts with.
    fn default() -> Self {
        let prefs = crate::persist::Prefs::default();
        Self {
            celebrate: prefs.celebrate,
            pinned: prefs.pinned,
            layout: prefs.layout,
            glow: prefs.glow,
            density: prefs.density,
            display: None,
            session: None,
            talk: None,
            recap: None,
            session_lost: None,
            now: 0,
            t: f64::NAN,
            tour_seen: false,
            share: Share::Unasked,
            install: None,
            new_installation: true,
            unreadable: false,
        }
    }
}

/// Commands for the overlay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayCmd {
    /// Show the overlay.
    Show,
    /// Hide the overlay.
    Hide,
    /// Start a particle.
    Spawn(String),
    /// How many reactions are drawn.
    Density(Density),
    /// Move to a display.
    MoveTo(DisplayKey),
    /// How the next reactions look: where they come from, and whether they glow at the edge.
    Look {
        /// The layout.
        layout: Layout,
        /// The edge glow.
        glow: bool,
    },
}

/// What the shell carries out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppEffect {
    /// Open the window with the join code, or close it.
    ShowJoinWindow(bool),
    /// The presenter's answer to the update offered: take it, or not now.
    AnswerUpdate(bool),
    /// Put the recap's card on the clipboard as a picture.
    CopyRecapPicture,
    /// Send to the net thread.
    Net(NetCmd),
    /// Start the retry timer.
    StartRetryTimer {
        /// Seconds to wait.
        secs: u32,
    },
    /// Cancel the retry timer.
    CancelRetryTimer,
    /// Command to the overlay.
    Overlay(OverlayCmd),
    /// Put text on the clipboard.
    CopyText(String),
    /// Put a branded QR code of this join link on the clipboard as a picture.
    CopyJoinQr(String),
    /// Open a URL in the browser.
    OpenUrl(String),
    /// Save the preferences (celebrate, pinned, display, layout, glow, whether the guide was shown, the answer about
    /// usage data: [`State::share_to_save`], and the installation ID that goes with a yes: [`State::install_id`]).
    SavePrefs,
    /// Open the window for the guide, and reveal it once the window is up.
    ShowTourWindow,
    /// Save the session and token (the machine's Persist).
    SaveSession,
    /// The presenter ended this session: keep what it takes to tell the server until it has answered.
    RememberEnd(PendingEnd),
    /// Send a usage event. Only made while the presenter shares usage data.
    Telemetry(AppEvent),
    /// The presenter stopped sharing: drop whatever is waiting to be sent. The [`AppEffect::SavePrefs`] after it removes the
    /// installation's ID from the disk.
    ForgetInstall,
}

/// Applies one intent and returns the effects. Total: never panics.
pub fn apply(state: &mut State, intent: Intent) -> Vec<AppEffect> {
    let mut fx = Vec::new();
    match intent {
        Intent::ChooseEmoji { slot, id } => {
            let idx = PALETTE.iter().position(|e| e.id == id);
            let taken = idx.is_some_and(|i| state.setup.slots.contains(&Some(i)));
            if let (Some(idx), false, Some(cell @ None)) =
                (idx, taken, state.setup.slots.get_mut(slot))
            {
                *cell = Some(idx);
                state.setup.open = None;
            }
        }
        Intent::PressSlot(slot) => {
            // Pressing an empty slot changes nothing. The later picks move up, so the slots stay in pick order.
            if let Some(rest) = state.setup.slots.get_mut(slot..)
                && rest.first().is_some_and(Option::is_some)
            {
                rest[0] = None;
                rest.rotate_left(1);
            }
        }
        Intent::ResetDraft => state.setup = SetupDraft::default(),
        Intent::OpenDropdown(slot) => {
            if state.setup.slots.get(slot).is_some_and(Option::is_none) {
                state.setup.open = Some(slot);
            }
        }
        Intent::CloseDropdown => state.setup.open = None,
        Intent::Start => {
            if state.can_start() {
                state.setup.open = None;
                let ids = state.setup.chosen_ids();
                run_machine(state, Event::UserCreate { emoji_ids: ids }, &mut fx);
            }
        }
        Intent::CopySessionId => {
            if let Some(s) = state.machine.session() {
                fx.push(AppEffect::CopyText(s.id.clone()));
                state.note_copy(Copied::Code);
                emit(state, AppEvent::InviteUsed { how: Invite::Code }, &mut fx);
            }
        }
        Intent::Copied(what) => {
            state.note_copy(what);
            if what == Copied::RecapPicture {
                emit(state, AppEvent::RecapCopied {}, &mut fx);
            }
        }
        Intent::CopyExpired => state.copied = None,
        Intent::CopyJoinQr => {
            if let Some(url) = state.join_url() {
                fx.push(AppEffect::CopyJoinQr(url));
                emit(state, AppEvent::InviteUsed { how: Invite::Qr }, &mut fx);
            }
        }
        Intent::CopyJoinLink => {
            if let Some(url) = state.join_url() {
                fx.push(AppEffect::CopyText(url));
                state.note_copy(Copied::Link);
                emit(state, AppEvent::InviteUsed { how: Invite::Link }, &mut fx);
            }
        }
        Intent::CopyRecapPicture => {
            // The app draws the card and says when it is on the clipboard (`Intent::Copied`).
            if state.recap.is_some() {
                fx.push(AppEffect::CopyRecapPicture);
            }
        }
        Intent::CloseRecap => {
            if state.recap.take().is_some() {
                fx.push(AppEffect::SaveSession);
            }
        }
        Intent::SetCelebrate(on) => {
            let changed = std::mem::replace(&mut state.celebrate, on) != on;
            if !on {
                fx.push(AppEffect::Overlay(OverlayCmd::Hide));
            } else if state.overlay_ok() || state.overlay_retry {
                // A failed overlay is tried again: its new report says how that went.
                fx.push(AppEffect::Overlay(OverlayCmd::Show));
            }
            fx.push(AppEffect::SavePrefs);
            setting(state, changed, Setting::Celebrate(on), &mut fx);
        }
        Intent::SetPinned(on) => {
            let changed = std::mem::replace(&mut state.pinned, on) != on;
            fx.push(AppEffect::SavePrefs);
            setting(state, changed, Setting::Pinned(on), &mut fx);
        }
        Intent::SetLayout(layout) => {
            let changed = std::mem::replace(&mut state.layout, layout) != layout;
            fx.push(AppEffect::Overlay(OverlayCmd::Look {
                layout,
                glow: state.glow,
            }));
            fx.push(AppEffect::SavePrefs);
            setting(state, changed, Setting::Layout(layout), &mut fx);
        }
        Intent::SetGlow(on) => {
            let changed = std::mem::replace(&mut state.glow, on) != on;
            fx.push(AppEffect::Overlay(OverlayCmd::Look {
                layout: state.layout,
                glow: on,
            }));
            fx.push(AppEffect::SavePrefs);
            setting(state, changed, Setting::Glow(on), &mut fx);
        }
        // A press on the chosen one says the same again.
        Intent::SetDensity(density) if density == state.density => {}
        Intent::SetDensity(density) => {
            state.density = density;
            fx.push(AppEffect::Overlay(OverlayCmd::Density(density)));
            fx.push(AppEffect::SavePrefs);
            setting(state, true, Setting::Density(density), &mut fx);
        }
        Intent::ChooseDisplay(key) => {
            if display::resolve(&key, &state.displays).is_some() {
                state.preferred = Some(key.clone());
                let changed = state.chosen.replace(key.clone()).as_ref() != Some(&key);
                fx.push(AppEffect::Overlay(OverlayCmd::MoveTo(key)));
                fx.push(AppEffect::SavePrefs);
                let value = Setting::Display(DisplayChange::Changed);
                setting(state, changed, value, &mut fx);
            }
        }
        Intent::EndSession { now } => {
            let m = &state.machine;
            let ending = m
                .session()
                .zip(m.token())
                .map(|(s, token)| PendingEnd::new(&s.id, token));
            run_machine(state, Event::UserEnd { now }, &mut fx);
            // Saved before the DELETE is asked for, so that quitting or a crash cannot lose it.
            if let Some(ending) = ending
                && fx.contains(&AppEffect::Net(NetCmd::EndSession))
            {
                fx.insert(0, AppEffect::RememberEnd(ending));
            }
        }
        Intent::Reconnect => run_machine(state, Event::Reconnect, &mut fx),
        Intent::GoTab(route) => {
            state.route = match route {
                Route::Settings => Route::Settings,
                Route::Setup | Route::Session => {
                    if state.machine.session().is_some() {
                        Route::Session
                    } else {
                        Route::Setup
                    }
                }
            };
        }
        // One × for whichever alert is showing.
        Intent::DismissNotice if state.notice().is_none() => {
            if let Some(o) = &mut state.lost {
                o.dismissed = true;
            }
        }
        Intent::DismissNotice => run_machine(state, Event::DismissNotice, &mut fx),
        Intent::DismissMissing => run_machine(state, Event::DismissMissing, &mut fx),
        Intent::DisplaysChanged(list) => {
            state.displays = list;
            reresolve(state, &mut fx);
            telemetry::displays_listed(state, &mut fx);
        }
        Intent::OverlayReported(report) => {
            state.overlay_status = overlay::evaluate(&report);
            state.overlay_retry = !state.overlay_ok() && report.may_pass();
            if !state.overlay_ok() {
                fx.push(AppEffect::Overlay(OverlayCmd::Hide));
            }
            let event = AppEvent::OverlayChecked {
                click_through: report.click_through,
                on_top: report.always_on_top,
                placement: report.placement,
            };
            emit(state, event, &mut fx);
        }
        Intent::Session(event) => run_machine(state, event, &mut fx),
        Intent::Sample { t } => {
            // A sample older than the clock is ignored whole, as `RateHistory` ignores it: the
            // clock never steps back (after a scene is posed, say).
            if t.is_finite() && t >= state.clock {
                state.clock = t;
                if let Some(o) = &mut state.lost {
                    let shown = o.shown;
                    o.tick(t);
                    if o.shown && !shown {
                        run_machine(state, Event::StreamLost, &mut fx);
                    }
                }
                if let Some(o) = &mut state.starting {
                    o.tick(t);
                    if o.shown && !std::mem::replace(&mut o.said, true) {
                        state.note_copy(Copied::SlowStart);
                    }
                }
                if state.machine.session().is_some() {
                    let origin = *state.talk_origin.get_or_insert(t);
                    state.live_since.get_or_insert(t);
                    state.timeline.advance((t - origin).max(0.0) as u64);
                }
                // B21: whatever the route is.
                let counts = state
                    .machine
                    .session()
                    .map(|s| s.options.iter().map(|o| o.count));
                for (h, count) in state.histories.iter_mut().zip(counts.into_iter().flatten()) {
                    h.sample(t, count);
                }
            }
        }
        Intent::Restore(r) => restore(state, r, &mut fx),
        Intent::ShowTour => {
            state.tour = Some(Tour {
                index: 0,
                backwards: false,
                revealed: true,
            });
        }
        Intent::RevealTour => {
            if let Some(t) = &mut state.tour {
                t.revealed = true;
            }
        }
        Intent::TourNext => {
            let last = tour::pages(state.support_link, false).len() - 1;
            match &mut state.tour {
                Some(t) if t.index < last => {
                    t.index += 1;
                    t.backwards = false;
                }
                _ => finish_guide(state, TourLeft::Finished, &mut fx),
            }
        }
        Intent::TourBack => {
            // Not from the question: once it has been shown, leaving it is an answer.
            if !state.asking()
                && let Some(t) = &mut state.tour
                && t.index > 0
            {
                t.index -= 1;
                t.backwards = true;
            }
        }
        Intent::SkipTour => finish_guide(state, TourLeft::Skipped, &mut fx),
        Intent::EndTour => {
            if state.asking() {
                telemetry::answer(state, false, &mut fx);
            } else if let Some(page) = state.tour_page() {
                telemetry::tour_done(state, TourLeft::Skipped, page, &mut fx);
                leave_tour(state);
            }
        }
        Intent::AnswerShare(yes) => {
            if state.asking() {
                telemetry::answer(state, yes, &mut fx);
                if yes {
                    state.note_copy(Copied::Thanks);
                }
            }
        }
        Intent::SetShare(on) => telemetry::answer(state, on, &mut fx),
        Intent::InstallId(id) => {
            if state.share == Share::Yes {
                state.install = id;
            }
        }
        Intent::CopyInstallId => {
            if let Some(id) = state.install_id() {
                fx.push(AppEffect::CopyText(id.to_string()));
                state.note_copy(Copied::InstallId);
            }
        }
        Intent::Clock { now } => telemetry::clock(state, now, &mut fx),
        Intent::OpenLink(link) => {
            fx.push(AppEffect::OpenUrl(link.url().to_string()));
            emit(state, AppEvent::LinkOpened { link }, &mut fx);
        }
        Intent::UpdateOutcome(outcome) => emit(state, outcome.into(), &mut fx),
        Intent::UpdateOffered(offer) => state.update = offer,
        Intent::ToggleJoinWindow => {
            if state.join_window || state.session().is_some() {
                state.join_window = !state.join_window;
                fx.push(AppEffect::ShowJoinWindow(state.join_window));
                if state.join_window {
                    emit(
                        state,
                        AppEvent::InviteUsed {
                            how: Invite::Screen,
                        },
                        &mut fx,
                    );
                }
            }
        }
        Intent::JoinWindowClosed => state.join_window = false,
        Intent::TakeUpdate => fx.push(AppEffect::AnswerUpdate(true)),
        Intent::DismissUpdate => {
            state.update_dismissed = state.update.as_ref().map(|u| u.version.clone());
            fx.push(AppEffect::AnswerUpdate(false));
        }
    }
    // A code that leads nowhere is not left on screen.
    if state.join_window && state.session().is_none() {
        state.join_window = false;
        fx.push(AppEffect::ShowJoinWindow(false));
    }
    fx
}

/// Counts a setting that got another value, not a press on the value it had.
fn setting(state: &State, changed: bool, value: Setting, fx: &mut Vec<AppEffect>) {
    if changed {
        emit(state, AppEvent::SettingChanged(value), fx);
    }
}

/// From a page of the guide to the question, or out when that is answered. Nothing on the question itself: it has its answers.
fn finish_guide(state: &mut State, left: TourLeft, fx: &mut Vec<AppEffect>) {
    let Some(page) = state.tour_page().filter(|p| *p != tour::Page::Question) else {
        return;
    };
    telemetry::tour_done(state, left, page, fx);
    if state.tour_pages().contains(&tour::Page::Question) {
        telemetry::ask(state, true, fx);
    } else {
        leave_tour(state);
    }
}

/// Leaves the guide, to the session if there is one, else to a new one.
fn leave_tour(state: &mut State) {
    if state.tour.take().is_some() {
        state.route = if state.machine.session().is_some() {
            Route::Session
        } else {
            Route::Setup
        };
    }
}

/// Keeps track of a running session's lost stream: the alert comes only if it stays away ([`Outage::tick`]), and "Connected
/// again" only if the alert did, once per outage. A first connect that fails is not "lost".
fn tell_connection(state: &mut State, before: StreamState, proved: bool) {
    let after = state.machine.stream();
    if state.machine.session().is_none() || proved {
        state.lost = None;
    } else if before == StreamState::Connected && after != StreamState::Connected {
        let outage = state.lost.get_or_insert_default();
        outage.open = false;
    } else if after == StreamState::Connected
        && let Some(outage) = &mut state.lost
    {
        outage.open = true;
        if outage.first {
            // Nothing to say: the alert just goes, and a loss from here on is a loss.
            *outage = Outage {
                open: true,
                ..Outage::default()
            };
        } else if outage.shown && !std::mem::replace(&mut outage.said, true) {
            state.note_copy(Copied::ConnectedAgain);
        }
    }
}

/// Steps the machine and brings route, histories and draft in line with the result.
fn run_machine(state: &mut State, event: Event, fx: &mut Vec<AppEffect>) {
    let had = state.machine.session().is_some();
    let before: Vec<u64> = counts(state);
    let ending: Vec<VoteOption> = state
        .machine
        .session()
        .map(|s| s.options.clone())
        .unwrap_or_default();
    let phase = state.machine.phase();
    let failure = match &event {
        Event::CreateFailed { status, .. } if phase == Phase::Creating => {
            Some(Failure::Create { status: *status })
        }
        // Only when the net thread gives the DELETE up; nothing is shown.
        Event::EndFailed { status } => Some(Failure::End { status: *status }),
        Event::StreamEnded { .. } | Event::StreamRefused { .. } => Some(Failure::Stream),
        _ => None,
    };
    let stream = state.machine.stream();
    let proved = event == Event::StreamProved;
    let effects = machine::step(&mut state.machine, event);
    tell_connection(state, stream, proved);
    for e in effects {
        match e {
            machine::Effect::Net(c) => fx.push(AppEffect::Net(c)),
            machine::Effect::Persist => fx.push(AppEffect::SaveSession),
            machine::Effect::Spawn(emoji) => {
                if state.celebrate && state.overlay_ok() {
                    fx.push(AppEffect::Overlay(OverlayCmd::Spawn(emoji)));
                }
            }
            machine::Effect::StartRetryTimer { secs } => {
                fx.push(AppEffect::StartRetryTimer { secs });
            }
            machine::Effect::CancelRetryTimer => fx.push(AppEffect::CancelRetryTimer),
        }
    }
    let has = state.machine.session().is_some();
    if state.machine.phase() != Phase::Creating {
        state.starting = None;
        // What it was said about is over.
        if state.copied == Some(Copied::SlowStart) {
            state.copied = None;
        }
    } else {
        state.starting.get_or_insert(Outage {
            first: true,
            ..Outage::default()
        });
    }
    if has && !had {
        state.lost = Some(Outage {
            first: true,
            ..Outage::default()
        });
    }
    if let Some(what) = failure.filter(|what| is_failure(state, *what)) {
        emit(state, AppEvent::Failed(what), fx);
    }
    if state.machine.stream() == StreamState::Connected {
        state.usage.outage_counted = false;
    }
    match (had, has) {
        (false, true) => {
            state.usage.outage_counted = false;
            state.timeline = Timeline::default();
            state.talk_origin = None;
            state.live_since = None;
            state.recap = None;
            state.histories = counts(state).iter().map(|_| RateHistory::new()).collect();
            state.setup = SetupDraft::default();
            if state.celebrate && state.overlay_retry {
                fx.push(AppEffect::Overlay(OverlayCmd::Show));
            }
            if state.route == Route::Setup {
                state.route = Route::Session;
            }
        }
        (true, false) => {
            state.histories.clear();
            let timeline = std::mem::take(&mut state.timeline);
            state.talk_origin = None;
            state.recap = Recap::of(&ending, timeline);
            // OPEN: the old app rebuilt the configurator on navigation, so the draft is empty
            // after a session; the same here.
            state.setup = SetupDraft::default();
            if state.route == Route::Session {
                state.route = Route::Setup;
            }
        }
        (true, true) => {
            // The vote that was counted: sample at once (same lookup as the machine's own count).
            let after = counts(state);
            if after.len() == before.len() {
                for (i, (a, b)) in after.iter().zip(&before).enumerate() {
                    if a != b
                        && let Some(h) = state.histories.get_mut(i)
                    {
                        h.on_vote(state.clock, *a);
                    }
                    for _ in *b..*a {
                        state.timeline.record(i, after.len());
                    }
                }
            }
        }
        (false, false) => {}
    }
}

/// Whether what went wrong is a failure to the presenter, after the machine has taken it in.
fn is_failure(state: &mut State, what: Failure) -> bool {
    match what {
        // One per outage, whether the stream had been open or not; the retries after it are the same outage.
        Failure::Stream => {
            matches!(state.machine.stream(), StreamState::Retrying { .. })
                && !std::mem::replace(&mut state.usage.outage_counted, true)
        }
        // A session the server no longer knows has ended all the same (B11).
        Failure::End { status } => !matches!(status, Some(401 | 403 | 404)),
        _ => true,
    }
}

fn counts(state: &State) -> Vec<u64> {
    state
        .machine
        .session()
        .map(|s| s.options.iter().map(|o| o.count).collect())
        .unwrap_or_default()
}

/// Re-resolves the chosen display against the current list; moves the overlay when it changed.
fn reresolve(state: &mut State, fx: &mut Vec<AppEffect>) {
    let now = display::effective(state.preferred.as_ref(), &state.displays);
    if now != state.chosen {
        if let Some(key) = &now {
            fx.push(AppEffect::Overlay(OverlayCmd::MoveTo(key.clone())));
        }
        state.chosen = now;
    }
}

fn restore(state: &mut State, r: Restored, fx: &mut Vec<AppEffect>) {
    // A yes and its ID are saved together. One without the other is what a crash in the middle of an answer leaves behind; then
    // nothing is shared, and what is on disk is put right.
    let whole = (r.share == Share::Yes) == r.install.is_some();
    state.share = match r.share {
        Share::Yes if !whole => Share::No,
        share => share,
    };
    state.install = r.install.filter(|_| state.share == Share::Yes);
    if !whole && !r.unreadable {
        fx.push(AppEffect::SavePrefs);
    }
    telemetry::restored(state, r.now, r.new_installation, fx);
    // Not over a session, saved or already begun, nor over the guide, which leads to the question itself. And not when the
    // settings could not be read: asking saves, which would write over a file somebody may still repair.
    let ask = state.share.is_unasked()
        && !r.new_installation
        && !r.unreadable
        && r.session.is_none()
        && state.tour.is_none()
        && state.machine.phase() == Phase::NoSession;
    state.celebrate = r.celebrate;
    state.pinned = r.pinned;
    state.layout = r.layout;
    state.glow = r.glow;
    state.density = r.density;
    // The overlay starts with the default look (bottom right, glowing): it is told only of another one.
    if (r.layout, r.glow) != (Layout::default(), true) {
        fx.push(AppEffect::Overlay(OverlayCmd::Look {
            layout: r.layout,
            glow: r.glow,
        }));
    }
    state.preferred = r.display;
    if r.t.is_finite() {
        state.clock = r.t;
    }
    reresolve(state, fx);
    if r.session.is_none() && state.machine.phase() == Phase::NoSession {
        state.recap = r.recap.map(|recap| *recap);
    }
    if r.celebrate && state.overlay_ok() {
        fx.push(AppEffect::Overlay(OverlayCmd::Show));
    }
    if let Some((session, token)) = r.session {
        // Should the token have run out while the app was closed, this is what is left of the talk.
        let left = r
            .talk
            .as_ref()
            .filter(|t| t.session_id == session.id)
            .and_then(|t| Recap::of(&session.options, t.timeline.clone()));
        let event = Event::AppStart {
            session,
            token,
            now: r.now,
        };
        run_machine(state, event, fx);
        if state.machine.session().is_none() {
            state.recap = left;
        }
        // The talk goes on from where it was saved, the time in between included.
        if let (Some(talk), Some(s)) = (r.talk, state.machine.session())
            && talk.session_id == s.id
        {
            let away = u64::try_from(r.now.saturating_sub(talk.saved_at)).unwrap_or(0);
            state.timeline = talk.timeline;
            state
                .timeline
                .advance(state.timeline.elapsed.saturating_add(away));
            state.talk_origin = Some(state.clock - state.timeline.elapsed as f64);
        }
        // A restored count is not a burst of votes: the rate starts at 0.
        if let Some(s) = state.machine.session() {
            state.histories = s
                .options
                .iter()
                .map(|o| RateHistory::starting_at(state.clock, o.count))
                .collect();
        }
    }
    if let Some(lost) = r.session_lost {
        let gone = lost == crate::persist::Lost::Gone;
        run_machine(state, Event::ResumeFailed { gone }, fx);
    }
    state.tour_seen = r.tour_seen;
    // Only for someone new, and never over a session that is running.
    if r.new_installation && !r.tour_seen && state.machine.session().is_none() {
        state.tour = Some(Tour {
            index: 0,
            backwards: false,
            revealed: false,
        });
        // Seen as soon as it is shown: quitting half way through does not bring it back.
        state.tour_seen = true;
        fx.push(AppEffect::SavePrefs);
        fx.push(AppEffect::ShowTourWindow);
    } else if ask {
        // Someone who had the app before the question existed, or closed the guide before it: asked once, on its own.
        telemetry::ask(state, false, fx);
        fx.push(AppEffect::ShowTourWindow);
    }
}

#[cfg(test)]
mod update_tests {
    use super::*;

    #[test]
    fn an_update_is_taken_or_put_away_for_its_version() {
        let mut s = State::new();
        let offer = |v: &str| {
            Intent::UpdateOffered(Some(UpdateOffer {
                version: v.into(),
                stage: UpdateStage::Ready,
            }))
        };
        apply(&mut s, offer("2.1.0"));
        assert_eq!(
            apply(&mut s, Intent::TakeUpdate),
            [AppEffect::AnswerUpdate(true)]
        );
        assert_eq!(
            apply(&mut s, Intent::DismissUpdate),
            [AppEffect::AnswerUpdate(false)]
        );
        assert!(s.update_shown().is_none());
        apply(&mut s, offer("2.2.0"));
        assert!(s.update_shown().is_some(), "a newer one is told again");
    }
}
