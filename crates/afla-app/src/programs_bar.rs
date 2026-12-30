//! Programs: the bar of the chosen programs, floating at the bottom of the
//! page (proposal 7, the user's choice of 28/11/2026), and what opens from
//! it: "Later…" (put the installs or updates off to a time), "Order and mode"
//! (Pro) and the question before uninstalling.
//!
//! The bar stays out of the fixed part at the top, so choosing programs no
//! longer makes it taller.

use afla_core::format;
use afla_core::schedule::{LaterChoice, civil, local_parts};
use afla_core::settings::{Settings, UiMode};
use afla_core::winget::InstallKind;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{AflaApp, modal};
use crate::i18n::Tr;
use crate::i18n::uninstall as text;
use crate::programs_page::{chosen_list, chosen_mut, order_panel, request_install, updatable_ids};
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, GlowKind, R_CONTROL, R_PANEL, Rest, Ui, button, card, glow, icon_badge,
    icon_button, size_px, small_button,
};

/// What is open over the Programs page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProgramsPopup {
    /// "Later…" for installing (Catalog) or updating (Installed).
    Later(InstallKind),
    /// Pro: "Order and mode".
    Order(InstallKind),
    /// "Uninstall N programs?"
    Uninstall,
}

/// The time picked in "Later…".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaterPick {
    Ready(LaterChoice),
    /// A day (`day_shift` from today) and a time.
    Custom,
}

/// The choices in "Later…".
#[derive(Clone, Copy, Debug)]
pub struct LaterDraft {
    pub pick: LaterPick,
    pub day_shift: i64,
    pub minutes: u16,
    /// A notification when it is done.
    pub notify: bool,
    /// A Windows notification when it starts (ticked at first).
    pub notify_start: bool,
    /// A Windows notification before it starts, `notice_amount` minutes (or
    /// hours) before.
    pub notice: bool,
    pub notice_amount: u16,
    pub notice_hours: bool,
}

impl LaterDraft {
    /// How many minutes before the start the notice comes, when it is on.
    pub fn notice_minutes(self) -> Option<u32> {
        self.notice.then(|| {
            let amount = u32::from(crate::sched_fields::clamp_notice(
                self.notice_amount,
                self.notice_hours,
            ));
            if self.notice_hours {
                amount * 60
            } else {
                amount
            }
        })
    }
}

impl Default for LaterDraft {
    fn default() -> Self {
        Self {
            pick: LaterPick::Ready(LaterChoice::Night),
            day_shift: 1,
            minutes: 14 * 60 + 30,
            notify: true,
            notify_start: true,
            notice: false,
            notice_amount: 30,
            notice_hours: false,
        }
    }
}

/// The kind the bar acts on: updates on Installed, installs on Catalog.
fn bar_kind(s: Settings) -> InstallKind {
    if s.programs.installed_view {
        InstallKind::Update
    } else {
        InstallKind::Install
    }
}

/// The bar at the bottom, while programs are chosen.
pub fn floating_bar(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = ui.p;
    let kind = bar_kind(s);
    let installed = kind == InstallKind::Update;
    let chosen = chosen_list(&app.programs, kind);
    if chosen.is_empty() {
        return None;
    }
    let count = chosen.len();
    let size: u64 = chosen
        .iter()
        .filter_map(|(id, _)| app.programs.size_of(id))
        .sum();
    // On Installed only those with a newer version update; all can go away.
    let ready = if installed {
        let updatable = updatable_ids(&app.programs);
        chosen
            .iter()
            .filter(|(id, _)| updatable.contains(&id.to_lowercase()))
            .count()
    } else {
        count
    };
    let mut title = if count == 1 {
        tr.programs_selected_one.to_string()
    } else {
        tr.programs_selected_many
            .replace("{count}", &count.to_string())
    };
    if size > 0 {
        title = format!("{title} · {}", format::bytes(size));
    }
    let names = chosen
        .iter()
        .map(|(_, name)| name)
        .collect::<Vec<_>>()
        .join(", ");
    let popup = app.programs.popup;
    let mut row = h_flex()
        .id("programs-bar")
        .w(size_px(980.))
        .max_w(relative(0.96))
        .flex_wrap()
        .gap_2()
        .items_center()
        .pl_4()
        .pr_2()
        .py_2()
        .rounded(px(R_PANEL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .shadow({
            let mut shadows = p.card_shadow();
            shadows.push(crate::widgets::glow_shadow(p.float_shadow, 40., false));
            shadows
        })
        .occlude()
        .child(icon_badge(IconName::CheckCheck, p.accent, 30., &p))
        .child(
            v_flex()
                .flex_1()
                .min_w(size_px(120.))
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(div().truncate().text_xs().text_color(p.muted).child(names)),
        )
        .child(button(
            "programs-bar-clear",
            tr.programs_clear_selection,
            Some(IconName::Close),
            ButtonKind::Ghost,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                chosen_mut(&mut this.programs, kind).clear();
                this.programs.popup = None;
                cx.notify();
            }),
            ui,
            cx,
        ));
    if installed {
        row = row.child(button(
            "programs-bar-uninstall",
            format!("{} ({count})", tr.programs_uninstall),
            Some(IconName::Trash),
            ButtonKind::Danger,
            cx.listener(|this, _: &ClickEvent, _, cx| {
                crate::uninstall_open::ask(this, cx);
            }),
            ui,
            cx,
        ));
    }
    if ready > 0 {
        let toggle = move |target: ProgramsPopup| {
            move |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
                this.programs.popup = (this.programs.popup != Some(target)).then_some(target);
                cx.notify();
            }
        };
        row = row.child(button(
            "programs-bar-later",
            tr.programs_later,
            Some(IconName::Clock),
            if popup == Some(ProgramsPopup::Later(kind)) {
                ButtonKind::Choice(true)
            } else {
                ButtonKind::Secondary
            },
            cx.listener(toggle(ProgramsPopup::Later(kind))),
            ui,
            cx,
        ));
        if s.mode == UiMode::Pro {
            row = row.child(button(
                "programs-bar-order",
                tr.programs_order_mode,
                Some(IconName::ListOrdered),
                if popup == Some(ProgramsPopup::Order(kind)) {
                    ButtonKind::Choice(true)
                } else {
                    ButtonKind::Secondary
                },
                cx.listener(toggle(ProgramsPopup::Order(kind))),
                ui,
                cx,
            ));
        }
        row = row.child(button(
            "programs-bar-go",
            format!(
                "{} ({ready})",
                if installed {
                    tr.programs_update
                } else {
                    tr.programs_install
                }
            ),
            Some(if installed {
                IconName::RefreshCw
            } else {
                IconName::Download
            }),
            ButtonKind::Primary,
            cx.listener(move |this, _: &ClickEvent, _, cx| request_install(this, kind, cx)),
            ui,
            cx,
        ));
    }
    Some(
        h_flex()
            .absolute()
            .left_0()
            .right_0()
            .bottom(size_px(16.))
            .justify_center()
            .child(row)
            .into_any_element(),
    )
}

/// What opens over the bar ("Later…", "Order and mode") with a catcher
/// around it (a click outside closes it), or the uninstall question.
pub fn popup(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let panel = match app.programs.popup? {
        ProgramsPopup::Uninstall => return Some(uninstall_question(app, ui, tr, cx)),
        ProgramsPopup::Later(kind) => {
            crate::app::scroll_area("programs-later", later_panel(app, kind, ui, tr, cx))
                .into_any_element()
        }
        ProgramsPopup::Order(kind) => {
            crate::app::scroll_area("programs-order", order_panel(app, kind, ui, tr, s, cx))
                .into_any_element()
        }
    };
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                div()
                    .id("programs-popup-catcher")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.programs.popup = None;
                        cx.notify();
                    })),
            )
            .child(crate::motion::pop_in(
                h_flex()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom(size_px(92.))
                    // Up to near the top: a tall panel scrolls instead of leaving the window.
                    .top(size_px(12.))
                    .items_end()
                    .justify_center()
                    .child(panel),
                "programs-popup-in",
                // From the bar below it.
                crate::motion::POP_SHIFT,
                ui.m,
            ))
            .into_any_element(),
    )
}

/// "Uninstall N programs?" with their names; Cancel or Uninstall.
fn uninstall_question(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let p = ui.p;
    let at = crate::i18n::at(cx);
    let chosen = &app.programs.chosen_installed;
    let title = match chosen.iter().next() {
        Some((_, name)) if chosen.len() == 1 => tr.uninstall_title_one.replace("{name}", name),
        _ => tr
            .uninstall_title_many
            .replace("{count}", &chosen.len().to_string()),
    };
    // Each program with its icon; what other programs need, marked.
    let mut names = h_flex().gap_2().flex_wrap();
    let mut needed: Vec<String> = Vec::new();
    let (own, others): (Vec<_>, Vec<_>) =
        (chosen.iter()).partition(|(_, name)| crate::uninstall_open::is_own(name));
    let with_own = !own.is_empty();
    for (id, name) in others.into_iter().chain(own) {
        let system = app.programs.is_system(id);
        if system {
            needed.push(name.to_string());
        }
        names = names.child(
            h_flex()
                .gap_2()
                .items_center()
                .pl_1()
                .pr_3()
                .py_1()
                .rounded(px(R_CONTROL))
                .bg(p.background)
                .border_1()
                .border_color(if system { p.accent } else { p.border })
                .child(crate::programs_page::installed_icon(app, id, name, 22., &p))
                .child(div().text_sm().child(name.to_string())),
        );
    }
    // In red, with the shield: what the user should know before going on.
    let warning = |text: String| {
        h_flex()
            .gap_2()
            .items_start()
            .child(
                Icon::new(IconName::ShieldAlert)
                    .size(size_px(16.))
                    .text_color(p.danger),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(p.danger_text)
                    .child(text),
            )
    };
    let still_open = &app.programs.still_open;
    let running = still_open.names().map(|names| {
        let text = if still_open.stuck {
            text::STUCK
        } else {
            text::STILL_OPEN
        };
        text[at].replace("{names}", &names)
    });
    let go = if still_open.closing {
        text::CLOSING[at]
    } else if running.is_some() && !still_open.stuck {
        text::CLOSE_AND_GO[at]
    } else {
        tr.programs_uninstall
    };
    let find = !crate::settings_store::settings(cx).programs.skip_leftovers;
    let find_box = h_flex()
        .id("programs-uninstall-find")
        .gap_3()
        .items_start()
        .p_3()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .cursor_pointer()
        .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
            crate::settings_store::save_view(cx, |s| s.programs.skip_leftovers = find);
        }))
        .child(check_box(find, &p).mt_0p5())
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.uninstall_find),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(p.muted)
                        .child(tr.uninstall_find_desc),
                ),
        );
    let close = |this: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        this.programs.popup = None;
        cx.notify();
    };
    let panel = card(&p)
        .id("programs-uninstall")
        .w(size_px(520.))
        .max_w(relative(0.92))
        .occlude()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Trash, p.accent, 40., &p))
                .child(
                    div()
                        .flex_1()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(title),
                ),
        )
        .child(names)
        .child(div().text_sm().text_color(p.muted).child(tr.uninstall_text))
        .when(with_own, |panel| {
            panel.child(
                div()
                    .text_sm()
                    .text_color(p.muted)
                    .child(text::OWN_LAST[at]),
            )
        })
        .when(!needed.is_empty(), |panel| {
            panel.child(warning(
                tr.uninstall_system_warning
                    .replace("{names}", &needed.join(", ")),
            ))
        })
        .when_some(running, |panel, text| {
            panel.child(
                warning(text).when(!app.programs.still_open.closing, |line| {
                    line.child(small_button(
                        "programs-uninstall-close",
                        text::CLOSE_NOW[at],
                        Some(IconName::X),
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            crate::uninstall_open::close_open(this, false, cx)
                        }),
                        ui,
                        cx,
                    ))
                }),
            )
        })
        .when_some(still_open.unknown(), |panel, names| {
            let words = text::CANT_TELL[at].replace("{names}", &names);
            panel.child(div().text_sm().text_color(p.muted).child(words))
        })
        .child(find_box)
        .child(
            h_flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(button(
                    "programs-uninstall-cancel",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(close),
                    ui,
                    cx,
                ))
                .child(button(
                    "programs-uninstall-go",
                    go,
                    Some(IconName::Trash),
                    ButtonKind::Danger,
                    cx.listener(|this, _: &ClickEvent, _, cx| crate::uninstall_open::go(this, cx)),
                    ui,
                    cx,
                )),
        );
    modal("programs-uninstall-backdrop", panel, cx.listener(close))
}

/// "13:30".
pub fn clock(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// "oggi", "domani", or "lunedì 30/11".
pub fn day_name(now: u64, offset: i64, day_shift: i64, tr: &'static Tr) -> String {
    match day_shift {
        0 => tr.later_today.to_string(),
        1 => tr.later_tomorrow.to_string(),
        _ => {
            let (days, weekday, _) = local_parts(now, offset);
            let day = days + day_shift;
            let (_, month, date) = civil(day);
            let weekday = (i64::from(weekday) + day_shift).rem_euclid(7) as usize;
            format!("{} {date:02}/{month:02}", tr.weekdays[weekday])
        }
    }
}

/// "Later…": tonight, overnight, tomorrow morning or a day and time; a
/// notification when it is done.
fn later_panel(
    app: &AflaApp,
    kind: InstallKind,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Stateful<Div> {
    let p = ui.p;
    let (now, offset) = (crate::schedule::now(), crate::schedule::local_offset());
    let draft = app.programs.later;
    let chosen = chosen_list(&app.programs, kind);
    let size: u64 = chosen
        .iter()
        .filter_map(|(id, _)| app.programs.size_of(id))
        .sum();
    let mut subtitle = if chosen.len() == 1 {
        tr.programs_selected_one.to_string()
    } else {
        tr.programs_selected_many
            .replace("{count}", &chosen.len().to_string())
    };
    if size > 0 {
        subtitle = format!("{subtitle} · {}", format::bytes(size));
    }
    let mut choices: Vec<(LaterPick, String)> = Vec::new();
    for (choice, label) in [
        (LaterChoice::Tonight, tr.later_tonight),
        (LaterChoice::Night, tr.later_night),
        (LaterChoice::TomorrowMorning, tr.later_morning),
    ] {
        if choice.at(now, offset).is_some() {
            choices.push((LaterPick::Ready(choice), label.to_string()));
        }
    }
    choices.push((LaterPick::Custom, tr.later_custom.to_string()));
    let mut list = v_flex().gap_1();
    for (index, (pick, label)) in choices.into_iter().enumerate() {
        let on = draft.pick == pick;
        let key = format!("programs-later-{index}");
        let row = h_flex()
            .id(ElementId::Name(key.clone().into()))
            .gap_3()
            .items_center()
            .px_3()
            .py_2()
            .rounded(px(R_CONTROL))
            .border_1()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.programs.later.pick = pick;
                cx.notify();
            }))
            .child(radio(on, &p))
            .child(div().text_sm().child(label));
        let rest = if on {
            Rest::selected(&p)
        } else {
            Rest::on(p.surface)
        };
        list = list.child(glow(row, key, GlowKind::Control, rest, ui, cx));
    }
    let mut panel = card(&p)
        .id("programs-later")
        .max_h_full()
        .w(size_px(380.))
        .max_w(relative(0.92))
        .gap_3()
        .border_color(p.border_strong)
        .occlude()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Clock, p.accent, 32., &p))
                .child(
                    v_flex()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(
                            if kind == InstallKind::Install {
                                tr.later_install_title
                            } else {
                                tr.later_update_title
                            },
                        ))
                        .child(div().text_xs().text_color(p.muted).child(subtitle)),
                ),
        )
        .child(list);
    if draft.pick == LaterPick::Custom {
        let step = |key: &'static str,
                    icon: IconName,
                    label: &'static str,
                    can: bool,
                    edit: fn(&mut LaterDraft),
                    cx: &mut Context<AflaApp>| {
            let on_click: Option<crate::widgets::ClickHandler> = can.then(|| {
                Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    edit(&mut this.programs.later);
                    cx.notify();
                })) as crate::widgets::ClickHandler
            });
            icon_button(key, icon, label, 30., p.surface, on_click, ui, cx)
        };
        // Day and time can be typed ("30/11/2026", "17:30") or stepped.
        let fields = &app.sched_fields;
        let caption = |text: &'static str| {
            div()
                .w(size_px(44.))
                .flex_shrink_0()
                .text_xs()
                .text_color(p.muted)
                .child(text)
        };
        panel = panel
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(caption(tr.later_day))
                    .child(step(
                        "programs-later-day-before",
                        IconName::ChevronLeft,
                        tr.later_day_before,
                        draft.day_shift > 0,
                        |draft| draft.day_shift -= 1,
                        cx,
                    ))
                    .child(crate::sched_fields::text_box(
                        "programs-later-date",
                        &fields.later_date,
                        tr.later_day,
                        112.,
                        ui,
                    ))
                    .child(step(
                        "programs-later-day-after",
                        IconName::ChevronRight,
                        tr.later_day_after,
                        draft.day_shift < crate::sched_fields::LATER_DAYS,
                        |draft| draft.day_shift += 1,
                        cx,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(p.dim)
                            .child(day_name(now, offset, draft.day_shift, tr)),
                    ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(caption(tr.later_time))
                    .child(step(
                        "programs-later-earlier",
                        IconName::Minus,
                        tr.sched_earlier,
                        true,
                        |draft| draft.minutes = (draft.minutes + 1440 - 30) % 1440,
                        cx,
                    ))
                    .child(crate::sched_fields::text_box(
                        "programs-later-time",
                        &fields.later_time,
                        tr.later_time,
                        112.,
                        ui,
                    ))
                    .child(step(
                        "programs-later-later",
                        IconName::Plus,
                        tr.sched_later,
                        true,
                        |draft| draft.minutes = (draft.minutes + 30) % 1440,
                        cx,
                    )),
            );
    }
    let tick = |key: &'static str,
                on: bool,
                text: &'static str,
                flip: fn(&mut LaterDraft),
                cx: &mut Context<AflaApp>| {
        h_flex()
            .id(key)
            .gap_2()
            .items_center()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                flip(&mut this.programs.later);
                cx.notify();
            }))
            .child(check_box(on, &p))
            .child(div().text_sm().child(text))
    };
    // The notice before: a number and minutes or hours, up to 24 hours.
    let unit = |hours: bool, text: &'static str, cx: &mut Context<AflaApp>| {
        small_button(
            if hours {
                "programs-later-hours"
            } else {
                "programs-later-minutes"
            },
            text,
            None,
            ButtonKind::Choice(draft.notice_hours == hours),
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                let later = &mut this.programs.later;
                later.notice_hours = hours;
                later.notice_amount = crate::sched_fields::clamp_notice(later.notice_amount, hours);
                cx.notify();
            }),
            ui,
            cx,
        )
    };
    let mut notice_row = h_flex().gap_2().items_center().flex_wrap().child(tick(
        "programs-later-notice",
        draft.notice,
        tr.later_notice,
        |draft| draft.notice = !draft.notice,
        cx,
    ));
    if draft.notice {
        notice_row = notice_row
            .child(crate::zoom_bar::field(
                crate::sched_fields::notice_zoom(tr, draft.notice_hours),
                &app.sched_fields.notice,
                ui,
                tr,
                cx,
            ))
            .child(unit(false, tr.later_minutes, cx))
            .child(unit(true, tr.later_hours, cx));
    }
    panel
        .child(tick(
            "programs-later-start",
            draft.notify_start,
            tr.later_notify_start,
            |draft| draft.notify_start = !draft.notify_start,
            cx,
        ))
        .child(notice_row)
        .child(tick(
            "programs-later-notify",
            draft.notify,
            tr.later_notify,
            |draft| draft.notify = !draft.notify,
            cx,
        ))
        .child(div().text_xs().text_color(p.dim).child(tr.later_note))
        .child(
            h_flex()
                .flex_wrap()
                .justify_end()
                .gap_2()
                .child(button(
                    "programs-later-cancel",
                    tr.cancel,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.programs.popup = None;
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .child(button(
                    "programs-later-go",
                    tr.later_schedule,
                    Some(IconName::CalendarClock),
                    ButtonKind::Primary,
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        crate::schedule::put_off(this, kind, cx);
                    }),
                    ui,
                    cx,
                )),
        )
}

/// A round choice: a red ring when picked.
pub fn radio(on: bool, p: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .size(size_px(16.))
        .rounded_full()
        .when(on, |dot| {
            dot.border(size_px(5.))
                .border_color(p.accent_fill)
                .bg(p.on_accent)
        })
        .when(!on, |dot| dot.border_1().border_color(p.border_strong))
}

/// The same, grey, for a choice that doesn't count now (its feature is off).
pub fn radio_muted(on: bool, p: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .size(size_px(16.))
        .rounded_full()
        .when(on, |dot| {
            dot.border(size_px(5.)).border_color(p.dim).bg(p.surface)
        })
        .when(!on, |dot| dot.border_1().border_color(p.border_strong))
}

pub use crate::widgets::check_box;

#[cfg(test)]
mod tests {
    use super::{LaterDraft, LaterPick, clock};
    use afla_core::schedule::LaterChoice;

    #[test]
    fn times_read_like_a_clock() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(20 * 60 + 5), "20:05");
        assert_eq!(clock(23 * 60 + 59), "23:59");
    }

    #[test]
    fn later_starts_on_the_night() {
        let draft = LaterDraft::default();
        assert_eq!(draft.pick, LaterPick::Ready(LaterChoice::Night));
        assert!(draft.notify);
    }
}
