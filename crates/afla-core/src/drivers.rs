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
    /// The IDs its driver can go by, lowercase, the most exact first.
    pub ids: Vec<String>,
    /// The driver's file in Windows' store (`oem15.inf`).
    pub inf: String,
    /// Where the driver's settings are, under the registry's device classes:
    /// `{4d36e968-e325-11ce-bfc1-08002be10318}\0001`.
    pub key: String,
    /// An AMD graphics card inside the processor.
    pub integrated: bool,
    /// Someone turned it off in Device Manager.
    pub off: bool,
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

    /// What tells this device from the others.
    pub fn id(&self) -> &str {
        self.ids.first().map_or("", String::as_str)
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

/// A maker's driver for a card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Latest {
    pub version: String,
    pub page: String,
    pub download: String,
    /// As the maker writes it: "1.04 GB".
    pub size: String,
    /// When it came out, in days from 1970.
    pub date: Option<i64>,
    /// NVIDIA's driver for creative programs.
    pub studio: bool,
}

/// The day a maker writes: "2026-11-18", or "Tue Dec 01, 2026".
pub fn release_day(text: &str) -> Option<i64> {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let words: Vec<&str> = text
        .split([' ', ',', '-'])
        .filter(|word| !word.is_empty())
        .collect();
    let (year, month, day) = match words[..] {
        [_, month, day, year] => {
            let at = MONTHS.iter().position(|name| *name == month)?;
            (year, at as u32 + 1, day)
        }
        [year, month, day] => (year, month.parse().ok()?, day),
        _ => return None,
    };
    let (year, day) = (year.parse().ok()?, day.parse().ok()?);
    ((1..=12).contains(&month) && (1..=31).contains(&day))
        .then(|| crate::schedule::days_from_civil(year, month, day))
}

/// How many bytes a size written by a maker is ("1.04 GB"), more or less.
pub fn size_in_bytes(size: &str) -> Option<u64> {
    let (number, unit) = size.trim().split_once(' ')?;
    let unit = match unit.trim().to_uppercase().as_str() {
        "GB" => 1u64 << 30,
        "MB" => 1 << 20,
        _ => return None,
    };
    let number: f64 = number.parse().ok()?;
    (number > 0.).then_some((number * unit as f64) as u64)
}

/// The place of a PCI device, from its instance ID: the functions of one chip
/// share it. `PCI\VEN_1002&DEV_1681&..\4&31F4EC98&0&0241` is function 2 of
/// the chip at `41`.
pub fn pci_place(instance: &str) -> Option<String> {
    let (id, place) = instance.rsplit_once('\\')?;
    let (parent, at) = place.rsplit_once('&')?;
    let slot = at.get(at.len().checked_sub(2)?..)?;
    id.to_uppercase()
        .starts_with(r"PCI\")
        .then(|| format!("{parent}&{slot}").to_uppercase())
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
/// one, `None`: better none than the wrong driver. Windows also writes what
/// the lists leave out: "RTX 2060 with Max-Q Design", only in laptops, and
/// "RTX 3050 6GB Laptop GPU".
pub fn product(products: &[Entry], series: &[Entry], name: &str, laptop: bool) -> Option<Entry> {
    let plain = |name: &str| {
        let name = name.trim().to_lowercase();
        name.strip_prefix("nvidia ").unwrap_or(&name).to_string()
    };
    let called = |wanted: &str| -> Vec<&Entry> {
        products
            .iter()
            .filter(|entry| plain(&entry.name) == wanted)
            .collect()
    };
    let full = plain(name);
    let wanted = full.strip_suffix(" with max-q design").unwrap_or(&full);
    let laptop = laptop || wanted != full;
    let mut found = called(wanted);
    if found.is_empty() {
        let memory = |word: &&str| {
            word.strip_suffix("gb")
                .is_some_and(|size| size.parse::<u32>().is_ok())
        };
        let words: Vec<&str> = wanted.split(' ').filter(|word| !memory(word)).collect();
        found = called(&words.join(" "));
    }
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

/// A line of AMD's list: a graphics card or a processor, and its page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product {
    pub name: String,
    pub page: String,
}

/// AMD's list, which its page carries as escaped JSON.
pub fn amd_products(page: &str) -> Vec<Product> {
    const START: &str = "https://www.amd.com/";
    let page = page.replace("&#34;", "\"");
    page.split("{\"url\":\"")
        .skip(1)
        .filter_map(|part| {
            let (url, rest) = part.split_once('"')?;
            let (name, _) = rest.strip_prefix(",\"title\":\"")?.split_once('"')?;
            let good = url.starts_with(START) && plain_address(url);
            good.then(|| Product {
                name: name.to_string(),
                page: url.to_string(),
            })
        })
        .collect()
}

/// An address without anything a program could read as something else.
fn plain_address(url: &str) -> bool {
    !url.contains("..")
        && url
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":/.-_".contains(c))
}

/// The words that tell a product from another: AMD writes "AMD Radeon™ RX
/// 580", Windows "Radeon RX 580 Series".
fn words(name: &str) -> Vec<String> {
    name.to_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !["", "amd", "tm", "r", "series", "graphics"].contains(word))
        .map(str::to_string)
        .collect()
}

/// The page of a graphics card in AMD's list; `None`: better none than the
/// wrong one.
pub fn amd_card<'a>(products: &'a [Product], card: &str) -> Option<&'a Product> {
    let wanted = words(card);
    if wanted.is_empty() {
        return None;
    }
    let exact = products.iter().find(|one| words(&one.name) == wanted);
    // "Radeon RX Vega" is the name of all the cards of one series.
    let series = |one: &Product| one.page.rsplit_once('/').map(|(at, _)| at.to_string());
    let mut starting = products
        .iter()
        .filter(|one| words(&one.name).starts_with(&wanted));
    exact.or_else(|| {
        let first = starting.next()?;
        starting
            .all(|one| series(one) == series(first))
            .then_some(first)
    })
}

/// The page of a processor, for the graphics card inside it. "6800HS" may be
/// listed only as "6800H": the letters after the number don't change the
/// graphics.
pub fn amd_processor<'a>(products: &'a [Product], name: &str) -> Option<&'a Product> {
    let name = name.to_lowercase();
    let name = name.split(" with ").next()?.split(" w/ ").next()?;
    let mut wanted = words(name);
    // "16-Core Processor", "Eight-Core Processor".
    if let Some(core) = wanted.iter().position(|word| word == "core") {
        wanted.truncate(core.saturating_sub(1));
    }
    let number = |words: &[String]| -> Vec<String> {
        let plain = |word: &String| {
            let digits = word.chars().take_while(char::is_ascii_digit).count();
            word[..if digits >= 3 { digits } else { word.len() }].to_string()
        };
        words.iter().map(plain).collect()
    };
    if !wanted
        .iter()
        .any(|word| word.len() >= 3 && word.starts_with(|c: char| c.is_ascii_digit()))
    {
        return None;
    }
    let mut processors = products
        .iter()
        .filter(|one| one.page.contains("/processors/"));
    let same = |one: &&Product| words(&one.name) == wanted;
    let near = |one: &&Product| number(&words(&one.name)) == number(&wanted);
    processors
        .clone()
        .find(same)
        .or_else(|| processors.find(near))
}

/// The drivers for Windows 11 in a product's page, the suggested one first.
/// Only the whole packages: not the small installer that downloads the rest
/// by itself, nor the tools some products have.
pub fn amd_drivers(page: &str, address: &str) -> Vec<Latest> {
    const START: &str = "https://drivers.amd.com/drivers/";
    let between = |text: &str, open: &str, close: &str| -> Option<String> {
        let start = text.find(open)? + open.len();
        let end = text[start..].find(close)? + start;
        Some(text[start..end].trim().to_string())
    };
    let field = |part: &str, name: &str| {
        let after = part.split_once(&format!("<strong>{name}</strong>"))?.1;
        between(after, "<p>", "</p>")
    };
    let Some(section) = page
        .split("class=\"accordion-header\"")
        .skip(1)
        .find(|part| {
            between(part, ">", "</button>")
                .is_some_and(|title| title.contains("Windows 11 - 64-Bit"))
        })
    else {
        return Vec::new();
    };
    section
        .split("<article")
        .skip(1)
        .filter_map(|part| {
            let url = format!(
                "{START}{}",
                between(part, &format!("href=\"{START}"), "\"")?
            );
            let version = field(part, "Revision Number")?
                .split_whitespace()
                .find(|word| {
                    word.contains('.') && word.chars().all(|c| c.is_ascii_digit() || c == '.')
                })?
                .to_string();
            (url.contains("adrenalin-edition-")
                && url.ends_with(".exe")
                && !url.contains("minimalsetup")
                && plain_address(&url))
            .then(|| Latest {
                version,
                page: address.to_string(),
                download: url,
                size: field(part, "File Size").unwrap_or_default(),
                date: field(part, "Release Date").and_then(|date| release_day(&date)),
                studio: false,
            })
        })
        .collect()
}

/// The page with a product's earlier drivers, which is made like its own.
pub fn amd_earlier(page: &str) -> String {
    page.replacen("/drivers.html/", "/previous-drivers.html/", 1)
}

/// Who made a device that has no driver yet, and so no name, from its hardware
/// ID: only the makers whose sites have the driver to look for.
pub fn maker_of(id: &str) -> Option<&'static str> {
    let id = id.to_uppercase();
    let (bus, rest) = id.split_once('\\')?;
    match bus {
        "PCI" => match rest.strip_prefix("VEN_")?.get(..4)? {
            "1002" | "1022" => Some("AMD"),
            "8086" => Some("Intel"),
            "10DE" => Some("NVIDIA"),
            "10EC" => Some("Realtek"),
            "14C3" => Some("MediaTek"),
            "168C" | "17CB" => Some("Qualcomm"),
            "1B21" => Some("ASMedia"),
            _ => None,
        },
        "ACPI" => {
            let name = rest.strip_prefix("VEN_").unwrap_or(rest);
            [("AMD", "AMD"), ("INT", "Intel")]
                .into_iter()
                .find(|(start, _)| name.starts_with(start))
                .map(|(_, maker)| maker)
        }
        _ => None,
    }
}

/// The IDs a maker's driver can name a device by. AMD's files go by maker, model
/// and revision, which Windows lists as a compatible ID and not as a hardware one.
/// Those that don't say the model would fit other devices too, so they stay out.
pub fn device_ids(hardware: &[String], compatible: &[String]) -> Vec<String> {
    let model = |id: &String| id.contains("ven_") && id.contains("&dev_");
    let compatible = compatible.iter().map(|id| id.to_lowercase()).filter(model);
    let hardware = hardware.iter().map(|id| id.to_lowercase());
    hardware.chain(compatible).collect()
}

/// Whether a driver's file names one of a device's hardware IDs, as Windows
/// itself will check. Lines without a value are the devices it refuses.
pub fn inf_supports(inf: &str, ids: &[String]) -> bool {
    inf.lines()
        .filter_map(|line| line.split(';').next()?.split_once('='))
        .flat_map(|(_, value)| value.split(',').skip(1))
        .any(|id| ids.contains(&id.trim().to_lowercase()))
}

/// What a driver's file writes after a name, the first time.
pub fn inf_value(inf: &str, name: &str) -> Option<String> {
    inf.lines()
        .filter_map(|line| line.split(';').next()?.split_once('='))
        .find(|(found, _)| found.trim().eq_ignore_ascii_case(name))
        .map(|(_, value)| value.trim().to_string())
}

/// The version a driver's file gives itself: "32.0.16.2147".
pub fn inf_version(inf: &str) -> Option<String> {
    let value = inf_value(inf, "driverver")?;
    let version = value.rsplit_once(',')?.1.trim();
    (!version.is_empty()).then(|| version.to_string())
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
    fn a_device_without_a_name_has_a_maker() {
        for (id, maker) in [
            (r"ACPI\VEN_AMDI&DEV_0030", Some("AMD")),
            (r"ACPI\INT34C5", Some("Intel")),
            (r"pci\ven_10ec&dev_8168&subsys_7c37", Some("Realtek")),
            (r"PCI\VEN_ABCD&DEV_0001", None),
            (r"USB\VID_8086&PID_0001", None),
            (r"PCI\VEN_8", None),
            ("", None),
        ] {
            assert_eq!(maker_of(id), maker, "{id}");
        }
    }

    #[test]
    fn an_amd_card_is_found_by_its_revision() {
        let own = |ids: &[&str]| -> Vec<String> { ids.iter().map(|id| id.to_string()).collect() };
        let hardware = own(&[
            r"PCI\VEN_1002&DEV_73DF&SUBSYS_12345678&REV_C0",
            r"PCI\VEN_1002&DEV_73DF&SUBSYS_12345678",
            r"PCI\VEN_1002&DEV_73DF&CC_030000",
        ]);
        let compatible = own(&[
            r"PCI\VEN_1002&DEV_73DF&REV_C0",
            r"PCI\VEN_1002&DEV_73DF",
            r"PCI\VEN_1002&CC_0300",
            r"PCI\CC_0300",
        ]);
        let ids = device_ids(&hardware, &compatible);
        assert_eq!(ids.len(), 5);
        assert_eq!(ids[0], hardware[0].to_lowercase());
        let inf = |id: &str| format!("%A% = Navi, {id}\r\n");
        assert!(inf_supports(&inf(r"PCI\VEN_1002&DEV_73DF&REV_C0"), &ids));
        assert!(!inf_supports(&inf(r"PCI\VEN_1002&DEV_73DF&REV_C1"), &ids));
        assert!(!inf_supports(&inf(r"PCI\VEN_1002&CC_0300"), &ids));
    }

    fn products() -> Vec<Product> {
        const ROOT: &str = "https://www.amd.com/en/support/downloads/drivers.html";
        let item = |path: &str, name: &str| {
            format!(
                "{{&#34;url&#34;:&#34;{ROOT}/{path}.html&#34;,&#34;title&#34;:&#34;{name}&#34;,&#34;sortWeight&#34;:1}},"
            )
        };
        let list = [
            // A group, not a product.
            format!("{{&#34;url&#34;:&#34;{ROOT}/graphics.html&#34;,&#34;items&#34;:["),
            item("graphics/rx-500-series/radeon-rx-580", "Radeon™ RX 580"),
            item("graphics/rx-500x-series/radeon-rx-580x", "Radeon™ RX 580X"),
            item(
                "graphics/vega-series/radeon-rx-vega-56",
                "Radeon™ RX Vega 56",
            ),
            item(
                "graphics/vega-series/radeon-rx-vega-64",
                "Radeon™ RX Vega 64",
            ),
            item(
                "graphics/rx-6000-series/amd-radeon-rx-6600",
                "AMD Radeon™ RX 6600",
            ),
            item(
                "graphics/rx-6000-series/amd-radeon-rx-6600-xt",
                "AMD Radeon™ RX 6600 XT",
            ),
            item(
                "processors/ryzen-6000-series/amd-ryzen-7-6800h",
                "AMD Ryzen™ 7 6800H\u{200b}",
            ),
            item(
                "processors/ryzen-7000-series/amd-ryzen-9-7950x",
                "AMD Ryzen™ 9 7950X",
            ),
            item(
                "processors/ryzen-ai/amd-ryzen-ai-9-hx-370",
                "AMD Ryzen™ AI 9 HX 370",
            ),
        ];
        amd_products(&list.concat())
    }

    #[test]
    fn each_amd_card_has_its_own_page() {
        let products = products();
        assert_eq!(products.len(), 9);
        let page = |card: &str| {
            let found = amd_card(&products, card)?;
            Some(found.page.rsplit_once('/')?.1.to_string())
        };
        assert_eq!(page("Radeon RX 580 Series").unwrap(), "radeon-rx-580.html");
        assert_eq!(
            page("AMD Radeon RX 6600").unwrap(),
            "amd-radeon-rx-6600.html"
        );
        assert_eq!(
            page("AMD Radeon(TM) RX 6600 XT").unwrap(),
            "amd-radeon-rx-6600-xt.html"
        );
        assert_eq!(page("Radeon RX Vega").unwrap(), "radeon-rx-vega-56.html");
        // Cards of several series, or nothing to go by.
        for unknown in [
            "Radeon RX",
            "AMD Radeon(TM) Graphics",
            "Scheda video di base",
            "",
        ] {
            assert_eq!(page(unknown), None, "{unknown}");
        }
    }

    #[test]
    fn a_graphics_card_in_the_processor_goes_by_the_processor() {
        let products = products();
        let page = |name: &str| {
            let found = amd_processor(&products, name)?;
            Some(found.page.rsplit_once('/')?.1.to_string())
        };
        // Not listed: the same number with other letters.
        assert_eq!(
            page("AMD Ryzen 7 6800HS with Radeon Graphics").unwrap(),
            "amd-ryzen-7-6800h.html"
        );
        assert_eq!(
            page("AMD Ryzen 9 7950X 16-Core Processor").unwrap(),
            "amd-ryzen-9-7950x.html"
        );
        assert_eq!(
            page("AMD Ryzen AI 9 HX 370 w/ Radeon 890M").unwrap(),
            "amd-ryzen-ai-9-hx-370.html"
        );
        assert_eq!(page("AMD Ryzen 5 6800HS with Radeon Graphics"), None);
        assert_eq!(page("Intel(R) Core(TM) i7-9700K"), None);
        assert_eq!(page(""), None);
    }

    #[test]
    fn a_release_day_is_read_as_each_maker_writes_it() {
        assert_eq!(release_day("Tue Dec 01, 2026"), Some(20_788));
        assert_eq!(release_day("2026-12-01"), Some(20_788));
        assert_eq!(release_day("soon"), None);
        assert_eq!(release_day("2026-13-01"), None);
    }

    #[test]
    fn an_amd_page_gives_its_windows_11_package() {
        let article = |revision: &str, file: &str| {
            format!(
                "<article class=\"x\"><strong>Revision Number</strong>\n<p>{revision}</p><strong>File Size</strong> <p>623 MB</p><a href=\"https://drivers.amd.com/drivers/{file}\">"
            )
        };
        let section = |system: &str, articles: &str| {
            format!(
                "<h2 class=\"accordion-header\">\n<button id=\"a\">\n{system}\n</button></h2>{articles}"
            )
        };
        let good = "whql-amd-software-adrenalin-edition-26.12.1-win11-dec-vega-polaris.exe";
        let page = [
            section(
                "Windows 11 - 64-Bit Edition",
                &[
                    article(
                        "Adrenalin 26.12.1",
                        "installer/amd-software-adrenalin-edition-26.12.1-minimalsetup-1_web.exe",
                    ),
                    article("Adrenalin 26.12.1 (WHQL Recommended)", good),
                    article("1.0.2", "installer/comp/rgb_led.exe"),
                    article("Adrenalin 26.12.1", "../adrenalin-edition-1.exe"),
                ]
                .concat(),
            ),
            section(
                "Windows 10 - 64-Bit Edition",
                &article(
                    "Adrenalin 22.6.1",
                    "amd-software-adrenalin-edition-22.6.1-win10.exe",
                ),
            ),
        ]
        .concat();
        let found = amd_drivers(&page, "https://www.amd.com/x.html");
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].version, "26.12.1");
        assert_eq!(found[0].size, "623 MB");
        assert_eq!(size_in_bytes(&found[0].size), Some(623 << 20));
        assert_eq!(size_in_bytes("1.5 GB"), Some(3 << 29));
        assert_eq!(size_in_bytes("unknown"), None);
        assert_eq!(size_in_bytes(""), None);
        assert_eq!(
            found[0].download,
            format!("https://drivers.amd.com/drivers/{good}")
        );
        assert_eq!(
            amd_earlier("https://www.amd.com/en/support/downloads/drivers.html/graphics/x.html"),
            "https://www.amd.com/en/support/downloads/previous-drivers.html/graphics/x.html"
        );
        // Old cards have nothing for Windows 11.
        let old = section(
            "Windows 10 - 64-Bit Edition",
            &article("Adrenalin 22.6.1", good),
        );
        assert_eq!(amd_drivers(&old, ""), []);
    }

    #[test]
    fn a_driver_is_for_the_cards_its_file_names() {
        let inf = "[Version]\r\nDriverVer   = 11/28/2026, 32.0.16.2147\r\n[Models]\r\n\
            %A% = Section1, PCI\\VEN_10DE&DEV_25A2&SUBSYS_1B5C1043 ; laptop\r\n\
            ; %B% = Section1, PCI\\VEN_10DE&DEV_2204\r\n\
            [ExcludeID]\r\nPCI\\VEN_10DE&DEV_1111\r\n";
        let ids = |id: &str| vec![id.to_string(), "pci\\cc_0300".into()];
        assert!(inf_supports(
            inf,
            &ids("pci\\ven_10de&dev_25a2&subsys_1b5c1043")
        ));
        for other in [
            "pci\\ven_10de&dev_25a2",
            "pci\\ven_10de&dev_2204",
            "pci\\ven_10de&dev_1111",
        ] {
            assert!(!inf_supports(inf, &ids(other)), "{other}");
        }
        assert_eq!(inf_version(inf).as_deref(), Some("32.0.16.2147"));
        assert_eq!(inf_version("[Version]"), None);
    }

    #[test]
    fn the_functions_of_one_chip_share_their_place() {
        let graphics = pci_place(r"PCI\VEN_1002&DEV_1681&SUBSYS_1B5C1043&REV_C8\4&31F4EC98&0&0041");
        assert_eq!(graphics.as_deref(), Some("4&31F4EC98&0&41"));
        assert_eq!(
            pci_place(r"PCI\VEN_1022&DEV_1649&REV_00\4&31f4ec98&0&0241"),
            graphics
        );
        assert_ne!(
            pci_place(r"PCI\VEN_10DE&DEV_25A2&REV_A1\4&36C6263C&0&0009"),
            graphics
        );
        assert_eq!(pci_place(r"USB\VID_1&PID_2\5&1&0&0041"), None);
        assert_eq!(pci_place("ROOT"), None);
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
        // As Windows writes them, not as the lists do.
        assert_eq!(
            value("NVIDIA GeForce GTX 1650 with Max-Q Design", false),
            Some(898)
        );
        assert_eq!(
            value("NVIDIA GeForce RTX 3050 6GB Laptop GPU", true),
            Some(963)
        );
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
