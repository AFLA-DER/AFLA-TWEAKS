//! Windows Subsystem for Linux: what is missing to use it, Microsoft's list
//! of distributions and the rules on their names.

use serde::{Deserialize, Serialize};

/// A Linux on this PC.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Distribution {
    pub name: String,
    /// 1 or 2.
    pub version: u32,
    /// The one `wsl` opens when none is named.
    pub default: bool,
    /// Its disk's file, when it has one.
    pub bytes: Option<u64>,
}

/// Those that belong to another program, which makes and removes them.
const OWNED: [&str; 3] = ["docker-desktop", "rancher-desktop", "podman-"];

impl Distribution {
    pub fn owned(&self) -> bool {
        let name = self.name.to_lowercase();
        OWNED.iter().any(|start| name.starts_with(start))
    }
}

/// What this PC says of the subsystem.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// The version of Microsoft's package.
    pub package: Option<String>,
    /// Windows' "Virtual Machine Platform" is on.
    pub platform: bool,
    /// It was turned on and Windows did not restart since.
    pub restart: bool,
    /// The processor's virtualization is on in the BIOS.
    pub virtualization: bool,
    /// Windows' hypervisor runs.
    pub hypervisor: bool,
    /// Services it needs that are disabled.
    pub disabled: Vec<String>,
    pub distributions: Vec<Distribution>,
    /// The PC's memory, in bytes: Linux takes up to half of it.
    pub memory: u64,
    /// The processors the PC has, as Windows counts them.
    pub processors: u32,
    pub limits: Limits,
    /// The distributions running now.
    pub running: Vec<String>,
}

impl Facts {
    /// What Linux may use without a limit: every processor, half the memory.
    pub fn usual(&self, limit: Limit) -> u32 {
        match limit {
            Limit::Processors => self.processors,
            Limit::Memory => self.memory_mb() / 2,
        }
    }

    /// What it may use now.
    pub fn may_use(&self, limit: Limit) -> u32 {
        let mut limits = self.limits;
        limit.place(&mut limits).unwrap_or(self.usual(limit))
    }

    /// What one distribution may use with limits of its own: never more than
    /// all of them together.
    pub fn one_may_use(&self, limit: Limit, mut own: Limits) -> u32 {
        let all = self.may_use(limit);
        limit.place(&mut own).map_or(all, |own| own.min(all))
    }

    /// Every value one distribution can have.
    pub fn one_choices(&self, limit: Limit) -> Vec<u32> {
        let all = self.may_use(limit);
        let mut choices = self.choices(limit);
        choices.retain(|value| *value < all);
        choices.push(all);
        choices
    }

    /// Every value the person can choose, up to all the PC has.
    pub fn choices(&self, limit: Limit) -> Vec<u32> {
        match limit {
            Limit::Processors => (1..=self.processors.max(1)).collect(),
            Limit::Memory => memories(self.memory_mb()),
        }
    }

    fn memory_mb(&self) -> u32 {
        (self.memory >> 20) as u32
    }
}

/// How much of the PC Linux may use: all the distributions together, which
/// share one virtual machine, or one of them inside it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    /// `None`: all of them.
    pub processors: Option<u32>,
    /// In MB; `None`: half of the PC's.
    pub memory: Option<u32>,
}

/// One of the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Limit {
    Processors,
    Memory,
}

impl Limit {
    pub const ALL: [Limit; 2] = [Limit::Processors, Limit::Memory];

    /// Its name in `.wslconfig`.
    pub fn key(self) -> &'static str {
        match self {
            Limit::Processors => "processors",
            Limit::Memory => "memory",
        }
    }

    pub fn place(self, limits: &mut Limits) -> &mut Option<u32> {
        match self {
            Limit::Processors => &mut limits.processors,
            Limit::Memory => &mut limits.memory,
        }
    }
}

/// The least memory the app offers, and the least for a desktop, in MB.
pub const LEAST_MEMORY: u32 = 1024;
pub const DESKTOP_MEMORY: u32 = 2048;

/// What can be chosen, in MB: finer where there is little.
pub fn memories(total: u32) -> Vec<u32> {
    let mut all = vec![LEAST_MEMORY, 1536, 2048, 3072];
    all.extend((4..).map(|gb| gb * 1024).take_while(|mb| *mb < total));
    all.retain(|mb| *mb < total);
    all.push(total);
    all
}

/// A size as WSL reads it: "8GB", "512MB", or bytes.
fn megabytes(text: &str) -> Option<u32> {
    let digits = text.find(|c: char| !c.is_ascii_digit());
    let (number, unit) = text.split_at(digits.unwrap_or(text.len()));
    let number: u64 = number.parse().ok()?;
    let bytes = match unit.trim().to_uppercase().as_str() {
        "" | "B" => 1,
        "K" | "KB" => 1 << 10,
        "M" | "MB" => 1 << 20,
        "G" | "GB" => 1 << 30,
        "T" | "TB" => 1 << 40,
        _ => return None,
    };
    u32::try_from(number.checked_mul(bytes)? >> 20).ok()
}

/// The section a line of `.wslconfig` opens.
fn section(line: &str) -> Option<String> {
    let name = line.trim().strip_prefix('[')?.split(']').next()?;
    Some(name.trim().to_lowercase())
}

/// The name and the value of a line, without the comment after it.
fn setting(line: &str) -> Option<(String, &str)> {
    let (name, value) = line.split('#').next()?.split_once('=')?;
    Some((name.trim().to_lowercase(), value.trim()))
}

/// Reads the two limits in `.wslconfig`.
pub fn limits(text: &str) -> Limits {
    let mut limits = Limits::default();
    let mut inside = false;
    for line in text.trim_start_matches('\u{feff}').lines() {
        if let Some(name) = section(line) {
            inside = name == "wsl2";
        } else if let Some((name, value)) = setting(line).filter(|_| inside) {
            match name.as_str() {
                "processors" => limits.processors = value.parse().ok(),
                "memory" => limits.memory = megabytes(value),
                _ => {}
            }
        }
    }
    limits
}

/// The same file with one of the limits changed, or without it: everything
/// else in it stays as it is.
pub fn with_limit(text: &str, limit: Limit, value: Option<u32>) -> String {
    let line = value.map(|value| match limit {
        Limit::Processors => format!("processors={value}"),
        Limit::Memory => format!("memory={value}MB"),
    });
    let mut lines: Vec<String> = Vec::new();
    let (mut inside, mut place) = (false, None);
    for line in text.trim_start_matches('\u{feff}').lines() {
        if let Some(name) = section(line) {
            inside = name == "wsl2";
            if inside && place.is_none() {
                place = Some(lines.len() + 1);
            }
        } else if inside && setting(line).is_some_and(|(name, _)| name == limit.key()) {
            continue;
        }
        lines.push(line.to_string());
    }
    match (line, place) {
        (Some(line), Some(place)) => lines.insert(place, line),
        (Some(line), None) => lines.extend(["[wsl2]".to_string(), line]),
        // A section the app made and nobody else uses.
        (None, _) if lines == ["[wsl2]"] => lines.clear(),
        (None, _) => {}
    }
    let mut text = lines.join("\r\n");
    if !text.is_empty() {
        text += "\r\n";
    }
    text
}

/// The one thing to do next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The virtualization is off in the BIOS: nothing else would work.
    Firmware,
    /// The package or Windows' component is missing.
    Install,
    Restart,
    /// Its services were disabled.
    Services,
    /// All is there, but Windows does not start its hypervisor.
    Hypervisor,
    Ready,
}

impl Facts {
    pub fn stage(&self) -> Stage {
        if !self.virtualization {
            Stage::Firmware
        } else if self.restart {
            Stage::Restart
        } else if self.package.is_none() || !self.platform {
            Stage::Install
        } else if !self.disabled.is_empty() {
            Stage::Services
        } else if !self.hypervisor {
            Stage::Hypervisor
        } else {
            Stage::Ready
        }
    }
}

/// One of Microsoft's list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Online {
    /// For `wsl --install`.
    pub name: String,
    pub title: String,
    /// Its package, and the SHA-256 that tells it from the next one.
    pub url: String,
    pub sha: String,
    /// What there is to download.
    pub bytes: Option<u64>,
}

/// The names `wsl` accepts; anything else never reaches its command line.
pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Names Linux already uses for itself, or for its groups.
const TAKEN: [&str; 40] = [
    "root", "daemon", "bin", "sys", "sync", "games", "man", "lp", "mail", "news", "uucp", "proxy",
    "backup", "list", "irc", "nobody", "adm", "operator", "ftp", "shutdown", "halt", "http",
    "wheel", "sudo", "users", "audio", "video", "disk", "tty", "kvm", "input", "render", "network",
    "storage", "power", "optical", "log", "rfkill", "docker", "admin",
];

/// A user name every distribution takes.
pub fn valid_user(name: &str) -> bool {
    name.len() <= 32
        && !TAKEN.contains(&name)
        && name.starts_with(|c: char| c.is_ascii_lowercase())
        && (name.chars())
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-'))
}

/// A user name to begin with, from the one in Windows.
pub fn user_like(name: &str) -> String {
    let name = name.to_lowercase();
    let name = name.chars().filter(char::is_ascii_alphanumeric);
    let name: String = name.skip_while(char::is_ascii_digit).take(32).collect();
    if valid_user(&name) {
        name
    } else {
        "linux".into()
    }
}

/// A text as one word of a shell script, whatever is in it.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// How far an installation of programs is, from what `apt`, `dnf`, `zypper`
/// or `pacman` write: the first half is the download. It never goes back.
#[derive(Debug, Default)]
pub struct Steps {
    /// How many packages `pacman` said; it counts nothing by itself.
    packages: Option<u32>,
    got: u32,
    put: u32,
    /// The last "3 of 90", and whether it is of the second half.
    count: u32,
    second: bool,
    done: u8,
}

impl Steps {
    /// Reads a line; the percentage, when the line says one.
    pub fn read(&mut self, line: &str) -> Option<u8> {
        let done = (apt(line).or_else(|| self.pacman(line))).or_else(|| self.counted(line))?;
        self.done = self.done.max(done.clamp(0., 100.) as u8);
        Some(self.done)
    }

    fn pacman(&mut self, line: &str) -> Option<f32> {
        // The second one is of a list with a package on each line.
        let list = ["Packages (", "Package ("];
        if let Some(count) = list.iter().find_map(|start| line.strip_prefix(start)) {
            self.packages = count.split(')').next()?.parse().ok();
            return None;
        }
        let packages = self.packages.filter(|count| *count > 0)?;
        if line.ends_with(" downloading...") {
            self.got += 1;
        } else if ["installing ", "upgrading ", "reinstalling "]
            .iter()
            .any(|start| line.starts_with(start))
        {
            self.put += 1;
        } else {
            return None;
        }
        // Once it installs, the download is over whatever was counted.
        let got = if self.put > 0 { packages } else { self.got };
        let part = |count: u32| count.min(packages) as f32 / packages as f32 * 50.;
        Some(part(got) + part(self.put))
    }

    /// "[ 3/90]" of `dnf`, "(3/90)" of `zypper`: once for the download and,
    /// from the start again, once for the rest.
    fn counted(&mut self, line: &str) -> Option<f32> {
        if self.packages.is_some() {
            return None;
        }
        let (count, all) = line.split(['[', '(']).skip(1).find_map(|rest| {
            let (count, all) = rest.split([']', ')']).next()?.split_once('/')?;
            let number = |text: &str| text.trim().parse::<u32>().ok();
            Some((number(count)?, number(all)?)).filter(|(count, all)| count <= all && *all > 0)
        })?;
        // A few arrive out of order.
        self.second |= count * 2 <= self.count;
        self.count = count;
        let start = if self.second { 50. } else { 0. };
        Some(start + count as f32 / all as f32 * 50.)
    }
}

/// One of the status lines of `apt`.
fn apt(line: &str) -> Option<f32> {
    let mut parts = line.split(':');
    let start = match parts.next()? {
        "dlstatus" => 0.,
        "pmstatus" => 50.,
        _ => return None,
    };
    let done: f32 = parts.nth(1)?.parse().ok()?;
    Some(start + done.clamp(0., 100.) / 2.)
}

/// What a distribution, or all of Linux, used until a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// The moment and the processor time until then, in seconds.
    pub at: f64,
    pub used: f64,
    /// In bytes, at that moment.
    pub memory: u64,
}

/// How much of the PC is in use: bytes, and a percentage of every processor.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weight {
    pub memory: u64,
    pub cpu: f32,
}

impl Reading {
    /// A line of `watch.sh`: seconds, hundredths of processor time and KB.
    pub fn of(line: &str) -> Option<Self> {
        let mut words = line.strip_prefix("afla:use ")?.split(' ');
        let mut number = || words.next()?.parse::<f64>().ok();
        Some(Self {
            at: number()?,
            used: number()? / 100.,
            memory: number()? as u64 * 1024,
        })
    }

    /// The weight since the reading `before`, on a PC with so many processors.
    pub fn since(&self, before: &Self, processors: u32) -> Option<Weight> {
        let time = (self.at - before.at) * f64::from(processors.max(1));
        (time > 0.).then(|| Weight {
            memory: self.memory,
            cpu: ((self.used - before.used) / time * 100.).clamp(0., 100.) as f32,
        })
    }
}

/// The keyboard layout Linux knows for one of Windows, by the language of its
/// number.
pub fn layout(windows: u32) -> &'static str {
    match windows & 0xffff {
        0x0410 | 0x0810 => "it",
        0x0809 => "gb",
        0x0407 | 0x0c07 => "de",
        0x0807 | 0x100c => "ch",
        0x040c => "fr",
        0x080c | 0x0813 => "be",
        0x0c0c | 0x1009 => "ca",
        0x040a | 0x0c0a => "es",
        0x080a => "latam",
        0x0416 => "br",
        0x0816 => "pt",
        0x0413 => "nl",
        0x0406 => "dk",
        0x0414 | 0x0814 => "no",
        0x041d => "se",
        0x040b => "fi",
        0x0415 => "pl",
        0x0405 => "cz",
        0x041b => "sk",
        0x040e => "hu",
        0x0418 => "ro",
        0x0424 => "si",
        0x041a => "hr",
        0x0408 => "gr",
        0x041f => "tr",
        0x0419 => "ru",
        0x0422 => "ua",
        0x0411 => "jp",
        _ => "us",
    }
}

/// The desktop's first size and its letters: most of a screen of `width` by
/// `height` pixels, seen at `scale`. WSL enlarges its windows only by whole
/// numbers, so the letters do the rest.
pub fn screen(width: f32, height: f32, scale: f32) -> (String, u32) {
    let whole = scale.floor().max(1.);
    // Even numbers, and room for the title and the taskbar.
    let part = |length: f32| ((length / whole * 0.78 / 2.) as u32 * 2).max(480);
    let size = format!("{}x{}", part(width), part(height));
    (size, (96. * scale / whole).round() as u32)
}

/// How curl writes the weight of each address it asked: see `weights`.
pub const WEIGHT_LINE: &str = r"\nafla-size %{urlnum} %{http_code} %header{content-length}\n";

/// Reads those lines among curl's: the place of the address and its bytes.
pub fn weights(said: &str) -> Vec<(usize, u64)> {
    said.lines()
        .filter_map(|line| {
            let mut words = line.trim().strip_prefix("afla-size ")?.split(' ');
            let (at, code) = (words.next()?.parse().ok()?, words.next()?);
            let bytes = words.next()?.parse().ok().filter(|bytes| *bytes > 0)?;
            (code == "200").then_some((at, bytes))
        })
        .collect()
}

/// Microsoft's list, the one `wsl --list --online` reads. Only those WSL
/// installs by itself: the older ones are Store apps, and are there only
/// after their first start.
pub fn online(json: &str) -> Option<Vec<Online>> {
    #[derive(Default, Deserialize)]
    #[serde(rename_all = "PascalCase", default)]
    struct Package {
        url: String,
        sha256: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct Version {
        name: String,
        friendly_name: String,
        /// Those without it are for ARM only.
        amd64_url: Option<Package>,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "PascalCase")]
    struct List {
        modern_distributions: std::collections::BTreeMap<String, Vec<Version>>,
        #[serde(default)]
        default: String,
    }
    let list: List = serde_json::from_str(json).ok()?;
    let mut all: Vec<Online> = list
        .modern_distributions
        .into_values()
        .flatten()
        .filter(|one| valid_name(&one.name))
        .filter_map(|one| {
            let package = one.amd64_url?;
            Some(Online {
                name: one.name,
                title: one.friendly_name,
                bytes: crate::distributions::weight(&package.sha256),
                url: package.url,
                sha: package.sha256,
            })
        })
        .collect();
    // Microsoft's own choice first.
    all.sort_by_key(|one| (one.name != list.default, one.title.to_lowercase()));
    (!all.is_empty()).then_some(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> Facts {
        Facts {
            package: Some("2.7.14.0".into()),
            platform: true,
            virtualization: true,
            hypervisor: true,
            ..Default::default()
        }
    }

    #[test]
    fn one_thing_at_a_time_is_missing() {
        assert_eq!(ready().stage(), Stage::Ready);
        let with = |change: fn(&mut Facts)| {
            let mut facts = ready();
            change(&mut facts);
            facts.stage()
        };
        assert_eq!(with(|f| f.package = None), Stage::Install);
        assert_eq!(with(|f| f.platform = false), Stage::Install);
        assert_eq!(with(|f| f.disabled.push("hns".into())), Stage::Services);
        assert_eq!(with(|f| f.hypervisor = false), Stage::Hypervisor);
        // The component shows only after the restart.
        assert_eq!(
            with(|f| (f.platform, f.restart) = (false, true)),
            Stage::Restart
        );
        assert_eq!(
            with(|f| (f.package, f.virtualization) = (None, false)),
            Stage::Firmware
        );
    }

    #[test]
    fn only_plain_names_reach_the_command_line() {
        for name in ["Ubuntu", "Ubuntu-24.04", "openSUSE-Leap-16.1", "my_linux"] {
            assert!(valid_name(name), "{name}");
        }
        for name in ["", "--shutdown", "a b", "a\"b", "a&b", "è"] {
            assert!(!valid_name(name), "{name}");
        }
    }

    #[test]
    fn limits_change_and_the_rest_of_the_file_stays() {
        let file = "# mine\r\n[wsl2]\r\nmemory = 8GB # half\r\nswap=0\r\n\r\n[experimental]\r\n\
            memory=1\r\nsparseVhd=true\r\n";
        let now = limits(file);
        assert_eq!((now.processors, now.memory), (None, Some(8192)));
        let (count, memory) = (Limit::Processors, Limit::Memory);
        let new = with_limit(file, memory, Some(6144));
        assert_eq!(limits(&new).memory, Some(6144));
        assert_eq!(
            with_limit(&new, count, Some(4)),
            "# mine\r\n[wsl2]\r\nprocessors=4\r\nmemory=6144MB\r\nswap=0\r\n\r\n\
            [experimental]\r\nmemory=1\r\nsparseVhd=true\r\n"
        );
        // Changing one leaves the other as it was written.
        assert!(with_limit(file, count, Some(4)).contains("memory = 8GB # half"));
        let none = with_limit(file, memory, None);
        assert_eq!(limits(&none), Limits::default());
        assert!(none.contains("swap=0") && none.contains("memory=1"));
        // Without a file, and back to none.
        let new = with_limit("", count, Some(2));
        assert_eq!(new, "[wsl2]\r\nprocessors=2\r\n");
        assert_eq!(with_limit(&new, count, None), "");
        assert_eq!(with_limit("", count, None), "");
        assert_eq!(limits("[wsl2]\nmemory=1073741824").memory, Some(1024));
        assert_eq!(limits("[wsl2]\nmemory=lots").memory, None);
    }

    #[test]
    fn memory_goes_from_the_least_to_all_of_it() {
        let all = memories(15_800);
        assert_eq!((all[0], all.last()), (LEAST_MEMORY, Some(&15_800)));
        assert!(all.is_sorted() && all.contains(&8192));
        assert_eq!(memories(2048), [1024, 1536, 2048]);
    }

    #[test]
    fn names_and_passwords_are_one_word_each() {
        for name in ["gio", "mario-2", "a_b"] {
            assert!(valid_user(name), "{name}");
        }
        for name in ["", "2fast", "Mario", "a b", "è", "-x", "a;b", "root"] {
            assert!(!valid_user(name), "{name}");
        }
        assert_eq!(user_like("Mario Rossi 2"), "mariorossi2");
        assert_eq!(user_like("42"), "linux");
        assert_eq!(quoted("it's $x"), r"'it'\''s $x'");
    }

    #[test]
    fn an_installation_says_how_far_it_is() {
        let read = |lines: &[&str]| -> Vec<Option<u8>> {
            let mut steps = Steps::default();
            lines.iter().map(|line| steps.read(line)).collect()
        };
        let apt = [
            "dlstatus:5:50.5:Retrieving file 5 of 9",
            "pmstatus:locales:47.6190:Installing",
            "Setting up locales (2.41)",
            "pmstatus:dpkg-exec:100:x",
        ];
        assert_eq!(read(&apt), [Some(25), Some(73), None, Some(100)]);
        let pacman = [
            " core downloading...",
            "Packages (2) firefox-1  xfwm4-4",
            " firefox-1-x86_64 downloading...",
            " xfwm4-4-x86_64 downloading...",
            "installing firefox...",
            "installing xfwm4...",
            "( 1/12) Reloading system manager configuration...",
        ];
        let said = [None, None, Some(25), Some(50), Some(75), Some(100), None];
        assert_eq!(read(&pacman), said);
        let dnf = [
            "Total size of inbound packages is 210 MiB.",
            "[  1/300] xfwm4-0:4.20.0-1.fc45.x86_64 100% |   1.2 MiB/s | 600.0 KiB",
            "[300/300] firefox-0:146.0-1.fc45.x86_64 100% |  12.2 MiB/s | 80.0 MiB",
            "[  1/302] Verify package files          100% | 214.0   B/s | 300.0   B",
            "[302/302] Installing firefox-0:146.0-1  100% |  80.0 MiB/s | 240.0 MiB",
        ];
        assert_eq!(read(&dnf), [None, Some(0), Some(50), Some(50), Some(100)]);
        let zypper = [
            "Retrieving: xfwm4-4.20.0-2.1.x86_64 (Main Repository (OSS)) (2/4), 600.0 KiB",
            "Retrieving: thunar-4.20-1.1.x86_64 (Main Repository (OSS)) (4/4), 1.2 MiB",
            "(1/4) Installing: xfwm4-4.20.0-2.1.x86_64 [...done]",
            "(4/4) Installing: thunar-4.20-1.1.x86_64 [...done]",
        ];
        assert_eq!(read(&zypper), [Some(25), Some(50), Some(62), Some(100)]);
    }

    #[test]
    fn a_distribution_weighs_what_it_used_meanwhile() {
        let before = Reading::of("afla:use 100.00 5000 204800").unwrap();
        // Two seconds later: one processor of eight busy with it.
        let now = Reading::of("afla:use 102.00 5200 409600").unwrap();
        let weight = now.since(&before, 8).unwrap();
        assert_eq!((weight.memory, weight.cpu), (400 << 20, 12.5));
        assert_eq!(now.since(&now, 8), None);
        assert_eq!(Reading::of("afla:use 1 2"), None);
        assert_eq!(Reading::of("hello"), None);
    }

    #[test]
    fn one_distribution_never_has_more_than_all_of_them() {
        let facts = Facts {
            memory: 16 << 30,
            processors: 8,
            limits: Limits {
                processors: Some(4),
                memory: None,
            },
            ..Default::default()
        };
        assert_eq!(facts.one_choices(Limit::Processors), [1, 2, 3, 4]);
        assert_eq!(facts.one_choices(Limit::Memory).last(), Some(&8192));
        let own = Limits {
            processors: Some(6),
            memory: Some(2048),
        };
        assert_eq!(facts.one_may_use(Limit::Processors, own), 4);
        assert_eq!(facts.one_may_use(Limit::Memory, own), 2048);
        assert_eq!(facts.one_may_use(Limit::Memory, Limits::default()), 8192);
    }

    #[test]
    fn a_desktop_fits_the_screen() {
        assert_eq!(screen(1920., 1080., 1.25), ("1496x842".into(), 120));
        assert_eq!(screen(3840., 2160., 2.), ("1496x842".into(), 96));
        assert_eq!(layout(0x0410), "it");
        // A second Italian layout is still Italian.
        assert_eq!(layout(0x0001_0410), "it");
        assert_eq!(layout(0x0409), "us");
    }

    #[test]
    fn a_weight_is_read_only_from_a_good_answer() {
        let said = "HTTP/1.1 200 OK\r\ncontent-length: 5\r\n\r\nafla-size 1 200 89228801\r\n\
            \nafla-size 0 404 162\n\nafla-size 2 200 \n\nafla-size 3 200 0\n";
        assert_eq!(weights(said), [(1, 89_228_801)]);
    }

    #[test]
    fn docker_keeps_its_own() {
        let named = |name: &str| Distribution {
            name: name.into(),
            ..Default::default()
        };
        assert!(named("docker-desktop-data").owned());
        assert!(named("podman-machine-default").owned());
        assert!(!named("Debian").owned());
    }

    #[test]
    fn microsoft_s_list_is_read() {
        let json = r#"{
            "ModernDistributions": {
                "Debian": [{"Name": "Debian", "FriendlyName": "Debian GNU/Linux", "Default": true,
                    "Amd64Url": {"Url": "https://a", "Sha256": "0x5EC7DC68216E75D1D4"}}],
                "Only arm": [{"Name": "Arm", "FriendlyName": "Arm", "Default": true,
                    "Arm64Url": {"Url": "https://a", "Sha256": "00"}}],
                "Ubuntu": [
                    {"Name": "Ubuntu", "FriendlyName": "Ubuntu", "Default": true, "Amd64Url": {}},
                    {"Name": "bad name", "FriendlyName": "Bad", "Default": false, "Amd64Url": {}}]
            },
            "Default": "Ubuntu",
            "Distributions": [{"Name": "OracleLinux_9_5", "FriendlyName": "Oracle Linux 9.5"}]
        }"#;
        let list = online(json).unwrap();
        // The app knows what this very package weighs, and not the other.
        assert_eq!((list[1].bytes, list[0].bytes), (Some(89_228_801), None));
        assert_eq!(list[1].url, "https://a");
        let names: Vec<String> = list.into_iter().map(|one| one.name).collect();
        assert_eq!(names, ["Ubuntu", "Debian"]);
        assert_eq!(online("<html>"), None);
        assert_eq!(online(r#"{"ModernDistributions": {}}"#), None);
    }
}
