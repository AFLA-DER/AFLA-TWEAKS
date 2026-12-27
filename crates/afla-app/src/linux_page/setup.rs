//! What the person chooses before a Linux is installed: with or without a
//! desktop, the account in it and how much of the PC it may use. The page has
//! the same limits in a card of their own: they hold for every Linux.

use std::sync::{Mutex, PoisonError};

use afla_core::distributions::Family;
use afla_core::linux::{DESKTOP_MEMORY, Facts, Limit, user_like, valid_user};
use afla_core::originals::Original;
use afla_system::linux;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::*;

use super::{Account, LinuxState, Plan, Work, open, sheet, start};
use crate::app::{AflaApp, field_label};
use crate::i18n::{Both, Tr, linux as text};
use crate::input_page::reel::{self, Back, Look, Target};
use crate::power_page::in_background;
use crate::settings_store::{change_with_original, originals};
use crate::theme::Palette;
use crate::widgets::*;

/// Of the limits, in the originals.
pub const PREFIX: &str = "linux/";

/// One change of the file at a time.
static CHANGING: Mutex<()> = Mutex::new(());

/// A distribution about to be installed.
pub struct Setup {
    name: String,
    title: String,
    /// None: only the terminal can be had.
    desktop: Option<bool>,
    user: Entity<InputState>,
    pass: Entity<InputState>,
    again: Entity<InputState>,
    /// "Install" was pressed: what is missing shows.
    tried: bool,
    _typed: [Subscription; 3],
}

/// A field that can't stay as it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Wrong {
    User,
    Pass,
    Again,
}

impl Setup {
    fn wrong(&self, cx: &App) -> Option<Wrong> {
        let pass = self.pass.read(cx).value();
        if !valid_user(&self.user.read(cx).value()) {
            Some(Wrong::User)
        } else if pass.is_empty() {
            Some(Wrong::Pass)
        } else {
            (pass != self.again.read(cx).value()).then_some(Wrong::Again)
        }
    }
}

/// Opens the questions before an installation.
pub fn begin(
    app: &mut AflaApp,
    name: &str,
    title: &str,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) {
    let here = std::env::var("USERNAME").unwrap_or_default();
    let user = cx.new(|cx| InputState::new(window, cx).default_value(user_like(&here)));
    let [pass, again] = [(); 2].map(|_| cx.new(|cx| InputState::new(window, cx).masked(true)));
    let typed = [&user, &pass, &again].map(|field| {
        cx.subscribe_in(
            field,
            window,
            |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::PressEnter { .. } => install(this, window, cx),
                _ => cx.notify(),
            },
        )
    });
    pass.update(cx, |pass, cx| pass.focus(window, cx));
    app.linux.setup = Some(Setup {
        name: name.to_string(),
        title: title.to_string(),
        desktop: (Family::of(name).and_then(|family| family.desktop(false))).map(|_| true),
        user,
        pass,
        again,
        tried: false,
        _typed: typed,
    });
    cx.notify();
}

fn install(app: &mut AflaApp, window: &mut Window, cx: &mut Context<AflaApp>) {
    let Some(setup) = &mut app.linux.setup else {
        return;
    };
    setup.tried = true;
    cx.notify();
    if let Some(wrong) = setup.wrong(cx) {
        let field = match wrong {
            Wrong::User => &setup.user,
            Wrong::Pass => &setup.pass,
            Wrong::Again => &setup.again,
        };
        return (field.clone()).update(cx, |field, cx| field.focus(window, cx));
    }
    let Some(setup) = app.linux.setup.take() else {
        return;
    };
    window.focus(&app.focus, cx);
    let plan = Plan {
        install: true,
        account: Some(Account {
            user: setup.user.read(cx).value().to_string(),
            pass: setup.pass.read(cx).value().to_string(),
        }),
        desktop: setup.desktop == Some(true),
    };
    start(app, Work::install(setup.name, setup.title, plan), cx);
}

/// Changes a limit, from its slider; the usual value means none.
pub fn set_limit(
    app: &mut AflaApp,
    limit: Limit,
    dialog: bool,
    value: u32,
    cx: &mut Context<AflaApp>,
) {
    let Some(facts) = &app.linux.facts else {
        return;
    };
    let mut limits = facts.limits;
    let before = *limit.place(&mut limits);
    let value = (value != facts.usual(limit)).then_some(value);
    if before != value {
        let name = text::limit(limit)[crate::i18n::at(cx)];
        let target = Some(Target::Linux(limit, dialog));
        reel::remember(name, target, Back::Linux(limit, before), cx);
        put_limit(app, limit, value, cx);
    }
}

/// Writes a limit, with its original kept first. With no Linux open it holds
/// at once; otherwise the page says from when.
pub fn put_limit(app: &mut AflaApp, limit: Limit, value: Option<u32>, cx: &mut Context<AflaApp>) {
    let Some(facts) = &mut app.linux.facts else {
        return;
    };
    *limit.place(&mut facts.limits) = value;
    app.linux.limits_wait = true;
    // Development builds only: a made-up page changes nothing.
    if crate::app::dev_env("AFLA_DEV_LINUX").is_some() {
        return cx.notify();
    }
    let log = format!("{}{} = {value:?}", PREFIX, limit.key());
    let job = move || {
        write(limit, value)?;
        if linux::running().is_empty() {
            linux::shutdown()?;
        }
        Ok(())
    };
    in_background(job, None, log, open, cx);
}

fn write(limit: Limit, value: Option<u32>) -> Result<(), String> {
    let _one = CHANGING.lock().unwrap_or_else(PoisonError::into_inner);
    let before = *limit.place(&mut linux::limits());
    let [was, now] = [before, value].map(|value| value.map(Original::Number));
    let key = format!("{PREFIX}{}", limit.key());
    change_with_original(&key, was, now, || linux::set_limit(limit, value))
}

fn of_key(rest: &str) -> Option<Limit> {
    Limit::ALL.into_iter().find(|limit| limit.key() == rest)
}

/// Puts a limit back as it was, from Backup.
pub fn undo(key: &str) -> Result<(), String> {
    let limit = (key.strip_prefix(PREFIX).and_then(of_key)).ok_or("unknown key")?;
    let all = originals();
    match all.get(key).ok_or("no original")? {
        Some(Original::Number(before)) => write(limit, Some(*before)),
        None => write(limit, None),
        Some(Original::Text(_)) => Err("not a number".into()),
    }
}

pub fn change_title(rest: &str, at: usize) -> String {
    of_key(rest).map_or_else(|| rest.to_string(), |limit| text::limit(limit)[at].into())
}

/// The limits, one under the other; `dialog`: in the one of an installation.
fn limits(
    facts: &Facts,
    dialog: bool,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> [Div; 2] {
    let p = ui.p;
    let size = |mb: u32| afla_core::format::bytes(u64::from(mb) << 20);
    Limit::ALL.map(|limit| {
        let now = facts.may_use(limit);
        let (icon, note) = match limit {
            Limit::Processors => {
                let all = facts.usual(limit).to_string();
                (
                    IconName::Cpu,
                    text::PROCESSORS_NOTE[at].replace("{all}", &all),
                )
            }
            Limit::Memory if now < DESKTOP_MEMORY => {
                (IconName::MemoryStick, text::MEMORY_LOW[at].to_string())
            }
            Limit::Memory => {
                let half = size(facts.usual(limit));
                (
                    IconName::MemoryStick,
                    text::MEMORY_ROW[at].replace("{half}", &half),
                )
            }
        };
        let name = text::limit(limit)[at];
        let look = Look {
            name,
            values: facts.choices(limit),
            now,
            exact: false,
            show: &|value| match limit {
                Limit::Processors => value.to_string(),
                Limit::Memory => size(value),
            },
        };
        let reel = reel::render(Target::Linux(limit, dialog), look, ui, at, window, cx);
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .pt_3()
            .border_t_1()
            .border_color(p.border)
            .child(Icon::new(icon).size(size_px(17.)).text_color(p.accent))
            .child(
                v_flex()
                    .flex_1()
                    .min_w(size_px(220.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                    .child(div().text_xs().text_color(p.muted).child(note)),
            )
            .child(reel)
    })
}

/// How much of the PC every Linux may use.
pub fn limits_card(
    state: &LinuxState,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let facts = state.facts.as_ref().filter(|_| state.ready())?;
    let changed = facts.limits != Default::default();
    let head = headline(IconName::Gauge, text::LIMITS[at], text::LIMITS_TEXT[at], &p).children(
        changed.then(|| {
            small_button(
                "linux-limits-usual",
                text::USUAL[at],
                Some(IconName::Undo2),
                ButtonKind::Ghost,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    for limit in Limit::ALL {
                        let usual = this.linux.facts.as_ref().map(|facts| facts.usual(limit));
                        if let Some(usual) = usual {
                            set_limit(this, limit, false, usual, cx);
                        }
                    }
                }),
                ui,
                cx,
            )
        }),
    );
    let waits = (state.limits_wait && !facts.running.is_empty()).then(|| {
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .pt_3()
            .border_t_1()
            .border_color(p.border)
            .child(status_line(IconName::Clock, text::LIMITS_WAIT[at], &p).flex_1())
            .child(small_button(
                "linux-limits-now",
                text::CLOSE_ALL[at],
                Some(IconName::Power),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.linux.ask = Some(super::Ask::Close(None));
                    cx.notify();
                }),
                ui,
                cx,
            ))
    });
    Some(
        card(&p)
            .gap_3()
            .child(head)
            .children(limits(facts, false, ui, at, window, cx))
            .children(waits),
    )
}

/// A field with its name and, when something is wrong, what.
fn field(name: Both, input: impl IntoElement, wrong: Option<Both>, at: usize, p: &Palette) -> Div {
    v_flex()
        .flex_1()
        .min_w(size_px(170.))
        .gap_1p5()
        .child(field_label(name[at]))
        .child(input)
        .children(wrong.map(|wrong| div().text_xs().text_color(p.danger_text).child(wrong[at])))
}

fn section(title: Both, words: Both, at: usize, p: &Palette) -> Div {
    v_flex()
        .gap_1()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title[at]))
        .child(div().text_xs().text_color(p.muted).child(words[at]))
}

pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let setup = app.linux.setup.as_ref()?;
    let title = text::SETUP[at].replace("{name}", &setup.title);
    let how = match setup.desktop {
        None => body_text(text::ONLY_TERMINAL[at], &p).into_any_element(),
        Some(desktop) => {
            let factor = crate::settings_store::settings(cx).text_factor();
            let mut grid = fitting_grid("linux-how", 2, 250. * factor, cx).gap_3();
            for (with, icon, [name, note]) in [
                (true, IconName::Monitor, text::WITH_DESKTOP),
                (false, IconName::Terminal, text::WITHOUT_DESKTOP),
            ] {
                let key = format!("linux-how-{with}");
                let content = v_flex()
                    .px_4()
                    .py_3()
                    .gap_1()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(Icon::new(icon).size(size_px(16.)).text_color(p.accent))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(name[at])),
                    )
                    .child(div().text_xs().text_color(p.muted).child(note[at]))
                    .id(SharedString::from(key.clone()))
                    .role(Role::RadioButton)
                    .aria_label(name[at])
                    .aria_selected(desktop == with)
                    .tab_index(0)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        if let Some(setup) = &mut this.linux.setup {
                            setup.desktop = Some(with);
                        }
                        cx.notify();
                    }));
                grid = grid.child(choice_card(key, desktop == with, content, ui, cx));
            }
            grid.into_any_element()
        }
    };
    let wrong = setup.wrong(cx);
    let tried = |which| setup.tried && wrong == Some(which);
    // A name is wrong as soon as it is typed.
    let bad_name =
        wrong == Some(Wrong::User) && (setup.tried || !setup.user.read(cx).value().is_empty());
    let account = v_flex()
        .gap_3()
        .child(section(text::ACCOUNT, text::ACCOUNT_NOTE, at, &p))
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_start()
                .child(field(
                    text::USER,
                    Input::new(&setup.user),
                    bad_name.then_some(text::USER_WRONG),
                    at,
                    &p,
                ))
                .child(field(
                    text::PASSWORD,
                    Input::new(&setup.pass).mask_toggle(),
                    tried(Wrong::Pass).then_some(text::PASSWORD_WRONG),
                    at,
                    &p,
                ))
                .child(field(
                    text::PASSWORD_AGAIN,
                    Input::new(&setup.again).mask_toggle(),
                    tried(Wrong::Again).then_some(text::NOT_THE_SAME),
                    at,
                    &p,
                )),
        );
    let resources = app.linux.facts.as_ref().map(|facts| {
        v_flex()
            .gap_3()
            .child(section(text::LIMITS, text::LIMITS_TEXT, at, &p))
            .children(limits(facts, true, ui, at, window, cx))
    });
    let shut =
        |this: &mut AflaApp, _: &ClickEvent, window: &mut Window, cx: &mut Context<AflaApp>| {
            this.linux.setup = None;
            window.focus(&this.focus, cx);
            cx.notify();
        };
    let head = h_flex()
        .gap_4()
        .items_center()
        .child(sheet::mark(&setup.name, &setup.title, 40., ui))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(text_px(22.))
                .line_height(text_px(27.5))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child(title.clone()),
        )
        .child(icon_button(
            "linux-setup-close",
            IconName::X,
            tr.close,
            34.,
            p.surface,
            Some(Box::new(cx.listener(shut))),
            ui,
            cx,
        ));
    let body = v_flex()
        .gap_6()
        // Clear of the scrollbar.
        .pr_3()
        .child(
            v_flex()
                .gap_3()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(text::HOW[at]))
                .child(how),
        )
        .child(account)
        .children(resources);
    let weight = (app.linux.listed(&setup.name)).and_then(|one| sheet::weight(one, at));
    let weight = weight.map(|mut said| {
        if setup.desktop == Some(true) {
            said.push_str(text::AND_DESKTOP[at]);
        }
        body_text(said, &p).text_xs()
    });
    let panel = crate::details::panel("linux-setup", title, 660., &p)
        .child(head)
        .child(crate::app::dialog_body("linux-setup-body", body))
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(div().flex_1().min_w(size_px(160.)).children(weight))
                .child(button(
                    "linux-setup-no",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(shut),
                    ui,
                    cx,
                ))
                .child(button(
                    "linux-setup-yes",
                    text::INSTALL[at],
                    Some(IconName::Download),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, window, cx| install(this, window, cx)),
                    ui,
                    cx,
                )),
        );
    Some(crate::app::modal(
        "linux-setup-backdrop",
        panel,
        cx.listener(shut),
    ))
}
