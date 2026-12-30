//! The temperature of each core: the switch (Live monitor › Options), the line
//! in the processor's card while they are not read, the first setup, the
//! question before PawnIO is installed or uninstalled, and what each does.
//! Reading is in `afla_system::core_temps`, drawing in `monitor_page`.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use afla_core::core_temps::CoreTemps;
use afla_core::log::LogTag;
use afla_core::settings::{Settings, UiMode};
use afla_core::winget::InstallKind;
use afla_system::core_temps::{For, Missing, PAWNIO, missing, uninstall_as_admin};
use afla_system::resident::serde_json;
use afla_system::winget;
use gpui_kit::assets::IconName;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::monitor as text;
use crate::resident_link::{self, ResidentLink, Status, TweakError};
use crate::settings_page::row;
use crate::settings_store::{self, settings};
use crate::switch::switch;
use crate::widgets::{ButtonKind, Ui, body_text, small_button};

/// What turning it on is doing, in the order of [`text::CORE_WORK`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Work {
    PawnIo,
    Modules,
    Trying,
    Removing,
}

/// What the readings still need on this PC.
fn lacking() -> Missing {
    // Development builds only: AFLA_DEV_PAWNIO=missing|modules|there, what it seems to have.
    match crate::app::dev_env("AFLA_DEV_PAWNIO").as_deref() {
        Some("missing") => Missing::PawnIo,
        Some("modules") => Missing::Modules,
        Some("there") => Missing::Nothing,
        _ => missing(For::Cores),
    }
}

pub fn setting(app: &AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Div {
    let at = s.language as usize;
    let control = match app.settings_state.core_work {
        Some(work) => body_text(text::CORE_WORK[work as usize][at], &ui.p).into_any_element(),
        None if s.mode != UiMode::Pro => body_text(text::CORE_PRO[at], &ui.p).into_any_element(),
        None => switch(
            "core-temps",
            s.core_temps,
            |app, _, cx| toggle(app, cx),
            ui,
            cx,
        ),
    };
    row(
        text::CORE_TEMPS[at],
        text::CORE_TEMPS_TEXT[at],
        control,
        &ui.p,
    )
}

/// Under the switch, once PawnIO is on this PC.
pub fn pawnio_row(app: &AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Option<Div> {
    if lacking() == Missing::PawnIo {
        return None;
    }
    let at = s.language as usize;
    let control = pawnio_control(app, ui, s, cx);
    Some(row(text::PAWNIO[at], text::PAWNIO_TEXT[at], control, &ui.p))
}

/// Installs PawnIO, or uninstalls it: also in Settings › Permissions.
pub fn pawnio_control(
    app: &AflaApp,
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    let at = s.language as usize;
    if let Some(work) = app.settings_state.core_work {
        return body_text(text::CORE_WORK[work as usize][at], &ui.p).into_any_element();
    }
    let there = lacking() != Missing::PawnIo;
    if !there && s.mode != UiMode::Pro {
        return body_text(text::CORE_PRO[at], &ui.p).into_any_element();
    }
    let (key, label, icon) = if there {
        ("pawnio-remove", text::PAWNIO_REMOVE[at], IconName::Trash)
    } else {
        (
            "pawnio-install",
            text::PAWNIO_GET[0][at],
            IconName::Download,
        )
    };
    small_button(
        key,
        label,
        Some(icon),
        ButtonKind::Secondary,
        cx.listener(move |app, _: &ClickEvent, _, cx| match there {
            true => {
                app.settings_state.ask_pawnio_remove();
                cx.notify();
            }
            false => turn_on(app, cx),
        }),
        ui,
        cx,
    )
}

/// Whether the result on show is PawnIO's: it goes under its own line.
pub fn told(app: &AflaApp, cx: &App) -> bool {
    let said = &app.settings_state.core_said;
    said.is_some() && settings_store::notice(cx).map(|notice| notice.text) == *said
}

/// In the processor's card of Live monitor, while its temperatures are not
/// read: what they need, and the button for it.
pub fn line(app: &AflaApp, ui: &Ui, s: Settings, cx: &mut Context<AflaApp>) -> Option<AnyElement> {
    let p = &ui.p;
    let at = s.language as usize;
    let needed = lacking();
    let work = app.settings_state.core_work;
    let read = s.mode == UiMode::Pro && s.core_temps && needed == Missing::Nothing;
    if read && work.is_none() {
        return None;
    }
    let said = |words: &'static str| div().text_color(p.muted).child(words).into_any_element();
    let control = match work {
        Some(work) => said(text::CORE_WORK[work as usize][at]),
        None if s.mode != UiMode::Pro => said(text::CORE_PRO[at]),
        None => small_button(
            "monitor-pawnio",
            text::PAWNIO_GET[needed as usize][at],
            Some(IconName::Thermometer),
            ButtonKind::Secondary,
            cx.listener(|app, _: &ClickEvent, _, cx| turn_on(app, cx)),
            ui,
            cx,
        ),
    };
    let words = v_flex()
        .flex_1()
        .min_w_0()
        .gap_0p5()
        .child(div().text_sm().child(text::CORES_SHOWN[at]))
        .child(
            div()
                .text_color(p.dim)
                .child(text::PAWNIO_NEEDED[needed as usize][at]),
        );
    let line = h_flex()
        .gap_3()
        .text_xs()
        .items_center()
        .child(words)
        .child(div().flex_shrink_0().child(control));
    Some(line.into_any_element())
}

fn toggle(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if settings(cx).core_temps {
        settings_store::update(cx, |s| s.core_temps = false);
        return;
    }
    turn_on(app, cx);
}

/// Asks before anything is installed or downloaded.
fn turn_on(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if !has_rights(cx) {
        return;
    }
    match lacking() {
        Missing::Nothing => start(app, cx),
        needed => app.settings_state.ask_core_temps(needed),
    }
    cx.notify();
}

/// False, and says so, without the resident: it downloads and reads.
fn has_rights(cx: &mut App) -> bool {
    let ready = resident_link::ready(cx);
    if !ready {
        let error = text::NEEDS_RIGHTS[crate::i18n::at(cx)];
        settings_store::set_failure_in(cx, LogTag::App, error);
    }
    ready
}

/// What the first setup's choice asks for once the user goes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Go {
    Nothing,
    TurnOff,
    Install,
    /// The resident is still starting: Pro was chosen a moment ago.
    Wait,
    /// Pro without its resident: the app says why.
    NoRights,
}

fn go(on: bool, reads: bool, link: Option<&Status>) -> Go {
    match link {
        _ if !on && reads => Go::TurnOff,
        _ if !on || reads => Go::Nothing,
        Some(Status::Ready) => Go::Install,
        Some(Status::Starting) => Go::Wait,
        _ => Go::NoRights,
    }
}

/// The first setup went on with the temperatures on or off: its line says what
/// going on installs, so nothing else is asked.
pub fn accept(app: &mut AflaApp, on: bool, cx: &mut Context<AflaApp>) {
    let s = settings(cx);
    if s.mode != UiMode::Pro {
        return;
    }
    // Off needs only the setting; on needs PawnIO and its modules too.
    let reads = s.core_temps && (!on || lacking() == Missing::Nothing);
    app.settings_state.core_waits = None;
    match go(on, reads, resident_link::status(cx)) {
        Go::Nothing => {}
        Go::TurnOff => {
            settings_store::update(cx, |s| s.core_temps = false);
        }
        Go::Install => start(app, cx),
        Go::Wait => {
            let link = cx.observe_global::<ResidentLink>(|app, cx| {
                match resident_link::status(cx) {
                    Some(Status::Starting) => return,
                    Some(Status::Ready) => start(app, cx),
                    // Refused or failed: the link says so by itself.
                    _ => {}
                }
                app.settings_state.core_waits = None;
            });
            app.settings_state.core_waits = Some(link);
        }
        Go::NoRights => {
            has_rights(cx);
        }
    }
}

/// Uninstalls PawnIO, after the user's yes. The readings stop first, so that
/// nothing holds the driver.
pub fn remove(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.settings_state.core_work.is_some() || app.ram.work.is_some() {
        return;
    }
    app.settings_state.core_work = Some(Work::Removing);
    let were_read = settings(cx).core_temps;
    if were_read {
        settings_store::update(cx, |s| s.core_temps = false);
    }
    cx.notify();
    let with_rights = settings(cx).mode == UiMode::Pro && resident_link::ready(cx);
    cx.spawn(async move |this, cx| {
        let done = if with_rights {
            answer(resident_link::pawnio_remove, cx).await.map(|_| ())
        } else {
            cx.background_executor()
                .spawn(async { uninstall_as_admin() })
                .await
        };
        let _ = this.update(cx, |this, cx| {
            this.settings_state.core_work = None;
            let at = crate::i18n::at(cx);
            match done {
                Ok(()) => {
                    let said = text::PAWNIO_REMOVED[at];
                    settings_store::set_notice_in(cx, LogTag::App, said, true);
                }
                Err(error) => {
                    // Still there: it reads as before.
                    if were_read && lacking() == Missing::Nothing {
                        settings_store::update(cx, |s| s.core_temps = true);
                    }
                    let said = format!("{}: {error}", text::PAWNIO_KEPT[at]);
                    settings_store::set_failure_in(cx, LogTag::App, said);
                }
            }
            this.settings_state.core_said = settings_store::notice(cx).map(|notice| notice.text);
            cx.notify();
        });
    })
    .detach();
}

/// Installs what is missing, then turns the readings on once one worked.
pub fn start(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.settings_state.core_work.is_some() {
        return;
    }
    app.settings_state.core_work = Some(Work::PawnIo);
    cx.notify();
    cx.spawn(async move |this, cx| {
        let at_work = |work, cx: &mut AsyncApp| {
            let _ = this.update(cx, |this, cx| {
                this.settings_state.core_work = Some(work);
                cx.notify();
            });
        };
        let done: Result<CoreTemps, String> = async {
            cx.background_executor()
                .spawn(async { pawnio(For::Cores) })
                .await?;
            at_work(Work::Modules, cx);
            answer(resident_link::core_temps_prepare, cx).await?;
            at_work(Work::Trying, cx);
            read(cx).await
        }
        .await;
        let _ = this.update(cx, |this, cx| {
            this.settings_state.core_work = None;
            let at = crate::i18n::at(cx);
            match done {
                Ok(temps) => {
                    settings_store::update(cx, |s| s.core_temps = true);
                    let said = if temps.cores.is_empty() {
                        text::CORE_ONLY_PACKAGE[at].to_string()
                    } else {
                        text::CORE_ON[at].replace("{cores}", &temps.read().to_string())
                    };
                    settings_store::set_notice_in(cx, LogTag::App, said, true);
                }
                Err(error) => {
                    let said = format!("{}: {error}", text::CORE_FAILED[at]);
                    settings_store::set_failure_in(cx, LogTag::App, said);
                }
            }
            this.settings_state.core_said = settings_store::notice(cx).map(|notice| notice.text);
            cx.notify();
        });
    })
    .detach();
}

/// PawnIO by WinGet, which checks the file; Windows asks for the
/// administrator by itself.
pub(crate) fn pawnio(what: For) -> Result<(), String> {
    if missing(what) != Missing::PawnIo {
        return Ok(());
    }
    let stop = Arc::new(AtomicBool::new(false));
    winget::install(InstallKind::Install, PAWNIO, true, None, stop, |_| {})
        .map_err(|error| error.to_string())?;
    if missing(what) == Missing::PawnIo {
        return Err("PawnIO".into());
    }
    Ok(())
}

/// The resident's answer to a request without anything in it.
pub(crate) async fn answer(
    ask: fn(&App) -> resident_link::Long,
    cx: &mut AsyncApp,
) -> Result<serde_json::Value, String> {
    let job = cx.update(|cx| ask(cx));
    let result = job.answer.await.unwrap_or(Err(TweakError::NoResident));
    result.map_err(|error| {
        cx.update(|cx| match error {
            TweakError::NoResident => text::NEEDS_RIGHTS[crate::i18n::at(cx)].to_string(),
            error => resident_link::error_text(cx, error),
        })
    })
}

/// One reading of the cores, through the resident.
pub async fn read(cx: &mut AsyncApp) -> Result<CoreTemps, String> {
    let reply = answer(resident_link::core_temps, cx).await?;
    serde_json::from_value(reply["temps"].clone()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{Go, go};
    use crate::resident_link::{Blocked, Status};

    #[test]
    fn the_setup_installs_pawnio_once_the_resident_is_there() {
        assert_eq!(go(true, false, Some(&Status::Ready)), Go::Install);
        assert_eq!(go(true, false, Some(&Status::Starting)), Go::Wait);
        let refused = Status::ProBlocked(Blocked::Cancelled);
        assert_eq!(go(true, false, Some(&refused)), Go::NoRights);
        // Already read, or turned off in the setup: nothing to install.
        assert_eq!(go(true, true, Some(&Status::Ready)), Go::Nothing);
        assert_eq!(go(false, true, Some(&Status::Ready)), Go::TurnOff);
        assert_eq!(go(false, false, Some(&Status::Starting)), Go::Nothing);
    }
}
