//! NVIDIA Profile Inspector (Drivers page, NVIDIA cards only): a free, open
//! source program of another author that edits the driver's profiles. WinGet
//! installs it and checks the file; it makes no shortcut for it, so the app
//! finds it and opens it.

use std::path::{Path, PathBuf};

use crate::installed::{InstalledApp, every_entry};

/// Its id in WinGet's catalog.
pub const ID: &str = "Orbmu2k.nvidiaProfileInspector";
pub const NAME: &str = "NVIDIA Profile Inspector";
pub const PAGE: &str = "https://github.com/Orbmu2k/nvidiaProfileInspector";
const EXE: &str = "nvidiaProfileInspector.exe";

/// Its program, when WinGet installed it. Reads the registry: off the
/// window's thread.
pub fn find() -> Option<PathBuf> {
    find_in(&every_entry())
}

/// The folder it goes in for the one the user picked: a new one inside it, so
/// uninstalling never touches the user's own files. An error when the user
/// can't write there: WinGet installs it without the administrator.
pub fn folder_in(chosen: &Path) -> Result<PathBuf, String> {
    let probe = chosen.join(".afla-write-test");
    std::fs::write(&probe, b"ok").map_err(|error| error.to_string())?;
    std::fs::remove_file(&probe).map_err(|error| error.to_string())?;
    let named = chosen
        .file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(NAME));
    Ok(if named {
        chosen.to_path_buf()
    } else {
        chosen.join(NAME)
    })
}

/// WinGet names the entry of a program without an installer after its id and
/// its source: "Orbmu2k.nvidiaProfileInspector_Microsoft.Winget.Source_…".
fn find_in(apps: &[InstalledApp]) -> Option<PathBuf> {
    let start = format!("{}_", ID.to_lowercase());
    apps.iter()
        .filter(|app| {
            let key = app.arp_id.rsplit('\\').next().unwrap_or_default();
            key.to_lowercase().starts_with(&start)
        })
        .filter_map(|app| Some(app.location.as_ref()?.join(EXE)))
        .find(|exe| exe.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_gets_a_folder_of_its_own() {
        let dir = std::env::temp_dir().join(format!("afla-inspector-in-{}", std::process::id()));
        assert!(folder_in(&dir).is_err());
        let own = dir.join(NAME);
        std::fs::create_dir_all(&own).unwrap();
        assert_eq!(folder_in(&dir), Ok(own.clone()));
        assert_eq!(folder_in(&own), Ok(own.clone()));
        assert_eq!(std::fs::read_dir(&own).unwrap().count(), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_winget_s_own_entry_with_its_file_counts() {
        let dir = std::env::temp_dir().join(format!("afla-inspector-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = |key: &str| InstalledApp {
            arp_id: format!(r"ARP\User\X64\{key}"),
            location: Some(dir.clone()),
            ..InstalledApp::default()
        };
        let ours = [entry(
            "Orbmu2k.nvidiaProfileInspector_Microsoft.Winget.Source_8wekyb3d8bbwe",
        )];
        // The entry stays after its file was deleted by hand.
        assert_eq!(find_in(&ours), None);
        std::fs::write(dir.join(EXE), b"").unwrap();
        assert_eq!(find_in(&ours), Some(dir.join(EXE)));
        assert_eq!(find_in(&[entry("Other.Program_Source")]), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
