//! The automatic update check: once at launch (or when the user turns it on),
//! only with automatic updates chosen and the project's release address set
//! (`links::RELEASES_API`). A newer version becomes a notification and the
//! "update available" button in the title bar, which shows its notes and lets
//! the user update or put it off (10/12/2026, the user's request).

use afla_core::updates::{UpdateMode, is_newer, latest_release};
use gpui_kit::*;

use crate::app::dev_env;
use crate::links;
use crate::settings_store::settings;

/// A newer version than the running one, as GitHub reported it.
#[derive(Clone, Debug)]
pub struct Offer {
    /// "0.2.0", without the "v".
    pub version: String,
    /// The release notes the author wrote (may be empty).
    pub notes: String,
    /// The release page on GitHub, opened by "Update".
    pub page: Option<String>,
}

/// The newer version, if any, and whether the user put it off for this run.
#[derive(Default)]
pub struct AvailableUpdate {
    pub offer: Option<Offer>,
    pub postponed: bool,
}

impl Global for AvailableUpdate {}

/// The update the title bar offers now: none once the user chose "Later".
pub fn offered(cx: &App) -> Option<Offer> {
    let update = cx.try_global::<AvailableUpdate>()?;
    if update.postponed {
        return None;
    }
    update.offer.clone()
}

/// "Later": the title bar stops offering it until the next launch.
pub fn postpone(cx: &mut App) {
    if let Some(update) = cx.try_global::<AvailableUpdate>()
        && update.offer.is_some()
    {
        cx.global_mut::<AvailableUpdate>().postponed = true;
    }
}

/// Asks GitHub for the latest version, in the background. Does nothing with
/// manual updates or while the address isn't set. Development builds:
/// `AFLA_DEV_UPDATE=0.2.0` makes up such a version, to see the button.
pub fn check(cx: &mut App) {
    if !cx.has_global::<AvailableUpdate>() {
        cx.set_global(AvailableUpdate::default());
    }
    if let Some(version) = dev_env("AFLA_DEV_UPDATE") {
        cx.global_mut::<AvailableUpdate>().offer = Some(Offer {
            version,
            notes: "- Example: a faster Optimization page.\n- Example: the floating menu at the top looks like the side one.".into(),
            page: Some("https://github.com/AFLA-DER/AFLA-TWEAKS/releases".into()),
        });
        return;
    }
    if settings(cx).updates != UpdateMode::Automatic {
        return;
    }
    let Some(url) = links::RELEASES_API else {
        return;
    };
    let fetch = cx
        .background_executor()
        .spawn(async move { afla_system::updates::fetch(url) });
    cx.spawn(async move |cx| {
        let body = match fetch.await {
            Ok(body) => body,
            Err(error) => {
                eprintln!("Update check failed: {error}");
                return;
            }
        };
        let Some(release) = latest_release(&body) else {
            return;
        };
        if is_newer(&release.tag, env!("CARGO_PKG_VERSION")) {
            let version = release.tag.trim_start_matches(['v', 'V']).to_string();
            cx.update(|cx| {
                cx.global_mut::<AvailableUpdate>().offer = Some(Offer {
                    version: version.clone(),
                    notes: release.notes,
                    page: release.page,
                });
                crate::notifications::report_update_available(cx, version);
                cx.refresh_windows();
            });
        }
    })
    .detach();
}

/// The window of an available update, over the page: its notes, then
/// "Later" and "Update". A click outside or Esc closes it, like "Later"
/// without hiding the button.
pub fn dialog(
    app: &crate::app::AflaApp,
    ui: &crate::widgets::Ui,
    tr: &'static crate::i18n::Tr,
    cx: &mut Context<crate::app::AflaApp>,
) -> Option<AnyElement> {
    use crate::widgets::{ButtonKind, body_text, button, card, icon_badge, section_title, size_px};
    use gpui_kit::assets::IconName;
    use gpui_kit::component::{h_flex, v_flex};
    use gpui_kit::prelude::FluentBuilder as _;

    if !app.show_update {
        return None;
    }
    let offer = offered(cx)?;
    let p = ui.p;
    let notes = if offer.notes.is_empty() {
        body_text(tr.update_no_notes, &p)
    } else {
        // The author's text as it is, one paragraph per line.
        let mut lines = v_flex().gap_1();
        for line in offer.notes.lines().map(str::trim).filter(|l| !l.is_empty()) {
            lines = lines.child(body_text(line.to_string(), &p));
        }
        lines
    };
    let panel = card(&p)
        .id("update-dialog")
        .role(Role::Dialog)
        .w(size_px(520.))
        .max_w(relative(0.92))
        .max_h(relative(0.85))
        .occlude()
        .gap_4()
        .child(
            h_flex()
                .gap_3()
                .items_center()
                .child(icon_badge(IconName::Download, p.red, 40., &p))
                .child(
                    v_flex()
                        .child(section_title(
                            tr.update_title.replace("{version}", &offer.version),
                        ))
                        .child(body_text(
                            tr.update_current
                                .replace("{version}", env!("CARGO_PKG_VERSION")),
                            &p,
                        )),
                ),
        )
        // The notes take what the panel has left and scroll; the buttons stay
        // in view at any text size.
        .child(
            v_flex()
                .flex_1()
                .min_h_0()
                .gap_2()
                .child(
                    div()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.update_notes),
                )
                .child(
                    div()
                        .id("update-notes")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .child(notes),
                ),
        )
        .child(div().text_sm().text_color(p.muted).child(tr.update_how))
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .justify_end()
                .child(button(
                    "update-later",
                    tr.update_later,
                    None,
                    ButtonKind::Secondary,
                    cx.listener(|this, _: &ClickEvent, _, cx| {
                        this.show_update = false;
                        postpone(cx);
                        cx.notify();
                    }),
                    ui,
                    cx,
                ))
                .when_some(offer.page.clone(), |row, page| {
                    row.child(button(
                        "update-now",
                        tr.update_now,
                        Some(IconName::Download),
                        ButtonKind::Primary,
                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.show_update = false;
                            cx.open_url(&page);
                            cx.notify();
                        }),
                        ui,
                        cx,
                    ))
                }),
        );
    Some(crate::app::modal(
        "update-backdrop",
        panel,
        cx.listener(|this, _: &ClickEvent, _, cx| {
            this.show_update = false;
            cx.notify();
        }),
    ))
}
