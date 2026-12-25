//! Downloads started by the app, shown by the download button in the title bar:
//! the programs installed or updated with WinGet from the Programs page, one
//! after another (programs_page.rs runs the queue). Development builds can fill
//! the list with examples, AFLA_DEV_DOWNLOADS=1, to check how it looks.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use afla_core::format;
use afla_core::winget::InstallKind;
use gpui_kit::*;

use crate::app::dev_env;
use crate::i18n::Tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DownloadState {
    Waiting,
    /// WinGet finds the package and starts the download (a few seconds).
    Preparing,
    Downloading,
    Installing,
    Done,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Download {
    /// The WinGet id.
    pub id: String,
    pub name: String,
    /// Where it comes from, e.g. "WinGet".
    pub source: &'static str,
    /// 0-1, while downloading.
    pub progress: f32,
    /// Bytes downloaded and the whole size, when WinGet shows them.
    pub sizes: Option<(u64, u64)>,
    /// Bytes per second, once it can be told.
    pub speed: Option<f64>,
    pub state: DownloadState,
    pub kind: InstallKind,
    /// Without the installer's windows.
    pub silent: bool,
    /// Started by the schedule: its result goes into one notification at the end.
    pub notify: bool,
    /// The folder the user picked for it; none: the program's own.
    pub folder: Option<std::path::PathBuf>,
}

impl Download {
    /// A program waiting its turn to be installed or updated.
    pub fn queued(id: String, name: String, kind: InstallKind, silent: bool) -> Self {
        Self {
            id,
            name,
            source: "WinGet",
            progress: 0.,
            sizes: None,
            speed: None,
            state: DownloadState::Waiting,
            kind,
            silent,
            notify: false,
            folder: None,
        }
    }

    pub fn active(&self) -> bool {
        matches!(
            self.state,
            DownloadState::Waiting
                | DownloadState::Preparing
                | DownloadState::Downloading
                | DownloadState::Installing
        )
    }

    /// Under way: neither waiting nor finished.
    pub fn busy(&self) -> bool {
        self.active() && self.state != DownloadState::Waiting
    }

    /// Its state in a word or two ("Download in corso").
    pub fn state_label(&self, tr: &Tr) -> &'static str {
        match self.state {
            DownloadState::Waiting => tr.download_waiting,
            DownloadState::Preparing => tr.download_preparing,
            DownloadState::Downloading => tr.download_running,
            DownloadState::Installing if self.kind == InstallKind::Uninstall => {
                tr.download_uninstalling
            }
            DownloadState::Installing => tr.download_installing,
            DownloadState::Done => tr.download_done,
            DownloadState::Failed => tr.download_failed,
        }
    }

    /// While downloading: how much of how much, and how fast
    /// ("51 MB di 113 MB · 8,7 MB/s"); otherwise its state.
    pub fn detail(&self, tr: &Tr) -> String {
        if self.state != DownloadState::Downloading {
            return self.state_label(tr).to_string();
        }
        let mut parts = Vec::new();
        if let Some((done, total)) = self.sizes {
            parts.push(
                tr.download_of
                    .replace("{done}", &format::bytes(done))
                    .replace("{total}", &format::bytes(total)),
            );
        }
        if let Some(speed) = self.speed {
            parts.push(format::speed(speed));
        }
        if parts.is_empty() {
            self.state_label(tr).to_string()
        } else {
            parts.join(" · ")
        }
    }

    /// While downloading, the percent ("45%"), with the speed when known
    /// ("45% · 8,7 MB/s"), for narrow places; otherwise its state.
    pub fn short(&self, tr: &Tr) -> String {
        if self.state != DownloadState::Downloading {
            return self.state_label(tr).to_string();
        }
        let percent = format!("{:.0}%", self.progress.clamp(0., 1.) * 100.);
        match self.speed {
            Some(speed) => format!("{percent} · {}", format::speed(speed)),
            None => percent,
        }
    }
}

#[derive(Default)]
pub struct AppDownloads {
    list: Vec<Download>,
    /// The one under way goes on to its end; those waiting stay where they are.
    paused: bool,
    /// Ends the download under way early.
    stop: Arc<AtomicBool>,
}
impl Global for AppDownloads {}

pub fn init(cx: &mut App) {
    let list = if dev_env("AFLA_DEV_DOWNLOADS").is_some() {
        examples()
    } else {
        Vec::new()
    };
    cx.set_global(AppDownloads {
        list,
        ..Default::default()
    });
}

pub fn downloads(cx: &App) -> &[Download] {
    &cx.global::<AppDownloads>().list
}

pub fn active_count(cx: &App) -> usize {
    downloads(cx)
        .iter()
        .filter(|download| download.active())
        .count()
}

/// The program `id` is waiting or being installed.
pub fn is_active(cx: &App, id: &str) -> bool {
    downloads(cx)
        .iter()
        .any(|download| download.active() && download.id.eq_ignore_ascii_case(id))
}

/// Adds programs to the queue (those already in it are left out).
pub fn enqueue(cx: &mut App, new: Vec<Download>) {
    for download in new {
        if !is_active(cx, &download.id) {
            cx.global_mut::<AppDownloads>().list.push(download);
        }
    }
    cx.refresh_windows();
}

/// The next program waiting (the first chosen goes first): marked as being
/// prepared, and returned with what stops it. None while the queue is paused.
pub fn start_next(cx: &mut App) -> Option<(Download, Arc<AtomicBool>)> {
    let queue = cx.global_mut::<AppDownloads>();
    if queue.paused {
        return None;
    }
    let next = queue
        .list
        .iter_mut()
        .find(|download| download.state == DownloadState::Waiting)?;
    next.state = DownloadState::Preparing;
    let next = next.clone();
    queue.stop = Arc::default();
    let stop = queue.stop.clone();
    cx.refresh_windows();
    Some((next, stop))
}

pub fn paused(cx: &App) -> bool {
    cx.global::<AppDownloads>().paused
}

/// Stops the queue after the program under way, or lets it go on (the caller
/// then starts it again).
pub fn set_paused(cx: &mut App, paused: bool) {
    cx.global_mut::<AppDownloads>().paused = paused;
    cx.refresh_windows();
}

/// Ends the download under way: never an installer already at work.
pub fn cancel(cx: &mut App) {
    cx.global::<AppDownloads>()
        .stop
        .store(true, Ordering::Relaxed);
}

/// Where the program waiting at `from` goes when moved one place `up` or
/// down: only among those waiting.
fn swap_with(list: &[Download], from: usize, up: bool) -> Option<usize> {
    let waiting = |at: &usize| list[*at].state == DownloadState::Waiting;
    list.get(from)
        .filter(|download| download.state == DownloadState::Waiting)?;
    if up {
        (0..from).rev().find(waiting)
    } else {
        (from + 1..list.len()).find(waiting)
    }
}

/// Whether a program waiting can move that way.
pub fn can_move(cx: &App, from: usize, up: bool) -> bool {
    swap_with(downloads(cx), from, up).is_some()
}

pub fn move_waiting(cx: &mut App, id: &str, up: bool) {
    let list = &mut cx.global_mut::<AppDownloads>().list;
    let from = list
        .iter()
        .position(|download| download.state == DownloadState::Waiting && download.id == id);
    if let Some(from) = from
        && let Some(to) = swap_with(list, from, up)
    {
        list.swap(from, to);
    }
    cx.refresh_windows();
}

/// Takes `id` out of the list, unless it is under way.
pub fn remove(cx: &mut App, id: &str) {
    cx.global_mut::<AppDownloads>()
        .list
        .retain(|download| download.id != id || download.busy());
    cx.refresh_windows();
}

/// The one that was cancelled leaves the list.
pub fn cancelled(cx: &mut App, id: &str) {
    cx.global_mut::<AppDownloads>()
        .list
        .retain(|download| download.id != id || !download.busy());
    cx.refresh_windows();
}

/// Takes away those done and failed.
pub fn clear_finished(cx: &mut App) {
    cx.global_mut::<AppDownloads>()
        .list
        .retain(Download::active);
    cx.refresh_windows();
}

/// Changes the download of `id` that is under way.
pub fn update(cx: &mut App, id: &str, edit: impl FnOnce(&mut Download)) {
    if let Some(download) = cx
        .global_mut::<AppDownloads>()
        .list
        .iter_mut()
        .find(|download| download.active() && download.id == id)
    {
        edit(download);
    }
    cx.refresh_windows();
}

/// Development builds only: a few made-up downloads to see the panel filled.
fn examples() -> Vec<Download> {
    const MB: u64 = 1024 * 1024;
    let item = |name: &str, progress: f32, state| Download {
        progress,
        state,
        ..Download::queued(
            name.to_string(),
            name.to_string(),
            InstallKind::Install,
            true,
        )
    };
    vec![
        Download {
            sizes: Some((70 * MB, 113 * MB)),
            speed: Some(8.7 * MB as f64),
            ..item("Mozilla Firefox", 0.62, DownloadState::Downloading)
        },
        item("Notion", 0., DownloadState::Preparing),
        item("7-Zip", 1.0, DownloadState::Installing),
        item("VLC media player", 0.0, DownloadState::Waiting),
        item("Discord", 1.0, DownloadState::Done),
        item("Steam", 0.3, DownloadState::Failed),
    ]
}

#[cfg(test)]
mod tests {
    use afla_core::winget::InstallKind;

    use super::{Download, examples, swap_with};

    #[test]
    fn only_those_waiting_change_place() {
        // Downloading, preparing, installing, waiting, done, failed.
        let mut list = examples();
        let waiting =
            |name: &str| Download::queued(name.into(), name.into(), InstallKind::Update, true);
        assert_eq!(swap_with(&list, 3, true), None);
        assert_eq!(swap_with(&list, 3, false), None);
        list.push(waiting("last"));
        assert_eq!(swap_with(&list, 3, false), Some(6));
        assert_eq!(swap_with(&list, 6, true), Some(3));
        assert_eq!(swap_with(&list, 6, false), None);
        assert_eq!(swap_with(&list, 0, false), None);
        assert_eq!(swap_with(&list, 99, true), None);
        assert!(list[0].busy() && !list[3].busy() && !list[4].busy());
    }
}
