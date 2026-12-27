//! A distribution's own sheet: how it looks, what it is, what it needs and
//! its maker's site.

use afla_core::distributions::{Family, needs_avx2, unpacked, updates_until};
use afla_core::linux::{Limit, Online};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::*;

use super::{LinuxState, actions};
use crate::app::AflaApp;
use crate::assets::distribution_icon;
use crate::i18n::{Both, Tr, linux as text};
use crate::programs_page::icon_or_initial;
use crate::settings_store::settings;
use crate::widgets::*;

/// Of the terminal in the picture: dark on a light theme too, as Windows
/// opens it.
const TERMINAL: u32 = 0x0C0C0C;
const TERMINAL_BAR: u32 = 0x1F1F1F;
const TERMINAL_TEXT: u32 = 0xF2F2F2;

fn size(bytes: u64) -> String {
    afla_core::format::bytes(bytes)
}

/// The maker's logo on its color; without one, the name's initial.
pub fn mark(name: &str, title: &str, px: f32, ui: &Ui) -> AnyElement {
    let p = ui.p;
    let family = Family::of(name);
    let Some((family, color)) = family.and_then(|family| Some((family, family.color()?))) else {
        return icon_or_initial(None, title, px, &p);
    };
    div()
        .size(size_px(px))
        .flex_shrink_0()
        .rounded(size_px(px * 0.3))
        .bg(rgb(color))
        .border_1()
        .border_color(p.border_strong)
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path(distribution_icon(family))
                .size(size_px(px * 0.58))
                .text_color(white()),
        )
        .into_any_element()
}

/// What there is to download, for a row: "418 MB".
pub fn weight(one: &Online, at: usize) -> Option<String> {
    let bytes = size(one.bytes?);
    Some(text::DOWNLOAD_SHORT[at].replace("{size}", &bytes))
}

/// Of the desktop in the picture: XFCE's own light panels, on a light theme
/// and on a dark one.
const PANEL: u32 = 0xF4F4F2;
const PANEL_TEXT: u32 = 0x2E3436;

/// The desktop in its window, with something open on it.
fn desktop(title: &str, color: Hsla, open: Div, at: usize) -> Div {
    let light: Hsla = rgb(PANEL).into();
    let dark: Hsla = rgb(PANEL_TEXT).into();
    let bar = || {
        h_flex()
            .gap_2()
            .items_center()
            .px_2()
            .py(size_px(3.))
            .bg(light)
            .text_size(text_px(10.))
            .text_color(dark)
    };
    let shape = |icon, size: f32, color: Hsla| {
        Icon::new(icon)
            .size(size_px(size))
            .flex_shrink_0()
            .text_color(color)
    };
    let icon = |icon, name: Both| {
        v_flex()
            .gap(size_px(2.))
            .items_center()
            .child(shape(icon, 20., light))
            .child(div().text_size(text_px(9.)).child(name[at]))
    };
    let dock = [
        IconName::Terminal,
        IconName::Folder,
        IconName::Globe,
        IconName::Search,
    ];
    v_flex()
        .flex_1()
        .min_w(size_px(330.))
        .rounded(px(R_INNER))
        .overflow_hidden()
        .border_1()
        .border_color(light.opacity(0.3))
        .shadow_lg()
        .child(
            bar()
                .rounded_t(px(R_INNER))
                .child(div().w(size_px(33.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_center()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title.to_string()),
                )
                .child(shape(IconName::Minus, 11., dark))
                .child(shape(IconName::Square, 9., dark))
                .child(shape(IconName::X, 11., dark)),
        )
        .child(
            bar()
                .border_t_1()
                .border_color(dark.opacity(0.15))
                .child(shape(IconName::LayoutGrid, 11., dark))
                .child(div().flex_1().child(text::DRAWN[0][at]))
                .child("10:24"),
        )
        .child(
            v_flex()
                .gap_3()
                .p_3()
                .rounded_b(px(R_INNER))
                .bg(linear_gradient(
                    135.,
                    linear_color_stop(color.blend(black().opacity(0.72)), 0.),
                    linear_color_stop(color.blend(black().opacity(0.38)), 1.),
                ))
                .text_color(light)
                .child(
                    h_flex()
                        .gap_4()
                        .items_start()
                        .child(
                            v_flex()
                                .gap_3()
                                .child(icon(IconName::Folder, text::DRAWN[1]))
                                .child(icon(IconName::Trash, text::DRAWN[2])),
                        )
                        .child(open),
                )
                .child(
                    h_flex().justify_center().child(
                        h_flex()
                            .gap_2()
                            .px_2()
                            .py(size_px(3.))
                            .rounded(px(R_INNER / 2.))
                            .bg(light)
                            .children(dock.map(|icon| shape(icon, 13., dark))),
                    ),
                ),
        )
}

/// The picture at the top: the desktop, or the terminal as it opens, with the
/// first commands.
fn banner(family: Option<Family>, name: &str, title: &str, ui: &Ui, at: usize) -> Div {
    let p = ui.p;
    let color: Hsla = (family.and_then(Family::color)).map_or(p.accent, |color| rgb(color).into());
    let light: Hsla = rgb(TERMINAL_TEXT).into();
    let prompt = family.map_or("alex@pc:~$", Family::prompt);
    let line = |command: Option<&'static str>| {
        let mut lines: Vec<&'static str> = prompt.lines().collect();
        let last = lines.pop().unwrap_or_default();
        v_flex()
            .children(
                lines
                    .into_iter()
                    .map(|line| div().text_color(p.green).child(line)),
            )
            .child(
                h_flex()
                    .gap(size_px(7.))
                    .items_center()
                    .child(div().flex_shrink_0().text_color(p.green).child(last))
                    .child(match command {
                        Some(command) => div().min_w_0().truncate().child(command),
                        // Where the next one is typed.
                        None => div().w(size_px(7.)).h(size_px(14.)).bg(light),
                    }),
            )
    };
    let commands = family.map_or(["uname -a", "cat /etc/os-release"], Family::commands);
    let has_desktop = has_desktop(family);
    let terminal = v_flex()
        .flex_1()
        .min_w(size_px(if has_desktop { 200. } else { 270. }))
        .rounded(px(R_INNER))
        .overflow_hidden()
        .bg(rgb(TERMINAL))
        .border_1()
        .border_color(light.opacity(0.16))
        .shadow_lg()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .px_3()
                .py(size_px(6.))
                .rounded_t(px(R_INNER))
                .bg(rgb(TERMINAL_BAR))
                .text_xs()
                .text_color(light)
                .child(
                    Icon::new(IconName::Terminal)
                        .size(size_px(12.))
                        .flex_shrink_0(),
                )
                .child(div().flex_1().min_w_0().truncate().child(title.to_string()))
                .child(
                    Icon::new(IconName::X)
                        .size(size_px(11.))
                        .flex_shrink_0()
                        .text_color(light.opacity(0.6)),
                ),
        )
        .child(
            v_flex()
                .p_3()
                .gap(size_px(4.))
                .font_family(MONO)
                .text_size(text_px(11.5))
                .text_color(light)
                .child(line(Some(commands[0])))
                .child(line(Some(commands[1])))
                .child(line(None)),
        );
    let picture = match has_desktop {
        true => desktop(title, color, terminal, at),
        false => terminal,
    };
    v_flex()
        .gap_2()
        .child(
            h_flex()
                .flex_wrap()
                .gap(size_px(22.))
                .items_center()
                .p(size_px(20.))
                .rounded(px(R_TILE))
                .border_1()
                .border_color(p.border)
                .bg(linear_gradient(
                    120.,
                    linear_color_stop(color.opacity(0.62), 0.),
                    linear_color_stop(color.opacity(0.14), 1.),
                ))
                .child(mark(name, title, 72., ui))
                .child(picture),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(text::PREVIEW[usize::from(!has_desktop)][at]),
        )
}

fn has_desktop(family: Option<Family>) -> bool {
    family.is_some_and(|family| family.desktop(false).is_some())
}

fn this_year() -> i64 {
    let days = crate::settings_store::now_unix() / 86_400;
    afla_core::schedule::civil(days as i64).0
}

/// What it needs and how it is made.
fn facts(
    family: Option<Family>,
    name: &str,
    bytes: Option<u64>,
    memory: Option<u64>,
    at: usize,
) -> Vec<(IconName, Both, String)> {
    let mut facts = Vec::new();
    if let Some(bytes) = bytes {
        facts.push((IconName::Download, text::DOWNLOAD, size(bytes)));
    }
    if let Some(bytes) = unpacked(name) {
        let said = text::ABOUT_SIZE[at].replace("{size}", &size(bytes));
        facts.push((IconName::HardDrive, text::ON_DISK, said));
    }
    if let Some(family) = family {
        let said = match family.memory_mb() {
            Some(mb) => size(mb * 1024 * 1024),
            None => text::NOT_SAID[at].to_string(),
        };
        facts.push((IconName::MemoryStick, text::MEMORY, said));
    }
    if let Some(memory) = memory {
        let said = text::UP_TO[at].replace("{size}", &size(memory));
        facts.push((IconName::Gauge, text::MEMORY_HERE, said));
    }
    if needs_avx2(name) {
        let here = text::AVX2[usize::from(!afla_system::linux::has_avx2())];
        facts.push((IconName::Cpu, text::PROCESSOR, here[at].to_string()));
    }
    if has_desktop(family) {
        facts.push((IconName::Monitor, text::USED, text::IN_A_WINDOW[at].into()));
    }
    if let Some(family) = family {
        let updates = match updates_until(name) {
            Some(year) if i64::from(year) >= this_year() => {
                text::UPDATES_UNTIL[at].replace("{year}", &year.to_string())
            }
            Some(year) => text::UPDATES_ENDED[at].replace("{year}", &year.to_string()),
            None => text::updates(family).map_or(String::new(), |said| said[at].to_string()),
        };
        if !updates.is_empty() {
            facts.push((IconName::RefreshCw, text::UPDATES, updates));
        }
        let programs = family.packages().to_string();
        facts.push((IconName::Package, text::PROGRAMS, programs));
    }
    facts.push((IconName::Terminal, text::WSL_NAME, name.to_string()));
    facts
}

pub fn dialog(
    app: &AflaApp,
    name: &str,
    ui: &Ui,
    tr: &'static Tr,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let state: &LinuxState = &app.linux;
    let one = state.listed(name);
    let title = one.map_or(name, |one| one.title.as_str()).to_string();
    let family = Family::of(name);
    let shut =
        |this: &mut AflaApp, _: &ClickEvent, window: &mut Window, cx: &mut Context<AflaApp>| {
            this.linux.close_dialog();
            window.focus(&this.focus, cx);
            cx.notify();
        };
    let memory = (state.facts.as_ref())
        .map(|facts| u64::from(facts.may_use(Limit::Memory)) << 20)
        .filter(|bytes| *bytes > 0);
    let head = h_flex()
        .gap_4()
        .items_center()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_size(text_px(22.))
                        .line_height(text_px(27.5))
                        .font_weight(FontWeight::EXTRA_BOLD)
                        .child(title.clone()),
                )
                .children(family.map(|family| {
                    div()
                        .text_sm()
                        .text_color(p.muted)
                        .child(text::made_by(family)[at])
                })),
        )
        .child(icon_button(
            "linux-sheet-close",
            IconName::X,
            tr.close,
            34.,
            p.surface,
            Some(Box::new(cx.listener(shut))),
            ui,
            cx,
        ));
    let facts = facts(family, name, one.and_then(|one| one.bytes), memory, at);
    let mut grid = fitting_grid("linux-facts", 2, 240. * settings(cx).text_factor(), cx).gap_2();
    for (icon, what, value) in facts {
        grid = grid.child(crate::details::fact(icon, p.muted, what[at], value, &p));
    }
    let about = family.map_or(text::UNKNOWN, text::about);
    let body = v_flex()
        .gap_5()
        // Clear of the scrollbar.
        .pr_3()
        .child(banner(family, name, &title, ui, at))
        .child(
            div()
                .text_size(text_px(15.))
                .line_height(text_px(24.))
                .child(about[at]),
        )
        .child(grid)
        .children(
            (family.and_then(Family::memory_mb))
                .map(|_| body_text(text::MEMORY_NOTE[at], &p).text_xs()),
        )
        .children(
            (family.and_then(Family::color)).map(|_| body_text(text::LOGO_NOTE[at], &p).text_xs()),
        );
    let site = family.map(|family| {
        button(
            "linux-site",
            text::SITE[at],
            Some(IconName::ExternalLink),
            ButtonKind::Secondary,
            move |_: &ClickEvent, _: &mut Window, cx: &mut App| cx.open_url(family.site()),
            ui,
            cx,
        )
    });
    let actions = one.map(|one| actions(state, one, false, ui, at, cx));
    let waits = (one.is_some() && !state.ready() && state.work.is_none() && !state.here(name))
        .then(|| body_text(text::LIST_WAITS[at], &p).text_xs());
    let panel = crate::details::panel("linux-sheet", title, 680., &p)
        .child(head)
        .child(crate::app::dialog_body("linux-sheet-body", body))
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(div().flex_1().min_w(size_px(160.)).children(waits))
                .children(site)
                .children(actions.into_iter().flatten()),
        );
    crate::app::modal("linux-sheet-backdrop", panel, cx.listener(shut))
}
