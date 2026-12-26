//! Services (PRD §6.9, Pro): every service of this PC with Windows' own
//! description, sorted and filtered; a click opens one, to start or stop it
//! and to choose when it starts. The resident makes the changes.

use afla_core::log::LogTag;
use afla_core::services::{
    OwnerFilter, Service, ServiceSort, StartKind, StateFilter, is_essential, visible,
};
use afla_core::settings::Settings;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use std::collections::HashMap;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::i18n::tools::{Services as Texts, tools};
use crate::pages::Page;
use crate::resident_link::{Long, TweakError};
use crate::settings_store;
use crate::widgets::*;

mod plan;

const STATE_COLUMN: f32 = 130.;
const START_COLUMN: f32 = 170.;
const OWNER_COLUMN: f32 = 170.;

/// What the open service's dialog asks to confirm.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ask {
    Start(StartKind),
    Stop,
}

/// The page's state while the app runs.
#[derive(Default)]
pub struct ServicesState {
    list: Option<Vec<Service>>,
    /// Asked to read them since the page opened.
    pub asked: bool,
    /// How those the app changed started before.
    originals: HashMap<String, StartKind>,
    /// The positions shown now, in order.
    shown: Vec<usize>,
    scroll: UniformListScrollHandle,
    /// The name of the service whose dialog is open.
    open: Option<String>,
    /// The start type picked in it and not applied yet.
    picked: Option<StartKind>,
    ask: Option<Ask>,
    busy: bool,
    /// "Tailored services", when it is open.
    plan: Option<plan::Window>,
}

impl ServicesState {
    /// Closes the innermost thing open; false when nothing was.
    pub fn close_dialog(&mut self) -> bool {
        if self.plan.take().is_some() {
            return true;
        }
        if self.ask.take().is_some() {
            return true;
        }
        self.picked = None;
        self.open.take().is_some()
    }
}

/// The list of "Tailored services" with Linux among what the user does: its
/// services that were disabled come back from there.
pub(crate) fn open_for_linux(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let mut saved = settings_store::service_plan();
    saved
        .uses
        .insert(afla_core::service_plan::Use::Virtual, true);
    settings_store::save_service_plan(&saved);
    app.navigate(Page::Services, cx);
    plan::open(app, true, cx);
}

/// Reads the services again, off the window's thread.
fn reload(cx: &mut Context<AflaApp>) {
    let task = cx.background_executor().spawn(async {
        let kit = afla_system::admin_tweaks::read_kit(&afla_system::recovery::kit_dir());
        (
            afla_system::services::list(),
            afla_system::admin_tweaks::service_originals(&kit),
        )
    });
    cx.spawn(async move |this, cx| {
        let (mut list, mut originals) = task.await;
        // Development builds only: AFLA_DEV_SERVICE_PLAN=ask, changes or
        // done opens its window.
        let step = crate::app::dev_env("AFLA_DEV_SERVICE_PLAN");
        if step.as_deref() == Some("done") {
            plan::made_up(&mut list, &mut originals);
        }
        let _ = this.update(cx, |this, cx| {
            // Development builds only: AFLA_DEV_SERVICE=<name> opens one.
            if this.services.list.is_none() {
                this.services.open = crate::app::dev_env("AFLA_DEV_SERVICE");
                if let Some(step) = &step {
                    plan::open(this, step != "ask", cx);
                }
            }
            this.services.list = Some(list);
            this.services.originals = originals;
            cx.notify();
        });
    })
    .detach();
}

/// Sends a change to the resident and tells how it went.
fn send(
    app: &mut AflaApp,
    job: Long,
    done: &'static str,
    title: String,
    cx: &mut Context<AflaApp>,
) {
    app.services.busy = true;
    app.services.ask = None;
    cx.notify();
    cx.spawn(async move |this, cx| {
        let result = job.answer.await.unwrap_or(Err(TweakError::NoResident));
        let _ = this.update(cx, |this, cx| {
            this.services.busy = false;
            this.services.picked = None;
            match result {
                Ok(reply) => {
                    let mut text = format!("{done}: {title}");
                    if reply["restore_point"].as_bool() == Some(false) {
                        text.push_str(&format!(" ({})", tools(cx).services.no_point));
                    }
                    settings_store::set_notice_in(cx, LogTag::Windows, text, true);
                }
                Err(error) => {
                    let error = crate::resident_link::error_text(cx, error);
                    let text = format!("{title}: {error}");
                    settings_store::set_failure_in(cx, LogTag::Windows, text);
                }
            }
            reload(cx);
        });
    })
    .detach();
}

/// Changes when the service starts; `None` puts its original back.
fn set_start(
    app: &mut AflaApp,
    name: &str,
    title: String,
    start: Option<StartKind>,
    cx: &mut Context<AflaApp>,
) {
    if settings_store::settings(cx).backups.before_changes {
        settings_store::auto_backup(cx);
    }
    // From now on it is the user's own choice.
    plan::forget(name);
    let texts = &tools(cx).services;
    let done = match start {
        Some(_) => texts.done_start,
        None => texts.done_restore,
    };
    let job = crate::resident_link::service_start(cx, name, &title, start);
    send(app, job, done, title, cx);
}

fn run(app: &mut AflaApp, name: &str, title: String, on: bool, cx: &mut Context<AflaApp>) {
    let texts = &tools(cx).services;
    let done = if on { texts.done_run } else { texts.done_stop };
    let job = crate::resident_link::service_run(cx, name, on);
    send(app, job, done, title, cx);
}

fn start_icon(kind: StartKind) -> IconName {
    match kind {
        StartKind::Automatic => IconName::Zap,
        StartKind::Delayed => IconName::Clock,
        StartKind::Manual => IconName::MousePointer2,
        StartKind::Disabled => IconName::Ban,
    }
}

fn start_name(texts: &Texts, kind: StartKind) -> &'static str {
    texts.starts[kind as usize]
}

/// Of Windows or of other programs, with how many: the same filter, in the
/// same order, on Processes, Services, Tasks and Startup. `all` is the first
/// name, which follows what the page lists.
pub(crate) fn owner_filter<T: HoverHost, V: Copy + PartialEq + 'static>(
    id: &'static str,
    all: &'static str,
    values: [(V, usize); 3],
    selected: V,
    ui: &Ui,
    cx: &mut Context<T>,
    on_select: impl Fn(V, &mut App) + 'static,
) -> Div {
    let [_, windows, others] = tools(cx).services.owners;
    let looks = [
        (all, IconName::List),
        (windows, IconName::AppWindow),
        (others, IconName::Package),
    ];
    let options = values.into_iter().zip(looks);
    segmented_with_counts(
        id,
        options
            .map(|((value, count), (name, icon))| (value, name.into(), Some(icon), count))
            .collect(),
        selected,
        ui,
        cx,
        on_select,
    )
}

pub fn render(
    app: &mut AflaApp,
    window: &Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !std::mem::replace(&mut app.services.asked, true) {
        reload(cx);
    }
    let p = ui.p;
    let texts = &tools(cx).services;
    let view = s.services;
    let query = app.service_query.read(cx).value().to_string();
    let state = &mut app.services;
    let originals = &state.originals;
    state.shown = state.list.as_deref().map_or_else(Vec::new, |list| {
        visible(list, view, &query, |name| originals.contains_key(name))
    });
    let count = state.shown.len();
    let empty = (count == 0).then(|| {
        status_line(
            IconName::Cog,
            if state.list.is_none() {
                texts.reading
            } else {
                texts.empty
            },
            &p,
        )
    });
    let [all, running, stopped, changed] = texts.states;
    // How many of all the services, whatever else is chosen.
    let services = app.services.list.as_deref().unwrap_or_default();
    let counted = |is: &dyn Fn(&Service) -> bool| services.iter().filter(|one| is(one)).count();
    let mut starts: Vec<(Option<StartKind>, SharedString, Option<IconName>, usize)> = vec![(
        None,
        texts.any_start.into(),
        Some(IconName::List),
        services.len(),
    )];
    starts.extend(StartKind::ALL.map(|kind| {
        let count = counted(&|one| one.start == kind);
        (
            Some(kind),
            start_name(texts, kind).into(),
            Some(start_icon(kind)),
            count,
        )
    }));
    let originals = &app.services.originals;
    let states = [
        (StateFilter::All, all, IconName::List),
        (StateFilter::Running, running, IconName::Play),
        (StateFilter::Stopped, stopped, IconName::Square),
        (StateFilter::Changed, changed, IconName::Pencil),
    ]
    .map(|(state, name, icon)| {
        let count = counted(&|one| state.takes(one, originals.contains_key(&one.name)));
        (state, name.into(), Some(icon), count)
    });
    let owners = [OwnerFilter::All, OwnerFilter::Windows, OwnerFilter::Others]
        .map(|owner| (owner, counted(&|one| owner.takes(one.windows))));
    let filters = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(
            search_box(
                "services-search",
                &app.service_query,
                false,
                tr.programs_clear_search,
                window,
                ui,
                cx,
            )
            .flex_1()
            .min_w(size_px(220.)),
        )
        .child(owner_filter(
            "services-owner",
            all,
            owners,
            view.owner,
            ui,
            cx,
            |owner, cx| settings_store::save_view(cx, |s| s.services.owner = owner),
        ))
        .child(segmented_with_counts(
            "services-state",
            states.into(),
            view.state,
            ui,
            cx,
            |state, cx| settings_store::save_view(cx, |s| s.services.state = state),
        ))
        .child(segmented_with_counts(
            "services-start",
            starts,
            view.start,
            ui,
            cx,
            |start, cx| settings_store::save_view(cx, |s| s.services.start = start),
        ));
    let columns = app.columns_that_fit(cx);
    // As wide as the rows, which leave the scrollbar its place.
    let mut titles = h_flex().px_4().mr(px(SCROLL_ARROW)).gap_4().text_xs();
    for (key, by, width) in [
        ("services-by-name", ServiceSort::Name, None),
        ("services-by-state", ServiceSort::State, Some(STATE_COLUMN)),
        ("services-by-start", ServiceSort::Start, Some(START_COLUMN)),
        ("services-by-owner", ServiceSort::Owner, Some(OWNER_COLUMN)),
    ] {
        if by as usize >= columns {
            continue;
        }
        let title = sort_button(
            key,
            texts.columns[by as usize],
            (view.sort == by).then_some(view.reversed),
            false,
            move |_, _, cx| {
                settings_store::save_view(cx, |s| {
                    s.services.reversed = s.services.sort == by && !s.services.reversed;
                    s.services.sort = by;
                });
            },
            &p,
        );
        titles = titles.child(match width {
            None => h_flex().flex_1().min_w_0().child(title),
            Some(width) => h_flex().w(size_px(width)).flex_shrink_0().child(title),
        });
    }
    let row_ui = ui.clone();
    let rows = uniform_list(
        "services-list",
        count,
        cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
            range
                .filter_map(|at| service_row(this, at, &row_ui, cx))
                .collect::<Vec<_>>()
        }),
    );
    let info = Page::Services.info(s.language, s.mode);
    let head = v_flex()
        .gap_4()
        .child(page_header_with(
            info.title,
            s.explain.pick(texts.subtitle),
            button(
                "services-plan",
                crate::i18n::service_plan::TITLE[s.language as usize],
                Some(IconName::SlidersHorizontal),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| plan::open(this, false, cx)),
                ui,
                cx,
            ),
            &p,
        ))
        .child(filters);
    let list = card(&p)
        .flex_1()
        .min_h(size_px(LIST_MIN_HEIGHT))
        .gap_2()
        .child(titles)
        .children(empty)
        .child(fast_list("services", rows, &app.services.scroll));
    let page = v_flex()
        .p_7()
        .gap_4()
        .child(head.flex_shrink_0())
        .child(list);
    list_page("services-page", page, &ui.scroll)
}

fn service_row(app: &AflaApp, at: usize, ui: &Ui, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    let p = ui.p;
    let texts = &tools(cx).services;
    let service = app
        .services
        .list
        .as_ref()?
        .get(*app.services.shown.get(at)?)?;
    let columns = app.columns_that_fit(cx);
    let name = service.name.clone();
    let detail = if service.description.is_empty() {
        service.name.clone()
    } else {
        service.description.clone()
    };
    let (state, color) = if service.running {
        (texts.running, p.green_text)
    } else {
        (texts.stopped, p.dim)
    };
    let owner = if service.windows {
        "Windows".to_string()
    } else if service.company.is_empty() {
        texts.owners[2].to_string()
    } else {
        service.company.clone()
    };
    Some(
        h_flex()
            .id(("service", at))
            .role(Role::Button)
            .aria_label(service.title.clone())
            .w_full()
            .h(row_height(&p))
            .px_4()
            .gap_4()
            .items_center()
            .border_t_1()
            .border_color(p.border)
            .cursor_pointer()
            .hover(|row| row.bg(p.raised))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.services.open = Some(name.clone());
                this.services.picked = None;
                this.services.ask = None;
                cx.notify();
            }))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .text_sm()
                                    .text_color(p.text)
                                    .child(service.title.clone()),
                            )
                            .when(is_essential(&service.name), |row| {
                                row.child(badge(texts.essential, Tone::Neutral, &p))
                            })
                            .when(app.services.originals.contains_key(&service.name), |row| {
                                row.child(badge(texts.changed, Tone::Accent, &p))
                            }),
                    )
                    .child(div().text_xs().text_color(p.dim).truncate().child(detail)),
            )
            .child(cell(state, STATE_COLUMN).text_color(color))
            .when(columns > 2, |row| {
                row.child(cell(start_name(texts, service.start), START_COLUMN).text_color(p.text))
            })
            .when(columns > 3, |row| {
                row.child(cell(owner, OWNER_COLUMN).text_color(p.muted))
            })
            .into_any_element(),
    )
}

fn cell(text: impl Into<SharedString>, width: f32) -> Div {
    div()
        .w(size_px(width))
        .flex_shrink_0()
        .text_sm()
        .truncate()
        .child(text.into())
}

/// The dialog of the service that is open.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    if app.services.plan.is_some() {
        return plan::dialog(app, ui, tr, s, cx);
    }
    let p = ui.p;
    let texts = &tools(cx).services;
    let list = app.services.list.as_ref()?;
    let open = app.services.open.as_ref()?;
    let service = list.iter().find(|service| &service.name == open)?;
    let essential = is_essential(&service.name);
    // Those that need it, by the names Windows shows.
    let needing: Vec<&Service> = list
        .iter()
        .filter(|other| {
            other
                .needs
                .iter()
                .any(|name| name.eq_ignore_ascii_case(&service.name))
        })
        .collect();
    let titles = |names: &[String]| {
        names
            .iter()
            .map(|name| {
                list.iter()
                    .find(|other| other.name.eq_ignore_ascii_case(name))
                    .map_or(name.as_str(), |other| other.title.as_str())
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let line = |label: &'static str, value: String| {
        (!value.is_empty()).then(|| {
            v_flex()
                .gap_1()
                .child(eyebrow(label, &p))
                .child(div().text_sm().text_color(p.text).child(value))
        })
    };
    let description = if service.description.is_empty() {
        texts.no_description.to_string()
    } else {
        service.description.clone()
    };
    let source = (!service.description.is_empty()).then(|| {
        let source = if service.windows {
            texts.source_windows
        } else {
            texts.source_other
        };
        let maker = if service.company.is_empty() {
            "?"
        } else {
            &service.company
        };
        div()
            .text_xs()
            .text_color(p.dim)
            .child(format!("{source} {maker}"))
    });
    let needed: Vec<String> = needing.iter().map(|other| other.title.clone()).collect();
    let picked = app.services.picked.unwrap_or(service.start);
    let choices = StartKind::ALL
        .map(|kind| (kind, start_name(texts, kind).into(), start_icon(kind)))
        .to_vec();
    let host = cx.entity();
    let start = v_flex()
        .gap_2()
        .child(eyebrow(texts.start_title, &p))
        .child(h_flex().child(segmented_with_icons(
            "service-start",
            choices,
            picked,
            ui,
            cx,
            {
                move |kind, cx| {
                    host.update(cx, |this, cx| {
                        this.services.picked = Some(kind);
                        this.services.ask = None;
                        cx.notify();
                    });
                }
            },
        )))
        .child(body_text(s.explain.pick(texts.start_text), &p));
    let original = app.services.originals.get(&service.name).map(|kind| {
        div().text_sm().text_color(p.muted).child(format!(
            "{} {}",
            texts.original,
            start_name(texts, *kind)
        ))
    });
    let (name, title) = (service.name.clone(), service.title.clone());
    let mut actions = h_flex().flex_wrap().gap_2().justify_end();
    let mut warning = None;
    if app.services.busy {
        actions = actions.child(body_text(texts.working, &p));
    } else if let Some(ask) = app.services.ask {
        let mut text = String::new();
        if essential {
            text.push_str(texts.essential_warning);
        }
        let stopping: Vec<&str> = needing
            .iter()
            .filter(|other| other.running)
            .map(|other| other.title.as_str())
            .collect();
        if ask == Ask::Stop && !stopping.is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }
            text.push_str(&format!("{} {}.", texts.stops_too, stopping.join(", ")));
        }
        warning = Some(
            div()
                .p_3()
                .rounded(px(R_CONTROL))
                .bg(p.danger.opacity(0.10))
                .border_1()
                .border_color(p.danger.opacity(0.35))
                .text_sm()
                .text_color(p.text)
                .child(text),
        );
        let yes = match ask {
            _ if essential => texts.essential_yes,
            Ask::Start(_) => texts.apply,
            Ask::Stop => texts.stop_yes,
        };
        actions = actions
            .child(button(
                "service-no",
                tr.cancel,
                None,
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.services.ask = None;
                    cx.notify();
                }),
                ui,
                cx,
            ))
            .child(button(
                "service-yes",
                yes,
                Some(IconName::Check),
                ButtonKind::Danger,
                cx.listener(move |this, _: &ClickEvent, _, cx| match ask {
                    Ask::Start(kind) => set_start(this, &name, title.clone(), Some(kind), cx),
                    Ask::Stop => run(this, &name, title.clone(), false, cx),
                }),
                ui,
                cx,
            ));
    } else {
        if original.is_some() {
            let (name, title) = (name.clone(), title.clone());
            actions = actions.child(button(
                "service-restore",
                texts.restore,
                Some(IconName::RotateCcw),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    set_start(this, &name, title.clone(), None, cx)
                }),
                ui,
                cx,
            ));
        }
        let running = service.running;
        // Windows refuses to start a disabled service.
        if running || service.start != StartKind::Disabled {
            let (name, title) = (name.clone(), title.clone());
            let ask = essential || needing.iter().any(|other| other.running);
            let (label, icon) = if running {
                (texts.stop_now, IconName::Square)
            } else {
                (texts.start_now, IconName::Play)
            };
            actions = actions.child(button(
                "service-run",
                label,
                Some(icon),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if running && ask {
                        this.services.ask = Some(Ask::Stop);
                        cx.notify();
                    } else {
                        run(this, &name, title.clone(), !running, cx);
                    }
                }),
                ui,
                cx,
            ));
        }
        if picked != service.start {
            actions = actions.child(button(
                "service-apply",
                texts.apply,
                Some(IconName::Check),
                ButtonKind::Primary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if essential {
                        this.services.ask = Some(Ask::Start(picked));
                        cx.notify();
                    } else {
                        set_start(this, &name, title.clone(), Some(picked), cx);
                    }
                }),
                ui,
                cx,
            ));
        }
    }
    let close = |this: &mut AflaApp, cx: &mut Context<AflaApp>| {
        this.services.ask = None;
        this.services.close_dialog();
        cx.notify();
    };
    let close_button = icon_button(
        "service-close",
        IconName::X,
        tr.close,
        34.,
        p.surface,
        Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
            close(this, cx)
        }))),
        ui,
        cx,
    );
    let badges = h_flex()
        .gap_2()
        .child(if service.running {
            badge(texts.running, Tone::Success, &p)
        } else {
            badge(texts.stopped, Tone::Neutral, &p)
        })
        .when(essential, |row| {
            row.child(badge(texts.essential, Tone::Accent, &p))
        });
    let body = v_flex()
        .id("service-body")
        .flex_1()
        .min_h_0()
        .gap_4()
        .child(
            v_flex()
                .gap_1()
                .child(body_text(description, &p))
                .children(source),
        )
        .child(start)
        .children(original)
        .children(line(texts.key_name, service.name.clone()))
        .children(line(texts.command, service.command.clone()))
        .children(line(texts.account, service.account.clone()))
        .children(line(texts.needs, titles(&service.needs)))
        .children(line(texts.needed_by, needed.join(", ")))
        .child(body_text(s.explain.pick(texts.undo_text), &p));
    let panel = card(&p)
        .id("service-dialog")
        .role(Role::Dialog)
        .w(size_px(640.))
        .max_w(relative(0.92))
        .max_h(relative(0.88))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Cog, p.accent, 40., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .gap_1()
                        .child(section_title(service.title.clone()))
                        .child(badges),
                )
                .child(close_button),
        )
        .child(crate::app::scroll_area("service-body", body))
        .children(warning)
        .child(actions);
    Some(crate::app::modal(
        "service-backdrop",
        panel,
        cx.listener(move |this, _: &ClickEvent, _, cx| close(this, cx)),
    ))
}
