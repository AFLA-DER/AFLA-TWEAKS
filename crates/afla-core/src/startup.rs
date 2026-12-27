//! Programs › Startup (PRD §6.4): what Task Manager lists under "Startup
//! apps", and the on/off state Windows keeps in `StartupApproved`.

use serde::{Deserialize, Serialize};

/// Where an entry comes from. Each has its own `StartupApproved` key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupSource {
    /// `HKCU\...\Run`.
    UserRun,
    /// `HKLM\...\Run`.
    MachineRun,
    /// `HKLM\SOFTWARE\WOW6432Node\...\Run` (32-bit programs).
    MachineRun32,
    /// The user's Startup folder.
    UserFolder,
    /// The Startup folder of all users.
    CommonFolder,
}

impl StartupSource {
    pub const ALL: [Self; 5] = [
        Self::UserRun,
        Self::MachineRun,
        Self::MachineRun32,
        Self::UserFolder,
        Self::CommonFolder,
    ];

    /// Only the user's own account: shown in Base, changed without admin.
    pub fn is_user(self) -> bool {
        matches!(self, Self::UserRun | Self::UserFolder)
    }

    /// The subkey under `...\Explorer\StartupApproved` that holds the state.
    pub fn approved_subkey(self) -> &'static str {
        match self {
            Self::UserRun | Self::MachineRun => "Run",
            Self::MachineRun32 => "Run32",
            Self::UserFolder | Self::CommonFolder => "StartupFolder",
        }
    }
}

/// One startup entry as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupEntry {
    pub source: StartupSource,
    /// Registry value name, or the file name in the Startup folder.
    pub name: String,
    /// The command line, or the file's full path.
    pub command: String,
    pub enabled: bool,
    /// Under the Windows folder and made by Microsoft (PRD §6.4).
    pub windows: bool,
}

/// What a backup keeps of one entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupState {
    pub source: StartupSource,
    pub name: String,
    pub enabled: bool,
}

impl StartupEntry {
    pub fn state(&self) -> StartupState {
        StartupState {
            source: self.source,
            name: self.name.clone(),
            enabled: self.enabled,
        }
    }
}

/// Filter chosen on the page; kept after a restart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupFilter {
    #[default]
    All,
    Programs,
    Windows,
}

/// Order chosen on the page; kept after a restart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartupSort {
    #[default]
    Name,
    /// On first, then by name.
    State,
    /// What uses the most memory now first (the page has the numbers).
    Weight,
    /// What worked the most at the last start first (as above).
    Boot,
}

/// Programs that run other people's scripts and libraries: their name says
/// nothing about the entry, and many can be open for other reasons.
const HOSTS: [&str; 11] = [
    "powershell",
    "pwsh",
    "cmd",
    "wscript",
    "cscript",
    "mshta",
    "rundll32",
    "regsvr32",
    "python",
    "pythonw",
    "node",
];

impl StartupFacts {
    pub fn is_script(&self) -> bool {
        HOSTS.contains(&self.program.as_str())
    }
}

/// What an entry's program is, and how much it weighs now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartupFacts {
    /// The program's file, without folder and ".exe", in lower case; for a
    /// shortcut, the file it opens.
    pub program: String,
    /// The name of the folder the file is in, in lower case: some programs
    /// start through an "Update.exe" of their own.
    pub folder: String,
    /// The description the maker wrote in the file.
    pub description: Option<String>,
    /// Who signed it (a valid signature).
    pub signer: Option<String>,
    /// Memory in use by its processes now; 0 when it isn't running.
    pub memory: u64,
    /// Processor time they used since they started, in seconds.
    pub cpu_seconds: u64,
}

/// What a program did in the first moments after signing in, as Windows itself
/// measured it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootWork {
    /// Milliseconds of processor.
    pub cpu_ms: u64,
    /// Bytes read from the disk and written to it.
    pub disk: u64,
}

/// All of the last start Windows has numbers of.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Boot {
    /// When Windows wrote them, in seconds since 1970.
    pub when: u64,
    /// The file of every program that ran, and its work.
    pub programs: Vec<(String, BootWork)>,
}

/// Reads what Windows writes after each start: one `<Process Name="file">` for
/// every process, with its `CpuUsage` (microseconds) and `DiskUsage` (bytes).
pub fn boot_programs(text: &str) -> Vec<(String, BootWork)> {
    let number = |process: &str, name: &str| -> u64 {
        let inside = process
            .split_once(&format!("<{name}"))
            .map(|(_, rest)| rest);
        let value = inside.and_then(|rest| rest.split_once('>')?.1.split('<').next());
        value
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or(0)
    };
    let processes = text.split("<Process ").skip(1);
    let all = processes.filter_map(|process| {
        let name = process.split_once("Name=\"")?.1.split('"').next()?;
        let work = BootWork {
            cpu_ms: number(process, "CpuUsage") / 1000,
            disk: number(process, "DiskUsage"),
        };
        Some((name.replace("&apos;", "'").replace("&amp;", "&"), work))
    });
    all.collect()
}

/// The `StartupApproved` value: missing or an even first byte (02, 06) is
/// on; an odd first byte (03, 07) is off, as Task Manager reads it.
pub fn approved_enabled(bytes: Option<&[u8]>) -> bool {
    bytes
        .and_then(|bytes| bytes.first())
        .is_none_or(|first| first & 1 == 0)
}

/// The 12 bytes Task Manager writes: 02 for on, 03 for off, then the time
/// it was turned off (a FILETIME; zero when on).
pub fn approved_bytes(enabled: bool, filetime: u64) -> [u8; 12] {
    let mut bytes = [0u8; 12];
    if enabled {
        bytes[0] = 0x02;
    } else {
        bytes[0] = 0x03;
        bytes[4..].copy_from_slice(&filetime.to_le_bytes());
    }
    bytes
}

/// The program a command line starts: the quoted part, or everything up to
/// and including ".exe".
pub fn program_path(command: &str) -> &str {
    let command = command.trim();
    if let Some(rest) = command.strip_prefix('"') {
        return rest.split('"').next().unwrap_or(rest);
    }
    match command.to_ascii_lowercase().find(".exe") {
        Some(end) => &command[..end + 4],
        None => command.split(' ').next().unwrap_or(command),
    }
}

/// What the page lists: Base sees only the user's own entries and never
/// Windows ones; then the filter, the search text and the order.
pub fn visible(
    entries: &[StartupEntry],
    pro: bool,
    filter: StartupFilter,
    search: &str,
    sort: StartupSort,
) -> Vec<StartupEntry> {
    let search = search.trim().to_lowercase();
    let mut list: Vec<StartupEntry> = entries
        .iter()
        .filter(|entry| pro || (entry.source.is_user() && !entry.windows))
        .filter(|entry| match filter {
            StartupFilter::All => true,
            StartupFilter::Programs => !entry.windows,
            StartupFilter::Windows => entry.windows,
        })
        .filter(|entry| {
            search.is_empty()
                || entry.name.to_lowercase().contains(&search)
                || entry.command.to_lowercase().contains(&search)
        })
        .cloned()
        .collect();
    list.sort_by(|a, b| {
        let by_name = a.name.to_lowercase().cmp(&b.name.to_lowercase());
        match sort {
            StartupSort::Name | StartupSort::Weight | StartupSort::Boot => by_name,
            StartupSort::State => b.enabled.cmp(&a.enabled).then(by_name),
        }
    });
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, source: StartupSource, enabled: bool, windows: bool) -> StartupEntry {
        StartupEntry {
            source,
            name: name.to_string(),
            command: format!("C:\\x\\{name}.exe"),
            enabled,
            windows,
        }
    }

    #[test]
    fn reads_what_each_program_did_at_the_start() {
        let text = r#"<?xml version="1.0" encoding="UTF-16"?>
            <StartupData>
            <Process Name="C:\A &amp; B\x.exe" PID="884" StartedInTraceSec="8.148">
            <StartTime>2026/12/27:08:12:35.2614126Z</StartTime>
            <CommandLine><![CDATA["C:\A & B\x.exe" --min]]></CommandLine>
            <DiskUsage Units="bytes">2048</DiskUsage>
            <CpuUsage Units="us">1250999</CpuUsage>
            <ParentName>explorer.exe</ParentName>
            </Process>
            <Process Name="C:\y.exe" PID="9"></Process>
            </StartupData>"#;
        let work = BootWork {
            cpu_ms: 1250,
            disk: 2048,
        };
        let expected = [
            ("C:\\A & B\\x.exe".to_string(), work),
            ("C:\\y.exe".to_string(), BootWork::default()),
        ];
        assert_eq!(boot_programs(text), expected);
        assert!(boot_programs("").is_empty());
    }

    #[test]
    fn reads_the_state_like_task_manager() {
        assert!(approved_enabled(None));
        assert!(approved_enabled(Some(&[0x02, 0, 0, 0])));
        assert!(approved_enabled(Some(&[0x06])));
        assert!(!approved_enabled(Some(&[0x03, 0, 0, 0])));
        assert!(!approved_enabled(Some(&[0x07])));
    }

    #[test]
    fn writes_what_it_reads() {
        assert!(approved_enabled(Some(&approved_bytes(true, 5))));
        let off = approved_bytes(false, 0x0102);
        assert!(!approved_enabled(Some(&off)));
        assert_eq!(&off[4..6], &[0x02, 0x01]);
    }

    #[test]
    fn finds_the_program_in_a_command() {
        assert_eq!(program_path("\"C:\\A B\\x.exe\" --min"), "C:\\A B\\x.exe");
        assert_eq!(program_path("C:\\Win\\a.EXE /s"), "C:\\Win\\a.EXE");
        assert_eq!(program_path("rundll32 x"), "rundll32");
    }

    #[test]
    fn base_hides_machine_and_windows_entries() {
        let all = [
            entry("b", StartupSource::UserRun, true, false),
            entry("a", StartupSource::MachineRun, true, false),
            entry("c", StartupSource::UserFolder, false, true),
        ];
        let base = visible(&all, false, StartupFilter::All, "", StartupSort::Name);
        assert_eq!(base.len(), 1);
        let pro = visible(&all, true, StartupFilter::All, "", StartupSort::Name);
        assert_eq!(pro[0].name, "a");
        let windows = visible(&all, true, StartupFilter::Windows, "", StartupSort::Name);
        assert_eq!(windows.len(), 1);
        let by_state = visible(&all, true, StartupFilter::All, "", StartupSort::State);
        assert_eq!(by_state.last().unwrap().name, "c");
        assert_eq!(
            visible(&all, true, StartupFilter::All, "B", StartupSort::Name).len(),
            1
        );
    }
}
