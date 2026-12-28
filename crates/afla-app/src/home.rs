//! The home page, kept to the essentials: a greeting for the time of day with the
//! user's name and the search box in the middle. Top left, how many
//! optimizations are on and, under it, the downloads; top right, the latest
//! notifications. Bottom left the donation heart, which asks for support after
//! a short while; bottom right a Discord button that offers help after a
//! minute. Each visit it comes in with a short, quiet motion. What it shows is
//! chosen with "Options", next to Discord.

use crate::widgets::SafeTooltip as _;
use std::cell::Cell;
use std::rc::Rc;

use afla_core::home::{DayPart, LOGO_RATIO, LogoFit};
use afla_core::settings::{AnimationLevel, Language, Settings};
use afla_core::tweaks::TweakCount;
use chrono::{Datelike, Local};
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::assets::DISCORD_ICON;
use crate::downloads::{self, DownloadState};
use crate::i18n::Tr;
use crate::links;
use crate::motion::{Motion, ease_out};
use crate::notifications;
use crate::pages::Page;
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, GlowKind, MONO, R_PANEL, R_TILE, Rest, Tone, Ui, badge, button, eyebrow, glow,
    icon_badge, icon_button, scroll_frame, size_px, small_button, text_px, usage_bar,
};

/// Height of the search box in the middle (pixels at 100% text).
pub const SEARCH_HEIGHT: f32 = 52.;
/// Width of the search box in the middle.
const SEARCH_WIDTH: f32 = 600.;
/// Below this height (pixels at 100% text) the page scrolls instead of squeezing.
const MIN_HEIGHT: f32 = 480.;
/// Room kept for the buttons at the bottom (pixels at 100% text).
const BOTTOM_ROW: f32 = 84.;
/// The same with a hint open among them, when it can't stay beside the advice.
const HINT_ROW: f32 = 170.;
/// What the buttons take at the bottom left and right, a hint's gaps included.
const LEFT_BUTTONS: f32 = 88.;
const RIGHT_BUTTONS: f32 = 140.;
/// Under this a hint would be a column of single words.
const HINT_MIN_WIDTH: f32 = 200.;
/// Width of the corner widgets (optimizations, downloads, notifications).
const CORNER_WIDTH: f32 = 300.;
/// Space between the logo and the greeting, and under the greeting.
const LOGO_GAP: f32 = 26.;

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
/// Height of the optimizations counter, and the least of the other corner widgets.
const CORNER_MIN_HEIGHT: f32 = 72.;
/// The notifications grow down to this height, then scroll.
const NOTIFICATIONS_MAX_HEIGHT: f32 = 320.;
/// The list never gets shorter than about one notification.
const NOTIFICATIONS_MIN_HEIGHT: f32 = 76.;

/// What the home page shows, gathered by the app.
pub struct HomeData {
    pub tweaks: TweakCount,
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
    /// The bell was clicked here: the notifications widget glows.
    pub notifications_lit: bool,
    /// Where the counter's flame is in its 2.4 s cycle (0-1), from the clock:
    /// the app redraws it about 12 times a second, not every frame.
    pub flame: f32,
    /// Local hour (0-23), for the greeting.
    pub hour: u32,
    /// How far the counter has counted up (0-1), see `count_progress`.
    pub count: f32,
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
    greeting: Cell<Option<Bounds<Pixels>>>,
    list: Cell<Option<Bounds<Pixels>>>,
    logo: Cell<Option<Bounds<Pixels>>>,
    /// "Good evening Name" alone, as wide as its text.
    title: Cell<Option<Bounds<Pixels>>>,
    /// The column above the search.
    column: Cell<Option<Bounds<Pixels>>>,
    /// Top left: optimizations and downloads.
    left: Cell<Option<Bounds<Pixels>>>,
    /// Top right: the notifications card.
    notifications: Cell<Option<Bounds<Pixels>>>,
    /// The search box under the greeting.
    search: Cell<Option<Bounds<Pixels>>>,
    /// "Star it on GitHub", where its rocket takes off.
    star: Cell<Option<Bounds<Pixels>>>,
}

impl HomeMeasures {
    /// The middle of the top of the star button.
    pub fn pad(&self) -> Option<Point<Pixels>> {
        self.star.get().map(|star| star.top_center())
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
                window.refresh();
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

    // Top left: the optimizations, and the downloads under them. Top right: the
    // latest notifications.
    let tweaks = options.tweaks.then(|| {
        div()
            .child(tweaks_chip(data.tweaks, data.count, data.flame, ui, tr, cx))
            .into_any_element()
    });
    let downloads = options
        .downloads
        .then(|| div().child(downloads_widget(ui, tr, cx)).into_any_element());
    // The corners are measured outside their entrance motion, where they end up.
    let notifications = options.notifications.then(|| {
        div()
            .relative()
            .child(
                div()
                    .child(notifications_widget(
                        data.notifications_lit,
                        &data.measures,
                        s.text_factor(),
                        ui,
                        tr,
                        cx,
                    ))
                    .into_any_element(),
            )
            .child(measure(&data.measures, |m| &m.notifications))
            .into_any_element()
    });
    if !options.notifications {
        data.measures.notifications.set(None);
    }
    let left_shown = tweaks.is_some() || downloads.is_some();
    if !left_shown {
        data.measures.left.set(None);
    }
    let top = h_flex()
        .w_full()
        .flex_shrink_0()
        .flex_wrap()
        .gap_4()
        .items_start()
        .justify_between()
        .child(
            v_flex()
                .relative()
                .gap_3()
                .items_start()
                .when_some(tweaks, |column, tweaks| column.child(tweaks))
                .when_some(downloads, |column, downloads| column.child(downloads))
                .when(left_shown, |column| {
                    column.child(measure(&data.measures, |m| &m.left))
                }),
        )
        .child(notifications.unwrap_or_else(|| div().into_any_element()));

    // Middle: greeting, the search box, the night reminder.
    let night = (part == DayPart::Night && options.night_notice)
        .then(|| night_notice(&ui.p, tr).into_any_element());
    let search = data.search.map(|search| {
        div()
            .w_full()
            .max_w(size_px(SEARCH_WIDTH))
            .child(search)
            .into_any_element()
    });
    // The hints next to the bottom buttons stay beside the advice; where they
    // don't fit there, the advice ends above them.
    let asking = options.donate && data.support_hint && options.support_hint;
    let helping = options.discord && data.help_hint && options.help_hint;
    let beside = data.measures.search.get().filter(|_| data.advice.is_some());
    let beside = beside.map_or(f32::MAX, |page| {
        (f32::from(page.size.width) / s.text_factor() - SEARCH_WIDTH) / 2.
    });
    let (support_room, help_room) = (beside - LEFT_BUTTONS, beside - RIGHT_BUTTONS);
    let covered = asking && support_room < HINT_MIN_WIDTH || helping && help_room < HINT_MIN_WIDTH;
    let hint_room = |room: f32| {
        let fits = (HINT_MIN_WIDTH..330.).contains(&room);
        div().when(fits, |hint| hint.max_w(size_px(room)))
    };
    let advice = data.advice.map(|advice| {
        div()
            .w_full()
            .max_w(size_px(SEARCH_WIDTH))
            .flex_shrink_0()
            .child(advice)
    });
    // The logo goes in what is left of the space above the greeting (in the
    // flow, so it never ends up under the text), keeping clear of the corner
    // widgets sideways. Its size comes from where that space was last measured:
    // the full logo up to 320 px, the wings and the "A" alone when the full one
    // would be too small to read, nothing when even they do not fit.
    let factor = s.text_factor();
    // With the menu docked at the top the page is shorter than with the floating
    // menu, and the logo would shrink; it keeps the floating size instead (the
    // user's choice, 27/11/2026), and the search moves down as much as needed.
    // With the top bar the measured space is not used for the height: the
    // column grows to fit the logo, so the measure would keep any size it once had.
    let floating = floating_logo_height(&data.measures, data.page_height, factor);
    let fit = data.measures.logo.get().map_or(LogoFit::Hidden, |space| {
        // Always from the window's height, never from the space left above
        // the greeting: that one changed with the menu style and the corner
        // widgets, and the logo with it.
        let height = if floating > 0. {
            floating
        } else {
            f32::from(space.size.height) / factor
        };
        LogoFit::for_space(
            f32::from(space.size.width) / factor - 2. * (CORNER_WIDTH + 48.),
            height,
        )
    });
    // How tall the column above the search must be for that logo (window px).
    let logo_min = match (fit, data.measures.greeting.get()) {
        (LogoFit::Full(height) | LogoFit::Emblem(height), Some(greeting)) => {
            f32::from(greeting.size.height) + (height + 2. * LOGO_GAP) * factor
        }
        _ => 0.,
    };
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
                        .min_h(px(column_min(&data.measures, factor).max(logo_min)))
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
                // (the padding is on the inner box, as above); when they are
                // taller than it the page grows and scrolls. They end above
                // the buttons at the bottom.
                .child(
                    v_flex().flex_1().flex_basis(px(0.)).w_full().child(
                        v_flex()
                            .w_full()
                            .flex_shrink_0()
                            .items_center()
                            .gap_3()
                            .px_6()
                            .pt(size_px(26.))
                            .pb(size_px(if covered { HINT_ROW } else { BOTTOM_ROW }))
                            .children(night)
                            .children(advice),
                    ),
                )
        });

    // Bottom left: the donation heart, with its request for support next to it
    // after a while. Bottom right: Discord, with the help hint next to it.
    let support = asking.then(|| hint_room(support_room).child(support_bubble(ui, tr, cx)));
    let donate = options.donate.then(|| {
        div()
            .child(donate_button(asking, ui, tr, cx))
            .into_any_element()
    });
    // Not together with the request for support: one question at a time.
    let star = links::GITHUB.filter(|_| options.star && !asking).map(|_| {
        let button = crate::widgets::star_button(
            "home-star",
            tr.star_label,
            options.starred,
            Box::new(cx.listener(|this, _: &ClickEvent, _, cx| this.launch_star(cx))),
            ui,
            cx,
        );
        div()
            .relative()
            .child(button)
            .child(measure(&data.measures, |m| &m.star))
    });
    let discord = options.discord.then(|| {
        div()
            .child(discord_button(data.help_hint, ui, tr, cx))
            .into_any_element()
    });
    let hint = helping.then(|| hint_room(help_room).child(help_bubble(ui, tr, cx)));
    let customize = crate::widgets::icon_button(
        "home-options",
        IconName::SlidersHorizontal,
        crate::i18n::transfer::HOME_OPTIONS[tr.at()],
        40.,
        ui.p.background,
        Some(Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.open_page_options(crate::page_options::PageOptions::Home, cx)
        }))),
        ui,
        cx,
    );
    let bottom = {
        h_flex()
            .w_full()
            .flex_shrink_0()
            .items_end()
            .gap_3()
            .when_some(donate, |row, donate| row.child(donate))
            .when_some(support, |row, support| row.child(support))
            .when_some(star, |row, star| row.child(star))
            .child(div().flex_1())
            .when_some(hint, |row, hint| row.child(hint))
            .child(customize)
            .when_some(discord, |row, discord| row.child(discord))
    };

    let content = v_flex()
        .relative()
        .flex_shrink_0()
        .w_full()
        .min_h_full()
        .child(middle.min_h(size_px(MIN_HEIGHT)))
        .child(div().absolute().top_0().left_0().right_0().p_6().child(top))
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .p_6()
                .child(bottom),
        );
    let area = div()
        .id("home")
        .size_full()
        .overflow_y_scroll()
        .track_scroll(&ui.scroll)
        .child(content);
    scroll_frame("home", area, &ui.scroll)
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

/// How long the counter of the home page takes to count up (ms at 1x).
pub const COUNT_MS: f32 = 300.;

/// How far the counter has counted up, from 0 to 1, `elapsed` after the home
/// page appeared. It follows the clock, not an animated element, so a glow
/// under the mouse never starts it again.
pub fn count_progress(elapsed: std::time::Duration, m: Motion) -> f32 {
    if !matches!(m.level, AnimationLevel::Full | AnimationLevel::Auto) {
        return 1.;
    }
    // From the start, 300 ms (review of 1/12/2026: it was 500 ms after 80,
    // on a page opened tens of times a day).
    let duration = m.ms(COUNT_MS).as_secs_f32();
    ease_out((elapsed.as_secs_f32() / duration).clamp(0., 1.))
}

/// The bar and the icon go from grey (none on) to brand red (all on).
fn counter_color(fraction: f32, p: &Palette) -> Hsla {
    p.dim.blend(p.accent.opacity(fraction.clamp(0., 1.)))
}

/// Top left: the name with its bar under it, which fills as the count goes up
/// (grey turning red as more are on), and "6/6" on the right. With all of them
/// on, number and bar burn like a flame: only their colors move. A click opens
/// the Optimization page.
fn tweaks_chip(
    count: TweakCount,
    progress: f32,
    flame_t: f32,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let key = "home-tweaks";
    let shown = (count.on as f32 * progress).round() as usize;
    let percent = count.percent() * progress;
    let color = counter_color(percent / 100., &p);
    let complete = count.total > 0 && count.on == count.total && progress >= 1.;
    let bar = div().w_full().child(usage_bar(percent, color, 4., &p));
    let number = h_flex()
        .flex_shrink_0()
        .items_baseline()
        .child(
            div()
                .font_family(MONO)
                .text_size(text_px(22.))
                .line_height(text_px(24.))
                .font_weight(FontWeight::BOLD)
                .child(shown.to_string()),
        )
        .child(
            div()
                .font_family(MONO)
                .text_size(text_px(14.))
                .text_color(p.muted)
                .child(format!("/{}", count.total)),
        );
    let (bar, number) = if complete && !m.off() {
        // The flame: reds that flicker, from deep to the brand's to a hot tip.
        let flame = p.flame;
        let text = p.flame_text;
        let burn = move |t: f32| {
            let wave = |phase: f32, speed: f32| {
                0.5 + 0.5 * (std::f32::consts::TAU * (t * speed + phase)).sin()
            };
            let a = wave(0., 1.) * 0.7 + wave(0.3, 3.) * 0.3;
            let b = wave(0.5, 2.) * 0.6 + wave(0.1, 5.) * 0.4;
            (
                flame[0].blend(flame[1].opacity(a)),
                flame[1].blend(flame[2].opacity(b)),
                text[0].blend(text[1].opacity(a)),
            )
        };
        let (start, end, number_color) = burn(flame_t);
        let bar = div()
            .w_full()
            .h(size_px(4.))
            .rounded_full()
            .bg(linear_gradient(
                90.,
                linear_color_stop(start, 0.),
                linear_color_stop(end, 1.),
            ))
            .into_any_element();
        (bar, number.text_color(number_color).into_any_element())
    } else if complete {
        let flame = p.flame;
        let bar = div()
            .w_full()
            .h(size_px(4.))
            .rounded_full()
            .bg(linear_gradient(
                90.,
                linear_color_stop(flame[0], 0.),
                linear_color_stop(flame[2], 1.),
            ))
            .into_any_element();
        (bar, number.text_color(p.flame_text[0]).into_any_element())
    } else {
        (bar.into_any_element(), number.into_any_element())
    };
    let chip = h_flex()
        .id(key)
        .w(size_px(CORNER_WIDTH))
        .min_h(size_px(CORNER_MIN_HEIGHT))
        .gap_3()
        .items_center()
        .pl_3()
        .pr_4()
        .py_2p5()
        .rounded(px(R_TILE))
        .border_1()
        .cursor_pointer()
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.navigate(Page::Optimize, cx)))
        .child(icon_badge(
            IconName::Zap,
            if ui.hover.is(key) || complete {
                p.accent
            } else {
                color
            },
            34.,
            &p,
        ))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap(size_px(8.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.tweaks_counter),
                )
                .child(bar),
        )
        .child(number);
    glow(chip, key, GlowKind::Card, Rest::panel(&p), ui, cx)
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
    if shown.is_empty() {
        measures.list.set(None);
    }
    let body = (!shown.is_empty()).then(|| {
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

/// Top left, under the optimizations: every download (WinGet) with its state,
/// or a line saying there are none. It isn't a button: with many downloads the
/// list scrolls, with the wheel or its scrollbar.
fn downloads_widget(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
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
    let body = if list.is_empty() {
        div().into_any_element()
    } else {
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
        .into_any_element()
    };
    corner_card(&p).child(header).child(body).into_any_element()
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
}

/// Bottom left: a round heart (the donation page, when its address is set).
/// While it asks for support it glows red, like the Discord button.
fn donate_button(hint: bool, ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let key = "home-donate";
    let tip: SharedString = match links::DONATE {
        Some(_) => tr.donate.into(),
        None => format!("{} · {}", tr.donate, tr.link_soon).into(),
    };
    let heart = div()
        .id(key)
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
        .when_some(links::DONATE, |button, url| {
            button
                .cursor_pointer()
                .on_click(move |_, _, cx| cx.open_url(url))
        })
        .child(
            Icon::new(IconName::Heart)
                .size(size_px(18.))
                .text_color(p.accent),
        );
    if !hint {
        return glow(heart, key, GlowKind::Control, Rest::panel(&p), ui, cx);
    }
    calling(heart, "home-donate-pulse", ui)
}

/// Next to the heart, after a short while: what supporting AFLA TWEAKS means.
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
        -1.,
        ui,
    )
}

/// Bottom right: the Discord button. While it offers help it glows red, with
/// two soft pulses as it lights up.
fn discord_button(hint: bool, ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let key = "home-discord";
    let tip: SharedString = match links::DISCORD {
        Some(_) => tr.discord_tooltip.into(),
        None => format!("{} · {}", tr.discord_tooltip, tr.link_soon).into(),
    };
    let element = div()
        .id(key)
        .size(size_px(40.))
        .rounded(px(R_TILE))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .safe_tooltip(cx, move |window, cx| {
            Tooltip::new(tip.clone()).build(window, cx)
        })
        .when_some(links::DISCORD, |button, url| {
            button
                .cursor_pointer()
                .on_click(move |_, _, cx| cx.open_url(url))
        })
        .child(
            svg()
                .path(DISCORD_ICON)
                .size(size_px(18.))
                .text_color(p.accent),
        );
    if !hint {
        return glow(element, key, GlowKind::Control, Rest::panel(&p), ui, cx);
    }
    calling(element, "home-discord-pulse", ui)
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

/// Next to the Discord button: where to ask for help. Closed with its X.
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
    hint_bubble("home-help-in", tr.help_title, tr.help_text, close, 1., ui)
}

/// A small panel with a red edge next to a corner button; it slides in from
/// the button's side (`from` = 1 from the right, -1 from the left).
pub(crate) fn hint_bubble(
    id: &'static str,
    title: &'static str,
    text: &'static str,
    close: AnyElement,
    from: f32,
    ui: &Ui,
) -> AnyElement {
    let p = ui.p;
    let m = ui.m;
    let full = m.full();
    let mut shadow = p.card_shadow();
    shadow.extend(p.glow(0.25));
    let bubble = h_flex()
        .max_w(size_px(330.))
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
                let from = if full { from } else { 0. };
                bubble.opacity(t).left(px((1. - t) * 12. * from))
            },
        )
        .into_any_element()
}
