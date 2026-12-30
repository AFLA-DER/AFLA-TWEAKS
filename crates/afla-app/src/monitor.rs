//! Keeps the latest system reading and program icons.
//!
//! Sampling runs on its own thread (some Windows sources, like the GPU
//! counters, must stay on the thread that opened them) and sends readings here.
//! Only Processes and Live monitor need them, each its own: on the other pages
//! there is a tick every few seconds and nothing is read, and with the window
//! minimized not even that. A measurement of Live monitor goes on everywhere.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::thread::Thread;
use std::time::{Duration, Instant};

use afla_core::SystemSnapshot;
use afla_core::core_temps::CoreTemps;
use afla_core::monitor::{
    Measurement, Part, Parts, Quantity, Reading as SensorReading, Recent, Sensor,
};
use afla_core::settings::UiMode;
use afla_system::Sampler;
use afla_system::exe_info::read_exe_info;
use afla_system::sensors::Sensors;
use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit::{Context, Image, ImageFormat};

use crate::app_measure::Follow;
use crate::settings_store::settings;

/// Program files read per batch, so the first batch arrives quickly.
const EXE_BATCH: usize = 40;
/// The least time between two readings of the cores, and after a failed one.
const CORES_EVERY: Duration = Duration::from_millis(900);
const CORES_AGAIN: Duration = Duration::from_secs(10);
/// How often the pages that show something of Windows look at it again.
const TICK: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
pub struct ExeEntry {
    pub icon: Option<Arc<Image>>,
    pub description: Option<String>,
    /// Who made the program ("CompanyName" in its file).
    pub company: Option<String>,
}

pub type ExeCache = Arc<HashMap<PathBuf, ExeEntry>>;

/// What the window needs read, in `Monitor::watch`: the Processes page.
pub const PROCESSES: u8 = 1;
/// The Live monitor page.
pub const SENSORS: u8 = 2;
/// A measurement under way, on any page and with the window minimized.
pub const MEASURING: u8 = 4;

enum Reading {
    Snapshot(Box<SystemSnapshot>),
    /// The sensors are open: the names of the PC's parts, or none at all.
    Parts(Option<Parts>),
    /// Seconds since the thread started, and the values.
    Sensors(f64, SensorReading),
    Tick,
    Failed(String),
}

pub struct Monitor {
    pub latest: Option<SystemSnapshot>,
    /// The last notification brought processes or their icons.
    pub new_processes: bool,
    pub parts: Parts,
    pub recent: Recent,
    pub measured: Measurement,
    /// This PC gives no sensors at all.
    pub sensors_failed: bool,
    /// The last reading of the processor's cores, when they are on.
    pub cores: Option<(Instant, Result<CoreTemps, String>)>,
    asking_cores: bool,
    pub error: Option<String>,
    pub exe: ExeCache,
    pending: HashSet<PathBuf>,
    /// Read by the sampling thread before every reading.
    refresh_ms: Arc<AtomicU32>,
    /// PROCESSES, SENSORS, MEASURING.
    watched: Arc<AtomicU8>,
    thread: Thread,
    /// The page on show, as told to `watch`.
    page: Cell<u8>,
    window: Option<isize>,
    pub follow: Follow,
}

impl Monitor {
    /// `window`: the main window's handle.
    pub fn new(window: Option<isize>, cx: &mut Context<Self>) -> Self {
        let refresh_ms = Arc::new(AtomicU32::new(settings(cx).refresh_ms));
        let watched = Arc::new(AtomicU8::new(0));
        let (receiver, thread) = start_sampling_thread(window, refresh_ms.clone(), watched.clone());

        cx.spawn(async move |this, cx| {
            let mut receiver = receiver;
            while let Some(reading) = receiver.next().await {
                let updated = this.update(cx, |monitor, cx| {
                    monitor.new_processes = false;
                    match reading {
                        Reading::Parts(Some(parts)) => monitor.parts = parts,
                        Reading::Parts(None) => monitor.sensors_failed = true,
                        Reading::Sensors(now, mut values) => {
                            monitor.add_cores(&mut values, cx);
                            monitor.recent.push(now, &values);
                            let running = monitor.measuring();
                            monitor.measured.push(now, &values);
                            let time_is_up = running && !monitor.measuring();
                            let planned = monitor.follow_reading(&values, time_is_up, cx);
                            monitor.watch_again();
                            if time_is_up && !planned {
                                let text = crate::i18n::monitor::DONE_NOTICE;
                                let at = crate::i18n::at(cx);
                                crate::settings_store::set_notice(cx, text[at], true);
                                // Nobody sees that one with the window away.
                                if monitor.hidden() {
                                    use crate::i18n::app_measure::{ENDED_NOTICE, RESULTS};
                                    crate::schedule::windows_notice(
                                        cx,
                                        ENDED_NOTICE[at].into(),
                                        RESULTS[at].into(),
                                    );
                                }
                            }
                        }
                        Reading::Snapshot(snapshot) => {
                            monitor.new_processes = true;
                            monitor.push(*snapshot);
                            monitor.load_exe_info(cx);
                        }
                        Reading::Tick => {}
                        Reading::Failed(error) => monitor.error = Some(error),
                    }
                    monitor
                        .refresh_ms
                        .store(settings(cx).refresh_ms, Ordering::Relaxed);
                    crate::settings_store::check_windows_animations(cx);
                    // Nothing to draw while nobody sees it.
                    if !monitor.hidden() {
                        cx.notify();
                    }
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            latest: None,
            new_processes: false,
            parts: Parts::default(),
            recent: Recent::default(),
            measured: Measurement::default(),
            sensors_failed: false,
            cores: None,
            asking_cores: false,
            error: None,
            exe: Arc::new(HashMap::new()),
            pending: HashSet::new(),
            refresh_ms,
            watched,
            thread,
            page: Cell::new(0),
            window,
            follow: Follow::new(),
        }
    }

    /// The window is minimized: nobody sees what it reads.
    pub fn hidden(&self) -> bool {
        self.window.is_some_and(afla_system::desktop::is_minimized)
    }

    /// A measurement with a set time is going on.
    pub fn measuring(&self) -> bool {
        self.measured.limit.is_some() && !self.measured.finished()
    }

    /// What the page on show needs read; the first reading comes at once. A
    /// measurement goes on by itself.
    pub fn watch(&self, page: u8) {
        self.page.set(page);
        self.watch_again();
    }

    /// The same page, after a measurement started or ended.
    pub fn watch_again(&self) {
        let wanted = self.page.get() | if self.measuring() { MEASURING } else { 0 };
        if self.watched.swap(wanted, Ordering::Relaxed) != wanted {
            self.thread.unpark();
        }
    }

    /// Adds the cores' temperatures to a reading and asks for the next ones:
    /// the resident reads them, so they are one round late.
    fn add_cores(&mut self, values: &mut SensorReading, cx: &mut Context<Self>) {
        let s = settings(cx);
        // Development builds only: AFLA_DEV_CORES=1 makes up a reading.
        if crate::app::dev_env("AFLA_DEV_CORES").is_some() {
            let cores = (0..8)
                .map(|core| (core != 5).then_some(58.4 + f64::from(core) * 5.1))
                .collect();
            let temps = CoreTemps {
                cores,
                package: Some(94.),
                table: None,
            };
            self.cores = Some((Instant::now(), Ok(temps)));
        } else if !s.core_temps || s.mode != UiMode::Pro {
            // Turned off: what they read goes from the page at once. The
            // processor's own number came with them, not from Windows.
            let were_on = self.cores.take().is_some();
            let core = |(_, quantity): &Sensor| matches!(quantity, Quantity::CoreTemperature(_));
            if were_on || self.measured.stats.keys().any(core) {
                self.measured
                    .forget(|one| core(one) || *one == (Part::Cpu, Quantity::Temperature));
            }
            return;
        } else if !crate::resident_link::ready(cx) {
            self.cores = None;
            return;
        }
        let of_windows = |((part, quantity), _): &((Part, Quantity), f64)| {
            *part == Part::Cpu && *quantity == Quantity::Temperature
        };
        match &self.cores {
            // Windows' own number would mix with the processor's.
            None => values.retain(|value| !of_windows(value)),
            Some((when, Ok(temps))) if when.elapsed() < CORES_AGAIN => {
                if let Some(degrees) = temps.package {
                    values.retain(|value| !of_windows(value));
                    values.push(((Part::Cpu, Quantity::Temperature), degrees));
                }
                values.extend(temps.cores.iter().enumerate().filter_map(|(at, degrees)| {
                    let core = Quantity::CoreTemperature(at as u16);
                    Some(((Part::Cpu, core), (*degrees)?))
                }));
            }
            Some(_) => {}
        }
        let due = self.cores.as_ref().is_none_or(|(when, last)| {
            when.elapsed()
                >= if last.is_ok() {
                    CORES_EVERY
                } else {
                    CORES_AGAIN
                }
        });
        if self.asking_cores || !due {
            return;
        }
        self.asking_cores = true;
        cx.spawn(async move |this, cx| {
            let read = crate::core_temps::read(cx).await;
            let _ = this.update(cx, |monitor, _| {
                monitor.asking_cores = false;
                monitor.cores = Some((Instant::now(), read));
            });
        })
        .detach();
    }

    fn push(&mut self, snapshot: SystemSnapshot) {
        self.latest = Some(snapshot);
    }

    /// Reads icons and names of programs seen for the first time.
    fn load_exe_info(&mut self, cx: &mut Context<Self>) {
        let Some(snapshot) = &self.latest else { return };
        let new_paths: Vec<PathBuf> = snapshot
            .processes
            .iter()
            .filter_map(|process| process.exe_path.clone())
            .filter(|path| !self.exe.contains_key(path) && !self.pending.contains(path))
            .collect::<HashSet<_>>()
            .into_iter()
            .take(EXE_BATCH)
            .collect();
        if new_paths.is_empty() {
            return;
        }
        self.pending.extend(new_paths.iter().cloned());

        cx.spawn(async move |this, cx| {
            let infos = cx
                .background_executor()
                .spawn(async move {
                    new_paths
                        .into_iter()
                        .map(|path| {
                            let info = read_exe_info(&path);
                            (path, info)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |monitor, cx| {
                let exe = Arc::make_mut(&mut monitor.exe);
                for (path, info) in infos {
                    monitor.pending.remove(&path);
                    exe.insert(
                        path,
                        ExeEntry {
                            icon: info
                                .icon_png
                                .map(|png| Arc::new(Image::from_bytes(ImageFormat::Png, png))),
                            description: info.description,
                            company: info.company,
                        },
                    );
                }
                monitor.new_processes = true;
                cx.notify();
            });
        })
        .detach();
    }
}

/// Owns the sampler on a dedicated thread; stops when the UI side is dropped.
fn start_sampling_thread(
    window: Option<isize>,
    refresh_ms: Arc<AtomicU32>,
    watched: Arc<AtomicU8>,
) -> (mpsc::UnboundedReceiver<Reading>, Thread) {
    let (sender, receiver) = mpsc::unbounded();
    let thread = std::thread::Builder::new()
        .name("afla-sampler".into())
        .spawn(move || {
            // Kept only while they are needed: their Windows sources use memory.
            let mut sampler = None;
            let mut sensors = None;
            let mut without_sensors = false;
            let started = Instant::now();
            loop {
                let hidden = window.is_some_and(afla_system::desktop::is_minimized);
                let mut wanted = watched.load(Ordering::Relaxed);
                if hidden {
                    wanted &= MEASURING;
                }
                let mut delay = if wanted == 0 {
                    TICK
                } else {
                    Duration::from_millis(refresh_ms.load(Ordering::Relaxed).max(250).into())
                };
                let mut readings = Vec::new();
                if wanted & PROCESSES != 0 {
                    if sampler.is_none() {
                        match Sampler::for_processes() {
                            Ok(new) => sampler = Some(new),
                            Err(error) => {
                                let _ = sender.unbounded_send(Reading::Failed(error));
                                return;
                            }
                        }
                        // The list at once; CPU usage needs a short gap after it.
                        delay = Duration::from_millis(400);
                    }
                    if let Some(sampler) = &mut sampler {
                        readings.push(Reading::Snapshot(Box::new(sampler.sample())));
                    }
                } else {
                    sampler = None;
                }
                if wanted & (SENSORS | MEASURING) == 0 {
                    sensors = None;
                } else if let Some(sensors) = &mut sensors {
                    let values = Sensors::read(sensors);
                    readings.push(Reading::Sensors(started.elapsed().as_secs_f64(), values));
                } else if !without_sensors {
                    // Their values are measured from here to the next round.
                    sensors = Sensors::open();
                    without_sensors = sensors.is_none();
                    readings.push(Reading::Parts(sensors.as_ref().map(Sensors::parts)));
                    delay = Duration::from_millis(400);
                }
                if wanted == 0 && !hidden {
                    readings.push(Reading::Tick);
                }
                if readings
                    .into_iter()
                    .any(|reading| sender.unbounded_send(reading).is_err())
                {
                    break;
                }
                std::thread::park_timeout(delay);
            }
        })
        .expect("failed to start the sampling thread");
    (receiver, thread.thread().clone())
}

/// A friendly name: the program description when known, else the file name without ".exe".
pub fn friendly_name(name: &str, exe_path: Option<&PathBuf>, exe: &ExeCache) -> String {
    exe_path
        .and_then(|path| exe.get(path))
        .and_then(|entry| entry.description.clone())
        .filter(|description| description.len() <= 48)
        .unwrap_or_else(|| {
            name.strip_suffix(".exe")
                .or_else(|| name.strip_suffix(".EXE"))
                .unwrap_or(name)
                .to_string()
        })
}

pub fn icon_for(exe_path: Option<&PathBuf>, exe: &ExeCache) -> Option<Arc<Image>> {
    exe_path
        .and_then(|path| exe.get(path))
        .and_then(|entry| entry.icon.clone())
}
