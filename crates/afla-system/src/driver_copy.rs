//! A copy of the drivers installed on the PC (Backup page), made and put back
//! by Windows' own `pnputil`. It stays next to the emergency kit, where only
//! administrators write: whoever could change it would have a driver
//! installed with full rights. Making, putting back and deleting it needs the
//! administrator; reading does not.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::cleanup::run_quietly;
use crate::drivers::system32;
use crate::recovery::{kit_dir, secure_folder};

const WITHIN: Duration = Duration::from_secs(14 * 60);
const ABOUT: &str = "copia.json";
/// Left free on the drive once the copy is made.
const SPARE: u64 = 2 * 1024 * 1024 * 1024;

/// What the copy holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriverCopy {
    pub made_unix: u64,
    pub drivers: usize,
    pub bytes: u64,
}

pub fn folder() -> PathBuf {
    kit_dir().join("Copia dei driver")
}

/// The copy there is now, readable without the administrator.
pub fn read() -> Option<DriverCopy> {
    read_from(&folder())
}

fn read_from(folder: &Path) -> Option<DriverCopy> {
    serde_json::from_str(&std::fs::read_to_string(folder.join(ABOUT)).ok()?).ok()
}

/// How to use the copy on a PC without the app.
const README: &str = "Copia dei driver fatta da AFLA TWEAKS.\r\n\
Per rimetterli su un PC senza l'app: apri il Prompt dei comandi come amministratore in questa cartella e scrivi\r\n\
pnputil /add-driver *.inf /subdirs /install\r\n\r\n\
Copy of the drivers made by AFLA TWEAKS.\r\n\
To put them back on a PC without the app: open the Command Prompt as administrator in this folder and type\r\n\
pnputil /add-driver *.inf /subdirs /install\r\n";

/// Drivers in the copy: `pnputil` gives each one a folder with its ".inf".
fn count(folder: &Path) -> usize {
    let has_inf = |dir: &Path| {
        std::fs::read_dir(dir).is_ok_and(|files| {
            files.flatten().any(|file| {
                file.path()
                    .extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("inf"))
            })
        })
    };
    std::fs::read_dir(folder).map_or(0, |dirs| {
        dirs.flatten().filter(|dir| has_inf(&dir.path())).count()
    })
}

/// Where the new copy is made and the one before waits, while it is.
fn passing(place: &Path) -> [PathBuf; 2] {
    ["nuova", "vecchia"].map(|name| place.with_extension(name))
}

/// Makes the copy with `export`, which fills the folder it gets. The copy from
/// before stays until the new one is whole.
fn make_in(
    place: &Path,
    now_unix: u64,
    export: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<DriverCopy, String> {
    let failed = |what: &Path, error: std::io::Error| format!("{}: {error}", what.display());
    let [new, old] = passing(place);
    // The app closed between the two moves below: that is the only copy.
    if !place.exists() && old.exists() {
        std::fs::rename(&old, place).map_err(|error| failed(&old, error))?;
    }
    for left in [&new, &old] {
        if left.exists() {
            std::fs::remove_dir_all(left).map_err(|error| failed(left, error))?;
        }
    }
    std::fs::create_dir(&new).map_err(|error| failed(&new, error))?;
    let copied = export(&new).and_then(|()| {
        let copy = DriverCopy {
            made_unix: now_unix,
            drivers: count(&new),
            bytes: crate::installed::folder_size(&new),
        };
        if copy.drivers == 0 {
            return Err("no driver was copied".into());
        }
        let about = serde_json::to_string(&copy).map_err(|error| error.to_string())?;
        for (name, text) in [(ABOUT, about.as_str()), ("LEGGIMI.txt", README)] {
            std::fs::write(new.join(name), text).map_err(|error| failed(&new, error))?;
        }
        Ok(copy)
    });
    let copy = match copied {
        Ok(copy) => copy,
        Err(error) => {
            let _ = std::fs::remove_dir_all(&new);
            return Err(error);
        }
    };
    if place.exists() {
        std::fs::rename(place, &old).map_err(|error| failed(place, error))?;
    }
    if let Err(error) = std::fs::rename(&new, place) {
        let _ = std::fs::rename(&old, place);
        return Err(failed(place, error));
    }
    let _ = std::fs::remove_dir_all(&old);
    Ok(copy)
}

/// Copies every driver that doesn't come with Windows.
pub fn make(now_unix: u64) -> Result<DriverCopy, String> {
    secure_folder(&kit_dir())?;
    // The whole store is the most the copy can take.
    let store = system32(r"DriverStore\FileRepository");
    let needed = crate::installed::folder_size(&store) + SPARE;
    let free = crate::storage::drives()
        .into_iter()
        .find(|drive| kit_dir().starts_with(&drive.root))
        .map(|drive| drive.free);
    if free.is_some_and(|free| free < needed) {
        return Err(format!(
            "not enough free space: {} needed",
            afla_core::format::bytes(needed)
        ));
    }
    make_in(&folder(), now_unix, |to| {
        // Made again with the kit's own permissions and owner.
        std::fs::remove_dir(to).map_err(|error| error.to_string())?;
        secure_folder(to)?;
        let args = ["/export-driver", "*", &to.to_string_lossy()];
        let (code, out, error) = run_quietly(&system32("pnputil.exe"), None, &args, WITHIN)?;
        (code == 0)
            .then_some(())
            .ok_or_else(|| said(code, &out, &error))
    })
}

fn said(code: i32, out: &str, error: &str) -> String {
    let text = if error.trim().is_empty() { out } else { error };
    let last = text.lines().rev().find(|line| !line.trim().is_empty());
    format!("pnputil {code}: {}", last.unwrap_or_default().trim())
}

/// Whether `pnputil /add-driver` worked, and then whether Windows wants a
/// restart. 259: every device already has that driver or a better one.
fn added(code: i32) -> Option<bool> {
    match code {
        0 | 259 => Some(false),
        1641 | 3010 => Some(true),
        _ => None,
    }
}

/// Gives the copied drivers back to Windows, which uses each one only where
/// it is better than what a device has. `Ok(true)`: a restart is needed.
pub fn put_back() -> Result<bool, String> {
    secure_folder(&kit_dir())?;
    if read().is_none() {
        return Err("no copy".into());
    }
    // Refused when another account made it.
    secure_folder(&folder())?;
    let all = folder().join("*.inf");
    let args = [
        "/add-driver",
        &all.to_string_lossy(),
        "/subdirs",
        "/install",
    ];
    let (code, out, error) = run_quietly(&system32("pnputil.exe"), None, &args, WITHIN)?;
    added(code).ok_or_else(|| said(code, &out, &error))
}

/// Also what an interrupted copy left.
pub fn remove() -> Result<(), String> {
    let [new, old] = passing(&folder());
    for dir in [new, old, folder()] {
        match std::fs::remove_dir_all(&dir) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{}: {error}", dir.display()));
            }
            _ => {}
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn export(names: &'static [&'static str]) -> impl Fn(&Path) -> Result<(), String> {
        move |to| {
            for name in names {
                std::fs::create_dir(to.join(name)).unwrap();
                std::fs::write(to.join(name).join("driver.INF"), "12345").unwrap();
            }
            Ok(())
        }
    }

    #[test]
    fn a_failed_copy_leaves_the_one_from_before() {
        let dir = std::env::temp_dir().join(format!("afla-driver-copy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let place = dir.join("Copia dei driver");

        assert!(make_in(&place, 1, export(&[])).is_err());
        assert!(!place.exists());

        let first = make_in(&place, 2, export(&["net.inf_amd64_1", "audio.inf_amd64_2"])).unwrap();
        assert_eq!((first.made_unix, first.drivers, first.bytes), (2, 2, 10));
        assert_eq!(read_from(&place), Some(first.clone()));

        assert!(make_in(&place, 3, |_| Err("full".into())).is_err());
        assert_eq!(read_from(&place), Some(first));

        // Interrupted between the two moves: the old copy comes back.
        std::fs::rename(&place, place.with_extension("vecchia")).unwrap();
        assert!(make_in(&place, 3, |_| Err("full".into())).is_err());
        assert_eq!(read_from(&place).map(|copy| copy.made_unix), Some(2));

        let next = make_in(&place, 4, export(&["net.inf_amd64_1"])).unwrap();
        assert_eq!(read_from(&place), Some(next));
        assert!(!place.join("audio.inf_amd64_2").exists());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_better_driver_in_use_is_not_a_failure() {
        assert_eq!(added(0), Some(false));
        assert_eq!(added(259), Some(false));
        assert_eq!(added(3010), Some(true));
        assert_eq!(added(5), None);
        assert_eq!(
            said(5, "a\r\nAccess is denied.\r\n\r\n", ""),
            "pnputil 5: Access is denied."
        );
    }
}
