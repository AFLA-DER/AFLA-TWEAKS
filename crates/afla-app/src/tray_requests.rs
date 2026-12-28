//! What the icon by the clock asks of the main window: show itself (on a
//! page) or end the app. The request waits in a global until app.rs, which
//! observes it, takes it.

use std::cell::Cell;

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

/// The request the main window has not taken yet. In a cell, taken through
/// `take`: `global_mut` would tell the observers again, and the window's
/// observer would be called back for ever.
#[derive(Default)]
pub struct WindowAsk(Cell<Option<Ask>>);
impl Global for WindowAsk {}

/// The main window is closing: an exit that arrives now is ignored.
#[derive(Default)]
pub struct Closing(pub bool);
impl Global for Closing {}

/// Hands `ask` to the main window.
pub fn ask(cx: &mut App, ask: Ask) {
    cx.set_global(WindowAsk(Cell::new(Some(ask))));
}

/// The request waiting for the main window, once. Tells no observer.
pub fn take(cx: &App) -> Option<Ask> {
    cx.try_global::<WindowAsk>()
        .and_then(|waiting| waiting.0.take())
}

/// The page as the resident names it: only two have a name there.
pub fn open_page(page: Option<Page>) -> Option<OpenPage> {
    match page {
        Some(Page::Settings) => Some(OpenPage::Settings),
        Some(Page::Mouse) => Some(OpenPage::Mouse),
        _ => None,
    }
}

/// The app's page for the one the resident names.
pub fn page_of(page: Option<OpenPage>) -> Option<Page> {
    page.map(|page| match page {
        OpenPage::Settings => Page::Settings,
        OpenPage::Mouse => Page::Mouse,
    })
}
