//! Linux (Pro): Windows Subsystem for Linux with Microsoft's own commands.
//! What is missing, the distributions on this PC and the ones to install.
//! The PC restarts, and a distribution goes away, only after a question.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::Duration;

use afla_core::linux::{Distribution, Facts, Online, Stage};
use afla_core::log::LogTag;
use afla_core::settings::{InternetUse, Settings};
use afla_system::linux;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::{AflaApp, Question, dev_env};
use crate::i18n::{Tr, linux as text};
use crate::pages::Page;
use crate::programs_page::{ask_once, consent_card};
use crate::settings_store;
use crate::widgets::*;

/// How often the page follows an installation.
const TICK: Duration = Duration::from_millis(250);

#[derive(Clone)]
enum Work {
    Enable,
    Install {
        name: String,
        title: String,
        /// Above 100: not known yet.
        percent: Arc<AtomicU8>,
        stop: Arc<AtomicBool>,
    },
    Remove(String),
}

enum Ask {
    Restart,
    /// Its name, and where the user types it.
    Remove(String, Entity<InputState>),
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct LinuxState {
    /// The state was read since the page opened.
    pub asked: bool,
    facts: Option<Facts>,
    list: Option<Result<Vec<Online>, String>>,
    list_asked: bool,
    work: Option<Work>,
    ask: Option<Ask>,
    /// Windows was made ready in this run: the restart is still to do.
    restart: bool,
}

impl LinuxState {
    /// Closes the question; false when it wasn't open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some()
    }

    fn stage(&self) -> Option<Stage> {
        let stage = self.facts.as_ref()?.stage();
        // Windows shows its component only after the restart.
        Some(match stage {
            Stage::Install if self.restart => Stage::Restart,
            stage => stage,
        })
    }
}

fn open(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.linux.asked = true;
    let task = cx.background_executor().spawn(async { linux::facts() });
    cx.spawn(async move |this, cx| {
        let mut facts = task.await;
        let _ = this.update(cx, |this, cx| {
            // Development builds only: AFLA_DEV_LINUX=<stage>, installing or
            // removing shows the page in that state.
            if let Some(state) = dev_env("AFLA_DEV_LINUX") {
                made_up(&mut facts, &state);
                this.linux.work = match state.as_str() {
                    "installing" => Some(Work::Install {
                        name: "Debian".into(),
                        title: "Debian GNU/Linux".into(),
                        percent: Arc::new(AtomicU8::new(42)),
                        stop: Default::default(),
                    }),
                    "enabling" => Some(Work::Enable),
                    _ => None,
                };
            }
            this.linux.facts = Some(facts);
            cx.notify();
        });
    })
    .detach();
}

/// Development builds only: what a PC in that state would say.
fn made_up(facts: &mut Facts, state: &str) {
    let have = |name: &str, bytes, default| Distribution {
        name: name.into(),
        version: 2,
        default,
        bytes: Some(bytes),
    };
    *facts = Facts {
        package: Some("2.7.14.0".into()),
        platform: true,
        virtualization: true,
        hypervisor: true,
        distributions: vec![
            have("docker-desktop", 312_000_000, false),
            have("Ubuntu", 3_420_000_000, true),
        ],
        ..Default::default()
    };
    match state {
        "firmware" => facts.virtualization = false,
        "install" | "enabling" => (facts.package, facts.platform) = (None, false),
        "restart" => (facts.platform, facts.restart) = (false, true),
        "services" => facts.disabled = vec!["hns".into(), "WSLService".into()],
        "hypervisor" => facts.hypervisor = false,
        _ => {}
    }
    if !facts.platform {
        facts.distributions.clear();
    }
}

fn read_list(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.linux.list_asked = true;
    app.linux.list = None;
    let task = cx.background_executor().spawn(async { linux::online() });
    cx.spawn(async move |this, cx| {
        let list = task.await;
        let _ = this.update(cx, |this, cx| {
            if let Err(error) = &list {
                crate::logs::error(cx, LogTag::Install, format!("WSL: {error}"));
            }
            this.linux.list = Some(list);
            cx.notify();
        });
    })
    .detach();
}

/// Does one thing off the window's thread, says how it went and reads the
/// state again.
fn start(app: &mut AflaApp, work: Work, cx: &mut Context<AflaApp>) {
    if app.linux.work.is_some() {
        return;
    }
    app.linux.work = Some(work.clone());
    cx.notify();
    let job = std::thread::spawn({
        let work = work.clone();
        move || match work {
            Work::Enable => linux::enable(),
            Work::Remove(name) => linux::remove(&name),
            Work::Install {
                name,
                percent,
                stop,
                ..
            } => linux::install(&name, stop, |done| percent.store(done, Ordering::Relaxed)),
        }
    });
    cx.spawn(async move |this, cx| {
        while !job.is_finished() {
            cx.background_executor().timer(TICK).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }
        let result = job.join().unwrap_or_else(|_| Err("panic".into()));
        let _ = this.update(cx, |this, cx| {
            this.linux.work = None;
            let at = crate::i18n::at(cx);
            let named = |what: crate::i18n::Both, name: &str| what[at].replace("{name}", name);
            match (&work, result) {
                (Work::Install { stop, title, .. }, Err(_)) if stop.load(Ordering::Relaxed) => {
                    let said = named(text::STOPPED, title);
                    settings_store::set_notice_in(cx, LogTag::Install, said, true);
                }
                (_, Err(error)) => {
                    settings_store::set_failure_in(cx, LogTag::Install, format!("WSL: {error}"));
                }
                (work, Ok(())) => {
                    let said = match work {
                        Work::Enable => {
                            this.linux.restart = true;
                            text::ENABLED[at].to_string()
                        }
                        Work::Install { title, .. } => named(text::DONE, title),
                        Work::Remove(name) => named(text::REMOVED, name),
                    };
                    settings_store::set_notice_in(cx, LogTag::Install, said, true);
                }
            }
            open(this, cx);
        });
    })
    .detach();
}

fn name_input(window: &mut Window, cx: &mut Context<AflaApp>) -> Entity<InputState> {
    cx.new(|cx| {
        let input = InputState::new(window, cx);
        input.focus(window, cx);
        input
    })
}

/// The questions: the restart, and a distribution's files.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    let close = |this: &mut AflaApp| {
        this.linux.close_dialog();
    };
    Some(match app.linux.ask.as_ref()? {
        Ask::Restart => crate::app::ask(
            Question {
                id: "linux-restart-ask",
                icon: IconName::Power,
                title: text::RESTART_TITLE[at].into(),
                yes: text::RESTART_YES[at].into(),
                kind: ButtonKind::Danger,
            },
            body_text(text::RESTART_TEXT[at], &p),
            close,
            |this, cx| {
                this.linux.ask = None;
                settings_store::restart_pc(cx);
                cx.notify();
            },
            ui,
            tr,
            cx,
        ),
        Ask::Remove(name, input) => {
            let named = |what: crate::i18n::Both| what[at].replace("{name}", name);
            let body = v_flex()
                .gap_3()
                .child(attention(text::REMOVE_TEXT[at], &p))
                .child(div().text_sm().child(named(text::TYPE_NAME)))
                .child(Input::new(input));
            crate::app::ask(
                Question {
                    id: "linux-remove-ask",
                    icon: IconName::Trash,
                    title: named(text::REMOVE_TITLE).into(),
                    yes: text::REMOVE_YES[at].into(),
                    kind: ButtonKind::Danger,
                },
                body,
                close,
                |this, cx| {
                    let Some(Ask::Remove(name, input)) = this.linux.ask.take() else {
                        return;
                    };
                    if input.read(cx).value().trim() == name {
                        start(this, Work::Remove(name), cx);
                    } else {
                        let said = text::NOT_THE_NAME[crate::i18n::at(cx)];
                        settings_store::show_notice(cx, said.into(), false);
                        cx.notify();
                    }
                },
                ui,
                tr,
                cx,
            )
        }
    })
}

pub fn render(
    app: &mut AflaApp,
    window: &mut Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let at = s.language as usize;
    let info = Page::Linux.info(s.language, s.mode);
    if !app.linux.asked {
        open(app, cx);
    }
    // Development builds only: AFLA_DEV_LINUX=ask or restart-ask shows a question.
    if app.linux.facts.is_none() {
        app.linux.ask = match dev_env("AFLA_DEV_LINUX").as_deref() {
            Some("restart-ask") => Some(Ask::Restart),
            Some("ask") => Some(Ask::Remove("Ubuntu".into(), name_input(window, cx))),
            _ => None,
        };
    }
    // The same makers and the same data as WinGet's: its permission.
    let allowed = s.internet.programs.allowed();
    if !allowed {
        ask_once(app, InternetUse::Programs, s, cx);
    } else if !app.linux.list_asked {
        read_list(app, cx);
    }
    let mut blocks = vec![
        page_header(info.title, s.explain.pick(text::SUBTITLE)[at], &p).into_any_element(),
        state_card(&app.linux, allowed, ui, at, cx).into_any_element(),
        mine(&app.linux, ui, at, cx).into_any_element(),
    ];
    if allowed {
        blocks.push(list(&app.linux, ui, at, cx).into_any_element());
    } else {
        blocks.extend(consent_card(app, InternetUse::Programs, ui, tr, s, cx));
    }
    page("linux", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// The parts Linux needs, and the one thing to do next.
fn state_card(
    state: &LinuxState,
    allowed: bool,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let head = headline(IconName::HeartPulse, text::STATE[at], "", &p).child(small_button(
        "linux-again",
        text::AGAIN[at],
        Some(IconName::RefreshCw),
        ButtonKind::Ghost,
        cx.listener(|this, _: &ClickEvent, _, cx| open(this, cx)),
        ui,
        cx,
    ));
    let Some((facts, stage)) = state.facts.as_ref().zip(state.stage()) else {
        return card(&p).child(head).child(status_line(
            IconName::HeartPulse,
            text::READING[at],
            &p,
        ));
    };
    let on = |on: bool| match on {
        true => (text::ON[at].to_string(), Tone::Success),
        false => (text::OFF[at].to_string(), Tone::Accent),
    };
    let package = match &facts.package {
        Some(version) => (format!("{} {version}", text::VERSION[at]), Tone::Success),
        None => (text::MISSING[at].to_string(), Tone::Accent),
    };
    let platform = match stage {
        Stage::Restart => (text::AFTER_RESTART[at].to_string(), Tone::Neutral),
        _ => on(facts.platform),
    };
    let parts = [package, platform, on(facts.virtualization)]
        .into_iter()
        .zip(text::PARTS)
        .map(|((value, tone), name)| {
            h_flex()
                .gap_3()
                .items_center()
                .child(div().flex_1().min_w_0().text_sm().child(name[at]))
                .child(badge(value, tone, &p))
        });
    let [title, about] = text::next(stage);
    let mut about = about[at].to_string();
    if stage == Stage::Services {
        about.push_str(&format!(" {}.", facts.disabled.join(", ")));
    }
    let working = matches!(state.work, Some(Work::Enable));
    let action = match stage {
        _ if working => None,
        Stage::Install if allowed => Some((
            text::ENABLE[at],
            IconName::Download,
            Box::new(|this: &mut AflaApp, cx: &mut Context<AflaApp>| start(this, Work::Enable, cx))
                as Box<dyn Fn(&mut AflaApp, &mut Context<AflaApp>)>,
        )),
        Stage::Restart => Some((
            text::RESTART[at],
            IconName::Power,
            Box::new(|this: &mut AflaApp, cx: &mut Context<AflaApp>| {
                this.linux.ask = Some(Ask::Restart);
                cx.notify();
            }) as _,
        )),
        Stage::Services => Some((
            text::SERVICES[at],
            IconName::SlidersHorizontal,
            Box::new(crate::services_page::open_for_linux) as _,
        )),
        _ => None,
    };
    let (icon, color) = match stage {
        Stage::Ready => (IconName::CircleCheck, p.green),
        Stage::Restart => (IconName::Power, p.risk[2]),
        _ => (IconName::Info, p.accent),
    };
    card(&p)
        .child(head)
        .child(v_flex().gap_2().children(parts))
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .pt_4()
                .border_t_1()
                .border_color(p.border)
                .child(icon_badge(icon, color, 40., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(size_px(260.))
                        .gap_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(title[at]))
                        .child(body_text(
                            if working {
                                text::ENABLING[at].to_string()
                            } else {
                                about
                            },
                            &p,
                        )),
                )
                .children(action.map(|(label, icon, act)| {
                    button(
                        "linux-next",
                        label,
                        Some(icon),
                        ButtonKind::Primary,
                        cx.listener(move |this, _: &ClickEvent, _, cx| act(this, cx)),
                        ui,
                        cx,
                    )
                })),
        )
}

/// The distributions on this PC.
fn mine(state: &LinuxState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let mut panel =
        card(&p)
            .gap_3()
            .child(headline(IconName::SquareTerminal, text::MINE[at], "", &p));
    let Some(facts) = &state.facts else {
        return panel;
    };
    if facts.distributions.is_empty() {
        return panel.child(status_line(IconName::SquareTerminal, text::NONE[at], &p));
    }
    for one in &facts.distributions {
        let mut about = vec![format!("WSL {}", one.version)];
        if let Some(bytes) = one.bytes {
            let size = afla_core::format::bytes(bytes);
            about.push(text::TAKES[at].replace("{size}", &size));
        }
        if one.owned() {
            about.push(text::OWNED[at].to_string());
        }
        let removing = matches!(&state.work, Some(Work::Remove(name)) if *name == one.name);
        let mut row = h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .pt_3()
            .border_t_1()
            .border_color(p.border)
            .child(icon_badge(IconName::Terminal, p.series.gpu, 36., &p))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(220.))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(one.name.clone()),
                            )
                            .children(
                                one.default
                                    .then(|| badge(text::DEFAULT[at], Tone::Neutral, &p)),
                            ),
                    )
                    .child(div().text_xs().text_color(p.muted).child(about.join(" · "))),
            );
        if removing {
            row = row.child(body_text(
                text::REMOVING[at].replace("{name}", &one.name),
                &p,
            ));
        } else if !one.owned() {
            let (opened, removed) = (one.name.clone(), one.name.clone());
            row = row
                .child(small_button(
                    format!("linux-open-{}", one.name),
                    text::OPEN[at],
                    Some(IconName::Terminal),
                    ButtonKind::Secondary,
                    cx.listener(move |_, _: &ClickEvent, _, cx| {
                        if let Err(error) = linux::open(&opened) {
                            let said = format!("WSL: {error}");
                            settings_store::set_failure_in(cx, LogTag::Install, said);
                        }
                    }),
                    ui,
                    cx,
                ))
                .child(small_button(
                    format!("linux-remove-{}", one.name),
                    text::REMOVE[at],
                    Some(IconName::Trash),
                    ButtonKind::Danger,
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        if this.linux.work.is_none() {
                            let input = name_input(window, cx);
                            this.linux.ask = Some(Ask::Remove(removed.clone(), input));
                            cx.notify();
                        }
                    }),
                    ui,
                    cx,
                ));
        }
        panel = panel.child(row);
    }
    panel.child(body_text(text::FIRST_TIME[at], &p).text_xs())
}

/// Microsoft's list.
fn list(state: &LinuxState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let panel = card(&p).gap_3().child(headline(
        IconName::Download,
        text::LIST[at],
        text::LIST_TEXT[at],
        &p,
    ));
    let list = match &state.list {
        None => return panel.child(status_line(IconName::Download, text::LIST_READING[at], &p)),
        Some(Err(_)) => {
            return panel.child(
                h_flex()
                    .flex_wrap()
                    .gap_3()
                    .items_center()
                    .child(body_text(text::LIST_FAILED[at], &p).flex_1())
                    .child(small_button(
                        "linux-list-again",
                        text::AGAIN[at],
                        Some(IconName::RefreshCw),
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            read_list(this, cx);
                            cx.notify();
                        }),
                        ui,
                        cx,
                    )),
            );
        }
        Some(Ok(list)) => list,
    };
    let ready = matches!(state.stage(), Some(Stage::Ready | Stage::Hypervisor));
    let here = |name: &str| {
        let facts = state.facts.as_ref();
        facts.is_some_and(|facts| facts.distributions.iter().any(|one| one.name == name))
    };
    let mut grid = fitting_grid("linux-list", 2, 340., cx).gap_x_6().gap_y_1();
    for one in list {
        let row = h_flex()
            .min_h(size_px(48.))
            .gap_3()
            .items_center()
            .child(row_text(one.title.clone(), one.name.clone(), &p));
        grid = grid.child(match &state.work {
            Some(Work::Install {
                name,
                percent,
                stop,
                ..
            }) if *name == one.name => {
                let done = percent.load(Ordering::Relaxed);
                let stop = stop.clone();
                row.children((done <= 100).then(|| badge(format!("{done}%"), Tone::Accent, &p)))
                    .child(small_button(
                        "linux-stop",
                        text::STOP[at],
                        Some(IconName::X),
                        ButtonKind::Secondary,
                        cx.listener(move |_, _: &ClickEvent, _, cx| {
                            stop.store(true, Ordering::Relaxed);
                            cx.notify();
                        }),
                        ui,
                        cx,
                    ))
            }
            _ if here(&one.name) => row.child(badge(text::INSTALLED[at], Tone::Success, &p)),
            None if ready => {
                let (name, title) = (one.name.clone(), one.title.clone());
                row.child(small_button(
                    format!("linux-install-{name}"),
                    text::INSTALL[at],
                    Some(IconName::Download),
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        let work = Work::Install {
                            name: name.clone(),
                            title: title.clone(),
                            percent: Arc::new(AtomicU8::new(u8::MAX)),
                            stop: Default::default(),
                        };
                        start(this, work, cx);
                    }),
                    ui,
                    cx,
                ))
            }
            _ => row,
        });
    }
    let installing = match &state.work {
        Some(Work::Install { title, percent, .. }) => {
            let done = percent.load(Ordering::Relaxed);
            let said = text::INSTALLING[at].replace("{name}", title);
            Some(
                v_flex()
                    .gap_2()
                    .child(div().text_sm().child(said))
                    .children((done <= 100).then(|| usage_bar(f32::from(done), p.accent, 5., &p))),
            )
        }
        _ => None,
    };
    panel
        .children((!ready).then(|| body_text(text::LIST_WAITS[at], &p)))
        .children(installing)
        .child(grid)
}
