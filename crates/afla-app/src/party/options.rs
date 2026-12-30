//! The New Year theme in Settings › Appearance, the warning before its first
//! flash, and its place on the Home.

use afla_core::party::{Eve, Left, eve, in_season};
use afla_core::settings::Settings;
use chrono::{Datelike as _, Local, TimeZone as _};
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::{Both, party as text};
use crate::settings_store;
use crate::switch::switch;
use crate::widgets::{
    ButtonKind, R_PANEL, Ui, button, card, icon_badge, icon_button, section_title, size_px,
};

/// The warning is open.
struct Ask;
impl Global for Ask {}

pub fn ask(cx: &mut App) {
    cx.set_global(Ask);
    cx.refresh_windows();
}

/// Closes the warning, the theme as it was; false when it was not open.
pub fn close(cx: &mut App) -> bool {
    let open = cx.has_global::<Ask>();
    if open {
        cx.remove_global::<Ask>();
        cx.refresh_windows();
    }
    open
}

/// Turns the theme on or off; the first time the warning comes before.
pub fn turn(cx: &mut App) {
    let s = settings_store::settings(cx);
    if !s.party && !s.party_told {
        ask(cx);
    } else {
        settings_store::update(cx, |s| s.party = !s.party);
    }
}

fn accept(flashes: bool, cx: &mut App) {
    close(cx);
    settings_store::update(cx, |s| {
        s.party = true;
        s.party_told = true;
        s.party_flashes = flashes;
    });
}

pub fn rows(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Vec<Div> {
    let at = s.language as usize;
    let mut row = |key, on, [name, words]: [Both; 2], act: fn(&mut App)| {
        let control = switch(key, on, move |_, _, cx| act(cx), ui, cx);
        crate::settings_page::row(name[at], words[at], control, &ui.p)
    };
    let mut rows = vec![row("party", s.party, [text::THEME, text::THEME_TEXT], turn)];
    if s.party {
        rows.push(row(
            "party-flashes",
            s.party_flashes,
            [text::FLASHES, text::FLASHES_TEXT],
            |cx| settings_store::update(cx, |s| s.party_flashes = !s.party_flashes),
        ));
    }
    rows
}

/// What to know before the theme flashes for the first time.
pub fn dialog(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    cx.try_global::<Ask>()?;
    let at = s.language as usize;
    let p = ui.p;
    let shut =
        |this: &mut AflaApp, _: &ClickEvent, window: &mut Window, cx: &mut Context<AflaApp>| {
            close(cx);
            window.focus(&this.focus, cx);
        };
    let words = |text: Both| div().text_sm().text_color(p.muted).child(text[at]);
    let panel = card(&p)
        .id("party-warning")
        .role(Role::Dialog)
        .w(size_px(540.))
        .max_w(relative(0.92))
        .occlude()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Sparkles, p.accent, 40., &p))
                .child(section_title(text::WARN[at]).flex_1().min_w_0())
                .child(icon_button(
                    "party-warning-close",
                    IconName::X,
                    crate::i18n::tr(cx).close,
                    34.,
                    p.surface,
                    Some(Box::new(cx.listener(shut))),
                    ui,
                    cx,
                )),
        )
        .child(
            v_flex()
                .gap_2()
                .child(words(text::WARN_TEXT))
                .child(words(text::WARN_LATER)),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .child(button(
                    "party-without",
                    text::WITHOUT[at],
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|_, _: &ClickEvent, _, cx| accept(false, cx)),
                    ui,
                    cx,
                ))
                .child(button(
                    "party-on",
                    text::TURN_ON[at],
                    Some(IconName::Sparkles),
                    ButtonKind::Primary,
                    cx.listener(|_, _: &ClickEvent, _, cx| accept(true, cx)),
                    ui,
                    cx,
                )),
        );
    Some(crate::app::modal(
        "party-warning-back",
        panel,
        cx.listener(shut),
    ))
}

/// The new year that comes, or that has just come.
pub fn eve_now() -> Eve {
    let now = Local::now();
    eve(now.year(), now.month(), now.day())
}

/// Milliseconds from now to the first of `year`.
pub fn to_midnight(year: i32) -> i64 {
    Local
        .with_ymd_and_hms(year, 1, 1, 0, 0, 0)
        .earliest()
        .map_or(0, |midnight| (midnight - Local::now()).num_milliseconds())
}

/// Under the greeting: how long is left, or the offer of the theme in its days.
pub fn on_home(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    let at = s.language as usize;
    let p = ui.p;
    let today = Local::now();
    let eve = eve_now();
    let pill = h_flex()
        .mt_3()
        .py_1()
        .pl_4()
        .pr_1()
        .gap_2()
        .items_center()
        .rounded(px(R_PANEL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadow());
    if !s.party {
        if s.party_offer_closed || !in_season(today.month(), today.day()) {
            return None;
        }
        return Some(
            pill.child(div().text_sm().child(text::OFFER[at]))
                .child(button(
                    "party-try",
                    text::TRY[at],
                    Some(IconName::Sparkles),
                    ButtonKind::Link,
                    cx.listener(|_, _: &ClickEvent, _, cx| turn(cx)),
                    ui,
                    cx,
                ))
                .child(icon_button(
                    "party-no",
                    IconName::X,
                    text::NO_THANKS[at],
                    28.,
                    p.surface,
                    Some(Box::new(cx.listener(|_, _: &ClickEvent, _, cx| {
                        settings_store::update(cx, |s| s.party_offer_closed = true)
                    }))),
                    ui,
                    cx,
                ))
                .into_any_element(),
        );
    }
    let year = eve.year.to_string();
    let (words, act) = if eve.here {
        (text::HAPPY[at].replace("{year}", &year), text::AGAIN)
    } else {
        let ms = cx.try_global::<super::Party>().map_or_else(
            || to_midnight(eve.year),
            |party| party.0.borrow().to_midnight(),
        );
        let left = Left::of(ms).words(text::DAY[at], ui.m.full());
        let to = text::TO_YEAR[at].replace("{year}", &year);
        (format!("{left} {to}"), text::OPEN_COUNTDOWN)
    };
    Some(
        pill.child(
            div()
                .font_family(crate::widgets::MONO)
                .text_sm()
                .child(words),
        )
        .child(button(
            "party-countdown",
            act[at],
            None,
            ButtonKind::Link,
            cx.listener(|_, _: &ClickEvent, _, cx| super::gala::open(cx)),
            ui,
            cx,
        ))
        .into_any_element(),
    )
}
