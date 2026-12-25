//! Every user-visible text of the three screens. Whitespace of the original templates is collapsed
//! to single spaces. Inline links and emoji split a paragraph into consecutive segments.

// --- Tab bar (components/TabMenu.vue) ---
/// Tab title of the session screen.
pub const TAB_SESSION: &str = "Session";
/// Tab title of the settings screen.
pub const TAB_SETTINGS: &str = "Settings";

// --- Setup (views/SetupScreen.vue, components/VotingConfigurator.vue) ---
/// Title of the setup screen.
pub const SETUP_TITLE: &str = "Welcome to plodo";
/// Subtitle of the setup screen.
pub const SETUP_SUBTITLE: &str = "Set up a new feedback session:";
/// Text of the start button.
pub const SETUP_START: &str = "Start session";
/// Tooltip of the reset button.
pub const SETUP_RESET_TOOLTIP: &str = "Start over";
/// Footer line 1, before the link.
pub const SETUP_FOOTER_SUPPORT_BEFORE: &str = "Plodo is free, if you like it, please consider";
/// Footer line 1, link text.
pub const SETUP_FOOTER_SUPPORT_LINK: &str = "supporting";
/// Footer line 1, after the link.
pub const SETUP_FOOTER_SUPPORT_AFTER: &str = "us.";
/// Footer line 1, link target.
pub const SETUP_FOOTER_SUPPORT_URL: &str = "https://paypal.me/larslb";
/// Footer line 2, before the link.
pub const SETUP_FOOTER_READ_MORE: &str = "Read more about plodo at";
/// Footer line 2, link text and target.
pub const SETUP_FOOTER_SITE_URL: &str = "https://www.plodo.io";
/// The terms line under the footnotes of the setup screen: words, link, target.
pub const SETUP_TERMS_BEFORE: &str = "By starting a session you accept the";
/// Link text of the terms line.
pub const SETUP_TERMS_LINK: &str = "terms";
/// Target of the terms link.
pub const SETUP_TERMS_URL: &str = "https://www.plodo.io/#/terms";

// --- Session (views/PlayingSession.vue) ---
/// Row label of the session id.
pub const SESSION_ID_LABEL: &str = "Session ID";
/// Tooltip of the id button and the copy button.
pub const SESSION_COPY_TOOLTIP: &str = "Copy session code";
/// Tooltip of the button that copies the join QR code as a picture.
pub const SESSION_QR_TOOLTIP: &str = "Copy QR code for your slides";
/// Tooltip of the open button.
pub const SESSION_OPEN_TOOLTIP: &str = "Open the join page";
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
pub const SETTINGS_CELEBRATION_TITLE: &str = "Celebration settings";
/// Row label of the display select.
/// Row of the layout picker in the settings.
pub const SETTINGS_LAYOUT_LABEL: &str = "Reaction layout";
/// Row of the edge glow switch in the settings, and its tooltip.
pub const SETTINGS_GLOW_LABEL: &str = "Edge glow";
pub const SETTINGS_GLOW_TOOLTIP: &str =
    "A soft glow in the colour of each emoji where it enters the screen";
pub const SETTINGS_SCREEN_LABEL: &str = "Celebration screen";
/// Heading "Support".
pub const SETTINGS_SUPPORT_TITLE: &str = "Support";
/// Support paragraph, before the emoji.
pub const SETTINGS_SUPPORT_BEFORE: &str =
    "Got an idea for a new feature or want to submit a bug? That is just awesome";
/// Support paragraph, inline emoji.
pub const SETTINGS_SUPPORT_EMOJI: &str = "\u{1F4AA}";
/// Support paragraph, after the emoji.
pub const SETTINGS_SUPPORT_AFTER: &str = "please let us know!";
/// Label left of the issue button.
pub const SETTINGS_ISSUE_LABEL: &str = "Open an issue on GitHub";
/// Text of the issue button.
pub const SETTINGS_ISSUE_BUTTON: &str = "Open issue";
/// Target of the issue button.
pub const SETTINGS_ISSUE_URL: &str = "https://github.com/plodo-io/plodo/issues/new";
/// Heading "About".
pub const SETTINGS_ABOUT_TITLE: &str = "About";
/// About paragraph 1.
pub const SETTINGS_ABOUT_P1: &str = "plodo started out as an idea to get audiences more involved during online and offline presentations.";
/// About paragraph 2.
pub const SETTINGS_ABOUT_P2: &str = "We hope you enjoy it as much as we do building it!";
/// Heading "Get involved".
pub const SETTINGS_INVOLVED_TITLE: &str = "Get involved";
/// Get-involved paragraph, before the link.
pub const SETTINGS_INVOLVED_BEFORE: &str = "This project is";
/// Get-involved paragraph, link text.
pub const SETTINGS_INVOLVED_LINK: &str = "open source";
/// Get-involved paragraph, link target.
pub const SETTINGS_INVOLVED_URL: &str = "https://github.com/plodo-io/plodo";
/// Get-involved paragraph, between link and first emoji.
pub const SETTINGS_INVOLVED_MIDDLE: &str = ". If you like it, help us by";
/// Get-involved paragraph, first inline emoji.
pub const SETTINGS_INVOLVED_EMOJI_1: &str = "\u{2B50}";
/// Get-involved paragraph, between the emoji.
pub const SETTINGS_INVOLVED_MIDDLE_2: &str = "our repo on GitHub or recommend plodo to a friend";
/// Get-involved paragraph, second inline emoji (no U+FE0F in the source).
pub const SETTINGS_INVOLVED_EMOJI_2: &str = "\u{2764}";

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
/// Notice after copying the QR code.
pub const COPIED_QR: &str = "QR code copied";

/// Join page of a session (PlayingSession.vue:112-113).
pub fn join_url(session_id: &str) -> String {
    format!("https://www.plodo.io/#/start/{session_id}")
}
