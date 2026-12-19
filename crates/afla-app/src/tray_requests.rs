//! What the icon by the clock asks of the main window: show itself (on a
//! page) or end the app. The request waits in a global until app.rs, which
//! observes it, takes it.

use afla_core::tray::OpenPage;
use gpui_kit::*;

use crate::pages::Page;

/// A request for the main window from the icon by the clock.
pub enum Ask {
    /// Come forward, on `page` when one is given.
    Show { page: Option<Page> },
    /// The app ends: the window closes.
    Exit,
}

/// The request the main window has not taken yet.
#[derive(Default)]
pub struct WindowAsk(pub Option<Ask>);
impl Global for WindowAsk {}

/// The main window is closing: an exit that arrives now is ignored.
#[derive(Default)]
pub struct Closing(pub bool);
impl Global for Closing {}

/// Hands `ask` to the main window.
pub fn ask(cx: &mut App, ask: Ask) {
    cx.set_global(WindowAsk(Some(ask)));
}

/// The page as the resident names it: only Settings has a name there.
pub fn open_page(page: Option<Page>) -> Option<OpenPage> {
    match page {
        Some(Page::Settings) => Some(OpenPage::Settings),
        _ => None,
    }
}

/// The app's page for the one the resident names.
pub fn page_of(page: Option<OpenPage>) -> Option<Page> {
    page.map(|OpenPage::Settings| Page::Settings)
}
