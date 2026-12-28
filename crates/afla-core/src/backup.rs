//! Presets (named copies of the settings) and backup files of AFLA TWEAKS.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::originals::Originals;
use crate::settings::Settings;
use crate::transfer::{Account, Automatic, Export};
use crate::tweaks::TweakId;

/// A named copy of the settings the user can apply again later.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub settings: Settings,
    /// Seconds since 1970-01-01 UTC.
    pub created_unix: u64,
    /// The parts picked when it was exported (since 0.4.0). `settings` stays
    /// for the versions before, which know nothing else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub export: Option<Box<Export>>,
}

impl Preset {
    /// What it gives back.
    pub fn content(&self) -> Export {
        match &self.export {
            Some(export) => (**export).clone(),
            None => Export::from_settings(self.settings, self.created_unix),
        }
    }
}

/// The presets file (presets.json).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PresetList {
    pub presets: Vec<Preset>,
}

impl PresetList {
    pub fn from_json(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Adds a preset, replacing one with the same name (ignoring case).
    pub fn upsert(&mut self, preset: Preset) {
        match self
            .presets
            .iter_mut()
            .find(|existing| existing.name.eq_ignore_ascii_case(&preset.name))
        {
            Some(existing) => *existing = preset,
            None => self.presets.push(preset),
        }
    }

    /// Adds presets that are not already present by name. Returns how many were added.
    pub fn merge(&mut self, others: Vec<Preset>) -> usize {
        let mut added = 0;
        for preset in others {
            if !self
                .presets
                .iter()
                .any(|existing| existing.name.eq_ignore_ascii_case(&preset.name))
            {
                self.presets.push(preset);
                added += 1;
            }
        }
        added
    }
}

/// Everything AFLA TWEAKS needs to restore its configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BackupBundle {
    pub format: String,
    pub version: u32,
    pub app_version: String,
    pub created_unix: u64,
    pub settings: Settings,
    #[serde(default)]
    pub presets: Vec<Preset>,
    /// Which optimizations were on when the backup was made; restoring puts
    /// them back that way (older backups have none).
    #[serde(default)]
    pub tweaks: Vec<TweakState>,
    /// Which startup entries were on (PRD §6.4); older backups have none.
    #[serde(default)]
    pub startup: Vec<crate::startup::StartupState>,
    /// The name the user gave it, or "BACKUP 3" given when it was made (older
    /// backups have none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The backup of the PC as it was before AFLA TWEAKS changed anything: made
    /// in the first-run setup, or when the app offered it before the first
    /// change. Never cleaned up by itself.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub original: bool,
    /// The rest (since 0.5.0); older backups have none.
    #[serde(default, skip_serializing_if = "Kept::is_empty")]
    pub kept: Kept,
}

/// What a backup holds besides the settings, the optimizations and the startup
/// programs. A part that is not there takes nothing away when restored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<Account>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub automatic: Option<Automatic>,
    /// The app's own files by name, as text; the pictures in Base64.
    pub files: BTreeMap<String, String>,
    /// The values of Windows, with the keys the originals have.
    pub windows: Originals,
    /// The power plan in use.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub power_plan: Option<String>,
}

impl Kept {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// An optimization and whether it was on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakState {
    pub id: TweakId,
    pub on: bool,
}

/// How often AFLA TWEAKS makes a backup by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoBackup {
    Off,
    Daily,
    #[default]
    Weekly,
    Monthly,
}

impl AutoBackup {
    /// Seconds between two automatic backups.
    pub fn every_secs(self) -> Option<u64> {
        match self {
            AutoBackup::Off => None,
            AutoBackup::Daily => Some(24 * 3600),
            AutoBackup::Weekly => Some(7 * 24 * 3600),
            AutoBackup::Monthly => Some(30 * 24 * 3600),
        }
    }
}

/// Allowed limits for the automatic backups kept: how many, and how much space (MB).
pub const BACKUP_COUNTS: [u32; 4] = [5, 10, 20, 50];
pub const BACKUP_SPACES_MB: [u32; 4] = [10, 50, 100, 500];
/// A backup older than this many days (or none) is worth a notification.
pub const BACKUP_REMIND_DAYS: u64 = 30;

/// Automatic backups (Backup › Options).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupOptions {
    pub auto: AutoBackup,
    /// A backup before every change to an optimization.
    pub before_changes: bool,
    /// A Windows restore point, once a day, before turning on a tweak that
    /// doesn't need the administrator (the others always make one).
    pub restore_point: bool,
    /// What every backup holds besides the settings and the presets.
    pub app_data: bool,
    pub tweaks: bool,
    pub windows: bool,
    /// Only with the backups made by hand, in Pro mode: they take minutes, and
    /// the drivers gigabytes.
    pub with_point: bool,
    pub with_drivers: bool,
    /// Most automatic backups kept; the oldest go first.
    pub max_count: u32,
    /// Most space the automatic backups may take, in MB.
    pub max_mb: u32,
}

impl Default for BackupOptions {
    fn default() -> Self {
        Self {
            auto: AutoBackup::Weekly,
            before_changes: true,
            restore_point: false,
            app_data: true,
            tweaks: true,
            windows: true,
            with_point: true,
            with_drivers: false,
            max_count: 10,
            max_mb: 50,
        }
    }
}

impl BackupOptions {
    /// The first backup holds everything, whatever was chosen.
    pub fn complete(self) -> Self {
        Self {
            app_data: true,
            tweaks: true,
            windows: true,
            with_point: true,
            with_drivers: true,
            ..self
        }
    }

    /// Snaps hand-edited limits to the allowed choices.
    pub fn sanitized(mut self) -> Self {
        if !BACKUP_COUNTS.contains(&self.max_count) {
            self.max_count = 10;
        }
        if !BACKUP_SPACES_MB.contains(&self.max_mb) {
            self.max_mb = 50;
        }
        self
    }

    /// An automatic backup is due: there is none yet, or the newest one is old enough.
    pub fn auto_due(&self, newest_unix: Option<u64>, now_unix: u64) -> bool {
        match self.auto.every_secs() {
            None => false,
            Some(every) => {
                newest_unix.is_none_or(|newest| now_unix.saturating_sub(newest) >= every)
            }
        }
    }

    /// Which automatic backups to delete to stay within the limits. `sizes` are
    /// their sizes in bytes, newest first; the answer is positions in that list.
    pub fn to_prune(&self, sizes: &[u64]) -> Vec<usize> {
        let max_bytes = u64::from(self.max_mb) * 1024 * 1024;
        let mut kept_bytes = 0;
        let mut prune = Vec::new();
        for (index, size) in sizes.iter().enumerate() {
            // The newest one always stays, even when it alone is over the space limit.
            if index > 0 && (index >= self.max_count as usize || kept_bytes + size > max_bytes) {
                prune.push(index);
            } else {
                kept_bytes += size;
            }
        }
        prune
    }
}

/// Longest backup name, in characters.
pub const BACKUP_NAME_MAX: usize = 40;

/// A name typed for a backup: spaces tidied, at most [`BACKUP_NAME_MAX`]
/// characters; nothing left means no name.
pub fn clean_backup_name(text: &str) -> Option<String> {
    let name: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(BACKUP_NAME_MAX)
        .collect();
    let name = name.trim().to_string();
    (!name.is_empty()).then_some(name)
}

/// The name a new backup gets: "BACKUP 1" for the first, then the next number
/// after the highest "BACKUP n" there is (and never less than one more than
/// how many backups there are), so names don't repeat after a deletion.
pub fn next_backup_name(existing: &[Option<String>]) -> String {
    let highest = existing
        .iter()
        .flatten()
        .filter_map(|name| name.strip_prefix("BACKUP ")?.trim().parse::<u32>().ok())
        .max()
        .unwrap_or(0);
    let count = u32::try_from(existing.len()).unwrap_or(u32::MAX);
    format!("BACKUP {}", highest.max(count).saturating_add(1))
}

/// Whether the word typed to delete the first backup is the one asked for
/// ("confermo" in Italian, "confirm" in English): spaces around and upper or
/// lower case don't matter.
pub fn confirms_deletion(typed: &str, word: &str) -> bool {
    typed.trim().to_lowercase() == word.to_lowercase()
}

/// The newest backup is missing or older than [`BACKUP_REMIND_DAYS`]: in days, how old
/// (`None` when there is none at all).
pub fn backup_overdue(newest_unix: Option<u64>, now_unix: u64) -> Option<Option<u64>> {
    match newest_unix {
        None => Some(None),
        Some(newest) => {
            let days = now_unix.saturating_sub(newest) / (24 * 3600);
            (days > BACKUP_REMIND_DAYS).then_some(Some(days))
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum BackupError {
    /// Not JSON, or not an AFLA TWEAKS backup.
    NotABackup,
    /// Made by a newer version of AFLA TWEAKS.
    TooNew,
}

impl BackupBundle {
    pub const FORMAT: &'static str = "afla-tweaks-backup";
    pub const VERSION: u32 = 1;

    pub fn new(
        app_version: &str,
        created_unix: u64,
        settings: Settings,
        presets: Vec<Preset>,
    ) -> Self {
        Self {
            format: Self::FORMAT.to_string(),
            version: Self::VERSION,
            app_version: app_version.to_string(),
            created_unix,
            settings,
            presets,
            tweaks: Vec::new(),
            startup: Vec::new(),
            name: None,
            original: false,
            kept: Kept::default(),
        }
    }

    /// The same, with the state of the optimizations.
    pub fn with_tweaks(mut self, tweaks: Vec<TweakState>) -> Self {
        self.tweaks = tweaks;
        self
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn from_json(text: &str) -> Result<Self, BackupError> {
        let bundle: BackupBundle =
            serde_json::from_str(text).map_err(|_| BackupError::NotABackup)?;
        if bundle.format != Self::FORMAT {
            return Err(BackupError::NotABackup);
        }
        if bundle.version > Self::VERSION {
            return Err(BackupError::TooNew);
        }
        let mut kept = bundle.kept;
        kept.automatic = kept.automatic.map(Automatic::sanitized);
        Ok(Self {
            settings: bundle.settings.sanitized(),
            kept,
            ..bundle
        })
    }
}

#[cfg(test)]
mod auto_tests {
    use super::*;

    const DAY: u64 = 24 * 3600;

    #[test]
    fn the_first_backup_holds_everything_and_the_limits_stay() {
        let chosen = BackupOptions {
            app_data: false,
            tweaks: false,
            windows: false,
            with_point: false,
            max_count: 5,
            ..Default::default()
        };
        let all = chosen.complete();
        assert!(all.app_data && all.tweaks && all.windows);
        assert!(all.with_point && all.with_drivers);
        assert_eq!((all.max_count, all.auto), (5, chosen.auto));
    }

    #[test]
    fn automatic_backups_come_when_due() {
        let weekly = BackupOptions::default();
        assert!(weekly.auto_due(None, 10));
        assert!(!weekly.auto_due(Some(0), 6 * DAY));
        assert!(weekly.auto_due(Some(0), 7 * DAY));
        let off = BackupOptions {
            auto: AutoBackup::Off,
            ..weekly
        };
        assert!(!off.auto_due(None, 10));
    }

    #[test]
    fn old_automatic_backups_go_first() {
        let options = BackupOptions {
            max_count: 5,
            max_mb: 10,
            ..BackupOptions::default()
        };
        let mb = 1024 * 1024;
        // Count limit: positions 5 and 6 are too many.
        assert_eq!(options.to_prune(&[mb; 7]), vec![5, 6]);
        // Space limit: 4 + 4 MB fit, the third 4 MB doesn't.
        assert_eq!(options.to_prune(&[4 * mb, 4 * mb, 4 * mb, mb]), vec![2]);
        // The newest stays even when it alone is too big.
        assert_eq!(options.to_prune(&[20 * mb, mb]), vec![1]);
    }

    #[test]
    fn a_missing_or_old_backup_is_overdue() {
        assert_eq!(backup_overdue(None, 0), Some(None));
        assert_eq!(backup_overdue(Some(0), 30 * DAY), None);
        assert_eq!(backup_overdue(Some(0), 31 * DAY), Some(Some(31)));
    }

    #[test]
    fn hand_edited_limits_snap_back() {
        let options = BackupOptions {
            max_count: 7,
            max_mb: 3,
            ..BackupOptions::default()
        }
        .sanitized();
        assert_eq!((options.max_count, options.max_mb), (10, 50));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Language, ThemeChoice};

    fn preset(name: &str) -> Preset {
        Preset {
            name: name.to_string(),
            settings: Settings::default(),
            created_unix: 1,
            export: None,
        }
    }

    #[test]
    fn backups_are_numbered_and_named() {
        assert_eq!(next_backup_name(&[]), "BACKUP 1");
        let some = [
            Some("BACKUP 1".to_string()),
            Some("Prima del gioco".to_string()),
        ];
        assert_eq!(next_backup_name(&some), "BACKUP 3");
        // After BACKUP 2 was deleted, BACKUP 3 stays unique.
        let gap = [Some("BACKUP 1".to_string()), Some("BACKUP 3".to_string())];
        assert_eq!(next_backup_name(&gap), "BACKUP 4");
        // Old backups without a name still count.
        assert_eq!(next_backup_name(&[None, None]), "BACKUP 3");
        assert_eq!(
            clean_backup_name("  Prima   del  gioco "),
            Some("Prima del gioco".into())
        );
        assert_eq!(clean_backup_name("   "), None);
        assert_eq!(
            clean_backup_name(&"x".repeat(60)).map(|name| name.chars().count()),
            Some(BACKUP_NAME_MAX)
        );
    }

    #[test]
    fn the_first_backup_needs_the_typed_word() {
        assert!(confirms_deletion(" Confermo ", "confermo"));
        assert!(confirms_deletion("CONFIRM", "confirm"));
        assert!(!confirms_deletion("conferma", "confermo"));
        assert!(!confirms_deletion("", "confermo"));
    }

    #[test]
    fn a_name_is_kept_and_old_files_have_none() {
        let mut bundle = BackupBundle::new("0.0.1", 5, Settings::default(), Vec::new());
        let json: serde_json::Value = serde_json::from_str(&bundle.to_json()).unwrap();
        assert!(json.get("name").is_none());
        bundle.name = Some("BACKUP 1".into());
        let read = BackupBundle::from_json(&bundle.to_json()).unwrap();
        assert_eq!(read.name.as_deref(), Some("BACKUP 1"));
    }

    #[test]
    fn the_rest_is_kept_and_old_files_have_none() {
        let mut bundle = BackupBundle::new("0.4.1", 5, Settings::default(), Vec::new());
        assert!(!bundle.to_json().contains("kept"));
        let read = BackupBundle::from_json(&bundle.to_json()).unwrap();
        assert!(read.kept.is_empty());
        let macros = r#"{"on":true}"#.to_string();
        bundle.kept.files.insert("macros.json".into(), macros);
        bundle.kept.windows.before("input/pointer-speed", None);
        bundle.kept.power_plan = Some("plan".into());
        assert_eq!(BackupBundle::from_json(&bundle.to_json()), Ok(bundle));
    }

    #[test]
    fn bundle_round_trips() {
        let settings = Settings {
            theme: ThemeChoice::Light,
            language: Language::En,
            ..Default::default()
        };
        let bundle = BackupBundle::new("0.0.1", 42, settings, vec![preset("Gaming")]);
        assert_eq!(BackupBundle::from_json(&bundle.to_json()), Ok(bundle));
    }

    #[test]
    fn rejects_other_files() {
        assert_eq!(
            BackupBundle::from_json(r#"{ "hello": 1 }"#),
            Err(BackupError::NotABackup)
        );
        let mut bundle = BackupBundle::new("0.0.1", 1, Settings::default(), vec![]);
        bundle.format = "something-else".into();
        assert_eq!(
            BackupBundle::from_json(&bundle.to_json()),
            Err(BackupError::NotABackup)
        );
    }

    #[test]
    fn rejects_newer_versions() {
        let mut bundle = BackupBundle::new("9.0", 1, Settings::default(), vec![]);
        bundle.version = 99;
        assert_eq!(
            BackupBundle::from_json(&bundle.to_json()),
            Err(BackupError::TooNew)
        );
    }

    #[test]
    fn upsert_replaces_by_name() {
        let mut list = PresetList::default();
        list.upsert(preset("Gaming"));
        let mut replacement = preset("gaming");
        replacement.created_unix = 9;
        list.upsert(replacement);
        assert_eq!(list.presets.len(), 1);
        assert_eq!(list.presets[0].created_unix, 9);
    }

    #[test]
    fn merge_skips_existing_names() {
        let mut list = PresetList::default();
        list.upsert(preset("Gaming"));
        let added = list.merge(vec![preset("GAMING"), preset("Work")]);
        assert_eq!(added, 1);
        assert_eq!(list.presets.len(), 2);
    }
}

#[cfg(test)]
mod old_format_tests {
    use super::*;

    #[test]
    fn backups_with_the_old_home_section_still_load() {
        // Development builds of 0.0.1 saved a customizable home in backups.
        let mut value =
            serde_json::to_value(BackupBundle::new("0.0.1", 1, Settings::default(), vec![]))
                .unwrap();
        value.as_object_mut().unwrap().insert(
            "home".into(),
            serde_json::json!({ "version": 1, "base": { "tiles": [] } }),
        );
        assert!(BackupBundle::from_json(&value.to_string()).is_ok());
    }
}
