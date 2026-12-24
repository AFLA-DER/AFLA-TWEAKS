//! The legal texts (PRD §6.10): the terms of use, the legal notice and the
//! license, read and accepted in the installer; when they change, the app
//! shows them again and asks to accept them before anything else.

use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::{AflaApp, dev_env, dev_start_page};
use crate::i18n::{Both, Tr, installer as inst, legal as texts};
use crate::installer::LEGAL_VERSION;
use crate::settings_store;
use crate::widgets::*;

/// `legal.json` in the data folder: which text of the notice was accepted.
pub fn save_acceptance() {
    if let Some(dir) = settings_store::data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let text = format!("{{\"version\": {LEGAL_VERSION}}}\n");
        if let Err(error) = settings_store::write(&dir.join("legal.json"), &text) {
            eprintln!("Could not save the legal notice's acceptance: {error}");
        }
    }
}

/// True when the notice must be accepted at this start: the text accepted is
/// older than the current one, or none was accepted (a missing or unreadable
/// `legal.json` counts as none). Screenshot runs of a page skip it, unless
/// AFLA_DEV_LEGAL asks for it.
pub fn needs_acceptance() -> bool {
    if dev_env("AFLA_DEV_LEGAL").is_some() {
        return true;
    }
    if dev_start_page().is_some() {
        return false;
    }
    let text = settings_store::data_dir()
        .and_then(|dir| std::fs::read_to_string(dir.join("legal.json")).ok());
    accepted_version(text.as_deref()) < LEGAL_VERSION
}

/// The version written in `legal.json` (`{"version": N}`); 0 when there is none.
fn accepted_version(text: Option<&str>) -> u32 {
    text.and_then(|text| {
        let rest = text.split_once("\"version\"")?.1.trim_start();
        let rest = rest.strip_prefix(':')?.trim_start();
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        digits.parse().ok()
    })
    .unwrap_or(0)
}

/// The three texts, in the order they are read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Doc {
    #[default]
    Terms,
    Notice,
    License,
}

impl Doc {
    const ALL: [Doc; 3] = [Doc::Terms, Doc::Notice, Doc::License];

    fn title(self) -> Both {
        match self {
            Doc::Terms => texts::TERMS_TITLE,
            Doc::Notice => texts::NOTICE_TITLE,
            Doc::License => texts::LICENSE_TITLE,
        }
    }
}

/// Which text is open, and which ones were: all three before "I accept".
#[derive(Default)]
pub struct Docs {
    open: Doc,
    seen: [bool; 3],
    scroll: ScrollHandle,
}

impl Docs {
    pub fn show(&mut self, doc: Doc) {
        // The one left was in front of the reader.
        self.seen[self.open as usize] = true;
        self.open = doc;
        self.scroll.set_offset(Point::default());
    }

    /// The first text not opened yet, the open one aside.
    pub fn next(&self) -> Option<Doc> {
        Doc::ALL
            .into_iter()
            .find(|doc| *doc != self.open && !self.seen[*doc as usize])
    }
}

/// Who shows the texts: the installer and the app.
pub trait DocsHost: HoverHost {
    fn docs_mut(&mut self) -> &mut Docs;
}

/// The texts with a tab each, as tall as the space given; only the text
/// scrolls.
pub fn docs_view<T: DocsHost>(
    docs: &Docs,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<T>,
) -> AnyElement {
    let (p, at) = (ui.p, tr.at());
    let host = cx.weak_entity();
    let tabs = segmented(
        "legal-tabs",
        Doc::ALL
            .map(|doc| (doc, doc.title()[at].into()))
            .into_iter()
            .collect(),
        docs.open,
        ui,
        cx,
        move |doc, cx| {
            let _ = host.update(cx, |host, cx| {
                host.docs_mut().show(doc);
                cx.notify();
            });
        },
    );
    let clauses = |list: &'static [texts::Clause]| {
        v_flex()
            .gap_4()
            .children(list.iter().enumerate().map(|(index, (title, text))| {
                v_flex()
                    .gap_1()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(format!("{}. {}", index + 1, title[at])),
                    )
                    .child(body_text(text[at], &p).line_height(relative(1.5)))
            }))
    };
    let text = match docs.open {
        Doc::Terms => clauses(&texts::TERMS),
        Doc::Notice => clauses(&texts::NOTICE),
        Doc::License => v_flex()
            .gap_4()
            .child(body_text(texts::LICENSE_NOTE[at], &p).line_height(relative(1.5)))
            .child(
                div()
                    .font_family("JetBrains Mono")
                    .text_size(text_px(10.5))
                    .line_height(relative(1.5))
                    .text_color(p.muted)
                    .child(texts::LICENSE_TEXT),
            ),
    };
    v_flex()
        .size_full()
        .min_h_0()
        .gap_3()
        .child(h_flex().flex_shrink_0().child(tabs))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .rounded(px(R_INNER))
                .border_1()
                .border_color(p.border)
                .bg(p.background)
                .child(scroll_frame(
                    "legal-text",
                    div()
                        .id("legal-text")
                        .size_full()
                        .p_4()
                        .pr_6()
                        .overflow_y_scroll()
                        .track_scroll(&docs.scroll)
                        .child(text),
                    &docs.scroll,
                )),
        )
        .into_any_element()
}

/// "Next" to the texts not opened yet, then "I accept", which only the last
/// of them brings.
pub fn docs_button<T: DocsHost>(
    docs: &Docs,
    ui: &Ui,
    tr: &'static Tr,
    accept: fn(&mut T, &mut Context<T>),
    cx: &mut Context<T>,
) -> AnyElement {
    let next = docs.next();
    let (label, icon) = match next {
        Some(_) => (inst::NEXT[tr.at()], IconName::ArrowRight),
        None => (texts::DOCS_AGREE[tr.at()], IconName::Check),
    };
    button(
        "legal-accept",
        label,
        Some(icon),
        ButtonKind::Primary,
        cx.listener(move |this, _: &ClickEvent, _, cx| {
            match next {
                Some(doc) => this.docs_mut().show(doc),
                None => accept(this, cx),
            }
            cx.notify();
        }),
        ui,
        cx,
    )
}

/// What is left to do before accepting, or what accepting means.
pub fn docs_hint(docs: &Docs, tr: &'static Tr) -> &'static str {
    match docs.next() {
        Some(_) => texts::DOCS_HINT[tr.at()],
        None => texts::DOCS_ALL_READ[tr.at()],
    }
}

/// The texts over the whole app. The dialog does not close by itself: a click
/// outside or Esc does nothing, and no button answers Enter, so it is read
/// and chosen.
pub fn dialog(
    app: &AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    if !app.legal_pending {
        return None;
    }
    let p = ui.p;
    let panel = card(&p)
        .id("legal-notice")
        .w(size_px(680.))
        .h(size_px(620.))
        .max_w(relative(0.94))
        .max_h(relative(0.9))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .flex_shrink_0()
                .child(icon_badge(IconName::FileText, p.accent, 40., &p))
                .child(section_title(texts::DOCS_TITLE[tr.at()])),
        )
        .child(
            body_text(tr.legal_again, &p)
                .text_color(p.text)
                .flex_shrink_0(),
        )
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(docs_view(&app.docs, ui, tr, cx)),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .flex_shrink_0()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(p.dim)
                        .child(docs_hint(&app.docs, tr)),
                )
                .child(button(
                    "legal-notice-quit",
                    tr.legal_quit,
                    None,
                    ButtonKind::Secondary,
                    |_: &ClickEvent, _, cx: &mut App| cx.quit(),
                    ui,
                    cx,
                ))
                .child(docs_button(
                    &app.docs,
                    ui,
                    tr,
                    |app: &mut AflaApp, _| {
                        save_acceptance();
                        app.legal_pending = false;
                    },
                    cx,
                )),
        );
    Some(crate::app::modal(
        "legal-notice-backdrop",
        panel,
        |_, _, _| {},
    ))
}

#[cfg(test)]
mod tests {
    use super::{Doc, Docs, accepted_version};

    #[test]
    fn accepting_comes_after_every_text_was_open() {
        let mut docs = Docs::default();
        assert_eq!(docs.next(), Some(Doc::Notice));
        docs.show(Doc::License);
        // The one skipped is still to read.
        assert_eq!(docs.next(), Some(Doc::Notice));
        docs.show(Doc::Notice);
        assert_eq!(docs.next(), None);
        docs.show(Doc::Terms);
        assert_eq!(docs.next(), None);
    }

    #[test]
    fn the_version_accepted_is_read_from_the_file() {
        assert_eq!(accepted_version(Some("{\"version\": 1}\n")), 1);
        assert_eq!(accepted_version(Some("{\"version\": 7}")), 7);
    }

    #[test]
    fn no_file_or_a_broken_one_counts_as_nothing_accepted() {
        assert_eq!(accepted_version(None), 0);
        assert_eq!(accepted_version(Some("")), 0);
        assert_eq!(accepted_version(Some("not json")), 0);
        assert_eq!(accepted_version(Some("{\"version\": \"1\"}")), 0);
        assert_eq!(accepted_version(Some("{\"version\": -1}")), 0);
        assert_eq!(accepted_version(Some("{}")), 0);
    }
}
