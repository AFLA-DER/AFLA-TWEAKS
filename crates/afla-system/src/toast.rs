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
/// Windows' own sound. `urgent`: also while a game turned on Do Not Disturb,
/// if the user lets the app's important notifications through.
pub fn show(
    title: &str,
    text: &str,
    icon: Option<&std::path::Path>,
    sound: bool,
    urgent: bool,
) -> Result<(), String> {
    imp::show(title, text, icon, sound, urgent)
}

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The notification's content, as Windows takes it.
fn toast_xml(title: &str, text: &str, sound: bool, urgent: bool) -> String {
    format!(
        "<toast{}><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text>\
         </binding></visual>{}</toast>",
        // Windows leaves out what it doesn't know.
        if urgent { " scenario=\"urgent\"" } else { "" },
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
    use std::sync::Once;

    use windows::Data::Xml::Dom::XmlDocument;
    use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
    use windows::Win32::System::Com::CoIncrementMTAUsage;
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

    /// A notification, not shown yet.
    pub fn make(
        title: &str,
        text: &str,
        sound: bool,
        urgent: bool,
    ) -> windows::core::Result<ToastNotification> {
        // The `windows` crate keeps what it finds the first time, for good.
        // If COM ended with the thread of the first notification, the second
        // one would find it gone and the whole process would crash.
        static COM: Once = Once::new();
        COM.call_once(|| {
            // SAFETY: never ended, on purpose. It leaves the threads free to
            // start COM the way they need.
            let _ = unsafe { CoIncrementMTAUsage() };
        });
        let document = XmlDocument::new()?;
        document.LoadXml(&HSTRING::from(toast_xml(title, text, sound, urgent)))?;
        ToastNotification::CreateToastNotification(&document)
    }

    pub fn show(
        title: &str,
        text: &str,
        icon: Option<&Path>,
        sound: bool,
        urgent: bool,
    ) -> Result<(), String> {
        set_value("DisplayName", "AFLA TWEAKS")?;
        if let Some(icon) = icon {
            set_value("IconUri", &icon.display().to_string())?;
        }
        let toast = make(title, text, sound, urgent).map_err(|error| error.message())?;
        ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))
            .and_then(|notifier| notifier.Show(&toast))
            .map_err(|error| error.message())
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn show(
        _: &str,
        _: &str,
        _: Option<&std::path::Path>,
        _: bool,
        _: bool,
    ) -> Result<(), String> {
        Err("Windows only".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_content_is_escaped() {
        let xml = toast_xml("Tra 30 minuti", "Firefox & <VLC>", true, false);
        assert!(!xml.contains("silent") && xml.starts_with("<toast><visual>"));
        let xml_of_a_game = toast_xml("a", "b", false, true);
        assert!(xml_of_a_game.starts_with("<toast scenario=\"urgent\"><visual>"));
        assert!(xml_of_a_game.contains("<audio silent=\"true\"/></toast>"));
        assert!(xml.contains("<text>Tra 30 minuti</text>"));
        assert!(xml.contains("<text>Firefox &amp; &lt;VLC&gt;</text>"));
    }

    /// Each from a thread of its own, which ends: it used to crash the process.
    #[cfg(windows)]
    #[test]
    fn notifications_one_after_the_other_can_be_made() {
        for _ in 0..3 {
            let made = std::thread::spawn(|| {
                // Another part of the app starting and ending COM.
                let _com = crate::com::Com::start();
                imp::make("a", "b", false, true).map(|_| ())
            });
            made.join().unwrap().unwrap();
        }
        // The "Open file" windows still start COM their own way.
        let apartment = std::thread::spawn(|| {
            use windows::Win32::System::Com::{
                COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize,
            };
            // SAFETY: closed right away, on this same thread.
            unsafe {
                let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                if started {
                    CoUninitialize();
                }
                started
            }
        });
        assert!(apartment.join().unwrap());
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
            false,
        )
        .unwrap();
    }
}
