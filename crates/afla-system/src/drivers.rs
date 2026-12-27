//! Reads and installs drivers (PRD §6.2): Windows Update for every device,
//! NVIDIA's and AMD's own packages for their cards. Reading needs no administrator;
//! installing does, so it runs in the resident, which searches again by
//! itself: the window only says which update, never an address or a file.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use afla_core::driver_choices::{Picked, Wish};
use afla_core::drivers::{
    AMD_PAGE, Device, Entry, InstallReport, Latest, Update, UpdateRef, Vendor, amd_card,
    amd_drivers, amd_earlier, amd_processor, amd_products, entries, nvidia_address, nvidia_version,
    product, release_day,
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
/// How many of NVIDIA's versions to offer, for each kind.
const VERSIONS: u32 = 5;
/// Among how many to look for the version in use: with more NVIDIA doesn't
/// answer.
const EARLIER: u32 = 30;
/// Room for the package, closed and opened, and for the driver.
const OVER_BYTES: u64 = 10_000_000_000;
/// `pnputil`: done, but for the restart.
const RESTART_NEEDED: i32 = 3010;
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

/// Windows' own list of the devices.
pub fn device_manager() -> PathBuf {
    system32("devmgmt.msc")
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
pub(crate) fn read(url: &str, more: &[&str]) -> Result<String, String> {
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

/// Adds the version in use, looked for among the `earlier` ones, when the
/// maker's latest are all others: the user can install it again.
fn with_the_one_in_use(
    found: &mut Vec<Latest>,
    here: Option<String>,
    earlier: impl FnOnce() -> Vec<Latest>,
) {
    let Some(here) = here else { return };
    if !found.is_empty() && found.iter().all(|one| one.version != here) {
        found.extend(earlier().into_iter().find(|one| one.version == here));
    }
}

/// NVIDIA's drivers for a card, the latest first, then those for creative
/// programs. None: its name is not in NVIDIA's lists, or is there more than
/// once. `all`: with the earlier ones too.
fn nvidia_drivers(card: &Device, all: bool) -> Result<Vec<Latest>, String> {
    let list = |kind: u32| read(&format!("{LISTS}{kind}"), &[]).map(|xml| entries(&xml));
    let (products, series) = (list(3)?, list(2)?);
    let Some(Entry { parent, value, .. }) = product(&products, &series, &card.name, laptop())
    else {
        return Ok(Vec::new());
    };
    let ask = |studio: bool, many: u32| {
        let kind = if studio {
            "beta=null&isWHQL=0&upCRD=1"
        } else {
            "beta=0&isWHQL=1&upCRD=0"
        };
        read(
            &format!(
                "{LOOKUP}&psfid={parent}&pfid={value}&osID={WINDOWS_11}&languageCode=1033\
                 &dltype=-1&dch=1&sort1=0&numberOfResults={many}&{kind}"
            ),
            &[],
        )
        .map(|answer| drivers_in(&answer, studio))
    };
    let many = if all { EARLIER } else { VERSIONS };
    let mut found = ask(false, many)?;
    // Only more choice: without an answer the others are enough.
    found.extend(ask(true, many).unwrap_or_default());
    with_the_one_in_use(&mut found, nvidia_version(&card.version), || {
        let mut earlier = ask(false, EARLIER).unwrap_or_default();
        earlier.extend(ask(true, EARLIER).unwrap_or_default());
        earlier
    });
    Ok(found)
}

/// AMD's drivers for a card, the suggested one first, from the card's own
/// page. A graphics card inside the processor goes by the processor. `all`:
/// with the earlier ones too.
fn amd_versions(card: &Device, all: bool) -> Result<Vec<Latest>, String> {
    let products = amd_products(&read(AMD_PAGE, &AMD_ASKS)?);
    let page = if card.integrated || card.basic() {
        amd_processor(&products, &processor()).filter(|_| card.integrated)
    } else {
        amd_card(&products, &card.name)
    };
    match page {
        Some(page) => {
            let mut found = amd_drivers(&read(&page.page, &AMD_ASKS)?, &page.page);
            let earlier = || {
                let address = amd_earlier(&page.page);
                read(&address, &AMD_ASKS).map(|text| amd_drivers(&text, &address))
            };
            if all {
                for one in earlier()? {
                    if found.iter().all(|known| known.version != one.version) {
                        found.push(one);
                    }
                }
            } else {
                with_the_one_in_use(&mut found, adrenalin_version(), || {
                    earlier().unwrap_or_default()
                });
            }
            Ok(found)
        }
        None => Ok(Vec::new()),
    }
}

/// The processor's name, as it gives it.
fn processor() -> String {
    const CPU: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    crate::installed::machine_text(CPU, "ProcessorNameString").unwrap_or_default()
}

/// The maker's drivers for this very card, the latest first; none: the maker
/// doesn't list it for Windows 11.
pub fn latest(card: &Device) -> Result<Vec<Latest>, String> {
    drivers_for(card, false)
}

/// The same, with the earlier ones too: it takes longer.
pub fn with_earlier(card: &Device) -> Result<Vec<Latest>, String> {
    drivers_for(card, true)
}

fn drivers_for(card: &Device, all: bool) -> Result<Vec<Latest>, String> {
    match card.vendor() {
        Some(Vendor::Nvidia) => nvidia_drivers(card, all),
        Some(Vendor::Amd) => amd_versions(card, all),
        _ => Ok(Vec::new()),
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

fn drivers_in(answer: &str, studio: bool) -> Vec<Latest> {
    let answer: serde_json::Value = serde_json::from_str(answer).unwrap_or_default();
    let numeric = |c: char| c.is_ascii_digit() || c == '.';
    (answer["IDS"].as_array().into_iter().flatten())
        .filter_map(|one| {
            let info = &one["downloadInfo"];
            let text = |key: &str| info[key].as_str().map(str::to_string);
            Some(Latest {
                version: text("Version").filter(|version| version.chars().all(numeric))?,
                page: text("DetailsURL").filter(|url| nvidia_address(url))?,
                download: text("DownloadURL").filter(|url| nvidia_address(url))?,
                size: text("DownloadURLFileSize").unwrap_or_default(),
                date: text("ReleaseDateTime").and_then(|date| release_day(&date)),
                studio,
            })
        })
        .collect()
}

/// Whether this PC has a battery.
pub fn laptop() -> bool {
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

/// Where the resident works on a driver: only administrators write there,
/// everyone reads, so the window can show how much arrived.
pub(crate) fn folder() -> PathBuf {
    crate::recovery::kit_dir().join("Driver")
}

/// The maker's package.
pub(crate) fn package(vendor: Vendor) -> PathBuf {
    folder().join(match vendor {
        Vendor::Amd => "amd.exe",
        _ => "nvidia.exe",
    })
}

/// A package that stays on the disk until Windows uses its driver.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Kept {
    pub wish: Wish,
    /// Windows' number of its driver, once the installation ended well.
    pub installed: Option<String>,
}

/// What the package is, next to it.
fn note(vendor: Vendor) -> PathBuf {
    package(vendor).with_extension("json")
}

fn write_note(vendor: Vendor, kept: &Kept) -> std::io::Result<()> {
    std::fs::write(note(vendor), serde_json::to_vec(kept)?)
}

/// The whole package of this maker that is on the disk.
pub fn kept(vendor: Vendor) -> Option<Kept> {
    let text = std::fs::read(note(vendor)).ok()?;
    package(vendor).is_file().then_some(())?;
    serde_json::from_slice(&text).ok()
}

/// The folder of the packages, when there is one.
pub fn download_folder() -> Option<PathBuf> {
    Some(folder()).filter(|folder| folder.is_dir())
}

/// The driver of this maker's package was installed, with this number.
pub(crate) fn note_installed(vendor: Vendor, version: &str) {
    if let Some(mut kept) = kept(vendor) {
        kept.installed = Some(version.to_string());
        let _ = write_note(vendor, &kept);
    }
}

/// Whether a package stays on the disk: until its driver was installed and
/// Windows uses it. One without its note was cut short.
fn stays(kept: Option<&Kept>, in_use: impl FnOnce(&str, &str) -> bool) -> bool {
    kept.is_some_and(|kept| match &kept.installed {
        Some(version) => !in_use(&kept.wish.card, version),
        None => true,
    })
}

fn card_uses(card: &str, version: &str) -> bool {
    crate::driver_setup::in_use(&devices(), &[card.to_string()], version)
}

/// After an installation that went well: the package goes, unless Windows
/// uses its driver only after a restart.
pub(crate) fn package_done(vendor: Vendor) {
    crate::driver_setup::discard();
    // The maker's own installer doesn't write the number.
    let kept = kept(vendor).filter(|kept| kept.installed.is_some());
    if !stays(kept.as_ref(), card_uses) {
        discard_package(vendor);
    }
}

/// When the resident starts: deletes the packages whose driver is on since
/// the restart, and what a download cut short left.
pub(crate) fn tidy_packages() {
    for vendor in [Vendor::Nvidia, Vendor::Amd] {
        if package(vendor).exists() && !stays(kept(vendor).as_ref(), card_uses) {
            discard_package(vendor);
        }
    }
}

/// How many bytes of the package arrived.
pub fn arrived(vendor: Vendor) -> u64 {
    std::fs::metadata(package(vendor)).map_or(0, |file| file.len())
}

/// The graphics card a wish is for, with its maker.
pub(crate) fn wished_card(wish: &Wish) -> Result<(Device, Vendor), String> {
    let card = devices()
        .into_iter()
        .find(|device| device.display && device.id() == wish.card)
        .ok_or("no such graphics card")?;
    match card.vendor() {
        Some(vendor @ (Vendor::Nvidia | Vendor::Amd)) => Ok((card, vendor)),
        _ => Err("no such maker".into()),
    }
}

/// Fails when the Windows drive has less than this free.
pub(crate) fn check_room(needed: u64) -> Result<(), String> {
    let windows = crate::processes::windows_dir();
    let free = crate::storage::drives()
        .into_iter()
        .find(|disk| windows.starts_with(&disk.root))
        .map_or(0, |disk| disk.free);
    if free >= needed {
        return Ok(());
    }
    let [free, needed] = [free, needed].map(afla_core::format::bytes);
    Err(format!("{free} / {needed}"))
}

/// Downloads the driver wished for in the protected folder, among those its
/// maker has for this very card, and checks that the maker signed it. Nothing
/// stays when that fails; a good one stays until its driver is on.
pub(crate) fn get_package(wish: &Wish) -> Result<(), String> {
    let (card, vendor) = wished_card(wish)?;
    // Before trusting what is in there.
    crate::recovery::secure_folder(&crate::recovery::kit_dir())?;
    crate::recovery::secure_folder(&folder())?;
    // The one that did not go on the time before.
    if kept(vendor).is_some_and(|kept| kept.wish == *wish) && check_package(vendor).is_ok() {
        return Ok(());
    }
    let wished = |found: Vec<Latest>| {
        (found.into_iter()).find(|one| one.version == wish.version && one.studio == wish.studio)
    };
    let latest = match wished(latest(&card)?) {
        None => wished(with_earlier(&card)?),
        found => found,
    };
    let latest = latest.ok_or_else(|| format!("not in {}'s list", vendor.name()))?;
    let file = package(vendor);
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(note(vendor));
    let more: &[&str] = if vendor == Vendor::Amd {
        &AMD_ASKS
    } else {
        &[]
    };
    let done = download(&latest.download, &file, more).and_then(|()| check_package(vendor));
    if done.is_err() {
        discard_package(vendor);
    } else {
        // Without the note it is only downloaded again the next time.
        let _ = write_note(
            vendor,
            &Kept {
                wish: wish.clone(),
                installed: None,
            },
        );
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
    check_signer(&package(vendor), vendor)
}

pub(crate) fn check_signer(file: &Path, vendor: Vendor) -> Result<(), String> {
    let signer = match vendor {
        Vendor::Amd => AMD,
        _ => NVIDIA,
    };
    crate::signature::signed_by(file, signer)
        .then_some(())
        .ok_or_else(|| format!("the file is not signed by {}", vendor.name()))
}

/// Checks the package once more and opens its own installer, with its windows;
/// ends with it.
pub(crate) fn run_package(vendor: Vendor) -> Result<(), String> {
    check_package(vendor)?;
    std::process::Command::new(package(vendor))
        .status()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// Deletes the package, opened or not.
pub(crate) fn discard_package(vendor: Vendor) {
    crate::driver_setup::discard();
    let _ = std::fs::remove_file(package(vendor));
    let _ = std::fs::remove_file(note(vendor));
    let _ = std::fs::remove_dir(folder());
}

/// Turns on again a graphics card someone turned off in Device Manager.
/// Answers whether Windows wants a restart first.
pub(crate) fn turn_on(card: &str) -> Result<bool, String> {
    let is_off = || {
        devices()
            .iter()
            .any(|device| device.display && device.off && device.id() == card)
    };
    if !is_off() {
        return Err("no such graphics card turned off".into());
    }
    let mut restart = false;
    for instance in crate::devices::instances(card) {
        let args = ["/enable-device", &instance];
        let within = Duration::from_secs(120);
        let (code, said, _) = run_quietly(&system32("pnputil.exe"), None, &args, within)?;
        match code {
            0 => {}
            RESTART_NEEDED => restart = true,
            _ => return Err(format!("pnputil.exe: {code} {}", said.trim())),
        }
    }
    let since = std::time::Instant::now();
    while !restart && is_off() {
        if since.elapsed() > Duration::from_secs(20) {
            return Err("Windows still keeps it off".into());
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    Ok(restart)
}

/// Downloads a driver, checks it and installs the parts picked, over the one
/// in use. `step` tells what it is doing; answers with the parts that did not
/// go on.
pub fn maker_install(
    wish: &Wish,
    picked: Picked,
    step: impl Fn(&'static str),
) -> Result<Vec<String>, String> {
    let (card, vendor) = wished_card(wish)?;
    check_room(OVER_BYTES)?;
    step("driver_download");
    get_package(wish)?;
    step("driver_unpack");
    let ended = crate::driver_setup::unpack(vendor)
        .and_then(|()| crate::driver_setup::check_cards(vendor, std::slice::from_ref(&card)))
        .and_then(|()| {
            step("driver_installer");
            crate::driver_setup::install(vendor, &card.ids, &picked.valid(vendor), false)
        });
    if ended.is_ok() {
        package_done(vendor);
        crate::clean_driver::no_longer_needed();
    } else {
        crate::driver_setup::discard();
    }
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
    fn a_package_stays_until_windows_uses_its_driver() {
        let kept = |installed: Option<&str>| Kept {
            wish: Wish {
                card: "a".into(),
                version: "621.47".into(),
                studio: false,
            },
            installed: installed.map(String::from),
        };
        // Not installed, or the installation failed.
        assert!(stays(Some(&kept(None)), |_, _| unreachable!()));
        // Installed, but Windows waits for the restart.
        assert!(stays(Some(&kept(Some("1"))), |_, _| false));
        assert!(!stays(Some(&kept(Some("1"))), |card, version| {
            (card, version) == ("a", "1")
        }));
        // A download cut short has no note.
        assert!(!stays(None, |_, _| unreachable!()));
        let text = serde_json::to_vec(&kept(Some("1"))).unwrap();
        assert_eq!(
            serde_json::from_slice::<Kept>(&text).unwrap(),
            kept(Some("1"))
        );
    }

    /// Reads AMD's real page of earlier versions: only by hand.
    #[test]
    #[ignore]
    fn amds_earlier_versions_are_read_from_its_page() {
        let page = "https://www.amd.com/en/support/downloads/drivers.html/graphics/radeon-rx/radeon-rx-6000-series/amd-radeon-rx-6750-xt.html";
        let earlier = amd_earlier(page);
        let found = amd_drivers(&read(&earlier, &AMD_ASKS).unwrap(), &earlier);
        for one in &found {
            println!("{} {} {}", one.version, one.size, one.download);
        }
        assert!(found.len() > 3);
    }

    #[test]
    fn the_version_in_use_can_be_installed_again() {
        let one = |version: &str| Latest {
            version: version.into(),
            page: String::new(),
            download: String::new(),
            size: String::new(),
            date: None,
            studio: false,
        };
        let versions = |found: &[Latest]| -> Vec<String> {
            found.iter().map(|one| one.version.clone()).collect()
        };
        let mut found = vec![one("26.12.1")];
        with_the_one_in_use(&mut found, Some("26.10.1".into()), || {
            vec![one("26.11.1"), one("26.10.1")]
        });
        assert_eq!(versions(&found), ["26.12.1", "26.10.1"]);
        // Already there, or without a driver: nobody is asked.
        with_the_one_in_use(&mut found, Some("26.10.1".into()), || unreachable!());
        with_the_one_in_use(&mut found, None, || unreachable!());
        // The maker doesn't list the card.
        let mut none = Vec::new();
        with_the_one_in_use(&mut none, Some("1".into()), || unreachable!());
        assert!(none.is_empty());
    }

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
        let latest = drivers_in(&answer("us.download.nvidia.com"), true);
        assert_eq!(
            (latest[0].version.as_str(), latest[0].size.as_str()),
            ("621.47", "1.04 GB")
        );
        assert!(latest[0].studio);
        assert_eq!(drivers_in(&answer("nvidia.example"), false), []);
        assert_eq!(drivers_in("{}", false), []);
        assert_eq!(drivers_in("<html>", false), []);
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
    fn each_amd_card_has_its_own_driver() {
        for (name, vendor) in [
            ("AMD Radeon RX 7900 XTX", "1002"),
            ("Radeon RX 580 Series", "1002"),
            ("AMD Radeon R9 390 Series", "1002"),
        ] {
            let card = Device {
                name: name.into(),
                ids: vec![format!("pci\\ven_{vendor}&dev_1")],
                ..Device::default()
            };
            println!("{name}: {:#?}", latest(&card));
        }
        println!("in use {:?}", adrenalin_version());
    }

    /// Only reads, but asks the makers' servers.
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
            println!("integrated {} key {}", card.integrated, card.key);
            println!("{:#?}", latest(card));
        }
        println!("in trouble: {:#?}", crate::devices::troubles());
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
