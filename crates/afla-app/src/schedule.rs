//! Programs on a schedule (the user's request, 28/11/2026; see
//! `afla_core::schedule`): the regular update check, installs and updates
//! put off to later, and the download speed limit (Pro).
//!
//! - The file `schedule.json` in the app's folder keeps the programs that
//!   never update by themselves, the put-off jobs and the last check.
//! - While the app is open, a look every 30 seconds starts what is due.
//! - With the app closed, Windows starts it at the time: a Task Scheduler
//!   task (or, "at sign-in", the user's Run key) made when the user saves.
//!   The copy a task starts opens minimized and goes away if the app is
//!   already open (that one does the work).
//! - Development builds with AFLA_DEV_DATA_DIR never touch Windows' tasks or
//!   the speed limit.

use std::time::Duration;

use afla_core::schedule::{
    AutoAction, AutoUpdates, Every, LaterJob, LaterProgram, ScheduleFile, SpeedLimit, TaskWhen,
    check_due, next_slot, task_xml,
};
use afla_core::settings::{Settings, UiMode};
use afla_core::winget::InstallKind;
use afla_system::schedule::{
    CHECK_NOTICE_TASK, CHECK_TASK, SCHEDULED_ARG, later_task, notice_task,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, dev_env, modal};
use crate::i18n::Tr;
use crate::programs_bar::{LaterPick, check_box, clock, day_name, radio, radio_muted};
use crate::settings_store::{self, data_dir, settings, write};
use crate::switch::switch;
use crate::widgets::{
    ButtonKind, GlowKind, R_CONTROL, Rest, Tone, Ui, badge, button, card, glow, icon_badge,
    icon_button, size_px, small_button,
};

/// The schedule file, in memory.
pub struct AppSchedule(pub ScheduleFile);
impl Global for AppSchedule {}

/// The app was started by Windows: a scheduled task (`--scheduled`) or at
/// sign-in ("Start with Windows": the window its launcher opens, with
/// `--signed-in`; `--startup` in older versions).
pub struct ScheduledStart(pub bool);
impl Global for ScheduledStart {}

/// The app opens minimized (a task, or "Start in background").
pub struct MinimizedStart(pub bool);
impl Global for MinimizedStart {}

/// The "Automatic updates" window while it is open: what the user is setting,
/// saved only with "Save".
#[derive(Clone, Debug)]
pub struct SchedDraft {
    pub auto: AutoUpdates,
    pub excluded: Vec<String>,
    /// The list to add a program to "never by themselves" is open.
    pub adding: bool,
    /// The notice before the updates: on, how many, minutes or hours.
    pub notice_on: bool,
    pub notice_amount: u16,
    pub notice_hours: bool,
}

impl SchedDraft {
    /// The notice before, in minutes, when it is on.
    pub fn notice_minutes(&self) -> Option<u32> {
        self.notice_on.then(|| {
            let amount = u32::from(crate::sched_fields::clamp_notice(
                self.notice_amount,
                self.notice_hours,
            ));
            if self.notice_hours {
                amount * 60
            } else {
                amount
            }
        })
    }
}

fn path() -> Option<std::path::PathBuf> {
    data_dir().map(|dir| dir.join("schedule.json"))
}

/// The schedule on disk (for the copies without a window).
pub fn read_file() -> ScheduleFile {
    match path().map(std::fs::read_to_string) {
        Some(Ok(text)) => ScheduleFile::from_json(&text),
        Some(Err(error)) if error.kind() != std::io::ErrorKind::NotFound => ScheduleFile::lost(),
        _ => ScheduleFile::default(),
    }
}

/// Loads the schedule. Call once at startup.
pub fn init(cx: &mut App, by_windows: bool, minimized: bool) {
    cx.set_global(AppSchedule(read_file()));
    cx.set_global(ScheduledStart(by_windows));
    cx.set_global(MinimizedStart(minimized));
}

pub fn file(cx: &App) -> &ScheduleFile {
    &cx.global::<AppSchedule>().0
}

pub(crate) fn update_file<R>(cx: &mut App, edit: impl FnOnce(&mut ScheduleFile) -> R) -> R {
    let result = edit(&mut cx.global_mut::<AppSchedule>().0);
    if let Some(path) = path()
        && let Err(error) = write(&path, &cx.global::<AppSchedule>().0.to_json())
    {
        eprintln!("Could not save the schedule: {error}");
    }
    result
}

/// Now, in Unix seconds.
pub fn now() -> u64 {
    settings_store::now_unix()
}

/// Seconds the local time is ahead of UTC.
pub fn local_offset() -> i64 {
    i64::from(chrono::Local::now().offset().local_minus_utc())
}

/// Whether this run may change Windows' tasks and settings (not the test runs
/// with their own data folder).
pub(crate) fn touches_windows() -> bool {
    dev_env("AFLA_DEV_DATA_DIR").is_none()
}

/// "Ogni giorno alle 20:00 · Solo notifica", or "Off".
pub fn summary(auto: &AutoUpdates, tr: &'static Tr) -> String {
    if !auto.enabled {
        return tr.sched_status_off.to_string();
    }
    let when = match auto.every {
        Every::Day => format!("{} {} {}", tr.sched_daily, tr.sched_at, clock(auto.minutes)),
        Every::Week => format!(
            "{} {} {}",
            tr.weekdays[usize::from(auto.weekday.min(6))],
            tr.sched_at,
            clock(auto.minutes)
        ),
        Every::Logon => tr.sched_logon.to_string(),
        Every::AppStart => tr.sched_app_start.to_string(),
    };
    let action = match auto.action {
        AutoAction::Notify => tr.sched_notify,
        AutoAction::Update => tr.sched_update,
    };
    format!("{when} · {action}")
}

// ---------------------------------------------------------------- Running

/// Starts the look every 30 seconds; at startup, "at sign-in" checks once.
/// Test runs with their own data folder never start it (it would install and
/// update for real), unless AFLA_DEV_SCHEDULE_RUN=1 asks.
pub fn start(cx: &mut Context<AflaApp>) {
    if !touches_windows() && dev_env("AFLA_DEV_SCHEDULE_RUN").is_none() {
        return;
    }
    if file(cx).auto.enabled || !file(cx).later.is_empty() {
        sync_tasks(cx);
    }
    if file(cx).cleanup.enabled {
        crate::cleanup_plan::sync_task(cx);
    }
    cx.spawn(async move |this, cx| {
        cx.background_executor()
            .timer(Duration::from_secs(12))
            .await;
        let _ = this.update(cx, |this, cx| tick(this, true, cx));
        loop {
            cx.background_executor()
                .timer(Duration::from_secs(30))
                .await;
            if this.update(cx, |this, cx| tick(this, false, cx)).is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Seconds the local time is ahead of UTC at the moment `unix`: across a
/// change to or from summer time it differs from today's.
pub fn offset_at(unix: u64) -> i64 {
    use chrono::TimeZone as _;
    chrono::Local
        .timestamp_opt(unix as i64, 0)
        .single()
        .map_or_else(local_offset, |time| {
            i64::from(time.offset().local_minus_utc())
        })
}

/// The moment of a local day (counted from 1/1/1970) and time, with that
/// day's own offset from UTC (summer time or not).
pub fn local_moment(days: i64, minutes: u16) -> u64 {
    use chrono::TimeZone as _;
    let (year, month, day) = afla_core::schedule::civil(days);
    chrono::NaiveDate::from_ymd_opt(year as i32, month, day)
        .and_then(|date| date.and_hms_opt(u32::from(minutes / 60), u32::from(minutes % 60), 0))
        .and_then(|time| chrono::Local.from_local_datetime(&time).earliest())
        .map_or_else(
            || (days * 86_400 + i64::from(minutes) * 60 - local_offset()).max(0) as u64,
            |time| time.timestamp().max(0) as u64,
        )
}

/// "Installing Firefox", "Updating 3 programs".
fn job_what(job: &LaterJob, tr: &'static Tr) -> String {
    match (job.update, job.programs.as_slice()) {
        (false, [one]) => tr.later_install_one.replace("{name}", &one.name),
        (true, [one]) => tr.later_update_one.replace("{name}", &one.name),
        (false, programs) => tr
            .later_install_many
            .replace("{count}", &programs.len().to_string()),
        (true, programs) => tr
            .later_update_many
            .replace("{count}", &programs.len().to_string()),
    }
}

/// "30 minutes", "1 hour", "2 hours".
fn lead_text(minutes: u32, tr: &'static Tr) -> String {
    match minutes {
        60 => tr.later_hour_one.to_string(),
        1 => tr.later_minute_one.to_string(),
        m if m % 60 == 0 => tr
            .later_hours_many
            .replace("{count}", &(m / 60).to_string()),
        m => tr.later_minutes_many.replace("{count}", &m.to_string()),
    }
}

/// A Windows notification (the app may be minimized or started by a task),
/// with the app's icon, off the window's thread; also in the log.
pub fn windows_notice(cx: &mut App, title: String, text: String) {
    crate::logs::info(
        cx,
        afla_core::log::LogTag::Notifications,
        format!("{title}: {text}"),
    );
    let notify = settings_store::settings(cx).notify;
    if !notify.windows {
        return;
    }
    let icon = data_dir().map(|dir| dir.join("notification-icon.png"));
    cx.background_executor()
        .spawn(async move { show_notice(icon.as_deref(), &title, &text, notify.sound) })
        .detach();
}

/// Like `windows_notice`, but shown before it returns, on the calling thread:
/// for a process about to end, where a detached task would die with it.
pub fn windows_notice_now(cx: &mut App, title: String, text: String) {
    crate::logs::info(
        cx,
        afla_core::log::LogTag::Notifications,
        format!("{title}: {text}"),
    );
    let sound = settings_store::settings(cx).notify.sound;
    let icon = data_dir().map(|dir| dir.join("notification-icon.png"));
    show_notice(icon.as_deref(), &title, &text, sound);
}

/// Writes the app's icon for Windows when it is missing or from an older
/// version, then shows the notification.
pub(crate) fn show_notice(icon: Option<&std::path::Path>, title: &str, text: &str, sound: bool) {
    const ICON: &[u8] = include_bytes!("../../../assets/notification-icon.png");
    if let Some(icon) = icon
        && std::fs::read(icon).ok().as_deref() != Some(ICON)
    {
        let _ = std::fs::write(icon, ICON);
    }
    if let Err(error) = afla_system::toast::show(title, text, icon, sound) {
        eprintln!("Windows notification not shown: {error}");
    }
}

/// Starts what is due: notices before put-off jobs, the jobs, then the
/// regular check.
fn tick(app: &mut AflaApp, starting: bool, cx: &mut Context<AflaApp>) {
    crate::cleanup_plan::take_result(cx);
    let now = now();
    let tr = crate::i18n::tr(cx);
    let notices = if file(cx)
        .later
        .iter()
        .any(|job| !job.noticed && job.at > now && job.notice_at().is_some_and(|at| at <= now))
    {
        update_file(cx, |file| file.take_notices(now))
    } else {
        Vec::new()
    };
    for job in notices {
        let lead = lead_text(((job.at - now) / 60).max(1) as u32, tr);
        windows_notice(
            cx,
            tr.later_soon_title.to_string(),
            tr.later_toast_soon
                .replace("{what}", &job_what(&job, tr))
                .replace("{lead}", &lead),
        );
    }
    let due = if file(cx).later.iter().any(|job| job.at <= now) {
        update_file(cx, |file| file.take_due(now))
    } else {
        Vec::new()
    };
    for job in due {
        if touches_windows() {
            let names = [later_task(job.id), notice_task(job.id)];
            cx.background_executor()
                .spawn(async move {
                    for name in names {
                        afla_system::schedule::delete_task(&name);
                    }
                })
                .detach();
        }
        if job.notify_start {
            windows_notice(
                cx,
                tr.later_start_title.to_string(),
                format!("{}.", job_what(&job, tr)),
            );
        }
        let kind = if job.update {
            InstallKind::Update
        } else {
            InstallKind::Install
        };
        let programs = job
            .programs
            .into_iter()
            .map(|program| (program.id, program.name, program.silent))
            .collect();
        crate::programs_page::queue(app, kind, programs, job.notify, cx);
    }
    let auto = file(cx).auto;
    // The notice before the next automatic update (once for each update).
    if let Some((slot, at)) = auto.notice(now, local_offset())
        && at <= now
        && file(cx).noticed_slot != Some(slot)
    {
        update_file(cx, |file| file.noticed_slot = Some(slot));
        windows_notice(
            cx,
            tr.later_soon_title.to_string(),
            tr.sched_soon_text
                .replace("{lead}", &lead_text(((slot - now) / 60).max(1) as u32, tr)),
        );
    }
    // "At sign-in": only the copy Windows started at sign-in checks, not every
    // opening; "when the app starts": every opening, once.
    let signed_in = starting && cx.global::<ScheduledStart>().0;
    let at_logon = signed_in && auto.enabled && auto.every == Every::Logon;
    let at_start = starting && auto.enabled && auto.every == Every::AppStart;
    if at_logon || at_start || check_due(&auto, file(cx).last_check, now, local_offset()) {
        update_file(cx, |file| file.last_check = Some(now));
        check_updates(auto, cx);
    }
}

/// Asks WinGet what can be updated; tells, or updates all but the programs
/// that never update by themselves (those are told).
fn check_updates(auto: AutoUpdates, cx: &mut Context<AflaApp>) {
    // WinGet only with the "Programs" Internet permission (PRD §6.8).
    if !crate::settings_store::settings(cx)
        .internet
        .programs
        .allowed()
    {
        return;
    }
    let action = auto.action;
    let task = cx
        .background_executor()
        .spawn(async { afla_system::winget::installed() });
    cx.spawn(async move |this, cx| {
        let Ok(list) = task.await else {
            return;
        };
        let _ = this.update(cx, |this, cx| {
            let file = file(cx).clone();
            let (held, free): (Vec<_>, Vec<_>) = list
                .into_iter()
                // Only WinGet updates; the Store updates its own apps.
                .filter(|package| {
                    package.available.is_some()
                        && package.origin == afla_core::winget::Origin::Winget
                })
                .partition(|package| action == AutoAction::Notify || file.is_excluded(&package.id));
            if !held.is_empty() {
                crate::notifications::report_program_updates(cx, held.len() as u32);
            }
            if !free.is_empty() {
                if auto.notify_start {
                    let tr = crate::i18n::tr(cx);
                    let what = match free.as_slice() {
                        [one] => tr.later_update_one.replace("{name}", &one.name),
                        many => tr
                            .later_update_many
                            .replace("{count}", &many.len().to_string()),
                    };
                    windows_notice(cx, tr.later_start_title.to_string(), format!("{what}."));
                }
                let programs = free
                    .into_iter()
                    .map(|package| (package.id, package.name, true))
                    .collect();
                crate::programs_page::queue(this, InstallKind::Update, programs, true, cx);
            }
        });
    })
    .detach();
}

/// Makes Windows' tasks match the schedule: the regular check (a task, or
/// the Run key for "at sign-in") and one task per put-off job.
pub fn sync_tasks(cx: &mut App) {
    if !touches_windows() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = exe.to_string_lossy().to_string();
    let auto = file(cx).auto;
    let jobs = file(cx).later.clone();
    let s = settings(cx);
    let logon_check = keeps_logon_check(s.start_with_windows, s.start_in_background);
    let tr = crate::i18n::tr(cx);
    let (now, offset) = (now(), local_offset());
    let work = cx.background_executor().spawn(async move {
        use afla_system::schedule::{delete_task, set_logon_start, set_task};
        let check = |when| {
            set_task(
                CHECK_TASK,
                &task_xml(when, now, offset, &exe, SCHEDULED_ARG, tr.sched_title),
            )
        };
        let logon = format!("\"{exe}\" {SCHEDULED_ARG}");
        let mut result = match (auto.enabled, auto.every) {
            (true, Every::Day) => check(TaskWhen::Daily {
                minutes: auto.minutes,
            })
            .and_then(|()| set_logon_start(None)),
            (true, Every::Week) => check(TaskWhen::Weekly {
                weekday: auto.weekday,
                minutes: auto.minutes,
            })
            .and_then(|()| set_logon_start(None)),
            // When "Start with Windows" opens the window at sign-in, that
            // window does the check; otherwise this value starts one for it.
            (true, Every::Logon) => {
                delete_task(CHECK_TASK);
                set_logon_start(logon_check.then_some(logon.as_str()))
            }
            // "When the app starts" needs nothing from Windows.
            (false, _) | (true, Every::AppStart) => {
                delete_task(CHECK_TASK);
                set_logon_start(None)
            }
        };
        // The notice before an update by the clock: a task that starts the app
        // then (it tells, and stays open until the update).
        let notice = |when| {
            set_task(
                CHECK_NOTICE_TASK,
                &task_xml(when, now, offset, &exe, SCHEDULED_ARG, tr.sched_title),
            )
        };
        let updates = auto.enabled && auto.action == AutoAction::Update;
        match (updates, auto.every, auto.notice_time()) {
            (true, Every::Day, Some((_, minutes))) => {
                result = result.and(notice(TaskWhen::Daily { minutes }))
            }
            (true, Every::Week, Some((weekday, minutes))) => {
                result = result.and(notice(TaskWhen::Weekly { weekday, minutes }))
            }
            _ => delete_task(CHECK_NOTICE_TASK),
        }
        // Each at its own day's offset: a job past a change to or from summer
        // time still starts at the hour the user picked.
        let once = |name: &str, at: u64| {
            set_task(
                name,
                &task_xml(
                    TaskWhen::Once { at },
                    now,
                    offset_at(at),
                    &exe,
                    SCHEDULED_ARG,
                    tr.later_schedule,
                ),
            )
        };
        for job in jobs {
            result = result.and(once(&later_task(job.id), job.at));
            match job.notice_at().filter(|at| *at > now && !job.noticed) {
                Some(at) => result = result.and(once(&notice_task(job.id), at)),
                None => delete_task(&notice_task(job.id)),
            }
        }
        result
    });
    cx.spawn(async move |cx| {
        if let Err(error) = work.await {
            cx.update(|cx| {
                settings_store::set_notice(
                    cx,
                    tr.sched_task_failed.replace("{error}", &error),
                    false,
                )
            });
        }
    })
    .detach();
}

/// Whether "at sign-in" checks need their own Run value. Not when "Start with
/// Windows" opens the window at sign-in (background off): that window checks.
/// In the background only the icon starts, so the value stays.
fn keeps_logon_check(start_with_windows: bool, start_in_background: bool) -> bool {
    !start_with_windows || start_in_background
}

/// The Run value of "Start with Windows", or none when it is off: the
/// launcher, which reads "Start in background" from the settings itself.
fn startup_command(s: &Settings, exe: &str) -> Option<String> {
    s.start_with_windows
        .then(|| afla_core::tray::autostart_command(exe))
}

/// Makes the user's Run key match "Start with Windows". Called when it or "in
/// background" changes (the "at sign-in" check depends on both), from
/// anywhere (Ctrl + Z and backups too), and once at startup, which also
/// follows the app if it moved and rewrites the value of older versions.
pub fn sync_startup(cx: &mut App) {
    if !touches_windows() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let command = startup_command(&settings(cx), &exe.display().to_string());
    let tr = crate::i18n::tr(cx);
    let work = cx
        .background_executor()
        .spawn(async move { afla_system::schedule::set_startup(command.as_deref()) });
    cx.spawn(async move |cx| {
        if let Err(error) = work.await {
            cx.update(|cx| {
                settings_store::set_notice(cx, tr.startup_failed.replace("{error}", &error), false)
            });
        }
    })
    .detach();
    // "At sign-in" checks ride on this start while it opens the window.
    let auto = file(cx).auto;
    if auto.enabled && auto.every == Every::Logon {
        sync_tasks(cx);
    }
}

/// "Later…" → "Schedule": the chosen programs leave the choice and wait for
/// their time in the schedule (and in Windows' tasks).
pub fn put_off(app: &mut AflaApp, kind: InstallKind, cx: &mut Context<AflaApp>) {
    let (now, offset) = (now(), local_offset());
    crate::sched_fields::take_typed_later(app, cx);
    let draft = app.programs.later;
    let at = match draft.pick {
        LaterPick::Ready(choice) => choice.at(now, offset),
        LaterPick::Custom => {
            let (today, _, _) = afla_core::schedule::local_parts(now, offset);
            Some(local_moment(today + draft.day_shift, draft.minutes)).filter(|at| *at > now)
        }
    };
    let tr = crate::i18n::tr(cx);
    let Some(at) = at else {
        settings_store::show_tip(cx, tr.later_past);
        return;
    };
    let programs: Vec<LaterProgram> = crate::programs_page::take_chosen(app, kind, settings(cx))
        .into_iter()
        .map(|(id, name, silent)| LaterProgram { id, name, silent })
        .collect();
    if programs.is_empty() {
        return;
    }
    let job = LaterJob {
        id: now * 1000 + u64::from(std::process::id() % 1000),
        at,
        update: kind != InstallKind::Install,
        programs,
        notify: draft.notify,
        notify_start: draft.notify_start,
        notice_before: draft.notice_minutes(),
        noticed: false,
    };
    update_file(cx, |file| file.later.push(job));
    sync_tasks(cx);
    let (days, _, minutes) = afla_core::schedule::local_parts(at, offset_at(at));
    let (today, _, _) = afla_core::schedule::local_parts(now, offset);
    let when = tr
        .later_at
        .replace("{day}", &day_name(now, offset, days - today, tr))
        .replace("{time}", &clock(minutes));
    settings_store::set_notice_in(
        cx,
        afla_core::log::LogTag::Install,
        tr.later_done.replace("{when}", &when),
        true,
    );
    cx.notify();
}

// ---------------------------------------------------------------- The window

impl AflaApp {
    /// Opens "Automatic updates" with the current choices.
    pub(crate) fn open_schedule(&mut self, cx: &mut Context<Self>) {
        let auto = file(cx).auto;
        // Whole hours show as hours.
        let before = auto.notice_before.unwrap_or(30);
        let hours = before >= 60 && before.is_multiple_of(60);
        self.speed_draft = file(cx).speed;
        self.sched_panel = Some(SchedDraft {
            auto,
            excluded: file(cx).excluded.clone(),
            adding: false,
            notice_on: auto.notice_before.is_some(),
            notice_amount: if hours { before / 60 } else { before } as u16,
            notice_hours: hours,
        });
        cx.notify();
    }

    /// Saves "Automatic updates": settings, the file, Windows' tasks, and the
    /// speed limit when it changed (Windows asks for administrator rights).
    fn save_schedule(&mut self, cx: &mut Context<Self>) {
        crate::sched_fields::take_typed_schedule(self, cx);
        let Some(mut draft) = self.sched_panel.take() else {
            return;
        };
        draft.auto.notice_before = draft.notice_minutes();
        let before = file(cx).clone();
        // Counted from now: turning it on doesn't check at once.
        update_file(cx, |file| {
            file.auto = draft.auto;
            file.excluded = draft.excluded.clone();
            if draft.auto != before.auto {
                file.last_check = Some(now());
            }
        });
        sync_tasks(cx);
        self.save_speed(None, cx);
        let saved = crate::i18n::tr(cx).sched_saved;
        settings_store::set_notice(cx, saved, true);
        cx.notify();
    }

    /// Whether the speed limit being set differs from the one in force.
    pub(crate) fn speed_changed(&self, cx: &App) -> bool {
        cap(self.speed_draft) != cap(file(cx).speed)
    }

    /// Saves the speed limit; with `done`, says so when it worked. Windows is
    /// asked (with administrator rights) only when the cap itself changes; the
    /// file keeps what Windows took.
    pub(crate) fn save_speed(&mut self, done: Option<&'static str>, cx: &mut Context<Self>) {
        let tr = crate::i18n::tr(cx);
        let speed = self.speed_draft;
        if self.speed_changed(cx) && touches_windows() {
            let wanted = cap(speed);
            let work = cx
                .background_executor()
                .spawn(async move { afla_system::schedule::set_download_cap(wanted) });
            cx.spawn(async move |this, cx| {
                let result = work.await;
                let _ = this.update(cx, |this, cx| {
                    match result {
                        Ok(()) => {
                            update_file(cx, |file| file.speed = speed);
                            if let Some(done) = done {
                                settings_store::set_notice(cx, done, true);
                            }
                        }
                        Err(error) => {
                            this.speed_draft = file(cx).speed;
                            settings_store::set_notice(
                                cx,
                                tr.sched_limit_failed.replace("{error}", &error),
                                false,
                            );
                        }
                    }
                    cx.notify();
                });
            })
            .detach();
        } else {
            update_file(cx, |file| file.speed = speed);
            if let Some(done) = done {
                settings_store::set_notice(cx, done, true);
            }
        }
        cx.notify();
    }
}

/// The cap as Windows takes it; `None`: no limit.
fn cap(speed: SpeedLimit) -> Option<u32> {
    speed.on.then(|| speed.kilobytes_per_second())
}

fn edit(app: &mut AflaApp, change: impl FnOnce(&mut SchedDraft), cx: &mut Context<AflaApp>) {
    if let Some(draft) = app.sched_panel.as_mut() {
        change(draft);
    }
    cx.notify();
}

fn label(text: &'static str, p: &crate::theme::Palette) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.dim)
        .child(text)
}

/// "Automatic updates": when, then what, the programs that never update by
/// themselves, (Pro) the speed limit; Save or Cancel.
pub fn panel(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let draft = app.sched_panel.clone()?;
    let p = ui.p;
    let auto = draft.auto;
    let close = |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        this.sched_panel = None;
        cx.notify();
    };
    let header = h_flex()
        .gap_3()
        .items_center()
        .child(icon_badge(IconName::CalendarClock, p.accent, 36., &p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.sched_title),
                )
                .child(div().text_sm().text_color(p.muted).child(tr.sched_subtitle)),
        )
        .child(icon_button(
            "sched-close",
            IconName::Close,
            tr.close,
            32.,
            p.surface,
            Some(Box::new(cx.listener(close))),
            ui,
            cx,
        ));
    let check = h_flex()
        .gap_3()
        .items_center()
        .p_3()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .child(
            v_flex()
                .flex_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.sched_check),
                )
                .child(div().text_xs().text_color(p.dim).child(tr.sched_check_desc)),
        )
        .child(switch(
            "sched-on",
            auto.enabled,
            |this, _, cx| edit(this, |draft| draft.auto.enabled = !draft.auto.enabled, cx),
            ui,
            cx,
        ));
    // Buttons rather than a segmented control: the choice edits the draft,
    // which lives in the window, not in the settings.
    let every_row = h_flex().gap_1().flex_wrap().children(
        [
            (Every::Day, tr.sched_daily),
            (Every::Week, tr.sched_weekly),
            (Every::AppStart, tr.sched_app_start),
            (Every::Logon, tr.sched_logon),
        ]
        .into_iter()
        .map(|(value, text)| {
            small_button(
                match value {
                    Every::Day => "sched-every-day",
                    Every::Week => "sched-every-week",
                    Every::Logon => "sched-every-logon",
                    Every::AppStart => "sched-every-start",
                },
                text,
                // Off: the choice in grey with a tick (red at half strength read as pink).
                (auto.every == value && !auto.enabled).then_some(IconName::Check),
                if auto.every == value && auto.enabled {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    edit(this, |draft| draft.auto.every = value, cx)
                }),
                ui,
                cx,
            )
        }),
    );
    let mut when = v_flex()
        .gap_2()
        .child(label(tr.sched_when, &p))
        .child(every_row);
    if matches!(auto.every, Every::Day | Every::Week) {
        let step =
            |key: &'static str, icon, text: &'static str, by: i32, cx: &mut Context<AflaApp>| {
                icon_button(
                    key,
                    icon,
                    text,
                    30.,
                    p.surface,
                    Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        edit(
                            this,
                            |draft| {
                                draft.auto.minutes =
                                    ((i32::from(draft.auto.minutes) + by).rem_euclid(1440)) as u16
                            },
                            cx,
                        )
                    }))),
                    ui,
                    cx,
                )
            };
        when = when.child(
            h_flex()
                .gap_2()
                .items_center()
                .child(div().text_sm().text_color(p.muted).child(tr.sched_at))
                .child(step(
                    "sched-earlier",
                    IconName::Minus,
                    tr.sched_earlier,
                    -30,
                    cx,
                ))
                // Typed ("17:30", "1730") or stepped by half an hour.
                .child(crate::sched_fields::text_box(
                    "sched-time",
                    &app.sched_fields.time,
                    tr.sched_time,
                    80.,
                    ui,
                ))
                .child(step("sched-later", IconName::Plus, tr.sched_later, 30, cx)),
        );
    }
    if auto.every == Every::Week {
        when = when.child(h_flex().gap_1().flex_wrap().children((0..7u8).map(|day| {
            let name = tr.weekdays[usize::from(day)];
            small_button(
                format!("sched-day-{day}"),
                name,
                None,
                if auto.weekday == day {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    edit(this, |draft| draft.auto.weekday = day, cx)
                }),
                ui,
                cx,
            )
        })));
    }
    let then = h_flex().gap_3().children(
        [
            (AutoAction::Update, tr.sched_update, tr.sched_update_desc),
            (AutoAction::Notify, tr.sched_notify, tr.sched_notify_desc),
        ]
        .into_iter()
        .map(|(value, title, text)| {
            let on = auto.action == value;
            let key = match value {
                AutoAction::Notify => "sched-notify",
                AutoAction::Update => "sched-update",
            };
            let content = h_flex()
                .id(key)
                .w_full()
                .min_w_0()
                .gap_3()
                .items_start()
                .p_3()
                .rounded(px(R_CONTROL))
                .border_1()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    edit(this, |draft| draft.auto.action = value, cx)
                }))
                // Grey while the check is off: red at half strength read as pink.
                .child(
                    if auto.enabled {
                        radio(on, &p)
                    } else {
                        radio_muted(on, &p)
                    }
                    .mt_0p5(),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(div().text_xs().text_color(p.muted).child(text)),
                );
            // Each takes half the row, its text wrapping inside.
            let rest = if on {
                Rest {
                    border: p.border_strong,
                    ..Rest::selected(&p)
                }
            } else {
                Rest {
                    border: p.border,
                    ..Rest::on(p.background)
                }
            };
            div()
                .flex_1()
                .min_w_0()
                .child(glow(content, key, GlowKind::Control, rest, ui, cx))
        }),
    );
    // "Update and notify": a notice when they start, and one before (by the
    // clock only), up to 24 hours before (the user's request, 29/11/2026).
    let notices = (auto.action == AutoAction::Update).then(|| {
        let tick = |key: &'static str,
                    on: bool,
                    text: &'static str,
                    flip: fn(&mut SchedDraft),
                    cx: &mut Context<AflaApp>| {
            h_flex()
                .id(key)
                .gap_2()
                .items_center()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| edit(this, flip, cx)))
                .child(check_box(on, &p))
                .child(div().text_sm().child(text))
        };
        let mut block = v_flex().gap_2().pt_1().child(tick(
            "sched-notify-start",
            auto.notify_start,
            tr.later_notify_start,
            |draft| draft.auto.notify_start = !draft.auto.notify_start,
            cx,
        ));
        if matches!(auto.every, Every::Day | Every::Week) {
            let mut row = h_flex().gap_2().items_center().flex_wrap().child(tick(
                "sched-notice",
                draft.notice_on,
                tr.later_notice,
                |draft| draft.notice_on = !draft.notice_on,
                cx,
            ));
            if draft.notice_on {
                let unit = |hours: bool, text: &'static str, cx: &mut Context<AflaApp>| {
                    small_button(
                        if hours {
                            "sched-notice-hours"
                        } else {
                            "sched-notice-minutes"
                        },
                        text,
                        None,
                        if draft.notice_hours == hours {
                            ButtonKind::Primary
                        } else {
                            ButtonKind::Secondary
                        },
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            edit(
                                this,
                                |draft| {
                                    draft.notice_hours = hours;
                                    draft.notice_amount = crate::sched_fields::clamp_notice(
                                        draft.notice_amount,
                                        hours,
                                    );
                                },
                                cx,
                            )
                        }),
                        ui,
                        cx,
                    )
                };
                row = row
                    .child(crate::zoom_bar::field(
                        crate::sched_fields::auto_notice_zoom(tr, draft.notice_hours),
                        &app.sched_fields.auto_notice,
                        ui,
                        tr,
                        cx,
                    ))
                    .child(unit(false, tr.later_minutes, cx))
                    .child(unit(true, tr.later_hours, cx));
            }
            block = block.child(row);
        }
        block
    });
    let mut never = h_flex().gap_2().flex_wrap().items_center();
    for id in &draft.excluded {
        let name = app
            .programs
            .installed_name(id)
            .unwrap_or_else(|| id.clone());
        let drop = id.clone();
        never = never.child(
            h_flex()
                .gap_1()
                .items_center()
                .pl_3()
                .pr_1()
                .py_0p5()
                .rounded_full()
                .bg(p.raised)
                .border_1()
                .border_color(p.border)
                .text_sm()
                .child(name)
                .child(icon_button(
                    format!("sched-drop-{id}"),
                    IconName::Close,
                    tr.sched_remove,
                    28.,
                    p.raised,
                    Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let drop = drop.clone();
                        edit(
                            this,
                            move |draft| draft.excluded.retain(|other| *other != drop),
                            cx,
                        )
                    }))),
                    ui,
                    cx,
                )),
        );
    }
    never = never.child(small_button(
        "sched-add",
        tr.sched_add,
        Some(IconName::Plus),
        ButtonKind::Ghost,
        cx.listener(|this, _: &ClickEvent, window, cx| {
            // A new search each time the list opens.
            this.sched_fields
                .search
                .update(cx, |input, cx| input.set_value("", window, cx));
            edit(this, |draft| draft.adding = !draft.adding, cx)
        }),
        ui,
        cx,
    ));
    let mut never_block = v_flex()
        .gap_2()
        .child(label(tr.sched_never, &p))
        .child(never)
        .child(div().text_xs().text_color(p.dim).child(tr.sched_never_desc));
    if draft.adding {
        // The search narrows the list; it shows a few at once and never
        // scrolls by itself, so only the window's bar scrolls.
        const SHOWN: usize = 8;
        let query = app
            .sched_fields
            .search
            .read(cx)
            .value()
            .trim()
            .to_lowercase();
        let matching: Vec<(String, String)> = app
            .programs
            .installed_names()
            .into_iter()
            .filter(|(id, _)| {
                !draft
                    .excluded
                    .iter()
                    .any(|other| other.eq_ignore_ascii_case(id))
            })
            .filter(|(id, name)| {
                query.is_empty()
                    || name.to_lowercase().contains(&query)
                    || id.to_lowercase().contains(&query)
            })
            .collect();
        let hidden = matching.len().saturating_sub(SHOWN);
        let mut list = v_flex().gap_0p5();
        if matching.is_empty() {
            list = list.child(
                div()
                    .px_2()
                    .py_1()
                    .text_sm()
                    .text_color(p.dim)
                    .child(tr.sched_pick_none),
            );
        }
        for (id, name) in matching.into_iter().take(SHOWN) {
            let add = id.clone();
            list = list.child(
                h_flex()
                    .id(ElementId::Name(format!("sched-pick-{id}").into()))
                    .px_2()
                    .py_1()
                    .rounded(px(R_CONTROL))
                    .cursor_pointer()
                    .hover(|row| row.bg(p.selected))
                    .text_sm()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let add = add.clone();
                        edit(
                            this,
                            move |draft| {
                                draft.excluded.push(add);
                                draft.adding = false;
                            },
                            cx,
                        )
                    }))
                    .child(name),
            );
        }
        if hidden > 0 {
            list = list.child(
                div()
                    .px_2()
                    .py_1()
                    .text_xs()
                    .text_color(p.dim)
                    .child(tr.sched_pick_more.replace("{count}", &hidden.to_string())),
            );
        }
        never_block = never_block.child(
            v_flex()
                .gap_1()
                .rounded(px(R_CONTROL))
                .border_1()
                .border_color(p.border)
                .bg(p.background)
                .p_1()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .px_2()
                        .h(size_px(32.))
                        .rounded(px(R_CONTROL))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border_strong)
                        .child(
                            gpui_kit::component::Icon::new(IconName::Search)
                                .size(size_px(14.))
                                .text_color(p.dim),
                        )
                        .child(
                            div().flex_1().min_w_0().child(
                                gpui_kit::component::input::Input::new(&app.sched_fields.search)
                                    .appearance(false)
                                    .px_0()
                                    .text_sm(),
                            ),
                        ),
                )
                .child(list),
        );
    }
    let mut body = v_flex().gap_4().child(check).child(
        v_flex()
            .gap_4()
            .when(!auto.enabled, |part| part.opacity(0.5))
            .child(when)
            .child(
                v_flex()
                    .gap_2()
                    .child(label(tr.sched_then, &p))
                    .child(then)
                    .children(notices),
            )
            .child(never_block),
    );
    if s.mode == UiMode::Pro {
        body = body.child(speed_block(app, ui, tr, cx));
    }
    let next = if !auto.enabled {
        tr.sched_off.to_string()
    } else if auto.every == Every::Logon {
        tr.sched_next_logon.to_string()
    } else if auto.every == Every::AppStart {
        tr.sched_next_app_start.to_string()
    } else {
        let (now, offset) = (now(), local_offset());
        next_slot(&auto, now, offset).map_or_else(String::new, |at| {
            let (days, _, minutes) = afla_core::schedule::local_parts(at, offset);
            let (today, _, _) = afla_core::schedule::local_parts(now, offset);
            tr.sched_next.replace(
                "{when}",
                &tr.later_at
                    .replace("{day}", &day_name(now, offset, days - today, tr))
                    .replace("{time}", &clock(minutes)),
            )
        })
    };
    body = body.child(
        div()
            .text_xs()
            .text_color(p.muted)
            // Windows starts the app for the clock's checks and at sign-in;
            // "when the app starts" needs it open.
            .child(if auto.enabled && auto.every != Every::AppStart {
                format!("{next} {}", tr.sched_closed_note)
            } else {
                next
            }),
    );
    let footer = h_flex()
        .flex_wrap()
        .justify_end()
        .gap_2()
        .pt_3()
        .border_t_1()
        .border_color(p.border)
        .child(button(
            "sched-cancel",
            tr.cancel,
            None,
            ButtonKind::Secondary,
            cx.listener(close),
            ui,
            cx,
        ))
        .child(button(
            "sched-save",
            tr.save,
            Some(IconName::Check),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, _, cx| this.save_schedule(cx)),
            ui,
            cx,
        ));
    let panel = card(&p)
        .id("sched-panel")
        .w(size_px(600.))
        .max_w(relative(0.94))
        .max_h(relative(0.9))
        .occlude()
        .child(header)
        .child(
            crate::app::scroll_list("sched-body", div().size_full().pr_2().child(body), 0., cx)
                .flex_1()
                .min_h_0(),
        )
        .child(footer);
    Some(modal("sched-backdrop", panel, cx.listener(close)))
}

/// Pro: the download speed limit, its value and what Windows does with it.
/// Shown in "Automatic updates", in Downloads and in Settings; the last two
/// add their own "Apply" (`speed_card`).
fn speed_block(app: &AflaApp, ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let speed = app.speed_draft;
    let mut block = v_flex()
        .gap_3()
        .p_3()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(tr.sched_limit),
                                )
                                .child(badge("Pro", Tone::Accent, &p)),
                        )
                        .child(div().text_xs().text_color(p.dim).child(tr.sched_limit_desc)),
                )
                .child(switch(
                    "sched-limit",
                    speed.on,
                    |this, _, cx| {
                        this.speed_draft.on = !this.speed_draft.on;
                        cx.notify();
                    },
                    ui,
                    cx,
                )),
        );
    if speed.on {
        let step =
            |key: &'static str, icon, text: &'static str, by: i32, cx: &mut Context<AflaApp>| {
                icon_button(
                    key,
                    icon,
                    text,
                    30.,
                    p.surface,
                    Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.speed_draft.mbps = (i32::from(this.speed_draft.mbps) + by).clamp(
                            i32::from(SpeedLimit::MIN_MBPS),
                            i32::from(SpeedLimit::MAX_MBPS),
                        ) as u16;
                        cx.notify();
                    }))),
                    ui,
                    cx,
                )
            };
        // The bar drags (1-100 Mbit/s); the number can be typed, or stepped by
        // one with its arrows and the wheel.
        block = block
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(step(
                        "sched-slower",
                        IconName::Minus,
                        tr.sched_slower,
                        -5,
                        cx,
                    ))
                    .child(
                        div().flex_1().min_w_0().px_2().child(
                            gpui_kit::component::slider::Slider::new(
                                &app.sched_fields.speed_slider,
                            )
                            .accessibility_label(tr.sched_limit),
                        ),
                    )
                    .child(step("sched-faster", IconName::Plus, tr.sched_faster, 5, cx))
                    .child(crate::zoom_bar::field(
                        crate::sched_fields::speed_zoom(tr),
                        &app.sched_fields.speed,
                        ui,
                        tr,
                        cx,
                    )),
            )
            .child(div().text_xs().text_color(p.dim).child(tr.sched_limit_note));
    }
    block
}

impl AflaApp {
    /// Programs › Installed, from a notification: only those with an update,
    /// or all of them.
    pub(crate) fn open_installed_programs(&mut self, only_updates: bool, cx: &mut Context<Self>) {
        settings_store::save_view(cx, |s| {
            s.programs.installed_view = true;
            s.programs.installed_filter = if only_updates {
                afla_core::winget::InstalledFilter::Updates
            } else {
                afla_core::winget::InstalledFilter::All
            };
        });
        self.navigate(crate::pages::Page::Programs, cx);
    }
}

/// The speed limit with its own "Apply"; in Base, where it is.
pub(crate) fn speed_card(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    use crate::i18n::downloads as text;
    let at = crate::i18n::at(cx);
    if s.mode == UiMode::Base {
        return crate::widgets::feature_line(text::SPEED_PRO[at], &ui.p);
    }
    let block = speed_block(app, ui, tr, cx);
    if !app.speed_changed(cx) {
        return block;
    }
    block.child(h_flex().justify_end().child(button(
        "speed-apply",
        text::APPLY[at],
        Some(IconName::Check),
        ButtonKind::Primary,
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            crate::sched_fields::take_typed_speed(this, cx);
            this.save_speed(Some(text::SPEED_SAVED[at]), cx);
        }),
        ui,
        cx,
    )))
}

#[cfg(test)]
mod tests {
    use super::{keeps_logon_check, startup_command};
    use afla_core::settings::Settings;
    use afla_core::tray::autostart_command;

    #[test]
    fn the_sign_in_check_keeps_its_value_unless_the_window_opens_at_sign_in() {
        assert!(keeps_logon_check(false, false));
        assert!(keeps_logon_check(false, true));
        // Only the icon starts: the value opens the window for the check.
        assert!(keeps_logon_check(true, true));
        // The launcher opens the window, and that window checks.
        assert!(!keeps_logon_check(true, false));
    }

    #[test]
    fn start_with_windows_writes_the_launcher_whatever_the_background() {
        let exe = r"D:\App\AFLA TWEAKS\afla-tweaks.exe";
        for start_in_background in [false, true] {
            let off = Settings {
                start_with_windows: false,
                start_in_background,
                ..Settings::default()
            };
            assert_eq!(startup_command(&off, exe), None);
            let on = Settings {
                start_with_windows: true,
                ..off
            };
            assert_eq!(startup_command(&on, exe), Some(autostart_command(exe)));
            assert_eq!(
                startup_command(&on, exe).as_deref(),
                Some(r#""D:\App\AFLA TWEAKS\afla-tweaks.exe" --resident"#)
            );
        }
    }
}
