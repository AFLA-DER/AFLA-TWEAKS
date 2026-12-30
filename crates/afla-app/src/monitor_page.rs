//! Live monitor: a card with a graph for each part of the PC, and a complete
//! table with the lowest, average and highest values, measured for as long as
//! the user wants. The readings come from `monitor.rs`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use afla_core::app_measure::LONGEST;
use afla_core::memory::Slot;
use afla_core::monitor::{
    GRAPH_SECONDS, LENGTHS, MAX_MINUTES, Measurement, MonitorView, Part, Parts, Quantity, Sensor,
    Stat,
};
use afla_core::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::disk_wear;
use crate::i18n::Tr;
use crate::i18n::app_measure as while_text;
use crate::i18n::monitor as text;
use crate::monitor::Monitor;
use crate::pages::Page;
use crate::party::live::{self, What};
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::*;
use crate::zoom_bar::{self, Zoom};

const CARD_MIN_WIDTH: f32 = 400.;
const GRAPH_HEIGHT: f32 = 84.;
/// From here the page suggests the 99% cap.
const HOT: f64 = 90.;
const VALUE_COLUMN: f32 = 105.;
/// A row of the complete table.
const ROW: f32 = 33.;
/// How far (px) from the window a row is drawn already.
const ROWS_NEAR: f32 = 300.;

/// Where each part's rows were in the last frame: their top and height, and
/// the window's height. A PC with many cores has more rows than fit, and
/// drawing them all is too slow for a 144 Hz screen.
pub type RowPlaces = Rc<RefCell<HashMap<Part, [f32; 3]>>>;

/// Which of `rows` are near the window.
fn rows_near([top, height, window]: [f32; 3], rows: usize) -> Range<usize> {
    let row = (height / rows.max(1) as f32).max(1.);
    let at = |y: f32| ((y - top) / row).clamp(0., rows as f32);
    at(-ROWS_NEAR).floor() as usize..at(window + ROWS_NEAR).ceil() as usize
}

/// A length that isn't among those offered, in minutes.
fn length_zoom(at: usize) -> Zoom {
    Zoom {
        key: "monitor-length",
        min: 1,
        max: MAX_MINUTES,
        step: 1,
        unit: text::MINUTES[at],
        label: text::LENGTH[at],
        get: |_, cx| (settings_store::settings(cx).monitor.seconds / 60).max(1) as u16,
        set: |_, minutes, _, cx| {
            settings_store::save_view(cx, |s| s.monitor.seconds = u32::from(minutes) * 60)
        },
    }
}

pub fn length_field(
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> (Entity<InputState>, Subscription) {
    let field = cx.new(|cx| zoom_bar::new_field(window, cx, 15));
    let subscription = cx.subscribe_in(
        &field,
        window,
        |this: &mut AflaApp, field, event, window, cx| {
            if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                let zoom = length_zoom(crate::i18n::at(cx));
                zoom_bar::apply_typed(this, zoom, field, window, cx);
            }
        },
    );
    (field, subscription)
}

/// "30 s", "5 min", "1 h 30 min".
pub fn span(seconds: u32) -> String {
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    let words: Vec<String> = [(hours, "h"), (minutes, "min"), (rest, "s")]
        .into_iter()
        .filter(|(count, _)| *count > 0)
        .map(|(count, unit)| format!("{count} {unit}"))
        .collect();
    words.join(" ")
}

/// "0:42", "5:00", "1:30:00".
pub fn clock(seconds: f64) -> String {
    let seconds = seconds.max(0.) as u64;
    let (hours, minutes, rest) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{rest:02}")
    } else {
        format!("{minutes}:{rest:02}")
    }
}

fn sensor_name(quantity: Quantity, at: usize) -> String {
    let name = text::quantity(quantity)[at];
    quantity
        .core()
        .map_or(name.to_string(), |core| format!("{name} {core}"))
}

/// The part's model; the processor's after its cores and threads, which a long
/// name would push out of the card.
fn model(part: Part, parts: &Parts, at: usize) -> String {
    let name = parts.names.get(&part).cloned().unwrap_or_default();
    let count = parts
        .processor
        .filter(|_| part == Part::Cpu)
        .map(|(cores, threads)| {
            text::PROCESSOR[at]
                .replace("{cores}", &cores.to_string())
                .replace("{threads}", &threads.to_string())
        });
    let words: Vec<String> = [count, Some(name)]
        .into_iter()
        .flatten()
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" · ")
}

fn part_name(part: Part, parts: &Parts, at: usize) -> String {
    let kind = text::part(part)[at];
    match model(part, parts, at) {
        model if model.is_empty() => kind.to_string(),
        model => format!("{kind} · {model}"),
    }
}

/// The results as plain text, one sensor per line.
fn as_text(
    measured: &Measurement,
    parts: &Parts,
    app: Option<&str>,
    view: MonitorView,
    at: usize,
) -> String {
    let mut out = format!("AFLA TWEAKS · {}", clock(measured.elapsed()));
    if let Some(app) = app {
        out.push_str(&format!(" · {app}"));
    }
    out.push('\n');
    let mut last = None;
    for ((part, quantity), stat) in &measured.stats {
        if quantity.per_thread() && !view.cores {
            continue;
        }
        if last != Some(*part) {
            out.push_str(&format!("\n{}\n", part_name(*part, parts, at)));
            last = Some(*part);
        }
        out.push_str(&sensor_name(*quantity, at));
        if quantity.fixed() {
            out.push_str(&format!("\t{}\n", quantity.text(stat.now, view.bits)));
            continue;
        }
        for (value, column) in [stat.min, stat.average(), stat.max]
            .into_iter()
            .zip(&text::COLUMNS[2..])
        {
            out.push_str(&format!(
                "\t{} {}",
                column[at].to_lowercase(),
                quantity.text(value, view.bits)
            ));
        }
        out.push('\n');
    }
    out
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::Monitor.info(s.language, s.mode);
    let monitor = app.monitor.clone();
    // Read apart: drawing needs `cx` too.
    let (measured, parts, failed, cores) = {
        let monitor = monitor.read(cx);
        (
            monitor.measured.clone(),
            monitor.parts.clone(),
            monitor.sensors_failed,
            monitor.cores.as_ref().map(|(_, last)| last.clone()),
        )
    };
    let mut blocks = vec![
        crate::page_options::header(
            info.title,
            text::SUBTITLE[at],
            crate::page_options::PageOptions::Monitor,
            ui,
            tr,
            cx,
        )
        .into_any_element(),
    ];
    if failed {
        blocks.push(
            card(&p)
                .child(body_text(text::FAILED[at], &p))
                .into_any_element(),
        );
        return page("monitor", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll);
    }
    blocks.push(controls(app, &measured, &parts, ui, tr, s, cx).into_any_element());
    let said = notice_banner(settings_store::notice(cx), &p);
    blocks.extend(said.map(IntoElement::into_any_element));
    blocks.push(crate::app_measure::page_card(app, ui, at, cx).into_any_element());
    if measured.stats.is_empty() {
        blocks.push(
            card(&p)
                .child(status_line(IconName::Gauge, text::READING[at], &p))
                .into_any_element(),
        );
        return page("monitor", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll);
    }
    let hot = measured
        .stats
        .get(&(Part::Cpu, Quantity::Temperature))
        .is_some_and(|stat| stat.now >= HOT);
    if hot {
        blocks.push(
            card(&p)
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_4()
                        .items_center()
                        .child(icon_badge(IconName::Thermometer, p.accent, 40., &p))
                        .child(body_text(text::HOT[at], &p).flex_1().min_w(size_px(240.)))
                        .child(button(
                            "monitor-power",
                            text::OPEN_POWER[at],
                            Some(IconName::Zap),
                            ButtonKind::Secondary,
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.go_to(crate::search::Target::Page(Page::Power), cx)
                            }),
                            ui,
                            cx,
                        )),
                )
                .into_any_element(),
        );
    }
    disk_wear::follow(app, cx);
    let shown = parts_of(&measured);
    // Each drawn once: under the memory, and under the processor.
    let slots = afla_system::memory::slots();
    let profile = RefCell::new(crate::ram_chip::line(app, slots, ui, s, cx));
    let temperatures = RefCell::new(crate::core_temps::line(app, ui, s, cx));
    let more = |part| {
        match part {
            Part::Cpu => return temperatures.borrow_mut().take(),
            Part::Memory => return profile.borrow_mut().take(),
            _ => {}
        }
        let degrees = !measured.stats.contains_key(&(part, Quantity::Temperature));
        disk_wear::line(app, part, degrees, s, &p)
    };
    if s.monitor.complete {
        let places = &app.monitor_rows;
        blocks.push(table(&measured, &parts, s.monitor, ui, at, places, more).into_any_element());
    } else {
        let mut grid = fitting_grid("monitor-cards", 2, CARD_MIN_WIDTH, cx).gap_4();
        for part in shown.iter().copied() {
            let card = part_card(part, monitor.read(cx), s.monitor.bits, &p, at);
            grid = grid.child(card.children(more(part)));
        }
        blocks.push(grid.into_any_element());
    }
    blocks.extend(disk_wear::others(app, &shown, s, &p).map(IntoElement::into_any_element));
    let about = match &cores {
        Some(Ok(temps)) if temps.cores.is_empty() => match temps.table {
            Some(table) => {
                let number = format!("{table:X}");
                text::CORES_UNKNOWN[at].replace("{table}", &number)
            }
            None => text::CORES_SILENT[at].to_string(),
        },
        Some(Ok(temps)) if temps.read() < temps.cores.len() => text::CORES_PARTLY[at]
            .replace("{read}", &temps.read().to_string())
            .replace("{cores}", &temps.cores.len().to_string()),
        Some(Ok(_)) => text::ABOUT_CORES[at].to_string(),
        Some(Err(error)) => format!("{}: {error}", text::CORES_FAILED[at]),
        None => text::ABOUT[at].to_string(),
    };
    blocks.push(feature_line(about, &p).into_any_element());
    page("monitor", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

fn parts_of(measured: &Measurement) -> Vec<Part> {
    let mut parts: Vec<Part> = measured.stats.keys().map(|(part, _)| *part).collect();
    parts.dedup();
    parts
}

/// The two views, and the measurement: how long, start, stop, copy.
fn controls(
    app: &AflaApp,
    measured: &Measurement,
    parts: &Parts,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let view = segmented_with_icons(
        "monitor-view",
        vec![
            (false, text::GRAPHS[at].into(), IconName::Activity),
            (true, text::COMPLETE[at].into(), IconName::List),
        ],
        s.monitor.complete,
        ui,
        cx,
        |complete, cx| settings_store::save_view(cx, |s| s.monitor.complete = complete),
    );
    let running = measured.limit.is_some() && !measured.finished();
    let custom = !LENGTHS.contains(&s.monitor.seconds);
    let mut lengths: Vec<(Option<u32>, SharedString)> = LENGTHS
        .iter()
        .map(|seconds| (Some(*seconds), span(*seconds).into()))
        .collect();
    lengths.push((None, text::OTHER[at].into()));
    let length = segmented(
        "monitor-lengths",
        lengths,
        (!custom).then_some(s.monitor.seconds),
        ui,
        cx,
        // "Other" starts from a quarter of an hour.
        |seconds, cx| {
            settings_store::save_view(cx, |s| s.monitor.seconds = seconds.unwrap_or(15 * 60))
        },
    );
    // The app of a measurement made with one, and when it lasts as long as it.
    let with_app = app.monitor.read(cx).follow.app.clone();
    let while_open = (with_app.as_ref()).filter(|_| measured.limit == Some(LONGEST));
    let status = match measured.limit {
        Some(_) if let (true, Some(name)) = (running, while_open) => while_text::RUNNING[at]
            .replace("{time}", &clock(measured.elapsed()))
            .replace("{app}", name),
        None => text::LIVE[at].replace("{time}", &clock(measured.elapsed())),
        Some(limit) if running => text::RUNNING[at]
            .replace("{time}", &clock(measured.elapsed()))
            .replace("{limit}", &clock(limit.into())),
        Some(_) => text::DONE[at].replace("{time}", &clock(measured.elapsed())),
    };
    let set = |set: fn(&mut Monitor, Settings)| {
        cx.listener(move |this: &mut AflaApp, _: &ClickEvent, _, cx| {
            let s = settings_store::settings(cx);
            this.monitor.update(cx, |monitor, _| set(monitor, s));
            cx.notify();
        })
    };
    let (start, stop, reset) = (
        set(|monitor, s| monitor.measure(Measurement::lasting(s.monitor.seconds))),
        set(|monitor, _| monitor.stop_measuring()),
        set(|monitor, _| monitor.measure(Measurement::default())),
    );
    let main = if running {
        button(
            "monitor-stop",
            text::STOP[at],
            Some(IconName::Square),
            ButtonKind::Primary,
            stop,
            ui,
            cx,
        )
        .into_any_element()
    } else {
        h_flex()
            .flex_wrap()
            .gap_2()
            .child(button(
                "monitor-start",
                text::START[at],
                Some(IconName::Play),
                ButtonKind::Primary,
                start,
                ui,
                cx,
            ))
            .child(button(
                "monitor-reset",
                text::RESET[at],
                Some(IconName::RotateCcw),
                ButtonKind::Ghost,
                reset,
                ui,
                cx,
            ))
            .into_any_element()
    };
    let copied = as_text(measured, parts, with_app.as_deref(), s.monitor, at);
    let progress = measured
        .limit
        .filter(|_| running && while_open.is_none())
        .map(|limit| measured.elapsed() as f32 / limit as f32 * 100.);
    card(&p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .justify_between()
                .child(view)
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .items_center()
                        .child(length)
                        .when(custom, |row| {
                            row.child(zoom_bar::field(
                                length_zoom(at),
                                &app.monitor_length,
                                ui,
                                tr,
                                cx,
                            ))
                        })
                        .child(main),
                ),
        )
        .children(progress.map(|percent| usage_bar(percent, p.accent, 5., &p)))
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(body_text(status, &p).flex_1().min_w(size_px(240.)))
                .when(s.monitor.complete, |row| {
                    row.child(small_button(
                        "monitor-copy",
                        text::COPY[at],
                        Some(IconName::Copy),
                        ButtonKind::Secondary,
                        move |_, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                            settings_store::set_notice(cx, text::COPIED[at], true);
                        },
                        ui,
                        cx,
                    ))
                }),
        )
}

fn look(part: Part, p: &Palette) -> (IconName, Hsla) {
    match part {
        Part::Cpu => (IconName::Cpu, p.series.cpu),
        Part::Memory => (IconName::MemoryStick, p.series.memory),
        Part::Gpu(_) => (IconName::Gpu, p.series.gpu),
        Part::Disk(_) => (IconName::HardDrive, p.series.disk),
        Part::Network => (IconName::Network, p.series.network),
        Part::Battery => (IconName::BatteryCharging, p.green),
    }
}

/// A part of the PC: its main value, the last minute, everything else.
fn part_card(part: Part, monitor: &Monitor, bits: bool, p: &Palette, at: usize) -> Div {
    let (icon, color) = look(part, p);
    let stats = &monitor.measured.stats;
    // What the graphs draw; the first is the big number.
    let drawn: &[Quantity] = match part {
        Part::Network => &[Quantity::Download, Quantity::Upload],
        Part::Battery => &[Quantity::Charge],
        _ => &[Quantity::Usage],
    };
    let value = |sensor: Sensor| stats.get(&sensor).map(|stat| sensor.1.text(stat.now, bits));
    let lines: Vec<Vec<(f32, f32)>> = drawn
        .iter()
        .map(|quantity| monitor.recent.points((part, *quantity)))
        .collect();
    // Percentages on their whole scale, traffic on its own highest value.
    let top = if part == Part::Network {
        let highest = lines.iter().flatten().map(|(_, value)| *value);
        highest.fold(100_000., f32::max)
    } else {
        100.
    };
    let facts = stats
        .keys()
        .filter(|(of, quantity)| {
            // The network has two lines: each one's name goes next to its color.
            let named = part == Part::Network || *quantity != drawn[0];
            *of == part && named && quantity.core().is_none()
        })
        .map(|sensor| {
            let line = drawn.iter().position(|quantity| *quantity == sensor.1);
            let line = line.filter(|_| part == Part::Network);
            let mut shown = value(*sensor).unwrap_or_default();
            if sensor.1 == Quantity::Used
                && let Some(total) = monitor.parts.totals.get(&part)
            {
                shown.push_str(&format!(" / {}", afla_core::format::bytes(*total)));
            }
            v_flex()
                .min_w(size_px(110.))
                .child(
                    h_flex()
                        .gap_1p5()
                        .items_center()
                        .text_xs()
                        .text_color(p.dim)
                        .children(line.map(|line| {
                            let color = if line == 0 { color } else { p.muted };
                            div().size(size_px(8.)).rounded_full().bg(color)
                        }))
                        .child(sensor_name(sensor.1, at)),
                )
                .child(div().font_family(MONO).text_sm().child(shown))
        });
    let cores: Vec<f64> = stats
        .iter()
        .filter(|((of, quantity), _)| *of == part && matches!(quantity, Quantity::CoreUsage(_)))
        .map(|(_, stat)| stat.now)
        .collect();
    let temperatures: Vec<Div> = stats
        .iter()
        .filter(|((of, quantity), _)| {
            *of == part && matches!(quantity, Quantity::CoreTemperature(_))
        })
        .map(|((_, quantity), stat)| {
            v_flex()
                .min_w(size_px(52.))
                .child(
                    div()
                        .text_xs()
                        .text_color(p.dim)
                        .child(format!("Core {}", quantity.core().unwrap_or_default())),
                )
                .child(
                    div()
                        .font_family(MONO)
                        .text_sm()
                        .when(stat.now >= HOT, |value| value.text_color(p.danger_text))
                        .child(quantity.text(stat.now, bits)),
                )
        })
        .collect();
    let name = model(part, &monitor.parts, at);
    card(p)
        .gap_3()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(icon, color, 36., p))
                .child(match name.is_empty() {
                    // Alone, the title stands in the middle of its icon.
                    true => (div().flex_1())
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::part(part)[at]),
                    false => row_text(text::part(part)[at], name, p),
                })
                .child(
                    div()
                        .text_size(text_px(24.))
                        .line_height(text_px(30.))
                        .font_weight(FontWeight::BOLD)
                        .font_family(MONO)
                        .child(value((part, drawn[0])).unwrap_or_default()),
                ),
        )
        .child(graph(lines, top, [color, p.muted], p))
        .when(!cores.is_empty(), |card| {
            card.child(core_bars(&cores, color, p))
        })
        .child(h_flex().flex_wrap().gap_x_5().gap_y_2().children(facts))
        .when(!temperatures.is_empty(), |card| {
            card.child(
                section(text::CORES_SHOWN[at], None, p).child(
                    h_flex()
                        .flex_wrap()
                        .gap_x_4()
                        .gap_y_2()
                        .children(temperatures),
                ),
            )
        })
        .when(part == Part::Memory, |card| {
            card.child(modules(afla_system::memory::slots(), p, at))
        })
}

/// A small part under a card's values: its name, what it says and its rows.
fn section(name: &'static str, said: Option<String>, p: &Palette) -> Div {
    v_flex()
        .gap_2()
        .pt_3()
        .border_t_1()
        .border_color(p.border)
        .text_xs()
        .child(
            h_flex()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(name),
                )
                .children(said.map(|said| div().text_color(p.dim).child(said))),
        )
}

/// The memory's slots and what is in each.
fn modules(slots: &[Slot], p: &Palette, at: usize) -> Div {
    let modules = || slots.iter().filter_map(|slot| slot.module.as_ref());
    if slots.is_empty() {
        return section(text::MODULES[at], None, p)
            .child(div().text_color(p.dim).child(text::SLOTS_UNKNOWN[at]));
    }
    let said = if modules().any(|module| module.soldered) {
        text::SOLDERED[at].to_string()
    } else {
        text::SLOTS[at]
            .replace("{used}", &modules().count().to_string())
            .replace("{slots}", &slots.len().to_string())
    };
    // The two lines of a row: what matters, and the detail under it.
    let lines = |first: Div, second: String| {
        v_flex()
            .min_w_0()
            .child(first.text_sm())
            .child(div().truncate().text_color(p.dim).child(second))
    };
    let rows = slots.iter().enumerate().map(|(index, slot)| {
        // Many boards call them all alike: numbered here, with their names after.
        let number = text::SLOT[at].replace("{number}", &(index + 1).to_string());
        let names = [number.as_str(), &slot.name, &slot.bank];
        let names: Vec<&str> = names.into_iter().filter(|name| !name.is_empty()).collect();
        let (what, speed) = match &slot.module {
            None => (text::EMPTY_SLOT[at].to_string(), None),
            Some(module) => {
                let size = module
                    .bytes
                    .map(afla_core::format::bytes)
                    .unwrap_or_default();
                let words = [&size, module.kind, &module.maker, &module.model];
                let words: Vec<&str> = words.into_iter().filter(|word| !word.is_empty()).collect();
                (
                    words.join(" · "),
                    module.speed.map(|now| (now, module.rated)),
                )
            }
        };
        let empty = slot.module.is_none();
        h_flex()
            .gap_3()
            .items_start()
            .child(
                lines(
                    div()
                        .truncate()
                        .when(empty, |line| line.text_color(p.dim))
                        .child(what),
                    names.join(" · "),
                )
                .flex_1(),
            )
            .children(speed.map(|(now, rated)| {
                let unit = |speed: u32| format!("{speed} MT/s");
                let rated = rated.map(|rated| text::RATED[at].replace("{speed}", &unit(rated)));
                lines(
                    div().font_family(MONO).child(unit(now)),
                    rated.unwrap_or_default(),
                )
                .flex_shrink_0()
                .items_end()
            }))
    });
    section(text::MODULES[at], Some(said), p).children(rows)
}

/// One small bar per thread.
fn core_bars(cores: &[f64], color: Hsla, p: &Palette) -> Div {
    h_flex()
        .h(size_px(26.))
        .gap_1()
        .items_end()
        .when(p.party, |bars| {
            let busy = cores.iter().map(|usage| *usage as f32 / 100.);
            bars.relative()
                .child(live::mark(What::Cores(busy.collect())))
        })
        .children(cores.iter().map(|usage| {
            div()
                .flex_1()
                .h_full()
                .flex()
                .items_end()
                .rounded(px(3.))
                .bg(p.track)
                .overflow_hidden()
                .child(
                    div()
                        .w_full()
                        .h(relative((*usage as f32 / 100.).clamp(0.04, 1.)))
                        .bg(color),
                )
        }))
}

/// The last minute as lines, the first one filled; now is on the right.
fn graph(lines: Vec<Vec<(f32, f32)>>, top: f32, colors: [Hsla; 2], p: &Palette) -> Div {
    let grid = p.border;
    div()
        .h(size_px(GRAPH_HEIGHT))
        .w_full()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| {},
                move |area, _, window, cx| {
                    let (width, height) = (area.size.width, area.size.height);
                    for quarter in 1..4 {
                        let y = area.top() + height * (quarter as f32 / 4.);
                        window.paint_quad(fill(
                            Bounds::new(point(area.left(), y), size(width, px(1.))),
                            grid,
                        ));
                    }
                    // Two pixels of air, so a line at the top or at the
                    // bottom shows whole.
                    let place = |(ago, value): (f32, f32)| {
                        let across = 1. - ago / GRAPH_SECONDS as f32;
                        let up = (value / top).clamp(0., 1.);
                        point(
                            area.left() + width * across,
                            area.bottom() - px(2.) - (height - px(4.)) * up,
                        )
                    };
                    for (at, line) in lines.iter().enumerate() {
                        let [first, .., last] = line.as_slice() else {
                            continue;
                        };
                        if at == 0 {
                            let mut under = PathBuilder::fill();
                            under.move_to(point(place(*first).x, area.bottom()));
                            for dot in line {
                                under.line_to(place(*dot));
                            }
                            under.line_to(point(place(*last).x, area.bottom()));
                            under.close();
                            if let Ok(path) = under.build() {
                                window.paint_path(path, colors[0].opacity(0.16));
                            }
                        }
                        let mut stroke = PathBuilder::stroke(px(1.5));
                        stroke.move_to(place(*first));
                        for dot in &line[1..] {
                            stroke.line_to(place(*dot));
                        }
                        if let Ok(path) = stroke.build() {
                            window.paint_path(path, colors[at.min(1)]);
                        }
                        // A star writes the line.
                        let [tip, dot] = [place(*last), point(px(2.), px(2.))];
                        let tip = Bounds::from_corners(tip - dot, tip + dot);
                        live::note(tip, What::Tip, window, cx);
                    }
                },
            )
            .size_full(),
        )
}

/// Every sensor with its value now and its lowest, average and highest; `more`:
/// what a drive or the memory says about itself, under its own.
fn table(
    measured: &Measurement,
    parts: &Parts,
    view: MonitorView,
    ui: &Ui,
    at: usize,
    places: &RowPlaces,
    more: impl Fn(Part) -> Option<AnyElement>,
) -> Div {
    let p = ui.p;
    let cell = |text: SharedString| {
        div()
            .w(size_px(VALUE_COLUMN))
            .flex_shrink_0()
            .text_right()
            .child(text)
    };
    let mut panel = card(&p).gap_0().child(
        h_flex()
            .pb_2()
            .text_xs()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(p.dim)
            .child(div().flex_1().child(text::COLUMNS[0][at]))
            .children(text::COLUMNS[1..].iter().map(|name| cell(name[at].into()))),
    );
    for part in parts_of(measured) {
        let (icon, color) = look(part, &p);
        panel = panel.child(
            h_flex()
                .gap_3()
                .items_center()
                .pt_4()
                .pb_2()
                .child(icon_badge(icon, color, 28., &p))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(part_name(part, parts, at)),
                ),
        );
        let sensors: Vec<_> = measured
            .stats
            .iter()
            .filter(|((of, quantity), _)| *of == part && (view.cores || !quantity.per_thread()))
            .collect();
        let count = sensors.len();
        let near = match places.borrow().get(&part) {
            Some(place) => rows_near(*place, count),
            None => 0..count,
        };
        let drawn = near.clone();
        let rows = sensors[near.clone()].iter().zip(near).map(|(sensor, row)| {
            let ((_, quantity), stat) = sensor;
            let Stat { now, min, max, .. } = **stat;
            h_flex()
                .absolute()
                .top(size_px(ROW * row as f32))
                .left_0()
                .w_full()
                .h(size_px(ROW))
                .items_center()
                .border_t_1()
                .border_color(p.border)
                .text_sm()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(sensor_name(*quantity, at)),
                )
                .children([now, min, stat.average(), max].into_iter().enumerate().map(
                    |(column, value)| {
                        // What doesn't change has only its value.
                        let shown = match quantity.fixed() && column > 0 {
                            true => "—".to_string(),
                            false => quantity.text(value, view.bits),
                        };
                        cell(shown.into())
                            .font_family(MONO)
                            .when(column == 0, |cell| cell.font_weight(FontWeight::BOLD))
                            .when(column > 0, |cell| cell.text_color(p.muted))
                    },
                ))
        });
        let places = places.clone();
        let place = canvas(
            move |area, window, _| {
                let place = [
                    f32::from(area.top()),
                    f32::from(area.size.height),
                    f32::from(window.viewport_size().height),
                ];
                places.borrow_mut().insert(part, place);
                // Rows not drawn came near: at once in the next frame.
                let near = rows_near(place, count);
                if near.start + 4 < drawn.start || near.end > drawn.end + 4 {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        );
        panel = panel.child(
            div()
                .relative()
                .w_full()
                .h(size_px(ROW * count as f32))
                .child(place.absolute().top_0().left_0().size_full())
                .children(rows),
        );
        if part == Part::Memory {
            panel = panel.child(modules(afla_system::memory::slots(), &p, at));
        }
        panel = panel.children(more(part));
    }
    panel
}

#[cfg(test)]
mod tests {
    use afla_core::monitor::{Measurement, MonitorView, Part, Parts, Quantity};

    use super::{as_text, clock, rows_near};

    #[test]
    fn only_the_rows_near_the_window_are_drawn() {
        // A hundred rows of 30 px in a window 900 px high.
        assert_eq!(rows_near([100., 3_000., 900.], 100), 0..37);
        assert_eq!(rows_near([-1_500., 3_000., 900.], 100), 40..90);
        assert_eq!(rows_near([-9_000., 3_000., 900.], 100), 100..100);
        assert_eq!(rows_near([5_000., 3_000., 900.], 100), 0..0);
        assert_eq!(rows_near([0., 0., 0.], 0), 0..0);
    }

    #[test]
    fn times_read_like_a_stopwatch() {
        assert_eq!(clock(42.7), "0:42");
        assert_eq!(clock(300.), "5:00");
        assert_eq!(clock(5_400.), "1:30:00");
    }

    #[test]
    fn the_copied_results_have_a_line_for_each_sensor() {
        let mut measured = Measurement::lasting(60);
        measured.push(
            0.,
            &vec![
                ((Part::Cpu, Quantity::Usage), 20.),
                ((Part::Cpu, Quantity::CoreUsage(3)), 40.),
                ((Part::Network, Quantity::Download), 1_200_000.),
                ((Part::Battery, Quantity::Health), 91.),
            ],
        );
        let parts = Parts {
            processor: Some((8, 16)),
            ..Default::default()
        };
        let mut view = MonitorView::default();
        let short = as_text(&measured, &parts, None, view, 1);
        assert!(short.contains(
            "Processor · 8 cores, 16 threads\nUse\tlowest 20%\taverage 20%\thighest 20%"
        ));
        assert!(!short.contains("thread 3"));
        assert!(short.contains("Download\tlowest 1 MB/s"));
        assert!(short.ends_with("\nBattery\nHealth\t91%\n"));
        (view.cores, view.bits) = (true, true);
        let long = as_text(&measured, &parts, Some("Game"), view, 1);
        assert!(long.lines().next().unwrap().ends_with("· Game"));
        assert!(long.contains("Use of thread 3"));
        assert!(long.contains("Download\tlowest 9,6 Mbit/s"));
    }
}
