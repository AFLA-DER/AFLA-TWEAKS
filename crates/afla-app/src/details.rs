//! What an option does in full, opened with a click on its name (the user's
//! request, 24/12/2026): the same card as a tweak's own details.

use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::details as text;
use crate::i18n::{EN, IT, Tr};
use crate::theme::Palette;
use crate::widgets::{MONO, R_PANEL, R_TILE, Ui, eyebrow, icon_button, size_px, text_px};

/// An option, opened.
#[derive(Clone)]
pub struct Detail {
    pub title: SharedString,
    /// What its row says, when it says something.
    pub short: SharedString,
    pub more: SharedString,
    pub facts: Vec<Fact>,
    /// What it writes in Windows, for Pro.
    pub writes: Option<String>,
}

/// Its icon, its name and its value.
pub type Fact = (IconName, &'static str, SharedString);

#[derive(Default)]
struct Open(Option<Detail>);

impl Global for Open {}

pub fn open(detail: Detail, cx: &mut App) {
    cx.set_global(Open(Some(detail)));
    cx.refresh_windows();
}

/// Closes it; false when nothing was open.
pub fn close(cx: &mut App) -> bool {
    let open = cx.try_global::<Open>().is_some_and(|open| open.0.is_some());
    if open {
        cx.set_global(Open(None));
        cx.refresh_windows();
    }
    open
}

/// A name that opens its details, with a small sign that says so.
pub fn title(
    name: impl Into<SharedString>,
    detail: impl Fn(&mut App) -> Option<Detail> + 'static,
    p: &Palette,
) -> Stateful<Div> {
    let name = name.into();
    let lit = p.accent_text;
    h_flex()
        .id(ElementId::Name(format!("details-{name}").into()))
        .role(Role::Button)
        .aria_label(name.clone())
        .self_start()
        .max_w_full()
        .gap(size_px(6.))
        .items_center()
        .cursor_pointer()
        .hover(move |row| row.text_color(lit))
        .on_click(move |_, _, cx| {
            cx.stop_propagation();
            if let Some(detail) = detail(cx) {
                open(detail, cx);
            }
        })
        .child(div().min_w_0().child(name))
        .child(
            Icon::new(IconName::Info)
                .size(size_px(13.))
                .flex_shrink_0()
                .text_color(p.dim),
        )
}

/// The name of one of the app's own options: it opens when there is more to
/// say than its row does.
pub fn option_title(name: &'static str, short: &'static str, p: &Palette) -> AnyElement {
    if text::more(name, &IT)
        .or_else(|| text::more(name, &EN))
        .is_none()
    {
        return div().child(name).into_any_element();
    }
    title(
        name,
        move |cx| option_detail(name, short, crate::i18n::tr(cx)),
        p,
    )
    .into_any_element()
}

pub fn option_detail(name: &str, short: &str, tr: &'static Tr) -> Option<Detail> {
    let at = tr.at();
    let undo = text::undoes(name, tr).then(|| {
        (
            IconName::RotateCcw,
            text::UNDO[at],
            text::UNDO_SETTING[at].into(),
        )
    });
    Some(Detail {
        title: SharedString::new(name),
        short: SharedString::new(short),
        more: text::more(name, tr)?.into(),
        facts: undo.into_iter().collect(),
        writes: None,
    })
}

pub fn dialog(ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    let detail = cx.try_global::<Open>()?.0.clone()?;
    let p = ui.p;
    let shut = |_: &mut AflaApp, _: &ClickEvent, _: &mut Window, cx: &mut Context<AflaApp>| {
        close(cx);
    };
    let head = h_flex()
        .gap_4()
        .items_start()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(text_px(22.))
                .line_height(text_px(27.5))
                .font_weight(FontWeight::EXTRA_BOLD)
                .child(detail.title.clone()),
        )
        .child(icon_button(
            "details-close",
            IconName::X,
            tr.close,
            34.,
            p.surface,
            Some(Box::new(cx.listener(shut))),
            ui,
            cx,
        ));
    let body = |text: SharedString, color: Hsla| {
        div()
            .text_size(text_px(15.))
            .line_height(text_px(24.))
            .text_color(color)
            .child(text)
    };
    let facts = v_flex().gap(size_px(8.)).children(
        detail
            .facts
            .into_iter()
            .map(|(icon, name, value)| fact(icon, p.muted, name, value, &p)),
    );
    let panel = panel("details", detail.title, 560., &p)
        .child(head)
        .when(!detail.short.is_empty(), |panel| {
            panel.child(body(detail.short, p.text))
        })
        .child(body(detail.more, p.muted))
        .child(facts)
        .children(detail.writes.map(|writes| {
            v_flex().gap_2().child(eyebrow(tr.opt_writes, &p)).child(
                div()
                    .font_family(MONO)
                    .text_xs()
                    .text_color(p.muted)
                    .child(writes),
            )
        }));
    Some(crate::app::modal(
        "details-backdrop",
        panel,
        cx.listener(shut),
    ))
}

/// The card of the details, of a tweak too.
pub fn panel(
    key: &'static str,
    title: impl Into<SharedString>,
    width: f32,
    p: &Palette,
) -> Stateful<Div> {
    v_flex()
        .id(key)
        .role(Role::Dialog)
        .aria_label(title.into())
        .w(size_px(width))
        .max_w(relative(0.92))
        .max_h(relative(0.9))
        .overflow_y_scroll()
        .occlude()
        .p(size_px(26.))
        .gap(size_px(20.))
        .rounded(px(R_PANEL + 6.))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .shadow({
            let mut shadow = p.card_shadow();
            shadow.extend(p.glow(crate::theme::PANEL_GLOW));
            shadow
        })
}

/// One of the facts under the text.
pub fn fact(
    icon: IconName,
    color: Hsla,
    name: &'static str,
    value: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    h_flex()
        .gap_3()
        .items_center()
        .px(size_px(14.))
        .py(size_px(12.))
        .rounded(px(R_TILE))
        .bg(p.background)
        .border_1()
        .border_color(p.border)
        .child(
            Icon::new(icon)
                .size(size_px(17.))
                .flex_shrink_0()
                .text_color(color),
        )
        .child(
            v_flex()
                .min_w_0()
                .gap(size_px(2.))
                .child(
                    div()
                        .text_size(text_px(11.))
                        .text_color(p.muted)
                        .child(name),
                )
                .child(
                    div()
                        .text_size(text_px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(value.into()),
                ),
        )
}
