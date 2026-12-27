//! A measurement of Live monitor made while an app is open: its card on the
//! page, its dialog, and what happens when the app opens or closes and when
//! the shortcut is pressed. The rules are in `afla_core::app_measure`.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use afla_core::app_measure::{
    Cap, Course, End, HOLDS, LASTS, Limit, Plan, Seen, Stage, Step, WAITS, Watched,
};
use afla_core::input::Key;
use afla_core::macros::Trigger;
use afla_core::monitor::{Measurement, Reading};
use afla_core::settings::Settings;
use afla_system::app_watch::{self, AppWatch};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::i18n::app_measure as text;
use crate::input_page::picker::{self, For, Found};
use crate::input_page::reel::{self, Back, Look, Target};
use crate::input_page::{self, Hearing};
use crate::monitor::Monitor;
use crate::monitor_page::{clock, span};
use crate::settings_store;
use crate::switch::switch;
use crate::theme::Palette;
use crate::widgets::*;

/// The keys of a new shortcut are still down when it starts to work, and
/// Windows repeats them after a second at most: that isn't a press.
const STILL_DOWN: f64 = 1.5;

/// A number of the plan, turned with a reel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Number {
    Wait,
    Lasts,
    Hold,
    Cap(Cap),
}

impl Number {
    fn of(self, plan: &Plan) -> u32 {
        match self {
            Self::Wait => plan.wait,
            Self::Lasts => plan.seconds,
            Self::Hold => plan.hold,
            Self::Cap(cap) => plan.limit(cap).at,
        }
    }
}

/// The plan, and how it is going.
pub struct Follow {
    pub plan: Plan,
    pub course: Course,
    /// The app of the measurement on the page, when it was made with one.
    pub app: Option<String>,
    /// The dialog is open.
    open: bool,
    watch: Option<AppWatch>,
    /// Tells a watch from the ones before it.
    turn: u32,
    /// When it started.
    armed: f64,
    since: Instant,
}

impl Follow {
    pub fn new() -> Self {
        Self {
            plan: settings_store::measure_plan(),
            course: Course::default(),
            app: None,
            open: false,
            watch: None,
            turn: 0,
            armed: 0.,
            since: Instant::now(),
        }
    }

    fn now(&self) -> f64 {
        self.since.elapsed().as_secs_f64()
    }

    fn app_name(&self) -> String {
        (self.plan.app.as_ref()).map_or_else(String::new, |app| app.name.clone())
    }
}

/// "Ctrl + Alt + F11", as the keyboard in use writes it.
fn key_name(key: Trigger, cx: &App) -> String {
    let s = settings_store::settings(cx);
    input_page::trigger_name(key, s.board, s.language as usize)
}

fn why(end: End, at: usize) -> String {
    let said = text::why(end)[at];
    match end {
        End::Over(cap, value) => said.replace("{value}", &cap.unit().text(value.into())),
        _ => said.to_string(),
    }
}

impl Monitor {
    /// Something goes on without the page: the window's X only hides it.
    pub fn goes_on(&self) -> bool {
        self.measuring() || self.follow.plan.on
    }

    /// Watches the app and the shortcut as the plan says now.
    pub fn arm(&mut self, cx: &mut Context<Self>) {
        let follow = &mut self.follow;
        // The old one first: its shortcut has to be free.
        follow.watch = None;
        follow.turn += 1;
        follow.armed = follow.now();
        follow.course.taken = false;
        // After one that ended, another starts only when the app opens again.
        if !matches!(follow.course.stage, Stage::Measuring | Stage::Done(_)) {
            follow.course = Course::default();
        }
        let plan = &follow.plan;
        let Some(app) = plan.app.clone().filter(|_| plan.on) else {
            return;
        };
        let (say, mut said) = mpsc::unbounded();
        follow.watch = AppWatch::start(app, plan.key, move |seen| {
            let _ = say.unbounded_send(seen);
        });
        let turn = follow.turn;
        cx.spawn(async move |this, cx| {
            while let Some(seen) = said.next().await {
                let heard = this.update(cx, |monitor, cx| {
                    if monitor.follow.turn == turn {
                        monitor.hear(seen, cx);
                    }
                });
                if heard.is_err() {
                    break;
                }
            }
        })
        .detach();
    }

    fn hear(&mut self, seen: Seen, cx: &mut Context<Self>) {
        let follow = &mut self.follow;
        let now = follow.now();
        // The key is being chosen.
        let chosen_now = now - follow.armed < STILL_DOWN || afla_system::input::listening();
        if seen == Seen::Pressed && chosen_now {
            return;
        }
        let step = follow.course.hear(seen, &follow.plan, now);
        cx.notify();
        if let (Seen::Opened, Stage::Soon(at)) = (seen, follow.course.stage) {
            let turn = follow.turn;
            cx.spawn(async move |this, cx| {
                let left = Duration::from_secs_f64((at - now).max(0.) + 0.05);
                cx.background_executor().timer(left).await;
                let _ = this.update(cx, |monitor, cx| {
                    let follow = &mut monitor.follow;
                    if follow.turn == turn {
                        let step = follow.course.due(follow.now());
                        monitor.take(step, false, cx);
                    }
                });
            })
            .detach();
        }
        self.take(step, seen == Seen::Pressed, cx);
    }

    /// Does what the plan asks for now, and tells it: the user is in the app.
    fn take(&mut self, step: Option<Step>, by_key: bool, cx: &mut Context<Self>) {
        let Some(step) = step else { return };
        cx.notify();
        let at = crate::i18n::at(cx);
        let app = self.follow.app_name();
        let key = || key_name(self.follow.plan.key, cx);
        let (title, said) = match step {
            Step::Start => {
                let said = text::STARTED_NOTICE_TEXT[at].replace("{key}", &key());
                self.measured = Measurement::lasting(self.follow.plan.longest());
                self.follow.app = Some(app.clone());
                (text::STARTED_NOTICE, said)
            }
            Step::Stop(end) => {
                self.measured.stop();
                let said = text::ENDED_NOTICE_TEXT[at]
                    .replace("{time}", &clock(self.measured.elapsed()))
                    .replace("{why}", &why(end, at));
                (text::ENDED_NOTICE, said)
            }
            Step::NotOpen => (
                text::NOT_OPEN_NOTICE,
                text::NOT_OPEN_NOTICE_TEXT[at].to_string(),
            ),
        };
        self.watch_again();
        if by_key {
            app_watch::beep(step != Step::NotOpen);
        }
        // Opening the app is enough to know that it starts.
        if by_key || step != Step::Start {
            let said = said.replace("{app}", &app);
            crate::schedule::windows_notice(cx, title[at].into(), said);
        }
    }

    /// After a reading; true when the plan's measurement is the one going on.
    pub fn follow_reading(
        &mut self,
        values: &Reading,
        time_is_up: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let follow = &mut self.follow;
        if follow.course.stage != Stage::Measuring {
            return false;
        }
        let step = if time_is_up {
            Some(follow.course.stop(End::Time))
        } else {
            let now = follow.now();
            follow.course.read(values, &follow.plan, now)
        };
        self.take(step, false, cx);
        true
    }

    /// Starts to count from here, by hand.
    pub fn measure(&mut self, new: Measurement) {
        self.measured = new;
        self.follow.app = None;
        if matches!(self.follow.course.stage, Stage::Done(_)) {
            self.follow.course.stage = Stage::Waiting;
        }
        self.watch_again();
    }

    /// Ends the measurement by hand; its values stay.
    pub fn stop_measuring(&mut self) {
        if self.follow.course.stage == Stage::Measuring {
            self.follow.course.stop(End::Hand);
        }
        self.measured.stop();
        self.watch_again();
    }
}

/// Changes the plan, keeps it and follows it.
fn change(app: &mut AflaApp, edit: impl FnOnce(&mut Plan), cx: &mut Context<AflaApp>) {
    let failed = app.monitor.update(cx, |monitor, cx| {
        let before = monitor.follow.plan.clone();
        edit(&mut monitor.follow.plan);
        let now = &monitor.follow.plan;
        if *now == before {
            return None;
        }
        let failed = settings_store::save_measure_plan(now).err();
        let another = (now.on, &now.app) != (before.on, &before.app);
        let waits = matches!(monitor.follow.course.stage, Stage::Soon(_));
        let again = another
            || (now.by_key, now.key) != (before.by_key, before.key)
            || waits && now.wait != before.wait;
        if another {
            if monitor.follow.course.stage == Stage::Measuring {
                monitor.stop_measuring();
            }
            monitor.follow.course = Course::default();
        }
        // Development builds only: a made-up page watches nothing.
        if again && crate::app::dev_env("AFLA_DEV_MEASURE").is_none() {
            monitor.arm(cx);
        }
        failed
    });
    if let Some(error) = failed {
        settings_store::set_failure_in(cx, afla_core::log::LogTag::App, error);
    }
    cx.notify();
}

fn turn(app: &mut AflaApp, on: bool, cx: &mut Context<AflaApp>) {
    let log = if on { text::ON_LOG } else { text::OFF_LOG }[crate::i18n::at(cx)];
    crate::logs::info(cx, afla_core::log::LogTag::App, log.to_string());
    change(app, |plan| plan.on = on, cx);
}

/// The app chosen in the list.
pub fn aim(app: &mut AflaApp, found: Found, cx: &mut Context<AflaApp>) {
    let watched = Watched {
        name: found.name,
        file: found.file,
        folder: found.folder,
    };
    change(app, |plan| plan.app = Some(watched), cx);
}

/// A key pressed while the dialog waits for the shortcut; true when it is one.
pub fn hear(app: &mut AflaApp, key: Key, held: &BTreeSet<Key>, cx: &mut Context<AflaApp>) -> bool {
    let Some(trigger) = Trigger::pressed(key, held) else {
        return false;
    };
    if let Some(problem) = trigger.problem() {
        let said = crate::i18n::input::problem(problem)[crate::i18n::at(cx)];
        settings_store::show_notice(cx, said.into(), false);
        return false;
    }
    change(app, |plan| plan.key = trigger, cx);
    true
}

/// Another value for a number of the plan, with the way back.
pub fn set(app: &mut AflaApp, number: Number, value: u32, back: bool, cx: &mut Context<AflaApp>) {
    let before = number.of(&app.monitor.read(cx).follow.plan);
    if before == value {
        return;
    }
    if !back {
        let what = name_of(number)[crate::i18n::at(cx)];
        let target = Some(Target::Measure(number));
        reel::remember(what, target, Back::Measure(number, before), cx);
    }
    change(
        app,
        |plan| match number {
            Number::Wait => plan.wait = value,
            Number::Lasts => plan.seconds = value,
            Number::Hold => plan.hold = value,
            Number::Cap(cap) => {
                let on = plan.limit(cap).on;
                plan.limits.insert(cap, Limit { on, at: value });
            }
        },
        cx,
    );
}

fn name_of(number: Number) -> crate::i18n::Both {
    match number {
        Number::Wait => text::WAIT,
        Number::Lasts => text::LASTS,
        Number::Hold => text::HOLD,
        Number::Cap(cap) => text::cap(cap),
    }
}

/// Opens or closes the dialog; the page's lists and tests end with it.
pub fn show(app: &mut AflaApp, open: bool, cx: &mut Context<AflaApp>) {
    app.input.leave();
    app.monitor
        .update(cx, |monitor, _| monitor.follow.open = open);
    cx.notify();
}

/// Closes the list of the apps or the dialog; false when nothing was open.
pub fn close(app: &mut AflaApp, cx: &mut Context<AflaApp>) -> bool {
    if app.input.close_dialog() {
        return true;
    }
    let open = app.monitor.read(cx).follow.open;
    if open {
        show(app, false, cx);
    }
    open
}

/// How the plan is going, in a line.
fn said(monitor: &Monitor, at: usize, cx: &App) -> String {
    let Follow {
        plan, course, app, ..
    } = &monitor.follow;
    let Some(watched) = &plan.app else {
        return text::ABOUT[at].into();
    };
    let key = key_name(plan.key, cx);
    let said = match course.stage {
        Stage::Done(end) => text::ENDED[at]
            .replace("{time}", &clock(monitor.measured.elapsed()))
            .replace("{why}", &why(end, at)),
        _ if !plan.on => {
            let start = match (plan.by_key, plan.wait) {
                (true, _) => text::PLAN_KEY[at].to_string(),
                (false, 0) => text::PLAN_AT_ONCE[at].to_string(),
                (false, wait) => text::PLAN_LATER[at].replace("{time}", &span(wait)),
            };
            let length = if plan.timed {
                text::PLAN_TIMED[at].replace("{time}", &span(plan.seconds))
            } else {
                text::PLAN_WHILE_OPEN[at].to_string()
            };
            (text::PLAN[at].replace("{start}", &start)).replace("{length}", &length)
        }
        Stage::Measuring => text::MEASURING[at].into(),
        Stage::Soon(when) => {
            let left = (when - monitor.follow.now()).max(0.).ceil();
            text::SOON[at].replace("{time}", &clock(left))
        }
        Stage::Waiting if course.open => text::PRESS[at].into(),
        Stage::Waiting if !plan.by_key => text::WAITING[at].into(),
        Stage::Waiting => text::WAITING_KEY[at].into(),
    };
    // The one measured, also after another was chosen.
    let name = match course.stage {
        Stage::Done(_) => app.as_ref().unwrap_or(&watched.name),
        _ => &watched.name,
    };
    said.replace("{key}", &key).replace("{app}", name)
}

fn taken(follow: &Follow, at: usize, p: &Palette, cx: &App) -> Option<Div> {
    follow.course.taken.then(|| {
        let key = key_name(follow.plan.key, cx);
        attention(text::KEY_TAKEN[at].replace("{key}", &key), p)
    })
}

/// The card of the Live monitor page.
pub fn page_card(app: &AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let (words, on, has_app, taken) = {
        let monitor = app.monitor.read(cx);
        let follow = &monitor.follow;
        (
            said(monitor, at, cx),
            follow.plan.on,
            follow.plan.app.is_some(),
            taken(follow, at, &p, cx),
        )
    };
    let set_up = button(
        "measure-set",
        if has_app { text::SET } else { text::CHOOSE_APP }[at],
        Some(IconName::SlidersHorizontal),
        ButtonKind::Secondary,
        cx.listener(move |this, _: &ClickEvent, window, cx| {
            show(this, true, cx);
            // The list is the first thing needed.
            if !has_app {
                picker::toggle(this, For::Measure, window, cx);
            }
        }),
        ui,
        cx,
    );
    let toggle = has_app.then(|| {
        switch(
            "measure-on",
            on,
            move |this, _, cx| turn(this, !on, cx),
            ui,
            cx,
        )
    });
    card(&p)
        .child(
            headline(IconName::Gamepad2, text::TITLE[at], words, &p).child(
                h_flex()
                    .gap_4()
                    .items_center()
                    .child(set_up)
                    .children(toggle),
            ),
        )
        .children(taken)
}

/// A number of the plan with its reel.
fn number(
    which: Number,
    plan: &Plan,
    values: Vec<u32>,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let show: &dyn Fn(u32) -> String = match which {
        Number::Wait => &|value| match value {
            0 => text::AT_ONCE[at].into(),
            _ => span(value),
        },
        Number::Lasts | Number::Hold => &span,
        Number::Cap(cap) => &move |value| cap.unit().text(value.into()),
    };
    let look = Look {
        name: name_of(which)[at],
        values,
        now: which.of(plan),
        exact: matches!(which, Number::Cap(_)),
        show,
    };
    reel::render(Target::Measure(which), look, ui, at, window, cx)
}

/// The app to follow, and the list to choose another.
fn which_app(
    app: &AflaApp,
    plan: &Plan,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let mark = plan.app.as_ref().map(|one| {
        crate::app_icons::want([(one.file.clone(), one.name.clone())], cx);
        picker::icon(&one.file, IconName::AppWindow, 34., &p, cx)
    });
    let name = (plan.app.as_ref()).map_or(text::NO_APP[at].into(), |app| app.name.clone());
    let choose = small_button(
        "measure-app",
        match plan.app {
            Some(_) => crate::i18n::input::OTHER_PROGRAM,
            None => crate::i18n::input::PROGRAM_CHOOSE,
        }[at],
        Some(IconName::AppWindow),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, window, cx| {
            picker::toggle(this, For::Measure, window, cx);
        }),
        ui,
        cx,
    );
    v_flex()
        .gap_3()
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(mark.unwrap_or_else(|| {
                    icon_badge(IconName::AppWindow, p.accent, 34., &p).into_any_element()
                }))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(size_px(200.))
                        .child(div().text_xs().text_color(p.muted).child(text::APP[at]))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(name)),
                )
                .child(choose),
        )
        .children(picker::render(app, For::Measure, ui, at, window, cx))
}

/// What stops the measurement before its end.
fn limits(
    app: &AflaApp,
    plan: &Plan,
    ui: &Ui,
    s: Settings,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let at = s.language as usize;
    let there: Vec<bool> = {
        let recent = &app.monitor.read(cx).recent;
        let is_there = |cap: Cap| recent.is_empty() || recent.sensors().any(|one| cap.is_of(one));
        Cap::ALL.into_iter().map(is_there).collect()
    };
    let rows: Vec<Div> = (Cap::ALL.into_iter().zip(there))
        .map(|(cap, there)| {
            let limit = plan.limit(cap);
            let key = SharedString::from(format!("measure-{cap:?}"));
            let toggle = switch(
                key,
                limit.on,
                move |this, _, cx| {
                    let on = !limit.on;
                    let edit = |plan: &mut Plan| {
                        plan.limits.insert(cap, Limit { on, ..limit });
                    };
                    change(this, edit, cx);
                },
                ui,
                cx,
            );
            let side = h_flex()
                .min_h(size_px(34.))
                .gap_4()
                .items_center()
                .children(limit.on.then(|| {
                    let which = Number::Cap(cap);
                    number(which, plan, cap.values(), ui, at, window, cx)
                }))
                .child(toggle);
            let note = match (there, cap) {
                (true, _) => "",
                (false, Cap::CpuHeat) if !s.core_temps => text::NO_HEAT[at],
                (false, _) => text::NO_SENSOR[at],
            };
            let icon = match cap {
                Cap::CpuHeat | Cap::GpuHeat => IconName::Thermometer,
                Cap::CpuUse => IconName::Cpu,
                Cap::GpuUse => IconName::Gpu,
            };
            reel::row(icon, text::cap(cap)[at], note, side, &p)
        })
        .collect();
    let any = Cap::ALL.into_iter().any(|cap| plan.limit(cap).on);
    let hold = any.then(|| {
        let turned = number(Number::Hold, plan, HOLDS.to_vec(), ui, at, window, cx);
        let (name, note) = (text::HOLD[at], text::HOLD_TEXT[at]);
        reel::row(IconName::Hourglass, name, note, turned, &p)
    });
    v_flex()
        .gap_3()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::LIMITS[at]),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(text::LIMITS_TEXT[at]),
                ),
        )
        .children(rows)
        .children(hold)
}

pub fn dialog(
    app: &AflaApp,
    window: &mut Window,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let at = s.language as usize;
    let (plan, taken) = {
        let follow = &app.monitor.read(cx).follow;
        if !follow.open {
            return None;
        }
        (follow.plan.clone(), taken(follow, at, &p, cx))
    };
    let this = cx.entity();
    let starts = [false, true].into_iter().zip(text::STARTS);
    let starts = segmented(
        "measure-start",
        starts
            .map(|(by_key, name)| (by_key, name[at].into()))
            .collect(),
        plan.by_key,
        ui,
        cx,
        {
            let this = this.clone();
            move |by_key, cx| {
                this.update(cx, |this, cx| change(this, |plan| plan.by_key = by_key, cx))
            }
        },
    );
    let lengths = [false, true].into_iter().zip(text::LENGTHS);
    let lengths = segmented(
        "measure-length",
        lengths
            .map(|(timed, name)| (timed, name[at].into()))
            .collect(),
        plan.timed,
        ui,
        cx,
        move |timed, cx| this.update(cx, |this, cx| change(this, |plan| plan.timed = timed, cx)),
    );
    let wait = (!plan.by_key).then(|| {
        let turned = number(Number::Wait, &plan, WAITS.to_vec(), ui, at, window, cx);
        let (name, note) = (text::WAIT[at], text::WAIT_TEXT[at]);
        reel::row(IconName::Hourglass, name, note, turned, &p)
    });
    let lasts = plan.timed.then(|| {
        let turned = number(Number::Lasts, &plan, LASTS.to_vec(), ui, at, window, cx);
        reel::row(IconName::Timer, text::LASTS[at], "", turned, &p)
    });
    let hearing = app.input.hears(Hearing::Measure);
    let key = if hearing {
        input_page::stop_button(ui, at, cx)
    } else {
        small_button(
            "measure-key",
            key_name(plan.key, cx),
            Some(IconName::Keyboard),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, window, cx| {
                input_page::start(this, Hearing::Measure, window, cx);
            }),
            ui,
            cx,
        )
    };
    let key_note = if hearing {
        text::KEY_HEARING
    } else {
        text::KEY_TEXT
    }[at];
    let body = v_flex()
        .gap_6()
        // Clear of the scrollbar.
        .pr_3()
        .child(which_app(app, &plan, ui, at, window, cx))
        .child(
            v_flex()
                .gap_3()
                .child(reel::row(IconName::Play, text::START[at], "", starts, &p))
                .children(wait)
                .child(reel::row(
                    IconName::Keyboard,
                    text::KEY[at],
                    key_note,
                    key,
                    &p,
                ))
                .children(taken)
                .child(reel::row(
                    IconName::Clock,
                    text::LENGTH[at],
                    "",
                    lengths,
                    &p,
                ))
                .children(lasts),
        )
        .child(limits(app, &plan, ui, s, window, cx));
    let shut =
        |this: &mut AflaApp, _: &ClickEvent, window: &mut Window, cx: &mut Context<AflaApp>| {
            show(this, false, cx);
            window.focus(&this.focus, cx);
        };
    let head = headline(IconName::Gamepad2, text::TITLE[at], "", &p).child(icon_button(
        "measure-close",
        IconName::X,
        tr.close,
        34.,
        p.surface,
        Some(Box::new(cx.listener(shut))),
        ui,
        cx,
    ));
    let stays = crate::app::stays_behind(cx);
    let on = plan.on;
    // Nothing to turn on before an app is chosen.
    let main = plan.app.is_some().then(|| {
        button(
            "measure-turn",
            if on { text::TURN_OFF } else { text::TURN_ON }[at],
            Some(if on { IconName::Power } else { IconName::Play }),
            if on {
                ButtonKind::Secondary
            } else {
                ButtonKind::Primary
            },
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                turn(this, !on, cx);
                show(this, false, cx);
            }),
            ui,
            cx,
        )
    });
    let foot = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(
            div()
                .flex_1()
                .min_w(size_px(260.))
                .text_xs()
                .text_color(p.muted)
                .child(
                    if stays {
                        text::BACKGROUND
                    } else {
                        text::FOREGROUND
                    }[at],
                ),
        )
        .child(button(
            "measure-done",
            tr.close,
            None,
            ButtonKind::Secondary,
            cx.listener(shut),
            ui,
            cx,
        ))
        .children(main);
    let panel = crate::details::panel("measure-setup", text::TITLE[at], 750., &p)
        .child(head)
        .child(crate::app::dialog_body("measure-setup-body", body))
        .child(foot);
    Some(crate::app::modal(
        "measure-setup-backdrop",
        panel,
        cx.listener(shut),
    ))
}

/// Development builds only: AFLA_DEV_MEASURE shows the card and the dialog in
/// use. Nothing is watched, kept or measured.
pub fn made_up(monitor: &mut Monitor, what: &str) {
    let follow = &mut monitor.follow;
    follow.plan = Plan {
        on: !matches!(what, "off" | "setup" | "none"),
        app: (what != "none").then(|| Watched {
            name: "Cyberpunk 2077".into(),
            file: r"C:\Games\Cyberpunk 2077".into(),
            folder: true,
        }),
        by_key: matches!(what, "key" | "press" | "taken"),
        timed: what == "setup",
        limits: [(Cap::CpuHeat, 90), (Cap::CpuUse, 100)]
            .map(|(cap, at)| (cap, Limit { on: true, at }))
            .into(),
        ..Plan::default()
    };
    follow.open = matches!(what, "setup" | "none" | "taken");
    follow.course.open = what != "key";
    follow.course.taken = what == "taken";
    follow.course.stage = match what {
        "soon" => Stage::Soon(follow.now() + 25.),
        "measuring" => Stage::Measuring,
        "done" => Stage::Done(End::Over(Cap::CpuHeat, 93)),
        _ => Stage::Waiting,
    };
    if matches!(what, "measuring" | "done") {
        follow.app = Some(follow.app_name());
        monitor.measured = Measurement::lasting(follow.plan.longest());
    }
}
