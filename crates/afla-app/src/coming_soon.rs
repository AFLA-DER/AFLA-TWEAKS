//! Page for a section that is planned but not built yet.

use afla_core::settings::Settings;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::i18n::Tr;
use crate::pages::Page;
use crate::widgets::{
    PAGE_MAX_WIDTH, Tone, Ui, badge, card, eyebrow, feature_line, icon_badge, page, page_header,
};

pub fn render(page_kind: Page, ui: &Ui, tr: &'static Tr, s: Settings) -> AnyElement {
    let p = &ui.p;
    let m = ui.m;
    let info = page_kind.info(s.language, s.mode);
    let glow = if m.off() { Vec::new() } else { p.glow(0.45) };

    let hero = h_flex()
        .gap_6()
        .items_center()
        .child(
            div()
                .rounded(px(22.))
                .shadow(glow)
                .child(icon_badge(page_kind.icon(), p.red, 72., p).bg(p.surface)),
        )
        .child(
            v_flex()
                .gap_3()
                .flex_1()
                .min_w_0()
                .child(
                    h_flex()
                        .gap_2()
                        .child(badge(tr.coming_soon, Tone::Accent, p))
                        .child(badge(
                            format!("{} {}", tr.planned_for, page_kind.planned_version()),
                            Tone::Neutral,
                            p,
                        )),
                )
                .child(page_header(info.title, info.description, p)),
        );

    let features = card(p).child(eyebrow(tr.what_it_will_do, p)).children(
        info.features
            .into_iter()
            .map(|feature| feature_line(feature, p).into_any_element()),
    );

    page(
        "coming-soon",
        Some(PAGE_MAX_WIDTH),
        vec![hero.into_any_element(), features.into_any_element()],
        &ui.scroll,
    )
}
