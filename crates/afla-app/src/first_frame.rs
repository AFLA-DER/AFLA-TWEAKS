//! Opens the app's windows already drawn. Windows shows a new window at once,
//! and until the app draws in it only its border can be seen: an empty frame on
//! the screen, longer when the memory is full (the user's report, 26/12/2026).

use std::time::Duration;

use gpui_kit::*;

use crate::tray_menu::uncover;

/// The window shows after at most this long, even if its first picture gave no
/// sign.
const COVERED_MAX: Duration = Duration::from_secs(2);

/// Development builds only: tests must not take the keyboard, unless
/// AFLA_DEV_FRONT asks for it.
pub fn may_take_front() -> bool {
    crate::app::dev_env("AFLA_DEV_NO_RESIDENT").is_none()
        || crate::app::dev_env("AFLA_DEV_FRONT").is_some()
}

/// `gpui_kit::open_window`, with the window covered until its first picture is
/// on it. A `quiet` one leaves the keyboard to the window that has it.
pub fn open_window<V: Render>(
    mut options: WindowOptions,
    quiet: bool,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V>,
) -> Result<(AnyWindowHandle, Entity<V>)> {
    options.focus = !quiet && may_take_front();
    let covering = afla_system::tray::cover_what_opens();
    let opened = gpui_kit::open_window(options, cx, |window, cx| {
        // The first frame draws, the next one finds the picture on the window.
        window.on_next_frame(|window, _| window.on_next_frame(|window, _| uncover(window)));
        build(window, cx)
    });
    drop(covering);
    let opened = opened?;
    let window = opened.0;
    cx.spawn(async move |cx| {
        cx.background_executor().timer(COVERED_MAX).await;
        cx.update(|cx| window.update(cx, |_, window, _| uncover(window)).ok());
    })
    .detach();
    Ok(opened)
}
