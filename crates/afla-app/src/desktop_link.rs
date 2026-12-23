//! The app's shortcut on the desktop, from outside the window: the action
//! Windows shows next to the app's name in Start, in its search and on the
//! taskbar button's right click.

use afla_system::install;
use gpui_kit::{App, MenuItem, NoAction};

use crate::i18n::settings as text;
use crate::settings_store::{self, AppSettings};

/// How GPUI starts the app when the action is chosen, followed by its number.
/// There is only one, so the number is not read.
pub const ARG: &str = "--dock-action";

/// Tells Windows about the action, in the app's language, now and whenever the
/// language changes. Only the installed copy: Windows keeps the list by the
/// program's path, and another copy would leave its own behind.
pub fn init(cx: &mut App) {
    let installed = std::env::current_exe().is_ok_and(|exe| install::is_installed_copy(&exe));
    if !installed && crate::app::dev_env("AFLA_DEV_START_ACTION").is_none() {
        return;
    }
    let mut language = settings_store::settings(cx).language;
    offer(cx);
    cx.observe_global::<AppSettings>(move |cx| {
        let now = settings_store::settings(cx).language;
        if now != language {
            language = now;
            offer(cx);
        }
    })
    .detach();
}

fn offer(cx: &mut App) {
    let name = text::DESKTOP_CREATE[crate::i18n::tr(cx).at()];
    // The choice starts another copy with `ARG`: no action runs here.
    cx.set_dock_menu(vec![MenuItem::action(name, NoAction)]);
}

/// The action chosen in Windows: makes the shortcut, says so with a Windows
/// notification and ends, without a window.
pub fn run() -> i32 {
    let dir = settings_store::data_dir();
    let settings = dir
        .as_ref()
        .map(|dir| crate::read_settings_capped(&dir.join("settings.json")))
        .unwrap_or_default();
    let made = std::env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|exe| install::add_desktop_link(&exe));
    if settings.notify.windows {
        let icon = dir.map(|dir| dir.join("notification-icon.png"));
        let said = said(&made, settings.language as usize);
        crate::schedule::show_notice(icon.as_deref(), "AFLA TWEAKS", &said, settings.notify.sound);
    }
    i32::from(made.is_err())
}

/// What happened, in words.
pub fn said(made: &Result<bool, String>, at: usize) -> String {
    match made {
        Ok(true) => text::DESKTOP_DONE[at].to_string(),
        Ok(false) => text::DESKTOP_ALREADY[at].to_string(),
        Err(error) => text::DESKTOP_FAILED[at].replace("{error}", error),
    }
}
