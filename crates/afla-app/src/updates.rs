//! The update check: once a day (also while only the icon is left) or at every
//! launch, as the user chose; and whenever the user asks in Settings › About.
//! A newer version becomes a notification and
//! the "update available" button in the title bar, which shows its notes and
//! lets the user update or put it off (10/12/2026, the user's request).

use afla_core::updates::{
    CheckRecord, LatestRelease, NoteLine, UpdateMode, is_newer, latest_release, notes_in,
};
use gpui_kit::*;

use crate::app::dev_env;
use crate::links;
use crate::settings_store::{self, settings};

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

/// How the last check of this run went, for Settings › About.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Search {
    #[default]
    NotYet,
    Running,
    /// GitHub answered: `offer` says whether there is a newer version.
    Done,
    Failed,
}

/// The newer version, if any, and whether the user put it off for this run.
#[derive(Default)]
pub struct AvailableUpdate {
    pub offer: Option<Offer>,
    pub postponed: bool,
    pub search: Search,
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

/// "See what changes" in Settings: an update put off is offered again.
pub fn offer_again(cx: &mut App) {
    if cx.has_global::<AvailableUpdate>() {
        cx.global_mut::<AvailableUpdate>().postponed = false;
    }
}

/// How the last check went and the version it found, put off or not.
pub fn search_state(cx: &App) -> (Search, Option<String>) {
    cx.try_global::<AvailableUpdate>()
        .map(|update| {
            let version = update.offer.as_ref().map(|offer| offer.version.clone());
            (update.search, version)
        })
        .unwrap_or_default()
}

/// The version this program compares with. Development builds:
/// `AFLA_DEV_VERSION=0.1.0` makes the published one look newer.
fn current_version() -> String {
    dev_env("AFLA_DEV_VERSION").unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

impl Offer {
    /// The offer for a release newer than this program.
    fn of(release: LatestRelease) -> Option<Self> {
        is_newer(&release.tag, &current_version()).then(|| Self {
            version: release.tag.trim_start_matches(['v', 'V']).to_string(),
            notes: release.notes,
            page: release.page,
        })
    }
}

/// Asks GitHub for the latest version, notes the answer, and gives the offer
/// when it is newer than this one. Waits for the answer, so never on the
/// window's thread.
fn look() -> Result<Option<Offer>, String> {
    let url = links::RELEASES_API.ok_or("no address")?;
    let body = afla_system::updates::fetch(url)?;
    let release = latest_release(&body).ok_or("GitHub's answer can't be read")?;
    let offer = Offer::of(release.clone());
    save_record(
        offer
            .as_ref()
            .map(|offer| (offer.version.as_str(), release)),
    );
    Ok(offer)
}

fn record_path() -> Option<std::path::PathBuf> {
    settings_store::data_dir().map(|dir| dir.join("update-check.json"))
}

fn record() -> CheckRecord {
    settings_store::read(record_path())
        .map(|text| CheckRecord::from_json(&text))
        .unwrap_or_default()
}

/// Notes that GitHub just answered, and the newer version the user is told
/// about, if there is one.
fn save_record(newer: Option<(&str, LatestRelease)>) {
    let mut record = record();
    record.checked = settings_store::now_unix();
    record.found = None;
    if let Some((version, release)) = newer {
        record.told = version.to_string();
        record.found = Some(release);
    }
    if let Some(path) = record_path()
        && let Err(error) = settings_store::write(&path, &record.to_json())
    {
        eprintln!("Could not save the update check: {error}");
    }
}

/// The check at launch. Does nothing with manual updates, and not before the
/// first-run setup, where the user chooses, is over (PRD §6.8). With the daily
/// check, a version found less than a day ago is offered without asking again.
/// Development builds: `AFLA_DEV_UPDATE=0.2.0` makes up a version, to see the
/// button.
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
    if !settings_store::welcome_done() {
        return;
    }
    match settings(cx).updates {
        UpdateMode::Manual => {}
        UpdateMode::AtLaunch => run(cx, false),
        UpdateMode::Daily => {
            let last = record();
            if last.due(settings_store::now_unix()) {
                run(cx, false);
            } else {
                cx.global_mut::<AvailableUpdate>().offer = last.found.and_then(Offer::of);
            }
        }
    }
}

/// "Check now" in Settings › About, with either choice: the click is the
/// permission to ask GitHub.
pub fn search_now(cx: &mut App) {
    run(cx, true);
}

/// Asks GitHub in the background. `asked`: the user is waiting for the answer
/// on the page, so it says how it went and needs no notification.
fn run(cx: &mut App, asked: bool) {
    if !cx.has_global::<AvailableUpdate>() {
        cx.set_global(AvailableUpdate::default());
    }
    let update = cx.global_mut::<AvailableUpdate>();
    if update.search == Search::Running {
        return;
    }
    if asked {
        update.search = Search::Running;
        cx.refresh_windows();
    }
    let found = cx.background_executor().spawn(async move { look() });
    cx.spawn(async move |cx| {
        let found = found.await;
        cx.update(|cx| {
            match found {
                Ok(offer) => {
                    let version = offer.as_ref().map(|offer| offer.version.clone());
                    let update = cx.global_mut::<AvailableUpdate>();
                    update.offer = offer;
                    update.search = Search::Done;
                    if asked {
                        update.postponed = false;
                    } else if let Some(version) = version {
                        crate::notifications::report_update_available(cx, version);
                    }
                }
                Err(error) if asked => {
                    cx.global_mut::<AvailableUpdate>().search = Search::Failed;
                    let text = format!("{}: {error}", crate::i18n::tr(cx).update_search_failed_log);
                    crate::logs::error(cx, afla_core::log::LogTag::App, text);
                }
                // At launch the PC may simply be offline.
                Err(error) => eprintln!("Update check failed: {error}"),
            }
            cx.refresh_windows();
        });
    })
    .detach();
}

/// `--update-check`, started by the resident while the app stays in the
/// background: with the daily check chosen, a Windows notification for
/// a version the user was not told about yet. No window; the exit code is 0
/// unless GitHub didn't answer.
pub fn background_check() -> i32 {
    let Some(dir) = settings_store::data_dir() else {
        return 1;
    };
    let settings = crate::read_settings_capped(&dir.join("settings.json"));
    let last = record();
    if settings.updates != UpdateMode::Daily
        || !settings.notify.updates
        || !settings.notify.windows
        || !settings_store::welcome_done()
        || !last.due(settings_store::now_unix())
    {
        return 0;
    }
    let offer = match look() {
        Ok(offer) => offer,
        Err(error) => {
            eprintln!("Update check failed: {error}");
            return 1;
        }
    };
    if let Some(offer) = offer.filter(|offer| offer.version != last.told) {
        let tr = crate::i18n::for_language(settings.language);
        crate::schedule::show_notice(
            Some(&dir.join("notification-icon.png")),
            tr.notif_available_title,
            &tr.update_toast.replace("{version}", &offer.version),
            settings.notify.sound,
        );
    }
    0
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
    let lines = notes_in(&offer.notes, settings(cx).language);
    let notes = if lines.is_empty() {
        body_text(tr.update_no_notes, &p)
    } else {
        v_flex().gap_1().children(lines.into_iter().map(|line| {
            match line {
                NoteLine::Heading(text) => div()
                    .pt_2()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(text),
                NoteLine::Item(text) => h_flex()
                    .items_start()
                    .gap_2()
                    .child(body_text("•", &p))
                    .child(body_text(text, &p).flex_1().min_w_0()),
                NoteLine::Text(text) => body_text(text, &p),
            }
        }))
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
                .child(icon_badge(IconName::Download, p.accent, 40., &p))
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
