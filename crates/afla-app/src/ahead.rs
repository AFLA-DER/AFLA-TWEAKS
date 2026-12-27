//! Reads ahead, in the quiet moments after the window opens, what the pages
//! would read the first time they open: they open full, never with "Reading".
//! One page at a time and off the window's thread; nothing goes on the
//! Internet and no mouse or keyboard is spoken to.

use std::time::Duration;

use gpui_kit::Context;

use crate::app::{AflaApp, dev_env, dev_start_page};
use crate::pages::Page;
use crate::settings_store::settings;

/// The window is drawn and answers before anything is read ahead.
const FIRST: Duration = Duration::from_millis(700);
/// Between a page and the next one: never all of them together.
const NEXT: Duration = Duration::from_millis(150);

/// The quick ones first, WinGet's list last. Not Disk space, which would
/// measure the whole drive before anybody asks, nor the size of each program,
/// measured when Programs opens.
const PAGES: [Page; 12] = [
    Page::Linux,
    Page::Power,
    Page::DiskTest,
    Page::Network,
    Page::Keyboard,
    Page::Services,
    Page::Tasks,
    Page::Personalize,
    Page::Drivers,
    Page::Backup,
    Page::Diagnostics,
    Page::Programs,
];

pub fn start(cx: &mut Context<AflaApp>) {
    // Development builds only: a page opened for a picture reads its own.
    if dev_start_page().is_some() && dev_env("AFLA_DEV_AHEAD").is_none() {
        return;
    }
    cx.spawn(async move |this, cx| {
        let clock = cx.background_executor().clone();
        clock.timer(FIRST).await;
        for page in PAGES {
            if this.update(cx, |app, cx| read(app, page, cx)).is_err() {
                return;
            }
            clock.timer(NEXT).await;
        }
    })
    .detach();
}

/// Reads for one page, unless it was opened already.
fn read(app: &mut AflaApp, page: Page, cx: &mut Context<AflaApp>) {
    let s = settings(cx);
    if !page.visible_in(s.mode) || page == app.page {
        return;
    }
    match page {
        Page::Linux if !app.linux.asked => crate::linux_page::open(app, cx),
        Page::Power if !app.power.asked => crate::power_page::reload(app, cx),
        Page::DiskTest if !app.disk_test.asked => crate::disk_test_page::open(app, cx),
        Page::Network if !app.network.asked => crate::network_page::open(app, cx),
        Page::Keyboard if !app.input.asked => crate::input_page::open(app, cx),
        Page::Services if !app.services.asked => crate::services_page::reload(cx),
        Page::Tasks if !app.tasks.asked => crate::tasks_page::reload(cx),
        Page::Personalize if !app.look.asked => crate::personalize_page::reload(app, cx),
        Page::Drivers if !app.drivers.asked => crate::drivers_page::read(app, cx),
        Page::Backup => crate::system_backup::reload(app, None, cx),
        Page::Diagnostics if !app.diagnostics.asked_history => {
            // The advice on Home reads the same history.
            if !app.advice.started() {
                crate::diagnostics_page::read_history(cx);
            }
        }
        Page::Programs => {
            if !app.programs.startup_asked {
                crate::startup_page::reload(app, cx);
            }
            if !app.programs.installed_asked {
                crate::programs_page::ask_installed(cx);
            }
        }
        _ => {}
    }
}
