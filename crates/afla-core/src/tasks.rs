//! The Scheduled tasks page: what Windows says of each task, and how the page
//! filters and sorts them. No OS calls here (they live in
//! `afla_system::tasks`).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

pub use crate::services::OwnerFilter;

/// What makes a task start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerKind {
    Event,
    Once,
    Daily,
    Weekly,
    Monthly,
    Idle,
    Registration,
    Boot,
    Logon,
    Session,
    Other,
}

impl TriggerKind {
    /// From Windows' `TASK_TRIGGER_TYPE2`.
    pub fn from_number(number: i32) -> Self {
        match number {
            0 => Self::Event,
            1 => Self::Once,
            2 => Self::Daily,
            3 => Self::Weekly,
            4 | 5 => Self::Monthly,
            6 => Self::Idle,
            7 => Self::Registration,
            8 => Self::Boot,
            9 => Self::Logon,
            11 => Self::Session,
            _ => Self::Other,
        }
    }

    /// Starts at an hour, not when something happens.
    pub fn timed(self) -> bool {
        matches!(
            self,
            Self::Once | Self::Daily | Self::Weekly | Self::Monthly
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    pub kind: TriggerKind,
    /// "2026-12-22T10:30:00", the first time it can start; may be empty.
    pub start: String,
    /// Seconds between one repetition and the next.
    pub every: Option<u64>,
    pub enabled: bool,
}

impl Trigger {
    /// The hour it starts at ("10:30"), for those with one.
    pub fn hour(&self) -> Option<&str> {
        self.kind
            .timed()
            .then(|| self.start.split_once('T')?.1.get(..5))
            .flatten()
    }
}

/// Seconds of an interval as Task Scheduler writes it: "PT1H30M", "P1D".
pub fn interval(text: &str) -> Option<u64> {
    let (mut total, mut number, mut time) = (0, 0u64, false);
    for c in text.strip_prefix('P')?.chars() {
        let unit = match c {
            '0'..='9' => {
                number = number
                    .checked_mul(10)?
                    .checked_add(u64::from(c.to_digit(10)?))?;
                continue;
            }
            'T' => {
                time = true;
                continue;
            }
            'D' => 86_400,
            'H' => 3_600,
            'M' if time => 60,
            'S' => 1,
            _ => return None,
        };
        total += number.checked_mul(unit)?;
        number = 0;
    }
    (total > 0).then_some(total)
}

/// A task as Windows describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    /// Folder and name ("\Microsoft\Windows\Defrag\ScheduledDefrag"): what the
    /// resident is told.
    pub path: String,
    pub name: String,
    pub description: String,
    pub author: String,
    pub enabled: bool,
    pub running: bool,
    pub hidden: bool,
    /// In seconds since 1970 of the local clock.
    pub last_run: Option<i64>,
    pub next_run: Option<i64>,
    /// How its last run ended, Windows' number.
    pub last_result: u32,
    /// Windows' own words for a result that is an error.
    pub last_error: String,
    pub triggers: Vec<Trigger>,
    /// The programs it starts, with their arguments.
    pub actions: Vec<String>,
    pub account: String,
    /// Runs with the administrator's rights.
    pub elevated: bool,
}

/// How the last run went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LastResult {
    Done,
    Running,
    Never,
    /// Stopped by the user or by a time limit.
    Stopped,
    Error,
}

impl Task {
    /// Part of Windows; the others come from programs.
    pub fn windows(&self) -> bool {
        self.path.to_lowercase().starts_with(r"\microsoft\windows\")
    }

    pub fn result(&self) -> LastResult {
        match self.last_result {
            // SCHED_S_TASK_HAS_NOT_RUN
            _ if self.last_run.is_none() => LastResult::Never,
            0x0004_1303 => LastResult::Never,
            0 => LastResult::Done,
            0x0004_1301 => LastResult::Running,
            0x0004_1306 => LastResult::Stopped,
            // Ready, or no more runs ahead: not errors.
            0x0004_1300 | 0x0004_1302 | 0x0004_1304 | 0x0004_1305 => LastResult::Done,
            _ => LastResult::Error,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskFilter {
    #[default]
    All,
    On,
    Off,
    Running,
    /// Its last run ended with an error.
    Failed,
    /// Those AFLA TWEAKS turned on or off.
    Changed,
}

impl TaskFilter {
    pub fn takes(self, task: &Task, originals: &TaskOriginals) -> bool {
        match self {
            Self::All => true,
            Self::On => task.enabled,
            Self::Off => !task.enabled,
            Self::Running => task.running,
            Self::Failed => task.result() == LastResult::Error,
            Self::Changed => originals.contains_key(&task.path),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskSort {
    #[default]
    Name,
    State,
    LastRun,
    NextRun,
}

/// The page's choices, kept with the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TasksView {
    pub owner: OwnerFilter,
    pub filter: TaskFilter,
    pub sort: TaskSort,
    pub reversed: bool,
}

/// Whether each task the app changed was on before, by path.
pub type TaskOriginals = BTreeMap<String, bool>;

/// The positions in `list` that the page shows, in order.
pub fn visible(
    list: &[Task],
    view: TasksView,
    search: &str,
    originals: &TaskOriginals,
) -> Vec<usize> {
    let search = search.trim().to_lowercase();
    let mut shown: Vec<usize> = (0..list.len())
        .filter(|at| {
            let task = &list[*at];
            (match view.owner {
                OwnerFilter::All => true,
                OwnerFilter::Windows => task.windows(),
                OwnerFilter::Others => !task.windows(),
            }) && view.filter.takes(task, originals)
                && (search.is_empty()
                    || [&task.path, &task.description, &task.author]
                        .into_iter()
                        .chain(&task.actions)
                        .any(|text| text.to_lowercase().contains(&search)))
        })
        .collect();
    shown.sort_by_cached_key(|at| {
        let task = &list[*at];
        // The most recent run and the nearest one first, those without last.
        let first = match view.sort {
            TaskSort::Name => 0,
            TaskSort::State => match (task.running, task.enabled) {
                (true, _) => 0,
                (false, true) => 1,
                (false, false) => 2,
            },
            TaskSort::LastRun => task.last_run.map_or(i64::MAX, |run| -run),
            TaskSort::NextRun => task.next_run.unwrap_or(i64::MAX),
        };
        (first, task.name.to_lowercase())
    });
    if view.reversed {
        shown.reverse();
    }
    shown
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(path: &str, enabled: bool, last_run: Option<i64>, last_result: u32) -> Task {
        Task {
            path: path.into(),
            name: path.rsplit('\\').next().unwrap_or_default().into(),
            description: String::new(),
            author: String::new(),
            enabled,
            running: false,
            hidden: false,
            last_run,
            next_run: None,
            last_result,
            last_error: String::new(),
            triggers: Vec::new(),
            actions: vec![r"C:\Tools\sync.exe /quiet".into()],
            account: String::new(),
            elevated: false,
        }
    }

    #[test]
    fn intervals_are_read_in_seconds() {
        assert_eq!(interval("PT1H30M"), Some(5_400));
        assert_eq!(interval("P1DT2H"), Some(93_600));
        assert_eq!(interval("PT15M"), Some(900));
        assert_eq!(interval(""), None);
        assert_eq!(interval("PT"), None);
        assert_eq!(interval("P99999999999999999999D"), None);
    }

    #[test]
    fn a_timed_trigger_has_its_hour_and_the_others_dont() {
        let trigger = |kind, start: &str| Trigger {
            kind,
            start: start.into(),
            every: None,
            enabled: true,
        };
        let daily = trigger(TriggerKind::Daily, "2026-12-22T10:30:00+01:00");
        assert_eq!(daily.hour(), Some("10:30"));
        assert_eq!(trigger(TriggerKind::Daily, "").hour(), None);
        assert_eq!(
            trigger(TriggerKind::Logon, "2026-12-22T10:30:00").hour(),
            None
        );
    }

    #[test]
    fn results_are_told_apart() {
        assert_eq!(task(r"\a", true, None, 0).result(), LastResult::Never);
        assert_eq!(task(r"\a", true, Some(1), 0).result(), LastResult::Done);
        let missing = task(r"\a", true, Some(1), 0x8007_0002);
        assert_eq!(missing.result(), LastResult::Error);
        let stopped = task(r"\a", true, Some(1), 0x0004_1306);
        assert_eq!(stopped.result(), LastResult::Stopped);
    }

    #[test]
    fn the_page_filters_searches_and_sorts() {
        let list = [
            task(r"\Zeta", true, Some(50), 0),
            task(r"\Microsoft\Windows\Defrag\Alfa", false, Some(90), 0),
            task(r"\Beta", true, None, 0),
        ];
        let originals = TaskOriginals::from([(r"\Beta".to_string(), false)]);
        let mut view = TasksView::default();
        assert_eq!(visible(&list, view, "", &originals), [1, 2, 0]);
        view.sort = TaskSort::LastRun;
        assert_eq!(visible(&list, view, "", &originals), [1, 0, 2]);
        view.owner = OwnerFilter::Others;
        assert_eq!(visible(&list, view, "", &originals), [0, 2]);
        view.filter = TaskFilter::Changed;
        assert_eq!(visible(&list, view, "", &originals), [2]);
        view = TasksView::default();
        assert_eq!(visible(&list, view, "defrag", &originals), [1]);
        assert_eq!(visible(&list, view, "SYNC.exe", &originals).len(), 3);
    }
}
