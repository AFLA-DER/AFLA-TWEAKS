//! Programs › Startup (PRD §6.4): what Task Manager lists under "Startup
//! apps", and the on/off state Windows keeps in `StartupApproved`, or beside
//! the package for the apps of the Microsoft Store.

use serde::{Deserialize, Serialize};

/// Where an entry comes from.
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
    /// The startup task of an app installed as a package (Microsoft Store).
    Package,
}

impl StartupSource {
    /// The places with a `StartupApproved` key.
    pub const APPROVED: [Self; 5] = [
        Self::UserRun,
        Self::MachineRun,
        Self::MachineRun32,
        Self::UserFolder,
        Self::CommonFolder,
    ];

    /// Only the user's own account: shown in Base, changed without admin.
    pub fn is_user(self) -> bool {
        matches!(self, Self::UserRun | Self::UserFolder | Self::Package)
    }

    /// The subkey under `...\Explorer\StartupApproved` that holds the state.
    /// A package has none.
    pub fn approved_subkey(self) -> Option<&'static str> {
        match self {
            Self::UserRun | Self::MachineRun => Some("Run"),
            Self::MachineRun32 => Some("Run32"),
            Self::UserFolder | Self::CommonFolder => Some("StartupFolder"),
            Self::Package => None,
        }
    }
}

/// One startup entry as the page shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupEntry {
    pub source: StartupSource,
    /// Registry value name, or the file name in the Startup folder; for a
    /// package, its family and the task: `Family_id\Task`.
    pub name: String,
    /// The name to show: the same, or the one the app gives its task.
    pub title: String,
    /// The command line, or the file's full path.
    pub command: String,
    pub enabled: bool,
    /// Under the Windows folder and made by Microsoft (PRD §6.4).
    pub windows: bool,
}

/// What a backup keeps of one entry.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "WrittenState", into = "WrittenState")]
pub struct StartupState {
    pub source: StartupSource,
    pub name: String,
    pub enabled: bool,
}

/// How it is written. Up to 0.5.0 the app doesn't know the packages, and a
/// place it doesn't know would make it refuse the whole backup: there a package
/// looks like an entry this PC doesn't have, and is left alone.
#[derive(Clone, Serialize, Deserialize)]
struct WrittenState {
    source: StartupSource,
    name: String,
    enabled: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    package: bool,
}

impl From<StartupState> for WrittenState {
    fn from(state: StartupState) -> Self {
        let package = state.source == StartupSource::Package;
        Self {
            source: if package {
                StartupSource::UserRun
            } else {
                state.source
            },
            name: state.name,
            enabled: state.enabled,
            package,
        }
    }
}

impl From<WrittenState> for StartupState {
    fn from(state: WrittenState) -> Self {
        Self {
            source: if state.package {
                StartupSource::Package
            } else {
                state.source
            },
            name: state.name,
            enabled: state.enabled,
        }
    }
}

/// A startup task as the app's manifest declares it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeclaredTask {
    pub id: String,
    /// Its name; it can be a reference to a text of the app.
    pub name: String,
    /// The program it starts, from the package's folder.
    pub program: String,
    /// Whether it is on until somebody chooses.
    pub on: bool,
}

/// The startup tasks of a package, from its `AppxManifest.xml`.
pub fn declared_tasks(manifest: &str) -> Vec<DeclaredTask> {
    let mut found = Vec::new();
    // The program of the app the tag is in, then of its extension.
    let (mut app, mut program) = (String::new(), None);
    for (name, values) in tags(manifest) {
        let value = |wanted: &str| {
            let mut all = values.iter();
            all.find(|(name, _)| name == wanted)
                .map(|(_, value)| value.clone())
        };
        match name {
            "Application" => app = value("Executable").unwrap_or_default(),
            "Extension" => {
                program = (value("Category").as_deref() == Some("windows.startupTask"))
                    .then(|| value("Executable").unwrap_or_else(|| app.clone()));
            }
            "StartupTask" => {
                if let (Some(program), Some(id)) = (program.take(), value("TaskId")) {
                    found.push(DeclaredTask {
                        name: value("DisplayName").unwrap_or_default(),
                        on: value("Enabled").is_some_and(|on| on == "true" || on == "1"),
                        id,
                        program,
                    });
                }
            }
            _ => {}
        }
    }
    found
}

/// The opening tags of an XML text, without their prefix, and their values.
fn tags(xml: &str) -> impl Iterator<Item = (&str, Vec<(String, String)>)> {
    let mut rest = xml;
    std::iter::from_fn(move || {
        loop {
            rest = &rest[rest.find('<')? + 1..];
            if let Some(comment) = rest.strip_prefix("!--") {
                rest = &comment[comment.find("-->")?..];
                continue;
            }
            let name = rest.split(|c: char| c.is_whitespace() || c == '>' || c == '/');
            let name = name.clone().next().unwrap_or_default();
            rest = &rest[name.len()..];
            let mut values = Vec::new();
            // A value can hold a ">": each one is read up to its own quote.
            loop {
                let at = rest.find(['=', '>'])?;
                if rest.as_bytes()[at] == b'>' {
                    break;
                }
                let value_name = rest[..at].trim().to_string();
                let after = rest[at + 1..].trim_start();
                let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
                let end = after[1..].find(quote)? + 1;
                values.push((value_name, plain(&after[1..end])));
                rest = &after[end + 1..];
            }
            // A closing tag has no name here, "?xml" is not one of ours.
            if !name.is_empty() {
                return Some((name.rsplit(':').next().unwrap_or(name), values));
            }
        }
    })
}

/// The five signs XML writes by name.
fn plain(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Whether a startup task is on: the `State` Windows keeps for it (off, off by
/// the user, on, off and on by a policy), or what its app declares.
pub fn task_enabled(state: Option<u32>, declared: bool) -> bool {
    state.map_or(declared, |state| matches!(state, 2 | 4))
}

/// The family of a package: its full name without version, processor and
/// resources (`Name_1.2.3.0_x64__id`).
pub fn package_family(full_name: &str) -> Option<String> {
    let (name, rest) = full_name.split_once('_')?;
    let (_, publisher) = rest.rsplit_once('_')?;
    Some(format!("{name}_{publisher}"))
}

impl StartupEntry {
    /// Its place and its name, in lower case: two places can have one name.
    pub fn key(&self) -> String {
        format!("{:?}/{}", self.source, self.name).to_lowercase()
    }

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
    /// The app is a package: Windows checked its signature when it installed
    /// it, the single file may have none.
    pub packaged: bool,
    /// Memory in use by its processes now; 0 when it isn't running.
    pub memory: u64,
    /// Processor time they used since they started, in seconds.
    pub cpu_seconds: u64,
}

/// What a program did in the first moments after signing in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootWork {
    /// Milliseconds of processor.
    pub cpu_ms: u64,
    /// Bytes read from the disk and written to it.
    pub disk: u64,
}

/// What every program did at the last sign-in the app was there for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Boot {
    /// When it ended, in seconds since 1970.
    pub when: u64,
    /// The file of every process, and its work.
    pub programs: Vec<(String, BootWork)>,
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
                || entry.title.to_lowercase().contains(&search)
                || entry.command.to_lowercase().contains(&search)
        })
        .cloned()
        .collect();
    list.sort_by(|a, b| {
        let by_name = a.title.to_lowercase().cmp(&b.title.to_lowercase());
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
            title: name.to_string(),
            command: format!("C:\\x\\{name}.exe"),
            enabled,
            windows,
        }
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

    const MANIFEST: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<Package xmlns:uap5="x" xmlns:desktop="y">
  <Properties><DisplayName>Two &amp; one</DisplayName></Properties>
  <Applications>
    <Application Id="One" Executable="one.exe" EntryPoint="Windows.FullTrustApplication">
      <uap:VisualElements DisplayName="One" Description="a > b" />
      <Extensions>
        <uap5:Extension Category="windows.appExecutionAlias" Executable="alias.exe">
          <uap5:AppExecutionAlias/>
        </uap5:Extension>
        <!-- <desktop:Extension Category="windows.startupTask"><desktop:StartupTask TaskId="Old"/></desktop:Extension> -->
        <desktop:Extension Category="windows.startupTask">
          <desktop:StartupTask TaskId="OneTask" Enabled="false" DisplayName="ms-resource:AppName" />
        </desktop:Extension>
      </Extensions>
    </Application>
    <Application Id="Two" Executable="two.exe">
      <Extensions>
        <uap5:Extension Executable="bin\start.exe"
            Category='windows.startupTask' EntryPoint="x">
          <uap5:StartupTask Enabled="true" TaskId="TwoTask" DisplayName="Two &amp; more"/>
        </uap5:Extension>
      </Extensions>
    </Application>
  </Applications>
</Package>"#;

    #[test]
    fn finds_the_startup_tasks_of_a_package() {
        let task = |id: &str, name: &str, program: &str, on| DeclaredTask {
            id: id.into(),
            name: name.into(),
            program: program.into(),
            on,
        };
        assert_eq!(
            declared_tasks(MANIFEST),
            [
                task("OneTask", "ms-resource:AppName", "one.exe", false),
                task("TwoTask", "Two & more", r"bin\start.exe", true),
            ]
        );
        // Cut anywhere, it ends.
        for end in 0..MANIFEST.len() {
            assert!(declared_tasks(&MANIFEST[..end]).len() <= 2);
        }
    }

    #[test]
    fn a_task_is_on_as_windows_says_or_as_its_app_declares() {
        let states = [0, 1, 2, 3, 4].map(|state| task_enabled(Some(state), true));
        assert_eq!(states, [false, false, true, false, true]);
        assert!(task_enabled(None, true) && !task_enabled(None, false));
        let full = "Microsoft.WindowsTerminal_1.24.3504.0_x64__8wekyb3d8bbwe";
        assert_eq!(
            package_family(full).as_deref(),
            Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe")
        );
        assert_eq!(package_family("nothing"), None);
    }

    /// 0.5.0 knows five places: another one would make it refuse the backup.
    #[test]
    fn a_package_in_a_backup_is_read_by_older_versions_too() {
        let state = StartupState {
            source: StartupSource::Package,
            name: r"App_id\Task".into(),
            enabled: false,
        };
        let text = serde_json::to_string(&state).unwrap();
        assert!(text.contains(r#""source":"user_run""#), "{text}");
        assert_eq!(serde_json::from_str::<StartupState>(&text).unwrap(), state);
        // Written by 0.5.0.
        let old = r#"{"source":"machine_run","name":"A","enabled":true}"#;
        let read: StartupState = serde_json::from_str(old).unwrap();
        assert_eq!(read.source, StartupSource::MachineRun);
        assert_eq!(serde_json::to_string(&read).unwrap(), old);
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
