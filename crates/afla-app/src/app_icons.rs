//! The real icons of the games and programs chosen in the app (the mouse's
//! profiles, the macros), read once each and off the window's thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::*;

use crate::app::AflaApp;

/// `None`: looked for, and there is none.
#[derive(Default)]
struct Icons(HashMap<PathBuf, Option<Arc<Image>>>);
impl Global for Icons {}

/// Reads the icons of these programs (a file or a game's folder, and its
/// name) that were not read yet.
pub fn want(programs: impl IntoIterator<Item = (PathBuf, String)>, cx: &mut Context<AflaApp>) {
    let icons = cx.default_global::<Icons>();
    let mut new = Vec::new();
    for (file, name) in programs {
        // Its place is taken now: the next frames don't ask again.
        if !icons.0.contains_key(&file) {
            icons.0.insert(file.clone(), None);
            new.push((file, name));
        }
    }
    if new.is_empty() {
        return;
    }
    let task =
        (cx.background_executor()).spawn(async move { afla_system::installed::program_icons(new) });
    cx.spawn(async move |this, cx| {
        let found = task.await;
        let _ = this.update(cx, |_, cx| {
            let icons = cx.default_global::<Icons>();
            for (file, png) in found {
                let image = Arc::new(Image::from_bytes(ImageFormat::Png, png));
                icons.0.insert(file, Some(image));
            }
            cx.notify();
        });
    })
    .detach();
}

pub fn of(file: &Path, cx: &App) -> Option<Arc<Image>> {
    cx.try_global::<Icons>()?.0.get(file)?.clone()
}
