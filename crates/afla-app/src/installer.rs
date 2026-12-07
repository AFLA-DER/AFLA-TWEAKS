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
use std::time::Duration;

use afla_system::install;
use gpui_kit::assets::IconName;
use gpui_kit::component::{TitleBar, h_flex, v_flex};
use crate::theme::Palette;
use gpui_kit::*;

use crate::i18n::Tr;
use crate::motion::Motion;
use crate::settings_store::{self, BackupFile};
use crate::widgets::*;

/// The version of the legal notice (PRD §6.10); a new text gets a new number.
pub const LEGAL_VERSION: u32 = 1;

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
    accepted: bool,
    clean: bool,
    delete_data: bool,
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
    gpui_kit::open_window(options, cx, move |_, cx| {
        cx.new(|_| Installer {
            mode,
            step: Step::Form,
            // Over an installed copy the same folder is proposed.
            folder: existing
                .clone()
                .or_else(install::default_folder)
                .unwrap_or_default(),
            existing,
            accepted: false,
            clean: false,
            delete_data: false,
            restore,
            backups,
            refused: false,
            hover: Hover::default(),
            scroll: ScrollHandle::new(),
        })
    })
    .expect("failed to open the installer");
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    cx.activate(true);
}

impl Installer {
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
            settings_store::restore_backup(cx, &path);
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
        install::register(&target, env!("CARGO_PKG_VERSION"))?;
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
        save_legal_acceptance();
        install::start(&program)
    }

    fn uninstall(&mut self, cx: &mut Context<Self>) -> Result<(), String> {
        let folder = self.existing.clone();
        if let Some(path) = self.restore.clone() {
            settings_store::restore_backup(cx, &path);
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
        install::delete_after_exit(&leftover)
    }
}

/// `legal.json` in the data folder: which text of the notice was accepted.
fn save_legal_acceptance() {
    if let Some(dir) = settings_store::data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let text = format!("{{\"version\": {LEGAL_VERSION}}}\n");
        if let Err(error) = settings_store::write(&dir.join("legal.json"), &text) {
            eprintln!("Could not save the legal notice's acceptance: {error}");
        }
    }
}

impl Render for Installer {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let tr = crate::i18n::tr(cx);
        let m = Motion::of(cx);
        self.hover.set_motion(m);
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
            Step::Working => vec![card(&p).child(body_text(tr.inst_working, &p)).into_any_element()],
            Step::Failed(error) => vec![
                card(&p)
                    .child(body_text(format!("{} {error}", tr.inst_failed), &p))
                    .into_any_element(),
            ],
        };
        let mut blocks = vec![page_header(title, tr.inst_subtitle, &p).into_any_element()];
        blocks.extend(body);
        v_flex()
            .size_full()
            .bg(p.background)
            .text_color(p.text)
            .child(TitleBar::new().child(div().text_sm().child("AFLA TWEAKS")))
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
            // The legal notice, with the box that must be ticked (PRD §6.10).
            blocks.push(
                card(&p)
                    .child(
                        v_flex()
                            .gap_4()
                            .child(section_title(tr.inst_legal_title))
                            .child(body_text(tr.inst_legal, &p))
                            .child(div().text_xs().text_color(p.dim).child(tr.inst_license))
                            .child(tick_row(
                                "inst-accept",
                                tr.inst_accept,
                                None,
                                self.accepted,
                                |this| this.accepted = !this.accepted,
                                &p,
                                cx,
                            )),
                    )
                    .into_any_element(),
            );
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
                folder = folder.child(div().text_sm().text_color(p.red).child(tr.inst_folder_refused));
            }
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
            blocks.push(
                card(&p)
                    .child(tick_row(
                        "inst-delete-data",
                        tr.inst_delete_data,
                        Some(tr.inst_delete_data_desc),
                        self.delete_data,
                        |this| this.delete_data = !this.delete_data,
                        &p,
                        cx,
                    ))
                    .into_any_element(),
            );
        }
        // Before the app or its data go: restore a backup, or keep Windows as it is.
        let removing = self.mode == Mode::Uninstall || (self.clean && self.existing.is_some());
        if removing {
            let mut choices = v_flex()
                .gap_2()
                .child(section_title(tr.inst_restore_title))
                .child(div().text_xs().text_color(p.dim).child(tr.inst_restore_desc))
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
                name = format!("{name} · {}", settings_store::format_time(backup.created_unix));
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
        let ready = self.mode == Mode::Uninstall || self.accepted;
        let main = match self.mode {
            Mode::Install => tr.inst_install,
            Mode::Uninstall => tr.inst_uninstall,
        };
        let mut actions = h_flex().gap_3().justify_end();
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
        actions = actions.child(button(
            "inst-go",
            main,
            None,
            if ready {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                if ready {
                    this.go(cx);
                }
            }),
            ui,
            cx,
        ));
        blocks.push(actions.into_any_element());
        blocks
    }
}

/// A tick box with its label (and a line under it); a click toggles it.
fn tick_row(
    key: &'static str,
    label: &'static str,
    desc: Option<&'static str>,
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
                .child(div().text_sm().text_color(p.text).child(label))
                .children(desc.map(|desc| div().text_xs().text_color(p.dim).child(desc))),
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
