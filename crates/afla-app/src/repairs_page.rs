//! Repairs (PRD §6.10): Windows' own fixes, one at a time. The resident runs
//! those that need the administrator (Pro), the window the other two.

use std::collections::HashMap;

use afla_core::log::LogTag;
use afla_core::repairs::{Repair, RepairGroup, RepairOutcome, RepairReport};
use afla_core::settings::{Settings, UiMode};
use afla_system::resident::serde_json;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::i18n::tools::tools;
use crate::pages::Page;
use crate::resident_link::TweakError;
use crate::settings_store;
use crate::widgets::*;

/// How the last repair of a kind went: its text, and whether all is well.
type Ended = (String, bool);

/// The page's state while the app runs.
#[derive(Default)]
pub struct RepairsState {
    running: Option<Repair>,
    /// The one whose consequences the dialog asks to accept.
    ask: Option<Repair>,
    results: HashMap<Repair, Ended>,
    /// A hosts file with names was kept and can come back.
    hosts_kept: bool,
    /// `refresh` ran since the page opened.
    pub asked: bool,
}

impl RepairsState {
    fn refresh(&mut self) {
        self.asked = true;
        let kit = afla_system::recovery::kit_dir();
        self.hosts_kept = afla_system::repairs::kept_hosts(&kit).is_some();
        // Development builds only: AFLA_DEV_REPAIR=<key> opens its dialog.
        self.ask = crate::app::dev_env("AFLA_DEV_REPAIR").and_then(|key| Repair::from_key(&key));
    }

    /// False when nothing was open.
    pub fn close_dialog(&mut self) -> bool {
        self.ask.take().is_some()
    }
}

fn icon(repair: Repair) -> IconName {
    match repair {
        Repair::Sfc => IconName::FileText,
        Repair::Dism => IconName::Layers,
        Repair::Wmi => IconName::DatabaseBackup,
        Repair::Defender => IconName::Shield,
        Repair::Search => IconName::Search,
        Repair::IconCache => IconName::LayoutGrid,
        Repair::Store => IconName::Package,
        Repair::Dns => IconName::Globe,
        Repair::Hosts => IconName::FileText,
        Repair::TcpIp => IconName::Share2,
        Repair::NetworkCards => IconName::Wifi,
        Repair::Spooler => IconName::Printer,
        Repair::Bluetooth => IconName::Bluetooth,
        Repair::Audio => IconName::Volume2,
    }
}

/// What the user reads when a repair ends.
fn outcome_text(repair: Repair, undo: bool, report: RepairReport, cx: &App) -> String {
    let texts = tools(cx);
    let mut text = if undo {
        texts.repairs.undone.to_string()
    } else {
        texts.repairs.outcomes[report.outcome as usize].to_string()
    };
    if report.restore_point == Some(false) {
        text.push_str(&format!(" ({})", texts.services.no_point));
    }
    text.push('.');
    if repair == Repair::Sfc && report.outcome == RepairOutcome::NotRepaired {
        text.push_str(&format!(" {}", texts.repairs.sfc_next));
    }
    if report.restart {
        text.push_str(&format!(" {}", texts.repairs.restart));
    }
    text
}

fn start(app: &mut AflaApp, repair: Repair, undo: bool, cx: &mut Context<AflaApp>) {
    if app.repairs.running.is_some() {
        return;
    }
    app.repairs.ask = None;
    app.repairs.running = Some(repair);
    app.repairs.results.remove(&repair);
    cx.notify();
    let title = tools(cx).repairs.of(repair).title;
    let work: Task<Result<RepairReport, TweakError>> = if repair.needs_admin() {
        let job = crate::resident_link::repair(cx, repair, title, undo);
        cx.background_executor().spawn(async move {
            let reply = job.answer.await.unwrap_or(Err(TweakError::NoResident))?;
            serde_json::from_value(reply["report"].clone())
                .map_err(|error| TweakError::Failed(error.to_string()))
        })
    } else {
        cx.background_executor().spawn(async move {
            afla_system::repairs::run_as_user(repair).map_err(TweakError::Failed)
        })
    };
    cx.spawn(async move |this, cx| {
        let result = work.await;
        let _ = this.update(cx, |this, cx| {
            this.repairs.running = None;
            this.repairs.refresh();
            let (text, well) = match result {
                Ok(report) => (
                    outcome_text(repair, undo, report, cx),
                    report.outcome != RepairOutcome::NotRepaired,
                ),
                Err(error) => {
                    let error = crate::resident_link::error_text(cx, error);
                    (format!("{}: {error}", tools(cx).repairs.failed), false)
                }
            };
            let notice = format!("{title}: {text}");
            if well {
                settings_store::set_notice_in(cx, LogTag::Windows, notice, true);
            } else {
                settings_store::set_failure_in(cx, LogTag::Windows, notice);
            }
            this.repairs.results.insert(repair, (text, well));
            cx.notify();
        });
    })
    .detach();
}

pub fn render(app: &mut AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> AnyElement {
    if !app.repairs.asked {
        app.repairs.refresh();
    }
    let app = &*app;
    let p = ui.p;
    let texts = &tools(cx).repairs;
    let info = Page::Repairs.info(s.language, s.mode);
    let mut blocks =
        vec![page_header(info.title, s.explain.pick(texts.subtitle), &p).into_any_element()];
    if app.repairs.running.is_some() {
        blocks.push(body_text(texts.wait, &p).into_any_element());
    }
    for (group, name) in RepairGroup::ALL.into_iter().zip(texts.groups) {
        // Changes that need the administrator are for Pro (PRD §6.1).
        let rows: Vec<AnyElement> = Repair::ALL
            .into_iter()
            .filter(|repair| repair.group() == group)
            .filter(|repair| s.mode == UiMode::Pro || !repair.needs_admin())
            .enumerate()
            .map(|(at, repair)| {
                row(app, repair, ui, s, cx)
                    .when(at > 0, |row| row.border_t_1())
                    .into_any_element()
            })
            .collect();
        if !rows.is_empty() {
            blocks.push(
                v_flex()
                    .gap_2()
                    .child(eyebrow(name, &p))
                    .child(card(&p).p_0().gap_0().children(rows))
                    .into_any_element(),
            );
        }
    }
    page("repairs", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

fn row(app: &AflaApp, repair: Repair, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let texts = &tools(cx).repairs;
    let text = texts.of(repair);
    let state = &app.repairs;
    let status = if state.running == Some(repair) {
        let text = match repair {
            Repair::Sfc | Repair::Dism => texts.running_long,
            _ => texts.running,
        };
        Some((text.to_string(), p.text))
    } else {
        state.results.get(&repair).map(|(text, well)| {
            let color = if *well { p.green_text } else { p.red_text };
            (text.clone(), color)
        })
    };
    let mut actions = h_flex().flex_shrink_0().gap_2();
    if state.running.is_none() {
        if repair == Repair::Hosts && state.hosts_kept {
            actions = actions.child(small_button(
                "repair-hosts-undo",
                texts.undo_hosts,
                Some(IconName::RotateCcw),
                ButtonKind::Ghost,
                cx.listener(move |this, _: &ClickEvent, _, cx| start(this, repair, true, cx)),
                ui,
                cx,
            ));
        }
        let asks = text.warning.is_some();
        actions = actions.child(small_button(
            format!("repair-{}", repair.key()),
            texts.go,
            Some(IconName::Wrench),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                if asks {
                    this.repairs.ask = Some(repair);
                    cx.notify();
                } else {
                    start(this, repair, false, cx);
                }
            }),
            ui,
            cx,
        ));
    }
    h_flex()
        .px_5()
        .py_4()
        .gap_4()
        .items_center()
        .border_color(p.border)
        .child(icon_badge(icon(repair), p.red, 40., &p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(text.title))
                .child(body_text(s.explain.pick(text.what), &p))
                .children(
                    status.map(|(text, color)| div().text_sm().text_color(color).child(text)),
                ),
        )
        .child(actions)
}

/// What a repair takes away, before it starts.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let repair = app.repairs.ask?;
    let texts = &tools(cx).repairs;
    let text = texts.of(repair);
    let close = |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        this.repairs.close_dialog();
        cx.notify();
    };
    let panel = card(&p)
        .id("repair-dialog")
        .role(Role::Dialog)
        .w(size_px(520.))
        .max_w(relative(0.92))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(icon(repair), p.red, 40., &p))
                .child(section_title(text.title)),
        )
        .children(text.warning.map(|warning| body_text(warning, &p)))
        .child(
            h_flex()
                .gap_2()
                .justify_end()
                .child(button(
                    "repair-no",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(close),
                    ui,
                    cx,
                ))
                .child(button(
                    "repair-yes",
                    texts.yes,
                    Some(IconName::Wrench),
                    ButtonKind::Danger,
                    cx.listener(move |this, _: &ClickEvent, _, cx| start(this, repair, false, cx)),
                    ui,
                    cx,
                )),
        );
    Some(crate::app::modal(
        "repair-backdrop",
        panel,
        cx.listener(close),
    ))
}
