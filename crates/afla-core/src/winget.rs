//! WinGet, the Windows package manager, for the Programs page: the apps the
//! page recommends, and what the `winget` command prints, read into data.
//! No OS calls here (they live in `afla_system::winget`).
//!
//! `winget` has no JSON output: `search` and `list` print a table whose columns
//! are padded with spaces under a header and a line of dashes. Column titles
//! change with the Windows language, so the columns are found by position,
//! never by name.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

/// The Programs page's choices, kept with the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProgramsView {
    /// Show the programs' icons. They are downloaded (from Google's favicon
    /// service, see `favicon_url`) only while this is on; off by default.
    pub icons: bool,
    /// The Startup tab is open (PRD §6.4); it wins over `installed_view`.
    pub startup_view: bool,
    pub startup_filter: crate::startup::StartupFilter,
    pub startup_sort: crate::startup::StartupSort,
    /// The other way round.
    pub startup_reversed: bool,
    /// The page shows the installed programs instead of the catalog.
    pub installed_view: bool,
    /// Which installed programs show (since 28/11/2026).
    pub installed_filter: InstalledFilter,
    /// How the installed programs are laid out (since 28/11/2026).
    pub installed_layout: crate::settings::ViewLayout,
    /// The user accepted, once, the license terms WinGet asks for when
    /// installing and updating (28/11/2026).
    pub terms_accepted: bool,
    /// Pro mode: how programs are installed (Base installs them silently).
    pub install_mode: InstallMode,
    /// How the installed programs are sorted (28/11/2026; also by source and
    /// status since 0.3.0).
    pub installed_sort: InstalledSort,
    /// A second click on the same column turns its order around.
    pub installed_reversed: bool,
    /// The user unticked "look for what stays after uninstalling" (ticked at
    /// first, 29/11/2026); remembered for the next uninstall.
    pub skip_leftovers: bool,
    /// Whether runtimes, drivers, SDKs and codecs show in the list (hidden at
    /// first: the user's choice, 29/11/2026). `show_system` until 0.2.1.
    #[serde(alias = "show_system")]
    pub components: Components,
}

/// What the installed list does with Windows components (`is_system_component`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", from = "SavedComponents")]
pub enum Components {
    #[default]
    Hide,
    Show,
    Only,
}

impl Components {
    pub const ALL: [Self; 3] = [Self::Hide, Self::Show, Self::Only];

    pub fn keeps(self, package: &InstalledPackage) -> bool {
        match self {
            Self::Hide => !package.system,
            Self::Show => true,
            Self::Only => package.system,
        }
    }
}

/// `Components` as saved: until 0.2.1 it was a yes or no.
#[derive(Deserialize)]
#[serde(untagged)]
enum SavedComponents {
    Shown(bool),
    Name(String),
}

impl From<SavedComponents> for Components {
    fn from(saved: SavedComponents) -> Self {
        match saved {
            SavedComponents::Shown(true) => Self::Show,
            SavedComponents::Name(name) if name == "show" => Self::Show,
            SavedComponents::Name(name) if name == "only" => Self::Only,
            _ => Self::Hide,
        }
    }
}

/// How the installed programs are sorted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstalledSort {
    #[default]
    Name,
    /// Biggest first; those whose size Windows doesn't know go last.
    Size,
    /// WinGet, the Store, then the others.
    Origin,
    /// Those with an update first, then by who can update them.
    State,
}

/// Puts the installed programs in order; `size` tells what each takes.
pub fn sort_installed(
    list: &mut [&InstalledPackage],
    sort: InstalledSort,
    reversed: bool,
    size: impl Fn(&str) -> Option<u64>,
) {
    let name = |package: &&InstalledPackage| package.name.to_lowercase();
    match sort {
        InstalledSort::Name => list.sort_by_cached_key(name),
        InstalledSort::Size => list.sort_by_cached_key(|package| {
            let size = size(&package.id).map_or(0, |size| size + 1);
            (std::cmp::Reverse(size), name(package))
        }),
        InstalledSort::Origin => {
            list.sort_by_cached_key(|package| (package.origin as u8, name(package)))
        }
        InstalledSort::State => list.sort_by_cached_key(|package| {
            let current = package.available.is_none();
            (current, package.origin as u8, name(package))
        }),
    }
    if reversed {
        list.reverse();
    }
}

/// How the chosen programs are installed (Pro mode; Base is always silent).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallMode {
    /// With the installer's default options and no windows.
    #[default]
    Silent,
    /// Each installer opens its windows: the user picks folder and options.
    Interactive,
    /// Silent or not, program by program.
    PerProgram,
}

/// Installing a new program, updating or uninstalling an installed one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstallKind {
    Install,
    Update,
    /// Since 28/11/2026.
    Uninstall,
}

/// Programs chosen to install or update, in the order they will go: the order
/// they were picked in, which Pro mode can change (28/11/2026).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChosenList(Vec<(String, String)>);

impl ChosenList {
    pub fn contains(&self, id: &str) -> bool {
        self.position(id).is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Id and name of each, in order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().map(|(id, name)| (id.as_str(), name.as_str()))
    }

    /// Adds `id` at the end, unless it is already there.
    pub fn add(&mut self, id: &str, name: &str) {
        if !self.contains(id) {
            self.0.push((id.to_string(), name.to_string()));
        }
    }

    /// Takes `id` out; says whether it was there.
    pub fn remove(&mut self, id: &str) -> bool {
        let at = self.position(id);
        if let Some(at) = at {
            self.0.remove(at);
        }
        at.is_some()
    }

    /// Adds `id`, or takes it out when it was there.
    pub fn toggle(&mut self, id: &str, name: &str) {
        if !self.remove(id) {
            self.add(id, name);
        }
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }

    /// Keeps only those whose id passes.
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.0.retain(|(id, _)| keep(id));
    }

    /// Empties the list, handing over what it held, in order.
    pub fn take(&mut self) -> Vec<(String, String)> {
        std::mem::take(&mut self.0)
    }

    /// Moves `id` one place up (`-1`) or down (`1`); nothing past the ends.
    pub fn step(&mut self, id: &str, by: isize) {
        if let Some(at) = self.position(id) {
            let to = at.saturating_add_signed(by).min(self.0.len() - 1);
            let item = self.0.remove(at);
            self.0.insert(to, item);
        }
    }

    /// Puts `id` where `target` is (dragged onto it), pushing the others along.
    pub fn move_to(&mut self, id: &str, target: &str) {
        if let (Some(at), Some(to)) = (self.position(id), self.position(target)) {
            let item = self.0.remove(at);
            self.0.insert(to, item);
        }
    }

    fn position(&self, id: &str) -> Option<usize> {
        self.0.iter().position(|(chosen, _)| chosen == id)
    }
}

/// The arguments for `winget` to install or update `id` (the runner adds the
/// "winget" source and turns WinGet's own questions off). The license terms
/// are accepted here: the user agreed to that once, before the first install.
pub fn install_args(kind: InstallKind, id: &str, silent: bool) -> Vec<String> {
    let verb = match kind {
        InstallKind::Install => "install",
        InstallKind::Update => "upgrade",
        InstallKind::Uninstall => "uninstall",
    };
    let mut args = vec![verb, "--id", id, "--exact"];
    // Uninstalling has no package license to accept (WinGet refuses the option).
    if kind != InstallKind::Uninstall {
        args.push("--accept-package-agreements");
    }
    args.push("--accept-source-agreements");
    args.push(if silent { "--silent" } else { "--interactive" });
    args.into_iter().map(str::to_string).collect()
}

/// The source a program comes from: the Microsoft Store's ids are 12 capitals
/// and digits ("9NF8H0H7WMLT"), 14 for the programs from their makers'
/// servers ("XP8CLZL93F5Z4P"); WinGet's own are "Maker.Program".
pub fn source_of(id: &str) -> &'static str {
    let store = |c: char| c.is_ascii_uppercase() || c.is_ascii_digit();
    if matches!(id.len(), 12 | 14) && id.chars().all(store) {
        "msstore"
    } else {
        "winget"
    }
}

/// WinGet's exit codes that still mean the program is where the user wanted:
/// "no newer version to install" (APPINSTALLER_CLI_ERROR_UPDATE_NOT_APPLICABLE),
/// "already installed" (..._PACKAGE_ALREADY_INSTALLED) and "installed, Windows
/// must restart to finish" (..._INSTALL_REBOOT_REQUIRED_TO_FINISH).
pub const INSTALL_DONE_CODES: [u32; 4] = [0, 0x8A15_002B, 0x8A15_0061, 0x8A15_0109];

/// Bytes downloaded and the whole size, from the line WinGet writes beside
/// its progress bar (terminal codes already taken out):
/// "███▒▒▒  15.0 MB /  113 MB". Other lines give `None`.
pub fn download_sizes(line: &str) -> Option<(u64, u64)> {
    let (done, total) = line.trim().rsplit_once(" / ")?;
    let done = size_in_bytes(done)?;
    let total = size_in_bytes(total)?;
    (total > 0.).then(|| (done.min(total) as u64, total as u64))
}

/// The size at the end of `text` ("… 1.50 MB", "3,00 KB") in bytes.
fn size_in_bytes(text: &str) -> Option<f64> {
    let mut parts = text.split_whitespace().rev();
    let unit = parts.next()?;
    let number: f64 = parts.next()?.replace(',', ".").parse().ok()?;
    let factor = match unit.to_ascii_uppercase().as_str() {
        "B" => 1.,
        "KB" => 1024.,
        "MB" => 1024. * 1024.,
        "GB" => 1024. * 1024. * 1024.,
        _ => return None,
    };
    Some(number * factor)
}

/// Which installed programs the page shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstalledFilter {
    /// Those WinGet has a newer version of.
    Updates,
    /// Those WinGet knows and has no newer version of.
    UpToDate,
    /// Every one; also what an older version saved and this one no longer
    /// has (serde takes the last variant for that).
    #[default]
    #[serde(other)]
    All,
}

impl InstalledFilter {
    pub fn keeps(self, package: &InstalledPackage) -> bool {
        match self {
            InstalledFilter::All => true,
            InstalledFilter::Updates => package.available.is_some(),
            InstalledFilter::UpToDate => {
                package.origin == Origin::Winget && package.available.is_none()
            }
        }
    }
}

/// Where an installed program comes from, and so who can update it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Origin {
    /// In WinGet's catalog: WinGet checks it and updates it.
    #[default]
    Winget,
    /// From the Microsoft Store (an app package): the Store updates it.
    Store,
    /// A game of the Epic Games launcher, which updates and removes it.
    Epic,
    /// Installed some other way: neither WinGet nor the Store knows its
    /// versions.
    Elsewhere,
}

/// Words in the names of what other programs need: runtimes, drivers, SDKs,
/// Windows' codecs. Uninstalling them can break those programs.
const SYSTEM_WORDS: &[&str] = &[
    "visual c++",
    "vc++",
    "redistributable",
    "redist",
    "runtime",
    " .net",
    "asp.net",
    "software development kit",
    " sdk ",
    "webview2",
    " driver ",
    "physx",
    "intellisense",
    "msi development tools",
    "universal crt",
    "kits configuration",
    "update health tools",
    "app certification kit",
    " vs_",
    "directx",
    "targeting pack",
    "app host pack",
    "apphost",
    "shared framework",
    "hostfx",
    "gameinput",
    "diagnosticshub",
    "application verifier",
    "winrt",
    "thx spatial",
    "video extension",
    "image extension",
    "media extension",
    "vcpp",
];

/// Whether an installed program is something other programs need (a
/// runtime, a driver, an SDK, a codec): marked, kept out of "Select all",
/// warned about before uninstalling.
pub fn is_system_component(name: &str, id: &str) -> bool {
    // Whole words where it matters: "Paint.NET" is not .NET, and "Display
    // Driver Uninstaller" and "Driver Booster" are programs, not drivers.
    let name = format!(" {} ", name.to_lowercase());
    if name.contains("uninstaller") || name.contains(" booster ") {
        return false;
    }
    let id = id.to_lowercase();
    // Windows' codecs by their package, whatever the language of the name
    // ("Microsoft.RawImageExtension", "Microsoft.AV1VideoExtension").
    let codec = id.starts_with(r"msix\microsoft.") && id.contains("extension");
    codec || SYSTEM_WORDS.iter().any(|word| name.contains(word))
}

/// Groups of the recommended apps, in the order the page shows them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppCategory {
    Browsers,
    Communication,
    Gaming,
    Video,
    Audio,
    Development,
    Ai,
    Utilities,
}

impl AppCategory {
    pub const ALL: [AppCategory; 8] = [
        AppCategory::Browsers,
        AppCategory::Communication,
        AppCategory::Gaming,
        AppCategory::Video,
        AppCategory::Audio,
        AppCategory::Development,
        AppCategory::Ai,
        AppCategory::Utilities,
    ];

    /// Place in `ALL` (and in the translated names).
    pub fn index(self) -> usize {
        self as usize
    }
}

/// An app the Programs page recommends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recommended {
    /// The WinGet package id (checked with `winget show --id <id> -e`).
    pub id: &'static str,
    pub name: &'static str,
    pub category: AppCategory,
    /// The maker's website, for the app's icon when the user turns icons on.
    pub site: &'static str,
    /// The program WinGet installs is under an open source license, the very
    /// build and not only the code it comes from. 7-Zip and NanaZip count:
    /// only their RAR reader has a limit (no making of RAR archives with it).
    pub open_source: bool,
    /// WinGet doesn't have it: `site` is where it is downloaded, and the id is
    /// only for the app.
    pub web: bool,
}

const fn app(
    id: &'static str,
    name: &'static str,
    category: AppCategory,
    site: &'static str,
) -> Recommended {
    Recommended {
        id,
        name,
        category,
        site,
        open_source: false,
        web: false,
    }
}

const fn open(
    id: &'static str,
    name: &'static str,
    category: AppCategory,
    site: &'static str,
) -> Recommended {
    Recommended {
        open_source: true,
        ..app(id, name, category, site)
    }
}

/// Both of those there are, are open source.
const fn web(
    id: &'static str,
    name: &'static str,
    category: AppCategory,
    site: &'static str,
) -> Recommended {
    Recommended {
        web: true,
        ..open(id, name, category, site)
    }
}

/// How many apps the page recommends (their descriptions in the app's
/// translations follow this order).
pub const RECOMMENDED_COUNT: usize = 51;

/// Only for ASUS laptops: shown and suggested only there.
pub const G_HELPER: &str = "seerge.g-helper";

/// Not a program: it opens the Linux page, so it shows only in Pro.
pub const LINUX: &str = "afla.linux";

/// Well-known, free (or free to start) apps. Every id was checked on
/// 26/12/2026 with `winget show --id <id> -e`, each maker's license too
/// (TranslucentTB on 29/12/2026).
pub const RECOMMENDED: [Recommended; RECOMMENDED_COUNT] = {
    use AppCategory::*;
    [
        open(
            "Zen-Team.Zen-Browser",
            "Zen Browser",
            Browsers,
            "https://zen-browser.app/",
        ),
        app(
            "Vivaldi.Vivaldi",
            "Vivaldi",
            Browsers,
            "https://vivaldi.com/",
        ),
        open(
            "Mozilla.Firefox",
            "Firefox",
            Browsers,
            "https://www.firefox.com/",
        ),
        open("Brave.Brave", "Brave", Browsers, "https://brave.com/"),
        app(
            "Google.Chrome",
            "Google Chrome",
            Browsers,
            // google.com would give Google's own icon.
            "https://developer.chrome.com/",
        ),
        app(
            "Discord.Discord",
            "Discord",
            Communication,
            "https://discord.com/",
        ),
        open(
            "Telegram.TelegramDesktop",
            "Telegram",
            Communication,
            "https://telegram.org/",
        ),
        app(
            "TeamSpeakSystems.TeamSpeakClient",
            "TeamSpeak 3",
            Communication,
            "https://www.teamspeak.com/",
        ),
        app(
            "SlackTechnologies.Slack",
            "Slack",
            Communication,
            "https://slack.com/",
        ),
        app("Zoom.Zoom", "Zoom", Communication, "https://zoom.us/"),
        app(
            "Valve.Steam",
            "Steam",
            Gaming,
            "https://store.steampowered.com/",
        ),
        app(
            "EpicGames.EpicGamesLauncher",
            "Epic Games Launcher",
            Gaming,
            "https://store.epicgames.com/",
        ),
        app("GOG.Galaxy", "GOG Galaxy", Gaming, "https://www.gog.com/"),
        app(
            "ElectronicArts.EADesktop",
            "EA app",
            Gaming,
            "https://www.ea.com/",
        ),
        open(
            "VideoLAN.VLC",
            "VLC media player",
            Video,
            "https://www.videolan.org/",
        ),
        app(
            "Daum.PotPlayer",
            "PotPlayer",
            Video,
            "https://potplayer.tv/",
        ),
        // The builds mpv.io points to, with an installer: mpv's own package has
        // none, so nothing in Start.
        open("shinchiro.mpv", "mpv", Video, "https://mpv.io/"),
        web(
            "Concat.Concat",
            "Concat",
            Video,
            "https://concat.standalones.org/",
        ),
        open("SonoraHQ.Sonora", "Sonora", Audio, "https://sonorahq.org/"),
        app(
            "Spotify.Spotify",
            "Spotify",
            Audio,
            "https://www.spotify.com/",
        ),
        app(
            "9PFHDD62MXS1",
            "Apple Music",
            Audio,
            "https://music.apple.com/",
        ),
        app(
            "Amazon.Music",
            "Amazon Music",
            Audio,
            "https://music.amazon.com/",
        ),
        open("ZedIndustries.Zed", "Zed", Development, "https://zed.dev/"),
        app(
            "Microsoft.VisualStudioCode",
            "Visual Studio Code",
            Development,
            "https://code.visualstudio.com/",
        ),
        open(
            "Anomaly.OpenCode.Desktop",
            "OpenCode",
            Development,
            "https://opencode.ai/",
        ),
        open("Git.Git", "Git", Development, "https://git-scm.com/"),
        app(
            "Docker.DockerDesktop",
            "Docker Desktop",
            Development,
            "https://www.docker.com/",
        ),
        open(
            "Microsoft.PowerShell",
            "PowerShell 7",
            Development,
            "https://learn.microsoft.com/powershell/",
        ),
        app(
            LINUX,
            "Linux",
            Development,
            "https://learn.microsoft.com/windows/wsl/",
        ),
        app("Anthropic.Claude", "Claude", Ai, "https://claude.ai/"),
        app("OpenAI.ChatGPT", "ChatGPT", Ai, "https://chatgpt.com/"),
        app("Anysphere.Cursor", "Cursor", Ai, "https://cursor.com/"),
        app(
            "GitHub.CopilotApp",
            "GitHub Copilot",
            Ai,
            "https://github.com/",
        ),
        open("Ollama.Ollama", "Ollama", Ai, "https://ollama.com/"),
        open("UnslothAI.Unsloth", "Unsloth", Ai, "https://unsloth.ai/"),
        app("Obsidian.Obsidian", "Obsidian", Ai, "https://obsidian.md/"),
        app(
            "Notion.Notion",
            "Notion",
            Utilities,
            "https://www.notion.com/",
        ),
        // WinGet has the build with code under Bitwarden's own license.
        app(
            "Bitwarden.Bitwarden",
            "Bitwarden",
            Utilities,
            "https://bitwarden.com/",
        ),
        open(
            "Proton.ProtonVPN",
            "Proton VPN",
            Utilities,
            "https://protonvpn.com/",
        ),
        open(
            "M2Team.NanaZip",
            "NanaZip",
            Utilities,
            "https://github.com/M2Team",
        ),
        open("7zip.7zip", "7-Zip", Utilities, "https://7-zip.org/"),
        app(
            "RARLab.WinRAR",
            "WinRAR",
            Utilities,
            "https://www.win-rar.com/",
        ),
        open(
            "Microsoft.PowerToys",
            "PowerToys",
            Utilities,
            "https://learn.microsoft.com/windows/powertoys/",
        ),
        open(
            "CharlesMilette.TranslucentTB",
            "TranslucentTB",
            Utilities,
            "https://translucenttb.github.io/",
        ),
        app(
            "voidtools.Everything",
            "Everything",
            Utilities,
            "https://www.voidtools.com/",
        ),
        open(
            "qBittorrent.qBittorrent",
            "qBittorrent",
            Utilities,
            "https://www.qbittorrent.org/",
        ),
        app("9N7JSXC1SJK6", "Blip", Utilities, "https://blip.net/"),
        app(
            "OPAutoClicker.OPAutoClicker",
            "OP Auto Clicker",
            Utilities,
            "https://www.opautoclicker.com/",
        ),
        app(
            "9PFXXSHC64H3",
            "Raycast",
            Utilities,
            "https://www.raycast.com/",
        ),
        web(
            "ArtCraft.Launcher",
            "ArtCraft Launcher",
            Utilities,
            "https://getartcraft.com/apps",
        ),
        open(G_HELPER, "G-Helper", Utilities, "https://g-helper.com/"),
    ]
};

/// The recommended app with this id, if any (ids compare without case, as WinGet does).
pub fn recommended(id: &str) -> Option<&'static Recommended> {
    RECOMMENDED
        .iter()
        .find(|app| app.id.eq_ignore_ascii_case(id))
}

/// A package as `winget search` or `winget list` shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub id: String,
    pub version: String,
}

/// Width of a character on the console: East Asian wide characters take two
/// columns, and WinGet pads the table by columns, not by characters.
fn char_width(c: char) -> usize {
    let code = c as u32;
    let wide = matches!(
        code,
        0x1100..=0x115F
            | 0x2E80..=0x303E
            | 0x3041..=0x33FF
            | 0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0xA000..=0xA4CF
            | 0xAC00..=0xD7A3
            | 0xF900..=0xFAFF
            | 0xFE30..=0xFE4F
            | 0xFF00..=0xFF60
            | 0xFFE0..=0xFFE6
            | 0x1F300..=0x1F64F
            | 0x20000..=0x3FFFD
    );
    if wide { 2 } else { 1 }
}

/// The text between two console columns of a line (`end` None = to the end).
fn columns(line: &str, start: usize, end: Option<usize>) -> String {
    let mut column = 0;
    let mut text = String::new();
    for c in line.chars() {
        if end.is_some_and(|end| column >= end) {
            break;
        }
        if column >= start {
            text.push(c);
        }
        column += char_width(c);
    }
    text.trim().to_string()
}

/// Reads a `winget` table into rows of cells. What comes before the header
/// (progress spinners, messages) and lines after the table that aren't rows
/// ("<additional entries truncated…>") are left out.
pub fn parse_table(text: &str) -> Vec<Vec<String>> {
    // A spinner rewrites its line with carriage returns: keep what was written last.
    let lines: Vec<&str> = text
        .split('\n')
        .map(|line| {
            let line = line.trim_end_matches('\r');
            line.rsplit('\r').next().unwrap_or(line)
        })
        .collect();
    let Some(dashes) = lines.iter().enumerate().position(|(index, line)| {
        index > 0
            && line.len() >= 3
            && line.trim_end().chars().all(|c| c == '-')
            && !lines[index - 1].trim().is_empty()
    }) else {
        return Vec::new();
    };
    // Each column starts where a title starts.
    let header = lines[dashes - 1];
    let mut starts = Vec::new();
    let mut column = 0;
    let mut previous = ' ';
    for c in header.chars() {
        if c != ' ' && previous == ' ' {
            starts.push(column);
        }
        previous = c;
        column += char_width(c);
    }
    if starts.len() < 2 {
        return Vec::new();
    }
    lines[dashes + 1..]
        .iter()
        .filter(|line| !line.trim().is_empty() && !line.starts_with('<'))
        .map(|line| {
            (0..starts.len())
                .map(|index| columns(line, starts[index], starts.get(index + 1).copied()))
                .collect()
        })
        .collect()
}

/// Packages from the output of `winget search` or `winget list` (columns
/// name, id, version first). Rows whose id WinGet cut short ("…") are left out:
/// they couldn't be found again by id.
pub fn parse_packages(text: &str) -> Vec<Package> {
    parse_table(text)
        .into_iter()
        .filter_map(|row| {
            let mut cells = row.into_iter();
            let name = cells.next()?;
            let id = cells.next()?;
            let version = cells.next().unwrap_or_default();
            let usable = !id.is_empty() && !id.contains('…') && !id.contains(' ');
            usable.then_some(Package { name, id, version })
        })
        .collect()
}

/// Ids of the installed packages (lowercase), from `winget list`.
pub fn installed_ids(text: &str) -> HashSet<String> {
    parse_packages(text)
        .into_iter()
        .map(|package| package.id.to_lowercase())
        .collect()
}

/// An installed program as `winget list` shows it: every program Windows
/// lists (since 29/11/2026, not only those in WinGet's catalog), and the
/// newer version WinGet offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledPackage {
    pub name: String,
    /// WinGet's id ("Discord.Discord"), or Windows' own entry for the others:
    /// "ARP\Machine\X64\<uninstall key>", "MSIX\<package full name>"; a game of
    /// the Epic Games launcher, which WinGet doesn't list: "EPIC\<its id>".
    pub id: String,
    pub version: String,
    /// A newer version WinGet can install ("Available" column), if any.
    pub available: Option<String>,
    pub origin: Origin,
    /// Something other programs need (see `is_system_component`).
    pub system: bool,
    /// Who makes it, as Windows' own entry says (empty: unknown).
    pub publisher: String,
}

/// Tells which programs of the catalog are installed. WinGet doesn't recognize
/// every installed program: Discord, for example, is listed as
/// "ARP\User\X64\Discord", not as "Discord.Discord". Those are found by name
/// and maker.
#[derive(Clone, Debug, Default)]
pub struct InstalledIndex {
    /// Every id, lowercase; those that end with a version also without it
    /// ("openjs.nodejs.24" and "openjs.nodejs").
    ids: HashSet<String>,
    /// What WinGet didn't recognize: plain name to who makes it (the maker and
    /// the id, letters and digits only).
    others: HashMap<String, String>,
}

impl InstalledIndex {
    pub fn new(list: &[InstalledPackage]) -> Self {
        let mut index = Self::default();
        // A game is not a program of the catalog, even with the same name.
        for package in list.iter().filter(|one| one.origin != Origin::Epic) {
            let id = package.id.to_lowercase();
            if package.origin == Origin::Winget {
                let base = id.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
                if base.len() < id.len() && id[base.len()..].starts_with('.') {
                    index.ids.insert(base.to_string());
                }
            } else {
                let makers = index.others.entry(plain_name(&package.name)).or_default();
                makers.push_str(&squeeze(&package.publisher));
                makers.push(' ');
                makers.push_str(&squeeze(id.rsplit('\\').next().unwrap_or_default()));
                makers.push(' ');
            }
            index.ids.insert(id);
        }
        index
    }

    /// Every id, lowercase.
    pub fn ids(&self) -> &HashSet<String> {
        &self.ids
    }

    /// Whether the catalog's program `id`, called `name`, is installed.
    pub fn contains(&self, id: &str, name: &str) -> bool {
        let id = id.to_lowercase();
        if self.ids.contains(id.trim_end_matches(".lts")) || self.ids.contains(&id) {
            return true;
        }
        let maker = squeeze(id.split('.').next().unwrap_or_default());
        !maker.is_empty()
            && self
                .others
                .get(&plain_name(name))
                .is_some_and(|makers| makers.contains(&maker))
    }
}

/// Letters and digits only, lowercase.
fn squeeze(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// A program's name without version, architecture and what is in brackets:
/// "qBittorrent 5.1.2 (64-bit)" is "qbittorrent".
fn plain_name(name: &str) -> String {
    let mut depth = 0;
    let open: String = name
        .chars()
        .filter(|c| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => return depth <= 0,
            }
            false
        })
        .collect();
    open.split_whitespace()
        .filter(|word| {
            let word = word.to_lowercase();
            let number = word.trim_start_matches('v');
            let version = number.starts_with(|c: char| c.is_ascii_digit()) && number.contains('.');
            !version
                && !matches!(
                    word.as_str(),
                    "x64" | "x86" | "64-bit" | "32-bit" | "version" | "versione"
                )
        })
        .map(squeeze)
        .collect()
}

impl InstalledPackage {
    /// The package full name of a Store app ("MSIX\<full name>").
    pub fn package_full_name(&self) -> Option<&str> {
        self.id.strip_prefix("MSIX\\")
    }
}

/// The family name of a Store package from its full name (name and
/// publisher, without version, architecture and resource):
/// "Microsoft.WindowsCalculator_11.2607.0.0_x64__8wekyb3d8bbwe" →
/// "Microsoft.WindowsCalculator_8wekyb3d8bbwe".
pub fn package_family(full_name: &str) -> Option<String> {
    let (name, rest) = full_name.split_once('_')?;
    let publisher = rest.rsplit('_').next()?;
    (!name.is_empty() && !publisher.is_empty()).then(|| format!("{name}_{publisher}"))
}

/// The installed programs from `winget list` (every source): name, id,
/// version, then the newer version WinGet has (a column that shows only when
/// some program has one) and the source ("winget", "msstore", or nothing for
/// what Windows lists by itself). The columns' titles change with Windows'
/// language, so the source is told by its value. Windows' own ids may hold
/// spaces ("ARP\Machine\X64\Steam App 1172470"); a name cut with "…" is not
/// an id WinGet takes back.
pub fn parse_installed(text: &str) -> Vec<InstalledPackage> {
    parse_table(text)
        .into_iter()
        .filter_map(|row| {
            let mut cells = row.into_iter();
            let name = cells.next()?;
            let id = cells.next()?;
            let version = cells.next().unwrap_or_default();
            let rest: Vec<String> = cells.filter(|cell| !cell.is_empty()).collect();
            let source = rest
                .iter()
                .find(|cell| cell.as_str() == "winget" || cell.as_str() == "msstore");
            let available = rest
                .iter()
                .find(|cell| {
                    Some(*cell) != source && cell.starts_with(|c: char| c.is_ascii_digit())
                })
                .cloned();
            let origin = match source.map(String::as_str) {
                Some("winget") => Origin::Winget,
                Some(_) => Origin::Store,
                None if id.starts_with("MSIX\\") => Origin::Store,
                None => Origin::Elsewhere,
            };
            let usable = !id.is_empty() && !id.contains('…');
            usable.then(|| InstalledPackage {
                system: is_system_component(&name, &id),
                name,
                id,
                version,
                available,
                origin,
                publisher: String::new(),
            })
        })
        .collect()
}

/// Whether WinGet's name for an installed program and the name in Windows'
/// "Installed apps" are the same program (WinGet cuts long names with "…").
pub fn same_program(winget_name: &str, windows_name: &str) -> bool {
    let winget = winget_name.trim().to_lowercase();
    let windows = windows_name.trim().to_lowercase();
    match winget.strip_suffix('…') {
        Some(start) => !start.is_empty() && windows.starts_with(start.trim_end()),
        None => winget == windows,
    }
}

/// The website in the output of `winget show`: the "Homepage" line, else the
/// publisher's, else the first web address of the package's own lines.
pub fn homepage(show: &str) -> Option<String> {
    let mut found: Vec<(String, String)> = Vec::new();
    for line in show.lines() {
        // Indented lines belong to sections (installer, release notes).
        if line.starts_with(' ') || line.starts_with('\t') {
            continue;
        }
        if let Some((label, value)) = line.split_once(": ") {
            let value = value.trim();
            if value.starts_with("https://") || value.starts_with("http://") {
                found.push((label.trim().to_lowercase(), value.to_string()));
            }
        }
    }
    let pick = |words: &[&str]| {
        found
            .iter()
            .find(|(label, _)| words.iter().any(|word| label.contains(word)))
            .map(|(_, url)| url.clone())
    };
    pick(&["homepage", "home page"])
        .or_else(|| pick(&["publisher url"]))
        .or_else(|| found.first().map(|(_, url)| url.clone()))
}

/// The address that asks Google's favicon service for a site's icon.
/// Used only when the user turned "Show icons" on.
pub fn favicon_url(site: &str) -> String {
    let mut encoded = String::new();
    for byte in site.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char)
            }
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    format!("https://www.google.com/s2/favicons?sz=64&domain_url={encoded}")
}

/// File name of a package's icon in the icon cache: the id in lowercase,
/// with anything that isn't a letter, a digit, a dot or a dash made safe.
pub fn icon_file_name(id: &str) -> String {
    let safe: String = id
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '.' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{safe}.png")
}

/// Icons in the cache to delete: those of programs that are neither
/// recommended nor installed (they were only seen in a search).
pub fn icons_to_remove(files: &[String], installed: &HashSet<String>) -> Vec<String> {
    let keep: HashSet<String> = RECOMMENDED
        .iter()
        .map(|app| icon_file_name(app.id))
        .chain(installed.iter().map(|id| icon_file_name(id)))
        .collect();
    files
        .iter()
        .filter(|file| file.ends_with(".png") && !keep.contains(*file))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_store_app_comes_from_the_store() {
        assert_eq!(source_of("XP8CLZL93F5Z4P"), "msstore");
        assert_eq!(source_of("9NF8H0H7WMLT"), "msstore");
        assert_eq!(source_of("Orbmu2k.nvidiaProfileInspector"), "winget");
        assert_eq!(source_of("RARLAB.WinRAR"), "winget");
    }

    #[test]
    fn install_and_update_ask_for_one_exact_program() {
        let install = install_args(InstallKind::Install, "Mozilla.Firefox", true);
        assert_eq!(
            install[..4],
            ["install", "--id", "Mozilla.Firefox", "--exact"]
        );
        assert!(install.contains(&"--silent".to_string()));
        assert!(install.contains(&"--accept-package-agreements".to_string()));
        let update = install_args(InstallKind::Update, "Git.Git", false);
        assert_eq!(update[0], "upgrade");
        assert!(update.contains(&"--interactive".to_string()));
        assert!(!update.contains(&"--silent".to_string()));
        let remove = install_args(InstallKind::Uninstall, "Git.Git", true);
        assert_eq!(remove[0], "uninstall");
        assert!(remove.contains(&"--silent".to_string()));
        assert!(!remove.contains(&"--accept-package-agreements".to_string()));
    }

    #[test]
    fn chosen_programs_keep_the_order_they_were_picked_in() {
        let ids = |list: &ChosenList| {
            list.iter()
                .map(|(id, _)| id.to_string())
                .collect::<Vec<_>>()
        };
        let mut list = ChosenList::default();
        list.toggle("Notion.Notion", "Notion");
        list.toggle("Brave.Brave", "Brave");
        list.add("Notion.Notion", "Notion");
        assert_eq!(ids(&list), ["Notion.Notion", "Brave.Brave"]);
        list.toggle("Notion.Notion", "Notion");
        assert_eq!(ids(&list), ["Brave.Brave"]);
        list.add("7zip.7zip", "7-Zip");
        list.add("Git.Git", "Git");
        // Up and down by one; nothing moves past either end.
        list.step("Git.Git", -1);
        assert_eq!(ids(&list), ["Brave.Brave", "Git.Git", "7zip.7zip"]);
        list.step("Brave.Brave", -1);
        list.step("7zip.7zip", 1);
        assert_eq!(ids(&list), ["Brave.Brave", "Git.Git", "7zip.7zip"]);
        // Dragged onto another: takes its place.
        list.move_to("7zip.7zip", "Brave.Brave");
        assert_eq!(ids(&list), ["7zip.7zip", "Brave.Brave", "Git.Git"]);
        list.move_to("7zip.7zip", "Git.Git");
        assert_eq!(ids(&list), ["Brave.Brave", "Git.Git", "7zip.7zip"]);
        assert_eq!(list.take().len(), 3);
        assert!(list.is_empty());
    }

    #[test]
    fn the_download_sizes_are_read_from_the_bar() {
        const MB: u64 = 1024 * 1024;
        // As WinGet 1.29 writes it: the size padded to four characters.
        assert_eq!(
            download_sizes("  ███▒▒▒  15.0 MB /  113 MB"),
            Some((15 * MB, 113 * MB))
        );
        assert_eq!(download_sizes("1024 KB /  113 MB"), Some((MB, 113 * MB)));
        // A comma for decimals is read too.
        assert_eq!(
            download_sizes("  ███  512 KB / 1,00 MB"),
            Some((MB / 2, MB))
        );
        assert_eq!(
            download_sizes("Download di https://example.com/setup.exe"),
            None
        );
        assert_eq!(download_sizes("Installazione riuscita"), None);
        assert_eq!(download_sizes(""), None);
    }

    #[test]
    fn some_winget_errors_still_mean_done() {
        assert!(INSTALL_DONE_CODES.contains(&0));
        assert!(INSTALL_DONE_CODES.contains(&0x8A15_002B));
        assert!(!INSTALL_DONE_CODES.contains(&0x8A15_0014));
    }

    #[test]
    fn filters_saved_by_an_older_version_read_as_all() {
        let filter: InstalledFilter = serde_json::from_str("\"from_store\"").unwrap();
        assert_eq!(filter, InstalledFilter::All);
    }

    #[test]
    fn installed_filter_keeps_the_right_programs() {
        let package = |available: Option<&str>| InstalledPackage {
            name: "App".into(),
            id: "Some.App".into(),
            version: "1.0".into(),
            available: available.map(str::to_string),
            origin: Origin::Winget,
            system: false,
            publisher: String::new(),
        };
        let old = package(Some("2.0"));
        let current = package(None);
        assert!(InstalledFilter::All.keeps(&old) && InstalledFilter::All.keeps(&current));
        assert!(InstalledFilter::Updates.keeps(&old));
        assert!(!InstalledFilter::Updates.keeps(&current));
        assert!(InstalledFilter::UpToDate.keeps(&current));
        assert!(!InstalledFilter::UpToDate.keeps(&old));
    }

    const SEARCH: &str = "Name                                                               Id                                       Version\r\n\
-------------------------------------------------------------------------------------------------------------------------\r\n\
Visual D - Visual Studio Integration of the D Programming Language Dlang.VisualD                            1.5.0\r\n\
Microsoft Visual Studio Code                                       Microsoft.VisualStudioCode               1.148.0\r\n\
Visual Studio Professional 2019                                    Microsoft.VisualStudio.2019.Professional 16.11.63\r\n\
<additional entries truncated due to result limit>\r\n";

    #[test]
    fn reads_a_search_table() {
        let found = parse_packages(SEARCH);
        assert_eq!(found.len(), 3);
        assert_eq!(found[1].name, "Microsoft Visual Studio Code");
        assert_eq!(found[1].id, "Microsoft.VisualStudioCode");
        assert_eq!(found[1].version, "1.148.0");
        // The id fills its column: one space before the version.
        assert_eq!(found[2].id, "Microsoft.VisualStudio.2019.Professional");
        assert_eq!(found[2].version, "16.11.63");
    }

    #[test]
    fn skips_spinners_and_messages_before_the_table() {
        let text = format!("\r   - \r   \\ \r   | \r{SEARCH}");
        assert_eq!(parse_packages(&text).len(), 3);
        let localized = "Nome      ID              Versione\n\
-----------------------------------\n\
Firefox   Mozilla.Firefox 160.0.1\n";
        assert_eq!(parse_packages(localized)[0].id, "Mozilla.Firefox");
    }

    #[test]
    fn no_table_means_no_packages() {
        assert!(parse_packages("No package found matching input criteria.\r\n").is_empty());
        assert!(parse_packages("").is_empty());
    }

    #[test]
    fn wide_characters_take_two_columns() {
        // "微信" is 4 columns wide (2 characters), so its id still starts at column 10.
        let text = "Name      Id              Version\n\
----------------------------------\n\
微信      Tencent.WeChat  4.0\n";
        let found = parse_packages(text);
        assert_eq!(found[0].name, "微信");
        assert_eq!(found[0].id, "Tencent.WeChat");
        assert_eq!(found[0].version, "4.0");
    }

    #[test]
    fn ids_cut_short_are_left_out() {
        let text = "Name   Id          Version\n\
--------------------------\n\
App    Some.Very.L… 1.0\n\
Other  Other.App   2.0\n";
        let found = parse_packages(text);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].id, "Other.App");
    }

    #[test]
    fn installed_ids_are_lowercase() {
        let list = "Name        Id                    Version   Available\n\
------------------------------------------------------\n\
HWiNFO® 64  REALiX.HWiNFO         8.48      8.60\n\
Discord     Discord.Discord       1.0.9270\n";
        let ids = installed_ids(list);
        assert!(ids.contains("realix.hwinfo"));
        assert!(ids.contains("discord.discord"));
    }

    #[test]
    fn installed_programs_and_their_updates() {
        let list = "Name        Id                    Version   Available\n\
------------------------------------------------------\n\
HWiNFO® 64  REALiX.HWiNFO         8.48      8.60\n\
Discord     Discord.Discord       1.0.9270\n";
        let found = parse_installed(list);
        assert_eq!(found[0].available.as_deref(), Some("8.60"));
        assert_eq!(found[1].available, None);
        assert_eq!(found[1].version, "1.0.9270");
        assert!(same_program("HWiNFO® 64", "hwinfo® 64"));
        assert!(same_program(
            "Microsoft Visual C++ 2015-2022 Redist…",
            "Microsoft Visual C++ 2015-2022 Redistributable (x64)"
        ));
        assert!(!same_program("Discord", "Discord PTB"));
    }

    #[test]
    fn every_installed_program_and_where_it_comes_from() {
        // As `winget list` writes it with every source (titles in Italian).
        let row = |name: &str, id: &str, version: &str, available: &str, source: &str| {
            format!("{name:<28}{id:<66}{version:<13}{available:<12}{source}\n")
        };
        let list = [
            row("Nome", "Id", "Versione", "Disponibile", "Origine"),
            format!("{}\n", "-".repeat(130)),
            row(
                "App Installer",
                "Microsoft.AppInstaller",
                "1.29.379.0",
                "1.29.380",
                "winget",
            ),
            row(
                "Apex Legends",
                r"ARP\Machine\X64\Steam App 1172470",
                "Unknown",
                "",
                "",
            ),
            row(
                "Calcolatrice Windows",
                r"MSIX\Microsoft.WindowsCalculator_11.2607.0.0_x64__8wekyb3d8bbwe",
                "11.2607.0.0",
                "",
                "",
            ),
            row("Discord", "Discord.Discord", "1.0.9270", "", "winget"),
            row(
                "Microsoft Visual C++ 2022",
                r"ARP\Machine\X64\{1234}",
                "14.44",
                "",
                "",
            ),
        ]
        .concat();
        let found = parse_installed(&list);
        assert_eq!(found.len(), 5, "{found:#?}");
        assert_eq!(found[0].available.as_deref(), Some("1.29.380"));
        assert_eq!(found[0].origin, Origin::Winget);
        assert_eq!(found[1].id, r"ARP\Machine\X64\Steam App 1172470");
        assert_eq!(found[1].origin, Origin::Elsewhere);
        assert_eq!(found[1].available, None);
        assert_eq!(found[2].origin, Origin::Store);
        assert_eq!(
            found[2]
                .package_full_name()
                .and_then(package_family)
                .as_deref(),
            Some("Microsoft.WindowsCalculator_8wekyb3d8bbwe")
        );
        assert_eq!(found[3].available, None, "the source is not a version");
        assert_eq!(found[3].origin, Origin::Winget);
        assert!(found[4].system);
        assert!(!found[0].system && !found[3].system);
        assert!(
            !InstalledFilter::UpToDate.keeps(&found[1]),
            "its version is not known"
        );
        assert!(is_system_component(
            "NVIDIA Driver grafico 596.21",
            r"ARP\Machine\X64\{1}"
        ));
        assert!(is_system_component(
            "Estensione immagini Raw",
            r"MSIX\Microsoft.RawImageExtension_2.5.42.0_x64__8wekyb3d8bbwe"
        ));
        for name in [
            "Visual Studio Code",
            "Any Driver Uninstaller",
            "Paint.NET",
            "NVIDIA App",
        ] {
            assert!(!is_system_component(name, "Some.Id"), "{name}");
        }
        for name in [
            "Microsoft .NET SDK 8.0.428 (x64)",
            "Windows SDK AddOn",
            "vs_CoreEditorFonts",
            "Microsoft XNA Framework Redistributable 4.0 Refresh",
        ] {
            assert!(is_system_component(name, "Some.Id"), "{name}");
        }
    }

    fn installed(name: &str, id: &str, publisher: &str, origin: Origin) -> InstalledPackage {
        InstalledPackage {
            name: name.into(),
            id: id.into(),
            version: String::new(),
            available: None,
            origin,
            system: false,
            publisher: publisher.into(),
        }
    }

    #[test]
    fn programs_winget_does_not_recognize_count_as_installed() {
        use Origin::{Elsewhere, Store, Winget};
        let index = InstalledIndex::new(&[
            installed(
                "Discord",
                r"ARP\User\X64\Discord",
                "Discord Inc.",
                Elsewhere,
            ),
            installed(
                "qBittorrent 5.1.2 (64-bit)",
                r"ARP\Machine\X64\qBittorrent",
                "The qBittorrent project",
                Elsewhere,
            ),
            installed(
                "Zed",
                r"MSIX\ZedIndustries.Zed_1.0.0.0_neutral__x",
                "",
                Store,
            ),
            installed("Node.js", "OpenJS.NodeJS.24", "", Winget),
            installed("Notes", r"ARP\User\X64\Notes", "Somebody", Elsewhere),
        ]);
        assert!(index.contains("Discord.Discord", "Discord"));
        assert!(index.contains("qBittorrent.qBittorrent", "qBittorrent"));
        assert!(index.contains("ZedIndustries.Zed", "Zed"));
        assert!(index.contains("OpenJS.NodeJS.LTS", "Node.js"));
        assert!(index.contains("openjs.nodejs.24", "Node.js"));
        assert!(!index.contains("Discord.Discord.PTB", "Discord PTB"));
        assert!(!index.contains("Another.Notes", "Notes"), "another maker");
    }

    #[test]
    fn the_installed_list_sorts_by_every_column() {
        use Origin::{Elsewhere, Store, Winget};
        let mut new = installed("b", "B", "", Winget);
        new.available = Some("2".into());
        let list = [
            installed("a", "A", "", Elsewhere),
            new,
            installed("C", "C", "", Winget),
            installed("d", "D", "", Store),
        ];
        let sorted = |sort, reversed| {
            let mut shown: Vec<_> = list.iter().collect();
            sort_installed(&mut shown, sort, reversed, |id| match id {
                "C" => Some(5),
                "D" => Some(9),
                _ => None,
            });
            shown.iter().map(|p| p.id.as_str()).collect::<String>()
        };
        assert_eq!(sorted(InstalledSort::Name, false), "ABCD");
        assert_eq!(sorted(InstalledSort::Name, true), "DCBA");
        assert_eq!(sorted(InstalledSort::Size, false), "DCAB");
        assert_eq!(sorted(InstalledSort::Origin, false), "BCDA");
        assert_eq!(sorted(InstalledSort::State, false), "BCDA");
    }

    #[test]
    fn the_old_choice_about_components_still_reads() {
        let view = |json: &str| {
            serde_json::from_str::<ProgramsView>(json)
                .unwrap()
                .components
        };
        assert_eq!(view(r#"{"show_system":true}"#), Components::Show);
        assert_eq!(view(r#"{"show_system":false}"#), Components::Hide);
        let saved = serde_json::to_string(&ProgramsView {
            components: Components::Only,
            ..ProgramsView::default()
        });
        assert_eq!(view(&saved.unwrap()), Components::Only);
    }

    #[test]
    fn finds_the_homepage_in_show() {
        let show = "Found Mozilla Firefox (en-US) [Mozilla.Firefox]\n\
Version: 160.0.1\n\
Publisher: Mozilla\n\
Publisher Url: https://www.mozilla.org/\n\
Homepage: https://www.mozilla.org/firefox/\n\
Installer:\n  Installer Url: https://download.example/setup.exe\n";
        assert_eq!(
            homepage(show).as_deref(),
            Some("https://www.mozilla.org/firefox/")
        );
        let no_homepage = "Publisher Url: https://brave.com\nLicense Url: https://x.example/l\n";
        assert_eq!(homepage(no_homepage).as_deref(), Some("https://brave.com"));
        assert_eq!(homepage("Version: 1.0\n"), None);
    }

    #[test]
    fn favicon_address_is_encoded() {
        assert_eq!(
            favicon_url("https://brave.com/"),
            "https://www.google.com/s2/favicons?sz=64&domain_url=https%3A%2F%2Fbrave.com%2F"
        );
    }

    #[test]
    fn icon_names_are_safe_file_names() {
        assert_eq!(
            icon_file_name("Notepad++.Notepad++"),
            "notepad__.notepad__.png"
        );
        assert_eq!(icon_file_name("..\\x/y"), ".._x_y.png");
    }

    #[test]
    fn only_icons_of_programs_seen_in_a_search_are_removed() {
        let installed: HashSet<String> = ["discord.discord".to_string()].into();
        let files = vec![
            icon_file_name("Mozilla.Firefox"),
            icon_file_name("Discord.Discord"),
            icon_file_name("Some.Searched"),
            "notes.txt".to_string(),
        ];
        assert_eq!(
            icons_to_remove(&files, &installed),
            [icon_file_name("Some.Searched")]
        );
    }

    #[test]
    fn recommended_apps_are_unique_and_complete() {
        let ids: HashSet<String> = RECOMMENDED
            .iter()
            .map(|app| app.id.to_lowercase())
            .collect();
        assert_eq!(ids.len(), RECOMMENDED_COUNT);
        for category in AppCategory::ALL {
            assert!(RECOMMENDED.iter().any(|app| app.category == category));
        }
        assert!(
            RECOMMENDED
                .iter()
                .all(|app| app.site.starts_with("https://"))
        );
        assert_eq!(
            recommended("mozilla.firefox").map(|app| app.name),
            Some("Firefox")
        );
    }
}
