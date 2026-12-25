//! The section menu, wherever it sits.
//!
//! Position: left, right, or a bar at the top. Style:
//! - full: names and icons (at the top: one tab per section, each opening a list);
//! - icons only: a narrow rail (at the top: a row of round icons);
//! - floating: hidden; it slides in when the mouse touches that edge, and
//!   closes when the mouse leaves it.
//!
//! The title-bar menu button and its shortcut move through the three styles.

use crate::widgets::SafeTooltip as _;
use afla_core::settings::{
    AnimationLevel, MenuPosition, SIDEBAR_WIDTH_MAX, SIDEBAR_WIDTH_MIN, Settings, SidebarMode,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{
    AflaApp, COMPACT_WIDTH, EDGE_WIDTH, FLOATING_SLACK, MENU_GAP, MENU_MARGIN, SNAP_WIDTH,
};
use crate::i18n::Tr;
use crate::links;
use crate::pages::{Page, Section};
use crate::settings_store;
use crate::theme::{PANEL_GLOW, Palette};
use crate::widgets::{
    GlowKind, R_CONTROL, R_PANEL, Rest, Ui, eyebrow, floating_panel, glow, icon_badge, size_px,
};

/// Height of the menu bar at the top (section tabs or a row of icons).
pub(super) const TOP_BAR_HEIGHT: f32 = 52.;
/// Width of the two ends of the top menu (Home on the left, an equal space on
/// the right), so the sections stay centered.
const TOP_SIDE_WIDTH: f32 = 128.;
/// The same two ends with only their icon.
const TOP_ICON_WIDTH: f32 = 36.;
/// A section's arrow, with the gap before it.
const TOP_ARROW: f32 = 13. + 8.;

/// What the full top menu shows, so that a section's name is never cut.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum TopFit {
    /// Names and arrows; Home and the donations have theirs too.
    #[default]
    Whole,
    /// Names without the arrows; Home and the donations are icons.
    Names,
    /// Icons, with the names in the lists they open.
    Icons,
}

impl TopFit {
    /// `room`: the bar inside its padding. `tabs`: the sections with names and
    /// arrows, `arrows` of them taken by the arrows.
    fn of(room: f32, tabs: f32, arrows: f32) -> Self {
        if tabs + 2. * TOP_SIDE_WIDTH <= room {
            Self::Whole
        } else if tabs - arrows + 2. * TOP_ICON_WIDTH <= room {
            Self::Names
        } else {
            Self::Icons
        }
    }
}

/// Icon of the title-bar menu button: the style the menu has now, on its side.
/// Full = the panel, icons only = the panel folded (arrow), floating = dashed.
pub(super) fn menu_icon(s: Settings) -> IconName {
    match (s.sidebar, s.menu_position) {
        (SidebarMode::Expanded, MenuPosition::Left) => IconName::PanelLeft,
        (SidebarMode::Compact, MenuPosition::Left) => IconName::PanelLeftClose,
        (SidebarMode::Floating, MenuPosition::Left) => IconName::PanelLeftDashed,
        (SidebarMode::Expanded, MenuPosition::Right) => IconName::PanelRight,
        (SidebarMode::Compact, MenuPosition::Right) => IconName::PanelRightClose,
        (SidebarMode::Floating, MenuPosition::Right) => IconName::PanelRightDashed,
        (SidebarMode::Expanded, MenuPosition::Top) => IconName::PanelTop,
        (SidebarMode::Compact, MenuPosition::Top) => IconName::PanelTopClose,
        (SidebarMode::Floating, MenuPosition::Top) => IconName::PanelTopDashed,
    }
}

/// Tooltip of the menu button: the style a click moves to, and the keys that
/// do the same ("Passa al menu a sole icone (Ctrl + S)").
pub(super) fn menu_tooltip(s: Settings, tr: &Tr) -> SharedString {
    let next = match s.next_menu_style() {
        SidebarMode::Expanded => tr.menu_next[0],
        SidebarMode::Compact => tr.menu_next[1],
        SidebarMode::Floating => tr.menu_next[2],
    };
    if s.menu_shortcut_enabled {
        format!("{next} ({})", s.menu_shortcut.label()).into()
    } else {
        next.into()
    }
}

pub(super) fn top_tab_key(section: Section) -> String {
    format!("top-tab-{}", section.id())
}

/// Pages of a section shown in the menu in this mode.
fn section_pages(section: Section, s: Settings) -> Vec<Page> {
    Page::ALL
        .into_iter()
        .filter(|page| page.section() == section && page.visible_in(s.mode) && page.in_sidebar())
        .collect()
}

/// The same, without Home: the side menu keeps Home pinned above the list.
fn listed_pages(section: Section, s: Settings) -> Vec<Page> {
    section_pages(section, s)
        .into_iter()
        .filter(|page| *page != Page::Dashboard)
        .collect()
}

/// A thin line between groups of icons (also shown in the design catalog).
pub(super) fn divider(vertical: bool, p: &Palette) -> Div {
    if vertical {
        div()
            .w(px(1.))
            .h(size_px(22.))
            .mx_1()
            .flex_shrink_0()
            .bg(p.border)
    } else {
        div()
            .w(size_px(24.))
            .h(px(1.))
            .my_2()
            .flex_shrink_0()
            .bg(p.border)
    }
}

/// Panel look shared by every menu container.
pub(super) fn panel(p: &Palette) -> Div {
    div()
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadow())
}

impl AflaApp {
    /// The page with the menu around it, for the chosen position and style.
    pub(super) fn render_body(
        &self,
        content: AnyElement,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let page = div().flex_1().min_w_0().min_h_0().child(content);
        // Disk space can take the menu's room too.
        if self.page == Page::Storage && s.storage.full && !self.catalog.open {
            return page.w_full().into_any_element();
        }

        if s.sidebar == SidebarMode::Floating {
            let body = div()
                .flex_1()
                .min_w_0()
                .min_h_0()
                .relative()
                .flex()
                .pb(size_px(MENU_MARGIN))
                .child(page.h_full());
            return if self.floating_open {
                body.child(self.render_floating(ui, tr, s, cx))
                    .child(self.floating_tracker(cx))
                    .into_any_element()
            } else {
                body.child(self.edge_opener(s.menu_position, s.menu_handle, &p, cx))
                    .into_any_element()
            };
        }

        match s.menu_position {
            MenuPosition::Top => {
                let bar = if s.sidebar == SidebarMode::Compact {
                    self.top_rail(ui, tr, s, cx)
                } else {
                    self.top_tabs(ui, tr, s, cx)
                };
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .pb(size_px(MENU_MARGIN))
                    .gap(size_px(MENU_GAP))
                    .child(div().flex_shrink_0().px(size_px(MENU_MARGIN)).child(bar))
                    .child(page.w_full())
                    .into_any_element()
            }
            position => {
                let right = position == MenuPosition::Right;
                let (width, compact) = self.menu_layout(s);
                let menu = self.render_menu(compact, ui, tr, s, cx);
                let side = div()
                    .relative()
                    .h_full()
                    .flex_shrink_0()
                    .child(Self::menu_panel(menu, width, compact, &p))
                    .when(!self.is_slim(), |side| {
                        side.child(self.resize_handle(width, right, &p, cx))
                    });
                let row = h_flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .pb(size_px(MENU_MARGIN))
                    .gap(size_px(MENU_GAP));
                if right {
                    row.pr(size_px(MENU_MARGIN))
                        .child(page.h_full())
                        .child(side)
                        .into_any_element()
                } else {
                    row.pl(size_px(MENU_MARGIN))
                        .child(side)
                        .child(page.h_full())
                        .into_any_element()
                }
            }
        }
    }

    // ------------------------------------------------------------ Side menu

    /// Side menu content: Home pinned on top, then the sections with their pages.
    /// It scrolls with the wheel; there is no scrollbar.
    pub(super) fn render_menu(
        &self,
        compact: bool,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = ui.p;
        let mut nav = v_flex().gap_0p5().pb_6();
        nav = if compact {
            nav.items_center().pt_2()
        } else {
            nav.pt_1().px_2()
        };
        let mut first = true;
        for section in Section::ALL {
            let pages = listed_pages(section, s);
            if pages.is_empty() {
                continue;
            }
            nav = match (compact, first) {
                (true, true) => nav,
                (true, false) => nav.child(divider(false, &p)),
                (false, _) => nav.child(
                    eyebrow(section.label(tr), &p)
                        .px_3()
                        .pt(size_px(if first { 8. } else { 18. }))
                        .pb_1(),
                ),
            };
            first = false;
            for page in pages {
                let title = page.info(s.language, s.mode).title;
                nav = nav.child(self.nav_item(page, title, compact, ui, cx));
            }
        }

        // Home stays at the top, whatever the scroll: the list starts under it, so
        // nothing scrolls into the rounded top of the panel.
        let home_title = Page::Dashboard.info(s.language, s.mode).title;
        let home = self.nav_item(Page::Dashboard, home_title, compact, ui, cx);
        let on_home = self.page == Page::Dashboard;
        let pinned = if on_home {
            div()
        } else if compact {
            v_flex()
                .flex_shrink_0()
                .items_center()
                .pt_3()
                .child(home)
                .child(divider(false, &p).mb_0())
        } else {
            v_flex()
                .flex_shrink_0()
                .px_2()
                .pt_2()
                .gap_2()
                .child(home)
                .child(div().mx_2().h(px(1.)).bg(p.border))
        };
        // A fade that touches the panel's rounded edge follows the curve, or it
        // paints square corners outside it (GPUI clips only to rectangles). GPUI
        // rounds a corner at most half the box's height, so such a fade is at
        // least twice the corner tall and fades over its first part only: the
        // 14 px top fade had its corners cut to 7 px, and showed the square
        // ones around the panel's top corners (found 28/11/2026).
        let corner = R_PANEL - 1.;
        let factor = s.text_factor();
        let curved = |fade_px: f32| (2. * corner).max(fade_px);
        // Pages leaving the top fade out under Home.
        let top_fade_px = 14. * factor;
        let top_fade = if on_home {
            // No pinned Home: it touches the panel's rounded top.
            let height = curved(top_fade_px);
            div()
                .h(px(height))
                .rounded_t(px(corner))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(p.surface, 0.),
                    linear_color_stop(p.surface.opacity(0.), top_fade_px / height),
                ))
        } else {
            div().h(px(top_fade_px)).bg(linear_gradient(
                180.,
                linear_color_stop(p.surface, 0.),
                linear_color_stop(p.surface.opacity(0.), 1.),
            ))
        }
        .absolute()
        .left_0()
        .right_0()
        .top_0();
        // A soft fade at the bottom hints that the list scrolls; it touches the
        // panel's rounded bottom.
        let bottom_fade_px = 28. * factor;
        let bottom_height = curved(bottom_fade_px);
        let fade = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(bottom_height))
            .rounded_b(px(corner))
            .bg(linear_gradient(
                180.,
                linear_color_stop(p.surface.opacity(0.), 1. - bottom_fade_px / bottom_height),
                linear_color_stop(p.surface, 1.),
            ));
        let nav_scroll = self.nav_scroll.clone();
        v_flex().size_full().child(pinned).child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                // The wheel glides the list, as the pages (smooth_scroll.rs).
                .child(crate::smooth_scroll::layer("nav", &self.nav_scroll))
                .child(
                    div()
                        .id("nav")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.nav_scroll)
                        // The wheel button scrolls the list by itself (see autoscroll.rs).
                        .on_mouse_down(
                            MouseButton::Middle,
                            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                                this.toggle_autoscroll(event.position, nav_scroll.clone(), cx);
                                cx.stop_propagation();
                            }),
                        )
                        .child(nav),
                )
                .child(top_fade)
                .child(fade),
        )
    }

    /// One menu entry. The current page is lifted like a raised tab; under the
    /// mouse every entry glows red.
    pub(super) fn nav_item(
        &self,
        page: Page,
        title: &'static str,
        compact: bool,
        ui: &Ui,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let key = page.id();
        let active = self.page == page;
        let hovered = ui.hover.is(key);

        let mut item = h_flex()
            .id(key)
            .flex_shrink_0()
            .items_center()
            .border_1()
            .text_sm()
            .cursor_pointer()
            .text_color(if active || hovered { p.text } else { p.muted })
            .when(active, |item| item.font_weight(FontWeight::SEMIBOLD))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.navigate(page, cx)));

        // Home's icon is always red. It no longer hops under the mouse (the
        // design skills, 1/12/2026: no motion on something hovered tens of
        // times a day).
        let is_home = page == Page::Dashboard;
        let icon_color = if is_home || active || hovered {
            p.accent
        } else {
            p.dim
        };
        let icon = move |size: f32| -> AnyElement {
            Icon::new(page.icon())
                .size(size_px(size))
                .text_color(icon_color)
                .into_any_element()
        };
        item = if compact {
            item.size(size_px(44.))
                .justify_center()
                .rounded_full()
                .safe_tooltip(cx, move |window, cx| Tooltip::new(title).build(window, cx))
                .child(icon(19.))
        } else {
            item.h(size_px(36.))
                .px_3()
                .gap_3()
                .rounded(px(R_CONTROL))
                .child(icon(17.))
                .child(div().flex_1().truncate().child(title))
        };

        let rest = if active {
            Rest::selected(&p)
        } else {
            Rest::on(p.surface)
        };
        glow(item, key, GlowKind::Control, rest, ui, cx)
    }

    /// The side menu panel; `compact` makes it a narrow rail. Same corners as
    /// every panel of the app, in both styles (the rail had round ends until
    /// 27/11/2026).
    pub(super) fn menu_panel(menu: Div, width: f32, _compact: bool, p: &Palette) -> Div {
        panel(p)
            .w(size_px(width))
            .h_full()
            .flex_shrink_0()
            .rounded(px(R_PANEL))
            .overflow_hidden()
            .child(menu)
    }

    /// The strip between the menu and the page: drag it to change the width.
    /// Narrower than the minimum, the menu turns into icons only.
    fn resize_handle(
        &self,
        width: f32,
        right: bool,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = *p;
        let dragging = self.drag_width.is_some();
        let line = div()
            .w(px(2.))
            .h_full()
            .rounded_full()
            .when(dragging, |line| line.bg(p.accent).shadow(p.glow(0.5)))
            .group_hover("menu-resize", |style| style.bg(p.accent.opacity(0.7)));
        h_flex()
            .id("menu-resize")
            .group("menu-resize")
            .absolute()
            .top(size_px(14.))
            .bottom(size_px(14.))
            .left(size_px(if right { -MENU_GAP } else { width }))
            .w(size_px(MENU_GAP))
            .justify_center()
            .cursor_col_resize()
            .occlude()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                    this.drag_width = Some(width);
                    cx.notify();
                }),
            )
            .child(line)
    }

    /// Width the side menu is drawn at, and whether it shows icons only.
    fn menu_layout(&self, s: Settings) -> (f32, bool) {
        match self.drag_width {
            _ if self.is_slim() => (COMPACT_WIDTH, true),
            Some(width) if width <= COMPACT_WIDTH + 0.5 => (COMPACT_WIDTH, true),
            Some(width) => (width, false),
            None if s.sidebar == SidebarMode::Compact => (COMPACT_WIDTH, true),
            None => (self.full_menu_width(s), false),
        }
    }

    /// Width of the full side menu (and of the floating one) at 100% text: the
    /// one dragged to, or, until the edge is dragged, just enough for the longest
    /// name (`menu_fit_width`).
    pub(super) fn full_menu_width(&self, s: Settings) -> f32 {
        if s.sidebar_fit {
            self.menu_fit.get()
        } else {
            s.sidebar_width as f32
        }
    }

    /// Measures the side menu's longest line (a page name with its "Soon" label,
    /// or a section title) in the current font, language, mode and text size,
    /// and keeps the menu width (at 100% text) that shows every name whole, with
    /// the same space after the longest one as before it. Not clamped to the drag
    /// limits, so names stay whole at any text size. The top menu's sections are
    /// measured too (`TopFit`).
    pub(super) fn measure_menu_fit(&self, s: Settings, tr: &'static Tr, window: &mut Window) {
        let factor = s.text_factor();
        let rem = crate::theme::REM_PX * factor;
        let mut font = font(s.font.family());
        let width = |text: String, size: f32, font: &Font, window: &mut Window| -> f32 {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color: gpui_kit::white(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = window
                .text_system()
                .shape_line(text.into(), px(size), &[run], None);
            f32::from(line.width) / factor
        };
        // Names are measured bold (the current page is), labels as drawn.
        font.weight = FontWeight::SEMIBOLD;
        // Panel border, list padding, entry border and padding, icon and gap.
        const ROW: f32 = 2. + 2. * 8. + 2. + 2. * 12. + 17. + 12.;
        // A tab of the top menu: border, padding, icon and gap; then the gap
        // between two tabs.
        const TAB: f32 = 2. + 2. * 12. + 16. + 8. + TOP_ARROW + 4.;
        let (mut tabs, mut sections) = (0., 0.);
        let mut widest: f32 = 0.;
        let home = Page::Dashboard.info(s.language, s.mode).title;
        widest = widest.max(ROW + width(home.to_string(), 0.875 * rem, &font, window));
        for section in Section::ALL {
            let pages = listed_pages(section, s);
            if pages.is_empty() {
                continue;
            }
            tabs += TAB + width(section.label(tr).to_string(), 0.875 * rem, &font, window);
            sections += 1.;
            let title = width(section.label(tr).to_uppercase(), 0.75 * rem, &font, window);
            widest = widest.max(2. + 2. * 8. + 2. * 12. + title);
            for page in pages {
                let name = width(
                    page.info(s.language, s.mode).title.to_string(),
                    0.875 * rem,
                    &font,
                    window,
                );
                widest = widest.max(ROW + name);
            }
        }
        self.menu_fit.set(widest.ceil().max(COMPACT_WIDTH + 1.));
        // The bar's margins, border, padding and its two gaps.
        let window_width = f32::from(window.viewport_size().width) / factor;
        let room = window_width - 2. * MENU_MARGIN - 2. - 2. * 8. - 2. * 4.;
        self.top_fit
            .set(TopFit::of(room, tabs.ceil(), sections * TOP_ARROW));
    }

    /// Follows the mouse over the whole window while the menu edge is dragged,
    /// whatever element is under it, until the button is released.
    /// `factor` is the text size (1.0 at 100%): the menu width is stored at 100%.
    pub(super) fn drag_tracker(
        &self,
        right: bool,
        factor: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let this = cx.entity().downgrade();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let on_move = this.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let x = f32::from(event.position.x);
                    let margin = MENU_MARGIN * factor;
                    let wanted = if right {
                        f32::from(window.viewport_size().width) - margin - x
                    } else {
                        x - margin
                    } / factor;
                    let width = if wanted < SNAP_WIDTH {
                        COMPACT_WIDTH
                    } else {
                        wanted.clamp(SIDEBAR_WIDTH_MIN as f32, SIDEBAR_WIDTH_MAX as f32)
                    };
                    let _ = on_move.update(cx, |app, cx| {
                        if app.drag_width != Some(width) {
                            app.drag_width = Some(width);
                            cx.notify();
                        }
                    });
                });
                let on_up = this.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                        return;
                    }
                    let _ = on_up.update(cx, |app, cx| {
                        let Some(width) = app.drag_width.take() else {
                            return;
                        };
                        settings_store::update(cx, |s| {
                            if width <= COMPACT_WIDTH + 0.5 {
                                s.sidebar = SidebarMode::Compact;
                            } else {
                                s.sidebar = SidebarMode::Expanded;
                                s.sidebar_width = width.round() as u32;
                                s.sidebar_fit = false;
                            }
                        });
                    });
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    // ------------------------------------------------------------ Top menu

    /// Full top menu: one tab per section, centered; pointing at a tab opens the
    /// list of its pages.
    fn top_tabs(&self, ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<Self>) -> Div {
        let p = ui.p;
        let mut tabs = h_flex().min_w_0().gap_1().items_center();
        for section in Section::ALL {
            let pages = listed_pages(section, s);
            if !pages.is_empty() {
                tabs = tabs.child(self.top_tab(section, pages, ui, tr, s, cx));
            }
        }
        // Home on the left and the donations on the right, outside the sections,
        // in slots of the same width, so the sections stay centered in Base and Pro
        // alike. On the home page both are hidden: the page already has them.
        let away = self.page != Page::Dashboard;
        let icons = self.top_fit.get() != TopFit::Whole;
        let side = if icons {
            TOP_ICON_WIDTH
        } else {
            TOP_SIDE_WIDTH
        };
        panel(&p)
            .h(size_px(TOP_BAR_HEIGHT))
            .px_2()
            .gap_1()
            .flex()
            .items_center()
            .rounded(px(R_PANEL))
            // A flex row, so the Home tab is as wide as its name: a plain div
            // stretched it to the whole slot (wider border than the tabs).
            .child(
                h_flex()
                    .flex_shrink_0()
                    .w(size_px(side))
                    .when(away, |slot| slot.child(self.top_home(icons, ui, s, cx))),
            )
            .child(h_flex().flex_1().min_w_0().justify_center().child(tabs))
            .child(
                h_flex()
                    .flex_shrink_0()
                    .w(size_px(side))
                    .justify_end()
                    .when(away, |slot| slot.child(self.top_donate(icons, ui, tr, cx))),
            )
    }

    /// The donations in the top menu: the red heart, with its name in the tabs bar.
    fn top_donate(
        &self,
        icon_only: bool,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let key = "top-donate";
        let hovered = ui.hover.is(key);
        let tip: SharedString = match links::DONATE {
            Some(_) => tr.donate.into(),
            None => format!("{} · {}", tr.donate, tr.link_soon).into(),
        };
        let button = h_flex()
            .id(key)
            .h(size_px(36.))
            .gap_2()
            .items_center()
            .justify_center()
            .border_1()
            .text_sm()
            .text_color(if hovered { p.text } else { p.muted })
            .map(|button| {
                if icon_only {
                    button.w(size_px(36.)).rounded_full()
                } else {
                    button.px_3().rounded(px(R_CONTROL))
                }
            })
            .safe_tooltip(cx, move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
            })
            .when_some(links::DONATE, |button, url| {
                button
                    .cursor_pointer()
                    .on_click(move |_, _, cx| cx.open_url(url))
            })
            .child(
                Icon::new(IconName::Heart)
                    .size(size_px(16.))
                    .text_color(p.accent),
            )
            .when(!icon_only, |button| button.child(tr.donate));
        glow(button, key, GlowKind::Control, Rest::on(p.surface), ui, cx)
    }

    /// Home in the top menu: a tab of its own that opens the home page.
    pub(super) fn top_home(
        &self,
        icon_only: bool,
        ui: &Ui,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let key = "top-home";
        let title = Page::Dashboard.info(s.language, s.mode).title;
        let active = self.page == Page::Dashboard;
        let hovered = ui.hover.is(key);
        let tab = h_flex()
            .id(key)
            .h(size_px(36.))
            .gap_2()
            .items_center()
            .justify_center()
            .map(|tab| {
                if icon_only {
                    tab.w(size_px(TOP_ICON_WIDTH))
                        .safe_tooltip(cx, move |window, cx| Tooltip::new(title).build(window, cx))
                } else {
                    tab.px_3()
                }
            })
            .rounded(px(R_CONTROL))
            .border_1()
            .text_sm()
            .cursor_pointer()
            .text_color(if active || hovered { p.text } else { p.muted })
            .when(active, |tab| tab.font_weight(FontWeight::SEMIBOLD))
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.navigate(Page::Dashboard, cx)))
            .child(
                Icon::new(Page::Dashboard.icon())
                    .size(size_px(16.))
                    .text_color(p.accent),
            )
            .when(!icon_only, |tab| tab.child(title));
        let rest = if active {
            Rest::selected(&p)
        } else {
            Rest::on(p.surface)
        };
        glow(tab, key, GlowKind::Control, rest, ui, cx)
    }

    fn top_tab(
        &self,
        section: Section,
        pages: Vec<Page>,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let key = top_tab_key(section);
        let active = pages.contains(&self.page);
        let open = self.top_open == Some(section);
        let lit = active || open || ui.hover.is(&key);
        let fit = self.top_fit.get();
        let tab = h_flex()
            .id(ElementId::Name(key.clone().into()))
            .h(size_px(36.))
            .min_w_0()
            .px_3()
            .gap_2()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .text_sm()
            .cursor_pointer()
            .text_color(if lit { p.text } else { p.muted })
            .when(active, |tab| tab.font_weight(FontWeight::SEMIBOLD))
            // Pointing at the tab already opens it (see `AflaApp::follow_top_menu`);
            // a click does too, for touch screens.
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.top_open = Some(section);
                cx.notify();
            }))
            .child(
                Icon::new(section.icon())
                    .size(size_px(16.))
                    .text_color(if lit { p.accent } else { p.dim }),
            )
            // A name shows whole or not at all (`TopFit`).
            .when(fit != TopFit::Icons, |tab| {
                tab.child(div().flex_shrink_0().child(section.label(tr)))
            })
            .when(fit == TopFit::Whole, |tab| {
                tab.child(
                    Icon::new(IconName::ChevronDown)
                        .size(size_px(13.))
                        .text_color(if open { p.accent } else { p.dim }),
                )
            });
        let rest = if active || open {
            Rest::selected(&p)
        } else {
            Rest::on(p.surface)
        };
        let tab = glow(tab, key, GlowKind::Control, rest, ui, cx);
        let mut wrapper = div().relative().min_w_0().flex_shrink(1.).child(tab);
        if open {
            let list = self.top_dropdown(section, pages, ui, tr, s, cx);
            wrapper = wrapper.child(deferred(list).with_priority(1));
        }
        wrapper.into_any_element()
    }

    /// The pages of one section, under its tab.
    fn top_dropdown(
        &self,
        section: Section,
        pages: Vec<Page>,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let m = ui.m;
        let mut list = floating_panel(&p)
            .id("top-dropdown")
            .w(size_px(330.))
            .p_2()
            .child(eyebrow(section.label(tr), &p).px_2().pt_1().pb_1());
        for page in pages {
            list = list.child(self.menu_entry(page, ui, s, cx));
        }
        // With Minimal animations it only fades: nothing moves.
        let drop = if m.full() {
            crate::motion::DROPDOWN_DROP
        } else {
            0.
        };
        let list = if m.off() {
            list.into_any_element()
        } else {
            list.with_animation(
                "top-dropdown-in",
                Animation::new(m.ms(crate::motion::DROPDOWN_MS))
                    .with_easing(crate::motion::ease_out_strong),
                move |list, t| list.opacity(t).mt(size_px(-drop * (1. - t))),
            )
            .into_any_element()
        };
        // From the bottom of the tab down to the list there is no gap, so the
        // mouse can move from one to the other without the list closing.
        let zone = div()
            .id("top-dropdown-zone")
            .pt(size_px(8.))
            .occlude()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.top_list_hovered = *hovered;
                cx.notify();
            }))
            .child(list);
        // The list starts under the tab's left edge; near the window's right
        // edge (the last tabs, large text) it moves left to stay whole, instead
        // of being cut by the window.
        div()
            .absolute()
            .top(size_px(36.))
            .left_0()
            .child(anchored().snap_to_window_with_margin(px(12.)).child(zone))
            .into_any_element()
    }

    /// A large menu entry with a line about the page (top menu lists).
    fn menu_entry(&self, page: Page, ui: &Ui, s: Settings, cx: &mut Context<Self>) -> AnyElement {
        let p = ui.p;
        let info = page.info(s.language, s.mode);
        let key = format!("entry-{}", page.id());
        let active = self.page == page;
        let lit = active || ui.hover.is(&key);
        let row = h_flex()
            .id(ElementId::Name(key.clone().into()))
            .px_2()
            .py(size_px(7.))
            .gap_3()
            .items_center()
            .rounded(px(R_CONTROL))
            .border_1()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.navigate(page, cx)))
            .child(icon_badge(
                page.icon(),
                if lit { p.accent } else { p.dim },
                34.,
                &p,
            ))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(info.title),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(p.dim)
                            .child(info.short),
                    ),
            );
        let rest = if active {
            Rest::selected(&p)
        } else {
            Rest::on(p.surface)
        };
        glow(row, key, GlowKind::Control, rest, ui, cx)
    }

    /// Icons-only top menu: one row of round icons, grouped by section.
    fn top_rail(&self, ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<Self>) -> Div {
        let p = ui.p;
        let mut icons = h_flex().gap_1().items_center();
        let mut first = true;
        for section in Section::ALL {
            let pages = listed_pages(section, s);
            if pages.is_empty() {
                continue;
            }
            if !first {
                icons = icons.child(divider(true, &p));
            }
            first = false;
            for page in pages {
                let title = page.info(s.language, s.mode).title;
                icons = icons.child(self.nav_item(page, title, true, ui, cx));
            }
        }
        // Centered like the tabs; when they don't fit, the row scrolls sideways
        // (the automatic margins then shrink to nothing). Home on the left and the
        // donations on the right, hidden on the home page.
        let away = self.page != Page::Dashboard;
        panel(&p)
            .h(size_px(TOP_BAR_HEIGHT))
            .px_1()
            .gap_2()
            .flex()
            .items_center()
            // Same corners as the full bar and every panel.
            .rounded(px(R_PANEL))
            .child(
                div()
                    .flex_shrink_0()
                    .w(size_px(52.))
                    .flex()
                    .justify_center()
                    .when(away, |slot| {
                        slot.child(self.nav_item(
                            Page::Dashboard,
                            Page::Dashboard.info(s.language, s.mode).title,
                            true,
                            ui,
                            cx,
                        ))
                    }),
            )
            .child(
                div()
                    .id("top-rail")
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .overflow_x_scroll()
                    .child(icons.mx_auto()),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .w(size_px(52.))
                    .flex()
                    .justify_center()
                    .when(away, |slot| slot.child(self.top_donate(true, ui, tr, cx))),
            )
    }

    // ------------------------------------------------------------ Floating

    pub(super) fn open_floating(&mut self, cx: &mut Context<Self>) {
        if !self.floating_open {
            self.floating_open = true;
            self.hover.forget_leaving();
            self.floating_entered.set(false);
            self.floating_bounds.set(None);
            cx.notify();
        }
    }

    /// Every section and page at once, sliding down from the top. Built like
    /// the side menu: Home pinned above a line, then each section as a
    /// column as wide as the side menu, so both floating menus look alike.
    fn mega_panel(&self, ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<Self>) -> Div {
        let p = ui.p;
        let width = self.full_menu_width(s);
        let sections: Vec<(Section, Vec<Page>)> = Section::ALL
            .into_iter()
            .map(|section| (section, listed_pages(section, s)))
            .filter(|(_, pages)| !pages.is_empty())
            .collect();
        // As many columns as fit, in rows of equal length (7 sections: 4 + 3).
        let room = self.window_width / s.text_factor() - 2. * MENU_MARGIN - 16.;
        let fit = ((room / (width - 16.)).floor() as usize).max(1);
        let rows = sections.len().div_ceil(fit).max(1);
        let per_row = sections.len().div_ceil(rows).max(1);
        let mut columns = v_flex().px_2().pb_4();
        for chunk in sections.chunks(per_row) {
            let mut row = h_flex().items_start();
            for (section, pages) in chunk {
                let section = *section;
                let mut column = v_flex()
                    .w(size_px(width - 16.))
                    .gap_0p5()
                    .child(eyebrow(section.label(tr), &p).px_3().pt(size_px(8.)).pb_1());
                for page in pages {
                    let title = page.info(s.language, s.mode).title;
                    column = column.child(self.nav_item(*page, title, false, ui, cx));
                }
                row = row.child(column);
            }
            columns = columns.child(row);
        }
        let home_title = Page::Dashboard.info(s.language, s.mode).title;
        let home = self.nav_item(Page::Dashboard, home_title, false, ui, cx);
        let pinned = v_flex()
            .px_2()
            .pt_2()
            .gap_2()
            .child(div().w(size_px(width - 16.)).child(home))
            .child(div().mx_2().h(px(1.)).bg(p.border));
        panel(&p)
            .rounded(px(R_PANEL))
            .overflow_hidden()
            .max_w_full()
            .child(pinned)
            .child(columns)
    }

    /// The floating menu over the page. It takes the mouse wheel and clicks,
    /// so the page behind it does not scroll.
    fn render_floating(
        &self,
        ui: &Ui,
        tr: &'static Tr,
        s: Settings,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = ui.p;
        let m = ui.m;
        let position = s.menu_position;
        let bounds = self.floating_bounds.clone();
        // Records where the panel is, for `floating_tracker`.
        let measure = canvas(move |area, _, _| bounds.set(Some(area)), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full();
        let styled = |panel: Div| {
            panel
                .id("floating-menu")
                .border_color(p.border_strong)
                .shadow({
                    let mut shadows = p.card_shadow();
                    shadows.extend(p.glow(PANEL_GLOW));
                    shadows
                })
                .occlude()
                .child(measure)
        };
        let panel = match position {
            // As wide as its columns, centered under the title bar.
            MenuPosition::Top => h_flex()
                .id("floating-menu-place")
                .absolute()
                .top_0()
                .left(size_px(MENU_MARGIN))
                .right(size_px(MENU_MARGIN))
                .justify_center()
                .child(styled(self.mega_panel(ui, tr, s, cx))),
            side => {
                let menu = self.render_menu(false, ui, tr, s, cx);
                // As tall as the space between the top and the bottom margin:
                // the docked panel's full height ignored the margin, and the
                // panel touched the bottom of the window (28/11/2026).
                let panel = Self::menu_panel(menu, self.full_menu_width(s), false, &p);
                let place = div()
                    .id("floating-menu-place")
                    .absolute()
                    .top_0()
                    .bottom(size_px(MENU_MARGIN))
                    .child(styled(panel));
                if side == MenuPosition::Right {
                    place.right(size_px(MENU_MARGIN))
                } else {
                    place.left(size_px(MENU_MARGIN))
                }
            }
        };

        // With Minimal animations it only fades: nothing moves.
        let distance = if m.full() {
            crate::motion::FLOATING_MENU_SLIDE
        } else {
            0.
        };
        let panel = match m.level {
            AnimationLevel::Off => panel.into_any_element(),
            _ => panel
                .with_animation(
                    "floating-menu-in",
                    Animation::new(m.pick(crate::motion::FLOATING_MENU_MS))
                        .with_easing(crate::motion::ease_out_strong),
                    move |panel, t| {
                        let slide = distance * (1. - t);
                        let panel = panel.opacity(t);
                        match position {
                            MenuPosition::Left => panel.left(size_px(MENU_MARGIN - slide)),
                            MenuPosition::Right => panel.right(size_px(MENU_MARGIN - slide)),
                            MenuPosition::Top => panel.top(size_px(-slide)),
                        }
                    },
                )
                .into_any_element(),
        };
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                div()
                    .id("menu-backdrop")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    // Catches clicks only: a translucent layer over shadows leaves
                    // see-through pixels in this GPUI version.
                    .occlude()
                    .on_click(
                        cx.listener(|this, _: &ClickEvent, _, cx| this.set_floating(false, cx)),
                    ),
            )
            .child(panel)
            .into_any_element()
    }

    /// Floating style, menu closed: touching that edge of the window opens it.
    /// At the top a wide band around the handle opens it, not the whole edge,
    /// so reaching for the title bar's corners does not. The handle follows
    /// the settings (size, or hidden: the band still opens the menu).
    fn edge_opener(
        &self,
        position: MenuPosition,
        handle: afla_core::settings::MenuHandle,
        p: &Palette,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = cx.listener(|this, hovered: &bool, _, cx| {
            if *hovered {
                this.open_floating(cx);
            }
        });
        let length = handle.length();
        let bar = |long: f32| div().rounded_full().bg(p.border_strong).w(px(long));
        match position {
            MenuPosition::Top => div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(EDGE_WIDTH + 6.))
                .flex()
                .justify_center()
                .child(
                    div()
                        .id("menu-edge")
                        .w(relative(0.4))
                        .min_w(px(260.))
                        .h_full()
                        .flex()
                        .justify_center()
                        .on_hover(open)
                        .when_some(length, |band, long| {
                            band.child(bar(long).mt(px(3.)).h(px(4.)))
                        }),
                )
                .into_any_element(),
            side => {
                let right = side == MenuPosition::Right;
                v_flex()
                    .id("menu-edge")
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .w(px(EDGE_WIDTH))
                    .justify_center()
                    .map(|strip| {
                        if right {
                            strip.right_0().items_end()
                        } else {
                            strip.left_0().items_start()
                        }
                    })
                    .on_hover(open)
                    .when_some(length, |strip, long| {
                        strip.child(
                            bar(4.)
                                .h(px(long))
                                .map(|h| if right { h.mr(px(3.)) } else { h.ml(px(3.)) }),
                        )
                    })
                    .into_any_element()
            }
        }
    }

    /// Closes the floating menu once the mouse, after entering it, moves well
    /// away from it. Working from the mouse position (not hover) means the panel
    /// sliding in under the cursor can't close and reopen it in a loop.
    fn floating_tracker(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let this = cx.entity().downgrade();
        let bounds = self.floating_bounds.clone();
        let entered = self.floating_entered.clone();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let this = this.clone();
                let bounds = bounds.clone();
                let entered = entered.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let Some(area) = bounds.get() else {
                        return;
                    };
                    let slack = px(FLOATING_SLACK);
                    let at = event.position;
                    let near = at.x >= area.left() - slack
                        && at.x <= area.right() + slack
                        && at.y >= area.top() - slack
                        && at.y <= area.bottom() + slack;
                    if near {
                        entered.set(true);
                    } else if entered.get() {
                        let _ = this.update(cx, |app, cx| app.set_floating(false, cx));
                    }
                });
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::{TOP_ICON_WIDTH, TOP_SIDE_WIDTH, TopFit};

    #[test]
    fn the_top_menu_drops_arrows_then_names_as_it_narrows() {
        let whole = 900. + 2. * TOP_SIDE_WIDTH;
        assert_eq!(TopFit::of(whole, 900., 147.), TopFit::Whole);
        assert_eq!(TopFit::of(whole - 1., 900., 147.), TopFit::Names);
        let names = 900. - 147. + 2. * TOP_ICON_WIDTH;
        assert_eq!(TopFit::of(names, 900., 147.), TopFit::Names);
        assert_eq!(TopFit::of(names - 1., 900., 147.), TopFit::Icons);
    }
}
