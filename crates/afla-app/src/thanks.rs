//! The thanks after a click on the heart or on the star (the author's request
//! of 28/12/2026): the page opens in the browser, and the app says thanks in
//! the button's own color, above it in the home page and at the bottom of the
//! others.

use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex};

use gpui_kit::*;

use crate::app::AflaApp;
use crate::home::CornerButton;
use crate::i18n::Tr;
use crate::motion::{Motion, pop_in};
use crate::pages::Page;
use crate::widgets::{R_CONTROL, R_TILE, Ui, size_px};

/// How long they stay, counted only while the app is in front: the browser
/// opens over it.
const SECONDS: u32 = 12;

/// Development builds only: "heart" or "star" shows those thanks; with
/// anything set, a click doesn't open the browser.
const SHOWN: &str = "AFLA_DEV_THANKS";

#[derive(Default)]
pub struct Thanks {
    shown: Option<CornerButton>,
    /// Tells a click from the ones before it.
    turn: u32,
}

impl Thanks {
    /// False when they weren't there.
    pub fn close(&mut self) -> bool {
        self.shown.take().is_some()
    }

    /// Which button they are for, while they show.
    pub fn shown(&self) -> Option<CornerButton> {
        match crate::app::dev_env(SHOWN).as_deref() {
            Some("heart") => Some(CornerButton::Heart),
            Some("star") => Some(CornerButton::Star),
            _ => self.shown,
        }
    }
}

/// Opens the page of `which` once its press ended, then says thanks; Discord
/// only opens.
pub fn open(app: &mut AflaApp, which: CornerButton, wait: Duration, cx: &mut Context<AflaApp>) {
    let Some(url) = which.url() else {
        return;
    };
    app.thanks.close();
    app.thanks.turn += 1;
    let turn = app.thanks.turn;
    cx.notify();
    cx.spawn(async move |this, cx| {
        cx.background_executor().timer(wait).await;
        let here = this.update(cx, |app, cx| {
            if crate::app::dev_env(SHOWN).is_none() {
                cx.open_url(url);
            }
            let last = app.thanks.turn == turn && which != CornerButton::Discord;
            if last {
                app.thanks.shown = Some(which);
                cx.notify();
            }
            last
        });
        if !here.unwrap_or(false) {
            return;
        }
        let mut left = SECONDS;
        while left > 0 {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            let Ok(in_front) = this.read_with(cx, |_, cx| cx.active_window().is_some()) else {
                return;
            };
            left -= u32::from(in_front);
        }
        let _ = this.update(cx, |app, cx| {
            if app.thanks.turn == turn && app.thanks.close() {
                cx.notify();
            }
        });
    })
    .detach();
}

/// On the pages without the buttons they stay at the bottom, in the middle.
pub fn overlay(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let which = (app.thanks.shown()).filter(|_| app.page != Page::Dashboard)?;
    let place = h_flex()
        .absolute()
        .bottom(size_px(24.))
        .left_0()
        .w_full()
        .justify_center()
        .child(card(which, ui, tr, cx));
    Some(place.into_any_element())
}

pub fn card(
    which: CornerButton,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let (fill, ink) = which.colors();
    let close = div()
        .id("thanks-close")
        .role(Role::Button)
        .aria_label(tr.close)
        .flex_shrink_0()
        .size(size_px(28.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(R_CONTROL))
        .cursor_pointer()
        .hover(move |x| x.bg(ink.opacity(0.14)))
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
            this.thanks.close();
            cx.notify();
        }))
        .child(Icon::new(IconName::X).size(size_px(14.)).text_color(ink));
    let card = h_flex()
        .id("thanks")
        .role(Role::Status)
        .occlude()
        .max_w(size_px(330.))
        .gap_3()
        .items_start()
        .pl_4()
        .pr_2()
        .py_3()
        .rounded(px(R_TILE))
        .bg(fill)
        .text_color(ink)
        .shadow(ui.p.card_shadow())
        .child(
            (which.icon())
                .flex_shrink_0()
                .mt(size_px(1.))
                .size(size_px(20.))
                .text_color(ink),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_weight(FontWeight::BOLD)
                .child(tr.thanks),
        )
        .child(close);
    pop_in(card, "thanks-in", 8., Motion::of(cx))
}
