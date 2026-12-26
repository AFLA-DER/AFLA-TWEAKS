//! The macros of the Keyboard and mouse page: recording, changing and the
//! list. `afla_system::input` plays them.

use afla_core::macros::{Macros, Repeat, Trigger};
use gpui_kit::component::input::{InputEvent, InputState as Field};

use super::*;

/// The most keys shown while recording: the last ones.
const LAST_KEYS: usize = 60;

/// The macro being made or changed.
pub struct Draft {
    /// Its place in the list; `None` for a new one.
    at: Option<usize>,
    pub one: Macro,
    /// The key press or release chosen in it.
    chosen: Option<usize>,
    name: Entity<Field>,
    times: Entity<Field>,
    gap: Entity<Field>,
    wait: Entity<Field>,
    _typed: [Subscription; 4],
}

impl Draft {
    pub fn new(
        at: Option<usize>,
        one: Macro,
        window: &mut Window,
        cx: &mut Context<AflaApp>,
    ) -> Self {
        fn field(
            value: String,
            change: fn(&mut Draft, &str),
            window: &mut Window,
            cx: &mut Context<AflaApp>,
        ) -> (Entity<Field>, Subscription) {
            let field = cx.new(|cx| Field::new(window, cx).default_value(value));
            let typed = cx.subscribe(
                &field,
                move |this: &mut AflaApp, field, event: &InputEvent, cx| {
                    if let (InputEvent::Change, Some(draft)) = (event, &mut this.input.draft) {
                        change(draft, field.read(cx).value().trim());
                        cx.notify();
                    }
                },
            );
            (field, typed)
        }
        let times = match one.repeat {
            Repeat::Times(times) => times,
            _ => 2,
        };
        let (name, named) = field(
            one.name.clone(),
            |draft, typed| draft.one.name = typed.into(),
            window,
            cx,
        );
        let (times, timed) = field(
            times.to_string(),
            |draft, typed| {
                if let (Repeat::Times(times), Ok(typed)) = (&mut draft.one.repeat, typed.parse()) {
                    *times = typed;
                }
            },
            window,
            cx,
        );
        let (gap, gapped) = field(
            one.gap_ms.to_string(),
            |draft, typed| draft.one.gap_ms = typed.parse().unwrap_or(draft.one.gap_ms),
            window,
            cx,
        );
        let (wait, waited) = field(
            String::new(),
            |draft, typed| {
                let chosen = draft.chosen.and_then(|at| draft.one.strokes.get_mut(at));
                if let (Some(stroke), Ok(typed)) = (chosen, typed.parse()) {
                    stroke.wait_ms = typed;
                }
            },
            window,
            cx,
        );
        Self {
            at,
            one,
            chosen: None,
            name,
            times,
            gap,
            wait,
            _typed: [named, timed, gapped, waited],
        }
    }

    pub fn choose(&mut self, at: Option<usize>, window: &mut Window, cx: &mut App) {
        self.chosen = at;
        if let Some(stroke) = at.and_then(|at| self.one.strokes.get(at)) {
            let wait = stroke.wait_ms.to_string();
            self.wait
                .update(cx, |field, cx| field.set_value(wait, window, cx));
        }
    }

    pub fn recorded(&mut self, strokes: Vec<Stroke>) {
        self.one.strokes = strokes;
        self.chosen = None;
    }

    /// A key pressed while the page waits for one.
    pub fn hear(
        &mut self,
        hearing: Hearing,
        key: Key,
        held: &std::collections::BTreeSet<Key>,
    ) -> bool {
        match hearing {
            Hearing::Trigger => match Trigger::pressed(key, held) {
                Some(trigger) => {
                    self.one.trigger = trigger;
                    true
                }
                None => false,
            },
            Hearing::Step => {
                self.one.insert(key, self.chosen);
                self.chosen = None;
                true
            }
            _ => false,
        }
    }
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
    app.input.draft = None;
    let log = format!(
        "{}: {}",
        text::DELETE[crate::i18n::at(cx)],
        title(&app.input, at, crate::i18n::at(cx))
    );
    edit(app, log, |all| drop(all.list.remove(at)), cx);
}

fn save(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    let Some(draft) = app.input.draft.take() else {
        return;
    };
    let language = crate::i18n::at(cx);
    if let Some(problem) = app.input.macros.problem(draft.at, &draft.one) {
        settings_store::show_notice(cx, text::problem(problem)[language].into(), false);
        app.input.draft = Some(draft);
        cx.notify();
        return;
    }
    let log = format!(
        "{}: {}",
        text::SAVE[language],
        trigger(&app.input, draft.one.trigger, language)
    );
    let (at, one) = (draft.at, draft.one);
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
    trigger.title(|key| state.letters.name(key, at))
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
    text::LENGTH[at]
        .replace("{n}", &one.presses().to_string())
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
    state: &InputState,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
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
        Some(draft) => editor(state, draft, ui, at, window, cx),
        None => maker(state, ui, at, cx),
    };
    v_flex()
        .gap_4()
        .child(head)
        .child(body)
        .child(list(state, ui, at, cx))
        .into_any_element()
}

/// The two ways to make a macro.
fn maker(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    if state.macros.is_full() {
        return card(&p).child(body_text(text::FULL[at], &p));
    }
    let new = |this: &mut AflaApp, window: &mut Window, cx: &mut Context<AflaApp>| {
        let one = Macro {
            trigger: this.input.macros.free(),
            ..Default::default()
        };
        this.input.draft = Some(Draft::new(None, one, window, cx));
        cx.notify();
    };
    card(&p)
        .child(headline(
            IconName::Plus,
            text::NEW[at],
            text::PASSWORDS[at],
            &p,
        ))
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .child(button(
                    "input-record",
                    text::RECORD[at],
                    Some(IconName::Keyboard),
                    ButtonKind::Primary,
                    cx.listener(move |this, _: &ClickEvent, window, cx| {
                        new(this, window, cx);
                        start(this, Hearing::Macro, window, cx);
                    }),
                    ui,
                    cx,
                ))
                .child(button(
                    "input-compose",
                    text::COMPOSE[at],
                    Some(IconName::Pencil),
                    ButtonKind::Secondary,
                    cx.listener(move |this, _: &ClickEvent, window, cx| new(this, window, cx)),
                    ui,
                    cx,
                )),
        )
}

/// The keys pressed so far, as they are pressed.
fn recording(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let pressed: Vec<Key> = strokes(&state.recorded)
        .iter()
        .filter(|stroke| stroke.down)
        .map(|stroke| stroke.key)
        .collect();
    let skipped = pressed.len().saturating_sub(LAST_KEYS);
    let keys = pressed[skipped..]
        .iter()
        .map(|key| badge(state.letters.name(*key, at), Tone::Neutral, &p));
    let none = pressed.is_empty();
    card(&p)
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
    state: &InputState,
    draft: &Draft,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    if state.hearing == Some(Hearing::Macro) {
        return recording(state, ui, at, cx);
    }
    let one = &draft.one;
    let number = |label: &'static str, field: &Entity<Field>, cx: &App| {
        text_field(label, field, window, &p, cx).w(size_px(210.))
    };
    let choosing = state.hearing == Some(Hearing::Trigger);
    let starts = v_flex()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(text::STARTS_WITH[at]),
        )
        .child(if choosing {
            stop_button(ui, at, cx)
        } else {
            button(
                "input-trigger",
                trigger(state, one.trigger, at),
                Some(IconName::Keyboard),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, window, cx| {
                    start(this, Hearing::Trigger, window, cx);
                }),
                ui,
                cx,
            )
        });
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
        this.update(cx, |this, cx| {
            let Some(draft) = &mut this.input.draft else {
                return;
            };
            draft.one.repeat = match mode {
                0 => Repeat::Once,
                1 => Repeat::Times(draft.times.read(cx).value().trim().parse().unwrap_or(2)),
                2 => Repeat::Held,
                _ => Repeat::Loop,
            };
            cx.notify();
        });
    });
    let problem = state.macros.problem(draft.at, one);
    card(&p)
        .gap_5()
        .child(headline(
            IconName::Pencil,
            if draft.at.is_some() {
                text::CHANGE
            } else {
                text::NEW
            }[at],
            length(one, at),
            &p,
        ))
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_end()
                .child(
                    text_field(text::NAME[at], &draft.name, window, &p, cx)
                        .flex_1()
                        .min_w(size_px(220.)),
                )
                .child(starts),
        )
        .when(choosing, |card| {
            card.child(body_text(text::TRIGGER_TEXT[at], &p))
        })
        .child(
            v_flex()
                .gap_2()
                .child(section_title(text::HOW_OFTEN[at]))
                .child(h_flex().child(modes))
                .child(body_text(text::REPEAT_TEXT[mode][at], &p)),
        )
        .when(mode > 0, |card| {
            card.child(
                h_flex()
                    .flex_wrap()
                    .gap_4()
                    .when(mode == 1, |row| {
                        row.child(number(text::HOW_MANY[at], &draft.times, cx))
                    })
                    .child(number(text::GAP[at], &draft.gap, cx)),
            )
        })
        .child(keys(state, draft, ui, at, window, cx))
        .children(problem.map(|problem| attention(text::problem(problem)[at], &p)))
        .child(
            h_flex()
                .gap_3()
                .justify_end()
                .child(button(
                    "input-discard",
                    text::DISCARD[at],
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.input.hush();
                        this.input.draft = None;
                        cx.notify();
                    }),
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

/// Every press and release of the draft, to choose and change.
fn keys(
    state: &InputState,
    draft: &Draft,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let chips: Vec<AnyElement> = (draft.one.strokes.iter().enumerate())
        .map(|(place, stroke)| {
            let way = if stroke.down { "↓" } else { "↑" };
            let key = state.letters.name(stroke.key, at);
            let chosen = draft.chosen == Some(place);
            small_button(
                format!("input-stroke-{place}"),
                format!("{way} {key}  {} ms", stroke.wait_ms),
                None,
                if chosen {
                    ButtonKind::Primary
                } else {
                    ButtonKind::Secondary
                },
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if let Some(draft) = &mut this.input.draft {
                        draft.choose((!chosen).then_some(place), window, cx);
                        cx.notify();
                    }
                }),
                ui,
                cx,
            )
        })
        .collect();
    let change = |id: &'static str,
                  label: &'static str,
                  icon,
                  change: fn(&mut Macro, usize) -> Option<usize>,
                  cx: &mut Context<AflaApp>| {
        small_button(
            id,
            label,
            Some(icon),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, window, cx| {
                if let Some(draft) = &mut this.input.draft
                    && let Some(chosen) = draft.chosen
                {
                    let next = change(&mut draft.one, chosen);
                    draft.choose(next, window, cx);
                    cx.notify();
                }
            }),
            ui,
            cx,
        )
    };
    let chosen = draft.chosen.map(|_| {
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_end()
            .child(text_field(text::WAIT[at], &draft.wait, window, &p, cx).w(size_px(210.)))
            .child(change(
                "input-earlier",
                text::EARLIER[at],
                IconName::ArrowLeft,
                |one, at| {
                    let moved = one.move_by_one(at, false);
                    Some(if moved { at - 1 } else { at })
                },
                cx,
            ))
            .child(change(
                "input-later",
                text::LATER[at],
                IconName::ArrowRight,
                |one, at| {
                    let moved = one.move_by_one(at, true);
                    Some(if moved { at + 1 } else { at })
                },
                cx,
            ))
            .child(change(
                "input-remove",
                text::REMOVE[at],
                IconName::Trash,
                |one, at| {
                    one.remove(at);
                    None
                },
                cx,
            ))
    });
    let adding = state.hearing == Some(Hearing::Step);
    v_flex()
        .gap_3()
        .child(section_title(text::KEYS[at]))
        .child(body_text(text::KEYS_LEGEND[at], &p))
        .when(!chips.is_empty(), |card| {
            card.child(h_flex().flex_wrap().gap_2().children(chips))
        })
        .children(chosen)
        .child(if adding {
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(stop_button(ui, at, cx))
                .child(body_text(text::ADDING[at], &p))
        } else {
            h_flex()
                .flex_wrap()
                .gap_3()
                .child(small_button(
                    "input-add",
                    text::ADD[at],
                    Some(IconName::Plus),
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        start(this, Hearing::Step, window, cx);
                    }),
                    ui,
                    cx,
                ))
                .child(small_button(
                    "input-again",
                    text::RECORD_AGAIN[at],
                    Some(IconName::Keyboard),
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, window, cx| {
                        start(this, Hearing::Macro, window, cx);
                    }),
                    ui,
                    cx,
                ))
        })
}

fn list(state: &InputState, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let all = &state.macros.list;
    if all.is_empty() {
        return card(&p).child(body_text(text::NONE[at], &p));
    }
    let taken = state.player.as_ref().map_or(&[][..], |one| &one.taken);
    let rows: Vec<Div> = all
        .iter()
        .enumerate()
        .map(|(place, one)| {
            let keys = trigger(state, one.trigger, at);
            let words = format!("{} · {}", repeat(one.repeat, at), length(one, at));
            v_flex()
                .gap_2()
                .child(
                    h_flex()
                        .flex_wrap()
                        .gap_3()
                        .items_center()
                        .child(
                            row_text(title(state, place, at), words, &p)
                                .flex_1()
                                .min_w(size_px(200.)),
                        )
                        .child(badge(keys, Tone::Neutral, &p))
                        .child(small_button(
                            format!("input-change-{place}"),
                            text::EDIT[at],
                            Some(IconName::Pencil),
                            ButtonKind::Secondary,
                            cx.listener(move |this, _: &ClickEvent, window, cx| {
                                this.input.hush();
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
                .when(taken.contains(&place), |row| {
                    row.child(attention(text::TAKEN[at], &p))
                })
        })
        .collect();
    card(&p)
        .gap_4()
        .child(section_title(text::LIST[at]))
        .children(rows)
        .child(body_text(text::HOW_TO_STOP[at], &p))
}

/// The program chosen for the macro being made.
pub fn aim(_: &mut AflaApp, _: super::picker::Found, _: &mut Context<AflaApp>) {}
