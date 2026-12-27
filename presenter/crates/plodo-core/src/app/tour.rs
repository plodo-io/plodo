//! The guide a new installation starts with: which page is up, and how it is left.

/// The pages of the tour, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    /// What the app does.
    What,
    /// How to use it.
    How,
    /// Where to find it: the menu bar or the system tray.
    Where,
    /// The ask for support. Left out where the build may not show it.
    Support,
}

const PAGES: [Page; 4] = [Page::What, Page::How, Page::Where, Page::Support];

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

/// The pages of this build.
#[must_use]
pub fn pages(support_link: bool) -> &'static [Page] {
    &PAGES[..PAGES.len() - usize::from(!support_link)]
}
