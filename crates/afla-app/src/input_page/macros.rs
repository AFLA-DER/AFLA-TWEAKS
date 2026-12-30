//! The Macros page: making a macro, changing it and the
//! list. `afla_system::macro_player` plays them.

use std::collections::BTreeSet;
use std::rc::Rc;

use afla_core::macros::{
    Act, Button, MOST_NOTCHES, MOST_TIMES, Macros, Problem, Repeat, SHORTEST_HOLD_MS,
    STARTING_BUTTONS, Target, Trigger, Way, finds,
};
use gpui_kit::component::input::{InputEvent, InputState as Field};

use super::picker::{self, For, Found};
use super::places::{self, click};
use super::reel::{self, Back, Look, Part};
use super::*;

/// The most keys shown while recording: the last ones.
const LAST_KEYS: usize = 60;

/// The macro being made or changed.
pub struct Draft {
    /// Its place in the list; `None` for a new one.
    at: Option<usize>,
    pub one: Macro,
    /// The steps chosen in it.
    pub chosen: BTreeSet<usize>,
    /// The next gesture on the picture is a new place for the chosen steps.
    pub replacing: bool,
    pub view: Option<places::View>,
    name: Entity<Field>,
    /// What is searched among the steps.
    query: Entity<Field>,
    _typed: Subscription,
}

impl Draft {
    pub fn new(
        at: Option<usize>,
        one: Macro,
        window: &mut Window,
        cx: &mut Context<AflaApp>,
    ) -> Self {
        let value = one.name.clone();
        let name = cx.new(|cx| Field::new(window, cx).default_value(value));
        let search = text::STEP_SEARCH[crate::i18n::at(cx)];
        let query = cx.new(|cx| Field::new(window, cx).placeholder(search));
        let typed = cx.subscribe(
            &name,
            |this: &mut AflaApp, field, event: &InputEvent, cx| {
                if let (InputEvent::Change, Some(draft)) = (event, &mut this.input.draft) {
                    draft.one.name = field.read(cx).value().trim().into();
                    cx.notify();
                }
            },
        );
        Self {
            at,
            one,
            chosen: BTreeSet::new(),
            replacing: false,
            view: None,
            name,
            query,
            _typed: typed,
        }
    }

    /// The chosen step, when it is only one.
    pub fn only(&self) -> Option<usize> {
        let mut all = self.chosen.iter();
        all.next().copied().filter(|_| all.next().is_none())
    }

    pub fn close_picture(&mut self, cx: &mut App) {
        self.replacing = false;
        if let Some(view) = self.view.take() {
            view.drop_picture(cx);
        }
    }
}

/// A key pressed while the page waits for one; true when it was that.
pub fn hear(
    app: &mut AflaApp,
    hearing: Hearing,
    key: Key,
    held: &std::collections::BTreeSet<Key>,
    cx: &mut Context<AflaApp>,
) -> bool {
    match hearing {
        Hearing::Trigger => match Trigger::pressed(key, held) {
            Some(trigger) => {
                change(app, |one| one.trigger = trigger, cx);
                true
            }
            None => false,
        },
        Hearing::Stop => match Trigger::pressed(key, held) {
            Some(stop) => {
                change(app, |one| one.stop = Some(stop), cx);
                true
            }
            None => false,
        },
        Hearing::Step => {
            put_in(app, |one, after| one.insert(key, after), cx);
            true
        }
        Hearing::Rekey => {
            let steps = |app: &AflaApp| (app.input.draft.as_ref()).map(|one| one.one.strokes.len());
            let Some(draft) = &app.input.draft else {
                return true;
            };
            let (chosen, had) = (draft.chosen.clone(), steps(app));
            change(app, |one| one.rekey(&chosen, key), cx);
            // Some went away: the places are of other steps now.
            if steps(app) != had
                && let Some(draft) = &mut app.input.draft
            {
                draft.chosen.clear();
            }
            true
        }
        Hearing::Measure => crate::app_measure::hear(app, key, held, cx),
        _ => false,
    }
}

/// Changes the macro being made; the page can go back.
pub fn change(app: &mut AflaApp, change: impl FnOnce(&mut Macro), cx: &mut Context<AflaApp>) {
    let Some(draft) = &mut app.input.draft else {
        return;
    };
    let before = draft.one.clone();
    change(&mut draft.one);
    if draft.one != before {
        // The places may be of other steps now.
        reel::forget_if(cx, |target| matches!(target, reel::Target::Macro(_)));
        let what = text::STEPS_OF_MACRO[crate::i18n::at(cx)];
        reel::remember(what, None, Back::Draft(before), cx);
    }
    cx.notify();
}

/// Adds something after the chosen step and chooses it.
fn put_in(
    app: &mut AflaApp,
    put: impl FnOnce(&mut Macro, Option<usize>) -> usize,
    cx: &mut Context<AflaApp>,
) {
    let after = (app.input.draft.as_ref()).and_then(|draft| draft.chosen.last().copied());
    let mut at = None;
    change(app, |one| at = Some(put(one, after)), cx);
    if let Some(draft) = &mut app.input.draft {
        draft.chosen = at.into_iter().collect();
    }
}

pub fn add(app: &mut AflaApp, act: Act, cx: &mut Context<AflaApp>) {
    put_in(app, |one, after| one.insert_act(act, after), cx);
}

/// The macro being made, as it was; its name stays.
pub fn put_draft(app: &mut AflaApp, one: Macro, cx: &mut Context<AflaApp>) {
    reel::forget_if(cx, |target| matches!(target, reel::Target::Macro(_)));
    if let Some(draft) = &mut app.input.draft {
        let steps = one.strokes.len();
        let name = std::mem::take(&mut draft.one.name);
        draft.one = Macro { name, ..one };
        draft.chosen.retain(|at| *at < steps);
        draft.replacing = false;
    }
    cx.notify();
}

/// What was recorded goes where a new step would.
pub fn recorded(app: &mut AflaApp, strokes: &[Stroke], cx: &mut Context<AflaApp>) {
    put_in(app, |one, after| one.insert_all(strokes, after), cx);
    if let Some(draft) = &mut app.input.draft {
        draft.chosen.clear();
    }
}

/// A number of a step; `None` when the step has not got it.
fn number(one: &Stroke, part: Part) -> Option<u32> {
    match (part, one.act) {
        (Part::Wait(_), _) => Some(one.wait_ms),
        (Part::Hold(_), Act::Click { hold_ms: ms, .. })
        | (Part::Lasts(_), Act::Drag { ms, .. } | Act::Move { ms, .. }) => Some(ms),
        (Part::Notches(_), Act::Wheel { wheel, .. }) => Some(wheel.unsigned_abs()),
        _ => None,
    }
}

fn put_number(one: &mut Stroke, part: Part, value: u32) {
    match (part, &mut one.act) {
        (Part::Wait(_), _) => one.wait_ms = value,
        (Part::Hold(_), Act::Click { hold_ms: ms, .. })
        | (Part::Lasts(_), Act::Drag { ms, .. } | Act::Move { ms, .. }) => *ms = value,
        (Part::Notches(_), Act::Wheel { wheel, .. }) => *wheel = value as i32 * wheel.signum(),
        _ => {}
    }
}

/// Another number for the macro being made.
pub fn set(app: &mut AflaApp, part: Part, value: u32, cx: &mut Context<AflaApp>) {
    let Some(draft) = &mut app.input.draft else {
        return;
    };
    let one = &mut draft.one;
    let before = match part {
        Part::Times => match &mut one.repeat {
            Repeat::Times(times) => Back::Number(part, std::mem::replace(times, value)),
            _ => return,
        },
        Part::Gap => Back::Number(part, std::mem::replace(&mut one.gap_ms, value)),
        Part::Wait(Some(step))
        | Part::Hold(Some(step))
        | Part::Lasts(Some(step))
        | Part::Notches(Some(step)) => {
            let Some(stroke) = one.strokes.get_mut(step) else {
                return;
            };
            let Some(before) = number(stroke, part) else {
                return;
            };
            put_number(stroke, part, value);
            Back::Number(part, before)
        }
        // All the chosen ones: the way back is the macro as it was.
        Part::Wait(None) | Part::Hold(None) | Part::Lasts(None) | Part::Notches(None) => {
            let before = one.clone();
            for step in &draft.chosen {
                if let Some(stroke) = one.strokes.get_mut(*step) {
                    put_number(stroke, part, value);
                }
            }
            if *one == before {
                return;
            }
            Back::Draft(before)
        }
    };
    if !matches!(before, Back::Number(_, before) if before == value) {
        let what = text::STEPS_OF_MACRO[crate::i18n::at(cx)];
        reel::remember(what, Some(reel::Target::Macro(part)), before, cx);
    }
    cx.notify();
}

/// The program chosen for the macro being made.
pub fn aim(app: &mut AflaApp, found: Found, cx: &mut Context<AflaApp>) {
    let way = (app.input.draft.as_ref())
        .and_then(|draft| Some(draft.one.target.as_ref()?.way))
        .unwrap_or_default();
    let target = Target {
        name: found.name,
        file: found.file,
        folder: found.folder,
        way,
    };
    retarget(app, Some(target), cx);
}

fn retarget(app: &mut AflaApp, target: Option<Target>, cx: &mut Context<AflaApp>) {
    change(app, |one| one.aim(target), cx);
    if let Some(draft) = &mut app.input.draft {
        let steps = draft.one.strokes.len();
        draft.chosen.retain(|at| *at < steps);
        // The picture may be of another window.
        draft.close_picture(cx);
    }
}

/// These are the macros now.
pub fn put(app: &mut AflaApp, all: Macros, cx: &mut Context<AflaApp>) {
    let on = app.input.macros.on;
    app.input.macros = Macros { on, ..all };
    if let Err(error) = settings_store::save_macros(&app.input.macros) {
        settings_store::set_failure_in(cx, LogTag::App, error);
    }
    app.input.play();
    cx.notify();
}

/// Leaves the editor.
fn close(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.hush();
    app.input.picker.close();
    if let Some(mut draft) = app.input.draft.take() {
        draft.close_picture(cx);
    }
    reel::forget_draft(cx);
    cx.notify();
}

/// Changes the macros, saves them and makes their shortcuts ready.
fn edit(app: &mut AflaApp, log: String, edit: impl FnOnce(&mut Macros), cx: &mut Context<AflaApp>) {
    edit(&mut app.input.macros);
    match settings_store::save_macros(&app.input.macros) {
        // Never the keys: only which macro.
        Ok(()) => crate::logs::info(cx, LogTag::App, log),
        Err(error) => settings_store::set_failure_in(cx, LogTag::App, format!("{log}: {error}")),
    }
    app.input.play();
    cx.notify();
}

pub fn turn(app: &mut AflaApp, on: bool, cx: &mut Context<AflaApp>) {
    let log = format!(
        "{}: {}",
        text::MACROS_ON[crate::i18n::at(cx)],
        if on { "ON" } else { "OFF" }
    );
    edit(app, log, |all| all.on = on, cx);
}

pub fn delete(app: &mut AflaApp, at: usize, cx: &mut Context<AflaApp>) {
    if at >= app.input.macros.list.len() {
        return;
    }
    // The one being changed may not be in its place any more.
    close(app, cx);
    remember(app, cx);
    let log = format!(
        "{}: {}",
        text::DELETE[crate::i18n::at(cx)],
        title(&app.input, at, crate::i18n::at(cx))
    );
    edit(app, log, |all| drop(all.list.remove(at)), cx);
}

fn remember(app: &AflaApp, cx: &mut App) {
    let what = text::MACROS[crate::i18n::at(cx)];
    reel::remember(what, None, Back::Macros(app.input.macros.clone()), cx);
}

fn save(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(draft) = &app.input.draft else {
        return;
    };
    let language = crate::i18n::at(cx);
    if let Some(problem) = app.input.macros.problem(draft.at, &draft.one) {
        let words = why(&app.input, problem, language);
        settings_store::show_notice(cx, words.into(), false);
        return;
    }
    let log = format!(
        "{}: {}",
        text::SAVE[language],
        trigger(&app.input, draft.one.trigger, language)
    );
    let (at, one) = (draft.at, draft.one.clone());
    close(app, cx);
    remember(app, cx);
    edit(
        app,
        log,
        |all| {
            let _ = all.save(at, one);
        },
        cx,
    );
}

fn trigger(state: &InputState, trigger: Trigger, at: usize) -> String {
    if trigger.key == 0 {
        return text::TRIGGER_NONE[at].into();
    }
    if let Some(button) = trigger.button() {
        return text::starting_button(button)[at].into();
    }
    state.letters.trigger(trigger, at)
}

/// Why a macro can't be saved, or doesn't play.
fn why(state: &InputState, problem: Problem, at: usize) -> String {
    let words = text::problem(problem)[at];
    match problem {
        Problem::Used(other) => words.replace("{name}", &title(state, other, at)),
        _ => words.into(),
    }
}

/// The name of a macro; without one, the keys that start it.
pub fn title(state: &InputState, which: usize, at: usize) -> String {
    match state.macros.list.get(which) {
        Some(one) if one.name.is_empty() => trigger(state, one.trigger, at),
        Some(one) => one.name.clone(),
        None => String::new(),
    }
}

fn length(one: &Macro, at: usize) -> String {
    let mut time = format!("{:.1}", one.lasts().as_secs_f32());
    if at == 0 {
        time = time.replace('.', ",");
    }
    let words = match one.steps() {
        1 => text::LENGTH_ONE[at],
        _ => text::LENGTH[at],
    };
    words
        .replace("{n}", &one.steps().to_string())
        .replace("{time}", &time)
}

fn repeat(repeat: Repeat, at: usize) -> String {
    match repeat {
        Repeat::Once => text::REPEAT[0][at].into(),
        Repeat::Times(times) => text::TIMES[at].replace("{n}", &times.to_string()),
        Repeat::Held => text::REPEAT[2][at].into(),
        Repeat::Loop => text::REPEAT[3][at].into(),
    }
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    follow(app, cx);
    if app.input.macro_query.is_none() {
        let query = cx.new(|cx| Field::new(window, cx).placeholder(text::MACRO_SEARCH[at]));
        app.input.macro_query = Some(query);
    }
    let state = &app.input;
    let on = state.macros.on;
    let toggle = switch(
        "input-macros",
        on,
        move |this, _, cx| {
            if on {
                turn(this, false, cx);
            } else {
                this.input.ask = Some(Ask::MacrosOn);
                cx.notify();
            }
        },
        ui,
        cx,
    );
    let head = card(&p)
        .child(
            h_flex()
                .gap_4()
                .items_center()
                .child(
                    headline(
                        IconName::Repeat,
                        text::MACROS_ON[at],
                        text::MACROS_TEXT[at],
                        &p,
                    )
                    .flex_1()
                    .min_w_0(),
                )
                .child(toggle),
        )
        .child(attention(text::ANTICHEAT[at], &p));
    let body = match &state.draft {
        Some(draft) => editor(app, draft, ui, at, window, cx),
        None => maker(state, ui, at, cx),
    };
    v_flex()
        .gap_4()
        .child(head)
        .child(body)
        .child(list(state, ui, at, window, cx))
        .into_any_element()
}

/// While the page is open: which macros are playing, and why one didn't.
fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    const EVERY: Duration = Duration::from_millis(250);
    if app.input.watching.is_some() || app.input.player.is_none() {
        return;
    }
    app.input.watching = Some(cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(EVERY).await;
            let open = this.update(cx, |this, cx| {
                if this.monitor.read(cx).hidden() {
                    return;
                }
                let doing = (this.input.player.as_ref()).map(Player::doing);
                let doing = doing.unwrap_or_default();
                if doing != this.input.doing {
                    this.input.doing = doing;
                    cx.notify();
                }
            });
            if open.is_err() {
                break;
            }
        }
    }));
}

/// The button that opens the editor.
fn maker(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    if state.macros.is_full() {
        return card(&p).child(body_text(text::FULL[at], &p));
    }
    card(&p)
        .child(headline(
            IconName::Plus,
            text::NEW[at],
            text::PASSWORDS[at],
            &p,
        ))
        .child(h_flex().child(button(
            "input-create",
            text::CREATE[at],
            Some(IconName::Plus),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, window, cx| {
                let one = Macro {
                    trigger: this.input.macros.free(),
                    ..Default::default()
                };
                this.input.draft = Some(Draft::new(None, one, window, cx));
                cx.notify();
            }),
            ui,
            cx,
        )))
}

/// The keys pressed so far, as they are pressed.
fn recording(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let pressed: Vec<Key> = strokes(&state.recorded)
        .iter()
        .filter_map(|stroke| match stroke.act {
            Act::Key { key, down: true } => Some(key),
            _ => None,
        })
        .collect();
    let skipped = pressed.len().saturating_sub(LAST_KEYS);
    let keys = pressed[skipped..]
        .iter()
        .map(|key| badge(state.letters.name(*key, at), Tone::Neutral, &p));
    let none = pressed.is_empty();
    v_flex()
        .gap_4()
        .p_4()
        .rounded(px(R_INNER))
        .bg(p.background)
        .border_1()
        .border_color(p.accent)
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(
                    headline(
                        IconName::Keyboard,
                        text::RECORDING[at],
                        text::RECORDING_TEXT[at],
                        &p,
                    )
                    .flex_1()
                    .min_w(size_px(260.)),
                )
                .child(stop_button(ui, at, cx)),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .min_h(size_px(28.))
                .when(skipped > 0, |row| row.child(format!("+{skipped}")))
                .children(keys)
                .when(none, |row| row.child(body_text(text::NOTHING_YET[at], &p))),
        )
}

fn editor(
    app: &AflaApp,
    draft: &Draft,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let state = &app.input;
    let one = &draft.one;
    let problem = state.macros.problem(draft.at, one);
    let title = if draft.at.is_some() {
        text::CHANGE
    } else {
        text::NEW
    };
    card(&p)
        .gap_5()
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(
                    headline(IconName::Pencil, title[at], length(one, at), &p)
                        .flex_1()
                        .min_w(size_px(220.)),
                )
                .child(text_field(text::NAME[at], &draft.name, window, &p, cx).w(size_px(260.))),
        )
        .child(shortcut(state, one, false, ui, at, cx))
        // While its key is down it plays, and stops with it.
        .children((one.repeat != Repeat::Held).then(|| shortcut(state, one, true, ui, at, cx)))
        .child(whereabouts(app, one, ui, at, window, cx))
        .child(steps(state, draft, ui, at, window, cx))
        .child(repeats(one, ui, at, window, cx))
        .children(problem.map(|problem| attention(why(state, problem, at), &p)))
        .child(
            h_flex()
                .gap_3()
                .justify_end()
                .child(button(
                    "input-discard",
                    text::DISCARD[at],
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| close(this, cx)),
                    ui,
                    cx,
                ))
                .child(button(
                    "input-save",
                    text::SAVE[at],
                    Some(IconName::Check),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| save(this, cx)),
                    ui,
                    cx,
                )),
        )
}

/// What starts it, or what stops it: a key, or a button of the mouse. What
/// stops it can be what starts it, as it is until the user chooses.
fn shortcut(
    state: &InputState,
    one: &Macro,
    stops: bool,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let hearing = if stops {
        Hearing::Stop
    } else {
        Hearing::Trigger
    };
    let choosing = state.hearing == Some(hearing);
    let now = if stops { one.stop } else { Some(one.trigger) };
    // `None`: the same that starts it. `Some(None)`: a key.
    let kind = now.map(|now| now.button());
    let kinds = (stops.then(|| (None, text::SAME_KEY[at].into())).into_iter())
        .chain([(Some(None), text::A_KEY[at].into())])
        .chain(
            STARTING_BUTTONS
                .map(|(_, one)| (Some(Some(one)), text::starting_button(one)[at].into())),
        )
        .collect();
    let this = cx.entity();
    let name = if stops { "macro-stops" } else { "macro-starts" };
    let kinds = segmented(name, kinds, kind, ui, cx, move |kind, cx| {
        this.update(cx, |this, cx| {
            let all = &this.input.macros;
            let taken = this.input.draft.as_ref().map(|draft| {
                let one = &draft.one;
                if stops { Some(one.trigger) } else { one.stop }.unwrap_or_default()
            });
            let new = kind.map(|button| match button {
                Some(button) => Trigger::of_button(button).unwrap_or_default(),
                None => all.free_beside(taken.unwrap_or_default()),
            });
            let put = |one: &mut Macro| match new {
                _ if stops => one.stop = new,
                Some(new) => one.trigger = new,
                None => {}
            };
            change(this, put, cx);
        });
    });
    let key = now.filter(|_| kind == Some(None)).map(|now| {
        if choosing {
            stop_button(ui, at, cx)
        } else {
            small_button(
                if stops {
                    "input-stops"
                } else {
                    "input-trigger"
                },
                trigger(state, now, at),
                Some(IconName::Keyboard),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    start(this, hearing, window, cx);
                }),
                ui,
                cx,
            )
        }
    });
    let words = match (choosing, kind) {
        (true, _) if stops => text::STOP_KEY_TEXT[at],
        (true, _) => text::TRIGGER_TEXT[at],
        (false, Some(Some(_))) => text::BUTTON_TEXT[at],
        _ => "",
    };
    let side = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .children(key)
        .child(kinds);
    let (icon, name) = if stops {
        (IconName::Square, text::STOPS_WITH[at])
    } else {
        (IconName::Play, text::STARTS_WITH[at])
    };
    setting_row_beside(icon, name, words, 110., side.into_any_element(), &ui.p)
}

/// Everywhere, only with a program in front, or in its window.
fn whereabouts(
    app: &AflaApp,
    one: &Macro,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let now = one.target.as_ref().map(|one| one.way);
    let ways = [None, Some(Way::Front), Some(Way::Window)];
    let place = ways.iter().position(|way| *way == now).unwrap_or(0);
    let ways = (ways.into_iter().zip(text::WAYS))
        .map(|(way, name)| (way, name[at].into()))
        .collect();
    let this = cx.entity();
    let ways = segmented("macro-way", ways, now, ui, cx, move |way, cx| {
        this.update(cx, |this, cx| {
            let had = (this.input.draft.as_ref()).and_then(|draft| draft.one.target.clone());
            let target = way.map(|way| Target {
                way,
                ..had.unwrap_or_default()
            });
            retarget(this, target, cx);
            if way.is_none() {
                this.input.picker.close();
            }
        });
    });
    let name = text::WHERE[at];
    let words = text::WAYS_TEXT[place][at];
    let row = setting_row(
        IconName::AppWindow,
        name,
        words,
        ways.into_any_element(),
        &p,
    );
    let Some(target) = &one.target else {
        return row;
    };
    crate::app_icons::want([(target.file.clone(), target.name.clone())], cx);
    let none = target.file.as_os_str().is_empty();
    let program = (!none).then(|| {
        h_flex()
            .gap_3()
            .items_center()
            .child(picker::icon(&target.file, IconName::AppWindow, 28., &p, cx))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(target.name.clone()),
            )
    });
    let choose = small_button(
        "macro-program",
        if none {
            text::PROGRAM_CHOOSE
        } else {
            text::OTHER_PROGRAM
        }[at],
        Some(IconName::AppWindow),
        if none {
            ButtonKind::Primary
        } else {
            ButtonKind::Secondary
        },
        cx.listener(|this, _: &ClickEvent, window, cx| {
            picker::toggle(this, For::Macro, window, cx);
        }),
        ui,
        cx,
    );
    let list = picker::render(app, For::Macro, ui, at, window, cx);
    row.child(
        // Under the name, past the icon.
        v_flex()
            .pl(size_px(36.))
            .gap_3()
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_4()
                    .items_center()
                    .children(program)
                    .child(choose),
            )
            .children(list),
    )
}

/// How many times, and the pause between.
fn repeats(one: &Macro, ui: &Ui, at: usize, window: &mut Window, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let mode = match one.repeat {
        Repeat::Once => 0,
        Repeat::Times(_) => 1,
        Repeat::Held => 2,
        Repeat::Loop => 3,
    };
    let modes = (0..4)
        .map(|mode| (mode, text::REPEAT[mode][at].into()))
        .collect();
    let this = cx.entity();
    let modes = segmented("input-repeat", modes, mode, ui, cx, move |mode, cx| {
        let repeat = match mode {
            0 => Repeat::Once,
            1 => Repeat::Times(2),
            2 => Repeat::Held,
            _ => Repeat::Loop,
        };
        this.update(cx, |this, cx| change(this, |one| one.repeat = repeat, cx));
    });
    let name = text::HOW_OFTEN[at];
    let words = text::REPEAT_TEXT[mode][at];
    let times = match one.repeat {
        Repeat::Times(times) => Some(times),
        _ => None,
    };
    let times = times.map(|times| {
        let values = (2..=20)
            .chain((25..=100).step_by(5))
            .chain((150..=MOST_TIMES).step_by(50));
        let look = Look {
            name: text::HOW_MANY[at],
            values: values.collect(),
            now: times,
            exact: true,
            show: &|times| format!("× {times}"),
        };
        numbered(IconName::Hash, Part::Times, look, "", ui, at, window, cx)
    });
    let gap = (mode > 0).then(|| {
        let look = Look {
            name: text::GAP[at],
            values: milliseconds(60_000),
            now: one.gap_ms,
            exact: true,
            show: &|ms| format!("{ms} ms"),
        };
        numbered(IconName::Timer, Part::Gap, look, "", ui, at, window, cx)
    });
    v_flex()
        .gap_3()
        .child(setting_row(
            IconName::Repeat,
            name,
            words,
            modes.into_any_element(),
            &p,
        ))
        .children(times)
        .children(gap)
}

/// Close together where a hand feels the difference; any other can be typed.
fn milliseconds(most: u32) -> Vec<u32> {
    let steps = (0..100).step_by(10);
    let steps = steps.chain((100..1000).step_by(50));
    let steps = steps.chain((1000..5000).step_by(250));
    let steps = steps.chain((5000..=60_000).step_by(1000));
    steps.take_while(|ms| *ms <= most).collect()
}

/// A number of the macro, on a row of its own.
#[expect(clippy::too_many_arguments, reason = "one row of the editor")]
fn numbered(
    icon: IconName,
    part: Part,
    look: Look,
    note: &'static str,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let name = look.name;
    let reel = reel::render(reel::Target::Macro(part), look, ui, at, window, cx);
    setting_row(icon, name, note, reel.into_any_element(), &ui.p)
}

/// The icon of a step and what it does, in a few words.
fn step_words(state: &InputState, act: Act, at: usize) -> (IconName, String) {
    let place = |place: Option<afla_core::macros::Point>| {
        place.map_or(String::new(), |one| format!(" {}, {}", one.x, one.y))
    };
    match act {
        Act::Key { key, down } => {
            let way = if down { "↓" } else { "↑" };
            (
                IconName::Keyboard,
                format!("{way} {}", state.letters.name(key, at)),
            )
        }
        Act::Click {
            click,
            times,
            at: on,
            ..
        } => {
            let icon = match click {
                Button::Left => IconName::MouseLeft,
                Button::Right => IconName::MouseRight,
                _ => IconName::Mouse,
            };
            let many = text::CLICKS[usize::from(times.clamp(1, 3)) - 1][at];
            let button = text::button(click)[at];
            let words = match (click, at) {
                (Button::Left, _) => many.to_string(),
                (_, 0) => format!("{many} {}", button.to_lowercase()),
                _ => format!("{button} {}", many.to_lowercase()),
            };
            (icon, format!("{words}{}", place(on)))
        }
        Act::Drag { from, to, .. } => {
            let words = format!(
                "{}{} →{}",
                text::DRAG[at],
                place(Some(from)),
                place(Some(to))
            );
            (IconName::Move, words)
        }
        Act::Move { go, .. } => (
            IconName::MousePointer2,
            format!("{}{}", text::MOVE[at], place(Some(go))),
        ),
        Act::Wheel { wheel, at: on } => {
            let way = if wheel < 0 { "↓" } else { "↑" };
            let turns = wheel.unsigned_abs();
            let words = format!("{} {way} {turns}{}", text::WHEEL_STEP[at], place(on));
            (IconName::Mouse, words)
        }
    }
}

/// Every step of the draft, to choose and change, and the ways to add one.
fn steps(
    state: &InputState,
    draft: &Draft,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let query = draft.query.read(cx).value().to_string();
    let found: Vec<(usize, IconName, String)> = (draft.one.strokes.iter().enumerate())
        .map(|(place, stroke)| {
            let (icon, words) = step_words(state, stroke.act, at);
            (place, icon, words)
        })
        .filter(|(.., words)| finds(words, &query))
        .collect();
    let shown: Rc<[usize]> = found.iter().map(|(place, ..)| *place).collect();
    let chips: Vec<AnyElement> = found
        .into_iter()
        .map(|(place, icon, words)| {
            let shown = shown.clone();
            let chip = small_button(
                format!("input-stroke-{place}"),
                format!("{}. {words}", place + 1),
                Some(icon),
                ButtonKind::Choice(draft.chosen.contains(&place)),
                cx.listener(move |this, event: &ClickEvent, _, cx| {
                    if let Some(draft) = &mut this.input.draft {
                        pick(&mut draft.chosen, place, &shown, event.modifiers());
                        draft.replacing = false;
                        cx.notify();
                    }
                }),
                ui,
                cx,
            );
            div()
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if let Some(draft) = &mut this.input.draft {
                            draft.chosen.clear();
                            draft.replacing = false;
                        }
                        change(this, |one| one.remove(place), cx);
                    }),
                )
                .child(chip)
                .into_any_element()
        })
        .collect();
    let has = !draft.one.strokes.is_empty();
    let search = (draft.one.strokes.len() > 1).then(|| {
        let all = shown.iter().any(|place| !draft.chosen.contains(place));
        let all = all.then(|| {
            small_button(
                "macro-choose-all",
                text::CHOOSE_ALL[at],
                Some(IconName::ListChecks),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    if let Some(draft) = &mut this.input.draft {
                        draft.chosen.extend(shown.iter());
                        draft.replacing = false;
                        cx.notify();
                    }
                }),
                ui,
                cx,
            )
        });
        let none = (!draft.chosen.is_empty()).then(|| {
            small_button(
                "macro-choose-none",
                text::CHOOSE_NONE[at],
                None,
                ButtonKind::Ghost,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    if let Some(draft) = &mut this.input.draft {
                        draft.chosen.clear();
                        draft.replacing = false;
                        cx.notify();
                    }
                }),
                ui,
                cx,
            )
        });
        let clear = crate::i18n::tr(cx).programs_clear_search;
        let field = search_box(
            "macro-step-search",
            &draft.query,
            false,
            clear,
            window,
            ui,
            cx,
        );
        h_flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(field.flex_1().min_w(size_px(220.)))
            .children(all)
            .children(none)
    });
    let asking = match state.hearing {
        Some(Hearing::Step) => Some(text::ADDING),
        Some(Hearing::Rekey) => Some(text::REKEYING),
        _ => None,
    };
    let buttons = if state.hearing == Some(Hearing::Macro) {
        recording(state, ui, at, cx)
    } else if let Some(words) = asking {
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(stop_button(ui, at, cx))
            .child(body_text(words[at], &p))
    } else {
        adders(draft, ui, at, cx)
    };
    let name = text::STEPS_OF_MACRO[at];
    let words = if has {
        text::STEPS_LEGEND[at]
    } else {
        text::STEPS_NONE[at]
    };
    let lost = has && chips.is_empty();
    let empty = div().into_any_element();
    v_flex()
        .gap_3()
        .child(setting_row(IconName::ListOrdered, name, words, empty, &p))
        .child(buttons)
        .children(places::render(draft, ui, at, cx))
        .children(search)
        .when(lost, |card| {
            card.child(body_text(text::STEP_NOT_FOUND[at], &p))
        })
        .when(!chips.is_empty(), |card| {
            card.child(h_flex().flex_wrap().gap_2().children(chips))
        })
        .children(chosen(draft, ui, at, window, cx))
}

/// A click chooses one step; as in a list of files, Ctrl adds one and Shift all
/// the ones between, among the ones that show.
fn pick(chosen: &mut BTreeSet<usize>, place: usize, shown: &[usize], held: Modifiers) {
    match chosen.first().copied().filter(|_| held.shift) {
        Some(first) => {
            let between = first.min(place)..=first.max(place);
            chosen.extend(shown.iter().filter(|one| between.contains(one)));
        }
        None if held.control || held.shift => {
            if !chosen.remove(&place) {
                chosen.insert(place);
            }
        }
        None => {
            let was_it = chosen.len() == 1 && chosen.contains(&place);
            chosen.clear();
            chosen.extend((!was_it).then_some(place));
        }
    }
}

/// The ways to add a step.
fn adders(draft: &Draft, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let look = draft.view.is_none().then(|| {
        small_button(
            "macro-look",
            text::LOOK[at],
            Some(IconName::Crosshair),
            ButtonKind::Primary,
            cx.listener(|this, _: &ClickEvent, window, cx| places::look(this, window, cx)),
            ui,
            cx,
        )
    });
    let hear = |id: &'static str, label: Both, hearing, icon, cx: &mut Context<AflaApp>| {
        small_button(
            id,
            label[at],
            Some(icon),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, window, cx| start(this, hearing, window, cx)),
            ui,
            cx,
        )
    };
    let key = hear("input-add", text::A_KEY, Hearing::Step, IconName::Plus, cx);
    let record = hear(
        "input-again",
        text::RECORD,
        Hearing::Macro,
        IconName::Keyboard,
        cx,
    );
    // Where the pointer is. In a window of its own only a place makes sense:
    // it is asked at once.
    let mouse = [
        (
            text::CLICKS[0],
            IconName::MouseLeft,
            click(Button::Left, 1, None),
        ),
        (
            text::CLICKS[1],
            IconName::MouseLeft,
            click(Button::Left, 2, None),
        ),
        (
            text::RIGHT_CLICK,
            IconName::MouseRight,
            click(Button::Right, 1, None),
        ),
        (
            text::WHEEL_STEP,
            IconName::Mouse,
            Act::Wheel {
                wheel: -1,
                at: None,
            },
        ),
    ];
    let apart = draft.one.is_apart();
    let mouse: Vec<AnyElement> = (mouse.into_iter().enumerate())
        .map(|(which, (label, icon, act))| {
            small_button(
                format!("macro-add-{which}"),
                label[at],
                Some(icon),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    add(this, act, cx);
                    if apart {
                        ask_place(this, window, cx);
                    }
                }),
                ui,
                cx,
            )
        })
        .collect();
    h_flex()
        .flex_wrap()
        .gap_2()
        .children(look)
        .child(key)
        .children(mouse)
        .child(record)
}

/// The next gesture on the picture is the place of the chosen step.
fn ask_place(app: &mut AflaApp, window: &Window, cx: &mut Context<AflaApp>) {
    let Some(draft) = &mut app.input.draft else {
        return;
    };
    draft.replacing = true;
    if draft.view.is_none() {
        places::look(app, window, cx);
    }
    cx.notify();
}

/// What the steps have in common: `None` without any, `Some(None)` when they
/// differ.
fn same<T: PartialEq>(mut all: impl Iterator<Item = T>) -> Option<Option<T>> {
    let first = all.next()?;
    Some(all.all(|one| one == first).then_some(first))
}

/// Changes what every chosen step does; the ones of another kind stay.
fn edit_chosen(app: &mut AflaApp, edit: impl Fn(&mut Act), cx: &mut Context<AflaApp>) {
    let Some(draft) = &app.input.draft else {
        return;
    };
    let steps = draft.chosen.clone();
    let all = |one: &mut Macro| {
        for at in steps {
            if let Some(stroke) = one.strokes.get_mut(at) {
                edit(&mut stroke.act);
            }
        }
    };
    change(app, all, cx);
}

/// What can be changed in the chosen steps, all together.
fn chosen(
    draft: &Draft,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let strokes: Vec<Stroke> = (draft.chosen.iter())
        .filter_map(|place| draft.one.strokes.get(*place).copied())
        .collect();
    let only = draft.only();
    if strokes.is_empty() {
        return None;
    }
    let acts = || strokes.iter().map(|one| one.act);
    let mut rows: Vec<Div> = Vec::new();
    let buttons = acts().filter_map(|act| match act {
        Act::Click { click: one, .. } | Act::Drag { drag: one, .. } => Some(one),
        _ => None,
    });
    if let Some(now) = same(buttons) {
        let all = Button::ALL
            .map(|one| (Some(one), text::button(one)[at].into()))
            .to_vec();
        let this = cx.entity();
        let all = segmented("macro-button", all, now, ui, cx, move |new, cx| {
            let Some(new) = new else { return };
            let set = |act: &mut Act| {
                if let Act::Click { click: one, .. } | Act::Drag { drag: one, .. } = act {
                    *one = new;
                }
            };
            this.update(cx, |this, cx| edit_chosen(this, set, cx));
        });
        let name = text::BUTTON[at];
        rows.push(setting_row(
            IconName::Mouse,
            name,
            "",
            all.into_any_element(),
            &p,
        ));
    }
    let clicks = acts().filter_map(|act| match act {
        Act::Click { times, .. } => Some(times),
        _ => None,
    });
    if let Some(now) = same(clicks) {
        let all = [1u8, 2, 3]
            .map(|times| {
                let name = text::CLICKS[usize::from(times) - 1][at];
                (Some(times), name.into())
            })
            .to_vec();
        let this = cx.entity();
        let all = segmented("macro-clicks", all, now, ui, cx, move |new, cx| {
            let Some(new) = new else { return };
            let set = |act: &mut Act| {
                if let Act::Click { times, .. } = act {
                    *times = new;
                }
            };
            this.update(cx, |this, cx| edit_chosen(this, set, cx));
        });
        let name = text::HOW_MANY_CLICKS[at];
        rows.push(setting_row(
            IconName::MousePointer2,
            name,
            "",
            all.into_any_element(),
            &p,
        ));
    }
    let wheels = acts().filter_map(|act| match act {
        Act::Wheel { wheel, .. } => Some(wheel > 0),
        _ => None,
    });
    if let Some(now) = same(wheels) {
        let all = vec![
            (Some(true), text::WHEEL_UP[at].into()),
            (Some(false), text::WHEEL_DOWN[at].into()),
        ];
        let this = cx.entity();
        let all = segmented("macro-wheel", all, now, ui, cx, move |away, cx| {
            let Some(away) = away else { return };
            let set = |act: &mut Act| {
                if let Act::Wheel { wheel, .. } = act {
                    *wheel = if away { wheel.abs() } else { -wheel.abs() };
                }
            };
            this.update(cx, |this, cx| edit_chosen(this, set, cx));
        });
        let name = text::WHEEL_WAY[at];
        rows.push(setting_row(
            IconName::ArrowUpDown,
            name,
            "",
            all.into_any_element(),
            &p,
        ));
    }
    let ms = |ms: u32| format!("{ms} ms");
    let plain = |number: u32| number.to_string();
    let times = |least: u32| -> Vec<u32> {
        let values = milliseconds(5000).into_iter();
        values.filter(|ms| *ms >= least).collect()
    };
    let notches = (1..=MOST_NOTCHES as u32).collect();
    type Show<'a> = &'a dyn Fn(u32) -> String;
    let numbers: [(IconName, Part, Both, Vec<u32>, Show); 4] = [
        (
            IconName::Hash,
            Part::Notches(only),
            text::NOTCHES,
            notches,
            &plain,
        ),
        (
            IconName::Gauge,
            Part::Hold(only),
            text::HOLD,
            times(SHORTEST_HOLD_MS),
            &ms,
        ),
        (
            IconName::Gauge,
            Part::Lasts(only),
            text::LASTS,
            times(50),
            &ms,
        ),
        (IconName::Timer, Part::Wait(only), text::WAIT, times(0), &ms),
    ];
    for (icon, part, name, values, show) in numbers {
        let all = || strokes.iter().filter_map(|one| number(one, part));
        let Some(now) = all().next() else { continue };
        let look = Look {
            name: name[at],
            values,
            now,
            exact: true,
            show,
        };
        let note = match same(all()) {
            Some(None) => text::DIFFERENT[at],
            _ => "",
        };
        rows.push(numbered(icon, part, look, note, ui, at, window, cx));
    }
    let keys = acts().any(|act| matches!(act, Act::Key { .. })).then(|| {
        small_button(
            "macro-rekey",
            text::REKEY[at],
            Some(IconName::Keyboard),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, window, cx| {
                start(this, Hearing::Rekey, window, cx);
            }),
            ui,
            cx,
        )
    });
    let mouse = acts().any(|act| !matches!(act, Act::Key { .. }));
    let change_place = mouse.then(|| {
        small_button(
            "macro-place",
            if acts().all(|act| act.places().is_empty()) {
                text::PLACE_CHOOSE
            } else {
                text::PLACE_CHANGE
            }[at],
            Some(IconName::Crosshair),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, window, cx| ask_place(this, window, cx)),
            ui,
            cx,
        )
    });
    let moves = only.into_iter().flat_map(|place| {
        [
            ("input-earlier", text::EARLIER, IconName::ArrowLeft, false),
            ("input-later", text::LATER, IconName::ArrowRight, true),
        ]
        .map(|one| (place, one))
    });
    let moves: Vec<AnyElement> = moves
        .map(|(place, (id, label, icon, later))| {
            small_button(
                id,
                label[at],
                Some(icon),
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    let mut moved = false;
                    change(this, |one| moved = one.move_by_one(place, later), cx);
                    if let Some(draft) = this.input.draft.as_mut().filter(|_| moved) {
                        draft.chosen = [if later { place + 1 } else { place - 1 }].into();
                    }
                }),
                ui,
                cx,
            )
        })
        .collect();
    let remove = small_button(
        "input-remove",
        text::REMOVE[at],
        Some(IconName::Trash),
        ButtonKind::Secondary,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            let Some(draft) = &mut this.input.draft else {
                return;
            };
            let gone = std::mem::take(&mut draft.chosen);
            change(this, |one| one.remove_all(&gone), cx);
        }),
        ui,
        cx,
    );
    let many = only.is_none().then(|| {
        let title = text::STEPS_CHOSEN[at].replace("{n}", &strokes.len().to_string());
        row_text(title, text::STEPS_TOGETHER[at], &p)
    });
    let actions = h_flex()
        .flex_wrap()
        .gap_2()
        .children(keys)
        .children(change_place)
        .children(moves)
        .child(remove);
    Some(
        v_flex()
            .gap_3()
            .p_4()
            .rounded(px(R_INNER))
            .bg(p.background)
            .border_1()
            .border_color(p.border)
            .children(many)
            .children(rows)
            .child(actions),
    )
}

/// Whether a macro is the one searched: by its name, its program, what starts
/// it, or one of its steps.
fn is_searched(state: &InputState, which: usize, one: &Macro, query: &str, at: usize) -> bool {
    let program = one.target.as_ref().map_or("", |target| &target.name);
    let start = trigger(state, one.trigger, at);
    let stop = (one.own_stop()).map_or(String::new(), |stop| trigger(state, stop, at));
    let about = format!("{} {program} {start} {stop}", title(state, which, at));
    let step = |stroke: &Stroke| finds(&step_words(state, stroke.act, at).1, query);
    finds(&about, query) || one.strokes.iter().any(step)
}

fn list(state: &InputState, ui: &Ui, at: usize, window: &Window, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let all = &state.macros.list;
    if all.is_empty() {
        return card(&p).child(status_line(IconName::ListChecks, text::NONE[at], &p));
    }
    let icons = (all.iter()).filter_map(|one| one.target.as_ref());
    let icons: Vec<_> = icons
        .map(|one| (one.file.clone(), one.name.clone()))
        .collect();
    crate::app_icons::want(icons, cx);
    // One alone needs no search.
    let field = state.macro_query.as_ref().filter(|_| all.len() > 1);
    let query = field.map_or(String::new(), |field| field.read(cx).value().to_string());
    let clear = crate::i18n::tr(cx).programs_clear_search;
    let search = field.map(|field| search_box("macro-search", field, false, clear, window, ui, cx));
    let rows: Vec<Div> = all
        .iter()
        .enumerate()
        .filter(|(place, one)| is_searched(state, *place, one, &query, at))
        .map(|(place, one)| {
            let keys = trigger(state, one.trigger, at);
            let stop = one.own_stop().map(|stop| {
                let words = text::STOPS_AT[at].replace("{key}", &trigger(state, stop, at));
                badge(words, Tone::Neutral, &p)
            });
            let rests = state.macros.rests(place);
            let mut words = format!("{} · {}", repeat(one.repeat, at), length(one, at));
            let picture = match &one.target {
                Some(target) => {
                    words = format!("{} · {words}", target.name);
                    picker::icon(&target.file, IconName::AppWindow, 32., &p, cx)
                }
                None => icon_badge(IconName::Repeat, p.accent, 32., &p).into_any_element(),
            };
            let doing = state.doing.get(place).cloned().unwrap_or_default();
            // Without a program it would play on the app itself.
            let press = (doing.playing
                || state.player.is_some() && one.target.is_some() && rests.is_none())
            .then(|| {
                let (label, icon) = if doing.playing {
                    (text::STOP, IconName::Square)
                } else {
                    (text::START_IT, IconName::Play)
                };
                small_button(
                    format!("input-press-{place}"),
                    label[at],
                    Some(icon),
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(player) = &this.input.player {
                            player.press(place);
                            cx.notify();
                        }
                    }),
                    ui,
                    cx,
                )
            });
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .items_center()
                        .child(picture)
                        .child(
                            row_text(title(state, place, at), words, &p)
                                .flex_1()
                                .min_w(size_px(200.)),
                        )
                        .children(
                            doing
                                .playing
                                .then(|| badge(text::PLAYS[at], Tone::Success, &p)),
                        )
                        .children(rests.map(|_| badge(text::RESTS[at], Tone::Accent, &p)))
                        .child(badge(keys, Tone::Neutral, &p))
                        .children(stop)
                        .children(press)
                        .child(small_button(
                            format!("input-change-{place}"),
                            text::EDIT[at],
                            Some(IconName::Pencil),
                            ButtonKind::Secondary,
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                close(this, cx);
                                if let Some(one) = this.input.macros.list.get(place).cloned() {
                                    let draft = Draft::new(Some(place), one, window, cx);
                                    this.input.draft = Some(draft);
                                }
                                cx.notify();
                            }),
                            ui,
                            cx,
                        ))
                        .child(small_button(
                            format!("input-delete-{place}"),
                            text::DELETE[at],
                            Some(IconName::Trash),
                            ButtonKind::Ghost,
                            cx.listener(move |this, _: &ClickEvent, _, cx| {
                                this.input.ask = Some(Ask::Delete(place));
                                cx.notify();
                            }),
                            ui,
                            cx,
                        )),
                )
                .children(rests.map(|problem| attention(why(state, problem, at), &p)))
                .when(doing.taken, |row| row.child(attention(text::TAKEN[at], &p)))
                .when(doing.stop_taken, |row| {
                    row.child(attention(text::STOP_TAKEN[at], &p))
                })
                .children(
                    doing
                        .trouble
                        .map(|why| attention(places::trouble(&why, at), &p)),
                )
        })
        .collect();
    card(&p)
        .gap_4()
        .child(headline(
            IconName::ListChecks,
            text::LIST[at],
            text::HOW_TO_STOP[at],
            &p,
        ))
        .children(search)
        .when(rows.is_empty(), |card| {
            card.child(body_text(text::MACRO_NOT_FOUND[at], &p))
        })
        .children(rows)
}
