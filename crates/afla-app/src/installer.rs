//! The installer and the uninstaller (PRD §6.13, TRD §10): the same program,
//! started from outside its install folder or with `--uninstall`. Its own small
//! window, apart from the app: nothing here starts the schedule, the update
//! check or the Internet.
//!
//! Clean install and full uninstall close the app first and delete every file
//! it made (the author's rule of 2/12/2026). Before the data goes, the user
//! may restore a backup (the "Original" one is picked first) or keep Windows
//! as it is.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::theme::Palette;
use afla_core::home::LOGO_RATIO;
use afla_system::install;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::i18n::Tr;
use crate::i18n::settings as texts;
use crate::links;
use crate::motion::{ACCEPT_PULSE_MS, Motion, UNLOCK_MS, ease_out};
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
pub const LEGAL_VERSION: u32 = 3;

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

/// The installed app removes what an update left behind.
pub fn tidy_after_update() {
    if let Ok(exe) = std::env::current_exe()
        && install::is_installed_copy(&exe)
        && let Some(folder) = exe.parent()
    {
        install::remove_old_program(folder);
    }
}

/// Whether this run removes the installed app, so the chosen backup is offered
/// and restored first: an uninstall, or a clean install over an installed copy.
fn removes_app(mode: Mode, clean: bool, installed: bool) -> bool {
    mode == Mode::Uninstall || (clean && installed)
}

/// Whether the uninstall needs Windows' prompt first, and if so whether the
/// emergency kit goes in the same elevated step: `Some(with_kit)`.
fn elevated_step(mode: Mode, protected: bool, delete_kit: bool, kit: bool) -> Option<bool> {
    let with_kit = delete_kit && kit;
    (mode == Mode::Uninstall && (protected || with_kit)).then_some(with_kit)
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
    /// Another copy of the app is open: close it?
    AppOpen,
    /// It did not close by itself: end it?
    StillOpen,
    Working,
    Failed(String),
}

pub struct Installer {
    mode: Mode,
    step: Step,
    /// The folder the user picked (the app goes in "AFLA TWEAKS" inside it).
    folder: PathBuf,
    /// The installed copy's folder, if there is one.
    existing: Option<PathBuf>,
    /// Uninstall only: the Pro mode's protected copy and its task are there,
    /// so removing them needs the administrator.
    protected: bool,
    accepted: bool,
    /// The whole legal notice is open.
    legal_shown: bool,
    /// How many times the notice was ticked, and when the last time was: the
    /// lock of the Install button opens and goes away (`unlocking_button`).
    unlocks: u32,
    unlocked_at: Option<Instant>,
    /// How many times Install was pressed before ticking, and when the last
    /// time was: the unticked box pulses red.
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
    /// Uninstall: the emergency kit, when it still puts system changes back.
    kit: Option<afla_system::recovery::KitState>,
    delete_kit: bool,
    point: PointState,
    /// The backup restored before removing (`None`: Windows stays as it is).
    restore: Option<PathBuf>,
    backups: Vec<BackupFile>,
    /// The folder was refused: the proposed one came back.
    refused: bool,
    hover: Hover,
    scroll: ScrollHandle,
}

impl HoverHost for Installer {
    fn hover_mut(&mut self) -> &mut Hover {
        &mut self.hover
    }
}

/// Opens the installer's window, in the middle of `display` (the main
/// screen when none: development builds pass AFLA_DEV_DISPLAY).
pub fn open(mode: Mode, display: Option<DisplayId>, cx: &mut App) {
    let bounds = WindowBounds::centered(display, size(px(760.), px(720.)), cx);
    let mut titlebar = TitleBar::title_bar_options();
    titlebar.title = Some("AFLA TWEAKS".into());
    let options = WindowOptions {
        window_bounds: Some(bounds),
        display_id: display,
        titlebar: Some(titlebar),
        window_min_size: Some(size(px(560.), px(520.))),
        ..Default::default()
    };
    let existing = install::installed_folder();
    let backups = settings_store::list_backups();
    let restore = backups
        .iter()
        .find(|backup| backup.first)
        .map(|backup| backup.path.clone());
    // For both modes: the installer's Uninstall button switches to the
    // uninstall without opening the window again.
    let protected = afla_system::protected::task_exists();
    let download = install::recorded_download().filter(|download| download.path.exists());
    let kit = afla_system::recovery::kit_state();
    let read_point = kit.is_some();
    gpui_kit::open_window(options, cx, move |_, cx| {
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
            Installer {
                mode,
                step: Step::Form,
                // Over an installed copy the same folder is proposed.
                folder: existing
                    .clone()
                    .or_else(install::default_folder)
                    .unwrap_or_default(),
                existing,
                protected,
                accepted: false,
                legal_shown: false,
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
                restore,
                backups,
                refused: false,
                hover: Hover::default(),
                scroll: ScrollHandle::new(),
            }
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
    /// The box of the legal notice: ticking it unlocks Install.
    fn toggle_accept(&mut self) {
        self.accepted = !self.accepted;
        if self.accepted {
            self.unlocks += 1;
            self.unlocked_at = Some(Instant::now());
            self.nudged_at = None;
        }
    }

    /// Install was pressed while locked: the box to tick pulses.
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

    /// The main button: first the other copies of the app close.
    fn go(&mut self, cx: &mut Context<Self>) {
        if self.mode == Mode::Install {
            let target = install::target_folder(&self.folder);
            if install::check_writable(&target).is_err() {
                self.folder = install::default_folder().unwrap_or_default();
                self.refused = true;
                cx.notify();
                return;
            }
        }
        // Whether the chosen backup can be restored here, before any copy is
        // asked to close and before the protected copy goes: the installer has
        // no resident, so administrator optimizations can't be put back from
        // here (0.2 block 7). The reason shows instead; nothing has changed.
        if removes_app(self.mode, self.clean, self.existing.is_some())
            && let Some(path) = &self.restore
            && let Err(reason) = settings_store::check_restore(cx, path)
        {
            self.step = Step::Failed(reason);
            cx.notify();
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
        self.step = Step::Working;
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

    /// Does the job; on success the process ends here (nothing may write in
    /// the data folder after it is deleted).
    fn work(&mut self, cx: &mut Context<Self>) {
        self.step = Step::Working;
        // The protected copy in Program Files and its task, and the kit if
        // ticked, go first, with the administrator (Windows asks once more):
        // a "No" there leaves everything as it was. Off the window's thread:
        // waiting there for Windows' answer pumps messages and GPUI breaks.
        if let Some(with_kit) = elevated_step(
            self.mode,
            self.protected,
            self.delete_kit,
            self.kit.is_some(),
        ) {
            // The kit keeps the originals the app restores from: the chosen
            // backup goes back before it, so a failed restore leaves the app
            // installed with its kit.
            if with_kit && let Some(path) = self.restore.clone() {
                if let Err(error) = settings_store::restore_backup_checked(cx, &path) {
                    self.step = Step::Failed(error);
                    cx.notify();
                    return;
                }
                self.restore = None;
            }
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
                    Ok(false) => {
                        this.step =
                            Step::Failed(crate::i18n::tr(cx).perm_protected_cancelled.into());
                        cx.notify();
                    }
                    Err(error) => {
                        this.step = Step::Failed(error);
                        cx.notify();
                    }
                });
            })
            .detach();
            return;
        }
        let result = match self.mode {
            Mode::Install => self.install(cx),
            Mode::Uninstall => self.uninstall(cx),
        };
        match result {
            Ok(()) => std::process::exit(0),
            Err(error) => {
                self.step = Step::Failed(error);
                cx.notify();
            }
        }
    }

    /// Restores the chosen backup, removes the app from Windows, and deletes
    /// the old program's files right away (it no longer runs).
    fn remove_existing(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        if let Some(path) = self.restore.clone() {
            settings_store::restore_backup_checked(cx, &path)?;
            // Restored: a retry after a later failure neither checks nor
            // restores it again (the data deletion may have taken it).
            self.restore = None;
        }
        install::unregister()?;
        if let Some(old) = &self.existing {
            let files = install::program_files(old);
            for file in &files.files {
                let _ = std::fs::remove_file(file);
            }
            for folder in &files.if_empty {
                let _ = std::fs::remove_dir(folder);
            }
        }
        Ok(())
    }

    fn install(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let target = install::target_folder(&self.folder);
        let data = settings_store::data_dir();
        if self.clean && self.existing.is_some() {
            self.remove_existing(cx)?;
            if let Some(dir) = &data
                && dir.exists()
            {
                std::fs::remove_dir_all(dir).map_err(|error| error.to_string())?;
            }
        }
        let program = install::copy_program(&exe, &target)?;
        // A development build runs from the build folder, not a download:
        // the uninstaller must never offer to delete it.
        let source = (!cfg!(debug_assertions)).then_some(exe.as_path());
        install::register(&target, env!("CARGO_PKG_VERSION"), source)?;
        // The app works without it, and Start and Settings can make it later:
        // a desktop that can't be written never stops the installation.
        let old = self
            .existing
            .as_ref()
            .map(|old| old.join(install::EXE_NAME));
        if let Err(error) =
            install::settle_desktop_link(&program, old.as_deref(), self.desktop_link)
        {
            eprintln!("Desktop shortcut not made: {error}");
        }
        // A different folder than before: the old program goes.
        if let Some(old) = &self.existing
            && !self.clean
            && old.to_string_lossy().to_lowercase() != target.to_string_lossy().to_lowercase()
        {
            for file in install::program_files(old).files {
                let _ = std::fs::remove_file(file);
            }
            let _ = std::fs::remove_dir(old);
        }
        crate::legal::save_acceptance();
        install::start(&program)
    }

    fn uninstall(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let folder = self.existing.clone();
        if let Some(path) = self.restore.clone() {
            settings_store::restore_backup_checked(cx, &path)?;
            // Restored: a retry after a later failure doesn't restore it again.
            self.restore = None;
        }
        install::unregister()?;
        let mut leftover = match &folder {
            Some(folder) => install::program_files(folder),
            None => install::Leftover::default(),
        };
        if self.delete_data
            && let Some(dir) = settings_store::data_dir()
        {
            leftover.trees.push(dir);
        }
        // Checked now, not when the window opened: only the same file goes.
        if self.delete_download
            && let Some(file) = self.download.as_ref().and_then(install::unchanged_download)
        {
            leftover.files.push(file);
        }
        install::delete_after_exit(&leftover)
    }
}

impl Render for Installer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let tr = crate::i18n::tr(cx);
        let m = Motion::of(cx);
        self.hover.set_motion(m);
        // Development builds only: AFLA_DEV_INSTALLER_ACCEPTED=1 ticks the box 1.5 s
        // after the first frame, so the lock animation can be captured.
        if crate::app::dev_env("AFLA_DEV_INSTALLER_ACCEPTED").is_some() && !self.accepted {
            static FIRST: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
            if FIRST.get_or_init(Instant::now).elapsed() > Duration::from_millis(1500) {
                self.toggle_accept();
            } else {
                window.request_animation_frame();
            }
        }
        if self.hover.animating() {
            window.request_animation_frame();
        }
        let ui = Ui {
            p,
            m,
            hover: self.hover.clone(),
            scroll: self.scroll.clone(),
        };
        let title = match self.mode {
            Mode::Install => tr.inst_title_install,
            Mode::Uninstall => tr.inst_title_uninstall,
        };
        let body: Vec<AnyElement> = match self.step.clone() {
            Step::Form => self.form(&ui, tr, cx),
            Step::AppOpen => vec![self.question(
                tr.inst_open_title,
                tr.inst_open_desc,
                tr.inst_close,
                false,
                &ui,
                tr,
                cx,
            )],
            Step::StillOpen => vec![self.question(
                tr.inst_still_open,
                tr.inst_still_open_desc,
                tr.inst_force,
                true,
                &ui,
                tr,
                cx,
            )],
            Step::Working => vec![
                card(&p)
                    .child(body_text(tr.inst_working, &p))
                    .into_any_element(),
            ],
            // Back returns to the choices, to change them or try again, with
            // the backups read again (a failed run may have deleted some);
            // Close ends the installer. The installed copy is not looked up
            // again: after a failed clean install it may be unregistered
            // already, and the retry must still delete the data.
            Step::Failed(error) => vec![
                card(&p)
                    .child(body_text(format!("{} {error}", tr.inst_failed), &p))
                    .child(
                        h_flex()
                            .gap_3()
                            .justify_end()
                            .flex_wrap()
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
                                &ui,
                                cx,
                            ))
                            .child(button(
                                "inst-failed-close",
                                tr.close,
                                None,
                                ButtonKind::Primary,
                                cx.listener(|_, _: &ClickEvent, _, cx| cx.quit()),
                                &ui,
                                cx,
                            )),
                    )
                    .into_any_element(),
            ],
        };
        let subtitle = if self.mode == Mode::Uninstall && self.protected {
            tr.inst_subtitle_protected
        } else {
            tr.inst_subtitle
        };
        let logo = |height: f32| {
            img(crate::app::home_logo())
                .h(size_px(height))
                .w(size_px(height * LOGO_RATIO))
                .flex_shrink_0()
        };
        let mut blocks = vec![
            h_flex()
                .gap_5()
                .items_center()
                .child(logo(58.))
                .child(page_header(title, subtitle, &p).flex_1().min_w_0())
                .into_any_element(),
        ];
        blocks.extend(body);
        v_flex()
            .size_full()
            .bg(p.background)
            .text_color(p.text)
            .child(
                TitleBar::new().child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(logo(16.))
                        .child(div().text_sm().child("AFLA TWEAKS")),
                ),
            )
            .child(div().flex_1().min_h_0().child(page(
                "installer",
                Some(680.),
                blocks,
                &ui.scroll,
            )))
    }
}

impl Installer {
    #[allow(clippy::too_many_arguments)]
    fn question(
        &self,
        title: &'static str,
        text: &'static str,
        yes: &'static str,
        force: bool,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        card(&p)
            .child(
                v_flex()
                    .gap_4()
                    .child(section_title(title))
                    .child(body_text(text, &p))
                    .child(
                        h_flex()
                            .gap_3()
                            .justify_end()
                            .child(button(
                                "inst-cancel",
                                tr.inst_cancel,
                                None,
                                ButtonKind::Secondary,
                                cx.listener(|this, _: &ClickEvent, _, cx| {
                                    this.step = Step::Form;
                                    cx.notify();
                                }),
                                ui,
                                cx,
                            ))
                            .child(button(
                                "inst-close",
                                yes,
                                None,
                                if force {
                                    ButtonKind::Danger
                                } else {
                                    ButtonKind::Primary
                                },
                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    this.close_copies(force, cx)
                                }),
                                ui,
                                cx,
                            )),
                    ),
            )
            .into_any_element()
    }

    fn form(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let p = ui.p;
        let mut blocks = Vec::new();
        if self.mode == Mode::Install {
            let target = install::target_folder(&self.folder);
            let mut folder = v_flex()
                .gap_3()
                .child(section_title(tr.inst_folder))
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_sm()
                                .text_color(p.text)
                                .child(target.display().to_string()),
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
                .child(div().text_xs().text_color(p.dim).child(tr.inst_folder_note));
            if self.refused {
                folder = folder.child(
                    div()
                        .text_sm()
                        .text_color(p.danger)
                        .child(tr.inst_folder_refused),
                );
            }
            folder = folder.child(tick_row(
                "inst-desktop",
                texts::DESKTOP_TICK[tr.at()],
                None::<&str>,
                self.desktop_link,
                |this| this.desktop_link = !this.desktop_link,
                &p,
                cx,
            ));
            blocks.push(card(&p).child(folder).into_any_element());
            if let Some(existing) = &self.existing {
                blocks.push(
                    card(&p)
                        .child(
                            v_flex()
                                .gap_3()
                                .child(section_title(tr.inst_found))
                                .child(body_text(existing.display().to_string(), &p))
                                .child(tick_row(
                                    "inst-clean",
                                    tr.inst_clean,
                                    Some(tr.inst_clean_desc),
                                    self.clean,
                                    |this| this.clean = !this.clean,
                                    &p,
                                    cx,
                                )),
                        )
                        .into_any_element(),
                );
            }
        } else {
            let mut ticks = v_flex().gap_4().child(tick_row(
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
                ticks = ticks.child(tick_row(
                    "inst-delete-kit",
                    tr.inst_delete_kit
                        .replace("{size}", &afla_core::format::bytes(kit.bytes)),
                    Some(tr.inst_delete_kit_desc.replace("{folder}", &folder)),
                    self.delete_kit,
                    |this| this.delete_kit = !this.delete_kit,
                    &p,
                    cx,
                ));
                if self.delete_kit {
                    ticks = ticks.child(
                        div()
                            .text_sm()
                            .text_color(p.danger)
                            .child(kit_warning(tr, &self.point)),
                    );
                }
            }
            blocks.push(card(&p).child(ticks).into_any_element());
        }
        // Before the app or its data go: restore a backup, or keep Windows as it is.
        let removing = removes_app(self.mode, self.clean, self.existing.is_some());
        if removing {
            let mut choices = v_flex()
                .gap_2()
                .child(section_title(tr.inst_restore_title))
                .child(
                    div()
                        .text_xs()
                        .text_color(p.dim)
                        .child(tr.inst_restore_desc),
                )
                .child(choice_row(
                    "inst-restore-none",
                    tr.inst_restore_none.to_string(),
                    self.restore.is_none(),
                    None,
                    &p,
                    cx,
                ));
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
            blocks.push(card(&p).child(choices).into_any_element());
        }
        if self.removes_data() {
            blocks.push(
                card(&p)
                    .child(body_text(tr.inst_removes_everything, &p))
                    .into_any_element(),
            );
        }
        if self.mode == Mode::Install {
            blocks.push(self.legal(ui, tr, cx));
        }
        let ready = self.mode == Mode::Uninstall || self.accepted;
        let main = match self.mode {
            Mode::Install => tr.inst_install,
            Mode::Uninstall => tr.inst_uninstall,
        };
        let mut actions = h_flex().gap_3().items_center();
        if self.mode == Mode::Install && self.existing.is_some() {
            actions = actions.child(button(
                "inst-to-uninstall",
                tr.inst_uninstall,
                Some(IconName::Trash),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.mode = Mode::Uninstall;
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        actions = actions.child(div().flex_1());
        let locked = self.mode == Mode::Install && !ready;
        let unlocking = self.mode == Mode::Install
            && ready
            && !ui.m.off()
            && self
                .unlocked_at
                .is_some_and(|at| at.elapsed() < ui.m.pick(UNLOCK_MS));
        actions = actions.child(if locked {
            self.locked_button(main, ui, cx)
        } else if unlocking {
            self.unlocking_button(main, ui, cx)
        } else {
            // With animations off the lock just shows as open, and stays.
            let icon = (self.mode == Mode::Install && ui.m.off()).then_some(IconName::LockOpen);
            button(
                "inst-go",
                main,
                icon,
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| this.go(cx)),
                ui,
                cx,
            )
        });
        blocks.push(actions.into_any_element());
        blocks
    }

    /// The legal notice (PRD §6.10): the box that must be ticked, and the
    /// whole text only once asked for (the user's request, 23/12/2026).
    fn legal(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let p = ui.p;
        let link = |id: &'static str, label: &'static str| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .cursor_pointer()
                .underline()
                .text_xs()
                .text_color(p.text)
                .child(label)
        };
        let read = if self.legal_shown {
            texts::LEGAL_HIDE
        } else {
            texts::LEGAL_READ
        };
        card(&p)
            .gap_3()
            .child(self.accept_row(ui, tr, cx))
            .child(
                h_flex().child(link("inst-legal-read", read[tr.at()]).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.legal_shown = !this.legal_shown;
                        cx.notify();
                    },
                ))),
            )
            .when(self.legal_shown, |panel| {
                panel
                    .child(
                        div()
                            .text_xs()
                            .line_height(relative(1.5))
                            .text_color(p.muted)
                            .child(tr.inst_legal),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_x_1()
                            .text_xs()
                            .text_color(p.dim)
                            .child(tr.inst_license)
                            .child(link("inst-license-link", tr.inst_license_link).on_click(
                                |_, _, cx| {
                                    if let Some(url) = links::LICENSE {
                                        cx.open_url(url);
                                    }
                                },
                            )),
                    )
            })
            .into_any_element()
    }

    /// The tick box of the legal notice. Pressing Install before ticking it
    /// makes it pulse red.
    fn accept_row(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let (p, m) = (ui.p, ui.m);
        // The padding gives the pulse room; the negative margin keeps the box
        // where it was. The fill is opaque so the glow stays outside.
        let row = div()
            .mx(px(-8.))
            .px_2()
            .py_1p5()
            .rounded(px(R_INNER))
            .border_1()
            .border_color(p.surface)
            .bg(p.surface)
            .child(tick_row(
                "inst-accept",
                tr.inst_accept,
                None::<&str>,
                self.accepted,
                |this| this.toggle_accept(),
                &p,
                cx,
            ));
        // With animations off the box just stays marked until it is ticked.
        if m.off() && !self.accepted && self.nudged_at.is_some() {
            return row
                .border_color(p.accent)
                .bg(tint(p.surface, p.accent, 0.08))
                .shadow(vec![glow_shadow(
                    p.accent.opacity(0.3 * p.glow_factor),
                    24.,
                    false,
                )])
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
    use super::{Mode, PointState, elevated_step, kept_restore, kit_warning, removes_app};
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
        assert_eq!(elevated_step(Mode::Uninstall, false, false, true), None);
        assert_eq!(
            elevated_step(Mode::Uninstall, true, false, true),
            Some(false)
        );
        assert_eq!(
            elevated_step(Mode::Uninstall, false, true, true),
            Some(true)
        );
        assert_eq!(elevated_step(Mode::Uninstall, true, true, true), Some(true));
        // Ticked, but no kit left: nothing to delete.
        assert_eq!(elevated_step(Mode::Uninstall, false, true, false), None);
        // An install never asks here.
        assert_eq!(elevated_step(Mode::Install, true, true, true), None);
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
