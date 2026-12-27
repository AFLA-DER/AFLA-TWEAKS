//! Windows Subsystem for Linux, with Microsoft's own `wsl.exe`. What is on
//! the PC is read from the registry: without the package, Windows' stub of
//! `wsl.exe` would ask to install it whatever its arguments are.
//!
//! The distributions belong to the user who installs them: everything here
//! runs in the window's process, never in the resident.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use afla_core::install_progress::{ConsoleReader, InstallEvent};
use afla_core::linux::{Facts, Online, WEIGHT_LINE, online as read_list, valid_name, weights};

/// The list `wsl --list --online` reads.
const LIST: &str =
    "https://raw.githubusercontent.com/microsoft/WSL/master/distributions/DistributionInfo.json";

/// Microsoft's list of distributions. What each one weighs is known, was in
/// the list `kept` from the last time, or is asked to its own server.
pub fn online(kept: &[Online]) -> Result<Vec<Online>, String> {
    let json = crate::drivers::read(LIST, &[])?;
    let list = read_list(&json).ok_or_else(|| "DistributionInfo.json".to_string())?;
    Ok(weigh(list, kept))
}

fn weigh(mut list: Vec<Online>, kept: &[Online]) -> Vec<Online> {
    for one in list.iter_mut().filter(|one| one.bytes.is_none()) {
        one.bytes = (kept.iter())
            .find(|before| before.sha == one.sha && !one.sha.is_empty())
            .and_then(|before| before.bytes);
    }
    let unknown: Vec<usize> = (0..list.len())
        .filter(|at| list[*at].bytes.is_none() && list[*at].url.starts_with("https://"))
        .collect();
    if !unknown.is_empty() {
        let mut args = vec!["--silent", "--location", "--head", "--parallel"];
        args.extend(["--max-time", "15", "--write-out", WEIGHT_LINE]);
        args.extend(unknown.iter().map(|at| list[*at].url.as_str()));
        let curl = crate::drivers::system32("curl.exe");
        let within = std::time::Duration::from_secs(20);
        // Without an answer the page only says nothing of the weight.
        let said = crate::cleanup::run_quietly(&curl, None, &args, within);
        let said = said.map(|(_, said, _)| said).unwrap_or_default();
        for (at, bytes) in weights(&said) {
            if let Some(at) = unknown.get(at) {
                list[*at].bytes = Some(bytes);
            }
        }
    }
    list
}

/// Whether the processor has what x86-64-v3 asks for.
pub fn has_avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::is_x86_feature_detected as has;
        has!("avx2")
            && has!("bmi1")
            && has!("bmi2")
            && has!("fma")
            && has!("lzcnt")
            && has!("movbe")
    }
    #[cfg(not(target_arch = "x86_64"))]
    false
}

#[cfg(windows)]
pub fn facts() -> Facts {
    use afla_core::linux::Distribution;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    use crate::installed::registry::{dword, string, subkeys};

    const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    let start = |name: &str| {
        let key = format!(r"SYSTEM\CurrentControlSet\Services\{name}");
        dword(HKEY_LOCAL_MACHINE, &key, "Start")
    };
    let default = string(HKEY_CURRENT_USER, LXSS, "DefaultDistribution");
    let mut distributions: Vec<Distribution> = subkeys(HKEY_CURRENT_USER, LXSS)
        .into_iter()
        .filter_map(|id| {
            let key = format!(r"{LXSS}\{id}");
            // 1: installed, not on its way in or out.
            let installed = dword(HKEY_CURRENT_USER, &key, "State") == Some(1);
            let text = |name: &str| string(HKEY_CURRENT_USER, &key, name);
            let name = text("DistributionName").filter(|_| installed)?;
            let file = text("VhdFileName").unwrap_or_else(|| "ext4.vhdx".into());
            let disk = text("BasePath").map(|folder| PathBuf::from(folder).join(file));
            Some(Distribution {
                name,
                version: dword(HKEY_CURRENT_USER, &key, "Version").unwrap_or(2),
                default: default.as_ref() == Some(&id),
                bytes: disk.and_then(|disk| Some(std::fs::metadata(disk).ok()?.len())),
            })
        })
        .collect();
    distributions.sort_by_key(|one| one.name.to_lowercase());
    let hypervisor = hypervisor();
    Facts {
        package: string(HKEY_LOCAL_MACHINE, &format!(r"{LXSS}\MSI"), "Version"),
        // The same signs WSL looks for: `vfpext` is missing when only
        // Hyper-V is on.
        platform: ["HNS", "vmcompute", "vfpext"]
            .iter()
            .all(|name| start(name).is_some()),
        // A key that WSL writes and that is gone after the restart.
        restart: string(HKEY_CURRENT_USER, &format!(r"{LXSS}\InstallStatus"), "")
            .is_some_and(|names| names.contains("VirtualMachinePlatform")),
        virtualization: hypervisor || firmware(),
        hypervisor,
        disabled: ["HNS", "vmcompute", "WSLService"]
            .into_iter()
            .filter(|name| start(name) == Some(4))
            .map(String::from)
            .collect(),
        memory: sysinfo::System::new().map_or(0, |mut system| {
            system.refresh_memory();
            system.total_memory()
        }),
        distributions,
    }
}

/// Whether the BIOS leaves the processor's virtualization on. With a
/// hypervisor running Windows may say no: it is the hypervisor's.
#[cfg(windows)]
fn firmware() -> bool {
    use windows::Win32::System::Threading::{IsProcessorFeaturePresent, PF_VIRT_FIRMWARE_ENABLED};
    unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) }.as_bool()
}

/// A hypervisor runs under this Windows (bit 31 of ECX, function 1).
#[cfg(all(windows, target_arch = "x86_64"))]
fn hypervisor() -> bool {
    std::arch::x86_64::__cpuid(1).ecx >> 31 == 1
}

#[cfg(all(windows, not(target_arch = "x86_64")))]
fn hypervisor() -> bool {
    false
}

/// `wsl.exe` of Microsoft's package, or Windows' own that installs it.
#[cfg(windows)]
fn program() -> PathBuf {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    crate::installed::registry::string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Lxss\MSI",
        "InstallLocation",
    )
    .map(|folder| PathBuf::from(folder).join("wsl.exe"))
    .filter(|program| program.is_file())
    .unwrap_or_else(|| crate::drivers::system32("wsl.exe"))
}

/// Installs the package and turns on Windows' component, without any
/// distribution: Windows asks for the administrator. How it went is for
/// `facts` to say: `wsl` answers 0 also when it still needs a restart.
#[cfg(windows)]
pub fn enable() -> Result<(), String> {
    crate::schedule::run_elevated(&program().to_string_lossy(), "--install --no-distribution")
}

/// Runs `wsl` hidden: its exit code and the last line it wrote.
#[cfg(windows)]
fn run(
    arguments: &str,
    stop: Arc<AtomicBool>,
    mut percent: impl FnMut(u8),
) -> Result<(u32, String), String> {
    let mut reader = ConsoleReader::default();
    let command = format!("\"{}\" {arguments}", program().display());
    let code = crate::console::run(&command, stop, |piece| {
        reader.feed(piece, |event| {
            if let InstallEvent::Percent(done) = event {
                percent(done);
            }
        });
    })
    .map_err(|error| error.to_string())?;
    // What the last line of all was, if it did not end.
    reader.feed(b"\n", |_| {});
    Ok((code, reader.last_line().to_string()))
}

/// Installs a distribution of the list, without opening it.
#[cfg(windows)]
pub fn install(name: &str, stop: Arc<AtomicBool>, percent: impl FnMut(u8)) -> Result<(), String> {
    if !valid_name(name) {
        return Err(name.to_string());
    }
    let before = facts().distributions.len();
    let (code, said) = run(&format!("--install -d {name} --no-launch"), stop, percent)?;
    // Without a component `wsl` skips the distribution and still answers 0.
    if facts().distributions.len() > before {
        Ok(())
    } else {
        Err(format!("{said} (wsl: {code})"))
    }
}

/// Removes a distribution and every file in it.
#[cfg(windows)]
pub fn remove(name: &str) -> Result<(), String> {
    if !valid_name(name) {
        return Err(name.to_string());
    }
    let (code, said) = run(&format!("--unregister {name}"), Default::default(), |_| {})?;
    if facts().distributions.iter().any(|one| one.name == name) {
        Err(format!("{said} (wsl: {code})"))
    } else {
        Ok(())
    }
}

/// Opens a distribution in a window of its own; the first time it asks there
/// for a user name and a password.
#[cfg(windows)]
pub fn open(name: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    if !valid_name(name) {
        return Err(name.to_string());
    }
    std::process::Command::new(program())
        .args(["-d", name, "--cd", "~"])
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(not(windows))]
mod other {
    use super::*;

    pub fn facts() -> Facts {
        Facts::default()
    }
    pub fn enable() -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn install(_: &str, _: Arc<AtomicBool>, _: impl FnMut(u8)) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn remove(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn open(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
}
#[cfg(not(windows))]
pub use other::*;

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_strange_name_never_runs() {
        for name in ["", "--shutdown", "a & b"] {
            assert!(install(name, Default::default(), |_| {}).is_err());
            assert!(remove(name).is_err());
            assert!(open(name).is_err());
        }
    }

    #[test]
    #[ignore = "reads this PC"]
    fn what_is_here() {
        let facts = facts();
        println!("{:?}\n{facts:#?}\n{:?}", facts.stage(), program());
    }

    #[test]
    #[ignore = "asks GitHub"]
    fn weights_come_from_the_servers() {
        let json = crate::drivers::read(LIST, &[]).unwrap();
        let known = read_list(&json).unwrap();
        // As if the app knew none.
        let mut list = known.clone();
        list.iter_mut().for_each(|one| one.bytes = None);
        let list = weigh(list, &[]);
        for (one, known) in list.iter().zip(&known) {
            println!("{} {:?} {:?}", one.name, one.bytes, known.bytes);
        }
        assert!(list.iter().filter(|one| one.bytes.is_some()).count() > 15);
    }

    #[test]
    #[ignore = "asks GitHub"]
    fn the_list_is_there() {
        let list = online(&[]).unwrap();
        println!("{list:#?}");
        assert!(list.iter().any(|one| one.name == "Ubuntu"));
        assert!(list.iter().all(|one| one.bytes.is_some()));
    }
}
