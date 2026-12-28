//! The XMP or EXPO profile in Live monitor's memory card: what can be said of
//! it, and the button that reads it from the modules' chips. Reading is in
//! `afla_system::ram_chip`, the answer in `afla_core::memory::profile`.

use afla_core::log::LogTag;
use afla_core::memory::{self, Profile, Slot};
use afla_core::ram_chip::{Chip, Saved};
use afla_core::settings::{Settings, UiMode};
use afla_system::core_temps::{For, Missing, missing};
use afla_system::resident::serde_json;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::*;

use crate::app::AflaApp;
use crate::core_temps::{Work, answer, pawnio};
use crate::i18n::monitor as text;
use crate::resident_link::{self, TweakError};
use crate::settings_store::{self, settings};
use crate::widgets::{ButtonKind, Tone, Ui, badge, small_button};

pub struct RamState {
    /// What the chips said; empty until they are read.
    chips: Vec<Chip>,
    pub work: Option<Work>,
}

impl RamState {
    pub fn new() -> Self {
        let saved = settings_store::ram_chips();
        let slots = afla_system::memory::slots();
        // Modules without a name can't be told from others of the same size.
        let named = slots
            .iter()
            .filter_map(|slot| slot.module.as_ref())
            .all(|module| !module.model.is_empty());
        let same = named && saved.modules == modules(slots);
        Self {
            chips: if same { saved.chips } else { Vec::new() },
            work: None,
        }
    }
}

/// The modules the chips belong to: with others in the slots they are read
/// again. Their speed is left out, the BIOS changes it.
fn modules(slots: &[Slot]) -> Vec<String> {
    slots
        .iter()
        .filter_map(|slot| slot.module.as_ref())
        .map(|module| format!("{} {:?} {}", module.kind, module.bytes, module.model))
        .collect()
}

/// `None` with soldered memory, that has no profiles.
pub fn line(
    app: &AflaApp,
    slots: &[Slot],
    ui: &Ui,
    s: Settings,
    cx: &mut Context<AflaApp>,
) -> Option<AnyElement> {
    let p = &ui.p;
    let at = s.language as usize;
    // Development builds only: AFLA_DEV_RAM=absent|on|off|locked, an answer to look at.
    let shown = match crate::app::dev_env("AFLA_DEV_RAM").as_deref() {
        Some("absent") => Some(Profile::Absent),
        Some("on") => Some(Profile::On(6000)),
        Some("off") => Some(Profile::Off {
            best: 6000,
            now: 4800,
        }),
        Some("locked") => Some(Profile::Locked),
        _ => None,
    };
    let read = shown.is_some() || !app.ram.chips.is_empty();
    let profile = match shown {
        Some(profile) => profile,
        None => memory::profile(slots, &app.ram.chips)?,
    };
    let (state, why) = text::profile(profile, at);
    let tone = match profile {
        Profile::On(_) => Tone::Success,
        _ => Tone::Neutral,
    };
    // Once read, only the button to do it again: the BIOS may have let go of
    // the chips, or the modules may be others.
    let shows = !read || s.mode == UiMode::Pro;
    let ask = (shows && afla_system::ram_chip::can_read(slots)).then(|| {
        let control = match app.ram.work {
            Some(work) => div()
                .text_color(p.muted)
                .child(text::CORE_WORK[work as usize][at])
                .into_any_element(),
            None if s.mode != UiMode::Pro => div()
                .text_color(p.muted)
                .child(text::CORE_PRO[at])
                .into_any_element(),
            None => small_button(
                "ram-chip",
                if read {
                    text::RAM_AGAIN[at]
                } else {
                    text::RAM_READ[at]
                },
                None,
                ButtonKind::Secondary,
                cx.listener(|app, _: &ClickEvent, _, cx| press(app, cx)),
                ui,
                cx,
            ),
        };
        h_flex()
            .gap_3()
            .pt_1()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(p.dim)
                    .children((!read).then_some(text::RAM_READ_TEXT[at])),
            )
            .child(div().flex_shrink_0().child(control))
    });
    let line = v_flex()
        .gap_0p5()
        .text_xs()
        .child(
            h_flex()
                .gap_3()
                .child(div().flex_1().text_sm().child(text::PROFILE[at]))
                .child(badge(state, tone, p)),
        )
        .child(div().text_color(p.dim).child(why))
        .children(ask);
    Some(line.into_any_element())
}

fn press(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if !resident_link::ready(cx) {
        let error = resident_link::error_text(cx, TweakError::NoResident);
        settings_store::set_failure_in(cx, LogTag::App, error);
        return;
    }
    match missing(For::Memory) {
        Missing::Nothing => start(app, cx),
        lacking => app.settings_state.ask_ram_chip(lacking),
    }
    cx.notify();
}

/// Installs what is missing, then reads the chips once. Their answer is kept:
/// it changes only with the modules.
pub fn start(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if app.ram.work.is_some() || settings(cx).mode != UiMode::Pro {
        return;
    }
    app.ram.work = Some(Work::PawnIo);
    cx.notify();
    cx.spawn(async move |this, cx| {
        let at_work = |work, cx: &mut AsyncApp| {
            let _ = this.update(cx, |this, cx| {
                this.ram.work = Some(work);
                cx.notify();
            });
        };
        let done: Result<Vec<Chip>, String> = async {
            cx.background_executor()
                .spawn(async { pawnio(For::Memory) })
                .await?;
            at_work(Work::Modules, cx);
            answer(resident_link::ram_chip_prepare, cx).await?;
            at_work(Work::Trying, cx);
            let reply = answer(resident_link::ram_chip, cx).await?;
            serde_json::from_value(reply["chips"].clone()).map_err(|error| error.to_string())
        }
        .await;
        let _ = this.update(cx, |this, cx| {
            this.ram.work = None;
            let at = crate::i18n::at(cx);
            match done {
                Ok(chips) => {
                    let saved = Saved {
                        modules: modules(afla_system::memory::slots()),
                        chips: chips.clone(),
                    };
                    this.ram.chips = chips;
                    if let Err(error) = settings_store::save_ram_chips(&saved) {
                        crate::logs::error(cx, LogTag::App, error);
                    }
                    settings_store::set_notice_in(cx, LogTag::App, text::RAM_DONE[at], true);
                }
                Err(error) => {
                    let said = if error == afla_system::ram_chip::NOT_BACK {
                        text::RAM_NOT_BACK[at].to_string()
                    } else {
                        format!("{}: {error}", text::RAM_FAILED[at])
                    };
                    settings_store::set_failure_in(cx, LogTag::App, said);
                }
            }
            cx.notify();
        });
    })
    .detach();
}
