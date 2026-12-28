//! Settings › Export and import: the user picks what goes in the file, where
//! it goes and whether the app keeps a copy (the presets); importing asks
//! again what to take (see `afla_core::transfer`).

use std::path::{Path, PathBuf};

use afla_core::backup::BackupError;
use afla_core::log::LogTag;
use afla_core::profile::{Avatar, IMAGE_MAX_BYTES, is_safe_image_name};
use afla_core::settings::Settings;
use afla_core::transfer::{Account, Automatic, Export, MAX_BYTES, Part, Parts};
use afla_core::tweaks::TweakId;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::{Tr, transfer as text};
use crate::profile::{AvatarLook, ProfileError};
use crate::settings_page::{row, section};
use crate::settings_store::{self, format_time, notice, presets};
use crate::widgets::{
    ButtonKind, R_CONTROL, Ui, body_text, button, check_box, fitting_grid, icon_badge, list_row,
    notice_banner, row_text, section_title, size_px,
};

/// A file or a copy that was opened, waiting for what to take.
pub struct Incoming {
    name: String,
    export: Export,
    picked: Parts,
}

fn folder_path() -> Option<PathBuf> {
    settings_store::data_dir().map(|dir| dir.join("export-folder.txt"))
}

/// Where the next file goes: the folder used last, while it is there.
fn folder() -> PathBuf {
    settings_store::read(folder_path())
        .map(|text| PathBuf::from(text.trim()))
        .filter(|folder| folder.is_dir())
        .unwrap_or_else(settings_store::documents_dir)
}

/// `name`, or the first "name (2)", "name (3)"… that is free.
fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut free = name.to_string();
    let mut turn = 2;
    while taken(&free) {
        free = format!("{name} ({turn})");
        turn += 1;
    }
    free
}

/// `name` without what a file's name can't have.
fn file_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
                '-'
            } else {
                c
            }
        })
        .collect();
    clean.trim_matches([' ', '.']).to_string()
}

/// The parts picked, as they are now.
fn collect(parts: Parts, cx: &App) -> Export {
    let mut export = Export::new(env!("CARGO_PKG_VERSION"), settings_store::now_unix())
        .with_settings(&settings_store::settings(cx), parts);
    if parts.has(Part::Account) {
        export.account = Some(account(cx));
    }
    if parts.has(Part::Tweaks) {
        let on: Vec<TweakId> = TweakId::ALL
            .into_iter()
            .filter(|&id| afla_system::tweaks::is_applied(id) == Ok(true))
            .collect();
        export.tweaks = Some(Export::names(&on));
    }
    if parts.has(Part::Startup) {
        let list = afla_system::startup::list();
        export.startup = Some(list.iter().map(|entry| entry.state()).collect());
    }
    if parts.has(Part::Automatic) {
        export.automatic = Some(automatic(cx));
    }
    export
}

/// The profile, with its picture.
pub fn account(cx: &App) -> Account {
    let profile = crate::profile::profile(cx);
    let picture = match &profile.avatar {
        Avatar::Image { file } if is_safe_image_name(file) => settings_store::data_dir()
            .and_then(|dir| std::fs::read(dir.join(file)).ok())
            .filter(|bytes| bytes.len() as u64 <= IMAGE_MAX_BYTES)
            .map(|bytes| BASE64.encode(bytes)),
        _ => None,
    };
    Account { profile, picture }
}

/// The updates and the cleanup that go by themselves.
pub fn automatic(cx: &App) -> Automatic {
    let file = crate::schedule::file(cx);
    Automatic {
        updates: file.auto,
        excluded: file.excluded.clone(),
        cleanup: file.cleanup,
        keep: file.cleanup_keep.clone(),
    }
}

fn create(app: &mut AflaApp, window: &mut Window, cx: &mut Context<AflaApp>) {
    let at = crate::i18n::at(cx);
    let view = settings_store::settings(cx).transfer;
    let typed = app.preset_name.read(cx).value().trim().to_string();
    let export = collect(view.parts, cx);
    let folder = folder();
    let stem = match file_name(&typed) {
        name if name.is_empty() => chrono::Local::now().format("%Y%m%d").to_string(),
        name => name,
    };
    let stem = free_name(&format!("AFLA-TWEAKS-{stem}"), |name| {
        folder.join(format!("{name}.json")).exists()
    });
    let path = folder.join(format!("{stem}.json"));
    if let Err(error) = settings_store::write(&path, &export.to_json()) {
        settings_store::set_failure_in(cx, LogTag::Backup, error);
        return;
    }
    if view.in_app {
        let name = if typed.is_empty() {
            let day = chrono::Local::now().format("%d/%m/%Y");
            format!("{} {day}", text::NO_NAME[at])
        } else {
            typed
        };
        if let Err(error) = settings_store::save_preset(cx, &name, export) {
            settings_store::set_failure_in(cx, LogTag::Backup, error);
            return;
        }
    }
    app.preset_name
        .update(cx, |input, cx| input.set_value("", window, cx));
    let said = text::CREATED[at].replace("{path}", &path.display().to_string());
    settings_store::set_notice_in(cx, LogTag::Backup, said, true);
}

/// The name a new copy in the app gets: the one asked for, or the next free.
pub fn free_preset_name(name: &str, taken: &[String]) -> String {
    free_name(name, |name| {
        taken.iter().any(|other| other.eq_ignore_ascii_case(name))
    })
}

fn pick_folder(cx: &mut Context<AflaApp>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let _ = this.update(cx, |_, cx| {
            if let Some((path, folder)) = folder_path().zip(paths.first())
                && let Err(error) = settings_store::write(&path, &folder.to_string_lossy())
            {
                settings_store::set_failure(cx, error);
            }
            cx.notify();
        });
    })
    .detach();
}

fn open_file(cx: &mut Context<AflaApp>) {
    let receiver = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = receiver.await else {
            return;
        };
        let Some(path) = paths.into_iter().next() else {
            return;
        };
        let _ = this.update(cx, |app, cx| match read_file(&path, crate::i18n::tr(cx)) {
            Ok((name, _, export)) => {
                opened(app, name, export);
                cx.notify();
            }
            Err(refused) => {
                settings_store::set_notice_in(cx, LogTag::Backup, refused, false);
            }
        });
    })
    .detach();
}

/// A chosen file: its name, its text and what it holds; otherwise why it can't
/// be used, ready to show.
pub fn read_file(path: &Path, tr: &'static Tr) -> Result<(String, String, Export), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let text = settings_store::read_capped(path, MAX_BYTES)
        .map_err(|error| error.to_string())?
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .ok_or(text::NOT_OURS[tr.at()])?;
    match Export::from_json(&text) {
        Ok(export) => Ok((name.into_owned(), text, export)),
        Err(BackupError::TooNew) => Err(tr.backup_too_new.to_string()),
        Err(BackupError::NotABackup) => Err(text::NOT_OURS[tr.at()].to_string()),
    }
}

/// The file chosen in the installer, for the app's first start: its name on the
/// first line, then its text.
const WAITING: &str = "import-at-start.txt";

/// The installer leaves the chosen file in the app's data, already emptied.
pub fn leave_for_start(dir: &Path, name: &str, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    settings_store::write(&dir.join(WAITING), &format!("{name}\n{text}"))
}

/// Takes it back, once: it is not offered again at the next start.
pub fn take_waiting(dir: &Path) -> Option<(String, Export)> {
    let file = dir.join(WAITING);
    let bytes = settings_store::read_capped(&file, MAX_BYTES + 1024).ok()??;
    let _ = std::fs::remove_file(&file);
    let text = String::from_utf8(bytes).ok()?;
    let (name, text) = text.split_once('\n')?;
    Some((name.to_string(), Export::from_json(text).ok()?))
}

/// Whether the installer left a file for this start.
pub fn is_waiting() -> bool {
    settings_store::data_dir().is_some_and(|dir| dir.join(WAITING).is_file())
}

/// Opens it in Settings, where the user picks what to take.
pub fn open_waiting(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if let Some((name, export)) = settings_store::data_dir().and_then(|dir| take_waiting(&dir)) {
        let import = crate::search::SettingAnchor::Import;
        app.go_to(crate::search::Target::Setting(import), cx);
        opened(app, name, export);
        cx.notify();
    }
}

fn opened(app: &mut AflaApp, name: String, export: Export) {
    app.incoming = Some(Incoming {
        name,
        picked: export.parts(),
        export,
    });
}

/// Development builds only: AFLA_DEV_IMPORT opens what is in place now, as if
/// it came from a file, for the screenshots.
pub fn dev_incoming(app: &mut AflaApp, cx: &App) {
    if crate::app::dev_env("AFLA_DEV_IMPORT").is_some() {
        let export = collect(Parts::ALL, cx);
        opened(app, "AFLA-TWEAKS-20261224.json".into(), export);
    }
}

/// Takes what was picked. A backup comes first; the tweaks go through the same
/// question as a file of tweaks, where each one can be read before the yes.
fn import(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(incoming) = app.incoming.take() else {
        return;
    };
    let at = crate::i18n::at(cx);
    let Incoming { export, picked, .. } = incoming;
    settings_store::auto_backup(cx);
    let mut failed = None;
    if picked.has(Part::Look) || picked.has(Part::Settings) {
        settings_store::update(cx, |s| *s = export.applied_to(s, picked));
        settings_store::add_presets(cx, export.presets.clone());
    }
    if let Some(account) = export
        .account
        .as_ref()
        .filter(|_| picked.has(Part::Account))
        && take_account(account, cx).is_err()
    {
        failed = Some(text::PICTURE_LOST[at]);
    }
    if let Some(startup) = export
        .startup
        .as_ref()
        .filter(|_| picked.has(Part::Startup))
    {
        settings_store::restore_startup(startup);
    }
    if let Some(automatic) = export
        .automatic
        .clone()
        .filter(|_| picked.has(Part::Automatic))
    {
        take_automatic(automatic, cx);
        crate::schedule::sync_tasks(cx);
        crate::cleanup_plan::sync_task(cx);
    }
    let names: Vec<&str> = Part::ALL
        .into_iter()
        .zip(text::PARTS)
        .filter(|(part, _)| picked.has(*part) && *part != Part::Tweaks)
        .map(|(_, [name, _])| name[at])
        .collect();
    // In the language just imported, if it was.
    let at = crate::i18n::at(cx);
    if let Some(failed) = failed {
        settings_store::set_notice_in(cx, LogTag::Backup, failed, false);
    } else if !names.is_empty() {
        let said = text::IMPORTED[at].replace("{parts}", &names.join(", "));
        settings_store::set_notice_in(cx, LogTag::Backup, said, true);
    }
    if picked.has(Part::Tweaks) {
        crate::optimize_page::offer_import(app, &export.tweak_list(), cx);
    }
    cx.notify();
}

/// In the app's file; Windows' tasks follow with `sync_tasks` and `sync_task`.
pub fn take_automatic(automatic: Automatic, cx: &mut App) {
    crate::schedule::update_file(cx, |file| {
        file.auto = automatic.updates;
        file.excluded = automatic.excluded;
        // What the last cleanup did belongs to this PC.
        let last = file.cleanup.last;
        file.cleanup = automatic.cleanup;
        file.cleanup.last = last;
        // Folders are only added: one kept safe here stays safe.
        for folder in automatic.keep {
            if !file.cleanup_keep.contains(&folder) {
                file.cleanup_keep.push(folder);
            }
        }
        file.cleanup_keep.truncate(crate::cleanup_plan::KEEP_MAX);
    });
}

pub fn take_account(account: &Account, cx: &mut App) -> Result<(), ProfileError> {
    let profile = &account.profile;
    let Avatar::Image { file } = &profile.avatar else {
        let look = AvatarLook::of(&profile.avatar);
        return crate::profile::save(cx, &profile.name, &look, profile.shape, None);
    };
    let bytes = account
        .picture
        .as_ref()
        .and_then(|picture| BASE64.decode(picture).ok())
        .ok_or(ProfileError::NotAPicture)?;
    let extension = afla_core::profile::image_extension(file).ok_or(ProfileError::NotAPicture)?;
    // Written as a file first, then copied and checked like a picture chosen
    // by hand.
    let path = std::env::temp_dir().join(format!(
        "afla-tweaks-picture-{}.{extension}",
        std::process::id()
    ));
    std::fs::write(&path, bytes).map_err(|_| ProfileError::NotSaved)?;
    let saved = match crate::profile::image_size(&path) {
        Some(_) => {
            let look = AvatarLook::Image(path.clone());
            crate::profile::save(cx, &profile.name, &look, profile.shape, None)
        }
        None => Err(ProfileError::NotAPicture),
    };
    let _ = std::fs::remove_file(path);
    saved
}

/// The parts as ticks, in one or two columns.
fn ticks(
    id: &'static str,
    shown: Parts,
    picked: Parts,
    notes: impl Fn(Part) -> Option<String>,
    toggle: fn(&mut AflaApp, Part, &mut Context<AflaApp>),
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = crate::i18n::at(cx);
    let mut grid = fitting_grid(id, 2, 300. * settings_store::settings(cx).text_factor(), cx);
    for (part, [name, about]) in Part::ALL.into_iter().zip(text::PARTS) {
        if !shown.has(part) {
            continue;
        }
        let on = picked.has(part);
        grid = grid.child(
            h_flex()
                .id(ElementId::Name(format!("{id}-{part:?}").into()))
                .role(Role::CheckBox)
                .p_3()
                .gap_3()
                .items_start()
                .rounded(px(R_CONTROL))
                .border_1()
                .border_color(if on { p.border_strong } else { p.border })
                .bg(if on { p.raised } else { p.surface })
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    toggle(this, part, cx);
                    cx.notify();
                }))
                .child(check_box(on, &p).mt_0p5())
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(name[at]),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.muted)
                                .child(notes(part).unwrap_or_else(|| about[at].to_string())),
                        ),
                ),
        );
    }
    grid.gap_3()
}

/// What to export, where to, and the button.
pub fn export_section(app: &AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let view = s.transfer;
    let parts = ticks(
        "export-parts",
        Parts::ALL,
        view.parts,
        |_| None,
        |_, part, cx| settings_store::update(cx, |s| s.transfer.parts.toggle(part)),
        ui,
        cx,
    );
    let place = h_flex()
        .gap_3()
        .items_center()
        .child(icon_badge(IconName::Folder, p.accent, 36., &p))
        .child(row_text(
            text::WHERE[at],
            folder().display().to_string(),
            &p,
        ))
        .child(button(
            "export-folder",
            text::CHANGE[at],
            Some(IconName::FolderOpen),
            ButtonKind::Secondary,
            cx.listener(|_, _: &ClickEvent, _, cx| pick_folder(cx)),
            ui,
            cx,
        ));
    let in_app = crate::switch::switch(
        "export-in-app",
        view.in_app,
        |_, _, cx| settings_store::update(cx, |s| s.transfer.in_app = !s.transfer.in_app),
        ui,
        cx,
    );
    let create = button(
        "export-create",
        text::CREATE[at],
        Some(IconName::Upload),
        if view.parts.is_empty() {
            ButtonKind::Secondary
        } else {
            ButtonKind::Primary
        },
        cx.listener(move |this, _: &ClickEvent, window, cx| {
            if !view.parts.is_empty() {
                create(this, window, cx)
            }
        }),
        ui,
        cx,
    );
    section(text::EXPORT[at], &p)
        .child(body_text(text::EXPORT_TEXT[at], &p))
        .child(parts)
        .child(place)
        .child(row(text::IN_APP[at], text::IN_APP_TEXT[at], in_app, &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w(size_px(240.))
                        .child(Input::new(&app.preset_name)),
                )
                .child(create),
        )
        .children(notice_banner(notice(cx), &p))
}

/// Opens a file or a copy saved in the app; once open, what to take of it.
pub fn import_section(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    if let Some(incoming) = &app.incoming {
        return pick_section(incoming, ui, tr, cx);
    }
    let open = button(
        "import-open",
        text::OPEN_FILE[at],
        Some(IconName::Download),
        ButtonKind::Primary,
        cx.listener(|_, _: &ClickEvent, _, cx| open_file(cx)),
        ui,
        cx,
    );
    let saved = presets(cx);
    let mut rows = v_flex();
    if saved.is_empty() {
        rows = rows.child(list_row(&p).child(body_text(text::SAVED_NONE[at], &p)));
    }
    for (index, preset) in saved.into_iter().enumerate() {
        let key: SharedString = format!("preset:{}", preset.name).into();
        let confirming = app.confirm.as_ref() == Some(&key);
        let content = preset.content();
        let parts: Vec<&str> = Part::ALL
            .into_iter()
            .zip(text::PARTS)
            .filter(|(part, _)| content.parts().has(*part))
            .map(|(_, [name, _])| name[at])
            .collect();
        let about = format!(
            "{} · {}",
            format_time(preset.created_unix),
            parts.join(", ")
        );
        let (name, delete_name) = (preset.name.clone(), preset.name.clone());
        let take = button(
            format!("import-preset-{index}"),
            text::IMPORT[at],
            Some(IconName::Check),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.confirm = None;
                opened(this, name.clone(), content.clone());
                cx.notify();
            }),
            ui,
            cx,
        );
        let delete = button(
            format!("delete-preset-{index}"),
            if confirming {
                tr.confirm_delete
            } else {
                tr.delete
            },
            Some(IconName::Trash),
            ButtonKind::Danger,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                if this.confirm.as_ref() == Some(&key) {
                    settings_store::delete_preset(cx, &delete_name);
                    this.confirm = None;
                } else {
                    this.confirm = Some(key.clone());
                }
                cx.notify();
            }),
            ui,
            cx,
        );
        rows = rows.child(
            list_row(&p)
                .child(icon_badge(IconName::Bookmark, p.accent, 36., &p))
                .child(row_text(preset.name.clone(), about, &p))
                .child(take)
                .child(delete),
        );
    }
    section(text::IMPORT[at], &p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(
                    body_text(text::IMPORT_TEXT[at], &p)
                        .flex_1()
                        .min_w(size_px(260.)),
                )
                .child(open),
        )
        .child(section_title(text::SAVED[at]).text_sm())
        .child(rows)
}

fn pick_section(incoming: &Incoming, ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = tr.at();
    let count = incoming.export.tweaks.as_ref().map_or(0, Vec::len);
    let parts = ticks(
        "import-parts",
        incoming.export.parts(),
        incoming.picked,
        |part| match part {
            Part::Account => Some(text::ACCOUNT_REPLACES[at].to_string()),
            Part::Tweaks => Some(text::TWEAKS_IN[at].replace("{n}", &count.to_string())),
            _ => None,
        },
        |app, part, _| {
            if let Some(incoming) = &mut app.incoming {
                incoming.picked.toggle(part);
            }
        },
        ui,
        cx,
    );
    let any = !incoming.picked.is_empty();
    crate::widgets::card(&p)
        .gap_4()
        .child(section_title(
            text::PICK[at].replace("{name}", &incoming.name),
        ))
        .child(body_text(text::PICK_TEXT[at], &p))
        .child(parts)
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .child(button(
                    "import-cancel",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.incoming = None;
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .when(any, |actions| {
                    actions.child(button(
                        "import-go",
                        text::IMPORT[at],
                        Some(IconName::Check),
                        ButtonKind::Primary,
                        cx.listener(|this, _: &ClickEvent, _, cx| import(this, cx)),
                        ui,
                        cx,
                    ))
                }),
        )
}

#[cfg(test)]
mod tests {
    use super::{file_name, free_name, free_preset_name, leave_for_start, take_waiting};
    use afla_core::transfer::{Export, Part, Parts};

    #[test]
    fn the_installers_file_opens_once_at_the_first_start() {
        let dir = std::env::temp_dir().join(format!("afla-waiting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(take_waiting(&dir).is_none());
        let now = afla_core::settings::Settings::default();
        let export = Export::new("0.4.1", 7).with_settings(&now, Parts::of([Part::Look]));
        leave_for_start(&dir, "mie scelte.json", &export.to_json()).unwrap();
        let (name, read) = take_waiting(&dir).unwrap();
        assert_eq!((name.as_str(), read), ("mie scelte.json", export));
        assert!(take_waiting(&dir).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_name_typed_becomes_a_file_name() {
        assert_eq!(file_name("PC: gioco/lavoro?"), "PC- gioco-lavoro-");
        assert_eq!(file_name("  ..  "), "");
        assert_eq!(file_name(r"..\..\fuori"), r"-..-fuori");
    }

    #[test]
    fn nothing_is_written_over() {
        let taken = ["a", "a (2)"];
        assert_eq!(free_name("a", |name| taken.contains(&name)), "a (3)");
        assert_eq!(free_name("b", |name| taken.contains(&name)), "b");
        assert_eq!(free_preset_name("NOTTE", &["Notte".into()]), "NOTTE (2)");
    }
}
