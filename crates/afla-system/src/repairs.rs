//! What the Repairs page does (PRD §6.10), with Windows' own tools: the
//! resident runs the ones that need the administrator, the window the two on
//! the user's account. Programs and folders come from Windows' folder as the
//! system reports it, never from a message or the environment.

use std::path::{Path, PathBuf};
use std::time::Duration;

use afla_core::repairs::{
    DEFAULT_HOSTS, Repair, RepairReport, dism_outcome, hosts_is_plain, sfc_outcome,
};
use afla_core::services::StartKind;

use crate::admin_tweaks::{AdminError, AdminTweaks};
use crate::cleanup::{run_quietly, run_to_end};
use crate::processes::windows_dir;
use crate::services;

/// A check of Windows' files on a slow disk, or a download from Windows
/// Update. A little less than `resident::REPAIR_WITHIN`, so the answer still
/// finds the window waiting.
const LONG: Duration = Duration::from_secs(110 * 60);
const SHORT: Duration = Duration::from_secs(10 * 60);

/// "Restart needed", from DISM and pnputil.
const RESTART_NEEDED: i32 = 3010;

fn system32(program: &str) -> PathBuf {
    windows_dir().join("System32").join(program)
}

fn hosts_file() -> PathBuf {
    system32(r"drivers\etc\hosts")
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// The last hosts file a repair replaced, kept in the emergency kit's folder.
pub fn kept_hosts(kit: &Path) -> Option<PathBuf> {
    std::fs::read_dir(kit)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| hosts_time(path).is_some())
        .max_by_key(|path| hosts_time(path))
}

/// `hosts-1766400000.txt` → 1766400000.
fn hosts_time(path: &Path) -> Option<u64> {
    path.file_name()?
        .to_str()?
        .strip_prefix("hosts-")?
        .strip_suffix(".txt")?
        .parse()
        .ok()
}

/// A repair that needs the administrator, in the resident. `undo` puts back
/// what the repair replaced: only the hosts file has it.
pub fn run(
    admin: &mut AdminTweaks,
    repair: Repair,
    undo: bool,
    point: &str,
) -> Result<RepairReport, AdminError> {
    if !repair.needs_admin() || (undo && repair != Repair::Hosts) {
        return Err(AdminError::UnknownTweak);
    }
    let mut report = RepairReport::default();
    if repair.wants_restore_point() && !undo {
        report.restore_point = Some(admin.restore_point_if_on(point)?);
    }
    let done = match repair {
        Repair::Sfc => sfc(&mut report),
        Repair::Dism => dism(&mut report),
        Repair::Wmi => run_to_end(
            &system32(r"wbem\winmgmt.exe"),
            None,
            &["/salvagerepository"],
            SHORT,
        )
        .map(|_| ()),
        Repair::Defender => defender(),
        Repair::Search => {
            enable(admin, "WSearch", StartKind::Delayed, point).and_then(|()| rebuild_index())
        }
        Repair::Dns => flush_dns(),
        Repair::Hosts => hosts(&admin.kit_dir, undo).and_then(|()| flush_dns()),
        Repair::TcpIp => {
            report.restart = true;
            tcp_ip(&admin.kit_dir)
        }
        Repair::NetworkCards => {
            report.restart = true;
            keep_network_settings(&admin.kit_dir).and_then(|()| {
                run_to_end(&system32("netcfg.exe"), None, &["-d"], SHORT).map(|_| ())
            })
        }
        Repair::Spooler => enable(admin, "Spooler", StartKind::Automatic, point)
            .and_then(|()| services::restart("Spooler", empty_print_queue)),
        Repair::Bluetooth => {
            enable(admin, "bthserv", StartKind::Manual, point).and_then(|()| bluetooth(&mut report))
        }
        Repair::Audio => enable(admin, "AudioEndpointBuilder", StartKind::Automatic, point)
            .and_then(|()| enable(admin, "Audiosrv", StartKind::Automatic, point))
            .and_then(|()| services::restart("AudioEndpointBuilder", || {}))
            // Stopped by hand before the repair, it is no one's to restart.
            .and_then(|()| services::start("Audiosrv")),
        Repair::IconCache | Repair::Store => return Err(AdminError::UnknownTweak),
    };
    done.map(|()| report).map_err(AdminError::Failed)
}

/// A repair on the user's own account, from the window.
pub fn run_as_user(repair: Repair) -> Result<RepairReport, String> {
    match repair {
        Repair::IconCache => crate::processes::without_explorer(delete_icon_cache)
            .map_err(|error| error.to_string())?,
        Repair::Store => crate::cleanup::powershell(
            "$ErrorActionPreference = 'Stop'; \
             $store = Get-AppxPackage Microsoft.WindowsStore; \
             if (-not $store) { throw 'Microsoft Store is not installed' }; \
             $store | Reset-AppxPackage",
        )
        .map(|_| ())?,
        _ => return Err("needs the administrator".into()),
    }
    Ok(RepairReport::default())
}

fn sfc(report: &mut RepairReport) -> Result<(), String> {
    let log = windows_dir().join(r"Logs\CBS\CBS.log");
    let size = || std::fs::metadata(&log).map_or(0, |meta| meta.len());
    let before = size();
    let (code, _, _) = run_quietly(&system32("sfc.exe"), None, &["/scannow"], LONG)?;
    // The log starts again from nothing when it gets too big.
    let from = if size() < before { 0 } else { before };
    let written = read_from(&log, from).map_err(|error| format!("CBS.log: {error}"))?;
    match sfc_outcome(&written) {
        Some(outcome) => {
            report.outcome = outcome;
            Ok(())
        }
        None => Err(format!("sfc /scannow: {code}")),
    }
}

fn read_from(path: &Path, from: u64) -> std::io::Result<String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path)?;
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn dism(report: &mut RepairReport) -> Result<(), String> {
    let (code, out, error) = run_quietly(
        &system32("Dism.exe"),
        None,
        &[
            "/Online",
            "/Cleanup-Image",
            "/RestoreHealth",
            "/NoRestart",
            "/English",
        ],
        LONG,
    )?;
    match code {
        0 | RESTART_NEEDED => {
            report.outcome = dism_outcome(&out);
            report.restart = code == RESTART_NEEDED;
            Ok(())
        }
        _ => Err(format!("DISM: {}", failure(code, &out, &error))),
    }
}

/// What a program wrote about its error: the line that says it, else its
/// first one, with the exit code as Windows writes it.
fn failure(code: i32, out: &str, error: &str) -> String {
    let lines = || {
        error
            .lines()
            .chain(out.lines())
            .map(str::trim)
            .filter(|line| !line.is_empty())
    };
    let line = lines()
        .find(|line| line.starts_with("Error"))
        .or_else(|| lines().next())
        .unwrap_or_default();
    format!("{line} (0x{code:08X})")
}

/// Definitions received between updates are dropped, the ones a damaged
/// download breaks, then the current ones come again from Microsoft.
fn defender() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
        // Written by Windows where only the administrator can.
        let folder = crate::installed::registry::string(
            HKEY_LOCAL_MACHINE,
            r"SOFTWARE\Microsoft\Windows Defender",
            "InstallLocation",
        )
        .ok_or("Microsoft Defender is not installed")?;
        let program = Path::new(&folder).join("MpCmdRun.exe");
        run_to_end(
            &program,
            None,
            &["-RemoveDefinitions", "-DynamicSignatures"],
            SHORT,
        )?;
        run_to_end(&program, None, &["-SignatureUpdate"], SHORT).map(|_| ())
    }
    #[cfg(not(windows))]
    {
        Err("Windows only".into())
    }
}

/// A service someone disabled starts again as Windows installs it, with its
/// original in the emergency kit; any other start type stays.
fn enable(admin: &mut AdminTweaks, name: &str, kind: StartKind, point: &str) -> Result<(), String> {
    const DISABLED: u32 = 4;
    match services::start_values(name) {
        None => Err(format!("{name}: not installed")),
        Some((DISABLED, _)) => admin
            .service_set(name, kind, point)
            .map(|_| ())
            .map_err(|error| error.code()),
        Some(_) => Ok(()),
    }
}

/// Windows builds the index again when it finds its setup not completed.
fn rebuild_index() -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
        let mut written = Ok(());
        services::restart("WSearch", || {
            written = crate::tweaks::write_dword_in(
                HKEY_LOCAL_MACHINE,
                r"SOFTWARE\Microsoft\Windows Search",
                "SetupCompletedSuccessfully",
                Some(0),
            );
        })?;
        written
    }
    #[cfg(not(windows))]
    {
        Err("Windows only".into())
    }
}

pub(crate) fn flush_dns() -> Result<(), String> {
    run_to_end(&system32("ipconfig.exe"), None, &["/flushdns"], SHORT).map(|_| ())
}

/// The hosts file as Windows installs it. One with names of its own is kept
/// first; `undo` swaps the last one kept back in.
fn hosts(kit: &Path, undo: bool) -> Result<(), String> {
    let file = hosts_file();
    let text = |error: std::io::Error| format!("hosts: {error}");
    let old = match std::fs::read(&file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(text(error)),
    };
    let new = if undo {
        let kept = kept_hosts(kit).ok_or("hosts: nothing kept")?;
        std::fs::read(kept).map_err(text)?
    } else {
        DEFAULT_HOSTS.as_bytes().to_vec()
    };
    if old != new && !hosts_is_plain(&String::from_utf8_lossy(&old)) {
        keep(kit, "hosts", &old)?;
    }
    // Written in place, so the file keeps its own permissions.
    let locked = std::fs::metadata(&file)
        .ok()
        .map(|meta| meta.permissions())
        .filter(std::fs::Permissions::readonly);
    if let Some(mut open) = locked.clone() {
        #[allow(clippy::permissions_set_readonly_false)] // Windows only: one attribute.
        open.set_readonly(false);
        std::fs::set_permissions(&file, open).map_err(text)?;
    }
    let written = std::fs::write(&file, new).map_err(text);
    if let Some(locked) = locked {
        let _ = std::fs::set_permissions(&file, locked);
    }
    written
}

/// Keeps a copy in the emergency kit's folder, which only administrators
/// can change. No copy, no repair.
fn keep(kit: &Path, name: &str, bytes: &[u8]) -> Result<(), String> {
    crate::recovery::secure_folder(kit)?;
    let file = kit.join(format!("{name}-{}.txt", unix_now()));
    std::fs::write(&file, bytes).map_err(|error| format!("{}: {error}", file.display()))
}

/// The addresses set by hand, as `netsh -f <file>` reads them back.
fn keep_network_settings(kit: &Path) -> Result<(), String> {
    let output = crate::leftovers::quiet(&system32("netsh.exe").to_string_lossy())
        .args(["interface", "dump"])
        .output()
        .map_err(|error| format!("netsh: {error}"))?;
    if !output.status.success() {
        return Err("netsh interface dump".into());
    }
    keep(kit, "rete", &output.stdout)
}

fn tcp_ip(kit: &Path) -> Result<(), String> {
    keep_network_settings(kit)?;
    let netsh = system32("netsh.exe");
    // netsh answers 1 for a single key Windows itself protects, with
    // everything else reset: these two only count if Winsock fails too.
    let _ = run_quietly(&netsh, None, &["interface", "ipv4", "reset"], SHORT)?;
    let _ = run_quietly(&netsh, None, &["interface", "ipv6", "reset"], SHORT)?;
    run_to_end(&netsh, None, &["winsock", "reset"], SHORT).map(|_| ())
}

/// The documents waiting to be printed: only the queue's own two kinds.
fn empty_print_queue() {
    let folder = system32(r"spool\PRINTERS");
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let queued = path.extension().is_some_and(|extension| {
            extension.eq_ignore_ascii_case("spl") || extension.eq_ignore_ascii_case("shd")
        });
        if queued {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn bluetooth(report: &mut RepairReport) -> Result<(), String> {
    services::restart("bthserv", || {})?;
    // Off and on again, as from Device Manager.
    let (code, out, error) = run_quietly(
        &system32("pnputil.exe"),
        None,
        &["/restart-device", "/class", "Bluetooth"],
        SHORT,
    )?;
    match code {
        0 => Ok(()),
        RESTART_NEEDED => {
            report.restart = true;
            Ok(())
        }
        _ => Err(format!("pnputil: {}", failure(code, &out, &error))),
    }
}

/// Explorer makes them again when it starts.
fn delete_icon_cache() {
    let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
        return;
    };
    let _ = std::fs::remove_file(local.join("IconCache.db"));
    let folder = local.join(r"Microsoft\Windows\Explorer");
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_lowercase();
        if name.starts_with("iconcache_") && name.ends_with(".db") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// How the resident answers it.
pub fn reply(result: Result<RepairReport, AdminError>) -> serde_json::Value {
    match result {
        Ok(report) => serde_json::json!({ "ok": true, "report": report }),
        Err(error) => serde_json::json!({ "ok": false, "err": error.code() }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_kept_hosts_file_comes_back() {
        let kit = std::env::temp_dir().join(format!("afla-hosts-{}", std::process::id()));
        std::fs::create_dir_all(&kit).unwrap();
        assert_eq!(kept_hosts(&kit), None);
        for name in ["hosts-9.txt", "hosts-100.txt", "hosts-x.txt", "valori.json"] {
            std::fs::write(kit.join(name), "x").unwrap();
        }
        assert_eq!(kept_hosts(&kit), Some(kit.join("hosts-100.txt")));
        std::fs::remove_dir_all(&kit).unwrap();
    }

    #[test]
    fn a_failure_tells_the_line_that_matters() {
        let out = "Deployment Image Servicing\r\n\r\nError: 0x800f081f\r\n\r\nNo source files.";
        assert_eq!(
            failure(-2146498529, out, ""),
            "Error: 0x800f081f (0x800F081F)"
        );
    }

    #[test]
    fn the_resident_takes_no_repair_of_the_user() {
        let mut admin = AdminTweaks::new("S-1-5-18", std::env::temp_dir());
        for (repair, undo) in [(Repair::Store, false), (Repair::Sfc, true)] {
            assert_eq!(
                run(&mut admin, repair, undo, "").unwrap_err(),
                AdminError::UnknownTweak
            );
        }
    }
}
