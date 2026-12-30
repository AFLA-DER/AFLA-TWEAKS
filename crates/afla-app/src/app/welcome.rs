//! The first-run setup, shown once after the opening animation: language,
//! profile, theme, Base or Pro, menu, updates, permissions and the Discord
//! community. Every choice applies at once, so the app behind the panel shows
//! it; "Skip" keeps the choices made so far. It is not shown again once
//! finished or skipped (`welcome.json`).

use afla_core::settings::{
    Consent, ExplainLevel, Language, MenuPosition, Settings, SidebarMode, ThemeChoice, UiMode,
};
use afla_core::updates::UpdateMode;
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AflaApp, TITLE_BAR_HEIGHT};
use crate::assets::DISCORD_ICON;
use crate::i18n::Tr;
use crate::i18n::{monitor, settings as texts};
use crate::links;
use crate::pages::Page;
use crate::profile;
use crate::settings_page::{
    Permission, internet_words, mode_card, position_card, set_internet, theme_card,
};
use crate::settings_store;
use crate::switch::switch;
use crate::theme::{PANEL_GLOW, Palette};
use crate::widgets::{
    ButtonKind, Mark, R_PANEL, R_TILE, SafeTooltip as _, Tone, Ui, badge, body_text, button, card,
    choice_card, eyebrow, icon_badge, id2, link_button, notice_banner, size_px, small_button,
    text_px,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WelcomeStep {
    Language,
    Explain,
    Theme,
    Menu,
    Profile,
    Mode,
    Updates,
    Permissions,
    Backup,
    Community,
}

impl WelcomeStep {
    /// The user's order (27/11/2026): the theme comes before the profile, so the
    /// picture is seen on the background it will have.
    /// The explanation level comes first, so the next steps already follow it.
    const ALL: [WelcomeStep; 10] = [
        WelcomeStep::Language,
        WelcomeStep::Explain,
        WelcomeStep::Theme,
        WelcomeStep::Menu,
        WelcomeStep::Profile,
        WelcomeStep::Mode,
        WelcomeStep::Updates,
        WelcomeStep::Permissions,
        WelcomeStep::Backup,
        WelcomeStep::Community,
    ];

    fn index(self) -> usize {
        Self::ALL.iter().position(|step| *step == self).unwrap_or(0)
    }

    fn next(self) -> Option<Self> {
        Self::ALL.get(self.index() + 1).copied()
    }

    fn previous(self) -> Option<Self> {
        self.index().checked_sub(1).map(|index| Self::ALL[index])
    }

    fn id(self) -> &'static str {
        match self {
            WelcomeStep::Language => "language",
            WelcomeStep::Explain => "explain",
            WelcomeStep::Profile => "profile",
            WelcomeStep::Theme => "theme",
            WelcomeStep::Mode => "mode",
            WelcomeStep::Menu => "menu",
            WelcomeStep::Updates => "updates",
            WelcomeStep::Permissions => "permissions",
            WelcomeStep::Backup => "backup",
            WelcomeStep::Community => "community",
        }
    }

    /// Development builds: AFLA_DEV_WELCOME=<step id> (or 1 for the first).
    pub(crate) fn from_id(id: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|step| step.id() == id)
            .unwrap_or(WelcomeStep::Language)
    }

    fn title(self, tr: &'static Tr) -> &'static str {
        match self {
            WelcomeStep::Language => tr.welcome_title,
            WelcomeStep::Explain => tr.explain_title,
            WelcomeStep::Profile => tr.welcome_profile_title,
            WelcomeStep::Theme => tr.welcome_theme_title,
            WelcomeStep::Mode => tr.welcome_mode_title,
            WelcomeStep::Menu => tr.welcome_menu_title,
            WelcomeStep::Updates => tr.welcome_updates_title,
            WelcomeStep::Permissions => texts::WELCOME_PERMISSIONS[tr.at()],
            WelcomeStep::Backup => tr.welcome_backup_title,
            WelcomeStep::Community => tr.welcome_community_title,
        }
    }

    fn text(self, tr: &'static Tr) -> &'static str {
        match self {
            WelcomeStep::Language => tr.welcome_language_text,
            WelcomeStep::Explain => texts::WELCOME_EXPLAIN[tr.at()],
            WelcomeStep::Profile => tr.welcome_profile_text,
            WelcomeStep::Theme => tr.welcome_theme_text,
            WelcomeStep::Mode => tr.welcome_mode_text,
            WelcomeStep::Menu => tr.welcome_menu_text,
            WelcomeStep::Updates => tr.welcome_updates_text,
            WelcomeStep::Permissions => texts::WELCOME_PERMISSIONS_TEXT[tr.at()],
            WelcomeStep::Backup => tr.welcome_backup_text,
            WelcomeStep::Community => tr.welcome_community_text,
        }
    }
}

impl AflaApp {
    /// Shows a step. The profile step starts from the saved name and picture.
    pub(super) fn welcome_go(
        &mut self,
        step: WelcomeStep,
        forward: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if step == WelcomeStep::Profile {
            self.open_profile_editor(window, cx);
        } else {
            self.profile_draft = None;
            self.profile_error = None;
            window.focus(&self.focus, cx);
        }
        // Development builds only: a permission shown whole.
        if super::dev_env("AFLA_DEV_PERMISSION").is_some() {
            self.welcome_permission = Some("perm-protected");
        }
        self.welcome = Some(step);
        self.welcome_forward = forward;
        self.welcome_scroll = ScrollHandle::new();
        self.hover.clear();
        cx.notify();
    }

    /// Next step; on the profile step the profile is saved first (a picture
    /// that can't be used keeps the user there, with the reason).
    pub(super) fn welcome_next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(step) = self.welcome else {
            return;
        };
        if step == WelcomeStep::Profile
            && let Some(look) = self.profile_draft.clone()
        {
            let name = self.profile_name.read(cx).value().to_string();
            let crop = self
                .profile_crop
                .filter(|draft| draft.changed)
                .map(|draft| draft.crop);
            if let Err(error) = profile::save(cx, &name, &look, self.profile_shape, crop) {
                self.profile_error = Some(error);
                cx.notify();
                return;
            }
        }
        if step == WelcomeStep::Permissions {
            settings_store::update(cx, |s| s.accept_the_shown());
            crate::programs_page::icons_allowed(self, cx);
            crate::core_temps::accept(self, self.welcome_pawnio, cx);
        }
        match step.next() {
            Some(next) => self.welcome_go(next, true, window, cx),
            None => self.finish_welcome(window, cx),
        }
    }

    fn welcome_back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(previous) = self.welcome.and_then(WelcomeStep::previous) {
            self.welcome_go(previous, false, window, cx);
        }
    }

    /// Ends the setup (finished or skipped): the choices made so far stay.
    fn finish_welcome(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.welcome = None;
        self.profile_draft = None;
        self.profile_error = None;
        settings_store::finish_welcome();
        window.focus(&self.focus, cx);
        // With automatic updates just chosen, the first check runs now.
        crate::updates::check(cx);
        if self.page == Page::Dashboard {
            self.start_help_timer(cx);
        }
        cx.notify();
    }

    /// The setup panel in the middle of the window, over the app (which stays
    /// visible and follows the choices). The title bar keeps working.
    pub(super) fn welcome_panel(
        &self,
        step: WelcomeStep,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let m = ui.m;
        let total = WelcomeStep::ALL.len();
        let number = step.index() + 1;
        let last = step.next().is_none();

        // Top: progress bars, "Step 2 of 6", "Skip".
        let progress =
            h_flex()
                .flex_1()
                .gap_1p5()
                .children(WelcomeStep::ALL.into_iter().map(|other| {
                    div().flex_1().h(size_px(4.)).rounded_full().bg(
                        if other.index() <= step.index() {
                            p.accent
                        } else {
                            p.track
                        },
                    )
                }));
        let skip = small_button(
            "welcome-skip",
            tr.welcome_skip,
            Some(IconName::SkipForward),
            ButtonKind::Ghost,
            cx.listener(|this, _: &ClickEvent, window, cx| this.finish_welcome(window, cx)),
            ui,
            cx,
        );
        let top = h_flex()
            .gap_4()
            .items_center()
            .child(progress)
            .when(!last, |row| row.child(skip));

        // Everything in the middle, not on the left (the user's request, 28/11/2026).
        let heading = v_flex()
            .gap_2()
            .items_center()
            .text_center()
            // The logo with its name, in the middle at the top of the first step.
            .when(step == WelcomeStep::Language, |heading| {
                heading.child(
                    h_flex()
                        .w_full()
                        .justify_center()
                        .mb_2()
                        .child(img(super::home_logo()).h(size_px(90.)).w(size_px(150.))),
                )
            })
            .child(eyebrow(
                &tr.welcome_step
                    .replace("{n}", &number.to_string())
                    .replace("{total}", &total.to_string()),
                &p,
            ))
            .child(
                div()
                    .text_size(text_px(28.))
                    .line_height(text_px(34.))
                    .font_weight(FontWeight::BOLD)
                    .child(step.title(tr)),
            )
            .child(div().text_sm().text_color(p.muted).child(step.text(tr)));

        let body = match step {
            WelcomeStep::Language => language_step(ui, s, cx).into_any_element(),
            WelcomeStep::Explain => explain_step(ui, tr, s, cx).into_any_element(),
            WelcomeStep::Profile => match self.profile_draft.clone() {
                Some(look) => h_flex()
                    .w_full()
                    .justify_center()
                    .child(self.profile_fields(&look, ui, tr, cx))
                    .into_any_element(),
                None => div().into_any_element(),
            },
            WelcomeStep::Theme => h_flex()
                .flex_wrap()
                .justify_center()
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
                ))
                .into_any_element(),
            WelcomeStep::Mode => h_flex()
                .flex_wrap()
                .justify_center()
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
                ))
                .into_any_element(),
            WelcomeStep::Menu => menu_step(ui, tr, s, cx).into_any_element(),
            WelcomeStep::Updates => updates_step(ui, tr, s, cx).into_any_element(),
            WelcomeStep::Permissions => permissions_step(self, ui, tr, s, cx).into_any_element(),
            WelcomeStep::Backup => {
                let doing = self.system_backup.doing;
                backup_step(self.welcome_backup_done, doing, ui, tr, cx).into_any_element()
            }
            WelcomeStep::Community => community_step(ui, tr, cx).into_any_element(),
        };
        // Each step slides in from the side it comes from.
        let body = div().w_full().child(body);
        let body = if m.off() {
            body.into_any_element()
        } else {
            // With Minimal animations it only fades: nothing moves.
            let slide = if m.full() {
                crate::motion::SETUP_STEP_SLIDE
            } else {
                0.
            };
            let from = if self.welcome_forward { slide } else { -slide };
            body.relative()
                .with_animation(
                    id2("welcome-step", step.id()),
                    Animation::new(m.pick(crate::motion::SETUP_STEP_MS))
                        .with_easing(crate::motion::ease_out_strong),
                    move |body, t| body.opacity(t).left(px(from * (1. - t))),
                )
                .into_any_element()
        };

        let back = step.previous().map(|_| {
            button(
                "welcome-back",
                tr.back,
                Some(IconName::ArrowLeft),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, window, cx| this.welcome_back(window, cx)),
                ui,
                cx,
            )
        });
        let next = button(
            "welcome-next",
            if last { tr.get_started } else { tr.next },
            Some(if last {
                IconName::Flame
            } else {
                IconName::ArrowRight
            }),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, window, cx| this.welcome_next(window, cx)),
            ui,
            cx,
        );
        let footer = h_flex()
            .gap_2()
            .items_center()
            .pt_4()
            .border_t_1()
            .border_color(p.border)
            .when_some(back, |row, back| row.child(back))
            .child(div().flex_1())
            .child(next);

        let mut shadow = p.card_shadow();
        shadow.extend(p.glow(PANEL_GLOW));
        let panel = card(&p)
            .id("welcome-panel")
            .w(size_px(720.))
            .max_w(relative(0.94))
            .max_h(relative(0.94))
            .p_6()
            .gap_5()
            .rounded(px(R_PANEL))
            .border_color(p.border_strong)
            .shadow(shadow)
            .occlude()
            .child(top)
            .child(heading)
            .child(
                // The wheel glides the steps that scroll, as the pages
                // (smooth_scroll.rs).
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    .child(crate::smooth_scroll::layer(
                        "welcome-body",
                        &self.welcome_scroll,
                    ))
                    .child(
                        // The margin around the choices leaves room for their glow:
                        // the scrolling area would otherwise cut it into straight edges.
                        super::wheel_scrolls(div().id("welcome-body"), &self.welcome_scroll)
                            .flex_1()
                            .min_h_0()
                            .mx(size_px(-20.))
                            .px(size_px(20.))
                            .my(size_px(-14.))
                            .py(size_px(14.))
                            .overflow_y_scroll()
                            .track_scroll(&self.welcome_scroll)
                            .child(body),
                    ),
            )
            .child(footer);
        // With Minimal animations it only fades: nothing moves.
        let rise = if m.full() {
            crate::motion::SETUP_PANEL_RISE
        } else {
            0.
        };
        let panel = if m.off() {
            panel.into_any_element()
        } else {
            panel
                .with_animation(
                    "welcome-in",
                    Animation::new(m.pick(crate::motion::SETUP_PANEL_MS))
                        .with_easing(crate::motion::ease_out_strong),
                    move |panel, t| panel.opacity(t).mt(size_px(rise * (1. - t))),
                )
                .into_any_element()
        };
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .top(size_px(TITLE_BAR_HEIGHT))
            .child(
                // Blocks the page behind; the title bar above stays usable. No
                // dimming (see `title_bar::modal`).
                div()
                    .id("welcome-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude(),
            )
            .child(
                v_flex()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .p_4()
                    .items_center()
                    .justify_center()
                    .child(panel),
            )
            .into_any_element()
    }
}

/// Two big choices; the whole panel switches language at once.
fn language_step(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let option =
        |language: Language, name: &'static str, other: &'static str, cx: &mut Context<AflaApp>| {
            let content = v_flex()
                .id(id2("welcome-language", name))
                .flex_1()
                .min_w_0()
                .gap_1()
                .p_4()
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    settings_store::update(cx, |s| s.language = language)
                }))
                .items_center()
                .child(crate::widgets::flag(
                    crate::assets::flag_path(language),
                    28.,
                ))
                .child(div().text_lg().font_weight(FontWeight::BOLD).child(name))
                .child(div().text_xs().text_color(p.muted).child(other));
            div()
                .flex_1()
                .min_w(size_px(200.))
                .flex()
                .child(choice_card(
                    format!("welcome-language-{name}"),
                    s.language == language,
                    content,
                    ui,
                    cx,
                ))
        };
    h_flex()
        .flex_wrap()
        .gap_5()
        .child(option(Language::It, "Italiano", "Italian", cx))
        .child(option(Language::En, "English", "Inglese", cx))
}

/// Where the menu goes and whether it floats.
fn menu_step(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let floating = s.sidebar == SidebarMode::Floating;
    let toggle = switch(
        "welcome-floating",
        floating,
        |_, _, cx| settings_store::update(cx, |s| s.toggle_floating()),
        ui,
        cx,
    );
    let keys = s.menu_shortcut.label();
    v_flex()
        .gap_4()
        .child(
            h_flex()
                .flex_wrap()
                .justify_center()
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
                )),
        )
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .p_4()
                .rounded(px(R_TILE))
                .bg(p.background)
                .border_1()
                .border_color(p.border)
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr.welcome_floating),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(p.muted)
                                .child(tr.welcome_floating_desc.replace("{keys}", &keys)),
                        ),
                )
                .child(toggle),
        )
}

/// How much the app explains, each level with what it says.
fn explain_step(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let icons = [
        IconName::FaceSlightlySmiling,
        IconName::BookOpen,
        IconName::Terminal,
    ];
    v_flex().gap_4().children(
        ExplainLevel::ALL
            .into_iter()
            .zip(icons)
            .map(|(level, icon)| {
                let at = level as usize;
                let (title, about) = (tr.explain_levels[at], texts::EXPLAIN_LEVELS[at][tr.at()]);
                let choose = move |s: &mut Settings| s.explain = level;
                wide_choice(icon, title, about, s.explain == level, choose, ui, cx)
            }),
    )
}

/// When the app looks for updates, each choice with what it means.
fn updates_step(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    v_flex().gap_4().children(update_choices(ui, tr, s, cx))
}

/// Every permission the app asks for, on unless the user turns it off; none
/// is given before the user goes on (`welcome_next`). Pro without Windows'
/// request has a risk of its own and starts off.
fn permissions_step(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let mut rows = Vec::new();
    for (what, words) in internet_words(tr, cx) {
        let on = s.internet.get(what) != Consent::NotNow;
        let turn = move |app: &mut AflaApp, _: &mut Window, cx: &mut Context<AflaApp>| {
            set_internet(app, what, !on, cx)
        };
        let control = switch(words.0, on, turn, ui, cx).into_any_element();
        rows.push(permission(app, words, control, rows.is_empty(), &p, cx));
    }
    let at = tr.at();
    let words = (
        "perm-pawnio",
        IconName::Thermometer,
        monitor::PAWNIO[at],
        match s.mode {
            UiMode::Pro => monitor::PAWNIO_SETUP[at],
            UiMode::Base => monitor::PAWNIO_SETUP_BASE[at],
        },
    );
    let control = match app.settings_state.core_work {
        Some(work) => body_text(monitor::CORE_WORK[work as usize][at], &p).into_any_element(),
        None if s.mode != UiMode::Pro => body_text(monitor::CORE_PRO[at], &p).into_any_element(),
        None => {
            let turn = |app: &mut AflaApp, _: &mut Window, cx: &mut Context<AflaApp>| {
                app.welcome_pawnio = !app.welcome_pawnio;
                cx.notify();
            };
            switch(words.0, app.welcome_pawnio, turn, ui, cx).into_any_element()
        }
    };
    rows.push(permission(app, words, control, false, &p, cx));
    let protected = app.protected.filter(|_| s.mode == UiMode::Pro);
    let answer = protected.and_then(|on| {
        let words = (
            "perm-protected",
            IconName::ShieldCheck,
            tr.perm_protected,
            tr.perm_protected_desc,
        );
        let control = if app.protected_busy {
            badge(tr.perm_protected_busy, Tone::Neutral, &p).into_any_element()
        } else {
            let turn = move |app: &mut AflaApp, _: &mut Window, cx: &mut Context<AflaApp>| {
                app.set_protected(!on, cx)
            };
            switch(words.0, on, turn, ui, cx).into_any_element()
        };
        rows.push(permission(app, words, control, false, &p, cx));
        // How it went ("No" to Windows included).
        notice_banner(settings_store::notice(cx), &p)
    });
    v_flex()
        .gap_4()
        .child(card(&p).gap_3().children(rows))
        .children(answer)
}

/// A permission on one line; its words whole in a tooltip, and below its name
/// once clicked.
fn permission(
    app: &AflaApp,
    (key, icon, title, words): Permission,
    control: AnyElement,
    first: bool,
    p: &Palette,
    cx: &mut Context<AflaApp>,
) -> Div {
    let open = app.welcome_permission == Some(key);
    let sign = if open {
        IconName::ChevronUp
    } else {
        IconName::ChevronDown
    };
    let text = v_flex()
        .id(id2("welcome-permission", key))
        .role(Role::Button)
        .aria_label(title)
        .aria_expanded(open)
        .tab_index(0)
        .flex_1()
        .min_w_0()
        .cursor_pointer()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.welcome_permission = (!open).then_some(key);
            cx.notify();
        }))
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(Icon::new(sign).size(size_px(14.)).text_color(p.muted)),
        )
        .child(div().text_xs().text_color(p.muted).map(|line| match open {
            true => line.child(words),
            // One line, with no end of line inside.
            false => line.truncate().child(words.replace('\n', " ")),
        }))
        .when(!open, |text| {
            text.safe_tooltip(cx, move |window, cx| {
                Tooltip::element(move |_, _| div().max_w(size_px(400.)).child(words))
                    .build(window, cx)
            })
        });
    h_flex()
        .gap_4()
        .items_center()
        .when(!first, |line| {
            line.pt_3().border_t_1().border_color(p.border)
        })
        .child(icon_badge(icon, p.accent, 36., p))
        .child(text)
        .child(control)
}

/// The three choices; also used in Settings › About.
pub(crate) fn update_choices(
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> [AnyElement; 3] {
    [
        (
            UpdateMode::AtLaunch,
            IconName::RefreshCw,
            tr.update_launch,
            tr.update_launch_desc,
        ),
        (
            UpdateMode::Daily,
            IconName::CalendarSync,
            tr.update_daily,
            tr.update_daily_desc,
        ),
        (
            UpdateMode::Manual,
            IconName::WifiOff,
            tr.update_manual,
            tr.update_manual_desc,
        ),
    ]
    .map(|(mode, icon, title, desc)| {
        let choose = move |s: &mut Settings| s.updates = mode;
        wide_choice(icon, title, desc, s.updates == mode, choose, ui, cx)
    })
}

/// A choice as wide as the panel, with a round mark; `choose` changes the
/// settings.
fn wide_choice(
    icon: IconName,
    title: &'static str,
    description: &'static str,
    selected: bool,
    choose: impl Fn(&mut Settings) + Copy + 'static,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let content = h_flex()
        .id(id2("wide-choice", title))
        .flex_1()
        .min_w_0()
        .gap_4()
        .p_4()
        .items_center()
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| settings_store::update(cx, choose)))
        .child(icon_badge(
            icon,
            if selected { p.accent } else { p.dim },
            40.,
            &p,
        ))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().text_base().font_weight(FontWeight::BOLD).child(title))
                .child(div().text_sm().text_color(p.muted).child(description)),
        )
        .child(radio(selected, &p));
    div()
        .w_full()
        .flex()
        .child(choice_card(
            format!("wide-choice-{title}"),
            selected,
            content,
            ui,
            cx,
        ))
        .into_any_element()
}

/// A round mark: filled red when chosen.
fn radio(selected: bool, p: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .size(size_px(20.))
        .rounded_full()
        .border_2()
        .border_color(if selected { p.accent } else { p.border_strong })
        .flex()
        .items_center()
        .justify_center()
        .when(selected, |mark| {
            mark.child(div().size(size_px(10.)).rounded_full().bg(p.accent))
        })
}

/// The Discord server: a button to join, and where to find it later.
/// A backup before anything changes, strongly recommended: one click saves
/// everything the app can (Backup restores it). `doing`: what it is making.
fn backup_step(
    done: bool,
    doing: Option<&'static str>,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let action: AnyElement = if let Some(doing) = doing {
        div().text_sm().child(doing).into_any_element()
    } else if done {
        h_flex()
            .gap_2()
            .items_center()
            .child(
                gpui_kit::component::Icon::new(IconName::CircleCheck)
                    .size(size_px(18.))
                    .text_color(p.green_text),
            )
            .child(div().text_sm().child(tr.welcome_backup_done))
            .into_any_element()
    } else {
        button(
            "welcome-backup-now",
            tr.welcome_backup_now,
            Some(IconName::DatabaseBackup),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                // The backup of the PC before any change: the original one.
                if this.system_backup.busy {
                    return;
                }
                if let Some(file) = settings_store::create_original_backup(cx) {
                    this.welcome_backup_done = true;
                    crate::system_backup::finish(this, file, true, None, cx);
                }
                this.refresh_backups();
                cx.notify();
            }),
            ui,
            cx,
        )
    };
    v_flex()
        .gap_4()
        .p_5()
        .items_center()
        .rounded(px(R_TILE))
        .bg(p
            .surface
            .blend(p.accent_wash(if p.is_dark { 0.08 } else { 0.04 })))
        .border_1()
        .border_color(p.accent.opacity(0.55))
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::ShieldCheck, p.accent, 40., &p))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.welcome_backup_strong),
                ),
        )
        .child(action)
        .children(notice_banner(
            settings_store::notice(cx).filter(|_| doing.is_none()),
            &p,
        ))
}

fn community_step(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    v_flex()
        .gap_4()
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .justify_center()
                .p_5()
                .rounded(px(R_TILE))
                .bg(p.background)
                .border_1()
                .border_color(p.border)
                .child(
                    div()
                        .flex_shrink_0()
                        .size(size_px(56.))
                        .rounded_full()
                        .bg(p.accent_wash(if p.is_dark { 0.16 } else { 0.10 }))
                        .border_1()
                        .border_color(p.accent.opacity(0.4))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            svg()
                                .path(DISCORD_ICON)
                                .size(size_px(26.))
                                .text_color(p.accent),
                        ),
                )
                .child(
                    v_flex()
                        .min_w_0()
                        .gap_3()
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::BOLD)
                                .child("AFLA TWEAKS · Discord"),
                        )
                        .child(h_flex().child(link_button(
                            "welcome-discord",
                            tr.join_discord,
                            Mark::Brand(DISCORD_ICON),
                            links::DISCORD,
                            true,
                            tr.link_soon,
                            ui,
                            cx,
                        ))),
                ),
        )
        .child(
            div()
                .text_xs()
                .text_center()
                .text_color(p.dim)
                .child(tr.welcome_community_later),
        )
}

/// Whether the setup should open at launch, and at which step.
pub(super) fn start_step() -> Option<WelcomeStep> {
    if let Some(step) = super::dev_env("AFLA_DEV_WELCOME") {
        return Some(WelcomeStep::from_id(&step));
    }
    // Screenshot runs of other pages skip it.
    if super::dev_start_page().is_some() {
        return None;
    }
    (!settings_store::welcome_done()).then_some(WelcomeStep::Language)
}
