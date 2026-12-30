//! The home page, kept to the essentials: a greeting for the time of day with the
//! user's name and the search box in the middle. Top left the downloads; top
//! right, the latest notifications. Bottom left "Support", with the donation
//! heart and the GitHub star, which asks for support after a short while;
//! bottom right "Discord", with a button that offers help after a minute. Each
//! visit it comes in with a short, quiet motion. What it shows is chosen with
//! the three dots at the bottom, or hidden with a right click. It never scrolls:
//! what doesn't fit in the window shrinks or steps aside (`HomeRoom`).

use crate::widgets::SafeTooltip as _;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use afla_core::home::{DayPart, HomeRoom, HomeSection, LOGO_GAP, LOGO_RATIO, LogoFit};
use afla_core::settings::{Language, Settings};
use chrono::{Datelike, Local};
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::assets::{DISCORD_ICON, STAR_ICON};
use crate::downloads::{self, DownloadState};
use crate::i18n::Tr;
use crate::links;
use crate::motion::{HEART_MS, Motion, PRESS_HOLD_MS, SPIN_MS, STAR_SHINE_MS};
use crate::notifications;
use crate::pages::Page;
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, ClickHandler, GlowKind, MONO, R_PANEL, R_TILE, Rest, STAR, STAR_INK, Tone, Ui,
    badge, button, eyebrow, glow, icon_badge, icon_button, size_px, small_button, text_px,
    usage_bar,
};

/// Height of the search box in the middle (pixels at 100% text).
pub const SEARCH_HEIGHT: f32 = 52.;
/// Width of the search box in the middle.
const SEARCH_WIDTH: f32 = 600.;
/// On a page lower than this (pixels at 100% text) the corners keep only their
/// titles, without their lists.
const SHORT_PAGE: f32 = 540.;
/// Room kept for the buttons at the bottom (pixels at 100% text).
const BOTTOM_ROW: f32 = 88.;
/// The three dots and the space around them: the middle is clear of the
/// buttons on its sides.
const BOTTOM_MARGIN: f32 = 44.;
/// The same with a hint open above them, when it can't stay beside the advice.
const HINT_ROW: f32 = 224.;
/// The night reminder and the space under it.
const NIGHT_ROW: f32 = 76.;
/// The page's margin beside a hint, and the space between it and the advice.
const HINT_MARGIN: f32 = 24. + 16.;
/// The widest a hint is.
const HINT_WIDTH: f32 = 330.;
/// Under this a hint would be a column of single words.
const HINT_MIN_WIDTH: f32 = 200.;
/// Width of the corner widgets (downloads, notifications).
const CORNER_WIDTH: f32 = 300.;

/// Height (pixels at 100% text) the logo's space has with the floating menu,
/// whatever the menu is now (`page_height`: the page's height with the floating
/// menu, from the window); 0 before the greeting is first measured. Only from
/// what does not change with the menu style or the logo (the window, the
/// greeting, the search), so the logo keeps its size from the very first frame.
fn floating_logo_height(measures: &HomeMeasures, page_height: f32, factor: f32) -> f32 {
    let Some(greeting) = measures.greeting.get() else {
        return 0.;
    };
    let search = measures
        .search
        .get()
        .map_or(0., |search| f32::from(search.size.height) / factor);
    // The search sits in the middle: the column above it is half of the rest.
    (page_height - search) / 2. - 2. * LOGO_GAP - f32::from(greeting.size.height) / factor
}
/// The least height of the corner widgets.
const CORNER_MIN_HEIGHT: f32 = 72.;
/// The notifications grow down to this height, then scroll.
const NOTIFICATIONS_MAX_HEIGHT: f32 = 320.;
/// The list never gets shorter than about one notification.
const NOTIFICATIONS_MIN_HEIGHT: f32 = 76.;

/// What the home page shows, gathered by the app.
pub struct HomeData {
    /// The name from the profile, when the user set one.
    pub name: Option<String>,
    /// The search box in the middle, closed or open (the app draws it); `None`
    /// when it is turned off.
    pub search: Option<AnyElement>,
    /// The box with the advice, under the search; `None` when it is turned off.
    pub advice: Option<AnyElement>,
    /// The Discord button is offering help.
    pub help_hint: bool,
    /// The donation heart is asking for support.
    pub support_hint: bool,
    /// The heart or the star was pressed: the thanks are in the place of that
    /// request.
    pub thanks: Option<CornerButton>,
    /// The button just pressed at the bottom, and how far its motion is (0-1).
    pub pressed: Option<(CornerButton, f32)>,
    /// The bell was clicked here: the notifications widget glows.
    pub notifications_lit: bool,
    /// Local hour (0-23), for the greeting.
    pub hour: u32,
    /// The first-run setup is open over the page: the middle stays empty, and
    /// the greeting arrives when the setup ends.
    pub setup: bool,
    /// Where the greeting and the notifications list were drawn last.
    pub measures: Rc<HomeMeasures>,
    /// The page's height with the floating menu (pixels at 100% text), from
    /// the window: the logo keeps the size it has with the floating menu.
    pub page_height: f32,
}

/// Where parts of the home page were last drawn (window coordinates):
/// - when the greeting reaches under the notifications, their list stops above
///   it instead of covering it;
/// - when the greeting would reach under a corner widget anyway, the column
///   above the search grows just enough to bring it below (`column_min`);
/// - the space left for the logo decides how large it is drawn.
#[derive(Default)]
pub struct HomeMeasures {
    page: Cell<Option<Bounds<Pixels>>>,
    greeting: Cell<Option<Bounds<Pixels>>>,
    list: Cell<Option<Bounds<Pixels>>>,
    logo: Cell<Option<Bounds<Pixels>>>,
    /// "Good evening Name" alone, as wide as its text.
    title: Cell<Option<Bounds<Pixels>>>,
    /// The column above the search.
    column: Cell<Option<Bounds<Pixels>>>,
    /// Top left: the downloads card.
    left: Cell<Option<Bounds<Pixels>>>,
    /// Top right: the notifications card.
    notifications: Cell<Option<Bounds<Pixels>>>,
    /// The search box under the greeting.
    search: Cell<Option<Bounds<Pixels>>>,
}

impl HomeMeasures {
    /// Everything that is not the sky.
    pub fn all(&self) -> Vec<Bounds<Pixels>> {
        let more = [&self.logo, &self.search, &self.left, &self.notifications];
        let more = more.into_iter().filter_map(Cell::get);
        self.quiet().into_iter().chain(more).collect()
    }

    /// The words that stand on the page itself, without a card.
    pub fn quiet(&self) -> Vec<Bounds<Pixels>> {
        // The date stands over the greeting, the link to the profile under it.
        let around = px(46.);
        self.title
            .get()
            .map(|title| Bounds {
                origin: point(title.origin.x, title.origin.y - around),
                size: size(title.size.width, title.size.height + around * 2.),
            })
            .into_iter()
            .collect()
    }
}

/// Space kept between a corner widget and the greeting under it.
const CORNER_CLEARANCE: f32 = 16.;

/// How tall the column above the search must at least be (window pixels) so
/// the greeting does not run under a corner widget it is as wide as; 0 when
/// there is room. With room, the search stays exactly in the middle; without,
/// it moves down only as much as needed. The result does not depend on where
/// the column ended on the last frame, so the page settles at once.
fn column_min(measures: &HomeMeasures, factor: f32) -> f32 {
    let (Some(column), Some(greeting), Some(title)) = (
        measures.column.get(),
        measures.greeting.get(),
        measures.title.get(),
    ) else {
        return 0.;
    };
    let mut lowest: Option<Pixels> = None;
    if let Some(left) = measures.left.get()
        && title.left() < left.right()
    {
        lowest = lowest.max(Some(left.bottom()));
    }
    if let Some(card) = measures.notifications.get()
        && title.right() > card.left()
    {
        // The list shrinks to stay above the greeting, down to about one notification.
        let bottom = match measures.list.get() {
            Some(list) => card
                .bottom()
                .min(card.bottom() - list.size.height + px(NOTIFICATIONS_MIN_HEIGHT * factor)),
            None => card.bottom(),
        };
        lowest = lowest.max(Some(bottom));
    }
    let Some(lowest) = lowest else {
        return 0.;
    };
    let overlap = f32::from(lowest - greeting.top()) + CORNER_CLEARANCE * factor;
    (f32::from(column.size.height) + overlap).max(0.)
}

/// Records the bounds of the element it is put in (absolutely, over it); a
/// change draws the window again, so the next frame uses it.
fn measure(
    measures: &Rc<HomeMeasures>,
    slot: fn(&HomeMeasures) -> &Cell<Option<Bounds<Pixels>>>,
) -> impl IntoElement {
    let measures = measures.clone();
    canvas(
        move |bounds, window, _| {
            let cell = slot(&measures);
            if cell.get() != Some(bounds) {
                cell.set(Some(bounds));
                crate::widgets::redraw_after(window);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub fn render(
    data: HomeData,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let options = s.home;
    let part = DayPart::of(data.hour);

    let factor = s.text_factor();
    let page = data.measures.page.get();
    // Pixels at 100% text, as the sizes in this file.
    let tall = page.map_or(data.page_height, |page| {
        f32::from(page.size.height) / factor
    });
    let wide = page.map_or(f32::MAX, |page| f32::from(page.size.width) / factor);
    let lists = tall >= SHORT_PAGE;

    // Top left: the downloads. Top right: the latest notifications.
    let downloads = options.downloads.then(|| {
        hideable(
            HomeSection::Downloads,
            downloads_widget(lists, ui, tr, cx),
            cx,
        )
        .relative()
        .child(measure(&data.measures, |m| &m.left))
    });
    // The corners are measured outside their entrance motion, where they end up.
    let notifications = options.notifications.then(|| {
        let card = notifications_widget(
            data.notifications_lit,
            &data.measures,
            factor,
            lists,
            ui,
            tr,
            cx,
        );
        hideable(HomeSection::Notifications, card, cx)
            .relative()
            .child(measure(&data.measures, |m| &m.notifications))
    });
    if !options.notifications {
        data.measures.notifications.set(None);
    }
    if !options.downloads {
        data.measures.left.set(None);
    }
    let top = h_flex()
        .w_full()
        .flex_shrink_0()
        .flex_wrap()
        .gap_4()
        .items_start()
        .justify_between()
        .child(downloads.unwrap_or_else(div))
        .child(notifications.unwrap_or_else(div));

    // Middle: greeting, the search box, the night reminder.
    let night = (part == DayPart::Night && options.night_notice)
        .then(|| hideable(HomeSection::Night, night_notice(&ui.p, tr), cx));
    let search = data.search.map(|search| {
        div()
            .w_full()
            .max_w(size_px(SEARCH_WIDTH))
            .child(search)
            .into_any_element()
    });
    // The hints above the bottom buttons stay beside the advice; where they
    // don't fit there, the advice ends above them.
    let asking = options.donate && data.support_hint && options.support_hint;
    let mut left_hint = data.thanks.is_some() || asking;
    let mut helping = options.discord && data.help_hint && options.help_hint;
    let beside = (wide - SEARCH_WIDTH) / 2. - HINT_MARGIN;
    let narrow = beside < HINT_MIN_WIDTH;
    // Over the advice's place they only have to leave room for each other.
    let hint_width = if narrow {
        (wide - 2. * HINT_MARGIN) / 2.
    } else {
        beside
    };
    let hint_width = size_px(hint_width.clamp(HINT_MIN_WIDTH, HINT_WIDTH));
    // How the height is shared: the logo shrinks, then the advice steps aside.
    let height = |slot: &Cell<Option<Bounds<Pixels>>>| {
        slot.get()
            .map_or(0., |area| f32::from(area.size.height) / factor)
    };
    let floating = floating_logo_height(&data.measures, data.page_height, factor);
    let mut room = HomeRoom {
        page: tall,
        search: height(&data.measures.search),
        greeting: height(&data.measures.greeting),
        corners: column_min(&data.measures, factor) / factor,
        logo: floating.min(afla_core::home::LOGO_MAX_HEIGHT),
        night: if night.is_some() { NIGHT_ROW } else { 0. },
        foot: if narrow { BOTTOM_ROW } else { BOTTOM_MARGIN },
        advice: data.advice.is_some(),
    };
    if narrow && (left_hint || helping) {
        if room.fits(HINT_ROW) {
            room.foot = HINT_ROW;
        } else {
            // They would cover the search: the lit button calls alone.
            (left_hint, helping) = (false, false);
        }
    }
    let share = room.share();
    let night = night.filter(|_| share.night);
    let advice = data.advice.zip(share.advice).map(|(advice, tall)| {
        let p = &ui.p;
        let list = div().max_h(size_px(tall)).child(advice);
        let list = crate::app::scroll_list("home-advice-list", list, 0., cx);
        hideable(HomeSection::Advice, list, cx)
            .w_full()
            .max_w(size_px(SEARCH_WIDTH))
            .flex_shrink_0()
            .overflow_hidden()
            .rounded(px(R_PANEL))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .shadow(p.card_shadow())
            .children(crate::party::dress::on_card(p))
    });
    // The logo goes in what is left of the space above the greeting (in the
    // flow, so it never ends up under the text), keeping clear of the corner
    // widgets sideways. Its size comes from where that space was last measured:
    // the full logo up to 320 px, the wings and the "A" alone when the full one
    // would be too small to read, nothing when even they do not fit.
    // With the menu docked at the top the page is shorter than with the floating
    // menu, and the logo would shrink; it keeps the floating size instead (the
    // user's choice, 27/11/2026) while the page has room for it, and the search
    // moves down as much as needed.
    let fit = data.measures.logo.get().map_or(LogoFit::Hidden, |space| {
        // From the window's height, never from the space left above the
        // greeting: the column grows to fit the logo, so that measure would
        // keep any size it once had.
        let height = if floating > 0. {
            share.logo
        } else {
            f32::from(space.size.height) / factor
        };
        LogoFit::for_space(
            f32::from(space.size.width) / factor - 2. * (CORNER_WIDTH + 48.),
            height,
        )
    });

    let picture = match fit {
        LogoFit::Full(height) => Some(
            img(crate::app::home_logo())
                .w(size_px(height * LOGO_RATIO))
                .h(size_px(height))
                .object_fit(ObjectFit::Contain),
        ),
        // The square picture cropped to its middle half: the wings and the "A".
        LogoFit::Emblem(height) => Some(
            img(crate::app::emblem())
                .w(size_px(height * 2.))
                .h(size_px(height))
                .object_fit(ObjectFit::Cover),
        ),
        LogoFit::Hidden => None,
    };
    let logo = div()
        .relative()
        .flex_1()
        .flex_basis(px(0.))
        .min_h_0()
        .w_full()
        .child(measure(&data.measures, |m| &m.logo))
        .when_some(picture, |space, picture| {
            space.child(
                h_flex()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .right_0()
                    .justify_center()
                    .child(picture),
            )
        })
        .into_any_element();
    // The search box stays exactly in the middle of the page: the space above
    // and below it is shared equally. Above it, from the bottom up: the date
    // and the greeting, and the logo in the space that is left; under it, the
    // night reminder. The corners float over the page, so a long list of
    // notifications never pushes anything down.
    let middle = v_flex()
        .flex_1()
        .w_full()
        .relative()
        .items_center()
        .when(!data.setup, |column| {
            column
                .child(
                    // As tall as the space under the search, unless the greeting
                    // would run under a corner (`column_min`). Before, the logo
                    // and the greeting, taller than half the page, pushed the
                    // search 115 px down at 1536 x 864. The padding sits on the
                    // inner box so it never makes this one taller.
                    v_flex()
                        .relative()
                        .flex_1()
                        .flex_basis(px(0.))
                        .min_h(size_px(share.above))
                        .w_full()
                        .child(measure(&data.measures, |m| &m.column))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .items_center()
                                .justify_end()
                                .gap(size_px(LOGO_GAP))
                                .pb(size_px(LOGO_GAP))
                                .child(logo)
                                .child(
                                    div()
                                        .relative()
                                        .flex_shrink_0()
                                        // The page width, so a long name wraps.
                                        .w_full()
                                        .child(greeting(
                                            data.name.as_deref(),
                                            part,
                                            &ui.p,
                                            tr,
                                            s,
                                            &data.measures,
                                            ui,
                                            cx,
                                        ))
                                        .child(measure(&data.measures, |m| &m.greeting)),
                                ),
                        ),
                )
                .when_some(search, |column, search| {
                    column.child(
                        div()
                            .relative()
                            .w_full()
                            .flex()
                            .justify_center()
                            .child(search)
                            .child(measure(&data.measures, |m| &m.search)),
                    )
                })
                // Under the search: the advice and the night reminder. They sit
                // in the lower half, so they never push the search up or down
                // (the padding is on the inner box, as above), and end above
                // the buttons at the bottom.
                .child(
                    v_flex().flex_1().flex_basis(px(0.)).w_full().child(
                        v_flex()
                            .w_full()
                            .flex_shrink_0()
                            .items_center()
                            .gap_3()
                            .px_6()
                            .pt(size_px(afla_core::home::UNDER_SEARCH))
                            .children(night)
                            .children(advice),
                    ),
                )
        });

    // Bottom left: the heart and the star under "Support", with the request for
    // support above them after a while. Bottom right: Discord, with the help
    // hint above it.
    let pressed = |which| {
        let now = data.pressed.filter(|(button, _)| *button == which);
        now.map(|(_, part)| part)
    };
    let left_hint = left_hint.then(|| {
        let hint = match data.thanks {
            Some(which) => crate::thanks::card(which, ui, tr, cx),
            None => support_bubble(ui, tr, cx),
        };
        div().max_w(hint_width).child(hint)
    });
    let heart = options.donate.then(|| {
        let tip = soon(tr.donate, links::DONATE, tr);
        let lit = pressed(CornerButton::Heart);
        corner_button("home-donate", CornerButton::Heart, tip, lit, asking, ui, cx)
    });
    let star = links::GITHUB.filter(|_| options.star).map(|_| {
        let tip = tr.star_label.into();
        let lit = pressed(CornerButton::Star);
        corner_button("home-star", CornerButton::Star, tip, lit, asking, ui, cx)
    });
    // The buttons beside their name.
    let named = |name: &'static str| {
        h_flex()
            .gap_1p5()
            .items_center()
            .pl_4()
            .pr_1p5()
            .py_1p5()
            .rounded(px(R_PANEL))
            .bg(ui.p.surface)
            .border_1()
            .border_color(ui.p.border)
            .shadow(ui.p.card_shadow())
            .child(
                div()
                    .mr_1p5()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
    };
    let support = (heart.is_some() || star.is_some()).then(|| {
        let group = named(tr.donate).children(heart).children(star);
        hideable(HomeSection::Support, group, cx)
    });
    let discord = options.discord.then(|| {
        let tip = soon(tr.discord_tooltip, links::DISCORD, tr);
        let lit = pressed(CornerButton::Discord);
        let button = corner_button(
            "home-discord",
            CornerButton::Discord,
            tip,
            lit,
            data.help_hint,
            ui,
            cx,
        );
        hideable(HomeSection::Discord, named("Discord").child(button), cx)
    });
    let hint = helping.then(|| div().max_w(hint_width).child(help_bubble(ui, tr, cx)));
    let customize = options_dots(tr, &ui.p, cx);
    let bottom = h_flex()
        .w_full()
        .items_end()
        .justify_between()
        .gap_4()
        .child(
            v_flex()
                .gap_3()
                .items_start()
                .children(left_hint)
                .children(support),
        )
        .child(
            v_flex()
                .gap_3()
                .items_end()
                .children(hint)
                .children(discord),
        );
    v_flex()
        .id("home")
        .relative()
        .size_full()
        .overflow_hidden()
        .child(measure(&data.measures, |m| &m.page))
        .child(middle)
        .child(div().absolute().top_0().left_0().right_0().p_6().child(top))
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .p_6()
                .child(bottom),
        )
        .child(
            h_flex()
                .absolute()
                .bottom(size_px(10.))
                .left_0()
                .w_full()
                .justify_center()
                .child(customize),
        )
        .into_any_element()
}

/// Three small dots that open what the page shows.
fn options_dots(tr: &'static Tr, p: &Palette, cx: &mut Context<AflaApp>) -> impl IntoElement {
    const KEY: &str = "home-options";
    let (rest, lit) = (p.muted, p.accent);
    let name = crate::i18n::transfer::HOME_OPTIONS[tr.at()];
    h_flex()
        .id(KEY)
        .group(KEY)
        .role(Role::Button)
        .aria_label(name)
        .w(size_px(44.))
        .h(size_px(24.))
        .gap(size_px(5.))
        .items_center()
        .justify_center()
        .cursor_pointer()
        .safe_tooltip(cx, move |window, cx| Tooltip::new(name).build(window, cx))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.open_page_options(crate::page_options::PageOptions::Home, cx)
        }))
        .children((0..3).map(|_| {
            div()
                .size(size_px(4.))
                .rounded_full()
                .bg(rest)
                .group_hover(KEY, move |dot| dot.bg(lit))
        }))
}

/// A right click on `section` opens the menu that hides it.
pub(crate) fn hideable(
    section: HomeSection,
    part: impl IntoElement,
    cx: &mut Context<AflaApp>,
) -> Div {
    div().child(part).on_mouse_down(
        MouseButton::Right,
        cx.listener(move |this, event: &MouseDownEvent, _, cx| {
            this.home_menu = Some((event.position, section));
            cx.notify();
            cx.stop_propagation();
        }),
    )
}

/// The menu of a right click on a part of the page.
pub fn section_menu(
    app: &AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let (position, section) = app.home_menu?;
    let at = tr.at();
    let name = match section {
        HomeSection::Notifications => tr.notifications_title,
        HomeSection::Downloads => tr.downloads_title,
        HomeSection::Advice => crate::i18n::advice::TITLE[at],
        HomeSection::Search => tr.home_opt_search,
        HomeSection::Night => tr.home_opt_night,
        HomeSection::Support => tr.donate,
        HomeSection::Discord => tr.home_opt_discord,
    };
    let hide = crate::widgets::menu_row(
        "home-menu-hide",
        IconName::EyeOff,
        crate::i18n::graphics::HIDE[at],
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            this.home_menu = None;
            settings_store::update(cx, |s| s.home.hide(section));
            cx.notify();
        }),
        ui,
        cx,
    );
    let options = crate::widgets::menu_row(
        "home-menu-options",
        IconName::SlidersHorizontal,
        crate::i18n::transfer::HOME_OPTIONS[at],
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.home_menu = None;
            this.open_page_options(crate::page_options::PageOptions::Home, cx)
        }),
        ui,
        cx,
    );
    let close = |this: &mut AflaApp| this.home_menu = None;
    let rows = vec![hide, options];
    let p = &ui.p;
    Some(crate::widgets::context_menu(
        position,
        230.,
        Some(name.into()),
        rows,
        close,
        window,
        p,
        cx,
    ))
}

/// The date, then "Good evening Name" (the name in red). With no name yet:
/// "Good evening AFLA TWEAKS USER" and a link to create the profile.
#[allow(clippy::too_many_arguments)]
fn greeting(
    name: Option<&str>,
    part: DayPart,
    p: &Palette,
    tr: &'static Tr,
    s: Settings,
    measures: &Rc<HomeMeasures>,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> Div {
    let now = Local::now();
    let hello = match part {
        DayPart::Morning => tr.greeting_morning,
        DayPart::Afternoon => tr.greeting_afternoon,
        DayPart::Evening => tr.greeting_evening,
        DayPart::Night => tr.greeting_night,
    };
    let weekday = tr.weekdays[now.weekday().num_days_from_monday() as usize];
    let month = tr.months[now.month0() as usize];
    let date = match s.language {
        Language::It => format!("{weekday} {} {month}", now.day()),
        Language::En => format!("{weekday}, {month} {}", now.day()),
    };
    // One text with the name in red, so a long name wraps like words do.
    let size = 46.;
    let text = format!("{hello} {}", name.unwrap_or("AFLA TWEAKS USER"));
    let name_start = hello.len() + 1;
    let red = HighlightStyle {
        color: Some(p.accent),
        ..Default::default()
    };
    // As wide as its text, and measured: only a corner it is as wide as can be
    // in its way. A long name wraps like words do at the page width, less its
    // margins. That width is given in pixels, from the last frame: here GPUI
    // lays the text out on one line when the limit is only a percentage.
    let max_width = measures
        .column
        .get()
        .map(|column| column.size.width - px(48. * s.text_factor()));
    let title = h_flex().w_full().justify_center().child(
        div()
            .relative()
            .min_w_0()
            .when_some(max_width, |title, width| title.max_w(width))
            .text_center()
            .text_size(text_px(size))
            .line_height(text_px(size + 10.))
            .font_weight(FontWeight::EXTRA_BOLD)
            .child(StyledText::new(text.clone()).with_highlights([(name_start..text.len(), red)]))
            .child(measure(measures, |m| &m.title)),
    );
    let link = name.is_none().then(|| {
        div()
            .child(button(
                "home-create-profile",
                format!("{} →", tr.create_profile_link),
                Some(IconName::UserRound),
                ButtonKind::Link,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_profile_editor(window, cx)
                }),
                ui,
                cx,
            ))
            .into_any_element()
    });
    v_flex()
        .w_full()
        .items_center()
        .gap_2()
        .child(div().child(eyebrow(&date, p)).into_any_element())
        .child(title.into_any_element())
        .when_some(link, |column, link| column.child(link))
        .children(crate::party::options::on_home(ui, s, cx))
}

/// At night: tiredness makes mistakes easier, so system changes can wait.
fn night_notice(p: &Palette, tr: &'static Tr) -> Div {
    h_flex()
        .max_w(size_px(SEARCH_WIDTH))
        .gap_3()
        .items_center()
        .px_4()
        .py_3()
        .rounded(px(R_TILE))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(
            Icon::new(IconName::MoonStar)
                .size(size_px(18.))
                .text_color(p.accent),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .text_color(p.muted)
                .child(tr.night_notice),
        )
}

/// The big search box in the middle, before it is opened. A click opens the
/// search right here (the app draws the field in its place).
pub fn search_box(
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let key = "home-search-box";
    let lit = ui.hover.is(key);
    let field = h_flex()
        .id(key)
        .w_full()
        .h(size_px(SEARCH_HEIGHT))
        .px_5()
        .gap_3()
        .items_center()
        .rounded(px(R_PANEL))
        .border_1()
        .cursor_pointer()
        .on_click(on_click)
        .child(
            Icon::new(IconName::Search)
                .size(size_px(18.))
                .text_color(if lit { p.accent } else { p.dim }),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_base()
                .text_color(p.dim)
                .child(tr.home_search),
        )
        .child(key_cap(
            settings_store::settings(cx).shortcuts.search.label(),
            &p,
        ));
    let rest = Rest {
        bg: p.surface,
        border: p.border_strong,
        shadow: p.card_shadow(),
    };
    glow(field, key, GlowKind::Control, rest, ui, cx)
}

/// A keyboard shortcut drawn as a small key cap.
pub fn key_cap(keys: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .px_2()
        .py(px(2.))
        .rounded(px(6.))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .font_family(MONO)
        .text_size(text_px(11.))
        .text_color(p.dim)
        .child(keys.into())
}

/// Key of the notifications widget: the bell in the title bar makes it glow
/// on the home page instead of opening its panel.
pub const NOTIFICATIONS_KEY: &str = "home-notifications";

/// Top right: the notifications themselves, newest first, as in the bell's
/// panel (a click marks one read and opens what it is about). The widget grows
/// down as they arrive; with many, the list scrolls (wheel or scrollbar).
fn notifications_widget(
    lit: bool,
    measures: &Rc<HomeMeasures>,
    text_factor: f32,
    list: bool,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let shown = notifications::shown(cx, m);
    let unread = notifications::unread(cx);
    let pro = settings_store::settings(cx).mode == afla_core::settings::UiMode::Pro;
    // A wide font leaves no room for both on a line: the button goes under.
    let header = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(icon_badge(IconName::Bell, p.accent, 34., &p))
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(64.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.notifications_title),
                )
                .when(shown.is_empty(), |column| {
                    column.child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child(tr.no_notifications),
                    )
                }),
        )
        .when(unread > 0, |header| {
            header.child(small_button(
                "home-notifications-read",
                tr.mark_all_read,
                Some(IconName::CheckCheck),
                ButtonKind::Ghost,
                |_, _, cx| notifications::mark_all_read(cx),
                ui,
                cx,
            ))
        });
    let list = list && !shown.is_empty();
    if !list {
        measures.list.set(None);
    }
    let body = list.then(|| {
        let mut rows = v_flex().gap_0p5().pr_3();
        for (item, gone) in &shown {
            let (icon, title, text) = notifications::describe(&item.kind, tr, pro);
            let id = item.id;
            let opens_news = matches!(
                item.kind,
                afla_core::notifications::NotificationKind::UpdateInstalled { .. }
            );
            let opens_backup = matches!(
                item.kind,
                afla_core::notifications::NotificationKind::BackupDue { .. }
            );
            let opens_programs = notifications::program_notice(&item.kind);
            let key = format!("home-notification-{id}");
            let row = h_flex()
                .id(ElementId::Name(key.clone().into()))
                .px_2()
                .py_2()
                .gap_3()
                .items_start()
                .rounded(px(crate::widgets::R_CONTROL))
                .border_1()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    notifications::mark_read(cx, id);
                    if opens_news {
                        this.open_whats_new();
                    }
                    if opens_backup {
                        this.navigate(Page::Backup, cx);
                    }
                    if let Some(only_updates) = opens_programs {
                        this.open_installed_programs(only_updates, cx);
                    }
                    cx.notify();
                }))
                .child(icon_badge(icon, p.accent, 28., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_0p5()
                        .child(
                            div()
                                .text_xs()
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
                            .size(size_px(7.))
                            .rounded_full()
                            .bg(p.accent),
                    )
                });
            rows = rows.child(notifications::leaving_row(
                glow(row, key, GlowKind::Control, Rest::on(p.surface), ui, cx),
                *gone,
            ));
        }
        // Long lists stop above the greeting when it reaches under the card.
        // The greeting spans the page; its text is what may reach under the card.
        let room = match (
            measures.greeting.get(),
            measures.title.get(),
            measures.list.get(),
        ) {
            (Some(greeting), Some(title), Some(list)) if title.right() > list.left() => {
                f32::from(greeting.top() - list.top()) / text_factor - 10. - 16.
            }
            _ => f32::INFINITY,
        };
        let max_height = room.clamp(NOTIFICATIONS_MIN_HEIGHT, NOTIFICATIONS_MAX_HEIGHT);
        // The scrollbar sits in the card's right margin, clear of the rows.
        div()
            .relative()
            .child(crate::app::scroll_list(
                "home-notifications-list",
                div().max_h(size_px(max_height)).child(rows),
                10.,
                cx,
            ))
            .child(measure(measures, |m| &m.list))
    });
    let card = corner_card(&p).child(header).children(body);
    crate::widgets::flash_card(card, NOTIFICATIONS_KEY, lit, &p, m)
}

/// Top left: every download (WinGet) with its state, or a line saying there
/// are none. It isn't a button: with many downloads the list scrolls, with the
/// wheel or its scrollbar.
fn downloads_widget(
    show_list: bool,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let list = downloads::downloads(cx).to_vec();
    let active = downloads::active_count(cx);
    let header = h_flex()
        .gap_3()
        .items_center()
        .child(icon_badge(
            IconName::Download,
            if active > 0 { p.accent } else { p.dim },
            34.,
            &p,
        ))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.downloads_title),
                )
                .when(list.is_empty(), |column| {
                    column.child(div().text_xs().text_color(p.muted).child(tr.no_downloads))
                }),
        )
        .when(active > 0, |header| {
            header.child(badge(active.to_string(), Tone::Accent, &p))
        });
    let body = (show_list && !list.is_empty()).then(|| {
        let rows = v_flex()
            .gap_2()
            .pr_3()
            .children(list.into_iter().map(|download| {
                let percent = download.progress.clamp(0., 1.) * 100.;
                let color = match download.state {
                    DownloadState::Done => p.green_text,
                    DownloadState::Failed => p.danger_text,
                    _ => p.dim,
                };
                let state = download.short(tr);
                v_flex()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(download.name.clone()),
                            )
                            .child(div().text_xs().text_color(color).child(state)),
                    )
                    .when(download.state == DownloadState::Downloading, |row| {
                        row.child(usage_bar(percent, p.accent, 3., &p))
                    })
            }));
        crate::app::scroll_list(
            "home-downloads-list",
            div().max_h(size_px(150.)).child(rows),
            10.,
            cx,
        )
    });
    corner_card(&p)
        .child(header)
        .children(body)
        .into_any_element()
}

/// The frame of a corner widget.
fn corner_card(p: &Palette) -> Div {
    v_flex()
        .w(size_px(CORNER_WIDTH))
        .min_h(size_px(CORNER_MIN_HEIGHT))
        .justify_center()
        .gap_3()
        .pl_3()
        .pr_4()
        .py_2p5()
        .rounded(px(R_TILE))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadow())
        .children(crate::party::dress::on_card(p))
}

/// The buttons at the bottom, each with the page it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CornerButton {
    Heart,
    Star,
    Discord,
}

impl CornerButton {
    /// Its own color, only while pressed, and what is drawn on it.
    pub fn colors(self) -> (Hsla, Hsla) {
        let (fill, ink) = match self {
            CornerButton::Heart => (0xFF0033, 0xFFFFFF),
            CornerButton::Star => (STAR, STAR_INK),
            CornerButton::Discord => (0x5865F2, 0xFFFFFF),
        };
        (rgb(fill).into(), rgb(ink).into())
    }

    /// How long the press shows.
    fn lasts(self, m: Motion) -> std::time::Duration {
        m.ms(match self {
            _ if !m.full() => PRESS_HOLD_MS,
            CornerButton::Heart => HEART_MS,
            CornerButton::Star => STAR_SHINE_MS,
            CornerButton::Discord => SPIN_MS,
        })
    }

    pub fn url(self) -> Option<&'static str> {
        match self {
            CornerButton::Heart => links::DONATE,
            CornerButton::Star => links::GITHUB,
            CornerButton::Discord => links::DISCORD,
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            CornerButton::Heart => Icon::new(IconName::Heart),
            CornerButton::Star => Icon::empty().path(STAR_ICON),
            CornerButton::Discord => Icon::empty().path(DISCORD_ICON),
        }
    }
}

/// How far the press of a bottom button is; `None` once it is over.
pub fn press_part(
    press: Option<(CornerButton, Instant)>,
    m: Motion,
) -> Option<(CornerButton, f32)> {
    let (which, since) = press?;
    let part = since.elapsed().as_secs_f32() / which.lasts(m).as_secs_f32();
    (part < 1.).then_some((which, part))
}

/// A bottom button was pressed: it takes its color and moves, then its page
/// opens and the app says thanks (`thanks.rs`).
fn press(app: &mut AflaApp, which: CornerButton, cx: &mut Context<AflaApp>) {
    if which.url().is_none() {
        return;
    }
    app.corner_press = Some((which, Instant::now()));
    if which != CornerButton::Discord && app.support_hint {
        app.close_support_hint(cx);
    }
    let m = Motion::of(cx);
    let wait = if m.full() {
        which.lasts(m)
    } else {
        std::time::Duration::ZERO
    };
    crate::thanks::open(app, which, wait, cx);
}

/// The words over a button, with "soon" while its address isn't set.
fn soon(label: &'static str, url: Option<&str>, tr: &'static Tr) -> SharedString {
    match url {
        Some(_) => label.into(),
        None => format!("{label} · {}", tr.link_soon).into(),
    }
}

/// Slow at both ends: a turn or a passing light.
fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// One of the round buttons at the bottom: in the accent color, and in its own
/// while `pressed` (0-1). While `asking` it glows red.
pub(crate) fn corner_button(
    key: &'static str,
    which: CornerButton,
    tip: SharedString,
    pressed: Option<f32>,
    asking: bool,
    ui: &Ui,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let part = pressed.unwrap_or(0.);
    let still = !ui.m.full() || pressed.is_none();
    let (fill, ink) = which.colors();
    // The color leaves in the last part.
    let lit = pressed.map_or(0., |part| ((1. - part) / 0.15).clamp(0., 1.));
    // A beat at `at`: 1 at its strongest.
    let beat = |at: f32| smooth(1. - ((part - at) / 0.13).abs());
    let (beating, transform) = match which {
        _ if still => (0., Transformation::default()),
        CornerButton::Heart => {
            let strong = beat(0.12) + 0.6 * beat(0.32) + beat(0.6) + 0.6 * beat(0.8);
            let grown = 1. + 0.38 * strong;
            (strong, Transformation::scale(size(grown, grown)))
        }
        CornerButton::Star => {
            let grown = 1. + 0.3 * beat(0.13);
            (beat(0.13), Transformation::scale(size(grown, grown)))
        }
        CornerButton::Discord => (0., Transformation::rotate(percentage(smooth(part)))),
    };
    let element = div()
        .id(key)
        .role(Role::Button)
        .aria_label(tip.clone())
        .relative()
        .flex_shrink_0()
        .size(size_px(40.))
        .rounded(px(R_TILE))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .safe_tooltip(cx, move |window, cx| {
            Tooltip::new(tip.clone()).build(window, cx)
        })
        .when(which.url().is_some(), |button| {
            let click: ClickHandler =
                Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| press(this, which, cx)));
            button.cursor_pointer().on_click(click)
        })
        .child(
            which
                .icon()
                .size(size_px(18.))
                .text_color(p.accent.blend(ink.opacity(lit)))
                .transform(transform),
        )
        .when(which == CornerButton::Star && !still, |button| {
            button.child(shine(part))
        });
    if pressed.is_none() && asking {
        return calling(element, key, ui);
    }
    if pressed.is_none() {
        return glow(element, key, GlowKind::Control, Rest::panel(&p), ui, cx);
    }
    let mut rest = Rest::panel(&p);
    rest.bg = rest.bg.blend(fill.opacity(lit));
    rest.border = rest.border.blend(fill.opacity(lit));
    rest.shadow.push(BoxShadow {
        color: fill.opacity(0.45 * lit),
        offset: point(px(0.), px(0.)),
        blur_radius: px(12. + 14. * beating),
        spread_radius: px(0.),
        inset: false,
    });
    glow(element, key, GlowKind::CardIn(fill), rest, ui, cx)
}

/// The pressed star's light: it crosses the button once, and four sparks come
/// and go around it.
fn shine(part: f32) -> impl IntoElement {
    let paint = move |area: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
        let unit = f32::from(area.size.width) / 40.;
        let at = |x: f32, y: f32| area.origin + point(px(x * unit), px(y * unit));
        let draw = |points: &[Point<Pixels>], color: Hsla, window: &mut Window| {
            let mut path = PathBuilder::fill();
            path.add_polygon(points, true);
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        };
        let across = part / 0.45;
        if across < 1. {
            // A slanted band, kept off the round corners.
            let x = -14. + 58. * smooth(across);
            let band = [(6., 3.), (14., 3.), (6., 37.), (-2., 37.)];
            let band = band.map(|(along, y)| at((x + along).clamp(3., 37.), y));
            draw(&band, white().opacity(0.55), window);
        }
        for (x, y, round, from) in [
            (3., 5., 6., 0.1),
            (38., 9., 7.5, 0.25),
            (35., 36., 5.5, 0.4),
            (6., 34., 6.5, 0.55),
        ] {
            let age = ((part - from) / 0.4).clamp(0., 1.);
            let round = round * (age * std::f32::consts::PI).sin();
            if round < 0.3 {
                continue;
            }
            let points = [0, 1, 2, 3, 4, 5, 6, 7].map(|step| {
                let far = if step % 2 == 0 { round } else { round * 0.26 };
                let turn = step as f32 * std::f32::consts::FRAC_PI_4;
                at(x + far * turn.sin(), y - far * turn.cos())
            });
            draw(&points, rgb(0xFFF1B8).into(), window);
        }
    };
    canvas(|_, _, _| (), paint)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
}

/// Above the heart, after a short while: what supporting AFLA TWEAKS means.
/// Closed with its X.
fn support_bubble(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let close = icon_button(
        "home-support-close",
        IconName::X,
        tr.close,
        28.,
        ui.p.surface,
        Some(Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.close_support_hint(cx)
        }))),
        ui,
        cx,
    );
    hint_bubble(
        "home-support-in",
        tr.support_hint_title,
        tr.support_text,
        close,
        ui,
    )
}

/// A round corner button calling for attention: red border and tint and a red
/// glow, steady; after 2.5 s one soft pulse, then nothing keeps redrawing
/// (since 1/12/2026, after the choreograph skill: a call for attention waits a
/// few seconds and doesn't repeat; it used to pulse twice at once).
pub(crate) fn calling(element: Stateful<Div>, id: &'static str, ui: &Ui) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let strength = if p.is_dark { 0.45 } else { 0.28 };
    let lit_look = move |element: Stateful<Div>, pulse: f32| {
        let mut shadow = p.card_shadow();
        shadow.push(BoxShadow {
            color: p.accent.opacity(strength * (0.7 + 0.6 * pulse)),
            offset: point(px(0.), px(0.)),
            blur_radius: px(16. + 14. * pulse),
            spread_radius: px(0.),
            inset: false,
        });
        element
            .bg(p
                .surface
                .blend(p.accent_wash(if p.is_dark { 0.14 } else { 0.08 })))
            .border_color(p.accent)
            .shadow(shadow)
    };
    if m.off() {
        return lit_look(element, 0.).into_any_element();
    }
    use crate::motion::{HINT_PULSE_MS as PULSE_MS, HINT_WAIT_MS as WAIT_MS};
    let start = WAIT_MS / (WAIT_MS + PULSE_MS);
    element
        .with_animation(
            id,
            Animation::new(m.ms(WAIT_MS + PULSE_MS)),
            move |element, t| {
                let k = ((t - start) / (1. - start)).clamp(0., 1.);
                lit_look(element, (k * std::f32::consts::PI).sin())
            },
        )
        .into_any_element()
}

/// Above the Discord button: where to ask for help. Closed with its X.
fn help_bubble(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let close = icon_button(
        "home-help-close",
        IconName::X,
        tr.close,
        28.,
        ui.p.surface,
        Some(Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.close_help_hint(cx)
        }))),
        ui,
        cx,
    );
    hint_bubble("home-help-in", tr.help_title, tr.help_text, close, ui)
}

/// A small panel with a red edge above a corner button; it rises from it.
pub(crate) fn hint_bubble(
    id: &'static str,
    title: &'static str,
    text: &'static str,
    close: AnyElement,
    ui: &Ui,
) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let full = m.full();
    let mut shadow = p.card_shadow();
    shadow.extend(p.glow(0.25));
    let bubble = h_flex()
        .max_w(size_px(HINT_WIDTH))
        .gap_3()
        .items_start()
        .pl_4()
        .pr_2()
        .py_3()
        .rounded(px(R_TILE))
        .bg(p.surface)
        .border_1()
        .border_color(p.accent.opacity(0.55))
        .shadow(shadow)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(div().text_xs().text_color(p.muted).child(text)),
        )
        .child(close);
    if m.off() {
        return bubble.into_any_element();
    }
    bubble
        .relative()
        .with_animation(
            id,
            Animation::new(m.ms(if m.full() { 300. } else { 180. }))
                .with_easing(crate::motion::ease_out_strong),
            // With Minimal animations it only fades: nothing moves.
            move |bubble, t| {
                let from = if full { 12. } else { 0. };
                bubble.opacity(t).top(px((1. - t) * from))
            },
        )
        .into_any_element()
}
