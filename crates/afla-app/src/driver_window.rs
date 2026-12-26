//! What goes on the PC with a graphics driver (PRD §6.2): the list of parts,
//! for the Drivers page too, and the window that asks for them after a clean
//! installation's restart. The window only asks: the process that opened it
//! installs (`afla_system::clean_driver`).

use afla_core::driver_choices::{DriverChoice, Picked};
use afla_core::drivers::Vendor;
use afla_system::clean_driver::{Choice, Outcome, send};
use afla_system::resident::serde_json;
use gpui_kit::assets::IconName;
use gpui_kit::component::{TitleBar, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::{MENU_MARGIN, TITLE_BAR_HEIGHT, window_buttons};
use crate::i18n::driver_parts as words;
use crate::motion::Motion;
use crate::theme::Palette;
use crate::widgets::*;

fn named(text: words::Pair, at: usize, vendor: Vendor) -> String {
    text[at].replace("{maker}", vendor.name())
}

/// The parts of a maker's package and the driver's settings, to tick.
pub fn parts<T: HoverHost>(
    picked: &Picked,
    vendor: Vendor,
    toggle: fn(&mut T, DriverChoice),
    ui: &Ui,
    cx: &mut Context<T>,
) -> Div {
    let (p, at) = (ui.p, crate::i18n::at(cx));
    let row = |on: bool, name: &'static str, note: &'static str| {
        h_flex()
            .gap_3()
            .items_start()
            .px_3()
            .py_2()
            .child(check_box(on, &p).mt_0p5())
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(name),
                    )
                    .child(div().text_xs().text_color(p.muted).child(note)),
            )
    };
    let always = row(true, words::DRIVER[at], words::DRIVER_NOTE[at]).opacity(0.7);
    let mut list = v_flex().gap_1().child(always);
    let mut settings = false;
    for choice in DriverChoice::of(vendor).iter().copied() {
        if choice.is_setting() && !settings {
            settings = true;
            list = list.child(
                v_flex()
                    .px_3()
                    .pt_3()
                    .child(eyebrow(words::SETTINGS[at], &p))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child(words::SETTINGS_NOTE[at]),
                    ),
            );
        }
        let (name, note) = words::choice(choice, vendor);
        let on = picked.has(choice);
        let key = format!("driver-part-{choice:?}");
        let content = row(on, name[at], note[at])
            .id(SharedString::from(key.clone()))
            .role(Role::CheckBox)
            .aria_label(name[at])
            .tab_index(0)
            // What a part belongs to is right above it.
            .when(choice.needs().is_some() && !settings, |row| row.ml_6())
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                toggle(this, choice);
                cx.notify();
            }));
        list = list.child(choice_card(key, on, content, ui, cx));
    }
    let telemetry = picked.telemetry(vendor);
    let (text, color) = if telemetry {
        (words::TELEMETRY, p.danger_text)
    } else {
        (words::NO_TELEMETRY, p.green_text)
    };
    let old_app = !telemetry && vendor == Vendor::Nvidia;
    list.child(
        v_flex()
            .px_3()
            .pt_2()
            .gap_1()
            .child(
                div()
                    .text_sm()
                    .text_color(color)
                    .child(named(text, at, vendor)),
            )
            .when(old_app, |lines| {
                let text = div().text_xs().text_color(p.muted);
                lines.child(text.child(words::OLD_APP[at]))
            }),
    )
}

/// The maker's license, which its installer doesn't show when it is silent.
pub fn license<T: HoverHost>(vendor: Vendor, ui: &Ui, cx: &mut Context<T>) -> Div {
    let at = crate::i18n::at(cx);
    h_flex()
        .flex_wrap()
        .gap_2()
        .items_center()
        .child(
            div()
                .text_sm()
                .text_color(ui.p.muted)
                .child(named(words::LICENSE, at, vendor)),
        )
        .child(small_button(
            "driver-license",
            words::READ_LICENSE[at],
            Some(IconName::ExternalLink),
            ButtonKind::Ghost,
            move |_, _, cx| cx.open_url(words::license_page(vendor)),
            ui,
            cx,
        ))
}

enum Step {
    Choose,
    Installing,
    /// The maker's own installer is open.
    Makers,
    Ended(Outcome),
}

struct DriverWindow {
    vendor: Vendor,
    picked: Picked,
    step: Step,
    hover: Hover,
    scroll: ScrollHandle,
}

impl HoverHost for DriverWindow {
    fn hover_mut(&mut self) -> &mut Hover {
        &mut self.hover
    }
}

/// The maker whose driver is to be chosen, when this start is the window.
pub fn vendor(args: &[String]) -> Option<Vendor> {
    let at = args
        .iter()
        .position(|arg| arg == afla_system::clean_driver::WINDOW_ARG);
    let name = match at {
        Some(at) => args.get(at + 1)?.clone(),
        // Development builds only: AFLA_DEV_DRIVER_WINDOW=NVIDIA, or AMD.
        None => crate::app::dev_env("AFLA_DEV_DRIVER_WINDOW")?,
    };
    [Vendor::Nvidia, Vendor::Amd]
        .into_iter()
        .find(|vendor| vendor.name() == name)
}

/// Opens the window, in the middle of `display` (the main screen when none).
pub fn open(vendor: Vendor, display: Option<DisplayId>, cx: &mut App) {
    let factor = crate::settings_store::settings(cx).text_factor().max(1.);
    let mut wanted = size(px(760. * factor), px(860. * factor));
    let screen = display
        .and_then(|id| cx.find_display(id))
        .or_else(|| cx.primary_display());
    if let Some(screen) = screen {
        wanted = wanted.min(&screen.visible_bounds().size);
    }
    let mut titlebar = TitleBar::title_bar_options();
    titlebar.title = Some("AFLA TWEAKS".into());
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(display, wanted, cx)),
        display_id: display,
        titlebar: Some(titlebar),
        // Windows' basic driver may give a small screen.
        window_min_size: Some(size(px(560.), px(420.))),
        ..Default::default()
    };
    crate::first_frame::open_window(options, false, cx, move |_, cx| {
        cx.new(|_| DriverWindow {
            vendor,
            picked: Picked::first(vendor, afla_system::drivers::laptop()),
            // Development builds only: how it looks after.
            step: match crate::app::dev_env("AFLA_DEV_DRIVER_STEP").as_deref() {
                Some("installing") => Step::Installing,
                Some("makers") => Step::Makers,
                Some("done") => Step::Ended(Ok(Vec::new())),
                Some("failed") => Step::Ended(Err("621.47: test".into())),
                _ => Step::Choose,
            },
            hover: Hover::default(),
            scroll: ScrollHandle::new(),
        })
    })
    .expect("failed to open the driver's window");
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    })
    .detach();
    // Development builds on another screen leave the focus where it is.
    if display.is_none() {
        cx.activate(true);
    }
}

impl DriverWindow {
    /// Sends what the user asked and waits for how it went.
    fn ask(&mut self, choice: Choice, cx: &mut Context<Self>) {
        self.step = if choice == Choice::MakersInstaller {
            Step::Makers
        } else {
            Step::Installing
        };
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
        let answer = cx.background_executor().spawn(async move { send(&choice) });
        cx.spawn(async move |this, cx| {
            let outcome = answer.await;
            let _ = this.update(cx, |this, cx| {
                match outcome {
                    Some(outcome) => this.step = Step::Ended(outcome),
                    // Nobody is there to install, or nothing more to say.
                    None => cx.quit(),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn step_button(
        &self,
        id: &'static str,
        label: impl Into<SharedString>,
        kind: ButtonKind,
        choice: impl Fn(&Self) -> Choice + 'static,
        ui: &Ui,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        button(
            id,
            label,
            None,
            kind,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                let choice = choice(this);
                this.ask(choice, cx);
            }),
            ui,
            cx,
        )
    }
}

fn warning(text: &'static str, p: &Palette) -> Div {
    h_flex()
        .gap_3()
        .items_start()
        .child(
            gpui_kit::component::Icon::new(IconName::TriangleAlert)
                .size(size_px(16.))
                .mt_0p5()
                .text_color(p.accent),
        )
        .child(div().flex_1().min_w_0().text_sm().child(text))
}

impl Render for DriverWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let (m, at, vendor) = (Motion::of(cx), crate::i18n::at(cx), self.vendor);
        self.hover.set_motion(m);
        if self.hover.animating() {
            window.request_animation_frame();
        }
        let ui = Ui {
            p,
            m,
            hover: self.hover.clone(),
            scroll: self.scroll.clone(),
        };
        let (title, text) = match &self.step {
            Step::Choose => (words::TITLE, words::TEXT),
            Step::Installing => (words::INSTALLING, words::INSTALLING_TEXT),
            Step::Makers => (words::FOLLOW, words::FOLLOW_TEXT),
            Step::Ended(Ok(_)) => (words::DONE, words::DONE_TEXT),
            Step::Ended(Err(_)) => (words::FAILED, words::FAILED_TEXT),
        };
        let mut body = v_flex()
            .gap_4()
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(icon_badge(IconName::Cpu, p.accent, 40., &p))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(section_title(named(title, at, vendor))),
                    ),
            )
            .child(body_text(named(text, at, vendor), &p));
        let mut buttons = h_flex().flex_wrap().gap_2().justify_end();
        let mut accept = None;
        let makers = named(words::OPEN_MAKERS, at, vendor);
        match &self.step {
            Step::Choose => {
                let toggle = |this: &mut Self, choice| {
                    let on = !this.picked.has(choice);
                    this.picked.set(choice, on);
                };
                let by_hand = named(words::BY_HAND, at, vendor);
                let by_hand = format!("{by_hand} {}", words::advice(vendor)[at]);
                body = body
                    .child(warning(words::FLICKER[at], &p))
                    .child(warning(words::SHADERS[at], &p))
                    .child(parts(&self.picked, vendor, toggle, &ui, cx))
                    .child(body_text(by_hand, &p));
                accept = Some(license(vendor, &ui, cx));
                buttons = buttons
                    .child(self.step_button(
                        "driver-give-up",
                        words::GIVE_UP[at],
                        ButtonKind::Ghost,
                        |_| Choice::GiveUp,
                        &ui,
                        cx,
                    ))
                    .child(self.step_button(
                        "driver-makers",
                        makers,
                        ButtonKind::Secondary,
                        |_| Choice::MakersInstaller,
                        &ui,
                        cx,
                    ))
                    .child(self.step_button(
                        "driver-install",
                        words::ACCEPT[at],
                        ButtonKind::Primary,
                        |this| Choice::Install(this.picked.clone()),
                        &ui,
                        cx,
                    ));
            }
            Step::Installing => {
                body = body.child(warning(words::FLICKER[at], &p));
            }
            Step::Makers => {
                body = body
                    .child(warning(words::advice(vendor)[at], &p))
                    .child(warning(words::FLICKER[at], &p));
            }
            Step::Ended(Ok(missed)) => {
                let missed: Vec<String> = missed
                    .iter()
                    .map(|one| part_name(one, vendor, at))
                    .collect();
                body = body
                    .when(!missed.is_empty(), |body| {
                        let text = format!("{} {}.", words::MISSED[at], missed.join(", "));
                        body.child(div().text_sm().text_color(p.danger_text).child(text))
                    })
                    .child(warning(words::SHADERS[at], &p));
                buttons = buttons
                    .child(button(
                        "driver-later",
                        words::LATER[at],
                        None,
                        ButtonKind::Secondary,
                        |_, _, cx| cx.quit(),
                        &ui,
                        cx,
                    ))
                    .child(self.step_button(
                        "driver-restart",
                        words::RESTART[at],
                        ButtonKind::Primary,
                        |_| Choice::Restart,
                        &ui,
                        cx,
                    ));
            }
            Step::Ended(Err(error)) => {
                body = body
                    .child(
                        div()
                            .text_sm()
                            .text_color(p.danger_text)
                            .child(error.clone()),
                    )
                    .child(body_text(words::advice(vendor)[at], &p));
                buttons = buttons
                    .child(self.step_button(
                        "driver-give-up",
                        words::GIVE_UP[at],
                        ButtonKind::Ghost,
                        |_| Choice::GiveUp,
                        &ui,
                        cx,
                    ))
                    .child(self.step_button(
                        "driver-makers",
                        makers,
                        ButtonKind::Secondary,
                        |_| Choice::MakersInstaller,
                        &ui,
                        cx,
                    ))
                    .child(button(
                        "driver-retry",
                        words::RETRY[at],
                        Some(IconName::RotateCcw),
                        ButtonKind::Primary,
                        cx.listener(|this, _: &ClickEvent, _, cx| {
                            this.step = Step::Choose;
                            cx.notify();
                        }),
                        &ui,
                        cx,
                    ));
            }
        }
        let area = div()
            .id("driver-window-scroll")
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .child(body.px_7().py_2());
        v_flex()
            .size_full()
            .bg(p.background)
            .text_color(p.text)
            .child(
                h_flex()
                    .flex_shrink_0()
                    .w_full()
                    .h(size_px(TITLE_BAR_HEIGHT))
                    .items_center()
                    .pr(size_px(MENU_MARGIN))
                    .child(
                        div()
                            .id("driver-drag")
                            .flex_1()
                            .h_full()
                            .window_control_area(WindowControlArea::Drag),
                    )
                    .child(window_buttons(window, &ui, cx)),
            )
            .child(div().flex_1().min_h_0().child(scroll_frame(
                "driver-window",
                area,
                &self.scroll,
            )))
            .child(
                v_flex()
                    .flex_shrink_0()
                    .gap_2()
                    .px_7()
                    .py_4()
                    .border_t_1()
                    .border_color(p.border)
                    .children(accept)
                    .child(buttons),
            )
    }
}

/// A part that did not go on: a setting comes as its key, the others with
/// the maker's own name.
pub fn part_name(name: &str, vendor: Vendor, at: usize) -> String {
    serde_json::from_value::<DriverChoice>(name.into()).map_or_else(
        |_| name.to_string(),
        |one| words::choice(one, vendor).0[at].to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::{Vendor, part_name, vendor};

    #[test]
    fn a_setting_that_failed_has_its_own_name() {
        assert_eq!(part_name("no_hdcp", Vendor::Nvidia, 0), "Spegni HDCP");
        assert_eq!(part_name("AMD DVR64", Vendor::Amd, 0), "AMD DVR64");
    }

    #[test]
    fn the_window_knows_whose_driver_it_is() {
        let args =
            |name: &str| ["x", afla_system::clean_driver::WINDOW_ARG, name].map(String::from);
        assert_eq!(vendor(&args("AMD")), Some(Vendor::Amd));
        assert_eq!(vendor(&args("Intel")), None);
        assert_eq!(vendor(&["x".to_string()]), None);
    }
}
