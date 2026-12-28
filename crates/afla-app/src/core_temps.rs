//! The temperature of each core (Live monitor › Options): the switch, the
//! question before PawnIO is installed, and what turning it on does. Reading
//! is in `afla_system::core_temps`, drawing in `monitor_page`.

use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use afla_core::core_temps::CoreTemps;
use afla_core::log::LogTag;
use afla_core::settings::{Settings, UiMode};
use afla_core::winget::InstallKind;
use afla_system::core_temps::{For, Missing, PAWNIO, missing};
use afla_system::resident::serde_json;
use afla_system::winget;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::monitor as text;
use crate::resident_link::{self, TweakError};
use crate::settings_page::row;
use crate::settings_store::{self, settings};
use crate::switch::switch;
use crate::widgets::{Ui, body_text};

/// What turning it on is doing, in the order of [`text::CORE_WORK`].
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Work {
    PawnIo,
    Modules,
    Trying,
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

fn toggle(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if settings(cx).core_temps {
        settings_store::update(cx, |s| s.core_temps = false);
        return;
    }
    if !resident_link::ready(cx) {
        let error = resident_link::error_text(cx, TweakError::NoResident);
        settings_store::set_failure_in(cx, LogTag::App, error);
        return;
    }
    match missing(For::Cores) {
        Missing::Nothing => start(app, cx),
        lacking => app.settings_state.ask_core_temps(lacking),
    }
    cx.notify();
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
    result.map_err(|error| cx.update(|cx| resident_link::error_text(cx, error)))
}

/// One reading of the cores, through the resident.
pub async fn read(cx: &mut AsyncApp) -> Result<CoreTemps, String> {
    let reply = answer(resident_link::core_temps, cx).await?;
    serde_json::from_value(reply["temps"].clone()).map_err(|error| error.to_string())
}
