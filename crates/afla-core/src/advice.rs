//! The home page's advice: from what was read of the PC, what is worth doing,
//! the most important first. Nothing here changes the PC, and what could not
//! be read is said, never taken as good.

use std::collections::BTreeSet;

use crate::events::{Kind as Failure, Record};
use crate::{DiskReading, MemoryReading, ProcessInfo};

/// How many the home page shows at once.
pub const SHOWN: usize = 3;
/// Programs starting with Windows from which they are too many.
pub const STARTUP_MANY: usize = 10;
/// Free share of an SSD below which it works slower and wears sooner.
pub const SSD_FREE_PERCENT: f32 = 25.;
/// Degrees from which the processor and the graphics card are too hot.
pub const HOT_PROCESSOR: f64 = 90.;
pub const HOT_CARD: f64 = 87.;
/// Whole days without a restart from which one is worth it.
pub const DAYS_ON: u64 = 1;
/// Age of a graphics driver from which it is old, when there is a newer one.
pub const DRIVER_OLD_DAYS: i64 = 180;
/// Days looked at for repeated failures, and how many are "repeated".
pub const FAILURE_DAYS: i64 = 7;
pub const PROGRAM_FAILURES: usize = 3;
pub const WINDOWS_FAILURES: usize = 2;

/// What is checked, the most important first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Topic {
    Disks,
    Refresh,
    Startup,
    PowerSaving,
    SsdSpace,
    MemoryApp,
    HotProcessor,
    Motherboard,
    OneModule,
    SlowCable,
    MechanicalWindows,
    Restart,
    HotCard,
    OldDriver,
    Tweaks,
    Failures,
    GHelper,
}

/// One reading.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Seen<T> {
    /// Still being read.
    #[default]
    Waiting,
    /// The PC did not say.
    Unread,
    /// Something the user has not turned on or allowed.
    NotChecked,
    Is(T),
}

impl<T> Seen<T> {
    pub fn read(found: Option<T>) -> Self {
        found.map_or(Self::Unread, Self::Is)
    }
}

/// A drive as its own electronics judge it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DriveHealth {
    pub name: String,
    /// `None`: it does not say.
    pub healthy: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub name: String,
    pub hz: u32,
    pub max_hz: u32,
    /// Plugged into the motherboard of a desktop PC that has a graphics card.
    pub on_motherboard: bool,
}

/// What was read of the PC.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub health: Seen<Vec<DriveHealth>>,
    pub screens: Seen<Vec<Screen>>,
    /// Programs that start with Windows.
    pub startup: Seen<usize>,
    /// Power saving on, with the PC plugged in.
    pub saving: Seen<bool>,
    pub drives: Seen<Vec<DiskReading>>,
    /// The program that uses half of an almost full memory.
    pub memory_app: Seen<Option<(String, u64)>>,
    /// Degrees it stayed over for some minutes.
    pub hot_processor: Seen<Option<f64>>,
    pub hot_card: Seen<Option<f64>>,
    /// One memory module alone, with a slot free.
    pub one_module: Seen<bool>,
    /// The connection whose cable goes at 100 Mbps.
    pub slow_cable: Seen<Option<String>>,
    /// Whether Windows waits for a restart, and for how many days it is on.
    pub restart: Seen<(bool, u64)>,
    /// The card with an old driver, and the version there is.
    pub old_driver: Seen<Option<(String, String)>>,
    /// Tweaks the app turned on and Windows turned off.
    pub undone: Seen<usize>,
    pub failures: Seen<Option<Failures>>,
    /// On an ASUS laptop, whether G-Helper is there; none on the others. A
    /// suggestion and not a check: what can't be read is not said.
    pub g_helper: Option<bool>,
}

/// Repeated failures of the last days: of one program, or of Windows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failures {
    pub program: Option<String>,
    pub count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Advice {
    Disk { name: String },
    Refresh { screen: Screen },
    Startup { count: usize },
    PowerSaving,
    SsdSpace { drive: String, free: u64 },
    MemoryApp { name: String, bytes: u64 },
    HotProcessor { degrees: f64 },
    Motherboard { screen: String },
    OneModule,
    SlowCable { name: String },
    MechanicalWindows,
    Restart { waiting: bool, days: u64 },
    HotCard { degrees: f64 },
    OldDriver { card: String, version: String },
    Tweaks { count: usize },
    Failures(Failures),
    GHelper,
}

impl Advice {
    pub fn topic(&self) -> Topic {
        match self {
            Self::Disk { .. } => Topic::Disks,
            Self::Refresh { .. } => Topic::Refresh,
            Self::Startup { .. } => Topic::Startup,
            Self::PowerSaving => Topic::PowerSaving,
            Self::SsdSpace { .. } => Topic::SsdSpace,
            Self::MemoryApp { .. } => Topic::MemoryApp,
            Self::HotProcessor { .. } => Topic::HotProcessor,
            Self::Motherboard { .. } => Topic::Motherboard,
            Self::OneModule => Topic::OneModule,
            Self::SlowCable { .. } => Topic::SlowCable,
            Self::MechanicalWindows => Topic::MechanicalWindows,
            Self::Restart { .. } => Topic::Restart,
            Self::HotCard { .. } => Topic::HotCard,
            Self::OldDriver { .. } => Topic::OldDriver,
            Self::Tweaks { .. } => Topic::Tweaks,
            Self::Failures(_) => Topic::Failures,
            Self::GHelper => Topic::GHelper,
        }
    }

    /// What "Ignore" remembers: the advice and what it is about, so another
    /// disk with problems is still said.
    pub fn key(&self) -> String {
        let name = match self.topic() {
            Topic::Disks => "disk",
            Topic::Refresh => "refresh",
            Topic::Startup => "startup",
            Topic::PowerSaving => "power",
            Topic::SsdSpace => "space",
            Topic::MemoryApp => "memory",
            Topic::HotProcessor => "hot-processor",
            Topic::Motherboard => "motherboard",
            Topic::OneModule => "module",
            Topic::SlowCable => "cable",
            Topic::MechanicalWindows => "mechanical",
            Topic::Restart => "restart",
            Topic::HotCard => "hot-card",
            Topic::OldDriver => "driver",
            Topic::Tweaks => "tweaks",
            Topic::Failures => "failures",
            Topic::GHelper => "g-helper",
        };
        let about = match self {
            Self::Disk { name } | Self::MemoryApp { name, .. } | Self::SlowCable { name } => name,
            Self::Refresh { screen } => &screen.name,
            Self::SsdSpace { drive, .. } => drive,
            Self::Motherboard { screen } => screen,
            // A later version is said again.
            Self::OldDriver { version, .. } => version,
            Self::Failures(Failures {
                program: Some(program),
                ..
            }) => program,
            _ => return name.to_string(),
        };
        format!("{name}/{about}")
    }
}

/// What the home page says.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Review {
    /// The most important first, without the ignored ones.
    pub advice: Vec<Advice>,
    /// How many are hidden by "Ignore".
    pub ignored: usize,
    pub unread: Vec<Topic>,
    pub not_checked: Vec<Topic>,
    /// Something is still being read.
    pub waiting: bool,
}

impl Review {
    /// Everything was read, and there is nothing to say.
    pub fn all_well(&self) -> bool {
        self.advice.is_empty() && self.ignored == 0 && self.unread.is_empty() && !self.waiting
    }
}

pub fn review(facts: &Facts, ignored: &BTreeSet<String>) -> Review {
    let mut out = Review::default();
    let mut all: Vec<Advice> = Vec::new();

    /// Its value, or the topic among those missing.
    fn value<'a, T>(seen: &'a Seen<T>, topic: Topic, out: &mut Review) -> Option<&'a T> {
        match seen {
            Seen::Is(value) => return Some(value),
            Seen::Waiting => out.waiting = true,
            Seen::Unread => out.unread.push(topic),
            Seen::NotChecked => out.not_checked.push(topic),
        }
        None
    }

    if let Some(drives) = value(&facts.health, Topic::Disks, &mut out) {
        let bad = drives.iter().filter(|drive| drive.healthy == Some(false));
        all.extend(bad.map(|drive| Advice::Disk {
            name: drive.name.clone(),
        }));
        if drives.is_empty() || drives.iter().any(|drive| drive.healthy.is_none()) {
            out.unread.push(Topic::Disks);
        }
    }
    if let Some(screens) = value(&facts.screens, Topic::Refresh, &mut out) {
        for screen in screens {
            if screen.hz < screen.max_hz {
                all.push(Advice::Refresh {
                    screen: screen.clone(),
                });
            }
            if screen.on_motherboard {
                all.push(Advice::Motherboard {
                    screen: screen.name.clone(),
                });
            }
        }
    }
    if let Some(&count) = value(&facts.startup, Topic::Startup, &mut out)
        && count >= STARTUP_MANY
    {
        all.push(Advice::Startup { count });
    }
    if value(&facts.saving, Topic::PowerSaving, &mut out) == Some(&true) {
        all.push(Advice::PowerSaving);
    }
    if let Some(drives) = value(&facts.drives, Topic::SsdSpace, &mut out) {
        for drive in drives.iter().filter(|drive| low_ssd(drive)) {
            all.push(Advice::SsdSpace {
                drive: letter(drive),
                free: drive.available_bytes,
            });
        }
        let windows = drives.iter().find(|drive| letter(drive) == "C:");
        match windows.and_then(|drive| drive.is_ssd) {
            Some(false) => all.push(Advice::MechanicalWindows),
            Some(true) => {}
            None => out.unread.push(Topic::MechanicalWindows),
        }
    }
    if let Some(Some((name, bytes))) = value(&facts.memory_app, Topic::MemoryApp, &mut out) {
        all.push(Advice::MemoryApp {
            name: name.clone(),
            bytes: *bytes,
        });
    }
    if let Some(&Some(degrees)) = value(&facts.hot_processor, Topic::HotProcessor, &mut out) {
        all.push(Advice::HotProcessor { degrees });
    }
    if value(&facts.one_module, Topic::OneModule, &mut out) == Some(&true) {
        all.push(Advice::OneModule);
    }
    if let Some(Some(name)) = value(&facts.slow_cable, Topic::SlowCable, &mut out) {
        all.push(Advice::SlowCable { name: name.clone() });
    }
    if let Some(&(waiting, days)) = value(&facts.restart, Topic::Restart, &mut out)
        && (waiting || days >= DAYS_ON)
    {
        all.push(Advice::Restart { waiting, days });
    }
    if let Some(&Some(degrees)) = value(&facts.hot_card, Topic::HotCard, &mut out) {
        all.push(Advice::HotCard { degrees });
    }
    if let Some(Some((card, version))) = value(&facts.old_driver, Topic::OldDriver, &mut out) {
        all.push(Advice::OldDriver {
            card: card.clone(),
            version: version.clone(),
        });
    }
    if let Some(&count) = value(&facts.undone, Topic::Tweaks, &mut out)
        && count > 0
    {
        all.push(Advice::Tweaks { count });
    }
    if let Some(Some(failures)) = value(&facts.failures, Topic::Failures, &mut out) {
        all.push(Advice::Failures(failures.clone()));
    }
    if facts.g_helper == Some(false) {
        all.push(Advice::GHelper);
    }

    // A PC that is only left on comes after what is really wrong.
    let only_on = |advice: &Advice| matches!(advice, Advice::Restart { waiting: false, .. });
    all.sort_by_key(|advice| (only_on(advice), advice.topic()));
    let found = all.len();
    all.retain(|advice| !ignored.contains(&advice.key()));
    out.ignored = found - all.len();
    out.advice = all;
    out
}

/// "C:", from a mount point.
fn letter(drive: &DiskReading) -> String {
    drive.mount.trim_end_matches('\\').to_uppercase()
}

/// An SSD of the PC with little free space.
pub fn low_ssd(drive: &DiskReading) -> bool {
    drive.is_ssd == Some(true)
        && !drive.removable
        && drive.total_bytes > 0
        && 100. - drive.used_percent() < SSD_FREE_PERCENT
}

/// The program that uses half of the memory, when it is almost full.
pub fn memory_app(memory: MemoryReading, processes: &[ProcessInfo]) -> Option<(String, u64)> {
    if memory.used_percent() < crate::health::MEMORY_FULL_PERCENT {
        return None;
    }
    crate::group_by_app(processes)
        .into_iter()
        .max_by_key(|group| group.memory_bytes)
        .filter(|group| group.memory_bytes >= memory.total_bytes / 2)
        .map(|group| (group.name, group.memory_bytes))
}

/// The failures that keep coming back in the last days; those of Windows
/// first. `now`: seconds since 1970, UTC.
pub fn failures(records: &[Record], now: i64) -> Option<Failures> {
    let since = now - FAILURE_DAYS * 86_400;
    let windows = records
        .iter()
        .filter(|record| record.kind == Failure::WindowsFailure && record.time >= since)
        .count();
    if windows >= WINDOWS_FAILURES {
        return Some(Failures {
            program: None,
            count: windows,
        });
    }
    let (program, count) = crate::events::worst(records, since).into_iter().next()?;
    (count >= PROGRAM_FAILURES).then_some(Failures {
        program: Some(program),
        count,
    })
}

/// Something too hot counts only when it stays so for some readings in a row.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heat {
    in_a_row: u32,
    /// When it last stayed too hot, in minutes, and its highest degrees.
    last: Option<(u64, f64)>,
    top: f64,
}

impl Heat {
    /// Readings in a row, one a minute.
    const LASTS: u32 = 4;
    /// Minutes it is still said after it cooled down: after a game too.
    const SAID_FOR: u64 = 60;

    /// A reading of this minute; none: it could not be read.
    pub fn push(&mut self, minute: u64, degrees: Option<f64>, limit: f64) {
        match degrees.filter(|degrees| *degrees >= limit) {
            Some(degrees) => {
                self.top = if self.in_a_row == 0 {
                    degrees
                } else {
                    self.top.max(degrees)
                };
                self.in_a_row += 1;
                if self.in_a_row >= Self::LASTS {
                    self.last = Some((minute, self.top));
                }
            }
            None => self.in_a_row = 0,
        }
    }

    /// The same, telling the degrees only when they have just become too
    /// many: the moment to warn, once.
    pub fn warns(&mut self, minute: u64, degrees: Option<f64>, limit: f64) -> Option<f64> {
        let known = self.said(minute).is_some();
        self.push(minute, degrees, limit);
        self.said(minute).filter(|_| !known)
    }

    pub fn said(&self, minute: u64) -> Option<f64> {
        let (when, top) = self.last?;
        (minute.saturating_sub(when) <= Self::SAID_FOR).then_some(top)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1 << 30;

    fn drive(mount: &str, ssd: Option<bool>, free_percent: u64) -> DiskReading {
        DiskReading {
            mount: mount.into(),
            total_bytes: 100 * GB,
            available_bytes: free_percent * GB,
            is_ssd: ssd,
            ..Default::default()
        }
    }

    /// A PC with nothing to say.
    fn calm() -> Facts {
        Facts {
            health: Seen::Is(vec![DriveHealth {
                name: "SSD".into(),
                healthy: Some(true),
            }]),
            screens: Seen::Is(vec![screen("LG", 144, 144)]),
            startup: Seen::Is(4),
            saving: Seen::Is(false),
            drives: Seen::Is(vec![drive("C:\\", Some(true), 60)]),
            memory_app: Seen::Is(None),
            hot_processor: Seen::Is(None),
            hot_card: Seen::Is(None),
            one_module: Seen::Is(false),
            slow_cable: Seen::Is(None),
            restart: Seen::Is((false, 0)),
            old_driver: Seen::Is(None),
            undone: Seen::Is(0),
            failures: Seen::Is(None),
            g_helper: Some(true),
        }
    }

    fn screen(name: &str, hz: u32, max_hz: u32) -> Screen {
        Screen {
            name: name.into(),
            hz,
            max_hz,
            on_motherboard: false,
        }
    }

    fn topics(facts: &Facts) -> Vec<Topic> {
        review(facts, &BTreeSet::new())
            .advice
            .iter()
            .map(Advice::topic)
            .collect()
    }

    #[test]
    fn a_calm_pc_is_all_well() {
        assert!(review(&calm(), &BTreeSet::new()).all_well());
    }

    #[test]
    fn what_is_missing_is_never_all_well() {
        for facts in [
            Facts {
                health: Seen::Unread,
                ..calm()
            },
            Facts {
                health: Seen::Is(vec![DriveHealth {
                    name: "SSD".into(),
                    healthy: None,
                }]),
                ..calm()
            },
            Facts {
                health: Seen::Is(Vec::new()),
                ..calm()
            },
        ] {
            let said = review(&facts, &BTreeSet::new());
            assert_eq!(said.unread, [Topic::Disks]);
            assert!(said.advice.is_empty() && !said.all_well());
        }
        let waiting = Facts {
            failures: Seen::Waiting,
            ..calm()
        };
        assert!(!review(&waiting, &BTreeSet::new()).all_well());
        let unknown_drive = Facts {
            drives: Seen::Is(vec![drive("C:\\", None, 60)]),
            ..calm()
        };
        let said = review(&unknown_drive, &BTreeSet::new());
        assert_eq!(said.unread, [Topic::MechanicalWindows]);
        // What the user left off is named, and all the rest is well.
        let base = Facts {
            hot_processor: Seen::NotChecked,
            ..calm()
        };
        let said = review(&base, &BTreeSet::new());
        assert!(said.all_well());
        assert_eq!(said.not_checked, [Topic::HotProcessor]);
    }

    #[test]
    fn every_advice_comes_out_in_order() {
        let mut both = screen("LG", 60, 144);
        both.on_motherboard = true;
        let facts = Facts {
            health: Seen::Is(vec![DriveHealth {
                name: "Old".into(),
                healthy: Some(false),
            }]),
            screens: Seen::Is(vec![both]),
            startup: Seen::Is(STARTUP_MANY),
            saving: Seen::Is(true),
            drives: Seen::Is(vec![
                drive("C:\\", Some(false), 60),
                drive("D:\\", Some(true), 24),
                drive("E:\\", Some(true), 25),
            ]),
            memory_app: Seen::Is(Some(("chrome.exe".into(), 9 * GB))),
            hot_processor: Seen::Is(Some(95.)),
            hot_card: Seen::Is(Some(90.)),
            one_module: Seen::Is(true),
            slow_cable: Seen::Is(Some("Ethernet".into())),
            restart: Seen::Is((false, DAYS_ON)),
            old_driver: Seen::Is(Some(("RTX".into(), "2.0".into()))),
            undone: Seen::Is(2),
            failures: Seen::Is(Some(Failures {
                program: None,
                count: 2,
            })),
            g_helper: Some(false),
        };
        let found = topics(&facts);
        assert_eq!(found.len(), 17);
        // Only left on: the last one. With an update that waits, in its place.
        let (last, others) = found.split_last().unwrap();
        assert_eq!(*last, Topic::Restart);
        assert!(others.windows(2).all(|pair| pair[0] < pair[1]));
        assert_eq!(found[0], Topic::Disks);
        let waits = topics(&Facts {
            restart: Seen::Is((true, 0)),
            ..facts
        });
        assert!(waits.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn g_helper_is_suggested_only_where_it_works_and_is_missing() {
        let with = |g_helper| Facts { g_helper, ..calm() };
        assert_eq!(topics(&with(Some(false))), [Topic::GHelper]);
        assert!(topics(&with(Some(true))).is_empty());
        let other = review(&with(None), &BTreeSet::new());
        assert!(other.all_well());
    }

    #[test]
    fn ignoring_one_disk_leaves_the_other() {
        let bad = |name: &str| DriveHealth {
            name: name.into(),
            healthy: Some(false),
        };
        let facts = Facts {
            health: Seen::Is(vec![bad("One"), bad("Two")]),
            ..calm()
        };
        let mut ignored = BTreeSet::from(["disk/One".to_string()]);
        let said = review(&facts, &ignored);
        assert_eq!(said.advice, [Advice::Disk { name: "Two".into() }]);
        assert_eq!(said.ignored, 1);
        // Nothing left to show is not the same as all well.
        ignored.insert("disk/Two".into());
        let said = review(&facts, &ignored);
        assert!(said.advice.is_empty() && !said.all_well());
    }

    #[test]
    fn a_program_counts_only_with_the_memory_almost_full() {
        let process = |name: &str, bytes| ProcessInfo {
            pid: 1,
            name: name.into(),
            cpu_percent: 0.,
            memory_bytes: bytes,
            exe_path: None,
            gpu_percent: None,
            priority: None,
            publisher: None,
            kind: crate::processes::ProcessKind::App,
        };
        let running = [process("chrome.exe", 30), process("chrome.exe", 25)];
        let memory = |used_bytes| MemoryReading {
            used_bytes,
            total_bytes: 100,
        };
        assert_eq!(memory_app(memory(80), &running), None);
        let found = memory_app(memory(95), &running);
        assert_eq!(found, Some(("chrome.exe".into(), 55)));
        assert_eq!(memory_app(memory(95), &running[..1]), None);
    }

    #[test]
    fn only_failures_that_come_back_count() {
        let now = 100 * 86_400;
        let record = |kind, days: i64| Record {
            time: now - days * 86_400,
            kind,
            source: String::new(),
            id: 0,
            product: "game.exe".into(),
            message: String::new(),
        };
        let app = |days| record(Failure::AppFailure, days);
        assert_eq!(failures(&[app(1), app(2)], now), None);
        assert_eq!(failures(&[app(1), app(2), app(9)], now), None);
        let found = failures(&[app(1), app(2), app(3)], now).unwrap();
        assert_eq!(
            (found.program.as_deref(), found.count),
            (Some("game.exe"), 3)
        );
        let windows = |days| record(Failure::WindowsFailure, days);
        let both = [app(1), app(2), app(3), windows(1), windows(2)];
        let found = failures(&both, now).unwrap();
        assert_eq!((found.program, found.count), (None, 2));
    }

    #[test]
    fn heat_counts_when_it_lasts_and_is_forgotten_later() {
        let mut heat = Heat::default();
        for minute in 0..3 {
            heat.push(minute, Some(95.), 90.);
        }
        heat.push(3, Some(70.), 90.);
        assert_eq!(heat.said(3), None);
        for (minute, degrees) in (4..8).zip([91., 97., 93., 92.]) {
            heat.push(minute, Some(degrees), 90.);
        }
        assert_eq!(heat.said(7), Some(97.));
        heat.push(8, None, 90.);
        assert_eq!(heat.said(60), Some(97.));
        assert_eq!(heat.said(68), None);
    }

    #[test]
    fn heat_warns_once() {
        let mut heat = Heat::default();
        let warned: Vec<u64> = (0..30)
            .filter(|minute| heat.warns(*minute, Some(95.), 90.).is_some())
            .collect();
        assert_eq!(warned.len(), 1);
        for minute in 30..120 {
            assert_eq!(heat.warns(minute, Some(60.), 90.), None);
        }
        assert!((120..140).any(|minute| heat.warns(minute, Some(95.), 90.).is_some()));
    }
}
