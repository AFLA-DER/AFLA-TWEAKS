//! Preferences, presets and backups, stored in %APPDATA%\AFLA TWEAKS.
//!
//! settings.json  the current settings
//! presets.json   named presets
//! backups\       backup files (settings, presets and which optimizations were on);
//!                the automatic ones start with "auto-"
//!
//! Every change of settings or optimization can be undone with Ctrl+Z (`undo`),
//! and every result goes to the log (`crate::logs`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use afla_core::backup::{
    BackupBundle, BackupError, BackupOptions, Kept, Preset, PresetList, TweakState,
};
use afla_core::graphics::SavedColors;
use afla_core::log::LogTag;
use afla_core::originals::{Original, Originals};
use afla_core::settings::{AnimationLevel, Language, Settings, TemperatureUnit, UiMode};
use afla_core::startup::StartupState;
use afla_core::transfer::Export;
use afla_core::tweaks::{CatalogTweak, TweakId, TweakJournal, catalog};
use afla_core::window_state::WindowState;
use afla_system::resident::serde_json;
use gpui_kit::{App, Global, SharedString};

use crate::i18n::{Tr, tr};
use crate::resident_link::{Protection, TweakAction, TweakError};

pub struct AppSettings(pub Settings);
impl Global for AppSettings {}

pub struct AppPresets(pub PresetList);
impl Global for AppPresets {}

/// The result of the last backup, preset, import or export action.
#[derive(Clone, Debug)]
pub struct Notice {
    pub text: SharedString,
    pub ok: bool,
}

pub struct AppNotice(pub Option<Notice>);
impl Global for AppNotice {}

/// Whether Windows shows animations. Read at startup and again with every
/// monitor reading, so the app follows a change made while it runs.
pub struct WindowsAnimations(pub bool);
impl Global for WindowsAnimations {}

pub fn windows_animations(cx: &App) -> bool {
    cx.try_global::<WindowsAnimations>().is_none_or(|on| on.0)
}

/// The animation level in use: the chosen one, or the one Windows suggests.
pub fn animation_level(cx: &App) -> AnimationLevel {
    settings(cx).animations.resolve(windows_animations(cx))
}

/// Re-reads the Windows animation setting; when it changed, the app follows.
pub fn check_windows_animations(cx: &mut App) {
    let on = afla_system::desktop::animations_enabled();
    if on != windows_animations(cx) {
        cx.set_global(WindowsAnimations(on));
        let settings = settings(cx);
        crate::theme::apply(&settings, cx);
        cx.refresh_windows();
    }
}

/// Shown in Settings without the user's folder name.
pub const SETTINGS_FILE_HINT: &str = r"%APPDATA%\AFLA TWEAKS\settings.json";

pub fn settings(cx: &App) -> Settings {
    cx.global::<AppSettings>().0
}

pub fn presets(cx: &App) -> Vec<Preset> {
    cx.global::<AppPresets>().0.presets.clone()
}

pub fn notice(cx: &App) -> Option<Notice> {
    cx.global::<AppNotice>().0.clone()
}

/// %APPDATA%AFLA TWEAKS. Development builds only: AFLA_DEV_DATA_DIR=<folder> uses
/// another folder, so tests never touch the real settings or tweak journal.
pub(crate) fn data_dir() -> Option<PathBuf> {
    if cfg!(debug_assertions)
        && let Some(dir) = std::env::var_os("AFLA_DEV_DATA_DIR")
    {
        return Some(PathBuf::from(dir));
    }
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("AFLA TWEAKS"))
}

fn settings_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("settings.json"))
}

fn presets_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("presets.json"))
}

pub fn backups_dir() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("backups"))
}

pub(crate) fn read(path: Option<PathBuf>) -> Option<String> {
    std::fs::read_to_string(path?).ok()
}

/// Every data file goes through here: temporary file, then one-step swap
/// (TRD §5.4), so a crash never leaves it half written.
pub(crate) fn write(path: &Path, text: &str) -> std::io::Result<()> {
    afla_system::atomic_file::write(path, text.as_bytes())
}

/// The whole file, or `None` when it is bigger than `max`: it is not one the
/// app made, and is never read whole.
pub fn read_capped(path: &Path, max: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read as _;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(max + 1)
        .read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= max).then_some(bytes))
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

/// Local date and time, e.g. "23/11/2026 14:05".
pub fn format_time(unix: u64) -> String {
    chrono::DateTime::from_timestamp(unix as i64, 0)
        .map(|time| {
            time.with_timezone(&chrono::Local)
                .format("%d/%m/%Y %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

/// How the numbers of this process are written: every process that shows them
/// without `init` calls it with the settings it read.
pub(crate) fn use_formats(settings: &Settings) {
    afla_core::format::set_fahrenheit(settings.temperature == TemperatureUnit::Fahrenheit);
    afla_core::format::set_english(settings.language == Language::En);
}

/// The page open last (Settings › General).
fn last_page_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("last-page.txt"))
}

pub fn last_page() -> Option<String> {
    read(last_page_path())
}

pub fn save_last_page(id: &str) {
    if let Some(path) = last_page_path() {
        let _ = write(&path, id);
    }
}

fn linux_list_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("linux-list.json"))
}

pub fn boot_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("boot.json"))
}

/// What every program did at the last sign-in.
pub fn boot() -> Option<afla_core::startup::Boot> {
    serde_json::from_str(&read(boot_path())?).ok()
}

/// Follows this sign-in and keeps what it saw. It takes a minute and a half.
pub fn measure_boot() {
    if let Some(boot) = afla_system::startup::measure_boot()
        && let (Some(path), Ok(json)) = (boot_path(), serde_json::to_string(&boot))
    {
        let _ = write(&path, &json);
    }
}

/// Microsoft's list of Linux distributions as it arrived the last time.
pub fn linux_list() -> Option<Vec<afla_core::linux::Online>> {
    serde_json::from_str(&read(linux_list_path())?).ok()
}

pub fn save_linux_list(list: &[afla_core::linux::Online]) {
    if let (Some(path), Ok(json)) = (linux_list_path(), serde_json::to_string(list)) {
        let _ = write(&path, &json);
    }
}

fn linux_desktops_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("linux-desktops.json"))
}

/// The distributions the app put a desktop in, by name.
pub fn linux_desktops() -> Vec<String> {
    read(linux_desktops_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn keep_linux_desktop(name: &str, has: bool) {
    let mut all = linux_desktops();
    all.retain(|one| one != name);
    all.extend(has.then(|| name.to_string()));
    if let (Some(path), Ok(json)) = (linux_desktops_path(), serde_json::to_string(&all)) {
        let _ = write(&path, &json);
    }
}

fn linux_limits_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("linux-limits.json"))
}

/// What each distribution may use, by name; one without limits is not there.
pub fn linux_limits() -> BTreeMap<String, afla_core::linux::Limits> {
    read(linux_limits_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn keep_linux_limits(name: &str, limits: afla_core::linux::Limits) {
    let mut all = linux_limits();
    match limits == Default::default() {
        true => all.remove(name),
        false => all.insert(name.to_string(), limits),
    };
    if let (Some(path), Ok(json)) = (linux_limits_path(), serde_json::to_string(&all)) {
        let _ = write(&path, &json);
    }
}

/// Settings › Data › "Delete the app's data": what the app keeps about the
/// user and itself. Never here: the backups, the original values of Windows
/// (`originali.json`, `tweaks.json`, `first-change.json`, `attivita.json`,
/// `piani.json`), what the mouse and the screens had before a game
/// (`mouse-before.json`, `screen-before.json`) and the jobs with a task in
/// Windows (`schedule.json`). The administrator's copy of the changed keys
/// stays in its folder: without the list deleted here it counts for nothing.
/// Gives the names it could not delete.
pub fn delete_data() -> Vec<String> {
    let kept = data_dir().map_or_else(Vec::new, |dir| delete_data_in(&dir));
    // The changed keys rest at once, also if the app has to stay open.
    afla_system::remap::look_again();
    kept
}

fn delete_data_in(dir: &Path) -> Vec<String> {
    const FILES: [&str; 35] = [
        "settings.json",
        "presets.json",
        "profile.json",
        "notifications.json",
        "logs.jsonl",
        "window.json",
        "preview-window.json",
        "export-folder.txt",
        "last-page.txt",
        "colori.json",
        "picture-window.json",
        "screen-sizes.json",
        "ignored-advice.json",
        "ram-chips.json",
        "latest-drivers.json",
        "service-plan.json",
        "disk-tests.json",
        "macros.json",
        "remaps.json",
        "app-measure.json",
        "mouse-profiles.json",
        "mouse-battery.json",
        "screen-rules.json",
        "welcome.json",
        "viste-eventi.json",
        "cleanup-report.json",
        "cleanup-auto.json",
        "update-check.json",
        "program-sizes.txt",
        "boot.json",
        "linux-list.json",
        "linux-desktops.json",
        "linux-limits.json",
        "missing.json",
        "notification-icon.png",
    ];
    // The pictures of the profile and of the battery icon have a number in
    // their name.
    let pictures = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| name.starts_with("avatar-") || name.starts_with("battery-picture-"));
    let mut kept = Vec::new();
    for name in FILES.into_iter().map(str::to_string).chain(pictures) {
        let path = dir.join(&name);
        if path.exists() && std::fs::remove_file(&path).is_err() {
            kept.push(name);
        }
    }
    let icons = dir.join("icon-cache");
    if icons.exists() && std::fs::remove_dir_all(&icons).is_err() {
        kept.push("icon-cache".to_string());
    }
    kept
}

/// Loads saved settings and presets and applies them. Call once at startup.
pub fn init(cx: &mut App) {
    let settings = read(settings_path())
        .map(|text| Settings::from_json(&text))
        .unwrap_or_default();
    let presets = read(presets_path())
        .map(|text| PresetList::from_json(&text))
        .unwrap_or_default();
    use_formats(&settings);
    cx.set_global(AppSettings(settings));
    cx.set_global(AppPresets(presets));
    cx.set_global(AppNotice(None));
    let journal = read(tweaks_path())
        .map(|text| TweakJournal::from_json(&text))
        .unwrap_or_default();
    cx.set_global(AppTweaks(journal));
    cx.set_global(WindowsAnimations(afla_system::desktop::animations_enabled()));
    sweep_disk_test();
    crate::theme::apply(&settings, cx);
}

/// Changes settings, applies them to every window and saves them. Ctrl+Z
/// brings the previous ones back.
pub fn update(cx: &mut App, edit: impl FnOnce(&mut Settings)) {
    let before = settings(cx);
    let mut settings = before;
    edit(&mut settings);
    let settings = settings.sanitized();
    if settings != before {
        remember(cx, Undo::Settings(Box::new(before)));
    }
    put_settings(cx, settings);
    // Every change goes to the log, with what it changed, so it can be taken back there.
    if settings != before {
        let fields = afla_core::log::changed_settings(&before, &settings).join(", ");
        let text = format!("{} ({fields})", tr(cx).log_settings_changed);
        crate::logs::change(
            cx,
            LogTag::App,
            text,
            afla_core::log::LogUndo::Settings {
                before: Box::new(before),
                after: Box::new(settings),
            },
        );
    }
}

/// Keeps how a page was arranged (sort, column widths) for the next start,
/// quietly: not in Ctrl+Z or the log, like a window's size.
pub fn save_view(cx: &mut App, edit: impl FnOnce(&mut Settings)) {
    let mut settings = settings(cx);
    edit(&mut settings);
    let settings = settings.sanitized();
    if settings != self::settings(cx) {
        put_settings(cx, settings);
    }
}

/// Shows a text size while its slider is dragged: applied everywhere at once,
/// but not saved, logged or added to Ctrl+Z (the release does that, once).
pub fn preview_text_scale(cx: &mut App, percent: u16) {
    let mut settings = settings(cx);
    settings.text_scale = percent;
    let settings = settings.sanitized();
    if settings != self::settings(cx) {
        cx.set_global(AppSettings(settings));
        crate::theme::apply(&settings, cx);
        cx.refresh_windows();
    }
}

/// Shows a glow strength while its slider is dragged: applied everywhere at
/// once, but not saved or logged (the release does that, once).
pub fn preview_glow(cx: &mut App, percent: u16) {
    let mut settings = settings(cx);
    settings.glow = percent;
    let settings = settings.sanitized();
    if settings != self::settings(cx) {
        cx.set_global(AppSettings(settings));
        crate::theme::apply(&settings, cx);
        cx.refresh_windows();
    }
}

fn put_settings(cx: &mut App, settings: Settings) {
    let before = self::settings(cx);
    use_formats(&settings);
    cx.set_global(AppSettings(settings));
    crate::theme::apply(&settings, cx);
    if (before.theme, before.accent) != (settings.theme, settings.accent)
        && crate::theme::accent_refused(settings.theme, settings.accent)
    {
        crate::notifications::report_accent_refused(cx, settings.theme);
    }
    if let Some(path) = settings_path()
        && let Err(error) = write(&path, &settings.to_json())
    {
        eprintln!("Could not save settings: {error}");
    }
    cx.refresh_windows();
}

/// The result of an action about the app itself, shown under it and written
/// to the log.
pub fn set_notice(cx: &mut App, text: impl Into<SharedString>, ok: bool) {
    set_notice_in(cx, LogTag::App, text, ok);
}

/// The result of an action, shown under it and written to the log with `tag`.
pub fn set_notice_in(cx: &mut App, tag: LogTag, text: impl Into<SharedString>, ok: bool) {
    let text: SharedString = text.into();
    if ok {
        crate::logs::info(cx, tag, text.to_string());
        crate::party::dress::cheer(cx);
    } else {
        crate::logs::error(cx, tag, text.to_string());
    }
    show_notice(cx, text, ok);
}

/// Advice shown under an action, not written to the log (nothing was done).
pub fn show_tip(cx: &mut App, text: impl Into<SharedString>) {
    show_notice(cx, text.into(), true);
}

pub(crate) fn show_notice(cx: &mut App, text: SharedString, ok: bool) {
    cx.set_global(AppNotice(Some(Notice { text, ok })));
    cx.refresh_windows();
}

/// A failed action about the app itself (see `set_failure_in`).
pub fn set_failure(cx: &mut App, detail: impl std::fmt::Display) {
    set_failure_in(cx, LogTag::App, detail);
}

/// A failed action: plain words in Base mode, the system's own message in Pro.
/// The log always keeps the system's message (and its error code), with `tag`.
pub fn set_failure_in(cx: &mut App, tag: LogTag, detail: impl std::fmt::Display) {
    let tr = tr(cx);
    let detail = format!("{} {detail}", tr.operation_failed);
    crate::logs::error(cx, tag, detail.clone());
    let text = match settings(cx).mode {
        UiMode::Base => tr.operation_failed_base.to_string(),
        UiMode::Pro => detail,
    };
    show_notice(cx, text.into(), false);
}

// ---------------------------------------------------------------- Undo

/// Something Ctrl+Z can take back.
enum Undo {
    /// The settings before a change.
    Settings(Box<Settings>),
    /// An optimization, and whether it was on before.
    Tweak(TweakId, bool),
}

/// The changes Ctrl+Z can take back, newest last.
#[derive(Default)]
pub struct UndoStack(Vec<Undo>);
impl Global for UndoStack {}

/// How many changes Ctrl+Z can go back.
const UNDO_LIMIT: usize = 50;

fn remember(cx: &mut App, undo: Undo) {
    if cx.try_global::<UndoStack>().is_none() {
        cx.set_global(UndoStack::default());
    }
    let stack = &mut cx.global_mut::<UndoStack>().0;
    stack.push(undo);
    if stack.len() > UNDO_LIMIT {
        stack.remove(0);
    }
}

/// Ctrl+Z: takes back the last change to the settings or to an optimization.
pub fn undo(cx: &mut App) {
    let tr = tr(cx);
    let last = if cx.try_global::<UndoStack>().is_some() {
        cx.global_mut::<UndoStack>().0.pop()
    } else {
        None
    };
    match last {
        None => show_notice(cx, tr.undo_nothing.into(), true),
        Some(Undo::Settings(before)) => {
            let before = undone_settings(&settings(cx), *before);
            put_settings(cx, before);
            set_notice(cx, tr.undo_settings, true);
        }
        Some(Undo::Tweak(id, was_on)) => {
            apply_tweak(cx, id, was_on, Some(!was_on));
        }
    }
}

/// The settings Ctrl+Z brings back: those from before the change.
fn undone_settings(now: &Settings, mut before: Settings) -> Settings {
    // How a page is arranged (saved quietly, `save_view`) is not a
    // change Ctrl+Z takes back.
    before.processes.sort = now.processes.sort;
    before.processes.widths = now.processes.widths;
    before.logs = now.logs;
    // Nor is the notice about the icon by the clock (also `save_view`): once
    // shown, it is not shown again.
    before.tray_hint_shown = now.tray_hint_shown;
    before
}

/// The settings a backup gives back: all of its own, what the window's X does
/// included, but never an Internet permission the user took away, and the
/// notice about the icon by the clock is not shown again.
fn restored_settings(current: &Settings, backup: Settings) -> Settings {
    Settings {
        internet: current.internet,
        tray_hint_shown: current.tray_hint_shown,
        ..backup
    }
}

/// The settings "Reset" gives: the defaults, but the notice about the icon by
/// the clock, once shown, is not shown again.
pub(crate) fn reset_settings(current: &Settings) -> Settings {
    Settings {
        tray_hint_shown: current.tray_hint_shown,
        ..Settings::default()
    }
}

fn save_presets(cx: &mut App, list: PresetList) -> std::io::Result<()> {
    let text = list.to_json();
    cx.set_global(AppPresets(list));
    match presets_path() {
        Some(path) => write(&path, &text),
        None => Ok(()),
    }
}

// ---------------------------------------------------------------- Presets

/// Keeps a copy of an export in the app, under `name` or the next free one.
pub fn save_preset(cx: &mut App, name: &str, export: Export) -> std::io::Result<()> {
    let mut list = cx.global::<AppPresets>().0.clone();
    let taken: Vec<String> = list.presets.iter().map(|one| one.name.clone()).collect();
    list.presets.push(Preset {
        name: crate::transfer::free_preset_name(name, &taken),
        settings: settings(cx),
        created_unix: export.created_unix,
        export: Some(Box::new(export)),
    });
    save_presets(cx, list)
}

/// Adds the presets of a backup to those there are. Returns how many.
pub fn add_presets(cx: &mut App, others: Vec<Preset>) -> usize {
    let mut list = cx.global::<AppPresets>().0.clone();
    let added = list.merge(others);
    let _ = save_presets(cx, list);
    added
}

pub fn delete_preset(cx: &mut App, name: &str) {
    let tr = tr(cx);
    let mut list = cx.global::<AppPresets>().0.clone();
    list.presets.retain(|preset| preset.name != name);
    match save_presets(cx, list) {
        Ok(()) => set_notice(cx, format!("{}: {name}", tr.preset_deleted), true),
        Err(error) => set_failure(cx, error),
    }
}

// ---------------------------------------------------------------- Backups

#[derive(Clone, Debug)]
pub struct BackupFile {
    pub path: PathBuf,
    pub created_unix: u64,
    pub size: u64,
    pub presets: usize,
    /// How many optimizations' states it keeps.
    pub tweaks: usize,
    /// Made by itself (Backup › Options); only these are cleaned up by the limits.
    pub auto: bool,
    /// The name the user gave it, or "BACKUP n" given when it was made.
    pub name: Option<String>,
    /// The original one ("Originale"): the PC as it was before AFLA TWEAKS
    /// changed anything. Never cleaned up by itself; deleting it asks for a
    /// typed word.
    pub first: bool,
}

/// Which optimizations are on now.
fn tweak_states() -> Vec<TweakState> {
    TweakId::ALL
        .into_iter()
        .filter_map(|id| {
            afla_system::tweaks::is_applied(id)
                .ok()
                .map(|on| TweakState { id, on })
        })
        .collect()
}

fn current_bundle(cx: &App, options: BackupOptions, auto: bool) -> BackupBundle {
    let mut bundle = BackupBundle::new(
        env!("CARGO_PKG_VERSION"),
        now_unix(),
        settings(cx),
        presets(cx),
    );
    if options.tweaks {
        bundle.tweaks = tweak_states();
        bundle.startup = afla_system::startup::list()
            .iter()
            .map(|entry| entry.state())
            .collect();
    }
    bundle.kept = crate::full_backup::collect(cx, options, auto);
    bundle
}

/// Backups in the app folder, newest first.
pub fn list_backups() -> Vec<BackupFile> {
    let Some(dir) = backups_dir() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<BackupFile> = entries
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .filter_map(|path| {
            let text = std::fs::read_to_string(&path).ok()?;
            let bundle = BackupBundle::from_json(&text).ok()?;
            let auto = path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with("auto-"));
            Some(BackupFile {
                size: text.len() as u64,
                created_unix: bundle.created_unix,
                presets: bundle.presets.len(),
                tweaks: bundle.tweaks.len(),
                auto,
                name: bundle.name,
                first: bundle.original,
                path,
            })
        })
        .collect();
    files.sort_by_key(|file| std::cmp::Reverse(file.created_unix));
    files
}

/// How a backup comes to be.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Made {
    ByItself,
    ByHand,
    /// The one the app suggests; `original`: the PC before any change.
    Complete {
        original: bool,
    },
}

/// Gives the file.
fn write_backup(cx: &App, kind: Made) -> std::io::Result<PathBuf> {
    let dir = backups_dir().ok_or(std::io::ErrorKind::NotFound)?;
    let options = settings(cx).backups;
    let auto = kind == Made::ByItself;
    let options = match kind {
        Made::Complete { .. } => options.complete(),
        _ => options,
    };
    let name = format!(
        "{}backup-{}.json",
        if auto { "auto-" } else { "" },
        chrono::Local::now().format("%Y%m%d-%H%M%S")
    );
    // Numbered when made: "BACKUP 1" for the first, and so on.
    let names: Vec<Option<String>> = list_backups().into_iter().map(|file| file.name).collect();
    let mut bundle = current_bundle(cx, options, auto);
    bundle.name = Some(afla_core::backup::next_backup_name(&names));
    bundle.original = kind == Made::Complete { original: true };
    let path = dir.join(name);
    write(&path, &bundle.to_json())?;
    Ok(path)
}

/// Writes the name in the file of a backup.
pub fn name_backup(path: &Path, name: &str, tr: &'static Tr) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let mut bundle = BackupBundle::from_json(&text).map_err(|_| tr.not_a_backup.to_string())?;
    bundle.name = afla_core::backup::clean_backup_name(name);
    write(path, &bundle.to_json()).map_err(|error| error.to_string())
}

/// Gives a backup a new name (empty: back to none); its date and time stay.
pub fn rename_backup(cx: &mut App, path: &Path, name: &str) {
    let tr = tr(cx);
    match name_backup(path, name, tr) {
        Ok(()) => set_notice_in(cx, LogTag::Backup, tr.backup_renamed, true),
        Err(error) => set_failure_in(cx, LogTag::Backup, error),
    }
}

/// A backup made by hand: its file. `system_backup::finish` says it is done,
/// after what needs the administrator.
pub fn create_backup(cx: &mut App) -> Option<PathBuf> {
    match write_backup(cx, Made::ByHand) {
        Ok(path) => Some(path),
        Err(error) => {
            set_failure_in(cx, LogTag::Backup, error);
            None
        }
    }
}

/// The backup of the PC as it is before AFLA TWEAKS changes anything (first-run
/// setup, or accepted before the first change): it becomes "Originale". When
/// there is one already, a normal backup with everything in it all the same.
/// Gives its file, as `create_backup`.
pub fn create_original_backup(cx: &mut App) -> Option<PathBuf> {
    let original = !has_original_backup();
    match write_backup(cx, Made::Complete { original }) {
        Ok(path) => {
            answer_original_offer();
            Some(path)
        }
        Err(error) => {
            set_failure_in(cx, LogTag::Backup, error);
            None
        }
    }
}

pub fn has_original_backup() -> bool {
    list_backups().iter().any(|backup| backup.first)
}

fn original_offer_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("first-change.json"))
}

/// The first change to Windows is about to happen with no original backup, and
/// the user hasn't answered the offer to make one yet (the setup's backup was
/// skipped). Answered once, it isn't asked again: later backups are normal.
pub fn original_offer_pending() -> bool {
    !has_original_backup() && original_offer_path().is_some_and(|path| !path.exists())
}

/// Notes that the offer was answered (yes or no), in first-change.json.
pub fn answer_original_offer() {
    if let Some(path) = original_offer_path()
        && let Err(error) = write(&path, "{\"answered\": true}\n")
    {
        eprintln!("Could not save the backup offer: {error}");
    }
}

/// A backup made by itself: quietly (only the log says so), then the oldest
/// automatic ones beyond the limits of Backup › Options are deleted.
pub fn auto_backup(cx: &mut App) {
    let tr = tr(cx);
    match write_backup(cx, Made::ByItself) {
        Ok(_) => crate::logs::info(cx, LogTag::Backup, tr.backup_auto_done),
        Err(error) => {
            crate::logs::error(
                cx,
                LogTag::Backup,
                format!("{} {error}", tr.backup_auto_failed),
            );
            return;
        }
    }
    let options = settings(cx).backups;
    // The first backup (the PC before any change) is never cleaned up.
    let autos: Vec<BackupFile> = list_backups()
        .into_iter()
        .filter(|file| file.auto && !file.first)
        .collect();
    let sizes: Vec<u64> = autos.iter().map(|file| file.size).collect();
    for index in options.to_prune(&sizes) {
        let file = &autos[index];
        match std::fs::remove_file(&file.path) {
            Ok(()) => crate::logs::info(
                cx,
                LogTag::Backup,
                format!(
                    "{} {}",
                    tr.backup_auto_pruned,
                    format_time(file.created_unix)
                ),
            ),
            Err(error) => crate::logs::error(
                cx,
                LogTag::Backup,
                format!("{} {error}", tr.operation_failed),
            ),
        }
    }
}

/// Makes an automatic backup when one is due (Backup › Options).
pub fn auto_backup_if_due(cx: &mut App) {
    let newest = list_backups().first().map(|file| file.created_unix);
    if settings(cx).backups.auto_due(newest, now_unix()) {
        auto_backup(cx);
    }
}

/// Applies a backup file: settings are replaced, presets are added.
fn restore_from(cx: &mut App, path: &Path, success: &str) {
    let tr = tr(cx);
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            set_failure_in(cx, LogTag::Backup, error);
            return;
        }
    };
    match BackupBundle::from_json(&text) {
        Ok(mut bundle) => {
            let added = add_presets(cx, std::mem::take(&mut bundle.presets));
            // A restore never gives back an Internet permission the user took away (PRD §6.8).
            update(cx, |settings| {
                *settings = restored_settings(settings, bundle.settings)
            });
            let mut switched = 0;
            for state in &bundle.tweaks {
                if afla_system::tweaks::on_this_pc(state.id)
                    && afla_system::tweaks::is_applied(state.id) == Ok(!state.on)
                {
                    apply_tweak(cx, state.id, state.on, None);
                    switched += 1;
                }
            }
            let tr = crate::i18n::tr(cx);
            let mut message = if added > 0 {
                format!("{success} · +{added} {}", tr.presets_short)
            } else {
                success.to_string()
            };
            if switched > 0 {
                message.push_str(&format!(" · {switched} {}", tr.tweaks_put_back));
            }
            let startup = restore_startup(&bundle.startup);
            if startup > 0 {
                message.push_str(&format!(" · {startup} {}", tr.startup_put_back));
            }
            let errors = crate::full_backup::give_back_app(&bundle.kept, cx);
            crate::schedule::sync_tasks(cx);
            crate::cleanup_plan::sync_task(cx);
            if errors.is_empty() {
                set_notice_in(cx, LogTag::Backup, message.clone(), true);
            } else {
                set_failure_in(cx, LogTag::Backup, errors.join(" · "));
            }
            give_back_windows(cx, bundle, message, errors);
        }
        Err(BackupError::TooNew) => set_notice_in(cx, LogTag::Backup, tr.backup_too_new, false),
        Err(BackupError::NotABackup) => set_notice_in(cx, LogTag::Backup, tr.not_a_backup, false),
    }
}

/// The values of Windows of a backup, off the window's thread and after the
/// optimizations that go through the resident: some write a power plan too.
/// `message`: what was put back so far; `errors`: what was not.
fn give_back_windows(cx: &mut App, bundle: BackupBundle, message: String, errors: Vec<String>) {
    let at = crate::i18n::at(cx);
    cx.spawn(async move |cx| {
        let pending = |cx: &mut App| (bundle.tweaks.iter()).any(|one| admin_pending(cx, one.id));
        while cx.update(pending) {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(200))
                .await;
        }
        let kept = bundle.kept;
        let job = async move { crate::full_backup::give_back_windows(&kept, at) };
        let mut back = cx.background_executor().spawn(job).await;
        if back == Default::default() {
            return;
        }
        back.errors.splice(0..0, errors);
        cx.update(|cx| {
            if back.errors.is_empty() {
                let put_back = tr(cx).windows_put_back;
                let said = format!("{message} · {} {put_back}", back.changed);
                set_notice_in(cx, LogTag::Backup, said, true);
            } else {
                set_failure_in(cx, LogTag::Backup, back.errors.join(" · "));
            }
        });
    })
    .detach();
}

/// Startup entries back as they were; those that are gone stay gone. Returns
/// how many changed.
pub fn restore_startup(states: &[StartupState]) -> usize {
    let now = afla_system::startup::list();
    states
        .iter()
        .filter(|saved| {
            now.iter().any(|entry| {
                entry.source == saved.source
                    && entry.name == saved.name
                    && entry.enabled != saved.enabled
            }) && afla_system::startup::set_enabled(saved.source, &saved.name, saved.enabled)
                .is_ok()
        })
        .count()
}

pub fn restore_backup(cx: &mut App, path: &Path) {
    let message = tr(cx).backup_restored;
    restore_from(cx, path, message);
}

pub fn delete_backup(cx: &mut App, path: &Path) {
    let tr = tr(cx);
    match std::fs::remove_file(path) {
        Ok(()) => set_notice_in(cx, LogTag::Backup, tr.backup_deleted, true),
        Err(error) => set_failure_in(cx, LogTag::Backup, error),
    }
}

pub fn documents_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(|home| PathBuf::from(home).join("Documents"))
        .unwrap_or_else(|| PathBuf::from("."))
}

// ---------------------------------------------------------------- Tweaks

/// Original values of the Windows tweaks applied by AFLA TWEAKS.
pub struct AppTweaks(pub TweakJournal);
impl Global for AppTweaks {}

/// How the values of the Power and Personalization pages were before the app
/// changed them (`originali.json`). One change at a time: two that read and
/// write the file together would lose an original.
static ORIGINALS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn originals_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("originali.json"))
}

pub fn originals() -> Originals {
    read(originals_path())
        .map(|text| Originals::from_json(&text))
        .unwrap_or_default()
}

pub fn edit_originals(edit: impl FnOnce(&mut Originals)) -> Result<(), String> {
    let _one = ORIGINALS.lock().unwrap_or_else(|held| held.into_inner());
    let path = originals_path().ok_or("no data folder")?;
    let mut all = originals();
    edit(&mut all);
    write(&path, &all.to_json()).map_err(|error| error.to_string())
}

fn screen_sizes_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("screen-sizes.json"))
}

/// The diagonals the user corrected, in tenths of an inch, by Windows' path of
/// the monitor.
pub fn screen_sizes() -> std::collections::BTreeMap<String, u16> {
    read(screen_sizes_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_screen_sizes(sizes: &std::collections::BTreeMap<String, u16>) {
    if let Some((path, text)) = screen_sizes_path().zip(serde_json::to_string(sizes).ok()) {
        // Only how the drawing looks: not worth a message.
        let _ = write(&path, &text);
    }
}

fn latest_drivers_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("latest-drivers.json"))
}

/// The makers' latest driver for each graphics card, by the card's id, as the
/// user's last check found it.
pub fn latest_drivers() -> std::collections::BTreeMap<String, String> {
    read(latest_drivers_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Keeps what a check found; a card whose maker didn't answer stays as it was.
pub fn save_latest_drivers(found: std::collections::BTreeMap<String, String>) {
    let mut all = latest_drivers();
    all.extend(found);
    if let Some(path) = latest_drivers_path()
        && let Ok(text) = serde_json::to_string(&all)
        && let Err(error) = write(&path, &text)
    {
        eprintln!("Could not save the latest drivers: {error}");
    }
}

fn ignored_advice_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("ignored-advice.json"))
}

/// The home page's advice the user ignores, by its key.
pub fn ignored_advice() -> std::collections::BTreeSet<String> {
    read(ignored_advice_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_ignored_advice(all: &std::collections::BTreeSet<String>) -> Result<(), String> {
    let path = ignored_advice_path().ok_or("no data folder")?;
    let text = serde_json::to_string(all).map_err(|error| error.to_string())?;
    write(&path, &text).map_err(|error| error.to_string())
}

fn ram_chips_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("ram-chips.json"))
}

/// What the memory's chips said the last time they were read.
pub fn ram_chips() -> afla_core::ram_chip::Saved {
    read(ram_chips_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_ram_chips(all: &afla_core::ram_chip::Saved) -> Result<(), String> {
    let path = ram_chips_path().ok_or("no data folder")?;
    let text = serde_json::to_string(all).map_err(|error| error.to_string())?;
    write(&path, &text).map_err(|error| error.to_string())
}

fn service_plan_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("service-plan.json"))
}

/// The answers and the changes of "Tailored services".
pub fn service_plan() -> afla_core::service_plan::Saved {
    read(service_plan_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_service_plan(saved: &afla_core::service_plan::Saved) {
    if let Some((path, text)) = service_plan_path().zip(serde_json::to_string(saved).ok())
        && let Err(error) = write(&path, &text)
    {
        eprintln!("Could not save the service plan: {error}");
    }
}

fn disk_tests_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("disk-tests.json"))
}

/// The results of the Disk test page.
pub fn disk_tests() -> afla_core::disk_test::Saved {
    read(disk_tests_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_disk_tests(saved: &afla_core::disk_test::Saved) {
    if let Some((path, text)) = disk_tests_path().zip(serde_json::to_string(saved).ok())
        && let Err(error) = write(&path, &text)
    {
        eprintln!("Could not save the disk tests: {error}");
    }
}

fn macros_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("macros.json"))
}

/// The macros of the Macros page. They stay on this PC: neither
/// the presets nor an export hold them.
pub fn macros() -> afla_core::macros::Macros {
    read(macros_path())
        .map(|text| afla_core::macros::Macros::from_json(&text))
        .unwrap_or_default()
}

pub fn save_macros(all: &afla_core::macros::Macros) -> Result<(), String> {
    let path = macros_path().ok_or("no data folder")?;
    let text = serde_json::to_string(all).map_err(|error| error.to_string())?;
    write(&path, &text).map_err(|error| error.to_string())
}

fn measure_plan_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("app-measure.json"))
}

/// The measurement made while an app is open (Live monitor).
pub fn measure_plan() -> afla_core::app_measure::Plan {
    read(measure_plan_path())
        .map(|text| afla_core::app_measure::Plan::from_json(&text))
        .unwrap_or_default()
}

pub fn save_measure_plan(plan: &afla_core::app_measure::Plan) -> Result<(), String> {
    let path = measure_plan_path().ok_or("no data folder")?;
    let text = serde_json::to_string(plan).map_err(|error| error.to_string())?;
    write(&path, &text).map_err(|error| error.to_string())
}

/// The keys and buttons that do something else. `afla_system::remap` reads the
/// same file.
pub fn remaps() -> afla_core::remap::Remaps {
    read(data_dir().map(|dir| dir.join(afla_system::remap::FILE)))
        .map(|text| afla_core::remap::Remaps::from_json(&text))
        .unwrap_or_default()
}

pub fn save_remaps(all: &afla_core::remap::Remaps) -> Result<(), String> {
    let folder = data_dir().ok_or("no data folder")?;
    let text = serde_json::to_string(all).map_err(|error| error.to_string())?;
    write(&folder.join(afla_system::remap::FILE), &text).map_err(|error| error.to_string())?;
    afla_system::remap::look_again();
    Ok(())
}

fn mouse_file(name: &str) -> Option<String> {
    read(data_dir().map(|dir| dir.join(name)))
}

/// The size the screens take in each game.
pub fn screen_rules() -> afla_core::screen_rules::Rules {
    mouse_file(afla_system::screen_watch::RULES)
        .map(|text| afla_core::screen_rules::Rules::from_json(&text))
        .unwrap_or_default()
}

pub fn save_screen_rules(all: &afla_core::screen_rules::Rules) -> Result<(), String> {
    let folder = data_dir().ok_or("no data folder")?;
    let text = serde_json::to_string(all).map_err(|error| error.to_string())?;
    write(&folder.join(afla_system::screen_watch::RULES), &text).map_err(|error| error.to_string())
}

/// What the mouse does in each game.
pub fn mouse_profiles() -> afla_core::mouse_profiles::Profiles {
    mouse_file(afla_system::mouse_watch::PROFILES)
        .map(|text| afla_core::mouse_profiles::Profiles::from_json(&text))
        .unwrap_or_default()
}

pub fn save_mouse_profiles(all: &afla_core::mouse_profiles::Profiles) -> Result<(), String> {
    let folder = data_dir().ok_or("no data folder")?;
    let text = serde_json::to_string(all).map_err(|error| error.to_string())?;
    write(&folder.join(afla_system::mouse_watch::PROFILES), &text)
        .map_err(|error| error.to_string())
}

/// The profile the mouse has now, if a game gave it one.
pub fn mouse_applied() -> Option<afla_core::mouse_profiles::Applied> {
    serde_json::from_str(&mouse_file(afla_system::mouse_watch::APPLIED)?).ok()
}

pub fn mouse_charges() -> afla_core::mouse::Charges {
    mouse_file(afla_system::mouse_watch::CHARGES)
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Deletes the test file a power cut left on a drive.
fn sweep_disk_test() {
    let mut saved = disk_tests();
    if saved
        .pending
        .take_if(|path| afla_system::disk_test::sweep(path))
        .is_some()
    {
        save_disk_tests(&saved);
    }
}

/// The screen colors the user chose (`colori.json`), given back to a driver
/// that forgets them at a restart.
fn colors_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("colori.json"))
}

pub fn colors() -> SavedColors {
    read(colors_path())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Notes them as in use in this sign-in.
pub fn edit_colors(edit: impl FnOnce(&mut SavedColors)) -> Result<(), String> {
    let path = colors_path().ok_or("no data folder")?;
    let mut all = colors();
    edit(&mut all);
    all.signin = afla_system::session::signin_unix().unwrap_or_default();
    let text = serde_json::to_string_pretty(&all).map_err(|error| error.to_string())?;
    write(&path, &text).map_err(|error| error.to_string())
}

/// At sign-in, or when the first window after it opens.
pub fn restore_colors() {
    let signin = afla_system::session::signin_unix().unwrap_or_default();
    // Noted first: a window opened meanwhile must not do it again.
    if colors().due(signin) && edit_colors(|_| ()).is_ok() {
        afla_system::graphics::start_restore();
    }
}

/// Gives the screens back the light Windows forgot: at sign-in, and after the
/// app changed how they are set. Off the window's thread.
pub fn restore_lights() {
    use afla_core::light::{Light, forgotten};
    use afla_system::display::{curve, hdr, layout};
    let colors = colors();
    let screens = hdr::read();
    for (id, device) in layout::names() {
        let chosen = Light::saved(&colors.saved, &id);
        // With HDR on Windows has its own.
        if chosen == Light::default() || screens.iter().any(|one| one.id == id && one.on) {
            continue;
        }
        if let Some(now) = curve::read(&device)
            && forgotten(&now, colors.found(&id), chosen)
            && curve::write(&device, &chosen.over(&now)).is_ok()
        {
            let _ = edit_colors(|all| all.set_found(&id, &now));
        }
    }
}

/// Changes a value of Windows from `before` to `now` with `change`. No
/// original on disk, no change; it goes once the value is as before.
pub fn change_with_original(
    key: &str,
    before: Option<Original>,
    now: Option<Original>,
    change: impl FnOnce() -> Result<(), String>,
) -> Result<(), String> {
    edit_originals(|all| all.before(key, before.clone()))?;
    let changed = change();
    let holds = if changed.is_ok() { now } else { before };
    changed.and(edit_originals(|all| all.after(key, &holds)))
}

fn tweaks_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("tweaks.json"))
}

pub fn tweak_journal(cx: &App) -> TweakJournal {
    cx.global::<AppTweaks>().0.clone()
}

fn save_journal(cx: &mut App, journal: TweakJournal) -> std::io::Result<()> {
    let text = journal.to_json();
    cx.set_global(AppTweaks(journal));
    match tweaks_path() {
        Some(path) => write(&path, &text),
        None => Ok(()),
    }
}

fn tweak_title(cx: &App, id: TweakId) -> &'static str {
    crate::optimize_page::tweak_text(id, settings(cx).language).0
}

/// Turns a tweak on (saving the original values first) or off (putting them
/// back). With Backup › Options › "Before every change" a backup comes first;
/// Ctrl+Z switches it back.
pub fn set_tweak(cx: &mut App, id: TweakId, on: bool) -> bool {
    if settings(cx).backups.before_changes {
        auto_backup(cx);
    }
    let was_on = afla_system::tweaks::is_applied(id).unwrap_or(!on);
    if needs_admin(id) {
        // Ctrl+Z is remembered when the resident answers.
        let switch = AdminSwitch {
            id,
            on,
            was_on: Some(was_on),
            remember: true,
            batch: None,
        };
        switch_admin(cx, switch, Protection::Ask);
        return true;
    }
    if on && wants_point(cx) {
        apply_after_point(cx, vec![(id, was_on)]);
        return true;
    }
    let done = apply_tweak(cx, id, on, Some(was_on));
    if done {
        remember(cx, Undo::Tweak(id, was_on));
    }
    done
}

/// Tweaks the app switched on and that were found off: someone else changed
/// them (see `TweakJournal::changed_elsewhere`).
pub fn note_changed_elsewhere(cx: &mut App, ids: &[TweakId]) {
    let mut journal = tweak_journal(cx);
    let mut new = false;
    for &id in ids {
        new |= journal.changed_elsewhere(id);
    }
    if new && let Err(error) = save_journal(cx, journal) {
        eprintln!("Could not save the tweak journal: {error}");
    }
}

/// The user switched a tweak with its own switch: switched off, "apply in one
/// go" leaves it alone unless asked; switched on, that is forgotten.
pub fn remember_hand_switch(cx: &mut App, id: TweakId, on: bool) {
    let mut journal = tweak_journal(cx);
    if journal.turned_off_by_hand(id) == !on {
        return;
    }
    journal.switched_by_hand(id, on);
    if let Err(error) = save_journal(cx, journal) {
        eprintln!("Could not save the tweak journal: {error}");
    }
}

/// "Apply in one go": one backup first (Backup › Options › "Before every
/// change"), then each tweak, reported one by one. The administrator ones
/// answer later, through the resident, and get their Ctrl+Z entry only when
/// it says they worked, as with their own switch.
pub fn apply_in_one_go(cx: &mut App, ids: &[TweakId]) {
    if ids.is_empty() {
        return;
    }
    if settings(cx).backups.before_changes {
        auto_backup(cx);
    }
    // With System Protection off, one question for all of them.
    let batch = Some(crate::resident_link::new_batch());
    let wait = wants_point(cx);
    if wait {
        let user = ids.iter().filter(|id| !needs_admin(**id));
        apply_after_point(cx, user.map(|id| (*id, false)).collect());
    }
    for &id in ids {
        if needs_admin(id) {
            let switch = AdminSwitch {
                id,
                on: true,
                was_on: Some(false),
                remember: true,
                batch,
            };
            switch_admin(cx, switch, Protection::Ask);
        } else if !wait && apply_tweak(cx, id, true, Some(false)) {
            remember(cx, Undo::Tweak(id, false));
        }
    }
}

/// File Explorer could not be restarted after a tweak that needs it: the
/// change still waits for it.
#[derive(Default)]
pub struct ExplorerWaiting(pub bool);
impl Global for ExplorerWaiting {}

/// Restarts File Explorer in the background, so the window never freezes,
/// after a tweak that only shows once it starts again.
fn restart_explorer_soon(cx: &mut App) {
    cx.set_global(ExplorerWaiting(false));
    let restart = cx
        .background_executor()
        .spawn(async { afla_system::processes::restart_explorer() });
    cx.spawn(async move |cx| {
        let result = restart.await;
        cx.update(|cx| {
            if let Err(error) = result {
                cx.set_global(ExplorerWaiting(true));
                let tr = tr(cx);
                set_failure_in(
                    cx,
                    LogTag::Windows,
                    format!("{} {error}", tr.opt_explorer_failed),
                );
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

/// Restarts the PC, after the user confirmed it. Development builds only
/// restart with AFLA_DEV_ALLOW_REBOOT=1: tests click the button too.
pub fn restart_pc(cx: &mut App) {
    let tr = tr(cx);
    if cfg!(debug_assertions)
        && crate::app::dev_env("AFLA_DEV_ALLOW_REBOOT").as_deref() != Some("1")
    {
        crate::logs::info(
            cx,
            LogTag::Windows,
            "Development build: the PC restart was skipped.",
        );
        show_notice(cx, tr.opt_reboot_skipped.into(), true);
        return;
    }
    crate::logs::info(cx, LogTag::Windows, tr.opt_reboot_now);
    if let Err(error) = afla_system::session::restart_pc() {
        set_failure_in(
            cx,
            LogTag::Windows,
            format!("{} {error}", tr.opt_reboot_failed),
        );
    }
}

/// Written by the resident with the administrator, never by the window.
pub fn needs_admin(id: TweakId) -> bool {
    catalog(id).is_some_and(CatalogTweak::needs_admin)
}

/// One administrator tweak sent to the resident.
#[derive(Clone, Copy, Debug)]
pub struct AdminSwitch {
    pub id: TweakId,
    pub on: bool,
    /// Given for the user's own changes (see `apply_tweak`).
    pub was_on: Option<bool>,
    /// Ctrl+Z gets an entry when it worked (not when Ctrl+Z itself asked).
    pub remember: bool,
    /// The switches of one "Apply in one go" (`resident_link::new_batch`):
    /// with System Protection off, one choice covers them all. `None`: asked
    /// about alone, like each tweak of a backup restore.
    pub batch: Option<u32>,
}

/// The administrator tweaks waiting for the resident's answer, and how the
/// user wants each: a second click on one of them is done after the answer.
#[derive(Default)]
pub struct AdminPending(std::collections::HashMap<TweakId, bool>);
impl Global for AdminPending {}

/// Still waiting for the resident's answer about this one.
pub fn admin_pending(cx: &App, id: TweakId) -> bool {
    admin_wanted(cx, id).is_some()
}

/// How the user wants this one, while the resident works on it.
pub fn admin_wanted(cx: &App, id: TweakId) -> Option<bool> {
    cx.try_global::<AdminPending>()?.0.get(&id).copied()
}

/// Backup › "Restore point before every tweak": whether these tweaks, which
/// don't need the administrator, wait for the day's restore point.
fn wants_point(cx: &App) -> bool {
    let s = settings(cx);
    s.backups.restore_point && s.mode == UiMode::Pro && crate::resident_link::ready(cx)
}

/// Turns on tweaks that don't need the administrator once the day's restore
/// point is there. With System Protection off they go on without one, and it
/// is said; when the point fails they stay off.
fn apply_after_point(cx: &mut App, ids: Vec<(TweakId, bool)>) {
    use crate::i18n::system_backup as text;
    let Some(&(first, _)) = ids.first() else {
        return;
    };
    let at = crate::i18n::at(cx);
    let name = format!("{} {}", tr(cx).restore_point_before, tweak_title(cx, first));
    let job = crate::resident_link::restore_point(cx, "first", &name);
    show_notice(cx, text::FIRST_WORKING[at].into(), true);
    cx.spawn(async move |cx| {
        let result = job.answer.await.unwrap_or(Err(TweakError::NoResident));
        cx.update(|cx| {
            let reply = match result {
                Ok(reply) => reply,
                Err(error) => {
                    let error = crate::resident_link::error_text(cx, error);
                    let said = text::FIRST_FAILED[at].replace("{error}", &error);
                    set_failure_in(cx, LogTag::Backup, said);
                    cx.refresh_windows();
                    return;
                }
            };
            for (id, was_on) in ids {
                if apply_tweak(cx, id, true, Some(was_on)) {
                    remember(cx, Undo::Tweak(id, was_on));
                }
            }
            if reply["restore_point"].as_bool() == Some(false) {
                set_notice_in(cx, LogTag::Backup, text::FIRST_OFF[at], false);
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

/// Asks the resident to switch an administrator tweak (restore point and
/// emergency kit come first, on its side) and reports when it answers. With
/// System Protection off the user chooses first (`ProtectionAsk`).
pub fn switch_admin(cx: &mut App, switch: AdminSwitch, protection: Protection) {
    if cx.try_global::<AdminPending>().is_none() {
        cx.set_global(AdminPending::default());
    }
    let pending = &mut cx.global_mut::<AdminPending>().0;
    if pending.insert(switch.id, switch.on).is_some() {
        return;
    }
    crate::resident_link::batch_sent(cx, switch);
    let action = if switch.on {
        TweakAction::Apply(protection)
    } else {
        TweakAction::Restore
    };
    let answer = crate::resident_link::tweak(cx, switch.id, action);
    let working = format!("{}: {}", tr(cx).opt_working, tweak_title(cx, switch.id));
    show_notice(cx, working.into(), true);
    cx.spawn(async move |cx| {
        let result = answer
            .await
            .unwrap_or_else(|_| Err(TweakError::Failed("no answer".into())));
        cx.update(|cx| admin_answered(cx, switch, result));
    })
    .detach();
}

fn admin_answered(cx: &mut App, switch: AdminSwitch, result: Result<bool, TweakError>) {
    let wanted = cx.global_mut::<AdminPending>().0.remove(&switch.id);
    let changed_mind = wanted.is_some_and(|wanted| wanted != switch.on);
    crate::resident_link::batch_answered(cx, switch);
    let tr = tr(cx);
    let AdminSwitch {
        id,
        on,
        was_on,
        remember: keep,
        ..
    } = switch;
    let result = match result {
        Ok(true) if on => Ok(tr.opt_applied),
        // Undo put the originals back, even when those were already optimized.
        Ok(_) if !on => Ok(tr.opt_restored),
        Ok(_) => Err("the values did not change".to_string()),
        // Switched back meanwhile: it is already as the user wants it.
        Err(TweakError::ProtectionOff) if changed_mind => {
            cx.set_global(AppNotice(None));
            cx.refresh_windows();
            return;
        }
        Err(TweakError::ProtectionOff) => {
            // First, so a switch sent again at once keeps its "In corso".
            cx.set_global(AppNotice(None));
            crate::resident_link::ask_protection(cx, switch);
            cx.refresh_windows();
            return;
        }
        Err(TweakError::NoResident) => Err(tr.opt_needs_admin.to_string()),
        Err(TweakError::Busy) => Err(tr.resident_busy.to_string()),
        Err(TweakError::Failed(error)) => Err(error),
    };
    if report_tweak(cx, id, on, was_on, result) {
        if keep && let Some(was_on) = was_on {
            remember(cx, Undo::Tweak(id, was_on));
        }
        if changed_mind {
            let back = AdminSwitch {
                on: !on,
                was_on: Some(on),
                batch: None,
                ..switch
            };
            switch_admin(cx, back, Protection::Ask);
        }
    }
    cx.refresh_windows();
}

/// Switches a tweak and says how it went. `was_on` is given for the user's own
/// changes: they get a notification and a log entry that can be taken back; a
/// bigger action (a restore) reports for the others. A failure always gets a
/// notification, with the system's message in Pro mode. Returns whether it worked.
fn apply_tweak(cx: &mut App, id: TweakId, on: bool, was_on: Option<bool>) -> bool {
    if needs_admin(id) {
        let switch = AdminSwitch {
            id,
            on,
            was_on,
            remember: false,
            batch: None,
        };
        switch_admin(cx, switch, Protection::Ask);
        return true;
    }
    let result = switch_here(cx, id, on);
    let done = report_tweak(cx, id, on, was_on, result);
    if done && id.takes_effect() == afla_core::tweaks::Effect::ExplorerRestart {
        restart_explorer_soon(cx);
    }
    done
}

/// Switches a tweak the window writes itself (not an administrator one): on,
/// with its original saved to disk first, or off, back to that original. Not
/// reported yet (`report_tweak`), and File Explorer is not restarted.
fn switch_here(cx: &mut App, id: TweakId, on: bool) -> Result<&'static str, String> {
    let tr = tr(cx);
    let mut journal = tweak_journal(cx);
    if on {
        // The original is saved to disk before anything changes.
        afla_system::tweaks::snapshot(id)
            .and_then(|saved| {
                let added = !journal.contains(id);
                journal.record(id, saved.clone(), now_unix());
                save_journal(cx, journal).map_err(|error| error.to_string())?;
                afla_system::tweaks::apply(id).inspect_err(|_| {
                    // It may have written part of the values: they go back first.
                    let restored = afla_system::tweaks::restore(id, Some(&saved)).is_ok();
                    let mut journal = tweak_journal(cx);
                    if forget_failed_apply(&mut journal, id, added, restored)
                        && let Err(error) = save_journal(cx, journal)
                    {
                        eprintln!("Could not save the tweak journal: {error}");
                    }
                })
            })
            .map(|()| tr.opt_applied)
    } else {
        let entry = journal.take(id);
        afla_system::tweaks::restore(id, entry.as_ref().map(|entry| entry.saved.as_slice()))
            .and_then(|()| save_journal(cx, journal).map_err(|error| error.to_string()))
            .map(|()| tr.opt_restored)
    }
}

/// After an apply that failed, once its values were put back (`restored`):
/// the journal entry this attempt added goes, since nothing changed. An entry
/// from before stays (it holds the first original), and so does this one when
/// the values could not go back: it is then the only copy of the original.
/// Returns whether the journal changed.
fn forget_failed_apply(
    journal: &mut TweakJournal,
    id: TweakId,
    added: bool,
    restored: bool,
) -> bool {
    added && restored && journal.take(id).is_some()
}

/// The notification, log entry and Windows notification for a switched tweak.
fn report_tweak(
    cx: &mut App,
    id: TweakId,
    on: bool,
    was_on: Option<bool>,
    result: Result<&str, String>,
) -> bool {
    let title = tweak_title(cx, id);
    match result {
        Ok(done) => {
            // Switched by the app itself: it counts as the app's again.
            let mut journal = tweak_journal(cx);
            if journal.switched_by_app(id)
                && let Err(error) = save_journal(cx, journal)
            {
                eprintln!("Could not save the tweak journal: {error}");
            }
            let text = format!("{done}: {title}");
            match was_on {
                Some(was_on) => {
                    show_notice(cx, text.clone().into(), true);
                    crate::logs::change(
                        cx,
                        LogTag::Windows,
                        text,
                        afla_core::log::LogUndo::Tweak { id, was_on },
                    );
                    crate::notifications::report_tweak(cx, title.to_string(), on, None);
                }
                None => {
                    // The "In corso" notice of this tweak gives way to the result.
                    let working = format!("{}: {title}", tr(cx).opt_working);
                    let shown = cx
                        .try_global::<AppNotice>()
                        .and_then(|notice| notice.0.as_ref())
                        .is_some_and(|notice| notice.text.as_ref() == working);
                    if shown {
                        show_notice(cx, text.clone().into(), true);
                    }
                    crate::logs::info(cx, LogTag::Windows, text);
                }
            }
            true
        }
        Err(error) => {
            set_failure_in(cx, LogTag::Windows, format!("{title}: {error}"));
            crate::notifications::report_tweak(cx, title.to_string(), on, Some(error));
            false
        }
    }
}

/// Undoes every tweak AFLA TWEAKS applied.
pub fn restore_all_tweaks(cx: &mut App) {
    let tr = tr(cx);
    let mut journal = tweak_journal(cx);
    let mut errors = Vec::new();
    for entry in journal.entries.clone() {
        match afla_system::tweaks::restore(entry.id, Some(&entry.saved)) {
            Ok(()) => {
                journal.take(entry.id);
                let text = format!("{}: {}", tr.opt_restored, tweak_title(cx, entry.id));
                crate::logs::info(cx, LogTag::Windows, text);
            }
            Err(error) => errors.push(format!("{}: {error}", tweak_title(cx, entry.id))),
        }
    }
    let explorer = errors.is_empty()
        && TweakId::ALL.into_iter().any(|id| {
            id.takes_effect() == afla_core::tweaks::Effect::ExplorerRestart
                && tweak_journal(cx).contains(id)
                && !journal.contains(id)
        });
    let saved = save_journal(cx, journal);
    if explorer {
        restart_explorer_soon(cx);
    }
    // The administrator tweaks the app applied are the ones in the emergency
    // kit: those go back to their originals, each reported when the resident
    // answers. A policy that was already set before AFLA TWEAKS stays.
    let admin = admin_tweaks_in_kit();
    if errors.is_empty() && saved.is_ok() {
        if admin.is_empty() {
            set_notice_in(cx, LogTag::Windows, tr.opt_all_restored, true);
        }
    } else {
        let mut detail = errors.join(" · ");
        if let Err(error) = saved {
            detail.push_str(&format!(" {error}"));
        }
        set_failure_in(cx, LogTag::Windows, detail);
    }
    for id in admin {
        let switch = AdminSwitch {
            id,
            on: false,
            was_on: None,
            remember: false,
            batch: None,
        };
        switch_admin(cx, switch, Protection::Ask);
    }
}

/// The administrator tweaks the app applied (the emergency kit) and when
/// each was last changed, in Unix seconds.
pub fn admin_applied_times() -> std::collections::HashMap<TweakId, u64> {
    let file = afla_system::admin_tweaks::kit_file(&afla_system::recovery::kit_dir());
    let kit = std::fs::read_to_string(file)
        .map(|text| afla_core::emergency_kit::EmergencyKit::from_json(&text))
        .unwrap_or_default();
    let mut times = std::collections::HashMap::new();
    for entry in &kit.entries {
        if let Some(id) = TweakId::ALL.into_iter().find(|id| id.key() == entry.tweak) {
            let time = times.entry(id).or_insert(0);
            *time = entry.changed_unix.max(*time);
        }
    }
    times
}

fn admin_tweaks_in_kit() -> Vec<TweakId> {
    let file = afla_system::admin_tweaks::kit_file(&afla_system::recovery::kit_dir());
    let kit = std::fs::read_to_string(file)
        .map(|text| afla_core::emergency_kit::EmergencyKit::from_json(&text))
        .unwrap_or_default();
    TweakId::ALL
        .into_iter()
        .filter(|id| needs_admin(*id))
        .filter(|id| kit.entries.iter().any(|entry| entry.tweak == id.key()))
        .collect()
}

// ---------------------------------------------------------------- Window

fn window_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("window.json"))
}

/// Where the window was when the app last closed, if that is still valid.
pub fn load_window_state() -> Option<WindowState> {
    WindowState::from_json(&read(window_path())?)
}

pub fn save_window_state(state: &WindowState) {
    if let Some(path) = window_path()
        && let Err(error) = write(&path, &state.to_json())
    {
        eprintln!("Could not save the window position: {error}");
    }
}

// ---------------------------------------------------------------- First run

fn welcome_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("welcome.json"))
}

/// The first-run setup was finished or skipped (`welcome.json` exists). Kept
/// apart from the settings, so resetting them or applying a preset doesn't
/// bring the setup back.
pub fn welcome_done() -> bool {
    welcome_path().is_none_or(|path| path.exists())
}

/// For the installer run as administrator, before the app opens the first
/// time: the setup finds Pro already chosen.
pub fn choose_pro_first() -> std::io::Result<()> {
    let Some(path) = settings_path().filter(|_| !welcome_done()) else {
        return Ok(());
    };
    let mut settings = crate::read_settings_capped(&path);
    settings.mode = afla_core::settings::UiMode::Pro;
    write(&path, &settings.to_json())
}

pub fn finish_welcome() {
    if let Some(path) = welcome_path()
        && let Err(error) = write(&path, "{\"done\": true}\n")
    {
        eprintln!("Could not save the first-run state: {error}");
    }
}

// ---------------------------------------------------------------- Installer restore

/// 0.2 block 7, before the installer closes or removes anything (an uninstall,
/// or a clean install over an installed copy): whether the chosen backup can
/// be restored there, where no resident runs and nothing has the
/// administrator. Changes nothing. `Err` is the whole reason, ready for the
/// installer's Failed card, after `inst_failed`:
/// - `inst_restore_needs_admin` when an administrator optimization of the
///   backup is on this PC and its state differs from the backup's or can't be
///   read (`{names}`: their names in the app's language, joined by ", ");
/// - `inst_restore_failed` when the file can't be read, is not a backup or is
///   too new (`{error}`: the system's message, the `not_a_backup` text or the
///   `backup_too_new` text; never one of those texts alone).
pub fn check_restore(cx: &App, path: &Path) -> Result<(), String> {
    checked_bundle(cx, path).map(|_| ())
}

/// 0.2 block 7: restores the chosen backup for the installer, as
/// `restore_backup` does, and says how it went. It never sends an
/// administrator optimization to a resident: when one would switch, it
/// returns `check_restore`'s reason before changing anything. Everything is
/// done when it returns, since the installer exits right after `Ok`: no
/// spawned task is relied on, so a File Explorer restart a restored
/// optimization needs runs before it returns, or its failure is in `Err`.
/// `Ok` only when every optimization and startup entry it had to switch went
/// back. `Err` is the reason for the Failed card: `check_restore`'s, or
/// `inst_restore_failed` with what did not go back, an optimization whose
/// state can't be read included (`{error}`: "name: error" parts joined by
/// " · ").
///
/// Gives the values of Windows still to put back, off the window's thread
/// (`full_backup::give_back_windows`).
pub fn restore_backup_checked(cx: &mut App, path: &Path) -> Result<Kept, String> {
    let mut bundle = checked_bundle(cx, path)?;
    let added = add_presets(cx, std::mem::take(&mut bundle.presets));
    // A restore never gives back an Internet permission the user took away (PRD §6.8).
    update(cx, |settings| {
        *settings = restored_settings(settings, bundle.settings)
    });
    let mut errors = Vec::new();
    let mut switched = 0;
    let mut explorer = false;
    for state in &bundle.tweaks {
        // The administrator ones already match (`checked_bundle`): none is sent.
        if needs_admin(state.id) || !afla_system::tweaks::on_this_pc(state.id) {
            continue;
        }
        match afla_system::tweaks::is_applied(state.id) {
            Ok(on) if on == state.on => {}
            Ok(_) => {
                let result = switch_here(cx, state.id, state.on);
                if let Err(error) = &result {
                    errors.push(format!("{}: {error}", tweak_title(cx, state.id)));
                }
                if report_tweak(cx, state.id, state.on, None, result) {
                    switched += 1;
                    explorer |=
                        state.id.takes_effect() == afla_core::tweaks::Effect::ExplorerRestart;
                }
            }
            Err(error) => errors.push(format!("{}: {error}", tweak_title(cx, state.id))),
        }
    }
    // Now, not in the background: the installer exits once this returns.
    if explorer && let Err(error) = afla_system::processes::restart_explorer() {
        errors.push(format!("{} {error}", tr(cx).opt_explorer_failed));
    }
    // Startup entries back as they were; those that are gone stay gone.
    let now = afla_system::startup::list();
    let mut startup = 0;
    for saved in &bundle.startup {
        let differs = now.iter().any(|entry| {
            entry.source == saved.source
                && entry.name == saved.name
                && entry.enabled != saved.enabled
        });
        if differs {
            match afla_system::startup::set_enabled(saved.source, &saved.name, saved.enabled) {
                Ok(()) => startup += 1,
                Err(error) => errors.push(format!("{}: {error}", saved.name)),
            }
        }
    }
    // The installer has no use for these two until now. What the app can't
    // save of its own stops nothing.
    crate::profile::init(cx);
    crate::schedule::init(cx, false, false);
    for error in crate::full_backup::give_back_app(&bundle.kept, cx) {
        crate::logs::error(cx, LogTag::Backup, error);
    }
    // In the restored language, as the installer's window now shows it.
    let tr = tr(cx);
    if !errors.is_empty() {
        set_failure_in(cx, LogTag::Backup, errors.join(" · "));
        return Err(restore_failed_reason(tr.inst_restore_failed, &errors));
    }
    let mut message = if added > 0 {
        format!("{} · +{added} {}", tr.backup_restored, tr.presets_short)
    } else {
        tr.backup_restored.to_string()
    };
    if switched > 0 {
        message.push_str(&format!(" · {switched} {}", tr.tweaks_put_back));
    }
    if startup > 0 {
        message.push_str(&format!(" · {startup} {}", tr.startup_put_back));
    }
    set_notice_in(cx, LogTag::Backup, message, true);
    Ok(bundle.kept)
}

/// Reads the backup the installer restores and checks it can be restored
/// there. `Err` is `check_restore`'s reason.
fn checked_bundle(cx: &App, path: &Path) -> Result<BackupBundle, String> {
    let tr = tr(cx);
    let bundle = parsed_backup(tr, std::fs::read_to_string(path))?;
    let blocked = admin_to_switch(&bundle.tweaks, |id| {
        afla_system::tweaks::on_this_pc(id).then(|| afla_system::tweaks::is_applied(id))
    });
    if blocked.is_empty() {
        return Ok(bundle);
    }
    let names: Vec<&str> = blocked.into_iter().map(|id| tweak_title(cx, id)).collect();
    Err(needs_admin_reason(tr.inst_restore_needs_admin, &names))
}

/// The backup file's text as a bundle. `Err` is the Failed-card reason, with
/// the system's message or the text for a file that is not a backup or is
/// too new.
fn parsed_backup(tr: &Tr, text: std::io::Result<String>) -> Result<BackupBundle, String> {
    let detail = match text.map(|text| BackupBundle::from_json(&text)) {
        Ok(Ok(bundle)) => return Ok(bundle),
        Err(error) => error.to_string(),
        Ok(Err(BackupError::NotABackup)) => tr.not_a_backup.to_string(),
        Ok(Err(BackupError::TooNew)) => tr.backup_too_new.to_string(),
    };
    Err(restore_failed_reason(tr.inst_restore_failed, &[detail]))
}

/// The administrator optimizations of a backup that a restore would switch,
/// which the installer can't do: those on this PC whose state differs from
/// the backup's or can't be read. `now` gives the state here, `None` for one
/// this PC doesn't have.
fn admin_to_switch(
    tweaks: &[TweakState],
    now: impl Fn(TweakId) -> Option<Result<bool, String>>,
) -> Vec<TweakId> {
    tweaks
        .iter()
        .filter(|state| needs_admin(state.id))
        .filter(|state| now(state.id).is_some_and(|here| here != Ok(state.on)))
        .map(|state| state.id)
        .collect()
}

/// `inst_restore_needs_admin` with the names, joined by ", ".
fn needs_admin_reason(template: &str, names: &[&str]) -> String {
    template.replace("{names}", &names.join(", "))
}

/// `inst_restore_failed` with what did not go back, joined by " · ".
fn restore_failed_reason(template: &str, parts: &[String]) -> String {
    template.replace("{error}", &parts.join(" · "))
}

#[cfg(test)]
mod tests {
    use afla_core::backup::{BackupBundle, TweakState};
    use afla_core::settings::{
        CloseAction, Consent, InternetPermissions, Language, Settings, ThemeChoice,
    };
    use afla_core::tweaks::{SavedValue, TweakId, TweakJournal};

    use super::{
        admin_to_switch, forget_failed_apply, needs_admin, needs_admin_reason, parsed_backup,
        reset_settings, restore_failed_reason, restored_settings, undone_settings,
    };
    use crate::i18n::{EN, IT};

    #[test]
    fn deleting_the_data_takes_the_picture_and_leaves_the_way_back() {
        let dir = std::env::temp_dir().join(format!("afla-delete-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("backups")).unwrap();
        for name in [
            "profile.json",
            "avatar-17.png",
            "remaps.json",
            "screen-rules.json",
            "cleanup-auto.json",
            "battery-picture-1.rgba",
            "battery-picture-3.rgba",
            "originali.json",
            "mouse-before.json",
            "screen-before.json",
        ] {
            std::fs::write(dir.join(name), "x").unwrap();
        }
        assert!(super::delete_data_in(&dir).is_empty());
        let mut left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name())
            .collect();
        left.sort();
        let way_back = [
            "backups",
            "mouse-before.json",
            "originali.json",
            "screen-before.json",
        ];
        assert_eq!(left, way_back);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Settings as they are now: the X exits, the notice about the icon was
    /// shown, WinGet may not use the Internet and the theme is light.
    fn now() -> Settings {
        Settings {
            close_action: CloseAction::Exit,
            tray_single_click: true,
            tray_hint_shown: true,
            theme: ThemeChoice::Light,
            language: Language::En,
            internet: InternetPermissions {
                programs: Consent::NotNow,
                icons: Consent::Unasked,
                network: Consent::NotNow,
                drivers: Consent::NotNow,
            },
            ..Settings::default()
        }
    }

    /// Settings that differ from `now()` in every field the tests look at.
    fn other() -> Settings {
        Settings {
            close_action: CloseAction::Background,
            tray_hint_shown: false,
            theme: ThemeChoice::Oled,
            language: Language::It,
            internet: InternetPermissions {
                programs: Consent::Allowed,
                icons: Consent::Allowed,
                network: Consent::NotNow,
                drivers: Consent::NotNow,
            },
            ..Settings::default()
        }
    }

    #[test]
    fn a_backup_gives_back_the_x_but_not_the_notice() {
        let now = now();
        let backup = other();
        let restored = restored_settings(&now, backup);
        assert_eq!(restored.theme, backup.theme);
        assert_eq!(restored.language, backup.language);
        assert_eq!(restored.close_action, CloseAction::Background);
        assert_eq!(restored.internet, now.internet);
        assert!(restored.tray_hint_shown);
        // The other way round too: what the X does comes from the backup.
        let restored = restored_settings(&backup, now);
        assert_eq!(restored.close_action, CloseAction::Exit);
        assert!(!restored.tray_hint_shown);
    }

    #[test]
    fn a_reset_keeps_the_notice_shown() {
        let reset = reset_settings(&now());
        assert!(reset.tray_hint_shown);
        assert_eq!(reset.close_action, CloseAction::Background);
        assert_eq!(reset.theme, Settings::default().theme);
        assert_eq!(
            Settings {
                tray_hint_shown: false,
                ..reset
            },
            Settings::default()
        );
        assert!(!reset_settings(&other()).tray_hint_shown);
    }

    #[test]
    fn ctrl_z_leaves_the_notice_as_it_is() {
        let now = now();
        let before = other();
        let undone = undone_settings(&now, before);
        assert!(undone.tray_hint_shown);
        assert_eq!(undone.close_action, CloseAction::Background);
        assert_eq!(undone.theme, before.theme);
        assert_eq!(undone.internet, before.internet);
        assert!(!undone_settings(&before, now).tray_hint_shown);
    }

    fn journal_with(id: TweakId) -> TweakJournal {
        let mut journal = TweakJournal::default();
        journal.record(id, vec![SavedValue::Number { value: 1 }], 1);
        journal
    }

    #[test]
    fn failed_apply_put_back_forgets_its_entry() {
        let id = TweakId::ALL[0];
        let mut journal = journal_with(id);
        assert!(forget_failed_apply(&mut journal, id, true, true));
        assert!(!journal.contains(id));
    }

    #[test]
    fn failed_apply_not_put_back_keeps_the_original() {
        let id = TweakId::ALL[0];
        let mut journal = journal_with(id);
        assert!(!forget_failed_apply(&mut journal, id, true, false));
        assert!(journal.contains(id));
    }

    #[test]
    fn failed_apply_keeps_an_entry_from_before() {
        let id = TweakId::ALL[0];
        let mut journal = journal_with(id);
        assert!(!forget_failed_apply(&mut journal, id, false, true));
        assert!(journal.contains(id));
    }

    #[test]
    fn installer_restore_stops_for_admin_tweaks_that_would_switch() {
        let admin = TweakId::ALL
            .into_iter()
            .find(|id| needs_admin(*id))
            .expect("an administrator tweak");
        let other = TweakId::ALL
            .into_iter()
            .find(|id| !needs_admin(*id))
            .expect("a tweak without the administrator");
        let on = |id| TweakState { id, on: true };
        let backup = [on(admin), on(other)];
        // Off here, on in the backup: it would switch. The other one is
        // switched by the installer itself.
        assert_eq!(admin_to_switch(&backup, |_| Some(Ok(false))), vec![admin]);
        // Already as in the backup.
        assert!(admin_to_switch(&backup, |_| Some(Ok(true))).is_empty());
        // Its state can't be read: it stops the restore too.
        let unreadable = admin_to_switch(&backup, |_| Some(Err("access denied".into())));
        assert_eq!(unreadable, vec![admin]);
        // Not on this PC: nothing to put back.
        assert!(admin_to_switch(&backup, |_| None).is_empty());
    }

    #[test]
    fn installer_restore_reasons_fill_their_texts() {
        for tr in [&IT, &EN] {
            assert_eq!(
                needs_admin_reason(tr.inst_restore_needs_admin, &["Uno", "Due"]),
                tr.inst_restore_needs_admin.replace("{names}", "Uno, Due")
            );
            assert!(tr.inst_restore_needs_admin.contains("{names}"));
            let parts = ["Uno: negato".to_string(), "Due: negato".to_string()];
            assert_eq!(
                restore_failed_reason(tr.inst_restore_failed, &parts),
                tr.inst_restore_failed
                    .replace("{error}", "Uno: negato · Due: negato")
            );
            assert!(tr.inst_restore_failed.contains("{error}"));
        }
    }

    #[test]
    fn installer_restore_explains_an_unusable_file() {
        for tr in [&IT, &EN] {
            let failed = |detail: &str| -> Result<(), String> {
                Err(tr.inst_restore_failed.replace("{error}", detail))
            };
            let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "file missing");
            assert_eq!(
                parsed_backup(tr, Err(missing)).map(|_| ()),
                failed("file missing")
            );
            assert_eq!(
                parsed_backup(tr, Ok("not a backup".into())).map(|_| ()),
                failed(tr.not_a_backup)
            );
            let mut newer = BackupBundle::new("9.0", 1, Settings::default(), vec![]);
            newer.version = 99;
            assert_eq!(
                parsed_backup(tr, Ok(newer.to_json())).map(|_| ()),
                failed(tr.backup_too_new)
            );
            let backup = BackupBundle::new("0.2.0", 1, Settings::default(), vec![]);
            assert!(parsed_backup(tr, Ok(backup.to_json())).is_ok());
        }
    }
}
