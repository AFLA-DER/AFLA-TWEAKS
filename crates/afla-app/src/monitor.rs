//! Keeps the latest system reading and program icons.
//!
//! Sampling runs on its own thread (some Windows sources, like the GPU
//! counters, must stay on the thread that opened them) and sends readings here.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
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
    Failed(String),
}

pub struct Monitor {
    pub latest: Option<SystemSnapshot>,
    pub error: Option<String>,
    pub exe: ExeCache,
    pending: HashSet<PathBuf>,
    /// Read by the sampling thread before every reading.
    refresh_ms: Arc<AtomicU32>,
}

impl Monitor {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let refresh_ms = Arc::new(AtomicU32::new(settings(cx).refresh_ms));
        let receiver = start_sampling_thread(refresh_ms.clone());

        cx.spawn(async move |this, cx| {
            let mut receiver = receiver;
            while let Some(reading) = receiver.next().await {
                let updated = this.update(cx, |monitor, cx| {
                    match reading {
                        Reading::Snapshot(snapshot) => {
                            monitor.push(*snapshot);
                            monitor.load_exe_info(cx);
                        }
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
fn start_sampling_thread(refresh_ms: Arc<AtomicU32>) -> mpsc::UnboundedReceiver<Reading> {
    let (sender, receiver) = mpsc::unbounded();
    std::thread::Builder::new()
        .name("afla-sampler".into())
        .spawn(move || {
            let mut sampler = match Sampler::new() {
                Ok(sampler) => sampler,
                Err(error) => {
                    let _ = sender.unbounded_send(Reading::Failed(error));
                    return;
                }
            };
            // CPU usage needs a short gap between the first two readings.
            std::thread::sleep(Duration::from_millis(400));
            loop {
                let snapshot = sampler.sample();
                if sender
                    .unbounded_send(Reading::Snapshot(Box::new(snapshot)))
                    .is_err()
                {
                    break;
                }
                let delay = refresh_ms.load(Ordering::Relaxed).max(250);
                std::thread::sleep(Duration::from_millis(delay as u64));
            }
        })
        .expect("failed to start the sampling thread");
    receiver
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
