//! The home page's advice: when the PC is read, the box and "Ignore". What is
//! worth saying is decided in `afla_core::advice`.

use std::collections::BTreeSet;
use std::time::Duration;

use afla_core::advice::{
    self, Advice, DriveHealth, Facts, HOT_CARD, HOT_PROCESSOR, Heat, Review, SHOWN, Screen, Seen,
    Topic, review,
};
use afla_core::log::LogTag;
use afla_core::notifications::NotificationKind;
use afla_core::settings::{Settings, UiMode};
use afla_core::tweaks::TweakFilter;
use afla_core::winget::G_HELPER;
use afla_system::{advice as system, display, drivers, events, memory, session, startup};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, dev_env};
use crate::i18n::advice as text;
use crate::motion::reveal;
use crate::pages::Page;
use crate::search::Target;
use crate::settings_store::{self, now_unix, settings};
use crate::theme::Palette;
use crate::widgets::{ButtonKind, Ui, body_text, icon_badge, section_title, size_px, small_button};

const DAY: u64 = 86_400;
/// How often the temperatures are looked at.
const HEAT_EVERY: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct AdviceState {
    facts: Facts,
    pub ignored: BTreeSet<String>,
    started: bool,
    processor: Heat,
    card: Heat,
    watching: bool,
    /// The graphics card said its temperature in this launch.
    card_spoke: bool,
}

impl AdviceState {
    /// The PC was read at least once in this launch.
    pub fn started(&self) -> bool {
        self.started
    }
}

/// Everything quick, read again at each visit to the home page.
struct Quick {
    health: Seen<Vec<DriveHealth>>,
    screens: Seen<Vec<Screen>>,
    startup: Seen<usize>,
    saving: Seen<bool>,
    drives: Seen<Vec<afla_core::DiskReading>>,
    memory_app: Seen<Option<(String, u64)>>,
    one_module: Seen<bool>,
    slow_cable: Seen<Option<String>>,
    restart: Seen<(bool, u64)>,
    old_driver: Seen<Option<(String, String)>>,
    g_helper: Option<bool>,
}

fn quick() -> Quick {
    let laptop = drivers::laptop();
    let adapters = display::adapters();
    let screens: Vec<Screen> = display::monitors()
        .iter()
        .map(|monitor| Screen {
            name: monitor.name.clone(),
            hz: monitor.current_hz,
            max_hz: monitor.max_hz(),
            on_motherboard: !laptop && display::maybe_on_motherboard(monitor, &adapters),
        })
        .collect();
    let drives = afla_system::disks();
    let slots = memory::slots();
    let days = session::boot_unix().map(|boot| now_unix().saturating_sub(boot) / DAY);
    Quick {
        health: Seen::read(system::drive_health()),
        screens: Seen::read((!screens.is_empty()).then_some(screens)),
        startup: Seen::Is(startup::list().iter().filter(|entry| entry.enabled).count()),
        saving: Seen::read(system::power_saving()),
        drives: Seen::read((!drives.is_empty()).then_some(drives)),
        memory_app: Seen::read(system::memory_app()),
        one_module: Seen::read(
            (!slots.is_empty()).then(|| afla_core::memory::alone_with_a_free_slot(slots)),
        ),
        slow_cable: Seen::Is(system::slow_cable()),
        restart: Seen::read(system::restart_waiting().zip(days)),
        old_driver: crate::drivers_page::old_driver((now_unix() / DAY) as i64),
        g_helper: system::g_helper(),
    }
}

/// Reads the PC, off the window's thread. At the first visit also what is
/// slow, once per launch: the failures.
pub fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if !settings(cx).home.advice || dev_env("AFLA_DEV_ADVICE").is_some() {
        return;
    }
    let task = cx.background_executor().spawn(async { quick() });
    cx.spawn(async move |this, cx| {
        let quick = task.await;
        let _ = this.update(cx, |this, cx| {
            let facts = &mut this.advice.facts;
            facts.health = quick.health;
            facts.screens = quick.screens;
            facts.startup = quick.startup;
            facts.saving = quick.saving;
            facts.drives = quick.drives;
            facts.memory_app = quick.memory_app;
            facts.one_module = quick.one_module;
            facts.slow_cable = quick.slow_cable;
            facts.restart = quick.restart;
            facts.old_driver = quick.old_driver;
            facts.g_helper = quick.g_helper;
            cx.notify();
        });
    })
    .detach();
    if app.advice.started {
        return;
    }
    app.advice.started = true;
    app.advice.ignored = settings_store::ignored_advice();
    let failures = cx
        .background_executor()
        .spawn(async { events::reliability() });
    cx.spawn(async move |this, cx| {
        let found = failures.await;
        let _ = this.update(cx, |this, cx| {
            let failures = (found.as_ref().ok())
                .map(|found| advice::failures(&found.records, now_unix() as i64));
            this.advice.facts.failures = Seen::read(failures);
            // Diagnostics shows the same history: it opens with it there.
            this.diagnostics.history.get_or_insert(found);
            cx.notify();
        });
    })
    .detach();
}

/// The temperatures, once a minute: a game heats the PC while the app is
/// behind it. For the home page's advice and for the bell.
pub fn watch_heat(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if dev_env("AFLA_DEV_ADVICE").is_some() || std::mem::replace(&mut app.advice.watching, true) {
        return;
    }
    cx.spawn(async move |this, cx| {
        loop {
            // Minimized, only the bell of the temperatures needs them.
            let wanted = this.read_with(cx, |this, cx| {
                let s = settings(cx);
                s.notify.heat || (s.home.advice && !this.monitor.read(cx).hidden())
            });
            let Ok(wanted) = wanted else { return };
            if !wanted {
                cx.background_executor().timer(HEAT_EVERY).await;
                continue;
            }
            let card = cx
                .background_executor()
                .spawn(async { system::card_degrees() })
                .await;
            // Only the cores' own sensors: the number Windows has can be that
            // of anything in the case.
            let wanted = cx.update(|cx| {
                let s = settings(cx);
                s.core_temps && s.mode == UiMode::Pro && crate::resident_link::ready(cx)
            });
            let processor = match wanted {
                true => Some(crate::core_temps::read(cx).await),
                false => None,
            };
            let alive = this.update(cx, |this, cx| {
                let minute = now_unix() / 60;
                let state = &mut this.advice;
                let hot_card = state.card.warns(minute, card, HOT_CARD);
                state.facts.hot_card = match card {
                    None => Seen::Unread,
                    // Asleep, or a card that never says: not known until it
                    // says a number once.
                    Some(0.) if !state.card_spoke => Seen::NotChecked,
                    Some(_) => {
                        state.card_spoke = true;
                        Seen::Is(state.card.said(minute))
                    }
                };
                let mut hot_processor = None;
                state.facts.hot_processor = match processor {
                    None => Seen::NotChecked,
                    Some(temps) => {
                        let hottest = temps.ok().and_then(|temps| temps.hottest());
                        hot_processor = state.processor.warns(minute, hottest, HOT_PROCESSOR);
                        Seen::read(hottest.map(|_| state.processor.said(minute)))
                    }
                };
                for (card, degrees) in [(true, hot_card), (false, hot_processor)] {
                    if let Some(degrees) = degrees
                        && settings(cx).notify.heat
                    {
                        let kind = NotificationKind::TooHot { card, degrees };
                        crate::notifications::push(cx, kind);
                    }
                }
                cx.notify();
            });
            if alive.is_err() {
                return;
            }
            cx.background_executor().timer(HEAT_EVERY).await;
        }
    })
    .detach();
}

/// Development builds only, a made-up PC: AFLA_DEV_ADVICE=many, well, unread,
/// ignored, wait or asus.
fn made_up(kind: &str) -> (Facts, BTreeSet<String>) {
    let screen = |hz| Screen {
        name: "Monitor 27\"".into(),
        hz,
        max_hz: 144,
        on_motherboard: false,
    };
    let drive = |healthy| DriveHealth {
        name: "SSD 1 TB".into(),
        healthy: Some(healthy),
    };
    let well = Facts {
        health: Seen::Is(vec![drive(true)]),
        screens: Seen::Is(vec![screen(144)]),
        startup: Seen::Is(3),
        saving: Seen::Is(false),
        drives: Seen::Is(vec![afla_core::DiskReading {
            mount: "C:\\".into(),
            total_bytes: 500 << 30,
            available_bytes: 300 << 30,
            is_ssd: Some(true),
            ..Default::default()
        }]),
        memory_app: Seen::Is(None),
        hot_processor: Seen::NotChecked,
        hot_card: Seen::Is(None),
        one_module: Seen::Is(false),
        slow_cable: Seen::Is(None),
        restart: Seen::Is((false, 0)),
        old_driver: Seen::NotChecked,
        undone: Seen::Is(0),
        failures: Seen::Is(None),
        g_helper: None,
    };
    let facts = match kind {
        "well" => well,
        "wait" => Facts::default(),
        "unread" => Facts {
            health: Seen::Unread,
            hot_card: Seen::Unread,
            ..well
        },
        "asus" => Facts {
            g_helper: Some(false),
            ..well
        },
        "ignored" => Facts {
            saving: Seen::Is(true),
            ..well
        },
        _ => Facts {
            health: Seen::Is(vec![drive(false)]),
            screens: Seen::Is(vec![screen(60)]),
            startup: Seen::Is(14),
            saving: Seen::Is(true),
            ..well
        },
    };
    let ignored = (kind == "ignored").then(|| Advice::PowerSaving.key());
    (facts, ignored.into_iter().collect())
}

fn look_at(app: &AflaApp, s: Settings, cx: &App) -> Review {
    if let Some(kind) = dev_env("AFLA_DEV_ADVICE") {
        let (facts, ignored) = made_up(&kind);
        return review(&facts, &ignored);
    }
    // The tweaks are read by the app all the time.
    let journal = settings_store::tweak_journal(cx);
    let undone = app
        .tweaks
        .iter()
        .filter(|(id, _)| id.on_page() && (s.mode == UiMode::Pro || !id.pro_only()))
        .filter(|(id, state)| TweakFilter::Reverted.shows(state, journal.contains(*id)))
        .count();
    let facts = Facts {
        undone: Seen::Is(undone),
        ..app.advice.facts.clone()
    };
    review(&facts, &app.advice.ignored)
}

/// Remembers what the user ignores, or forgets it all with none.
pub fn ignore(app: &mut AflaApp, key: Option<String>, cx: &mut Context<AflaApp>) {
    match key {
        Some(key) => {
            app.advice.ignored.insert(key);
        }
        None => app.advice.ignored.clear(),
    }
    if let Err(error) = settings_store::save_ignored_advice(&app.advice.ignored) {
        let said = text::FAILED[crate::i18n::at(cx)];
        settings_store::set_failure_in(cx, LogTag::App, format!("{said}: {error}"));
    }
    cx.notify();
}

/// Where an advice's button goes.
#[derive(Clone, Copy)]
enum Goes {
    Page(Page),
    Startup,
    WindowsUpdate,
    /// The catalog, with this program already picked.
    Program(&'static str),
}

fn goes(topic: Topic) -> Goes {
    Goes::Page(match topic {
        Topic::Startup => return Goes::Startup,
        Topic::Restart => return Goes::WindowsUpdate,
        Topic::GHelper => return Goes::Program(G_HELPER),
        Topic::Disks | Topic::MechanicalWindows => Page::Storage,
        Topic::Refresh | Topic::Motherboard => Page::Hardware,
        Topic::PowerSaving => Page::Power,
        Topic::SsdSpace => Page::Cleaner,
        Topic::MemoryApp => Page::Processes,
        Topic::HotProcessor | Topic::OneModule | Topic::HotCard => Page::Monitor,
        Topic::SlowCable => Page::Network,
        Topic::OldDriver => Page::Drivers,
        Topic::Tweaks => Page::Optimize,
        Topic::Failures => Page::Diagnostics,
    })
}

fn icon(topic: Topic) -> IconName {
    match topic {
        Topic::Disks | Topic::SsdSpace | Topic::MechanicalWindows => IconName::HardDrive,
        Topic::Refresh | Topic::Motherboard => IconName::Monitor,
        Topic::Startup => IconName::Rocket,
        Topic::PowerSaving => IconName::Zap,
        Topic::MemoryApp | Topic::OneModule => IconName::MemoryStick,
        Topic::HotProcessor | Topic::HotCard => IconName::Thermometer,
        Topic::SlowCable => IconName::Network,
        Topic::Restart => IconName::RotateCcw,
        Topic::OldDriver => IconName::Gpu,
        Topic::Tweaks => IconName::Settings2,
        Topic::Failures => IconName::TriangleAlert,
        Topic::GHelper => IconName::Laptop,
    }
}

/// How many advices are ignored, to bring them back from the options.
pub fn ignored(app: &AflaApp) -> usize {
    match dev_env("AFLA_DEV_ADVICE") {
        Some(kind) => made_up(&kind).1.len(),
        None => app.advice.ignored.len(),
    }
}

/// What the box under the home page's search says (the page draws its frame);
/// `None` with nothing to say.
pub fn render(
    app: &AflaApp,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    let said = look_at(app, s, cx);
    let shown = said.advice.len().min(SHOWN);
    if shown == 0 {
        return None;
    }
    let unread = (!said.unread.is_empty()).then(|| {
        let mut names: Vec<&str> = said
            .unread
            .iter()
            .map(|one| text::topic(*one)[at])
            .collect();
        names.dedup();
        text::UNREAD[at].replace("{topics}", &names.join(", "))
    });
    let count = (said.advice.len() > shown).then(|| {
        text::COUNT[at]
            .replace("{shown}", &shown.to_string())
            .replace("{all}", &said.advice.len().to_string())
    });
    let header = h_flex()
        .flex_wrap()
        .gap_x_3()
        .gap_y_1()
        .items_center()
        .child(
            h_flex()
                .flex_1()
                .min_w(size_px(160.))
                .gap_2()
                .items_center()
                .child(Icon::new(IconName::Lightbulb).text_color(p.accent))
                .child(section_title(text::TITLE[at])),
        )
        .children(count.map(|count| div().text_xs().text_color(p.muted).child(count)));
    let rows: Vec<Div> = said
        .advice
        .into_iter()
        .take(SHOWN)
        .enumerate()
        .map(|(index, advice)| row(index, &advice, &p, ui, s, cx))
        .collect();
    let content = v_flex()
        .w_full()
        .gap_2()
        .px_4()
        .py_3()
        .child(header)
        .children(rows)
        .children(unread.map(|note| body_text(note, &p).text_xs()));
    Some(reveal(content, "home-advice", ui.m))
}

fn row(
    index: usize,
    advice: &Advice,
    p: &Palette,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let at = s.language as usize;
    let topic = advice.topic();
    let (title, why) = text::advice(advice, at);
    let key = advice.key();
    let goes = goes(topic);
    let page = match goes {
        Goes::Page(page) => page.info(s.language, s.mode).title,
        Goes::Startup => text::STARTUP[at],
        Goes::WindowsUpdate => "Windows Update",
        Goes::Program(_) => Page::Programs.info(s.language, s.mode).title,
    };
    // A failing disk is the one thing that can't wait.
    let urgent = topic == Topic::Disks;
    h_flex()
        .flex_wrap()
        .gap_x_3()
        .gap_y_2()
        .items_center()
        .pt_2()
        .border_t_1()
        .border_color(p.border)
        .child(icon_badge(
            icon(topic),
            if urgent { p.danger } else { p.accent },
            32.,
            p,
        ))
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(220.))
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(div().text_xs().text_color(p.muted).child(why)),
        )
        .child(
            h_flex()
                .gap_1()
                .items_center()
                .child(small_button(
                    format!("advice-open-{index}"),
                    text::OPEN[at].replace("{page}", page),
                    Some(IconName::ArrowRight),
                    if urgent {
                        ButtonKind::Primary
                    } else {
                        ButtonKind::Secondary
                    },
                    cx.listener(move |this, _: &ClickEvent, _, cx| match goes {
                        Goes::Page(page) => this.go_to(Target::Page(page), cx),
                        Goes::Startup => this.go_to(Target::StartupList, cx),
                        Goes::WindowsUpdate => cx.open_url("ms-settings:windowsupdate"),
                        Goes::Program(id) => crate::programs_page::choose(this, id, cx),
                    }),
                    ui,
                    cx,
                ))
                .child(small_button(
                    format!("advice-ignore-{index}"),
                    text::IGNORE[at],
                    Some(IconName::EyeOff),
                    ButtonKind::Ghost,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        ignore(this, Some(key.clone()), cx)
                    }),
                    ui,
                    cx,
                )),
        )
        .when(index == 0, |row| row.mt_1())
}
