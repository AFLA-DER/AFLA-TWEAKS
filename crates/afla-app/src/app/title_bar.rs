//! The title bar and what opens from it.
//!
//! Its buttons (menu style, back, forward, home, version, search, notifications,
//! downloads, profile, and the spaces the user added) follow
//! `Settings::title_bar`: the ones before the search box sit on the left, the
//! others on the right; minimize, maximize and close always stay at the far
//! right. Buttons can be dragged to a new place, right in the bar or in the
//! customizer. A right click on the bar opens a small menu to customize it.
//! Notifications and downloads open small panels under their buttons; the
//! profile opens a menu (edit profile, back up settings, settings). The
//! profile editor and the customizer are centered panels.

use crate::widgets::SafeTooltip as _;
use afla_core::notifications::ProfileProblem;

use afla_core::settings::{Settings, ThemeChoice, TitleLine, UiMode};
use afla_core::title_bar::{TitleBarLayout, TitleItem};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::Input;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AflaApp, MENU_MARGIN, TITLE_BAR_HEIGHT, menu};
use crate::downloads::{self, DownloadState};
use crate::i18n::Tr;
use crate::notifications;
use crate::pages::Page;
use crate::party::live::{self, What};
use crate::profile::{self, AvatarLook, ProfileError};
use crate::settings_store::{self, settings};
use crate::switch::switch;
use crate::theme::{PANEL_GLOW, Palette};
use crate::widgets::{
    ButtonKind, ClickHandler, GlowKind, MONO, R_CONTROL, R_PANEL, Rest, Tone, Ui, badge, body_text,
    button, card, context_menu, glow, icon_badge, icon_button, section_title, size_px,
    small_button, text_px, usage_bar,
};

/// A small panel that opens under a title-bar button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TitlePanel {
    Notifications,
    Downloads,
    Profile,
}

/// Key of the two-step "Clear all" of the notifications.
const CLEAR_KEY: &str = "notifications-clear";

/// Width of a space in the title bar (pixels at 100% text).
const SPACE_WIDTH: f32 = 24.;
/// Size of the profile picture in the profile editor and the first-run setup
/// (pixels at 100% text), and the width of the button under it.
const PROFILE_PICTURE: f32 = 180.;
/// How long the name field glows red after typing went past the limit.
pub(crate) const NAME_FLASH: std::time::Duration = std::time::Duration::from_millis(600);

/// The red light around the name field when typing went past the limit. A
/// warning: it shows whatever the Glow setting is (`Palette::glow` follows it).
fn reject_glow(p: &crate::theme::Palette, strength: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: p
            .accent
            .opacity(if p.is_dark { 0.6 } else { 0.4 } * strength),
        offset: point(px(0.), px(0.)),
        blur_radius: px(24.),
        spread_radius: px(1.),
        inset: false,
    }]
}

/// A title-bar button being dragged to a new place; it is also the picture
/// that follows the mouse.
#[derive(Clone)]
pub(super) struct DraggedTitleItem {
    item: TitleItem,
    icon: IconName,
    p: Palette,
}

impl Render for DraggedTitleItem {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let p = self.p;
        div()
            .size(size_px(32.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(R_CONTROL))
            .bg(p.surface)
            .border_1()
            .border_color(p.accent)
            .shadow({
                let mut shadows = p.card_shadow();
                shadows.extend(p.glow(0.4));
                shadows
            })
            .child(Icon::new(self.icon).size(size_px(16.)).text_color(p.accent))
    }
}

impl AflaApp {
    /// Our own title bar. Only the strips around the search box move the window,
    /// so every button receives clicks.
    pub(super) fn render_title_bar(
        &self,
        window: &Window,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = ui.p;
        let layout = s.title_bar;
        // During the first-run setup the bar keeps only the window buttons.
        let setup = self.welcome.is_some();
        let left: Vec<AnyElement> = layout
            .left()
            .into_iter()
            .filter(|item| !setup && !self.shown_on_home(*item, s))
            .map(|item| self.title_item(item, false, ui, tr, s, cx))
            .collect();
        let right: Vec<AnyElement> = layout
            .right()
            .into_iter()
            .filter(|item| !setup && !self.shown_on_home(*item, s))
            .map(|item| self.title_item(item, true, ui, tr, s, cx))
            .collect();
        // The free part of a side moves the window; a button dropped there goes
        // to that end of it.
        let drag = |id: &'static str, right: bool| {
            div()
                .id(id)
                .flex_1()
                .min_w(size_px(24.))
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .child(crate::party::control(WindowControlArea::Drag))
                .drag_over::<DraggedTitleItem>(move |style, _, _, _| style.bg(p.accent_wash(0.1)))
                .on_drop(move |dragged: &DraggedTitleItem, _, cx| {
                    let item = dragged.item;
                    settings_store::update(cx, |s| {
                        s.title_bar.move_beside_search(item, right);
                    });
                })
        };

        h_flex()
            .id("title-bar")
            .h(size_px(TITLE_BAR_HEIGHT))
            .w_full()
            .flex_shrink_0()
            .items_center()
            .px(size_px(MENU_MARGIN))
            .bg(p.ground())
            // The line under the bar, when the user wants one (Settings ›
            // Appearance); inside the bar's height, so nothing moves.
            .map(|bar| match s.title_line {
                TitleLine::None => bar,
                TitleLine::Grey => bar.border_b_1().border_color(p.border_strong),
                TitleLine::Red => bar.border_b_1().border_color(p.accent),
            })
            // A right click anywhere on the bar opens our menu instead of the
            // Windows one (Alt + Space still opens that).
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|_, _: &MouseDownEvent, _, cx| cx.stop_propagation()),
            )
            .on_mouse_up(
                MouseButton::Right,
                cx.listener(|this, event: &MouseUpEvent, _, cx| {
                    if this.welcome.is_some() {
                        return;
                    }
                    this.title_menu = Some(event.position);
                    this.hover.forget_leaving();
                    this.title_panel = None;
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
            // The two sides are as wide, so the search stands in the middle of
            // the window (the user's request, 23/12/2026).
            .child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .pl(size_px(7.))
                    .items_center()
                    // The window's own buttons never go off a slim window.
                    .when(self.is_slim(), |side| {
                        side.flex_auto().min_w_0().overflow_hidden()
                    })
                    .child(h_flex().gap_1().items_center().children(left))
                    .child(drag("title-drag", false)),
            )
            // On the home page the search box sits in the middle of the page instead.
            .when(
                !setup && layout.is_visible(TitleItem::Search) && !self.search_on_home(s),
                |bar| bar.child(self.render_search_bar(ui, tr, cx)),
            )
            .child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .child(drag("title-drag-right", true))
                    .child(h_flex().gap_1().items_center().children(right))
                    .child(div().w(size_px(8.)))
                    .child(window_buttons(window, ui, cx)),
            )
    }

    fn title_item(
        &self,
        item: TitleItem,
        on_right: bool,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match item {
            TitleItem::Menu => self.title_button(
                "menu-button",
                Some(item),
                menu::menu_icon(s),
                false,
                menu::menu_tooltip(s, tr),
                ui,
                cx,
                |this, _, cx| this.toggle_menu(cx),
            ),
            TitleItem::Back => self.history_button(true, ui, tr, s, cx),
            TitleItem::Forward => self.history_button(false, ui, tr, s, cx),
            // Only while a newer version is known: a button that opens its
            // notes, to update or put it off (10/12/2026, the user's request;
            // until then the version number stood here and opened "What's new",
            // now in Settings › About).
            TitleItem::Version => match crate::updates::offered(cx) {
                Some(offer) => {
                    let pill = crate::updates::pill(&offer, tr, cx);
                    let tip = pill.tip.clone();
                    // "Restart to update" stands out: the next step is the user's.
                    let ready = crate::updates::stage(cx) == crate::updates::Stage::Ready;
                    let (fill, ink) = if ready {
                        (ui.p.accent, ui.p.on_accent)
                    } else {
                        (ui.p.accent_wash(0.14), ui.p.accent_text)
                    };
                    self.draggable(
                        div()
                            .id("title-version")
                            .role(Role::Button)
                            .aria_label(pill.text.clone())
                            .safe_tooltip(cx, move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                                    .build(window, cx)
                            })
                            .h(size_px(26.))
                            .px_2()
                            .gap_1()
                            .flex()
                            .items_center()
                            .rounded_full()
                            .bg(fill)
                            .border_1()
                            .border_color(ui.p.accent.opacity(0.45))
                            .text_color(ink)
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .hover(|style| style.opacity(0.85))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.update_pill_click(cx);
                            })),
                        item,
                        pill.icon,
                        &ui.p,
                        cx,
                    )
                    .child(Icon::new(pill.icon).size(size_px(14.)))
                    .child(pill.text)
                    .into_any_element()
                }
                None => div().into_any_element(),
            },
            // Drawn in the middle by `render_title_bar`.
            TitleItem::Search => div().into_any_element(),
            // With the theme, and room for it; the Home has its own.
            TitleItem::Countdown
                if ui.p.party && !self.is_slim() && self.page != Page::Dashboard =>
            {
                let pill = crate::party::options::on_bar(ui, s, cx);
                h_flex()
                    .mx_1()
                    .child(self.draggable(pill, item, IconName::Sparkles, &ui.p, cx))
                    .into_any_element()
            }
            TitleItem::Countdown => div().into_any_element(),
            // They step aside on the home page; back elsewhere, they fade in.
            TitleItem::Notifications => fade_in(
                "title-notifications-in",
                self.notifications_button(on_right, ui, tr, cx),
                ui.m,
            ),
            TitleItem::Downloads => fade_in(
                "title-downloads-in",
                self.downloads_button(on_right, ui, tr, cx),
                ui.m,
            ),
            TitleItem::Profile => self.profile_button(on_right, ui, tr, cx),
            TitleItem::Settings => self.title_button(
                "title-settings",
                Some(item),
                IconName::Settings,
                self.page == Page::Settings && !self.page_covered(),
                tr.settings_tooltip,
                ui,
                cx,
                |this, _, cx| this.navigate(Page::Settings, cx),
            ),
            // An empty space; it still moves the window, like the bar around it.
            space => div()
                .id(ElementId::Name(space.name().into()))
                .w(size_px(SPACE_WIDTH))
                .h(size_px(TITLE_BAR_HEIGHT))
                .window_control_area(WindowControlArea::Drag)
                .child(crate::party::control(WindowControlArea::Drag))
                .into_any_element(),
        }
    }

    /// On the home page its own widgets show the notifications and the
    /// downloads, so the title bar leaves out those buttons, as it does the
    /// search box. A widget turned off in Home › Options keeps its button.
    pub(super) fn shown_on_home(&self, item: TitleItem, s: Settings) -> bool {
        // The design catalog covers the home page and its widgets.
        self.page == Page::Dashboard
            && !self.page_covered()
            && match item {
                TitleItem::Notifications => s.home.notifications,
                TitleItem::Downloads => s.home.downloads,
                _ => false,
            }
    }

    /// Lets a title-bar button be dragged onto another one to take its place.
    pub(super) fn draggable(
        &self,
        element: Stateful<Div>,
        item: TitleItem,
        icon: IconName,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = *p;
        let dragged = DraggedTitleItem { item, icon, p };
        element
            .on_drag(dragged, |dragged, _, _, cx| cx.new(|_| dragged.clone()))
            .drag_over::<DraggedTitleItem>(move |style, _, _, _| {
                style
                    .bg(p.background.blend(p.accent_wash(0.18)))
                    .border_color(p.accent)
            })
            .on_drop(
                cx.listener(move |this, dragged: &DraggedTitleItem, window, cx| {
                    // GPUI starts a drag after 2 px of movement with the button down, so a
                    // click with a shaky hand becomes a "drag" onto the button itself:
                    // that is a click, not a move.
                    if dragged.item == item {
                        this.title_item_click(item, window, cx);
                    } else {
                        settings_store::update(cx, |s| {
                            s.title_bar.move_to(dragged.item, item);
                        });
                    }
                }),
            )
    }

    /// The update's button: the restart once it is ready, its window before.
    fn update_pill_click(&mut self, cx: &mut Context<Self>) {
        if crate::updates::stage(cx) == crate::updates::Stage::Ready {
            crate::updates::restart(self, cx);
        } else {
            self.show_update = true;
        }
        cx.notify();
    }

    /// What a click on a title-bar button does (also when GPUI took it for a
    /// tiny drag onto the button itself).
    fn title_item_click(&mut self, item: TitleItem, window: &mut Window, cx: &mut Context<Self>) {
        match item {
            TitleItem::Menu => self.toggle_menu(cx),
            TitleItem::Back => self.go_back(cx),
            TitleItem::Forward => self.go_forward(cx),
            TitleItem::Notifications => self.show_notifications(cx),
            TitleItem::Downloads => self.toggle_title_panel(TitlePanel::Downloads, cx),
            TitleItem::Profile => self.toggle_title_panel(TitlePanel::Profile, cx),
            TitleItem::Version => self.update_pill_click(cx),
            TitleItem::Countdown => crate::party::gala::open(self, window, cx),
            _ => {}
        }
        cx.notify();
    }

    /// Back or forward: dim and still when there is nowhere to go.
    fn history_button(
        &self,
        back: bool,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let mode = s.mode;
        let (id, item, icon, tooltip) = if back {
            (
                "back-button",
                TitleItem::Back,
                IconName::ArrowLeft,
                tr.back_tooltip,
            )
        } else {
            (
                "forward-button",
                TitleItem::Forward,
                IconName::ArrowRight,
                tr.forward_tooltip,
            )
        };
        let possible = if back {
            self.history
                .can_back(self.page, |page| page.visible_in(mode))
        } else {
            self.history
                .can_forward(self.page, |page| page.visible_in(mode))
        };
        if possible {
            return self.title_button(
                id,
                Some(item),
                icon,
                false,
                tooltip,
                ui,
                cx,
                move |this, _, cx| {
                    if back {
                        this.go_back(cx)
                    } else {
                        this.go_forward(cx)
                    }
                },
            );
        }
        let square = div()
            .id(id)
            .size(size_px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .bg(p.background)
            .border_color(p.background)
            .occlude()
            .safe_tooltip(cx, move |window, cx| {
                Tooltip::new(tooltip).build(window, cx)
            })
            .child(Icon::new(icon).size(size_px(16.)).text_color(p.track));
        self.draggable(square, item, icon, &p, cx)
            .into_any_element()
    }

    /// Opens the downloads panel (installs just started), unless it is open.
    pub(crate) fn show_downloads(&mut self, cx: &mut Context<Self>) {
        if self.title_panel != Some(TitlePanel::Downloads) {
            self.toggle_title_panel(TitlePanel::Downloads, cx);
        }
    }

    pub(crate) fn toggle_title_panel(&mut self, panel: TitlePanel, cx: &mut Context<Self>) {
        self.title_panel = (self.title_panel != Some(panel)).then_some(panel);
        self.hover.forget_leaving();
        self.title_menu = None;
        self.floating_open = false;
        self.top_open = None;
        if self.confirm.as_deref() == Some(CLEAR_KEY) {
            self.confirm = None;
        }
        cx.notify();
    }

    /// A square title-bar button that lights up red when the mouse is over it.
    #[allow(clippy::too_many_arguments)]
    /// `item` makes it draggable to another place in the bar.
    pub(super) fn title_button(
        &self,
        id: &'static str,
        item: Option<TitleItem>,
        icon: IconName,
        active: bool,
        tooltip: impl Into<SharedString>,
        ui: &Ui,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let p = ui.p;
        let tooltip: SharedString = tooltip.into();
        let mut button = title_square(id, icon, active || ui.hover.is(id), &p)
            .occlude()
            .when(!active, |button| {
                button.safe_tooltip(cx, move |window, cx| {
                    Tooltip::new(tooltip.clone()).build(window, cx)
                })
            })
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| action(this, window, cx)),
            );
        if let Some(item) = item {
            button = self.draggable(button, item, icon, &p, cx);
        }
        let rest = if active {
            Rest::selected(&p)
        } else {
            Rest::on(p.background)
        };
        glow(button, id, GlowKind::Control, rest, ui, cx)
    }

    // ------------------------------------------------------------ Notifications

    fn notifications_button(
        &self,
        on_right: bool,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let unread = notifications::unread(cx);
        let open = self.title_panel == Some(TitlePanel::Notifications);
        let button = self.title_button(
            "notifications-button",
            Some(TitleItem::Notifications),
            IconName::Bell,
            open,
            tr.notifications_tooltip,
            ui,
            cx,
            |this, _, cx| this.show_notifications(cx),
        );
        // A new resolution or rate waiting for "Keep" opens its panel here,
        // over the list, on any page.
        let panel = match self.keep_popover(ui, tr, cx) {
            Some(keep) => Some(keep),
            None => open.then(|| self.notifications_panel(ui, tr, cx)),
        };
        with_popover(
            button,
            (unread > 0).then_some(unread),
            panel,
            on_right,
            &ui.p,
        )
    }

    fn notifications_panel(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let p = ui.p;
        let shown = notifications::shown(cx, ui.m);
        // "Clear all" only with something in the list: read notifications stay
        // in the file (so the same news isn't sent again) but are not shown.
        let any = !shown.is_empty();
        let unread = notifications::unread(cx);
        let pro = settings(cx).mode == afla_core::settings::UiMode::Pro;
        let header = h_flex()
            .px_4()
            .py_3()
            .gap_3()
            .items_center()
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr.notifications_title),
            )
            .when(unread > 0, |header| {
                header.child(small_button(
                    "notifications-read",
                    tr.mark_all_read,
                    Some(IconName::CheckCheck),
                    ButtonKind::Ghost,
                    |_, _, cx| notifications::mark_all_read(cx),
                    ui,
                    cx,
                ))
            });
        let body = if shown.is_empty() {
            empty_state(
                IconName::Bell,
                tr.no_notifications,
                tr.no_notifications_text,
                &p,
            )
        } else {
            let mut rows = v_flex().p_1().gap_0p5();
            for (item, gone) in &shown {
                let (icon, title, text) = notifications::describe(&item.kind, tr, pro);
                let id = item.id;
                let opens_news = matches!(
                    item.kind,
                    afla_core::notifications::NotificationKind::UpdateInstalled { .. }
                );
                let opens_update = matches!(
                    item.kind,
                    afla_core::notifications::NotificationKind::UpdateAvailable { .. }
                );
                let opens_backup = matches!(
                    item.kind,
                    afla_core::notifications::NotificationKind::BackupDue { .. }
                );
                let opens_monitor = matches!(
                    item.kind,
                    afla_core::notifications::NotificationKind::TooHot { .. }
                );
                let opens_programs = notifications::program_notice(&item.kind);
                let key = format!("notification-{id}");
                let row = h_flex()
                    .id(ElementId::Name(key.clone().into()))
                    .px_3()
                    .py_2p5()
                    .gap_3()
                    .items_start()
                    .rounded(px(R_CONTROL))
                    .border_1()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        notifications::mark_read(cx, id);
                        if opens_news {
                            this.open_whats_new();
                            this.title_panel = None;
                        }
                        if opens_update {
                            this.show_update = true;
                            this.title_panel = None;
                        }
                        if opens_backup {
                            this.navigate(Page::Backup, cx);
                        }
                        if opens_monitor {
                            this.navigate(Page::Monitor, cx);
                        }
                        if let Some(only_updates) = opens_programs {
                            this.title_panel = None;
                            this.open_installed_programs(only_updates, cx);
                        }
                        cx.notify();
                    }))
                    .child(icon_badge(icon, p.accent, 32., &p))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(div().text_xs().text_color(p.muted).child(text))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(p.dim)
                                    .child(notifications::ago(item.created_unix, tr)),
                            ),
                    )
                    .when(!item.read, |row| {
                        row.child(
                            div()
                                .mt_1()
                                .flex_shrink_0()
                                .size(size_px(8.))
                                .rounded_full()
                                .bg(p.accent),
                        )
                    });
                rows = rows.child(notifications::leaving_row(
                    glow(row, key, GlowKind::Control, Rest::on(p.surface), ui, cx),
                    *gone,
                ));
            }
            super::scroll_list(
                "notifications-list",
                div().max_h(size_px(380.)).child(rows),
                0.,
                cx,
            )
            .into_any_element()
        };
        let confirming = self.confirm.as_deref() == Some(CLEAR_KEY);
        let footer = any.then(|| {
            h_flex()
                .px_3()
                .py_2()
                .justify_end()
                .border_t_1()
                .border_color(p.border)
                .child(small_button(
                    "notifications-clear",
                    if confirming {
                        tr.confirm_clear
                    } else {
                        tr.clear_all
                    },
                    Some(IconName::Trash),
                    ButtonKind::Danger,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        if this.confirm.as_deref() == Some(CLEAR_KEY) {
                            this.confirm = None;
                            notifications::clear(cx);
                        } else {
                            this.confirm = Some(CLEAR_KEY.into());
                        }
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
        });
        let panel = popover_panel(380., &p)
            .child(header)
            .child(body)
            .when_some(footer, |panel, footer| panel.child(footer));
        crate::motion::pop_in(
            panel,
            "notifications-panel-in",
            -crate::motion::POP_SHIFT,
            ui.m,
        )
    }

    // ------------------------------------------------------------ Downloads

    fn downloads_button(
        &self,
        on_right: bool,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let active = downloads::active_count(cx);
        let open = self.title_panel == Some(TitlePanel::Downloads);
        let button = self.title_button(
            "downloads-button",
            Some(TitleItem::Downloads),
            IconName::Download,
            open,
            tr.downloads_tooltip,
            ui,
            cx,
            |this, _, cx| this.toggle_title_panel(TitlePanel::Downloads, cx),
        );
        let panel = open.then(|| self.downloads_panel(ui, tr, cx));
        let progress = downloads_in_progress(cx);
        // While the ring shows the progress, no number over it (the author, 10/12).
        let button = with_popover(
            button,
            (active > 0 && progress.is_none()).then_some(active),
            panel,
            on_right,
            &ui.p,
        );
        match progress {
            Some(progress) => div()
                .relative()
                .child(button)
                .child(download_meter(
                    "downloads-meter",
                    progress,
                    METER_INSIDE,
                    ui,
                ))
                .into_any_element(),
            None => button,
        }
    }

    fn downloads_panel(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let p = ui.p;
        let list = downloads::downloads(cx).to_vec();
        // The speed of everything downloading now, beside the title.
        let speeds: Vec<f64> = list
            .iter()
            .filter(|download| download.state == DownloadState::Downloading)
            .filter_map(|download| download.speed)
            .collect();
        let speed =
            (!speeds.is_empty()).then(|| afla_core::format::speed(speeds.iter().sum::<f64>()));
        let header = h_flex()
            .px_4()
            .py_3()
            .justify_between()
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(tr.downloads_title),
            )
            .when_some(speed, |header, speed| {
                header.child(
                    h_flex()
                        .gap_1()
                        .text_color(p.muted)
                        .child(Icon::new(IconName::ArrowDown).size(size_px(13.)))
                        .child(speed),
                )
            });
        let body = if list.is_empty() {
            empty_state(
                IconName::Download,
                tr.no_downloads,
                tr.no_downloads_text,
                &p,
            )
        } else {
            let mut rows = v_flex().p_2().gap_1();
            for download in list {
                let color = match download.state {
                    DownloadState::Done => p.green_text,
                    DownloadState::Failed => p.danger_text,
                    _ => p.muted,
                };
                let state = download.detail(tr);
                let percent = download.progress.clamp(0., 1.) * 100.;
                rows = rows.child(
                    v_flex()
                        .px_2()
                        .py_2()
                        .gap_1p5()
                        .child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .child(icon_badge(IconName::Package, p.accent, 30., &p))
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_sm()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .child(download.name.clone()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(color)
                                                .child(format!("{} · {state}", download.source)),
                                        ),
                                )
                                .when(download.state == DownloadState::Downloading, |row| {
                                    row.child(
                                        div()
                                            .font_family(MONO)
                                            .text_xs()
                                            .text_color(p.muted)
                                            .child(format!("{percent:.0}%")),
                                    )
                                }),
                        )
                        .when(download.state == DownloadState::Downloading, |row| {
                            row.child(usage_bar(percent, p.accent, 4., &p))
                        }),
                );
            }
            rows.into_any_element()
        };
        let open_page = div()
            .p_3()
            .border_t_1()
            .border_color(p.border)
            .child(button(
                "downloads-open-page",
                crate::i18n::downloads::OPEN_PAGE[crate::i18n::at(cx)],
                Some(IconName::ListOrdered),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| this.show_page(Page::Downloads, cx)),
                ui,
                cx,
            ));
        let panel = popover_panel(360., &p)
            .child(header)
            .child(body)
            .child(open_page);
        crate::motion::pop_in(panel, "downloads-panel-in", -crate::motion::POP_SHIFT, ui.m)
    }

    /// Whether the notifications bell is in the title bar: not when hidden in
    /// the settings, nor on the home page while its widget shows the list.
    fn bell_shown(&self, s: Settings) -> bool {
        s.title_bar.is_visible(TitleItem::Notifications)
            && !self.shown_on_home(TitleItem::Notifications, s)
    }

    /// The panel of a new resolution or rate waiting for "Keep", if any.
    fn keep_popover(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Option<AnyElement> {
        let keep = self.hardware_keep_panel(ui, tr, cx)?;
        Some(popover_panel(380., &ui.p).child(keep).into_any_element())
    }

    // ------------------------------------------------------------ Profile

    fn profile_button(
        &self,
        on_right: bool,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let key = "profile-button";
        let s = settings(cx);
        // Without the bell, the panel of a change waiting for "Keep" opens here.
        let keep = if self.bell_shown(s) {
            None
        } else {
            self.keep_popover(ui, tr, cx)
        };
        // A hidden button's panel (notifications, downloads) opens under the profile,
        // where its row is.
        let panel = match self.title_panel {
            _ if keep.is_some() => keep,
            Some(TitlePanel::Profile) => Some(self.profile_panel(ui, tr, s, cx)),
            Some(TitlePanel::Notifications)
                if !s.title_bar.is_visible(TitleItem::Notifications) =>
            {
                Some(self.notifications_panel(ui, tr, cx))
            }
            Some(TitlePanel::Downloads)
                if !s.title_bar.is_visible(TitleItem::Downloads)
                    || self.shown_on_home(TitleItem::Downloads, s) =>
            {
                Some(self.downloads_panel(ui, tr, cx))
            }
            _ => None,
        };
        let open = panel.is_some();
        let profile = profile::profile(cx);
        let look = AvatarLook::of(&profile.avatar);
        let tooltip: SharedString = profile
            .display_name()
            .map(|name| SharedString::from(name.to_string()))
            .unwrap_or_else(|| tr.profile_tooltip.into());
        let button = div()
            .id(key)
            .size(size_px(30.))
            .flex()
            .items_center()
            .justify_center()
            // The hover follows the picture's shape: round or a rounded square.
            .rounded(profile::avatar_radius(profile.shape, 30.))
            .border_1()
            .cursor_pointer()
            .occlude()
            .when(!open, |button| {
                button.safe_tooltip(cx, move |window, cx| {
                    Tooltip::new(tooltip.clone()).build(window, cx)
                })
            })
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.toggle_title_panel(TitlePanel::Profile, cx)
            }))
            .child(profile::avatar(&look, profile.shape, 22., &p));
        let button = self.draggable(button, TitleItem::Profile, IconName::CircleUser, &p, cx);
        let rest = if open {
            Rest::selected(&p)
        } else {
            Rest::on(p.background)
        };
        let button = glow(button, key, GlowKind::Control, rest, ui, cx);
        // With the downloads button hidden, the profile shows the downloads in
        // progress: a falling arrow and the ring around it.
        let progress = (!s.title_bar.is_visible(TitleItem::Downloads))
            .then(|| downloads_in_progress(cx))
            .flatten();
        let button = with_popover(button, None, panel, on_right, &p);
        match progress {
            Some(progress) => div()
                .relative()
                .child(button)
                .child(download_arrow(ui))
                .child(download_meter(
                    "profile-download-meter",
                    progress,
                    METER_AROUND,
                    ui,
                ))
                .into_any_element(),
            None => button,
        }
    }

    /// The profile's menu, in the style of the title bar's right-click menu:
    /// who is signed in on this PC, then edit profile, Backup, the title bar's
    /// hidden buttons, the text size and Settings.
    fn profile_panel(
        &self,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let profile = profile::profile(cx);
        let look = AvatarLook::of(&profile.avatar);
        let named = profile.display_name().is_some();
        let header = h_flex()
            .px_3()
            .pt_3()
            .pb_2p5()
            .gap_3()
            .items_center()
            .child(profile::avatar(&look, profile.shape, 40., &p))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .when(!named, |name| name.text_color(p.muted))
                            .child(
                                profile
                                    .display_name()
                                    .unwrap_or(tr.profile_no_name)
                                    .to_string(),
                            ),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            .text_xs()
                            .text_color(p.dim)
                            .child(Icon::new(IconName::Lock).size(size_px(11.)))
                            .child(tr.profile_local),
                    ),
            );
        let edit = self.menu_row(
            "profile-menu-edit",
            IconName::UserPen,
            if named {
                tr.edit_profile
            } else {
                tr.create_profile
            }
            .into(),
            None,
            ui,
            cx,
            |this, window, cx| this.open_profile_editor(window, cx),
        );
        let backup = self.menu_row(
            "profile-menu-backup",
            IconName::DatabaseBackup,
            tr.backup_menu.into(),
            None,
            ui,
            cx,
            |this, _, cx| this.navigate(Page::Backup, cx),
        );
        // Buttons hidden from the title bar are still one click away here.
        // The update notice only while there is an update.
        let has_update = crate::updates::offered(cx).is_some();
        let hidden: Vec<AnyElement> = [
            TitleItem::Menu,
            TitleItem::Back,
            TitleItem::Forward,
            TitleItem::Version,
            TitleItem::Search,
            TitleItem::Notifications,
        ]
        .into_iter()
        .filter(|item| !s.title_bar.is_visible(*item))
        .filter(|item| *item != TitleItem::Version || has_update)
        .map(|item| {
            let (icon, label) = item_look(item, tr);
            let key = match item {
                TitleItem::Menu => "profile-menu-floating",
                TitleItem::Back => "profile-menu-back",
                TitleItem::Forward => "profile-menu-forward",
                TitleItem::Version => "profile-menu-version",
                TitleItem::Search => "profile-menu-search",
                _ => "profile-menu-notifications",
            };
            self.menu_row(
                key,
                icon,
                label.into(),
                None,
                ui,
                cx,
                move |this, window, cx| match item {
                    TitleItem::Menu => {
                        this.title_panel = None;
                        this.toggle_menu(cx);
                    }
                    TitleItem::Back => {
                        this.title_panel = None;
                        this.go_back(cx);
                    }
                    TitleItem::Forward => {
                        this.title_panel = None;
                        this.go_forward(cx);
                    }
                    TitleItem::Version => {
                        this.title_panel = None;
                        this.show_update = true;
                    }
                    TitleItem::Search => {
                        this.title_panel = None;
                        this.toggle_search(false, window, cx);
                    }
                    _ => {
                        this.title_panel = None;
                        this.show_notifications(cx);
                    }
                },
            )
        })
        .collect();
        // Theme and Base/Pro one click away, as in Settings › Appearance (the
        // user's choice, 28/11/2026): both change how the app looks to them.
        let quick_row = |icon: IconName, label: &'static str, control: Div| {
            h_flex()
                .px_3()
                .py_1()
                .gap_3()
                .justify_between()
                .items_center()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .text_sm()
                        .child(Icon::new(icon).size(size_px(16.)).text_color(p.muted))
                        .child(label),
                )
                .child(control)
        };
        let theme = quick_row(
            IconName::Palette,
            tr.theme,
            crate::widgets::segmented(
                "profile-theme",
                vec![
                    (ThemeChoice::Dark, tr.theme_dark.into()),
                    (ThemeChoice::Oled, "OLED".into()),
                    (ThemeChoice::Light, tr.theme_light.into()),
                ],
                s.theme,
                ui,
                cx,
                |theme, cx| settings_store::update(cx, |s| s.theme = theme),
            ),
        );
        let mode = quick_row(
            IconName::SlidersHorizontal,
            tr.mode,
            crate::widgets::segmented(
                "profile-mode",
                vec![(UiMode::Base, "Base".into()), (UiMode::Pro, "Pro".into())],
                s.mode,
                ui,
                cx,
                |mode, cx| settings_store::update(cx, |s| s.mode = mode),
            ),
        );
        // The text size, also changed with Ctrl and + / - (and Ctrl+0).
        let percent = s.text_scale;
        let text_zoom = crate::zoom_bar::text_size("menu-text-size", tr);
        let reset = (percent != afla_core::settings::TEXT_SCALE_DEFAULT).then(
            || -> crate::widgets::ClickHandler {
                Box::new(|_, _, cx| {
                    settings_store::update(cx, |s| {
                        s.text_scale = afla_core::settings::TEXT_SCALE_DEFAULT
                    })
                })
            },
        );
        let zoom = v_flex()
            .px_3()
            .pt_2()
            .pb_3()
            .gap_2()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .gap_3()
                    .child(
                        h_flex()
                            .gap_3()
                            .items_center()
                            .text_sm()
                            .child(
                                Icon::new(IconName::ZoomIn)
                                    .size(size_px(16.))
                                    .text_color(p.muted),
                            )
                            .child(tr.text_size),
                    )
                    .child(
                        h_flex()
                            .gap_1()
                            .items_center()
                            // The number can be typed, or stepped (zoom_bar.rs).
                            .child(crate::zoom_bar::field(
                                text_zoom,
                                &self.menu_text_size_field,
                                ui,
                                tr,
                                cx,
                            ))
                            // Back to 100%: dim and still when already there.
                            .child(crate::widgets::icon_button(
                                "profile-zoom-reset",
                                IconName::RotateCcw,
                                tr.text_size_reset,
                                28.,
                                p.surface,
                                reset,
                                ui,
                                cx,
                            )),
                    ),
            )
            .child(crate::zoom_bar::bar(
                text_zoom,
                &self.zoom_slider,
                &self.menu_text_size_field,
                percent,
                None,
                ui,
                tr,
                cx,
            ));
        // The Downloads page: it has no entry in the menu.
        let downloads = self.menu_row(
            "profile-menu-downloads",
            IconName::Download,
            tr.downloads_tooltip.into(),
            None,
            ui,
            cx,
            |this, _, cx| this.navigate(Page::Downloads, cx),
        );
        // Only without its button in the bar.
        let settings_row = (!s.title_bar.is_visible(TitleItem::Settings)).then(|| {
            self.menu_row(
                "profile-menu-settings",
                IconName::Settings,
                tr.settings_tooltip.into(),
                None,
                ui,
                cx,
                |this, _, cx| this.navigate(Page::Settings, cx),
            )
        });
        // Wide enough for the three theme names next to "Theme".
        let panel = popover_panel(330., &p)
            .child(header)
            .child(
                v_flex()
                    .p_1()
                    .gap_0p5()
                    .border_t_1()
                    .border_color(p.border)
                    .child(edit)
                    .child(backup)
                    .child(downloads)
                    .children(hidden),
            )
            .child(
                v_flex()
                    .pt_2()
                    .gap_1()
                    .border_t_1()
                    .border_color(p.border)
                    .child(theme)
                    .child(mode)
                    .child(zoom),
            )
            .children(settings_row.map(|row| {
                v_flex()
                    .p_1()
                    .border_t_1()
                    .border_color(p.border)
                    .child(row)
            }));
        crate::motion::pop_in(panel, "profile-panel-in", -crate::motion::POP_SHIFT, ui.m)
    }

    /// One row of a small menu (right click on the bar, profile): icon and name,
    /// red glow under the mouse. `icon_color` overrides the grey icon.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn menu_row(
        &self,
        key: &'static str,
        icon: IconName,
        label: SharedString,
        icon_color: Option<Hsla>,
        ui: &Ui,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let p = ui.p;
        let element = h_flex()
            .id(key)
            .h(size_px(36.))
            .px_3()
            .gap_3()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .cursor_pointer()
            .text_sm()
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                action(this, window, cx);
                cx.notify();
            }))
            .child(Icon::new(icon).size(size_px(16.)).text_color(
                icon_color.unwrap_or(if ui.hover.is(key) { p.accent } else { p.muted }),
            ))
            .child(label);
        glow(element, key, GlowKind::Control, Rest::on(p.surface), ui, cx)
    }

    /// Opens the profile editor with the saved name and picture.
    pub(crate) fn open_profile_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let profile = profile::profile(cx);
        let placeholder = crate::i18n::tr(cx).profile_name_placeholder;
        let look = AvatarLook::of(&profile.avatar);
        // The saved picture shows as it is: the cutter and its zoom bar only
        // come with a picture chosen now (the user's choice, 28/11/2026).
        self.profile_crop = None;
        self.profile_draft = Some(look);
        self.profile_shape = profile.shape;
        self.profile_error = None;
        self.title_panel = None;
        // Not focused: "User" shows in grey until the field is clicked.
        self.name_rejects.set(None);
        window.focus(&self.focus, cx);
        self.profile_name.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            input.set_value(profile.name.clone(), window, cx);
        });
        cx.notify();
    }

    pub(super) fn close_profile_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.profile_draft = None;
        self.profile_error = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    pub(super) fn save_profile(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(look) = self.profile_draft.clone() else {
            return;
        };
        let name = self.profile_name.read(cx).value().to_string();
        let crop = self
            .profile_crop
            .filter(|draft| draft.changed)
            .map(|draft| draft.crop);
        // The result also goes to the notifications (the editor closes on success).
        match profile::save(cx, &name, &look, self.profile_shape, crop) {
            Ok(()) => {
                notifications::report_profile(cx, None);
                self.close_profile_editor(window, cx);
            }
            Err(error) => {
                let problem = match error {
                    ProfileError::TooBig => ProfileProblem::TooBig,
                    ProfileError::NotAPicture => ProfileProblem::NotAPicture,
                    ProfileError::NotSaved => ProfileProblem::NotSaved,
                };
                notifications::report_profile(cx, Some(problem));
                self.profile_error = Some(error);
                cx.notify();
            }
        }
    }

    /// Asks for a picture; once chosen and checked, the editor shows it.
    fn choose_profile_picture(&mut self, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(crate::i18n::tr(cx).choose_image.into()),
        });
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.use_profile_picture(path, cx));
        })
        .detach();
    }

    /// A picture chosen or dragged in: once checked, the editor shows it.
    fn use_profile_picture(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        match profile::check_picture(&path) {
            Ok(()) => {
                let look = AvatarLook::Image(path);
                self.profile_crop = match &look {
                    AvatarLook::Image(path) => profile::CropDraft::of(path, true),
                    AvatarLook::Icon(_) => None,
                };
                self.crop_zoom_reset = true;
                self.profile_draft = Some(look);
                self.profile_error = None;
            }
            Err(error) => self.profile_error = Some(error),
        }
        cx.notify();
    }

    /// Files dragged in from File Explorer have reached the window: notes the
    /// picture among them, if any, for the drop layer. During the first-run
    /// setup only at the profile's step.
    ///
    /// The drag stops being GPUI's at once. While one of its drags is active,
    /// GPUI draws the whole window again on every move, with no cache: about
    /// 45 ms a frame here, and Windows moves the dragged image only between
    /// frames, so it stuttered (screen test of 21/12/2026). The drop then
    /// comes as a plain mouse up, which `picture_drop_listener` takes.
    pub(super) fn note_picture_drag(
        &mut self,
        picture: Option<std::path::PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_active_drag(window);
        let picture = picture.filter(|_| {
            !self.legal_pending
                && matches!(
                    self.welcome,
                    None | Some(super::welcome::WelcomeStep::Profile)
                )
        });
        if self.picture_drop != picture {
            self.picture_drop = picture;
            cx.notify();
        }
    }

    /// Takes the picture dropped anywhere on the window and opens the profile
    /// editor with it, as "Choose a picture" does (PRD §6.12 bis). Always
    /// there: until 23/12/2026 the veil took the drop, and a quick one came
    /// before the veil was drawn and was lost.
    pub(super) fn picture_drop_listener(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let app = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    let dropped = app.update(cx, |this, cx| {
                        let Some(path) = this.picture_drop.take() else {
                            return false;
                        };
                        if this.profile_draft.is_none() {
                            this.open_profile_editor(window, cx);
                        }
                        this.use_profile_picture(path, cx);
                        true
                    });
                    if dropped.unwrap_or(false) {
                        cx.stop_propagation();
                    }
                });
                window.on_mouse_event(move |event: &FileDropEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && matches!(event, FileDropEvent::Exited) {
                        let _ = this.update(cx, |this, cx| {
                            this.picture_drop = None;
                            cx.notify();
                        });
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    /// While a picture is dragged over the window from File Explorer: a veil
    /// over the whole app that says where it goes.
    pub(super) fn picture_drop_layer(
        &mut self,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        self.picture_drop.as_ref()?;
        let p = ui.p;
        let m = crate::motion::Motion::of(cx);
        let card = v_flex()
            .items_center()
            .gap_3()
            .px_10()
            .py_8()
            .max_w(size_px(460.))
            .rounded(px(R_PANEL))
            .border_2()
            .border_dashed()
            .border_color(p.accent)
            .bg(p.raised)
            .shadow(p.glow(1.))
            .child(
                Icon::new(IconName::ImagePlus)
                    .size(size_px(40.))
                    .text_color(p.accent),
            )
            .child(
                div()
                    .text_size(text_px(18.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_center()
                    .child(tr.profile_drop_title),
            )
            // In the first-run setup the profile's step is already open.
            .when(self.welcome.is_none(), |card| {
                card.child(
                    div()
                        .text_color(p.muted)
                        .text_center()
                        .child(tr.profile_drop_hint),
                )
            });
        let layer = div()
            .id("picture-drop")
            .absolute()
            .inset_0()
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .bg(p.background.opacity(0.85))
            // A click: the drag ended without a word from Windows.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _, cx| {
                    this.picture_drop = None;
                    cx.notify();
                }),
            )
            .child(card);
        // A fade only: it follows the pointer's arrival, nothing should move.
        Some(if m.off() {
            layer.into_any_element()
        } else {
            layer
                .with_animation(
                    "picture-drop-in",
                    Animation::new(m.ms(crate::motion::MODAL_FADE_MS / 2.))
                        .with_easing(crate::motion::ease),
                    |layer, t| layer.opacity(t),
                )
                .into_any_element()
        })
    }

    /// Name, picture (one of the icons or an image) and the error, if any: the
    /// body of the profile editor and of the first-run setup's profile step.
    pub(super) fn profile_fields(
        &self,
        look: &AvatarLook,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = ui.p;
        let error = self.profile_error.map(|error| match error {
            ProfileError::TooBig => tr.image_too_big,
            ProfileError::NotAPicture => tr.image_not_supported,
            ProfileError::NotSaved => tr.profile_save_failed,
        });
        // While typing, how many characters the name may still take, inside
        // the field on the right. At the limit it turns red; typing past it
        // shakes it and the field flashes red (the user's request, 28/11/2026).
        let left = afla_core::profile::NAME_MAX_CHARS
            .saturating_sub(self.profile_name.read(cx).value().chars().count());
        let full = left == 0;
        // The red flash is a warning, not a movement: it shows even with the
        // animations off (as they are when Windows turns its own off), then
        // without fading. The shake is movement: only with the animations on.
        let (rejects, flash_on) = match self.name_rejects.get() {
            Some((count, at)) => (count as usize, at.elapsed() < NAME_FLASH),
            None => (0, false),
        };
        let shaking = rejects > 0 && !ui.m.off();
        let counter = self.name_focused.then(|| {
            let counter = div()
                .flex_shrink_0()
                .ml_2()
                .font_family(MONO)
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(if full { p.danger_text } else { p.dim })
                .child(left.to_string());
            // The counter shakes once (300 ms; it was 420) only with All
            // animations: with Minimal nothing moves, the red glow says it.
            if shaking && ui.m.full() {
                counter
                    .relative()
                    .with_animation(
                        ("name-reject", rejects),
                        Animation::new(ui.m.ms(300.)),
                        |counter, t| {
                            let shake = (t * std::f32::consts::PI * 6.).sin() * 4. * (1. - t);
                            counter.left(px(shake))
                        },
                    )
                    .into_any_element()
            } else {
                counter.into_any_element()
            }
        });
        let name_field = h_flex()
            .h(size_px(38.))
            .px_3()
            .items_center()
            .rounded(px(R_CONTROL))
            .bg(p.background)
            .border_1()
            .border_color(if full && self.name_focused {
                p.accent
            } else {
                p.border_strong
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Input::new(&self.profile_name).appearance(false)),
            )
            .children(counter);
        let name_field = if shaking {
            name_field
                .with_animation(
                    ("name-reject-glow", rejects),
                    Animation::new(NAME_FLASH),
                    move |field, t| field.shadow(reject_glow(&p, 1. - t)),
                )
                .into_any_element()
        } else if flash_on {
            name_field.shadow(reject_glow(&p, 1.)).into_any_element()
        } else {
            name_field.into_any_element()
        };
        // A picture chosen now is shown in its cutter (drag to move, wheel or
        // bar to zoom, with the outline it will have); the saved picture or an
        // icon simply as it will look.
        let cutter = match (look, self.profile_crop) {
            (AvatarLook::Image(path), Some(draft)) => {
                Some(self.picture_cutter(path, draft, ui, cx))
            }
            _ => None,
        };
        let cutting = cutter.is_some();
        let picture = cutter
            .unwrap_or_else(|| profile::avatar(look, self.profile_shape, PROFILE_PICTURE, &p));
        // The cutter is drawn in window pixels, the avatar grows with the text.
        let picture_width: Length = if cutting {
            px(PROFILE_PICTURE).into()
        } else {
            size_px(PROFILE_PICTURE).into()
        };
        let choose = self.picture_button(
            "profile-picture",
            IconName::ImagePlus,
            tr.choose_image,
            picture_width,
            ui,
            cx,
            |this, cx| this.choose_profile_picture(cx),
        );
        // Back to the app's own picture (the user's request, 28/11/2026). Only
        // the draft changes: the file goes when saving, Cancel keeps it.
        let remove = matches!(look, AvatarLook::Image(_)).then(|| {
            self.picture_button(
                "profile-picture-remove",
                IconName::Trash,
                tr.remove_image,
                picture_width,
                ui,
                cx,
                |this, _| {
                    this.profile_draft =
                        Some(AvatarLook::of(&afla_core::profile::Avatar::default()));
                    this.profile_crop = None;
                    this.profile_error = None;
                },
            )
        });
        let zoom = cutting.then(|| self.picture_zoom(ui, tr, cx));
        // The user's layout (27/11/2026): the picture with its buttons under it;
        // to its right the two shapes, square above circle, then the name with
        // the privacy note under it, both centered on the picture's height. A
        // new picture's zoom bar sits between the picture and its buttons
        // (28/11/2026).
        v_flex()
            .gap_5()
            .child(
                h_flex()
                    .gap_5()
                    .items_start()
                    .child(
                        v_flex()
                            .gap_3()
                            .child(picture)
                            .children(zoom)
                            .child(choose)
                            .children(remove),
                    )
                    .child(
                        div()
                            .h(picture_width)
                            .flex()
                            .items_center()
                            .child(self.shape_choice(ui, tr, cx)),
                    )
                    .child(
                        // As wide as it may be, narrower only when the window is.
                        v_flex()
                            .h(picture_width)
                            .w(size_px(320.))
                            .min_w_0()
                            .justify_center()
                            .gap_1p5()
                            .child(field_label(tr.profile_name))
                            .child(name_field)
                            .child(
                                div()
                                    .mt_1()
                                    .text_xs()
                                    .text_color(p.dim)
                                    .child(tr.profile_privacy),
                            ),
                    ),
            )
            .when(cutting, |fields| {
                fields.child(
                    div()
                        .text_xs()
                        .text_color(p.dim)
                        .child(tr.profile_crop_hint),
                )
            })
            .when_some(error, |fields, error| {
                fields.child(div().text_sm().text_color(p.danger_text).child(error))
            })
    }

    /// A button under the profile picture, as wide as it (the button look of
    /// DESIGN.md 8.1, secondary).
    #[allow(clippy::too_many_arguments)]
    fn picture_button(
        &self,
        key: &'static str,
        icon: IconName,
        label: &'static str,
        width: Length,
        ui: &Ui,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> AnyElement {
        let p = ui.p;
        let button = h_flex()
            .id(key)
            .w(width)
            .h(size_px(34.))
            .px_2()
            .gap_2()
            .items_center()
            .justify_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                action(this, cx);
                cx.notify();
            }))
            .child(Icon::new(icon).size(size_px(15.)).text_color(p.text))
            .child(div().truncate().child(label));
        glow(
            button,
            key,
            GlowKind::Control,
            Rest {
                bg: p.raised,
                border: p.border_strong,
                shadow: Vec::new(),
            },
            ui,
            cx,
        )
    }

    /// The zoom of a picture being cut, as wide as the cutter: − bar + (the
    /// glass for its knob), then the number, centered under it (zoom_bar.rs).
    fn picture_zoom(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> AnyElement {
        let zoom = crate::zoom_bar::picture(tr);
        let value = (zoom.get)(self, cx);
        v_flex()
            .w(px(PROFILE_PICTURE))
            .gap_2()
            .items_center()
            .child(crate::zoom_bar::bar(
                zoom,
                &self.crop_zoom,
                &self.picture_zoom_field,
                value,
                Some(px(PROFILE_PICTURE)),
                ui,
                tr,
                cx,
            ))
            .child(crate::zoom_bar::field(
                zoom,
                &self.picture_zoom_field,
                ui,
                tr,
                cx,
            ))
            .into_any_element()
    }

    /// Zooms the picture being cut to `percent` more (0-200).
    pub(crate) fn set_crop_zoom(&mut self, percent: f32) {
        if let Some(draft) = &mut self.profile_crop {
            draft.crop.zoom = crate::zoom_bar::crop_zoom_of(percent);
            draft.crop = draft.crop.clamped(draft.width, draft.height);
            draft.changed = true;
        }
    }

    /// The picture cutter: the picture under a dark frame with a hole of the
    /// avatar's shape, outlined in red. Drag to move it, the wheel to zoom.
    fn picture_cutter(
        &self,
        path: &std::path::Path,
        draft: profile::CropDraft,
        ui: &Ui,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        const VIEW: f32 = PROFILE_PICTURE;
        let p = ui.p;
        let rounded = self.profile_shape == afla_core::profile::AvatarShape::Rounded;
        let side = draft.crop.side(draft.width, draft.height);
        let scale = VIEW / side;
        let left = (draft.crop.center_x - side / 2.) * scale;
        let top = (draft.crop.center_y - side / 2.) * scale;
        let radius = if rounded {
            profile::rounded_radius(VIEW)
        } else {
            VIEW / 2.
        };
        let dragging = draft.drag.is_some();
        div()
            .id("profile-cutter")
            .relative()
            .flex_shrink_0()
            .size(px(VIEW))
            .overflow_hidden()
            .bg(p.background)
            .cursor(if dragging {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::OpenHand
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    if let Some(draft) = &mut this.profile_crop {
                        draft.drag = Some((event.position, draft.crop));
                        cx.notify();
                    }
                }),
            )
            .on_scroll(cx.listener(|this, event: &ScrollEvent, window, cx| {
                let Some(draft) = &mut this.profile_crop else {
                    return;
                };
                let delta = f32::from(event.delta.pixel_delta(px(16.)).y);
                draft.crop.zoom *= (1. + delta / 400.).clamp(0.8, 1.25);
                draft.crop = draft.crop.clamped(draft.width, draft.height);
                draft.changed = true;
                let percent = (draft.crop.zoom - 1.) * 100.;
                this.crop_zoom
                    .update(cx, |slider, cx| slider.set_value(percent, window, cx));
                // The wheel zooms the picture only: the editor, which scrolls
                // when it doesn't fit the window, stays where it is.
                cx.stop_propagation();
                cx.notify();
            }))
            .child(
                img(path.to_path_buf())
                    .absolute()
                    .left(px(-left))
                    .top(px(-top))
                    .w(px(draft.width as f32 * scale))
                    .h(px(draft.height as f32 * scale)),
            )
            .child(
                svg()
                    .path(crate::assets::crop_mask_path(rounded, VIEW as u32))
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(VIEW))
                    .text_color(p.background.opacity(0.72)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size(px(VIEW))
                    .rounded(px(radius))
                    .border_2()
                    .border_color(p.accent),
            )
            .when(dragging, |view| view.child(self.cutter_tracker(scale, cx)))
            .into_any_element()
    }

    /// While the picture is dragged, follows the mouse over the whole window.
    fn cutter_tracker(&self, scale: f32, cx: &mut Context<Self>) -> AnyElement {
        let this = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let on_move = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let _ = on_move.update(cx, |app, cx| {
                        let Some(draft) = &mut app.profile_crop else {
                            return;
                        };
                        let Some((start, from)) = draft.drag else {
                            return;
                        };
                        let moved = event.position - start;
                        let mut crop = from;
                        crop.center_x -= f32::from(moved.x) / scale;
                        crop.center_y -= f32::from(moved.y) / scale;
                        draft.crop = crop.clamped(draft.width, draft.height);
                        draft.changed = true;
                        cx.notify();
                    });
                });
                let on_up = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let _ = on_up.update(cx, |app, cx| {
                        if let Some(draft) = &mut app.profile_crop {
                            draft.drag = None;
                            cx.notify();
                        }
                    });
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .into_any_element()
    }

    /// The two shapes themselves, a square with rounded corners and a circle,
    /// each in a tile like the picture choices (name in the tooltip): the chosen
    /// one red, the other grey.
    fn shape_choice(&self, ui: &Ui, tr: &'static Tr, cx: &mut Context<Self>) -> Div {
        use afla_core::profile::AvatarShape;
        const MARK: f32 = 26.;
        let p = ui.p;
        // One above the other: square, then circle.
        let mut row = v_flex().gap_2();
        for (shape, label) in [
            (AvatarShape::Rounded, tr.shape_rounded),
            (AvatarShape::Circle, tr.shape_circle),
        ] {
            let chosen = self.profile_shape == shape;
            let key = match shape {
                AvatarShape::Circle => "profile-shape-circle",
                AvatarShape::Rounded => "profile-shape-rounded",
            };
            let outline = div()
                .size(size_px(MARK))
                .border_2()
                .border_color(if chosen || ui.hover.is(key) {
                    p.accent
                } else {
                    p.dim
                })
                .rounded(match shape {
                    AvatarShape::Circle => size_px(MARK / 2.),
                    AvatarShape::Rounded => size_px(profile::rounded_radius(MARK)),
                });
            let option = div()
                .id(key)
                .size(size_px(46.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(R_CONTROL))
                .border_1()
                .cursor_pointer()
                .safe_tooltip(cx, move |window, cx| Tooltip::new(label).build(window, cx))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.profile_shape = shape;
                    cx.notify();
                }))
                .child(outline);
            let rest = if chosen {
                Rest {
                    bg: p.selected,
                    border: p.accent,
                    shadow: p.selected_shadow(),
                }
            } else {
                Rest::on(p.surface)
            };
            row = row.child(glow(option, key, GlowKind::Control, rest, ui, cx));
        }
        row
    }

    /// The profile editor: name, picture (an icon or an image), save.
    pub(super) fn profile_editor(
        &self,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let Some(look) = self.profile_draft.clone() else {
            return div().into_any_element();
        };
        let panel = card(&p)
            .id("profile-editor")
            .w(size_px(560.))
            .max_w(relative(0.92))
            .occlude()
            .gap_5()
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(icon_badge(IconName::UserRound, p.accent, 40., &p))
                    .child(section_title(tr.profile_title).flex_1())
                    .child(self.title_button(
                        "profile-editor-close",
                        None,
                        IconName::X,
                        false,
                        tr.close,
                        ui,
                        cx,
                        |this, window, cx| this.close_profile_editor(window, cx),
                    )),
            )
            .child(self.profile_fields(&look, ui, tr, cx))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .justify_end()
                    .child(button(
                        "profile-cancel",
                        tr.cancel,
                        None,
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.close_profile_editor(window, cx)
                        }),
                        ui,
                        cx,
                    ))
                    .child(button(
                        "profile-save",
                        tr.save,
                        Some(IconName::Check),
                        ButtonKind::Primary,
                        cx.listener(|this, _: &ClickEvent, window, cx| {
                            this.save_profile(window, cx)
                        }),
                        ui,
                        cx,
                    )),
            );
        modal(
            "profile-editor-backdrop",
            panel,
            cx.listener(|this, _: &ClickEvent, window, cx| this.close_profile_editor(window, cx)),
        )
    }

    // ------------------------------------------------------------ Right-click menu

    /// The small menu that a right click on the title bar opens, at the mouse.
    pub(super) fn title_context_menu(
        &self,
        position: Point<Pixels>,
        window: &Window,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let customize = self.menu_row(
            "title-menu-customize",
            IconName::SlidersHorizontal,
            tr.customize_title_bar.into(),
            None,
            ui,
            cx,
            |this, _, _| {
                this.title_menu = None;
                this.customizing_title = true;
            },
        );
        let reset = self.menu_row(
            "title-menu-reset",
            IconName::RotateCcw,
            tr.reset_title_bar.into(),
            None,
            ui,
            cx,
            |this, _, cx| {
                this.title_menu = None;
                settings_store::update(cx, |s| s.title_bar = TitleBarLayout::default());
            },
        );
        let close = |this: &mut Self| this.title_menu = None;
        context_menu(
            position,
            290.,
            None,
            vec![customize, reset],
            close,
            window,
            &ui.p,
            cx,
        )
    }

    // ------------------------------------------------------------ Customizer

    /// Show, hide and reorder the title bar's buttons, live.
    pub(super) fn title_customizer(
        &self,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let layout = s.title_bar;
        let listed = layout.listed(p.party);
        let count = listed.len();
        let mut list = v_flex()
            .rounded(px(R_PANEL))
            .border_1()
            .border_color(p.border)
            .overflow_hidden();
        for (index, slot) in listed.iter().enumerate() {
            let item = slot.item;
            let (icon, name) = item_look(item, tr);
            let is_search = item == TitleItem::Search;
            let is_space = item.is_space();
            let key: SharedString = format!("title-row-{}", item.name()).into();
            let row_bg = if is_search { p.raised } else { p.surface };
            // Each row can be dragged onto another one; the grip shows it.
            let mut row = h_flex()
                .id(ElementId::Name(key.clone()))
                .h(size_px(48.))
                .pl_2()
                .pr_4()
                .gap_3()
                .items_center()
                .bg(row_bg)
                .cursor_grab()
                .when(index > 0, |row| row.border_t_1().border_color(p.border))
                .on_drag(DraggedTitleItem { item, icon, p }, |dragged, _, _, cx| {
                    cx.new(|_| dragged.clone())
                })
                .drag_over::<DraggedTitleItem>(move |style, _, _, _| {
                    style.bg(row_bg.blend(p.accent_wash(0.14)))
                })
                .on_drop(cx.listener(move |_, dragged: &DraggedTitleItem, _, cx| {
                    settings_store::update(cx, |s| {
                        s.title_bar.move_to(dragged.item, item);
                    });
                }))
                .safe_tooltip(cx, move |window, cx| {
                    Tooltip::new(tr.drag_to_move).build(window, cx)
                })
                .child(
                    Icon::new(IconName::GripVertical)
                        .size(size_px(16.))
                        .text_color(p.dim),
                )
                .child(
                    Icon::new(icon)
                        .size(size_px(18.))
                        .text_color(if slot.visible { p.accent } else { p.dim }),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .when(!slot.visible, |name| name.text_color(p.muted))
                        .child(name),
                )
                .when(!item.can_hide(), |row| {
                    row.child(badge(tr.always_visible, Tone::Neutral, &p))
                })
                .child(self.arrow_button(item, -1, index > 0, row_bg, ui, tr, cx))
                .child(self.arrow_button(item, 1, index + 1 < count, row_bg, ui, tr, cx));
            row = if is_space {
                row.child(icon_button(
                    format!("title-remove-{}", item.name()),
                    IconName::X,
                    tr.remove_space,
                    28.,
                    row_bg,
                    Some(Box::new(move |_, _, cx| {
                        settings_store::update(cx, |s| s.title_bar.set_visible(item, false))
                    })),
                    ui,
                    cx,
                ))
                .child(div().w(size_px(4.)))
            } else if item.can_hide() {
                let visible = slot.visible;
                row.child(switch(
                    format!("title-show-{}", item.name()),
                    visible,
                    move |_, _, cx| {
                        settings_store::update(cx, |s| s.title_bar.set_visible(item, !visible))
                    },
                    ui,
                    cx,
                ))
            } else {
                // Keeps the arrows lined up with the rows that have a switch.
                row.child(div().w(size_px(40.)))
            };
            list = list.child(row);
        }
        let can_add_space = layout
            .slots()
            .iter()
            .any(|slot| slot.item.is_space() && !slot.visible);
        let panel = card(&p)
            .id("title-customizer")
            .w(size_px(600.))
            .max_w(relative(0.92))
            .max_h(relative(0.9))
            .occlude()
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(icon_badge(IconName::PanelTop, p.accent, 40., &p))
                    .child(section_title(tr.title_bar_title).flex_1())
                    .child(self.title_button(
                        "title-customizer-close",
                        None,
                        IconName::X,
                        false,
                        tr.close,
                        ui,
                        cx,
                        |this, _, cx| {
                            this.customizing_title = false;
                            cx.notify();
                        },
                    )),
            )
            .child(body_text(tr.title_bar_text, &p))
            .child(
                super::scroll_list(
                    "title-customizer-list",
                    div().size_full().child(list),
                    0.,
                    cx,
                )
                .flex_1()
                .min_h_0(),
            )
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .child(button(
                        "title-customizer-reset",
                        tr.reset_title_bar,
                        Some(IconName::RotateCcw),
                        ButtonKind::Secondary,
                        |_, _, cx| {
                            settings_store::update(cx, |s| s.title_bar = TitleBarLayout::default())
                        },
                        ui,
                        cx,
                    ))
                    .when(can_add_space, |row| {
                        row.child(button(
                            "title-add-space",
                            tr.add_space,
                            Some(IconName::Space),
                            ButtonKind::Secondary,
                            |_, _, cx| {
                                settings_store::update(cx, |s| {
                                    s.title_bar.add_space();
                                })
                            },
                            ui,
                            cx,
                        ))
                    })
                    .child(div().flex_1())
                    .child(button(
                        "title-customizer-done",
                        tr.done,
                        Some(IconName::Check),
                        ButtonKind::Primary,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.customizing_title = false;
                            cx.notify();
                        }),
                        ui,
                        cx,
                    )),
            );
        modal(
            "title-customizer-backdrop",
            panel,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                this.customizing_title = false;
                cx.notify();
            }),
        )
    }

    /// Moves a button one place; at the ends it is shown disabled.
    #[allow(clippy::too_many_arguments)]
    fn arrow_button(
        &self,
        item: TitleItem,
        delta: isize,
        enabled: bool,
        on: Hsla,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (icon, tooltip) = if delta < 0 {
            (IconName::ArrowUp, tr.move_left)
        } else {
            (IconName::ArrowDown, tr.move_right)
        };
        let party = ui.p.party;
        let action: Option<ClickHandler> = enabled.then(|| {
            Box::new(move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                settings_store::update(cx, |s| {
                    s.title_bar.move_by(item, delta, party);
                })
            }) as ClickHandler
        });
        icon_button(
            format!("title-move-{}-{delta}", item.name()),
            icon,
            tooltip,
            28.,
            on,
            action,
            ui,
            cx,
        )
    }
}

/// Icon and name of a title bar button, for the customizer.
fn item_look(item: TitleItem, tr: &'static Tr) -> (IconName, &'static str) {
    match item {
        TitleItem::Menu => (IconName::PanelLeft, tr.title_item_menu),
        TitleItem::Back => (IconName::ArrowLeft, tr.title_item_back),
        TitleItem::Forward => (IconName::ArrowRight, tr.title_item_forward),
        TitleItem::Version => (IconName::Download, tr.title_item_version),
        TitleItem::Search => (IconName::Search, tr.title_item_search),
        TitleItem::Countdown => (IconName::Sparkles, tr.title_item_countdown),
        TitleItem::Notifications => (IconName::Bell, tr.notifications_tooltip),
        TitleItem::Downloads => (IconName::Download, tr.downloads_tooltip),
        TitleItem::Profile => (IconName::CircleUser, tr.profile_tooltip),
        TitleItem::Settings => (IconName::Settings, tr.settings_tooltip),
        _ => (IconName::Space, tr.title_item_space),
    }
}

/// Minimize, maximize and close, in the app and in the installer: same look and
/// glow as the bar's other buttons. Windows performs the action itself (this
/// keeps Snap layouts on maximize).
pub(crate) fn window_buttons<T: crate::widgets::HoverHost>(
    window: &Window,
    ui: &Ui,
    cx: &mut Context<T>,
) -> Div {
    let max_icon = if window.is_maximized() {
        IconName::WindowRestore
    } else {
        IconName::WindowMaximize
    };
    let buttons = [
        ("win-min", IconName::WindowMinimize, WindowControlArea::Min),
        ("win-max", max_icon, WindowControlArea::Max),
        ("win-close", IconName::WindowClose, WindowControlArea::Close),
    ];
    let p = ui.p;
    h_flex()
        .gap_1()
        .items_center()
        .children(buttons.map(|(id, icon, area)| {
            let button = title_square(id, icon, ui.hover.is(id), &p)
                .window_control_area(area)
                .child(crate::party::control(area));
            let rest = Rest::on(p.background);
            glow(button, id, GlowKind::Control, rest, ui, cx)
        }))
}

/// The 30 px rounded square shared by every title-bar button.
fn title_square(id: &'static str, icon: IconName, lit: bool, p: &Palette) -> Stateful<Div> {
    div()
        .id(id)
        .size(size_px(30.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .cursor_pointer()
        .child(
            Icon::new(icon)
                .size(size_px(16.))
                .text_color(if lit { p.accent } else { p.muted }),
        )
}

/// A button with, when given, a count in a red dot and the panel it opens.
/// The panel is drawn after everything else, so it sits on top.
fn with_popover(
    button: AnyElement,
    count: Option<usize>,
    panel: Option<AnyElement>,
    on_right: bool,
    p: &Palette,
) -> AnyElement {
    let dot = count.map(|count| {
        div()
            .absolute()
            .top(px(-3.))
            .right(px(-3.))
            .min_w(size_px(16.))
            .h(size_px(16.))
            .px(px(4.))
            .rounded_full()
            .bg(p.accent_fill)
            .border_1()
            .border_color(p.background)
            .flex()
            .items_center()
            .justify_center()
            .text_size(text_px(10.))
            .font_weight(FontWeight::BOLD)
            .text_color(p.on_accent)
            .child(if count > 9 {
                "9+".to_string()
            } else {
                count.to_string()
            })
    });
    let panel = panel.map(|panel| {
        deferred(
            div()
                .absolute()
                .top(size_px(38.))
                .when(on_right, |frame| frame.right_0())
                .when(!on_right, |frame| frame.left_0())
                .child(panel),
        )
        .with_priority(2)
    });
    div()
        .relative()
        .child(button)
        .when_some(dot, |frame, dot| frame.child(dot))
        .when_some(panel, |frame, panel| frame.child(panel))
        .into_any_element()
}

/// The box of a title-bar panel.
fn popover_panel(width: f32, p: &Palette) -> Stateful<Div> {
    v_flex()
        .id("title-popover")
        .w(size_px(width))
        .rounded(px(R_PANEL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .shadow({
            let mut shadows = p.card_shadow();
            shadows.extend(p.glow(PANEL_GLOW));
            shadows
        })
        .overflow_hidden()
        .occlude()
}

/// What an empty panel says.
fn empty_state(icon: IconName, title: &'static str, text: &'static str, p: &Palette) -> AnyElement {
    v_flex()
        .px_6()
        .py_8()
        .gap_2()
        .items_center()
        .child(Icon::new(icon).size(size_px(28.)).text_color(p.dim))
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .text_center()
                .child(text),
        )
        .into_any_element()
}

pub(crate) fn field_label(text: &'static str) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text)
}

/// A panel in the middle of the window. A click outside it calls `on_close`.
/// No dimming: a translucent layer over shadows leaves see-through pixels in
/// this GPUI version. It fades in (MODAL_FADE_MS).
pub(crate) fn modal(
    backdrop_id: &'static str,
    panel: Stateful<Div>,
    on_close: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    Modal {
        backdrop_id,
        panel,
        on_close: Box::new(on_close),
    }
    .into_any_element()
}

/// What a dialog asks before it does something.
pub(crate) struct Question {
    pub id: &'static str,
    pub icon: IconName,
    pub title: SharedString,
    /// The button that does it.
    pub yes: SharedString,
    pub kind: ButtonKind,
}

/// A question of a page, with "Cancel" and the button that does it. `close`
/// forgets the question.
pub(crate) fn ask(
    question: Question,
    body: impl IntoElement,
    close: fn(&mut AflaApp),
    confirm: impl Fn(&mut AflaApp, &mut Context<AflaApp>) + 'static,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let id = question.id;
    let close = move |this: &mut AflaApp,
                      _: &ClickEvent,
                      window: &mut Window,
                      cx: &mut Context<AflaApp>| {
        close(this);
        window.focus(&this.focus, cx);
        cx.notify();
    };
    let panel = card(&p)
        .id("question")
        .role(Role::Dialog)
        .w(size_px(520.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(question.icon, p.accent, 40., &p))
                .child(section_title(question.title)),
        )
        .child(body)
        .child(
            h_flex()
                .gap_2()
                .justify_end()
                .child(button(
                    format!("{id}-no"),
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(close),
                    ui,
                    cx,
                ))
                .child(button(
                    format!("{id}-yes"),
                    question.yes,
                    None,
                    question.kind,
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        confirm(this, cx);
                    }),
                    ui,
                    cx,
                )),
        );
    modal(id, panel, cx.listener(close))
}

#[derive(IntoElement)]
struct Modal {
    backdrop_id: &'static str,
    panel: Stateful<Div>,
    on_close: ClickHandler,
}

impl RenderOnce for Modal {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let m = crate::motion::Motion::of(cx);
        let Modal {
            backdrop_id,
            panel,
            on_close,
        } = self;
        let dialog = modal_layout(backdrop_id, panel, on_close);
        if m.off() {
            return dialog.into_any_element();
        }
        dialog
            .with_animation(
                ElementId::Name(format!("{backdrop_id}-in").into()),
                Animation::new(m.ms(crate::motion::MODAL_FADE_MS))
                    .with_easing(crate::motion::ease_out_strong),
                |dialog, t| dialog.opacity(t),
            )
            .into_any_element()
    }
}

fn modal_layout(backdrop_id: &'static str, panel: Stateful<Div>, on_close: ClickHandler) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .id(backdrop_id)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_click(on_close),
        )
        .child(live::mark(What::Below))
        .child(
            v_flex()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .items_center()
                .justify_center()
                // Never taller or wider than the window: at a big text size in a
                // small window the panel scrolls as a whole, so its buttons stay
                // reachable. These come after the caller's own caps and replace them.
                .child(super::scroll_area(
                    backdrop_id,
                    (panel.max_w(relative(0.92)).max_h(relative(0.9)))
                        .child(live::mark(What::Dialog(backdrop_id))),
                )),
        )
}

/// How far the downloads in progress have got together (0-1), when there are any.
fn downloads_in_progress(cx: &App) -> Option<f32> {
    let active: Vec<f32> = downloads::downloads(cx)
        .iter()
        .filter(|download| download.active())
        .map(|download| download.progress.clamp(0., 1.))
        .collect();
    (!active.is_empty()).then(|| active.iter().sum::<f32>() / active.len() as f32)
}

/// One sway of the profile's download arrow, at 1x (ms).
pub(super) const DOWNLOAD_SWEEP_MS: f32 = 1000.;

/// Around a title-bar button while something downloads: a grey ring that fills
/// with red, clockwise from the top, as the download goes on (10/12/2026, the
/// user's request: it replaced the thin bar under the button). It stands still:
/// the filling itself shows the work goes on.
/// Inside a square button, 3 px from its edge: the button keeps its own
/// outline and red glow under the mouse (11/12/2026, the author: the ring
/// around the button was too big and covered the glow).
pub(super) const METER_INSIDE: f32 = 3.;
/// Around the round profile picture, 2 px out.
pub(super) const METER_AROUND: f32 = -2.;

pub(super) fn download_meter(id: &'static str, progress: f32, inset: f32, ui: &Ui) -> AnyElement {
    let p = ui.p;
    let share = progress.clamp(0.02, 1.);
    let track = p.border_strong;
    let fill = p.accent;
    let ring = canvas(
        |_, _, _| {},
        move |area, _, window, _| {
            let width = 2.;
            let center = area.center();
            let radius = f32::from(area.size.width.min(area.size.height)) / 2. - width / 2.;
            // A circle (or part of one) as short straight steps, from the top.
            let arc = |turn: f32| {
                let steps = ((96. * turn).ceil() as usize).max(2);
                let mut path = PathBuilder::stroke(px(width));
                for step in 0..=steps {
                    let angle = std::f32::consts::TAU * turn * step as f32 / steps as f32
                        - std::f32::consts::FRAC_PI_2;
                    let at = point(
                        center.x + px(radius * angle.cos()),
                        center.y + px(radius * angle.sin()),
                    );
                    if step == 0 {
                        path.move_to(at);
                    } else {
                        path.line_to(at);
                    }
                }
                path.build().ok()
            };
            if let Some(path) = arc(1.) {
                window.paint_path(path, track);
            }
            if let Some(path) = arc(share) {
                window.paint_path(path, fill);
            }
        },
    )
    .size_full();
    div()
        .id(id)
        .absolute()
        .top(size_px(inset))
        .left(size_px(inset))
        .right(size_px(inset))
        .bottom(size_px(inset))
        .child(ring)
        .into_any_element()
}

/// On the profile button while something downloads: a small red disc with a
/// white arrow that keeps falling into it (animated again at the author's
/// request, 1/12/2026). Like the bar under the button, it moves only with the
/// full animations.
pub(super) fn download_arrow(ui: &Ui) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let arrow = div().relative().child(
        Icon::new(IconName::ArrowDown)
            .size(size_px(10.))
            .text_color(p.on_accent),
    );
    let arrow = if m.full() {
        arrow
            .with_animation(
                "profile-download-arrow",
                Animation::new(m.ms(DOWNLOAD_SWEEP_MS)).repeat(),
                // Falls from above, fades out at the bottom.
                |arrow, t| arrow.top(px(-6. + 10. * t)).opacity(1. - t * t),
            )
            .into_any_element()
    } else {
        arrow.into_any_element()
    };
    div()
        .absolute()
        .right(px(-4.))
        .bottom(px(-4.))
        .size(size_px(16.))
        .rounded_full()
        .bg(p.accent_fill)
        .border_1()
        .border_color(p.background)
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .child(arrow)
        .into_any_element()
}

/// Fades in when it appears, like the title bar's search box coming back from
/// the home page (the notifications and downloads buttons step aside there).
pub(super) fn fade_in(
    id: &'static str,
    element: AnyElement,
    m: crate::motion::Motion,
) -> AnyElement {
    if m.off() {
        return element;
    }
    div()
        .child(element)
        .with_animation(
            id,
            Animation::new(m.ms(150.)).with_easing(crate::motion::ease_out_strong),
            |wrapper, t| wrapper.opacity(t),
        )
        .into_any_element()
}
