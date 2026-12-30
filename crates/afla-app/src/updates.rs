//! The app's own updates: once a day (also while only the icon is left) or at
//! every launch, as the user chose, and whenever the user asks in Settings ›
//! About. With automatic updates a newer version is downloaded and checked by
//! itself; with manual ones, after a click. The button in the title bar says
//! where it is, up to "Restart to update" (24/12/2026, the user's request:
//! until then "Update" opened the version's page on GitHub).
//!
//! The program is never replaced while it runs: the resident answers only a
//! program with its same bytes. A copy without a window ([`apply`]) waits for
//! the app to close, puts the new version in place and starts it; if it ends
//! at once, the previous one is back.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use afla_core::settings::UiMode;
use afla_core::updates::{
    CheckRecord, LatestRelease, NoteLine, Problem, Refused, UpdateFile, UpdateMode, is_newer,
    latest_release, notes_in,
};
use afla_system::install;
use afla_system::updates::{self as files, GetError, Turn};
use futures::future::{Either, select};
use gpui_kit::*;

use crate::app::dev_env;
use crate::i18n::updates as words;
use crate::links;
use crate::settings_store::{self, settings};

/// A newer version than the running one, as GitHub reported it.
#[derive(Clone, Debug)]
pub struct Offer {
    /// "0.2.0", without the "v".
    pub version: String,
    /// The release notes the author wrote (may be empty).
    pub notes: String,
    /// The release page on GitHub.
    pub page: Option<String>,
    /// The setup file; `None`: only the page.
    file: Option<UpdateFile>,
}

/// How far the update to the offered version is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stage {
    /// It waits for the user's "Update".
    #[default]
    Found,
    /// This copy can't replace itself, or the release has no file it can
    /// check: "Update" opens the page.
    Page,
    /// Bytes arrived so far.
    Getting(u64),
    /// Downloaded and checked.
    Ready,
    Restarting,
    Failed(Problem),
}

/// How the last check of this run went, for Settings › About.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Search {
    #[default]
    NotYet,
    Running,
    /// GitHub answered: `offer` says whether there is a newer version.
    Done,
    Failed,
}

/// The newer version, if any, and whether the user put it off for this run.
#[derive(Default)]
pub struct AvailableUpdate {
    pub offer: Option<Offer>,
    pub postponed: bool,
    pub search: Search,
    pub stage: Stage,
    /// Ends the download in progress.
    stop: Arc<AtomicBool>,
}

impl Global for AvailableUpdate {}

/// The update the title bar offers now: none once the user chose "Later".
pub fn offered(cx: &App) -> Option<Offer> {
    let update = cx.try_global::<AvailableUpdate>()?;
    if update.postponed {
        return None;
    }
    update.offer.clone()
}

pub fn stage(cx: &App) -> Stage {
    cx.try_global::<AvailableUpdate>()
        .map(|update| update.stage)
        .unwrap_or_default()
}

/// "Later": the title bar stops offering it until the next launch.
pub fn postpone(cx: &mut App) {
    if let Some(update) = cx.try_global::<AvailableUpdate>()
        && update.offer.is_some()
    {
        cx.global_mut::<AvailableUpdate>().postponed = true;
    }
}

/// "See what changes" in Settings: an update put off is offered again.
pub fn offer_again(cx: &mut App) {
    if cx.has_global::<AvailableUpdate>() {
        cx.global_mut::<AvailableUpdate>().postponed = false;
    }
}

/// How the last check went and the version it found, put off or not.
pub fn search_state(cx: &App) -> (Search, Option<String>) {
    cx.try_global::<AvailableUpdate>()
        .map(|update| {
            let version = update.offer.as_ref().map(|offer| offer.version.clone());
            (update.search, version)
        })
        .unwrap_or_default()
}

/// The button in the title bar: its icon, its words and its tooltip.
pub fn pill(offer: &Offer, tr: &'static crate::i18n::Tr, cx: &App) -> Pill {
    use gpui_kit::assets::IconName;
    let at = tr.at();
    let fill = |text: &str| text.replace("{version}", &offer.version);
    let (icon, text, tip) = match stage(cx) {
        Stage::Found | Stage::Page => (
            IconName::Download,
            fill(tr.update_pill),
            tr.update_pill_tip.to_string(),
        ),
        Stage::Getting(done) => (
            IconName::Download,
            fill(words::PILL_GETTING[at])
                .replace("{percent}", &percent(done, offer.size()).to_string()),
            words::TIP_GETTING[at].to_string(),
        ),
        Stage::Ready => (
            IconName::RotateCw,
            words::PILL_READY[at].to_string(),
            fill(words::TIP_READY[at]),
        ),
        Stage::Restarting => (
            IconName::RotateCw,
            words::PILL_RESTARTING[at].to_string(),
            fill(words::TIP_READY[at]),
        ),
        Stage::Failed(_) => (
            IconName::TriangleAlert,
            words::PILL_FAILED[at].to_string(),
            words::TIP_FAILED[at].to_string(),
        ),
    };
    Pill {
        icon,
        text,
        tip: tip.into(),
    }
}

pub struct Pill {
    pub icon: gpui_kit::assets::IconName,
    pub text: String,
    pub tip: SharedString,
}

/// Whole percent; never 100 before the file is checked.
pub(crate) fn percent(done: u64, size: u64) -> u64 {
    (done.saturating_mul(100) / size.max(1)).min(99)
}

/// The version this program compares with. Development builds:
/// `AFLA_DEV_VERSION=0.1.0` makes the published one look newer.
pub(crate) fn current_version() -> String {
    dev_env("AFLA_DEV_VERSION").unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

impl Offer {
    /// The offer for a release newer than this program.
    fn of(release: LatestRelease) -> Option<Self> {
        is_newer(&release.tag, &current_version()).then(|| Self {
            version: release.tag.trim_start_matches(['v', 'V']).to_string(),
            notes: release.notes,
            page: release.page,
            file: release.file,
        })
    }

    fn size(&self) -> u64 {
        self.file.as_ref().map_or(0, |file| file.size)
    }
}

/// The folder of the installed program, when this is it: only that copy
/// replaces itself.
fn own_folder() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if !install::is_installed_copy(&exe) {
        return None;
    }
    exe.parent().map(PathBuf::from)
}

/// Asks GitHub for the latest version, notes the answer, and gives the offer
/// when it is newer than this one. Waits for the answer, so never on the
/// window's thread.
fn look() -> Result<Option<Offer>, String> {
    let release = latest()?;
    let offer = Offer::of(release.clone());
    save_record(
        offer
            .as_ref()
            .map(|offer| (offer.version.as_str(), release)),
    );
    Ok(offer)
}

/// The latest public version. Waits for GitHub's answer.
pub(crate) fn latest() -> Result<LatestRelease, String> {
    let url = links::RELEASES_API.ok_or("no address")?;
    let body = files::fetch(url)?;
    latest_release(&body).ok_or_else(|| "GitHub's answer can't be read".to_string())
}

fn record_path() -> Option<std::path::PathBuf> {
    settings_store::data_dir().map(|dir| dir.join("update-check.json"))
}

fn record() -> CheckRecord {
    settings_store::read(record_path())
        .map(|text| CheckRecord::from_json(&text))
        .unwrap_or_default()
}

/// False when it could not be saved.
fn write_record(record: &CheckRecord) -> bool {
    let Some(path) = record_path() else {
        return false;
    };
    settings_store::write(&path, &record.to_json())
        .inspect_err(|error| eprintln!("Could not save the update check: {error}"))
        .is_ok()
}

/// Notes that GitHub just answered, and the newer version the user is told
/// about, if there is one.
fn save_record(newer: Option<(&str, LatestRelease)>) {
    let mut record = record();
    record.checked = settings_store::now_unix();
    record.found = None;
    if let Some((version, release)) = newer {
        record.told = version.to_string();
        record.found = Some(release);
    }
    write_record(&record);
}

/// Notes that the app could not move to a version (`None`: it may try again).
/// False when the note could not be saved.
fn save_refused(refused: Option<Refused>) -> bool {
    let mut record = record();
    if record.refused == refused {
        return true;
    }
    record.refused = refused;
    write_record(&record)
}

/// How often an open window looks at whether a day has passed, or at what the
/// background check found meanwhile.
const LOOK_AGAIN: Duration = Duration::from_secs(30 * 60);

/// The check at launch, and again while the window stays open. Does nothing
/// before the first-run setup, where the user chooses, is over (PRD §6.8).
/// With the daily check, a version found less than a day ago is offered
/// without asking again. Development builds: `AFLA_DEV_UPDATE=0.2.0` makes up
/// a version, and `AFLA_DEV_UPDATE_STAGE` how far it is (`dev_stage`).
pub fn check(cx: &mut App) {
    if !cx.has_global::<AvailableUpdate>() {
        cx.set_global(AvailableUpdate::default());
    }
    if let Some(version) = dev_env("AFLA_DEV_UPDATE") {
        let notes = [
            "- Esempio: la pagina Tweak si apre più in fretta.\n- Esempio: corretto un errore nella Pulizia.",
            "- Example: the Tweaks page opens faster.\n- Example: fixed a mistake in Cleanup.",
        ][crate::i18n::at(cx)];
        let update = cx.global_mut::<AvailableUpdate>();
        update.offer = Some(Offer {
            version,
            notes: notes.into(),
            page: Some("https://github.com/AFLA-DER/AFLA-TWEAKS/releases".into()),
            file: Some(UpdateFile {
                url: String::new(),
                size: 52_815_360,
                sha256: String::new(),
            }),
        });
        update.stage = dev_stage(&dev_env("AFLA_DEV_UPDATE_STAGE").unwrap_or_default());
        return;
    }
    if !settings_store::welcome_done() {
        return;
    }
    match settings(cx).updates {
        // A version the user downloaded and put off is still there.
        UpdateMode::Manual => adopt(record(), cx),
        UpdateMode::AtLaunch => run(cx, false),
        UpdateMode::Daily => look_if_due(cx),
    }
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(LOOK_AGAIN).await;
            cx.update(|cx| {
                let automatic = settings(cx).updates;
                if automatic == UpdateMode::Daily {
                    look_if_due(cx);
                }
                // The PC may have been offline.
                if automatic.automatic() && stage(cx) == Stage::Failed(Problem::Download) {
                    download(cx);
                }
            });
        }
    })
    .detach();
}

fn dev_stage(name: &str) -> Stage {
    match name {
        "page" => Stage::Page,
        "ready" => Stage::Ready,
        "restarting" => Stage::Restarting,
        "download" => Stage::Failed(Problem::Download),
        "damaged" => Stage::Failed(Problem::Damaged),
        "open" => Stage::Failed(Problem::StillOpen),
        "back" => Stage::Failed(Problem::PutBack),
        // A number: percent.
        _ => name
            .parse::<u64>()
            .map_or(Stage::Found, |percent| Stage::Getting(percent * 528_154)),
    }
}

fn look_if_due(cx: &mut App) {
    let last = record();
    if last.due(settings_store::now_unix()) {
        run(cx, false);
    } else {
        adopt(last, cx);
    }
}

/// Offers the version of an earlier check, unless it is offered already.
fn adopt(last: CheckRecord, cx: &mut App) {
    let Some(offer) = last.found.and_then(Offer::of) else {
        return;
    };
    let update = cx.global::<AvailableUpdate>();
    if update
        .offer
        .as_ref()
        .is_some_and(|known| known.version == offer.version)
    {
        return;
    }
    follow(offer, cx);
}

/// "Check now" in Settings › About, with either choice: the click is the
/// permission to ask GitHub.
pub fn search_now(cx: &mut App) {
    run(cx, true);
}

/// Asks GitHub in the background. `asked`: the user is waiting for the answer
/// on the page, so it says how it went.
fn run(cx: &mut App, asked: bool) {
    if !cx.has_global::<AvailableUpdate>() {
        cx.set_global(AvailableUpdate::default());
    }
    let update = cx.global_mut::<AvailableUpdate>();
    if update.search == Search::Running {
        return;
    }
    if asked {
        update.search = Search::Running;
        cx.refresh_windows();
    }
    let found = cx.background_executor().spawn(async move { look() });
    cx.spawn(async move |cx| {
        let found = found.await;
        cx.update(|cx| {
            match found {
                Ok(offer) => {
                    let update = cx.global_mut::<AvailableUpdate>();
                    update.search = Search::Done;
                    if asked {
                        update.postponed = false;
                    }
                    match offer {
                        Some(offer) => follow(offer, cx),
                        None => update.offer = None,
                    }
                }
                Err(error) if asked => {
                    cx.global_mut::<AvailableUpdate>().search = Search::Failed;
                    let text = format!("{}: {error}", crate::i18n::tr(cx).update_search_failed_log);
                    crate::logs::error(cx, afla_core::log::LogTag::App, text);
                }
                // At launch the PC may simply be offline.
                Err(error) => eprintln!("Update check failed: {error}"),
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

/// A newer version is known: finds out whether it already waits next to the
/// program, and with automatic updates downloads it.
fn follow(offer: Offer, cx: &mut App) {
    let update = cx.global_mut::<AvailableUpdate>();
    let same = update
        .offer
        .as_ref()
        .is_some_and(|known| known.version == offer.version);
    if matches!(update.stage, Stage::Getting(_) | Stage::Restarting)
        || (same && update.stage == Stage::Ready)
    {
        return;
    }
    let file = offer.file.clone();
    let version = offer.version.clone();
    let automatic = settings(cx).updates.automatic();
    let looked = cx.background_executor().spawn(async move {
        let (Some(file), Some(folder)) = (file, own_folder()) else {
            return (Stage::Page, String::new());
        };
        let refused = record()
            .refused
            .filter(|refused| refused.version == version);
        let stage = match refused {
            Some(refused) => return (Stage::Failed(refused.why), refused.detail),
            None if files::is_waiting(&file, &folder) => Stage::Ready,
            None => Stage::Found,
        };
        (stage, String::new())
    });
    cx.spawn(async move |cx| {
        let (stage, error) = looked.await;
        cx.update(|cx| {
            let version = offer.version.clone();
            if !error.is_empty() {
                log_failed(&version, &error, cx);
            }
            let update = cx.global_mut::<AvailableUpdate>();
            if matches!(update.stage, Stage::Getting(_) | Stage::Restarting) {
                return;
            }
            update.offer = Some(offer);
            update.stage = stage;
            if stage == Stage::Found && automatic {
                download(cx);
            } else {
                crate::notifications::report_update_available(cx, version);
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

/// "Update" and "Try again": gets the offered version next to the program.
pub fn download(cx: &mut App) {
    let Some(update) = cx.try_global::<AvailableUpdate>() else {
        return;
    };
    if matches!(
        update.stage,
        Stage::Getting(_) | Stage::Ready | Stage::Restarting
    ) {
        return;
    }
    let Some(offer) = update.offer.clone() else {
        return;
    };
    let Some(file) = offer.file.clone() else {
        return;
    };
    let stop = Arc::new(AtomicBool::new(false));
    let update = cx.global_mut::<AvailableUpdate>();
    update.stop = stop.clone();
    update.stage = Stage::Getting(0);
    cx.refresh_windows();

    let size = file.size;
    let arrived = Arc::new(AtomicU64::new(0));
    let count = arrived.clone();
    let getting = cx.background_executor().spawn(async move {
        save_refused(None);
        let Some(folder) = own_folder() else {
            return Err(GetError::Download("not the installed copy".into()));
        };
        let told = |bytes| count.store(bytes, Ordering::Relaxed);
        files::get(&file, &folder, told, &stop)
    });
    cx.spawn(async move |cx| {
        let mut getting = getting;
        let done = loop {
            let tick = cx.background_executor().timer(Duration::from_millis(250));
            match select(getting, tick).await {
                Either::Left((done, _)) => break done,
                Either::Right((_, rest)) => {
                    getting = rest;
                    let bytes = arrived.load(Ordering::Relaxed);
                    cx.update(|cx| {
                        let update = cx.global_mut::<AvailableUpdate>();
                        if let Stage::Getting(shown) = update.stage {
                            update.stage = Stage::Getting(bytes);
                            if percent(shown, size) != percent(bytes, size) {
                                cx.refresh_windows();
                            }
                        }
                    });
                }
            }
        };
        cx.update(|cx| {
            let stage = match done {
                Ok(()) => Stage::Ready,
                Err(GetError::Stopped) => Stage::Found,
                Err(GetError::Damaged) => {
                    log_failed(&offer.version, "SHA-256", cx);
                    Stage::Failed(Problem::Damaged)
                }
                Err(GetError::Download(error)) => {
                    log_failed(&offer.version, &error, cx);
                    Stage::Failed(Problem::Download)
                }
            };
            cx.global_mut::<AvailableUpdate>().stage = stage;
            if stage == Stage::Ready {
                crate::notifications::report_update_available(cx, offer.version);
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

fn log_failed(version: &str, error: &str, cx: &mut App) {
    let text = words::LOG_FAILED[crate::i18n::at(cx)].replace("{version}", version);
    crate::logs::error(cx, afla_core::log::LogTag::App, format!("{text}: {error}"));
}

/// "Cancel the download".
fn stop_download(cx: &mut App) {
    if let Some(update) = cx.try_global::<AvailableUpdate>() {
        update.stop.store(true, Ordering::Relaxed);
    }
}

/// "Restart to update": asks first when a job is running, then the app closes
/// and [`apply`] does the rest.
pub fn restart(app: &mut crate::app::AflaApp, cx: &mut Context<crate::app::AflaApp>) {
    if stage(cx) != Stage::Ready {
        return;
    }
    app.show_update = false;
    if crate::settings_sections::working(app, cx) {
        app.settings_state.ask_restart();
        cx.notify();
        return;
    }
    restart_now(app, cx);
}

pub fn restart_now(app: &mut crate::app::AflaApp, cx: &mut Context<crate::app::AflaApp>) {
    let update = cx.global_mut::<AvailableUpdate>();
    update.stage = Stage::Restarting;
    cx.notify();
    // Made up: nothing to install.
    if dev_env("AFLA_DEV_UPDATE").is_some() {
        return;
    }
    match start_apply(std::process::id()) {
        Ok(()) => app.close_for_update(cx),
        Err(error) => {
            cx.global_mut::<AvailableUpdate>().stage = Stage::Failed(Problem::PutBack);
            log_failed("", &error, cx);
        }
    }
}

/// Starts the copy without a window that replaces the program.
fn start_apply(window: u32) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    std::process::Command::new(exe)
        .arg(afla_core::tray::APPLY_UPDATE_ARG)
        .arg(window.to_string())
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// The downloaded version the installed program can move to now: newer,
/// whole, and not one that already failed.
fn waiting() -> Option<(String, UpdateFile, PathBuf)> {
    let folder = own_folder()?;
    // Read before the record and the 50 MB of the file: most starts end here.
    if !folder.join(install::NEW_EXE_NAME).exists() {
        return None;
    }
    let record = record();
    let offer = Offer::of(record.found?)?;
    if record
        .refused
        .is_some_and(|refused| refused.version == offer.version)
    {
        return None;
    }
    let file = offer.file?;
    files::is_waiting(&file, &folder).then_some((offer.version, file, folder))
}

/// The user opens the app and a downloaded version waits: it is put in place
/// first. True when this process has nothing left to do. Not while a window
/// is open: there the button offers it.
pub fn apply_at_open() -> bool {
    // Another process is at it: it opens the app when it is done.
    if own_folder().is_some() && Turn::take().is_none() {
        return true;
    }
    let window_open = afla_system::resident::current_sid()
        .ok()
        .and_then(|sid| afla_system::resident::find(&sid).ok().flatten())
        .is_some_and(|(_, hello)| hello.window_pid != 0);
    !window_open && waiting().is_some() && start_apply(0).is_ok()
}

/// How long the window, then the resident and the other copies, have to end.
const CLOSED_WITHIN: Duration = Duration::from_secs(15);

/// `--apply-update <pid>`: waits for the window `pid` (0: none) and for every
/// other copy to end, puts the downloaded version in place and starts it. When
/// something stops it, the version in use opens again and says why.
pub fn apply(window: u32) -> i32 {
    use afla_system::resident;
    // An app that is opening asks for a moment whether an update is going on.
    let taken = (0..10).find_map(|_| {
        Turn::take().or_else(|| {
            std::thread::sleep(Duration::from_millis(100));
            None
        })
    });
    let Some(turn) = taken else {
        return 0;
    };
    if window != 0 {
        resident::wait_gone(window, CLOSED_WITHIN);
    }
    let Some((version, file, folder)) = waiting() else {
        return give_up(turn, None);
    };
    // Before the program changes: the resident answers only its same bytes.
    if let Ok(sid) = resident::current_sid() {
        resident::exit_running(&sid, CLOSED_WITHIN);
    }
    let since = Instant::now();
    while !install::other_copies().is_empty() {
        if since.elapsed() > CLOSED_WITHIN {
            let refused = Refused {
                version,
                why: Problem::StillOpen,
                detail: String::new(),
            };
            return give_up(turn, Some(refused));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let mut turn = Some(turn);
    // The new version would find this one still at it, and end.
    let free = || drop(turn.take());
    match files::replace(&file, &folder, free) {
        Ok(()) => 0,
        Err(error) => {
            let refused = Refused {
                version,
                why: Problem::PutBack,
                detail: error,
            };
            give_up(turn, Some(refused))
        }
    }
}

fn give_up(turn: impl Into<Option<Turn>>, refused: Option<Refused>) -> i32 {
    // Without the note the version opened below would try again, for ever.
    if refused.is_some()
        && !save_refused(refused)
        && let Some(folder) = own_folder()
    {
        let _ = std::fs::remove_file(folder.join(install::NEW_EXE_NAME));
    }
    drop(turn.into());
    if let Ok(exe) = std::env::current_exe()
        && let Err(error) = install::start(&exe)
    {
        eprintln!("The app did not open again: {error}");
    }
    1
}

/// `--update-check`, started by the resident while the app stays in the
/// background: with the daily check chosen, downloads a newer version and
/// tells about it with a Windows notification, once. No window; the exit code
/// is 0 unless GitHub didn't answer.
pub fn background_check() -> i32 {
    let Some(dir) = settings_store::data_dir() else {
        return 1;
    };
    let settings = crate::read_settings_capped(&dir.join("settings.json"));
    let last = record();
    if settings.updates != UpdateMode::Daily
        || !settings_store::welcome_done()
        || !last.due(settings_store::now_unix())
    {
        return 0;
    }
    let offer = match look() {
        Ok(offer) => offer,
        Err(error) => {
            eprintln!("Update check failed: {error}");
            return 1;
        }
    };
    let Some(offer) = offer else {
        return 0;
    };
    let refused = last
        .refused
        .is_some_and(|refused| refused.version == offer.version);
    let ready = match (&offer.file, own_folder()) {
        (Some(file), Some(folder)) if !refused => {
            files::is_waiting(file, &folder)
                || files::get(file, &folder, |_| (), &AtomicBool::new(false))
                    .inspect_err(|error| eprintln!("Update not downloaded: {error:?}"))
                    .is_ok()
        }
        _ => false,
    };
    if offer.version != last.told && settings.notify.updates && settings.notify.windows {
        let tr = crate::i18n::for_language(settings.language);
        let text = if ready {
            words::TOAST_READY[tr.at()]
        } else {
            tr.update_toast
        };
        crate::schedule::show_notice(
            Some(&dir.join("notification-icon.png")),
            tr.notif_available_title,
            &text.replace("{version}", &offer.version),
            settings.notify.sound,
        );
    }
    0
}

/// The window of an available update, over the page: its notes, how far it is
/// and what to do next. A click outside or Esc closes it, like "Later"
/// without hiding the button.
pub fn dialog(
    app: &crate::app::AflaApp,
    ui: &crate::widgets::Ui,
    tr: &'static crate::i18n::Tr,
    cx: &mut Context<crate::app::AflaApp>,
) -> Option<AnyElement> {
    use crate::widgets::{body_text, card, icon_badge, section_title, size_px, usage_bar};
    use gpui_kit::assets::IconName;
    use gpui_kit::component::{h_flex, v_flex};
    use gpui_kit::prelude::FluentBuilder as _;

    if !app.show_update {
        return None;
    }
    let offer = offered(cx)?;
    let p = ui.p;
    let at = tr.at();
    let stage = stage(cx);
    let pro = settings(cx).mode == UiMode::Pro;
    let (status, color) = match stage {
        Stage::Found => (words::FOUND[at].to_string(), p.muted),
        Stage::Page => (words::PAGE[at].to_string(), p.muted),
        Stage::Getting(done) => {
            let text = words::GETTING[at]
                .replace("{done}", &afla_core::format::bytes(done))
                .replace("{size}", &afla_core::format::bytes(offer.size()));
            (text, p.muted)
        }
        Stage::Ready | Stage::Restarting if pro => {
            let text = format!("{} {}", words::READY[at], words::READY_PRO[at]);
            (text, p.muted)
        }
        Stage::Ready | Stage::Restarting => (words::READY[at].to_string(), p.muted),
        Stage::Failed(why) => (words::PROBLEMS[why as usize][at].to_string(), p.danger_text),
    };
    let getting = match stage {
        Stage::Getting(done) => Some(percent(done, offer.size())),
        _ => None,
    };
    let lines = notes_in(&offer.notes, settings(cx).language);
    let notes = if lines.is_empty() {
        body_text(tr.update_no_notes, &p)
    } else {
        v_flex().gap_1().children(lines.into_iter().map(|line| {
            match line {
                NoteLine::Heading(text) => div()
                    .pt_2()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text),
                NoteLine::Item(text) => h_flex()
                    .items_start()
                    .gap_2()
                    .child(body_text("•", &p))
                    .child(body_text(text, &p).flex_1().min_w_0()),
                NoteLine::Text(text) => body_text(text, &p),
            }
        }))
    };
    let panel = card(&p)
        .id("update-dialog")
        .role(Role::Dialog)
        .w(size_px(520.))
        .max_w(relative(0.92))
        .max_h(relative(0.85))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Download, p.accent, 40., &p))
                .child(
                    v_flex()
                        .child(section_title(
                            tr.update_title.replace("{version}", &offer.version),
                        ))
                        .child(body_text(
                            tr.update_current
                                .replace("{version}", env!("CARGO_PKG_VERSION")),
                            &p,
                        )),
                ),
        )
        // The notes take what the panel has left and scroll; the buttons stay
        // in view at any text size.
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.update_notes),
                )
                .child(crate::app::dialog_body(
                    "update-notes",
                    v_flex().child(notes),
                )),
        )
        .when_some(getting, |panel, percent| {
            panel.child(usage_bar(percent as f32, p.accent, 6., &p))
        })
        .child(
            div()
                .id("update-status")
                .role(Role::Status)
                .text_sm()
                .text_color(color)
                .child(status),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .children(buttons(&offer, stage, ui, tr, cx)),
        );
    Some(crate::app::modal(
        "update-backdrop",
        panel,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.show_update = false;
            cx.notify();
        }),
    ))
}

/// What the user can do at this point: the way out on the left, the next step
/// on the right.
fn buttons(
    offer: &Offer,
    stage: Stage,
    ui: &crate::widgets::Ui,
    tr: &'static crate::i18n::Tr,
    cx: &mut Context<crate::app::AflaApp>,
) -> Vec<AnyElement> {
    use crate::app::AflaApp;
    use crate::widgets::{ButtonKind, button};
    use gpui_kit::assets::IconName;

    let at = tr.at();
    let later = |label: &'static str, cx: &mut Context<AflaApp>| {
        button(
            "update-later",
            label,
            None,
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.show_update = false;
                postpone(cx);
                cx.notify();
            }),
            ui,
            cx,
        )
    };
    let page = |kind: ButtonKind, cx: &mut Context<AflaApp>| {
        let page = offer.page.clone()?;
        Some(button(
            "update-page",
            words::OPEN_PAGE[at],
            Some(IconName::ExternalLink),
            kind,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.show_update = false;
                cx.open_url(&page);
                cx.notify();
            }),
            ui,
            cx,
        ))
    };
    let get = |label: &'static str, icon: IconName, cx: &mut Context<AflaApp>| {
        button(
            "update-now",
            label,
            Some(icon),
            ButtonKind::Primary,
            |_: &ClickEvent, _, cx: &mut App| download(cx),
            ui,
            cx,
        )
    };
    match stage {
        Stage::Found => vec![
            later(tr.update_later, cx),
            get(tr.update_now, IconName::Download, cx),
        ],
        Stage::Page => std::iter::once(later(tr.update_later, cx))
            .chain(page(ButtonKind::Primary, cx))
            .collect(),
        Stage::Getting(_) => vec![
            button(
                "update-stop",
                words::STOP[at],
                Some(IconName::Square),
                ButtonKind::Secondary,
                |_: &ClickEvent, _, cx: &mut App| stop_download(cx),
                ui,
                cx,
            ),
            button(
                "update-close",
                words::CLOSE[at],
                None,
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.show_update = false;
                    cx.notify();
                }),
                ui,
                cx,
            ),
        ],
        Stage::Ready => vec![
            later(words::NEXT_TIME[at], cx),
            button(
                "update-restart",
                words::PILL_READY[at],
                Some(IconName::RotateCw),
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| restart(this, cx)),
                ui,
                cx,
            ),
        ],
        Stage::Restarting => Vec::new(),
        Stage::Failed(_) => page(ButtonKind::Secondary, cx)
            .into_iter()
            .chain([get(words::RETRY[at], IconName::RefreshCw, cx)])
            .collect(),
    }
}

/// The line of Settings › About once a newer version is known.
pub fn status(version: &str, tr: &'static crate::i18n::Tr, cx: &App) -> String {
    let at = tr.at();
    match stage(cx) {
        Stage::Found | Stage::Page => tr.notif_available_text.replace("{version}", version),
        Stage::Getting(done) => {
            let size = cx
                .try_global::<AvailableUpdate>()
                .and_then(|update| update.offer.as_ref())
                .map_or(0, Offer::size);
            words::PILL_GETTING[at]
                .replace("{version}", version)
                .replace("{percent}", &percent(done, size).to_string())
        }
        Stage::Ready | Stage::Restarting => words::READY[at].to_string(),
        Stage::Failed(why) => words::PROBLEMS[why as usize][at].to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Problem, percent, words};

    #[test]
    fn the_percent_waits_for_the_check_before_the_end() {
        assert_eq!(percent(0, 200), 0);
        assert_eq!(percent(84, 200), 42);
        assert_eq!(percent(200, 200), 99);
        assert_eq!(percent(5, 0), 99);
    }

    #[test]
    fn each_problem_has_its_own_text() {
        assert!(words::PROBLEMS[Problem::Download as usize][1].contains("stopped"));
        assert!(words::PROBLEMS[Problem::Damaged as usize][1].contains("threw it away"));
        assert!(words::PROBLEMS[Problem::StillOpen as usize][1].contains("didn't close"));
        assert!(words::PROBLEMS[Problem::PutBack as usize][1].contains("previous one back"));
    }
}
