//! The guide a new installation starts with: which page is up, and how it is left.

use serde::Serialize;

/// The pages of the tour, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Page {
    /// Which app this is.
    Welcome,
    /// What the app does.
    What,
    /// How to use it.
    How,
    /// Where to find it: the menu bar or the system tray.
    Where,
    /// The ask for support. Left out where the build may not show it.
    Support,
    /// "Help make plodo better?": after the guide, until it is answered.
    Question,
}

const PAGES: [Page; 6] = [
    Page::Welcome,
    Page::What,
    Page::How,
    Page::Where,
    Page::Support,
    Page::Question,
];
const PAGES_WITHOUT_SUPPORT: [Page; 5] = [
    Page::Welcome,
    Page::What,
    Page::How,
    Page::Where,
    Page::Question,
];

/// The tour while it is up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tour {
    /// Index into [`pages`].
    pub index: usize,
    /// Whether the last step went back, so the page can come in from the other side.
    pub backwards: bool,
    /// The content is shown. A window's first frame plays no entrance, so a tour that opens with the window starts hidden and
    /// is revealed right after.
    pub revealed: bool,
}

/// The pages of this build, with the question at the end while it is to be asked.
#[must_use]
pub fn pages(support_link: bool, ask: bool) -> &'static [Page] {
    let all: &[Page] = if support_link {
        &PAGES
    } else {
        &PAGES_WITHOUT_SUPPORT
    };
    &all[..all.len() - usize::from(!ask)]
}
