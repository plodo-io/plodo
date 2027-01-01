//! Every user-visible text of the three screens. Whitespace of the original templates is collapsed
//! to single spaces. Inline links and emoji split a paragraph into consecutive segments.

// --- Tab bar (components/TabMenu.vue) ---
/// Tab title of the session screen.
pub const TAB_SESSION: &str = "Session";
/// Tab title of the settings screen.
pub const TAB_SETTINGS: &str = "Settings";

// --- Setup (views/SetupScreen.vue, components/VotingConfigurator.vue) ---
/// Title of the setup screen.
pub const SETUP_TITLE: &str = "New session";
/// Subtitle of the setup screen.
pub const SETUP_SUBTITLE: &str = "Pick up to three reactions";
/// Text of the start button.
pub const SETUP_START: &str = "Start session";
/// The Start button while the session is being created (it may be tried more than once).
pub const SETUP_STARTING: &str = "Starting…";
/// Small link under the setup screen.
pub const SETUP_FOOTER_SUPPORT_LINK: &str = "Support plodo";
/// Target of the support link.
pub const SETUP_FOOTER_SUPPORT_URL: &str = "https://github.com/sponsors/larsbaunwall";
/// Text of the site link.
pub const SETUP_FOOTER_SITE_LINK: &str = "plodo.io";
/// Target of the site link.
pub const SETUP_FOOTER_SITE_URL: &str = "https://www.plodo.io";
/// The terms line under the footnotes of the setup screen: words, link, target.
pub const SETUP_TERMS_BEFORE: &str = "By starting a session you accept the";
/// Link text of the terms line.
pub const SETUP_TERMS_LINK: &str = "terms";
/// Target of the terms link.
pub const SETUP_TERMS_URL: &str = "https://www.plodo.io/terms";

// --- Session (views/PlayingSession.vue) ---
/// Tooltip of the id button and the copy button.
pub const SESSION_COPY_TOOLTIP: &str = "Copy session code";
/// Tooltip of the button that copies the join QR code as a picture.
pub const SESSION_QR_TOOLTIP: &str = "Copy QR code for your slides";
/// The link's half of the copy button, and its chip on the invitation.
pub const SESSION_LINK_TOOLTIP: &str = "Copy the link to the join page";
/// Row label of the display select.
pub const SESSION_SCREEN_LABEL: &str = "Screen";
/// Row label of the celebration switch.
pub const SESSION_CELEBRATE_LABEL: &str = "Show celebration";
/// Tooltip of the celebration switch.
pub const SESSION_CELEBRATE_TOOLTIP: &str = "Toggle celebration on screen";
/// Text of the end button.
pub const SESSION_END: &str = "End session";
/// Placeholder of the display select (components/ScreenSelectionDropdown.vue).
pub const SCREEN_PLACEHOLDER: &str = "Select screen";
/// Tooltip of the reconnect button (components/SessionHealth.vue).
pub const RECONNECT_TOOLTIP: &str = "Reconnect";

// --- Settings (views/SettingsScreen.vue) ---
/// Heading of the first block.
pub const SETTINGS_CELEBRATION_TITLE: &str = "Celebration";
/// Row label of the display select.
/// Row of the layout picker in the settings.
pub const SETTINGS_LAYOUT_LABEL: &str = "Reaction layout";
/// Row of *Reactions on screen* on the session screen, and the tooltip of its choices.
pub const SESSION_DENSITY_LABEL: &str = "Reactions on screen";
pub const SESSION_DENSITY_TOOLTIP: &str = "How calm your screen stays";
/// Row of the edge glow switch in the settings, and its tooltip.
pub const SETTINGS_GLOW_LABEL: &str = "Edge glow";
pub const SETTINGS_GLOW_TOOLTIP: &str =
    "A soft glow in the colour of each emoji where it enters the screen";
pub const SETTINGS_SCREEN_LABEL: &str = "Celebration screen";
/// Text of the issue button.
pub const SETTINGS_ISSUE_BUTTON: &str = "Report a bug or idea";
/// Target of the issue button.
pub const SETTINGS_ISSUE_URL: &str = "https://github.com/plodo-io/plodo/issues/new";
/// The row about data: Apple asks for the privacy policy to be reachable from inside the app.
pub const SETTINGS_PRIVACY_LINK: &str = "Privacy policy";
/// Target of [`SETTINGS_PRIVACY_LINK`].
pub const SETTINGS_PRIVACY_URL: &str = "https://www.plodo.io/privacy";
/// Row of the usage data switch, and its tooltip (the tooltip's wording is ours).
pub const SETTINGS_SHARE_LABEL: &str = "Share usage data";
pub const SETTINGS_SHARE_TOOLTIP: &str = "Which features you use and what goes wrong";
/// The row under it while the switch is on. The tooltip's wording is ours.
pub const SETTINGS_INSTALL_LABEL: &str = "Installation ID";
pub const SETTINGS_INSTALL_COPY: &str = "Copy";
pub const SETTINGS_INSTALL_COPY_TOOLTIP: &str = "Copy the ID your usage data is stored under";
/// The attributions and licence texts of everything the app contains.
pub const SETTINGS_LICENCES_URL: &str =
    "https://github.com/plodo-io/plodo/blob/master/presenter/THIRD_PARTY_LICENSES.txt";
/// Heading "Privacy".
pub const SETTINGS_PRIVACY_TITLE: &str = "Privacy";
/// Heading "About".
pub const SETTINGS_ABOUT_TITLE: &str = "About";
/// About paragraph 1.
pub const SETTINGS_ABOUT_P1: &str = "plodo started out as an idea to get audiences more involved during online and offline presentations.";
/// The two links under it.
pub const SETTINGS_INVOLVED_LINK: &str = "Source code";
pub const SETTINGS_LICENCES_LINK: &str = "Licences";
/// Get-involved paragraph, link target.
pub const SETTINGS_INVOLVED_URL: &str = "https://github.com/plodo-io/plodo";

// OPEN: the three screens carry no text for these new elements; wording is mine.
/// Marker on a stat card while the stream gap may have lost votes (B19).
pub const VOTES_MAY_BE_MISSING: &str = "votes may be missing";

// --- Tooltips and notices added in plodo's Rust app; the wording is ours. ---
/// Tooltip of the pin button.
pub const PIN_TOOLTIP: &str = "Keep this window above other apps";
/// Tooltip of the session tab.
pub const TAB_SESSION_TOOLTIP: &str = "Your session and its reactions";
/// Tooltip of the settings tab.
pub const TAB_SETTINGS_TOOLTIP: &str = "Screen, layout and about";
/// Tooltip of an empty reaction slot.
pub const SLOT_CHOOSE_TOOLTIP: &str = "Pick a reaction";
/// Tooltip of a filled reaction slot.
pub const SLOT_REMOVE_TOOLTIP: &str = "Remove this reaction";
/// Tooltip of a reaction that waits because three are picked.
pub const SLOT_FULL_TOOLTIP: &str = "Three at most. Remove one first.";
/// Tooltip of the start button.
pub const START_TOOLTIP: &str = "Start a session with these reactions";
/// Tooltip of the start button while nothing is chosen.
pub const START_DISABLED_TOOLTIP: &str = "Pick a reaction first";
/// Tooltip of the end button.
pub const END_TOOLTIP: &str = "Stop collecting reactions";
/// Tooltip of the display select.
pub const SCREEN_TOOLTIP: &str = "Where the reactions appear";
/// Tooltip of the issue button.
pub const ISSUE_TOOLTIP: &str = "Report a bug or idea on GitHub";
/// Tooltip of the dismiss button of a notice.
pub const DISMISS_TOOLTIP: &str = "Hide this message";
/// Notice after copying the session code.
pub const COPIED_CODE: &str = "Code copied";
/// The toast after the link to the join page was copied.
pub const COPIED_LINK: &str = "Link copied";
/// Notice after the QR code was copied.
pub const COPIED_QR: &str = "QR code copied";
/// Notice after the installation ID was copied.
pub const COPIED_INSTALL_ID: &str = "ID copied";
/// The emoji drawn beside the four above.
pub const COPIED_EMOJI: &str = "\u{1F4CB}";
/// Notice after a yes to the question about usage data, and its emoji.
pub const THANKS: &str = "Thanks";
pub const THANKS_EMOJI: &str = "\u{1F64C}";
/// The toasts for the connection of a running session.
pub const CONNECTION_LOST: &str = "Connection lost";
pub const CONNECTED_AGAIN: &str = "Connected again";
pub const CONNECTED_AGAIN_EMOJI: &str = "\u{1F64C}";
/// Alert: a new session's stream has not opened yet, so no reaction can arrive.
pub const NOT_CONNECTED_YET: &str = "Reactions can't reach you just yet";
/// Toast: the server is slow to answer Start.
pub const SLOW_START: &str = "Still warming up, hang on";
pub const SLOW_START_EMOJI: &str = "\u{1F914}";
/// Alert: Start got no answer.
pub const START_OFFLINE: &str = "Can't reach plodo. Are you online?";
/// Alert: Start was answered with a server error.
pub const START_SERVER_TROUBLE: &str = "plodo is catching its breath. Try again shortly";
/// Alert: the part that talks to the server is gone.
pub const NEEDS_RESTART: &str = "plodo tripped. Restart it to carry on";
/// Alert at launch: a session was saved, but its key is gone.
pub const NOT_RESUMED: &str = "Couldn't bring back your last session";
/// The warning about a gap can be put away: its accessible name and tooltip.
pub const DISMISS_MISSING: &str = "Dismiss the warning";
/// The emoji beside a message that something went wrong.
pub const JOIN_SHOW: &str = "Show on screen";
/// The same two on the live row, beside a QR code icon.
pub const JOIN_SHOW_SHORT: &str = "Show";
pub const JOIN_HIDE_SHORT: &str = "Hide";
pub const JOIN_HIDE: &str = "Hide from screen";
pub const JOIN_SHOW_TOOLTIP: &str = "Show the join code in a window of its own";
pub const JOIN_HIDE_TOOLTIP: &str = "Close the window with the join code";
pub const JOIN_WINDOW_TITLE: &str = "plodo join code";
pub const UPDATE_EMOJI: &str = "\u{1F381}";
/// Beside the version in the update line.
pub const UPDATE_NOW: &str = "Update";
pub const UPDATE_DOWNLOAD: &str = "Download";
pub const UPDATE_RESTART: &str = "Restart";
pub const NOTICE_EMOJI: &str = "\u{1F615}";

/// The production site; a QA or local build replaces it with its backend's.
pub const SITE_URL: &str = "https://www.plodo.io";

/// Status while nobody has reacted yet.
pub const SESSION_WAITING: &str = "Waiting for the first reaction";
/// After the number of reactions of the last minute.
pub const SESSION_PACE: &str = "reactions in the last minute";
/// The same for one.
pub const SESSION_PACE_ONE: &str = "reaction in the last minute";
/// Title of the busiest thirty seconds.
pub const SESSION_MOMENT: &str = "Biggest moment";
/// Title of the recap.
pub const RECAP_TITLE: &str = "Take a bow";
/// Under the total on the recap's card.
pub const RECAP_CARD_REACTIONS: &str = "reactions from your audience";
/// Captions of the three figures on the card.
pub const RECAP_CARD_LENGTH: &str = "talk length";
pub const RECAP_CARD_MOMENT: &str = "loudest moment";
pub const RECAP_CARD_FAVOURITE: &str = "crowd favourite";
/// The card's signature.
pub const RECAP_CARD_SITE: &str = "plodo.io";
/// Closes the recap.
pub const RECAP_DONE: &str = "Done";
/// The name of the share button on the card: it copies the card.
pub const RECAP_PICTURE: &str = "Copy picture";
/// Tooltip of [`RECAP_PICTURE`].
pub const RECAP_PICTURE_TOOLTIP: &str = "Copy this card, to paste on a slide or in a message";
/// Said when it is on the clipboard.
pub const COPIED_PICTURE: &str = "Picture copied";

// --- The tour of a new installation (wording approved as a mockup, 2026-12-27) ---
pub const TOUR_SKIP: &str = "Skip";
pub const TOUR_NEXT: &str = "Next";
pub const TOUR_BACK: &str = "Back";
pub const TOUR_DONE: &str = "Get started";
/// The row of the settings screen that brings the tour back.
pub const SETTINGS_TOUR_ROW: &str = "Show the tour";
pub const TOUR_WELCOME_TITLE: &str = "Welcome to plodo";
pub const TOUR_WELCOME_TEXT: &str =
    "Live emoji reactions from your audience, floating over your slides.";
pub const TOUR_WHAT_TITLE: &str = "See how your\naudience reacts";
pub const TOUR_WHAT_TEXT: &str =
    "In the room or remote, they tap an emoji on their phone or laptop.";
pub const TOUR_HOW_TITLE: &str = "How it works";
/// The three steps: heading and words.
pub const TOUR_HOW_STEPS: [(&str, &str); 3] = [
    ("Pick your reactions", "Up to three, then start a session."),
    (
        "Share the code",
        "Copy the QR code onto a slide. No app or sign-up for the audience.",
    ),
    (
        "Present as usual",
        "Reactions appear over your slides. When you end, you get a recap.",
    ),
];
/// Where the app is: macOS, then Windows, then Linux.
pub const TOUR_WHERE_TITLE_MAC: &str = "plodo lives in\nyour menu bar";
pub const TOUR_WHERE_TITLE_TRAY: &str = "plodo lives in\nyour system tray";
pub const TOUR_WHERE_TEXT_MAC: &str = "Click the icon to open or hide the window. Closing it keeps plodo running. In a crowded menu bar the icon can be hidden.";
pub const TOUR_WHERE_TEXT_WINDOWS: &str = "Click the icon to open or hide the window. Closing it keeps plodo running. If you can't see the icon, look behind the ^ arrow.";
pub const TOUR_WHERE_TEXT_LINUX: &str =
    "Click the icon to open or hide the window. Closing it keeps plodo running.";
/// Tooltips of the tour's controls and of the settings row.
pub const TOUR_SKIP_TOOLTIP: &str = "Leave the tour";
pub const TOUR_NEXT_TOOLTIP: &str = "Next page";
pub const TOUR_DONE_TOOLTIP: &str = "Close the tour";
pub const TOUR_BACK_TOOLTIP: &str = "Previous page";
pub const SETTINGS_TOUR_TOOLTIP: &str = "What plodo does and where to find it";
pub const TOUR_WHERE_CLICK: &str = "Click here";
pub const TOUR_SUPPORT_TITLE: &str = "Free and open source";
pub const TOUR_SUPPORT_TEXT: &str = "If plodo helps your talks, you can support its development.";

// --- The question about usage data, after the tour ---
pub const QUESTION_TITLE: &str = "Help make plodo better?";
pub const QUESTION_LEAD: &str =
    "Tell us which features help in a talk, and what breaks. That's how we pick what to fix next.";
/// What a yes shares, and what is never shared: emoji and words.
pub const QUESTION_ROWS: [(&str, &str); 3] = [
    (
        "\u{1F4CA}",
        "Features you use, errors, app and system version",
    ),
    (
        "\u{1F3B2}",
        "A random ID for this installation, linked to the sessions you start and their statistics",
    ),
    (
        "\u{1F512}",
        "Never names, session codes or anything you type",
    ),
];
pub const QUESTION_FOOTNOTE: &str =
    "Stored in the EU, never sold or used for ads. Change your mind any time in Settings.";
pub const QUESTION_NO: &str = "No, thanks";
pub const QUESTION_YES: &str = "Yes, share";
/// Tooltips of the two answers. The wording is ours.
pub const QUESTION_NO_TOOLTIP: &str = "No usage data is sent";
pub const QUESTION_YES_TOOLTIP: &str = "You can switch this off in Settings";
