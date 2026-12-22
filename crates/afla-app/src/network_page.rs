//! Network (PRD §6.8): a test of the connection, the quickest DNS and what to
//! do about the results. It only measures: nothing in Windows changes here.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use afla_core::network::{Advice, Link, Medium, Report, advice, bufferbloat_grade};
use afla_core::settings::{InternetUse, Settings};
use afla_core::tweaks::{TweakCategory, TweakFilter};
use afla_system::network::{self, Phase, Step};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::i18n::tools::tools;
use crate::pages::Page;
use crate::programs_page::{ask_once, consent_card};
use crate::settings_store;
use crate::theme::Palette;
use crate::widgets::*;

const TILE_MIN_WIDTH: f32 = 250.;
/// How often the page follows the test.
const TICK: Duration = Duration::from_millis(200);

/// The page's state while the app runs.
#[derive(Default)]
pub struct NetworkState {
    /// The connection was read since the page opened.
    pub asked: bool,
    link: Option<Link>,
    /// Stops the test when it turns true; `None`: no test is running.
    running: Option<Arc<AtomicBool>>,
    step: Option<Step>,
    report: Option<Report>,
    /// The last test got no answer at all.
    failed: bool,
}

impl Drop for NetworkState {
    fn drop(&mut self) {
        if let Some(stop) = &self.running {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.network.asked = true;
    let task = cx.background_executor().spawn(async { network::link() });
    cx.spawn(async move |this, cx| {
        let link = task.await;
        let _ = this.update(cx, |this, cx| {
            this.network.link = Some(link);
            cx.notify();
        });
    })
    .detach();
}

fn start(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.network.running.is_some() {
        return;
    }
    let stop = Arc::new(AtomicBool::new(false));
    let step = Arc::new(Mutex::new(None));
    let test: JoinHandle<Option<Report>> = std::thread::spawn({
        let (stop, step) = (stop.clone(), step.clone());
        move || {
            network::test(&stop, |now| {
                if let Ok(mut step) = step.lock() {
                    *step = Some(now);
                }
            })
        }
    });
    app.network.running = Some(stop);
    app.network.failed = false;
    cx.notify();
    cx.spawn(async move |this, cx| {
        while !test.is_finished() {
            cx.background_executor().timer(TICK).await;
            let now = step.lock().ok().and_then(|step| *step);
            let _ = this.update(cx, |this, cx| {
                if this.network.step != now {
                    this.network.step = now;
                    cx.notify();
                }
            });
        }
        // `None`: the user stopped it, the last results stay.
        let report = test.join().ok().flatten();
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.network;
            state.running = None;
            state.step = None;
            if let Some(report) = report {
                state.failed = report.down.is_none() && report.idle.median().is_none();
                state.link = Some(report.link.clone());
                state.report = (!state.failed).then_some(report);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Optimization, with only the network ones listed.
fn to_optimizations(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    settings_store::save_view(cx, |s| {
        s.optimize.category = Some(TweakCategory::Network);
        s.optimize.filter = TweakFilter::All;
    });
    app.navigate(Page::Optimize, cx);
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let texts = &tools(cx).network;
    let info = Page::Network.info(s.language, s.mode);
    let mut blocks =
        vec![page_header(info.title, s.explain.pick(texts.subtitle), &p).into_any_element()];
    let allowed = s.internet.network.allowed();
    if !app.network.asked {
        open(app, cx);
        // Development builds only: AFLA_DEV_NETWORK=1 starts the test.
        if allowed && crate::app::dev_env("AFLA_DEV_NETWORK").is_some() {
            start(app, cx);
        }
    }
    if !allowed {
        ask_once(app, InternetUse::Network, s, cx);
        blocks.push(consent_card(InternetUse::Network, ui, tr, s, cx).into_any_element());
    }
    blocks.push(connection(app, allowed, ui, cx).into_any_element());
    if let Some(report) = &app.network.report {
        blocks.push(results(report, ui, s, cx).into_any_element());
        blocks.push(tips(report, ui, s, cx).into_any_element());
        blocks.push(dns(report, ui, s, cx).into_any_element());
    }
    page("network", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// How the PC is connected, and the button that starts or stops the test.
fn connection(app: &AflaApp, allowed: bool, ui: &Ui, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).network;
    let state = &app.network;
    let (title, details) = match &state.link {
        None => (String::new(), String::new()),
        // Windows found no way out: no adapter, so no name.
        Some(link) if link.name.is_empty() => (texts.offline.to_string(), String::new()),
        Some(link) => {
            let mut details = Vec::new();
            if link.speed > 0 && link.speed < u64::MAX {
                details.push(format!("{} Mbit/s", link.speed / 1_000_000));
            }
            if let Some(gateway) = link.gateway {
                details.push(format!("{} {gateway}", texts.gateway));
            }
            if !link.dns.is_empty() {
                let dns: Vec<String> = link.dns.iter().map(ToString::to_string).collect();
                details.push(format!("{} {}", texts.dns, dns.join(", ")));
            }
            let medium = texts.mediums[link.medium as usize];
            let title = if link.name == medium {
                medium.to_string()
            } else {
                format!("{medium} · {}", link.name)
            };
            (title, details.join(" · "))
        }
    };
    let cable = matches!(&state.link, Some(link) if link.medium == Medium::Cable);
    let icon = if cable {
        IconName::Cable
    } else {
        IconName::Wifi
    };
    let action = if state.running.is_some() {
        Some(button(
            "network-stop",
            texts.stop,
            Some(IconName::Square),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, _, _| {
                if let Some(stop) = &this.network.running {
                    stop.store(true, Ordering::Relaxed);
                }
            }),
            ui,
            cx,
        ))
    } else {
        allowed.then(|| {
            button(
                "network-start",
                if state.report.is_some() {
                    texts.again
                } else {
                    texts.start
                },
                Some(IconName::Play),
                ButtonKind::Primary,
                cx.listener(|this, _: &ClickEvent, _, cx| start(this, cx)),
                ui,
                cx,
            )
        })
    };
    let status = match (&state.running, state.step) {
        (Some(_), step) => {
            let phase = step.map_or(Phase::Ping, |step| step.phase);
            let mut text = texts.phases[phase as usize].to_string();
            if let Some(speed) = step.and_then(|step| step.speed) {
                text.push_str(&format!(" {}", megabits(speed)));
            }
            Some((phase as usize, text))
        }
        _ => None,
    };
    card(&p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(icon_badge(icon, p.red, 40., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(size_px(240.))
                        .child(section_title(title))
                        .child(body_text(details, &p)),
                )
                .children(action),
        )
        .children(status.map(|(done, text)| {
            v_flex()
                .gap_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(text))
                .child(usage_bar(done as f32 * 30. + 10., p.red, 5., &p))
        }))
        .when(state.failed, |card| {
            card.child(div().text_sm().text_color(p.red_text).child(texts.failed))
        })
        .child(div().text_xs().text_color(p.dim).child(texts.data))
}

fn decimal(value: f32) -> String {
    if value < 100. {
        format!("{value:.1}").replace('.', ",")
    } else {
        format!("{value:.0}")
    }
}

fn milliseconds(value: f32) -> String {
    format!("{} ms", decimal(value))
}

fn megabits(value: f32) -> String {
    format!("{} Mbit/s", decimal(value))
}

/// 0 good, 1 fair, 2 to improve.
fn grade(value: f32, good: f32, fair: f32) -> usize {
    usize::from(value > good) + usize::from(value > fair)
}

fn results(report: &Report, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).network;
    let idle = &report.idle;
    // The value, and its grade where a number is good or bad for everyone.
    let judged = |value: Option<f32>, text: fn(f32) -> String, good, fair| {
        value.map(|value| (text(value), Some(grade(value, good, fair))))
    };
    let plain = |value: Option<f32>| value.map(|value| (megabits(value), None));
    let added = |value| format!("+{} · {}", milliseconds(value), bufferbloat_grade(value));
    let values = [
        judged(idle.median(), milliseconds, 30., 60.),
        judged(idle.jitter(), milliseconds, 5., 15.),
        judged(idle.loss(), afla_core::format::percent, 0., 1.),
        plain(report.down),
        plain(report.up),
        judged(report.bufferbloat(), added, 30., 60.),
    ];
    let icons = [
        IconName::Clock,
        IconName::Activity,
        IconName::Unplug,
        IconName::ArrowDown,
        IconName::ArrowUp,
        IconName::Gauge,
    ];
    let mut grid = fitting_grid("network-results", 3, TILE_MIN_WIDTH, cx).gap_4();
    for (at, (value, icon)) in values.into_iter().zip(icons).enumerate() {
        let (text, grade) = value.unwrap_or_else(|| (texts.unknown.to_string(), None));
        let tone = [Tone::Success, Tone::Neutral, Tone::Accent];
        grid = grid.child(
            card(&p)
                .gap_3()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(icon_badge(icon, p.red, 32., &p))
                        .child(div().flex_1().child(texts.names[at]))
                        .children(grade.map(|at| badge(texts.grades[at], tone[at], &p))),
                )
                .child(
                    div()
                        .text_size(text_px(24.))
                        .line_height(text_px(30.))
                        .font_weight(FontWeight::BOLD)
                        .child(text),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(s.explain.pick(texts.what[at])),
                ),
        );
    }
    grid
}

fn tips(report: &Report, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).network;
    let rows = advice(report).into_iter().map(|advice| {
        let (at, icon) = match advice {
            Advice::Cable => (0, IconName::Cable),
            Advice::Router => (1, IconName::Wifi),
            Advice::Loss => (2, IconName::Unplug),
            Advice::Bufferbloat => (3, IconName::Gauge),
            Advice::Provider => (4, IconName::Globe),
            Advice::SlowCable => (5, IconName::Cable),
            Advice::Vpn => (6, IconName::Shield),
            Advice::Dns(..) => (7, IconName::Search),
            Advice::AllGood => (8, IconName::Check),
        };
        let (title, text) = texts.tips[at];
        let title = match advice {
            Advice::Dns(dns, gain) => format!(
                "{title}: {} (-{})",
                dns.name().unwrap_or(texts.local_dns),
                milliseconds(gain)
            ),
            _ => title.to_string(),
        };
        tip(icon, title, s.explain.pick(text), &p)
    });
    card(&p)
        .child(section_title(texts.advice))
        .children(rows)
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .pt_4()
                .border_t_1()
                .border_color(p.border)
                .child(
                    body_text(texts.optimize_text, &p)
                        .flex_1()
                        .min_w(size_px(240.)),
                )
                .child(button(
                    "network-optimize",
                    texts.optimize,
                    Some(IconName::Zap),
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| to_optimizations(this, cx)),
                    ui,
                    cx,
                )),
        )
}

fn tip(icon: IconName, title: String, text: &'static str, p: &Palette) -> Div {
    h_flex()
        .gap_4()
        .items_center()
        .child(icon_badge(icon, p.red, 36., p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(body_text(text, p)),
        )
}

fn dns(report: &Report, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).network;
    let slowest = report
        .dns
        .iter()
        .filter_map(|dns| dns.ms)
        .fold(1., f32::max);
    let mut list = card(&p).gap_3().child(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(240.))
                    .child(section_title(texts.dns_title))
                    .child(body_text(s.explain.pick(texts.dns_text), &p)),
            )
            .child(button(
                "network-settings",
                texts.windows_settings,
                Some(IconName::ExternalLink),
                ButtonKind::Secondary,
                |_, _, cx| cx.open_url("ms-settings:network-status"),
                ui,
                cx,
            )),
    );
    for (at, dns) in report.dns.iter().enumerate() {
        let address = dns.address.to_string();
        list = list.child(
            h_flex()
                .gap_4()
                .items_center()
                .pt_3()
                .border_t_1()
                .border_color(p.border)
                .child(
                    v_flex()
                        .w(size_px(150.))
                        .flex_shrink_0()
                        .child(dns.name().unwrap_or(texts.local_dns))
                        .child(div().text_xs().text_color(p.dim).child(address.clone())),
                )
                .child(div().flex_1().child(usage_bar(
                    dns.ms.unwrap_or(0.) / slowest * 100.,
                    p.red,
                    5.,
                    &p,
                )))
                .child(
                    div()
                        .w(size_px(120.))
                        .flex_shrink_0()
                        .text_sm()
                        .child(dns.ms.map_or(texts.no_answer.to_string(), milliseconds)),
                )
                .child(
                    h_flex()
                        .w(size_px(170.))
                        .flex_shrink_0()
                        .gap_2()
                        .when(at == 0 && dns.ms.is_some(), |tags| {
                            tags.child(badge(texts.fastest, Tone::Success, &p))
                        })
                        .when(dns.in_use, |tags| {
                            tags.child(badge(texts.in_use, Tone::Neutral, &p))
                        }),
                )
                .child(small_button(
                    format!("network-dns-{at}"),
                    texts.copy,
                    Some(IconName::Copy),
                    ButtonKind::Ghost,
                    move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                    },
                    ui,
                    cx,
                )),
        );
    }
    list
}

#[cfg(test)]
mod tests {
    use super::{grade, megabits, milliseconds};

    #[test]
    fn numbers_read_as_the_rest_of_the_app_writes_them() {
        assert_eq!(milliseconds(12.34), "12,3 ms");
        assert_eq!(megabits(940.6), "941 Mbit/s");
        assert_eq!([0., 1., 2.].map(|loss| grade(loss, 0., 1.)), [0, 1, 2]);
    }
}
