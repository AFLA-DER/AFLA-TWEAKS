//! The file "Export" makes: the parts the user picked, and nothing about the
//! others. Importing reads it back, and the user picks again what to take.
//! A backup and a file of optimizations are read too.

use serde::{Deserialize, Serialize};

use crate::backup::{BackupBundle, BackupError, Preset};
use crate::profile::Profile;
use crate::schedule::{AutoUpdates, CleanupPlan};
use crate::settings::Settings;
use crate::startup::StartupState;
use crate::tweak_file::{self, TweakList};
use crate::tweaks::TweakId;

/// The largest file read: a picture of 8 MB written as text, and the rest.
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    /// How the app looks: theme, color, menu, bar, text, animations, home.
    Look,
    /// How it behaves: the other settings.
    Settings,
    /// Name and picture.
    Account,
    /// The optimizations that are on.
    Tweaks,
    /// Which programs start with Windows.
    Startup,
    /// Automatic updates and cleanup, with the folders to leave alone.
    Automatic,
}

impl Part {
    pub const ALL: [Part; 6] = [
        Part::Look,
        Part::Settings,
        Part::Account,
        Part::Tweaks,
        Part::Startup,
        Part::Automatic,
    ];
}

/// Some of the parts, one bit each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parts(u8);

impl Default for Parts {
    fn default() -> Self {
        Parts::ALL
    }
}

impl Parts {
    pub const ALL: Parts = Parts(0b11_1111);
    pub const NONE: Parts = Parts(0);

    pub fn has(self, part: Part) -> bool {
        self.0 & (1 << part as u8) != 0
    }

    pub fn toggle(&mut self, part: Part) {
        self.0 ^= 1 << part as u8;
    }

    pub fn is_empty(self) -> bool {
        self.0 & Self::ALL.0 == 0
    }

    pub fn of(parts: impl IntoIterator<Item = Part>) -> Parts {
        Parts(parts.into_iter().fold(0, |all, part| all | 1 << part as u8))
    }
}

/// The user's profile, with the picture inside the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Account {
    pub profile: Profile,
    /// The picture's bytes in Base64, when it is not one of the app's icons.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Automatic {
    pub updates: AutoUpdates,
    /// Programs that never update by themselves.
    #[serde(default)]
    pub excluded: Vec<String>,
    pub cleanup: CleanupPlan,
    #[serde(default)]
    pub keep: Vec<String>,
}

impl Automatic {
    pub fn sanitized(mut self) -> Self {
        self.updates = self.updates.sanitized();
        self.cleanup = self.cleanup.sanitized();
        self
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Export {
    format: String,
    version: u32,
    pub app_version: String,
    pub created_unix: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub settings: Option<Settings>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub account: Option<Account>,
    /// Names, not `TweakId`: one of a newer version must not spoil the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tweaks: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub startup: Option<Vec<StartupState>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub automatic: Option<Automatic>,
    /// The presets of a backup: added to those there are, never in their place.
    #[serde(default, skip)]
    pub presets: Vec<Preset>,
}

const FORMAT: &str = "afla-tweaks-export";
const VERSION: u32 = 1;

impl Export {
    pub fn new(app_version: &str, created_unix: u64) -> Self {
        Self {
            format: FORMAT.into(),
            version: VERSION,
            app_version: app_version.into(),
            created_unix,
            look: None,
            settings: None,
            account: None,
            tweaks: None,
            startup: None,
            automatic: None,
            presets: Vec::new(),
        }
    }

    /// Puts in the look, the behavior or both, each without a trace of the
    /// other: what was not picked is not in the file.
    pub fn with_settings(mut self, now: &Settings, parts: Parts) -> Self {
        self.look = parts
            .has(Part::Look)
            .then(|| with_look(Settings::default(), now));
        self.settings = parts
            .has(Part::Settings)
            .then(|| with_behavior(Settings::default(), now));
        self
    }

    /// What it holds.
    pub fn parts(&self) -> Parts {
        Parts::of(Part::ALL.into_iter().filter(|part| match part {
            Part::Look => self.look.is_some(),
            Part::Settings => self.settings.is_some(),
            Part::Account => self.account.is_some(),
            Part::Tweaks => self.tweaks.is_some(),
            Part::Startup => self.startup.is_some(),
            Part::Automatic => self.automatic.is_some(),
        }))
    }

    pub fn tweak_list(&self) -> TweakList {
        TweakList::from_names(self.tweaks.iter().flatten().map(String::as_str))
    }

    /// `now` with the parts of the settings picked from here.
    pub fn applied_to(&self, now: &Settings, picked: Parts) -> Settings {
        let mut settings = *now;
        if let Some(behavior) = self
            .settings
            .as_ref()
            .filter(|_| picked.has(Part::Settings))
        {
            settings = with_behavior(settings, behavior);
        }
        if let Some(look) = self.look.as_ref().filter(|_| picked.has(Part::Look)) {
            settings = with_look(settings, look);
        }
        settings
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Reads an export, a backup or a file of optimizations.
    pub fn from_json(text: &str) -> Result<Self, BackupError> {
        let text = text.trim_start_matches('\u{feff}');
        if let Ok(list) = tweak_file::names(text) {
            return Ok(Self {
                tweaks: Some(list),
                ..Self::new("", 0)
            });
        }
        match BackupBundle::from_json(text) {
            Ok(bundle) => return Ok(Self::from_backup(bundle)),
            Err(BackupError::TooNew) => return Err(BackupError::TooNew),
            Err(BackupError::NotABackup) => {}
        }
        let export: Export = serde_json::from_str(text).map_err(|_| BackupError::NotABackup)?;
        if export.format != FORMAT {
            return Err(BackupError::NotABackup);
        }
        if export.version > VERSION {
            return Err(BackupError::TooNew);
        }
        Ok(export.sanitized())
    }

    fn sanitized(mut self) -> Self {
        self.look = self.look.map(Settings::sanitized);
        self.settings = self.settings.map(Settings::sanitized);
        self.automatic = self.automatic.map(Automatic::sanitized);
        self
    }

    fn from_backup(bundle: BackupBundle) -> Self {
        let on = |state: &&crate::backup::TweakState| state.on;
        Self {
            look: Some(bundle.settings),
            settings: Some(bundle.settings),
            tweaks: (!bundle.tweaks.is_empty()).then(|| {
                let on = bundle.tweaks.iter().filter(on);
                on.map(|state| state.id.key().to_string()).collect()
            }),
            startup: (!bundle.startup.is_empty()).then_some(bundle.startup),
            account: bundle.kept.account,
            automatic: bundle.kept.automatic,
            presets: bundle.presets,
            ..Self::new(&bundle.app_version, bundle.created_unix)
        }
    }

    /// A preset saved before 0.4.0: all the settings of that moment.
    pub fn from_settings(settings: Settings, created_unix: u64) -> Self {
        Self {
            look: Some(settings),
            settings: Some(settings),
            ..Self::new("", created_unix)
        }
    }

    /// The optimizations that are on, by name.
    pub fn names(on: &[TweakId]) -> Vec<String> {
        on.iter().map(|id| id.key().to_string()).collect()
    }
}

/// `base` with the look of `look`.
fn with_look(base: Settings, look: &Settings) -> Settings {
    Settings {
        theme: look.theme,
        accent: look.accent,
        compact_rows: look.compact_rows,
        animations: look.animations,
        animation_speed: look.animation_speed,
        smooth_scroll: look.smooth_scroll,
        sidebar: look.sidebar,
        sidebar_width: look.sidebar_width,
        sidebar_fit: look.sidebar_fit,
        docked_style: look.docked_style,
        menu_position: look.menu_position,
        menu_handle: look.menu_handle,
        search_bar: look.search_bar,
        title_bar: look.title_bar,
        title_line: look.title_line,
        font: look.font,
        text_scale: look.text_scale,
        glow: look.glow,
        home: look.home,
        optimize_layout: look.optimize_layout,
        ..base
    }
}

/// `base` with everything else of `other`, but never a permission to use the
/// Internet (PRD §6.8) nor what the app has already told the user.
fn with_behavior(base: Settings, other: &Settings) -> Settings {
    Settings {
        internet: base.internet,
        tray_hint_shown: base.tray_hint_shown,
        ..with_look(*other, &base)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Accent, CloseAction, Consent, InternetUse, Language, ThemeChoice};

    fn other() -> Settings {
        let mut other = Settings {
            theme: ThemeChoice::Light,
            accent: Accent::Green,
            language: Language::En,
            close_action: CloseAction::Exit,
            tray_hint_shown: true,
            ..Settings::default()
        };
        other.internet.set(InternetUse::Programs, Consent::Allowed);
        other
    }

    #[test]
    fn a_part_not_picked_is_not_in_the_file() {
        let export = Export::new("0.4.0", 7).with_settings(&other(), Parts::of([Part::Look]));
        assert_eq!(export.parts(), Parts::of([Part::Look]));
        let look = export.look.unwrap();
        assert_eq!(look.accent, Accent::Green);
        assert_eq!(look.language, Settings::default().language);
        assert_eq!(look.close_action, Settings::default().close_action);
        assert_eq!(look.internet, Settings::default().internet);
    }

    #[test]
    fn importing_changes_only_what_is_picked() {
        let export = Export::new("0.4.0", 7).with_settings(&other(), Parts::ALL);
        let read = Export::from_json(&export.to_json()).unwrap();
        assert_eq!(read, export);
        let now = Settings::default();
        let look = read.applied_to(&now, Parts::of([Part::Look]));
        assert_eq!(
            (look.theme, look.language),
            (ThemeChoice::Light, now.language)
        );
        let behavior = read.applied_to(&now, Parts::of([Part::Settings]));
        assert_eq!(
            (behavior.theme, behavior.language),
            (now.theme, Language::En)
        );
        // Permissions and what was already said never travel.
        let all = read.applied_to(&now, Parts::ALL);
        assert_eq!(all.internet, now.internet);
        assert!(!all.tray_hint_shown);
        assert_eq!(read.applied_to(&now, Parts::NONE), now);
    }

    #[test]
    fn a_backup_and_a_list_of_tweaks_are_read_too() {
        let id = TweakId::ALL[0];
        let state = |id, on| crate::backup::TweakState { id, on };
        let bundle = BackupBundle::new("0.3.0", 5, other(), Vec::new())
            .with_tweaks(vec![state(id, true), state(TweakId::ALL[1], false)]);
        let read = Export::from_json(&bundle.to_json()).unwrap();
        assert_eq!(
            read.parts(),
            Parts::of([Part::Look, Part::Settings, Part::Tweaks])
        );
        assert_eq!(read.tweak_list().known, [id]);
        let list = Export::from_json(&tweak_file::to_json(&[id], "0.4.0", 5)).unwrap();
        assert_eq!(list.parts(), Parts::of([Part::Tweaks]));
        assert_eq!(list.tweak_list().known, [id]);
    }

    #[test]
    fn other_files_and_newer_ones_are_refused() {
        for text in ["", "{}", "[]", "{\"format\":\"x\"}"] {
            assert_eq!(Export::from_json(text), Err(BackupError::NotABackup));
        }
        let newer = Export {
            version: VERSION + 1,
            ..Export::new("9", 0)
        };
        assert_eq!(
            Export::from_json(&newer.to_json()),
            Err(BackupError::TooNew)
        );
    }

    #[test]
    fn a_saved_preset_keeps_its_parts() {
        let export = Export::new("0.4.0", 7).with_settings(&other(), Parts::of([Part::Look]));
        let preset = Preset {
            name: "A".into(),
            settings: other(),
            created_unix: 7,
            export: Some(Box::new(export.clone())),
        };
        let list = crate::backup::PresetList {
            presets: vec![preset],
        };
        let read = crate::backup::PresetList::from_json(&list.to_json());
        assert_eq!(read.presets[0].content(), export);
        // One saved before 0.4.0 has both parts of the settings.
        let text = list.to_json();
        let mut old: serde_json::Value = serde_json::from_str(&text).unwrap();
        old["presets"][0].as_object_mut().unwrap().remove("export");
        let read = crate::backup::PresetList::from_json(&old.to_string());
        let parts = read.presets[0].content().parts();
        assert_eq!(parts, Parts::of([Part::Look, Part::Settings]));
    }
}
