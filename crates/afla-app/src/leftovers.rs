//! What uninstalled programs left on the PC (the user's requests,
//! 28-29/11/2026): folders, files, shortcuts, registry keys, start-up
//! entries, tasks and services, found by `afla_system::leftovers`.
//!
//! The window opens as the uninstall starts: each program shows where it is
//! (waiting, uninstalling, looking for traces) and then what it left, every
//! trace ticked. Files and folders go to the Recycle Bin (or, if the user
//! asks, are deleted for good); what can't go there is saved first in
//! `%APPDATA%\AFLA TWEAKS\tracce`, then removed. What needs administrator
//! rights is done together, with one request of Windows.

use crate::widgets::SafeTooltip as _;
use std::collections::HashSet;
use std::path::PathBuf;

use afla_core::format;
use afla_core::log::LogTag;
use afla_system::home::{Cleared, Home, OwnShortcut};
use afla_system::installed::{InstalledApp, SteamRemoval};
use afla_system::leftovers::{Kind, Leftover, Outcome, Search};
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, modal};
use crate::i18n::{Tr, uninstall as text};
use crate::programs_bar::check_box;
use crate::widgets::{
    ButtonKind, ClickHandler, MONO, R_CONTROL, Tone, Ui, badge, button, card, icon_badge,
    icon_button, size_px, small_button,
};

/// Where a program is in the uninstall and the search.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Progress {
    Waiting,
    Uninstalling,
    /// Steam asks the user, in a window of its own.
    InSteam,
    Searching,
    Done,
    /// The uninstall failed: nothing was looked for.
    Failed,
    /// The user went on without waiting for it.
    Skipped,
    /// AFLA TWEAKS: its uninstaller opens when this window closes.
    Last,
}

/// One program: where it is and what it left.
#[derive(Clone, Debug)]
pub struct Group {
    /// WinGet's id (for its icon).
    pub id: String,
    pub name: String,
    pub progress: Progress,
    pub items: Vec<Leftover>,
    /// Its shortcuts already removed by themselves.
    pub shortcuts: usize,
}

/// The traces window.
#[derive(Default)]
pub struct Review {
    pub groups: Vec<Group>,
    /// The traces unticked: all are ticked at first.
    pub off: HashSet<String>,
    pub open: bool,
    /// Being removed.
    pub busy: bool,
    /// Files and folders deleted for good, not to the Recycle Bin.
    pub forever: bool,
}

/// A trace's key in `off`.
fn item_key(item: &Leftover) -> String {
    format!(
        "{:?}|{}|{}",
        item.kind,
        item.target,
        item.value.as_deref().unwrap_or_default()
    )
}

impl Review {
    /// The window for the programs about to be uninstalled (id, name).
    pub fn start(programs: &[(String, String)]) -> Self {
        Self {
            groups: programs
                .iter()
                .map(|(id, name)| Group {
                    id: id.clone(),
                    name: name.clone(),
                    progress: Progress::Waiting,
                    items: Vec::new(),
                    shortcuts: 0,
                })
                .collect(),
            open: true,
            ..Self::default()
        }
    }

    /// AFLA TWEAKS, after all the others.
    pub fn add_last(&mut self, id: String, name: String) {
        self.groups.push(Group {
            id,
            name,
            progress: Progress::Last,
            items: Vec::new(),
            shortcuts: 0,
        });
    }

    /// Every program is gone and left nothing: no one has to read it.
    pub fn nothing_to_show(&self) -> bool {
        self.groups.iter().all(|group| {
            group.items.is_empty() && matches!(group.progress, Progress::Done | Progress::Last)
        })
    }

    /// Whether the window follows the program `id`.
    pub fn has(&self, id: &str) -> bool {
        self.groups.iter().any(|group| group.id == id)
    }

    pub fn set(&mut self, id: &str, progress: Progress) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.progress = progress;
        }
    }

    pub fn found(&mut self, id: &str, items: Vec<Leftover>) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.items = items;
            group.progress = Progress::Done;
        }
    }

    pub fn shortcuts_gone(&mut self, id: &str, count: usize) {
        if let Some(group) = self.groups.iter_mut().find(|group| group.id == id) {
            group.shortcuts += count;
        }
    }

    /// Some program is still waiting, uninstalling or being looked into.
    fn in_progress(&self) -> bool {
        self.groups.iter().any(|group| {
            matches!(
                group.progress,
                Progress::Waiting
                    | Progress::Uninstalling
                    | Progress::InSteam
                    | Progress::Searching
            )
        })
    }

    fn items(&self) -> impl Iterator<Item = (&str, &Leftover)> {
        self.groups.iter().flat_map(|group| {
            group
                .items
                .iter()
                .map(move |item| (group.name.as_str(), item))
        })
    }

    /// The ticked traces, with their program's name.
    fn chosen(&self) -> Vec<(String, Leftover)> {
        self.items()
            .filter(|(_, item)| !self.off.contains(&item_key(item)))
            .map(|(name, item)| (name.to_string(), item.clone()))
            .collect()
    }

    /// "Keep everything", Esc or a click outside: closes, removing nothing
    /// (not while traces are being removed).
    pub fn close(&mut self) -> bool {
        if !self.open {
            return false;
        }
        if !self.busy {
            *self = Self::default();
        }
        true
    }
}

/// Windows' entry for the program WinGet calls `name` ("Notion" is
/// "Notion 7.44.1" there): the same name, or the same once versions and
/// brackets are left out. Never a game of Epic's, which WinGet doesn't know.
pub fn entry_for<'a>(name: &str, installed: &'a [InstalledApp]) -> Option<&'a InstalledApp> {
    let wanted = afla_core::leftovers::keys(name, None).full;
    let entries = || {
        installed
            .iter()
            .filter(|app| !app.arp_id.starts_with(afla_system::epic::ID))
    };
    entries()
        .find(|app| afla_core::winget::same_program(name, &app.name))
        .or_else(|| {
            entries().find(|app| afla_core::leftovers::keys(&app.name, None).full == wanted)
        })
}

/// Windows' entry of the program `id` (WinGet's id) called `name`: its own
/// for "ARP\…" ids, else one of the same name.
pub fn windows_entry<'a>(
    id: &str,
    name: &str,
    installed: &'a [InstalledApp],
) -> Option<&'a InstalledApp> {
    installed
        .iter()
        .find(|app| app.arp_id.eq_ignore_ascii_case(id))
        .or_else(|| entry_for(name, installed))
}

/// How to ask Steam to remove `id` (WinGet's id) called `name`, when it is one
/// of its games.
pub fn steam_of(id: &str, name: &str) -> Option<SteamRemoval> {
    let installed = afla_system::installed::every_entry();
    SteamRemoval::of(windows_entry(id, name, &installed)?)
}

/// The code of the program `id` (WinGet's id) called `name`, when Windows
/// Installer put it in for all the users.
pub fn product_of(id: &str, name: &str) -> Option<afla_system::msi::Product> {
    let installed = afla_system::installed::every_entry();
    afla_system::msi::Product::of(&windows_entry(id, name, &installed)?.arp_id)
}

/// Whether Windows still lists the program `id` (WinGet's id) called
/// `name`: its own entry for "ARP\…" ids, its package for "MSIX\…", an
/// entry of the same name for WinGet's ids.
pub fn still_installed(id: &str, name: &str) -> bool {
    if let Some(full_name) = id.strip_prefix("MSIX\\") {
        return afla_system::installed::package_installed(full_name);
    }
    let installed = afla_system::installed::every_entry();
    if id.starts_with("ARP\\") {
        return installed
            .iter()
            .any(|app| app.arp_id.eq_ignore_ascii_case(id));
    }
    entry_for(name, &installed).is_some()
}

/// Before uninstalling `id` (WinGet's id) called `name`: what to look for
/// once it is gone. Windows' own entries ("ARP\…") are found exactly.
pub fn search_for(id: &str, name: &str) -> Search {
    let installed = afla_system::installed::every_entry();
    match windows_entry(id, name, &installed) {
        Some(app) => Search::new(app, &installed),
        None => Search::by_name(name, &installed),
    }
}

/// Before uninstalling `id`: the program's own shortcuts.
pub fn shortcuts_of(id: &str, name: &str) -> Vec<OwnShortcut> {
    let installed = afla_system::installed::every_entry();
    let app = windows_entry(id, name, &installed);
    Home::of(id, app, &installed).shortcuts()
}

/// After the uninstall: removes the program's own shortcuts, once Windows no
/// longer lists it. `None` when it still does after `within`: some uninstallers
/// go on, or are cancelled, after WinGet returned. Runs off the window's thread.
pub fn clear_shortcuts(
    shortcuts: &[OwnShortcut],
    id: &str,
    name: &str,
    within: std::time::Duration,
) -> Option<Cleared> {
    use std::time::{Duration, Instant};
    let since = Instant::now();
    while still_installed(id, name) {
        if since.elapsed() >= within {
            return None;
        }
        std::thread::sleep(Duration::from_secs(2));
    }
    let mut cleared = afla_system::home::clear(shortcuts);
    // Its files can take a moment more to go.
    for _ in 0..5 {
        if cleared.kept.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_secs(2));
        let next = afla_system::home::clear(shortcuts);
        cleared = Cleared {
            removed: cleared.removed + next.removed,
            ..next
        };
    }
    Some(cleared)
}

/// After the uninstall: waits for the uninstaller to finish its work (some
/// go on after WinGet returns: the program's folder keeps shrinking), then
/// looks. Runs off the window's thread.
pub fn find_after_uninstall(search: &Search) -> Vec<Leftover> {
    use std::time::Duration;
    std::thread::sleep(Duration::from_secs(2));
    if let Some(folder) = search.install_folder() {
        let mut last = None;
        for _ in 0..10 {
            if !folder.exists() {
                break;
            }
            let size = afla_system::leftovers::size_of(folder);
            if last == Some(size) {
                break;
            }
            last = Some(size);
            std::thread::sleep(Duration::from_secs(2));
        }
    }
    afla_system::leftovers::find(search)
}

/// "%LOCALAPPDATA%\notion-updater" for a path in a folder Windows names.
fn short(text: &str) -> String {
    for name in [
        "LOCALAPPDATA",
        "APPDATA",
        "ProgramData",
        "ProgramFiles(x86)",
        "ProgramFiles",
        "TEMP",
        "USERPROFILE",
    ] {
        // The whole folder only: "…\Local" is not the start of "…\LocalLow".
        if let Ok(base) = std::env::var(name)
            && !base.is_empty()
            && text
                .get(..base.len())
                .is_some_and(|head| head.eq_ignore_ascii_case(&base))
            && let Some(rest) = text.get(base.len()..)
            && (rest.is_empty() || rest.starts_with('\\'))
        {
            return format!("%{name}%{rest}");
        }
    }
    text.to_string()
}

/// The icon and the name of a kind of trace.
fn kind_look(kind: Kind, tr: &'static Tr) -> (IconName, &'static str) {
    match kind {
        Kind::Folder => (IconName::FolderOpen, tr.leftovers_kind_folder),
        Kind::File => (IconName::FileText, tr.leftovers_kind_file),
        Kind::Shortcut => (IconName::AppWindow, tr.leftovers_shortcut),
        Kind::RegistryKey => (IconName::Layers, tr.leftovers_kind_registry),
        Kind::StartupEntry => (IconName::Power, tr.leftovers_kind_startup),
        Kind::Task => (IconName::CalendarClock, tr.leftovers_kind_task),
        Kind::Service => (IconName::Cog, tr.leftovers_kind_service),
    }
}

/// "1 traccia", "3 tracce".
fn items(tr: &'static Tr, count: usize) -> String {
    if count == 1 {
        tr.leftovers_item_one.to_string()
    } else {
        tr.leftovers_items.replace("{count}", &count.to_string())
    }
}

/// One trace: tick, kind, name and where it is, size, badges.
fn trace_row(
    item: &Leftover,
    on: bool,
    busy: bool,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let key = item_key(item);
    let (icon, kind_name) = kind_look(item.kind, tr);
    let hint = |id: String, text: &'static str, child: AnyElement| {
        div()
            .id(ElementId::Name(id.into()))
            .flex_shrink_0()
            .safe_tooltip(cx, move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(text).build(window, cx)
            })
            .child(child)
    };
    let mut badges = h_flex()
        .gap_1()
        .items_center()
        .flex_shrink_0()
        .child(div().text_xs().text_color(p.dim).child(kind_name));
    if !item.kind.recyclable() {
        badges = badges.child(hint(
            format!("{key}-permanent"),
            tr.leftovers_permanent_tip,
            badge(tr.leftovers_permanent, Tone::Accent, &p).into_any_element(),
        ));
    }
    if item.admin {
        badges = badges.child(hint(
            format!("{key}-admin"),
            tr.leftovers_admin_tip,
            Icon::new(IconName::ShieldAlert)
                .size(size_px(14.))
                .text_color(p.muted)
                .into_any_element(),
        ));
    }
    let toggle_key = key.clone();
    let reveal = item.path().map(|path| -> ClickHandler {
        Box::new(move |_, _, cx| {
            cx.stop_propagation();
            if let Err(error) = afla_system::processes::show_in_folder(&path) {
                crate::logs::error(
                    cx,
                    LogTag::Install,
                    format!("{}: {error:?}", path.display()),
                );
            }
        })
    });
    h_flex()
        .id(ElementId::Name(format!("trace-{key}").into()))
        .px_2()
        .py(size_px(7.))
        .gap_3()
        .items_center()
        .rounded(px(R_CONTROL))
        .when(!busy, |row| {
            row.cursor_pointer()
                .hover(|row| row.bg(p.raised))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let off = &mut this.programs.leftovers.off;
                    if !off.remove(&toggle_key) {
                        off.insert(toggle_key.clone());
                    }
                    cx.notify();
                }))
        })
        .child(check_box(on, &p))
        .child(
            div()
                .size(size_px(28.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(R_CONTROL))
                .bg(p.background)
                .border_1()
                .border_color(p.border)
                .child(Icon::new(icon).size(size_px(14.)).text_color(p.accent)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .min_w_0()
                        .child(
                            div()
                                .truncate()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(item.title()),
                        )
                        .child(badges),
                )
                .child(
                    div()
                        .truncate()
                        .text_xs()
                        .font_family(MONO)
                        .text_color(p.dim)
                        .child(short(&item.place())),
                ),
        )
        .when(item.kind.recyclable(), |row| {
            row.child(
                div()
                    .flex_shrink_0()
                    .font_family(MONO)
                    .text_xs()
                    .text_color(p.muted)
                    .child(format::bytes(item.size)),
            )
        })
        .child(
            div()
                .w(size_px(28.))
                .flex_shrink_0()
                .when_some(reveal, |slot, reveal| {
                    slot.child(icon_button(
                        format!("{key}-show"),
                        IconName::Search,
                        tr.leftovers_show,
                        28.,
                        p.surface,
                        Some(reveal),
                        ui,
                        cx,
                    ))
                }),
        )
        .into_any_element()
}

/// A program's part: its icon and name, where it is, its traces.
fn group_block(
    app: &AflaApp,
    group: &Group,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let review = &app.programs.leftovers;
    let at = crate::i18n::at(cx);
    let size: u64 = group.items.iter().map(|item| item.size).sum();
    let (state, tone) = match group.progress {
        Progress::Waiting => (tr.leftovers_waiting.to_string(), Tone::Neutral),
        Progress::Uninstalling => (tr.leftovers_uninstalling.to_string(), Tone::Accent),
        Progress::InSteam => (text::IN_STEAM[at].to_string(), Tone::Accent),
        Progress::Skipped => (text::SKIPPED[at].to_string(), Tone::Neutral),
        Progress::Last => (text::LAST[at].to_string(), Tone::Neutral),
        Progress::Searching => (tr.leftovers_searching.to_string(), Tone::Accent),
        Progress::Done if group.items.is_empty() => (tr.leftovers_none.to_string(), Tone::Success),
        Progress::Done => (
            format!("{} · {}", items(tr, group.items.len()), format::bytes(size)),
            Tone::Neutral,
        ),
        Progress::Failed => (tr.leftovers_uninstall_failed.to_string(), Tone::Accent),
    };
    let removing = matches!(group.progress, Progress::Uninstalling | Progress::InSteam);
    let working = removing || group.progress == Progress::Searching;
    // Out of the queue before its turn: it stays, and stays chosen.
    let last = group.progress == Progress::Last;
    let take_out = (last || group.progress == Progress::Waiting).then(|| {
        let (id, name) = (group.id.clone(), group.name.clone());
        icon_button(
            format!("traces-out-{id}"),
            IconName::X,
            crate::i18n::downloads::REMOVE[at],
            28.,
            p.surface,
            Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                if last {
                    this.programs.own_last = false;
                }
                crate::downloads::remove(cx, &id);
                this.programs.leftovers.set(&id, Progress::Skipped);
                this.programs.chosen_installed.add(&id, &name);
                cx.notify();
            }))),
            ui,
            cx,
        )
    });
    let skip = removing.then(|| {
        let button = small_button(
            format!("traces-skip-{}", group.id),
            text::SKIP[at],
            Some(IconName::ArrowRight),
            ButtonKind::Secondary,
            cx.listener(|_, _: &ClickEvent, _, cx| crate::downloads::cancel(cx)),
            ui,
            cx,
        );
        div()
            .id("traces-skip-tip")
            .safe_tooltip(cx, move |window, cx| {
                Tooltip::new(text::SKIP_TIP[at]).build(window, cx)
            })
            .child(button)
    });
    let mut block = v_flex()
        .gap_1()
        .p_2()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .px_1()
                .py_1()
                .child(crate::programs_page::installed_icon(
                    app,
                    &group.id,
                    &group.name,
                    30.,
                    &p,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(group.name.clone()),
                )
                .when(working, |row| {
                    row.child(
                        Icon::new(IconName::RefreshCw)
                            .size(size_px(14.))
                            .text_color(p.accent),
                    )
                })
                .child(badge(state, tone, &p))
                .children(skip)
                .children(take_out),
        );
    if group.shortcuts > 0 {
        let words = text::SHORTCUTS_GONE[at].replace("{count}", &group.shortcuts.to_string());
        block = block.child(
            div()
                .px_2()
                .pb_1()
                .text_xs()
                .text_color(p.muted)
                .child(words),
        );
    }
    for item in &group.items {
        let on = !review.off.contains(&item_key(item));
        block = block.child(trace_row(item, on, review.busy, ui, tr, cx));
    }
    block
}

/// The window, while the uninstall and the search go and after.
pub fn overlay(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let review = &app.programs.leftovers;
    if !review.open || review.groups.is_empty() {
        return None;
    }
    let p = ui.p;
    // AFLA TWEAKS leaves its traces to its own uninstaller.
    let others: Vec<_> = (review.groups.iter())
        .filter(|group| group.progress != Progress::Last)
        .collect();
    let title = match others.as_slice() {
        [group] => tr.leftovers_title_one.replace("{name}", &group.name),
        groups => tr
            .leftovers_title_many
            .replace("{count}", &groups.len().to_string()),
    };
    let chosen = review.chosen();
    let chosen_size: u64 = chosen.iter().map(|(_, item)| item.size).sum();
    let total = review.items().count();
    let all_on = review.off.is_empty();
    let (busy, searching) = (review.busy, review.in_progress());
    let permanent_items = review.items().any(|(_, item)| !item.kind.recyclable());

    let mut list = v_flex().gap_2();
    for group in &review.groups {
        list = list.child(group_block(app, group, ui, tr, cx));
    }
    let summary = if busy {
        tr.leftovers_working.to_string()
    } else if chosen.len() == 1 {
        tr.leftovers_selected_one
            .replace("{size}", &format::bytes(chosen_size))
    } else {
        tr.leftovers_selected
            .replace("{count}", &chosen.len().to_string())
            .replace("{size}", &format::bytes(chosen_size))
    };
    let close = |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        this.programs.leftovers.close();
        crate::uninstall_open::own_last(this, cx);
        cx.notify();
    };
    let go: ClickHandler = Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
        remove_chosen(this, cx);
    }));
    let forever = h_flex()
        .id("traces-forever")
        .gap_2()
        .items_center()
        .cursor_pointer()
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            let review = &mut this.programs.leftovers;
            review.forever = !review.forever;
            cx.notify();
        }))
        .child(check_box(review.forever, &p))
        .child(div().text_sm().child(tr.leftovers_forever));
    let panel = card(&p)
        .id("traces")
        .w(size_px(700.))
        .max_w(relative(0.94))
        .max_h(relative(0.9))
        .occlude()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::BrushCleaning, p.accent, 40., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title),
                        )
                        .child(div().text_xs().text_color(p.muted).child(tr.leftovers_text)),
                )
                .when(!busy && total > 0, |row| {
                    row.child(small_button(
                        "traces-all",
                        if all_on {
                            tr.programs_deselect_all
                        } else {
                            tr.programs_select_all
                        },
                        Some(if all_on {
                            IconName::Close
                        } else {
                            IconName::CheckCheck
                        }),
                        ButtonKind::Ghost,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            let review = &mut this.programs.leftovers;
                            if all_on {
                                let every: Vec<String> =
                                    review.items().map(|(_, item)| item_key(item)).collect();
                                review.off.extend(every);
                            } else {
                                review.off.clear();
                            }
                            cx.notify();
                        }),
                        ui,
                        cx,
                    ))
                }),
        )
        .child(
            crate::app::scroll_list("traces-list", div().size_full().pr_2().child(list), 0., cx)
                .flex_1()
                .min_h_0(),
        )
        .when(total > 0, |panel| {
            panel.child(forever).when(permanent_items, |panel| {
                panel.child(
                    div()
                        .text_xs()
                        .text_color(p.dim)
                        .child(tr.leftovers_backup_note),
                )
            })
        })
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .pt_3()
                .border_t_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(p.muted)
                        .child(if total > 0 || busy {
                            summary
                        } else {
                            String::new()
                        }),
                )
                .when(!busy, |row| {
                    row.child(button(
                        "traces-keep",
                        if total == 0 && !searching {
                            tr.leftovers_close
                        } else {
                            tr.leftovers_keep
                        },
                        None,
                        ButtonKind::Secondary,
                        cx.listener(close),
                        ui,
                        cx,
                    ))
                    .when(!chosen.is_empty() && !searching, |row| {
                        row.child(button(
                            "traces-remove",
                            tr.leftovers_recycle,
                            Some(IconName::Trash),
                            ButtonKind::Danger,
                            go,
                            ui,
                            cx,
                        ))
                    })
                }),
        );
    // While programs are being uninstalled, a click outside doesn't close it.
    let outside = cx.listener(move |this, _: &ClickEvent, _, cx| {
        if !searching {
            this.programs.leftovers.close();
            crate::uninstall_open::own_last(this, cx);
            cx.notify();
        }
    });
    Some(modal("traces-backdrop", panel, outside))
}

/// Where the copies of this removal go: `%APPDATA%\AFLA TWEAKS\tracce\<now>`.
fn backup_folder() -> PathBuf {
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    crate::settings_store::data_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("tracce")
        .join(stamp)
}

/// Removes the ticked traces, off the window's thread: as the user first,
/// then what Windows refused as administrator (Windows asks once). Every
/// program's result goes to the log (Install tag), a sign says the total.
fn remove_chosen(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let review = &mut app.programs.leftovers;
    let chosen = review.chosen();
    if chosen.is_empty() || review.busy {
        return;
    }
    review.busy = true;
    cx.notify();
    let forever = review.forever;
    let traces: Vec<Leftover> = chosen.iter().map(|(_, item)| item.clone()).collect();
    let task = cx.background_executor().spawn(async move {
        let backup = backup_folder();
        let outcomes = afla_system::leftovers::remove(&traces, forever, &backup);
        let mut gone: HashSet<String> = HashSet::new();
        let mut denied: Vec<Leftover> = Vec::new();
        let mut still: Vec<(Leftover, String)> = Vec::new();
        for (item, outcome) in traces.into_iter().zip(outcomes) {
            match outcome {
                Outcome::Removed => {}
                Outcome::Gone => {
                    gone.insert(item_key(&item));
                }
                Outcome::Denied => denied.push(item),
                Outcome::Failed(why) => still.push((item, why)),
            }
        }
        if !denied.is_empty() {
            match afla_system::leftovers::remove_as_admin(&denied, forever) {
                Ok(left) => still.extend(left.into_iter().map(|item| (item, "0x5".to_string()))),
                Err(why) => still.extend(denied.into_iter().map(|item| (item, why.clone()))),
            }
        }
        (still, gone)
    });
    cx.spawn(async move |this, cx| {
        let (still, gone) = task.await;
        let _ = this.update(cx, |this, cx| {
            let tr = crate::i18n::tr(cx);
            let skipped: HashSet<String> = still
                .iter()
                .map(|(item, _)| item_key(item))
                .chain(gone)
                .collect();
            let mut names: Vec<&str> = Vec::new();
            for (name, _) in &chosen {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
            let (mut count, mut size) = (0, 0);
            for name in names {
                let done: Vec<&Leftover> = chosen
                    .iter()
                    .filter(|(owner, item)| owner == name && !skipped.contains(&item_key(item)))
                    .map(|(_, item)| item)
                    .collect();
                if done.is_empty() {
                    continue;
                }
                let bytes: u64 = done.iter().map(|item| item.size).sum();
                count += done.len();
                size += bytes;
                crate::logs::info(
                    cx,
                    LogTag::Install,
                    tr.log_leftovers_recycled
                        .replace("{name}", name)
                        .replace("{items}", &items(tr, done.len()))
                        .replace("{size}", &format::bytes(bytes)),
                );
            }
            for (item, why) in &still {
                let what = match &item.value {
                    Some(value) => format!(r"{}\{value}", item.target),
                    None => item.target.clone(),
                };
                crate::logs::error(
                    cx,
                    LogTag::Install,
                    format!("{}: {why}", tr.log_leftover_failed.replace("{path}", &what)),
                );
            }
            let sign = if still.is_empty() {
                tr.leftovers_done
                    .replace("{items}", &items(tr, count))
                    .replace("{size}", &format::bytes(size))
            } else {
                tr.leftovers_partly
                    .replace("{items}", &items(tr, count))
                    .replace("{failed}", &still.len().to_string())
            };
            crate::settings_store::show_tip(cx, sign);
            this.programs.leftovers = Review::default();
            crate::uninstall_open::own_last(this, cx);
            cx.notify();
        });
    })
    .detach();
}

/// Development builds: AFLA_DEV_PROGRAMS_POPUP=leftovers shows the window
/// with made-up traces of every kind (nothing is looked for on disk), one
/// program still being looked into.
pub fn example() -> Review {
    let local =
        std::env::var("LOCALAPPDATA").unwrap_or_else(|_| r"C:\Users\Prova\AppData\Local".into());
    let roaming =
        std::env::var("APPDATA").unwrap_or_else(|_| r"C:\Users\Prova\AppData\Roaming".into());
    let trace =
        |kind: Kind, target: String, value: Option<&str>, size: u64, admin: bool| Leftover {
            kind,
            target,
            value: value.map(str::to_string),
            detail: None,
            size,
            admin,
        };
    let mut review = Review::start(&[
        ("Notion.Notion".to_string(), "Notion".to_string()),
        ("Brave.Brave".to_string(), "Brave".to_string()),
    ]);
    review.found(
        "Notion.Notion",
        vec![
            trace(
                Kind::Folder,
                format!(r"{local}\notion-updater"),
                None,
                118_814_216,
                false,
            ),
            trace(
                Kind::Folder,
                format!(r"{roaming}\Notion"),
                None,
                41_203_712,
                false,
            ),
            trace(
                Kind::Shortcut,
                format!(r"{roaming}\Microsoft\Windows\Start Menu\Programs\Notion.lnk"),
                None,
                2_250,
                false,
            ),
            trace(
                Kind::RegistryKey,
                r"HKCU\Software\Notion".to_string(),
                None,
                0,
                false,
            ),
            trace(
                Kind::StartupEntry,
                r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
                Some("Notion Updater"),
                0,
                false,
            ),
            Leftover {
                detail: Some(format!(r"{local}\notion-updater\notion-updater.exe")),
                ..trace(Kind::Task, r"\Notion Update".to_string(), None, 0, true)
            },
        ],
    );
    review.set("Brave.Brave", Progress::Searching);
    if crate::app::dev_env("AFLA_DEV_OWN_LAST").is_some() {
        review.found("Notion.Notion", Vec::new());
        review.add_last("AFLA TWEAKS".into(), "AFLA TWEAKS".into());
    }
    review
}

#[cfg(test)]
mod tests {
    use super::{InstalledApp, Progress, entry_for, example, short};

    fn app(name: &str) -> InstalledApp {
        InstalledApp {
            name: name.to_string(),
            ..InstalledApp::default()
        }
    }

    #[test]
    fn winget_names_find_windows_entries() {
        let installed = [
            app("Notion 7.44.1"),
            app("Notion Calendar"),
            app("7-Zip 24.08 (x64)"),
        ];
        assert_eq!(
            entry_for("Notion", &installed).map(|a| a.name.as_str()),
            Some("Notion 7.44.1")
        );
        assert_eq!(
            entry_for("7-Zip", &installed).map(|a| a.name.as_str()),
            Some("7-Zip 24.08 (x64)")
        );
        assert_eq!(
            entry_for("Notion Calendar", &installed).map(|a| a.name.as_str()),
            Some("Notion Calendar")
        );
        assert!(entry_for("Brave", &installed).is_none());
        let epic = InstalledApp {
            arp_id: r"EPIC\1".to_string(),
            ..app("Brave")
        };
        assert!(entry_for("Brave", &[epic]).is_none());
    }

    #[test]
    fn paths_are_shortened_at_whole_folders_only() {
        let Ok(local) = std::env::var("LOCALAPPDATA") else {
            return;
        };
        assert_eq!(
            short(&format!(r"{local}\notion-updater")),
            r"%LOCALAPPDATA%\notion-updater"
        );
        assert!(!short(&format!(r"{local}Low\Prova")).starts_with("%LOCALAPPDATA%"));
    }

    /// AFLA TWEAKS waits for the others without holding back their traces.
    #[test]
    fn the_app_itself_goes_last() {
        assert!(crate::uninstall_open::is_own("AFLA TWEAKS"));
        assert!(!crate::uninstall_open::is_own("AFLA TWEAKS Helper"));
        let mut review = example();
        review.add_last(r"ARP\User\X64\AFLA TWEAKS".into(), "AFLA TWEAKS".into());
        review.found("Brave.Brave", Vec::new());
        assert!(!review.in_progress());
        assert!(!review.nothing_to_show(), "Notion left something");
        review.found("Notion.Notion", Vec::new());
        assert!(review.nothing_to_show());
        review.set("Brave.Brave", Progress::Failed);
        assert!(!review.nothing_to_show(), "a failure is to be read");
    }

    #[test]
    fn every_trace_starts_ticked_and_closing_keeps_everything() {
        let mut review = example();
        assert_eq!(review.chosen().len(), 6);
        assert!(review.in_progress(), "Brave is still being looked into");
        review.found("Brave.Brave", Vec::new());
        assert!(!review.in_progress());
        review.set("Brave.Brave", Progress::Done);
        let first = super::item_key(&review.groups[0].items[0]);
        review.off.insert(first);
        assert_eq!(review.chosen().len(), 5);
        assert!(review.close());
        assert!(review.groups.is_empty() && !review.open);
        assert!(!review.close());
    }
}
