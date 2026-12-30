//! Cleanup (PRD §6.3): the items, which ones the user ticked, and what a scan
//! found or a run freed. The file work is in `afla_system::cleanup`; the items
//! that need the administrator run in the resident (`afla_system::admin_cleanup`).
//!
//! The DNS cache needs the administrator: without it `ipconfig /flushdns`
//! refuses (test of 2/12/2026), so it is one of the resident's items.

use serde::{Deserialize, Serialize};

/// What the page can clean. The author's list of 9/12/2026 (PRD §6.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CleanupItem {
    /// The user's temporary folder (%TEMP%), every file (the author's choice
    /// of 2/12/2026: no age limit; the app closes first so nothing of its own
    /// stays open).
    UserTemp,
    /// Explorer's thumbnail cache (`thumbcache_*.db`).
    Thumbnails,
    /// The Recycle Bin of every drive.
    RecycleBin,
    /// The shortcuts in the Recent folder and the lists of Run and of the
    /// address bar; pinned folders and jump lists stay.
    RecentFiles,
    /// Windows' activity history of this account (administrator: its service
    /// holds the file, and is stopped for the cleanup).
    ActivityHistory,
    /// The error reports Windows keeps for this account.
    UserErrorReports,
    /// DirectX and graphics card shader caches: they come back by themselves,
    /// but games may stutter for a few minutes. Not ticked by default.
    ShaderCache,
    /// `C:\Windows\Temp` (administrator).
    WindowsTemp,
    /// Windows Update's downloads, never its history (administrator).
    UpdateCache,
    /// Delivery Optimization's cache (administrator).
    DeliveryCache,
    /// The error reports Windows keeps for every account (administrator).
    ErrorReports,
    /// The DNS cache (administrator); frees no space.
    DnsCache,
}

impl CleanupItem {
    pub const ALL: [CleanupItem; 12] = [
        CleanupItem::UserTemp,
        CleanupItem::Thumbnails,
        CleanupItem::RecycleBin,
        CleanupItem::RecentFiles,
        CleanupItem::ActivityHistory,
        CleanupItem::UserErrorReports,
        CleanupItem::ShaderCache,
        CleanupItem::WindowsTemp,
        CleanupItem::UpdateCache,
        CleanupItem::DeliveryCache,
        CleanupItem::ErrorReports,
        CleanupItem::DnsCache,
    ];

    pub fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|item| *item == self)
            .unwrap_or_default()
    }

    /// The item's name on the command line of the cleanup run and on the pipe.
    pub fn key(self) -> &'static str {
        match self {
            CleanupItem::UserTemp => "temp",
            CleanupItem::Thumbnails => "thumbnails",
            CleanupItem::RecycleBin => "recycle_bin",
            CleanupItem::RecentFiles => "recent_files",
            CleanupItem::ActivityHistory => "activity_history",
            CleanupItem::UserErrorReports => "user_error_reports",
            CleanupItem::ShaderCache => "shader_cache",
            CleanupItem::WindowsTemp => "windows_temp",
            CleanupItem::UpdateCache => "update_cache",
            CleanupItem::DeliveryCache => "delivery_cache",
            CleanupItem::ErrorReports => "error_reports",
            CleanupItem::DnsCache => "dns",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|item| item.key() == key)
    }

    /// Run by the resident with the administrator, only in Pro.
    pub fn needs_admin(self) -> bool {
        matches!(
            self,
            CleanupItem::ActivityHistory
                | CleanupItem::WindowsTemp
                | CleanupItem::UpdateCache
                | CleanupItem::DeliveryCache
                | CleanupItem::ErrorReports
                | CleanupItem::DnsCache
        )
    }

    /// Frees space that a scan can measure (the DNS cache does not).
    pub fn has_size(self) -> bool {
        self != CleanupItem::DnsCache
    }
}

/// The items the user ticked; kept between runs. Items added later read as
/// their default from older files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanupChoice {
    pub user_temp: bool,
    pub thumbnails: bool,
    pub recycle_bin: bool,
    pub recent_files: bool,
    pub activity_history: bool,
    pub user_error_reports: bool,
    pub shader_cache: bool,
    pub windows_temp: bool,
    pub update_cache: bool,
    pub delivery_cache: bool,
    pub error_reports: bool,
    pub dns: bool,
}

impl Default for CleanupChoice {
    /// Caches and leftovers are ticked; what the user may want to keep (the
    /// Recycle Bin, history) and the shader cache are not.
    fn default() -> Self {
        Self {
            user_temp: true,
            thumbnails: true,
            recycle_bin: false,
            recent_files: false,
            activity_history: false,
            user_error_reports: true,
            shader_cache: false,
            windows_temp: true,
            update_cache: true,
            delivery_cache: true,
            error_reports: true,
            dns: true,
        }
    }
}

impl CleanupChoice {
    fn slot(&mut self, item: CleanupItem) -> &mut bool {
        match item {
            CleanupItem::UserTemp => &mut self.user_temp,
            CleanupItem::Thumbnails => &mut self.thumbnails,
            CleanupItem::RecycleBin => &mut self.recycle_bin,
            CleanupItem::RecentFiles => &mut self.recent_files,
            CleanupItem::ActivityHistory => &mut self.activity_history,
            CleanupItem::UserErrorReports => &mut self.user_error_reports,
            CleanupItem::ShaderCache => &mut self.shader_cache,
            CleanupItem::WindowsTemp => &mut self.windows_temp,
            CleanupItem::UpdateCache => &mut self.update_cache,
            CleanupItem::DeliveryCache => &mut self.delivery_cache,
            CleanupItem::ErrorReports => &mut self.error_reports,
            CleanupItem::DnsCache => &mut self.dns,
        }
    }

    pub fn has(mut self, item: CleanupItem) -> bool {
        *self.slot(item)
    }

    pub fn toggle(&mut self, item: CleanupItem) {
        let slot = self.slot(item);
        *slot = !*slot;
    }
}

/// What a cleanup leaves alone, besides what each item already leaves.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanupRules {
    /// Folders never touched, with everything inside them (the user's list).
    pub keep: Vec<String>,
    /// Temporary files of the last day stay: a cleanup that starts by itself
    /// can meet a program being installed, which unpacks its files there.
    pub spare_recent: bool,
    /// When not empty, only these files go: the ones an earlier cleanup left
    /// in use. They only make a cleanup smaller, like `keep`.
    pub only: Vec<String>,
}

/// The files a cleanup left in use, tried again at the next start of Windows
/// (`cleanup-left.json`). Installers resume from the temporary folders after
/// a restart: nothing else there is touched.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftFiles {
    /// The items they belong to (`CleanupItem::key`).
    pub items: Vec<String>,
    pub files: Vec<String>,
}

/// Whether `path` is `folder` or inside it. Whole names only, so "Games"
/// doesn't keep "Games2"; upper and lower case are the same, as in Windows.
pub fn is_inside(path: &str, folder: &str) -> bool {
    let plain = |text: &str| {
        let text = text.trim().replace('/', "\\").to_lowercase();
        let text = text.strip_prefix(r"\\?\").unwrap_or(&text);
        text.trim_end_matches('\\').to_string()
    };
    let (path, folder) = (plain(path), plain(folder));
    !folder.is_empty()
        && path
            .strip_prefix(&folder)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('\\'))
}

/// A number of files and their size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tally {
    pub files: u64,
    pub bytes: u64,
}

impl Tally {
    pub fn add(&mut self, bytes: u64) {
        self.files += 1;
        self.bytes += bytes;
    }
}

/// One item's scan: what can go now, and what is in use now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sweep {
    pub free: Tally,
    pub held: Tally,
}

/// Why a file was not deleted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SkipReason {
    /// Another program holds it; `by` names the programs Windows reports
    /// (empty when it cannot tell).
    InUse { by: Vec<String> },
    /// Windows refused access (it belongs to another account or to the system).
    Denied,
    /// Any other error, as Windows wrote it.
    Other { message: String },
}

/// A file left in place, with its size and the reason.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Skipped {
    /// The item it belongs to (`CleanupItem::key`), empty for a step that is
    /// not a file.
    #[serde(default)]
    pub item: String,
    pub path: String,
    pub bytes: u64,
    pub reason: SkipReason,
}

/// What a cleanup run did: what went, and every file that stayed with its
/// reason. The run happens after the app has closed, so it is saved to
/// `cleanup-report.json` and shown when the app opens again.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupReport {
    pub freed: Tally,
    pub skipped: Vec<Skipped>,
}

impl CleanupReport {
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Option<Self> {
        serde_json::from_str(text).ok()
    }

    /// The skipped files' total.
    pub fn skipped_tally(&self) -> Tally {
        let mut tally = Tally::default();
        for file in &self.skipped {
            tally.add(file.bytes);
        }
        tally
    }

    /// The files another program held; `None` when there are none.
    pub fn left_in_use(&self) -> Option<LeftFiles> {
        let mut left = LeftFiles::default();
        for file in &self.skipped {
            if !file.item.is_empty() && matches!(file.reason, SkipReason::InUse { .. }) {
                if !left.items.contains(&file.item) {
                    left.items.push(file.item.clone());
                }
                left.files.push(file.path.clone());
            }
        }
        (!left.files.is_empty()).then_some(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choice_toggles_each_item_alone() {
        let mut choice = CleanupChoice::default();
        assert!(choice.has(CleanupItem::UserTemp) && choice.has(CleanupItem::Thumbnails));
        choice.toggle(CleanupItem::Thumbnails);
        assert!(choice.has(CleanupItem::UserTemp));
        assert!(!choice.has(CleanupItem::Thumbnails));
    }

    #[test]
    fn choice_missing_from_old_files_reads_as_default() {
        let choice: CleanupChoice = serde_json::from_str("{}").unwrap();
        assert_eq!(choice, CleanupChoice::default());
    }

    #[test]
    fn a_choice_saved_before_the_new_items_keeps_its_ticks() {
        let choice: CleanupChoice =
            serde_json::from_str(r#"{"user_temp":false,"thumbnails":true}"#).unwrap();
        assert!(!choice.has(CleanupItem::UserTemp));
        for item in CleanupItem::ALL.into_iter().skip(1) {
            assert_eq!(choice.has(item), CleanupChoice::default().has(item));
        }
        assert!(!choice.has(CleanupItem::ShaderCache));
        assert!(!choice.has(CleanupItem::RecycleBin));
    }

    #[test]
    fn every_item_has_its_own_index_key_and_tick() {
        for (at, item) in CleanupItem::ALL.into_iter().enumerate() {
            assert_eq!(item.index(), at);
            let mut choice = CleanupChoice::default();
            let before = choice;
            choice.toggle(item);
            let changed: Vec<_> = CleanupItem::ALL
                .into_iter()
                .filter(|other| choice.has(*other) != before.has(*other))
                .collect();
            assert_eq!(changed, vec![item]);
        }
    }

    #[test]
    fn only_the_system_items_need_the_administrator() {
        let admin: Vec<_> = CleanupItem::ALL
            .into_iter()
            .filter(|item| item.needs_admin())
            .map(CleanupItem::key)
            .collect();
        assert_eq!(
            admin,
            [
                "activity_history",
                "windows_temp",
                "update_cache",
                "delivery_cache",
                "error_reports",
                "dns"
            ]
        );
        assert!(!CleanupItem::DnsCache.has_size());
    }

    #[test]
    fn tally_counts_files_and_bytes() {
        let mut tally = Tally::default();
        tally.add(10);
        tally.add(5);
        assert_eq!(
            tally,
            Tally {
                files: 2,
                bytes: 15
            }
        );
    }

    #[test]
    fn a_kept_folder_covers_whole_names_only() {
        let kept = r"C:\Users\Me\AppData\Local\Temp\Games";
        assert!(is_inside(kept, kept));
        assert!(is_inside(
            r"\\?\c:\users\me\appdata\local\temp\games\a\",
            kept
        ));
        assert!(is_inside(
            r"C:/Users/Me/AppData/Local/Temp/games/x.tmp",
            kept
        ));
        assert!(!is_inside(r"C:\Users\Me\AppData\Local\Temp\Games2", kept));
        assert!(!is_inside(r"C:\Users\Me\AppData\Local\Temp", kept));
        // An empty line in the list keeps nothing, rather than everything.
        assert!(!is_inside(r"C:\Temp\a", ""));
        assert!(!is_inside(r"C:\Temp\a", " \\ "));
    }

    #[test]
    fn item_keys_round_trip() {
        for item in CleanupItem::ALL {
            assert_eq!(CleanupItem::from_key(item.key()), Some(item));
        }
        assert_eq!(CleanupItem::from_key("prefetch"), None);
    }

    #[test]
    fn report_round_trips_with_every_reason() {
        let report = CleanupReport {
            freed: Tally {
                files: 3,
                bytes: 300,
            },
            skipped: vec![
                Skipped {
                    item: "temp".into(),
                    path: r"C:\T\a.tmp".into(),
                    bytes: 5,
                    reason: SkipReason::InUse {
                        by: vec!["Discord".into()],
                    },
                },
                Skipped {
                    item: "temp".into(),
                    path: r"C:\T\b".into(),
                    bytes: 7,
                    reason: SkipReason::Denied,
                },
                Skipped {
                    item: String::new(),
                    path: r"C:\T\c".into(),
                    bytes: 1,
                    reason: SkipReason::Other {
                        message: "x".into(),
                    },
                },
            ],
        };
        assert_eq!(
            CleanupReport::from_json(&report.to_json()),
            Some(report.clone())
        );
        // Only the file in use is tried again at the next start.
        assert_eq!(
            report.left_in_use(),
            Some(LeftFiles {
                items: vec!["temp".into()],
                files: vec![r"C:\T\a.tmp".into()],
            })
        );
        assert_eq!(CleanupReport::default().left_in_use(), None);
        assert_eq!(
            report.skipped_tally(),
            Tally {
                files: 3,
                bytes: 13
            }
        );
    }
}
