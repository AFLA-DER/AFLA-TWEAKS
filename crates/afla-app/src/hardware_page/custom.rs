//! Resolutions of one's own, and the one a screen takes while a game is open
//! (`afla_system::screen_watch` applies it).

use std::collections::HashMap;

use afla_core::log::LogTag;
use afla_core::screen_rules::{MOST_RULES, Rule, Rules};
use afla_core::screens::suggested;
use afla_system::display::layout::{self, Filling};
use afla_system::display::{self, Monitor};
use afla_system::graphics;
use gpui_kit::assets::IconName;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{MONO, Target, setting, size_label};
use crate::app::AflaApp;
use crate::i18n::{input as input_text, screen as text};
use crate::input_page::picker::{self, For, Found};
use crate::settings_store;
use crate::switch::switch;
use crate::widgets::{
    ButtonKind, Ui, attention, button, card, dropdown, headline, icon_button, row_text, size_px,
    small_button, text_field,
};

/// The smallest side worth asking a driver for.
const LOW: (u32, u32) = (640, 480);

type Size = (u32, u32);

#[derive(Default)]
pub struct Custom {
    /// Width and height being typed.
    fields: Option<[Entity<InputState>; 2]>,
    _typed: Vec<Subscription>,
    /// The sizes added to the driver, by the screen's Windows name; an error
    /// where the driver can't have any.
    added: HashMap<String, Result<Vec<Size>, String>>,
    rules: Option<Rules>,
}

impl Custom {
    /// The rules are read from the disk again.
    pub fn reread(&mut self) {
        self.rules = None;
    }
}

/// Asks the drivers for the sizes added to them, off the window's thread.
pub fn read(cx: &mut Context<AflaApp>) {
    let task = cx.background_executor().spawn(async {
        let devices = layout::names().into_iter().map(|(_, device)| device);
        devices
            .map(|device| {
                let sizes = graphics::custom_sizes(&device);
                (device, sizes)
            })
            .collect()
    });
    cx.spawn(async move |this, cx| {
        let added = task.await;
        let _ = this.update(cx, |this, cx| {
            this.hardware.custom.added = added;
            cx.notify();
        });
    })
    .detach();
}

/// 1555200 as "1.555.200".
fn grouped(number: u64, at: usize) -> String {
    let digits = number.to_string();
    let mut said = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            said.push(if at == 0 { '.' } else { ',' });
        }
        said.push(digit);
    }
    said
}

fn pixels((width, height): Size) -> u64 {
    u64::from(width) * u64::from(height)
}

fn share(size: Size, native: Size) -> u64 {
    (pixels(size) * 100 + pixels(native) / 2) / pixels(native).max(1)
}

/// A size the drivers can take: no bigger than the screen, and even.
fn fits((width, height): Size, native: Size) -> bool {
    (LOW.0..=native.0).contains(&width)
        && (LOW.1..=native.1).contains(&height)
        && width.is_multiple_of(2)
        && height.is_multiple_of(2)
}

fn typed(app: &AflaApp, cx: &App) -> Option<Size> {
    let [width, height] = app.hardware.custom.fields.as_ref()?;
    let number = |field: &Entity<InputState>| field.read(cx).value().trim().parse().ok();
    Some((number(width)?, number(height)?))
}

fn fill(app: &AflaApp, size: Size, window: &mut Window, cx: &mut Context<AflaApp>) {
    for (field, number) in (app.hardware.custom.fields.iter().flatten()).zip([size.0, size.1]) {
        field.update(cx, |field, cx| {
            field.set_value(number.to_string(), window, cx);
        });
    }
    cx.notify();
}

/// Tries a size: added to the driver first when it doesn't offer it. Then it
/// waits for "Keep" as any other.
fn try_size(app: &mut AflaApp, monitor: &Monitor, size: Size, cx: &mut Context<AflaApp>) {
    if app.hardware.on_trial() || app.look.arranging.on_trial() {
        return;
    }
    let target = Target::Resolution(size.0, size.1);
    if monitor.resolutions.contains(&size) {
        app.change_monitor(monitor, target, cx);
        return;
    }
    app.hardware.busy = true;
    cx.notify();
    let (device, native, hz) = (
        monitor.device.clone(),
        monitor.max_resolution(),
        monitor.current_hz,
    );
    let task = cx.background_executor().spawn(async move {
        let hz = display::rate_at(&device, native.0, native.1, hz).unwrap_or(hz);
        (graphics::add_size(&device, size, native, hz), device)
    });
    cx.spawn(async move |this, cx| {
        let (result, device) = task.await;
        let _ = this.update(cx, |app, cx| {
            app.hardware.busy = false;
            app.hardware.refresh();
            read(cx);
            let monitor = (app.hardware.monitors.iter())
                .find(|monitor| monitor.device == device)
                .cloned();
            match (result, monitor) {
                (Ok(()), Some(monitor)) => app.change_monitor(&monitor, target, cx),
                (Err(error), _) => failed(text::ADD_FAILED, error, cx),
                (Ok(()), None) => {}
            }
            cx.notify();
        });
    })
    .detach();
}

fn failed(what: crate::i18n::Both, error: String, cx: &mut Context<AflaApp>) {
    let at = crate::i18n::at(cx);
    let said = if error == graphics::NO_CUSTOM {
        text::NOT_NVIDIA[at].to_string()
    } else {
        format!("{}: {error}", what[at])
    };
    settings_store::set_failure_in(cx, LogTag::Windows, said);
}

fn remove(app: &mut AflaApp, device: String, size: Size, cx: &mut Context<AflaApp>) {
    if app.hardware.on_trial() {
        return;
    }
    app.hardware.busy = true;
    cx.notify();
    let task = cx
        .background_executor()
        .spawn(async move { graphics::remove_size(&device, size) });
    cx.spawn(async move |this, cx| {
        let result = task.await;
        let _ = this.update(cx, |app, cx| {
            app.hardware.busy = false;
            app.hardware.refresh();
            read(cx);
            if let Err(error) = result {
                failed(text::REMOVE_FAILED, error, cx);
            }
            cx.notify();
        });
    })
    .detach();
}

/// Shapes to start from, a size to type with its pixels counted, and what was
/// added to the driver.
pub fn row(
    app: &mut AflaApp,
    monitor: &Monitor,
    ui: &Ui,
    at: usize,
    window: &mut Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let native = monitor.max_resolution();
    let shapes = suggested(native);
    if app.hardware.custom.fields.is_none() {
        let first = (shapes.iter().find(|(shape, _)| *shape == (4, 3)))
            .and_then(|(_, sizes)| sizes.first().copied())
            .unwrap_or(native);
        let fields = [first.0, first.1].map(|number| {
            cx.new(|cx| InputState::new(window, cx).default_value(number.to_string()))
        });
        app.hardware.custom._typed = (fields.iter())
            .map(|field| {
                cx.subscribe(field, |_, _, event: &InputEvent, cx| {
                    if let InputEvent::Change = event {
                        cx.notify();
                    }
                })
            })
            .collect();
        app.hardware.custom.fields = Some(fields);
    }
    let now = typed(app, cx);
    let choices: Vec<Div> = shapes
        .into_iter()
        .map(|((wide, tall), sizes)| {
            let sizes: Vec<AnyElement> = sizes
                .into_iter()
                .map(|size| {
                    small_button(
                        format!("hw-own-{}-{}", size.0, size.1),
                        format!("{} · {}%", size_label(size), share(size, native)),
                        None,
                        ButtonKind::Choice(now == Some(size)),
                        cx.listener(move |this, _: &ClickEvent, window, cx| {
                            fill(this, size, window, cx)
                        }),
                        ui,
                        cx,
                    )
                })
                .collect();
            h_flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .child(
                    div()
                        .w(size_px(48.))
                        .font_family(MONO)
                        .text_sm()
                        .text_color(p.muted)
                        .child(format!("{wide}:{tall}")),
                )
                .children(sizes)
        })
        .collect();

    let good = now.filter(|size| fits(*size, native));
    let listed = good.is_some_and(|size| monitor.resolutions.contains(&size));
    let added = app.hardware.custom.added.get(&monitor.device).cloned();
    let can_add = matches!(added, Some(Ok(_)));
    let said = match good {
        Some(size) => {
            let count = text::PIXELS[at]
                .replace("{pixels}", &grouped(pixels(size), at))
                .replace("{share}", &share(size, native).to_string())
                .replace("{native}", &size_label(native));
            let how = match &added {
                _ if listed => text::LISTED[at],
                Some(Err(_)) => text::NOT_NVIDIA[at],
                _ => text::TO_ADD[at],
            };
            [count, how.to_string()]
        }
        None => [
            text::OUT_OF_RANGE[at]
                .replace("{low}", &size_label(LOW))
                .replace("{native}", &size_label(native)),
            String::new(),
        ],
    };
    let ready = good.filter(|size| {
        (listed || can_add) && *size != (monitor.width, monitor.height) && !app.hardware.on_trial()
    });
    let go = ready.map(|size| {
        let monitor = monitor.clone();
        button(
            "hw-own-try",
            text::TRY[at],
            Some(IconName::Maximize),
            ButtonKind::Secondary,
            cx.listener(move |this, _: &ClickEvent, _, cx| try_size(this, &monitor, size, cx)),
            ui,
            cx,
        )
    });
    let fields = app.hardware.custom.fields.clone();
    let fields = (fields.iter().flatten())
        .zip([text::WIDTH[at], text::HEIGHT[at]])
        .map(|(field, name)| text_field(name, field, window, &p, cx).w(size_px(110.)));
    let typing = h_flex()
        .flex_wrap()
        .gap_3()
        .items_end()
        .children(fields)
        .children(go);
    let [count, how] = said;
    let told = v_flex()
        .gap_1()
        .child(div().text_sm().font_family(MONO).child(count))
        .when(!how.is_empty(), |told| {
            told.child(div().text_xs().text_color(p.muted).child(how))
        });

    let mine = added.and_then(Result::ok).filter(|sizes| !sizes.is_empty());
    let mine = mine.map(|sizes| {
        let rows = sizes.into_iter().map(|size| {
            let device = monitor.device.clone();
            // One in use stays: the screen would lose its mode.
            let free = size != (monitor.width, monitor.height) && !app.hardware.on_trial();
            let off = free.then(|| -> crate::widgets::ClickHandler {
                Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    remove(this, device.clone(), size, cx)
                }))
            });
            h_flex()
                .gap_1()
                .items_center()
                .font_family(MONO)
                .text_sm()
                .child(size_label(size))
                .child(icon_button(
                    format!("hw-own-remove-{}-{}", size.0, size.1),
                    IconName::Trash,
                    text::REMOVE[at],
                    30.,
                    p.surface,
                    off,
                    ui,
                    cx,
                ))
        });
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(div().text_sm().text_color(p.muted).child(text::ADDED[at]))
            .children(rows.collect::<Vec<_>>())
    });
    // What Windows says of the size in use, when it has another shape.
    let other = !display::same_shape((monitor.width, monitor.height), native);
    let filling = (app.hardware.spots.iter())
        .find(|spot| other && spot.device == monitor.device)
        .and_then(|spot| spot.filling);
    let filling = filling.map(|filling| {
        let (said, color) = match filling {
            Filling::Whole => (text::FILLS_WHOLE, p.muted),
            Filling::Unsure => (text::FILLS_UNSURE, p.text),
            Filling::Bars => (text::FILLS_BARS, p.text),
        };
        v_flex()
            .gap_1()
            .text_sm()
            .child(div().text_color(color).child(said[at]))
            .child(div().text_color(p.muted).child(text::FILLS_HOW[at]))
    });
    let control = v_flex()
        .gap_3()
        .child(v_flex().gap_2().children(choices))
        .child(typing)
        .child(told)
        .children(filling)
        .children(mine);
    setting(text::OWN[at], text::OWN_NOTE[at], control, &p)
}

fn edit(app: &mut AflaApp, change: impl FnOnce(&mut Rules), cx: &mut Context<AflaApp>) {
    let all = (app.hardware.custom.rules).get_or_insert_with(settings_store::screen_rules);
    change(all);
    if let Err(error) = settings_store::save_screen_rules(all) {
        settings_store::set_failure_in(cx, LogTag::App, error);
    }
    cx.notify();
}

/// The connected monitors with Windows' own path of each.
fn connected(app: &AflaApp) -> Vec<(String, Monitor)> {
    let spots = app.hardware.spots.iter();
    spots
        .filter_map(|spot| {
            let monitor =
                (app.hardware.monitors.iter()).find(|monitor| monitor.device == spot.device)?;
            Some((spot.now.id.clone(), monitor.clone()))
        })
        .collect()
}

/// The size a new rule starts from: the one typed if the monitor has it, or
/// the first suggested one it has.
fn first_size(monitor: &Monitor, typed: Option<Size>) -> Size {
    let shapes = suggested(monitor.max_resolution());
    let ideas = shapes.into_iter().flat_map(|(_, sizes)| sizes);
    (typed.into_iter().chain(ideas))
        .find(|size| monitor.resolutions.contains(size))
        .unwrap_or((monitor.width, monitor.height))
}

/// A game picked from the list, for the chosen screen.
pub fn aim(app: &mut AflaApp, one: Found, cx: &mut Context<AflaApp>) {
    let all = connected(app);
    let chosen = (all.iter())
        .find(|(_, monitor)| Some(&monitor.device) == app.hardware.chosen.as_ref())
        .or(all.first());
    let Some((screen, monitor)) = chosen else {
        return;
    };
    let (width, height) = first_size(monitor, typed(app, cx));
    let rule = Rule {
        name: one.name,
        file: one.file,
        folder: one.folder,
        off: false,
        screen: screen.clone(),
        width,
        height,
    };
    edit(
        app,
        |all| {
            let has = |other: &Rule| other.file == rule.file && other.screen == rule.screen;
            if !all.list.iter().any(has) {
                all.list.push(rule);
            }
        },
        cx,
    );
}

/// The games and programs with their own resolution.
pub fn games_card(
    app: &mut AflaApp,
    ui: &Ui,
    at: usize,
    window: &Window,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let rules = (app.hardware.custom.rules).get_or_insert_with(settings_store::screen_rules);
    let list = rules.list.clone();
    let icons = list.iter().map(|one| (one.file.clone(), one.name.clone()));
    crate::app_icons::want(icons, cx);
    let picking = app.input.picker.is_for(For::Screen);
    let pick = (list.len() < MOST_RULES).then(|| {
        small_button(
            "hw-games-add",
            input_text::GAME_ADD[at],
            Some(if picking {
                IconName::ChevronUp
            } else {
                IconName::Plus
            }),
            ButtonKind::Secondary,
            cx.listener(|this, _: &ClickEvent, window, cx| {
                picker::toggle(this, For::Screen, window, cx);
            }),
            ui,
            cx,
        )
    });
    let screens = connected(app);
    let rows: Vec<Div> = (list.into_iter().enumerate())
        .map(|(place, one)| game_row(place, one, &screens, ui, at, cx))
        .collect();
    card(&p)
        .gap_4()
        .child(
            headline(
                IconName::Gamepad2,
                text::GAMES[at],
                text::GAMES_TEXT[at],
                &p,
            )
            .children(pick),
        )
        .children(picker::render(app, For::Screen, ui, at, window, cx))
        .children(rows)
}

fn game_row(
    place: usize,
    one: Rule,
    screens: &[(String, Monitor)],
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let here = (screens.iter()).find(|(id, _)| *id == one.screen);
    let size = (one.width, one.height);
    let on = !one.off;
    let which = (screens.len() > 1 || here.is_none()).then(|| {
        let options = screens
            .iter()
            .map(|(id, monitor)| (id.clone(), monitor.name.clone().into(), None))
            .collect();
        let shown = here.map_or(text::NOT_HERE[at].to_string(), |(_, one)| one.name.clone());
        let all = screens.to_vec();
        dropdown(
            format!("hw-game-screen-{place}"),
            shown,
            options,
            Some(one.screen.clone()),
            ui,
            cx,
            move |this: &mut AflaApp, id: String, _, cx| {
                let monitor = all.iter().find(|(one, _)| *one == id);
                let size = monitor.map(|(_, monitor)| first_size(monitor, Some(size)));
                edit(
                    this,
                    |all| {
                        if let (Some(rule), Some(size)) = (all.list.get_mut(place), size) {
                            (rule.screen, rule.width, rule.height) = (id, size.0, size.1);
                        }
                    },
                    cx,
                );
            },
        )
    });
    let sizes = here.map(|(_, monitor)| {
        let native = monitor.max_resolution();
        let options = (monitor.resolutions.iter())
            .map(|size| {
                let note = format!("{}%", share(*size, native));
                (*size, size_label(*size).into(), Some(note.into()))
            })
            .collect();
        dropdown(
            format!("hw-game-size-{place}"),
            size_label(size),
            options,
            Some(size),
            ui,
            cx,
            move |this: &mut AflaApp, (width, height): Size, _, cx| {
                edit(
                    this,
                    |all| {
                        if let Some(rule) = all.list.get_mut(place) {
                            (rule.width, rule.height) = (width, height);
                        }
                    },
                    cx,
                );
            },
        )
    });
    let gone = here.is_some_and(|(_, monitor)| !monitor.resolutions.contains(&size));
    let toggle = switch(
        format!("hw-game-on-{place}"),
        on,
        move |this: &mut AflaApp, _, cx| {
            edit(
                this,
                |all| {
                    if let Some(rule) = all.list.get_mut(place) {
                        rule.off = on;
                    }
                },
                cx,
            )
        },
        ui,
        cx,
    );
    let row = h_flex()
        .flex_wrap()
        .gap_3()
        .items_center()
        .child(picker::icon(&one.file, IconName::Gamepad2, 34., &p, cx))
        .child(
            row_text(
                one.name.clone(),
                one.file.to_string_lossy().into_owned(),
                &p,
            )
            .min_w(size_px(160.)),
        )
        .children(which)
        .children(sizes)
        .child(icon_button(
            format!("hw-game-remove-{place}"),
            IconName::Trash,
            input_text::GAME_DELETE[at],
            32.,
            p.surface,
            Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                edit(
                    this,
                    |all| {
                        if place < all.list.len() {
                            all.list.remove(place);
                        }
                    },
                    cx,
                );
            }))),
            ui,
            cx,
        ))
        .child(toggle);
    v_flex()
        .gap_2()
        .pt_3()
        .border_t_1()
        .border_color(p.border)
        .child(row)
        .children(gone.then(|| attention(text::GAMES_GONE[at], &p)))
}

#[cfg(test)]
mod tests {
    use super::{fits, grouped, share};

    #[test]
    fn pixels_are_counted_and_compared() {
        assert_eq!(grouped(1_555_200, 0), "1.555.200");
        assert_eq!(grouped(999, 1), "999");
        assert_eq!(grouped(12_000, 1), "12,000");
        assert_eq!(share((1440, 1080), (1920, 1080)), 75);
        assert_eq!(share((1080, 1080), (1920, 1080)), 56);
    }

    #[test]
    fn only_sizes_the_screen_can_hold_are_tried() {
        let native = (1920, 1080);
        assert!(fits((1440, 1080), native) && fits(native, native));
        for size in [
            (1921, 1080),
            (1441, 1080),
            (1440, 1081),
            (320, 240),
            (1920, 1200),
        ] {
            assert!(!fits(size, native), "{size:?}");
        }
    }
}
