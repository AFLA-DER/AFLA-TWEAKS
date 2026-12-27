//! Disk test: how fast a drive reads and writes. The test runs only on the
//! user's click and says beforehand how much it writes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use afla_core::DiskReading;
use afla_core::disk_test::{
    DiskTestView, MIB, Measure, REPEATS, Report, SIZES, SPARE, Saved, blocks_per_second,
};
use afla_core::format::bytes;
use afla_core::log::LogTag;
use afla_core::settings::{ExplainLevel, Settings};
use afla_system::disk_test::{self, Step};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};
use crate::i18n::disk_test as text;
use crate::pages::Page;
use crate::settings_store;
use crate::widgets::*;

/// How often the page follows the test.
const TICK: Duration = Duration::from_millis(200);
/// A smaller change says nothing: two equal tests differ as much.
const SAME: f32 = 10.;

/// The page's state while the app runs.
#[derive(Default)]
pub struct DiskTestState {
    /// The drives were read since the page opened.
    pub asked: bool,
    drives: Vec<DiskReading>,
    saved: Saved,
    /// Stops the test when it turns true; `None`: no test is running.
    running: Option<Arc<AtomicBool>>,
    step: Option<Step>,
    /// The saved test the user compares the last one with, by its time.
    against: Option<u64>,
}

impl Drop for DiskTestState {
    fn drop(&mut self) {
        if let Some(stop) = &self.running {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

fn letter(drive: &DiskReading) -> char {
    drive.mount.chars().next().unwrap_or('C')
}

/// The drive on screen: the chosen one while it is there, or the first.
fn chosen(state: &DiskTestState, view: DiskTestView) -> Option<&DiskReading> {
    let at = |wanted| state.drives.iter().find(|drive| letter(drive) == wanted);
    view.drive
        .and_then(at)
        .or_else(|| at('C'))
        .or(state.drives.first())
}

fn drives() -> Vec<DiskReading> {
    let mut drives = afla_system::disks();
    // "C:\\": not one mounted inside a folder.
    drives.retain(|drive| drive.mount.len() == 3);
    drives
}

pub(crate) fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.disk_test.asked = true;
    if app.disk_test.running.is_none() {
        app.disk_test.saved = settings_store::disk_tests();
    }
    // Development builds only: AFLA_DEV_DISK_TEST=results or running shows
    // made-up numbers and writes nothing; start runs the real test.
    if let Some(what) = dev_env("AFLA_DEV_DISK_TEST") {
        app.disk_test.drives = drives();
        match what.as_str() {
            "start" if app.disk_test.saved.reports.is_empty() => start(app, cx),
            "start" => {}
            what => made_up(&mut app.disk_test, what),
        }
        return;
    }
    let task = cx.background_executor().spawn(async { drives() });
    cx.spawn(async move |this, cx| {
        let drives = task.await;
        let _ = this.update(cx, |this, cx| {
            this.disk_test.drives = drives;
            cx.notify();
        });
    })
    .detach();
}

/// Development builds only.
fn made_up(state: &mut DiskTestState, what: &str) {
    let Some(drive) = chosen(state, DiskTestView::default()) else {
        return;
    };
    let (drive, total) = (letter(drive), drive.total_bytes);
    let report = |when, size_mib, speeds| Report {
        when,
        drive,
        total,
        size_mib,
        repeats: 3,
        speeds,
    };
    state.saved = Saved {
        pending: None,
        reports: vec![
            report(
                1_798_270_000,
                1024,
                [4210., 1661., 2204., 1602., 404.4, 298.1, 52.02, 118.6],
            ),
            report(
                1_797_100_000,
                1024,
                [4236., 2104., 2187., 1955., 391.2, 301.7, 51.4, 96.3],
            ),
            report(
                1_795_900_000,
                256,
                [3980., 2350., 2150., 2011., 377.5, 310.2, 49.8, 121.9],
            ),
        ],
    };
    if what == "running" {
        state.running = Some(Default::default());
        state.step = Some(Step {
            at: 9,
            measure: Some(Measure::RandomRead),
            filled: 100,
        });
    }
}

fn start(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let view = settings_store::settings(cx).disk_test;
    let state = &mut app.disk_test;
    let Some(drive) = chosen(state, view) else {
        return;
    };
    if state.running.is_some() || !view.fits(drive.available_bytes) {
        return;
    }
    let (drive, total) = (letter(drive), drive.total_bytes);
    let path = disk_test::file_on(drive);
    // Known before the file is there, so that a power cut leaves nothing.
    state.saved.pending = Some(path.clone());
    settings_store::save_disk_tests(&state.saved);
    let stop = Arc::new(AtomicBool::new(false));
    let step = Arc::new(Mutex::new(None));
    let test = std::thread::spawn({
        let (stop, step) = (stop.clone(), step.clone());
        move || {
            // One left by an app that was closed badly.
            disk_test::sweep(&path);
            disk_test::run(&path, view, &stop, |now| {
                if let Ok(mut step) = step.lock() {
                    *step = Some(now);
                }
            })
        }
    });
    state.running = Some(stop);
    state.against = None;
    cx.notify();
    cx.spawn(async move |this, cx| {
        while !test.is_finished() {
            cx.background_executor().timer(TICK).await;
            let now = step.lock().ok().and_then(|step| *step);
            let _ = this.update(cx, |this, cx| {
                if this.disk_test.step != now {
                    this.disk_test.step = now;
                    cx.notify();
                }
            });
        }
        let result = test.join().unwrap_or_else(|_| Err(String::new()));
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.disk_test;
            state.running = None;
            state.step = None;
            state.saved.pending = None;
            let at = crate::i18n::at(cx);
            match result {
                Ok(Some(speeds)) => {
                    state.saved.add(Report {
                        when: settings_store::now_unix(),
                        drive,
                        total,
                        size_mib: view.size_mib,
                        repeats: view.repeats,
                        speeds,
                    });
                    let text = format!("{}: {drive}:", text::DONE[at]);
                    settings_store::set_notice_in(cx, LogTag::App, text, true);
                }
                Ok(None) => {
                    settings_store::set_notice_in(cx, LogTag::App, text::STOPPED[at], true);
                }
                Err(error) => {
                    let text = format!("{} ({drive}:): {error}", text::FAILED[at]);
                    settings_store::set_failure_in(cx, LogTag::App, text);
                }
            }
            settings_store::save_disk_tests(&this.disk_test.saved);
            open(this, cx);
        });
    })
    .detach();
}

pub fn render(app: &mut AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::DiskTest.info(s.language, s.mode);
    if !app.disk_test.asked {
        open(app, cx);
    }
    let state = &app.disk_test;
    let mut blocks = vec![
        page_header(info.title, s.explain.pick(text::SUBTITLE)[at], &p).into_any_element(),
        setup(state, ui, s, cx).into_any_element(),
    ];
    if let Some(drive) = chosen(state, s.disk_test) {
        let reports: Vec<&Report> = state.saved.of(letter(drive), drive.total_bytes).collect();
        if let Some(last) = reports.first() {
            let before = reports
                .iter()
                .find(|report| Some(report.when) == state.against && report.comparable(last))
                .copied()
                .or_else(|| state.saved.before(last));
            blocks.push(results(last, before, ui, s, cx).into_any_element());
            blocks.push(history(&reports, before, ui, at, cx).into_any_element());
        }
    }
    page("disk-test", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// The choices, what the test will write and the button.
fn setup(state: &DiskTestState, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let view = s.disk_test;
    let mut card = card(&p);
    let Some(drive) = chosen(state, view) else {
        return card;
    };
    if state.running.is_some() {
        return card.child(progress(state, view, ui, at, cx));
    }
    let row = |label: &'static str, choice: Div| {
        h_flex()
            .flex_wrap()
            .gap_x_4()
            .gap_y_2()
            .items_center()
            .child(
                div()
                    .w(size_px(130.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(label),
            )
            .child(choice)
    };
    let drives = state
        .drives
        .iter()
        .map(|drive| {
            let name = letter(drive);
            let label = format!("{name}: {}", drive.label);
            (name, label.trim().to_string().into())
        })
        .collect();
    let sizes = SIZES.map(|mib| (mib, bytes(u64::from(mib) * MIB).into()));
    let repeats = REPEATS.map(|times| (times, times.to_string().into()));
    let name = letter(drive);
    card = card
        .child(row(
            text::DRIVE[at],
            segmented("disk-test-drive", drives, name, ui, cx, |drive, cx| {
                settings_store::save_view(cx, |s| s.disk_test.drive = Some(drive));
            }),
        ))
        .child(row(
            text::SIZE[at],
            segmented(
                "disk-test-size",
                sizes.into(),
                view.size_mib,
                ui,
                cx,
                |size, cx| settings_store::save_view(cx, |s| s.disk_test.size_mib = size),
            ),
        ))
        .child(row(
            text::REPEATS[at],
            segmented(
                "disk-test-repeats",
                repeats.into(),
                view.repeats,
                ui,
                cx,
                |repeats, cx| settings_store::save_view(cx, |s| s.disk_test.repeats = repeats),
            ),
        ));
    let free = drive.available_bytes;
    if !view.fits(free) {
        let needed = bytes(view.bytes() + SPARE);
        return card.child(attention(text::NO_ROOM[at].replace("{size}", &needed), &p));
    }
    let writes = text::WRITES[at]
        .replace("{size}", &bytes(view.written()))
        .replace("{drive}", &format!("{name}:"));
    card.child(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .pt_4()
            .border_t_1()
            .border_color(p.border)
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(260.))
                    .gap_1()
                    .child(format!("{writes} ({} {})", bytes(free), text::FREE[at]))
                    // A hard disk doesn't wear by writing.
                    .when(drive.is_ssd != Some(false), |texts| {
                        texts.child(body_text(text::WEAR[at], &p))
                    }),
            )
            .child(button(
                "disk-test-start",
                text::START[at],
                Some(IconName::Play),
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| start(this, cx)),
                ui,
                cx,
            )),
    )
}

fn progress(
    state: &DiskTestState,
    view: DiskTestView,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let measure = state.step.and_then(|step| step.measure);
    let (what, done) = match state.step {
        Some(step) if step.measure.is_some() => (measure_name(measure, at), step.at as f32),
        // Writing the file is the first step.
        step => (
            text::FILLING[at],
            step.map_or(0., |step| f32::from(step.filled) / 100.),
        ),
    };
    v_flex()
        .gap_3()
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(size_px(240.))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(what))
                        .child(body_text(text::BUSY[at], &p)),
                )
                .child(button(
                    "disk-test-stop",
                    text::STOP[at],
                    Some(IconName::Square),
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, _| {
                        if let Some(stop) = &this.disk_test.running {
                            stop.store(true, Ordering::Relaxed);
                        }
                    }),
                    ui,
                    cx,
                )),
        )
        .child(usage_bar(
            done / view.steps() as f32 * 100.,
            p.accent,
            5.,
            &p,
        ))
}

fn measure_name(measure: Option<Measure>, at: usize) -> &'static str {
    let which = Measure::ALL
        .into_iter()
        .position(|one| Some(one) == measure);
    which.map_or("", |which| text::MEASURES[which].0[at])
}

fn speed(value: f32) -> String {
    if value < 100. {
        format!("{value:.1} MB/s").replace('.', ",")
    } else {
        format!("{value:.0} MB/s")
    }
}

/// The last test, a tile for every measure.
fn results(
    last: &Report,
    before: Option<&Report>,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let mut grid = fitting_grid("disk-test-results", 2, 250., cx).gap_4();
    for (which, measure) in Measure::ALL.into_iter().enumerate() {
        let (name, what) = text::MEASURES[which];
        let (icon, color) = if measure.writes() {
            (IconName::ArrowDown, p.series.network)
        } else {
            (IconName::ArrowUp, p.series.disk)
        };
        let change = before.and_then(|before| last.change(before, which));
        let blocks = (measure.random() && s.explain == ExplainLevel::Technical).then(|| {
            let count = blocks_per_second(last.speeds[which], measure);
            text::BLOCKS[at].replace("{count}", &format!("{count:.0}"))
        });
        grid = grid.child(
            card(&p)
                .gap_2()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(icon_badge(icon, color, 32., &p))
                        .child(div().flex_1().min_w_0().child(name[at]))
                        .children(change.map(|change| {
                            let tone = if change > SAME {
                                Tone::Success
                            } else if change < -SAME {
                                Tone::Accent
                            } else {
                                Tone::Neutral
                            };
                            badge(format!("{change:+.0}%"), tone, &p)
                        })),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_x_3()
                        .items_baseline()
                        .child(
                            div()
                                .text_size(text_px(24.))
                                .line_height(text_px(30.))
                                .font_weight(FontWeight::BOLD)
                                .child(speed(last.speeds[which])),
                        )
                        .children(blocks.map(|blocks| body_text(blocks, &p))),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(s.explain.pick(what)[at]),
                ),
        );
    }
    let when = |report: &Report| settings_store::format_time(report.when);
    let title = format!("{}: · {}", last.drive, when(last));
    let against = before.map(|before| text::AGAINST[at].replace("{when}", &when(before)));
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(section_title(title))
                .children(against.map(|against| body_text(against, &p)))
                .child(body_text(text::NORMAL_CHANGES[at], &p)),
        )
        .child(grid)
}

/// The saved tests of the drive, to choose the one to compare with.
fn history(
    reports: &[&Report],
    before: Option<&Report>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let last = reports[0];
    let rows = reports.iter().enumerate().map(|(row, report)| {
        let when = report.when;
        let details = format!(
            "{} × {} · {} {} · {} {}",
            bytes(u64::from(report.size_mib) * MIB),
            report.repeats,
            text::MEASURES[0].0[at],
            speed(report.speeds[0]),
            text::MEASURES[1].0[at],
            speed(report.speeds[1]),
        );
        let side = if row == 0 {
            Some(badge(text::LAST[at], Tone::Neutral, &p).into_any_element())
        } else if before.is_some_and(|before| before == *report) {
            Some(badge(text::COMPARED[at], Tone::Accent, &p).into_any_element())
        } else {
            report.comparable(last).then(|| {
                small_button(
                    format!("disk-test-against-{when}"),
                    text::COMPARE[at],
                    Some(IconName::ArrowUpDown),
                    ButtonKind::Ghost,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.disk_test.against = Some(when);
                        cx.notify();
                    }),
                    ui,
                    cx,
                )
            })
        };
        h_flex()
            .gap_4()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(settings_store::format_time(when)),
                    )
                    .child(body_text(details, &p)),
            )
            .children(side)
    });
    let rows: Vec<Div> = rows.collect();
    card(&p)
        .child(headline(
            IconName::ListClock,
            text::HISTORY[at],
            text::HISTORY_TEXT[at],
            &p,
        ))
        .children(rows)
}
