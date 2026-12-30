//! Who uses the Internet now: the resident counts, this shows.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use afla_core::format::bytes;
use afla_core::net_usage::{Moved, Reading, Usage, usage};
use afla_core::settings::{Settings, UiMode};
use afla_system::net_usage::programs;
use afla_system::resident::serde_json;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};
use crate::details::{self, Detail};
use crate::i18n::net_usage as text;
use crate::pages::Page;
use crate::resident_link::{self, TweakError};
use crate::settings_store::settings;
use crate::theme::Palette;
use crate::widgets::*;

const EVERY: Duration = Duration::from_secs(1);
/// How often the minimized window looks whether it is back.
const HIDDEN_EVERY: Duration = Duration::from_secs(2);
const SHOWN: usize = 15;
const COLUMN: f32 = 100.;

#[derive(Default)]
pub struct Who {
    /// The page asks the resident every [`EVERY`].
    following: bool,
    found: Option<Result<Vec<Row>, String>>,
}

#[derive(Clone)]
struct Row {
    usage: Usage,
    file: Option<PathBuf>,
}

/// Follows until the page or Pro mode is left.
fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let who = &mut app.network.who;
    // Development builds only: AFLA_DEV_WHO=1, a made-up list.
    if dev_env("AFLA_DEV_WHO").is_some() {
        who.found.get_or_insert_with(|| Ok(made_up()));
        return;
    }
    if std::mem::replace(&mut who.following, true) {
        return;
    }
    cx.spawn(async move |this, cx| {
        // The last two: a speed is over two seconds, as Windows gives the
        // numbers once a second and not always on time.
        let mut before = [Reading::default(), Reading::default()];
        // What each program calls itself, read once.
        let mut names: HashMap<PathBuf, String> = HashMap::new();
        loop {
            let job = this.update(cx, |this, cx| {
                let here = this.page == Page::Network && settings(cx).mode == UiMode::Pro;
                if !here {
                    this.network.who = Who::default();
                }
                here.then(|| {
                    let hidden = this.monitor.read(cx).hidden();
                    (!hidden).then(|| resident_link::net_usage(cx))
                })
            });
            let job = match job {
                Ok(Some(Some(job))) => job,
                Ok(Some(None)) => {
                    cx.background_executor().timer(HIDDEN_EVERY).await;
                    continue;
                }
                _ => return,
            };
            let answer = job.answer.await.unwrap_or(Err(TweakError::NoResident));
            let reading = answer.map(|answer| {
                serde_json::from_value::<Reading>(answer["found"].clone()).unwrap_or_default()
            });
            let found = match reading {
                Ok(now) => {
                    let known = std::mem::take(&mut names);
                    let [older, old] = before;
                    let task = cx
                        .background_executor()
                        .spawn(async move { rows(older, now, known) });
                    let (rows, last, known) = task.await;
                    (before, names) = ([old, last], known);
                    Some(Ok(rows))
                }
                // Another job of the administrator is running: later.
                Err(TweakError::Busy) => None,
                Err(error) => Some(Err(cx.update(|cx| resident_link::error_text(cx, error)))),
            };
            let updated = this.update(cx, |this, cx| {
                if let Some(found) = found {
                    if let Ok(rows) = &found {
                        let icons = rows
                            .iter()
                            .filter_map(|row| Some((row.file.clone()?, row.usage.name.clone())));
                        crate::app_icons::want(icons.collect::<Vec<_>>(), cx);
                    }
                    this.network.who.found = Some(found);
                }
                cx.notify();
            });
            if updated.is_err() {
                return;
            }
            cx.background_executor().timer(EVERY).await;
        }
    })
    .detach();
}

/// The busiest programs, with their files; gives back what the next turn needs.
fn rows(
    before: Reading,
    now: Reading,
    mut names: HashMap<PathBuf, String>,
) -> (Vec<Row>, Reading, HashMap<PathBuf, String>) {
    let files = programs();
    for pid in now.moved.keys() {
        if let Some(file) = files.get(pid)
            && !names.contains_key(file)
        {
            let name = match *pid {
                // Windows' own processes have no file.
                0 | 4 => "Windows".to_string(),
                _ => afla_system::exe_info::description(file).unwrap_or_else(|| {
                    let stem = file.file_stem().unwrap_or_default();
                    stem.to_string_lossy().into_owned()
                }),
            };
            names.insert(file.clone(), name);
        }
    }
    let mut found = usage(&before, &now, |pid| names.get(files.get(&pid)?).cloned());
    found.truncate(SHOWN);
    let rows = found.into_iter().map(|usage| Row {
        file: (files.get(&usage.pid))
            .filter(|file| file.is_absolute())
            .cloned(),
        usage,
    });
    (rows.collect(), now, names)
}

const MEGABIT: f64 = 1_000_000. / 8.;

/// As the network test writes it.
fn speed(bytes: f64) -> String {
    crate::network_page::megabits((bytes / MEGABIT) as f32)
}

/// This program as Windows and the list call it.
const OWN: &str = "AFLA TWEAKS";

/// While the network test runs this program's row has the test's own number:
/// it is the same data, which Windows tells a second or two later.
fn with_test(rows: &[Row], (down, up): (f32, f32)) -> Vec<Row> {
    let mut rows = rows.to_vec();
    let at = (rows.iter().position(|row| row.usage.name == OWN)).unwrap_or_else(|| {
        rows.push(Row {
            usage: Usage {
                name: OWN.into(),
                pid: std::process::id(),
                down: 0.,
                up: 0.,
                total: Moved::default(),
            },
            file: std::env::current_exe().ok(),
        });
        rows.len() - 1
    });
    let own = &mut rows[at].usage;
    own.down = f64::from(down) * MEGABIT;
    own.up = f64::from(up) * MEGABIT;
    let busy = |row: &Row| row.usage.down + row.usage.up;
    rows.sort_by(|a, b| busy(b).total_cmp(&busy(a)));
    rows
}

fn made_up() -> Vec<Row> {
    let row = |name: &str, down: f64, up: f64| Row {
        usage: Usage {
            name: name.into(),
            pid: 0,
            down,
            up,
            total: Moved {
                down: (down * 90.) as u64,
                up: (up * 90.) as u64,
            },
        },
        file: None,
    };
    vec![
        row("AFLA TWEAKS", 38_400_000., 610_000.),
        row("Steam", 9_100_000., 120_000.),
        row("Google Chrome", 1_250_000., 84_000.),
        row("Discord", 21_000., 19_500.),
        row("Windows", 0., 0.),
    ]
}

fn detail(row: &Row, at: usize) -> Detail {
    let total = row.usage.total;
    let mut facts = vec![
        (
            IconName::Download,
            text::DOWN[at],
            speed(row.usage.down).into(),
        ),
        (IconName::Upload, text::UP[at], speed(row.usage.up).into()),
        (
            IconName::Download,
            text::DOWN_TOTAL[at],
            bytes(total.down).into(),
        ),
        (IconName::Upload, text::UP_TOTAL[at], bytes(total.up).into()),
    ];
    if let Some(file) = &row.file {
        let file = file.display().to_string();
        facts.push((IconName::File, text::FILE[at], file.into()));
    }
    Detail {
        title: row.usage.name.clone().into(),
        short: SharedString::default(),
        more: text::MORE[at].into(),
        facts,
        writes: None,
    }
}

fn cell(value: impl Into<SharedString>) -> Div {
    div()
        .w(size_px(COLUMN))
        .flex_shrink_0()
        .text_right()
        .child(value.into())
}

fn line(place: usize, row: &Row, at: usize, p: &Palette, cx: &App) -> Stateful<Div> {
    let opened = detail(row, at);
    let raised = p.raised;
    let icon = (row.file.as_deref()).and_then(|file| crate::app_icons::of(file, cx));
    let total = row.usage.total.down + row.usage.total.up;
    h_flex()
        .id(("network-who", place))
        .role(Role::Button)
        .aria_label(row.usage.name.clone())
        .py_1p5()
        .gap_3()
        .items_center()
        .border_t_1()
        .border_color(p.border)
        .text_sm()
        .cursor_pointer()
        .hover(move |row| row.bg(raised))
        .on_click(move |_, _, cx| details::open(opened.clone(), cx))
        .child(app_icon(icon, 24., p))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(row.usage.name.clone()),
        )
        .child(cell(speed(row.usage.down)))
        .child(cell(speed(row.usage.up)))
        .child(cell(bytes(total)).text_color(p.muted))
}

pub fn page_card(app: &mut AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let panel = card(&p).gap_3().child(headline(
        IconName::ArrowDownUp,
        text::TITLE[at],
        text::TEXT[at],
        &p,
    ));
    if s.mode != UiMode::Pro {
        return panel.child(status_line(IconName::ShieldCheck, text::PRO[at], &p));
    }
    follow(app, cx);
    let found = match (&app.network.who.found, app.network.test_now()) {
        (Some(Ok(rows)), Some(test)) => Some(Ok(with_test(rows, test))),
        (found, _) => found.clone(),
    };
    let said = match &found {
        None => text::READING[at].to_string(),
        Some(Err(error)) => error.clone(),
        Some(Ok(rows)) if rows.is_empty() => text::QUIET[at].to_string(),
        Some(Ok(rows)) => {
            let names = h_flex()
                .gap_3()
                .pb_1()
                .text_xs()
                .text_color(p.dim)
                .child(div().flex_1().child(text::PROGRAM[at]))
                .child(cell(text::DOWN[at]))
                .child(cell(text::UP[at]))
                .child(cell(text::TOTAL[at]));
            let rows = rows.iter().enumerate();
            let rows = rows.map(|(place, row)| line(place, row, at, &p, cx));
            return panel.child(v_flex().child(names).children(rows));
        }
    };
    panel.child(status_line(IconName::Wifi, said, &p))
}

#[cfg(test)]
mod tests {
    use super::{OWN, made_up, speed, with_test};

    #[test]
    fn the_test_and_the_list_write_the_same_number() {
        for number in [0., 0.42, 1.05, 32.85, 74.728, 99.95, 940.6] {
            let rows = with_test(&made_up(), (number, 0.));
            let own: Vec<_> = rows.iter().filter(|row| row.usage.name == OWN).collect();
            assert_eq!(own.len(), 1);
            assert_eq!(
                speed(own[0].usage.down),
                crate::network_page::megabits(number)
            );
            assert_eq!(speed(own[0].usage.up), "0 kbit/s");
        }
        // Not in the list yet: Windows tells it later.
        let rows = with_test(&[], (0., 16.7));
        assert_eq!(speed(rows[0].usage.up), "16,7 Mbit/s");
    }
}
