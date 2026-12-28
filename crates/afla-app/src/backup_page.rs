//! Backup: AFLA TWEAKS settings backups, and Windows' own (`system_backup`).

use std::path::PathBuf;

use afla_core::backup::confirms_deletion;
use afla_core::format;
use afla_core::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::settings_store::{self, BackupFile, format_time, notice};
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, PAGE_MAX_WIDTH, R_CONTROL, Tone, Ui, badge, body_text, button, card, headline,
    icon_badge, list_row, notice_banner, page, row_text, section_title, size_px, status_line,
};

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;

    let create = button(
        "backup-now",
        tr.create_backup,
        Some(IconName::DatabaseBackup),
        ButtonKind::Primary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            if this.system_backup.busy {
                return;
            }
            if let Some(file) = settings_store::create_backup(cx) {
                crate::system_backup::finish(this, file, false, None, cx);
            }
            this.refresh_backups();
            cx.notify();
        }),
        ui,
        cx,
    );
    let transfer = button(
        "backup-transfer",
        crate::i18n::transfer::TAB_DATA[tr.at()],
        Some(IconName::Save),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.go_to(
                crate::search::Target::Setting(crate::search::SettingAnchor::Export),
                cx,
            )
        }),
        ui,
        cx,
    );

    let mut list = v_flex();
    if app.backups.is_empty() {
        list = list.child(list_row(&p).child(status_line(
            IconName::DatabaseBackup,
            tr.no_backups,
            &p,
        )));
    }
    for (index, backup) in app.backups.iter().enumerate() {
        let path = backup.path.clone();
        let restore_path = path.clone();
        let key: SharedString = format!("backup:{}", backup.path.display()).into();
        let confirming = app.confirm.as_ref() == Some(&key);
        let file_name = backup
            .path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
        let title = display_name(backup, tr);
        // Being renamed: the field, Save and Cancel take the row.
        if app.backup_edit == Some(BackupEdit::Rename(backup.path.clone())) {
            list = list.child(
                list_row(&p)
                    .child(icon_badge(IconName::Pencil, p.accent, 36., &p))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_1()
                            .child(text_field(app, &p))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.dim)
                                    .child(format_time(backup.created_unix)),
                            ),
                    )
                    .child(button(
                        format!("rename-save-{index}"),
                        tr.save,
                        Some(IconName::Check),
                        ButtonKind::Primary,
                        cx.listener(|this, _: &ClickEvent, window, cx| submit(this, window, cx)),
                        ui,
                        cx,
                    ))
                    .child(cancel_button(index, ui, tr, cx)),
            );
            continue;
        }
        let rename_name = backup.name.clone().unwrap_or_else(|| title.clone());
        let rename_path = path.clone();
        let rename = button(
            format!("rename-{index}"),
            tr.backup_rename,
            Some(IconName::Pencil),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.confirm = None;
                this.backup_edit = Some(BackupEdit::Rename(rename_path.clone()));
                let name = rename_name.clone();
                this.backup_input.update(cx, |input, cx| {
                    input.set_placeholder(crate::i18n::tr(cx).backup_name_placeholder, window, cx);
                    input.set_value(name, window, cx);
                    input.focus(window, cx);
                });
                cx.notify();
            }),
            ui,
            cx,
        );
        let restore = button(
            format!("restore-{index}"),
            tr.restore,
            Some(IconName::RotateCcw),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                settings_store::restore_backup(cx, &restore_path);
                crate::full_backup::reread(this);
                this.refresh_backups();
                cx.notify();
            }),
            ui,
            cx,
        );
        // The first backup asks for a typed word instead of a second click.
        let first = backup.first;
        let delete_first = app.backup_edit == Some(BackupEdit::DeleteFirst(backup.path.clone()));
        let delete = button(
            format!("delete-backup-{index}"),
            if confirming {
                tr.confirm_delete
            } else {
                tr.delete
            },
            Some(IconName::Trash),
            ButtonKind::Danger,
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                if first {
                    this.confirm = None;
                    this.backup_edit = Some(BackupEdit::DeleteFirst(path.clone()));
                    this.backup_input.update(cx, |input, cx| {
                        let tr = crate::i18n::tr(cx);
                        input.set_placeholder(tr.backup_delete_word, window, cx);
                        input.set_value("", window, cx);
                        input.focus(window, cx);
                    });
                } else if this.confirm.as_ref() == Some(&key) {
                    settings_store::delete_backup(cx, &path);
                    this.confirm = None;
                    this.refresh_backups();
                } else {
                    this.confirm = Some(key.clone());
                }
                cx.notify();
            }),
            ui,
            cx,
        );
        // Date and time always show, whatever the name.
        list = list.child(
            list_row(&p)
                .child(icon_badge(IconName::DatabaseBackup, p.accent, 36., &p))
                .child(row_text(
                    title,
                    format!(
                        "{} · {} · {} {} · {} {} · {file_name}",
                        format_time(backup.created_unix),
                        format::bytes(backup.size),
                        backup.presets,
                        tr.presets_short,
                        backup.tweaks,
                        tr.tweaks_short,
                    ),
                    &p,
                ))
                .when(first, |row| {
                    row.child(badge(tr.backup_first_badge, Tone::Success, &p))
                })
                .when(backup.auto, |row| {
                    row.child(badge(tr.backup_auto_badge, Tone::Neutral, &p))
                })
                .child(rename)
                .child(restore)
                .when(!delete_first, |row| row.child(delete)),
        );
        if delete_first {
            list = list.child(delete_first_box(app, index, ui, tr, cx));
        }
    }

    let app_backup = card(&p)
        .child(headline(
            IconName::DatabaseBackup,
            tr.app_backup_title,
            tr.app_backup_desc,
            &p,
        ))
        .child(h_flex().flex_wrap().gap_2().child(create).child(transfer))
        .children(app.system_backup.doing.map(|doing| body_text(doing, &p)))
        .children(notice_banner(notice(cx), &p))
        .child(list);

    let mut blocks = vec![
        crate::page_options::header(
            "Backup",
            tr.backup_subtitle,
            crate::page_options::PageOptions::Backup,
            ui,
            tr,
            cx,
        )
        .into_any_element(),
        app_backup.into_any_element(),
    ];
    blocks.extend(crate::system_backup::cards(app, ui, s, cx));
    page("backup", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// What the Backup page is in the middle of.
#[derive(Clone, Debug, PartialEq)]
pub enum BackupEdit {
    /// This backup is being renamed.
    Rename(PathBuf),
    /// The first backup waits for the typed word that deletes it.
    DeleteFirst(PathBuf),
}

/// The name shown for a backup: the one it has, "BACKUP 1" for the first one
/// made before names existed, or plain "Backup".
pub(crate) fn display_name(backup: &BackupFile, tr: &'static Tr) -> String {
    match &backup.name {
        Some(name) => name.clone(),
        None if backup.first => "BACKUP 1".to_string(),
        None => tr.backup_untitled.to_string(),
    }
}

/// The field used for a new name and for the typed word.
fn text_field(app: &AflaApp, p: &Palette) -> Div {
    h_flex()
        .h(size_px(36.))
        .px_3()
        .items_center()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.accent)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(&app.backup_input).appearance(false)),
        )
}

fn cancel_button(index: usize, ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    button(
        format!("backup-edit-cancel-{index}"),
        tr.cancel,
        Some(IconName::Close),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.backup_edit = None;
            cx.notify();
        }),
        ui,
        cx,
    )
}

/// Under the first backup: why it matters, the field for the word, and the
/// button that deletes it, lit only once the word is right.
fn delete_first_box(
    app: &AflaApp,
    index: usize,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let typed = app.backup_input.read(cx).value().to_string();
    let ready = confirms_deletion(&typed, tr.backup_delete_word);
    let delete: AnyElement = if ready {
        button(
            format!("delete-first-{index}"),
            tr.backup_delete_forever,
            Some(IconName::Trash),
            ButtonKind::Danger,
            cx.listener(|this, _: &ClickEvent, window, cx| submit(this, window, cx)),
            ui,
            cx,
        )
    } else {
        // Shown but off until the word is typed (DESIGN.md 8.1, disabled buttons).
        h_flex()
            .flex_shrink_0()
            .h(size_px(34.))
            .px_4()
            .gap_2()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .bg(p.raised)
            .border_color(p.border)
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.muted)
            .child(
                Icon::new(IconName::Trash)
                    .size(size_px(15.))
                    .text_color(p.track),
            )
            .child(tr.backup_delete_forever)
            .into_any_element()
    };
    v_flex()
        .gap_3()
        .p_4()
        .mb_3()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.accent.opacity(0.55))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(tr.backup_delete_first_title),
        )
        .child(body_text(
            tr.backup_delete_first_text
                .replace("{word}", &tr.backup_delete_word.to_uppercase()),
            &p,
        ))
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(text_field(app, &p).w(size_px(220.)))
                .child(delete)
                .child(cancel_button(index, ui, tr, cx)),
        )
}

/// Enter in the field, or Save / Delete forever: renames the backup, or
/// deletes the first one when the word typed is right.
pub fn submit(app: &mut AflaApp, _window: &mut Window, cx: &mut Context<AflaApp>) {
    let Some(edit) = app.backup_edit.clone() else {
        return;
    };
    let typed = app.backup_input.read(cx).value().to_string();
    match edit {
        BackupEdit::Rename(path) => settings_store::rename_backup(cx, &path, &typed),
        BackupEdit::DeleteFirst(path) => {
            if !confirms_deletion(&typed, crate::i18n::tr(cx).backup_delete_word) {
                return;
            }
            settings_store::delete_backup(cx, &path);
        }
    }
    app.backup_edit = None;
    app.refresh_backups();
    cx.notify();
}

/// Before the first change to Windows with no original backup (the setup's was
/// skipped): "make a backup first?". Yes makes the original backup, then the
/// change; No makes the change and later backups stay normal; Cancel (or Esc,
/// or a click outside) makes nothing.
pub fn offer_dialog(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let panel = card(&p)
        .id("backup-offer")
        .w(size_px(520.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::DatabaseBackup, p.accent, 40., &p))
                .child(section_title(tr.backup_offer_title)),
        )
        .child(body_text(tr.backup_offer_text, &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .child(button(
                    "backup-offer-cancel",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.backup_offer = None;
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .child(div().flex_1())
                .child(button(
                    "backup-offer-skip",
                    tr.backup_offer_skip,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| answer_offer(this, false, cx)),
                    ui,
                    cx,
                ))
                .child(button(
                    "backup-offer-yes",
                    tr.backup_offer_yes,
                    Some(IconName::DatabaseBackup),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| answer_offer(this, true, cx)),
                    ui,
                    cx,
                )),
        );
    crate::app::modal(
        "backup-offer-backdrop",
        panel,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.backup_offer = None;
            cx.notify();
        }),
    )
}

/// Yes: the original backup first (if it fails, the change waits). No: the
/// change, and the offer is not made again. Either way the change follows.
fn answer_offer(app: &mut AflaApp, backup: bool, cx: &mut Context<AflaApp>) {
    let Some((id, on)) = app.backup_offer.take() else {
        return;
    };
    // "Apply in one go" waited for the answer; otherwise one switch.
    let bulk = app.optimize.bulk_after_offer.take();
    let change = move |app: &mut AflaApp, cx: &mut Context<AflaApp>| {
        if let Some(ids) = bulk {
            crate::optimize_page::run_apply_in_one_go(app, ids, cx);
        } else {
            settings_store::remember_hand_switch(cx, id, on);
            settings_store::set_tweak(cx, id, on);
            app.refresh_tweaks(cx);
        }
        app.refresh_backups();
        cx.notify();
    };
    if !backup {
        settings_store::answer_original_offer();
        change(app, cx);
    } else if let Some(file) = settings_store::create_original_backup(cx) {
        let change = Box::new(change);
        crate::system_backup::finish(app, file, true, Some(change), cx);
    }
    cx.notify();
}
