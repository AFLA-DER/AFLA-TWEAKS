//! The automatic update check: once at launch (or when the user turns it on),
//! only with automatic updates chosen and the project's release address set
//! (`links::RELEASES_API`). A newer version becomes a notification.

use afla_core::updates::{UpdateMode, is_newer, latest_tag};
use gpui_kit::*;

use crate::links;
use crate::settings_store::settings;

/// Asks GitHub for the latest version, in the background. Does nothing with
/// manual updates or while the address isn't set.
pub fn check(cx: &mut App) {
    if settings(cx).updates != UpdateMode::Automatic {
        return;
    }
    let Some(url) = links::RELEASES_API else {
        return;
    };
    let fetch = cx
        .background_executor()
        .spawn(async move { afla_system::updates::fetch(url) });
    cx.spawn(async move |cx| {
        let body = match fetch.await {
            Ok(body) => body,
            Err(error) => {
                eprintln!("Update check failed: {error}");
                return;
            }
        };
        let Some(tag) = latest_tag(&body) else {
            return;
        };
        if is_newer(&tag, env!("CARGO_PKG_VERSION")) {
            let version = tag.trim_start_matches(['v', 'V']).to_string();
            cx.update(|cx| crate::notifications::report_update_available(cx, version));
        }
    })
    .detach();
}
