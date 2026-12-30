//! Disk test: how fast a drive reads and writes. The test runs only on the
//! user's click and says beforehand how much it writes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use afla_core::DiskReading;
use afla_core::disk_test::{
    DiskTestView, MIB, Measure, REPEATS, Report, SIZES, SPARE, Saved, Speeds, blocks_per_second,
    change,
};
use afla_core::format::bytes;
use afla_core::log::LogTag;
use afla_core::settings::{ExplainLevel, Settings};
use afla_system::disk_test::{self, Found, Step};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};
use crate::i18n::disk_test as text;
use crate::pages::Page;
use crate::settings_store;
use crate::theme::Palette;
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
    /// The saved test on screen, by its time; `None`: the last one of the drive.
    shown: Option<u64>,
    /// The one it is compared with.
    against: Option<u64>,
    /// The test whose "Delete" was clicked once; inside, `None` is all.
    deleting: Option<Option<u64>>,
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
    app.disk_test.deleting = None;
    if app.disk_test.running.is_none() {
        app.disk_test.saved = settings_store::disk_tests();
    }
    // Development builds only: AFLA_DEV_DISK_TEST=results, compare, running or
    // running-compare shows made-up numbers and writes nothing; start runs the
    // real test.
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
    let report = |when, size_mib, speeds: Speeds, pause: f32| Report {
        when,
        drive,
        total,
        size_mib,
        repeats: 3,
        speeds,
        slowest: Some(std::array::from_fn(|at| match at {
            1 => pause,
            _ => speeds[at] * 0.9,
        })),
    };
    state.saved = Saved {
        pending: None,
        reports: vec![
            report(
                1_798_270_000,
                1024,
                [4210., 1661., 2204., 1602., 404.4, 298.1, 52.02, 118.6],
                115.,
            ),
            report(
                1_797_100_000,
                1024,
                [4236., 2104., 2187., 1955., 391.2, 301.7, 51.4, 96.3],
                2010.,
            ),
            report(
                1_795_900_000,
                256,
                [3980., 2350., 2150., 2011., 377.5, 310.2, 49.8, 121.9],
                2200.,
            ),
        ],
    };
    if what.contains("compare") {
        state.against = Some(1_795_900_000);
    }
    if what.contains("running") {
        state.running = Some(Default::default());
        state.step = Some(Step {
            at: 16,
            measure: Some(Measure::SingleWrite),
            filled: 100,
            now: (!what.contains("rests")).then_some(112.6),
            speeds: [4190., 1602., 2196., 1540., 388.1, 288.4, 51.3, 0.],
            rounds: [3, 1, 3, 1, 3, 1, 3, 0],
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
    state.shown = None;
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
                Ok(Some(Found { speeds, slowest })) => {
                    state.saved.add(Report {
                        when: settings_store::now_unix(),
                        drive,
                        total,
                        size_mib: view.size_mib,
                        repeats: view.repeats,
                        speeds,
                        slowest: Some(slowest),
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
    let drive = chosen(state, s.disk_test).map(|drive| (letter(drive), drive.total_bytes));
    let shown = state.shown.and_then(|when| state.saved.at(when));
    let shown = shown.or_else(|| {
        let (drive, total) = drive?;
        state.saved.of(drive, total).next()
    });
    let one = match state.running {
        // The test of now has the page for itself, unless one is compared.
        Some(_) => drive.map(|(drive, _)| Shown::now(drive, s.disk_test, state.step, at)),
        None => shown.map(Shown::saved),
    };
    if let Some(one) = one {
        let other = state.against.and_then(|when| state.saved.at(when));
        blocks.push(match other {
            Some(other) => compared(&one, &Shown::saved(other), ui, s, cx).into_any_element(),
            None => results(&one, ui, s, cx).into_any_element(),
        });
    }
    if !state.saved.reports.is_empty() {
        blocks.push(history(state, shown, ui, at, cx).into_any_element());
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
        Some(step) if step.measure.is_some() => {
            let done = (Measure::ALL.iter())
                .position(|one| Some(*one) == measure)
                .map_or(0, |which| step.rounds[which]);
            let name = measure_name(measure, at);
            // The rounds added at the end are over the ones asked for.
            let name = if view.repeats > 1 && done < view.repeats {
                format!("{name} · {}", round(done + 1, view.repeats, at))
            } else {
                name.into()
            };
            (name, step.at as f32)
        }
        // Writing the file is the first step.
        step => (
            text::FILLING[at].into(),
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

/// "Round 2 of 3".
fn round(round: u8, of: u8, at: usize) -> String {
    (text::ROUND[at].replace("{n}", &round.to_string())).replace("{of}", &of.to_string())
}

fn measure_name(measure: Option<Measure>, at: usize) -> &'static str {
    let which = Measure::ALL
        .into_iter()
        .position(|one| Some(one) == measure);
    which.map_or("", |which| text::MEASURES[which].0[at])
}

fn speed(value: f32) -> String {
    if value < 100. {
        format!("{} MB/s", afla_core::format::decimal(value.into(), 1))
    } else {
        format!("{value:.0} MB/s")
    }
}

/// A test as it is drawn: a saved one, or the one that is running.
struct Shown<'a> {
    when: SharedString,
    /// The drive, the file and the rounds.
    about: String,
    speeds: Speeds,
    /// The measure being taken and its speed of the moment, once there is one.
    now: Option<(usize, Option<f32>)>,
    /// The rounds finished of every measure, and how many there will be.
    rounds: Option<([u8; 8], u8)>,
    report: Option<&'a Report>,
}

fn about(drive: char, size_mib: u32, repeats: u8) -> String {
    let size = bytes(u64::from(size_mib) * MIB);
    format!("{drive}: · {size} × {repeats}")
}

impl<'a> Shown<'a> {
    fn saved(report: &'a Report) -> Self {
        Self {
            when: settings_store::format_time(report.when).into(),
            about: about(report.drive, report.size_mib, report.repeats),
            speeds: report.speeds,
            now: None,
            rounds: None,
            report: Some(report),
        }
    }

    fn now(drive: char, view: DiskTestView, step: Option<Step>, at: usize) -> Self {
        let measuring = step.and_then(|step| {
            let which = Measure::ALL
                .iter()
                .position(|one| Some(*one) == step.measure)?;
            Some((which, step.now))
        });
        Self {
            when: text::THIS[at].into(),
            about: about(drive, view.size_mib, view.repeats),
            speeds: step.map(|step| step.speeds).unwrap_or_default(),
            now: measuring,
            rounds: step.map(|step| (step.rounds, view.repeats)),
            report: None,
        }
    }

    /// The speed to show: the one of the moment while it is measured.
    fn speed(&self, which: usize) -> Option<f32> {
        match self.now {
            Some((now, Some(speed))) if now == which => Some(speed),
            _ => Some(self.speeds[which]).filter(|speed| *speed > 0.),
        }
    }

    /// The rounds a measure still has to finish: its number can change.
    fn unfinished(&self, which: usize, at: usize) -> Option<String> {
        let (rounds, of) = self.rounds?;
        let done = rounds[which];
        (done > 0 && done < of && !self.measures(which)).then(|| round(done, of, at))
    }

    fn measures(&self, which: usize) -> bool {
        self.now.is_some_and(|(now, _)| now == which)
    }

    /// Its number is the one of the moment, not the best so far.
    fn moves(&self, which: usize) -> bool {
        matches!(self.now, Some((now, Some(_))) if now == which)
    }

    /// "Now", or that the drive is having a rest before it.
    fn state(&self, which: usize, at: usize, p: &Palette) -> Option<Div> {
        self.measures(which).then(|| match self.moves(which) {
            true => badge(text::NOW[at], Tone::Accent, p),
            false => badge(text::RESTS[at], Tone::Neutral, p),
        })
    }

    fn number(&self, which: usize, size: f32, p: &Palette) -> Div {
        let speed = self.speed(which);
        div()
            .text_size(text_px(size))
            .line_height(text_px(size * 1.25))
            .font_weight(FontWeight::BOLD)
            .text_color(if self.moves(which) {
                p.accent_text
            } else if speed.is_some() {
                p.text
            } else {
                p.dim
            })
            .child(speed.map_or("–".into(), self::speed))
    }
}

/// Reading or writing, by its arrow.
fn arrow(measure: Measure, p: &Palette) -> Div {
    let (icon, color) = if measure.writes() {
        (IconName::ArrowDown, p.series.network)
    } else {
        (IconName::ArrowUp, p.series.disk)
    };
    icon_badge(icon, color, 32., p)
}

/// One test, a tile for every measure.
fn results(one: &Shown, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let mut grid = fitting_grid("disk-test-results", 2, 250., cx).gap_4();
    for (which, measure) in Measure::shown() {
        let (name, what) = text::MEASURES[which];
        let blocks = one
            .speed(which)
            .filter(|_| measure.random() && s.explain == ExplainLevel::Technical)
            .map(|speed| {
                let count = blocks_per_second(speed, measure);
                text::BLOCKS[at].replace("{count}", &format!("{count:.0}"))
            });
        let pause = one.report.and_then(|report| report.pause(which));
        grid = grid.child(
            card(&p)
                .gap_2()
                .when(one.measures(which), |tile| tile.border_color(p.accent))
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(arrow(measure, &p))
                        .child(div().flex_1().min_w_0().child(name[at]))
                        .children(one.state(which, at, &p))
                        .children(
                            (one.unfinished(which, at))
                                .map(|round| badge(round, Tone::Neutral, &p)),
                        ),
                )
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_x_3()
                        .items_baseline()
                        .child(one.number(which, 24., &p))
                        .children(blocks.map(|blocks| body_text(blocks, &p))),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(s.explain.pick(what)[at]),
                )
                .children(pause.map(|slowest| {
                    let words = text::PAUSE[usize::from(measure.writes())][at]
                        .replace("{speed}", &speed(slowest));
                    div().text_xs().child(words)
                })),
        );
    }
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(section_title(format!("{} · {}", one.when, one.about)))
                .child(body_text(text::NORMAL_CHANGES[at], &p)),
        )
        .child(grid)
}

/// Two tests side by side: the measures one under the other, or across.
fn compared(one: &Shown, other: &Shown, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let colors = [p.accent, p.series.disk];
    let ways = segmented_with_icons(
        "disk-test-way",
        vec![
            (false, text::DOWN[at].into(), IconName::Rows3),
            (true, text::ACROSS[at].into(), IconName::Columns3),
        ],
        s.disk_test.across,
        ui,
        cx,
        |across, cx| settings_store::save_view(cx, |s| s.disk_test.across = across),
    );
    let close = icon_button(
        "disk-test-compare-close",
        IconName::X,
        text::COMPARE_CLOSE[at],
        34.,
        p.surface,
        Some(Box::new(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.disk_test.against = None;
            cx.notify();
        }))),
        ui,
        cx,
    );
    let head = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(section_title(text::COMPARISON[at]).flex_1())
        .child(ways)
        .child(close);
    // Which test each color is.
    let name = |test: &Shown, color: Hsla| {
        h_flex()
            .gap_2()
            .items_center()
            .child(div().size(size_px(10.)).rounded_full().bg(color))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(test.when.clone()),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(p.muted)
                    .child(test.about.clone()),
            )
    };
    let names = h_flex()
        .flex_wrap()
        .gap_x_6()
        .gap_y_2()
        .child(name(one, colors[0]))
        .child(name(other, colors[1]));
    let file = |test: &Shown| {
        test.about
            .split('·')
            .nth(1)
            .map(|it| it.split('×').next().map(str::to_string))
    };
    let unlike = (file(one) != file(other)).then(|| attention(text::OTHER_FILE[at], &p));

    // A value, its bar against the bigger of the two and its color.
    let value = |test: &Shown, which: usize, color: Hsla, size: f32| {
        let most = [one, other]
            .map(|test| test.speed(which).unwrap_or(0.))
            .into_iter()
            .fold(1., f32::max);
        v_flex()
            .flex_1()
            .min_w_0()
            .gap_1()
            .child(test.number(which, size, &p))
            .child(usage_bar(
                test.speed(which).unwrap_or(0.) / most * 100.,
                color,
                5.,
                &p,
            ))
    };
    // What the first test gives more or less than the other one.
    let difference = |which: usize| {
        if let Some(state) = one.state(which, at, &p) {
            return Some(state);
        }
        let (now, before) = one.speed(which).zip(other.speed(which))?;
        let change = change(now, before)?;
        let tone = if change > SAME {
            Tone::Success
        } else if change < -SAME {
            Tone::Accent
        } else {
            Tone::Neutral
        };
        Some(badge(format!("{change:+.0}%"), tone, &p))
    };
    let panel = card(&p).gap_5().child(head).child(names).children(unlike);
    if s.disk_test.across {
        // The reads in the first row, the writes under them.
        let order = Measure::READS.into_iter().chain(Measure::WRITES);
        let mut grid = fitting_grid("disk-test-across", 4, 190., cx).gap_4();
        for which in order {
            grid = grid.child(
                v_flex()
                    .p_4()
                    .gap_3()
                    .rounded(px(R_TILE))
                    .bg(p.background)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        h_flex()
                            .gap_2()
                            .items_start()
                            .justify_between()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h(size_px(42.))
                                    .text_sm()
                                    .child(text::MEASURES[which].0[at]),
                            )
                            .children(difference(which)),
                    )
                    .child(value(one, which, colors[0], 18.))
                    .child(value(other, which, colors[1], 18.)),
            );
        }
        return panel.child(grid);
    }
    let rows = Measure::shown().map(|(which, measure)| {
        h_flex()
            .py_3()
            .gap_5()
            .items_center()
            .border_t_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .w(relative(0.32))
                    .flex_shrink_0()
                    .gap_3()
                    .items_center()
                    .child(arrow(measure, &p))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .child(text::MEASURES[which].0[at]),
                    ),
            )
            .child(value(one, which, colors[0], 18.))
            .child(value(other, which, colors[1], 18.))
            .child(
                h_flex()
                    .w(size_px(76.))
                    .flex_shrink_0()
                    .justify_end()
                    .children(difference(which)),
            )
    });
    let rows: Vec<Div> = rows.collect();
    panel.child(v_flex().children(rows))
}

/// The saved tests: each can be opened, or put beside the one on screen.
fn history(
    state: &DiskTestState,
    shown: Option<&Report>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let running = state.running.is_some();
    let rows = state.saved.reports.iter().map(|report| {
        let when = report.when;
        let open = !running && shown.is_some_and(|shown| shown.when == when);
        let beside = state.against == Some(when);
        let details = format!(
            "{} · {} {} · {} {}",
            about(report.drive, report.size_mib, report.repeats),
            text::MEASURES[0].0[at],
            speed(report.speeds[0]),
            text::MEASURES[1].0[at],
            speed(report.speeds[1]),
        );
        let compare = (!open && !beside).then(|| {
            small_button(
                format!("disk-test-against-{when}"),
                text::COMPARE[at],
                Some(IconName::ArrowLeftRight),
                ButtonKind::Ghost,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.disk_test.against = Some(when);
                    // The comparison is at the top of the page.
                    this.page_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }),
                ui,
                cx,
            )
        });
        let show = (!open && !running).then(|| {
            small_button(
                format!("disk-test-open-{when}"),
                text::OPEN[at],
                Some(IconName::Eye),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let state = &mut this.disk_test;
                    state.shown = Some(when);
                    state.against = state.against.filter(|other| *other != when);
                    this.page_scroll.set_offset(point(px(0.), px(0.)));
                    cx.notify();
                }),
                ui,
                cx,
            )
        });
        let delete = (!running).then(|| delete_button(state, Some(when), ui, at, cx));
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(260.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(settings_store::format_time(when)),
                    )
                    .child(body_text(details, &p)),
            )
            .children(open.then(|| badge(text::SHOWN[at], Tone::Neutral, &p)))
            .children(beside.then(|| badge(text::COMPARED[at], Tone::Accent, &p)))
            .children(compare)
            .children(show)
            .children(delete)
    });
    let rows: Vec<Div> = rows.collect();
    // With only one, its own button is enough.
    let all = (!running && rows.len() > 1).then(|| delete_button(state, None, ui, at, cx));
    card(&p)
        .child(
            headline(
                IconName::ListClock,
                text::HISTORY[at],
                text::HISTORY_TEXT[at],
                &p,
            )
            .children(all),
        )
        .children(rows)
}

/// Deletes a saved test, or all of them (`None`), at the second click.
fn delete_button(
    state: &DiskTestState,
    when: Option<u64>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> impl IntoElement + use<> {
    let armed = state.deleting == Some(when);
    let (label, kind) = match (armed, when) {
        (true, _) => (text::DELETE_SURE, ButtonKind::Danger),
        (false, Some(_)) => (text::DELETE, ButtonKind::Ghost),
        (false, None) => (text::DELETE_ALL, ButtonKind::Ghost),
    };
    small_button(
        format!("disk-test-delete-{}", when.unwrap_or(0)),
        label[at],
        Some(IconName::Trash),
        kind,
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            let state = &mut this.disk_test;
            cx.notify();
            if state.deleting != Some(when) {
                state.deleting = Some(when);
                return;
            }
            state.deleting = None;
            let gone = |one: u64| when.is_none_or(|when| when == one);
            state.saved.reports.retain(|report| !gone(report.when));
            state.shown = state.shown.filter(|shown| !gone(*shown));
            state.against = state.against.filter(|other| !gone(*other));
            if dev_env("AFLA_DEV_DISK_TEST").is_none() {
                settings_store::save_disk_tests(&state.saved);
            }
        }),
        ui,
        cx,
    )
}
