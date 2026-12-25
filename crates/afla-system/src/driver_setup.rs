//! Puts a graphics driver on the PC from its maker's package (PRD §6.2), with
//! only the parts the user picked. The package is opened in the protected
//! folder, checked against the card, and what was not picked is left out
//! before the maker's own installer runs without its windows. No file the
//! maker signed is ever changed.
//!
//! Whether it worked is read from the device, never from the installer.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use afla_core::driver_choices::{DriverChoice, Picked};
use afla_core::drivers::{Device, Vendor, inf_supports, inf_value, inf_version};
use serde::{Deserialize, Serialize};

use crate::cleanup::run_quietly;
use crate::drivers::{check_package, devices, folder, package, system32};

/// Opening a package of 1 GB takes minutes, more on a slow drive.
const UNPACK: Duration = Duration::from_secs(40 * 60);
const INSTALL: Duration = Duration::from_secs(40 * 60);
/// Windows may need a moment to start the card with its new driver.
const START: Duration = Duration::from_secs(40);
const CLASSES: &str = r"HKLM\SYSTEM\CurrentControlSet\Control\Class";
/// AMD's programs, as their packages are called in "Installed apps".
const AMD_PROGRAMS: [&str; 6] = [
    "AMD Settings",
    "AMD DVR64",
    "AMD WVR64",
    "Branding64",
    "RyzenMasterSDK",
    AMD_TELEMETRY,
];
const AMD_TELEMETRY: &str = "AMD User Experience Program Installer";
/// The tasks that bring AMD's telemetry back.
const AMD_TELEMETRY_TASKS: [&str; 2] = ["AMDInstallLauncher", "AMDInstallUEP"];

/// Where the package is opened.
fn opened() -> PathBuf {
    folder().join("package")
}

/// Where the parts not picked wait, in case the user picks again.
fn aside(root: &Path) -> PathBuf {
    root.with_extension("aside")
}

/// The folder of the graphics driver itself.
fn display_folder(root: &Path, vendor: Vendor) -> PathBuf {
    match vendor {
        Vendor::Amd => root.join(r"Packages\Drivers\Display\WT6A_INF"),
        _ => root.join("Display.Driver"),
    }
}

/// Opens the package in the protected folder and checks its installer.
pub(crate) fn unpack(vendor: Vendor) -> Result<(), String> {
    check_package(vendor)?;
    discard();
    let to = opened();
    crate::recovery::secure_folder(&to)?;
    let (from, into) = (package(vendor), to.to_string_lossy().into_owned());
    let args = ["-xf", &from.to_string_lossy(), "-C", &into];
    let (code, _, error) = run_quietly(&system32("tar.exe"), None, &args, UNPACK)?;
    if code != 0 {
        return Err(format!("tar.exe: {code} {}", error.trim()));
    }
    crate::drivers::check_signer(&to.join("setup.exe"), vendor)
}

/// Deletes the opened package.
pub(crate) fn discard() {
    let _ = std::fs::remove_dir_all(opened());
    let _ = std::fs::remove_dir_all(aside(&opened()));
}

/// A text file of a driver, in either encoding the makers use.
fn read_text(file: &Path) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    Some(match bytes.strip_prefix(&[0xFF, 0xFE]) {
        Some(wide) => {
            let wide: Vec<u16> = (wide.as_chunks::<2>().0.iter())
                .map(|pair| u16::from_le_bytes(*pair))
                .collect();
            String::from_utf16_lossy(&wide)
        }
        None => String::from_utf8_lossy(&bytes).into_owned(),
    })
}

/// The driver a folder has for a device, and its version; `None`: none.
fn driver_for(folder: &Path, ids: &[String]) -> Option<(PathBuf, String)> {
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter(|file| {
            let path = file.path();
            path.extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("inf"))
        })
        .filter_map(|file| Some((file.path(), read_text(&file.path())?)))
        .find(|(_, inf)| {
            inf_value(inf, "class").is_some_and(|class| class.eq_ignore_ascii_case("display"))
                && inf_supports(inf, ids)
        })
        .and_then(|(path, inf)| Some((path, inf_version(&inf)?)))
}

/// Whether the opened package has a driver for each of these cards.
pub(crate) fn check_cards(vendor: Vendor, cards: &[Device]) -> Result<(), String> {
    let folder = display_folder(&opened(), vendor);
    match cards
        .iter()
        .find(|card| driver_for(&folder, &card.ids).is_none())
    {
        Some(card) => Err(format!("{}: not in this package", card.name)),
        None => Ok(()),
    }
}

/// Leaves out of NVIDIA's package the folders not picked: its installer takes
/// what it finds.
fn trim_nvidia(root: &Path, picked: &Picked) -> Result<(), String> {
    // Its first page needs these texts even without the app.
    let license = |name: &str| {
        name.starts_with("FunctionalConsent_") || ["Unified_EULA", "PrivacyPolicy"].contains(&name)
    };
    let out = aside(root);
    bring_back(&out, root)?;
    for entry in entries(root)? {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !entry.path().is_dir() || picked.keeps_nvidia(&name) {
            continue;
        }
        if name.eq_ignore_ascii_case("NvApp") {
            for part in entries(&entry.path())? {
                if !license(&part.file_name().to_string_lossy()) {
                    move_to(&part.path(), &out.join("NvApp"))?;
                }
            }
        } else {
            move_to(&entry.path(), &out)?;
        }
    }
    Ok(())
}

/// Puts what was left out the time before in its place again.
fn bring_back(out: &Path, root: &Path) -> Result<(), String> {
    if !out.exists() {
        return Ok(());
    }
    for entry in entries(out)? {
        let place = root.join(entry.file_name());
        if place.exists() {
            for part in entries(&entry.path())? {
                move_to(&part.path(), &place)?;
            }
        } else {
            move_to(&entry.path(), root)?;
        }
    }
    std::fs::remove_dir_all(out).map_err(|error| format!("{}: {error}", out.display()))
}

fn entries(folder: &Path) -> Result<Vec<std::fs::DirEntry>, String> {
    std::fs::read_dir(folder)
        .and_then(Iterator::collect)
        .map_err(|error| format!("{}: {error}", folder.display()))
}

fn move_to(path: &Path, folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder)
        .and_then(|()| std::fs::rename(path, folder.join(path.file_name().unwrap_or_default())))
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// A part of AMD's package.
struct Part {
    name: String,
    kind: String,
    /// Under "Packages".
    file: String,
    product: String,
}

/// Leaves out of AMD's lists the parts not picked; answers with the others.
fn trim_amd(root: &Path, picked: &Picked) -> Result<Vec<Part>, String> {
    let mut parts = Vec::new();
    for list in ["InstallManifest.json", "cccmanifest_64.json"] {
        // Setup reads the second one from either folder.
        for folder in ["Config", "Bin64"] {
            let file = root.join(folder).join(list);
            let whole = aside(root).join(folder);
            let Some(text) = read_text(&whole.join(list)).or_else(|| read_text(&file)) else {
                continue;
            };
            if !whole.join(list).exists() {
                move_to(&file, &whole)?;
            }
            let wrong = || format!("{}: unknown list", file.display());
            let text = text.trim_start_matches('\u{feff}');
            let mut json: serde_json::Value = serde_json::from_str(text).map_err(|_| wrong())?;
            let packages = json["Packages"]["Package"]
                .as_array_mut()
                .ok_or_else(wrong)?;
            packages.retain(|package| {
                let field = |name: &str| package["Info"][name].as_str().unwrap_or_default();
                let part = Part {
                    name: field("productName").into(),
                    kind: field("ptype").into(),
                    file: field("url").into(),
                    product: field("ProductGUID").into(),
                };
                let keep = picked.keeps_amd(&part.name, &part.kind);
                if keep {
                    parts.push(part);
                }
                keep
            });
            std::fs::write(&file, json.to_string())
                .map_err(|error| format!("{}: {error}", file.display()))?;
        }
    }
    if parts.is_empty() {
        return Err("AMD: no list of parts".into());
    }
    Ok(parts)
}

/// Runs a maker's installer to its end: its exit code. Not through pipes:
/// what it leaves running would keep them open.
fn run_setup(exe: &Path, args: &[&str]) -> Result<i32, String> {
    use std::process::Stdio;
    let mut child = std::process::Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("{}: {error}", exe.display()))?;
    let since = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            return Ok(status.code().unwrap_or(-1));
        }
        // Never ended by force: it may be halfway through the driver.
        if since.elapsed() > INSTALL {
            return Err(format!("{}: still running", exe.display()));
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Adds the drivers of a folder to Windows, and to the devices they are for.
/// Answers whether they need a restart.
fn add_drivers(folder: &Path) -> Result<bool, String> {
    let files = folder.join("*.inf").to_string_lossy().into_owned();
    let args = ["/add-driver", &files, "/subdirs", "/install"];
    match run_quietly(&system32("pnputil.exe"), None, &args, INSTALL)? {
        // 259: no device needs it.
        (0 | 259, ..) => Ok(false),
        (3010, ..) => Ok(true),
        (code, out, _) => Err(format!(
            "pnputil.exe: {code} {}",
            out.lines()
                .rfind(|line| !line.trim().is_empty())
                .unwrap_or_default()
                .trim()
        )),
    }
}

/// Puts a driver on the devices with the first of these hardware IDs, whatever
/// they use now. Answers whether it needs a restart.
#[cfg(windows)]
fn force_driver(inf: &Path, ids: &[String]) -> Result<bool, String> {
    use windows::Win32::Devices::DeviceAndDriverInstallation::{
        INSTALLFLAG_FORCE, UpdateDriverForPlugAndPlayDevicesW,
    };
    use windows::core::{BOOL, HSTRING};
    let id = HSTRING::from(ids.first().ok_or("no hardware id")?.as_str());
    let file = HSTRING::from(inf.as_os_str());
    let mut restart = BOOL::default();
    // SAFETY: both texts and the answer live until the call returns.
    unsafe {
        UpdateDriverForPlugAndPlayDevicesW(None, &id, &file, INSTALLFLAG_FORCE, Some(&mut restart))
    }
    .map_err(|error| format!("{}: {}", inf.display(), error.message()))?;
    Ok(restart.as_bool())
}

#[cfg(not(windows))]
fn force_driver(_: &Path, _: &[String]) -> Result<bool, String> {
    Err("Windows only".into())
}

/// Installs the parts picked from the opened package, on the card with these
/// hardware IDs. Answers with the parts that did not go on.
pub(crate) fn install(
    vendor: Vendor,
    ids: &[String],
    picked: &Picked,
    clean: bool,
) -> Result<Vec<String>, String> {
    let root = opened();
    crate::drivers::check_signer(&root.join("setup.exe"), vendor)?;
    let (inf, version) =
        driver_for(&display_folder(&root, vendor), ids).ok_or("not for this graphics card")?;
    let mut missed = Vec::new();
    let mut restart = false;
    // Already in use, it can't tell whether the installer worked.
    let before = in_use(&devices(), ids, &version);
    let mut said = String::new();
    if vendor == Vendor::Amd {
        let parts = trim_amd(&root, picked)?;
        if clean {
            remove_amd_programs(&AMD_PROGRAMS);
        }
        let telemetry = || amd_programs(&crate::installed::every_entry(), &[AMD_TELEMETRY]);
        let had_telemetry = !telemetry().is_empty();
        for part in parts.iter().filter(|part| part.kind == "DRIVER") {
            let file = root.join("Packages").join(&part.file);
            let added = add_drivers(file.parent().unwrap_or(&root));
            match added {
                Ok(again) => restart |= again,
                Err(error) if part.name == "AMD Display Driver" => return Err(error),
                Err(error) => missed.push(format!("{} ({error})", part.name)),
            }
        }
        // Windows keeps the driver it has when that one is newer, or the same:
        // the version chosen goes on all the same, as from Device Manager.
        if before || !in_use(&devices(), ids, &version) {
            restart |= force_driver(&inf, ids)?;
        }
        if picked.has(DriverChoice::MakerApp) {
            // The driver is on already: only the program can be missing.
            if let Err(error) = run_setup(&root.join("Setup.exe"), &["-INSTALL"]) {
                missed.push(format!("AMD Software ({error})"));
            }
            for part in parts.iter().filter(|part| part.kind == "MSI") {
                // One program can be in two lists.
                if !installed(&part.product) && !missed.contains(&part.name) {
                    missed.push(part.name.clone());
                }
            }
        }
        // Its installer may have put it on all the same.
        if !picked.telemetry(vendor) && !had_telemetry {
            remove_amd_programs(&[AMD_TELEMETRY]);
            for task in AMD_TELEMETRY_TASKS {
                let args = ["/delete", "/tn", task, "/f"];
                let within = Duration::from_secs(30);
                let _ = run_quietly(&system32("schtasks.exe"), None, &args, within);
            }
        }
    } else {
        trim_nvidia(&root, picked)?;
        let telemetry = format!("-enableTelemetry:{}", picked.telemetry(vendor));
        let mut args = vec!["-s", "-noreboot", "-noeula", "-nofinish", &telemetry];
        if clean {
            args.push("-clean");
        }
        let code = run_setup(&root.join("setup.exe"), &args)?;
        said = format!(" (setup.exe: {code})");
        if before && code != 0 {
            return Err(format!("setup.exe: {code}"));
        }
    }
    let since = Instant::now();
    while !in_use(&devices(), ids, &version) {
        if since.elapsed() > START {
            // Windows said it needs the restart to start it.
            if restart {
                break;
            }
            return Err(format!("{version}: Windows does not use it{said}"));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    if vendor == Vendor::Nvidia {
        missed.extend(nvidia_missed(picked, &crate::installed::every_entry()));
    }
    crate::drivers::note_installed(vendor, &version);
    // The ones from before are the old driver's.
    undo_settings();
    missed.extend(change_settings(vendor, picked));
    Ok(missed)
}

/// The parts picked that NVIDIA's installer did not put on. It calls each
/// one after a code of its own: "{B2FE1952-…}_HDAudio.Driver".
fn nvidia_missed(picked: &Picked, apps: &[crate::installed::InstalledApp]) -> Vec<String> {
    let there = |choice: DriverChoice| {
        let part = match choice {
            DriverChoice::LaptopPower => "}_NVPCF",
            DriverChoice::HdmiAudio => "}_HDAudio.Driver",
            DriverChoice::UsbC => "}_USBC",
            DriverChoice::MakerApp => "}_Display.NvApp",
            DriverChoice::PhysX => {
                return apps.iter().any(|app| app.name.contains("PhysX"));
            }
            _ => return true,
        };
        apps.iter().any(|app| app.arp_id.ends_with(part))
    };
    (DriverChoice::of(Vendor::Nvidia).iter())
        .filter(|choice| picked.has(**choice) && !there(**choice))
        .map(|choice| key(*choice))
        .collect()
}

/// A choice by its key: the window knows its name.
fn key(choice: DriverChoice) -> String {
    let key = serde_json::to_value(choice).unwrap_or_default();
    key.as_str().unwrap_or_default().to_string()
}

/// Whether the card uses this version.
pub(crate) fn in_use(devices: &[Device], ids: &[String], version: &str) -> bool {
    devices.iter().any(|device| {
        ids.first().is_some_and(|id| device.ids.contains(id))
            && !device.basic()
            && device.version == version
    })
}

fn installed(product: &str) -> bool {
    let key = format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{product}");
    crate::installed::machine_text(&key, "DisplayName").is_some()
}

/// The product codes of AMD's own programs with these names.
fn amd_programs(apps: &[crate::installed::InstalledApp], names: &[&str]) -> Vec<String> {
    apps.iter()
        .filter(|app| {
            names.contains(&app.name.as_str())
                && (app.publisher.as_deref())
                    .is_some_and(|maker| maker.starts_with("Advanced Micro Devices"))
        })
        .filter_map(|app| app.arp_id.strip_prefix(r"ARP\Machine\X64\"))
        .filter(|code| code.starts_with('{') && code.ends_with('}'))
        .map(str::to_string)
        .collect()
}

/// Those of the driver from before go in normal Windows: Windows Installer
/// doesn't work in safe mode.
fn remove_amd_programs(names: &[&str]) {
    for code in amd_programs(&crate::installed::every_entry(), names) {
        let args = ["/x", &code, "/qn", "/norestart"];
        let _ = run_quietly(&system32("msiexec.exe"), None, &args, INSTALL);
    }
}

/// What a value was before a choice changed it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Saved {
    key: String,
    name: String,
    /// Its type and content, as `reg.exe` writes them; `None`: not there.
    before: Option<(String, String)>,
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    values: Vec<Saved>,
    /// NVIDIA's photo tool was turned off.
    ansel_off: bool,
}

fn settings_file() -> PathBuf {
    folder().join("settings.json")
}

/// Whether a choice changed the driver's settings; needs no administrator.
pub fn settings_changed() -> bool {
    settings_file().exists()
}

/// The registry values a choice sets: key, name, type and content.
fn values(
    choice: DriverChoice,
    vendor: Vendor,
    devices: &[Device],
) -> Vec<(String, &'static str, &'static str, &'static str)> {
    let sound = match vendor {
        Vendor::Amd => r"hdaudio\func_01&ven_1002",
        _ => r"hdaudio\func_01&ven_10de",
    };
    let keys = |of: &dyn Fn(&Device) -> bool, under: &str| -> Vec<String> {
        devices
            .iter()
            .filter(|device| !device.key.is_empty() && !device.basic() && of(device))
            .map(|device| format!(r"{CLASSES}\{}{under}", device.key))
            .collect()
    };
    let card = |device: &Device| device.display && device.vendor() == Some(vendor);
    let monitor = |device: &Device| device.ids.iter().any(|id| id.starts_with(sound));
    let set = |keys: Vec<String>, name, kind, content| {
        keys.into_iter()
            .map(|key| (key, name, kind, content))
            .collect::<Vec<_>>()
    };
    match choice {
        DriverChoice::NoHdcp => set(keys(&card, ""), "RMHdcpKeyglobZero", "REG_DWORD", "1"),
        DriverChoice::NoUlps => set(keys(&card, ""), "EnableUlps", "REG_DWORD", "0"),
        DriverChoice::AudioAwake => ["ConservationIdleTime", "PerformanceIdleTime"]
            .into_iter()
            .flat_map(|name| {
                let keys = keys(&monitor, r"\PowerSettings");
                set(keys, name, "REG_BINARY", "00000000")
            })
            .collect(),
        _ => Vec::new(),
    }
}

fn reg(args: &[&str]) -> Option<String> {
    let within = Duration::from_secs(30);
    match run_quietly(&system32("reg.exe"), None, args, within) {
        Ok((0, out, _)) => Some(out),
        _ => None,
    }
}

/// The type and content of a value in what `reg query` writes.
fn value_in(out: &str, name: &str) -> Option<(String, String)> {
    out.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        let named = words.next()?.eq_ignore_ascii_case(name);
        let kind = words.next().filter(|kind| kind.starts_with("REG_"))?;
        named.then(|| (kind.to_string(), words.collect::<Vec<_>>().join(" ")))
    })
}

/// Changes the settings picked, each remembered first; answers with those
/// that Windows refused.
fn change_settings(vendor: Vendor, picked: &Picked) -> Vec<String> {
    let devices = devices();
    let mut missed = Vec::new();
    let mut settings = Settings::default();
    for choice in DriverChoice::of(vendor) {
        if !picked.has(*choice) || !choice.is_setting() {
            continue;
        }
        let values = values(*choice, vendor, &devices);
        // No device to set it on: it did not happen.
        let mut changed = !values.is_empty();
        if *choice == DriverChoice::NoAnsel {
            settings.ansel_off = true;
            changed = save_settings(&settings) && ansel("off");
        }
        for (key, name, kind, content) in values {
            settings.values.push(Saved {
                before: reg(&["query", &key, "/v", name]).and_then(|out| value_in(&out, name)),
                key: key.clone(),
                name: name.into(),
            });
            changed &= save_settings(&settings)
                && reg(&["add", &key, "/v", name, "/t", kind, "/d", content, "/f"]).is_some();
        }
        if !changed {
            missed.push(key(*choice));
        }
    }
    missed
}

fn save_settings(settings: &Settings) -> bool {
    serde_json::to_string(settings).is_ok_and(|text| std::fs::write(settings_file(), text).is_ok())
}

/// Puts the driver's settings back as they were. Those of a card or driver
/// that is gone went with it.
pub fn undo_settings() {
    let read = std::fs::read_to_string(settings_file()).ok();
    let Some(settings) = read.and_then(|text| serde_json::from_str::<Settings>(&text).ok()) else {
        return;
    };
    if settings.ansel_off {
        ansel("on");
    }
    for Saved { key, name, before } in &settings.values {
        if reg(&["query", key]).is_none() {
            continue;
        }
        match before {
            Some((kind, content)) => {
                reg(&["add", key, "/v", name, "/t", kind, "/d", content, "/f"])
            }
            None => reg(&["delete", key, "/v", name, "/f"]),
        };
    }
    let _ = std::fs::remove_file(settings_file());
}

/// Turns NVIDIA's photo tool on or off with the driver's own program.
fn ansel(what: &str) -> bool {
    let store = system32(r"DriverStore\FileRepository");
    let program = std::fs::read_dir(store)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|folder| folder.file_name().to_string_lossy().starts_with("nv"))
        .map(|folder| folder.path().join(r"NvCamera\NvCameraEnable.exe"))
        .filter_map(|file| Some((std::fs::metadata(&file).ok()?.modified().ok()?, file)))
        .max();
    let within = Duration::from_secs(60);
    program.is_some_and(|(_, file)| {
        crate::drivers::check_signer(&file, Vendor::Nvidia).is_ok()
            && matches!(run_quietly(&file, None, &[what], within), Ok((0, ..)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("afla-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn picked(choices: &[DriverChoice]) -> Picked {
        let mut picked = Picked::default();
        for choice in choices {
            picked.set(*choice, true);
        }
        picked
    }

    #[test]
    fn nvidias_telemetry_goes_but_its_license_stays() {
        let root = folder("trim-nvidia");
        for part in [
            "Display.Driver",
            "NVI2",
            "NVPCF",
            "NvTelemetry",
            r"NvApp\Unified_EULA",
            r"NvApp\www",
        ] {
            std::fs::create_dir_all(root.join(part)).unwrap();
        }
        for file in [
            "setup.exe",
            "setup.cfg",
            r"NvApp\NvApp.nvi",
            r"NvApp\FunctionalConsent_it-IT.txt",
        ] {
            std::fs::write(root.join(file), "x").unwrap();
        }
        trim_nvidia(&root, &picked(&[DriverChoice::LaptopPower])).unwrap();
        for (path, there) in [
            ("setup.exe", true),
            ("setup.cfg", true),
            ("Display.Driver", true),
            ("NVPCF", true),
            ("NvTelemetry", false),
            (r"NvApp\Unified_EULA", true),
            (r"NvApp\FunctionalConsent_it-IT.txt", true),
            (r"NvApp\NvApp.nvi", false),
            (r"NvApp\www", false),
        ] {
            assert_eq!(root.join(path).exists(), there, "{path}");
        }
        // Tried again with more: nothing was lost.
        trim_nvidia(&root, &picked(&[DriverChoice::MakerApp])).unwrap();
        for path in ["NvTelemetry", r"NvApp\NvApp.nvi", r"NvApp\Unified_EULA"] {
            assert!(root.join(path).exists(), "{path}");
        }
        assert!(!root.join("NVPCF").exists());
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(aside(&root)).unwrap();
    }

    #[test]
    fn amds_lists_keep_only_what_was_picked() {
        let root = folder("trim-amd");
        std::fs::create_dir_all(root.join("Config")).unwrap();
        let one = |name: &str, kind: &str| {
            format!(r#"{{"Info":{{"productName":"{name}","ptype":"{kind}","url":"a\\b.inf"}}}}"#)
        };
        let list = [
            one("AMD Display Driver", "DRIVER"),
            one("AMD ACP BUS2", "DRIVER"),
            one("AMD User Experience Program Installer", "MSI"),
            one("AMD Settings", "MSI"),
        ]
        .join(",");
        let file = root.join(r"Config\InstallManifest.json");
        std::fs::write(
            &file,
            format!(r#"{{"BuildInfo":1,"Packages":{{"Package":[{list}]}}}}"#),
        )
        .unwrap();
        let parts = trim_amd(&root, &picked(&[DriverChoice::MakerApp])).unwrap();
        let names: Vec<_> = parts.iter().map(|part| part.name.as_str()).collect();
        assert_eq!(names, ["AMD Display Driver", "AMD Settings"]);
        let left = std::fs::read_to_string(&file).unwrap();
        assert!(left.contains("BuildInfo") && !left.contains("Experience"));
        // Tried again with more: the whole list is still there.
        let parts = trim_amd(&root, &picked(&[DriverChoice::Telemetry])).unwrap();
        assert_eq!(parts.len(), 3);
        std::fs::remove_dir_all(&root).unwrap();
        std::fs::remove_dir_all(aside(&root)).unwrap();
    }

    #[test]
    fn a_package_for_another_card_is_found_out() {
        let root = folder("inf");
        let inf = "[Version]\r\nClass = Display\r\nDriverVer = 11/28/2026, 1.2\r\n\
            [M]\r\n%A% = S, PCI\\VEN_10DE&DEV_1\r\n";
        // NVIDIA's are plain text, some makers' are UTF-16.
        let wide: Vec<u8> = std::iter::once(0xFEFF)
            .chain(inf.encode_utf16())
            .flat_map(u16::to_le_bytes)
            .collect();
        for bytes in [inf.as_bytes(), &wide] {
            std::fs::write(root.join("a.inf"), bytes).unwrap();
            let version =
                |id: &str| driver_for(&root, &[id.to_string()]).map(|(_, version)| version);
            assert_eq!(version(r"pci\ven_10de&dev_1").as_deref(), Some("1.2"));
            assert_eq!(version(r"pci\ven_10de&dev_2"), None);
        }
        std::fs::write(root.join("a.inf"), inf.replace("Display", "Extension")).unwrap();
        assert_eq!(driver_for(&root, &[r"pci\ven_10de&dev_1".into()]), None);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_part_nvidia_left_out_is_told() {
        let app = |id: &str| crate::installed::InstalledApp {
            arp_id: format!(r"ARP\Machine\X64\{{B2FE1952-0186-46C3-BAEC-A80AA35AC5B8}}_{id}"),
            ..Default::default()
        };
        let apps = [app("Display.Driver"), app("NVPCF")];
        let picked = picked(&[DriverChoice::LaptopPower, DriverChoice::HdmiAudio]);
        assert_eq!(nvidia_missed(&picked, &apps), ["hdmi_audio"]);
    }

    fn device(id: &str, key: &str, display: bool) -> Device {
        Device {
            display,
            provider: "Maker".into(),
            version: "1.2".into(),
            ids: vec![id.into()],
            key: key.into(),
            ..Device::default()
        }
    }

    #[test]
    fn only_the_version_in_use_counts_as_installed() {
        let id = |id: &str| vec![id.to_string()];
        const CARD: &str = r"pci\ven_10de&dev_1";
        let mut card = device(CARD, "", true);
        assert!(in_use(&[card.clone()], &id(CARD), "1.2"));
        assert!(!in_use(&[card.clone()], &id(CARD), "1.3"));
        assert!(!in_use(&[card.clone()], &id(r"pci\ven_10de&dev_2"), "1.2"));
        assert!(!in_use(&[card.clone()], &[], "1.2"));
        card.provider = "Microsoft".into();
        assert!(!in_use(&[card], &id(CARD), "1.2"));
    }

    #[test]
    fn settings_go_only_on_the_makers_own_devices() {
        let devices = [
            device(r"pci\ven_10de&dev_1", r"{d}\0001", true),
            device(r"pci\ven_1002&dev_1", r"{d}\0000", true),
            device(r"hdaudio\func_01&ven_10de&dev_1", r"{m}\0003", false),
            device(r"hdaudio\func_01&ven_10ec&dev_1", r"{m}\0004", false),
        ];
        let keys = |choice, vendor| -> Vec<String> {
            let values = values(choice, vendor, &devices);
            values.into_iter().map(|value| value.0).collect()
        };
        let of = |rest: &str| format!(r"{CLASSES}\{rest}");
        assert_eq!(
            keys(DriverChoice::NoHdcp, Vendor::Nvidia),
            [of(r"{d}\0001")]
        );
        assert_eq!(keys(DriverChoice::NoUlps, Vendor::Amd), [of(r"{d}\0000")]);
        let sound = of(r"{m}\0003\PowerSettings");
        assert_eq!(
            keys(DriverChoice::AudioAwake, Vendor::Nvidia),
            [sound.clone(), sound]
        );
    }

    #[test]
    fn a_value_is_read_whatever_its_type() {
        let out = "\r\nHKEY_LOCAL_MACHINE\\X\r\n    EnableUlps    REG_DWORD    0x1\r\n    Idle    REG_BINARY    0A000000\r\n";
        let pair = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(value_in(out, "enableulps"), pair("REG_DWORD", "0x1"));
        assert_eq!(value_in(out, "Idle"), pair("REG_BINARY", "0A000000"));
        assert_eq!(value_in(out, "Other"), None);
    }

    #[test]
    fn only_amds_own_programs_are_removed() {
        let app = |name: &str, maker: &str, id: &str| crate::installed::InstalledApp {
            name: name.into(),
            publisher: Some(maker.into()),
            arp_id: format!(r"ARP\Machine\X64\{id}"),
            ..Default::default()
        };
        let amd = "Advanced Micro Devices, Inc.";
        let apps = [
            app("AMD Settings", amd, "{1}"),
            app("AMD Settings", "Someone", "{2}"),
            app("AMD Chipset Software", amd, "{3}"),
            app("AMD DVR64", amd, "name"),
        ];
        assert_eq!(amd_programs(&apps, &AMD_PROGRAMS), ["{1}"]);
        assert!(amd_programs(&apps, &[AMD_TELEMETRY]).is_empty());
    }

    /// Reads the two packages opened by hand and leaves in them only the
    /// driver; installs nothing. AFLA_DEV_PACKAGES: the folder with "nv" and
    /// "amd".
    #[test]
    #[ignore]
    fn reads_the_makers_packages() {
        let root = PathBuf::from(std::env::var("AFLA_DEV_PACKAGES").unwrap());
        let nvidia = display_folder(&root.join(r"nv\full"), Vendor::Nvidia);
        let card = devices()
            .into_iter()
            .find(|device| device.display && device.vendor() == Some(Vendor::Nvidia));
        let since = Instant::now();
        println!("{:?}", driver_for(&nvidia, &card.unwrap().ids));
        let amd = display_folder(&root.join(r"amd\full"), Vendor::Amd);
        for id in [r"pci\ven_1002&dev_744c&rev_c8", r"pci\ven_1002&dev_1681"] {
            println!("{id} {:?}", driver_for(&amd, &[id.to_string()]));
        }
        println!("{:?}", since.elapsed());
        let names = |root: &Path| -> Vec<_> {
            let all = entries(root).unwrap().into_iter();
            all.map(|entry| entry.file_name()).collect()
        };
        for choices in [&[][..], &[DriverChoice::MakerApp]] {
            let picked = picked(choices);
            trim_nvidia(&root.join(r"nv\full"), &picked).unwrap();
            println!("NVIDIA {choices:?}: {:?}", names(&root.join(r"nv\full")));
            println!("  NvApp: {:?}", names(&root.join(r"nv\full\NvApp")));
            for part in trim_amd(&root.join(r"amd\full"), &picked).unwrap() {
                let there = root.join(r"amd\full\Packages").join(&part.file).exists();
                println!("AMD {choices:?}: {} {} {there}", part.kind, part.name);
            }
        }
    }
}
