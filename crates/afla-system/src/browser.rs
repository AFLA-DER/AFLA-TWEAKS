//! A web search in the user's default browser, with the search engine set in
//! that browser (the user's choice, 29/11/2026): for programs that neither
//! WinGet nor the Store can check, "<name> latest version".
//!
//! The Chromium browsers (Chrome, Edge, Brave, Vivaldi, Opera) take a search
//! on their command line as "? <words>", in a new tab with their own engine.
//! The Firefox ones (Firefox, Zen, Floorp, LibreWolf, Waterfox) would open a
//! new window for `-search`, so they get the address of the engine set in
//! their profile (Google if it can't be read) with `-new-tab` (the user's
//! request, 29/11/2026).

use std::path::{Path, PathBuf};
use std::process::Command;

/// The two ways browsers take a search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    Chromium,
    Firefox,
}

/// Which family a browser's program belongs to, by its file name.
pub fn family_of(exe: &Path) -> Family {
    let name = exe
        .file_stem()
        .map(|stem| stem.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    const FIREFOX: &[&str] = &[
        "firefox",
        "zen",
        "floorp",
        "librewolf",
        "waterfox",
        "mullvadbrowser",
        "tor",
    ];
    if FIREFOX.iter().any(|family| name.contains(family)) {
        Family::Firefox
    } else {
        Family::Chromium
    }
}

/// The arguments that make a browser search for `query` in a new tab: for
/// the Firefox family, `template` is its engine's address.
pub fn search_args(family: Family, query: &str, template: &str) -> Vec<String> {
    match family {
        Family::Chromium => vec![format!("? {query}")],
        Family::Firefox => vec![
            "-new-tab".to_string(),
            afla_core::web_search::search_url(template, query),
        ],
    }
}

/// Where a Firefox-family browser keeps its profiles, under %APPDATA%.
fn profiles_folder(exe: &Path) -> Option<PathBuf> {
    let name = exe.file_stem()?.to_string_lossy().to_lowercase();
    let folder = match name.as_str() {
        "firefox" => r"Mozilla\Firefox",
        "zen" => "zen",
        "floorp" => "Floorp",
        "librewolf" => "librewolf",
        "waterfox" => "Waterfox",
        _ => return None,
    };
    Some(PathBuf::from(std::env::var_os("APPDATA")?).join(folder))
}

/// The engine address set in a Firefox-family browser, from its profile in
/// use; Google when it can't be read.
pub fn firefox_engine(exe: &Path) -> String {
    profile_engine(exe).unwrap_or_else(|| afla_core::web_search::GOOGLE.to_string())
}

/// The engine address read from the profile, if it can be.
fn profile_engine(exe: &Path) -> Option<String> {
    let read = || -> Option<String> {
        let base = profiles_folder(exe)?;
        let ini = std::fs::read_to_string(base.join("profiles.ini")).ok()?;
        let (path, relative) = afla_core::web_search::profile_from_ini(&ini)?;
        let profile = if relative {
            base.join(path.replace('/', "\\"))
        } else {
            PathBuf::from(path)
        };
        let bytes = std::fs::read(profile.join("search.json.mozlz4")).ok()?;
        let json = afla_core::web_search::mozlz4_decode(&bytes)?;
        afla_core::web_search::default_engine_template(&String::from_utf8_lossy(&json))
    };
    read()
}

/// The default browser's program (the one that opens https links), when
/// Windows says.
pub fn default_browser() -> Option<PathBuf> {
    let command = imp::https_command()?;
    crate::installed::program_of(&command).filter(|exe| exe.is_file())
}

/// Searches `query` in the default browser. `Err` when there is no browser
/// to start (the caller then opens a search address instead).
pub fn search(query: &str) -> Result<(), String> {
    let exe = default_browser().ok_or_else(|| "no default browser".to_string())?;
    let family = family_of(&exe);
    let template = match family {
        Family::Firefox => firefox_engine(&exe),
        Family::Chromium => String::new(),
    };
    Command::new(&exe)
        .args(search_args(family, query, &template))
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
        RegGetValueW,
    };
    use windows::core::{HSTRING, PCWSTR};

    fn string(root: HKEY, key: &str, name: Option<&str>) -> Option<String> {
        let key = HSTRING::from(key);
        let name = name.map(HSTRING::from);
        let mut buffer = vec![0u16; 2048];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: the buffer and its size in bytes are given; Windows writes at most that.
        let status = unsafe {
            RegGetValueW(
                root,
                PCWSTR(key.as_ptr()),
                name.as_ref()
                    .map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr())),
                RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
                None,
                Some(buffer.as_mut_ptr().cast()),
                Some(&mut size),
            )
        };
        if status != ERROR_SUCCESS {
            return None;
        }
        let length = (size as usize / 2).saturating_sub(1).min(buffer.len());
        Some(String::from_utf16_lossy(&buffer[..length]))
    }

    /// The command that opens https links: the user's choice, then how its
    /// program is started.
    pub fn https_command() -> Option<String> {
        let choice = string(
            HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
            Some("ProgId"),
        )?;
        string(
            HKEY_CLASSES_ROOT,
            &format!(r"{choice}\shell\open\command"),
            None,
        )
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn https_command() -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_browser_gets_the_search_its_way() {
        let brave =
            Path::new(r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe");
        assert_eq!(family_of(brave), Family::Chromium);
        assert_eq!(
            search_args(Family::Chromium, "7-Zip latest version", ""),
            ["? 7-Zip latest version"]
        );
        assert_eq!(
            family_of(Path::new(r"C:\Program Files\Zen Browser\zen.exe")),
            Family::Firefox
        );
        assert_eq!(
            search_args(
                Family::Firefox,
                "Notion latest version",
                afla_core::web_search::GOOGLE
            ),
            [
                "-new-tab",
                "https://www.google.com/search?q=Notion+latest+version"
            ]
        );
    }

    /// Read-only: which browser opens links on this PC.
    #[test]
    #[ignore = "reads this PC's default browser"]
    fn the_default_browser_is_found() {
        let exe = default_browser().expect("a default browser");
        eprintln!("{} ({:?})", exe.display(), family_of(&exe));
        if family_of(&exe) == Family::Firefox {
            eprintln!("engine read from the profile: {:?}", profile_engine(&exe));
        }
    }
}

/// Read-only: each step of reading a Firefox-family profile's engine, with
/// only the names of the fields and the engines' ids.
#[cfg(test)]
#[test]
#[ignore = "reads this PC's browser profile"]
fn the_engine_steps() {
    let exe = default_browser().expect("a default browser");
    let base = profiles_folder(&exe).expect("a profiles folder");
    eprintln!("base {}", base.display());
    let ini = std::fs::read_to_string(base.join("profiles.ini")).expect("profiles.ini");
    let (path, relative) = afla_core::web_search::profile_from_ini(&ini).expect("a profile");
    eprintln!("profile {path} relative {relative}");
    let profile = if relative {
        base.join(path.replace('/', "\\"))
    } else {
        PathBuf::from(path)
    };
    let bytes = std::fs::read(profile.join("search.json.mozlz4")).expect("search.json.mozlz4");
    eprintln!(
        "bytes {} head {:?}",
        bytes.len(),
        &bytes[..12.min(bytes.len())]
    );
    let size = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
    eprintln!("declared size {size}");
    let json = afla_core::web_search::mozlz4_decode(&bytes).expect("decoded");
    let value: serde_json::Value = serde_json::from_slice(&json).expect("json");
    eprintln!(
        "top keys {:?}",
        value.as_object().map(|o| o.keys().collect::<Vec<_>>())
    );
    eprintln!(
        "metaData keys {:?}",
        value
            .get("metaData")
            .and_then(|m| m.as_object())
            .map(|o| o.keys().collect::<Vec<_>>())
    );
    eprintln!(
        "default id {:?}",
        value.get("metaData").and_then(|m| m.get("defaultEngineId"))
    );
    if let Some(engines) = value.get("engines").and_then(|e| e.as_array()) {
        for engine in engines {
            eprintln!(
                "engine id {:?} keys {:?}",
                engine.get("id"),
                engine.as_object().map(|o| o.keys().collect::<Vec<_>>())
            );
        }
    }
}
