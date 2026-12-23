//! The parts of Settings added in 0.4.0: the app's color, notifications,
//! monitoring, data; and the questions they ask.

use afla_core::look::Rgb;
use afla_core::settings::{
    Accent, LOG_DAYS, NotifyOptions, REFRESH_INTERVALS_MS, Settings, StartPage, TemperatureUnit,
    UiMode, ViewLayout,
};
use afla_system::core_temps::Missing;
use gpui_kit::assets::IconName;
use gpui_kit::component::color_picker::ColorPickerState;
use gpui_kit::component::input::Input;
use gpui_kit::component::slider::Slider;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::{Tr, monitor, settings as text};
use crate::settings_page::{refresh_label, row, section};
use crate::settings_store::{self, notice, settings};
use crate::switch::switch;
use crate::theme::{GRAPHICS, from_rgb, to_rgb};
use crate::widgets::{
    ButtonKind, R_CONTROL, R_INNER, Ui, at_base_size, body_text, button, notice_banner, segmented,
    size_px,
};

/// What Settings asks before doing it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    /// The window's X, with a job running.
    Close,
    DeleteData,
    /// PawnIO, or only its modules (`core_temps`).
    CoreTemps(Missing),
}

/// Settings' own state while the app runs.
pub struct SettingsState {
    pub picker: Entity<ColorPickerState>,
    /// The picker is open, also before a color of its own is in use.
    picking: bool,
    ask: Option<Ask>,
    /// The list of parts on the left.
    pub nav: ScrollHandle,
    /// Windows' task for the cleanup, written once the clicks stop.
    pub cleanup_sync: Option<Task<()>>,
    /// The temperatures of the cores are being turned on.
    pub core_work: Option<crate::core_temps::Work>,
}

impl SettingsState {
    pub fn new(window: &mut Window, cx: &mut Context<AflaApp>) -> Self {
        let s = settings(cx);
        let color = match s.accent {
            Accent::Custom(color) => from_rgb(color),
            // Neither of the two ready ones: a starting point to move from.
            _ => rgb(0x3D8BFF).into(),
        };
        // Development builds only: AFLA_DEV_PICKER=<RRGGBB> opens the color
        // picker on that color, AFLA_DEV_SETTINGS_ASK=close|delete|pawnio a question.
        let shown = crate::app::dev_env("AFLA_DEV_PICKER").and_then(|hex| Rgb::from_hex(&hex));
        let color = shown.map_or(color, from_rgb);
        Self {
            picker: cx.new(|cx| ColorPickerState::new(window, cx).default_value(color)),
            picking: shown.is_some(),
            ask: match crate::app::dev_env("AFLA_DEV_SETTINGS_ASK").as_deref() {
                Some("close") => Some(Ask::Close),
                Some("delete") => Some(Ask::DeleteData),
                Some("pawnio") => Some(Ask::CoreTemps(Missing::PawnIo)),
                _ => None,
            },
            nav: ScrollHandle::new(),
            cleanup_sync: None,
            core_work: None,
        }
    }

    pub fn ask_core_temps(&mut self, missing: Missing) {
        self.ask = Some(Ask::CoreTemps(missing));
    }

    /// False when nothing was open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some()
    }
}

/// Whether the window may close now; otherwise it asks, with the job still
/// running (Settings › Startup).
pub fn may_close(app: &mut AflaApp, cx: &mut Context<AflaApp>) -> bool {
    let busy = crate::downloads::active_count(cx) > 0
        || app.cleanup.cleaning()
        || app.repairs.busy()
        || app.drivers.busy()
        || app.settings_state.core_work.is_some();
    if !busy || !settings(cx).confirm_close {
        return true;
    }
    app.settings_state.ask = Some(Ask::Close);
    cx.notify();
    false
}

/// The question open now, over any page.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let at = s.language as usize;
    let ask = app.settings_state.ask?;
    let (icon, title, body, yes) = match ask {
        Ask::Close => (
            IconName::Hourglass,
            text::CLOSE_TITLE,
            text::CLOSE_TEXT,
            text::CLOSE_YES,
        ),
        Ask::DeleteData => (
            IconName::Trash,
            text::DELETE,
            text::DELETE_ASK,
            text::DELETE_YES,
        ),
        Ask::CoreTemps(missing) => {
            let only_modules = usize::from(missing != Missing::PawnIo);
            (
                IconName::Thermometer,
                monitor::CORE_ASK[only_modules],
                monitor::CORE_ASK_TEXT[only_modules],
                monitor::CORE_YES[only_modules],
            )
        }
    };
    let kind = match ask {
        Ask::CoreTemps(_) => ButtonKind::Primary,
        _ => ButtonKind::Danger,
    };
    Some(crate::app::ask(
        crate::app::Question {
            id: "settings-ask",
            icon,
            title: title[at].into(),
            yes: yes[at].into(),
            kind,
        },
        body_text(body[at], &ui.p),
        |app| app.settings_state.ask = None,
        move |app, cx| {
            app.settings_state.ask = None;
            match ask {
                Ask::Close => app.close_window(cx),
                Ask::DeleteData => delete_data(at, cx),
                Ask::CoreTemps(_) => crate::core_temps::start(app, cx),
            }
            cx.notify();
        },
        ui,
        tr,
        cx,
    ))
}

fn delete_data(at: usize, cx: &mut Context<AflaApp>) {
    let kept = settings_store::delete_data();
    if !kept.is_empty() {
        let text = text::DELETE_FAILED[at].replace("{files}", &kept.join(", "));
        settings_store::set_notice(cx, text, false);
        return;
    }
    // The window closes without saving anything again.
    cx.set_global(crate::tray_requests::Closing(true));
    crate::resident_link::exit_everything();
    cx.quit();
}

/// The app's color: the two ready ones, or any other that shows well.
pub fn accent(app: &AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let custom = matches!(s.accent, Accent::Custom(_));
    let picking = custom || app.settings_state.picking;
    let chosen = match s.accent {
        _ if picking => 2,
        Accent::Green => 1,
        _ => 0,
    };
    let this = cx.entity().downgrade();
    let choices = segmented(
        "accent",
        text::ACCENTS
            .iter()
            .enumerate()
            .map(|(index, name)| (index, name[at].into()))
            .collect(),
        chosen,
        ui,
        cx,
        move |choice, cx| {
            let _ = this.update(cx, |app, cx| {
                app.settings_state.picking = choice == 2;
                cx.notify();
            });
            match choice {
                0 => settings_store::update(cx, |s| s.accent = Accent::Red),
                1 => settings_store::update(cx, |s| s.accent = Accent::Green),
                _ => {}
            }
        },
    );
    v_flex()
        .gap_4()
        .child(row(text::ACCENT[at], text::ACCENT_TEXT[at], choices, &p))
        .when(picking, |part| part.child(picker(app, ui, s, cx)))
}

/// Hue, strength and lightness, the color's code, and whether it shows well
/// enough: a color that doesn't can't be used.
pub fn picker(app: &AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let state = app.settings_state.picker.read(cx);
    let color = state.displayed_color().unwrap_or(p.accent);
    let sliders = state.sliders();
    let sliders = [
        sliders.hue().clone(),
        sliders.saturation().clone(),
        sliders.lightness().clone(),
    ];
    let code = state.hex_input().clone();
    let ratio = p.accent_contrast(color);
    let fits = ratio >= GRAPHICS;
    let nearest = p.nearest_readable(color);
    let number = |value: f32| {
        // Rounded down: 2.96 must not read as the 3 it fails to reach.
        let text = format!("{:.1}", (value * 10.).floor() / 10.);
        if at == 0 {
            text.replace('.', ",")
        } else {
            text
        }
    };
    let verdict = if fits {
        text::PICK_GOOD
    } else {
        text::PICK_BAD
    }[at]
        .replace("{ratio}", &number(ratio))
        .replace("{least}", &format!("{GRAPHICS:.0}"));
    let bars = v_flex()
        .gap_3()
        .children(
            sliders
                .into_iter()
                .zip(text::PICK_PARTS)
                .map(|(slider, name)| {
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(
                            div()
                                .w(size_px(84.))
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(p.muted)
                                .child(name[at]),
                        )
                        .child(div().w(size_px(240.)).child(at_base_size(
                            Slider::new(&slider).accessibility_label(name[at]),
                        )))
                }),
        );
    let field = h_flex()
        .gap_3()
        .items_center()
        .child(
            div()
                .w(size_px(84.))
                .flex_shrink_0()
                .text_xs()
                .text_color(p.muted)
                .child(text::PICK_CODE[at]),
        )
        .child(
            h_flex()
                .h(size_px(34.))
                .w(size_px(130.))
                .px_2()
                .items_center()
                .rounded(px(R_CONTROL))
                .bg(p.background)
                .border_1()
                .border_color(p.border_strong)
                .child(Input::new(&code).appearance(false)),
        );
    let sample = |color: Hsla, size: f32| {
        div()
            .flex_shrink_0()
            .size(size_px(size))
            .rounded(px(R_INNER))
            .border_1()
            .border_color(p.border_strong)
            .bg(color)
    };
    let used = s.accent == Accent::Custom(to_rgb(color));
    let action = if fits {
        (!used).then(|| {
            button(
                "accent-use",
                text::PICK_USE[at],
                Some(IconName::Check),
                ButtonKind::Primary,
                move |_, _, cx| {
                    settings_store::update(cx, |s| s.accent = Accent::Custom(to_rgb(color)))
                },
                ui,
                cx,
            )
        })
    } else {
        let state = app.settings_state.picker.clone();
        Some(button(
            "accent-nearest",
            text::PICK_NEAREST[at],
            Some(IconName::Palette),
            ButtonKind::Secondary,
            move |_, window, cx| {
                state.update(cx, |state, cx| state.set_value(nearest, window, cx));
                settings_store::update(cx, |s| s.accent = Accent::Custom(to_rgb(nearest)));
            },
            ui,
            cx,
        ))
    };
    v_flex()
        .gap_4()
        .p_4()
        .rounded(px(R_INNER))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .child(
            h_flex()
                .flex_wrap()
                .gap_5()
                .items_center()
                .child(sample(color, 92.))
                .child(v_flex().gap_3().child(bars).child(field)),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .id("accent-verdict")
                        .role(Role::Status)
                        .flex_1()
                        .min_w(size_px(260.))
                        .text_sm()
                        .text_color(if fits { p.green_text } else { p.danger_text })
                        .child(verdict),
                )
                .when(!fits, |line| line.child(sample(nearest, 26.)))
                .children(action),
        )
        .child(div().text_xs().text_color(p.dim).child(text::PICK_NOTE[at]))
}

pub fn density(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let at = s.language as usize;
    let control = switch(
        "compact-rows",
        s.compact_rows,
        |_, _, cx| settings_store::update(cx, |s| s.compact_rows = !s.compact_rows),
        ui,
        cx,
    );
    row(text::DENSITY[at], text::DENSITY_TEXT[at], control, &ui.p)
}

/// The page shown first, and the question before closing on a job.
pub fn opening_rows(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> [Div; 3] {
    let at = s.language as usize;
    let start = segmented(
        "start-page",
        [StartPage::Home, StartPage::Last]
            .into_iter()
            .zip(text::START_PAGES)
            .map(|(page, name)| (page, name[at].into()))
            .collect(),
        s.start_page,
        ui,
        cx,
        |page, cx| settings_store::update(cx, |s| s.start_page = page),
    );
    let confirm = switch(
        "confirm-close",
        s.confirm_close,
        |_, _, cx| settings_store::update(cx, |s| s.confirm_close = !s.confirm_close),
        ui,
        cx,
    );
    let desktop = button(
        "desktop-link",
        text::DESKTOP_BUTTON[at],
        Some(IconName::Monitor),
        ButtonKind::Secondary,
        cx.listener(move |_, _: &ClickEvent, _, cx| {
            let made = std::env::current_exe()
                .map_err(|error| error.to_string())
                .and_then(|exe| afla_system::install::add_desktop_link(&exe));
            let said = crate::desktop_link::said(&made, at);
            settings_store::set_notice(cx, said, made.is_ok());
        }),
        ui,
        cx,
    );
    [
        row(
            text::START_PAGE[at],
            text::START_PAGE_TEXT[at],
            start,
            &ui.p,
        ),
        row(
            text::CONFIRM_CLOSE[at],
            text::CONFIRM_CLOSE_TEXT[at],
            confirm,
            &ui.p,
        ),
        row(
            text::DESKTOP_LINK[at],
            text::DESKTOP_LINK_TEXT[at],
            desktop,
            &ui.p,
        ),
    ]
}

/// A switch of [`NotifyOptions`]: reads and changes the same field.
type NotifyField = fn(&mut NotifyOptions) -> &mut bool;

pub fn notifications(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let at = s.language as usize;
    let p = ui.p;
    let mut one =
        |key: &'static str, [title, about]: [crate::i18n::Both; 2], field: NotifyField| {
            let mut now = s.notify;
            let control = switch(
                key,
                *field(&mut now),
                move |_, _, cx| {
                    settings_store::update(cx, |s| {
                        let on = field(&mut s.notify);
                        *on = !*on;
                    })
                },
                ui,
                cx,
            );
            row(title[at], about[at], control, &p)
        };
    let kinds: [(&'static str, NotifyField); 5] = [
        ("notify-updates", |n| &mut n.updates),
        ("notify-programs", |n| &mut n.programs),
        ("notify-disk", |n| &mut n.disk_space),
        ("notify-backup", |n| &mut n.backup),
        ("notify-cleanup", |n| &mut n.cleanup),
    ];
    let windows = one(
        "notify-windows",
        [text::NOTIFY_WINDOWS, text::NOTIFY_WINDOWS_TEXT],
        |n| &mut n.windows,
    );
    let sound = s.notify.windows.then(|| {
        one(
            "notify-sound",
            [text::NOTIFY_SOUND, text::NOTIFY_SOUND_TEXT],
            |n| &mut n.sound,
        )
    });
    let kinds: Vec<Div> = kinds
        .into_iter()
        .zip(text::NOTIFY_ROWS)
        .map(|((key, field), texts)| one(key, texts, field))
        .collect();
    section(text::TAB_NOTIFY[at], &p)
        .child(windows)
        // A choice of the one above: set in under it.
        .children(sound.map(|sound| div().pl(size_px(24.)).child(sound)))
        .child(
            v_flex()
                .pt_4()
                .gap_0p5()
                .border_t_1()
                .border_color(p.border)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::NOTIFY_KINDS[at]),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(text::NOTIFY_KINDS_TEXT[at]),
                ),
        )
        .children(kinds)
}

pub fn monitoring(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let at = s.language as usize;
    let refresh = segmented(
        "refresh",
        REFRESH_INTERVALS_MS
            .iter()
            .map(|ms| (*ms, refresh_label(*ms).into()))
            .collect(),
        s.refresh_ms,
        ui,
        cx,
        |ms, cx| settings_store::update(cx, |s| s.refresh_ms = ms),
    );
    let unit = segmented(
        "temperature-unit",
        vec![
            (TemperatureUnit::Celsius, "°C".into()),
            (TemperatureUnit::Fahrenheit, "°F".into()),
        ],
        s.temperature,
        ui,
        cx,
        |unit, cx| settings_store::update(cx, |s| s.temperature = unit),
    );
    section(tr.monitoring, &ui.p)
        .child(row(tr.refresh, tr.refresh_desc, refresh, &ui.p))
        .child(row(text::UNIT[at], text::UNIT_TEXT[at], unit, &ui.p))
        .child(crate::core_temps::setting(app, ui, s, cx))
}

/// The settings in a file, the log's length, back to the start.
pub fn data(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let at = s.language as usize;
    let p = ui.p;
    let export = button(
        "settings-export",
        tr.export_file,
        Some(IconName::Upload),
        ButtonKind::Secondary,
        |_, _, cx| settings_store::export_to_file(cx),
        ui,
        cx,
    );
    let import = button(
        "settings-import",
        tr.import_file,
        Some(IconName::Download),
        ButtonKind::Secondary,
        |_, _, cx| settings_store::import_from_file(cx),
        ui,
        cx,
    );
    let days = segmented(
        "log-days",
        LOG_DAYS
            .into_iter()
            .map(|days| {
                let label = if days == 0 {
                    text::LOG_ALWAYS[at].to_string()
                } else {
                    text::LOG_DAYS[at].replace("{days}", &days.to_string())
                };
                (days, label.into())
            })
            .collect(),
        s.log_days,
        ui,
        cx,
        |days, cx| {
            settings_store::update(cx, |s| s.log_days = days);
            crate::logs::trim(cx);
        },
    );
    let reset = button(
        "reset",
        text::RESET_BUTTON[at],
        Some(IconName::RotateCcw),
        ButtonKind::Secondary,
        |_, _, cx| settings_store::update(cx, |s| *s = settings_store::reset_settings(s)),
        ui,
        cx,
    );
    let delete = button(
        "delete-data",
        text::DELETE_BUTTON[at],
        Some(IconName::Trash),
        ButtonKind::Danger,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.settings_state.ask = Some(Ask::DeleteData);
            cx.notify();
        }),
        ui,
        cx,
    );
    section(text::TAB_DATA[at], &p)
        .child(row(
            text::SAVE_ALL[at],
            text::SAVE_ALL_TEXT[at],
            h_flex().flex_wrap().gap_2().child(export).child(import),
            &p,
        ))
        .child(row(text::LOG_KEEP[at], text::LOG_KEEP_TEXT[at], days, &p))
        .child(row(tr.reset, text::RESET_TEXT[at], reset, &p))
        .child(row(text::DELETE[at], text::DELETE_TEXT[at], delete, &p))
        .child(notice_banner(notice(cx), &p))
}

/// How the Optimization page looks, and the file with what is on.
pub fn optimizations(ui: &Ui, tr: &'static Tr, s: Settings, cx: &mut Context<AflaApp>) -> [Div; 2] {
    let at = s.language as usize;
    let p = ui.p;
    let layout = segmented(
        "optimize-layout-setting",
        [ViewLayout::List, ViewLayout::Grid, ViewLayout::Tiles]
            .into_iter()
            .zip(text::LAYOUTS)
            .map(|(layout, name)| (layout, name[at].into()))
            .collect(),
        s.optimize_layout,
        ui,
        cx,
        |layout, cx| settings_store::update(cx, |s| s.optimize_layout = layout),
    );
    let names = switch(
        "optimize-labels-setting",
        s.optimize.labels(s.mode),
        |_, _, cx| {
            settings_store::update(cx, |s| match s.mode {
                UiMode::Base => s.optimize.labels_base = !s.optimize.labels_base,
                UiMode::Pro => s.optimize.labels_pro = !s.optimize.labels_pro,
            })
        },
        ui,
        cx,
    );
    let file = h_flex()
        .flex_wrap()
        .gap_3()
        .child(crate::optimize_page::export_button(ui, at, cx))
        .child(crate::optimize_page::import_button(ui, at, cx));
    [
        section(text::TAB_OPTIMIZE[at], &p)
            .child(row(text::LAYOUT[at], text::LAYOUT_TEXT[at], layout, &p))
            .child(row(tr.opt_labels, "", names, &p)),
        section(text::TWEAK_FILE[at], &p)
            .child(body_text(text::TWEAK_FILE_TEXT[at], &p))
            .child(file)
            .child(notice_banner(notice(cx), &p)),
    ]
}
