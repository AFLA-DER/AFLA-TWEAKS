//! The legal notice accepted in the app (PRD §6.10): when its text changes,
//! the app shows it again and asks to accept it before anything else.

use gpui_kit::assets::IconName;
use gpui_kit::component::h_flex;
use gpui_kit::*;

use crate::app::{AflaApp, dev_env, dev_start_page};
use crate::i18n::Tr;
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

/// The notice over the whole app. It does not close by itself: a click outside
/// or Esc does nothing, and no button answers Enter, so it is read and chosen.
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
        .w(size_px(540.))
        .max_w(relative(0.92))
        .max_h(relative(0.86))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::FileText, p.accent, 40., &p))
                .child(section_title(tr.inst_legal_title)),
        )
        .child(body_text(tr.legal_again, &p).text_color(p.text))
        // The text scrolls; the buttons stay in view at any text size.
        .child(
            div()
                .id("legal-notice-text")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(body_text(tr.inst_legal, &p)),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .flex_shrink_0()
                .child(button(
                    "legal-notice-quit",
                    tr.legal_quit,
                    None,
                    ButtonKind::Secondary,
                    |_: &ClickEvent, _, cx: &mut App| cx.quit(),
                    ui,
                    cx,
                ))
                .child(button(
                    "legal-notice-accept",
                    tr.terms_accept,
                    Some(IconName::Check),
                    ButtonKind::Primary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        save_acceptance();
                        this.legal_pending = false;
                        cx.notify();
                    }),
                    ui,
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
    use super::accepted_version;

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
