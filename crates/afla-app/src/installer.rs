//! The installer and the uninstaller (PRD §6.13, TRD §10): the same program,
//! started from outside its install folder or with `--uninstall`. Its own small
//! window, apart from the app: nothing here starts the schedule, the update
//! check or the Internet.
//!
//! Clean install and full uninstall close the app first and delete every file
//! it made (the author's rule of 2/12/2026). Before the data goes, the user
//! may restore a backup; none is picked until the user does (the user's rule
//! of 28/12/2026).

use std::cell::Cell;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::app::{MENU_MARGIN, TITLE_BAR_HEIGHT, window_buttons};
use crate::theme::Palette;
use afla_core::backup::Kept;
use afla_core::home::LOGO_RATIO;
use afla_core::log::LogTag;
use afla_system::install;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Tr;
use crate::i18n::{installer as words, legal as texts, settings as settings_texts};
use crate::legal::{Docs, DocsHost, docs_button, docs_hint, docs_view};
use crate::motion::{ACCEPT_PULSE_MS, Motion, UNLOCK_MS, ease_out, ease_out_strong};
use crate::settings_store::{self, BackupFile};
use crate::widgets::*;

/// How long a copy started with `--resident-exit` may take: the resident
/// gives its windows 3 seconds, and the copy waits for it 10.
const RESIDENT_EXIT_WITHIN: Duration = Duration::from_secs(15);

/// Ends the user's resident in this session, with its icon and any window
/// left, through `--resident-exit` of a running copy: the resident answers
/// only its own program. Only while its name is held, which only a version
/// with the icon does, so no older version gets an argument it doesn't know.
/// Blocks: never call it on the window's thread.
fn end_resident() {
    use afla_system::resident;
    let Ok(sid) = resident::current_sid() else {
        return;
    };
    let mut exes: Vec<PathBuf> = Vec::new();
    for (_, exe) in install::other_copies() {
        if !exes.contains(&exe) {
            exes.push(exe);
        }
    }
    for exe in exes {
        if !resident::name_in_use(&sid) {
            return;
        }
        let mut command = std::process::Command::new(&exe);
        command.arg(afla_core::tray::RESIDENT_EXIT_ARG);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            // CREATE_NO_WINDOW: a development build has a console.
            command.creation_flags(0x0800_0000);
        }
        let Ok(mut child) = command.spawn() else {
            continue;
        };
        let since = Instant::now();
        while matches!(child.try_wait(), Ok(None)) {
            if since.elapsed() > RESIDENT_EXIT_WITHIN {
                let _ = child.kill();
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// The version of the legal notice (PRD §6.10); a new text gets a new number.
pub const LEGAL_VERSION: u32 = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Install,
    Uninstall,
}

/// Whether this start is the installer, the uninstaller, or the app. Starts
/// by Windows (sign-in, tasks) are always the app. Development builds open the
/// installer only with AFLA_DEV_INSTALLER=install or =uninstall.
pub fn mode(args: &[String], by_windows: bool) -> Option<Mode> {
    if args.iter().any(|arg| arg == install::UNINSTALL_ARG) {
        return Some(Mode::Uninstall);
    }
    match crate::app::dev_env("AFLA_DEV_INSTALLER").as_deref() {
        Some("uninstall") => return Some(Mode::Uninstall),
        Some(_) => return Some(Mode::Install),
        None => {}
    }
    if cfg!(debug_assertions) || by_windows {
        return None;
    }
    let exe = std::env::current_exe().ok()?;
    (!install::is_installed_copy(&exe)).then_some(Mode::Install)
}

/// How long the copy that made an update still watches the new version.
const UPDATER_GONE_AFTER: Duration = Duration::from_secs(15);

/// The installed app removes what an update left behind, and shows its own
/// version in "Installed apps".
pub fn tidy_after_update() {
    if let Ok(exe) = std::env::current_exe()
        && install::is_installed_copy(&exe)
        && let Some(folder) = exe.parent()
    {
        let folder = folder.to_path_buf();
        std::thread::spawn(move || {
            if let Err(error) = install::refresh_entry(&folder, env!("CARGO_PKG_VERSION")) {
                eprintln!("The version in Installed apps was not updated: {error}");
            }
            install::remove_old_program(&folder);
            std::thread::sleep(UPDATER_GONE_AFTER);
            install::remove_old_program(&folder);
            // The installer of "Download and reinstall", closed by now.
            let _ = std::fs::remove_dir_all(crate::reinstall::folder());
        });
    }
}

/// Whether this run removes the installed app, so the chosen backup is offered
/// and restored first: an uninstall, or a clean install over an installed copy.
fn removes_app(mode: Mode, clean: bool, installed: bool) -> bool {
    mode == Mode::Uninstall || (clean && installed)
}

/// Whether the kit and the backups the app left are offered.
fn puts_back(mode: Mode, installed: bool) -> bool {
    mode == Mode::Uninstall || !installed
}

/// Whether Windows' prompt is needed first, and if so whether the emergency
/// kit goes in the same elevated step: `Some(with_kit)`. `fresh`: what is left
/// of Pro without the prompt goes with this install too.
fn elevated_step(
    mode: Mode,
    fresh: bool,
    protected: bool,
    delete_kit: bool,
    kit: bool,
) -> Option<bool> {
    match mode {
        Mode::Install => (fresh && protected).then_some(false),
        Mode::Uninstall => {
            let with_kit = delete_kit && kit;
            (protected || with_kit).then_some(with_kit)
        }
    }
}

/// The newest restore point, as the kit's warning names it.
#[derive(Clone, Debug, PartialEq)]
enum PointState {
    Checking,
    Found {
        name: String,
        created: String,
    },
    NoPoint,
    /// Windows lists restore points only to an administrator.
    Unreadable,
}

impl PointState {
    fn from_read(read: Result<Option<afla_system::recovery::RestorePoint>, String>) -> Self {
        match read {
            Ok(Some(point)) => PointState::Found {
                name: point.description,
                created: point.created,
            },
            Ok(None) => PointState::NoPoint,
            Err(_) => PointState::Unreadable,
        }
    }
}

/// The warning under the kit's box once it is ticked.
fn kit_warning(tr: &Tr, point: &PointState) -> String {
    let point = match point {
        PointState::Checking => tr.inst_point_checking.to_string(),
        PointState::Found { name, created } => tr
            .inst_point_found
            .replace("{name}", name)
            .replace("{date}", created),
        PointState::NoPoint => tr.inst_point_none.to_string(),
        PointState::Unreadable => tr.inst_point_unreadable.to_string(),
    };
    tr.inst_kit_warning.replace("{point}", &point)
}

/// The backup still chosen once the list was read again (Back after a
/// failure): `None` when it is no longer listed, since a failed clean install
/// may have deleted it with the data.
fn kept_restore(restore: Option<PathBuf>, backups: &[BackupFile]) -> Option<PathBuf> {
    restore.filter(|path| backups.iter().any(|backup| &backup.path == path))
}

#[derive(Clone, PartialEq)]
enum Step {
    /// The choices.
    Form,
    /// The legal texts, over the choices.
    Docs,
    /// The backup to restore before the app goes.
    Restore,
    /// The app is not installed: a backup it left, restored by itself.
    RestoreOnly,
    /// That backup is back.
    Restored,
    /// What the emergency kit does, and its button.
    Kit,
    /// Windows is asking for the administrator, or the kit is at work.
    Waiting,
    /// How the kit went: everything back, or only a part.
    KitUsed(bool),
    /// Another copy of the app is open: close it?
    AppOpen,
    /// It did not close by itself: end it?
    StillOpen,
    /// The animation while the work goes on.
    Working,
    Failed(String),
}

/// How long the ring takes to fill, however fast the work is (Full, Minimal),
/// and how long the end stays before the window closes.
const SHOW_MS: (f32, f32) = (2600., 1200.);
const FINISH_MS: f32 = 1700.;
/// How far the ring may go at each stage of the work.
const STAGES: [f32; 4] = [0.3, 0.7, 0.9, 1.];

/// The animation of an installation, or of a removal.
struct Show {
    since: Instant,
    /// The stage the work is at, told by its thread.
    stage: Arc<AtomicUsize>,
    /// The part of the ring drawn last: it only grows, and never jumps.
    shown: Cell<f32>,
    drawn: Cell<Instant>,
    done: Option<Instant>,
    /// Development builds only: one moment of it, for the screenshots.
    frozen: Option<f32>,
}

impl Show {
    fn new() -> Self {
        let now = Instant::now();
        Show {
            since: now,
            stage: Arc::default(),
            shown: Cell::new(0.),
            drawn: Cell::new(now),
            done: None,
            frozen: None,
        }
    }

    /// How far the ring is and how far the end is, both 0-1.
    fn look(&self, m: Motion) -> (f32, f32) {
        if let Some(at) = self.frozen {
            return (at.min(1.), (at - 1.).clamp(0., 1.));
        }
        let end = match self.done {
            None => 0.,
            Some(_) if m.off() => 1.,
            Some(done) => (done.elapsed().as_secs_f32() / m.ms(FINISH_MS).as_secs_f32()).min(1.),
        };
        (self.progress(m), end)
    }

    fn stage(&self) -> usize {
        self.stage.load(Ordering::Relaxed).min(STAGES.len() - 1)
    }

    /// The part of the ring to draw now.
    fn progress(&self, m: Motion) -> f32 {
        let step = self.drawn.replace(Instant::now()).elapsed().as_secs_f32();
        let whole = m.pick(SHOW_MS).as_secs_f32();
        // At the end it closes at once: the work is over.
        let speed = if self.done.is_some() { 6. } else { 1. };
        let shown = (self.shown.get() + step * speed / whole).min(STAGES[self.stage()]);
        let shown = if m.off() { STAGES[self.stage()] } else { shown };
        self.shown.set(shown.max(self.shown.get()));
        self.shown.get()
    }
}

/// What the background thread installs.
struct Files {
    exe: PathBuf,
    target: PathBuf,
    existing: Option<PathBuf>,
    clean: bool,
    desktop_link: bool,
    /// Clean: the name and the text of the file the new app offers to import.
    import: Option<(String, String)>,
}

/// What an uninstall leaves to delete once this process has ended.
struct Leaving {
    folder: Option<PathBuf>,
    delete_data: bool,
    download: Option<install::Downloaded>,
}

pub struct Installer {
    mode: Mode,
    step: Step,
    /// The folder the user picked (the app goes in "AFLA TWEAKS" inside it).
    folder: PathBuf,
    /// The installed copy's folder, if there is one.
    existing: Option<PathBuf>,
    /// The Pro mode's protected copy or its task are there, so removing them
    /// needs the administrator.
    protected: bool,
    /// Of that copy only files are left, or what still runs it: no task starts
    /// it, so nobody keeps it up to date.
    orphan: bool,
    /// The uninstall was opened from the installer's button: it can go back.
    can_go_back: bool,
    accepted: bool,
    docs: Docs,
    /// How many times the texts were accepted, and when the last time was: the
    /// lock of the Install button opens and goes away (`unlocking_button`).
    unlocks: u32,
    unlocked_at: Option<Instant>,
    /// How many times Install was pressed before accepting, and when the last
    /// time was: the row to open pulses red.
    nudges: u32,
    nudged_at: Option<Instant>,
    clean: bool,
    /// Install: a shortcut on the desktop too.
    desktop_link: bool,
    delete_data: bool,
    /// Uninstall: the downloaded file the app was installed from, recorded
    /// by the installer and still there when this window opened.
    download: Option<install::Downloaded>,
    delete_download: bool,
    /// The emergency kit, when it still puts system changes back.
    kit: Option<afla_system::recovery::KitState>,
    delete_kit: bool,
    point: PointState,
    /// The backup restored before removing (`None`: Windows stays as it is).
    restore: Option<PathBuf>,
    /// The values of Windows of the backup just restored, still to give back.
    windows_left: Option<Kept>,
    backups: Vec<BackupFile>,
    /// Clean install: the file to import in the new app, by name and text, or
    /// why the one chosen can't be used. Read at once: it may be in the folder
    /// that is deleted.
    import: Option<Result<(String, String), String>>,
    /// The folder was refused: the proposed one came back.
    refused: bool,
    show: Show,
    hover: Hover,
    scroll: ScrollHandle,
    backup_scroll: ScrollHandle,
}

impl HoverHost for Installer {
    fn hover_mut(&mut self) -> &mut Hover {
        &mut self.hover
    }
}

impl DocsHost for Installer {
    fn docs_mut(&mut self) -> &mut Docs {
        &mut self.docs
    }
}

/// The installer always wears the brand's red (the author's rule of
/// 24/12/2026): the accent chosen for the app stays in the app.
fn paint_red(cx: &mut App) {
    let mut settings = settings_store::settings(cx);
    settings.accent = afla_core::settings::Accent::Red;
    crate::theme::apply(&settings, cx);
}

/// Opens the installer's window, in the middle of `display` (the main
/// screen when none: development builds pass AFLA_DEV_DISPLAY).
pub fn open(mode: Mode, display: Option<DisplayId>, cx: &mut App) {
    paint_red(cx);
    // Bigger with a bigger text, so that nothing has to scroll.
    let factor = settings_store::settings(cx).text_factor().max(1.);
    let wanted = size(px(900. * factor), px(660. * factor));
    let mut bounds = WindowBounds::centered(display, wanted, cx);
    let screen = display
        .and_then(|id| cx.find_display(id))
        .or_else(|| cx.primary_display());
    if let Some(screen) = screen {
        let room = screen.visible_bounds().size;
        if wanted.width > room.width || wanted.height > room.height {
            bounds = WindowBounds::centered(display, wanted.min(&room), cx);
        }
    }
    let mut titlebar = TitleBar::title_bar_options();
    titlebar.title = Some("AFLA TWEAKS".into());
    let options = WindowOptions {
        window_bounds: Some(bounds),
        display_id: display,
        titlebar: Some(titlebar),
        window_min_size: Some(size(px(720.), px(520.))),
        ..Default::default()
    };
    let existing = install::installed_folder();
    let backups = settings_store::list_backups();
    // For both modes: the installer's Uninstall button switches to the
    // uninstall without opening the window again.
    let protected =
        afla_system::resident::current_sid().is_ok_and(|sid| afla_system::protected::is_left(&sid));
    let orphan = protected && !afla_system::protected::task_exists();
    let download = install::recorded_download().filter(|download| download.path.exists());
    let kit = afla_system::recovery::kit_state();
    let read_point = kit.is_some();
    crate::first_frame::open_window(options, false, cx, move |_, cx| {
        cx.new(|cx| {
            // The kit's warning names the newest restore point; Windows
            // takes a while to list them, so it is read off this thread.
            if read_point {
                cx.spawn(async move |this, cx| {
                    let read = cx
                        .background_executor()
                        .spawn(async { afla_system::recovery::last_restore_point() })
                        .await;
                    let _ = this.update(cx, |this: &mut Installer, cx| {
                        this.point = PointState::from_read(read);
                        cx.notify();
                    });
                })
                .detach();
            }
            let mut installer = Installer {
                mode,
                step: Step::Form,
                // Over an installed copy the same folder is proposed.
                folder: existing
                    .clone()
                    .or_else(install::default_folder)
                    .unwrap_or_default(),
                existing,
                protected,
                orphan,
                can_go_back: false,
                accepted: false,
                docs: Docs::default(),
                unlocks: 0,
                unlocked_at: None,
                nudges: 0,
                nudged_at: None,
                clean: false,
                desktop_link: install::proposes_desktop_link(),
                delete_data: false,
                download,
                delete_download: true,
                kit,
                delete_kit: false,
                point: PointState::Checking,
                restore: None,
                windows_left: None,
                backups,
                import: None,
                refused: false,
                show: Show::new(),
                hover: Hover::default(),
                scroll: ScrollHandle::new(),
                backup_scroll: ScrollHandle::new(),
            };
            installer.dev_step();
            installer
        })
    })
    .expect("failed to open the installer");
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    // Development builds on another screen leave the focus where it is.
    if display.is_none() {
        cx.activate(true);
    }
}

impl Installer {
    /// Development builds only: AFLA_DEV_INSTALLER_STEP opens a step, for the
    /// screenshots: docs, restore, kit, open, failed, accepted, unticked,
    /// clean, leaving (the uninstall from the installer's button), gone (no app,
    /// only its kit), restore-only, restored or work (the animation, still at AFLA_DEV_INSTALLER_SHOW: 0-1 the ring, 1-2 the end).
    fn dev_step(&mut self) {
        match crate::app::dev_env("AFLA_DEV_INSTALLER_STEP").as_deref() {
            Some("docs") => self.step = Step::Docs,
            Some("restore") => {
                self.clean = true;
                self.step = Step::Restore;
            }
            Some("import") => {
                self.clean = true;
                self.import = Some(Ok(("AFLA-TWEAKS-20261225.json".into(), String::new())));
                self.step = Step::Restore;
            }
            Some("kit") => {
                self.kit.get_or_insert(afla_system::recovery::KitState {
                    changes: 7,
                    bytes: 0,
                });
                self.step = Step::Kit;
            }
            Some("clean") => self.clean = true,
            Some("leaving") => self.leave(),
            Some("gone") => {
                self.existing = None;
                self.kit.get_or_insert(afla_system::recovery::KitState {
                    changes: 7,
                    bytes: 0,
                });
            }
            Some("restore-only") => {
                self.existing = None;
                self.show_backups();
            }
            Some("restored") => {
                self.existing = None;
                self.step = Step::Restored;
            }
            Some("open") => self.step = Step::AppOpen,
            Some("failed") => self.step = Step::Failed("…".into()),
            Some("work") => {
                self.show.frozen =
                    crate::app::dev_env("AFLA_DEV_INSTALLER_SHOW").and_then(|at| at.parse().ok());
                self.step = Step::Working;
            }
            Some("accepted") => self.accept(),
            Some("unticked") => {
                self.accept();
                self.tick_docs();
            }
            _ => {}
        }
    }

    /// The installer's Uninstall button.
    fn leave(&mut self) {
        self.mode = Mode::Uninstall;
        self.can_go_back = true;
    }

    /// Whether the main button replaces the installed copy and keeps its data.
    fn updates(&self) -> bool {
        self.mode == Mode::Install && self.existing.is_some() && !self.clean
    }

    /// Whether what the app left can be put back from this window: before an
    /// uninstall, or when the app is already gone. Over an installed copy the
    /// window only updates.
    fn puts_back(&self) -> bool {
        puts_back(self.mode, self.existing.is_some())
    }

    /// The legal texts were read and accepted: Install unlocks.
    fn accept(&mut self) {
        self.step = Step::Form;
        if !self.accepted {
            self.accepted = true;
            self.unlocks += 1;
            self.unlocked_at = Some(Instant::now());
            self.nudged_at = None;
        }
    }

    /// The box of the legal texts: ticked, it takes the acceptance back and
    /// Install locks again; empty, it accepts texts already read, or opens them.
    fn tick_docs(&mut self) {
        if self.accepted {
            self.accepted = false;
            self.unlocked_at = None;
        } else if self.docs.next().is_none() {
            self.accept();
        } else {
            self.step = Step::Docs;
        }
    }

    /// Install was pressed while locked: the row to open pulses.
    fn nudge_accept(&mut self) {
        self.nudges += 1;
        self.nudged_at = Some(Instant::now());
    }

    /// Whether the data goes: a clean install always, an uninstall if ticked.
    fn removes_data(&self) -> bool {
        match self.mode {
            Mode::Install => self.clean,
            Mode::Uninstall => self.delete_data,
        }
    }

    /// What goes with the administrator before anything else.
    fn elevated_step(&self) -> Option<bool> {
        elevated_step(
            self.mode,
            self.clean || self.existing.is_none() || self.orphan,
            self.protected,
            self.delete_kit,
            self.kit.is_some(),
        )
    }

    /// Whether this run removes the installed app.
    fn removes(&self) -> bool {
        removes_app(self.mode, self.clean, self.existing.is_some())
    }

    fn pick_folder(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    this.folder = path;
                    this.refused = false;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// The file with the choices to find again in the new app.
    fn pick_import(&mut self, cx: &mut Context<Self>) {
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = paths.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    let read = crate::transfer::read_file(&path, crate::i18n::tr(cx));
                    this.import = Some(read.map(|(name, text, _)| (name, text)));
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn fail(&mut self, error: impl Into<String>, cx: &mut Context<Self>) {
        self.step = Step::Failed(error.into());
        cx.notify();
    }

    /// The main button: first the backup to restore, if there are any, then
    /// the other copies of the app close.
    fn go(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::Install {
            let target = install::target_folder(&self.folder);
            if install::check_writable(&target).is_err() {
                self.folder = install::default_folder().unwrap_or_default();
                self.refused = true;
                self.step = Step::Form;
                cx.notify();
                return;
            }
        }
        if self.step == Step::Form
            && self.removes()
            && (self.mode == Mode::Install || !self.backups.is_empty())
        {
            self.step = Step::Restore;
            cx.notify();
            return;
        }
        // Whether the chosen backup can be restored here, before any copy is
        // asked to close and before the protected copy goes: the installer has
        // no resident, so administrator optimizations can't be put back from
        // here (0.2 block 7). The reason shows instead; nothing has changed.
        if self.removes()
            && let Some(path) = &self.restore
            && let Err(reason) = settings_store::check_restore(cx, path)
        {
            self.fail(reason, cx);
            return;
        }
        if install::other_copies().is_empty() {
            self.work(cx);
        } else {
            self.step = Step::AppOpen;
            cx.notify();
        }
    }

    /// The user said yes: the copies are asked to close, and given 5 seconds.
    fn close_copies(&mut self, force: bool, cx: &mut Context<Self>) {
        let copies = install::other_copies();
        if force {
            install::force_close(&copies);
        } else {
            let pids: Vec<u32> = copies.iter().map(|(pid, _)| *pid).collect();
            install::ask_to_close(&pids);
        }
        self.step = Step::Waiting;
        cx.notify();
        cx.spawn(async move |this, cx| {
            for _ in 0..25 {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                if install::other_copies().is_empty() {
                    break;
                }
            }
            // The windows are gone; the resident with the icon outlives them.
            // Off the window's thread: it waits for the resident to end.
            cx.background_executor()
                .spawn(async { end_resident() })
                .await;
            let _ = this.update(cx, |this, cx| {
                if install::other_copies().is_empty() {
                    this.work(cx);
                } else {
                    this.step = Step::StillOpen;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Uses the emergency kit, with the administrator (Windows asks once).
    fn use_kit(&mut self, cx: &mut Context<Self>) {
        self.step = Step::Waiting;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async {
                    let sid = afla_system::resident::current_sid()?;
                    afla_system::protected::run_elevated_kit(&sid)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.kit = afla_system::recovery::kit_state();
                match result {
                    Ok(Some(all)) => this.step = Step::KitUsed(all),
                    // "No" to Windows: nothing changed.
                    Ok(None) => this.step = Step::Kit,
                    Err(error) => this.step = Step::Failed(error),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The backups by themselves: here one is always chosen, there is no
    /// "None".
    fn show_backups(&mut self) {
        let first = self.backups.first().map(|backup| backup.path.clone());
        self.restore = self.restore.take().or(first);
        self.step = Step::RestoreOnly;
    }

    /// Restores the chosen backup and nothing else: the app is not installed.
    fn restore_only(&mut self, cx: &mut Context<Self>) {
        match self.restore_chosen(cx) {
            Ok(()) => {
                if self.gives_windows_back(Self::restore_only, cx) {
                    return;
                }
                self.step = Step::Restored;
            }
            Err(error) => {
                self.step = Step::Failed(error);
                self.restore = None;
            }
        }
        self.backups = settings_store::list_backups();
        cx.notify();
    }

    /// Restores the chosen backup. Restored: a retry after a later failure
    /// neither checks nor restores it again (the data deletion may have
    /// taken it).
    fn restore_chosen(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        if let Some(path) = self.restore.clone() {
            let restored = settings_store::restore_backup_checked(cx, &path);
            // The backup's own accent stays in the app.
            paint_red(cx);
            self.windows_left = Some(restored?);
            self.restore = None;
        }
        Ok(())
    }

    /// Puts back the values of Windows of the backup just restored, then goes
    /// on with `then`; false when there are none. Never on the window's
    /// thread: Windows tells every window about the change and waits for this
    /// one's answer too. A value Windows refuses goes in the log and stops
    /// nothing.
    fn gives_windows_back(
        &mut self,
        then: fn(&mut Self, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(kept) = self.windows_left.take() else {
            return false;
        };
        self.step = Step::Waiting;
        cx.notify();
        let at = crate::i18n::at(cx);
        cx.spawn(async move |this, cx| {
            let job = async move { crate::full_backup::give_back_windows(&kept, at) };
            let back = cx.background_executor().spawn(job).await;
            let _ = this.update(cx, |this, cx| {
                for error in back.errors {
                    crate::logs::error(cx, LogTag::Backup, error);
                }
                then(this, cx);
            });
        })
        .detach();
        true
    }

    /// Does the job: the process ends at the end of it (nothing may write in
    /// the data folder after it is deleted).
    fn work(&mut self, cx: &mut Context<Self>) {
        // The protected copy in Program Files, its task and what runs it, and
        // the kit if ticked, go first, with the administrator (Windows asks):
        // a "No" there leaves everything as it was, but an install that
        // removes nothing goes on without. Off the window's thread: waiting
        // there for Windows' answer pumps messages and GPUI breaks.
        if let Some(with_kit) = self.elevated_step() {
            // The kit keeps the originals the app restores from: the chosen
            // backup goes back before it, so a failed restore leaves the app
            // installed with its kit.
            if with_kit && let Err(error) = self.restore_chosen(cx) {
                self.fail(error, cx);
                return;
            }
            if self.gives_windows_back(Self::work, cx) {
                return;
            }
            self.step = Step::Waiting;
            cx.notify();
            cx.spawn(async move |this, cx| {
                let result = cx
                    .background_executor()
                    .spawn(async move { afla_system::protected::run_elevated_removal(with_kit) })
                    .await;
                let _ = this.update(cx, |this, cx| match result {
                    Ok(true) => {
                        this.protected = false;
                        if with_kit {
                            this.kit = None;
                            this.delete_kit = false;
                        }
                        this.work(cx);
                    }
                    _ if this.mode == Mode::Install && !this.clean => {
                        this.protected = false;
                        this.work(cx);
                    }
                    Ok(false) => this.fail(crate::i18n::tr(cx).perm_protected_cancelled, cx),
                    Err(error) => this.fail(error, cx),
                });
            })
            .detach();
            return;
        }
        if self.removes()
            && let Err(error) = self.restore_chosen(cx)
        {
            self.fail(error, cx);
            return;
        }
        if self.gives_windows_back(Self::work, cx) {
            return;
        }
        self.show = Show::new();
        self.step = Step::Working;
        cx.notify();
        let stage = self.show.stage.clone();
        match self.mode {
            Mode::Install => {
                let Ok(exe) = std::env::current_exe() else {
                    self.fail("current_exe", cx);
                    return;
                };
                let files = Files {
                    exe,
                    target: install::target_folder(&self.folder),
                    existing: self.existing.clone(),
                    clean: self.clean,
                    desktop_link: self.desktop_link,
                    import: (self.import.clone())
                        .and_then(Result::ok)
                        .filter(|_| self.removes()),
                };
                self.play(
                    move || install_files(&files, &stage),
                    |program| {
                        // The window never runs as administrator, not even
                        // when the installer does.
                        if afla_system::processes::is_elevated()
                            && afla_system::resident::launch_unelevated_at(&program, "").is_ok()
                        {
                            return Ok(());
                        }
                        install::start(&program)
                    },
                    cx,
                );
            }
            Mode::Uninstall => {
                let leaving = Leaving {
                    folder: self.existing.clone(),
                    delete_data: self.delete_data,
                    download: self.download.clone().filter(|_| self.delete_download),
                };
                self.play(
                    move || {
                        stage.store(1, Ordering::Relaxed);
                        install::unregister()?;
                        let leftover = leftover(&leaving);
                        stage.store(STAGES.len() - 1, Ordering::Relaxed);
                        Ok(leftover)
                    },
                    |leftover| install::delete_after_exit(&leftover),
                    cx,
                );
            }
        }
    }

    /// Does `job` off the window's thread while the ring fills, then `last`,
    /// and ends the process once the animation is over.
    fn play<R: Send + 'static>(
        &mut self,
        job: impl FnOnce() -> Result<R, String> + Send + 'static,
        last: impl FnOnce(R) -> Result<(), String> + 'static,
        cx: &mut Context<Self>,
    ) {
        let m = Motion::of(cx);
        let since = self.show.since;
        cx.spawn(async move |this, cx| {
            let done = cx.background_executor().spawn(async move { job() }).await;
            let done = match done {
                Ok(done) => done,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| this.fail(error, cx));
                    return;
                }
            };
            if !m.off() {
                let left = m.pick(SHOW_MS).saturating_sub(since.elapsed());
                cx.background_executor().timer(left).await;
            }
            let uninstall = this
                .update(cx, |this, cx| {
                    this.show.done = Some(Instant::now());
                    cx.notify();
                    this.mode == Mode::Uninstall
                })
                .unwrap_or(false);
            let finish = m.ms(FINISH_MS);
            // The app opens while the end plays; what an uninstall leaves is
            // deleted by a program that waits for this process, so it starts
            // last.
            if uninstall {
                cx.background_executor().timer(finish).await;
            }
            if let Err(error) = last(done) {
                let _ = this.update(cx, |this, cx| this.fail(error, cx));
                return;
            }
            if !uninstall {
                cx.background_executor().timer(finish).await;
            }
            std::process::exit(0);
        })
        .detach();
    }
}

/// Installs the program and returns it. Runs off the window's thread; `stage`
/// tells the animation how far it is.
fn install_files(files: &Files, stage: &AtomicUsize) -> Result<PathBuf, String> {
    let (target, existing) = (&files.target, files.existing.as_ref());
    if files.clean
        && let Some(old) = existing
    {
        // The app leaves Windows and its files go right away (it no longer
        // runs), then its data.
        install::unregister()?;
        let program = install::program_files(old);
        for file in &program.files {
            let _ = std::fs::remove_file(file);
        }
        for folder in &program.if_empty {
            let _ = std::fs::remove_dir(folder);
        }
        if let Some(dir) = settings_store::data_dir()
            && dir.exists()
        {
            std::fs::remove_dir_all(dir).map_err(|error| error.to_string())?;
        }
    }
    stage.store(1, Ordering::Relaxed);
    let program = install::copy_program(&files.exe, target)?;
    if let Some((name, text)) = &files.import {
        let dir = settings_store::data_dir().ok_or("no data folder")?;
        crate::transfer::leave_for_start(&dir, name, text).map_err(|error| error.to_string())?;
    }
    stage.store(2, Ordering::Relaxed);
    // A development build runs from the build folder, not a download:
    // the uninstaller must never offer to delete it.
    let source = (!cfg!(debug_assertions)).then_some(files.exe.as_path());
    install::register(target, env!("CARGO_PKG_VERSION"), source)?;
    // The app works without it, and Start and Settings can make it later:
    // a desktop that can't be written never stops the installation.
    let old = existing.map(|old| old.join(install::EXE_NAME));
    if let Err(error) = install::settle_desktop_link(&program, old.as_deref(), files.desktop_link) {
        eprintln!("Desktop shortcut not made: {error}");
    }
    // A different folder than before: the old program goes.
    if let Some(old) = existing
        && !files.clean
        && old.to_string_lossy().to_lowercase() != target.to_string_lossy().to_lowercase()
    {
        for file in install::program_files(old).files {
            let _ = std::fs::remove_file(file);
        }
        let _ = std::fs::remove_dir(old);
    }
    crate::legal::save_acceptance();
    // The setup lets the user choose again: without it, Base is chosen.
    if afla_system::processes::is_elevated()
        && let Err(error) = settings_store::choose_pro_first()
    {
        eprintln!("Pro not chosen for the setup: {error}");
    }
    stage.store(STAGES.len() - 1, Ordering::Relaxed);
    Ok(program)
}

/// The files an uninstall deletes after this process ends.
fn leftover(leaving: &Leaving) -> install::Leftover {
    let mut leftover = match &leaving.folder {
        Some(folder) => install::program_files(folder),
        None => install::Leftover::default(),
    };
    if leaving.delete_data
        && let Some(dir) = settings_store::data_dir()
    {
        leftover.trees.push(dir);
    }
    // Checked now, not when the window opened: only the same file goes.
    if let Some(file) = leaving
        .download
        .as_ref()
        .and_then(install::unchanged_download)
    {
        leftover.files.push(file);
    }
    leftover
}

impl Render for Installer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let tr = crate::i18n::tr(cx);
        let m = Motion::of(cx);
        self.hover.set_motion(m);
        if self.hover.animating() || self.step == Step::Working {
            window.request_animation_frame();
        }
        let ui = Ui {
            p,
            m,
            hover: self.hover.clone(),
            scroll: self.scroll.clone(),
        };
        // Over the content, so the colors go up to the window's top edge.
        let bar = h_flex()
            .absolute()
            .top_0()
            .left_0()
            .w_full()
            .h(size_px(TITLE_BAR_HEIGHT))
            .items_center()
            .pr(size_px(MENU_MARGIN))
            .child(
                div()
                    .id("inst-drag")
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(window_buttons(window, &ui, cx));
        let content = if self.step == Step::Working {
            self.stage(&ui, tr)
        } else {
            h_flex()
                .size_full()
                .items_stretch()
                .child(self.brand(&ui, tr))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pt(size_px(TITLE_BAR_HEIGHT))
                        .child(self.panel(&ui, tr, cx)),
                )
                .into_any_element()
        };
        div()
            .relative()
            .size_full()
            .bg(p.background)
            .text_color(p.text)
            .child(content)
            .child(bar)
    }
}

impl Installer {
    /// The side of the window with the logo, the same at every step.
    fn brand(&self, ui: &Ui, tr: &'static Tr) -> AnyElement {
        let (p, at) = (ui.p, tr.at());
        let lines = v_flex().gap_3().map(|lines| match self.mode {
            Mode::Install => lines.children(words::PROMISES.map(|line| {
                h_flex()
                    .gap_2()
                    .items_start()
                    .child(
                        Icon::new(IconName::Check)
                            .size(size_px(14.))
                            .mt_0p5()
                            .text_color(p.accent),
                    )
                    .child(div().flex_1().min_w_0().text_sm().child(line[at]))
            })),
            Mode::Uninstall => lines.child(div().text_sm().child(words::GOODBYE[at])),
        });
        v_flex()
            .w(size_px(270.))
            .flex_shrink_0()
            .p_7()
            // The logo stays under the window's buttons, the color doesn't.
            .pt(size_px(TITLE_BAR_HEIGHT + 28.))
            .justify_between()
            .border_r_1()
            .border_color(p.border)
            .bg(linear_gradient(
                200.,
                linear_color_stop(tint(p.surface, p.accent, 0.2), 0.),
                linear_color_stop(p.surface, 0.62),
            ))
            .child(
                v_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        img(crate::app::home_logo())
                            .w(size_px(200.))
                            .h(size_px(200. / LOGO_RATIO)),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.dim)
                            .child(words::VERSION[at].replace("{v}", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            .child(lines)
            .into_any_element()
    }

    /// The other side: the step, with its buttons always at the bottom.
    fn panel(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let (title, subtitle) = self.heading(tr);
        let (body, actions) = match &self.step {
            Step::Form | Step::Working => self.form(ui, tr, cx),
            Step::Docs => self.docs_step(ui, tr, cx),
            Step::Restore => self.restore_step(ui, tr, cx),
            Step::RestoreOnly => self.restore_step(ui, tr, cx),
            Step::Restored => (
                card(&ui.p)
                    .child(body_text(words::RESTORED[tr.at()], &ui.p).text_color(ui.p.text))
                    .into_any_element(),
                h_flex().justify_end().child(self.to_form(
                    "inst-restored",
                    tr.close,
                    ButtonKind::Primary,
                    ui,
                    cx,
                )),
            ),
            Step::Kit => self.kit_step(ui, tr, cx),
            Step::Waiting => (
                h_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .child(
                        Icon::new(IconName::LoaderCircle)
                            .size(size_px(34.))
                            .text_color(ui.p.accent)
                            .map(|icon| match ui.m.off() {
                                true => icon.into_any_element(),
                                false => icon
                                    .with_animation(
                                        "inst-waiting",
                                        Animation::new(ui.m.ms(1000.)).repeat(),
                                        |icon, t| {
                                            icon.transform(Transformation::rotate(percentage(t)))
                                        },
                                    )
                                    .into_any_element(),
                            }),
                    )
                    .into_any_element(),
                h_flex(),
            ),
            Step::KitUsed(all) => {
                let text = if *all {
                    words::KIT_DONE
                } else {
                    words::KIT_PARTLY
                };
                (
                    card(&ui.p)
                        .child(body_text(text[tr.at()], &ui.p).text_color(ui.p.text))
                        .into_any_element(),
                    h_flex().justify_end().child(self.to_form(
                        "inst-kit-used",
                        tr.close,
                        ButtonKind::Primary,
                        ui,
                        cx,
                    )),
                )
            }
            Step::AppOpen => self.question(tr.inst_open_desc, tr.inst_close, false, ui, tr, cx),
            Step::StillOpen => {
                self.question(tr.inst_still_open_desc, tr.inst_force, true, ui, tr, cx)
            }
            Step::Failed(error) => self.failed(error, ui, tr, cx),
        };
        // The texts and the list of backups take the room there is and scroll
        // inside it. The other steps fit; with a very large text on a small
        // screen they scroll rather than cut anything.
        let body = if matches!(
            self.step,
            Step::Docs | Step::Restore | Step::RestoreOnly | Step::Waiting
        ) {
            div().size_full().child(body).into_any_element()
        } else {
            scroll_frame(
                "installer",
                div()
                    .id("installer")
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(body),
                &self.scroll,
            )
        };
        v_flex()
            .size_full()
            .p_7()
            .gap_5()
            .child(page_header(title, subtitle, &ui.p).flex_shrink_0())
            .child(div().flex_1().min_h_0().child(body))
            .child(actions.w_full().flex_shrink_0().gap_3().items_center())
            .into_any_element()
    }

    fn heading(&self, tr: &'static Tr) -> (&'static str, &'static str) {
        let at = tr.at();
        let subtitle = match self.protected && self.elevated_step().is_some() {
            true => tr.inst_subtitle_protected,
            false => tr.inst_subtitle,
        };
        match self.step {
            Step::Docs => (texts::DOCS_TITLE[at], docs_hint(&self.docs, tr)),
            Step::Restore => (tr.inst_restore_title, tr.inst_restore_desc),
            Step::RestoreOnly | Step::Restored => {
                (tr.inst_restore_title, words::RESTORE_SUBTITLE[at])
            }
            Step::Kit | Step::KitUsed(_) => (words::KIT_TITLE[at], words::KIT_SUBTITLE[at]),
            Step::Waiting => (tr.inst_working, ""),
            Step::AppOpen => (tr.inst_open_title, ""),
            Step::StillOpen => (tr.inst_still_open, ""),
            Step::Failed(_) => (tr.inst_failed, ""),
            Step::Form | Step::Working => match self.mode {
                Mode::Install if self.updates() => (words::UPDATE_TITLE[at], subtitle),
                Mode::Install => (tr.inst_title_install, subtitle),
                Mode::Uninstall => (tr.inst_title_uninstall, subtitle),
            },
        }
    }

    /// A button back to the choices.
    fn to_form(
        &self,
        id: &'static str,
        label: &'static str,
        kind: ButtonKind,
        ui: &Ui,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        button(
            id,
            label,
            None,
            kind,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                // The one picked there must not follow into an install.
                if this.step == Step::RestoreOnly {
                    this.restore = None;
                }
                this.step = Step::Form;
                cx.notify();
            }),
            ui,
            cx,
        )
    }

    fn question(
        &self,
        text: &'static str,
        yes: &'static str,
        force: bool,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Div) {
        let kind = if force {
            ButtonKind::Danger
        } else {
            ButtonKind::Primary
        };
        (
            card(&ui.p)
                .child(body_text(text, &ui.p).text_color(ui.p.text))
                .into_any_element(),
            h_flex()
                .justify_end()
                .child(self.to_form("inst-cancel", tr.inst_cancel, ButtonKind::Secondary, ui, cx))
                .child(button(
                    "inst-close",
                    yes,
                    None,
                    kind,
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.close_copies(force, cx)),
                    ui,
                    cx,
                )),
        )
    }

    /// Back returns to the choices, to change them or try again, with the
    /// backups read again (a failed run may have deleted some); Close ends the
    /// installer. The installed copy is not looked up again: after a failed
    /// clean install it may be unregistered already, and the retry must still
    /// delete the data.
    fn failed(
        &self,
        error: &str,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> (AnyElement, Div) {
        (
            card(&ui.p)
                .child(body_text(error.to_string(), &ui.p).text_color(ui.p.text))
                .into_any_element(),
            h_flex()
                .justify_end()
                .child(button(
                    "inst-failed-back",
                    tr.back,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.backups = settings_store::list_backups();
                        this.restore = kept_restore(this.restore.take(), &this.backups);
                        this.step = Step::Form;
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .child(button(
                    "inst-failed-close",
                    tr.close,
                    None,
                    ButtonKind::Primary,
                    cx.listener(|_, _: &ClickEvent, _, cx| cx.quit()),
                    ui,
                    cx,
                )),
        )
    }

    fn docs_step(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> (AnyElement, Div) {
        (
            docs_view(&self.docs, ui, tr, cx),
            h_flex()
                .justify_end()
                .child(self.to_form("inst-docs-back", tr.back, ButtonKind::Secondary, ui, cx))
                .child(docs_button(
                    &self.docs,
                    ui,
                    tr,
                    |this: &mut Installer, _| this.accept(),
                    cx,
                )),
        )
    }

    /// Before the app or its data go: restore a backup, or keep Windows as it
    /// is. The only list of the window, the only one that scrolls.
    fn restore_step(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> (AnyElement, Div) {
        let p = ui.p;
        let mut choices = v_flex()
            .id("inst-backups")
            .size_full()
            .p_4()
            .gap_1()
            .overflow_y_scroll()
            .track_scroll(&self.backup_scroll);
        let only = self.step == Step::RestoreOnly;
        if !only {
            choices = choices.child(choice_row(
                "inst-restore-none",
                tr.inst_restore_none.to_string(),
                self.restore.is_none(),
                None,
                &p,
                cx,
            ));
        }
        for (index, backup) in self.backups.iter().enumerate() {
            let mut name = crate::backup_page::display_name(backup, tr);
            if backup.first {
                name = format!("{name} · {}", tr.backup_first_badge);
            }
            name = format!(
                "{name} · {}",
                settings_store::format_time(backup.created_unix)
            );
            choices = choices.child(choice_row(
                format!("inst-restore-{index}"),
                name,
                self.restore.as_ref() == Some(&backup.path),
                Some(backup.path.clone()),
                &p,
                cx,
            ));
        }
        let list = v_flex()
            .flex_1()
            .min_h_0()
            .rounded(px(R_PANEL))
            .border_1()
            .border_color(p.border)
            .bg(p.surface)
            .overflow_hidden()
            .child(scroll_frame("inst-backups", choices, &self.backup_scroll));
        let body = v_flex()
            .size_full()
            .gap_4()
            .child(list)
            .when(self.mode == Mode::Install && !only, |body| {
                body.child(self.import_card(ui, tr, cx))
            })
            .into_any_element();
        let actions = h_flex()
            .child(self.to_form("inst-restore-back", tr.back, ButtonKind::Secondary, ui, cx))
            .child(div().flex_1())
            .child(if only {
                button(
                    "inst-restore-only",
                    words::RESTORE[tr.at()],
                    Some(IconName::RotateCcw),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| this.restore_only(cx)),
                    ui,
                    cx,
                )
            } else {
                self.go_button(ui, tr, cx)
            });
        (body, actions)
    }

    /// A file to import in the new app, besides the backup of Windows above.
    fn import_card(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Div {
        let (p, at) = (ui.p, tr.at());
        let (about, wrong) = match &self.import {
            None => (words::IMPORT_TEXT[at].to_string(), false),
            Some(Ok((name, _))) => (words::IMPORT_CHOSEN[at].replace("{name}", name), false),
            Some(Err(reason)) => (reason.clone(), true),
        };
        let chosen = matches!(self.import, Some(Ok(_)));
        card(&p).flex_shrink_0().child(
            h_flex()
                .gap_4()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(words::IMPORT[at]),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(if wrong { p.danger_text } else { p.muted })
                                .child(about),
                        ),
                )
                .child(button(
                    "inst-import",
                    if chosen {
                        words::IMPORT_REMOVE[at]
                    } else {
                        words::IMPORT_PICK[at]
                    },
                    Some(if chosen {
                        IconName::X
                    } else {
                        IconName::FolderOpen
                    }),
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if chosen {
                            this.import = None;
                            cx.notify();
                        } else {
                            this.pick_import(cx);
                        }
                    }),
                    ui,
                    cx,
                )),
        )
    }

    fn kit_step(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> (AnyElement, Div) {
        let (p, at) = (ui.p, tr.at());
        let changes = self.kit.as_ref().map_or(0, |kit| kit.changes).to_string();
        let folder = afla_system::recovery::kit_dir().display().to_string();
        (
            card(&p)
                .child(
                    body_text(words::KIT_TEXT[at].replace("{n}", &changes), &p).text_color(p.text),
                )
                .child(body_text(
                    words::KIT_OFFLINE[at].replace("{folder}", &folder),
                    &p,
                ))
                .child(h_flex().child(link_button(
                    "inst-kit-github",
                    words::KIT_GITHUB[at],
                    Mark::Lucide(IconName::ExternalLink),
                    crate::links::KIT_HELP[at],
                    false,
                    tr.link_soon,
                    ui,
                    cx,
                )))
                .into_any_element(),
            h_flex()
                .justify_end()
                .child(self.to_form("inst-kit-back", tr.back, ButtonKind::Secondary, ui, cx))
                .child(button(
                    "inst-kit-use",
                    words::KIT_USE[at],
                    Some(IconName::ShieldCheck),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| this.use_kit(cx)),
                    ui,
                    cx,
                )),
        )
    }

    fn form(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> (AnyElement, Div) {
        let p = ui.p;
        let mut blocks = v_flex().gap_4();
        if self.mode == Mode::Install {
            blocks = blocks
                .child(self.choices(ui, tr, cx))
                .child(self.accept_row(ui, tr, cx));
        } else {
            blocks = blocks.child(self.removals(ui, tr, cx));
        }
        if self.removes_data() {
            blocks = blocks.child(
                h_flex()
                    .gap_2()
                    .items_start()
                    .child(
                        Icon::new(IconName::TriangleAlert)
                            .size(size_px(15.))
                            .mt_0p5()
                            .text_color(p.danger),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(p.danger)
                            .child(tr.inst_removes_everything),
                    ),
            );
        }
        let mut actions = h_flex();
        if self.mode == Mode::Install && self.existing.is_some() {
            actions = actions.child(button(
                "inst-to-uninstall",
                tr.inst_uninstall,
                Some(IconName::Trash),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.leave();
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        if self.mode == Mode::Uninstall && self.can_go_back {
            actions = actions.child(button(
                "inst-to-install",
                tr.back,
                None,
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.mode = Mode::Install;
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        if self.puts_back() && self.kit.as_ref().is_some_and(|kit| kit.changes > 0) {
            actions = actions.child(button(
                "inst-kit",
                words::KIT[tr.at()],
                Some(IconName::LifeBuoy),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.step = Step::Kit;
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        // An uninstall offers the backups after its Next button.
        if self.mode == Mode::Install && self.puts_back() && !self.backups.is_empty() {
            actions = actions.child(button(
                "inst-backup",
                tr.inst_restore_title,
                Some(IconName::RotateCcw),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.show_backups();
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        let actions = actions
            .child(div().flex_1())
            .child(self.go_button(ui, tr, cx));
        (blocks.into_any_element(), actions)
    }

    /// Install, Uninstall, or Next when the backups come before.
    fn go_button(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let ready = self.mode == Mode::Uninstall || self.accepted;
        let more = self.step == Step::Form && self.removes() && !self.backups.is_empty();
        let main = match self.mode {
            _ if more => words::NEXT[tr.at()],
            Mode::Install if self.updates() => words::UPDATE[tr.at()],
            Mode::Install => tr.inst_install,
            Mode::Uninstall => tr.inst_uninstall,
        };
        let unlocking = self.mode == Mode::Install
            && !ui.m.off()
            && self
                .unlocked_at
                .is_some_and(|at| at.elapsed() < ui.m.pick(UNLOCK_MS));
        if !ready {
            self.locked_button(main, ui, cx)
        } else if unlocking {
            self.unlocking_button(main, ui, cx)
        } else {
            button(
                "inst-go",
                main,
                more.then_some(IconName::ArrowRight),
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| this.go(cx)),
                ui,
                cx,
            )
        }
    }

    /// Install: where, and with what.
    fn choices(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Div {
        let p = ui.p;
        let target = install::target_folder(&self.folder);
        let note = if self.refused {
            div().text_color(p.danger).child(tr.inst_folder_refused)
        } else {
            div().text_color(p.dim).child(tr.inst_folder_note)
        };
        card(&p)
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(icon_badge(IconName::Folder, p.accent, 36., &p))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(tr.inst_folder),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(p.muted)
                                    .truncate()
                                    .child(target.display().to_string()),
                            ),
                    )
                    .child(button(
                        "inst-folder",
                        tr.inst_change,
                        Some(IconName::FolderOpen),
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.pick_folder(cx)),
                        ui,
                        cx,
                    )),
            )
            .child(note.text_xs())
            .child(div().h(px(1.)).w_full().bg(p.border))
            .child(tick_row(
                "inst-desktop",
                settings_texts::DESKTOP_TICK[tr.at()],
                None::<&str>,
                self.desktop_link,
                |this| this.desktop_link = !this.desktop_link,
                &p,
                cx,
            ))
            .when(self.existing.is_some(), |panel| {
                panel.child(tick_row(
                    "inst-clean",
                    tr.inst_clean,
                    Some(tr.inst_clean_desc),
                    self.clean,
                    |this| this.clean = !this.clean,
                    &p,
                    cx,
                ))
            })
    }

    /// Uninstall: what goes with the app.
    fn removals(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Div {
        let p = ui.p;
        let mut ticks = card(&p).child(tick_row(
            "inst-delete-data",
            tr.inst_delete_data,
            Some(tr.inst_delete_data_desc),
            self.delete_data,
            |this| this.delete_data = !this.delete_data,
            &p,
            cx,
        ));
        if let Some(download) = &self.download {
            ticks = ticks.child(tick_row(
                "inst-delete-download",
                tr.inst_delete_download,
                Some(
                    tr.inst_delete_download_desc
                        .replace("{path}", &download.path.display().to_string()),
                ),
                self.delete_download,
                |this| this.delete_download = !this.delete_download,
                &p,
                cx,
            ));
        }
        if let Some(kit) = &self.kit {
            let folder = afla_system::recovery::kit_dir().display().to_string();
            let desc = if self.delete_kit {
                kit_warning(tr, &self.point)
            } else {
                tr.inst_delete_kit_desc.replace("{folder}", &folder)
            };
            ticks = ticks.child(tick_row(
                "inst-delete-kit",
                tr.inst_delete_kit
                    .replace("{size}", &afla_core::format::bytes(kit.bytes)),
                Some(desc),
                self.delete_kit,
                |this| this.delete_kit = !this.delete_kit,
                &p,
                cx,
            ));
        }
        ticks
    }

    /// The legal texts (PRD §6.10): the row that opens them, ticked once they
    /// are accepted, and then cleared at will. Pressing Install before makes it pulse red.
    fn accept_row(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let (p, m, at) = (ui.p, ui.m, tr.at());
        let open = cx.listener(|this: &mut Self, _: &ClickEvent, _, cx| {
            this.step = Step::Docs;
            cx.notify();
        });
        // Until they are accepted, the button is the next thing to press.
        let (state, label, kind) = if self.accepted {
            (
                words::DOCS_ACCEPTED,
                words::DOCS_READ,
                ButtonKind::Secondary,
            )
        } else {
            (words::DOCS_TO_READ, words::DOCS_OPEN, ButtonKind::Primary)
        };
        let row = card(&p).child(
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    h_flex()
                        .id("inst-accept")
                        .flex_1()
                        .min_w_0()
                        .gap_3()
                        .items_center()
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.tick_docs();
                            cx.notify();
                        }))
                        .child(check_box(self.accepted, &p))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(words::DOCS_ROW[at]),
                                )
                                .child(div().text_xs().text_color(p.dim).child(state[at])),
                        ),
                )
                .child(button(
                    "inst-docs",
                    label[at],
                    Some(IconName::FileText),
                    kind,
                    open,
                    ui,
                    cx,
                )),
        );
        // With animations off the row just stays marked until it is accepted.
        if m.off() && !self.accepted && self.nudged_at.is_some() {
            return row
                .border_color(p.accent)
                .bg(tint(p.surface, p.accent, 0.08))
                .into_any_element();
        }
        let pulsing = !self.accepted
            && !m.off()
            && self
                .nudged_at
                .is_some_and(|at| at.elapsed() < m.ms(ACCEPT_PULSE_MS));
        if !pulsing {
            return row.into_any_element();
        }
        row.with_animation(
            id2("inst-pulse", &self.nudges.to_string()),
            Animation::new(m.ms(ACCEPT_PULSE_MS)),
            move |row, t| {
                // Two pulses, the second a little weaker.
                let a = (0.5 - 0.5 * (t * 4. * std::f32::consts::PI).cos()) * (1. - 0.4 * t);
                row.border_color(tint(p.surface, p.accent, 0.9 * a))
                    .bg(tint(p.surface, p.accent, 0.08 * a))
                    .shadow(vec![glow_shadow(
                        p.accent.opacity(0.45 * a * p.glow_factor),
                        24.,
                        false,
                    )])
            },
        )
        .into_any_element()
    }

    /// Install before the notice is accepted: a dim button with a lock. It
    /// does not glow and does not install; pressing it only calls attention to
    /// the box to tick.
    fn locked_button(&self, label: &'static str, ui: &Ui, cx: &mut Context<Self>) -> AnyElement {
        let p = ui.p;
        h_flex()
            .id("inst-go")
            .flex_shrink_0()
            .items_center()
            .gap_2()
            .h(size_px(34.))
            .px_4()
            .rounded(px(R_CONTROL))
            .border_1()
            .border_color(p.border)
            .bg(p.raised)
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.dim)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.nudge_accept();
                cx.notify();
            }))
            .child(
                Icon::new(IconName::Lock)
                    .size(size_px(15.))
                    .text_color(p.dim),
            )
            .child(label)
            .into_any_element()
    }

    /// The Install button just after the box was ticked: already red and
    /// clickable, its lock opens and then shrinks away.
    fn unlocking_button(&self, label: &'static str, ui: &Ui, cx: &mut Context<Self>) -> AnyElement {
        let p = ui.p;
        let element = h_flex()
            .id("inst-go")
            .flex_shrink_0()
            .items_center()
            .h(size_px(34.))
            .px_4()
            .rounded(px(R_CONTROL))
            .border_1()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.on_accent)
            .cursor_pointer()
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.go(cx)))
            .child(unlocking_lock(self.unlocks, p.on_accent, ui.m))
            .child(label);
        glow(
            element,
            "inst-go",
            GlowKind::Fill,
            Rest {
                bg: p.accent_fill,
                border: p.accent_fill,
                shadow: Vec::new(),
            },
            ui,
            cx,
        )
    }

    /// The whole window while it works: the emblem takes its color from the
    /// bottom as the ring closes around it, then a wave of light brings the
    /// name in and the app opens. A removal goes the other way.
    fn stage(&self, ui: &Ui, tr: &'static Tr) -> AnyElement {
        const RING: f32 = 220.;
        const EMBLEM: f32 = 230.;
        let (p, m, at) = (ui.p, ui.m, tr.at());
        let (progress, end) = self.show.look(m);
        let removing = self.mode == Mode::Uninstall;
        // The first, quick part of the end.
        let landed = ease_out_strong((end / 0.45).min(1.));
        // The color of the emblem and of the ring: full at the end, or gone.
        let charge = if removing { 1. - progress } else { progress };
        let waves = if m.full() && !removing { end } else { 0. };
        let ring = canvas(
            |_, _, _| {},
            move |area, _, window, _| {
                let center = area.center();
                let arc = |radius: f32, turn: f32, width: f32| {
                    let steps = ((140. * turn).ceil() as usize).max(2);
                    let mut path = PathBuilder::stroke(px(width));
                    for step in 0..=steps {
                        let angle = std::f32::consts::TAU * turn * step as f32 / steps as f32
                            - std::f32::consts::FRAC_PI_2;
                        let to = point(
                            center.x + px(radius * angle.cos()),
                            center.y + px(radius * angle.sin()),
                        );
                        if step == 0 {
                            path.move_to(to);
                        } else {
                            path.line_to(to);
                        }
                    }
                    path.build().ok()
                };
                let radius = f32::from(area.size.width) / 2. - 40.;
                let mut paint = |path: Option<Path>, color: Hsla| {
                    if let Some(path) = path {
                        window.paint_path(path, color);
                    }
                };
                let rest = 1. - landed;
                paint(arc(radius, 1., 3.), p.track.opacity(rest));
                if charge > 0.005 {
                    // A soft light around the line, then the line.
                    for (width, alpha) in [(16., 0.06), (10., 0.10), (6., 0.18)] {
                        let color = p.accent.opacity(alpha * rest * p.glow_factor.min(1.));
                        paint(arc(radius, charge, width), color);
                    }
                    paint(arc(radius, charge, 3.), p.accent.opacity(rest));
                }
                // Two waves leave the ring, one after the other.
                for wait in [0., 0.14] {
                    let t = ((waves - wait) / 0.6).clamp(0., 1.);
                    if t > 0. && t < 1. {
                        let away = ease_out(t);
                        let color = p.accent.opacity(0.5 * (1. - t));
                        paint(arc(radius + 150. * away, 1., 3. - 2. * t), color);
                    }
                }
            },
        )
        .absolute()
        .size_full();
        let emblem = |opacity: f32| {
            img(crate::app::emblem())
                .size(size_px(EMBLEM))
                .flex_shrink_0()
                .opacity(opacity)
        };
        // The dim emblem, and over it the lit part, which rises from below:
        // the picture stays still while the box around it grows. Its drawing
        // is only the middle half of the picture.
        let lit = EMBLEM * (0.25 + 0.47 * charge);
        let filled = div()
            .absolute()
            .bottom_0()
            .left_0()
            .w(size_px(EMBLEM))
            .h(size_px(lit))
            .overflow_hidden()
            .child(emblem(1.).absolute().bottom_0().left_0());
        let logo_width = 300. * (0.86 + 0.14 * landed);
        let middle = div()
            .relative()
            .size(size_px(RING + 80.))
            .flex()
            .items_center()
            .justify_center()
            .child(ring)
            .child(
                div()
                    .relative()
                    .size(size_px(EMBLEM))
                    .opacity(if removing { 1. } else { 1. - landed })
                    .child(emblem(0.16))
                    .child(filled),
            )
            .when(!removing && landed > 0., |middle| {
                middle.child(
                    div()
                        .absolute()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            img(crate::app::home_logo())
                                .w(size_px(logo_width))
                                .h(size_px(logo_width / LOGO_RATIO))
                                .opacity(landed),
                        ),
                )
            });
        let (title, text) = match (end > 0., removing) {
            (true, false) => (words::READY[at].to_string(), words::OPENING[at]),
            (true, true) => (words::REMOVED[at].to_string(), words::REMOVED_TEXT[at]),
            (false, _) => {
                // What the ring shows, not the work, which may be ahead.
                let stage = STAGES
                    .iter()
                    .position(|end| progress < *end)
                    .unwrap_or(STAGES.len() - 1);
                let list = if removing {
                    words::REMOVING
                } else {
                    words::INSTALLING
                };
                (format!("{:.0}%", progress * 100.), list[stage][at])
            }
        };
        v_flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap_5()
            .bg(linear_gradient(
                180.,
                linear_color_stop(p.background, 0.35),
                linear_color_stop(tint(p.background, p.accent, 0.12 * charge), 1.),
            ))
            .child(middle)
            .child(
                v_flex()
                    .items_center()
                    .gap_1()
                    .child(
                        div()
                            .text_size(text_px(26.))
                            .line_height(text_px(32.))
                            .font_weight(FontWeight::BOLD)
                            .child(title),
                    )
                    .child(div().text_sm().text_color(p.muted).child(text)),
            )
            .into_any_element()
    }
}

/// The lock in front of the label: closed, it opens, then fades and shrinks
/// to nothing, so the label ends where it would be without a lock.
fn unlocking_lock(seq: u32, color: Hsla, m: Motion) -> AnyElement {
    const ICON: f32 = 15.;
    const GAP: f32 = 8.;
    let key = seq.to_string();
    let duration = m.pick(UNLOCK_MS);
    // 0 -> 1 between `from` and `to` (shares of the animation).
    fn between(t: f32, from: f32, to: f32) -> f32 {
        ((t - from) / (to - from)).clamp(0., 1.)
    }
    let icon = |name: IconName, id: &'static str, opacity: fn(f32) -> f32| {
        div()
            .absolute()
            .top_0()
            .left_0()
            .child(Icon::new(name).size(size_px(ICON)).text_color(color))
            .with_animation(id2(id, &key), Animation::new(duration), move |icon, t| {
                icon.opacity(opacity(t))
            })
    };
    div()
        .relative()
        .flex_shrink_0()
        .h(size_px(ICON))
        .overflow_hidden()
        .child(icon(IconName::Lock, "inst-lock-closed", |t| {
            (1. - between(t, 0.3, 0.5)) * (1. - between(t, 0.7, 1.))
        }))
        .child(icon(IconName::LockOpen, "inst-lock-open", |t| {
            between(t, 0.3, 0.5) * (1. - between(t, 0.7, 1.))
        }))
        .with_animation(
            id2("inst-lock-slot", &key),
            Animation::new(duration),
            |slot, t| slot.w(size_px((ICON + GAP) * (1. - ease_out(between(t, 0.7, 1.))))),
        )
        .into_any_element()
}

/// A tick box with its label (and a line under it); a click toggles it.
fn tick_row(
    key: &'static str,
    label: impl Into<SharedString>,
    desc: Option<impl Into<SharedString>>,
    on: bool,
    toggle: fn(&mut Installer),
    p: &Palette,
    cx: &mut Context<Installer>,
) -> AnyElement {
    h_flex()
        .id(key)
        .gap_3()
        .items_start()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            toggle(this);
            cx.notify();
        }))
        .child(check_box(on, p).mt_0p5())
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().text_sm().text_color(p.text).child(label.into()))
                .children(desc.map(|desc| div().text_xs().text_color(p.dim).child(desc.into()))),
        )
        .into_any_element()
}

/// One choice of the backup to restore (`None`: none).
fn choice_row(
    key: impl Into<SharedString>,
    label: String,
    selected: bool,
    value: Option<PathBuf>,
    p: &Palette,
    cx: &mut Context<Installer>,
) -> AnyElement {
    h_flex()
        .id(ElementId::Name(key.into()))
        .gap_3()
        .py_1()
        .items_center()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.restore = value.clone();
            cx.notify();
        }))
        .child(check_mark(selected, p))
        .child(div().text_sm().text_color(p.text).child(label))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{
        Mode, PointState, elevated_step, kept_restore, kit_warning, puts_back, removes_app,
    };
    use crate::settings_store::BackupFile;
    use afla_system::recovery::RestorePoint;
    use std::path::PathBuf;

    fn backup(path: &str) -> BackupFile {
        BackupFile {
            path: PathBuf::from(path),
            created_unix: 0,
            size: 0,
            presets: 0,
            tweaks: 0,
            auto: false,
            name: None,
            first: false,
        }
    }

    #[test]
    fn back_keeps_the_chosen_backup_only_while_it_is_listed() {
        let chosen = PathBuf::from(r"C:\data\backups\first.json");
        let listed = [
            backup(r"C:\data\backups\first.json"),
            backup(r"C:\data\backups\b.json"),
        ];
        assert_eq!(
            kept_restore(Some(chosen.clone()), &listed),
            Some(chosen.clone())
        );
        // Deleted with the data by a failed clean install: "None" is chosen,
        // so the retry doesn't check a file that is gone.
        assert_eq!(kept_restore(Some(chosen.clone()), &[]), None);
        let other = [backup(r"C:\data\backups\b.json")];
        assert_eq!(kept_restore(Some(chosen), &other), None);
        // "None" stays "None".
        assert_eq!(kept_restore(None, &listed), None);
    }

    #[test]
    fn the_backup_is_checked_only_when_the_app_goes() {
        // An uninstall always offers and restores the chosen backup.
        assert!(puts_back(Mode::Uninstall, true) && puts_back(Mode::Install, false));
        assert!(!puts_back(Mode::Install, true));
        assert!(removes_app(Mode::Uninstall, false, false));
        assert!(removes_app(Mode::Uninstall, false, true));
        assert!(removes_app(Mode::Uninstall, true, true));
        // A clean install over an installed copy removes it first.
        assert!(removes_app(Mode::Install, true, true));
        // Nothing to remove: the preselected backup is neither shown nor
        // checked, so it can't stop a plain install or update.
        assert!(!removes_app(Mode::Install, true, false));
        assert!(!removes_app(Mode::Install, false, true));
        assert!(!removes_app(Mode::Install, false, false));
    }

    #[test]
    fn windows_asks_once_for_the_copy_and_the_kit_together() {
        for fresh in [false, true] {
            let step = |protected, delete_kit, kit| {
                elevated_step(Mode::Uninstall, fresh, protected, delete_kit, kit)
            };
            assert_eq!(step(false, false, true), None);
            assert_eq!(step(true, false, true), Some(false));
            assert_eq!(step(false, true, true), Some(true));
            assert_eq!(step(true, true, true), Some(true));
            // Ticked, but no kit left: nothing to delete.
            assert_eq!(step(false, true, false), None);
        }
    }

    #[test]
    fn pro_without_the_prompt_goes_with_a_clean_install_and_never_with_an_update() {
        let step = |fresh, protected| elevated_step(Mode::Install, fresh, protected, true, true);
        assert_eq!(step(true, true), Some(false));
        assert_eq!(step(true, false), None);
        assert_eq!(step(false, true), None);
    }

    #[test]
    fn the_kit_warning_never_claims_no_point_it_could_not_read() {
        let tr = &crate::i18n::IT;
        let unreadable = PointState::from_read(Err("Accesso negato".into()));
        assert_eq!(unreadable, PointState::Unreadable);
        let text = kit_warning(tr, &unreadable);
        assert!(text.contains(tr.inst_point_unreadable));
        assert!(!text.contains(tr.inst_point_none));
        assert!(!text.contains("{point}"));
        assert!(kit_warning(tr, &PointState::from_read(Ok(None))).contains(tr.inst_point_none));
        let found = PointState::from_read(Ok(Some(RestorePoint {
            sequence: 9,
            description: "AFLA TWEAKS - prima di X".into(),
            created: "2026-12-20 10:30".into(),
        })));
        let text = kit_warning(tr, &found);
        assert!(text.contains("AFLA TWEAKS - prima di X") && text.contains("2026-12-20 10:30"));
        assert!(!text.contains('{'));
    }
}
