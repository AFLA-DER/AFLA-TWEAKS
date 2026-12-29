//! The design catalog (DESIGN-SYSTEM.md §12, archived in the private docs vault): a hidden page that draws
//! every color, text size, shape, icon, component and animation of the app with
//! the app's own code, so it can never differ from the real pages.
//!
//! Ctrl + Alt + Shift + D opens and closes it; Esc closes it too. What it
//! changes (preview theme, glow, animation level and speed) applies to this
//! page only: the user's settings are never touched. Every new look is shown
//! here before it reaches the pages (DESIGN-SYSTEM.md §1, law 1).
//!
//! Development builds only: `AFLA_DEV_CATALOG=dark|oled|light` opens it at
//! once with that preview theme, for screenshots.

use afla_core::settings::{
    ANIMATION_SPEEDS, Accent, AnimationLevel, FontChoice, Language, ThemeChoice, ViewLayout,
};
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{AflaApp, dev_env, emblem, home_logo};
use crate::assets::{DISCORD_ICON, flag_path};
use crate::i18n::settings::ACCENT;
use crate::i18n::{Tr, tr};
use crate::motion::{Motion, reveal};
use crate::pages::Page;
use crate::settings_store::{Notice, animation_level, settings};
use crate::theme::{Palette, contrast, scrollbar_thumb};
use crate::widgets::{
    ButtonKind, ClickHandler, GlowKind, Hover, MONO, Mark, R_CONTROL, R_INNER, R_PANEL, R_TILE,
    Rest, SEARCH_CLEAR_LARGE, Tone, Ui, app_icon, attention, badge, body_text, button, card,
    choice_card, dropdown, eyebrow, feature_line, flag, flash_card, floating_panel, glow, headline,
    headline_in, icon_badge, icon_button, id2, layout_choice, link_button, list_row, loading_balls,
    menu_row, menu_row_pictured, menu_row_with, moving_bar, notice_banner, page, page_header,
    page_header_with, row_text, scroll_frame, scroll_strip, search_box, section_title, segmented,
    segmented_with_colors, segmented_with_counts, segmented_with_flags, segmented_with_fonts,
    segmented_with_icons, size_px, small_button, status_line, text_field, text_px, usage_bar,
};
use crate::zoom_bar::{self, Zoom};
use gpui_kit::component::chart::{AreaChart, BarChart, LineChart, PieChart};
use gpui_kit::component::table::{Column, DataTable, TableDelegate, TableState};
use std::time::{Duration, Instant};

/// The catalog's own state: what it previews, never saved.
pub struct Catalog {
    pub open: bool,
    /// Theme the colors, components and animations are drawn in.
    theme: ThemeChoice,
    /// Strength of every glow in the preview, 0-200%.
    glow: u16,
    level: AnimationLevel,
    speed: f32,
    /// Bumped by "Replay": a new id makes every animation start again.
    replay: u32,
    /// The two live switches.
    switches: [bool; 2],
    /// The live segmented control and layout choice.
    segment: ThemeChoice,
    language: Language,
    /// The filter of the segmented control with counts.
    filter: afla_core::tweaks::TweakFilter,
    /// The live font picker.
    font: FontChoice,
    layout: ViewLayout,
    slider: Entity<SliderState>,
    field: Entity<InputState>,
    /// The fields of the proposed search boxes (36 and 52 px) and text field.
    search_small: Entity<InputState>,
    search_large: Entity<InputState>,
    name: Entity<InputState>,
    /// The live check boxes and radio buttons.
    checks: [bool; 2],
    choice: usize,
    /// The box that shows the scrollbar.
    list_scroll: ScrollHandle,
    /// The row that scrolls sideways.
    strip_scroll: ScrollHandle,
    /// The search boxes drawn in "Control sizes".
    size_small: Entity<InputState>,
    size_large: Entity<InputState>,
    /// The animations start again by themselves every few seconds.
    auto_replay: bool,
    /// When they last started: clock-driven demos count from here.
    replay_since: Instant,
    /// The demo button that glows and fades by itself, and the demo switch.
    demo_hover: Hover,
    demo_switch: bool,
    /// Made-up states of the example Optimization cards (never Windows').
    tweaks: [bool; 12],
    /// When the loading balls started moving.
    loading_since: Instant,
    /// The example table (gpui-kit's, as on the Processes page).
    table: Entity<TableState<SampleTable>>,
}

/// Rows of the example table: name, CPU %, memory MB, PID.
const SAMPLE_ROWS: [(&str, f32, u32, u32); 6] = [
    ("AFLA TWEAKS", 0.4, 96, 5120),
    ("explorer.exe", 1.1, 188, 4312),
    ("dwm.exe", 2.6, 142, 1456),
    ("SearchHost.exe", 0.0, 64, 8804),
    ("svchost.exe", 0.2, 24, 1188),
    ("RuntimeBroker.exe", 0.0, 18, 7720),
];

/// The example table's rows and columns. It sorts like the Processes page: a
/// click on a title sorts from the highest, a second click from the lowest,
/// and only the sorted column shows its arrow.
pub struct SampleTable {
    columns: Vec<Column>,
    /// The sorted column and whether from the highest.
    sort: (usize, bool),
    /// The rows of `SAMPLE_ROWS` in the order shown.
    order: Vec<usize>,
}

impl SampleTable {
    fn new(tr: &'static Tr) -> Self {
        let mut table = Self {
            columns: Vec::new(),
            sort: (1, true),
            order: (0..SAMPLE_ROWS.len()).collect(),
        };
        table.arrange(tr);
        table
    }

    /// Sorts the rows and draws the titles again, the arrow on the sorted one.
    fn arrange(&mut self, tr: &'static Tr) {
        let (column, descending) = self.sort;
        self.order.sort_by(|a, b| {
            let (a, b) = (SAMPLE_ROWS[*a], SAMPLE_ROWS[*b]);
            let order = match column {
                0 => a.0.to_lowercase().cmp(&b.0.to_lowercase()),
                1 => a.1.total_cmp(&b.1),
                2 => a.2.cmp(&b.2),
                _ => a.3.cmp(&b.3),
            };
            if descending { order.reverse() } else { order }
        });
        let [name, cpu, memory, pid] = tr.catalog_table_columns;
        self.columns = vec![
            Column::new("name", name).width(px(220.)),
            Column::new("cpu", cpu).width(px(90.)).text_right(),
            Column::new("memory", memory).width(px(110.)).text_right(),
            Column::new("pid", pid).width(px(90.)).text_right(),
        ];
    }

    fn sort_by(&mut self, col_ix: usize, cx: &App) {
        self.sort = crate::widgets::sort_clicked(self.sort, col_ix);
        self.arrange(tr(cx));
    }
}

impl TableDelegate for SampleTable {
    fn columns_count(&self, _: &App) -> usize {
        self.columns.len()
    }

    fn rows_count(&self, _: &App) -> usize {
        SAMPLE_ROWS.len()
    }

    fn column(&self, col_ix: usize, _: &App) -> Column {
        self.columns[col_ix].clone()
    }

    /// The whole title sorts with one click, as on the Processes page.
    fn render_th(
        &mut self,
        col_ix: usize,
        _: &mut Window,
        cx: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let (name, right) = self
            .columns
            .get(col_ix)
            .map(|column| (column.name.clone(), column.align == TextAlign::Right))
            .unwrap_or_default();
        let sorted = (col_ix == self.sort.0).then_some(self.sort.1);
        let p = *cx.global::<Palette>();
        div()
            .id(("catalog-column-title", col_ix))
            .w_full()
            .cursor_pointer()
            .child(crate::widgets::sort_title(name, sorted, right, &p))
            .on_click(cx.listener(move |state, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                state.delegate_mut().sort_by(col_ix, cx);
                state.refresh(cx);
                cx.notify();
            }))
    }

    fn render_td(
        &mut self,
        row_ix: usize,
        col_ix: usize,
        _: &mut Window,
        _: &mut Context<TableState<Self>>,
    ) -> impl IntoElement {
        let (name, cpu, memory, pid) = SAMPLE_ROWS[self.order[row_ix]];
        let text = match col_ix {
            0 => name.to_string(),
            1 => format!("{cpu:.1} %"),
            2 => format!("{memory} MB"),
            _ => pid.to_string(),
        };
        div()
            .w_full()
            .truncate()
            .when(col_ix > 0, |cell| cell.font_family(MONO).text_right())
            .child(text)
    }
}

/// The demo button lit and let go by the clock.
const DEMO_GLOW_KEY: &str = "catalog-demo-glow";

/// How often the animations start again by themselves, at 1x (seconds):
/// longer than the longest of them (the search highlight, 2.6 s).
const REPLAY_EVERY: f32 = 3.4;

/// The glow cursor of the catalog: 0-200%, − and + by 10 (DESIGN-SYSTEM.md §10).
fn glow_zoom(tr: &'static Tr) -> Zoom {
    Zoom {
        key: "catalog-glow",
        min: 0,
        max: 200,
        step: 10,
        unit: "%",
        label: tr.catalog_glow,
        get: |app, _| app.catalog.glow,
        set: |app, percent, window, cx| {
            app.catalog.glow = percent;
            app.catalog.slider.update(cx, |slider, cx| {
                slider.set_value(f32::from(percent), window, cx)
            });
            cx.notify();
        },
    }
}

impl Catalog {
    pub fn new(window: &mut Window, cx: &mut Context<AflaApp>) -> (Self, Vec<Subscription>) {
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(200.)
                .step(10.)
                .default_value(100.)
        });
        let field = cx.new(|cx| zoom_bar::new_field(window, cx, 100));
        let on_slide = cx.subscribe(&slider, |this: &mut AflaApp, _, event: &SliderEvent, cx| {
            let value = match event {
                SliderEvent::Change(value) | SliderEvent::Release(value) => value.end(),
            };
            this.catalog.glow = value.round() as u16;
            cx.notify();
        });
        let on_type = cx.subscribe_in(
            &field,
            window,
            |this: &mut AflaApp, field, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    zoom_bar::apply_typed(this, glow_zoom(tr(cx)), field, window, cx);
                }
            },
        );
        let t = tr(cx);
        let mut input = |placeholder: &'static str, cx: &mut Context<AflaApp>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let search_small = input(t.search_placeholder, cx);
        let search_large = input(t.home_search, cx);
        let name = input(t.catalog_field_hint, cx);
        let size_small = input(t.search_placeholder, cx);
        let size_large = input(t.home_search, cx);
        let table =
            cx.new(|cx| TableState::new(SampleTable::new(t), window, cx).row_selectable(true));
        // Typing, focus and blur change the look (red glass and edge, the X).
        let redraw = |_: &mut AflaApp,
                      _: Entity<InputState>,
                      _: &InputEvent,
                      cx: &mut Context<AflaApp>| cx.notify();
        let fields = [
            cx.subscribe(&search_small, redraw),
            cx.subscribe(&search_large, redraw),
            cx.subscribe(&name, redraw),
            cx.subscribe(&size_small, redraw),
            cx.subscribe(&size_large, redraw),
        ];
        let dev_theme = dev_env("AFLA_DEV_CATALOG").map(|theme| match theme.as_str() {
            "oled" => ThemeChoice::Oled,
            "light" => ThemeChoice::Light,
            _ => ThemeChoice::Dark,
        });
        let catalog = Self {
            open: dev_theme.is_some(),
            theme: dev_theme.unwrap_or(settings(cx).theme),
            glow: 100,
            level: dev_level().unwrap_or(AnimationLevel::Full),
            speed: settings(cx).animation_speed,
            replay: 0,
            switches: [false, true],
            segment: ThemeChoice::Dark,
            language: Language::It,
            filter: afla_core::tweaks::TweakFilter::All,
            font: FontChoice::ALL[0],
            layout: ViewLayout::List,
            slider,
            field,
            search_small,
            search_large,
            name,
            checks: [true, false],
            choice: 0,
            list_scroll: ScrollHandle::new(),
            strip_scroll: ScrollHandle::new(),
            size_small,
            size_large,
            auto_replay: dev_env("AFLA_DEV_CATALOG_LEVEL").is_none(),
            replay_since: Instant::now(),
            demo_hover: Hover::default(),
            demo_switch: false,
            tweaks: [
                false, true, true, false, true, false, true, false, false, true, true, false,
            ],
            loading_since: Instant::now(),
            table,
        };
        let mut subscriptions = vec![on_slide, on_type];
        subscriptions.extend(fields);
        (catalog, subscriptions)
    }

    /// GPUI's own animations stop at their end while "reduce motion" is set, so
    /// while the catalog is open it follows the preview's level.
    pub fn reduce_motion(&self) -> bool {
        self.level == AnimationLevel::Off
    }

    /// Keeps the glow's number in step with its cursor, unless it is being typed.
    pub fn sync_field(&self, window: &mut Window, cx: &mut App) {
        zoom_bar::sync_field(&self.field, self.glow, window, cx);
    }
}

/// Development builds only: `AFLA_DEV_CATALOG_LEVEL=off|minimal|full` opens the
/// catalog at that animation level, without replaying by itself (screenshots).
fn dev_level() -> Option<AnimationLevel> {
    dev_env("AFLA_DEV_CATALOG_LEVEL").map(|level| match level.as_str() {
        "off" => AnimationLevel::Off,
        "minimal" => AnimationLevel::Minimal,
        _ => AnimationLevel::Full,
    })
}

impl AflaApp {
    /// Ctrl + Alt + Shift + D: opens the catalog with the app's theme and speed,
    /// every animation on and replaying by itself, or closes it.
    pub(crate) fn toggle_catalog(&mut self, cx: &mut Context<Self>) {
        if self.catalog.open {
            self.close_catalog(cx);
        } else {
            self.catalog.open = true;
            self.catalog.theme = settings(cx).theme;
            self.catalog.level = AnimationLevel::Full;
            self.catalog.speed = settings(cx).animation_speed;
            self.catalog.auto_replay = true;
            self.catalog.replay_since = Instant::now();
            self.page_scroll = ScrollHandle::new();
            cx.notify();
        }
    }

    /// Closes the catalog; the app's own animation level comes back.
    pub(crate) fn close_catalog(&mut self, cx: &mut Context<Self>) {
        if !self.catalog.open {
            return;
        }
        self.catalog.open = false;
        self.page_scroll = ScrollHandle::new();
        let level = animation_level(cx);
        cx.set_reduce_motion(level == AnimationLevel::Off);
        cx.notify();
    }
}

/// A choice in the catalog's controls: changes its state and redraws.
fn on_catalog<V: 'static>(
    cx: &mut Context<AflaApp>,
    change: fn(&mut Catalog, V),
) -> impl Fn(V, &mut App) + 'static {
    let this = cx.entity().downgrade();
    move |value, cx| {
        let _ = this.update(cx, |app, cx| {
            change(&mut app.catalog, value);
            cx.notify();
        });
    }
}

/// The preview: the chosen theme, glow and motion, with the app's own color.
fn preview(c: &Catalog, accent: Accent, ui: &Ui) -> Ui {
    let mut p = Palette::with_accent(c.theme, accent);
    p.glow_factor = f32::from(c.glow) / 100.;
    Ui {
        p,
        m: Motion {
            level: c.level,
            speed: c.speed,
        },
        hover: ui.hover.clone(),
        scroll: ui.scroll.clone(),
    }
}

/// The same preview with `key` shown fully lit, as under the mouse.
fn lit(ui: &Ui, key: &str) -> Ui {
    Ui {
        hover: Hover::new(Some(SharedString::from(key.to_string()))),
        ..ui.clone()
    }
}

/// A color as #RRGGBB, with its opacity when it isn't solid.
fn hex(color: Hsla) -> String {
    let c = Rgba::from(color);
    let byte = |v: f32| (v.clamp(0., 1.) * 255.).round() as u8;
    let rgb = format!("#{:02X}{:02X}{:02X}", byte(c.r), byte(c.g), byte(c.b));
    if c.a < 0.995 {
        format!("{rgb} · {:.0}%", c.a * 100.)
    } else {
        rgb
    }
}

/// A row with a label of fixed width, then its content.
fn labelled(label: impl Into<SharedString>, width: f32, p: &Palette) -> Div {
    h_flex().gap_4().items_center().child(
        div()
            .w(size_px(width))
            .flex_shrink_0()
            .text_sm()
            .text_color(p.muted)
            .child(label.into()),
    )
}

/// A small caption in the mono font: token names and values.
fn code(text: impl Into<SharedString>, p: &Palette) -> Div {
    div()
        .font_family(MONO)
        .text_xs()
        .text_color(p.dim)
        .child(text.into())
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    tick(app, window);
    let s = settings(cx);
    let pui = preview(&app.catalog, s.accent, ui);
    let pp = pui.p;
    let blocks = vec![
        page_header(tr.catalog_title, tr.catalog_intro, &pp).into_any_element(),
        controls(app, ui, tr, cx),
        skills(tr, &pp),
        colors(tr, &pp),
        card(&pp)
            .child(section_title(ACCENT[s.language as usize]))
            .child(crate::settings_sections::accent(&pui, s, window, cx))
            .into_any_element(),
        contrast_roles(tr, &pp),
        coherence(tr, &pp),
        type_scale(tr, &pp),
        shapes(app, tr, &pui, window, cx),
        apple_sizes(tr, &pui, cx),
        icons(tr, &pp),
        components(app, tr, &pui, window, cx),
        tweak_cards(app, tr, &pui, cx),
        data_views(app, tr, &pui, cx),
        animations(app, tr, &pui, cx),
        skill_motion(tr, &pp),
    ];
    div()
        .size_full()
        .bg(pp.background)
        .text_color(pp.text)
        .child(page("catalog", Some(1240.), blocks, &ui.scroll))
        .into_any_element()
}

/// Preview theme, glow, animation level and speed, and "Replay". Drawn in the
/// app's own theme, because the cursor and the number field use it.
fn controls(app: &AflaApp, ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = &ui.p;
    let c = &app.catalog;
    const LABEL: f32 = 190.;
    let on_theme = on_catalog(cx, |c, theme| c.theme = theme);
    let on_level = on_catalog(cx, |c, level| c.level = level);
    let on_speed = on_catalog(cx, |c, speed| c.speed = speed);
    let themes = segmented(
        "catalog-theme",
        vec![
            (ThemeChoice::Dark, tr.theme_dark.into()),
            (ThemeChoice::Oled, "OLED".into()),
            (ThemeChoice::Light, tr.theme_light.into()),
        ],
        c.theme,
        ui,
        cx,
        on_theme,
    );
    let zoom = glow_zoom(tr);
    let glow_bar = h_flex()
        .gap_2()
        .items_center()
        .child(zoom_bar::bar(
            zoom,
            &c.slider,
            &c.field,
            c.glow,
            Some(px(280.)),
            ui,
            tr,
            cx,
        ))
        .child(zoom_bar::field(zoom, &c.field, ui, tr, cx));
    let levels = segmented(
        "catalog-level",
        vec![
            (AnimationLevel::Full, tr.anim_full.into()),
            (AnimationLevel::Minimal, tr.anim_min.into()),
            (AnimationLevel::Off, tr.anim_off.into()),
        ],
        c.level,
        ui,
        cx,
        on_level,
    );
    let speeds = segmented(
        "catalog-speed",
        ANIMATION_SPEEDS
            .into_iter()
            .map(|speed| (speed, format!("{speed}×").into()))
            .collect(),
        c.speed,
        ui,
        cx,
        on_speed,
    );
    let replay = button(
        "catalog-replay",
        tr.catalog_replay,
        Some(IconName::RotateCcw),
        ButtonKind::Primary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.catalog.replay += 1;
            this.catalog.replay_since = Instant::now();
            this.catalog.demo_switch = !this.catalog.demo_switch;
            cx.notify();
        }),
        ui,
        cx,
    );
    card(p)
        .text_color(p.text)
        .child(labelled(tr.catalog_theme, LABEL, p).child(themes))
        .child(labelled(tr.catalog_glow, LABEL, p).child(glow_bar))
        .child(labelled(tr.animations, LABEL, p).child(levels))
        .child(labelled(tr.anim_speed, LABEL, p).child(speeds))
        .child(h_flex().child(replay))
        .into_any_element()
}

// ---------------------------------------------------------------- Colors

type Pick = fn(&Palette) -> Hsla;

/// Every color of `Palette`, by its name in the code.
fn palette_colors() -> Vec<(&'static str, Pick)> {
    vec![
        ("background", |p| p.background),
        ("surface", |p| p.surface),
        ("raised", |p| p.raised),
        ("selected", |p| p.selected),
        ("track", |p| p.track),
        ("border", |p| p.border),
        ("border_strong", |p| p.border_strong),
        ("rim", |p| p.rim),
        ("shadow", |p| p.card_shadow()[0].color),
        ("text", |p| p.text),
        ("muted", |p| p.muted),
        ("dim", |p| p.dim),
        ("brand", |p| p.brand),
        ("accent", |p| p.accent),
        ("accent_text", |p| p.accent_text),
        ("accent_fill", |p| p.accent_fill),
        ("accent_hover", |p| p.accent_hover),
        ("on_accent", |p| p.on_accent),
        ("danger", |p| p.danger),
        ("danger_text", |p| p.danger_text),
        ("green", |p| p.green),
        ("green_text", |p| p.green_text),
        ("risk[0] safe", |p| p.risk[0]),
        ("risk[1] low", |p| p.risk[1]),
        ("risk[2] medium", |p| p.risk[2]),
        ("risk[3] high", |p| p.risk[3]),
        ("risk_glow[0] safe", |p| p.risk_glow[0]),
        ("risk_glow[1] low", |p| p.risk_glow[1]),
        ("risk_glow[2] medium", |p| p.risk_glow[2]),
        ("risk_glow[3] high", |p| p.risk_glow[3]),
        ("series.cpu", |p| p.series.cpu),
        ("series.memory", |p| p.series.memory),
        ("series.gpu", |p| p.series.gpu),
        ("series.disk", |p| p.series.disk),
        ("series.network", |p| p.series.network),
        ("knob_shadow", |p| p.knob_shadow),
        ("float_shadow", |p| p.float_shadow),
        ("bar_shadow", |p| p.bar_shadow),
        ("press_shadow", |p| p.press_shadow),
        ("scrollbar_thumb", scrollbar_thumb),
    ]
}

fn colors(tr: &'static Tr, p: &Palette) -> AnyElement {
    const NAME: f32 = 170.;
    const CELL: f32 = 200.;
    let themes = [ThemeChoice::Dark, ThemeChoice::Oled, ThemeChoice::Light].map(Palette::new);
    let head = h_flex()
        .gap_4()
        .child(div().w(size_px(NAME)).flex_shrink_0())
        .children([tr.theme_dark, "OLED", tr.theme_light].map(|name| {
            div()
                .w(size_px(CELL))
                .flex_shrink_0()
                .child(eyebrow(name, p))
        }));
    let rows = palette_colors().into_iter().map(|(name, pick)| {
        h_flex()
            .gap_4()
            .items_center()
            .child(
                div()
                    .w(size_px(NAME))
                    .flex_shrink_0()
                    .font_family(MONO)
                    .text_xs()
                    .child(name),
            )
            .children(themes.iter().map(|theme| {
                let color = pick(theme);
                h_flex()
                    .w(size_px(CELL))
                    .flex_shrink_0()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .size(size_px(28.))
                            .flex_shrink_0()
                            .rounded(px(R_INNER))
                            .border_1()
                            .border_color(p.border_strong)
                            .bg(color),
                    )
                    .child(code(hex(color), p))
            }))
    });
    card(p)
        .child(section_title(tr.catalog_colors))
        .child(body_text(tr.catalog_colors_desc, p))
        .child(head)
        .child(v_flex().gap_2().children(rows))
        .into_any_element()
}

// ---------------------------------------------------------------- Type

/// The official scale (DESIGN-SYSTEM.md §6): size at 100%, weight, mono font.
const SCALE: [(f32, FontWeight, bool); 9] = [
    (46., FontWeight::EXTRA_BOLD, false),
    (28., FontWeight::BOLD, false),
    (22., FontWeight::BOLD, true),
    (18., FontWeight::SEMIBOLD, false),
    (16., FontWeight::NORMAL, false),
    (14., FontWeight::NORMAL, false),
    (12., FontWeight::NORMAL, false),
    (11., FontWeight::SEMIBOLD, false),
    (10., FontWeight::NORMAL, true),
];

fn type_scale(tr: &'static Tr, p: &Palette) -> AnyElement {
    let sample = |size: f32, weight: FontWeight, mono: bool| {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(text_px(size))
            .font_weight(weight)
            .when(mono, |text| text.font_family(MONO))
            .child(tr.catalog_sample)
    };
    let scale = SCALE
        .into_iter()
        .zip(tr.catalog_type_roles)
        .map(|((size, weight, mono), role)| {
            h_flex()
                .gap_4()
                .items_center()
                .child(
                    v_flex()
                        .w(size_px(190.))
                        .flex_shrink_0()
                        .child(code(format!("{size} px"), p))
                        .child(div().text_xs().text_color(p.muted).child(role)),
                )
                .child(sample(size, weight, mono))
                .child(type_check(size, tr, p))
        });
    let off_scale = h_flex().gap_5().items_baseline().children(
        [(26., 28.), (24., 28.), (15., 16.), (10.5, 11.)].map(|(old, new)| {
            div()
                .text_size(text_px(new))
                .child(format!("{old} → {new} px"))
        }),
    );
    let fonts = FontChoice::ALL.into_iter().map(|font| {
        labelled(font.family(), 190., p).child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(font.family())
                .text_size(text_px(16.))
                .child(tr.catalog_sample),
        )
    });
    let mono_weights = [
        (FontWeight::NORMAL, "400"),
        (FontWeight::MEDIUM, "500"),
        (FontWeight::BOLD, "700"),
    ]
    .map(|(weight, name)| {
        labelled(format!("JetBrains Mono {name}"), 190., p).child(
            div()
                .font_family(MONO)
                .font_weight(weight)
                .text_size(text_px(16.))
                .child("PID 4096 · 12,5 MB · Ctrl + K"),
        )
    });
    card(p)
        .child(section_title(tr.catalog_type))
        .child(body_text(tr.catalog_type_apple, p))
        .child(v_flex().gap_3().children(scale))
        .child(eyebrow(tr.catalog_off_scale, p))
        .child(off_scale)
        .child(eyebrow(tr.catalog_fonts, p))
        .child(v_flex().gap_2().children(fonts).children(mono_weights))
        .child(body_text(tr.catalog_mono_note, p))
        .into_any_element()
}

// ---------------------------------------------------------------- Shapes

fn shapes(
    app: &AflaApp,
    tr: &'static Tr,
    ui: &Ui,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = &ui.p;
    // Each radius on a shape of a typical size for it, with the circle the
    // corner follows drawn in red: the corner is a quarter of that circle.
    let curve = |radius: f32| {
        div()
            .absolute()
            // The circle starts at the outer edge, over the 1 px border.
            .top(px(-1.))
            .left(px(-1.))
            .size(px(radius * 2.))
            .rounded_full()
            .border_1()
            .border_color(p.accent.opacity(0.8))
    };
    let radii = [
        ("R_PANEL", R_PANEL, 220., 110.),
        ("R_TILE", R_TILE, 180., 90.),
        ("R_CONTROL", R_CONTROL, 140., 34.),
        ("R_INNER", R_INNER, 110., 28.),
    ]
    .into_iter()
    .zip(tr.catalog_radius_uses)
    .map(|((name, radius, width, height), uses)| {
        v_flex()
            .w(size_px(240.))
            .gap_2()
            .child(
                div()
                    .relative()
                    .w(size_px(width))
                    .h(size_px(height))
                    .rounded(px(radius))
                    .bg(p.raised)
                    .border_1()
                    .border_color(p.border_strong)
                    .child(curve(radius)),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(code(
                format!("{} {radius} px · {width} × {height} px", tr.catalog_radius),
                p,
            ))
            .child(div().text_xs().text_color(p.muted).child(uses))
    });
    let pill = v_flex()
        .w(size_px(240.))
        .gap_2()
        .child(
            div()
                .relative()
                .w(size_px(140.))
                .h(size_px(28.))
                .rounded_full()
                .bg(p.raised)
                .border_1()
                .border_color(p.border_strong)
                .child(curve(14.)),
        )
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child("rounded_full"),
        )
        .child(code(
            format!("{} 14 px · 140 × 28 px", tr.catalog_radius),
            p,
        ))
        .child(div().text_xs().text_color(p.muted).child(tr.catalog_pill));
    // Radii that grow with the side (real components), and the ones written by hand.
    let scaled = h_flex()
        .gap_8()
        .flex_wrap()
        .items_end()
        .children([40., 64.].map(|side| {
            v_flex()
                .gap_2()
                .child(icon_badge(IconName::Zap, p.accent, side, p))
                .child(code(
                    format!(
                        "icon_badge {side} px · {} {} px",
                        tr.catalog_radius,
                        side * 0.3
                    ),
                    p,
                ))
        }))
        .children([40., 64.].map(|side| {
            v_flex().gap_2().child(app_icon(None, side, p)).child(code(
                format!(
                    "app_icon {side} px · {} {} px",
                    tr.catalog_radius,
                    side * 0.25
                ),
                p,
            ))
        }));
    let small = h_flex()
        .gap_6()
        .items_center()
        .child(crate::home::key_cap("Ctrl + K", p))
        .child(code("key_cap · 6 px", p))
        .child(super::key_hint("Ctrl + T", p))
        .child(code("key_hint · 5 px", p))
        .child(crate::widgets::check_box(true, p))
        .child(code("check_box · 5 px", p))
        .child(crate::widgets::check_mark(true, p))
        .child(code("check_mark · round", p));
    // Control sizes at 100% (DESIGN-SYSTEM.md §5), each drawn by the real
    // component (or, for the bars, with the real buttons on a band that tall).
    let s = settings(cx);
    let noop = || -> Option<ClickHandler> { Some(Box::new(|_, _, _| {})) };
    let title_band = v_flex()
        .gap_2()
        .child(
            h_flex()
                .w(size_px(300.))
                .h(size_px(40.))
                .px_1()
                .gap_1()
                .items_center()
                .rounded(px(R_CONTROL))
                .bg(p.background)
                .border_1()
                .border_color(p.border)
                .child(icon_button(
                    "catalog-size-bar-menu",
                    IconName::PanelTopDashed,
                    tr.menu_next[0],
                    30.,
                    p.background,
                    noop(),
                    ui,
                    cx,
                ))
                .child(badge("v0.1.0", Tone::Neutral, p))
                .child(div().flex_1())
                .child(icon_button(
                    "catalog-size-bar-gear",
                    IconName::Settings,
                    tr.settings_tooltip,
                    30.,
                    p.background,
                    noop(),
                    ui,
                    cx,
                )),
        )
        .child(
            div()
                .max_w(size_px(300.))
                .text_xs()
                .text_color(p.muted)
                .child(tr.catalog_title_bar_note),
        )
        .into_any_element();
    let title_button = icon_button(
        "catalog-size-title-button",
        IconName::Bell,
        tr.settings_tooltip,
        30.,
        p.background,
        noop(),
        &lit(ui, "catalog-size-title-button"),
        cx,
    );
    let normal = button(
        "catalog-size-button",
        tr.catalog_size_names[2],
        Some(IconName::Check),
        ButtonKind::Secondary,
        |_, _, _| {},
        ui,
        cx,
    );
    let small_one = small_button(
        "catalog-size-small",
        tr.catalog_size_names[3],
        Some(IconName::Check),
        ButtonKind::Secondary,
        |_, _, _| {},
        ui,
        cx,
    );
    // The real side-menu entry (a click opens its page, as in the menu).
    let nav = div()
        .w(size_px(240.))
        .p_1()
        .rounded(px(R_PANEL))
        .bg(p.surface)
        .child(app.nav_item(
            Page::Backup,
            Page::Backup.info(s.language, s.mode).title,
            false,
            ui,
            cx,
        ))
        .into_any_element();
    // The top bar's panel, 52 px, with its real Home tab (a click opens Home).
    let top = super::menu::panel(p)
        .w(size_px(360.))
        .h(size_px(52.))
        .px_2()
        .flex()
        .flex_row()
        .items_center()
        .child(app.top_home(false, ui, s, cx))
        .into_any_element();
    let toggle = crate::switch::switch(
        "catalog-size-switch",
        app.catalog.switches[0],
        |app, _, cx| {
            app.catalog.switches[0] = !app.catalog.switches[0];
            cx.notify();
        },
        ui,
        cx,
    );
    // Two real result rows: one under the mouse, one chosen.
    let results = crate::search::results("tema", s);
    let mut result_rows = v_flex()
        .w(size_px(360.))
        .p_1()
        .gap_0p5()
        .rounded(px(R_PANEL))
        .bg(p.surface);
    for (index, entry) in results.iter().take(2).enumerate() {
        let key = format!("catalog-size-result-{index}");
        let chosen = index == 1;
        let row = super::search_row(&key, entry, chosen, true, p);
        let rest = if chosen {
            Rest::selected(p)
        } else {
            Rest::on(p.surface)
        };
        let row_ui = if chosen { ui.clone() } else { lit(ui, &key) };
        result_rows =
            result_rows.child(glow(row, key.clone(), GlowKind::Control, rest, &row_ui, cx));
    }
    let search_small = div()
        .w(size_px(300.))
        .child(search_box(
            "catalog-size-search-small",
            &app.catalog.size_small,
            false,
            tr.programs_clear_search,
            window,
            ui,
            cx,
        ))
        .into_any_element();
    let search_large = div()
        .w(size_px(420.))
        .child(search_box(
            "catalog-size-search-large",
            &app.catalog.size_large,
            true,
            tr.programs_clear_search,
            window,
            ui,
            cx,
        ))
        .into_any_element();
    // The X of the small box and the bigger one of the home page's box.
    let clear = h_flex()
        .gap_4()
        .items_center()
        .child(icon_button(
            "catalog-size-clear",
            IconName::Close,
            tr.programs_clear_search,
            28.,
            p.surface,
            noop(),
            ui,
            cx,
        ))
        .child(icon_button(
            "catalog-size-clear-large",
            IconName::Close,
            tr.programs_clear_search,
            SEARCH_CLEAR_LARGE,
            p.surface,
            noop(),
            ui,
            cx,
        ))
        .into_any_element();
    let smallest = icon_button(
        "catalog-size-icon",
        IconName::Settings,
        tr.settings_tooltip,
        28.,
        p.surface,
        noop(),
        ui,
        cx,
    );
    let sized: [(&str, AnyElement); 12] = [
        ("40 px", title_band),
        ("30 × 30 px", title_button),
        ("34 px", normal),
        ("28 px", small_one),
        ("36 px", nav),
        ("52 px", top),
        ("64 × 28 px", toggle),
        ("46 px", result_rows.into_any_element()),
        ("36 px", search_small),
        ("52 px", search_large),
        ("28 · 36 px", clear),
        ("28 × 28 px", smallest),
    ];
    let sizes = sized
        .into_iter()
        .zip(tr.catalog_size_names)
        .map(|((size, element), name)| {
            h_flex()
                .gap_4()
                .items_center()
                .child(
                    v_flex()
                        .w(size_px(280.))
                        .flex_shrink_0()
                        .child(div().text_sm().child(name))
                        .child(code(size, p)),
                )
                .child(h_flex().child(element))
        });
    let icon_sizes = h_flex().gap_8().flex_wrap().items_end().children(
        [13., 15., 16., 17., 18.]
            .into_iter()
            .zip(tr.catalog_icon_size_names)
            .map(|(size, name)| {
                v_flex()
                    .gap_2()
                    .child(
                        Icon::new(IconName::Settings)
                            .size(size_px(size))
                            .text_color(p.text),
                    )
                    .child(code(format!("{size} px"), p))
                    .child(div().text_xs().text_color(p.muted).child(name))
            }),
    );
    let steps = (1..=7).map(|step| {
        let px_100 = step as f32 * 4.;
        h_flex()
            .gap_4()
            .items_center()
            .child(
                div()
                    .w(size_px(150.))
                    .flex_shrink_0()
                    .child(code(format!("p_{step} · {px_100} px"), p)),
            )
            .child(
                div()
                    .w(size_px(px_100))
                    .h(size_px(12.))
                    .rounded_full()
                    .bg(p.dim),
            )
    });
    let shadow_box = |name: &'static str, bg: Hsla, shadow: Vec<BoxShadow>| {
        v_flex()
            .gap_3()
            .child(
                div()
                    .w(size_px(150.))
                    .h(size_px(80.))
                    .rounded(px(R_PANEL))
                    .bg(bg)
                    .border_1()
                    .border_color(p.border)
                    .shadow(shadow),
            )
            .child(code(name, p))
    };
    let shadows = [
        shadow_box("card_shadow", p.surface, p.card_shadow()),
        shadow_box("selected_shadow", p.selected, p.selected_shadow()),
        shadow_box("glow(1.0)", p.surface, p.glow(1.)),
    ];
    // Every kind of hover glow, fully lit (the strength follows the glow cursor).
    let kinds = [
        ("Control", GlowKind::Control, Rest::on(p.surface)),
        ("Card", GlowKind::Card, Rest::panel(p)),
        (
            "Fill",
            GlowKind::Fill,
            Rest {
                bg: p.accent_fill,
                border: p.accent_fill,
                shadow: Vec::new(),
            },
        ),
        (
            "CardIn(risk[2])",
            GlowKind::CardIn(p.risk_glow[2]),
            Rest::panel(p),
        ),
    ];
    let mut glows = h_flex().gap_6().flex_wrap();
    for (name, kind, rest) in kinds {
        let key = format!("catalog-glow-{name}");
        let element = div()
            .id(ElementId::Name(key.clone().into()))
            .w(size_px(150.))
            .h(size_px(64.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(R_TILE))
            .border_1()
            .text_color(if kind == GlowKind::Fill {
                gpui_kit::white()
            } else {
                p.text
            })
            .child(code(name, p).when(kind == GlowKind::Fill, |text| {
                text.text_color(gpui_kit::white())
            }));
        glows = glows.child(glow(element, key.clone(), kind, rest, &lit(ui, &key), cx));
    }
    card(p)
        .child(section_title(tr.catalog_shapes))
        .child(eyebrow(tr.catalog_radii, p))
        .child(
            h_flex()
                .gap_6()
                .flex_wrap()
                .items_start()
                .children(radii)
                .child(pill),
        )
        .child(corner_details(tr, p))
        .child(body_text(tr.catalog_scaled_radii, p))
        .child(scaled)
        .child(body_text(tr.catalog_small_radii, p))
        .child(small)
        .child(eyebrow(tr.catalog_sizes, p))
        .child(v_flex().gap_3().children(sizes))
        .child(eyebrow(tr.catalog_icon_sizes, p))
        .child(icon_sizes)
        .child(eyebrow(tr.catalog_spacing, p))
        .child(v_flex().gap_2().children(steps))
        .child(eyebrow(tr.catalog_shadows, p))
        .child(h_flex().gap_8().flex_wrap().py_2().children(shadows))
        .child(eyebrow(tr.catalog_glows, p))
        .child(glows.py_2())
        .into_any_element()
}

// ---------------------------------------------------------------- Icons

/// Every icon the app uses. A test below checks it against the source files,
/// so a new icon can't reach a page without passing through here.
const ICONS: &[IconName] = &[
    IconName::ALargeSmall,
    IconName::Accessibility,
    IconName::Activity,
    IconName::AlarmClock,
    IconName::AlarmClockOff,
    IconName::AppWindow,
    IconName::AppWindowMac,
    IconName::ArrowDown,
    IconName::ArrowDownToLine,
    IconName::ArrowDownUp,
    IconName::ArrowLeft,
    IconName::ArrowLeftRight,
    IconName::ArrowRight,
    IconName::ArrowUp,
    IconName::ArrowUpDown,
    IconName::ArrowUpRight,
    IconName::ArrowUpToLine,
    IconName::BadgeCheck,
    IconName::BadgeX,
    IconName::Ban,
    IconName::BatteryCharging,
    IconName::BatteryFull,
    IconName::BatteryLow,
    IconName::BatteryMedium,
    IconName::Bell,
    IconName::BellOff,
    IconName::Blend,
    IconName::Bluetooth,
    IconName::BookOpen,
    IconName::Bookmark,
    IconName::Bot,
    IconName::Boxes,
    IconName::BriefcaseBusiness,
    IconName::BrushCleaning,
    IconName::Bug,
    IconName::Cable,
    IconName::CalendarClock,
    IconName::CalendarSync,
    IconName::CameraOff,
    IconName::Cat,
    IconName::ChartNoAxesColumn,
    IconName::Check,
    IconName::CheckCheck,
    IconName::ChevronDown,
    IconName::ChevronLeft,
    IconName::ChevronRight,
    IconName::ChevronUp,
    IconName::ChevronsDown,
    IconName::ChevronsUp,
    IconName::ChevronsUpDown,
    IconName::Circle,
    IconName::CircleAlert,
    IconName::CircleCheck,
    IconName::CircleUser,
    IconName::CircleX,
    IconName::CircuitBoard,
    IconName::Clipboard,
    IconName::ClipboardX,
    IconName::Clock,
    IconName::Close,
    IconName::CloudOff,
    IconName::Club,
    IconName::Cog,
    IconName::Columns3,
    IconName::Copy,
    IconName::CornerDownLeft,
    IconName::Cpu,
    IconName::Crosshair,
    IconName::Crown,
    IconName::DatabaseBackup,
    IconName::Diamond,
    IconName::Disc3,
    IconName::Dog,
    IconName::Download,
    IconName::EllipsisVertical,
    IconName::Eraser,
    IconName::ExternalLink,
    IconName::Eye,
    IconName::EyeOff,
    IconName::FaceSlightlySmiling,
    IconName::File,
    IconName::FileArchive,
    IconName::FileClock,
    IconName::FileText,
    IconName::FileType,
    IconName::Flame,
    IconName::Folder,
    IconName::FolderOpen,
    IconName::FolderPlus,
    IconName::FolderTree,
    IconName::Folders,
    IconName::GalleryVertical,
    IconName::Gamepad,
    IconName::Gamepad2,
    IconName::Gauge,
    IconName::Ghost,
    IconName::Globe,
    IconName::Gpu,
    IconName::GraduationCap,
    IconName::Grid3x3,
    IconName::GripVertical,
    IconName::HardDrive,
    IconName::Hash,
    IconName::Headphones,
    IconName::Heart,
    IconName::HeartPulse,
    IconName::Hourglass,
    IconName::House,
    IconName::Image,
    IconName::ImagePlus,
    IconName::Images,
    IconName::Info,
    IconName::Keyboard,
    IconName::Languages,
    IconName::Laptop,
    IconName::Layers,
    IconName::LayoutDashboard,
    IconName::LayoutGrid,
    IconName::Leaf,
    IconName::LifeBuoy,
    IconName::Lightbulb,
    IconName::List,
    IconName::ListChecks,
    IconName::ListClock,
    IconName::ListFilter,
    IconName::ListOrdered,
    IconName::ListRestart,
    IconName::ListX,
    IconName::LoaderCircle,
    IconName::Lock,
    IconName::LockOpen,
    IconName::LogIn,
    IconName::Map,
    IconName::MapPinOff,
    IconName::Maximize,
    IconName::Maximize2,
    IconName::Megaphone,
    IconName::MemoryStick,
    IconName::Menu,
    IconName::MessageCircle,
    IconName::MessageSquareOff,
    IconName::MessageSquareText,
    IconName::MicOff,
    IconName::Microchip,
    IconName::Minimize2,
    IconName::Minus,
    IconName::Monitor,
    IconName::MonitorCog,
    IconName::MonitorPause,
    IconName::MonitorUp,
    IconName::MonitorX,
    IconName::Moon,
    IconName::MoonStar,
    IconName::Mouse,
    IconName::MouseLeft,
    IconName::MousePointer2,
    IconName::MousePointerBan,
    IconName::MousePointerClick,
    IconName::MouseRight,
    IconName::Move,
    IconName::Network,
    IconName::Package,
    IconName::PackageMinus,
    IconName::PackagePlus,
    IconName::PackageX,
    IconName::Palette,
    IconName::PanelLeft,
    IconName::PanelLeftClose,
    IconName::PanelLeftDashed,
    IconName::PanelRight,
    IconName::PanelRightClose,
    IconName::PanelRightDashed,
    IconName::PanelTop,
    IconName::PanelTopClose,
    IconName::PanelTopDashed,
    IconName::PanelsTopLeft,
    IconName::Pause,
    IconName::PenOff,
    IconName::Pencil,
    IconName::Phone,
    IconName::PictureInPicture2,
    IconName::Pin,
    IconName::PinOff,
    IconName::Pipette,
    IconName::Play,
    IconName::Plus,
    IconName::Power,
    IconName::PowerOff,
    IconName::Printer,
    IconName::Radio,
    IconName::RefreshCw,
    IconName::RefreshCwOff,
    IconName::Repeat,
    IconName::Rocket,
    IconName::RotateCcw,
    IconName::RotateCw,
    IconName::Router,
    IconName::Rows3,
    IconName::Save,
    IconName::Scissors,
    IconName::ScreenShareOff,
    IconName::ScrollText,
    IconName::Search,
    IconName::SearchX,
    IconName::Settings,
    IconName::Settings2,
    IconName::Share2,
    IconName::Shield,
    IconName::ShieldAlert,
    IconName::ShieldCheck,
    IconName::ShieldOff,
    IconName::ShieldUser,
    IconName::Siren,
    IconName::SkipForward,
    IconName::Skull,
    IconName::SlidersHorizontal,
    IconName::Smartphone,
    IconName::Space,
    IconName::Spade,
    IconName::Sparkles,
    IconName::Square,
    IconName::SquareTerminal,
    IconName::Star,
    IconName::Stethoscope,
    IconName::Store,
    IconName::Sun,
    IconName::SwatchBook,
    IconName::Tag,
    IconName::Target,
    IconName::Terminal,
    IconName::Thermometer,
    IconName::ThumbsDown,
    IconName::Timeline,
    IconName::Timer,
    IconName::TimerOff,
    IconName::Trash,
    IconName::TreePine,
    IconName::TriangleAlert,
    IconName::Trophy,
    IconName::Turtle,
    IconName::Type,
    IconName::Undo2,
    IconName::Unplug,
    IconName::Upload,
    IconName::Usb,
    IconName::User,
    IconName::UserCheck,
    IconName::UserPen,
    IconName::UserRound,
    IconName::UserX,
    IconName::VideoOff,
    IconName::Volume2,
    IconName::VolumeX,
    IconName::Webcam,
    IconName::Wifi,
    IconName::WifiOff,
    IconName::WindowClose,
    IconName::WindowMaximize,
    IconName::WindowMinimize,
    IconName::WindowRestore,
    IconName::Wrench,
    IconName::X,
    IconName::Zap,
    IconName::ZoomIn,
    IconName::ZoomOut,
];

fn icons(tr: &'static Tr, p: &Palette) -> AnyElement {
    let tiles = ICONS.iter().copied().map(|icon| {
        v_flex()
            .w(size_px(112.))
            .py_2()
            .gap_2()
            .items_center()
            .rounded(px(R_INNER))
            .bg(p.raised)
            .child(Icon::new(icon).size(size_px(20.)).text_color(p.text))
            .child(
                div()
                    .w_full()
                    .px_1()
                    .truncate()
                    .text_center()
                    .font_family(MONO)
                    .text_size(text_px(10.))
                    .text_color(p.dim)
                    .child(format!("{icon:?}")),
            )
    });
    let brand = |mark: AnyElement, name: &'static str| {
        v_flex()
            .gap_2()
            .items_center()
            .child(div().h(size_px(96.)).flex().items_center().child(mark))
            .child(code(name, p))
    };
    let brands = h_flex()
        .gap_8()
        .flex_wrap()
        .items_end()
        .child(brand(
            img(home_logo())
                .h(size_px(90.))
                .w(size_px(150.))
                .into_any_element(),
            "home-logo.png",
        ))
        .child(brand(
            img(emblem()).size(size_px(64.)).into_any_element(),
            "icon-256.png",
        ))
        .child(brand(
            svg()
                .path(DISCORD_ICON)
                .size(size_px(24.))
                .text_color(p.text)
                .into_any_element(),
            "Discord (Simple Icons)",
        ));
    card(p)
        .child(section_title(tr.catalog_icons))
        .child(h_flex().flex_wrap().gap_2().children(tiles))
        .child(eyebrow(tr.catalog_brands, p))
        .child(brands)
        .into_any_element()
}

// ---------------------------------------------------------------- Components

fn components(
    app: &AflaApp,
    tr: &'static Tr,
    ui: &Ui,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = &ui.p;
    let c = &app.catalog;
    const NAME: f32 = 150.;
    const CELL: f32 = 170.;
    // A row, not a plain div: a div would stretch a button to the cell's width.
    let cell = |element: AnyElement| h_flex().w(size_px(CELL)).flex_shrink_0().child(element);
    let head = |labels: &[&'static str]| {
        h_flex()
            .gap_4()
            .child(div().w(size_px(NAME)).flex_shrink_0())
            .children(labels.iter().map(|label| {
                div()
                    .w(size_px(CELL))
                    .flex_shrink_0()
                    .child(eyebrow(label, p))
            }))
    };

    // Buttons: every kind, normal and small, at rest and lit.
    let kinds = [
        (ButtonKind::Primary, "Primary", IconName::Check),
        (ButtonKind::Secondary, "Secondary", IconName::RotateCcw),
        (ButtonKind::Danger, "Danger", IconName::Trash),
        (ButtonKind::Ghost, "Ghost", IconName::CheckCheck),
        (ButtonKind::Link, "Link", IconName::ArrowRight),
        (ButtonKind::Choice(true), "Choice, chosen", IconName::Eye),
        (ButtonKind::Choice(false), "Choice", IconName::Eye),
    ];
    let mut buttons = v_flex().gap_3().child(head(&[
        tr.catalog_rest,
        tr.catalog_hover,
        tr.catalog_small,
        tr.catalog_hover,
    ]));
    for (kind, name, icon) in kinds {
        let key = |state: &str| format!("catalog-button-{name}-{state}");
        let normal = button(key("rest"), name, Some(icon), kind, |_, _, _| {}, ui, cx);
        let normal_lit = button(
            key("lit"),
            name,
            Some(icon),
            kind,
            |_, _, _| {},
            &lit(ui, &key("lit")),
            cx,
        );
        let small = small_button(key("small"), name, Some(icon), kind, |_, _, _| {}, ui, cx);
        let small_lit = small_button(
            key("small-lit"),
            name,
            Some(icon),
            kind,
            |_, _, _| {},
            &lit(ui, &key("small-lit")),
            cx,
        );
        let row = h_flex()
            .gap_4()
            .items_center()
            .py_2()
            .child(div().w(size_px(NAME)).flex_shrink_0().child(code(name, p)))
            .child(cell(normal))
            .child(cell(normal_lit))
            .child(cell(small))
            .child(cell(small_lit));
        // Link buttons sit on the page, not on a panel.
        buttons = buttons.child(if kind == ButtonKind::Link {
            row.px_2().rounded(px(R_CONTROL)).bg(p.background)
        } else {
            row
        });
    }

    // Icon-only buttons.
    let noop = || -> Option<ClickHandler> { Some(Box::new(|_, _, _| {})) };
    let icon_buttons = h_flex()
        .gap_4()
        .items_center()
        .child(
            div()
                .w(size_px(NAME))
                .flex_shrink_0()
                .child(code("icon_button", p)),
        )
        .child(cell(icon_button(
            "catalog-icon-rest",
            IconName::Settings,
            tr.catalog_rest,
            28.,
            p.surface,
            noop(),
            ui,
            cx,
        )))
        .child(cell(icon_button(
            "catalog-icon-lit",
            IconName::Settings,
            tr.catalog_hover,
            28.,
            p.surface,
            noop(),
            &lit(ui, "catalog-icon-lit"),
            cx,
        )))
        .child(cell(icon_button(
            "catalog-icon-off",
            IconName::Settings,
            tr.catalog_disabled,
            28.,
            p.surface,
            None,
            ui,
            cx,
        )));
    let state_head = head(&[tr.catalog_rest, tr.catalog_hover, tr.catalog_disabled]);

    // Switches: live, one off and one on.
    let switches = h_flex()
        .gap_4()
        .items_center()
        .child(
            div()
                .w(size_px(NAME))
                .flex_shrink_0()
                .child(code("switch", p)),
        )
        .children((0..2).map(|index| {
            cell(crate::switch::switch(
                format!("catalog-switch-{index}"),
                c.switches[index],
                move |app, _, cx| {
                    app.catalog.switches[index] = !app.catalog.switches[index];
                    cx.notify();
                },
                ui,
                cx,
            ))
        }));

    // Choices.
    let on_segment = on_catalog(cx, |c, theme| c.segment = theme);
    let on_font = on_catalog(cx, |c, font| c.font = font);
    // The font picker of Settings: each name written in its own font.
    let fonts = segmented_with_fonts(
        "catalog-fonts",
        FontChoice::ALL
            .into_iter()
            .map(|font| (font, font.family().into(), Some(font.family())))
            .collect(),
        c.font,
        ui,
        cx,
        on_font,
    );
    let on_language = on_catalog(cx, |c, language| c.language = language);
    let flags = segmented_with_flags(
        "catalog-flags",
        vec![
            (Language::It, "Italiano".into(), flag_path(Language::It)),
            (Language::En, "English".into(), flag_path(Language::En)),
        ],
        c.language,
        ui,
        cx,
        on_language,
    );
    // The views of the Keyboard and Mouse pages.
    let on_language = on_catalog(cx, |c, language| c.language = language);
    let icons = segmented_with_icons(
        "catalog-icons",
        vec![
            (Language::It, "Italiano".into(), IconName::Languages),
            (Language::En, "English".into(), IconName::Globe),
        ],
        c.language,
        ui,
        cx,
        on_language,
    );
    // The app's color, in Settings.
    let accents = crate::theme::ready_accents(settings(cx).theme);
    let on_language = on_catalog(cx, |c, language| c.language = language);
    let colors = segmented_with_colors(
        "catalog-colors",
        vec![
            (Language::It, "Italiano".into(), accents[0].1),
            (Language::En, "English".into(), accents[1].1),
        ],
        c.language,
        ui,
        cx,
        on_language,
    );
    // The Optimization page's filters: each option with its icon and count.
    let on_filter = on_catalog(cx, |c, filter| c.filter = filter);
    let counts = {
        use afla_core::tweaks::TweakFilter;
        segmented_with_counts(
            "catalog-counts",
            vec![
                (
                    TweakFilter::All,
                    tr.opt_filter_all.into(),
                    Some(IconName::List),
                    26,
                ),
                (
                    TweakFilter::ByAfla,
                    tr.opt_filter_by_afla.into(),
                    Some(IconName::BadgeCheck),
                    9,
                ),
                (
                    TweakFilter::Off,
                    tr.opt_filter_off.into(),
                    Some(IconName::Circle),
                    14,
                ),
                (
                    TweakFilter::Reverted,
                    tr.opt_filter_reverted.into(),
                    Some(IconName::RotateCcw),
                    1,
                ),
            ],
            c.filter,
            ui,
            cx,
            on_filter,
        )
    };
    let on_layout = on_catalog(cx, |c, layout| c.layout = layout);
    let segment = segmented(
        "catalog-segmented",
        vec![
            (ThemeChoice::Dark, tr.theme_dark.into()),
            (ThemeChoice::Oled, "OLED".into()),
            (ThemeChoice::Light, tr.theme_light.into()),
        ],
        c.segment,
        ui,
        cx,
        on_segment,
    );
    let menu = dropdown(
        "catalog-dropdown",
        match c.language {
            Language::It => "Italiano",
            Language::En => "English",
        },
        vec![
            (Language::It, "Italiano".into(), None),
            (Language::En, "English".into(), Some("26".into())),
        ],
        Some(c.language),
        ui,
        cx,
        |this, language, _, cx| {
            this.catalog.language = language;
            cx.notify();
        },
    );
    let choice = |key: &'static str, selected: bool, label: &'static str, lit_up: bool| {
        let content = v_flex()
            .id(key)
            .w(size_px(CELL))
            .p_4()
            .gap_2()
            .child(
                Icon::new(IconName::Palette)
                    .size(size_px(18.))
                    .text_color(p.accent),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label),
            );
        let lit_ui = lit(ui, key);
        (content, selected, if lit_up { lit_ui } else { ui.clone() })
    };
    let mut choices = h_flex().gap_4().items_start();
    for (key, selected, label, lit_up) in [
        ("catalog-choice-rest", false, tr.catalog_rest, false),
        ("catalog-choice-chosen", true, tr.catalog_selected, false),
        ("catalog-choice-lit", false, tr.catalog_hover, true),
    ] {
        let (content, selected, card_ui) = choice(key, selected, label, lit_up);
        choices = choices.child(choice_card(key, selected, content, &card_ui, cx));
    }
    let layout = layout_choice("catalog-layout", c.layout, ui, tr, cx, on_layout);

    // Labels, notices, bars, rows and icons.
    let badges = h_flex()
        .gap_3()
        .child(badge("0.1.0", Tone::Neutral, p))
        .child(badge(tr.soon, Tone::Accent, p))
        .child(badge(tr.in_use, Tone::Success, p));
    let notices = v_flex()
        .gap_2()
        .w(size_px(520.))
        .children(notice_banner(
            Some(Notice {
                text: tr.catalog_sample.into(),
                ok: true,
            }),
            p,
        ))
        .children(notice_banner(
            Some(Notice {
                text: tr.catalog_sample.into(),
                ok: false,
            }),
            p,
        ));
    let careful = attention(tr.catalog_sample, p).w(size_px(520.));
    // How a card starts, why a list is empty, a page's title with its command.
    let starts = v_flex()
        .gap_4()
        .w(size_px(520.))
        .child(headline(
            IconName::Package,
            tr.catalog_title,
            tr.catalog_sample,
            p,
        ))
        .child(headline_in(
            IconName::CircleCheck,
            p.green,
            tr.catalog_title,
            tr.catalog_sample,
            p,
        ))
        .child(status_line(IconName::Search, tr.catalog_sample, p))
        .child(page_header_with(
            tr.catalog_title,
            tr.catalog_sample,
            badge("0.1.0", Tone::Neutral, p),
            p,
        ));
    let bars = v_flex()
        .gap_3()
        .w(size_px(320.))
        .child(usage_bar(35., p.accent, 6., p))
        .child(usage_bar(70., p.green, 6., p))
        .child(usage_bar(95., p.accent, 10., p))
        .child(moving_bar("catalog-moving", p.accent, 6., ui));
    let rows = v_flex()
        .w(size_px(520.))
        .child(
            list_row(p)
                .child(icon_badge(IconName::Zap, p.accent, 36., p))
                .child(row_text(tr.catalog_reveal, tr.catalog_sample, p)),
        )
        .child(list_row(p).child(app_icon(None, 36., p)).child(row_text(
            tr.catalog_flash,
            "PID 4096",
            p,
        )));
    let icon_badges = h_flex()
        .gap_3()
        .child(icon_badge(IconName::Zap, p.accent, 40., p))
        .child(icon_badge(IconName::CircleCheck, p.green, 40., p))
        .children(
            p.risk
                .map(|color| icon_badge(IconName::ShieldCheck, color, 40., p)),
        )
        .child(app_icon(None, 40., p));
    let texts = v_flex()
        .gap_2()
        .child(eyebrow("eyebrow", p))
        .child(section_title("section_title"))
        .child(body_text(tr.catalog_colors_desc, p))
        .child(feature_line(tr.catalog_sample, p));
    let links = h_flex()
        .gap_3()
        .child(link_button(
            "catalog-link-primary",
            "Ko-fi",
            Mark::Lucide(IconName::Heart),
            None,
            true,
            tr.soon,
            ui,
            cx,
        ))
        .child(link_button(
            "catalog-link-discord",
            "Discord",
            Mark::Brand(DISCORD_ICON),
            None,
            false,
            tr.soon,
            ui,
            cx,
        ));

    // Tooltips: gpui-kit's own, drawn in place instead of under the mouse.
    let tooltips = h_flex()
        .gap_4()
        .items_center()
        .child(Tooltip::new(tr.view_grid).build(window, cx))
        .child(Tooltip::new(tr.settings_tooltip).build(window, cx))
        .child(Tooltip::new(tr.menu_next[1]).build(window, cx));

    // Proposed pieces (widgets.rs, "Proposals").
    let search = v_flex()
        .gap_4()
        .child(div().w(size_px(360.)).child(search_box(
            "catalog-search-small",
            &c.search_small,
            false,
            tr.programs_clear_search,
            window,
            ui,
            cx,
        )))
        .child(div().w(size_px(600.)).child(search_box(
            "catalog-search-large",
            &c.search_large,
            true,
            tr.programs_clear_search,
            window,
            ui,
            cx,
        )));
    let field =
        div()
            .w(size_px(360.))
            .child(text_field(tr.catalog_field_label, &c.name, window, p, cx));
    let tray = floating_panel(p)
        .w(size_px(260.))
        .child(menu_row(
            "catalog-tray-open",
            IconName::AppWindow,
            tr.tray_open,
            |_, _, _| {},
            ui,
            cx,
        ))
        .child(menu_row(
            "catalog-tray-settings",
            IconName::Settings,
            tr.settings_tooltip,
            |_, _, _| {},
            &lit(ui, "catalog-tray-settings"),
            cx,
        ))
        .child(menu_row_with(
            "catalog-tray-search",
            IconName::Search,
            tr.catalog_search,
            Some("Ctrl + T".into()),
            |_, _, _| {},
            ui,
            cx,
        ))
        .child(menu_row_pictured(
            "catalog-tray-app",
            app_icon(None, 18., p),
            tr.settings_tooltip,
            None,
            |_, _, _| {},
            ui,
            cx,
        ))
        .child(menu_row(
            "catalog-tray-exit",
            IconName::Power,
            tr.tray_exit,
            |_, _, _| {},
            ui,
            cx,
        ));

    let mut strip = h_flex().id("catalog-strip").gap_2();
    for index in 1..=30 {
        let tab = badge(format!("Tab {index}"), Tone::Neutral, p);
        strip = strip.child(tab.flex_shrink_0());
    }
    let none = Default::default();
    let strip = scroll_strip("catalog-strip", strip, &c.strip_scroll, &none, ui, cx);

    // Check boxes and radio buttons as the pages draw them today, live.
    let (checks, picked) = (c.checks, c.choice);
    let mut check_list = v_flex().gap_3();
    for index in 0..2 {
        check_list = check_list.child(
            h_flex()
                .id(ElementId::Name(format!("catalog-check-{index}").into()))
                .gap_2()
                .items_center()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.catalog.checks[index] = !this.catalog.checks[index];
                    cx.notify();
                }))
                .child(crate::widgets::check_box(checks[index], p))
                .child(div().text_sm().child(tr.catalog_choices[index])),
        );
    }
    let mut radio_list = v_flex().gap_3();
    for (index, &choice) in tr.catalog_choices.iter().enumerate() {
        radio_list = radio_list.child(
            h_flex()
                .id(ElementId::Name(format!("catalog-radio-{index}").into()))
                .gap_2()
                .items_center()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.catalog.choice = index;
                    cx.notify();
                }))
                .child(crate::programs_bar::radio(picked == index, p))
                .child(div().text_sm().child(choice)),
        );
    }
    let muted = v_flex()
        .gap_3()
        .child(code("radio_muted", p))
        .child(crate::programs_bar::radio_muted(true, p))
        .child(crate::programs_bar::radio_muted(false, p));
    let choices_now = h_flex()
        .gap_8()
        .items_start()
        .child(check_list)
        .child(radio_list)
        .child(muted);

    let keys = h_flex()
        .gap_4()
        .items_center()
        .child(crate::home::key_cap("Ctrl + K", p))
        .child(super::key_hint("Ctrl + T", p));
    let dividers = h_flex()
        .gap_8()
        .items_center()
        .child(
            h_flex()
                .items_center()
                .child(Icon::new(IconName::House).size(size_px(17.)))
                .child(super::menu::divider(true, p))
                .child(Icon::new(IconName::Settings).size(size_px(17.))),
        )
        .child(
            v_flex()
                .items_center()
                .child(Icon::new(IconName::House).size(size_px(17.)))
                .child(super::menu::divider(false, p))
                .child(Icon::new(IconName::Settings).size(size_px(17.))),
        );

    // The profile picture (profile.rs): the logo of a new profile, round or
    // a rounded square (30% of the side), at two sizes.
    let avatars = h_flex().gap_6().items_end().children(
        [
            (afla_core::profile::AvatarShape::Circle, 32.),
            (afla_core::profile::AvatarShape::Circle, 64.),
            (afla_core::profile::AvatarShape::Rounded, 32.),
            (afla_core::profile::AvatarShape::Rounded, 64.),
        ]
        .map(|(shape, size)| {
            v_flex()
                .gap_2()
                .items_center()
                .child(crate::profile::avatar(
                    &crate::profile::AvatarLook::Icon(afla_core::profile::AvatarIcon::Logo),
                    shape,
                    size,
                    p,
                ))
                .child(code(format!("{size} px"), p))
        }),
    );
    // The mark of a wheel-button scroll: still, going up, going down.
    let scroll_marks = h_flex().gap_8().items_end().children(
        [(false, false), (true, false), (false, true)]
            .into_iter()
            .zip(tr.catalog_scroll_states)
            .map(|((up, down), name)| {
                v_flex()
                    .gap_2()
                    .items_center()
                    .child(super::autoscroll::scroll_mark(up, down, p))
                    .child(div().text_xs().text_color(p.muted).child(name))
            }),
    );
    // The bottom buttons of the home page: resting, and in the middle of a press.
    use crate::home::CornerButton;
    let corner_buttons = h_flex().gap_6().items_center().children(
        [
            ("catalog-heart", CornerButton::Heart, tr.donate, None),
            ("catalog-star", CornerButton::Star, tr.star_label, None),
            (
                "catalog-disc",
                CornerButton::Discord,
                tr.home_opt_discord,
                None,
            ),
            (
                "catalog-heart-on",
                CornerButton::Heart,
                tr.donate,
                Some(0.12),
            ),
            (
                "catalog-star-on",
                CornerButton::Star,
                tr.star_label,
                Some(0.3),
            ),
            (
                "catalog-disc-on",
                CornerButton::Discord,
                tr.home_opt_discord,
                Some(0.3),
            ),
        ]
        .map(|(key, which, tip, part)| {
            crate::home::corner_button(key, which, tip.into(), part, false, ui, cx)
        }),
    );

    // A short list that scrolls, to show the scrollbar.
    let list = v_flex()
        .id("catalog-scroll-list")
        .size_full()
        .p_3()
        .gap_2()
        .overflow_y_scroll()
        .track_scroll(&c.list_scroll)
        .children((1..=20).map(|n| {
            div()
                .text_sm()
                .child(tr.catalog_row.replace("{n}", &n.to_string()))
        }));
    let scrollbar = div()
        .w(size_px(320.))
        .h(size_px(160.))
        .rounded(px(R_TILE))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .overflow_hidden()
        .child(scroll_frame("catalog-scrollbar", list, &c.list_scroll));

    // In a row, so each piece keeps its own width as on the pages (a plain
    // column would stretch it).
    let group = |name: &'static str, content: AnyElement| {
        v_flex()
            .gap_3()
            .child(code(name, p))
            .child(h_flex().child(content))
    };
    let proposed = |name: &'static str, content: AnyElement| {
        v_flex()
            .gap_3()
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(code(name, p))
                    .child(badge(tr.catalog_proposal, Tone::Accent, p)),
            )
            .child(h_flex().child(content))
    };
    card(p)
        .child(section_title(tr.catalog_components))
        .child(body_text(tr.catalog_states_note, p))
        .child(group("button · small_button", buttons.into_any_element()))
        .child(state_head)
        .child(icon_buttons)
        .child(switches)
        .child(group("segmented", segment.into_any_element()))
        .child(group("dropdown", menu))
        .child(group("segmented_with_fonts", fonts.into_any_element()))
        .child(group(
            "segmented_with_flags · flag",
            h_flex()
                .gap_4()
                .items_center()
                .child(flags)
                .child(flag(flag_path(Language::It), 28.))
                .into_any_element(),
        ))
        .child(group("segmented_with_icons", icons.into_any_element()))
        .child(group("segmented_with_colors", colors.into_any_element()))
        .child(group("segmented_with_counts", counts.into_any_element()))
        .child(group("choice_card", choices.into_any_element()))
        .child(group("layout_choice", layout))
        .child(group("badge", badges.into_any_element()))
        .child(group("notice_banner", notices.into_any_element()))
        .child(group("attention", careful.into_any_element()))
        .child(group(
            "headline, status line, page header",
            starts.into_any_element(),
        ))
        .child(group("usage_bar · moving_bar", bars.into_any_element()))
        .child(group("list_row · row_text", rows.into_any_element()))
        .child(group(
            "icon_badge · app_icon",
            icon_badges.into_any_element(),
        ))
        .child(group(
            "eyebrow · section_title · body_text · feature_line",
            texts.into_any_element(),
        ))
        .child(group("link_button", links.into_any_element()))
        .child(eyebrow(tr.catalog_tooltips, p))
        .child(body_text(tr.catalog_tooltip_note, p))
        .child(group("Tooltip (gpui-kit)", tooltips.into_any_element()))
        .child(eyebrow(tr.catalog_scrollbar, p))
        .child(group("scroll_frame", scrollbar.into_any_element()))
        .child(group("scroll_strip", strip.into_any_element()))
        .child(eyebrow(tr.catalog_search, p))
        .child(proposed("search_box", search.into_any_element()))
        .child(eyebrow(tr.catalog_field, p))
        .child(proposed("text_field", field.into_any_element()))
        .child(eyebrow(tr.catalog_panel, p))
        .child(proposed(
            "floating_panel · menu_row · menu_row_with · menu_row_pictured",
            tray.into_any_element(),
        ))
        .child(eyebrow(tr.catalog_checks, p))
        .child(group(
            "check_box · check_mark (widgets.rs) · radio (programs_bar.rs)",
            choices_now.into_any_element(),
        ))
        .child(eyebrow(tr.catalog_keys, p))
        .child(group("key_cap · key_hint", keys.into_any_element()))
        .child(eyebrow(tr.catalog_divider, p))
        .child(group("divider (menu.rs)", dividers.into_any_element()))
        .child(group("avatar (profile.rs)", avatars.into_any_element()))
        .child(eyebrow(tr.catalog_scroll_mark, p))
        .child(group(
            "scroll_mark (autoscroll.rs)",
            scroll_marks.into_any_element(),
        ))
        .child(eyebrow(tr.catalog_star, p))
        .child(body_text(tr.catalog_star_note, p))
        .child(group(
            "corner_button (home.rs)",
            corner_buttons.into_any_element(),
        ))
        .child(body_text(tr.catalog_to_build, p))
        .into_any_element()
}

// ---------------------------------------------------------------- Animations

/// The clock of the animations: replays them every few seconds (when asked),
/// lights and lets go of the demo glow, and keeps the frames coming while
/// anything moves. Called at the start of every catalog render.
fn tick(app: &mut AflaApp, window: &mut Window) {
    let c = &mut app.catalog;
    let m = Motion {
        level: c.level,
        speed: c.speed,
    };
    let every = Duration::from_secs_f32(REPLAY_EVERY / c.speed.max(0.1));
    if c.auto_replay && !m.off() && c.replay_since.elapsed() >= every {
        c.replay += 1;
        c.replay_since = Instant::now();
        c.demo_switch = !c.demo_switch;
    }
    // The demo glow is lit for the first half of each round.
    c.demo_hover.set_motion(m);
    let lit = c.replay_since.elapsed() < every / 2;
    if lit != c.demo_hover.is(DEMO_GLOW_KEY) {
        c.demo_hover.set(DEMO_GLOW_KEY.into(), lit);
    }
    if !m.off() {
        window.request_animation_frame();
    }
}

/// A new id at each replay: GPUI starts an animation under it again.
fn fresh(name: &str, replay: u32) -> ElementId {
    id2(name, &replay.to_string())
}

/// One animation: its name, its durations at 1x and the stage it plays on.
fn demo(
    name: &'static str,
    timing: impl Into<SharedString>,
    width: f32,
    stage: impl IntoElement,
    p: &Palette,
) -> Div {
    v_flex()
        .w(size_px(width))
        .gap_2()
        .p_4()
        .rounded(px(R_TILE))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(name),
        )
        .child(code(timing, p))
        .child(
            div()
                .relative()
                .min_h(size_px(120.))
                .flex()
                .items_center()
                .justify_center()
                .child(stage),
        )
}

fn animations(app: &AflaApp, tr: &'static Tr, ui: &Ui, cx: &mut Context<AflaApp>) -> AnyElement {
    use crate::motion::{
        DROPDOWN_DROP, DROPDOWN_MS, FLOATING_MENU_MS, FLOATING_MENU_SLIDE, SEARCH_OPEN_DROP,
        SEARCH_OPEN_MS, SETUP_PANEL_MS, SETUP_PANEL_RISE, SETUP_STEP_MS, SETUP_STEP_SLIDE,
        ease_out,
    };
    let p = &ui.p;
    let m = ui.m;
    let c = &app.catalog;
    let replay = c.replay;
    let names = tr.catalog_demo_names;
    let pair = |(full, minimal): (f32, f32)| {
        format!("{} {full} ms · {} {minimal} ms", tr.anim_full, tr.anim_min)
    };
    // Every animation of the preview's level: Off leaves things as they end.
    // With Minimal animations only fades, nothing moves (as on the pages).
    let animate =
        |element: Div, id: ElementId, length: Duration, step: fn(Div, f32) -> Div| -> AnyElement {
            let step: fn(Div, f32) -> Div = if m.full() {
                step
            } else {
                |element, t| element.opacity(t)
            };
            if m.off() {
                step(element, 1.).into_any_element()
            } else {
                element
                    .with_animation(id, Animation::new(length).with_easing(ease_out), step)
                    .into_any_element()
            }
        };
    let mut tiles: Vec<AnyElement> = Vec::new();

    // 0. Hover glow, lit and let go by the clock (the real `Hover`).
    let glow_ui = Ui {
        hover: c.demo_hover.clone(),
        ..ui.clone()
    };
    tiles.push(
        demo(
            names[0],
            format!(
                "{} 200 / 160 ms · {} 120 / 100 ms",
                tr.anim_full, tr.anim_min
            ),
            360.,
            button(
                DEMO_GLOW_KEY,
                tr.catalog_hover,
                Some(IconName::Sparkles),
                ButtonKind::Secondary,
                |_, _, _| {},
                &glow_ui,
                cx,
            ),
            p,
        )
        .into_any_element(),
    );

    // 1. The page entrance (motion::reveal): one for the whole page, its
    // blocks together.
    let blocks = reveal(
        h_flex().gap_2().children((0..5).map(|_| {
            div()
                .w(size_px(52.))
                .h(size_px(44.))
                .rounded(px(R_TILE))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
        })),
        id2("catalog-reveal", &replay.to_string()),
        m,
    );
    tiles.push(
        demo(
            names[1],
            format!(
                "{} {} ms · {} {} ms",
                tr.anim_full,
                crate::motion::REVEAL_MS,
                tr.anim_min,
                crate::motion::REVEAL_FADE_MS
            ),
            360.,
            blocks,
            p,
        )
        .into_any_element(),
    );

    // 2. The home page coming in (since 1/12/2026 with the page's own
    // entrance, its pieces together).
    let arriving = reveal(
        h_flex().gap_2().items_center().children((0..3).map(|_| {
            div()
                .w(size_px(52.))
                .h(size_px(44.))
                .rounded(px(R_TILE))
                .bg(p.surface)
                .border_1()
                .border_color(p.border)
        })),
        fresh("catalog-arrive", replay),
        m,
    );

    tiles.push(
        demo(
            names[2],
            format!(
                "{} {} ms · {} {} ms",
                tr.anim_full,
                crate::motion::REVEAL_MS,
                tr.anim_min,
                crate::motion::REVEAL_FADE_MS
            ),
            360.,
            arriving,
            p,
        )
        .into_any_element(),
    );

    // 3. A dropdown list.
    let list = floating_panel(p)
        .w(size_px(220.))
        .child(menu_row(
            "catalog-drop-0",
            IconName::Activity,
            tr.catalog_row.replace("{n}", "1"),
            |_, _, _| {},
            ui,
            cx,
        ))
        .child(menu_row(
            "catalog-drop-1",
            IconName::Rocket,
            tr.catalog_row.replace("{n}", "2"),
            |_, _, _| {},
            ui,
            cx,
        ));
    tiles.push(
        demo(
            names[3],
            format!("{DROPDOWN_MS} ms"),
            360.,
            animate(
                list,
                fresh("catalog-drop", replay),
                m.ms(DROPDOWN_MS),
                |list, t| list.opacity(t).mt(size_px(-DROPDOWN_DROP * (1. - t))),
            ),
            p,
        )
        .into_any_element(),
    );

    // 4. The search panel opening.
    let search = floating_panel(p).w(size_px(280.)).child(
        h_flex()
            .h(size_px(36.))
            .px_3()
            .gap_2()
            .items_center()
            .child(
                Icon::new(IconName::Search)
                    .size(size_px(15.))
                    .text_color(p.accent),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.dim)
                    .child(tr.search_placeholder),
            ),
    );
    tiles.push(
        demo(
            names[4],
            pair(SEARCH_OPEN_MS),
            360.,
            animate(
                search,
                fresh("catalog-search-open", replay),
                m.pick(SEARCH_OPEN_MS),
                |panel, t| panel.opacity(t).mt(size_px(-SEARCH_OPEN_DROP * (1. - t))),
            ),
            p,
        )
        .into_any_element(),
    );

    // 5. The floating menu opening, from the left, in the menu's own panel
    // (menu.rs: panel corners; a plain `panel` has square ones).
    let rows =
        v_flex()
            .p_2()
            .gap_1()
            .children(
                [IconName::House, IconName::Zap, IconName::Package].map(|icon| {
                    h_flex()
                        .h(size_px(30.))
                        .px_2()
                        .gap_2()
                        .items_center()
                        .child(Icon::new(icon).size(size_px(16.)).text_color(p.dim))
                        .child(
                            div()
                                .h(size_px(6.))
                                .w(size_px(70.))
                                .rounded_full()
                                .bg(p.track),
                        )
                }),
            );
    let floating = div()
        .h(size_px(116.))
        .child(AflaApp::menu_panel(rows, 170., false, p));
    tiles.push(
        demo(
            names[5],
            pair(FLOATING_MENU_MS),
            360.,
            animate(
                floating.relative(),
                fresh("catalog-floating", replay),
                m.pick(FLOATING_MENU_MS),
                |panel, t| {
                    panel
                        .opacity(t)
                        .left(size_px(-FLOATING_MENU_SLIDE * (1. - t)))
                },
            ),
            p,
        )
        .into_any_element(),
    );

    // 6. A switch, flipped at every round (switch.rs).
    tiles.push(
        demo(
            names[6],
            format!(
                "{} ms · {} ms",
                afla_core::slider::MOVE_MS,
                afla_core::slider::SINK_MS
            ),
            360.,
            crate::switch::switch(
                "catalog-demo-switch",
                c.demo_switch,
                |app, _, cx| {
                    app.catalog.demo_switch = !app.catalog.demo_switch;
                    cx.notify();
                },
                ui,
                cx,
            ),
            p,
        )
        .into_any_element(),
    );

    // 7. Read notifications leaving, one after the other (notifications::leaving_row).
    let since = c.replay_since.elapsed().as_secs_f32() * 1000. * m.speed;
    let rows = v_flex().w(size_px(280.)).children((0..3).map(|index| {
        let start = 600. + 50. * index as f32;
        let gone = if m.full() {
            ((since - start) / crate::notifications::VANISH_MS).clamp(0., 1.)
        } else if since >= start {
            1.
        } else {
            0.
        };
        let row = list_row(p)
            .child(icon_badge(IconName::Bell, p.accent, 28., p))
            .child(row_text(
                tr.catalog_row.replace("{n}", &(index + 1).to_string()),
                "12:00",
                p,
            ))
            .into_any_element();
        crate::notifications::leaving_row(row, gone)
    }));
    tiles.push(
        demo(
            names[7],
            format!(
                "{} {} ms · {} 0 ms",
                tr.anim_full,
                crate::notifications::VANISH_MS,
                tr.anim_min
            ),
            360.,
            rows,
            p,
        )
        .into_any_element(),
    );

    // 8. The text size sign: the real one, under the title bar.
    tiles.push(
        demo(
            names[8],
            format!(
                "{} ms (0 + {} ms)",
                crate::motion::ZOOM_SIGN_MS,
                crate::motion::ZOOM_SIGN_FADE_MS
            ),
            360.,
            button(
                "catalog-demo-toast",
                tr.catalog_show,
                Some(IconName::ZoomIn),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.zoom_toast = Some((Instant::now(), 1));
                    cx.notify();
                }),
                ui,
                cx,
            ),
            p,
        )
        .into_any_element(),
    );

    // 9. Downloads in progress, as in the title bar: the bar under the
    // downloads button, the arrow on the profile picture (title_bar.rs).
    let downloads_button = div()
        .relative()
        .child(icon_button(
            "catalog-download-button",
            IconName::Download,
            tr.catalog_demo_names[9],
            30.,
            p.background,
            Some(Box::new(|_, _, _| {})),
            ui,
            cx,
        ))
        .child(super::title_bar::download_meter(
            "catalog-download-meter",
            0.6,
            super::title_bar::METER_INSIDE,
            ui,
        ));
    let avatar = div()
        .relative()
        .child(crate::profile::avatar(
            &crate::profile::AvatarLook::Icon(afla_core::profile::AvatarIcon::Logo),
            afla_core::profile::AvatarShape::Circle,
            30.,
            p,
        ))
        .child(super::title_bar::download_arrow(ui));
    let downloads = h_flex()
        .gap_8()
        .items_center()
        .px_4()
        .py_3()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .child(downloads_button)
        .child(avatar);
    tiles.push(
        demo(
            names[9],
            format!(
                "{} {} ms · {} / {}: 0 ms",
                tr.anim_full,
                super::title_bar::DOWNLOAD_SWEEP_MS,
                tr.anim_min,
                tr.anim_off
            ),
            360.,
            downloads,
            p,
        )
        .into_any_element(),
    );

    // 10. Where a search landed (widgets::flash_card).
    tiles.push(
        demo(
            names[10],
            "2600 ms",
            360.,
            flash_card(
                card(p)
                    .w(size_px(280.))
                    .child(body_text(tr.catalog_flash, p)),
                &format!("catalog-{replay}"),
                true,
                p,
                m,
            ),
            p,
        )
        .into_any_element(),
    );

    // 11. The first-run setup: its panel rises, its step slides in.
    let step = animate(
        div().relative().child(body_text(tr.catalog_choices[0], p)),
        fresh("catalog-setup-step", replay),
        m.pick(SETUP_STEP_MS),
        |step, t| step.opacity(t).left(px(SETUP_STEP_SLIDE * (1. - t))),
    );
    let setup = animate(
        card(p)
            .w(size_px(260.))
            .child(section_title("1 / 8"))
            .child(step),
        fresh("catalog-setup-panel", replay),
        m.pick(SETUP_PANEL_MS),
        |panel, t| panel.opacity(t).mt(size_px(SETUP_PANEL_RISE * (1. - t))),
    );
    tiles.push(
        demo(
            names[11],
            format!("{} · {}", pair(SETUP_PANEL_MS), pair(SETUP_STEP_MS)),
            360.,
            setup,
            p,
        )
        .into_any_element(),
    );

    // 12. The help hint: the corner button calls with two pulses, the bubble
    // slides in (home.rs).
    let disc = div()
        .id("catalog-calling-button")
        .size(size_px(40.))
        .flex_shrink_0()
        .rounded_full()
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .child(
            svg()
                .path(DISCORD_ICON)
                .size(size_px(18.))
                .text_color(p.text),
        );
    let close = icon_button(
        "catalog-bubble-close",
        IconName::X,
        tr.close,
        28.,
        p.surface,
        Some(Box::new(|_, _, _| {})),
        ui,
        cx,
    );
    let hint = h_flex()
        .id(fresh("catalog-hint", replay))
        .gap_3()
        .items_center()
        .child(crate::home::calling(disc, "catalog-calling", ui))
        .child(crate::home::hint_bubble(
            "catalog-bubble",
            tr.help_title,
            tr.help_text,
            close,
            ui,
        ));
    tiles.push(
        demo(
            names[12],
            format!(
                "{} + {} ms · {} 360 ms · {} 180 ms",
                crate::motion::HINT_WAIT_MS,
                crate::motion::HINT_PULSE_MS,
                tr.anim_full,
                tr.anim_min
            ),
            740.,
            hint,
            p,
        )
        .into_any_element(),
    );

    // 13. The title bar's search box coming back (title_bar::fade_in).
    let pill = h_flex()
        .w(size_px(240.))
        .h(size_px(30.))
        .px_3()
        .gap_2()
        .items_center()
        .rounded(px(R_CONTROL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .child(
            Icon::new(IconName::Search)
                .size(size_px(15.))
                .text_color(p.dim),
        )
        .child(
            div()
                .text_xs()
                .text_color(p.dim)
                .child(tr.search_placeholder),
        );
    tiles.push(
        demo(
            names[13],
            "260 ms",
            360.,
            div()
                .id(fresh("catalog-fade", replay))
                .child(super::title_bar::fade_in(
                    "catalog-fade-in",
                    pill.into_any_element(),
                    m,
                )),
            p,
        )
        .into_any_element(),
    );

    // 14 and 16. (The title bar fade and the app opening were removed on
    // 1/12/2026, the author's decision: the app opens at once.)

    // The Optimization page: its optimizations rise one after the other, the
    // risk levels of "apply in one go" light up, then a light crosses what it
    // turned on (crate::optimize_page).
    let small = |color: Hsla| {
        div()
            .w(size_px(44.))
            .h(size_px(36.))
            .rounded(px(R_TILE))
            .bg(p.surface)
            .border_1()
            .border_color(color)
    };
    let rising = h_flex().gap_2().children((0..5).map(|turn| {
        crate::optimize_page::rise_into_place(
            small(p.border),
            Some((replay.to_string().into(), Some(turn))),
            &format!("catalog-rise-{turn}"),
            m,
        )
    }));
    tiles.push(
        demo(
            names[14],
            format!(
                "{} · {} {} ms",
                pair(crate::motion::OPT_RISE_MS),
                tr.anim_full,
                crate::motion::OPT_STAGGER_MS
            ),
            360.,
            rising,
            p,
        )
        .into_any_element(),
    );
    let lighting = h_flex().gap_2().children((0..4).map(|index| {
        crate::optimize_page::light_level(
            div().child(small(p.risk[index]).bg(p.risk[index].opacity(0.17))),
            fresh(&format!("catalog-level-{index}"), replay),
            index,
            m,
        )
    }));
    tiles.push(
        demo(
            names[15],
            format!(
                "{} {} ms + {} ms",
                tr.anim_full,
                crate::motion::OPT_LEVEL_MS,
                crate::motion::OPT_LEVEL_STAGGER_MS
            ),
            360.,
            lighting,
            p,
        )
        .into_any_element(),
    );
    let swept = v_flex().gap_2().children((0..3).map(|turn| {
        div()
            .relative()
            .overflow_hidden()
            .w(size_px(240.))
            .h(size_px(28.))
            .rounded(px(R_TILE))
            .bg(p.surface)
            .border_1()
            .border_color(p.border)
            .children(crate::optimize_page::sweep_light(
                Some((replay, turn)),
                &format!("catalog-sweep-{turn}"),
                p,
                m,
            ))
    }));
    tiles.push(
        demo(
            names[16],
            format!(
                "{} {} ms + {} ms",
                tr.anim_full,
                crate::motion::OPT_SWEEP_MS,
                crate::motion::OPT_SWEEP_STEP_MS
            ),
            360.,
            swept,
            p,
        )
        .into_any_element(),
    );

    // The loading balls (Knock, chosen by the author): plain, the one carrying
    // the energy lit. Beside it, as it stands with animations Minimal or Off.
    let still = Motion {
        level: AnimationLevel::Off,
        speed: m.speed,
    };
    let loaders = h_flex()
        .gap_8()
        .items_end()
        .child(
            v_flex()
                .gap_2()
                .items_center()
                .child(loading_balls(c.loading_since, p, m))
                .child(code(tr.anim_full, p)),
        )
        .child(
            v_flex()
                .gap_2()
                .items_center()
                .child(loading_balls(c.loading_since, p, still))
                .child(code(format!("{} · {}", tr.anim_min, tr.anim_off), p)),
        );

    let replay_button = button(
        "catalog-motion-replay",
        tr.catalog_replay,
        Some(IconName::RotateCcw),
        ButtonKind::Primary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.catalog.replay += 1;
            this.catalog.replay_since = Instant::now();
            this.catalog.demo_switch = !this.catalog.demo_switch;
            cx.notify();
        }),
        ui,
        cx,
    );
    let auto = crate::switch::switch(
        "catalog-auto-replay",
        c.auto_replay,
        |app, _, cx| {
            app.catalog.auto_replay = !app.catalog.auto_replay;
            app.catalog.replay_since = Instant::now();
            cx.notify();
        },
        ui,
        cx,
    );
    card(p)
        .child(section_title(tr.catalog_motion))
        .child(body_text(tr.catalog_motion_note, p))
        .child(
            h_flex()
                .gap_5()
                .items_center()
                .child(replay_button)
                .child(auto)
                .child(div().text_sm().child(tr.catalog_replay_auto)),
        )
        .child(h_flex().flex_wrap().gap_4().items_start().children(tiles))
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(eyebrow(tr.catalog_loading, p))
                .child(badge(tr.catalog_proposal, Tone::Accent, p)),
        )
        .child(body_text(tr.catalog_loading_note, p))
        .child(loaders)
        .into_any_element()
}

// ---------------------------------------------------------------- Optimization cards

/// The real cards of the Optimization page, with made-up states: their
/// switches flip this page's own copy, never Windows.
fn tweak_cards(app: &AflaApp, tr: &'static Tr, ui: &Ui, cx: &mut Context<AflaApp>) -> AnyElement {
    use crate::optimize_page::{TweakCardLook, tweak_card_view};
    use afla_core::tweaks::{Risk, TweakId};
    let p = &ui.p;
    let s = settings(cx);
    let states = app.catalog.tweaks;
    // Every risk level in every view; they light under the real mouse, like
    // on the page.
    let items = [
        (TweakId::GameMode, Risk::Safe),
        (TweakId::GameDvr, Risk::Low),
        (TweakId::StartupDelay, Risk::Medium),
        (TweakId::MenuDelay, Risk::High),
    ];
    let mut examples = Vec::new();
    for (view, layout) in [ViewLayout::List, ViewLayout::Grid, ViewLayout::Tiles]
        .into_iter()
        .enumerate()
    {
        for (index, (id, risk)) in items.into_iter().enumerate() {
            let n = view * 4 + index;
            // In the list and the tiles, one "switched on by AFLA" (put back by
            // Windows while it is off); in the list, one that can't be read.
            let by_afla = layout != ViewLayout::Grid && risk == Risk::Low;
            let unreadable = layout == ViewLayout::List && risk == Risk::High;
            examples.push((n, id, risk, layout, unreadable, by_afla));
        }
    }
    let mut cards: Vec<(ViewLayout, AnyElement)> = Vec::new();
    for (n, id, risk, layout, unreadable, by_afla) in examples {
        let key = format!("catalog-tweak-{n}");
        let toggle: crate::switch::Toggle = std::rc::Rc::new(move |app, _, cx| {
            app.catalog.tweaks[n] = !app.catalog.tweaks[n];
            cx.notify();
        });
        let look = TweakCardLook {
            id,
            key: key.clone(),
            switch_key: format!("catalog-tweak-switch-{n}"),
            risk,
            state: if unreadable {
                Err("0x80070005".into())
            } else {
                Ok(states[n])
            },
            by_afla,
            highlighted: false,
            toggle,
            // The low one needs the administrator: its lock shows in Pro mode.
            admin: risk == Risk::Low,
            labels: true,
            open: None,
            rise: None,
            sweep: None,
            first: n % 4 == 0,
        };
        let element = tweak_card_view(look, layout, s, tr, ui, cx);
        cards.push((layout, element));
    }
    // As on the page: the list in one panel, the grid and the tiles in columns.
    let mut views: [Vec<AnyElement>; 3] = Default::default();
    for (layout, element) in cards {
        views[layout as usize].push(element);
    }
    let [list, grid, tiles] = views;
    let list = div()
        .w(size_px(760.))
        .child(crate::optimize_page::cards_box(
            ViewLayout::List,
            list,
            s,
            p,
            cx,
        ));
    // Fixed columns: the page's grids measure their own width.
    let grid = div()
        .w(size_px(880.))
        .grid()
        .grid_cols(3)
        .gap(size_px(14.))
        .children(grid);
    let tiles = div()
        .w(size_px(1180.))
        .grid()
        .grid_cols(4)
        .gap(size_px(10.))
        .children(tiles);
    card(p)
        .child(section_title(tr.catalog_tweaks))
        .child(body_text(tr.catalog_tweaks_note, p))
        .child(code(tr.view_list, p))
        .child(list)
        .child(code(tr.view_grid, p))
        .child(grid)
        .child(code(tr.view_tiles, p))
        .child(tiles)
        .into_any_element()
}

// ---------------------------------------------------------------- Tables and charts

/// gpui-kit's table as the Processes page draws it, and the charts proposed
/// for the monitor (none of the pages has one yet).
fn data_views(app: &AflaApp, tr: &'static Tr, ui: &Ui, cx: &App) -> AnyElement {
    let p = &ui.p;
    let m = ui.m;
    // In pixels like its columns (gpui-kit's widths don't follow the text
    // size), so it doesn't cut them at smaller text.
    let table = div()
        .w(px(560.))
        .h(px(268.))
        .rounded(px(R_TILE))
        .overflow_hidden()
        .border_1()
        .border_color(p.border)
        .relative()
        .child(
            DataTable::new(&app.catalog.table)
                .with_size(gpui_kit::component::Size::Size(crate::widgets::table_row(
                    cx,
                )))
                .stripe(true)
                .bordered(false)
                .scrollbar_visible(false, true),
        )
        .child(crate::widgets::table_rail(
            "catalog-table",
            &app.catalog.table,
            cx,
        ));

    // Made-up readings, 0-100: CPU, memory, graphics card, disk, network.
    let wave = |i: usize, base: f64, slow: f64, fast: f64| {
        (base + slow * (i as f64 * 0.35).sin() + fast * (i as f64 * 1.3).cos()).clamp(0., 100.)
    };
    let readings: Vec<(usize, [f64; 5])> = (0..40)
        .map(|i| {
            (
                i,
                [
                    wave(i, 32., 14., 6.),
                    wave(i, 58., 4., 2.),
                    wave(i, 40., 20., 8.),
                    wave(i, 22., 10., 12.),
                    wave(i, 15., 9., 7.),
                ],
            )
        })
        .collect();
    let colors = p.series.all();
    let fade = |color: Hsla| {
        linear_gradient(
            180.,
            linear_color_stop(color.opacity(0.32), 0.),
            linear_color_stop(color.opacity(0.), 1.),
        )
    };
    let area = AreaChart::new(readings.clone())
        .id("catalog-chart-area")
        .x(|reading| reading.0.to_string())
        .y(|reading| reading.1[1])
        .stroke(colors[1])
        .fill(fade(colors[1]))
        .y(|reading| reading.1[0])
        .stroke(colors[0])
        .fill(fade(colors[0]))
        .natural()
        .x_axis(false)
        .y_domain(0., 100.)
        .appear(m.full());
    // How much each part is in use now (made up, still: live data never
    // animates), as a bar and as a ring (gpui-kit's pie chart with a hole).
    const NOW: [f32; 5] = [34., 58., 72., 21., 9.];
    let usage_rows = v_flex()
        .w(size_px(480.))
        .gap_3()
        .children((0..5).map(|series| {
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    h_flex()
                        .w(size_px(130.))
                        .flex_shrink_0()
                        .gap_2()
                        .items_center()
                        .child(series_mark(series, colors[series]))
                        .child(div().text_sm().child(tr.catalog_series[series])),
                )
                .child(code("0", p))
                .child(
                    div()
                        .flex_1()
                        .child(usage_bar(NOW[series], colors[series], 8., p)),
                )
                .child(code("100", p))
                .child(
                    div()
                        .w(size_px(44.))
                        .flex_shrink_0()
                        .text_right()
                        .font_family(MONO)
                        .text_sm()
                        .child(format!("{}%", NOW[series])),
                )
        }));
    let track = p.track;
    let rings = h_flex().gap_6().flex_wrap().children((0..5).map(|series| {
        let color = colors[series];
        let parts = [(NOW[series], color), (100. - NOW[series], track)];
        v_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .relative()
                    .size(size_px(112.))
                    .child(
                        PieChart::new(parts)
                            .id(ElementId::Name(format!("catalog-ring-{series}").into()))
                            .value(|part| part.0)
                            .color(|part| part.1)
                            .inner_radius_ratio(0.78)
                            .interactive(false)
                            .appear(false),
                    )
                    .child(
                        v_flex()
                            .absolute()
                            .top_0()
                            .left_0()
                            .size_full()
                            .items_center()
                            .justify_center()
                            .child(
                                div()
                                    .font_family(MONO)
                                    .font_weight(FontWeight::BOLD)
                                    .text_base()
                                    .child(format!("{}%", NOW[series])),
                            )
                            .child(div().text_xs().text_color(p.dim).child(tr.catalog_of_100)),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(series_mark(series, colors[series]))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child(tr.catalog_series[series]),
                    ),
            )
    }));
    let legend = |series: usize| {
        h_flex()
            .gap_2()
            .items_center()
            .child(series_mark(series, colors[series]))
            .child(div().text_xs().child(tr.catalog_series[series]))
    };
    let lines = (0..5).map(|series| {
        v_flex()
            .w(size_px(270.))
            .gap_2()
            .child(legend(series))
            .child(
                div().h(size_px(90.)).child(
                    LineChart::new(readings.clone())
                        .id(ElementId::Name(
                            format!("catalog-chart-line-{series}").into(),
                        ))
                        .x(|reading| reading.0.to_string())
                        .y(move |reading| reading.1[series])
                        .stroke(colors[series])
                        .natural()
                        .x_axis(false)
                        .y_domain(0., 100.)
                        .appear(m.full()),
                ),
            )
    });
    let red = colors[0];
    let cores: Vec<(String, f64)> = (0..8)
        .map(|core| (format!("{core}"), wave(core * 5, 35., 25., 15.)))
        .collect();
    let bars = BarChart::new(cores)
        .id("catalog-chart-bars")
        .band(|core| core.0.clone())
        .value(|core| core.1)
        .fill(move |_, _, _, _| red)
        .appear(m.full());
    card(p)
        .child(section_title(tr.catalog_table))
        .child(body_text(tr.catalog_table_note, p))
        .child(table)
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(section_title(tr.catalog_charts))
                .child(badge(tr.catalog_proposal, Tone::Accent, p)),
        )
        .child(body_text(tr.catalog_charts_note, p))
        .child(apple_chart(tr, p))
        .child(code("AreaChart", p))
        .child(
            v_flex()
                .gap_2()
                .child(h_flex().gap_4().child(legend(0)).child(legend(1)))
                .child(div().w(size_px(560.)).h(size_px(180.)).child(area)),
        )
        .child(code("LineChart", p))
        .child(
            h_flex()
                .w(size_px(580.))
                .flex_wrap()
                .gap_5()
                .children(lines),
        )
        .child(code("BarChart", p))
        .child(div().w(size_px(560.)).h(size_px(180.)).child(bars))
        .child(code("usage_bar · PieChart", p))
        .child(body_text(tr.catalog_usage_note, p))
        .child(usage_rows)
        .child(rings)
        .into_any_element()
}

// ---------------------------------------------------------------- Corners

/// Each radius drawn 4 times bigger, as a technical drawing: the straight
/// lines of the two sides meeting in the sharp corner, the curve's center, and
/// the radius to the two points where the curve turns straight.
fn corner_details(tr: &'static Tr, p: &Palette) -> Div {
    const SCALE: f32 = 4.;
    let detail = |name: &'static str, radius: f32| {
        let r = radius * SCALE;
        // Room before the corner, and how much of the straight sides shows.
        let (pad, arm) = (18., r + 44.);
        let size = pad + arm;
        let line = |left: f32, top: f32, width: f32, height: f32, color: Hsla| {
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .bg(color)
        };
        let dot = |left: f32, top: f32, side: f32| {
            div()
                .absolute()
                .left(px(left - side / 2.))
                .top(px(top - side / 2.))
                .size(px(side))
                .rounded_full()
                .bg(p.accent)
        };
        let drawing = div()
            .relative()
            .size(px(size))
            .overflow_hidden()
            // The shape, cut by the drawing: only its corner shows.
            .child(
                div()
                    .absolute()
                    .left(px(pad))
                    .top(px(pad))
                    .size(px(arm + 40.))
                    .rounded(px(r))
                    .bg(p.raised)
                    .border(px(SCALE))
                    .border_color(p.border_strong),
            )
            // The straight lines of the sides, on to the sharp corner and past it.
            .child(line(4., pad, size - 4., 1., p.muted))
            .child(line(pad, 4., 1., size - 4., p.muted))
            // The radius, from the center to the two ends of the curve.
            .child(line(pad, pad + r, r, 1., p.accent))
            .child(line(pad + r, pad, 1., r, p.accent))
            .child(dot(pad + r, pad + r, 7.))
            .child(dot(pad + r, pad, 5.))
            .child(dot(pad, pad + r, 5.));
        v_flex()
            .gap_2()
            .child(drawing)
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(code(
                format!("{} {radius} px · ×4 = {r} px", tr.catalog_radius),
                p,
            ))
    };
    v_flex()
        .gap_3()
        .child(eyebrow(tr.catalog_corners, p))
        .child(body_text(tr.catalog_corners_note, p))
        .child(
            h_flex()
                .gap_8()
                .flex_wrap()
                .items_end()
                .child(detail("R_PANEL", R_PANEL))
                .child(detail("R_TILE", R_TILE))
                .child(detail("R_CONTROL", R_CONTROL))
                .child(detail("R_INNER", R_INNER)),
        )
}

// ---------------------------------------------------------------- The skills

// Since 1/12/2026 the app follows two design skills chosen by the author:
// "apple-design" (Apple's Human Interface Guidelines) and Emil Kowalski's
// motion skills (emil-design-eng, choreograph). These sections show what
// they check, with the numbers worked out live, and where the app departs.

/// Lines with a small mark in front, each free to wrap.
fn lines(items: &[&'static str], p: &Palette) -> Div {
    v_flex().gap_2().children(items.iter().map(|line| {
        h_flex()
            .gap_3()
            .items_start()
            .child(
                div()
                    .mt(size_px(7.))
                    .size(size_px(5.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(p.dim),
            )
            .child(div().flex_1().min_w_0().child(body_text(*line, p)))
    }))
}

/// "Passes" or "fails".
fn pass_badge(ok: bool, tr: &'static Tr, p: &Palette) -> Div {
    if ok {
        badge(tr.catalog_pass, Tone::Success, p)
    } else {
        badge(tr.catalog_fail, Tone::Accent, p)
    }
}

/// The skills' verdict on the app.
fn skills(tr: &'static Tr, p: &Palette) -> AnyElement {
    card(p)
        .child(section_title(tr.catalog_skills_title))
        .child(lines(&tr.catalog_skills_verdict, p))
        .into_any_element()
}

/// Each color's role and its contrast on the panel, worked out live.
fn contrast_roles(tr: &'static Tr, p: &Palette) -> AnyElement {
    let weakest_line = p
        .series
        .all()
        .into_iter()
        .min_by(|a, b| contrast(*a, p.surface).total_cmp(&contrast(*b, p.surface)))
        .unwrap_or(p.accent);
    // (foreground, background, minimum): text 4.5:1, lines and icons 3:1.
    let pairs = [
        (p.text, p.surface, 4.5),
        (p.muted, p.surface, 4.5),
        (p.dim, p.surface, 4.5),
        (p.on_accent, p.accent_fill, 4.5),
        (p.accent_text, p.surface, 4.5),
        (p.green_text, p.surface, 4.5),
        (p.accent, p.surface, 3.),
        (weakest_line, p.surface, 3.),
    ];
    let cell = |width: f32| div().w(size_px(width)).flex_shrink_0();
    let head = h_flex()
        .gap_4()
        .pb_2()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.muted)
        .child(cell(260.).child(tr.catalog_contrast_head[0]))
        .child(cell(90.).child(tr.catalog_contrast_head[1]))
        .child(cell(180.).child(tr.catalog_contrast_head[2]))
        .child(div().flex_1().child(tr.catalog_contrast_head[3]));
    let rows = pairs
        .into_iter()
        .zip(tr.catalog_contrast_roles)
        .map(|((fg, bg, minimum), role)| {
            let ratio = contrast(fg, bg);
            h_flex()
                .gap_4()
                .py_2()
                .items_center()
                .border_t_1()
                .border_color(p.border)
                .child(cell(260.).text_sm().child(role))
                .child(
                    cell(90.).child(
                        div()
                            .w(size_px(56.))
                            .h(size_px(28.))
                            .rounded(px(R_CONTROL))
                            .bg(bg)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(fg)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_sm()
                            .child("Aa"),
                    ),
                )
                .child(cell(180.).child(code(format!("{} / {}", hex(fg), hex(bg)), p)))
                .child(
                    h_flex()
                        .flex_1()
                        .gap_3()
                        .items_center()
                        .child(
                            div()
                                .font_family(MONO)
                                .text_sm()
                                .child(format!("{ratio:.2}:1 ≥ {minimum}:1")),
                        )
                        .child(pass_badge(ratio >= minimum, tr, p)),
                )
        });
    let hue_row = |swatches: Vec<Hsla>, line: &'static str| {
        h_flex()
            .gap_3()
            .items_center()
            .child(h_flex().gap_1().children(swatches.into_iter().map(|color| {
                div()
                    .size(size_px(18.))
                    .rounded(px(5.))
                    .bg(color)
                    .border_1()
                    .border_color(p.border)
            })))
            .child(div().flex_1().min_w_0().text_sm().child(line))
    };
    card(p)
        .child(section_title(tr.catalog_contrast_title))
        .child(body_text(tr.catalog_contrast_note, p))
        .child(v_flex().child(head).children(rows))
        .child(eyebrow(tr.catalog_meanings_title, p))
        .child(hue_row(
            vec![p.accent_fill, p.series.cpu, p.risk[3], p.accent_text],
            tr.catalog_meanings[0],
        ))
        .child(hue_row(
            vec![p.risk[0], p.series.gpu, p.green],
            tr.catalog_meanings[1],
        ))
        .child(hue_row(
            vec![p.risk[2], p.series.disk],
            tr.catalog_meanings[2],
        ))
        .child(body_text(tr.catalog_meanings_note, p))
        .into_any_element()
}

/// The risk and chart colors side by side in the three themes, each with its
/// contrast on that theme's panel (Apple: every color works dark and light).
fn coherence(tr: &'static Tr, p: &Palette) -> AnyElement {
    let themes = [ThemeChoice::Dark, ThemeChoice::Oled, ThemeChoice::Light].map(Palette::new);
    type Pick = Box<dyn Fn(&Palette) -> Hsla>;
    // (name, pick, needs 3:1)
    let mut rows: Vec<(String, Pick, bool)> = Vec::new();
    for level in 0..4 {
        rows.push((
            tr.risk_names[level].to_string(),
            Box::new(move |p: &Palette| p.risk[level]),
            true,
        ));
        rows.push((
            format!("{} · {}", tr.risk_names[level], tr.catalog_coherence_light),
            Box::new(move |p: &Palette| p.risk_glow[level]),
            false,
        ));
    }
    for (series, name) in tr.catalog_series.iter().enumerate() {
        rows.push((
            name.to_string(),
            Box::new(move |p: &Palette| p.series.all()[series]),
            true,
        ));
    }
    let head = h_flex()
        .gap_4()
        .pb_2()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.muted)
        .child(div().w(size_px(180.)).flex_shrink_0())
        .children(
            [tr.theme_dark, "OLED", tr.theme_light]
                .map(|name| div().flex_1().min_w_0().child(name)),
        );
    let body = rows.into_iter().map(|(name, pick, needs)| {
        h_flex()
            .gap_4()
            .py_2()
            .items_center()
            .border_t_1()
            .border_color(p.border)
            .child(div().w(size_px(180.)).flex_shrink_0().text_sm().child(name))
            .children(themes.iter().map(|theme| {
                let color = pick(theme);
                let ratio = contrast(color, theme.surface);
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .size(size_px(26.))
                            .flex_shrink_0()
                            .rounded(px(6.))
                            .bg(theme.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(div().size(size_px(14.)).rounded_full().bg(color)),
                    )
                    .child(code(format!("{} · {ratio:.2}:1", hex(color)), p))
                    .when(needs, |cell| cell.child(pass_badge(ratio >= 3., tr, p)))
            }))
    });
    card(p)
        .child(section_title(tr.catalog_coherence_title))
        .child(body_text(tr.catalog_coherence_note, p))
        .child(v_flex().child(head).children(body))
        .into_any_element()
}

/// Where a text size stands against Apple's desktop sizes (13 default, 10
/// minimum).
fn type_check(size: f32, tr: &'static Tr, p: &Palette) -> Div {
    if size >= 13. {
        badge(tr.catalog_type_checks[0], Tone::Success, p)
    } else if size >= 10. {
        badge(tr.catalog_type_checks[1], Tone::Neutral, p)
    } else {
        badge(tr.catalog_type_checks[2], Tone::Accent, p)
    }
}

/// The app's controls against Apple's desktop sizes (28 default, 20 minimum).
fn apple_sizes(tr: &'static Tr, ui: &Ui, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = &ui.p;
    // 0 at the default or above, 1 under the default, 2 under the minimum.
    const CHECKS: [usize; 7] = [0, 0, 0, 0, 0, 0, 2];
    let rows = tr
        .catalog_size_rows
        .into_iter()
        .zip(CHECKS)
        .map(|((name, size), check)| {
            h_flex()
                .gap_4()
                .py_2()
                .items_center()
                .border_t_1()
                .border_color(p.border)
                .child(div().flex_1().min_w_0().text_sm().child(name))
                .child(div().w(size_px(110.)).flex_shrink_0().child(code(size, p)))
                .child(
                    h_flex()
                        .w(size_px(240.))
                        .flex_shrink_0()
                        .child(match check {
                            0 => badge(tr.catalog_size_checks[0], Tone::Success, p),
                            1 => badge(tr.catalog_size_checks[1], Tone::Neutral, p),
                            _ => badge(tr.catalog_size_checks[2], Tone::Accent, p),
                        }),
                )
        });
    let sample = |key: &'static str, size: f32, label: &'static str, cx: &mut Context<AflaApp>| {
        v_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .h(size_px(40.))
                    .flex()
                    .items_center()
                    .child(icon_button(
                        key,
                        IconName::Bell,
                        label,
                        size,
                        p.surface,
                        Some(Box::new(|_, _, _| {})),
                        // Lit as under the mouse, so its size shows.
                        &lit(ui, key),
                        cx,
                    )),
            )
            .child(div().text_xs().text_color(p.muted).child(label))
    };
    card(p)
        .child(section_title(tr.catalog_sizes_title))
        .child(body_text(tr.catalog_sizes_note, p))
        .child(v_flex().children(rows))
        .child(
            h_flex()
                .gap_6()
                .child(sample(
                    "catalog-apple-icon-24",
                    24.,
                    tr.catalog_icon_today,
                    cx,
                ))
                .child(sample(
                    "catalog-apple-icon-28",
                    28.,
                    tr.catalog_icon_proposal,
                    cx,
                )),
        )
        .into_any_element()
}

/// A series' own mark, so color is never the only cue: dot, square, ring,
/// hollow square, dash.
fn series_mark(series: usize, color: Hsla) -> Div {
    let mark = div().flex_shrink_0();
    match series {
        0 => mark.size(size_px(10.)).rounded_full().bg(color),
        1 => mark.size(size_px(10.)).rounded(px(2.)).bg(color),
        2 => mark
            .size(size_px(10.))
            .rounded_full()
            .border_2()
            .border_color(color),
        3 => mark
            .size(size_px(10.))
            .rounded(px(2.))
            .border_2()
            .border_color(color),
        _ => mark.w(size_px(12.)).h(size_px(4.)).rounded_full().bg(color),
    }
}

/// A chart the way Apple wants it: what it shows, its message in a sentence,
/// a fixed 0-100% scale.
fn apple_chart(tr: &'static Tr, p: &Palette) -> AnyElement {
    let readings: Vec<(usize, f64)> = (0..40)
        .map(|i| {
            let x = i as f64;
            (
                i,
                (32. + 14. * (x * 0.35).sin() + 6. * (x * 1.3).cos()).clamp(0., 100.),
            )
        })
        .collect();
    let average = readings.iter().map(|r| r.1).sum::<f64>() / readings.len() as f64;
    let peak = readings.iter().map(|r| r.1).fold(0., f64::max);
    let chart = LineChart::new(readings)
        .id("catalog-apple-chart")
        .x(|reading| reading.0.to_string())
        .y(|reading| reading.1)
        .stroke(p.series.cpu)
        .natural()
        .x_axis(false)
        .y_domain(0., 100.)
        .appear(false);
    let scale = v_flex()
        .h(size_px(160.))
        .justify_between()
        .items_end()
        .children(["100%", "50%", "0%"].map(|label| code(label, p)));
    v_flex()
        .gap_3()
        .child(body_text(tr.catalog_hig_charts_note, p))
        .child(
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(series_mark(0, p.series.cpu))
                        .child(
                            div()
                                .text_base()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(tr.catalog_chart_name),
                        ),
                )
                .child(div().text_sm().text_color(p.muted).child(format!(
                    "{} {average:.0}%, {} {peak:.0}%: {}",
                    tr.catalog_average, tr.catalog_peak, tr.catalog_calm
                ))),
        )
        .child(
            h_flex()
                .gap_3()
                .items_start()
                .child(scale)
                .child(div().w(size_px(560.)).h(size_px(160.)).child(chart)),
        )
        .into_any_element()
}

/// Every animation of the app before and after the skills.
fn skill_motion(tr: &'static Tr, p: &Palette) -> AnyElement {
    let row = |cells: [&'static str; 4], head: bool| {
        h_flex()
            .w_full()
            .gap_4()
            .py_2()
            .items_start()
            .border_t_1()
            .border_color(p.border)
            .children(cells.into_iter().enumerate().map(move |(index, cell)| {
                div()
                    .when(index == 0, |cell| cell.w(size_px(190.)).flex_shrink_0())
                    .when(index > 0, |cell| cell.flex_1())
                    .min_w_0()
                    .text_sm()
                    .when(head, |cell| cell.font_weight(FontWeight::SEMIBOLD))
                    .when(!head && index == 2, |cell| cell.text_color(p.text))
                    .when(!head && index != 2, |cell| cell.text_color(p.muted))
                    .child(cell)
            }))
    };
    card(p)
        .child(section_title(tr.catalog_motion_title))
        .child(body_text(tr.catalog_motion_skills_note, p))
        .child(
            v_flex().child(row(tr.catalog_motion_head, true)).children(
                tr.catalog_motion_rows
                    .iter()
                    .map(|cells| row(*cells, false)),
            ),
        )
        .child(body_text(tr.catalog_sources, p))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::ICONS;
    use std::collections::BTreeSet;
    use std::path::Path;

    /// The catalog draws every component of the app's shared library
    /// (widgets.rs and the switch), so it can stand as the complete reference
    /// the author asked for (1/12/2026). Helpers that draw nothing by
    /// themselves, and the page layouts the catalog itself sits in, are left
    /// out by name.
    #[test]
    fn the_catalog_shows_every_component_of_the_app() {
        const NOT_COMPONENTS: [&str; 19] = [
            // The frame of a page whose list fills the window.
            "list_page",
            // The clickable `sort_title`, which the catalog shows, and the frame
            // of a long list.
            "sort_button",
            "fast_list",
            "pressed",
            "redraw_after",
            "row_height",
            // Drawn by tweak_card_view, which the catalog shows.
            "switch_over",
            "at_base_size",
            "card_tint",
            "glow_shadow",
            "hover_tint",
            "tint",
            "with_rem",
            // A floating_panel at the mouse.
            "context_menu",
            "fitting_grid",
            "fitting_columns",
            "page_with_head",
            "page_with_sticky",
            "tracker",
        ];
        let catalog = include_str!("catalog.rs");
        let mut missing = Vec::new();
        for source in [include_str!("../widgets.rs"), include_str!("../switch.rs")] {
            for line in source.lines() {
                let Some(rest) = line
                    .strip_prefix("pub fn ")
                    .or_else(|| line.strip_prefix("pub(crate) fn "))
                else {
                    continue;
                };
                let name = rest.split(['(', '<']).next().unwrap_or_default();
                if !NOT_COMPONENTS.contains(&name) && !catalog.contains(&format!("{name}(")) {
                    missing.push(name.to_string());
                }
            }
        }
        assert!(missing.is_empty(), "Not in the design catalog: {missing:?}");
    }

    /// Every `IconName::X` written in the app's source files (except this one).
    fn icons_in(dir: &Path, found: &mut BTreeSet<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                icons_in(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs")
                && path.file_name().is_some_and(|name| name != "catalog.rs")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                for (at, _) in text.match_indices("IconName::") {
                    let name: String = text[at + "IconName::".len()..]
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric())
                        .collect();
                    if !name.is_empty() {
                        found.insert(name);
                    }
                }
            }
        }
    }

    #[test]
    fn the_catalog_shows_every_icon_the_app_uses() {
        let mut used = BTreeSet::new();
        icons_in(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
            &mut used,
        );
        let shown: BTreeSet<String> = ICONS.iter().map(|icon| format!("{icon:?}")).collect();
        let missing: Vec<_> = used.difference(&shown).collect();
        let unused: Vec<_> = shown.difference(&used).collect();
        assert!(
            missing.is_empty() && unused.is_empty(),
            "catalog icons out of date: missing {missing:?}, no longer used {unused:?}"
        );
    }
}
