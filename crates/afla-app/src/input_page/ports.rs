//! Which USB port each device is in, and whether another would be better.

use afla_core::usb::{Advice, Controller, Device, Place, Speed};

use super::*;

#[derive(Default)]
pub struct Ports {
    pub asked: bool,
    list: Option<Vec<Controller>>,
}

fn read(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.input.ports.asked = true;
    let task = (cx.background_executor()).spawn(async { afla_system::usb::controllers() });
    cx.spawn(async move |this, cx| {
        let list = task.await;
        let _ = this.update(cx, |this, cx| {
            this.input.ports.list = Some(list);
            cx.notify();
        });
    })
    .detach();
}

pub fn render(app: &mut AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let p = ui.p;
    if !app.input.ports.asked {
        read(app, cx);
    }
    let again = small_button(
        "ports-read",
        text::READ_AGAIN[at],
        Some(IconName::RefreshCw),
        ButtonKind::Ghost,
        cx.listener(|this, _: &ClickEvent, _, cx| read(this, cx)),
        ui,
        cx,
    );
    let head = card(&p).child(
        h_flex()
            .flex_wrap()
            .gap_4()
            .items_center()
            .child(
                headline(IconName::Usb, text::PORTS[at], text::PORTS_TEXT[at], &p)
                    .flex_1()
                    .min_w(size_px(260.)),
            )
            .child(again),
    );
    let Some(list) = &app.input.ports.list else {
        return head
            .child(status_line(IconName::Usb, text::PORTS_READING[at], &p))
            .into_any_element();
    };
    let mut advices = v_flex().gap_4();
    let mut any = false;
    for controller in list {
        for device in &controller.devices {
            let advice = device.advice();
            if device.keyboard || device.mouse || advice == Advice::Slowed {
                any = true;
                advices = advices.child(verdict(controller, device, advice, at, &p));
            }
        }
    }
    let free: usize = list.iter().map(|controller| controller.free).sum();
    let map = (list.iter().enumerate()).fold(
        fitting_grid("input-ports", 2, 340., cx).gap_4(),
        |grid, (number, one)| grid.child(controller(number + 1, one, at, &p)),
    );
    v_flex()
        .gap_4()
        .child(
            head.child(body_text(
                text::PORTS_FREE[at].replace("{n}", &free.to_string()),
                &p,
            ))
            .when(!any, |head| head.child(body_text(text::PORTS_NONE[at], &p))),
        )
        .child(advices)
        .child(section_title(text::PORTS_ALL[at]))
        .child(map)
        .into_any_element()
}

fn icon(device: &Device) -> IconName {
    if device.mouse {
        IconName::Mouse
    } else if device.keyboard {
        IconName::Keyboard
    } else {
        IconName::Usb
    }
}

fn place(place: Place, at: usize) -> &'static str {
    match place {
        Place::Processor => text::PLACE_PROCESSOR[at],
        Place::Chipset => text::PLACE_CHIPSET[at],
        Place::Other => text::PLACE_OTHER[at],
    }
}

/// How fast the port is, and how often it hears the device.
fn speed(device: &Device, at: usize) -> String {
    let speed = match device.speed {
        Speed::Low => "1.5 Mbit/s",
        Speed::Full => "12 Mbit/s",
        Speed::High => "480 Mbit/s",
        Speed::Super => "5 Gbit/s +",
    };
    let speed = if at == 0 {
        speed.replace('.', ",")
    } else {
        speed.to_string()
    };
    match device
        .most_hertz()
        .filter(|_| device.keyboard || device.mouse)
    {
        Some(most) => {
            let most = text::PORT_MOST[at].replace("{n}", &most.to_string());
            format!("{speed} · {most}")
        }
        None => speed,
    }
}

/// A device's way to the processor, and what to do about it.
fn verdict(
    controller: &Controller,
    device: &Device,
    advice: Advice,
    at: usize,
    p: &Palette,
) -> Div {
    let mut way = vec![text::PORT_PC[at].to_string()];
    if controller.place != Place::Processor {
        way.push(place(controller.place, at).to_string());
    }
    way.extend(std::iter::repeat_n("Hub".to_string(), device.hubs));
    way.push(device.name.clone());
    let ((label, words), tone) = match advice {
        Advice::BuiltIn => (
            (text::PORT_BUILT_IN, text::PORT_BUILT_IN_TEXT),
            Tone::Neutral,
        ),
        Advice::Fine => ((text::PORT_FINE, text::PORT_FINE_TEXT), Tone::Success),
        Advice::Hub => ((text::PORT_BETTER, text::PORT_HUB_TEXT), Tone::Accent),
        Advice::Slowed => ((text::PORT_BETTER, text::PORT_SLOWED_TEXT), Tone::Accent),
    };
    card(p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_4()
                .items_center()
                .child(
                    headline(icon(device), device.name.clone(), speed(device, at), p)
                        .flex_1()
                        .min_w(size_px(240.)),
                )
                .child(badge(label[at], tone, p)),
        )
        .child(
            h_flex()
                .flex_wrap()
                .gap_2()
                .items_center()
                .text_sm()
                .children(way.into_iter().enumerate().flat_map(|(step, name)| {
                    let arrow = (step > 0).then(|| {
                        Icon::new(IconName::ArrowRight)
                            .size(size_px(14.))
                            .text_color(p.muted)
                            .into_any_element()
                    });
                    let name = div().text_color(p.muted).child(name).into_any_element();
                    arrow.into_iter().chain([name])
                })),
        )
        .child(body_text(words[at], p))
}

fn controller(number: usize, controller: &Controller, at: usize, p: &Palette) -> Div {
    let free = match controller.free {
        0 => text::PORT_FREE_NONE[at].to_string(),
        1 => text::PORT_FREE_ONE[at].to_string(),
        free => text::PORT_FREE_MANY[at].replace("{n}", &free.to_string()),
    };
    card(p)
        .child(
            h_flex()
                .flex_wrap()
                .gap_3()
                .items_center()
                .child(
                    div()
                        .flex_1()
                        .min_w(size_px(120.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::PORT_GROUP[at].replace("{n}", &number.to_string())),
                )
                .child(badge(place(controller.place, at), Tone::Neutral, p)),
        )
        .children(controller.devices.iter().map(|device| {
            h_flex()
                .gap_3()
                .items_center()
                .child(
                    Icon::new(icon(device))
                        .size(size_px(18.))
                        .text_color(p.accent),
                )
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().child(device.name.clone()))
                        .child(div().text_xs().text_color(p.muted).child(speed(device, at))),
                )
        }))
        .child(div().text_xs().text_color(p.muted).child(free))
}

/// Development builds only: devices that aren't there.
pub fn made_up(state: &mut InputState) {
    let device = |name: &str, speed, every_us, hubs| Device {
        name: name.into(),
        speed,
        every_us,
        hubs,
        ..Default::default()
    };
    let of = |place, free, devices| Controller {
        place,
        free,
        devices,
    };
    state.ports = Ports {
        asked: true,
        list: Some(vec![
            of(
                Place::Processor,
                1,
                vec![Device {
                    mouse: true,
                    ..device("R5 Ultra Mouse 2.4G", Speed::High, Some(125), 0)
                }],
            ),
            of(
                Place::Chipset,
                2,
                vec![
                    Device {
                        keyboard: true,
                        ..device("Keychron K8 Pro", Speed::Full, Some(1000), 1)
                    },
                    Device {
                        slowed: true,
                        ..device("Portable SSD", Speed::High, None, 1)
                    },
                ],
            ),
        ]),
    };
}
