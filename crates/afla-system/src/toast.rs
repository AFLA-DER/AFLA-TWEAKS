//! Windows notifications (the cards at the bottom right that stay in the
//! notification center), for news the user must see even with the app
//! minimized or closed: a put-off install that is about to start, or starts.
//!
//! An app not installed from the Store is known to Windows' notifications by
//! a name of its own (`APP_ID`), registered for the current user in
//! `HKCU\Software\Classes\AppUserModelId\AFLA.Tweaks`: display name and icon.
//! No administrator rights.

/// The app's name for Windows' notifications.
pub const APP_ID: &str = "AFLA.Tweaks";

/// Shows a notification with a title and a line of text. `icon`: a PNG shown
/// with the app's name (registered with the name, once). `sound`: with
/// Windows' own sound.
pub fn show(
    title: &str,
    text: &str,
    icon: Option<&std::path::Path>,
    sound: bool,
) -> Result<(), String> {
    imp::show(title, text, icon, sound)
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The notification's content, as Windows takes it.
fn toast_xml(title: &str, text: &str, sound: bool) -> String {
    format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>\
         </binding></visual>{}</toast>",
        xml_escape(title),
        xml_escape(text),
        if sound {
            ""
        } else {
            "<audio silent=\"true\"/>"
        }
    )
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};
    use windows::core::HSTRING;

    use super::{APP_ID, toast_xml};

    fn set_value(name: &str, value: &str) -> Result<(), String> {
        let key = HSTRING::from(format!(r"Software\Classes\AppUserModelId\{APP_ID}"));
        let data: Vec<u16> = value.encode_utf16().chain([0]).collect();
        // SAFETY: the strings live until the call returns; the size is in bytes.
        let status = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &key,
                &HSTRING::from(name),
                REG_SZ.0,
                Some(data.as_ptr().cast()),
                (data.len() * 2) as u32,
            )
        };
        if status.is_ok() {
            Ok(())
        } else {
            Err(format!("0x{:08X}", status.0))
        }
    }

    pub fn show(title: &str, text: &str, icon: Option<&Path>, sound: bool) -> Result<(), String> {
        set_value("DisplayName", "AFLA TWEAKS")?;
        if let Some(icon) = icon {
            set_value("IconUri", &icon.display().to_string())?;
        }
        // SAFETY: Windows' runtime is started on this thread; a thread where it
        // already runs (in either way) is fine too.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let document = XmlDocument::new().map_err(|error| error.message())?;
        document
            .LoadXml(&HSTRING::from(toast_xml(title, text, sound)))
            .map_err(|error| error.message())?;
        let toast = ToastNotification::CreateToastNotification(&document)
            .map_err(|error| error.message())?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))
            .and_then(|notifier| notifier.Show(&toast))
            .map_err(|error| error.message())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn show(_: &str, _: &str, _: Option<&std::path::Path>, _: bool) -> Result<(), String> {
        Err("Windows only".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_is_escaped() {
        let xml = toast_xml("Tra 30 minuti", "Firefox & <VLC>", true);
        assert!(!xml.contains("silent"));
        assert!(toast_xml("a", "b", false).contains("<audio silent=\"true\"/></toast>"));
        assert!(xml.contains("<text>Tra 30 minuti</text>"));
        assert!(xml.contains("<text>Firefox &amp; &lt;VLC&gt;</text>"));
    }

    /// Shows a real notification. Run it outside the Claude desktop app's
    /// package (a WMI-started process), on purpose only:
    /// `cargo test -p afla-system -- --ignored toast::`
    #[test]
    #[ignore = "shows a real Windows notification and registers the app's name for them"]
    fn a_notification_is_shown() {
        show(
            "AFLA TWEAKS · prova",
            "Se leggi questa notifica, le notifiche di Windows funzionano.",
            None,
            true,
        )
        .unwrap();
    }
}
