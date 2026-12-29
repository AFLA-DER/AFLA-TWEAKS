//! Network (PRD §6.8): a test of the connection, what to do about the results
//! and the choice of the DNS, which the resident changes (Pro).

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use afla_core::log::LogTag;
use afla_core::network::{
    Advice, DnsChoice, DnsServer, DnsTime, DnsTrait, Link, Medium, PUBLIC_DNS, Report, advice,
    bufferbloat_grade, dns_in_use, dns_to_compare,
};
use afla_core::settings::{InternetUse, Settings, UiMode};
use afla_core::tweaks::{TweakCategory, TweakFilter};
use afla_system::network::{self, Phase, Step};
use gpui_kit::assets::IconName;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, Question};
use crate::i18n::Tr;
use crate::i18n::tools::tools;
use crate::pages::Page;
use crate::programs_page::{ask_once, consent_card};
use crate::resident_link::TweakError;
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
    /// The app changed the DNS and can put the servers from before back.
    changed: bool,
    /// The DNS to confirm.
    ask: Option<DnsChoice>,
    pub who: crate::net_usage::Who,
    /// The resident is changing it.
    busy: bool,
}

impl NetworkState {
    /// While the test runs, what it downloads and uploads now, in megabits
    /// per second.
    pub fn test_now(&self) -> Option<(f32, f32)> {
        self.running.as_ref()?;
        let step = self.step.map(|step| (step.phase, step.speed));
        Some(match step {
            Some((Phase::Download, Some(speed))) => (speed, 0.),
            Some((Phase::Upload, Some(speed))) => (0., speed),
            _ => (0., 0.),
        })
    }

    /// Closes the question; false when it wasn't open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some()
    }
}

impl Drop for NetworkState {
    fn drop(&mut self) {
        if let Some(stop) = &self.running {
            stop.store(true, Ordering::Relaxed);
        }
    }
}

pub(crate) fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.network.asked = true;
    let task = cx.background_executor().spawn(async {
        let kit = afla_system::admin_tweaks::read_kit(&afla_system::recovery::kit_dir());
        let changed = !afla_system::admin_tweaks::dns_originals(&kit).is_empty();
        (network::link(), changed)
    });
    cx.spawn(async move |this, cx| {
        let (link, changed) = task.await;
        let _ = this.update(cx, |this, cx| {
            let state = &mut this.network;
            // Development builds only: AFLA_DEV_DNS=<name> asks about one.
            if state.link.is_none() {
                state.ask =
                    crate::app::dev_env("AFLA_DEV_DNS").and_then(|name| DnsChoice::from_key(&name));
            }
            for dns in state.report.iter_mut().flat_map(|report| &mut report.dns) {
                dns.in_use = dns_in_use(dns.address, &link.dns);
            }
            state.changed = changed;
            state.link = Some(link);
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

/// Sends the change to the resident and tells how it went; `None` puts the
/// servers from before back.
fn change_dns(app: &mut AflaApp, choice: Option<DnsChoice>, cx: &mut Context<AflaApp>) {
    if std::mem::replace(&mut app.network.busy, true) {
        return;
    }
    if settings_store::settings(cx).backups.before_changes {
        settings_store::auto_backup(cx);
    }
    let job = crate::resident_link::dns(cx, choice);
    cx.notify();
    cx.spawn(async move |this, cx| {
        let result = job.answer.await.unwrap_or(Err(TweakError::NoResident));
        let _ = this.update(cx, |this, cx| {
            this.network.busy = false;
            let texts = &tools(cx).network;
            match result {
                Ok(reply) => {
                    let mut text = match choice {
                        Some(choice) => format!("{}: {}", texts.done, choice_name(choice, cx)),
                        None => texts.done_before.to_string(),
                    };
                    if reply["restore_point"].as_bool() == Some(false) {
                        text.push_str(&format!(" ({})", tools(cx).services.no_point));
                    }
                    settings_store::set_notice_in(cx, LogTag::Windows, text, true);
                }
                Err(error) => {
                    let text = match crate::resident_link::error_text(cx, error) {
                        code if code == "dns_no_card" => texts.no_card.to_string(),
                        code if code == "dns_not_used" => texts.not_used.to_string(),
                        text => format!("DNS: {text}"),
                    };
                    settings_store::set_failure_in(cx, LogTag::Windows, text);
                }
            }
            open(this, cx);
        });
    })
    .detach();
}

fn choice_name(choice: DnsChoice, cx: &App) -> &'static str {
    match choice {
        DnsChoice::Automatic => tools(cx).network.automatic,
        DnsChoice::Public(server) => server.name,
    }
}

/// The question before the DNS changes.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let texts = &tools(cx).network;
    let choice = app.network.ask?;
    let (title, what, text) = match choice {
        DnsChoice::Automatic => (
            texts.ask_automatic.to_string(),
            None,
            texts.ask_automatic_text,
        ),
        DnsChoice::Public(server) => (
            format!("{} {}?", texts.ask_title, server.name),
            PUBLIC_DNS
                .iter()
                .position(|known| *known == server)
                .map(|at| format!("{} · {}", server.address, texts.services[at])),
            texts.ask_text,
        ),
    };
    let body = v_flex()
        .gap_3()
        .children(what.map(|what| div().text_sm().child(what)))
        .child(body_text(text, &p));
    Some(crate::app::ask(
        Question {
            id: "network-dns-ask",
            icon: IconName::Globe,
            title: title.into(),
            yes: texts.ask_yes.into(),
            kind: ButtonKind::Primary,
        },
        body,
        |this| {
            this.network.close_dialog();
        },
        move |this, cx| {
            this.network.ask = None;
            change_dns(this, Some(choice), cx);
        },
        ui,
        tr,
        cx,
    ))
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
        blocks.extend(consent_card(app, InternetUse::Network, ui, tr, s, cx));
    }
    blocks.push(connection(app, allowed, ui, cx).into_any_element());
    if let Some(report) = &app.network.report {
        blocks.push(results(report, ui, s, cx).into_any_element());
        blocks.push(tips(report, ui, s, cx).into_any_element());
    }
    blocks.push(crate::net_usage::page_card(app, ui, s, cx).into_any_element());
    // In Pro always: the way back must not need a working connection.
    if s.mode == UiMode::Pro || app.network.report.is_some() {
        blocks.push(dns(&app.network, ui, s, cx).into_any_element());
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
                .child(icon_badge(icon, p.series.network, 40., &p))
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
                .child(usage_bar(done as f32 * 30. + 10., p.accent, 5., &p))
        }))
        .when(state.failed, |card| {
            card.child(
                div()
                    .text_sm()
                    .text_color(p.danger_text)
                    .child(texts.failed),
            )
        })
        .child(div().text_xs().text_color(p.dim).child(texts.data))
}

fn decimal(value: f32) -> String {
    if value < 100. {
        afla_core::format::decimal(value.into(), 1)
    } else {
        format!("{value:.0}")
    }
}

fn milliseconds(value: f32) -> String {
    format!("{} ms", decimal(value))
}

pub(crate) fn megabits(value: f32) -> String {
    if value < 1. {
        return format!("{:.0} kbit/s", value * 1000.);
    }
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
        (IconName::Clock, p.series.disk),
        (IconName::Activity, p.series.memory),
        (IconName::Unplug, p.danger),
        (IconName::ArrowDown, p.series.gpu),
        (IconName::ArrowUp, p.series.network),
        (IconName::Gauge, p.risk[2]),
    ];
    let mut grid = fitting_grid("network-results", 3, TILE_MIN_WIDTH, cx).gap_4();
    for (at, (value, (icon, color))) in values.into_iter().zip(icons).enumerate() {
        let (text, grade) = value.unwrap_or_else(|| (texts.unknown.to_string(), None));
        let tone = [Tone::Success, Tone::Neutral, Tone::Accent];
        grid = grid.child(
            card(&p)
                .gap_3()
                .child(
                    h_flex()
                        .gap_3()
                        .items_center()
                        .child(icon_badge(icon, color, 32., &p))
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
        let (at, icon, color) = match advice {
            Advice::Cable => (0, IconName::Cable, p.series.disk),
            Advice::Router => (1, IconName::Wifi, p.series.memory),
            Advice::Loss => (2, IconName::Unplug, p.danger),
            Advice::Bufferbloat => (3, IconName::Gauge, p.risk[2]),
            Advice::Provider => (4, IconName::Globe, p.series.memory),
            Advice::SlowCable => (5, IconName::Cable, p.series.disk),
            Advice::Vpn => (6, IconName::Shield, p.series.network),
            Advice::Dns(..) => (7, IconName::Search, p.series.network),
            Advice::AllGood => (8, IconName::Check, p.green),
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
        tip(icon, color, title, s.explain.pick(text), &p)
    });
    card(&p)
        .child(headline(IconName::Lightbulb, texts.advice, "", &p))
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

fn tip(icon: IconName, color: Hsla, title: String, text: &'static str, p: &Palette) -> Div {
    h_flex()
        .gap_4()
        .items_center()
        .child(icon_badge(icon, color, 36., p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(body_text(text, p)),
        )
}

/// The servers to list: as the test sorted them, or the ones in use and the
/// public ones without a time.
fn dns_rows(report: Option<&Report>, in_use: &[Ipv4Addr]) -> Vec<DnsTime> {
    if let Some(report) = report {
        return report.dns.clone();
    }
    dns_to_compare(in_use)
        .into_iter()
        .map(|address| DnsTime {
            address,
            ms: None,
            in_use: dns_in_use(address, in_use),
        })
        .collect()
}

fn trait_look(one: DnsTrait, p: &Palette) -> (IconName, Hsla) {
    match one {
        DnsTrait::Ads => (IconName::Ban, p.danger),
        DnsTrait::Security => (IconName::ShieldCheck, p.green),
        DnsTrait::Privacy => (IconName::Lock, p.series.memory),
        // Yellow, the user's choice of 24/12/2026.
        DnsTrait::Games => (IconName::Gamepad2, p.series.disk),
    }
}

/// What a DNS service does: an icon with its name, like the ones of a tweak,
/// that says more under the mouse.
fn trait_icon(
    row: usize,
    one: DnsTrait,
    (name, about): (&'static str, &'static str),
    p: &Palette,
    cx: &App,
) -> impl IntoElement + use<> {
    let (icon, color) = trait_look(one, p);
    h_flex()
        .id(ElementId::Name(format!("network-dns-{row}-{one:?}").into()))
        .role(Role::Image)
        .aria_label(about)
        .gap(size_px(5.))
        .items_center()
        .child(
            Icon::new(icon)
                .size(size_px(14.))
                .flex_shrink_0()
                .text_color(color),
        )
        .child(div().text_xs().text_color(p.muted).child(name))
        .safe_tooltip(cx, move |window, cx| Tooltip::new(about).build(window, cx))
}

/// Everything about a public DNS service.
fn dns_detail(
    server: &DnsServer,
    texts: &'static crate::i18n::tools::Network,
    p: &Palette,
) -> Option<crate::details::Detail> {
    let place = PUBLIC_DNS.iter().position(|one| one == server)?;
    Some(crate::details::Detail {
        title: server.name.into(),
        short: texts.services[place].into(),
        more: texts.ask_text.into(),
        facts: server
            .traits
            .iter()
            .map(|&one| {
                let icon = trait_look(one, p).0;
                let index = one as usize;
                (icon, texts.trait_names[index], texts.traits[index].into())
            })
            .collect(),
        writes: None,
    })
}

fn dns(state: &NetworkState, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).network;
    let report = state.report.as_ref();
    let pro = s.mode == UiMode::Pro;
    let card_in_use = state
        .link
        .as_ref()
        .is_some_and(|link| link.medium != Medium::Other);
    let can_change = pro && card_in_use && !state.busy;
    let in_use = state.link.as_ref().map_or(&[][..], |link| &link.dns);
    let rows = dns_rows(report, in_use);
    let slowest = rows.iter().filter_map(|dns| dns.ms).fold(1., f32::max);
    let (title, text) = match report {
        Some(_) => (texts.dns_title, s.explain.pick(texts.dns_text)),
        None => (texts.dns_card, texts.dns_hint),
    };
    let mut list = card(&p)
        .gap_3()
        .child(headline(IconName::Router, title, text, &p).child(button(
            "network-settings",
            texts.windows_settings,
            Some(IconName::ExternalLink),
            ButtonKind::Secondary,
            |_, _, cx| cx.open_url("ms-settings:network-status"),
            ui,
            cx,
        )));
    for (at, dns) in rows.iter().enumerate() {
        let address = dns.address.to_string();
        let known = PUBLIC_DNS
            .iter()
            .find(|server| server.address == dns.address);
        // Not one the test found silent, nor the one in use.
        let offered =
            known.filter(|_| can_change && (report.is_none() || dns.ms.is_some()) && !dns.in_use);
        let action = if pro {
            offered.map(|server| {
                small_button(
                    format!("network-dns-{at}"),
                    texts.use_it,
                    Some(IconName::Check),
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.network.ask = Some(DnsChoice::Public(*server));
                        cx.notify();
                    }),
                    ui,
                    cx,
                )
            })
        } else {
            let address = address.clone();
            Some(small_button(
                format!("network-dns-{at}"),
                texts.copy,
                Some(IconName::Copy),
                ButtonKind::Ghost,
                move |_, _, cx| {
                    cx.write_to_clipboard(ClipboardItem::new_string(address.clone()));
                },
                ui,
                cx,
            ))
        };
        let time = report.map(|_| dns.ms.map_or(texts.no_answer.to_string(), milliseconds));
        list = list.child(
            h_flex()
                .gap_4()
                .items_center()
                .min_h(size_px(48.))
                .pt_3()
                .border_t_1()
                .border_color(p.border)
                .child(
                    v_flex()
                        .w(size_px(260.))
                        .flex_shrink_0()
                        .gap(size_px(3.))
                        .child(match known {
                            Some(server) => crate::details::title(
                                server.name,
                                move |_| dns_detail(server, texts, &p),
                                &p,
                            )
                            .into_any_element(),
                            None => dns.name().unwrap_or(texts.local_dns).into_any_element(),
                        })
                        .child(div().text_xs().text_color(p.dim).child(address))
                        .children(known.map(|server| {
                            h_flex()
                                .flex_wrap()
                                .gap_x(size_px(12.))
                                .gap_y(size_px(3.))
                                .children(server.traits.iter().map(|&one| {
                                    let index = one as usize;
                                    let words = (texts.trait_names[index], texts.traits[index]);
                                    trait_icon(at, one, words, &p, cx)
                                }))
                        })),
                )
                .child(div().flex_1().when(report.is_some(), |bar| {
                    bar.child(usage_bar(
                        dns.ms.unwrap_or(0.) / slowest * 100.,
                        p.accent,
                        5.,
                        &p,
                    ))
                }))
                .children(
                    time.map(|time| div().w(size_px(120.)).flex_shrink_0().text_sm().child(time)),
                )
                .child(
                    h_flex()
                        .min_w(size_px(250.))
                        .flex_shrink_0()
                        .justify_end()
                        .items_center()
                        .gap_2()
                        .when(at == 0 && dns.ms.is_some(), |tags| {
                            tags.child(badge(texts.fastest, Tone::Accent, &p))
                        })
                        .when(dns.in_use, |tags| {
                            tags.child(badge(texts.in_use, Tone::Success, &p))
                        })
                        .children(action),
                ),
        );
    }
    let note = if !pro {
        Some(texts.dns_base)
    } else if state.busy {
        Some(texts.working)
    } else if state.link.is_some() && !card_in_use {
        Some(texts.dns_other)
    } else {
        None
    };
    list.children(note.map(|note| body_text(note, &p))).when(
        can_change || (pro && state.changed && !state.busy),
        |list| {
            list.child(
                h_flex()
                    .flex_wrap()
                    .gap_2()
                    .justify_end()
                    .pt_3()
                    .border_t_1()
                    .border_color(p.border)
                    .when(state.changed, |row| {
                        row.child(button(
                            "network-dns-before",
                            texts.before,
                            Some(IconName::RotateCcw),
                            ButtonKind::Secondary,
                            cx.listener(|this, _: &ClickEvent, _, cx| change_dns(this, None, cx)),
                            ui,
                            cx,
                        ))
                    })
                    .when(can_change, |row| {
                        row.child(button(
                            "network-dns-automatic",
                            texts.automatic,
                            Some(IconName::Router),
                            ButtonKind::Secondary,
                            cx.listener(|this, _: &ClickEvent, _, cx| {
                                this.network.ask = Some(DnsChoice::Automatic);
                                cx.notify();
                            }),
                            ui,
                            cx,
                        ))
                    }),
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::{Ipv4Addr, dns_rows, grade, megabits, milliseconds};

    #[test]
    fn without_a_test_the_dns_in_use_come_first_and_once() {
        let router = Ipv4Addr::new(192, 168, 1, 1);
        let rows = dns_rows(None, &[router, Ipv4Addr::new(9, 9, 9, 9)]);
        let names: Vec<_> = rows.iter().map(|row| (row.name(), row.in_use)).collect();
        assert_eq!(names[..2], [(None, true), (Some("Quad9"), true)]);
        assert_eq!(rows.len(), 6);
        assert!(
            names[2..]
                .iter()
                .all(|(name, in_use)| name.is_some() && !in_use)
        );
    }

    #[test]
    fn numbers_read_as_the_rest_of_the_app_writes_them() {
        assert_eq!(milliseconds(12.34), "12,3 ms");
        assert_eq!(megabits(940.6), "941 Mbit/s");
        assert_eq!([0., 1., 2.].map(|loss| grade(loss, 0., 1.)), [0, 1, 2]);
    }
}
