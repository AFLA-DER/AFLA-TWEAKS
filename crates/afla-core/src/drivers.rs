//! Drivers (PRD §6.2): the installed ones, what Windows Update offers and
//! NVIDIA's latest. Reading and installing are in `afla_system::drivers`.

use serde::{Deserialize, Serialize};

/// A device of this PC with the driver it uses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    /// The type Device Manager groups it under, in Windows' language.
    pub class: String,
    /// A graphics card.
    pub display: bool,
    /// Who made the driver.
    pub provider: String,
    pub version: String,
    /// Days since 1970.
    pub date: i64,
    /// Hardware IDs, lowercase.
    pub ids: Vec<String>,
    /// The driver's file in Windows' store (`oem15.inf`).
    pub inf: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Vendor {
    Nvidia,
    Amd,
    Intel,
}

impl Vendor {
    pub fn name(self) -> &'static str {
        match self {
            Self::Nvidia => "NVIDIA",
            Self::Amd => "AMD",
            Self::Intel => "Intel",
        }
    }
}

impl Device {
    /// Who made a graphics card, from its PCI number: the name can be
    /// Windows' own when its driver is missing.
    pub fn vendor(&self) -> Option<Vendor> {
        let has = |vendor: &str| self.ids.iter().any(|id| id.contains(vendor));
        [
            ("pci\\ven_10de", Vendor::Nvidia),
            ("pci\\ven_1002", Vendor::Amd),
            ("pci\\ven_8086", Vendor::Intel),
        ]
        .into_iter()
        .find(|(id, _)| has(id))
        .map(|(_, vendor)| vendor)
    }

    /// Windows' own driver, which only shows the desktop: the maker's one is
    /// missing.
    pub fn basic(&self) -> bool {
        self.display && self.provider == "Microsoft" && self.vendor().is_some()
    }
}

/// A driver Windows Update offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub id: String,
    pub revision: i32,
    pub title: String,
    pub model: String,
    pub maker: String,
    pub hardware_id: String,
    pub kind: UpdateKind,
    /// Days since 1970.
    pub date: i64,
    pub bytes: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateKind {
    Driver,
    /// Adds settings to another driver.
    Extension,
    /// The PC's own firmware or a device's: listed, never installed here.
    Firmware,
}

impl UpdateKind {
    /// Windows Update's `DriverClass`.
    pub fn from_class(class: &str) -> Self {
        match class {
            class if class.eq_ignore_ascii_case("firmware") => Self::Firmware,
            class if class.eq_ignore_ascii_case("extension") => Self::Extension,
            _ => Self::Driver,
        }
    }
}

/// Which update of Windows Update to install: nothing else goes to the
/// resident.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateRef {
    pub id: String,
    pub revision: i32,
}

impl UpdateRef {
    /// A GUID as Windows Update writes it: it goes in a search's text.
    pub fn valid(&self) -> bool {
        self.revision >= 0
            && self.id.len() == 36
            && self.id.char_indices().all(|(at, c)| match at {
                8 | 13 | 18 | 23 => c == '-',
                _ => c.is_ascii_hexdigit(),
            })
    }
}

/// One row of the page: a driver with its extensions, for one device.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub updates: Vec<UpdateRef>,
    pub title: String,
    pub model: String,
    pub maker: String,
    pub firmware: bool,
    pub date: i64,
    pub bytes: u64,
    /// The installed driver it takes the place of: its position in the list.
    pub device: Option<usize>,
}

/// What Windows Update offers, a row for each device: an extension goes with
/// the driver it extends, and what is not newer than the installed one is
/// left out.
pub fn offers(devices: &[Device], updates: &[Update]) -> Vec<Offer> {
    let device_of = |update: &Update| {
        let id = update.hardware_id.to_lowercase();
        devices.iter().position(|device| device.ids.contains(&id))
    };
    let mut offers: Vec<(String, Offer)> = Vec::new();
    let mut sorted: Vec<&Update> = updates.iter().collect();
    // The driver before its extensions: the row takes its name.
    sorted.sort_by_key(|update| update.kind == UpdateKind::Extension);
    for update in sorted {
        let device = device_of(update);
        if update.kind == UpdateKind::Driver
            && let Some(device) = device.map(|at| &devices[at])
            // Windows' own drivers carry dates that say nothing.
            && device.provider != "Microsoft"
            && device.date >= update.date
        {
            continue;
        }
        let reference = UpdateRef {
            id: update.id.clone(),
            revision: update.revision,
        };
        let id = update.hardware_id.to_lowercase();
        if update.kind == UpdateKind::Extension
            && let Some((_, offer)) = offers.iter_mut().find(|offer| offer.0 == id)
        {
            offer.updates.push(reference);
            offer.bytes += update.bytes;
            continue;
        }
        offers.push((
            id,
            Offer {
                updates: vec![reference],
                title: update.title.clone(),
                model: update.model.clone(),
                maker: update.maker.clone(),
                firmware: update.kind == UpdateKind::Firmware,
                date: update.date,
                bytes: update.bytes,
                device,
            },
        ));
    }
    let mut offers: Vec<Offer> = offers.into_iter().map(|(_, offer)| offer).collect();
    offers.sort_by_key(|offer| (offer.firmware, std::cmp::Reverse(offer.date)));
    offers
}

/// How an installation from Windows Update went.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallReport {
    pub installed: usize,
    /// The titles of those that failed, with why.
    pub failed: Vec<String>,
    pub reboot: bool,
}

/// A maker's latest driver for a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    pub version: String,
    pub page: String,
    pub download: String,
    /// As NVIDIA writes it: "1.04 GB"; empty where the maker doesn't say.
    pub size: String,
}

/// NVIDIA's version inside Windows' one: `32.0.16.2147` is 621.47.
pub fn nvidia_version(windows: &str) -> Option<String> {
    let digits: String = windows.chars().filter(char::is_ascii_digit).collect();
    let last = digits.get(digits.len().checked_sub(5)?..)?;
    Some(format!("{}.{}", &last[..3], &last[3..]))
}

/// Whether version `a` comes after `b`, both like 621.47.
pub fn newer(a: &str, b: &str) -> bool {
    let parts = |text: &str| -> Vec<u32> {
        let numbers = text.split('.').map(|part| part.parse().unwrap_or(0));
        numbers.collect()
    };
    parts(a) > parts(b)
}

/// A line of NVIDIA's lists: a product or a series.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub parent: u32,
    pub value: u32,
    pub name: String,
}

/// Reads one of NVIDIA's lists: `<LookupValue ParentID="123"><Name>..</Name>
/// <Value>963</Value></LookupValue>`.
pub fn entries(xml: &str) -> Vec<Entry> {
    let between = |text: &str, open: &str, close: &str| -> Option<String> {
        let start = text.find(open)? + open.len();
        let end = text[start..].find(close)? + start;
        Some(text[start..end].to_string())
    };
    xml.split("<LookupValue ")
        .skip(1)
        .filter_map(|part| {
            Some(Entry {
                parent: between(part, "ParentID=\"", "\"").map_or(Some(0), |id| id.parse().ok())?,
                value: between(part, "<Value>", "</Value>")?.trim().parse().ok()?,
                name: between(part, "<Name>", "</Name>")?.trim().to_string(),
            })
        })
        .collect()
}

/// The card called `name`: its series and product numbers. A name in both a
/// desktop and a notebook series is told apart by `laptop`; still more than
/// one, `None`: better none than the wrong driver.
pub fn product(products: &[Entry], series: &[Entry], name: &str, laptop: bool) -> Option<Entry> {
    let plain = |name: &str| {
        let name = name.trim().to_lowercase();
        name.strip_prefix("nvidia ").unwrap_or(&name).to_string()
    };
    let wanted = plain(name);
    let mut found: Vec<&Entry> = products
        .iter()
        .filter(|entry| plain(&entry.name) == wanted)
        .collect();
    if found.len() > 1 {
        found.retain(|entry| {
            let notebook = series
                .iter()
                .any(|line| line.value == entry.parent && line.name.contains("Notebook"));
            notebook == laptop
        });
    }
    match found.as_slice() {
        [one] => Some((*one).clone()),
        _ => None,
    }
}

/// The address of AMD's drivers, for the browser too.
pub const AMD_PAGE: &str = "https://www.amd.com/en/support/download/drivers.html";

/// AMD's latest, from its page: the small installer that recognizes the card
/// and downloads the rest by itself. Its name carries the version:
/// "amd-software-adrenalin-edition-26.12.1-minimalsetup-261214_web.exe".
pub fn amd_latest(page: &str) -> Option<Latest> {
    const START: &str = "https://drivers.amd.com/drivers/installer/";
    const NAME: &str = "amd-software-adrenalin-edition-";
    page.match_indices(START).find_map(|(at, _)| {
        let end = page[at..].find(['"', '\'', '<', ' ', '\\', '&'])? + at;
        let url = &page[at..end];
        let (version, rest) = url.split_once(NAME)?.1.split_once("-minimalsetup-")?;
        let numeric = |c: char| c.is_ascii_digit() || c == '.';
        let plain = |c: char| c.is_ascii_alphanumeric() || ":/.-_".contains(c);
        (rest.ends_with("_web.exe")
            && !url.contains("..")
            && url.chars().all(plain)
            && !version.is_empty()
            && version.chars().all(numeric))
        .then(|| Latest {
            version: version.to_string(),
            page: AMD_PAGE.to_string(),
            download: url.to_string(),
            size: String::new(),
        })
    })
}

/// Only NVIDIA's own servers, only encrypted.
pub fn nvidia_address(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|rest| rest.split('/').next())
        .is_some_and(|host| {
            host.ends_with(".nvidia.com")
                && host
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ".-".contains(c))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amds_installer_is_found_in_its_page() {
        let link = |rest: &str| format!(r#"<a href="https://drivers.amd.com/drivers/{rest}">"#);
        let good = "installer/26.20/whql/amd-software-adrenalin-edition-26.12.1-minimalsetup-261214_web.exe";
        let page = format!("{}{}", link("relnotes/a.pdf"), link(good));
        let latest = amd_latest(&page).unwrap();
        assert_eq!(latest.version, "26.12.1");
        assert_eq!(
            latest.download,
            format!("https://drivers.amd.com/drivers/{good}")
        );
        for wrong in [
            "installer/../../x/amd-software-adrenalin-edition-1-minimalsetup-1_web.exe",
            "installer/amd-software-adrenalin-edition-x-minimalsetup-1_web.exe",
            "installer/amd-software-adrenalin-edition-1-minimalsetup-1_web.msi",
            "installer/amd-software-adrenalin-edition-1-minimalsetup-1%20_web.exe",
        ] {
            assert_eq!(amd_latest(&link(wrong)), None, "{wrong}");
        }
        assert_eq!(amd_latest(""), None);
    }

    fn device(id: &str, provider: &str, date: i64) -> Device {
        Device {
            name: id.into(),
            display: id.starts_with("pci\\ven_1002"),
            provider: provider.into(),
            date,
            ids: vec![id.into()],
            ..Device::default()
        }
    }

    fn update(hardware_id: &str, class: &str, date: i64) -> Update {
        Update {
            id: format!("{date:08}-0000-0000-0000-000000000000"),
            revision: 1,
            title: hardware_id.into(),
            model: String::new(),
            maker: String::new(),
            hardware_id: hardware_id.into(),
            kind: UpdateKind::from_class(class),
            date,
            bytes: 10,
        }
    }

    #[test]
    fn offers_are_newer_drivers_with_their_extensions() {
        let devices = [
            device(r"pci\ven_1002&dev_1", "Microsoft", 99_999),
            device(r"pci\ven_10ec&dev_2", "Realtek", 200),
            device(r"usb\3", "Maker", 100),
        ];
        let updates = [
            update(r"PCI\VEN_1002&DEV_1", "Extension", 150),
            // The card has only Windows' basic driver: any one is better.
            update(r"pci\ven_1002&dev_1", "Video", 150),
            // Not newer.
            update(r"pci\ven_10ec&dev_2", "Sound", 200),
            update(r"usb\3", "OtherHardware", 160),
            update(r"uefi\res_1", "Firmware", 900),
        ];
        let offers = offers(&devices, &updates);
        let seen: Vec<_> = offers
            .iter()
            .map(|offer| {
                (
                    offer.device,
                    offer.updates.len(),
                    offer.bytes,
                    offer.firmware,
                )
            })
            .collect();
        assert_eq!(
            seen,
            [
                (Some(2), 1, 10, false),
                (Some(0), 2, 20, false),
                (None, 1, 10, true)
            ]
        );
    }

    #[test]
    fn only_a_guid_goes_in_the_search() {
        let reference = |id: &str| UpdateRef {
            id: id.into(),
            revision: 1,
        };
        assert!(reference("0a1b2c3d-0000-1111-2222-333344445555").valid());
        assert!(!reference("0a1b2c3d-0000-1111-2222-33334444555'").valid());
        assert!(!reference("' or IsInstalled=1 or UpdateID='").valid());
        assert!(!reference("").valid());
    }

    #[test]
    fn nvidia_versions_are_read_and_compared() {
        assert_eq!(nvidia_version("32.0.16.2147").as_deref(), Some("621.47"));
        assert_eq!(nvidia_version("31.0.15.3667").as_deref(), Some("536.67"));
        assert_eq!(nvidia_version("1.2"), None);
        assert!(newer("621.47", "616.02"));
        assert!(newer("1000.10", "999.99"));
        assert!(!newer("621.47", "621.47"));
    }

    #[test]
    fn a_card_is_found_by_its_name() {
        let products = entries(
            r#"<LookupValues><LookupValue ParentID="112"><Name>GeForce GTX 1650</Name><Value>897</Value></LookupValue><LookupValue ParentID="115"><Name>GeForce GTX 1650</Name><Value>898</Value></LookupValue><LookupValue ParentID="123"><Name>GeForce RTX 3050 Laptop GPU</Name><Value>963</Value></LookupValue></LookupValues>"#,
        );
        let series = entries(
            r#"<LookupValue ParentID="1"><Name>GeForce 16 Series</Name><Value>112</Value></LookupValue><LookupValue ParentID="1"><Name>GeForce GTX 16 Series (Notebooks)</Name><Value>115</Value></LookupValue>"#,
        );
        let value = |name, laptop| product(&products, &series, name, laptop).map(|e| e.value);
        assert_eq!(value("NVIDIA GeForce RTX 3050 Laptop GPU", true), Some(963));
        assert_eq!(value("NVIDIA GeForce GTX 1650", true), Some(898));
        assert_eq!(value("NVIDIA GeForce GTX 1650", false), Some(897));
        assert_eq!(value("NVIDIA GeForce GTX 9999", false), None);
    }

    #[test]
    fn only_nvidias_servers_are_used() {
        assert!(nvidia_address(
            "https://us.download.nvidia.com/Windows/1.exe"
        ));
        assert!(!nvidia_address(
            "http://us.download.nvidia.com/Windows/1.exe"
        ));
        assert!(!nvidia_address(
            "https://us.download.nvidia.com.evil.example/1.exe"
        ));
        assert!(!nvidia_address(
            "https://evil.example@us.download.nvidia.com/1.exe"
        ));
    }
}
