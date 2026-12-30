//! The small pictures of the Personalization page: a Windows made of plain
//! boxes, drawn from the switches as they are now, so each change shows. The
//! colors are Windows' own, not the app's theme.

use std::collections::HashMap;
use std::sync::Arc;

use afla_core::look::{COLORS, Part, Place, Rgb, Wallpaper};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    BACKGROUND, FILES_CARD, PERFORMANCE_CARD, Read, SELECTION, TASKBAR_CARD, WINDOWS_CARD, is_on,
    laid,
};
use crate::app::AflaApp;
use crate::i18n::Both;
use crate::i18n::personalize as text;
use crate::motion::{Motion, ease_out};
use crate::theme::contrast;
use crate::widgets::{R_TILE, glow_shadow, id2, size_px, text_px};

/// How long a mark takes to cross its cell, in ms.
const SLIDE_MS: f32 = 500.;
const HEIGHT: f32 = 230.;
const TASKBAR_HEIGHT: f32 = 28.;

/// A program of the pictures: name, icon, color and how many windows it has.
type Program = (Both, IconName, u32, usize);
const FOLDER: u32 = 0xF2B632;
const EXPLORER: Program = (text::PIC_FILES, IconName::Folder, FOLDER, 1);
const BROWSER: Program = (text::PIC_BROWSER, IconName::Globe, 0x2F8FE8, 2);
/// The one that asks for attention; it is on the second screen.
const CHAT: Program = (text::PIC_CHAT, IconName::MessageCircle, 0x22A565, 1);

/// Every switch as it is now, and the colors the pictures need.
pub struct Look {
    values: HashMap<&'static str, u32>,
    accent: Hsla,
    selection: [Hsla; 2],
    wallpaper: Option<Wallpaper>,
    previews: HashMap<String, Arc<Image>>,
    behind: Hsla,
    /// The Start menu above the taskbars.
    start_first: bool,
    at: usize,
    m: Motion,
}

/// The colors of a window or of the taskbar.
#[derive(Clone, Copy)]
struct Paint {
    bg: Hsla,
    text: Hsla,
    line: Hsla,
}

fn hex(number: u32) -> Hsla {
    rgb(number).into()
}

/// Black or white, whichever reads better on `bg`.
fn on(bg: Hsla) -> Hsla {
    if contrast(black(), bg) > contrast(white(), bg) {
        black()
    } else {
        white()
    }
}

impl Look {
    pub(super) fn new(app: &AflaApp, read: &Read, at: usize, m: Motion) -> Self {
        let mut values: HashMap<_, _> = afla_core::look::all()
            .filter_map(|switch| {
                let value = match switch.place {
                    Place::Number { absent, .. } => {
                        read.switches.get(switch.key)?.clone().ok()?.or(absent)?
                    }
                    _ => is_on(app, read, switch).ok()?.into(),
                };
                Some((switch.key, value))
            })
            .collect();
        // Development builds only: AFLA_DEV_LOOK=<key>=<number>,… shows the
        // pictures with these values, without changing Windows.
        for (key, value) in crate::app::dev_env("AFLA_DEV_LOOK")
            .unwrap_or_default()
            .split(',')
            .filter_map(|pair| pair.split_once('='))
        {
            let known = afla_core::look::all().find(|switch| switch.key == key);
            if let Some((switch, value)) = known.zip(value.parse().ok()) {
                values.insert(switch.key, value);
            }
        }
        let color = |color: Rgb| hex(color.number());
        let found = read.wallpaper.as_ref().ok();
        Self {
            values,
            accent: color(read.accent.unwrap_or(COLORS[0])),
            selection: Part::BOTH
                .map(|part| color(read.selection[part as usize].unwrap_or(part.default()))),
            wallpaper: found.cloned(),
            previews: read.previews.clone(),
            behind: found.map_or(hex(0x2B4A6B), |found| color(found.color)),
            start_first: app.look.start_first.get(),
            at,
            m,
        }
    }

    fn on(&self, key: &str) -> bool {
        self.number(key, 0) != 0
    }

    fn number(&self, key: &str, unknown: u32) -> u32 {
        self.values.get(key).copied().unwrap_or(unknown)
    }

    fn word(&self, words: Both) -> &'static str {
        words[self.at]
    }

    /// The colors of the programs' windows.
    fn app(&self) -> Paint {
        paint(self.on("dark_apps"))
    }

    /// The colors of the taskbar and Start. Windows puts its accent there only
    /// when it is dark.
    fn shell(&self) -> Paint {
        let dark = self.on("dark_windows");
        let mut paint = paint(dark);
        if dark && self.on("accent_taskbar") {
            // Windows takes a darker shade of it, always under white text.
            paint.bg = self.accent.blend(black().opacity(0.6));
            paint.text = white();
            paint.line = paint.text.opacity(0.25);
        }
        if self.on("transparency") {
            paint.bg = paint.bg.opacity(0.86);
        }
        paint
    }
}

fn paint(dark: bool) -> Paint {
    if dark {
        Paint {
            bg: hex(0x202020),
            text: hex(0xF5F5F5),
            line: hex(0x454545),
        }
    } else {
        Paint {
            bg: hex(0xF5F5F5),
            text: hex(0x1B1B1B),
            line: hex(0xCFCFCF),
        }
    }
}

/// The picture of a card.
pub fn picture(look: &Look, card: &str) -> Option<AnyElement> {
    let (id, name, pictures) = match card {
        BACKGROUND => ("look-picture-background", text::BACKGROUND, screens(look)),
        SELECTION => (
            "look-picture-selection",
            text::SELECTION,
            vec![selection(look)],
        ),
        WINDOWS_CARD => ("look-picture-windows", text::WINDOWS, vec![windows(look)]),
        TASKBAR_CARD => (
            "look-picture-taskbar",
            text::TASKBAR,
            if look.start_first {
                vec![start_menu(look), taskbars(look)]
            } else {
                vec![taskbars(look), start_menu(look)]
            },
        ),
        FILES_CARD => ("look-picture-files", text::FILES, vec![files(look)]),
        PERFORMANCE_CARD => (
            "look-picture-performance",
            text::PERFORMANCE,
            vec![performance(look), animations(look)],
        ),
        _ => return None,
    };
    Some(
        v_flex()
            .id(id)
            .role(Role::Image)
            .aria_label(format!("{}: {}", look.word(text::PREVIEW), look.word(name)))
            .gap_3()
            .children(pictures)
            .into_any_element(),
    )
}

// ---------------------------------------------------------------- Pieces

fn words(words: impl Into<SharedString>, size: f32, color: Hsla) -> Div {
    div()
        .min_w_0()
        .truncate()
        .text_size(text_px(size))
        .line_height(text_px(size * 1.35))
        .text_color(color)
        .child(words.into())
}

fn glyph(icon: IconName, size: f32, color: Hsla) -> Icon {
    Icon::new(icon).size(size_px(size)).text_color(color)
}

/// A line that stands for text.
fn line(width: f32, color: Hsla) -> Div {
    div()
        .w(size_px(width))
        .h(size_px(4.))
        .rounded_full()
        .bg(color)
}

/// The first screen with the user's own background.
fn desktop(look: &Look) -> Div {
    screen(look, 0)
}

/// A screen with its background; the first one's when it isn't there.
fn screen(look: &Look, index: usize) -> Div {
    let picture = look.wallpaper.as_ref().and_then(|found| {
        let screen = found.screens.get(index).or(found.screens.first())?;
        let image = look.previews.get(&screen.picture)?.clone();
        Some(laid(image, screen, found))
    });
    div()
        .relative()
        .w_full()
        .h(size_px(HEIGHT))
        .rounded(px(R_TILE))
        .overflow_hidden()
        .border_1()
        .border_color(black().opacity(0.4))
        .bg(look.behind)
        .children(picture)
}

/// A program's window with its title bar.
fn window(look: &Look, title: &'static str, content: impl IntoElement) -> Div {
    let paint = look.app();
    let (title_bg, title_text, edge) = if look.on("accent_titles") {
        (look.accent, on(look.accent), look.accent)
    } else {
        (paint.bg, paint.text, paint.line)
    };
    v_flex()
        .rounded(px(7.))
        .overflow_hidden()
        .border_1()
        .border_color(edge)
        .bg(paint.bg)
        .child(
            h_flex()
                .flex_shrink_0()
                .h(size_px(22.))
                .px_2()
                .gap_2()
                .items_center()
                .bg(title_bg)
                .child(words(title, 10., title_text).flex_1())
                .children(
                    [IconName::Minus, IconName::Square, IconName::X]
                        .map(|icon| glyph(icon, 9., title_text)),
                ),
        )
        .child(content)
}

/// A program's buttons on a taskbar: one icon, or one with its name for each
/// window.
fn program(look: &Look, (name, icon, color, windows): Program, apart: bool) -> Vec<Div> {
    let shell = look.shell();
    let asks = name == CHAT.0;
    let count = if apart { windows } else { 1 };
    (0..count)
        .map(|_| {
            h_flex()
                .relative()
                .min_w_0()
                .h(size_px(22.))
                .px(size_px(4.))
                .gap(size_px(4.))
                .items_center()
                .rounded(px(4.))
                .bg(if asks && look.on("taskbar_flashing") {
                    hex(0xE8622C).opacity(0.75)
                } else {
                    shell.text.opacity(0.08)
                })
                .child(
                    div()
                        .relative()
                        .flex_shrink_0()
                        .child(glyph(icon, 14., hex(color)))
                        .when(asks && look.on("taskbar_badges"), |icon| {
                            icon.child(
                                div()
                                    .absolute()
                                    .top(size_px(-4.))
                                    .right(size_px(-5.))
                                    .size(size_px(10.))
                                    .rounded_full()
                                    .bg(hex(0xC42B1C))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .child(words("3", 7., white())),
                            )
                        }),
                )
                .when(apart, |button| {
                    button.child(words(look.word(name), 9., shell.text).max_w(size_px(52.)))
                })
        })
        .collect()
}

/// The taskbar at the bottom of a screen. `apart`: a button for each window.
fn taskbar(look: &Look, programs: &[Program], apart: bool, main: bool) -> Div {
    let shell = look.shell();
    let search = look.number("taskbar_search", 2);
    let mut buttons = h_flex().min_w_0().gap(size_px(4.)).items_center().child(
        // The Start button.
        div()
            .flex_shrink_0()
            .size(size_px(14.))
            .grid()
            .grid_cols(2)
            .gap(px(1.))
            .children((0..4).map(|_| div().rounded(px(1.)).bg(hex(0x3FA9F5)))),
    );
    if main && search != 0 {
        // Values of Windows: 1 the icon, 2 the box, 3 the icon and its name.
        buttons = buttons.child(
            h_flex()
                .flex_shrink_0()
                .h(size_px(18.))
                .px(size_px(5.))
                .gap(size_px(4.))
                .items_center()
                .rounded_full()
                .when(search != 1, |field| {
                    field
                        .bg(shell.text.opacity(0.1))
                        .border_1()
                        .border_color(shell.line)
                })
                .when(search == 2, |field| field.w(size_px(84.)))
                .child(glyph(IconName::Search, 11., shell.text))
                .when(search != 1, |field| {
                    field.child(words(look.word(text::PIC_SEARCH), 9., shell.text))
                }),
        );
    }
    if main && look.on("task_view") {
        buttons = buttons.child(glyph(IconName::Layers, 14., shell.text));
    }
    for one in programs {
        buttons = buttons.children(program(look, *one, apart));
    }
    let clock = if main && look.on("seconds") {
        "18:30:25"
    } else {
        "18:30"
    };
    let clock = words(clock, 9., shell.text).flex_shrink_0();
    let bar = h_flex()
        .absolute()
        .bottom_0()
        .left_0()
        .w_full()
        .h(size_px(TASKBAR_HEIGHT))
        .px(size_px(8.))
        .gap(size_px(6.))
        .items_center()
        .bg(shell.bg)
        .border_t_1()
        .border_color(shell.line);
    if look.on("taskbar_center") {
        bar.child(div().flex_1())
            .child(buttons)
            .child(h_flex().flex_1().justify_end().child(clock))
    } else {
        bar.child(buttons).child(div().flex_1()).child(clock)
    }
}

// ---------------------------------------------------------------- Pictures

/// Each screen with its background and, with more than one, its number.
fn screens(look: &Look) -> Vec<Div> {
    let count = look.wallpaper.as_ref().map_or(1, |all| all.screens.len());
    (0..count.max(1))
        .map(|index| {
            let number = (count > 1).then(|| {
                let name = format!("{} {}", look.word(text::SCREEN), index + 1);
                div()
                    .absolute()
                    .left(size_px(10.))
                    .top(size_px(10.))
                    .px_2()
                    .py_1()
                    .rounded(px(5.))
                    .bg(black().opacity(0.6))
                    .child(words(name, 11., white()))
            });
            screen(look, index).children(number)
        })
        .collect()
}

/// The rectangle drawn on the desktop.
fn selection(look: &Look) -> Div {
    let [fill, border] = look.selection;
    desktop(look).child(
        div()
            .absolute()
            .left(relative(0.2))
            .top(relative(0.2))
            .w(relative(0.6))
            .h(relative(0.6))
            .border_1()
            .border_color(border)
            .bg(fill.opacity(0.35)),
    )
}

/// Windows' look: a window, a notification and the taskbar.
fn windows(look: &Look) -> Div {
    let (app, shell) = (look.app(), look.shell());
    desktop(look)
        .child(
            window(
                look,
                look.word(text::PIC_WINDOW),
                v_flex()
                    .p_3()
                    .gap_2()
                    .child(line(150., app.text.opacity(0.55)))
                    .child(line(190., app.text.opacity(0.3)))
                    .child(line(120., app.text.opacity(0.3)))
                    .child(
                        div()
                            .mt_2()
                            .w(size_px(64.))
                            .h(size_px(18.))
                            .rounded(px(4.))
                            .bg(look.accent),
                    ),
            )
            .absolute()
            .left(relative(0.06))
            .top(size_px(24.))
            .w(relative(0.46))
            .h(size_px(142.)),
        )
        .child(
            // A notification, in the colors of the taskbar.
            v_flex()
                .absolute()
                .right(size_px(10.))
                .bottom(size_px(TASKBAR_HEIGHT + 10.))
                .w(relative(0.3))
                .p(size_px(10.))
                .gap_2()
                .rounded(px(7.))
                .bg(shell.bg)
                .border_1()
                .border_color(shell.line)
                .child(words(look.word(text::PIC_NOTICE), 10., shell.text))
                .child(line(110., shell.text.opacity(0.4)))
                .child(line(80., shell.text.opacity(0.4))),
        )
        .child(taskbar(look, &[EXPLORER, BROWSER, CHAT], false, true))
}

/// The taskbar on the main screen and on a second one.
fn taskbars(look: &Look) -> Div {
    // 0 always combined, 1 only when the bar is full (here it is not), 2 never.
    let apart = |key| look.number(key, 0) != 0;
    let second = look.number("taskbar_screens", 1) != 0;
    let hides = look.on("taskbar_hides");
    // Which buttons go on which bar; the chat's window is on the second screen.
    let (first, other): (&[Program], &[Program]) = match look.number("taskbar_windows", 0) {
        _ if !second => (&[EXPLORER, BROWSER, CHAT], &[]),
        0 => (&[EXPLORER, BROWSER, CHAT], &[EXPLORER, BROWSER, CHAT]),
        1 => (&[EXPLORER, BROWSER, CHAT], &[CHAT]),
        _ => (&[EXPLORER, BROWSER], &[CHAT]),
    };
    let shell = look.shell();
    let entry = |icon, words_: Both| {
        h_flex()
            .gap_2()
            .items_center()
            .child(glyph(icon, 11., shell.text))
            .child(words(look.word(words_), 10., shell.text))
    };
    // What a right click on a button opens.
    let menu = v_flex()
        .absolute()
        .bottom(size_px(TASKBAR_HEIGHT + 8.))
        .left(relative(0.36))
        .w(size_px(150.))
        .p(size_px(9.))
        .gap(size_px(7.))
        .rounded(px(7.))
        .bg(shell.bg)
        .border_1()
        .border_color(shell.line)
        .when(look.on("start_recent_files"), |menu| {
            menu.child(words(
                look.word(text::PIC_RECENT),
                9.,
                shell.text.opacity(0.7),
            ))
            .child(entry(IconName::FileText, text::PIC_REPORT))
            .child(entry(IconName::Image, text::PIC_PHOTO))
            .child(div().h(px(1.)).bg(shell.line))
        })
        .child(entry(IconName::Globe, BROWSER.0))
        .when(look.on("taskbar_end_task"), |menu| {
            menu.child(entry(IconName::Ban, text::PIC_END))
        })
        .child(entry(IconName::X, text::PIC_CLOSE));
    let screen = |number: usize| {
        screen(look, number - 1).child(
            div()
                .absolute()
                .top(size_px(8.))
                .left(size_px(8.))
                .px_2()
                .rounded_full()
                .bg(black().opacity(0.55))
                .child(words(
                    format!("{} {number}", look.word(text::SCREEN)),
                    9.,
                    white(),
                )),
        )
    };
    h_flex()
        .w_full()
        .gap_3()
        .items_end()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(screen(1).child(menu).when(!hides, |screen| {
                    screen.child(taskbar(look, first, apart("taskbar_buttons"), true))
                })),
        )
        .child(
            div().w(relative(0.36)).flex_shrink_0().child(
                screen(2)
                    .h(size_px(HEIGHT * 0.7))
                    .when(second && !hides, |screen| {
                        screen.child(taskbar(look, other, apart("taskbar_other_buttons"), false))
                    }),
            ),
        )
}

/// The Start menu: pinned apps above, recommendations below.
fn start_menu(look: &Look) -> Div {
    let shell = look.shell();
    let (mut pins, advice) = match look.number("start_layout", 0) {
        1 => (3, 1),
        2 => (1, 3),
        _ => (2, 2),
    };
    let all = look.on("start_all_pins");
    pins += usize::from(all);
    let title = |name: Both| words(look.word(name), 9., shell.text).font_weight(FontWeight::BOLD);
    let mut found: Vec<(IconName, Both)> = Vec::new();
    if look.on("start_new_apps") {
        found.push((IconName::Sparkles, text::PIC_NEW_APP));
    }
    if look.on("start_recent_files") {
        let files = [
            (IconName::FileText, text::PIC_REPORT),
            (IconName::Image, text::PIC_PHOTO),
            (IconName::File, text::PIC_NOTES),
        ];
        found.extend(files.into_iter().cycle().take(advice * 2 - found.len()));
    }
    let recommended = if found.is_empty() {
        words(look.word(text::PIC_NOTHING), 9., shell.text.opacity(0.75)).into_any_element()
    } else {
        div()
            .grid()
            .grid_cols(2)
            .gap(size_px(7.))
            .children(found.into_iter().map(|(icon, name)| {
                h_flex()
                    .min_w_0()
                    .gap(size_px(6.))
                    .items_center()
                    .child(glyph(icon, 12., shell.text))
                    .child(words(look.word(name), 9., shell.text))
            }))
            .into_any_element()
    };
    let menu = v_flex()
        .w(size_px(300.))
        .p(size_px(12.))
        .gap(size_px(8.))
        .rounded(px(9.))
        .bg(shell.bg)
        .border_1()
        .border_color(shell.line)
        .child(
            h_flex()
                .child(title(text::PIC_PINNED).flex_1())
                .when(!all, |row| {
                    row.child(words(look.word(text::PIC_ALL), 9., shell.text))
                }),
        )
        .child(
            div()
                .grid()
                .grid_cols(6)
                .gap(size_px(7.))
                .children((0..pins * 6).map(|index| {
                    let color = COLORS[index % COLORS.len()].number();
                    div()
                        .mx_auto()
                        .size(size_px(17.))
                        .rounded(px(4.))
                        .bg(hex(color))
                })),
        )
        .child(title(text::PIC_ADVICE))
        .child(recommended);
    let row = h_flex()
        .absolute()
        .bottom(size_px(TASKBAR_HEIGHT + 6.))
        .left_0()
        .w_full()
        .px(size_px(8.))
        .when(look.on("taskbar_center"), |row| row.justify_center());
    desktop(look).child(row.child(menu)).child(taskbar(
        look,
        &[EXPLORER, BROWSER, CHAT],
        false,
        true,
    ))
}

/// File Explorer as it opens, and a folder open in it.
fn files(look: &Look) -> Div {
    let app = look.app();
    let faint = app.text.opacity(0.7);
    let opened = if look.on("this_pc") {
        window(
            look,
            look.word(text::PIC_THIS_PC),
            v_flex().p_3().gap_3().children(["C:", "D:"].map(|disk| {
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(glyph(IconName::HardDrive, 18., faint))
                    .child(
                        v_flex()
                            .gap_1()
                            .child(words(disk, 10., app.text))
                            .child(line(70., look.accent)),
                    )
            })),
        )
    } else {
        window(
            look,
            look.word(text::PIC_HOME),
            v_flex()
                .p_3()
                .gap_3()
                .child(
                    h_flex()
                        .gap_3()
                        .children([(); 3].map(|()| glyph(IconName::Folder, 24., hex(FOLDER)))),
                )
                .child(line(100., app.text.opacity(0.35)))
                .child(line(80., app.text.opacity(0.35))),
        )
    };
    // Icon and its color, name, extension, hidden, a shortcut.
    let hidden = look.on("hidden_files");
    let system = hidden && look.on("system_files");
    let rows = [
        (
            IconName::Folder,
            FOLDER,
            text::PIC_FOLDER,
            "",
            false,
            false,
            true,
        ),
        (
            IconName::Image,
            0x2F8FE8,
            text::PIC_HOLIDAY,
            ".jpg",
            false,
            false,
            true,
        ),
        (
            IconName::FileText,
            0xD0452F,
            text::PIC_DOCUMENT,
            ".pdf",
            false,
            false,
            true,
        ),
        (
            IconName::Gamepad2,
            0x7A5AD6,
            text::PIC_GAME,
            "",
            false,
            true,
            true,
        ),
        (
            IconName::File,
            0x8A8A8A,
            text::PIC_SECRET,
            ".txt",
            true,
            false,
            hidden,
        ),
        (
            IconName::Settings,
            0x8A8A8A,
            ["desktop", "desktop"],
            ".ini",
            true,
            false,
            system,
        ),
    ];
    let row_height = if look.on("compact") { 19. } else { 25. };
    let shown = rows.iter().filter(|row| row.6).count();
    let extensions = look.on("extensions");
    let list = v_flex().flex_1().min_h_0().p(size_px(6.)).children(
        rows.into_iter().filter(|row| row.6).enumerate().map(
            |(place, (icon, color, name, extension, dim, shortcut, _))| {
                let chosen = place == 1;
                let name = look.word(name);
                h_flex()
                    .flex_shrink_0()
                    .h(size_px(row_height))
                    .px_2()
                    .gap_2()
                    .items_center()
                    .rounded(px(4.))
                    .when(chosen, |row| row.bg(look.accent.opacity(0.28)))
                    .when(look.on("check_boxes"), |row| {
                        let mark = div()
                            .flex_shrink_0()
                            .size(size_px(12.))
                            .rounded(px(3.))
                            .border_1();
                        row.child(if chosen {
                            mark.border_color(look.accent).bg(look.accent).child(glyph(
                                IconName::Check,
                                10.,
                                on(look.accent),
                            ))
                        } else {
                            mark.border_color(faint)
                        })
                    })
                    .child(
                        div()
                            .relative()
                            .flex_shrink_0()
                            .when(dim, |icon| icon.opacity(0.5))
                            .child(glyph(icon, 15., hex(color)))
                            .when(shortcut && look.on("shortcut_arrow"), |icon| {
                                icon.child(
                                    div()
                                        .absolute()
                                        .left(size_px(-3.))
                                        .bottom(size_px(-2.))
                                        .size(size_px(9.))
                                        .bg(white())
                                        .child(glyph(IconName::ArrowUpRight, 9., hex(0x0F5FB5))),
                                )
                            }),
                    )
                    .child(
                        words(
                            if extensions {
                                format!("{name}{extension}")
                            } else {
                                name.to_string()
                            },
                            11.,
                            if dim { faint } else { app.text },
                        )
                        .flex_1(),
                    )
            },
        ),
    );
    let status = look.on("status_bar").then(|| {
        div()
            .flex_shrink_0()
            .px_3()
            .py(size_px(3.))
            .border_t_1()
            .border_color(app.line)
            .child(words(
                look.word(text::PIC_STATUS)
                    .replace("{count}", &shown.to_string()),
                9.,
                faint,
            ))
    });
    desktop(look).child(
        h_flex()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .p(size_px(14.))
            .gap(size_px(14.))
            .items_start()
            .child(opened.w(relative(0.32)).h(size_px(132.)).flex_shrink_0())
            .child(
                window(
                    look,
                    look.word(text::PIC_FOLDER_OPEN),
                    v_flex().flex_1().min_h_0().child(list).children(status),
                )
                .flex_1()
                .min_w_0()
                .h_full(),
            ),
    )
}

/// The letter A of a screen font without smoothing.
const JAGGED: [&str; 9] = [
    "...##...", "...##...", "..#..#..", "..#..#..", ".#....#.", ".######.", ".#....#.", "#......#",
    "#......#",
];

/// The effects of "Performance options" that show in a still picture.
fn performance(look: &Look) -> Div {
    let app = look.app();
    let shadow = |on: bool| {
        if on {
            vec![glow_shadow(black().opacity(0.6), 22., false)]
        } else {
            Vec::new()
        }
    };
    let image = if look.on("thumbnails") {
        // The photo itself.
        div()
            .size_full()
            .rounded(px(3.))
            .bg(linear_gradient(
                180.,
                linear_color_stop(hex(0x6EC1F5), 0.),
                linear_color_stop(hex(0x3E8E41), 1.),
            ))
            .child(
                div()
                    .mt(size_px(6.))
                    .ml(size_px(8.))
                    .size(size_px(10.))
                    .rounded_full()
                    .bg(hex(0xFFE27A)),
            )
            .into_any_element()
    } else {
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(glyph(IconName::Image, 28., hex(0x2F8FE8)))
            .into_any_element()
    };
    let letter = if look.on("font_smoothing") {
        div()
            .text_size(text_px(34.))
            .line_height(text_px(36.))
            .text_color(app.text)
            .child("A")
            .into_any_element()
    } else {
        v_flex()
            .children(JAGGED.map(|row| {
                h_flex().children(
                    row.chars()
                        .map(|dot| div().size(px(3.)).when(dot == '#', |dot| dot.bg(app.text))),
                )
            }))
            .into_any_element()
    };
    let front = window(
        look,
        look.word(text::PIC_FOLDER_OPEN),
        h_flex()
            .p_3()
            .gap_4()
            .items_center()
            .child(div().w(size_px(64.)).h(size_px(46.)).child(image))
            .child(letter),
    )
    .absolute()
    .left(relative(0.17))
    .top(size_px(18.))
    .w(relative(0.32))
    .h(size_px(104.))
    .shadow(shadow(look.on("window_shadows")));
    // A window while it is dragged: whole, or only its edge.
    let place = |window: Div| {
        window
            .absolute()
            .right(relative(0.05))
            .top(size_px(34.))
            .w(relative(0.32))
            .h(size_px(92.))
    };
    let dragged = if look.on("dragging") {
        place(
            window(
                look,
                look.word(text::PIC_DRAG),
                v_flex()
                    .p_3()
                    .gap_2()
                    .child(line(90., app.text.opacity(0.5)))
                    .child(line(60., app.text.opacity(0.3))),
            )
            .shadow(shadow(look.on("window_shadows"))),
        )
    } else {
        place(div().border_2().border_dashed().border_color(white()))
    };
    let pointer = |color: Hsla| glyph(IconName::MousePointer2, 17., color);
    let name = look.word(text::PIC_GAME);
    let [fill, edge] = look.selection;
    desktop(look)
        .child(
            // An icon of the desktop.
            v_flex()
                .absolute()
                .left(size_px(14.))
                .top(size_px(18.))
                .w(size_px(54.))
                .gap_1()
                .items_center()
                .child(glyph(IconName::Gamepad2, 26., white()))
                .child(
                    div()
                        .relative()
                        .when(look.on("label_shadows"), |label| {
                            label.child(
                                words(name, 10., black())
                                    .absolute()
                                    .top(px(1.5))
                                    .left(px(1.5)),
                            )
                        })
                        .child(words(name, 10., white()).relative()),
                ),
        )
        .child(front)
        .child(dragged)
        .child(
            // The pointer that holds it.
            div()
                .absolute()
                .right(relative(0.2))
                .top(size_px(40.))
                .when(look.on("pointer_shadow"), |arrow| {
                    arrow.child(
                        div()
                            .absolute()
                            .top(px(3.))
                            .left(px(3.))
                            .child(pointer(black().opacity(0.45))),
                    )
                })
                .child(div().relative().child(pointer(hex(0x1E88E5)))),
        )
        .child(
            div()
                .absolute()
                .left(relative(0.17))
                .bottom(size_px(16.))
                .w(relative(0.32))
                .h(size_px(66.))
                .border_1()
                .map(|area| {
                    if look.on("translucent_selection") {
                        area.border_color(edge).bg(fill.opacity(0.35))
                    } else {
                        area.border_dashed().border_color(white())
                    }
                }),
        )
}

/// The effects that are only movement: each mark crosses its cell once when
/// its effect is turned on, and is already there when it is off.
fn animations(look: &Look) -> Div {
    let app = look.app();
    div()
        .grid()
        .grid_cols(4)
        .gap_2()
        .children(text::PIC_MOTION.map(|(key, name)| {
            let on = look.on(key);
            let mark = |t: f32| {
                div()
                    .h(size_px(6.))
                    .w(relative(0.3 + 0.7 * t))
                    .rounded_full()
                    .bg(if on {
                        look.accent
                    } else {
                        app.text.opacity(0.3)
                    })
            };
            let mark = if on && !look.m.off() {
                mark(0.)
                    .with_animation(
                        id2("look-motion", key),
                        Animation::new(look.m.ms(SLIDE_MS)).with_easing(ease_out),
                        |mark, t| mark.w(relative(0.3 + 0.7 * t)),
                    )
                    .into_any_element()
            } else {
                mark(if on { 1. } else { 0. }).into_any_element()
            };
            v_flex()
                .min_w_0()
                .p(size_px(9.))
                .gap(size_px(7.))
                .rounded(px(8.))
                .bg(app.bg)
                .border_1()
                .border_color(app.line)
                .child(words(look.word(name), 10., app.text))
                .child(mark)
        }))
}

#[cfg(test)]
mod tests {
    use super::super::group;
    use super::{HashMap, Look, black, contrast, hex, paint, picture, text};
    use crate::motion::Motion;

    fn look(values: &[(&'static str, u32)]) -> Look {
        Look {
            values: values.iter().copied().collect(),
            accent: hex(0x0078D7),
            selection: [hex(0x0078D7); 2],
            wallpaper: None,
            previews: HashMap::new(),
            behind: black(),
            start_first: false,
            at: 0,
            m: Motion {
                level: afla_core::settings::AnimationLevel::Off,
                speed: 1.,
            },
        }
    }

    #[test]
    fn the_accent_reaches_the_taskbar_only_when_windows_is_dark() {
        let light = look(&[("accent_taskbar", 1)]);
        assert_eq!(light.shell().bg, paint(false).bg);
        let dark = look(&[("accent_taskbar", 1), ("dark_windows", 1)]);
        assert_ne!(dark.shell().bg, paint(true).bg);
        assert!(contrast(dark.shell().text, dark.shell().bg) >= 4.5);
        let clear = look(&[("transparency", 1)]);
        assert!(clear.shell().bg.a < 1.);
    }

    #[test]
    fn every_part_has_a_picture() {
        let look = look(&[]);
        for tab in afla_core::look::LookTab::ALL {
            assert!(picture(&look, group(tab).0).is_some(), "{tab:?}");
        }
        for (key, _) in text::PIC_MOTION {
            assert!(
                afla_core::look::all().any(|switch| switch.key == key),
                "{key}"
            );
        }
    }
}
