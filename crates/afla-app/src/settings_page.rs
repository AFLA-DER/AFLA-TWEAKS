//! Settings, in parts chosen from a list on the left. The ones added in 0.4.0
//! are in `settings_sections.rs`.

use afla_core::backup::{AutoBackup, BACKUP_COUNTS, BACKUP_SPACES_MB};
use afla_core::settings::{
    ANIMATION_SPEEDS, AnimationLevel, CloseAction, Consent, ExplainLevel, FontChoice, InternetUse,
    Language, MenuHandle, MenuPosition, SearchBarMode, Settings, Shortcut, ShortcutAction,
    Shortcuts, SidebarMode, TEXT_SCALE_DEFAULT, ThemeChoice, TitleLine, UiMode,
};
use afla_core::title_bar::TitleItem;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, update_choices};
use crate::assets::DISCORD_ICON;
use crate::i18n::{Tr, settings as text};
use crate::links;
use crate::pages::Page;
use crate::profile::{AvatarLook, avatar, profile};
use crate::settings_sections as sections;
use crate::settings_store::{self, SETTINGS_FILE_HINT, format_time, notice, presets};
use crate::switch::switch;
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, GlowKind, MONO, Mark, R_CONTROL, R_INNER, Rest, Tone, Ui, at_base_size, badge,
    body_text, button, card, choice_card, eyebrow, flash_card, glow, icon_badge, id2, link_button,
    list_row, notice_banner, page, page_header, row_text, scroll_frame, section_title, segmented,
    segmented_with_fonts, size_px,
};

/// Width of the list of parts on the left.
const NAV_WIDTH: f32 = 228.;
/// Widest the panels on the right get.
const CONTENT_MAX_WIDTH: f32 = 860.;

/// The parts of Settings, in the order of the list on the left.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Appearance,
    Menu,
    Accessibility,
    Home,
    Shortcuts,
    Account,
    Optimize,
    Cleanup,
    Downloads,
    Backup,
    Monitor,
    Notifications,
    Startup,
    Permissions,
    Data,
    News,
    About,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 17] = [
        SettingsTab::Appearance,
        SettingsTab::Menu,
        SettingsTab::Accessibility,
        SettingsTab::Home,
        SettingsTab::Shortcuts,
        SettingsTab::Account,
        SettingsTab::Optimize,
        SettingsTab::Cleanup,
        SettingsTab::Downloads,
        SettingsTab::Backup,
        SettingsTab::Monitor,
        SettingsTab::Notifications,
        SettingsTab::Startup,
        SettingsTab::Permissions,
        SettingsTab::Data,
        SettingsTab::News,
        SettingsTab::About,
    ];

    /// The parts in three groups with a small title, like the sections of
    /// the side menu.
    pub fn groups(tr: &'static Tr) -> [(&'static str, &'static [SettingsTab]); 3] {
        const ALL: &[SettingsTab] = &SettingsTab::ALL;
        let (personal, rest) = ALL.split_at(6);
        let (features, app) = rest.split_at(6);
        [
            (tr.settings_group_personal, personal),
            (tr.settings_group_features, features),
            (tr.settings_group_app, app),
        ]
    }

    /// Its place in the list on the left, the groups' titles included.
    pub fn place(self) -> usize {
        let at = Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0);
        at + at / 6 + 1
    }

    pub fn id(self) -> &'static str {
        match self {
            SettingsTab::Appearance => "appearance",
            SettingsTab::Account => "account",
            SettingsTab::Home => "home",
            SettingsTab::Downloads => "downloads",
            SettingsTab::Backup => "backup",
            SettingsTab::Shortcuts => "shortcuts",
            SettingsTab::Accessibility => "accessibility",
            SettingsTab::Permissions => "permissions",
            SettingsTab::News => "news",
            SettingsTab::About => "about",
            SettingsTab::Menu => "menu",
            SettingsTab::Optimize => "optimize",
            SettingsTab::Cleanup => "cleanup",
            SettingsTab::Monitor => "monitor",
            SettingsTab::Notifications => "notifications",
            SettingsTab::Startup => "startup",
            SettingsTab::Data => "data",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|tab| tab.id() == id)
    }

    /// Name and one line about it, for the parts added in 0.4.0.
    fn added(self) -> Option<[crate::i18n::Both; 2]> {
        Some(match self {
            SettingsTab::Menu => [text::TAB_MENU, text::TAB_MENU_TEXT],
            SettingsTab::Optimize => [text::TAB_OPTIMIZE, text::TAB_OPTIMIZE_TEXT],
            SettingsTab::Cleanup => [text::TAB_CLEANUP, text::TAB_CLEANUP_TEXT],
            SettingsTab::Monitor => [text::TAB_MONITOR, text::TAB_MONITOR_TEXT],
            SettingsTab::Notifications => [text::TAB_NOTIFY, text::TAB_NOTIFY_TEXT],
            SettingsTab::Startup => [text::TAB_STARTUP, text::TAB_STARTUP_TEXT],
            SettingsTab::Data => [text::TAB_DATA, text::TAB_DATA_TEXT],
            _ => return None,
        })
    }

    pub fn title(self, tr: &'static Tr) -> &'static str {
        if let Some([title, _]) = self.added() {
            return title[tr.at()];
        }
        match self {
            SettingsTab::Appearance => tr.appearance,
            SettingsTab::Account => tr.tab_account,
            SettingsTab::Home => tr.tab_home,
            SettingsTab::Downloads => tr.tab_downloads,
            SettingsTab::Backup => tr.tab_backup,
            SettingsTab::Shortcuts => tr.tab_shortcuts,
            SettingsTab::Accessibility => tr.tab_accessibility,
            SettingsTab::Permissions => tr.tab_permissions,
            SettingsTab::News => tr.news_tab,
            _ => tr.tab_about,
        }
    }

    fn description(self, tr: &'static Tr) -> &'static str {
        if let Some([_, about]) = self.added() {
            return about[tr.at()];
        }
        match self {
            SettingsTab::Appearance => tr.appearance_desc,
            SettingsTab::Account => tr.account_desc,
            SettingsTab::Home => tr.home_desc,
            SettingsTab::Downloads => tr.downloads_desc,
            SettingsTab::Backup => tr.backup_tab_desc,
            SettingsTab::Shortcuts => tr.shortcuts_tab_desc,
            SettingsTab::Accessibility => tr.accessibility_desc,
            SettingsTab::Permissions => tr.permissions_desc,
            SettingsTab::News => tr.news_desc,
            _ => tr.about_desc,
        }
    }

    fn icon(self) -> IconName {
        match self {
            SettingsTab::Appearance => IconName::Palette,
            SettingsTab::Account => IconName::UserRound,
            SettingsTab::Home => IconName::House,
            SettingsTab::Downloads => IconName::Download,
            SettingsTab::Backup => IconName::DatabaseBackup,
            SettingsTab::Shortcuts => IconName::Keyboard,
            SettingsTab::Accessibility => IconName::Accessibility,
            SettingsTab::Permissions => IconName::ShieldCheck,
            SettingsTab::News => IconName::ScrollText,
            SettingsTab::About => IconName::Info,
            SettingsTab::Menu => IconName::PanelTop,
            SettingsTab::Optimize => IconName::Zap,
            SettingsTab::Cleanup => IconName::BrushCleaning,
            SettingsTab::Monitor => IconName::Activity,
            SettingsTab::Notifications => IconName::Bell,
            SettingsTab::Startup => IconName::Power,
            SettingsTab::Data => IconName::Save,
        }
    }
}

pub fn render(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let tab = app.settings_tab;
    // Each panel with the key the search uses to make it glow.
    let panels: Vec<(Div, &'static str)> = match tab {
        SettingsTab::Appearance => appearance_tab(app, ui, tr, s, cx),
        SettingsTab::Menu => menu_tab(app, ui, tr, s, cx),
        SettingsTab::Optimize => sections::optimizations(ui, tr, s, cx)
            .into_iter()
            .zip(["settings-optimize", "settings-tweak-file"])
            .collect(),
        SettingsTab::Cleanup => crate::cleanup_plan::sections(ui, tr, s, cx)
            .into_iter()
            .zip(["settings-cleanup", "settings-keep"])
            .collect(),
        SettingsTab::Monitor => vec![(
            sections::monitoring(app, ui, tr, s, cx),
            "settings-monitoring",
        )],
        SettingsTab::Notifications => vec![(sections::notifications(ui, s, cx), "settings-notify")],
        SettingsTab::Startup => vec![
            (startup_section(ui, tr, s, cx), "settings-startup"),
            (updates_section(ui, tr, s, cx), "settings-updates"),
        ],
        SettingsTab::Data => vec![
            (sections::data(ui, tr, s, cx), "settings-data"),
            (recovery_section(ui, tr), "settings-recovery"),
        ],
        SettingsTab::Account => vec![
            (profile_section(ui, tr, cx), "settings-profile"),
            (presets_section(app, ui, tr, s, cx), "settings-presets"),
        ],
        SettingsTab::Home => vec![(home_section(ui, tr, s, cx), "settings-home")],
        SettingsTab::Downloads => {
            vec![(downloads_section(app, ui, tr, s, cx), "settings-downloads")]
        }
        SettingsTab::Backup => vec![(backup_section(ui, tr, s, cx), "settings-backup")],
        SettingsTab::Shortcuts => {
            vec![(shortcuts_section(app, ui, tr, s, cx), "settings-shortcuts")]
        }
        SettingsTab::Accessibility => accessibility_tab(app, ui, tr, s, cx),
        SettingsTab::Permissions => {
            vec![(
                permissions_section(app, ui, tr, s, cx),
                "settings-permissions",
            )]
        }
        SettingsTab::News => news_tab(ui, tr, s, cx),
        SettingsTab::About => vec![
            (about_section(ui, tr, cx), "settings-about"),
            (legal_section(ui, tr), "settings-legal"),
            (licenses_section(ui, tr), "settings-licenses"),
        ],
    };
    let highlight = app.highlight.clone();
    let mut blocks = vec![tab_header(tab, tr, &p).into_any_element()];
    for (panel, key) in panels {
        let lit = highlight.as_deref() == Some(key);
        blocks.push(
            div()
                .child(flash_card(panel, key, lit, &p, m))
                .into_any_element(),
        );
    }
    // The list and the panels stand together in the middle of the space beside the menu.
    h_flex()
        .size_full()
        .justify_center()
        .child(
            h_flex()
                .h_full()
                .w_full()
                .max_w(size_px(NAV_WIDTH + CONTENT_MAX_WIDTH + 56.))
                .items_start()
                .child(nav(tab, ui, tr, s, &app.settings_state.nav, cx))
                .child(div().flex_1().min_w_0().h_full().child(page(
                    "settings",
                    Some(CONTENT_MAX_WIDTH),
                    blocks,
                    &ui.scroll,
                ))),
        )
        .into_any_element()
}

/// The list of parts on the left, under the page title.
fn nav(
    current: SettingsTab,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    scroll: &ScrollHandle,
    cx: &mut Context<AflaApp>,
) -> impl IntoElement {
    let p = ui.p;
    let mut list = v_flex()
        .id("settings-nav")
        .size_full()
        // Room for the scrollbar, which would cover the chosen part's edge.
        .pr(size_px(12.))
        .gap(size_px(2.))
        .overflow_y_scroll()
        .track_scroll(scroll);
    for (at, (group, tabs)) in SettingsTab::groups(tr).into_iter().enumerate() {
        list = list.child(
            eyebrow(group, &p)
                .flex_shrink_0()
                .px_3()
                .pb_1()
                .when(at > 0, |title| title.pt_3()),
        );
        for &tab in tabs {
            let key = format!("settings-tab-{}", tab.id());
            let active = tab == current;
            let lit = active || ui.hover.is(&key);
            let item = h_flex()
                .id(ElementId::Name(key.clone().into()))
                .flex_shrink_0()
                .h(size_px(if p.compact { 32. } else { 36. }))
                .px_3()
                .gap_3()
                .items_center()
                .rounded(px(R_CONTROL))
                .border_1()
                .text_sm()
                .cursor_pointer()
                .text_color(if lit { p.text } else { p.muted })
                .when(active, |item| item.font_weight(FontWeight::SEMIBOLD))
                .on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.show_settings_tab(tab, cx)),
                )
                .child(Icon::new(tab.icon()).size(size_px(17.)).text_color(if lit {
                    p.accent
                } else {
                    p.dim
                }))
                .child(div().flex_1().min_w_0().truncate().child(tab.title(tr)));
            let rest = if active {
                Rest::selected(&p)
            } else {
                Rest::on(p.surface)
            };
            list = list.child(glow(item, key, GlowKind::Control, rest, ui, cx));
        }
    }
    let title = Page::Settings.info(s.language, s.mode).title;
    // As tall as its names, and at most as the window: then it scrolls.
    v_flex()
        .flex_shrink_0()
        .w(size_px(NAV_WIDTH))
        .h_full()
        .py_7()
        .pl_7()
        .child(
            card(&p)
                .min_h_0()
                .p_2()
                .gap_2()
                .child(
                    div()
                        .px_3()
                        .pt_2()
                        .pb_1()
                        .text_lg()
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                )
                .child(
                    div()
                        .min_h_0()
                        .child(scroll_frame("settings-nav", list, scroll)),
                ),
        )
}

/// The part's name, icon and what it holds.
fn tab_header(tab: SettingsTab, tr: &'static Tr, p: &Palette) -> Div {
    h_flex()
        .gap_4()
        .items_center()
        .child(icon_badge(tab.icon(), p.accent, 48., p))
        .child(page_header(tab.title(tr), tab.description(tr), p).flex_1())
}

fn appearance_tab(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Vec<(Div, &'static str)> {
    let p = ui.p;
    let themes = h_flex()
        .flex_wrap()
        .gap_5()
        .child(theme_card(
            ThemeChoice::Dark,
            tr.theme_dark,
            tr.theme_dark_desc,
            ui,
            s,
            tr,
            cx,
        ))
        .child(theme_card(
            ThemeChoice::Oled,
            "OLED",
            tr.theme_oled_desc,
            ui,
            s,
            tr,
            cx,
        ))
        .child(theme_card(
            ThemeChoice::Light,
            tr.theme_light,
            tr.theme_light_desc,
            ui,
            s,
            tr,
            cx,
        ));
    // Each font name is written in its own font.
    let font = segmented_with_fonts(
        "font",
        FontChoice::ALL
            .into_iter()
            .map(|font| (font, font.family().into(), Some(font.family())))
            .collect(),
        s.font,
        ui,
        cx,
        |font, cx| settings_store::update(cx, |s| s.font = font),
    );
    let glow_level = glow_control(app, ui, tr, s.glow, cx);
    let title_line = segmented(
        "title-line",
        vec![
            (TitleLine::None, tr.title_line_none.into()),
            (TitleLine::Grey, tr.title_line_grey.into()),
            (TitleLine::Red, tr.title_line_red.into()),
        ],
        s.title_line,
        ui,
        cx,
        |line, cx| settings_store::update(cx, |s| s.title_line = line),
    );
    let theme = section(tr.theme, &p)
        .child(themes)
        .child(sections::accent(app, ui, s, cx));
    let look = section(text::LOOK[tr.at()], &p)
        .child(sections::density(ui, s, cx))
        .child(row(tr.font, tr.font_desc, font, &p))
        .child(row(tr.glow_title, tr.glow_desc, glow_level, &p))
        .child(row(tr.title_line, tr.title_line_desc, title_line, &p));

    let mode = section(tr.mode, &p).child(
        h_flex()
            .flex_wrap()
            .gap_5()
            .child(mode_card(
                UiMode::Base,
                IconName::FaceSlightlySmiling,
                tr.mode_base_desc,
                ui,
                s,
                tr,
                cx,
            ))
            .child(mode_card(
                UiMode::Pro,
                IconName::Terminal,
                tr.mode_pro_desc,
                ui,
                s,
                tr,
                cx,
            )),
    );

    vec![
        (theme, "settings-theme"),
        (look, "settings-look"),
        (mode, "settings-mode"),
    ]
}

fn menu_tab(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Vec<(Div, &'static str)> {
    let p = ui.p;
    let positions = h_flex()
        .flex_wrap()
        .gap_5()
        .child(position_card(MenuPosition::Top, tr.pos_top, ui, s, tr, cx))
        .child(position_card(
            MenuPosition::Left,
            tr.pos_left,
            ui,
            s,
            tr,
            cx,
        ))
        .child(position_card(
            MenuPosition::Right,
            tr.pos_right,
            ui,
            s,
            tr,
            cx,
        ));
    let sidebar = segmented(
        "sidebar",
        vec![
            (SidebarMode::Expanded, tr.sidebar_expanded.into()),
            (SidebarMode::Compact, tr.sidebar_compact.into()),
            (SidebarMode::Floating, tr.sidebar_floating.into()),
        ],
        s.sidebar,
        ui,
        cx,
        |mode, cx| settings_store::update(cx, |s| s.sidebar = mode),
    );
    let handle = segmented(
        "menu-handle",
        vec![
            (MenuHandle::Hidden, tr.menu_handle_sizes[0].into()),
            (MenuHandle::Small, tr.menu_handle_sizes[1].into()),
            (MenuHandle::Medium, tr.menu_handle_sizes[2].into()),
            (MenuHandle::Large, tr.menu_handle_sizes[3].into()),
        ],
        s.menu_handle,
        ui,
        cx,
        |handle, cx| settings_store::update(cx, |s| s.menu_handle = handle),
    );
    let shortcut = shortcut_control(app, ui, tr, s, cx);
    let menu = section(tr.menu, &p)
        .child(
            v_flex()
                .gap_3()
                .child(label(tr.menu_position, tr.menu_position_desc, &p))
                .child(positions),
        )
        .child(row(tr.sidebar, tr.sidebar_desc, sidebar, &p))
        .when(s.sidebar == SidebarMode::Floating, |menu| {
            menu.child(row(tr.menu_handle, tr.menu_handle_desc, handle, &p))
        })
        .child(row(tr.shortcut, tr.shortcut_desc, shortcut, &p));

    let customize = button(
        "settings-customize-title",
        tr.customize,
        Some(IconName::SlidersHorizontal),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| this.open_title_customizer(cx)),
        ui,
        cx,
    );
    let search_bar = segmented(
        "search-bar",
        vec![
            (SearchBarMode::Top, tr.search_top.into()),
            (SearchBarMode::Center, tr.search_center.into()),
        ],
        s.search_bar,
        ui,
        cx,
        |mode, cx| settings_store::update(cx, |s| s.search_bar = mode),
    );
    let title_bar = section(tr.title_bar_title, &p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .justify_between()
                .items_center()
                .child(
                    body_text(tr.title_bar_desc, &p)
                        .flex_1()
                        .min_w(size_px(260.)),
                )
                .child(customize),
        )
        .child(row(tr.search_bar, tr.search_bar_desc, search_bar, &p));

    vec![(menu, "settings-menu"), (title_bar, "settings-title-bar")]
}

/// Name and picture, with the button that opens the profile editor.
fn profile_section(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let profile = profile(cx);
    let look = AvatarLook::of(&profile.avatar);
    let named = profile.display_name().is_some();
    let edit = button(
        "settings-edit-profile",
        if named {
            tr.edit_profile
        } else {
            tr.create_profile
        },
        Some(IconName::Pencil),
        if named {
            ButtonKind::Secondary
        } else {
            ButtonKind::Primary
        },
        cx.listener(|this, _: &ClickEvent, window, cx| this.open_profile_editor(window, cx)),
        ui,
        cx,
    );
    section(tr.profile_title, &p).child(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(avatar(&look, profile.shape, 56., &p))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(200.))
                    .gap_1()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate()
                            .text_color(if named { p.text } else { p.muted })
                            .child(
                                profile
                                    .display_name()
                                    .unwrap_or(tr.profile_no_name)
                                    .to_string(),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .text_xs()
                            .text_color(p.dim)
                            .child(Icon::new(IconName::Lock).size(size_px(12.)))
                            .child(tr.profile_local),
                    ),
            )
            .child(edit),
    )
}

/// What the home page shows: one switch for each part.
fn home_section(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let o = s.home;
    let toggle =
        |key: &'static str, on: bool, flip: fn(&mut Settings), cx: &mut Context<AflaApp>| {
            switch(
                key,
                on,
                move |_, _, cx| settings_store::update(cx, flip),
                ui,
                cx,
            )
        };
    let rows = [
        (
            tr.tweaks_counter,
            tr.home_opt_tweaks_desc,
            toggle(
                "home-opt-tweaks",
                o.tweaks,
                |s| s.home.tweaks = !s.home.tweaks,
                cx,
            ),
        ),
        (
            tr.downloads_title,
            tr.home_opt_downloads_desc,
            toggle(
                "home-opt-downloads",
                o.downloads,
                |s| s.home.downloads = !s.home.downloads,
                cx,
            ),
        ),
        (
            tr.notifications_title,
            tr.home_opt_notifications_desc,
            toggle(
                "home-opt-notifications",
                o.notifications,
                |s| s.home.notifications = !s.home.notifications,
                cx,
            ),
        ),
        (
            tr.home_opt_search,
            tr.home_opt_search_desc,
            toggle(
                "home-opt-search",
                o.search,
                |s| s.home.search = !s.home.search,
                cx,
            ),
        ),
        (
            tr.home_opt_night,
            tr.home_opt_night_desc,
            toggle(
                "home-opt-night",
                o.night_notice,
                |s| s.home.night_notice = !s.home.night_notice,
                cx,
            ),
        ),
        (
            tr.home_opt_discord,
            tr.home_opt_discord_desc,
            toggle(
                "home-opt-discord",
                o.discord,
                |s| s.home.discord = !s.home.discord,
                cx,
            ),
        ),
        (
            tr.home_opt_donate,
            tr.home_opt_donate_desc,
            toggle(
                "home-opt-donate",
                o.donate,
                |s| s.home.donate = !s.home.donate,
                cx,
            ),
        ),
        (
            tr.home_opt_support,
            tr.home_opt_support_desc,
            toggle(
                "home-opt-support",
                o.support_hint,
                |s| s.home.support_hint = !s.home.support_hint,
                cx,
            ),
        ),
        (
            tr.home_opt_help,
            tr.home_opt_help_desc,
            toggle(
                "home-opt-help",
                o.help_hint,
                |s| s.home.help_hint = !s.home.help_hint,
                cx,
            ),
        ),
    ];
    let mut section = section(tr.home_show, &p);
    for (title, description, control) in rows {
        section = section.child(row(title, description, control, &p));
    }
    section
}

/// The downloads: their button, page and speed, and how programs are updated
/// and installed.
fn downloads_section(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    use crate::i18n::downloads as text;
    let at = s.language as usize;
    let p = ui.p;
    let visible = s.title_bar.is_visible(TitleItem::Downloads);
    let icon_switch = switch(
        "downloads-icon",
        visible,
        move |_, _, cx| {
            settings_store::update(cx, |s| {
                s.title_bar.set_visible(TitleItem::Downloads, !visible)
            })
        },
        ui,
        cx,
    );
    let open_page = crate::widgets::small_button(
        "downloads-page",
        text::OPEN[at],
        Some(IconName::ListOrdered),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.go_to(
                crate::search::Target::Page(crate::pages::Page::Downloads),
                cx,
            )
        }),
        ui,
        cx,
    );
    let updates = crate::widgets::small_button(
        "downloads-updates",
        text::OPEN[at],
        Some(IconName::CalendarClock),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| this.open_schedule(cx)),
        ui,
        cx,
    );
    let icons = switch(
        "downloads-program-icons",
        s.programs.icons,
        |this, _, cx| crate::programs_page::toggle_icons(this, cx),
        ui,
        cx,
    );
    let terms: AnyElement = if s.programs.terms_accepted {
        crate::widgets::small_button(
            "downloads-terms",
            text::TERMS_RESET[at],
            None,
            ButtonKind::Ghost,
            |_, _, cx| settings_store::save_view(cx, |s| s.programs.terms_accepted = false),
            ui,
            cx,
        )
        .into_any_element()
    } else {
        div().into_any_element()
    };
    let terms_text = if s.programs.terms_accepted {
        text::TERMS_ACCEPTED
    } else {
        text::TERMS_ASKED
    };
    section(tr.tab_downloads, &p)
        .child(row(
            tr.downloads_icon,
            tr.downloads_icon_desc,
            icon_switch,
            &p,
        ))
        .child(row(
            text::PAGE_ROW[at],
            text::PAGE_ROW_TEXT[at],
            open_page,
            &p,
        ))
        .child(row(
            text::UPDATES_ROW[at],
            text::UPDATES_ROW_TEXT[at],
            updates,
            &p,
        ))
        .when(s.mode == UiMode::Pro, |section| {
            let mode = crate::programs_page::install_mode_choice("downloads-mode", ui, tr, s, cx);
            section.child(row(tr.install_mode, tr.install_mode_desc, mode, &p))
        })
        .child(row(text::ICONS_ROW[at], tr.programs_icons_note, icons, &p))
        .child(row(text::TERMS_ROW[at], terms_text[at], terms, &p))
        .child(crate::schedule::speed_card(app, ui, tr, s, cx))
}

fn accessibility_tab(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Vec<(Div, &'static str)> {
    let p = ui.p;
    let m = ui.m;
    let language = segmented(
        "language",
        vec![
            (Language::It, "Italiano".into()),
            (Language::En, "English".into()),
        ],
        s.language,
        ui,
        cx,
        |language, cx| settings_store::update(cx, |s| s.language = language),
    );
    let text_size = text_size_control(app, ui, tr, s, cx);
    let explain = explain_control(app, ui, tr, s, cx);
    let reading = section(tr.reading, &p)
        .child(row(tr.language, "", language, &p))
        .child(row(tr.explain_title, tr.explain_desc, explain, &p))
        .child(row(tr.text_size, tr.text_size_desc, text_size, &p));

    let levels = segmented(
        "animations",
        vec![
            (AnimationLevel::Auto, tr.anim_auto.into()),
            (AnimationLevel::Off, tr.anim_off.into()),
            (AnimationLevel::Minimal, tr.anim_min.into()),
            (AnimationLevel::Full, tr.anim_full.into()),
        ],
        s.animations,
        ui,
        cx,
        |level, cx| settings_store::update(cx, |s| s.animations = level),
    );
    let speeds = segmented(
        "speed",
        ANIMATION_SPEEDS
            .iter()
            .map(|speed| (SpeedKey::from(*speed), speed_label(*speed).into()))
            .collect(),
        SpeedKey::from(s.animation_speed),
        ui,
        cx,
        |speed, cx| settings_store::update(cx, |s| s.animation_speed = speed.value()),
    );
    let smooth = segmented(
        "smooth-scroll",
        vec![(true, tr.on.into()), (false, tr.off.into())],
        s.smooth_scroll,
        ui,
        cx,
        |smooth, cx| settings_store::update(cx, |s| s.smooth_scroll = smooth),
    );
    let levels_desc = match (s.animations, settings_store::windows_animations(cx)) {
        (AnimationLevel::Auto, true) => tr.anim_auto_on,
        (AnimationLevel::Auto, false) => tr.anim_auto_off,
        _ => tr.anim_desc,
    };
    let animations = section(tr.animations, &p)
        .child(row(tr.animations, levels_desc, levels, &p))
        // While animations are off the speed has no effect: the text says so,
        // instead of fading the row (faded text would be hard to read).
        .child(row(
            tr.anim_speed,
            if m.off() {
                tr.anim_speed_off
            } else {
                tr.anim_speed_desc
            },
            speeds,
            &p,
        ))
        .child(row(tr.smooth_scroll, tr.smooth_scroll_desc, smooth, &p));

    vec![
        (reading, "settings-reading"),
        (animations, "settings-animations"),
    ]
}

/// What the app may do on this PC, plainly: each line with its state.
fn permissions_section(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let automatic = s.updates.automatic();
    let line = |icon: IconName,
                title: &'static str,
                description: &'static str,
                state: AnyElement,
                first: bool| {
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .when(!first, |line| {
                line.pt_4().border_t_1().border_color(p.border)
            })
            .child(icon_badge(icon, p.accent, 40., &p))
            .child(label(title, description, &p).flex_1().min_w(size_px(240.)))
            .child(state)
    };
    // Only where it can work (afla_system::protected::possible).
    let this = cx.entity().downgrade();
    let protected = app.protected.map(|on| {
        if app.protected_busy {
            badge(tr.perm_protected_busy, Tone::Neutral, &p).into_any_element()
        } else {
            segmented(
                "perm-protected",
                vec![(true, tr.on.into()), (false, tr.off.into())],
                on,
                ui,
                cx,
                move |on, cx| {
                    let _ = this.update(cx, |app, cx| app.set_protected(on, cx));
                },
            )
            .into_any_element()
        }
    });
    // One Internet permission: On allows it, Off is "Not now" (PRD §6.8).
    let mut consent = |what: InternetUse, id: &'static str| {
        segmented(
            id,
            vec![(true, tr.on.into()), (false, tr.off.into())],
            s.internet.get(what).allowed(),
            ui,
            cx,
            move |on, cx| {
                let consent = if on {
                    Consent::Allowed
                } else {
                    Consent::NotNow
                };
                settings_store::update(cx, |s| s.internet.set(what, consent));
            },
        )
        .into_any_element()
    };
    let net_programs = consent(InternetUse::Programs, "perm-net-programs");
    let net_icons = consent(InternetUse::Icons, "perm-net-icons");
    let net_test = consent(InternetUse::Network, "perm-net-test");
    let net_drivers = consent(InternetUse::Drivers, "perm-net-drivers");
    let crate::i18n::tools::Tools {
        network, drivers, ..
    } = crate::i18n::tools::tools(cx);
    let folder = button(
        "permissions-open-folder",
        tr.open_folder,
        Some(IconName::FolderOpen),
        ButtonKind::Secondary,
        |_, _, cx| {
            if let Some(dir) = settings_store::data_dir() {
                let _ = std::fs::create_dir_all(&dir);
                cx.open_with_system(&dir);
            }
        },
        ui,
        cx,
    );
    card(&p)
        .gap_4()
        .child(line(
            IconName::ShieldUser,
            tr.perm_admin,
            tr.perm_admin_desc,
            badge(tr.perm_not_used, Tone::Success, &p).into_any_element(),
            true,
        ))
        .when_some(protected, |card, state| {
            card.child(line(
                IconName::ShieldCheck,
                tr.perm_protected,
                tr.perm_protected_desc,
                state,
                false,
            ))
            // How turning it on or off went ("No" to Windows included).
            .child(notice_banner(notice(cx), &p))
        })
        .child(line(
            IconName::SlidersHorizontal,
            tr.perm_changes,
            tr.perm_changes_desc,
            badge(tr.perm_on_click, Tone::Neutral, &p).into_any_element(),
            false,
        ))
        .child(line(
            IconName::Globe,
            tr.perm_internet,
            // With automatic updates the app asks GitHub for the latest version.
            if automatic {
                tr.perm_internet_auto_desc
            } else {
                tr.perm_internet_desc
            },
            if automatic || crate::schedule::file(cx).auto.enabled {
                badge(tr.perm_updates_only, Tone::Neutral, &p)
            } else {
                badge(tr.perm_never_alone, Tone::Success, &p)
            }
            .into_any_element(),
            false,
        ))
        .child(line(
            IconName::Package,
            tr.net_programs_title,
            tr.net_programs_base,
            net_programs,
            false,
        ))
        .child(line(
            IconName::Globe,
            tr.net_icons_title,
            tr.net_icons_base,
            net_icons,
            false,
        ))
        .child(line(
            IconName::Wifi,
            network.consent_title,
            network.consent,
            net_test,
            false,
        ))
        .child(line(
            IconName::Cpu,
            drivers.consent_title,
            drivers.consent,
            net_drivers,
            false,
        ))
        .child(line(
            IconName::HardDrive,
            tr.perm_files,
            tr.perm_files_desc,
            folder,
            false,
        ))
        .child(line(
            IconName::EyeOff,
            tr.perm_data,
            tr.perm_data_desc,
            badge(tr.perm_none, Tone::Success, &p).into_any_element(),
            false,
        ))
}

/// Automatic or manual update check (also chosen in the first-run setup).
/// "Start with Windows", and under it "in background" (the user's request,
/// 28/11/2026). The Run key follows these settings (schedule::sync_startup).
/// Then what the window's X does and the clicks on the icon by the clock,
/// always shown.
fn startup_section(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let on = segmented(
        "start-with-windows",
        vec![(true, tr.on.into()), (false, tr.off.into())],
        s.start_with_windows,
        ui,
        cx,
        |on, cx| settings_store::update(cx, |s| s.start_with_windows = on),
    );
    let mut part =
        section(tr.startup_title, &p).child(row(tr.startup_on, tr.startup_on_desc, on, &p));
    if s.start_with_windows {
        let background = segmented(
            "start-in-background",
            vec![(true, tr.on.into()), (false, tr.off.into())],
            s.start_in_background,
            ui,
            cx,
            |on, cx| settings_store::update(cx, |s| s.start_in_background = on),
        );
        // A choice of the one above: set in under it.
        part = part.child(div().pl(size_px(24.)).child(row(
            tr.startup_background,
            tr.startup_background_desc,
            background,
            &p,
        )));
    }
    // Not set in: the X matters whether or not the app starts with Windows.
    let close = segmented(
        "close-action",
        vec![
            (CloseAction::Background, tr.close_action_background.into()),
            (CloseAction::Exit, tr.close_action_exit.into()),
        ],
        s.close_action,
        ui,
        cx,
        |action, cx| settings_store::update(cx, |s| s.close_action = action),
    );
    let click = segmented(
        "tray-click",
        vec![
            (false, tr.tray_click_double.into()),
            (true, tr.tray_click_single.into()),
        ],
        s.tray_single_click,
        ui,
        cx,
        |single, cx| settings_store::update(cx, |s| s.tray_single_click = single),
    );
    let [start, confirm, desktop] = sections::opening_rows(ui, s, cx);
    part.child(start)
        .child(row(tr.close_action_title, tr.close_action_desc, close, &p))
        .child(confirm)
        .child(row(tr.tray_click_title, tr.tray_click_desc, click, &p))
        .child(desktop)
        .child(notice_banner(notice(cx), &p))
}

fn updates_section(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    section(tr.update_mode, &p)
        .children(update_choices(ui, tr, s, cx))
        .child(update_search(ui, tr, cx))
}

/// "Check for updates": the button and how the last check went.
fn update_search(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    use crate::updates::{Search, search_now, search_state};
    let p = ui.p;
    let (search, found) = search_state(cx);
    let status = match (search, &found) {
        (Search::Running, _) => tr.update_searching.to_string(),
        (Search::Failed, _) => tr.update_search_failed.to_string(),
        (_, Some(version)) => tr.notif_available_text.replace("{version}", version),
        (Search::Done, None) => tr
            .update_latest
            .replace("{version}", env!("CARGO_PKG_VERSION")),
        (Search::NotYet, None) => tr.update_search_desc.to_string(),
    };
    let control = if search == Search::Running {
        badge(tr.update_searching_short, Tone::Neutral, &p).into_any_element()
    } else if found.is_some() && search != Search::Failed {
        button(
            "update-see",
            tr.update_see,
            Some(IconName::Download),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                crate::updates::offer_again(cx);
                this.show_update = true;
                cx.notify();
            }),
            ui,
            cx,
        )
    } else {
        button(
            "update-search",
            tr.update_search_now,
            Some(IconName::RefreshCw),
            ButtonKind::Secondary,
            |_, _, cx| search_now(cx),
            ui,
            cx,
        )
    };
    let color = if search == Search::Failed {
        p.danger_text
    } else {
        p.muted
    };
    // Like `row`, with a second line that says how the check went.
    let text = label(tr.update_search, "", &p).child(
        div()
            .id("update-search-status")
            .role(Role::Status)
            .text_xs()
            .text_color(color)
            .child(status),
    );
    h_flex()
        .flex_wrap()
        .gap_4()
        .justify_between()
        .items_center()
        .pt_4()
        .border_t_1()
        .border_color(p.border)
        .child(text.flex_1().min_w(size_px(260.)))
        .child(control)
}

/// Every version and what it changed, readable without opening "What's new",
/// each with its page on GitHub.
fn news_tab(
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Vec<(Div, &'static str)> {
    let p = &ui.p;
    let current = env!("CARGO_PKG_VERSION");
    crate::whats_new::HISTORY
        .iter()
        .map(|release| {
            let date = afla_core::changelog::RELEASES
                .iter()
                .find(|entry| entry.version == release.version)
                .and_then(|entry| entry.date);
            let head = h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(section_title(release.version))
                .when_some(date, |head, date| {
                    head.child(div().text_xs().text_color(p.muted).child(date))
                })
                .when(release.version == current, |head| {
                    head.child(badge(tr.in_use, Tone::Success, p))
                })
                .child(div().flex_1())
                .children(crate::whats_new::github_button(
                    "news",
                    release.version,
                    ui,
                    cx,
                ));
            let mut panel = card(p).gap_4().child(head);
            for change in release.changes {
                panel = panel.child(crate::whats_new::line(change, s.language, p));
            }
            // Only the newest one glows when the search lands here.
            let newest = release.version == crate::whats_new::HISTORY[0].version;
            (panel, if newest { "settings-news" } else { "" })
        })
        .collect()
}

/// Version, license and the project's pages; the reset of every setting.
/// The legal notice, readable again after installing (PRD §6.10).
fn legal_section(ui: &Ui, tr: &'static Tr) -> Div {
    let p = ui.p;
    card(&p)
        .gap_3()
        .child(section_title(tr.inst_legal_title))
        .child(body_text(tr.inst_legal, &p))
        .child(div().text_xs().text_color(p.dim).child(tr.inst_license))
}

/// "If Windows won't start" (TRD §7.3): what to do, in order.
fn recovery_section(ui: &Ui, tr: &'static Tr) -> Div {
    let p = ui.p;
    let mut steps = v_flex().gap_3();
    for (index, step) in tr.recovery_steps.iter().enumerate() {
        steps = steps.child(
            h_flex()
                .gap_3()
                .items_start()
                .child(
                    div()
                        .flex_shrink_0()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.accent)
                        .child(format!("{}.", index + 1)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(p.text)
                        .child(*step),
                ),
        );
    }
    card(&p)
        .gap_3()
        .child(section_title(tr.recovery_title))
        .child(body_text(tr.recovery_intro, &p))
        .child(steps)
}

/// What is built into the app and under which license (PRD §6.11); the list
/// comes from `toolsicenses.ps1`.
fn licenses_section(ui: &Ui, tr: &'static Tr) -> Div {
    const LICENSES: &str = include_str!("../licenses.txt");
    let p = ui.p;
    card(&p)
        .gap_3()
        .child(section_title(tr.licenses_title))
        .child(body_text(tr.licenses_intro, &p))
        .child(div().text_xs().text_color(p.dim).child(LICENSES))
}

fn about_section(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    // The app's logo stands at the top right, next to the first lines.
    let head = h_flex()
        .gap_6()
        .items_start()
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_5()
                .child(section_title(tr.about))
                .child(
                    v_flex()
                        .child(info(
                            tr.version,
                            format!("{} ({})", env!("CARGO_PKG_VERSION"), tr.pre_alpha),
                            &p,
                        ))
                        .child(info(tr.license, tr.license_value.to_string(), &p))
                        .child(info(tr.author, "AFLA DER".to_string(), &p)),
                ),
        )
        .child(
            img(crate::app::home_logo())
                .flex_shrink_0()
                .h(size_px(120.))
                .w(size_px(200.)),
        );
    card(&p)
        .gap_5()
        .child(head)
        .child(
            v_flex()
                .mt(size_px(-20.))
                .child(info(tr.development, tr.development_value.to_string(), &p))
                .child(info(tr.privacy, tr.privacy_value.to_string(), &p))
                .child(info(tr.settings_file, SETTINGS_FILE_HINT.to_string(), &p)),
        )
        // The project's pages; each opens in the browser only when clicked.
        .child(
            v_flex()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.community_title),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_2()
                        .child(link_button(
                            "about-donate",
                            tr.donate,
                            Mark::Lucide(IconName::Heart),
                            links::DONATE,
                            true,
                            tr.link_soon,
                            ui,
                            cx,
                        ))
                        .child(link_button(
                            "about-discord",
                            "Discord",
                            Mark::Brand(DISCORD_ICON),
                            links::DISCORD,
                            false,
                            tr.link_soon,
                            ui,
                            cx,
                        ))
                        .child(link_button(
                            "about-website",
                            tr.website,
                            Mark::Lucide(IconName::Globe),
                            links::WEBSITE,
                            false,
                            tr.link_soon,
                            ui,
                            cx,
                        )),
                ),
        )
        .child(row(
            tr.whats_new_row,
            tr.whats_new_row_desc,
            button(
                "about-whats-new",
                tr.whats_new_row_open,
                Some(IconName::Sparkles),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.open_whats_new();
                    cx.notify();
                }),
                ui,
                cx,
            ),
            &p,
        ))
}

fn presets_section(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let list = presets(cx);
    let save_button = button(
        "save-preset",
        tr.save_preset,
        Some(IconName::Save),
        ButtonKind::Primary,
        cx.listener(|this, _: &ClickEvent, window, cx| {
            let name = this.preset_name.read(cx).value().to_string();
            settings_store::save_preset(cx, &name);
            this.preset_name
                .update(cx, |input, cx| input.set_value("", window, cx));
        }),
        ui,
        cx,
    );
    let save = h_flex()
        .gap_3()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w(size_px(240.))
                .child(Input::new(&app.preset_name)),
        )
        .child(save_button);

    let mut rows = v_flex();
    if list.is_empty() {
        rows = rows.child(list_row(&p).child(body_text(tr.no_presets, &p)));
    }
    for (index, preset) in list.into_iter().enumerate() {
        let key: SharedString = format!("preset:{}", preset.name).into();
        let confirming = app.confirm.as_ref() == Some(&key);
        // In use when applying it would change nothing (`keep_personal`).
        let in_use = settings_store::keep_personal(&s, preset.settings) == s;
        let summary = preset_summary(&preset.settings, tr);
        let apply_name = preset.name.clone();
        let delete_name = preset.name.clone();
        let apply = button(
            format!("apply-preset-{index}"),
            tr.apply,
            Some(IconName::Check),
            ButtonKind::Secondary,
            move |_, _, cx| settings_store::apply_preset(cx, &apply_name),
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
                .child(
                    row_text(
                        preset.name.clone(),
                        format!("{summary} · {}", format_time(preset.created_unix)),
                        &p,
                    )
                    .when(in_use, |text| {
                        text.child(div().pt_1().child(badge(tr.in_use, Tone::Success, &p)))
                    }),
                )
                .child(apply)
                .child(delete),
        );
    }

    section(tr.presets, &p)
        .child(body_text(tr.presets_desc, &p))
        .child(save)
        .child(notice_banner(notice(cx), &p))
        .child(rows)
}

/// e.g. "Scuro · Pro · Italiano".
fn preset_summary(settings: &Settings, tr: &'static Tr) -> String {
    let theme = match settings.theme {
        ThemeChoice::Dark => tr.theme_dark,
        ThemeChoice::Oled => "OLED",
        ThemeChoice::Light => tr.theme_light,
    };
    let mode = match settings.mode {
        UiMode::Base => "Base",
        UiMode::Pro => "Pro",
    };
    let language = match settings.language {
        Language::It => "Italiano",
        Language::En => "English",
    };
    format!("{theme} · {mode} · {language}")
}

/// Speeds as integer keys, so they compare exactly.
#[derive(Clone, Copy, PartialEq)]
struct SpeedKey(u32);

impl SpeedKey {
    fn value(self) -> f32 {
        self.0 as f32 / 100.0
    }
}

impl From<f32> for SpeedKey {
    fn from(speed: f32) -> Self {
        SpeedKey((speed * 100.0).round() as u32)
    }
}

fn speed_label(speed: f32) -> String {
    format!("{speed}x").replace('.', ",")
}

pub fn refresh_label(ms: u32) -> String {
    if ms < 1000 {
        "0,5 s".to_string()
    } else {
        format!("{} s", ms / 1000)
    }
}

pub(crate) fn section(title: &'static str, p: &Palette) -> Div {
    card(p)
        .gap(size_px(if p.compact { 12. } else { 20. }))
        .child(section_title(title))
}

fn label(title: &'static str, description: &'static str, p: &Palette) -> Div {
    v_flex()
        .gap_0p5()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .when(!description.is_empty(), |label| {
            label.child(div().text_xs().text_color(p.muted).child(description))
        })
}

/// A setting: name and description on the left, its control on the right.
pub(crate) fn row(
    title: &'static str,
    description: &'static str,
    control: impl IntoElement,
    p: &Palette,
) -> Div {
    h_flex()
        .flex_wrap()
        .gap_4()
        .justify_between()
        .items_center()
        .pt(size_px(if p.compact { 10. } else { 16. }))
        .border_t_1()
        .border_color(p.border)
        .child(label(title, description, p).flex_1().min_w(size_px(260.)))
        .child(control)
}

fn info(title: &'static str, value: String, p: &Palette) -> impl IntoElement {
    h_flex()
        .gap_4()
        .py_2()
        .text_sm()
        .border_t_1()
        .border_color(p.border)
        .child(
            div()
                .w(size_px(150.))
                .flex_shrink_0()
                .text_color(p.dim)
                .child(title),
        )
        .child(div().flex_1().min_w_0().child(value))
}

/// One of the three places for the menu, with a small picture of the window.
pub(crate) fn position_card(
    position: MenuPosition,
    name: &'static str,
    ui: &Ui,
    s: Settings,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> impl IntoElement {
    let p = ui.p;
    let selected = s.menu_position == position;
    let menu_block = div().flex_shrink_0().rounded(px(3.)).bg(if selected {
        p.accent
    } else {
        p.accent.opacity(0.5)
    });
    let page_block = v_flex()
        .flex_1()
        .gap(px(4.))
        .p(px(6.))
        .rounded(px(4.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(div().w(px(34.)).h(px(4.)).rounded_full().bg(p.track))
        .child(div().w(px(52.)).h(px(4.)).rounded_full().bg(p.track));
    let preview = match position {
        MenuPosition::Left => h_flex()
            .child(menu_block.w(px(14.)).h_full())
            .child(page_block),
        MenuPosition::Right => h_flex()
            .child(page_block)
            .child(menu_block.w(px(14.)).h_full()),
        MenuPosition::Top => v_flex()
            .child(menu_block.h(px(9.)).w_full())
            .child(page_block),
    }
    .h(px(68.))
    .p(px(6.))
    .gap(px(5.))
    .rounded(px(R_INNER))
    .bg(p.background)
    .border_1()
    .border_color(p.border);
    let content = v_flex()
        .id(id2("menu-position", name))
        .flex_1()
        .min_w_0()
        .gap_3()
        .p_3()
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            settings_store::update(cx, |s| s.menu_position = position)
        }))
        .child(preview)
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .when(selected, |row| {
                    row.child(badge(tr.in_use, Tone::Success, &p))
                }),
        );
    div()
        .flex_1()
        .min_w(size_px(170.))
        .flex()
        .child(choice_card(
            format!("position-{name}"),
            selected,
            content,
            ui,
            cx,
        ))
}

/// The floating-menu shortcut: click the keys to record new ones; the switch
/// turns the shortcut on or off.
fn shortcut_control(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> impl IntoElement {
    let p = ui.p;
    let recording = app.recording_shortcut == Some(ShortcutAction::FloatingMenu);
    let label: SharedString = if recording {
        tr.shortcut_press.into()
    } else {
        s.menu_shortcut.label().into()
    };
    let keys = h_flex()
        .id("shortcut-keys")
        .h(size_px(34.))
        .px_3()
        .gap_2()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .cursor_pointer()
        .font_family(MONO)
        .text_sm()
        // Turned off: muted text, still readable (no fading).
        // While recording the border, glow and icon are red; the text stays readable.
        .text_color(if recording || s.menu_shortcut_enabled {
            p.text
        } else {
            p.muted
        })
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            this.start_recording(ShortcutAction::FloatingMenu, window, cx)
        }))
        .child(
            Icon::new(IconName::Keyboard)
                .size(size_px(15.))
                .text_color(if recording { p.accent } else { p.dim }),
        )
        .child(label);
    let rest = if recording {
        Rest {
            bg: p.surface.blend(p.accent_wash(0.10)),
            border: p.accent,
            shadow: vec![BoxShadow {
                color: p.accent.opacity(0.35),
                offset: point(px(0.), px(0.)),
                blur_radius: px(14.),
                spread_radius: px(0.),
                inset: false,
            }],
        }
    } else {
        Rest {
            bg: p.raised,
            border: p.border_strong,
            shadow: Vec::new(),
        }
    };
    let keys = glow(keys, "shortcut-keys", GlowKind::Control, rest, ui, cx);
    let toggle = switch(
        "shortcut-enabled",
        s.menu_shortcut_enabled,
        |_, _, cx| {
            settings_store::update(cx, |s| s.menu_shortcut_enabled = !s.menu_shortcut_enabled)
        },
        ui,
        cx,
    );
    v_flex()
        .items_end()
        .gap_1()
        .child(h_flex().gap_3().items_center().child(keys).child(toggle))
        .when(recording, |control| {
            control.child(div().text_xs().text_color(p.dim).child(tr.shortcut_hint))
        })
}

pub(crate) fn theme_card(
    choice: ThemeChoice,
    name: &'static str,
    description: &'static str,
    ui: &Ui,
    s: Settings,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> impl IntoElement {
    let p = ui.p;
    let selected = s.theme == choice;
    let preview = Palette::with_accent(choice, s.accent);
    let key = format!("theme-{name}");
    let content = v_flex()
        .id(id2("theme", name))
        .flex_1()
        .min_w_0()
        .gap_3()
        .p_3()
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            settings_store::update(cx, |s| s.theme = choice)
        }))
        .child(
            // A tiny picture of the theme: menu panel and a card on the base.
            h_flex()
                .h(px(72.))
                .p(px(6.))
                .gap(px(6.))
                .rounded(px(R_INNER))
                .bg(preview.background)
                .border_1()
                .border_color(preview.border)
                .child(
                    v_flex()
                        .w(px(34.))
                        .h_full()
                        .p(px(4.))
                        .gap(px(3.))
                        .rounded(px(5.))
                        .bg(preview.surface)
                        .border_1()
                        .border_color(preview.border)
                        .child(div().h(px(6.)).rounded(px(2.)).bg(preview.selected))
                        .child(div().h(px(3.)).w(px(18.)).rounded_full().bg(preview.track)),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .h_full()
                        .gap(px(5.))
                        .child(div().w(px(46.)).h(px(5.)).rounded_full().bg(preview.accent))
                        .child(
                            div()
                                .flex_1()
                                .rounded(px(5.))
                                .bg(preview.surface)
                                .border_1()
                                .border_color(preview.border)
                                .p(px(5.))
                                .child(div().w(px(30.)).h(px(4.)).rounded_full().bg(preview.green)),
                        ),
                ),
        )
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(name),
                )
                .when(selected, |row| {
                    row.child(badge(tr.in_use, Tone::Success, &p))
                }),
        )
        .child(div().text_xs().text_color(p.muted).child(description));
    div()
        .flex_1()
        .min_w(size_px(200.))
        .flex()
        .child(choice_card(key, selected, content, ui, cx))
}

pub(crate) fn mode_card(
    mode: UiMode,
    icon: IconName,
    description: &'static str,
    ui: &Ui,
    s: Settings,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> impl IntoElement {
    let p = ui.p;
    let selected = s.mode == mode;
    let name = match mode {
        UiMode::Base => "Base",
        UiMode::Pro => "Pro",
    };
    let content = h_flex()
        .id(id2("mode", name))
        .flex_1()
        .gap_4()
        .p_4()
        .items_center()
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            settings_store::update(cx, |s| s.mode = mode)
        }))
        .child(icon_badge(
            icon,
            if selected { p.accent } else { p.dim },
            40.,
            &p,
        ))
        .child(
            v_flex()
                .flex_1()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().text_base().font_weight(FontWeight::BOLD).child(name))
                        .when(selected, |row| {
                            row.child(badge(tr.in_use, Tone::Success, &p))
                        }),
                )
                .child(
                    div()
                        .min_w_0()
                        .text_sm()
                        .text_color(p.muted)
                        .child(description),
                ),
        );
    div()
        .flex_1()
        .min_w(size_px(280.))
        .flex()
        .child(choice_card(
            format!("mode-{name}"),
            selected,
            content,
            ui,
            cx,
        ))
}

/// The text size slider, from 25% to 200%. The value and the reset button keep
/// a fixed size, so they stay readable and clickable at any text size.
/// The explanation level: a bar with three stops, each with its name, which
/// can be clicked too.
fn explain_control(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    // While dragged, the name under the knob is already lit.
    let at = app.explain_slider.read(cx).value().end().round() as usize;
    let names = ExplainLevel::ALL.map(|level| {
        let lit = level as usize == at;
        div()
            .id(("explain", level as usize))
            .cursor_pointer()
            .text_xs()
            .text_color(if lit { p.text } else { p.muted })
            .when(lit, |name| name.font_weight(FontWeight::SEMIBOLD))
            .on_click(move |_, _, cx| {
                if s.explain != level {
                    settings_store::update(cx, |s| s.explain = level);
                }
            })
            .child(tr.explain_levels[level as usize])
    });
    v_flex()
        .w(size_px(280.))
        .gap_1()
        .child(at_base_size(
            Slider::new(&app.explain_slider).accessibility_label(tr.explain_title),
        ))
        .child(h_flex().justify_between().children(names))
        .into_any_element()
}

fn text_size_control(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let percent = s.text_scale;
    let text_px = crate::theme::TEXT_PX * f32::from(percent) / 100.0;
    let mut size = if text_px.fract().abs() < 0.05 {
        format!("{text_px:.0}")
    } else {
        format!("{text_px:.1}")
    };
    if s.language == Language::It {
        size = size.replace('.', ",");
    }
    // The number can be typed, or stepped with its arrows (zoom_bar.rs); the
    // text's size in pixels follows it.
    let zoom = crate::zoom_bar::text_size("settings-text-size", tr);
    let value = h_flex()
        .flex_shrink_0()
        .gap_2()
        .items_center()
        .child(crate::zoom_bar::field(
            zoom,
            &app.text_size_field,
            ui,
            tr,
            cx,
        ))
        .child(
            div()
                .font_family(MONO)
                .text_size(px(13.))
                .text_color(p.muted)
                .child(format!("{size} px")),
        );
    let slider = div().flex_shrink_0().child(crate::zoom_bar::bar(
        zoom,
        &app.text_slider,
        &app.text_size_field,
        percent,
        Some(px(280.)),
        ui,
        tr,
        cx,
    ));

    let reset = (s.text_scale != TEXT_SCALE_DEFAULT).then(|| {
        let key = "text-size-reset";
        let element = div()
            .id(key)
            .flex_shrink_0()
            .h(px(28.))
            .px(px(10.))
            .flex()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.text)
            .cursor_pointer()
            .on_click(|_, _, cx| settings_store::update(cx, |s| s.text_scale = TEXT_SCALE_DEFAULT))
            .child(tr.text_size_reset);
        let rest = Rest {
            bg: p.raised,
            border: p.border_strong,
            shadow: Vec::new(),
        };
        glow(element, key, GlowKind::Control, rest, ui, cx)
    });

    h_flex()
        .flex_wrap()
        .gap(px(12.))
        .items_center()
        .child(slider)
        .child(value)
        .when_some(reset, |row, reset| row.child(reset))
        .into_any_element()
}

/// The glow slider, from 0% to 200%, with its typed number (zoom_bar.rs).
fn glow_control(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    percent: u16,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let zoom = crate::zoom_bar::glow(tr);
    h_flex()
        .flex_wrap()
        .gap(px(12.))
        .items_center()
        .child(div().flex_shrink_0().child(crate::zoom_bar::bar(
            zoom,
            &app.glow_slider,
            &app.glow_field,
            percent,
            Some(px(280.)),
            ui,
            tr,
            cx,
        )))
        .child(crate::zoom_bar::field(zoom, &app.glow_field, ui, tr, cx))
        .into_any_element()
}

/// Automatic backups: how often, before every change, and the limits on the
/// automatic ones (the user's own backups are never deleted).
fn backup_section(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let o = s.backups;
    let auto = segmented(
        "backup-auto",
        vec![
            (AutoBackup::Off, tr.auto_off.into()),
            (AutoBackup::Daily, tr.auto_daily.into()),
            (AutoBackup::Weekly, tr.auto_weekly.into()),
            (AutoBackup::Monthly, tr.auto_monthly.into()),
        ],
        o.auto,
        ui,
        cx,
        |value, cx| settings_store::update(cx, |s| s.backups.auto = value),
    );
    let before = switch(
        "backup-before-changes",
        o.before_changes,
        |_, _, cx| {
            settings_store::update(cx, |s| s.backups.before_changes = !s.backups.before_changes)
        },
        ui,
        cx,
    );
    let count = segmented(
        "backup-count",
        BACKUP_COUNTS
            .iter()
            .map(|count| (*count, count.to_string().into()))
            .collect(),
        o.max_count,
        ui,
        cx,
        |count, cx| settings_store::update(cx, |s| s.backups.max_count = count),
    );
    let space = segmented(
        "backup-space",
        BACKUP_SPACES_MB
            .iter()
            .map(|mb| (*mb, format!("{mb} MB").into()))
            .collect(),
        o.max_mb,
        ui,
        cx,
        |mb, cx| settings_store::update(cx, |s| s.backups.max_mb = mb),
    );
    let open = button(
        "settings-open-backup",
        tr.open_backup,
        Some(IconName::DatabaseBackup),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| this.navigate(Page::Backup, cx)),
        ui,
        cx,
    );
    section(tr.tab_backup, &p)
        .child(row(tr.auto_backup_title, tr.auto_backup_desc, auto, &p))
        .child(row(
            tr.before_changes_title,
            tr.before_changes_desc,
            before,
            &p,
        ))
        .child(row(tr.backup_count_title, tr.backup_count_desc, count, &p))
        .child(row(tr.backup_space_title, tr.backup_space_desc, space, &p))
        .child(
            h_flex()
                .justify_between()
                .items_center()
                .gap_4()
                .flex_wrap()
                .child(body_text(tr.backup_manual_note, &p))
                .child(open),
        )
}

/// Every keyboard shortcut: click its keys, then press the new ones (Esc
/// cancels). Keys already in use swap with the other shortcut.
fn shortcuts_section(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let mut section = section(tr.tab_shortcuts, &p);
    for (index, action) in ShortcutAction::ALL.into_iter().enumerate() {
        let recording = app.recording_shortcut == Some(action);
        let key = format!("shortcut-key-{index}");
        let label: SharedString = if recording {
            tr.shortcut_press_any.into()
        } else {
            s.shortcut(action).label().into()
        };
        let keys = h_flex()
            .id(ElementId::Name(key.clone().into()))
            .flex_shrink_0()
            .h(size_px(34.))
            .px_3()
            .gap_2()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .cursor_pointer()
            .font_family(MONO)
            .text_sm()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.start_recording(action, window, cx)
            }))
            .child(
                Icon::new(IconName::Keyboard)
                    .size(size_px(15.))
                    .text_color(if recording { p.accent } else { p.dim }),
            )
            .child(label);
        let rest = if recording {
            Rest {
                bg: p.surface.blend(p.accent_wash(0.10)),
                border: p.accent,
                shadow: Vec::new(),
            }
        } else {
            Rest {
                bg: p.raised,
                border: p.border_strong,
                shadow: Vec::new(),
            }
        };
        section = section.child(
            h_flex()
                .justify_between()
                .items_center()
                .gap_4()
                .child(div().text_sm().child(tr.shortcut_names[index]))
                .child(glow(keys, key, GlowKind::Control, rest, ui, cx)),
        );
    }
    let reset = button(
        "shortcuts-default",
        tr.shortcut_default,
        Some(IconName::RotateCcw),
        ButtonKind::Secondary,
        |_, _, cx| {
            settings_store::update(cx, |s| {
                s.shortcuts = Shortcuts::default();
                s.menu_shortcut = Shortcut::default();
                s.menu_shortcut_enabled = true;
            })
        },
        ui,
        cx,
    );
    section.child(h_flex().justify_end().child(reset))
}

impl AflaApp {
    /// Reads off the window thread whether the protected copy can be used
    /// and whether it is on (the Task Scheduler takes a moment to answer).
    pub(crate) fn check_protected(&mut self, cx: &mut Context<Self>) {
        // Development builds only: AFLA_DEV_PROTECTED=1 offers it outside
        // the installed app.
        let dev =
            cfg!(debug_assertions) && std::env::var("AFLA_DEV_PROTECTED").as_deref() == Ok("1");
        cx.spawn(async move |this, cx| {
            let state = cx
                .background_executor()
                .spawn(async move {
                    use afla_system::protected;
                    protected::possible(dev).then(protected::task_exists)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.protected = state;
                cx.notify();
            });
        })
        .detach();
    }

    /// Turns the protected copy on or off: Windows asks the user once.
    fn set_protected(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.protected_busy || self.protected == Some(on) {
            return;
        }
        self.protected_busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let sid = afla_system::resident::current_sid()?;
                    afla_system::protected::run_elevated(on, &sid)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.protected_busy = false;
                let (text, ok) = protected_notice(crate::i18n::tr(cx), on, result);
                settings_store::set_notice(cx, text, ok);
                app.check_protected(cx);
            });
        })
        .detach();
    }
}

/// The notice after turning the protected copy on or off, and whether it went
/// well. The task of another account gets its own text, not the raw error
/// (SYS-5); a Windows prompt answered by another account stays a failure.
fn protected_notice(tr: &Tr, on: bool, result: Result<bool, String>) -> (String, bool) {
    match result {
        Ok(true) if on => (tr.perm_protected_on.to_string(), true),
        Ok(true) => (tr.perm_protected_off.to_string(), true),
        Ok(false) => (tr.perm_protected_cancelled.to_string(), false),
        Err(error) if error == afla_system::protected::OTHER_ACCOUNT => {
            (tr.perm_protected_other_account.to_string(), false)
        }
        Err(error) => (tr.perm_protected_failed.replace("{error}", &error), false),
    }
}

#[cfg(test)]
mod tests {
    use super::protected_notice;
    use crate::i18n::{EN, IT};

    #[test]
    fn protected_notice_explains_the_task_of_another_account() {
        for tr in [&IT, &EN] {
            let error = afla_system::protected::OTHER_ACCOUNT.to_string();
            let (text, ok) = protected_notice(tr, true, Err(error));
            assert_eq!(text, tr.perm_protected_other_account);
            assert!(!ok);
            assert!(!text.contains(afla_system::protected::OTHER_ACCOUNT));
        }
    }

    #[test]
    fn protected_notice_keeps_the_other_results() {
        let tr = &IT;
        assert_eq!(
            protected_notice(tr, true, Ok(true)),
            (tr.perm_protected_on.to_string(), true)
        );
        assert_eq!(
            protected_notice(tr, false, Ok(true)),
            (tr.perm_protected_off.to_string(), true)
        );
        assert_eq!(
            protected_notice(tr, true, Ok(false)),
            (tr.perm_protected_cancelled.to_string(), false)
        );
        // A Windows prompt answered with another account's password is a
        // failure like any other, not the task of another account.
        assert_eq!(
            protected_notice(tr, true, Err("another account".into())),
            (
                tr.perm_protected_failed
                    .replace("{error}", "another account"),
                false
            )
        );
    }
}
