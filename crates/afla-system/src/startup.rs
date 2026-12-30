//! Reads and switches startup entries (PRD §6.4) the way Task Manager does:
//! the Run keys and Startup folders list them, `StartupApproved` says whether
//! each is on. Nothing is ever deleted or added.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use afla_core::startup::{
    Boot, BootWork, StartupEntry, StartupFacts, StartupSource, approved_bytes, program_path,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const FOLDER: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";

/// Every entry, from all the places. Our own entries ("AFLA TWEAKS ...")
/// are left out: the "Start with Windows" setting manages them.
pub fn list() -> Vec<StartupEntry> {
    let mut entries = Vec::new();
    for source in StartupSource::APPROVED {
        for (name, command) in items(source) {
            if name.starts_with("AFLA TWEAKS") {
                continue;
            }
            let approved = imp::approved(source, &name);
            entries.push(StartupEntry {
                source,
                windows: is_windows(source, &command),
                enabled: afla_core::startup::approved_enabled(approved.as_deref()),
                title: name.clone(),
                name,
                command,
            });
        }
    }
    entries.extend(packages());
    entries
}

/// The startup tasks of the apps installed as packages, for this user.
fn packages() -> Vec<StartupEntry> {
    let mut entries: Vec<StartupEntry> = Vec::new();
    for package in crate::installed::packages() {
        let manifest = std::fs::read_to_string(package.folder.join("AppxManifest.xml"));
        for task in afla_core::startup::declared_tasks(&manifest.unwrap_or_default()) {
            let name = format!(r"{}\{}", package.family, task.id);
            // Two versions can be there while one takes the other's place.
            if entries.iter().any(|entry| entry.name == name) {
                continue;
            }
            let command = format!("\"{}\"", package.folder.join(&task.program).display());
            entries.push(StartupEntry {
                source: StartupSource::Package,
                windows: is_windows(StartupSource::Package, &command),
                enabled: afla_core::startup::task_enabled(imp::task_state(&name), task.on),
                title: package.text(&task.name).unwrap_or_else(|| task.id.clone()),
                name,
                command,
            });
        }
    }
    entries
}

/// Whether Windows lets our own "Start with Windows" entry run: Task Manager
/// can turn it off in `StartupApproved` while the setting stays on.
pub fn own_approved() -> bool {
    afla_core::startup::approved_enabled(
        imp::approved(StartupSource::UserRun, crate::schedule::STARTUP_VALUE).as_deref(),
    )
}

/// Turns one entry on or off. Entries of all users need admin rights.
pub fn set_enabled(source: StartupSource, name: &str, enabled: bool) -> Result<(), String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_secs());
    if source == StartupSource::Package {
        return imp::write_task(name, enabled, now);
    }
    let filetime = (now + 11_644_473_600) * 10_000_000;
    imp::write_approved(source, name, &approved_bytes(enabled, filetime))
}

fn folder(source: StartupSource) -> Option<PathBuf> {
    let base = match source {
        StartupSource::UserFolder => std::env::var_os("APPDATA")?,
        StartupSource::CommonFolder => std::env::var_os("ProgramData")?,
        _ => return None,
    };
    Some(PathBuf::from(base).join(FOLDER))
}

/// (name, command) pairs of one place.
fn items(source: StartupSource) -> Vec<(String, String)> {
    match folder(source) {
        Some(dir) => std::fs::read_dir(&dir)
            .map(|read| {
                read.flatten()
                    .filter(|item| item.path().is_file())
                    .map(|item| item.file_name().to_string_lossy().into_owned())
                    .filter(|name| !name.eq_ignore_ascii_case("desktop.ini"))
                    .map(|name| (name.clone(), dir.join(&name).display().to_string()))
                    .collect()
            })
            .unwrap_or_default(),
        None => imp::run_values(source),
    }
}

/// "Windows" when the program sits under the Windows folder, Microsoft made
/// it (the company in its version information) and it carries a valid
/// Microsoft signature (PRD §6.4). Both are needed: drivers' programs, such
/// as Realtek's under DriverStore, are signed by Microsoft through the driver
/// catalog, and any file can write "Microsoft" as its company.
fn is_windows(source: StartupSource, command: &str) -> bool {
    if folder(source).is_some() {
        return false;
    }
    let windir = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let mut path = expand(program_path(command));
    if !path.contains('\\') {
        path = format!(r"{windir}\System32\{path}");
        if !path.to_ascii_lowercase().ends_with(".exe") {
            path.push_str(".exe");
        }
    }
    path.to_ascii_lowercase()
        .starts_with(&format!("{}\\", windir.to_ascii_lowercase()))
        && crate::exe_info::read_exe_info(Path::new(&path))
            .company
            .is_some_and(|company| company.contains("Microsoft"))
        && crate::signature::signed_by_microsoft(Path::new(&path))
}

/// The file an entry really starts: a shortcut's target, a full path for a
/// name Windows looks up by itself.
fn program_file(entry: &StartupEntry) -> PathBuf {
    if folder(entry.source).is_some() {
        let file = PathBuf::from(&entry.command);
        return crate::shortcuts::target(&file).unwrap_or(file);
    }
    PathBuf::from(expand(program_path(&entry.command)))
}

/// Whose processes are an entry's: the ones of its file and, as a program often
/// starts others of its own, of its folder. Under Windows' folder live too
/// many different ones.
struct Own {
    file: PathBuf,
    folder: Option<PathBuf>,
}

impl Own {
    fn of(file: &Path) -> Self {
        let windows = crate::processes::windows_dir();
        let folder = (file.parent())
            .filter(|dir| dir.components().count() > 2)
            .filter(|_| !afla_core::processes::is_inside(file, &windows));
        Self {
            file: file.into(),
            folder: folder.map(Path::to_path_buf),
        }
    }

    fn has(&self, exe: &Path) -> bool {
        let same = exe.as_os_str().eq_ignore_ascii_case(self.file.as_os_str());
        let folder = self.folder.as_deref();
        same || folder.is_some_and(|dir| afla_core::processes::is_inside(exe, dir))
    }
}

/// How long a sign-in is measured, and how often: a program that ends sooner,
/// such as an updater, counts too.
const BOOT_FOR: Duration = Duration::from_secs(90);
const BOOT_EVERY: Duration = Duration::from_secs(5);

/// Follows a sign-in from its beginning: what every process used since it
/// started. It takes `BOOT_FOR`.
pub fn measure_boot() -> Option<Boot> {
    measure(BOOT_FOR)
}

fn measure(lasts: Duration) -> Option<Boot> {
    let mut system = sysinfo::System::new().ok()?;
    let mut all: HashMap<(u32, u64), (String, BootWork)> = HashMap::new();
    let end = Instant::now() + lasts;
    loop {
        crate::refresh_processes(&mut system);
        for (pid, process) in system.processes() {
            let Some(exe) = process.exe() else {
                continue;
            };
            let disk = process.disk_usage();
            let work = BootWork {
                cpu_ms: process.accumulated_cpu_time(),
                disk: disk.total_read_bytes + disk.total_written_bytes,
            };
            // A number is used again by another process.
            let one = (pid.as_u32(), process.start_time());
            all.insert(one, (exe.to_string_lossy().into_owned(), work));
        }
        if Instant::now() >= end {
            break;
        }
        std::thread::sleep(BOOT_EVERY);
    }
    let now = std::time::SystemTime::now();
    Some(Boot {
        when: now.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs(),
        programs: all.into_values().collect(),
    })
}

/// What each entry did at that start; none for a script, whose program says
/// nothing, and for one that didn't run. In the entries' order.
pub fn at_boot(entries: &[StartupEntry], boot: &Boot) -> Vec<Option<BootWork>> {
    let one = |entry: &StartupEntry| {
        let file = program_file(entry);
        let facts = StartupFacts {
            program: file.file_stem()?.to_string_lossy().to_lowercase(),
            ..StartupFacts::default()
        };
        let own = Own::of(&file);
        let mine = (boot.programs.iter()).filter(|(name, _)| own.has(Path::new(name)));
        let sum = |sum: Option<BootWork>, (_, work): &(String, BootWork)| {
            let sum = sum.unwrap_or_default();
            Some(BootWork {
                cpu_ms: sum.cpu_ms + work.cpu_ms,
                disk: sum.disk + work.disk,
            })
        };
        mine.fold(None, sum).filter(|_| !facts.is_script())
    };
    entries.iter().map(one).collect()
}

/// What each entry is and how much it weighs now, in the entries' order. Call
/// it from a background thread: it checks every file's signature.
pub fn facts(entries: &[StartupEntry]) -> Vec<StartupFacts> {
    let mut system = sysinfo::System::new().ok();
    if let Some(system) = &mut system {
        crate::refresh_processes(system);
    }
    entries
        .iter()
        .map(|entry| {
            let file = program_file(entry);
            let lower = |name: Option<&std::ffi::OsStr>| {
                name.map(|name| name.to_string_lossy().to_lowercase())
                    .unwrap_or_default()
            };
            let mut facts = StartupFacts {
                program: lower(file.file_stem()),
                folder: lower(file.parent().and_then(Path::file_name)),
                description: crate::exe_info::description(&file)
                    .filter(|text| !text.trim().is_empty()),
                signer: crate::signature::signer(&file).or_else(|| {
                    crate::signature::signed_by_microsoft(&file)
                        .then(|| "Microsoft Windows".to_string())
                }),
                ..StartupFacts::default()
            };
            facts.packaged = entry.source == StartupSource::Package;
            if facts.is_script() {
                return facts;
            }
            let own = Own::of(&file);
            for process in system.iter().flat_map(|system| system.processes().values()) {
                let Some(exe) = process.exe() else {
                    continue;
                };
                if own.has(exe) {
                    facts.memory += process.memory();
                    facts.cpu_seconds += process.accumulated_cpu_time() / 1000;
                }
            }
            facts
        })
        .collect()
}

/// The program's own icon as PNG, from its file on this PC (for a shortcut,
/// what Explorer shows). Call it from a background thread.
pub fn icon(entry: &StartupEntry) -> Option<Vec<u8>> {
    if entry.source == StartupSource::Package {
        let family = entry.name.split('\\').next()?;
        let mut all = crate::installed::packages().into_iter();
        let package = all.find(|package| package.family == family)?;
        let logo = crate::installed::package_logo(&package.full_name)?;
        return std::fs::read(logo).ok();
    }
    let path = if folder(entry.source).is_some() {
        entry.command.clone()
    } else {
        expand(program_path(&entry.command))
    };
    crate::exe_info::shell_icon_png(Path::new(&path))
}

/// Replaces `%NAME%` with the environment variable.
pub(crate) fn expand(text: &str) -> String {
    let mut out = String::new();
    let mut parts = text.split('%');
    out.push_str(parts.next().unwrap_or_default());
    let mut inside = true;
    for part in parts {
        match (inside, std::env::var(part)) {
            (true, Ok(value)) => out.push_str(&value),
            (true, Err(_)) => {
                out.push('%');
                out.push_str(part);
                out.push('%');
            }
            (false, _) => out.push_str(part),
        }
        inside = !inside;
    }
    out
}

#[cfg(windows)]
mod imp {
    use super::*;
    use windows::Win32::Foundation::{
        ERROR_ACCESS_DISABLED_BY_POLICY, ERROR_NO_MORE_ITEMS, ERROR_SUCCESS,
    };
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_BINARY,
        REG_DWORD, REG_EXPAND_SZ, REG_QWORD, REG_SZ, REG_VALUE_TYPE, RRF_RT_REG_BINARY,
        RegCloseKey, RegEnumValueW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
    };
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    fn root(source: StartupSource) -> HKEY {
        if source.is_user() {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        }
    }

    fn approved_key(source: StartupSource) -> Option<HSTRING> {
        let place = source.approved_subkey()?;
        Some(HSTRING::from(format!("{APPROVED}\\{place}")))
    }

    /// Where Windows keeps what the user chose for the tasks of packages.
    const TASKS: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";

    /// `name`: `Family_id\Task`, as in `StartupEntry`.
    pub fn task_state(name: &str) -> Option<u32> {
        let key = format!(r"{TASKS}\{name}");
        crate::installed::registry::dword(HKEY_CURRENT_USER, &key, "State")
    }

    /// Writes what Task Manager writes.
    pub fn write_task(name: &str, enabled: bool, now: u64) -> Result<(), String> {
        if matches!(task_state(name), Some(3 | 4)) {
            let policy = ERROR_ACCESS_DISABLED_BY_POLICY.to_hresult();
            return Err(windows::core::Error::from(policy).message());
        }
        let key = HSTRING::from(format!(r"{TASKS}\{name}"));
        let write = |value: &str, kind: REG_VALUE_TYPE, bytes: &[u8]| {
            let value = HSTRING::from(value);
            // SAFETY: the bytes and their length go together.
            let status = unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    PCWSTR(key.as_ptr()),
                    PCWSTR(value.as_ptr()),
                    kind.0,
                    Some(bytes.as_ptr().cast()),
                    bytes.len() as u32,
                )
            };
            match status {
                ERROR_SUCCESS => Ok(()),
                error => Err(windows::core::Error::from(error.to_hresult()).message()),
            }
        };
        if enabled {
            write("UserEnabledStartupOnce", REG_DWORD, &1u32.to_le_bytes())?;
            write("State", REG_DWORD, &2u32.to_le_bytes())
        } else {
            write("LastDisabledTime", REG_QWORD, &now.to_le_bytes())?;
            write("State", REG_DWORD, &1u32.to_le_bytes())
        }
    }

    pub fn run_values(source: StartupSource) -> Vec<(String, String)> {
        let path = HSTRING::from(match source {
            StartupSource::MachineRun32 => RUN32,
            _ => RUN,
        });
        let mut key = HKEY::default();
        let opened = unsafe {
            RegOpenKeyExW(
                root(source),
                PCWSTR(path.as_ptr()),
                None,
                KEY_READ | KEY_WOW64_64KEY,
                &mut key,
            )
        };
        if opened != ERROR_SUCCESS {
            return Vec::new();
        }
        let mut values = Vec::new();
        for index in 0.. {
            let mut name = vec![0u16; 16_384];
            let mut name_len = name.len() as u32;
            let mut kind = REG_VALUE_TYPE::default();
            let mut data = vec![0u8; 65_536];
            let mut data_len = data.len() as u32;
            let status = unsafe {
                RegEnumValueW(
                    key,
                    index,
                    Some(PWSTR(name.as_mut_ptr())),
                    &mut name_len,
                    None,
                    Some(&mut kind.0),
                    Some(data.as_mut_ptr()),
                    Some(&mut data_len),
                )
            };
            if status == ERROR_NO_MORE_ITEMS {
                break;
            }
            if status != ERROR_SUCCESS || (kind != REG_SZ && kind != REG_EXPAND_SZ) {
                continue;
            }
            let wide: Vec<u16> = data[..data_len as usize]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .take_while(|&unit| unit != 0)
                .collect();
            values.push((
                String::from_utf16_lossy(&name[..name_len as usize]),
                String::from_utf16_lossy(&wide),
            ));
        }
        unsafe {
            let _ = RegCloseKey(key);
        }
        values
    }

    pub fn approved(source: StartupSource, name: &str) -> Option<Vec<u8>> {
        let (key, name) = (approved_key(source)?, HSTRING::from(name));
        let mut data = [0u8; 64];
        let mut size = data.len() as u32;
        let status = unsafe {
            RegGetValueW(
                root(source),
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                RRF_RT_REG_BINARY,
                None,
                Some(data.as_mut_ptr() as *mut _),
                Some(&mut size),
            )
        };
        (status == ERROR_SUCCESS).then(|| data[..size as usize].to_vec())
    }

    pub fn write_approved(source: StartupSource, name: &str, bytes: &[u8]) -> Result<(), String> {
        let key = approved_key(source).ok_or("no such place")?;
        let name = HSTRING::from(name);
        let status = unsafe {
            RegSetKeyValueW(
                root(source),
                PCWSTR(key.as_ptr()),
                PCWSTR(name.as_ptr()),
                REG_BINARY.0,
                Some(bytes.as_ptr() as *const _),
                bytes.len() as u32,
            )
        };
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(windows::core::Error::from(status.to_hresult()).message())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;

    pub fn run_values(_: StartupSource) -> Vec<(String, String)> {
        Vec::new()
    }

    pub fn approved(_: StartupSource, _: &str) -> Option<Vec<u8>> {
        None
    }

    pub fn write_approved(_: StartupSource, _: &str, _: &[u8]) -> Result<(), String> {
        Err("Windows only".into())
    }

    pub fn task_state(_: &str) -> Option<u32> {
        None
    }

    pub fn write_task(_: &str, _: bool, _: u64) -> Result<(), String> {
        Err("Windows only".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_known_variables_only() {
        let windir = std::env::var("SystemRoot").unwrap_or_default();
        assert_eq!(expand(r"%SystemRoot%\a.exe"), format!(r"{windir}\a.exe"));
        assert_eq!(expand(r"%NOPE_AFLA%\a"), r"%NOPE_AFLA%\a");
    }

    /// Reads only: what the programs of this PC used, matched with the list.
    #[test]
    #[ignore]
    fn measures_what_runs_now() {
        let boot = measure(Duration::from_secs(1)).unwrap();
        assert!(!boot.programs.is_empty());
        let entries = list();
        for (entry, work) in entries.iter().zip(at_boot(&entries, &boot)) {
            println!("{}\t{work:?}", entry.name);
        }
    }

    /// Writes under a family of its own, and takes it away.
    #[test]
    #[cfg(windows)]
    fn a_task_is_turned_off_and_on_as_task_manager_does() {
        use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RegDeleteTreeW};
        let family = format!("AflaTweaks.Test{}_id", std::process::id());
        let name = format!(r"{family}\Task");
        assert_eq!(imp::task_state(&name), None);
        for (on, state) in [(false, 1), (true, 2), (false, 1)] {
            set_enabled(StartupSource::Package, &name, on).unwrap();
            assert_eq!(imp::task_state(&name), Some(state));
        }
        let key = format!(
            r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData\{family}"
        );
        // SAFETY: only the key made above, whose name holds this process.
        let gone = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &windows::core::HSTRING::from(key)) };
        assert!(gone.is_ok());
        assert_eq!(imp::task_state(&name), None);
    }

    /// Reads only: lists the real entries of this PC.
    #[test]
    #[ignore]
    fn prints_the_real_list() {
        for entry in list() {
            println!(
                "{:?}\t{}\t{}\t{}\t{}",
                entry.source, entry.enabled, entry.windows, entry.title, entry.name
            );
        }
    }
}
