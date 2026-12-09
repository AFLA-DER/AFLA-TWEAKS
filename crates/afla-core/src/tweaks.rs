//! Reversible Windows tweaks: which ones exist, and the journal that keeps the
//! original values so every change can be undone exactly.
//!
//! Most tweaks touch only the current user's settings. The ones that write under
//! HKEY_LOCAL_MACHINE or the user's `Software\Policies` need the administrator:
//! the window reads them, the resident (Pro mode) writes them.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TweakId {
    /// Windows Game Mode on.
    GameMode,
    /// Xbox Game Bar background recording off.
    GameDvr,
    /// Submenus open after 100 ms instead of 400 ms.
    MenuDelay,
    /// No minimize/maximize window animations.
    WindowAnimations,
    /// Startup apps launch without the built-in wait.
    StartupDelay,
    /// "Enhance pointer precision" (mouse acceleration) off.
    PointerPrecision,
    /// No ads or suggestions in Start, Settings and the lock screen.
    AdsSuggestions,
    /// No "search highlights" pictures in the search box.
    SearchHighlights,
    /// File extensions shown in Explorer.
    FileExtensions,
    /// Hidden files shown in Explorer.
    HiddenFiles,
    /// Window transparency effects off.
    Transparency,
    /// Shaking a window no longer minimizes the others.
    AeroShake,
    /// The full right-click menu of Windows 10 (Pro only).
    ClassicContextMenu,
    /// Storage Sense cleans temporary files by itself (Pro only).
    StorageSense,
    /// The Shift/Ctrl/Num Lock shortcuts that open accessibility pop-ups off.
    AccessibilityHotkeys,
    /// Calls no longer lower the volume of other sounds.
    CallDucking,
    // With the administrator (Pro only), from Microsoft's documented policies.
    /// Windows no longer keeps the activity history (Timeline).
    ActivityHistory,
    /// Nobody can be invited to control the PC with Remote Assistance.
    RemoteAssistance,
    /// Paths longer than 260 characters, for the programs that support them.
    LongPaths,
    /// Office sends no telemetry (shown only with Office installed).
    OfficeTelemetry,
    /// Feature updates arrive one year later.
    DeferFeatureUpdates,
    /// No restarts for updates between 6:00 and 23:00.
    ActiveHours,
    /// Updates are not shared with other PCs.
    UpdateSharing,
    /// No search indexing on battery.
    IndexOnBattery,
    /// Removable drives are not indexed.
    RemovableIndexing,
    /// Search does not use the location.
    SearchLocation,
}

impl TweakId {
    pub const ALL: [TweakId; 26] = [
        TweakId::GameMode,
        TweakId::GameDvr,
        TweakId::StartupDelay,
        TweakId::MenuDelay,
        TweakId::WindowAnimations,
        TweakId::PointerPrecision,
        TweakId::AdsSuggestions,
        TweakId::SearchHighlights,
        TweakId::FileExtensions,
        TweakId::HiddenFiles,
        TweakId::Transparency,
        TweakId::AeroShake,
        TweakId::ClassicContextMenu,
        TweakId::StorageSense,
        TweakId::AccessibilityHotkeys,
        TweakId::CallDucking,
        TweakId::ActivityHistory,
        TweakId::RemoteAssistance,
        TweakId::LongPaths,
        TweakId::OfficeTelemetry,
        TweakId::DeferFeatureUpdates,
        TweakId::ActiveHours,
        TweakId::UpdateSharing,
        TweakId::IndexOnBattery,
        TweakId::RemovableIndexing,
        TweakId::SearchLocation,
    ];

    pub fn key(self) -> &'static str {
        match self {
            TweakId::GameMode => "game_mode",
            TweakId::GameDvr => "game_dvr",
            TweakId::MenuDelay => "menu_delay",
            TweakId::WindowAnimations => "window_animations",
            TweakId::StartupDelay => "startup_delay",
            TweakId::PointerPrecision => "pointer_precision",
            TweakId::AdsSuggestions => "ads_suggestions",
            TweakId::SearchHighlights => "search_highlights",
            TweakId::FileExtensions => "file_extensions",
            TweakId::HiddenFiles => "hidden_files",
            TweakId::Transparency => "transparency",
            TweakId::AeroShake => "aero_shake",
            TweakId::ClassicContextMenu => "classic_context_menu",
            TweakId::StorageSense => "storage_sense",
            TweakId::AccessibilityHotkeys => "accessibility_hotkeys",
            TweakId::CallDucking => "call_ducking",
            TweakId::ActivityHistory => "activity_history",
            TweakId::RemoteAssistance => "remote_assistance",
            TweakId::LongPaths => "long_paths",
            TweakId::OfficeTelemetry => "office_telemetry",
            TweakId::DeferFeatureUpdates => "defer_feature_updates",
            TweakId::ActiveHours => "active_hours",
            TweakId::UpdateSharing => "update_sharing",
            TweakId::IndexOnBattery => "index_on_battery",
            TweakId::RemovableIndexing => "removable_indexing",
            TweakId::SearchLocation => "search_location",
        }
    }

    /// When the change is visible.
    pub fn takes_effect(self) -> Effect {
        match self {
            TweakId::StartupDelay => Effect::NextSignIn,
            TweakId::GameMode | TweakId::GameDvr => Effect::NextGame,
            TweakId::MenuDelay | TweakId::WindowAnimations | TweakId::PointerPrecision => {
                Effect::Now
            }
            _ => catalog(self).map_or(Effect::Now, |tweak| tweak.effect),
        }
    }

    /// How careful one should be before turning it on (see [`Risk`]).
    pub fn risk(self) -> Risk {
        match self {
            TweakId::GameMode | TweakId::StartupDelay | TweakId::MenuDelay => Risk::Safe,
            // Something works differently afterwards: the mouse feels different,
            // windows no longer animate, Win+Alt+R no longer records.
            TweakId::GameDvr | TweakId::WindowAnimations | TweakId::PointerPrecision => Risk::Low,
            _ => catalog(self).map_or(Risk::Low, |tweak| tweak.risk),
        }
    }

    /// Shown only in Pro mode (the medium-risk ones).
    pub fn pro_only(self) -> bool {
        catalog(self).is_some_and(|tweak| tweak.pro_only)
    }
}

// ---------------------------------------------------------------- Catalog

/// What a registry write puts in a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegKind {
    Dword(u32),
    Str(&'static str),
}

/// Which registry hive a value lives in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Root {
    /// The user's own hive: HKCU in the window, `HKU\<SID>` in the resident.
    User,
    /// HKEY_LOCAL_MACHINE.
    Machine,
}

/// One registry value a catalog tweak writes.
#[derive(Clone, Copy, Debug)]
pub struct RegOp {
    pub root: Root,
    /// Key path under the root, without a leading backslash.
    pub path: &'static str,
    /// Value name; empty means the key's default value.
    pub name: &'static str,
    /// What the tweak sets.
    pub on: RegKind,
    /// What to write when switching off with no saved original (or when the
    /// original was already optimized); `None` deletes the value.
    pub off: Option<RegKind>,
}

/// A tweak made only of registry writes, run by one generic engine.
#[derive(Clone, Copy, Debug)]
pub struct CatalogTweak {
    pub id: TweakId,
    pub risk: Risk,
    pub effect: Effect,
    pub pro_only: bool,
    pub ops: &'static [RegOp],
    /// A key (under HKCU) that the tweak creates: undoing deletes it, with
    /// everything below, if it did not exist before.
    pub undo_deletes_key: Option<&'static str>,
}

const CURRENT_VERSION: &str = r"Software\Microsoft\Windows\CurrentVersion";

/// A key path below `HKCU\Software\Microsoft\Windows\CurrentVersion`.
macro_rules! cv {
    ($rest:literal) => {
        concat!(r"Software\Microsoft\Windows\CurrentVersion", $rest)
    };
}

const CONTENT_DELIVERY: &str = cv!(r"\ContentDeliveryManager");
const EXPLORER_ADVANCED: &str = cv!(r"\Explorer\Advanced");
const STORAGE_POLICY: &str = cv!(r"\StorageSense\Parameters\StoragePolicy");
const CLASSIC_MENU_KEY: &str = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";

/// A number the tweak sets; `off` is the number to write when switching off
/// without a saved original (`None` deletes the value).
const fn dword(path: &'static str, name: &'static str, on: u32, off: Option<u32>) -> RegOp {
    RegOp {
        root: Root::User,
        path,
        name,
        on: RegKind::Dword(on),
        off: match off {
            Some(value) => Some(RegKind::Dword(value)),
            None => None,
        },
    }
}

const fn text(
    path: &'static str,
    name: &'static str,
    on: &'static str,
    off: &'static str,
) -> RegOp {
    RegOp {
        root: Root::User,
        path,
        name,
        on: RegKind::Str(on),
        off: Some(RegKind::Str(off)),
    }
}

/// A number under HKEY_LOCAL_MACHINE (needs the administrator).
const fn machine(path: &'static str, name: &'static str, on: u32, off: Option<u32>) -> RegOp {
    let op = dword(path, name, on, off);
    RegOp {
        root: Root::Machine,
        ..op
    }
}

const SEARCH_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\Windows Search";
const UPDATE_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate";

/// The tweaks that need the administrator come first. Every value of those is
/// checked against Microsoft Learn (Policy CSP, ADMX or the Win32 docs); see
/// `docs/ottimizzazioni-da-importare.md`. Policies switch off by deleting the
/// value: an absent policy is Windows' own choice.
pub const CATALOG: [CatalogTweak; 20] = [
    CatalogTweak {
        id: TweakId::ActivityHistory,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[
            machine(
                r"SOFTWARE\Policies\Microsoft\Windows\System",
                "EnableActivityFeed",
                0,
                None,
            ),
            machine(
                r"SOFTWARE\Policies\Microsoft\Windows\System",
                "PublishUserActivities",
                0,
                None,
            ),
        ],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::RemoteAssistance,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // The setting of System Properties, not the policy: it stays editable.
        // Windows' own choice is 1 (allowed).
        ops: &[machine(
            r"SYSTEM\CurrentControlSet\Control\Remote Assistance",
            "fAllowToGetHelp",
            0,
            Some(1),
        )],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::LongPaths,
        risk: Risk::High,
        effect: Effect::NextRestart,
        pro_only: true,
        ops: &[machine(
            r"SYSTEM\CurrentControlSet\Control\FileSystem",
            "LongPathsEnabled",
            1,
            Some(0),
        )],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::OfficeTelemetry,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // 3 = neither required nor optional diagnostic data (Microsoft 365 Apps
        // privacy controls). User policy: read-only without the administrator.
        ops: &[dword(
            r"Software\Policies\Microsoft\office\common\clienttelemetry",
            "SendTelemetry",
            3,
            None,
        )],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::DeferFeatureUpdates,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // 365 days is the maximum for the general availability channel.
        ops: &[
            machine(UPDATE_POLICY, "DeferFeatureUpdates", 1, None),
            machine(UPDATE_POLICY, "DeferFeatureUpdatesPeriodInDays", 365, None),
        ],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::ActiveHours,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // 17 hours, inside Windows' default maximum range of 18.
        ops: &[
            machine(UPDATE_POLICY, "SetActiveHours", 1, None),
            machine(UPDATE_POLICY, "ActiveHoursStart", 6, None),
            machine(UPDATE_POLICY, "ActiveHoursEnd", 23, None),
        ],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::UpdateSharing,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        // 0 = HTTP only, no peering (Delivery Optimization reference).
        ops: &[machine(
            r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization",
            "DODownloadMode",
            0,
            None,
        )],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::IndexOnBattery,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[machine(SEARCH_POLICY, "PreventIndexOnBattery", 1, None)],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::RemovableIndexing,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[machine(
            SEARCH_POLICY,
            "DisableRemovableDriveIndexing",
            1,
            None,
        )],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::SearchLocation,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[machine(SEARCH_POLICY, "AllowSearchToUseLocation", 0, None)],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::AdsSuggestions,
        risk: Risk::Safe,
        effect: Effect::Now,
        pro_only: false,
        ops: &[
            dword(CONTENT_DELIVERY, "SubscribedContent-338388Enabled", 0, None),
            dword(CONTENT_DELIVERY, "SubscribedContent-338389Enabled", 0, None),
            dword(CONTENT_DELIVERY, "SubscribedContent-353694Enabled", 0, None),
            dword(CONTENT_DELIVERY, "SubscribedContent-353696Enabled", 0, None),
            dword(CONTENT_DELIVERY, "SystemPaneSuggestionsEnabled", 0, None),
            dword(CONTENT_DELIVERY, "SoftLandingEnabled", 0, None),
            dword(EXPLORER_ADVANCED, "ShowSyncProviderNotifications", 0, None),
            dword(EXPLORER_ADVANCED, "Start_IrisRecommendations", 0, None),
        ],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::SearchHighlights,
        risk: Risk::Safe,
        effect: Effect::Now,
        pro_only: false,
        ops: &[dword(
            cv!(r"\SearchSettings"),
            "IsDynamicSearchBoxEnabled",
            0,
            None,
        )],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::FileExtensions,
        risk: Risk::Safe,
        effect: Effect::Now,
        pro_only: false,
        // Windows hides extensions unless the value says 0.
        ops: &[dword(EXPLORER_ADVANCED, "HideFileExt", 0, Some(1))],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::HiddenFiles,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        // 1 shows hidden files; 2 is Windows' own choice (hidden).
        ops: &[dword(EXPLORER_ADVANCED, "Hidden", 1, Some(2))],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::Transparency,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        ops: &[dword(
            cv!(r"\Themes\Personalize"),
            "EnableTransparency",
            0,
            Some(1),
        )],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::AeroShake,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        ops: &[dword(EXPLORER_ADVANCED, "DisallowShaking", 1, None)],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::ClassicContextMenu,
        risk: Risk::Medium,
        effect: Effect::NextSignIn,
        pro_only: true,
        // The key's default value set to an empty text brings the old menu back.
        ops: &[RegOp {
            root: Root::User,
            path: concat!(
                r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}",
                r"\InprocServer32"
            ),
            name: "",
            on: RegKind::Str(""),
            off: None,
        }],
        undo_deletes_key: Some(CLASSIC_MENU_KEY),
    },
    CatalogTweak {
        id: TweakId::StorageSense,
        risk: Risk::Medium,
        effect: Effect::Now,
        pro_only: true,
        ops: &[
            dword(STORAGE_POLICY, "01", 1, None),
            dword(STORAGE_POLICY, "04", 1, None),
            dword(STORAGE_POLICY, "08", 1, None),
            dword(STORAGE_POLICY, "256", 30, None),
            dword(STORAGE_POLICY, "2048", 30, None),
        ],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::AccessibilityHotkeys,
        risk: Risk::Low,
        effect: Effect::NextSignIn,
        pro_only: false,
        ops: &[
            text(
                r"Control Panel\Accessibility\StickyKeys",
                "Flags",
                "506",
                "510",
            ),
            text(
                r"Control Panel\Accessibility\Keyboard Response",
                "Flags",
                "122",
                "126",
            ),
            text(
                r"Control Panel\Accessibility\ToggleKeys",
                "Flags",
                "58",
                "62",
            ),
        ],
        undo_deletes_key: None,
    },
    CatalogTweak {
        id: TweakId::CallDucking,
        risk: Risk::Low,
        effect: Effect::Now,
        pro_only: false,
        // 3 = do nothing; Windows' own choice (1) lowers other sounds by 80%.
        ops: &[dword(
            r"Software\Microsoft\Multimedia\Audio",
            "UserDuckingPreference",
            3,
            Some(1),
        )],
        undo_deletes_key: None,
    },
];

/// The registry description of a tweak, or `None` for the ones with their own code.
pub fn catalog(id: TweakId) -> Option<&'static CatalogTweak> {
    CATALOG.iter().find(|tweak| tweak.id == id)
}

const POLICIES: &str = r"Software\Policies\";

impl RegOp {
    /// Only the administrator can write it: HKLM, or the user's policies
    /// (`HKCU\Software\Policies` is read-only for the user).
    pub fn needs_admin(&self) -> bool {
        self.root == Root::Machine || self.is_policy()
    }

    /// Below `Software\Policies`, in either hive.
    pub fn is_policy(&self) -> bool {
        self.path
            .get(..POLICIES.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(POLICIES))
    }
}

impl CatalogTweak {
    /// Written by the resident with the administrator (Pro mode only).
    pub fn needs_admin(&self) -> bool {
        self.ops.iter().any(RegOp::needs_admin)
    }

    /// Keys, values and types for Pro mode, like
    /// `HKCU\…\Explorer\Advanced · Hidden = 1 (DWORD)`.
    pub fn technical(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        let mut last_path = "";
        for op in self.ops {
            if op.path != last_path {
                last_path = op.path;
                let hive = match op.root {
                    Root::User => "HKCU",
                    Root::Machine => "HKLM",
                };
                parts.push(match op.path.strip_prefix(CURRENT_VERSION) {
                    Some(rest) => format!(r"{hive}\…{rest}"),
                    None => format!(r"{hive}\{}", op.path),
                });
            }
            let name = if op.name.is_empty() {
                "(default)"
            } else {
                op.name
            };
            parts.push(match op.on {
                RegKind::Dword(value) => format!("{name} = {value} (DWORD)"),
                RegKind::Str(value) => format!("{name} = \"{value}\" (REG_SZ)"),
            });
        }
        if let Some(key) = self.undo_deletes_key {
            parts.push(format!(r"undo: delete HKCU\{key} if it was not there"));
        }
        parts.join(" · ")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    Now,
    NextGame,
    NextSignIn,
    /// After Windows restarts.
    NextRestart,
}

/// The risk level of a tweak, shown by the color in the corner of its card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Risk {
    /// Only the user's own settings, undone with one click, nothing stops working.
    Safe,
    /// Like Safe, but something works differently afterwards.
    Low,
    /// Turns off a Windows feature or changes settings of the whole PC.
    Medium,
    /// Touches security or needs a restart: make a backup first.
    High,
}

impl Risk {
    pub const ALL: [Risk; 4] = [Risk::Safe, Risk::Low, Risk::Medium, Risk::High];

    /// Position in [`Risk::ALL`], for per-level lists of names and colors.
    pub fn index(self) -> usize {
        self as usize
    }
}

/// A setting as it was before a tweak changed it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SavedValue {
    /// A registry number; `None` means the value did not exist.
    Dword { value: Option<u32> },
    /// A number read with SystemParametersInfo.
    Number { value: i64 },
    /// The three mouse acceleration values.
    Mouse { values: [i32; 3] },
    /// A registry text; `None` means the value did not exist.
    Str { value: Option<String> },
    /// Whether a registry key existed before the tweak created it.
    KeyExisted { existed: bool },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: TweakId,
    pub saved: Vec<SavedValue>,
    pub applied_unix: u64,
}

/// Original values of the tweaks applied by AFLA TWEAKS.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TweakJournal {
    pub entries: Vec<JournalEntry>,
}

impl TweakJournal {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn contains(&self, id: TweakId) -> bool {
        self.entries.iter().any(|entry| entry.id == id)
    }

    /// Remembers the values before a tweak. If the tweak was already recorded,
    /// the first (true original) values are kept.
    pub fn record(&mut self, id: TweakId, saved: Vec<SavedValue>, applied_unix: u64) {
        if !self.contains(id) {
            self.entries.push(JournalEntry {
                id,
                saved,
                applied_unix,
            });
        }
    }

    /// Removes and returns the original values of a tweak.
    pub fn take(&mut self, id: TweakId) -> Option<JournalEntry> {
        let index = self.entries.iter().position(|entry| entry.id == id)?;
        Some(self.entries.remove(index))
    }
}

/// How many optimizations are on, for the counter on the home page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TweakCount {
    pub on: usize,
    pub total: usize,
    /// On because this app turned them on (the others were already on in Windows).
    pub by_app: usize,
    /// States that could not be read.
    pub unknown: usize,
}

impl TweakCount {
    /// Counts the states read from Windows; `journal` tells which ones this app changed.
    pub fn of(states: &[(TweakId, Result<bool, String>)], journal: &TweakJournal) -> Self {
        let mut count = Self {
            total: states.len(),
            ..Self::default()
        };
        for (id, state) in states {
            match state {
                Ok(true) => {
                    count.on += 1;
                    if journal.contains(*id) {
                        count.by_app += 1;
                    }
                }
                Ok(false) => {}
                Err(_) => count.unknown += 1,
            }
        }
        count
    }

    /// Optimizations that are off (not counting the unreadable ones).
    pub fn off(&self) -> usize {
        self.total - self.on - self.unknown
    }

    /// On before this app touched them.
    pub fn already_on(&self) -> usize {
        self.on - self.by_app
    }

    /// Share that is on, from 0 to 100.
    pub fn percent(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            self.on as f32 / self.total as f32 * 100.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_on_off_unknown_and_changed_by_the_app() {
        let mut journal = TweakJournal::default();
        journal.record(
            TweakId::GameDvr,
            vec![SavedValue::Dword { value: Some(1) }],
            1,
        );
        let states = vec![
            (TweakId::GameMode, Ok(true)),
            (TweakId::GameDvr, Ok(true)),
            (TweakId::MenuDelay, Ok(false)),
            (TweakId::WindowAnimations, Err("access denied".to_string())),
        ];
        let count = TweakCount::of(&states, &journal);
        assert_eq!(
            count,
            TweakCount {
                on: 2,
                total: 4,
                by_app: 1,
                unknown: 1
            }
        );
        assert_eq!(count.off(), 1);
        assert_eq!(count.already_on(), 1);
        assert_eq!(count.percent(), 50.0);
        assert_eq!(TweakCount::default().percent(), 0.0);
    }

    fn dword(value: Option<u32>) -> Vec<SavedValue> {
        vec![SavedValue::Dword { value }]
    }

    #[test]
    fn keeps_the_first_original() {
        let mut journal = TweakJournal::default();
        journal.record(TweakId::GameDvr, dword(Some(1)), 10);
        journal.record(TweakId::GameDvr, dword(Some(0)), 20);
        let entry = journal.take(TweakId::GameDvr).unwrap();
        assert_eq!(entry.saved, dword(Some(1)));
        assert!(!journal.contains(TweakId::GameDvr));
    }

    #[test]
    fn round_trips_through_json() {
        let mut journal = TweakJournal::default();
        journal.record(TweakId::StartupDelay, dword(None), 1);
        journal.record(
            TweakId::PointerPrecision,
            vec![SavedValue::Mouse { values: [6, 10, 1] }],
            2,
        );
        assert_eq!(TweakJournal::from_json(&journal.to_json()), journal);
    }

    #[test]
    fn every_tweak_is_safe_or_low_risk_except_the_pro_ones() {
        // All of them touch only the current user's settings and undo with one click.
        for id in TweakId::ALL {
            assert_eq!(id.risk() > Risk::Low, id.pro_only(), "{id:?}");
        }
        for (index, risk) in Risk::ALL.into_iter().enumerate() {
            assert_eq!(risk.index(), index);
        }
    }

    #[test]
    fn every_catalog_tweak_has_operations_and_is_listed_once() {
        for tweak in &CATALOG {
            assert!(!tweak.ops.is_empty(), "{:?}", tweak.id);
            assert_eq!(TweakId::ALL.iter().filter(|id| **id == tweak.id).count(), 1);
            assert!(catalog(tweak.id).is_some());
            for op in tweak.ops {
                // The off value must differ from the on value, or undo would do nothing.
                assert_ne!(op.off, Some(op.on), "{} {}", op.path, op.name);
                assert!(!op.path.starts_with('\\'), "{}", op.path);
            }
            // A tweak that deletes a key on undo only writes below it.
            if let Some(key) = tweak.undo_deletes_key {
                assert!(tweak.ops.iter().all(|op| op.path.starts_with(key)));
            }
            assert!(!tweak.technical().is_empty());
        }
        // Each one of the six hand-written tweaks stays out of the catalog.
        assert_eq!(
            TweakId::ALL
                .iter()
                .filter(|id| catalog(**id).is_none())
                .count(),
            TweakId::ALL.len() - CATALOG.len()
        );
    }

    #[test]
    fn administrator_tweaks_are_pro_only_and_at_least_medium() {
        let admin: Vec<_> = CATALOG.iter().filter(|t| t.needs_admin()).collect();
        assert_eq!(admin.len(), 10);
        for tweak in admin {
            assert!(tweak.pro_only, "{:?}", tweak.id);
            assert!(tweak.risk >= Risk::Medium, "{:?}", tweak.id);
            // Policies switch off by deleting the value, so undo can drop the key.
            for op in tweak.ops.iter().filter(|op| op.is_policy()) {
                assert_eq!(op.off, None, "{} {}", op.path, op.name);
            }
        }
    }

    #[test]
    fn keys_are_unique_snake_case_and_match_serde() {
        let mut seen = std::collections::HashSet::new();
        for id in TweakId::ALL {
            assert!(seen.insert(id.key()), "{id:?}");
            assert!(id.key().chars().all(|c| c.is_ascii_lowercase() || c == '_'));
            assert_eq!(
                serde_json::to_string(&id).unwrap(),
                format!("\"{}\"", id.key())
            );
        }
        assert_eq!(seen.len(), TweakId::ALL.len());
    }

    #[test]
    fn only_the_medium_tweaks_are_pro_only() {
        let pro: Vec<_> = TweakId::ALL
            .into_iter()
            .filter(|id| id.pro_only())
            .filter(|id| !catalog(*id).is_some_and(CatalogTweak::needs_admin))
            .collect();
        assert_eq!(pro, [TweakId::ClassicContextMenu, TweakId::StorageSense]);
    }

    #[test]
    fn technical_text_lists_key_value_and_type() {
        let text = catalog(TweakId::HiddenFiles).unwrap().technical();
        assert_eq!(text, r"HKCU\…\Explorer\Advanced · Hidden = 1 (DWORD)");
        let menu = catalog(TweakId::ClassicContextMenu).unwrap().technical();
        assert!(menu.contains("(default) = \"\" (REG_SZ)"));
        assert!(menu.contains("undo: delete"));
    }

    #[test]
    fn new_saved_values_round_trip_and_old_journals_still_load() {
        let mut journal = TweakJournal::default();
        journal.record(
            TweakId::ClassicContextMenu,
            vec![
                SavedValue::KeyExisted { existed: false },
                SavedValue::Str { value: None },
            ],
            1,
        );
        journal.record(
            TweakId::AccessibilityHotkeys,
            vec![SavedValue::Str {
                value: Some("510".into()),
            }],
            2,
        );
        assert_eq!(TweakJournal::from_json(&journal.to_json()), journal);
        // A journal written before the new variants existed.
        let old = r#"{"entries":[{"id":"game_dvr","saved":[{"kind":"dword","value":1},{"kind":"dword","value":null}],"applied_unix":5}]}"#;
        let loaded = TweakJournal::from_json(old);
        assert_eq!(loaded.entries.len(), 1);
        assert_eq!(
            loaded.entries[0].saved[0],
            SavedValue::Dword { value: Some(1) }
        );
    }

    #[test]
    fn broken_file_gives_empty_journal() {
        assert_eq!(TweakJournal::from_json("{"), TweakJournal::default());
    }
}
