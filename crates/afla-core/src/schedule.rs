//! Programs on a schedule (the user's request, 28/11/2026): a regular check
//! for updates, which only tells or also updates, and installs or updates
//! put off to a chosen time ("Later…"); plus the download speed limit. Pure
//! logic: times come in as Unix seconds and the local offset from UTC, so
//! everything here is testable without a clock.
//!
//! With the app closed, Windows starts it at the chosen time through a task
//! of the Task Scheduler (`task_xml`); `StartWhenAvailable` runs a task that
//! was missed (PC off) at the next start.

use serde::{Deserialize, Serialize};

use crate::cleanup::{CleanupChoice, Tally};

/// How often the updates are checked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Every {
    #[default]
    Day,
    Week,
    /// When the user signs in to Windows.
    Logon,
    /// Each time the app starts (opened by the user or by Windows; the
    /// user's request, 29/11/2026).
    AppStart,
}

/// What a check does with the updates it finds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoAction {
    /// A notification; the user updates.
    Notify,
    /// Updates silently (except the excluded programs), then a notification.
    /// The first choice since 29/11/2026 (the user's request).
    #[default]
    Update,
}

/// The regular check for program updates. Off until the user turns it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoUpdates {
    pub enabled: bool,
    pub every: Every,
    /// For `Every::Week`: 0 = Monday … 6 = Sunday.
    pub weekday: u8,
    /// Time of day, in minutes after midnight (local time).
    pub minutes: u16,
    pub action: AutoAction,
    /// "Update and notify": a Windows notification when the updates start
    /// (on at first; the user's request, 29/11/2026).
    pub notify_start: bool,
    /// ...and one this many minutes before (1 to `NOTICE_MAX_MINUTES`), for
    /// the checks that go by the clock.
    pub notice_before: Option<u32>,
}

impl Default for AutoUpdates {
    fn default() -> Self {
        Self {
            enabled: false,
            every: Every::Day,
            weekday: 0,
            minutes: 20 * 60,
            action: AutoAction::Update,
            notify_start: true,
            notice_before: None,
        }
    }
}

impl AutoUpdates {
    /// Back within limits (a file edited by hand).
    pub fn sanitized(mut self) -> Self {
        self.weekday = self.weekday.min(6);
        self.minutes = self.minutes.min(23 * 60 + 59);
        self.notice_before = self
            .notice_before
            .map(|minutes| minutes.clamp(1, NOTICE_MAX_MINUTES));
        self
    }

    /// When the notice before the next update by the clock is due, if there
    /// is one: (the update's moment, the notice's).
    pub fn notice(&self, now: u64, offset: i64) -> Option<(u64, u64)> {
        let before = u64::from(self.notice_before?) * 60;
        if !self.enabled || self.action != AutoAction::Update {
            return None;
        }
        let slot = next_slot(self, now, offset)?;
        Some((slot, slot.saturating_sub(before)))
    }

    /// The time of day (and weekday) of the notice before, for the task that
    /// starts the app then.
    pub fn notice_time(&self) -> Option<(u8, u16)> {
        let before = i64::from(self.notice_before?);
        let at = i64::from(self.minutes) - before;
        let weekday = (i64::from(self.weekday) + at.div_euclid(1440)).rem_euclid(7) as u8;
        Some((weekday, at.rem_euclid(1440) as u16))
    }
}

/// Pro mode: a cap on the download speed, applied by Windows' Delivery
/// Optimization to its foreground downloads (WinGet's among them, and also
/// Windows Update and the Store: Windows has no cap for one app alone).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpeedLimit {
    pub on: bool,
    /// Megabits per second, 1-100.
    pub mbps: u16,
}

impl Default for SpeedLimit {
    fn default() -> Self {
        Self {
            on: false,
            mbps: 20,
        }
    }
}

impl SpeedLimit {
    pub const MIN_MBPS: u16 = 1;
    pub const MAX_MBPS: u16 = 100;

    /// The cap as Delivery Optimization takes it, kilobytes per second
    /// (`Set-DOMaxForegroundBandwidth`): 1 Mbit/s = 125 KB/s.
    pub fn kilobytes_per_second(self) -> u32 {
        u32::from(self.mbps.clamp(Self::MIN_MBPS, Self::MAX_MBPS)) * 125
    }
}

/// How often the cleanup starts by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanupEvery {
    Week,
    #[default]
    Month,
}

/// The cleanup that starts by itself. Off until the user turns it on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanupPlan {
    pub enabled: bool,
    pub every: CleanupEvery,
    /// For `CleanupEvery::Week`: 0 = Monday … 6 = Sunday.
    pub weekday: u8,
    /// For `CleanupEvery::Month`: 1 to 28, a day every month has.
    pub day: u8,
    /// Time of day, in minutes after midnight (local time).
    pub minutes: u16,
    /// Its own items, apart from the ticks of the Cleanup page: a Recycle Bin
    /// ticked there once must not be emptied every month.
    pub items: CleanupChoice,
    /// What the last one did.
    pub last: Option<CleanupDone>,
}

impl Default for CleanupPlan {
    fn default() -> Self {
        Self {
            enabled: false,
            every: CleanupEvery::Month,
            weekday: 0,
            day: 1,
            minutes: 13 * 60,
            items: CleanupChoice::default(),
            last: None,
        }
    }
}

impl CleanupPlan {
    pub const LAST_DAY: u8 = 28;

    /// Back within limits (a file edited by hand).
    pub fn sanitized(mut self) -> Self {
        self.weekday = self.weekday.min(6);
        self.day = self.day.clamp(1, Self::LAST_DAY);
        self.minutes = self.minutes.min(23 * 60 + 59);
        self
    }

    /// When Windows starts it; `None` when it is off.
    pub fn when(&self) -> Option<TaskWhen> {
        let minutes = self.minutes;
        self.enabled.then_some(match self.every {
            CleanupEvery::Week => TaskWhen::Weekly {
                weekday: self.weekday,
                minutes,
            },
            CleanupEvery::Month => TaskWhen::Monthly {
                day: self.day,
                minutes,
            },
        })
    }
}

/// The result of a cleanup that started by itself. It runs without the
/// window, so it leaves this in a file for the next time the app looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CleanupDone {
    /// Unix seconds.
    pub at: u64,
    pub freed: Tally,
    /// Files it could not delete.
    pub left: u64,
    /// Windows' items were chosen, but nothing with the administrator was
    /// running to clean them.
    pub no_admin: bool,
    /// Not the scheduled cleanup, but the second try, at Windows' start, on
    /// the files an earlier one left in use.
    pub second_try: bool,
}

const DAY: i64 = 86_400;
const WEEK: i64 = 7 * DAY;

/// Days since 1/1/1970, weekday (0 = Monday) and minutes after midnight of a
/// moment, in local time (`offset`: seconds east of UTC).
pub fn local_parts(unix: u64, offset: i64) -> (i64, u8, u16) {
    let local = unix as i64 + offset;
    let days = local.div_euclid(DAY);
    // 1/1/1970 was a Thursday.
    let weekday = (days + 3).rem_euclid(7) as u8;
    let minutes = (local.rem_euclid(DAY) / 60) as u16;
    (days, weekday, minutes)
}

/// The moment `minutes` after midnight, `day_shift` days from the day of
/// `now` (local time), in Unix seconds.
pub fn local_at(now: u64, offset: i64, day_shift: i64, minutes: u16) -> u64 {
    let (days, _, _) = local_parts(now, offset);
    ((days + day_shift) * DAY + i64::from(minutes) * 60 - offset).max(0) as u64
}

/// The latest moment the check was due, at or before `now`; `None` when it
/// goes by sign-ins, not the clock.
pub fn last_slot(auto: &AutoUpdates, now: u64, offset: i64) -> Option<u64> {
    let (_, weekday, _) = local_parts(now, offset);
    let (shift, period) = match auto.every {
        Every::Logon | Every::AppStart => return None,
        Every::Day => (0, DAY),
        Every::Week => (
            -(i64::from(weekday) - i64::from(auto.weekday.min(6))).rem_euclid(7),
            WEEK,
        ),
    };
    let slot = local_at(now, offset, shift, auto.minutes) as i64;
    Some(
        if slot > now as i64 {
            slot - period
        } else {
            slot
        }
        .max(0) as u64,
    )
}

/// The next moment the check is due, after `now`.
pub fn next_slot(auto: &AutoUpdates, now: u64, offset: i64) -> Option<u64> {
    let period = if auto.every == Every::Week { WEEK } else { DAY };
    last_slot(auto, now, offset).map(|slot| (slot as i64 + period) as u64)
}

/// Whether a check is due now: on, by the clock, and its latest moment came
/// after the last check (a missed one runs at the next chance).
pub fn check_due(auto: &AutoUpdates, last_check: Option<u64>, now: u64, offset: i64) -> bool {
    auto.enabled && last_slot(auto, now, offset).is_some_and(|slot| slot > last_check.unwrap_or(0))
}

/// A time typed by the user: "17:30", "17.30", "1730", "930", "9" (hours
/// only). Minutes after midnight; `None` when it is not a time of day.
pub fn parse_clock(text: &str) -> Option<u16> {
    let text = text.trim();
    let (hours, minutes) = match text.split_once([':', '.', ',', ' ']) {
        Some((hours, minutes)) => (hours.trim(), minutes.trim()),
        None if text.len() <= 2 => (text, "0"),
        None if text.len() <= 4 => text.split_at(text.len() - 2),
        None => return None,
    };
    let digits = |part: &str| {
        !part.is_empty() && part.len() <= 2 && part.chars().all(|c| c.is_ascii_digit())
    };
    if !digits(hours) || !digits(minutes) {
        return None;
    }
    let (hours, minutes): (u16, u16) = (hours.parse().ok()?, minutes.parse().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

/// Days since 1/1/1970 of a date (the inverse of `civil`).
pub fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = year - i64::from(month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(month);
    let doy = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// A date typed by the user, day first: "30/11/2026", "30-11-26", "30.11"
/// (this year). `today` is (year, month, day). `None` for a date that
/// doesn't exist.
pub fn parse_date(text: &str, today: (i64, u32, u32)) -> Option<(i64, u32, u32)> {
    let parts: Vec<&str> = text
        .trim()
        .split(['/', '-', '.', ' '])
        .filter(|part| !part.is_empty())
        .collect();
    let number = |part: &&str| -> Option<i64> {
        (part.len() <= 4 && part.chars().all(|c| c.is_ascii_digit())).then(|| part.parse().ok())?
    };
    let (day, month, year) = match parts.as_slice() {
        [day, month] => (number(day)?, number(month)?, today.0),
        [day, month, year] => {
            let year = number(year)?;
            (
                number(day)?,
                number(month)?,
                if year < 100 { 2000 + year } else { year },
            )
        }
        _ => return None,
    };
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (month, day) = (month as u32, day as u32);
    // 31/02 becomes 03/03 there and back: such a date doesn't exist.
    (civil(days_from_civil(year, month, day)) == (year, month, day)).then_some((year, month, day))
}

/// A program put off to later, and whether it goes without its installer's windows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaterProgram {
    pub id: String,
    pub name: String,
    pub silent: bool,
}

/// Installs or updates put off to `at` (Unix seconds).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaterJob {
    /// Unique: when it was made, in milliseconds.
    pub id: u64,
    pub at: u64,
    /// Updates of installed programs (else installs).
    pub update: bool,
    pub programs: Vec<LaterProgram>,
    /// A notification when it is done.
    pub notify: bool,
    /// A notification when it starts (on unless the user turns it off).
    #[serde(default = "on")]
    pub notify_start: bool,
    /// A notification this many minutes before it starts (1 to
    /// `NOTICE_MAX_MINUTES`).
    #[serde(default)]
    pub notice_before: Option<u32>,
    /// The notice before was given.
    #[serde(default)]
    pub noticed: bool,
}

fn on() -> bool {
    true
}

/// The earliest notice before a put-off job: 24 hours.
pub const NOTICE_MAX_MINUTES: u32 = 24 * 60;

impl LaterJob {
    /// When its notice before is due, if it has one.
    pub fn notice_at(&self) -> Option<u64> {
        let before = u64::from(self.notice_before?.clamp(1, NOTICE_MAX_MINUTES)) * 60;
        Some(self.at.saturating_sub(before))
    }
}

/// The schedule file (schedule.json in the app's folder). The check and the
/// speed limit live here, not with the settings: Ctrl + Z, presets and
/// backups can't move them away from what is set in Windows.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScheduleFile {
    pub auto: AutoUpdates,
    /// The speed limit as set in Windows (written once Windows took it).
    pub speed: SpeedLimit,
    /// Ids (as WinGet writes them) that never update by themselves.
    pub excluded: Vec<String>,
    pub later: Vec<LaterJob>,
    /// When the updates were last checked by the schedule.
    pub last_check: Option<u64>,
    /// The update (by the clock) whose notice before was given.
    pub noticed_slot: Option<u64>,
    pub cleanup: CleanupPlan,
    /// Folders no cleanup of the app touches, by itself or by hand.
    pub cleanup_keep: Vec<String>,
    /// The file could not be read, so those folders are no longer known: the
    /// Cleanup page says it before deleting. Saved, until the user goes on.
    pub keep_lost: bool,
}

impl ScheduleFile {
    pub fn from_json(text: &str) -> Self {
        let mut file: Self = serde_json::from_str(text).unwrap_or_else(|_| Self::lost());
        file.auto = file.auto.sanitized();
        file.cleanup = file.cleanup.sanitized();
        file.speed.mbps = file
            .speed
            .mbps
            .clamp(SpeedLimit::MIN_MBPS, SpeedLimit::MAX_MBPS);
        file
    }

    /// What is left when the file is there and can't be read.
    pub fn lost() -> Self {
        Self {
            keep_lost: true,
            ..Self::default()
        }
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    pub fn is_excluded(&self, id: &str) -> bool {
        self.excluded
            .iter()
            .any(|other| other.eq_ignore_ascii_case(id))
    }

    /// The jobs whose notice before is due and not given yet (and whose time
    /// hasn't come): marked as given, and returned.
    pub fn take_notices(&mut self, now: u64) -> Vec<LaterJob> {
        let mut due = Vec::new();
        for job in &mut self.later {
            if !job.noticed && job.at > now && job.notice_at().is_some_and(|at| at <= now) {
                job.noticed = true;
                due.push(job.clone());
            }
        }
        due
    }

    /// The jobs whose time has come, taken out of the list.
    pub fn take_due(&mut self, now: u64) -> Vec<LaterJob> {
        let (due, waiting) = std::mem::take(&mut self.later)
            .into_iter()
            .partition(|job| job.at <= now);
        self.later = waiting;
        due
    }
}

/// The ready-made times offered by "Later…": tonight at 23:00 (while it is
/// still to come), the night at 3:00 and tomorrow at 8:00.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaterChoice {
    Tonight,
    Night,
    TomorrowMorning,
}

impl LaterChoice {
    /// When it is, seen from `now`; `None` for tonight once it is past.
    pub fn at(self, now: u64, offset: i64) -> Option<u64> {
        let (_, _, minutes) = local_parts(now, offset);
        match self {
            LaterChoice::Tonight => (minutes < 23 * 60).then(|| local_at(now, offset, 0, 23 * 60)),
            LaterChoice::Night => Some(local_at(now, offset, i64::from(minutes >= 3 * 60), 3 * 60)),
            LaterChoice::TomorrowMorning => Some(local_at(now, offset, 1, 8 * 60)),
        }
    }
}

/// Year, month and day of a day counted from 1/1/1970 (Howard Hinnant's
/// civil-from-days).
pub fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// Local date and time of a moment as Task Scheduler writes it:
/// "2026-11-28T20:00:00".
pub fn task_time(unix: u64, offset: i64) -> String {
    let (days, _, minutes) = local_parts(unix, offset);
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:00",
        minutes / 60,
        minutes % 60
    )
}

/// When a Task Scheduler task starts the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskWhen {
    Daily { minutes: u16 },
    Weekly { weekday: u8, minutes: u16 },
    Monthly { day: u8, minutes: u16 },
    Once { at: u64 },
}

const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The definition of a task (Task Scheduler XML) that starts `program` with
/// `arguments` at `when`, as the user who makes it, without administrator
/// rights; one that was missed (PC off) runs at the next chance.
pub fn task_xml(
    when: TaskWhen,
    now: u64,
    offset: i64,
    program: &str,
    arguments: &str,
    description: &str,
) -> String {
    let trigger = match when {
        TaskWhen::Daily { minutes } => format!(
            "<CalendarTrigger><StartBoundary>{}</StartBoundary><ScheduleByDay><DaysInterval>1</DaysInterval></ScheduleByDay></CalendarTrigger>",
            task_time(local_at(now, offset, 0, minutes), offset)
        ),
        TaskWhen::Weekly { weekday, minutes } => format!(
            "<CalendarTrigger><StartBoundary>{}</StartBoundary><ScheduleByWeek><DaysOfWeek><{day}/></DaysOfWeek><WeeksInterval>1</WeeksInterval></ScheduleByWeek></CalendarTrigger>",
            task_time(local_at(now, offset, 0, minutes), offset),
            day = WEEKDAYS[usize::from(weekday.min(6))]
        ),
        TaskWhen::Monthly { day, minutes } => format!(
            "<CalendarTrigger><StartBoundary>{}</StartBoundary><ScheduleByMonth><DaysOfMonth><Day>{day}</Day></DaysOfMonth><Months>{}</Months></ScheduleByMonth></CalendarTrigger>",
            task_time(local_at(now, offset, 0, minutes), offset),
            MONTHS.map(|month| format!("<{month}/>")).concat()
        ),
        TaskWhen::Once { at } => format!(
            "<TimeTrigger><StartBoundary>{}</StartBoundary></TimeTrigger>",
            task_time(at, offset)
        ),
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>{description}</Description></RegistrationInfo>
  <Triggers>{trigger}</Triggers>
  <Principals><Principal id="Author"><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Enabled>true</Enabled>
  </Settings>
  <Actions Context="Author"><Exec><Command>{program}</Command><Arguments>{arguments}</Arguments></Exec></Actions>
</Task>
"#,
        description = xml_escape(description),
        program = xml_escape(program),
        arguments = xml_escape(arguments),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_broken_file_says_the_kept_folders_are_lost() {
        let broken = ScheduleFile::from_json("{\"cleanup_keep\":7}");
        assert!(broken.keep_lost && broken.cleanup_keep.is_empty());
        // Saved again with other choices, it is still known.
        assert!(ScheduleFile::from_json(&broken.to_json()).keep_lost);
        // A file from before the list is not a broken one.
        assert!(!ScheduleFile::from_json("{}").keep_lost);
    }

    /// Saturday 28/11/2026 at 19:30, in Rome (UTC+1).
    const ROME: i64 = 3600;
    fn sat_1930() -> u64 {
        // 2026-11-28 is day 20_785 after 1/1/1970.
        (20_785 * 86_400 + 19 * 3600 + 30 * 60 - 3600) as u64
    }

    #[test]
    fn local_time_of_a_moment() {
        assert_eq!(local_parts(sat_1930(), ROME), (20_785, 5, 19 * 60 + 30));
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_017), (2000, 3, 1));
        assert_eq!(civil(19_782), (2024, 2, 29));
        assert_eq!(civil(20_785), (2026, 11, 28));
        assert_eq!(task_time(sat_1930(), ROME), "2026-11-28T19:30:00");
    }

    #[test]
    fn a_daily_check_is_due_once_its_time_has_passed() {
        let now = sat_1930();
        let auto = AutoUpdates {
            enabled: true,
            ..AutoUpdates::default()
        };
        // 20:00 today has not come: the last moment is yesterday's.
        assert_eq!(last_slot(&auto, now, ROME), Some(now + 30 * 60 - 86_400));
        assert_eq!(next_slot(&auto, now, ROME), Some(now + 30 * 60));
        // Turned on at 19:30: nothing due until 20:00.
        assert!(!check_due(&auto, Some(now), now, ROME));
        assert!(check_due(&auto, Some(now), now + 31 * 60, ROME));
        // Done at 20:01: not again until tomorrow.
        assert!(!check_due(&auto, Some(now + 31 * 60), now + 3 * 3600, ROME));
        // The PC was off at 20:00: it runs as soon as the app can.
        assert!(check_due(&auto, Some(now), now + 86_400 + 4 * 3600, ROME));
        assert!(!check_due(
            &AutoUpdates::default(),
            Some(0),
            now + 31 * 60,
            ROME
        ));
    }

    #[test]
    fn the_cleanup_starts_when_it_was_set_to() {
        let plan = CleanupPlan {
            day: 40,
            minutes: 5000,
            ..CleanupPlan::default()
        }
        .sanitized();
        assert_eq!((plan.day, plan.minutes), (28, 1439));
        assert_eq!(plan.when(), None, "off until the user turns it on");
        let on = CleanupPlan {
            enabled: true,
            ..CleanupPlan::default()
        };
        let when = on.when().unwrap();
        assert_eq!(
            when,
            TaskWhen::Monthly {
                day: 1,
                minutes: 780
            }
        );
        let xml = task_xml(when, sat_1930(), ROME, "a.exe", "--x", "d");
        assert!(xml.contains("<StartBoundary>2026-11-28T13:00:00</StartBoundary>"));
        assert!(xml.contains("<DaysOfMonth><Day>1</Day></DaysOfMonth><Months><January/>"));
        assert!(xml.contains("<December/></Months></ScheduleByMonth>"));
        // What the user may want to keep is never emptied by itself at first.
        assert!(!on.items.has(crate::cleanup::CleanupItem::RecycleBin));
        // A schedule saved before 0.4.0 reads with the cleanup off.
        let old = ScheduleFile::from_json(r#"{"excluded":["A.B"]}"#);
        assert_eq!(old.cleanup, CleanupPlan::default());
        assert!(old.is_excluded("a.b"));
    }

    #[test]
    fn a_weekly_check_goes_back_to_its_weekday() {
        let now = sat_1930();
        let monday = AutoUpdates {
            enabled: true,
            every: Every::Week,
            weekday: 0,
            minutes: 9 * 60,
            ..AutoUpdates::default()
        };
        // Last Monday at 9:00 was five days ago (Saturday 19:30 back to Monday 9:00).
        let last = last_slot(&monday, now, ROME).unwrap();
        assert_eq!(now - last, 5 * 86_400 + 10 * 3600 + 30 * 60);
        assert_eq!(next_slot(&monday, now, ROME), Some(last + 7 * 86_400));
        let saturday_late = AutoUpdates {
            weekday: 5,
            minutes: 21 * 60,
            ..monday
        };
        // Saturday 21:00 still to come today: the last one is a week ago.
        assert_eq!(
            last_slot(&saturday_late, now, ROME),
            Some(now + 90 * 60 - 7 * 86_400)
        );
        let logon = AutoUpdates {
            every: Every::Logon,
            ..monday
        };
        assert_eq!(last_slot(&logon, now, ROME), None);
        assert!(!check_due(&logon, None, now, ROME));
    }

    #[test]
    fn later_choices_and_due_jobs() {
        let now = sat_1930();
        assert_eq!(
            LaterChoice::Tonight.at(now, ROME),
            Some(now + 3 * 3600 + 30 * 60)
        );
        assert_eq!(
            LaterChoice::Night.at(now, ROME),
            Some(now + 7 * 3600 + 30 * 60)
        );
        assert_eq!(
            LaterChoice::TomorrowMorning.at(now, ROME),
            Some(now + 12 * 3600 + 30 * 60)
        );
        // At 23:30 "tonight" is past.
        assert_eq!(LaterChoice::Tonight.at(now + 4 * 3600, ROME), None);
        let job = |id, at| LaterJob {
            id,
            at,
            update: true,
            programs: Vec::new(),
            notify: true,
            notify_start: true,
            notice_before: None,
            noticed: false,
        };
        let mut file = ScheduleFile {
            later: vec![job(1, now - 10), job(2, now + 10)],
            excluded: vec!["Valve.Steam".to_string()],
            ..ScheduleFile::default()
        };
        assert_eq!(file.take_due(now).len(), 1);
        assert_eq!(file.later.len(), 1);
        assert!(file.is_excluded("valve.steam"));
        assert_eq!(ScheduleFile::from_json(&file.to_json()), file);
        assert_eq!(ScheduleFile::from_json("not json"), ScheduleFile::lost());
    }

    #[test]
    fn the_task_definition_starts_the_app_at_its_time() {
        let now = sat_1930();
        let program = r"C:\Program Files\AFLA & Co\afla-tweaks.exe";
        let daily = task_xml(
            TaskWhen::Daily { minutes: 20 * 60 },
            now,
            ROME,
            program,
            "--scheduled",
            "Controllo aggiornamenti",
        );
        assert!(daily.contains("<StartBoundary>2026-11-28T20:00:00</StartBoundary>"));
        assert!(daily.contains("<DaysInterval>1</DaysInterval>"));
        assert!(
            daily.contains(r"<Command>C:\Program Files\AFLA &amp; Co\afla-tweaks.exe</Command>")
        );
        assert!(daily.contains("<StartWhenAvailable>true</StartWhenAvailable>"));
        assert!(daily.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        // The app it starts is the user's: no time limit kills it.
        assert!(daily.contains("<ExecutionTimeLimit>PT0S</ExecutionTimeLimit>"));
        let weekly = task_xml(
            TaskWhen::Weekly {
                weekday: 6,
                minutes: 9 * 60,
            },
            now,
            ROME,
            program,
            "--scheduled",
            "",
        );
        assert!(weekly.contains("<Sunday/>"));
        let once = task_xml(
            TaskWhen::Once {
                at: now + 7 * 3600 + 30 * 60,
            },
            now,
            ROME,
            program,
            "--scheduled",
            "",
        );
        assert!(once.contains("<TimeTrigger><StartBoundary>2026-11-29T03:00:00</StartBoundary>"));
    }

    #[test]
    fn the_speed_cap_in_kilobytes() {
        assert_eq!(
            SpeedLimit { on: true, mbps: 20 }.kilobytes_per_second(),
            2500
        );
        assert_eq!(SpeedLimit { on: true, mbps: 0 }.kilobytes_per_second(), 125);
        assert_eq!(
            AutoUpdates {
                weekday: 9,
                minutes: 5000,
                ..AutoUpdates::default()
            }
            .sanitized()
            .weekday,
            6
        );
    }

    #[test]
    fn typed_times_and_dates_are_read() {
        assert_eq!(parse_clock("17:30"), Some(17 * 60 + 30));
        assert_eq!(parse_clock(" 9.05 "), Some(9 * 60 + 5));
        assert_eq!(parse_clock("1730"), Some(17 * 60 + 30));
        assert_eq!(parse_clock("930"), Some(9 * 60 + 30));
        assert_eq!(parse_clock("9"), Some(9 * 60));
        assert_eq!(parse_clock("0:00"), Some(0));
        for wrong in ["24:00", "12:60", "", "abc", "12345", "1:2:3", "-1"] {
            assert_eq!(parse_clock(wrong), None, "{wrong}");
        }
        let today = (2026, 11, 29);
        assert_eq!(parse_date("30/11/2026", today), Some((2026, 11, 30)));
        assert_eq!(parse_date("1-12-26", today), Some((2026, 12, 1)));
        assert_eq!(parse_date("05.12", today), Some((2026, 12, 5)));
        assert_eq!(parse_date("29/02/2028", today), Some((2028, 2, 29)));
        for wrong in [
            "31/02/2027",
            "29/02/2027",
            "0/1",
            "1/13",
            "",
            "domani",
            "1/2/3/4",
        ] {
            assert_eq!(parse_date(wrong, today), None, "{wrong}");
        }
        for days in [-1000, 0, 20_785, 30_000] {
            let (year, month, day) = civil(days);
            assert_eq!(days_from_civil(year, month, day), days);
        }
    }

    #[test]
    fn at_app_start_goes_by_openings_not_the_clock() {
        let auto = AutoUpdates {
            enabled: true,
            every: Every::AppStart,
            ..AutoUpdates::default()
        };
        assert_eq!(last_slot(&auto, sat_1930(), ROME), None);
        assert!(!check_due(&auto, None, sat_1930(), ROME));
        assert_eq!(AutoUpdates::default().action, AutoAction::Update);
    }

    #[test]
    fn automatic_updates_tell_before_they_start() {
        let now = sat_1930();
        let auto = AutoUpdates {
            enabled: true,
            every: Every::Day,
            minutes: 20 * 60,
            notice_before: Some(45),
            ..AutoUpdates::default()
        };
        // At 19:30 the update is at 20:00, its notice at 19:15.
        let (slot, notice) = auto.notice(now, ROME).unwrap();
        assert_eq!(slot, now + 30 * 60);
        assert_eq!(notice, now - 15 * 60);
        assert_eq!(auto.notice_time(), Some((0, 19 * 60 + 15)));
        // Only notify: nothing to tell before.
        let notify_only = AutoUpdates {
            action: AutoAction::Notify,
            ..auto
        };
        assert_eq!(notify_only.notice(now, ROME), None);
        // Sunday at 0:30, 2 hours before: Saturday at 22:30.
        let weekly = AutoUpdates {
            every: Every::Week,
            weekday: 6,
            minutes: 30,
            notice_before: Some(120),
            ..auto
        };
        assert_eq!(weekly.notice_time(), Some((5, 22 * 60 + 30)));
        // Files from before keep working, with the start notice on.
        let old: AutoUpdates = serde_json::from_str(r#"{"enabled": true}"#).unwrap();
        assert!(old.notify_start && old.notice_before.is_none());
    }

    #[test]
    fn the_notice_before_comes_once() {
        let now = sat_1930();
        let job = LaterJob {
            id: 1,
            at: now + 3600,
            update: false,
            programs: Vec::new(),
            notify: true,
            notify_start: true,
            notice_before: Some(30),
            noticed: false,
        };
        let mut file = ScheduleFile {
            later: vec![job],
            ..ScheduleFile::default()
        };
        assert!(file.take_notices(now).is_empty(), "an hour before: not yet");
        assert_eq!(file.take_notices(now + 1800).len(), 1, "30 minutes before");
        assert!(file.take_notices(now + 1900).is_empty(), "only once");
        // Files made before these notices start them as before.
        let old: LaterJob = serde_json::from_str(
            r#"{"id": 2, "at": 5, "update": true, "programs": [], "notify": false}"#,
        )
        .unwrap();
        assert!(old.notify_start && old.notice_before.is_none() && !old.noticed);
    }
}
