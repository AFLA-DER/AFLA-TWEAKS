//! The options of a page, over the page itself (0.4.0): Settings keeps only
//! what is about the whole app.

use afla_core::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::{Tr, input as input_text, settings as settings_text, transfer as text};
use crate::pages::Page;
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, Ui, body_text, button, flash_card, icon_badge, icon_button, page_header_with,
    scroll_frame, section_title, size_px,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageOptions {
    Home,
    Monitor,
    Cleanup,
    Downloads,
    Backup,
    Keyboard,
}

impl PageOptions {
    const ALL: [PageOptions; 6] = [
        PageOptions::Home,
        PageOptions::Monitor,
        PageOptions::Cleanup,
        PageOptions::Downloads,
        PageOptions::Backup,
        PageOptions::Keyboard,
    ];

    pub fn page(self) -> Page {
        match self {
            PageOptions::Home => Page::Dashboard,
            PageOptions::Monitor => Page::Monitor,
            PageOptions::Cleanup => Page::Cleaner,
            PageOptions::Downloads => Page::Downloads,
            PageOptions::Backup => Page::Backup,
            PageOptions::Keyboard => Page::Keyboard,
        }
    }

    /// Development builds only: AFLA_DEV_OPTIONS=<page id>.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|options| options.page().id() == id)
    }

    fn icon(self) -> IconName {
        match self {
            PageOptions::Cleanup => IconName::CalendarClock,
            _ => IconName::SlidersHorizontal,
        }
    }

    /// Its button, and its title.
    fn names(self, tr: &'static Tr) -> (&'static str, &'static str) {
        let at = tr.at();
        match self {
            PageOptions::Home => (text::OPTIONS[at], text::HOME_OPTIONS[at]),
            PageOptions::Monitor => (text::OPTIONS[at], settings_text::TAB_MONITOR[at]),
            PageOptions::Cleanup => (settings_text::CLEAN_ON[at], text::CLEANUP_OPTIONS[at]),
            PageOptions::Downloads => (text::OPTIONS[at], tr.tab_downloads),
            PageOptions::Backup => (text::OPTIONS[at], tr.tab_backup),
            PageOptions::Keyboard => (text::OPTIONS[at], input_text::BOARD[at]),
        }
    }

    fn about(self, tr: &'static Tr) -> &'static str {
        match self {
            PageOptions::Home => tr.home_desc,
            PageOptions::Monitor => settings_text::TAB_MONITOR_TEXT[tr.at()],
            PageOptions::Cleanup => settings_text::TAB_CLEANUP_TEXT[tr.at()],
            PageOptions::Downloads => tr.downloads_desc,
            PageOptions::Backup => tr.backup_tab_desc,
            PageOptions::Keyboard => input_text::BOARD_TEXT[tr.at()],
        }
    }
}

/// The button that opens them.
pub fn opener(
    options: PageOptions,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    button(
        "page-options",
        options.names(tr).0,
        Some(options.icon()),
        ButtonKind::Secondary,
        cx.listener(move |this, _: &ClickEvent, _, cx| this.open_page_options(options, cx)),
        ui,
        cx,
    )
}

/// A page's title with its options on the right.
pub fn header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    options: PageOptions,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    page_header_with(title, subtitle, opener(options, ui, tr, cx), &ui.p)
}

pub fn dialog(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let options = app.page_options?;
    let p = ui.p;
    let panels: Vec<(Div, &'static str)> = match options {
        PageOptions::Home => vec![(
            crate::settings_page::home_section(app, ui, tr, s, cx),
            "settings-home",
        )],
        PageOptions::Monitor => vec![(
            crate::settings_sections::monitoring(app, ui, tr, s, cx),
            "settings-monitoring",
        )],
        PageOptions::Cleanup => crate::cleanup_plan::sections(ui, tr, s, cx)
            .into_iter()
            .zip(["settings-cleanup", "settings-keep"])
            .collect(),
        PageOptions::Downloads => vec![(
            crate::settings_page::downloads_section(ui, tr, s, cx),
            "settings-downloads",
        )],
        PageOptions::Backup => vec![(
            crate::settings_page::backup_section(ui, tr, s, cx),
            "settings-backup",
        )],
        PageOptions::Keyboard => vec![(
            crate::input_page::keyboard_options(app, &s, ui, window, cx),
            "settings-keyboard",
        )],
    };
    let highlight = app.highlight.clone();
    let panels = panels.into_iter().map(|(panel, key)| {
        let lit = highlight.as_deref() == Some(key);
        div()
            .flex_shrink_0()
            .child(flash_card(panel, key, lit, &p, ui.m))
    });
    let close = |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        this.page_options = None;
        cx.notify();
    };
    let head = h_flex()
        .flex_shrink_0()
        .gap_3()
        .items_center()
        .child(icon_badge(options.icon(), p.accent, 40., &p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(section_title(options.names(tr).1))
                .child(body_text(options.about(tr), &p)),
        )
        .child(icon_button(
            "page-options-close",
            IconName::X,
            text::CLOSE[tr.at()],
            32.,
            p.background,
            Some(Box::new(cx.listener(close))),
            ui,
            cx,
        ));
    let list = v_flex()
        .id("page-options-list")
        .size_full()
        .gap_4()
        .pr(size_px(10.))
        .overflow_y_scroll()
        .track_scroll(&app.options_scroll)
        .children(panels);
    let panel = frame(&p)
        .id("page-options")
        .role(Role::Dialog)
        .w(size_px(800.))
        .occlude()
        .child(head)
        // Only the list scrolls: in what the window leaves under the title.
        .child(
            div()
                .flex_1()
                .min_h_0()
                .max_h(size_px(540.))
                .child(scroll_frame("page-options-list", list, &app.options_scroll)),
        );
    Some(crate::app::modal(
        "page-options-backdrop",
        panel,
        cx.listener(close),
    ))
}

/// The dialog's box: the page's own background, so its panels stand out.
fn frame(p: &Palette) -> Div {
    v_flex()
        .p_5()
        .gap_4()
        .rounded(px(crate::widgets::R_PANEL))
        .bg(p.background)
        .border_1()
        .border_color(p.border_strong)
        .when(p.is_dark, |frame| frame.shadow(p.card_shadow()))
}
