//! The USB page: which port each device is in, and whether another would be
//! better.

use afla_core::usb::{Advice, Controller, Device, Kind, Place, Speed};

use super::*;

/// How often the ports are looked at while the page is open: a device moved
/// shows by itself.
const LOOK_EVERY: Duration = Duration::from_secs(2);

#[derive(Default)]
pub struct Ports {
    pub asked: bool,
    list: Option<Vec<Controller>>,
}

fn follow(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    if std::mem::replace(&mut app.input.ports.asked, true) {
        return;
    }
    app.input.watching = Some(cx.spawn(async move |this, cx| {
        loop {
            let hidden = this.read_with(cx, |this, cx| this.monitor.read(cx).hidden());
            match hidden {
                Ok(true) => {
                    cx.background_executor().timer(LOOK_EVERY).await;
                    continue;
                }
                Ok(false) => {}
                Err(_) => break,
            }
            let look = async { afla_system::usb::controllers() };
            let list = cx.background_executor().spawn(look).await;
            let open = this.update(cx, |this, cx| {
                let ports = &mut this.input.ports;
                if ports.list.as_ref() != Some(&list) {
                    ports.list = Some(list);
                    cx.notify();
                }
            });
            if open.is_err() {
                break;
            }
            cx.background_executor().timer(LOOK_EVERY).await;
        }
    }));
}

pub fn render(app: &mut AflaApp, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Vec<AnyElement> {
    let p = ui.p;
    follow(app, cx);
    let Some(list) = &app.input.ports.list else {
        let reading = status_line(IconName::Usb, text::PORTS_READING[at], &p);
        return vec![card(&p).child(reading).into_any_element()];
    };
    // Two controllers of the same chip are one group of ports.
    let groups = [Place::Processor, Place::Chipset, Place::Other].map(|place| {
        let of = || list.iter().filter(move |one| one.place == place);
        let devices: Vec<&Device> = of().flat_map(|one| &one.devices).collect();
        let free: usize = of().map(|one| one.free).sum();
        (place, devices, free)
    });
    let mut blocks = vec![summary(&groups, at, &p).into_any_element()];
    let groups = groups.into_iter().enumerate();
    blocks.extend(
        groups
            .filter(|(_, (_, devices, free))| !devices.is_empty() || *free > 0)
            .map(|(number, (place, devices, free))| {
                group(number, place, &devices, free, at, &p, cx).into_any_element()
            }),
    );
    blocks
}

/// Whether all is well, and what to move.
fn summary(groups: &[(Place, Vec<&Device>, usize); 3], at: usize, p: &Palette) -> Div {
    let devices = || groups.iter().flat_map(|(_, devices, _)| devices);
    let better: Vec<&&Device> = devices().filter(|one| advice(one).is_some()).collect();
    let free: usize = groups.iter().map(|(.., free)| free).sum();
    let (icon, color, title) = match better.len() {
        _ if devices().next().is_none() => (IconName::Usb, p.accent, text::PORTS_EMPTY[at].into()),
        0 => (IconName::CircleCheck, p.green, text::PORTS_FINE[at].into()),
        1 => (IconName::Usb, p.accent, text::PORTS_ONE_BETTER[at].into()),
        n => {
            let title = text::PORTS_MANY_BETTER[at].replace("{n}", &n.to_string());
            (IconName::Usb, p.accent, title)
        }
    };
    let rows = better.iter().map(|device| {
        list_row(p)
            .child(icon_badge(icon_of(device), p.accent, 34., p))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(device.name.clone()),
                    )
                    .children(advice(device).map(|words| body_text(words[at], p))),
            )
    });
    card(p)
        .child(headline_in(
            icon,
            color,
            title,
            counted(devices().count(), free, at),
            p,
        ))
        .when(!better.is_empty(), |card| {
            card.child(v_flex().children(rows))
        })
        .child(
            div()
                .text_xs()
                .text_color(p.muted)
                .child(text::PORTS_MOVE[at]),
        )
}

/// "3 devices · 2 free ports".
fn counted(devices: usize, free: usize, at: usize) -> String {
    let devices = match devices {
        1 => text::PORTS_DEVICE[at].into(),
        n => text::PORTS_DEVICES[at].replace("{n}", &n.to_string()),
    };
    format!("{devices} · {}", free_ports(free, at))
}

fn free_ports(free: usize, at: usize) -> String {
    match free {
        0 => text::PORT_FREE_NONE[at].into(),
        1 => text::PORT_FREE_ONE[at].into(),
        n => text::PORT_FREE_MANY[at].replace("{n}", &n.to_string()),
    }
}

/// Why it should be moved.
fn advice(device: &Device) -> Option<Both> {
    match device.advice() {
        Advice::BuiltIn | Advice::Fine => None,
        Advice::Hub => Some(text::PORT_HUB_TEXT),
        Advice::Slowed => Some(text::PORT_SLOWED_TEXT),
    }
}

fn icon_of(device: &Device) -> IconName {
    if device.mouse {
        return IconName::Mouse;
    }
    if device.keyboard {
        return IconName::Keyboard;
    }
    match device.kind {
        Kind::Disk => IconName::HardDrive,
        Kind::Sound => IconName::Headphones,
        Kind::Camera => IconName::Webcam,
        Kind::Bluetooth => IconName::Bluetooth,
        Kind::Network => IconName::Network,
        Kind::Printer => IconName::Printer,
        Kind::Controller => IconName::Gamepad2,
        Kind::Other => IconName::Usb,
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
    let more = if device.built_in {
        Some(text::PORT_BUILT_IN[at].into())
    } else {
        (device.most_hertz())
            .filter(|_| device.keyboard || device.mouse)
            .map(|most| text::PORT_MOST[at].replace("{n}", &most.to_string()))
    };
    match more {
        Some(more) => format!("{speed} · {more}"),
        None => speed,
    }
}

/// The ports of one chip: a tile for each device, then the free ones.
fn group(
    number: usize,
    place: Place,
    devices: &[&Device],
    free: usize,
    at: usize,
    p: &Palette,
    cx: &App,
) -> Div {
    let (icon, name) = match place {
        Place::Processor => (IconName::Cpu, text::PLACE_PROCESSOR),
        Place::Chipset => (IconName::CircuitBoard, text::PLACE_CHIPSET),
        Place::Other => (IconName::Microchip, text::PLACE_OTHER),
    };
    let id = ["ports-processor", "ports-chipset", "ports-other"][number];
    let empty = (free > 0).then(|| {
        tile_of(p)
            .border_dashed()
            .border_color(p.border_strong)
            .child(
                h_flex()
                    .gap_1p5()
                    .children((0..free.min(4)).map(|_| socket(None, p))),
            )
            .child(body_text(
                match free {
                    1 => text::PORT_FREE[at].into(),
                    n => text::PORTS_FREE[at].replace("{n}", &n.to_string()),
                },
                p,
            ))
    });
    card(p)
        .child(headline(
            icon,
            name[at],
            counted(devices.len(), free, at),
            p,
        ))
        .child(
            fitting_grid(id, 3, 250., cx)
                .gap_3()
                .children(devices.iter().map(|device| used(device, at, p)))
                .children(empty),
        )
}

fn tile_of(p: &Palette) -> Div {
    h_flex()
        .min_h(size_px(68.))
        .px_3()
        .py_2()
        .gap_3()
        .items_center()
        .rounded(px(R_TILE))
        .border_1()
        .border_color(p.border)
        .bg(p.background)
}

/// A port with its device.
fn used(device: &Device, at: usize, p: &Palette) -> Div {
    let better = advice(device).is_some();
    tile_of(p)
        .when(better, |tile| {
            tile.border_color(p.accent.opacity(0.55))
                .bg(p.background.blend(p.accent.opacity(0.06)))
        })
        .child(
            v_flex()
                .flex_shrink_0()
                .items_center()
                .gap_1()
                .child(
                    Icon::new(icon_of(device))
                        .size(size_px(20.))
                        .text_color(if better { p.accent } else { p.text }),
                )
                .child(socket(Some(device.speed), p)),
        )
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(
                    div()
                        .truncate()
                        .text_sm()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(device.name.clone()),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(bars(device.speed, p))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(p.muted)
                                .child(speed(device, at)),
                        ),
                ),
        )
}

/// The mouth of a port: blue inside when it is fast, as on a real PC.
fn socket(speed: Option<Speed>, p: &Palette) -> Div {
    let inside = match speed {
        Some(Speed::Super) => p.series.memory,
        Some(_) => p.muted,
        None => p.border_strong,
    };
    div()
        .w(size_px(26.))
        .h(size_px(13.))
        .p(size_px(2.5))
        .rounded(px(3.))
        .border_1()
        .border_color(p.border_strong)
        .bg(p.surface)
        .child(div().w_full().h(size_px(3.5)).rounded(px(1.)).bg(inside))
}

/// One bar for each speed there is, lit up to its own.
fn bars(speed: Speed, p: &Palette) -> Div {
    let all = [Speed::Low, Speed::Full, Speed::High, Speed::Super];
    h_flex()
        .flex_shrink_0()
        .items_end()
        .gap(px(2.))
        .children(all.into_iter().enumerate().map(|(step, one)| {
            div()
                .w(size_px(3.))
                .h(size_px(4. + step as f32 * 2.5))
                .rounded(px(1.))
                .bg(if one <= speed { p.green } else { p.track })
        }))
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
    let kind = |name, speed, kind| Device {
        kind,
        ..device(name, speed, None, 0)
    };
    state.ports = Ports {
        asked: true,
        list: Some(vec![
            of(
                Place::Processor,
                1,
                vec![
                    Device {
                        mouse: true,
                        ..device("R5 Ultra Mouse 2.4G", Speed::High, Some(125), 0)
                    },
                    kind("USB Audio Device", Speed::Full, Kind::Sound),
                ],
            ),
            of(
                Place::Chipset,
                6,
                vec![
                    Device {
                        keyboard: true,
                        ..device("Keychron K8 Pro", Speed::Full, Some(1000), 1)
                    },
                    Device {
                        slowed: true,
                        kind: Kind::Disk,
                        ..device("Portable SSD", Speed::High, None, 0)
                    },
                    kind("Samsung T7", Speed::Super, Kind::Disk),
                    kind("HD Pro Webcam C920", Speed::High, Kind::Camera),
                    Device {
                        built_in: true,
                        ..kind("Bluetooth", Speed::Full, Kind::Bluetooth)
                    },
                ],
            ),
        ]),
    };
}
