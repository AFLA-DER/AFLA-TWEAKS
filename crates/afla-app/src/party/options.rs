//! The New Year theme in Settings › Appearance, the warning before its first
//! flash, and its place on the Home.

use afla_core::party::{Eve, Left, eve, in_season};
use afla_core::settings::Settings;
use chrono::{Datelike as _, Local, TimeZone as _};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::*;

use super::live::{self, What};
use crate::app::AflaApp;
use crate::i18n::{Both, party as text};
use crate::motion::Motion;
use crate::settings_store;
use crate::switch::switch;
use crate::widgets::*;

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
    let (small, big, act) = if eve.here {
        (
            None,
            text::HAPPY[at].replace("{year}", &year),
            text::AGAIN[at],
        )
    } else {
        let small = text::LEFT_FOR[at].replace("{year}", &year);
        (Some(small), till(at, cx), text::OPEN[at])
    };
    let lit = cx.try_global::<super::Party>().map(|party| {
        let stage = party.0.borrow();
        stage.lit.iter().filter(|lit| **lit).count()
    });
    let key = "party-countdown";
    let dial = (!eve.here).then(|| {
        div()
            .relative()
            .size(size_px(50.))
            .flex_shrink_0()
            .child(live::mark(What::Dial))
    });
    let open = h_flex()
        .id(key)
        .role(Role::Button)
        .aria_label(text::OPEN_COUNTDOWN[at])
        .mt_3()
        .py_2()
        .pl_3()
        .pr_4()
        .gap_3()
        .items_center()
        .rounded(px(R_PANEL))
        .border_1()
        .cursor_pointer()
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            super::gala::open(this, window, cx);
        }))
        .children(dial)
        .child(
            v_flex()
                .children(small.map(|small| div().text_xs().text_color(p.muted).child(small)))
                .child(
                    div()
                        .font_family(crate::widgets::MONO)
                        .text_size(text_px(22.))
                        .line_height(text_px(26.))
                        .font_weight(FontWeight::BOLD)
                        .child(big),
                ),
        )
        .child(
            h_flex()
                .pl_3()
                .gap_1()
                .items_center()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.warm())
                .child(act)
                .child(Icon::new(IconName::ArrowRight).size(size_px(14.))),
        );
    let rest = Rest {
        bg: p.surface,
        border: p.warm().opacity(0.6),
        shadow: p.card_shadow(),
    };
    let open = glow(open, key, GlowKind::Control, rest, ui, cx);
    let windows = lit.filter(|lit| *lit > 0).map(|lit| {
        let words = if lit == 1 {
            text::ONE_WINDOW[at].to_string()
        } else {
            text::WINDOWS[at].replace("{n}", &lit.to_string())
        };
        div().pt_1().text_xs().text_color(p.muted).child(words)
    });
    Some(
        v_flex()
            .items_center()
            .child(open)
            .children(windows)
            .into_any_element(),
    )
}

/// How long is left: with the seconds while the sky moves and in the last hour.
fn till(at: usize, cx: &App) -> String {
    let (ms, live) = match cx.try_global::<super::Party>() {
        Some(party) => {
            let stage = party.0.borrow();
            (stage.to_midnight(), stage.live)
        }
        None => (to_midnight(eve_now().year), false),
    };
    let moves = Motion::of(cx).full();
    Left::of(ms).words(text::DAY[at], live && moves)
}

/// In the title bar, on every page but the Home: the same, smaller.
pub fn on_bar(ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Stateful<Div> {
    let at = s.language as usize;
    let p = ui.p;
    let eve = eve_now();
    let words = if eve.here {
        eve.year.to_string()
    } else {
        till(at, cx)
    };
    let tip = SharedString::from(if eve.here {
        text::AGAIN[at]
    } else {
        text::OPEN_COUNTDOWN[at]
    });
    h_flex()
        .id("title-countdown")
        .role(Role::Button)
        .aria_label(tip.clone())
        .safe_tooltip(cx, move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tip.clone()).build(window, cx)
        })
        .h(size_px(26.))
        .px_2p5()
        .gap_1p5()
        .flex_shrink_0()
        .items_center()
        .rounded_full()
        .bg(p.surface)
        .border_1()
        .border_color(p.warm().opacity(0.6))
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .font_family(crate::widgets::MONO)
        .cursor_pointer()
        .hover(|style| style.border_color(p.warm()).bg(p.raised))
        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
            super::gala::open(this, window, cx);
        }))
        .child(
            Icon::new(IconName::Sparkles)
                .size(size_px(14.))
                .text_color(p.warm()),
        )
        .child(words)
}
