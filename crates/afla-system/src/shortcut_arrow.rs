//! The empty icon that hides the arrow over shortcuts.
//!
//! Up to 0.4.1 the tweak pointed at the 50th icon of shell32: one 16x16 image
//! in 16 colors with no alpha channel, transparent only through its mask.
//! After a restart Explorer drew it as a black square over every shortcut
//! (27/12/2026). The app now uses an icon of its own, with every size and
//! every pixel almost transparent (alpha 1, never seen), so Windows always
//! draws it through its alpha channel.
//!
//! The file is in the emergency kit's folder, which only administrators
//! change: HKLM names it, so every account of the PC loads it.

use std::path::Path;

use afla_core::emergency_kit::EmergencyKit;
use afla_core::tweaks::{HIDDEN_ARROW, OLD_HIDDEN_ARROW, SavedValue, TweakId};

/// The icon's name in the kit's folder; [`HIDDEN_ARROW`] ends with it.
pub const FILE: &str = "freccia-nascosta.ico";
const ICON: &[u8] = include_bytes!("../../../assets/no-arrow.ico");

/// Puts the icon in place, before the registry names it.
pub(crate) fn write_icon(dir: &Path) -> Result<(), String> {
    crate::recovery::secure_folder(dir)?;
    crate::atomic_file::write(&dir.join(FILE), ICON).map_err(|error| format!("{FILE}: {error}"))
}

/// Deletes the icon once Windows no longer uses it. While it does, or when
/// that can't be read, it stays: a missing file could show on every shortcut.
pub(crate) fn remove_unused_icon(dir: &Path) {
    if value().is_ok_and(|value| value.as_deref() != Some(HIDDEN_ARROW)) {
        let _ = std::fs::remove_file(dir.join(FILE));
    }
}

/// What the resident does about the arrow when it starts.
#[derive(Debug, PartialEq, Eq)]
enum Renewal {
    Nothing,
    /// The icon is in use but its file is gone.
    Icon,
    /// The app hid the arrow with the old icon: the new one takes its place.
    IconAndValue,
}

/// `ours`: the kit has the arrow's original, so this app hid it. The old
/// value is in many guides too: written by others, it is left alone.
fn renewal(value: Option<&str>, ours: bool, icon_there: bool) -> Renewal {
    match value {
        Some(HIDDEN_ARROW) if !icon_there => Renewal::Icon,
        Some(OLD_HIDDEN_ARROW) if ours => Renewal::IconAndValue,
        _ => Renewal::Nothing,
    }
}

/// Repairs an arrow hidden by an earlier version, without the user doing
/// anything. Explorer shows it when it next starts. `Ok(true)` when the
/// registry changed. Needs the administrator.
pub(crate) fn renew(dir: &Path, kit: &EmergencyKit) -> Result<bool, String> {
    let key = TweakId::ShortcutArrow.key();
    let ours = kit.entries.iter().any(|entry| entry.tweak == key);
    match renewal(value()?.as_deref(), ours, dir.join(FILE).is_file()) {
        Renewal::Nothing => Ok(false),
        Renewal::Icon => write_icon(dir).map(|()| false),
        Renewal::IconAndValue => {
            write_icon(dir)?;
            crate::tweaks::apply(TweakId::ShortcutArrow)?;
            Ok(true)
        }
    }
}

/// The icon Windows draws over shortcuts now; `None` is its own arrow.
fn value() -> Result<Option<String>, String> {
    match crate::tweaks::snapshot(TweakId::ShortcutArrow)?.pop() {
        Some(SavedValue::Str { value }) => Ok(value),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_names_the_file_the_app_writes() {
        let place = format!(r"%SystemDrive%\{}\{FILE},0", crate::recovery::KIT_FOLDER);
        assert_eq!(HIDDEN_ARROW, place);
    }

    /// An image with alpha 0 everywhere counts as one without alpha: Windows
    /// goes back to the mask, as with the icon that turned black.
    #[test]
    fn every_pixel_of_every_size_has_alpha() {
        let number = |at: usize, bytes: usize| {
            let mut value = [0u8; 4];
            value[..bytes].copy_from_slice(&ICON[at..at + bytes]);
            u32::from_le_bytes(value) as usize
        };
        let mut sizes = Vec::new();
        for entry in (0..number(4, 2)).map(|index| 6 + 16 * index) {
            let (size, start) = (number(entry, 1), number(entry + 12, 4));
            assert_eq!(number(start + 14, 2), 32, "bits per pixel at {size}");
            let pixels = &ICON[start + 40..start + 40 + size * size * 4];
            assert!(pixels.chunks(4).all(|pixel| pixel == [0, 0, 0, 1]));
            sizes.push(size);
        }
        // The desktop's 48 at 100, 125, 150 and 200%.
        assert!([48, 60, 72, 96].iter().all(|size| sizes.contains(size)));
    }

    #[test]
    fn only_an_arrow_hidden_by_the_app_is_renewed() {
        let old = Some(OLD_HIDDEN_ARROW);
        assert_eq!(renewal(old, true, false), Renewal::IconAndValue);
        assert_eq!(renewal(old, false, false), Renewal::Nothing);
        assert_eq!(renewal(Some(HIDDEN_ARROW), true, true), Renewal::Nothing);
        assert_eq!(renewal(Some(HIDDEN_ARROW), false, false), Renewal::Icon);
        assert_eq!(renewal(None, true, false), Renewal::Nothing);
        let other = Some(r"C:\Windows\blank.ico,0");
        assert_eq!(renewal(other, true, false), Renewal::Nothing);
    }
}
