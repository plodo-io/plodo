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
#[cfg(test)]
mod tests;
pub mod tour;

use crate::emoji::{PALETTE, PaletteEmoji};
use crate::layout::Layout;
use crate::machine::{self, Event, NetCmd, Notice, Phase, Pill, SessionMachine};
use crate::session::Session;
use crate::stats::RateHistory;
use crate::timeline::Timeline;
pub use display::{DisplayInfo, DisplayKey};
pub use overlay::{Capability, OverlayReport, OverlayStatus};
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

/// What a copy put on the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Copied {
    /// The session code.
    Code,
    /// The picture of the join QR code.
    Qr,
    /// The recap of a talk.
    Recap,
}

/// What is left of a talk that has ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recap {
    /// The reactions of the session and how often each came.
    pub options: Vec<(String, u64)>,
    /// When they came.
    pub timeline: Timeline,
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
    /// The site the audience joins on: the backend's, which is not the production one in a QA or local build.
    pub site: String,
    /// Whether the app links to the project's sponsorship page. The Mac App Store version may not.
    pub support_link: bool,
    /// The guide, while it is up: it takes the whole window.
    pub tour: Option<Tour>,
    /// Whether the guide has been shown to this installation (saved).
    pub tour_seen: bool,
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
    /// Whether the overlay can be used.
    pub overlay_status: OverlayStatus,
    /// What was just copied, and the count of copies so far.
    copied: Option<Copied>,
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
    /// The state at launch: setup screen, nothing chosen, celebration off.
    pub fn new() -> Self {
        Self {
            route: Route::Setup,
            setup: SetupDraft::default(),
            machine: SessionMachine::new(),
            histories: Vec::new(),
            timeline: Timeline::default(),
            recap: None,
            site: strings::SITE_URL.to_string(),
            support_link: true,
            tour: None,
            tour_seen: false,
            talk_origin: None,
            live_since: None,
            celebrate: true,
            pinned: false,
            layout: Layout::default(),
            glow: true,
            overlay_status: OverlayStatus::Ok,
            copied: None,
            copies: 0,
            displays: Vec::new(),
            preferred: None,
            chosen: None,
            clock: 0.0,
        }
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
            .map(|s| format!("{}/#/start/{}", self.site, s.id))
    }

    /// The site as people type it: no scheme and no `www.`.
    pub fn site_name(&self) -> &str {
        let host = self
            .site
            .split_once("://")
            .map_or(self.site.as_str(), |(_, h)| h);
        host.strip_prefix("www.").unwrap_or(host)
    }

    /// What the notice says was copied, with a number that changes on every copy.
    pub fn copied(&self) -> Option<(Copied, u32)> {
        self.copied.map(|what| (what, self.copies))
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
        self.machine.pill()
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
    /// Open the join page.
    OpenJoinPage,
    /// Copy the recap of the talk as text.
    CopyRecap,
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
    /// The next page of the guide; on the last one, leave it.
    TourNext,
    /// The page before.
    TourBack,
    /// Leave the guide: "Skip", or the window was closed.
    EndTour,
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
    /// Saved display choice.
    pub display: Option<DisplayKey>,
    /// Saved session and its token.
    pub session: Option<(Session, String)>,
    /// The saved talk of that session.
    pub talk: Option<crate::persist::SavedTalk>,
    /// Unix seconds, for the token check (M3).
    pub now: i64,
    /// Seconds on the sample clock, where the rate histories start.
    pub t: f64,
    /// Whether the guide has been shown before.
    pub tour_seen: bool,
    /// Nothing at all has been saved yet.
    pub new_installation: bool,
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
    /// Save the preferences (celebrate, pinned, display, layout, glow, whether the guide was shown).
    SavePrefs,
    /// Open the window for the guide, and reveal it once the window is up.
    ShowTourWindow,
    /// Save the session and token (the machine's Persist).
    SaveSession,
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
            }
        }
        Intent::Copied(what) => state.note_copy(what),
        Intent::CopyExpired => state.copied = None,
        Intent::CopyJoinQr => {
            if let Some(url) = state.join_url() {
                fx.push(AppEffect::CopyJoinQr(url));
            }
        }
        Intent::OpenJoinPage => {
            if let Some(url) = state.join_url() {
                fx.push(AppEffect::OpenUrl(url));
            }
        }
        Intent::CopyRecap => {
            if let Some(text) = state.recap.as_ref().map(recap_text) {
                fx.push(AppEffect::CopyText(text));
                state.note_copy(Copied::Recap);
            }
        }
        Intent::CloseRecap => state.recap = None,
        Intent::SetCelebrate(on) => {
            state.celebrate = on;
            if !on {
                fx.push(AppEffect::Overlay(OverlayCmd::Hide));
            } else if state.overlay_ok() {
                fx.push(AppEffect::Overlay(OverlayCmd::Show));
            }
            fx.push(AppEffect::SavePrefs);
        }
        Intent::SetPinned(on) => {
            state.pinned = on;
            fx.push(AppEffect::SavePrefs);
        }
        Intent::SetLayout(layout) => {
            state.layout = layout;
            fx.push(AppEffect::Overlay(OverlayCmd::Look {
                layout,
                glow: state.glow,
            }));
            fx.push(AppEffect::SavePrefs);
        }
        Intent::SetGlow(on) => {
            state.glow = on;
            fx.push(AppEffect::Overlay(OverlayCmd::Look {
                layout: state.layout,
                glow: on,
            }));
            fx.push(AppEffect::SavePrefs);
        }
        Intent::ChooseDisplay(key) => {
            if display::resolve(&key, &state.displays).is_some() {
                state.preferred = Some(key.clone());
                state.chosen = Some(key.clone());
                fx.push(AppEffect::Overlay(OverlayCmd::MoveTo(key)));
                fx.push(AppEffect::SavePrefs);
            }
        }
        Intent::EndSession { now } => run_machine(state, Event::UserEnd { now }, &mut fx),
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
        Intent::DismissNotice => run_machine(state, Event::DismissNotice, &mut fx),
        Intent::DisplaysChanged(list) => {
            state.displays = list;
            reresolve(state, &mut fx);
        }
        Intent::OverlayReported(report) => {
            state.overlay_status = overlay::evaluate(&report);
            if !state.overlay_ok() {
                fx.push(AppEffect::Overlay(OverlayCmd::Hide));
            }
        }
        Intent::Session(event) => run_machine(state, event, &mut fx),
        Intent::Sample { t } => {
            // A sample older than the clock is ignored whole, as `RateHistory` ignores it: the
            // clock never steps back (after a scene is posed, say).
            if t.is_finite() && t >= state.clock {
                state.clock = t;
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
            let last = tour::pages(state.support_link).len() - 1;
            match &mut state.tour {
                Some(t) if t.index < last => {
                    t.index += 1;
                    t.backwards = false;
                }
                Some(_) => end_tour(state),
                None => {}
            }
        }
        Intent::TourBack => {
            if let Some(t) = &mut state.tour
                && t.index > 0
            {
                t.index -= 1;
                t.backwards = true;
            }
        }
        Intent::EndTour => end_tour(state),
    }
    fx
}

/// Leaves the guide, to the session if there is one, else to a new one.
fn end_tour(state: &mut State) {
    if state.tour.take().is_some() {
        state.route = if state.machine.session().is_some() {
            Route::Session
        } else {
            Route::Setup
        };
    }
}

/// Steps the machine and brings route, histories and draft in line with the result.
fn run_machine(state: &mut State, event: Event, fx: &mut Vec<AppEffect>) {
    let had = state.machine.session().is_some();
    let before: Vec<u64> = counts(state);
    let ending: Vec<(String, u64)> = state
        .machine
        .session()
        .map(|s| {
            s.options
                .iter()
                .map(|o| (o.emoji.clone(), o.count))
                .collect()
        })
        .unwrap_or_default();
    let effects = machine::step(&mut state.machine, event);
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
    match (had, has) {
        (false, true) => {
            state.timeline = Timeline::default();
            state.talk_origin = None;
            state.live_since = None;
            state.recap = None;
            state.histories = counts(state).iter().map(|_| RateHistory::new()).collect();
            state.setup = SetupDraft::default();
            if state.route == Route::Setup {
                state.route = Route::Session;
            }
        }
        (true, false) => {
            state.histories.clear();
            let timeline = std::mem::take(&mut state.timeline);
            state.talk_origin = None;
            // A talk nobody reacted to has nothing to tell.
            let reacted = ending.iter().any(|(_, n)| *n > 0);
            state.recap = reacted.then_some(Recap {
                options: ending,
                timeline,
            });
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

/// The recap as text, to paste into notes or a message.
fn recap_text(r: &Recap) -> String {
    let total: u64 = r.options.iter().map(|(_, n)| n).sum();
    let mut out = format!(
        "plodo: {total} reactions in {}\n",
        crate::timeline::clock(r.timeline.elapsed)
    );
    for (i, (emoji, n)) in r.options.iter().enumerate() {
        out.push_str(&format!("{emoji} {n}"));
        if let Some(m) = r.timeline.moment(Some(i)) {
            out.push_str(&format!(
                ", biggest burst {} at {}",
                m.count,
                crate::timeline::clock(m.at)
            ));
        }
        out.push('\n');
    }
    out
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
    state.celebrate = r.celebrate;
    state.pinned = r.pinned;
    state.layout = r.layout;
    state.glow = r.glow;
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
    if r.celebrate && state.overlay_ok() {
        fx.push(AppEffect::Overlay(OverlayCmd::Show));
    }
    if let Some((session, token)) = r.session {
        let event = Event::AppStart {
            session,
            token,
            now: r.now,
        };
        run_machine(state, event, fx);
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
    }
}
