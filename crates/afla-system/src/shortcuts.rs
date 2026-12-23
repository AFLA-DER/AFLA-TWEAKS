//! Shortcuts (.lnk) to a program, on the desktop or in the Start menu's
//! "All apps" list. Windows lets no app pin another program to the taskbar or
//! to Start: those stay the user's own right click.

use std::path::{Path, PathBuf};

/// Where a shortcut goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The user's desktop (wherever Windows keeps it, OneDrive included).
    Desktop,
    /// The user's Start menu programs: the program shows in "All apps".
    StartMenu,
}

/// Creates a shortcut to `target` called `name` in `place` and returns its
/// path. A shortcut with that name already there is kept: the new one gets
/// " (2)", " (3)"...
pub fn create(target: &Path, name: &str, place: Place) -> Result<PathBuf, String> {
    let dir = imp::folder(place)?;
    create_in(target, name, &dir)
}

/// Where `place` is on this PC.
pub fn folder_of(place: Place) -> Result<PathBuf, String> {
    imp::folder(place)
}

/// The same, in a folder given (the tests use a temporary one).
pub fn create_in(target: &Path, name: &str, dir: &Path) -> Result<PathBuf, String> {
    if !target.exists() {
        return Err(format!("{} not found", target.display()));
    }
    std::fs::create_dir_all(dir).map_err(|error| error.to_string())?;
    let link = free_name(dir, &safe_file_name(name));
    imp::write_link(target, &link)?;
    Ok(link)
}

/// A name Windows accepts for a file: no \ / : * ? " < > | or control
/// characters, no dots or spaces at the end; "Program" when nothing is left.
pub fn safe_file_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|c| {
            !c.is_control() && !matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
        })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() {
        "Program".to_string()
    } else {
        cleaned
    }
}

/// Where a program already has a shortcut.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Existing {
    /// On the user's or everyone's desktop.
    pub desktop: bool,
    /// In the Start menu programs (the user's or everyone's).
    pub start: bool,
    /// Pinned to the taskbar: the pinned shortcut.
    pub taskbar: Option<PathBuf>,
}

/// Looks for shortcuts to `target` on the desktops, in Start and among the
/// taskbar's pinned programs. A shortcut counts when it opens `target`, or
/// when it is named like the program (`name`: launchers such as Discord's open
/// another file). Read-only; call it off the window's thread.
pub fn existing(target: &Path, name: &str) -> Existing {
    let stem = safe_file_name(name).to_lowercase();
    let target = target.to_string_lossy().to_lowercase();
    let find = |folders: Vec<PathBuf>, deep: bool| -> Option<PathBuf> {
        let links: Vec<PathBuf> = folders
            .iter()
            .flat_map(|folder| lnk_files(folder, deep))
            .collect();
        let named = links.iter().find(|link| {
            link.file_stem()
                .and_then(|stem| stem.to_str())
                .is_some_and(|file| file.to_lowercase() == stem)
        });
        if let Some(link) = named {
            return Some(link.clone());
        }
        let targets = imp::link_targets(&links);
        links
            .into_iter()
            .zip(targets)
            .find(|(_, to)| {
                to.as_ref()
                    .is_some_and(|to| to.to_string_lossy().to_lowercase() == target)
            })
            .map(|(link, _)| link)
    };
    Existing {
        desktop: find(imp::known_folders(imp::Known::Desktops), false).is_some(),
        start: find(imp::known_folders(imp::Known::StartMenus), true).is_some(),
        taskbar: find(imp::known_folders(imp::Known::Taskbar), false),
    }
}

/// The .lnk files in a folder (and its subfolders, with `deep`).
/// The shortcuts in `dir` that open `target`, whatever they are called.
pub fn links_to(dir: &Path, target: &Path) -> Vec<PathBuf> {
    let target = target.to_string_lossy().to_lowercase();
    let links = lnk_files(dir, false);
    let targets = imp::link_targets(&links);
    links
        .into_iter()
        .zip(targets)
        .filter(|(_, to)| {
            to.as_ref()
                .is_some_and(|to| to.to_string_lossy().to_lowercase() == target)
        })
        .map(|(link, _)| link)
        .collect()
}

/// Removes this program's list of actions from Windows (the ones Start and the
/// taskbar show next to its name).
pub fn forget_actions() {
    imp::forget_actions();
}

/// Every shortcut on the desktops (the user's and everyone's) and in the
/// Start menus (their folders too), with what each opens (`None`: unreadable).
pub fn every_link() -> Vec<(PathBuf, Option<PathBuf>)> {
    let mut links: Vec<PathBuf> = imp::known_folders(imp::Known::Desktops)
        .iter()
        .flat_map(|folder| lnk_files(folder, false))
        .collect();
    links.extend(
        start_menus()
            .iter()
            .flat_map(|folder| lnk_files(folder, true)),
    );
    let targets = imp::link_targets(&links);
    links.into_iter().zip(targets).collect()
}

/// What a shortcut opens, when it is a file or a folder.
pub fn target(link: &Path) -> Option<PathBuf> {
    imp::link_targets(&[link.to_path_buf()]).pop().flatten()
}

/// The Start menu programs folders: the user's and everyone's.
pub fn start_menus() -> Vec<PathBuf> {
    imp::known_folders(imp::Known::StartMenus)
}

fn lnk_files(folder: &Path, deep: bool) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if deep {
                    folders.push(path);
                }
            } else if path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
            {
                found.push(path);
            }
        }
    }
    found
}

/// Takes a pinned program off the taskbar, the way its own "Unpin from
/// taskbar" does (Windows 11 still lets apps unpin, not pin). Checks that the
/// pinned shortcut is gone afterwards.
pub fn unpin_from_taskbar(link: &Path) -> Result<(), String> {
    imp::unpin(link)?;
    for _ in 0..20 {
        if !link.exists() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    Err("Windows did not unpin it".to_string())
}

/// "name.lnk" in `dir`, or "name (2).lnk" and so on when it is taken.
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(format!("{name}.lnk"));
    if !first.exists() {
        return first;
    }
    (2..)
        .map(|n| dir.join(format!("{name} ({n}).lnk")))
        .find(|path| !path.exists())
        .unwrap_or(first)
}

/// Where Windows keeps one of its folders.
#[cfg(windows)]
pub(crate) use imp::known;

#[cfg(windows)]
mod imp {
    use std::path::{Path, PathBuf};

    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
        CoTaskMemFree, CoUninitialize, IPersistFile,
    };
    use windows::Win32::UI::Shell::{
        DestinationList, FOLDERID_Desktop, FOLDERID_Programs, ICustomDestinationList, IShellLinkW,
        KNOWN_FOLDER_FLAG, SHGetKnownFolderPath, ShellLink,
    };
    use windows::core::{HSTRING, Interface};

    use super::Place;

    pub fn folder(place: Place) -> Result<PathBuf, String> {
        let id = match place {
            Place::Desktop => &FOLDERID_Desktop,
            Place::StartMenu => &FOLDERID_Programs,
        };
        known(id)
    }

    pub fn known(id: &windows::core::GUID) -> Result<PathBuf, String> {
        // SAFETY: the returned string is read, then freed with CoTaskMemFree as
        // the documentation asks.
        unsafe {
            let path = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None)
                .map_err(|error| error.message().to_string())?;
            let text = path.to_string().map_err(|error| error.to_string());
            CoTaskMemFree(Some(path.0 as *const _));
            text.map(PathBuf::from)
        }
    }

    /// Groups of folders where a program's shortcuts live.
    pub enum Known {
        Desktops,
        StartMenus,
        Taskbar,
    }

    pub fn known_folders(which: Known) -> Vec<PathBuf> {
        use windows::Win32::UI::Shell::{
            FOLDERID_CommonPrograms, FOLDERID_PublicDesktop, FOLDERID_UserPinned,
        };
        match which {
            Known::Desktops => [&FOLDERID_Desktop, &FOLDERID_PublicDesktop]
                .into_iter()
                .filter_map(|id| known(id).ok())
                .collect(),
            Known::StartMenus => [&FOLDERID_Programs, &FOLDERID_CommonPrograms]
                .into_iter()
                .filter_map(|id| known(id).ok())
                .collect(),
            // The taskbar keeps a shortcut for each pinned program here.
            Known::Taskbar => known(&FOLDERID_UserPinned)
                .map(|dir| vec![dir.join("TaskBar")])
                .unwrap_or_default(),
        }
    }

    /// What each shortcut opens, read on one thread of its own (the shell's
    /// objects want a single-threaded apartment).
    pub fn link_targets(links: &[PathBuf]) -> Vec<Option<PathBuf>> {
        use windows::Win32::System::Com::STGM_READ;
        let links = links.to_vec();
        let count = links.len();
        std::thread::spawn(move || {
            // SAFETY: COM is started and stopped on this thread only; every buffer
            // handed to Windows outlives the call.
            unsafe {
                let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                let shell_link: Option<IShellLinkW> =
                    CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok();
                let targets = links
                    .iter()
                    .map(|link| {
                        let shell_link = shell_link.as_ref()?;
                        let file: IPersistFile = shell_link.cast().ok()?;
                        file.Load(&HSTRING::from(link.as_os_str()), STGM_READ)
                            .ok()?;
                        let mut buffer = [0u16; 1024];
                        shell_link
                            .GetPath(&mut buffer, std::ptr::null_mut(), 0)
                            .ok()?;
                        let length = buffer.iter().position(|c| *c == 0).unwrap_or(0);
                        (length > 0)
                            .then(|| PathBuf::from(String::from_utf16_lossy(&buffer[..length])))
                    })
                    .collect::<Vec<_>>();
                drop(shell_link);
                if started {
                    CoUninitialize();
                }
                targets
            }
        })
        .join()
        .unwrap_or_else(|_| vec![None; count])
    }

    /// Asks the shell to unpin the program whose pinned shortcut is `link`:
    /// its "taskbarunpin" verb, else the "Unpin from taskbar" entry of its menu
    /// (in the PC's language). Through PowerShell, the way Microsoft's scripts
    /// do it; the path goes in an environment variable, never in the script.
    pub fn unpin(link: &Path) -> Result<(), String> {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        // The shell runs a menu entry on its own threads: the script waits for the
        // pinned shortcut to go before PowerShell ends (or the work is cut off).
        const SCRIPT: &str = "$ErrorActionPreference = 'Stop'\n\
            $path = $env:AFLA_UNPIN_PATH\n\
            $shell = New-Object -ComObject Shell.Application\n\
            $item = $shell.Namespace([System.IO.Path]::GetDirectoryName($path)).ParseName([System.IO.Path]::GetFileName($path))\n\
            $item.InvokeVerb('taskbarunpin')\n\
            for ($i = 0; $i -lt 15 -and (Test-Path -LiteralPath $path); $i++) { Start-Sleep -Milliseconds 100 }\n\
            if (Test-Path -LiteralPath $path) {\n\
              $verb = $item.Verbs() | Where-Object { $n = $_.Name.Replace('&', ''); ($n -match 'taskbar|barra') -and ($n -match 'unpin|rimuovi|remove|stacca') } | Select-Object -First 1\n\
              if ($verb) { $verb.DoIt() }\n\
              for ($i = 0; $i -lt 30 -and (Test-Path -LiteralPath $path); $i++) { Start-Sleep -Milliseconds 100 }\n\
            }\n";
        // -EncodedCommand (UTF-16 in base64) runs the script as one piece.
        let utf16: Vec<u8> = SCRIPT
            .encode_utf16()
            .flat_map(|unit| unit.to_le_bytes())
            .collect();
        let child = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-EncodedCommand",
            ])
            .arg(base64(&utf16))
            .env("AFLA_UNPIN_PATH", link)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|error| error.to_string())?;
        let output = child
            .wait_with_output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }

    /// Standard base64, for PowerShell's -EncodedCommand.
    fn base64(bytes: &[u8]) -> String {
        const TABLE: &[u8; 64] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut out = String::new();
        for chunk in bytes.chunks(3) {
            let b = [
                chunk[0],
                *chunk.get(1).unwrap_or(&0),
                *chunk.get(2).unwrap_or(&0),
            ];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for i in 0..4 {
                if i <= chunk.len() {
                    out.push(TABLE[(n >> (18 - 6 * i) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    pub fn forget_actions() {
        let _ = std::thread::spawn(|| {
            // SAFETY: COM is started and stopped on this thread only; no name
            // means this program's own list.
            unsafe {
                let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                if let Ok(list) = CoCreateInstance::<_, ICustomDestinationList>(
                    &DestinationList,
                    None,
                    CLSCTX_INPROC_SERVER,
                ) {
                    let _ = list.DeleteList(windows::core::PCWSTR::null());
                }
                if started {
                    CoUninitialize();
                }
            }
        })
        .join();
    }

    /// Writes the .lnk on a thread of its own, in the single-threaded apartment
    /// the shell's objects expect.
    pub fn write_link(target: &Path, link: &Path) -> Result<(), String> {
        let target = target.to_path_buf();
        let link = link.to_path_buf();
        std::thread::spawn(move || {
            // SAFETY: COM is started and stopped on this thread only, around
            // the calls that need it.
            unsafe {
                let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
                let result = (|| -> windows::core::Result<()> {
                    let shell_link: IShellLinkW =
                        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
                    shell_link.SetPath(&HSTRING::from(target.as_os_str()))?;
                    if let Some(dir) = target.parent() {
                        shell_link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()))?;
                    }
                    let file: IPersistFile = shell_link.cast()?;
                    file.Save(&HSTRING::from(link.as_os_str()), true)
                })();
                if started {
                    CoUninitialize();
                }
                result.map_err(|error| error.message().to_string())
            }
        })
        .join()
        .map_err(|_| "the shortcut could not be written".to_string())?
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::{Path, PathBuf};

    use super::Place;

    pub fn folder(_: Place) -> Result<PathBuf, String> {
        Err("Windows only".into())
    }

    pub fn write_link(_: &Path, _: &Path) -> Result<(), String> {
        Err("Windows only".into())
    }

    pub enum Known {
        Desktops,
        StartMenus,
        Taskbar,
    }

    pub fn known_folders(_: Known) -> Vec<PathBuf> {
        Vec::new()
    }

    pub fn link_targets(links: &[PathBuf]) -> Vec<Option<PathBuf>> {
        vec![None; links.len()]
    }

    pub fn forget_actions() {}

    pub fn unpin(_: &Path) -> Result<(), String> {
        Err("Windows only".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_made_safe() {
        assert_eq!(safe_file_name("Discord"), "Discord");
        assert_eq!(safe_file_name("A/B: c?*"), "AB c");
        assert_eq!(safe_file_name("Name. . "), "Name");
        assert_eq!(safe_file_name("<>"), "Program");
    }

    /// By hand only (it changes the real taskbar): AFLA_TEST_UNPIN=<pinned .lnk>
    /// cargo test -p afla-system -- --ignored unpins_for_real
    #[cfg(windows)]
    #[test]
    #[ignore]
    fn unpins_for_real() {
        let link = PathBuf::from(std::env::var("AFLA_TEST_UNPIN").expect("AFLA_TEST_UNPIN"));
        assert!(link.exists(), "not pinned: {}", link.display());
        unpin_from_taskbar(&link).unwrap();
        assert!(!link.exists());
    }

    /// Only in a temporary folder: never on the real desktop or Start menu.
    #[cfg(windows)]
    #[test]
    fn writes_a_shortcut_and_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("afla-shortcut-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let target = std::env::current_exe().unwrap();
        let first = create_in(&target, "Test app", &dir).unwrap();
        assert_eq!(first, dir.join("Test app.lnk"));
        assert!(std::fs::metadata(&first).unwrap().len() > 0);
        let second = create_in(&target, "Test app", &dir).unwrap();
        assert_eq!(second, dir.join("Test app (2).lnk"));
        // The shortcut is read back: it opens the test program.
        let targets = imp::link_targets(std::slice::from_ref(&first));
        assert_eq!(
            targets[0]
                .as_ref()
                .map(|t| t.to_string_lossy().to_lowercase()),
            Some(target.to_string_lossy().to_lowercase())
        );
        // Found by what they open, not by name; another program has none.
        let mut found = links_to(&dir, &target);
        found.sort();
        assert_eq!(found, [second, first]);
        assert!(links_to(&dir, &dir.join("other.exe")).is_empty());
        assert!(create_in(&dir.join("missing.exe"), "X", &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
