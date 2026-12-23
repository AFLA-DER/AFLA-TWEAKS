//! Reads and installs drivers (PRD §6.2): Windows Update for every device,
//! NVIDIA's and AMD's own packages for their cards. Reading needs no administrator;
//! installing does, so it runs in the resident, which searches again by
//! itself: the window only says which update, never an address or a file.

use std::path::{Path, PathBuf};
use std::time::Duration;

use afla_core::drivers::{
    AMD_PAGE, Device, Entry, InstallReport, Latest, Update, UpdateRef, Vendor, amd_latest, entries,
    nvidia_address, product,
};

use crate::cleanup::run_quietly;

/// NVIDIA's lists of series (2) and products (3), and its search.
const LISTS: &str = "https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=";
const LOOKUP: &str = "https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup";
/// Windows 11, 64 bit, in NVIDIA's lists.
const WINDOWS_11: u32 = 135;
/// The names on the makers' certificates.
const NVIDIA: &str = "NVIDIA Corporation";
const AMD: &str = "Advanced Micro Devices";
/// AMD's servers never answer without a browser's name, nor give the file
/// to who doesn't come from AMD's site.
const AMD_ASKS: [&str; 4] = [
    "--user-agent",
    "Mozilla/5.0",
    "--referer",
    "https://www.amd.com/",
];
/// The driver NVIDIA gives is about 1 GB: slow lines need time.
const DOWNLOAD: Duration = Duration::from_secs(90 * 60);

/// The connected devices with their drivers, the graphics cards first; the
/// same driver on several parts of one device counts once.
pub fn devices() -> Vec<Device> {
    let mut devices = crate::devices::with_drivers();
    devices.sort_by(|a, b| {
        (!a.display, &a.class, &a.name, &a.version)
            .cmp(&(!b.display, &b.class, &b.name, &b.version))
    });
    devices.dedup_by(|b, a| {
        let same = a.name == b.name && a.version == b.version;
        if same {
            a.ids.append(&mut b.ids);
        }
        same
    });
    devices
}

pub(crate) fn system32(program: &str) -> PathBuf {
    crate::processes::windows_dir()
        .join("System32")
        .join(program)
}

/// Who signed the driver of a graphics card, from Windows' driver store.
pub fn signer(inf: &str) -> Option<String> {
    let args = ["/enum-drivers", "/class", "Display", "/format", "xml"];
    let within = Duration::from_secs(20);
    let (_, xml, _) = run_quietly(&system32("pnputil.exe"), None, &args, within).ok()?;
    signer_in(&xml, inf)
}

fn signer_in(xml: &str, inf: &str) -> Option<String> {
    let driver = xml
        .split("<Driver ")
        .find(|part| part.starts_with(&format!("DriverName=\"{inf}\"")))?;
    let start = driver.find("<SignerName>")? + "<SignerName>".len();
    let end = driver[start..].find("</SignerName>")? + start;
    Some(driver[start..end].to_string())
}

/// A page of the makers' servers as text; `more`: options for that server.
fn read(url: &str, more: &[&str]) -> Result<String, String> {
    let mut args = vec!["--silent", "--show-error", "--fail", "--max-time", "20"];
    args.extend(more);
    args.push(url);
    let within = Duration::from_secs(25);
    let (code, text, error) = run_quietly(&system32("curl.exe"), None, &args, within)?;
    if code == 0 {
        Ok(text)
    } else {
        Err(error.trim().to_string())
    }
}

/// NVIDIA's latest driver for a card; `None`: its name is not in NVIDIA's
/// lists, or is there more than once.
pub fn nvidia_latest(card: &str) -> Result<Option<Latest>, String> {
    let list = |kind: u32| read(&format!("{LISTS}{kind}"), &[]).map(|xml| entries(&xml));
    let (products, series) = (list(3)?, list(2)?);
    let Some(Entry { parent, value, .. }) = product(&products, &series, card, laptop()) else {
        return Ok(None);
    };
    let question = format!(
        "{LOOKUP}&psfid={parent}&pfid={value}&osID={WINDOWS_11}&languageCode=1033&beta=0&isWHQL=1\
         &dltype=-1&dch=1&upCRD=0&sort1=0&numberOfResults=1"
    );
    Ok(latest_in(&read(&question, &[])?))
}

/// The maker's latest driver for a card; `None`: the maker doesn't list it.
pub fn latest(vendor: Vendor, card: &str) -> Result<Option<Latest>, String> {
    match vendor {
        Vendor::Nvidia => nvidia_latest(card),
        Vendor::Amd => read(AMD_PAGE, &AMD_ASKS).map(|page| amd_latest(&page)),
        Vendor::Intel => Ok(None),
    }
}

/// The version of AMD's program that came with the driver in use, like
/// "26.12.1": Windows only knows the driver's own number.
pub fn adrenalin_version() -> Option<String> {
    const DISPLAY: &str =
        r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    (0..10).find_map(|at| {
        crate::installed::machine_text(&format!(r"{DISPLAY}\{at:04}"), "RadeonSoftwareVersion")
            .filter(|version| version.starts_with(|c: char| c.is_ascii_digit()))
    })
}

fn latest_in(answer: &str) -> Option<Latest> {
    let answer: serde_json::Value = serde_json::from_str(answer).ok()?;
    let info = &answer["IDS"][0]["downloadInfo"];
    let text = |key: &str| info[key].as_str().map(str::to_string);
    let version = text("Version")?;
    let latest = Latest {
        page: text("DetailsURL").filter(|url| nvidia_address(url))?,
        download: text("DownloadURL").filter(|url| nvidia_address(url))?,
        size: text("DownloadURLFileSize").unwrap_or_default(),
        version,
    };
    let numeric = |c: char| c.is_ascii_digit() || c == '.';
    latest.version.chars().all(numeric).then_some(latest)
}

/// Whether this PC has a battery.
fn laptop() -> bool {
    #[cfg(windows)]
    {
        use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
        const NO_BATTERY: u8 = 128;
        let mut status = SYSTEM_POWER_STATUS::default();
        // SAFETY: the status lives until the call returns.
        unsafe { GetSystemPowerStatus(&mut status) }.is_ok() && status.BatteryFlag & NO_BATTERY == 0
    }
    #[cfg(not(windows))]
    false
}

/// Where the resident keeps the maker's package: only administrators write
/// there, everyone reads, so the window can show how much arrived.
fn package(vendor: Vendor) -> PathBuf {
    let name = match vendor {
        Vendor::Amd => "amd.exe",
        _ => "nvidia.exe",
    };
    crate::recovery::kit_dir().join("Driver").join(name)
}

/// How many bytes of the package arrived.
pub fn arrived(vendor: Vendor) -> u64 {
    std::fs::metadata(package(vendor)).map_or(0, |file| file.len())
}

/// Downloads the maker's latest driver in the protected folder and checks
/// that the maker signed it. Nothing stays when it fails.
pub(crate) fn get_package(vendor: Vendor) -> Result<(), String> {
    let name = vendor.name();
    let card = devices()
        .into_iter()
        .find(|device| device.vendor() == Some(vendor) && device.display)
        .ok_or_else(|| format!("no {name} card"))?;
    let latest = latest(vendor, &card.name)?.ok_or_else(|| format!("not in {name}'s list"))?;
    let file = package(vendor);
    let folder = file.parent().ok_or("no folder")?;
    crate::recovery::secure_folder(&crate::recovery::kit_dir())?;
    crate::recovery::secure_folder(folder)?;
    let _ = std::fs::remove_file(&file);
    let more: &[&str] = if vendor == Vendor::Amd {
        &AMD_ASKS
    } else {
        &[]
    };
    let done = download(&latest.download, &file, more).and_then(|()| check_package(vendor));
    if done.is_err() {
        discard_package(vendor);
    }
    done
}

/// A file from the Internet, only encrypted; `more`: options for that server.
pub(crate) fn download(url: &str, to: &Path, more: &[&str]) -> Result<(), String> {
    let path = to.to_string_lossy();
    let mut args = vec![
        "--silent",
        "--show-error",
        "--fail",
        "--proto",
        "=https",
        "--output",
        &path,
    ];
    args.extend(more);
    args.push(url);
    let (code, _, error) = run_quietly(&system32("curl.exe"), None, &args, DOWNLOAD)?;
    if code == 0 {
        Ok(())
    } else {
        Err(error.trim().to_string())
    }
}

/// Whether the package is there and its maker signed it.
pub(crate) fn check_package(vendor: Vendor) -> Result<(), String> {
    let signer = match vendor {
        Vendor::Amd => AMD,
        _ => NVIDIA,
    };
    crate::signature::signed_by(&package(vendor), signer)
        .then_some(())
        .ok_or_else(|| format!("the file is not signed by {}", vendor.name()))
}

/// Checks the package once more and opens its installer; ends with it.
pub(crate) fn run_package(vendor: Vendor) -> Result<(), String> {
    check_package(vendor)?;
    std::process::Command::new(package(vendor))
        .status()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

pub(crate) fn discard_package(vendor: Vendor) {
    let file = package(vendor);
    let _ = std::fs::remove_file(&file);
    if let Some(folder) = file.parent() {
        let _ = std::fs::remove_dir(folder);
    }
}

/// Downloads the maker's latest driver, checks it and opens its installer: its
/// window asks for the license and the options. Ends when the installer does.
/// `step` tells what it is doing.
pub fn maker_install(vendor: Vendor, step: impl Fn(&'static str)) -> Result<(), String> {
    step("driver_download");
    get_package(vendor)?;
    step("driver_installer");
    let ended = run_package(vendor);
    discard_package(vendor);
    ended
}

#[cfg(windows)]
mod imp {
    use super::{InstallReport, Update, UpdateRef};
    use afla_core::drivers::UpdateKind;
    use windows::Win32::Foundation::DECIMAL;
    use windows::Win32::System::Com::{
        CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
    };
    use windows::Win32::System::UpdateAgent::{
        IUpdate, IUpdateCollection, IUpdateSession, IWindowsDriverUpdate, UpdateCollection,
        UpdateSession, orcSucceeded, orcSucceededWithErrors,
    };
    use windows::core::{BSTR, Interface, Result};

    /// Days from 30 December 1899, where Windows' dates start, to 1970.
    const OLE_EPOCH: i64 = 25_569;

    fn session() -> Result<IUpdateSession> {
        // SAFETY: plain COM calls; a thread already in another mode is fine.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let session: IUpdateSession = CoCreateInstance(&UpdateSession, None, CLSCTX_ALL)?;
            session.SetClientApplicationID(&BSTR::from("AFLA TWEAKS"))?;
            Ok(session)
        }
    }

    fn found(session: &IUpdateSession, criteria: &str) -> Result<IUpdateCollection> {
        // SAFETY: plain COM calls.
        unsafe {
            session
                .CreateUpdateSearcher()?
                .Search(&BSTR::from(criteria))?
                .Updates()
        }
    }

    fn each(updates: &IUpdateCollection) -> Result<Vec<IUpdate>> {
        // SAFETY: plain COM calls, within the count.
        unsafe {
            (0..updates.Count()?)
                .map(|at| updates.get_Item(at))
                .collect()
        }
    }

    /// A size: Windows gives it as a whole decimal number.
    fn whole(number: DECIMAL) -> u64 {
        // SAFETY: both forms of the union are the same 64 bits.
        unsafe { number.Anonymous2.Lo64 }
    }

    /// `None`: not a driver.
    fn read(update: &IUpdate) -> Option<Update> {
        // SAFETY: plain COM calls.
        unsafe {
            let driver: IWindowsDriverUpdate = update.cast().ok()?;
            let identity = update.Identity().ok()?;
            Some(Update {
                id: identity.UpdateID().ok()?.to_string(),
                revision: identity.RevisionNumber().ok()?,
                title: update.Title().ok()?.to_string(),
                model: driver.DriverModel().unwrap_or_default().to_string(),
                maker: driver.DriverManufacturer().unwrap_or_default().to_string(),
                hardware_id: driver.DriverHardwareID().unwrap_or_default().to_string(),
                kind: UpdateKind::from_class(&driver.DriverClass().ok()?.to_string()),
                date: driver.DriverVerDate().unwrap_or_default() as i64 - OLE_EPOCH,
                bytes: update.MaxDownloadSize().map_or(0, whole),
            })
        }
    }

    pub fn search() -> Result<Vec<Update>> {
        let updates = found(&session()?, "IsInstalled=0 and Type='Driver'")?;
        Ok(each(&updates)?.iter().filter_map(read).collect())
    }

    pub fn install(wanted: &[UpdateRef]) -> Result<InstallReport> {
        let session = session()?;
        let mut report = InstallReport::default();
        // SAFETY: plain COM calls.
        unsafe {
            let chosen: IUpdateCollection = CoCreateInstance(&UpdateCollection, None, CLSCTX_ALL)?;
            let mut titles = Vec::new();
            for one in wanted {
                // Searched again here: only a driver that is offered now and
                // is not firmware goes on, whatever was asked.
                let criteria = format!("UpdateID='{}' and RevisionNumber={}", one.id, one.revision);
                for update in each(&found(&session, &criteria)?)? {
                    let Some(read) = read(&update) else {
                        continue;
                    };
                    if read.kind == UpdateKind::Firmware || update.IsInstalled()?.as_bool() {
                        continue;
                    }
                    if !update.EulaAccepted()?.as_bool() {
                        report.failed.push(format!("{}: license", read.title));
                        continue;
                    }
                    chosen.Add(&update)?;
                    titles.push(read.title);
                }
            }
            if titles.is_empty() {
                return Ok(report);
            }
            let downloader = session.CreateUpdateDownloader()?;
            downloader.SetUpdates(&chosen)?;
            downloader.Download()?;
            let installer = session.CreateUpdateInstaller()?;
            installer.SetUpdates(&chosen)?;
            let result = installer.Install()?;
            report.reboot = result.RebootRequired()?.as_bool();
            for (at, title) in titles.into_iter().enumerate() {
                let one = result.GetUpdateResult(at as i32)?;
                let code = one.ResultCode()?;
                if code == orcSucceeded || code == orcSucceededWithErrors {
                    report.installed += 1;
                } else {
                    let error = one.HResult()?;
                    report.failed.push(format!("{title}: 0x{error:08X}"));
                }
            }
        }
        Ok(report)
    }
}

/// The drivers Windows Update has for this PC. It asks Microsoft's servers
/// and can take a minute.
pub fn search() -> Result<Vec<Update>, String> {
    #[cfg(windows)]
    return imp::search().map_err(|error| error.message());
    #[cfg(not(windows))]
    Err("Windows only".into())
}

/// Downloads and installs these updates: only drivers, never firmware.
pub fn install(wanted: &[UpdateRef]) -> Result<InstallReport, String> {
    if wanted.is_empty() || !wanted.iter().all(UpdateRef::valid) {
        return Err("unknown update".into());
    }
    #[cfg(windows)]
    return imp::install(wanted).map_err(|error| error.message());
    #[cfg(not(windows))]
    Err("Windows only".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_signer_of_a_driver_is_read() {
        let xml = r#"<PnpUtil><Driver DriverName="oem1.inf"><SignerName>One</SignerName></Driver>
            <Driver DriverName="oem15.inf"><SignerName>Two</SignerName></Driver></PnpUtil>"#;
        assert_eq!(signer_in(xml, "oem15.inf").as_deref(), Some("Two"));
        assert_eq!(signer_in(xml, "oem5.inf"), None);
    }

    #[test]
    fn an_answer_with_an_address_that_is_not_nvidias_is_refused() {
        let answer = |host: &str| {
            format!(
                r#"{{"Success":"1","IDS":[{{"downloadInfo":{{"Version":"621.47","DetailsURL":"https://www.nvidia.com/en-us/drivers/details/1/","DownloadURL":"https://{host}/621.47.exe","DownloadURLFileSize":"1.04 GB"}}}}]}}"#
            )
        };
        let latest = latest_in(&answer("us.download.nvidia.com")).unwrap();
        assert_eq!(
            (latest.version.as_str(), latest.size.as_str()),
            ("621.47", "1.04 GB")
        );
        assert_eq!(latest_in(&answer("nvidia.example")), None);
        assert_eq!(latest_in("{}"), None);
        assert_eq!(latest_in("<html>"), None);
    }

    #[test]
    fn a_made_up_update_is_refused() {
        let wanted = UpdateRef {
            id: "' or Type='Software".into(),
            revision: 1,
        };
        assert!(install(&[wanted]).is_err());
        assert!(install(&[]).is_err());
    }

    /// Only reads, but asks AMD's server.
    #[test]
    #[ignore]
    fn amds_page_has_its_latest_driver() {
        let latest = latest(Vendor::Amd, "any").unwrap().unwrap();
        println!("{latest:?}, in use {:?}", adrenalin_version());
    }

    /// Only reads, but asks NVIDIA's servers.
    #[test]
    #[ignore]
    fn reads_this_pcs_drivers() {
        let devices = devices();
        for device in &devices {
            println!(
                "{} | {} | {} | {}",
                device.class, device.name, device.provider, device.version
            );
        }
        for card in devices.iter().filter(|device| device.display) {
            println!(
                "{:?} basic {} signer {:?}",
                card.vendor(),
                card.basic(),
                signer(&card.inf)
            );
            if card.vendor() == Some(Vendor::Nvidia) {
                println!("{:?}", nvidia_latest(&card.name));
            }
        }
    }

    /// Only searches, but asks Microsoft's servers: up to a minute.
    #[test]
    #[ignore]
    fn searches_windows_update() {
        let updates = search().unwrap();
        for offer in afla_core::drivers::offers(&devices(), &updates) {
            println!("{offer:?}");
        }
    }
}
