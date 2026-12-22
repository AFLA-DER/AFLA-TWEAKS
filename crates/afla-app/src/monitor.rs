//! Keeps the latest system reading and program icons.
//!
//! Sampling runs on its own thread (some Windows sources, like the GPU
//! counters, must stay on the thread that opened them) and sends readings here.
//! Only the Processes page needs them: on the others there is a tick every few
//! seconds and nothing is read, and with the window minimized not even that.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread::Thread;
use std::time::Duration;

use afla_core::SystemSnapshot;
use afla_system::Sampler;
use afla_system::exe_info::read_exe_info;
use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit::{Context, Image, ImageFormat};

use crate::settings_store::settings;

/// Program files read per batch, so the first batch arrives quickly.
const EXE_BATCH: usize = 40;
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

enum Reading {
    Snapshot(Box<SystemSnapshot>),
    Tick,
    Failed(String),
}

pub struct Monitor {
    pub latest: Option<SystemSnapshot>,
    pub error: Option<String>,
    pub exe: ExeCache,
    pending: HashSet<PathBuf>,
    /// Read by the sampling thread before every reading.
    refresh_ms: Arc<AtomicU32>,
    /// The Processes page is open.
    watched: Arc<AtomicBool>,
    thread: Thread,
}

impl Monitor {
    /// `window`: the main window's handle.
    pub fn new(window: Option<isize>, cx: &mut Context<Self>) -> Self {
        let refresh_ms = Arc::new(AtomicU32::new(settings(cx).refresh_ms));
        let watched = Arc::new(AtomicBool::new(false));
        let (receiver, thread) = start_sampling_thread(window, refresh_ms.clone(), watched.clone());

        cx.spawn(async move |this, cx| {
            let mut receiver = receiver;
            while let Some(reading) = receiver.next().await {
                let updated = this.update(cx, |monitor, cx| {
                    match reading {
                        Reading::Snapshot(snapshot) => {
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
                    cx.notify();
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            latest: None,
            error: None,
            exe: Arc::new(HashMap::new()),
            pending: HashSet::new(),
            refresh_ms,
            watched,
            thread,
        }
    }

    /// Whether the page on show needs the readings; the first one comes at once.
    pub fn watch(&self, on: bool) {
        if self.watched.swap(on, Ordering::Relaxed) != on {
            self.thread.unpark();
        }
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
    watched: Arc<AtomicBool>,
) -> (mpsc::UnboundedReceiver<Reading>, Thread) {
    let (sender, receiver) = mpsc::unbounded();
    let thread = std::thread::Builder::new()
        .name("afla-sampler".into())
        .spawn(move || {
            // Kept only while the page is open: its Windows sources use memory.
            let mut sampler = None;
            loop {
                let mut delay = TICK;
                let reading = if window.is_some_and(afla_system::desktop::is_minimized) {
                    None
                } else if watched.load(Ordering::Relaxed) {
                    delay =
                        Duration::from_millis(refresh_ms.load(Ordering::Relaxed).max(250).into());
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
                    sampler
                        .as_mut()
                        .map(|sampler| Reading::Snapshot(Box::new(sampler.sample())))
                } else {
                    sampler = None;
                    Some(Reading::Tick)
                };
                if let Some(reading) = reading
                    && sender.unbounded_send(reading).is_err()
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
