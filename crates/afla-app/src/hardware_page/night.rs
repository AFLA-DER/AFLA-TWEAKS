//! Windows' night light and color management: the profile of each screen, the
//! automatic one for apps, and the guided calibration.

use afla_core::night_light::{NightLight, Schedule};
use afla_system::display::{Monitor, night, profiles};

use super::colors::{NIGHT, PREFIX, PROFILE, WIDE, set_advanced, work};
use super::*;
use crate::i18n::screen as text;
use crate::input_page::reel::{self, Back, Look, Target};
use crate::settings_page::row;
use crate::settings_store::change_with_original;
use crate::switch::switch;
use crate::widgets::dropdown;
use afla_core::originals::Original;

/// The profile Windows uses for a screen without one.
const WINDOWS_OWN: &str = "sRGB Color Space Profile.icm";

/// A number of the night light, turned with a reel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Knob {
    Strength,
    From,
    To,
}

fn set(app: &mut AflaApp, to: NightLight, cx: &mut Context<AflaApp>) {
    let Some(Ok(now)) = &mut app.hardware.colors.night else {
        return;
    };
    let before = std::mem::replace(now, to);
    if before == to {
        return;
    }
    cx.notify();
    work(cx, move || {
        let [was, now] = [before, to].map(|state| Some(Original::Text(state.to_text())));
        change_with_original(&format!("{PREFIX}{NIGHT}"), was, now, || night::set(to))
    });
}

/// One of its numbers, from its reel.
pub fn set_knob(app: &mut AflaApp, knob: Knob, value: u32, cx: &mut Context<AflaApp>) {
    let Some(Ok(now)) = app.hardware.colors.night else {
        return;
    };
    let mut to = now;
    let (before, name) = match knob {
        Knob::Strength => (std::mem::replace(&mut to.strength, value), text::STRENGTH),
        Knob::From => (
            std::mem::replace(&mut to.from, value as u16).into(),
            text::FROM,
        ),
        Knob::To => (std::mem::replace(&mut to.to, value as u16).into(), text::TO),
    };
    if before != value {
        let name = name[crate::i18n::at(cx)];
        reel::remember(
            name,
            Some(Target::Night(knob)),
            Back::Night(knob, before),
            cx,
        );
        set(app, to, cx);
    }
}

fn hour(minutes: u32) -> String {
    format!("{}:{:02}", minutes / 60, minutes % 60)
}

pub fn night_card(
    app: &AflaApp,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let head = headline(IconName::Moon, text::NIGHT[at], text::NIGHT_TEXT[at], &p);
    let now = match app.hardware.colors.night.as_ref()? {
        Ok(now) => *now,
        Err(_) => {
            let open = small_button(
                "hw-night-windows",
                text::NIGHT_WINDOWS[at],
                Some(IconName::ExternalLink),
                ButtonKind::Secondary,
                |_, _, cx| cx.open_url("ms-settings:nightlight"),
                ui,
                cx,
            );
            return Some(
                card(&p)
                    .child(head.child(open))
                    .child(body_text(text::NIGHT_UNKNOWN[at], &p)),
            );
        }
    };
    let turn = switch(
        "hw-night",
        now.on,
        move |this, _, cx| set(this, NightLight { on: !now.on, ..now }, cx),
        ui,
        cx,
    );
    let this = cx.entity().downgrade();
    let kinds = [Schedule::Off, Schedule::Sunset, Schedule::Hours];
    let options = (kinds.into_iter().zip(text::SCHEDULES))
        .map(|(kind, name)| (kind, name[at].into()))
        .collect();
    let when = segmented(
        "hw-night-when",
        options,
        now.schedule,
        ui,
        cx,
        move |schedule, cx| {
            let _ = this.update(cx, |app, cx| set(app, NightLight { schedule, ..now }, cx));
        },
    );
    let mut knob = |knob, name: &'static str, values, now, show: &dyn Fn(u32) -> String| {
        let look = Look {
            name,
            values,
            now,
            exact: knob == Knob::Strength,
            show,
        };
        let reel = reel::render(Target::Night(knob), look, ui, at, window, cx);
        h_flex().justify_end().child(reel)
    };
    let strength = knob(
        Knob::Strength,
        text::STRENGTH[at],
        (0..=100).step_by(5).collect(),
        now.strength,
        &|value| format!("{value}%"),
    );
    let hours = (now.schedule == Schedule::Hours).then(|| {
        [
            (Knob::From, text::FROM[at], now.from),
            (Knob::To, text::TO[at], now.to),
        ]
        .map(|(which, name, value)| {
            let values = (0..24 * 60).step_by(15).collect();
            setting(name, "", knob(which, name, values, value.into(), &hour), &p)
        })
    });
    Some(
        card(&p)
            .gap_4()
            .child(head.child(turn))
            .child(setting(
                text::STRENGTH[at],
                text::STRENGTH_NOTE[at],
                strength,
                &p,
            ))
            .child(setting(
                text::WHEN[at],
                text::WHEN_NOTE[at],
                h_flex().flex_wrap().justify_end().child(when),
                &p,
            ))
            .children(hours.into_iter().flatten()),
    )
}

/// Another profile for a screen; the originals keep the one it had.
fn choose(app: &mut AflaApp, id: &str, name: String, cx: &mut Context<AflaApp>) {
    let all = &mut app.hardware.colors.profiles;
    let Some(one) = all.iter_mut().find(|one| one.id == id) else {
        return;
    };
    if one.chosen.as_ref() == Some(&name) {
        return;
    }
    if !one.list.contains(&name) {
        one.list.push(name.clone());
    }
    let before = one.chosen.replace(name.clone()).unwrap_or_default();
    cx.notify();
    let id = id.to_string();
    work(cx, move || {
        let [was, now] = [&before, &name].map(|name| Some(Original::Text(name.clone())));
        change_with_original(&format!("{PREFIX}{PROFILE}/{id}"), was, now, || {
            profiles::choose(&id, Some(&name))
        })
    });
}

/// A profile from a file: copied where Windows keeps them, then used.
fn import(id: String, cx: &mut Context<AflaApp>) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    cx.spawn(async move |this, cx| {
        let Ok(Ok(Some(paths))) = paths.await else {
            return;
        };
        let Some(file) = paths.into_iter().next() else {
            return;
        };
        let known = (file.extension())
            .is_some_and(|kind| (profiles::KINDS.iter()).any(|one| kind.eq_ignore_ascii_case(one)));
        let result = if known {
            let copy = async move { profiles::import(&file) };
            cx.background_executor().spawn(copy).await.map_err(Some)
        } else {
            Err(None)
        };
        let _ = this.update(cx, |this, cx| {
            let at = crate::i18n::at(cx);
            match result {
                Ok(name) => choose(this, &id, name, cx),
                Err(None) => settings_store::show_notice(cx, text::NOT_A_PROFILE[at].into(), false),
                Err(Some(error)) => {
                    let said = format!("{}: {error}", text::PROFILE_FAILED[at]);
                    settings_store::set_failure_in(cx, LogTag::Windows, said);
                }
            }
        });
    })
    .detach();
}

/// Windows' guided calibration.
fn calibrate(cx: &mut Context<AflaApp>) {
    let task = cx.background_executor().spawn(async {
        let windows = std::env::var_os("SystemRoot").ok_or("no Windows folder")?;
        let program = std::path::Path::new(&windows).join(r"System32\dccw.exe");
        afla_system::processes::open_file(&program).map_err(|error| format!("{error:?}"))
    });
    cx.spawn(async move |this, cx| {
        if let Err(error) = task.await {
            let _ = this.update(cx, |_, cx| {
                let said = crate::i18n::graphics::APP_FAILED[crate::i18n::at(cx)]
                    .replace("{name}", text::CALIBRATE[crate::i18n::at(cx)]);
                settings_store::set_failure_in(cx, LogTag::Windows, format!("{said} ({error})"));
            });
        }
    })
    .detach();
}

/// The colors of the chosen screen as Windows translates them.
pub fn management_card(
    app: &AflaApp,
    monitor: &Monitor,
    number: Option<usize>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let state = &app.hardware.colors;
    let hdr = state.hdr.iter().find(|one| one.device == monitor.device)?;
    let id = hdr.id.clone();
    let profile = state.profiles.iter().find(|one| one.id == id).map(|one| {
        let shown = match &one.chosen {
            Some(name) if name != WINDOWS_OWN => name.clone(),
            _ => text::NO_PROFILE[at].to_string(),
        };
        let mut options = vec![(
            WINDOWS_OWN.to_string(),
            SharedString::from(text::NO_PROFILE[at]),
            None,
        )];
        let others = one.list.iter().filter(|name| *name != WINDOWS_OWN);
        options.extend(others.map(|name| (name.clone(), name.clone().into(), None)));
        let to = id.clone();
        let picker = dropdown(
            "hw-profile",
            shown,
            options,
            Some(one.chosen.clone().unwrap_or(WINDOWS_OWN.into())),
            ui,
            cx,
            move |this: &mut AflaApp, name, _, cx| choose(this, &to, name, cx),
        );
        let to = id.clone();
        let add = small_button(
            "hw-profile-import",
            text::IMPORT[at],
            Some(IconName::Download),
            ButtonKind::Secondary,
            cx.listener(move |_, _: &ClickEvent, _, cx| import(to.clone(), cx)),
            ui,
            cx,
        );
        let control = h_flex()
            .flex_wrap()
            .gap_2()
            .items_center()
            .child(picker)
            .child(add);
        row(text::PROFILE[at], text::PROFILE_NOTE[at], control, &p)
    });
    let wide = (hdr.wide_can && !hdr.on).then(|| {
        let on = hdr.wide;
        let to = id.clone();
        let toggle = switch(
            "hw-wide",
            on,
            move |this, _, cx| set_advanced(this, &to, WIDE, !on, cx),
            ui,
            cx,
        );
        row(text::WIDE[at], text::WIDE_NOTE[at], toggle, &p)
    });
    let start = small_button(
        "hw-calibrate",
        text::START[at],
        Some(IconName::Play),
        ButtonKind::Secondary,
        cx.listener(|_, _: &ClickEvent, _, cx| calibrate(cx)),
        ui,
        cx,
    );
    let said = text::COLORS_TEXT[at].replace("{name}", &named(monitor, number));
    Some(
        card(&p)
            .gap_4()
            .child(headline(IconName::SwatchBook, text::COLORS[at], said, &p))
            .children(profile)
            .children(wide)
            .child(row(
                text::CALIBRATE[at],
                text::CALIBRATE_NOTE[at],
                start,
                &p,
            )),
    )
}
