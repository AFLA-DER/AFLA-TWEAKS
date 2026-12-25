//! The Display page: the monitors (the user's requests), their
//! refresh rate (10/12/2026) and resolution (11/12/2026), whether each
//! monitor uses its highest, a way to pick another, and what to check when
//! the highest one is missing.

use std::time::{Duration, Instant};

use afla_core::log::LogTag;
use afla_system::display::layout::{self, Spot};
use afla_system::display::{self, Monitor, RateError, Switched};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::pages::Page;
use crate::personalize_page::screens;
use crate::settings_store::{self, notice};
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, PAGE_MAX_WIDTH, Tone, Ui, badge, body_text, button, card, icon_badge,
    notice_banner, page, page_header, section_title, segmented, size_px,
};

pub mod colors;

/// How long a new rate or resolution waits to be kept before the one before
/// it comes back, as in Windows' own display settings: a monitor that goes
/// black at the new rate or resolution comes back by itself (the author's request of 10/12/2026).
pub const KEEP_FOR: Duration = Duration::from_secs(15);

/// What the page shows: the monitors as Windows reported them last.
#[derive(Default)]
pub struct HardwareState {
    pub monitors: Vec<Monitor>,
    pub adapters: Vec<String>,
    /// Where each screen is and how it is turned.
    pub spots: Vec<Spot>,
    pub colors: colors::Colors,
    /// The monitor shown, by its Windows name.
    pub chosen: Option<String>,
    /// A change is being made.
    pub busy: bool,
    /// A change made but not kept yet.
    pending: Option<PendingChange>,
    /// Tells a pending change from the ones before it.
    seq: u64,
}

/// A monitor's resolution and rate together: what Windows sets at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Mode {
    width: u32,
    height: u32,
    hz: u32,
}

impl Mode {
    fn of(monitor: &Monitor) -> Self {
        Self {
            width: monitor.width,
            height: monitor.height,
            hz: monitor.current_hz,
        }
    }
}

/// What the user changed: the rate, or the resolution (11/12/2026).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum What {
    Rate,
    Resolution,
}

/// "144 Hz", or "2560 × 1440" (with the rate when it changes with it).
fn value_label(what: What, mode: Mode, before: Mode) -> String {
    match what {
        What::Rate => format!("{} Hz", mode.hz),
        What::Resolution if mode.hz != before.hz => {
            format!("{} × {}, {} Hz", mode.width, mode.height, mode.hz)
        }
        What::Resolution => format!("{} × {}", mode.width, mode.height),
    }
}

/// "2560 × 1440".
fn size_label((width, height): (u32, u32)) -> String {
    format!("{width} × {height}")
}

/// A change made and waiting for "Keep".
struct PendingChange {
    device: String,
    name: String,
    what: What,
    mode: Mode,
    /// The mode to go back to: the last one kept.
    previous: Mode,
    until: Instant,
    seq: u64,
}

impl PendingChange {
    fn label(&self) -> String {
        value_label(self.what, self.mode, self.previous)
    }

    fn previous_label(&self) -> String {
        value_label(self.what, self.previous, self.mode)
    }
}

/// The change asked for. `Back` goes to a mode as it was.
#[derive(Clone, Copy)]
enum Target {
    Rate(u32),
    Resolution(u32, u32),
    Back { mode: Mode, timeout: bool },
}

impl HardwareState {
    /// A change waits for "Keep", or is being made.
    pub fn on_trial(&self) -> bool {
        self.busy || self.pending.is_some()
    }

    /// Reads the monitors again; keeps the chosen one if it is still there.
    pub fn refresh(&mut self) {
        self.monitors = display::monitors();
        self.adapters = display::adapters();
        self.spots = layout::spots().unwrap_or_default();
        if !self
            .monitors
            .iter()
            .any(|monitor| Some(&monitor.device) == self.chosen.as_ref())
        {
            self.chosen = self.monitors.first().map(|monitor| monitor.device.clone());
        }
    }

    fn chosen(&self) -> Option<&Monitor> {
        self.monitors
            .iter()
            .find(|monitor| Some(&monitor.device) == self.chosen.as_ref())
    }
}

impl AflaApp {
    /// A rate or a resolution picked by the user: tried, and kept only with
    /// "Keep" within `KEEP_FOR`. While one waits, the other monitors stay as
    /// they are (that monitor may be black).
    fn change_monitor(&mut self, monitor: &Monitor, target: Target, cx: &mut Context<Self>) {
        let unchanged = match target {
            Target::Rate(hz) => monitor.current_hz == hz,
            Target::Resolution(width, height) => (monitor.width, monitor.height) == (width, height),
            Target::Back { .. } => false,
        };
        // Personalization has an arrangement on trial: one at a time.
        if unchanged || self.look.arranging.on_trial() {
            return;
        }
        if let Some(pending) = &self.hardware.pending
            && pending.device != monitor.device
        {
            return;
        }
        self.apply_change(
            monitor.device.clone(),
            monitor.name.clone(),
            Mode::of(monitor),
            target,
            cx,
        );
    }

    /// "Keep": the pending change stays, saved as the mode Windows starts
    /// with. Saved off the window thread, as `apply_change` switches; if
    /// Windows does not save it, the change still waits for "Keep".
    fn keep_change(&mut self, cx: &mut Context<Self>) {
        if self.hardware.busy {
            return;
        }
        let Some(pending) = &self.hardware.pending else {
            return;
        };
        let (device, name, mode, value) = (
            pending.device.clone(),
            pending.name.clone(),
            pending.mode,
            pending.label(),
        );
        self.hardware.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { display::keep_mode(&device, mode.width, mode.height, mode.hz) })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.hardware.busy = false;
                let tr = crate::i18n::tr(cx);
                let (text, ok) = match result {
                    // Saved, for the next start too when Windows asks for a restart:
                    // the mode is already in use.
                    Ok(_) => {
                        app.hardware.pending = None;
                        (
                            tr.hw_kept
                                .replace("{name}", &name)
                                .replace("{value}", &value),
                            true,
                        )
                    }
                    // Not "the monitor does not accept it": the mode is in use.
                    Err(error) => {
                        let code = match error {
                            RateError::Failed(code) => code,
                            // DISP_CHANGE_BADMODE.
                            RateError::NotSupported => -2,
                        };
                        (
                            tr.hw_set_failed
                                .replace("{name}", &name)
                                .replace("{code}", &code.to_string()),
                            false,
                        )
                    }
                };
                settings_store::set_notice_in(cx, LogTag::Windows, text, ok);
                cx.notify();
            });
        })
        .detach();
    }

    /// "Go back", or no "Keep" in time: the mode kept before comes back.
    fn revert_change(&mut self, timeout: bool, cx: &mut Context<Self>) {
        let Some(pending) = &self.hardware.pending else {
            return;
        };
        let (device, name, now, mode) = (
            pending.device.clone(),
            pending.name.clone(),
            pending.mode,
            pending.previous,
        );
        self.apply_change(device, name, now, Target::Back { mode, timeout }, cx);
    }

    /// Makes a change off the window thread (Windows may take a moment to
    /// switch), then reads the monitors again and says how it went. `now`:
    /// the monitor's mode before the change.
    fn apply_change(
        &mut self,
        device: String,
        name: String,
        now: Mode,
        target: Target,
        cx: &mut Context<Self>,
    ) {
        if self.hardware.busy {
            return;
        }
        self.hardware.busy = true;
        cx.notify();
        let at = device.clone();
        cx.spawn(async move |this, cx| {
            let (mode, result) = cx
                .background_executor()
                .spawn(async move {
                    // A new resolution keeps the rate when the monitor offers
                    // it there, otherwise takes the highest it offers there.
                    let mode = match target {
                        Target::Rate(hz) => Some(Mode { hz, ..now }),
                        Target::Resolution(width, height) => {
                            display::rate_at(&at, width, height, now.hz).map(|hz| Mode {
                                width,
                                height,
                                hz,
                            })
                        }
                        Target::Back { mode, .. } => Some(mode),
                    };
                    let result = match (target, mode) {
                        // The mode Windows has saved: the one kept last.
                        (Target::Back { .. }, _) => display::put_back(&at),
                        // Tried only: saved by "Keep" alone.
                        (_, Some(mode)) => display::set_mode(&at, mode.width, mode.height, mode.hz),
                        (_, None) => Err(RateError::NotSupported),
                    };
                    (mode, result)
                })
                .await;
            let _ = this.update(cx, |app, cx| {
                app.hardware.busy = false;
                app.hardware.refresh();
                let tr = crate::i18n::tr(cx);
                let what = match target {
                    Target::Rate(_) => What::Rate,
                    Target::Resolution(..) => What::Resolution,
                    Target::Back { .. } => app
                        .hardware
                        .pending
                        .as_ref()
                        .map_or(What::Rate, |pending| pending.what),
                };
                let asked = match (mode, target) {
                    (Some(mode), _) => mode,
                    (None, Target::Resolution(width, height)) => Mode {
                        width,
                        height,
                        ..now
                    },
                    (None, _) => now,
                };
                let value = value_label(what, asked, now);
                let (text, ok) = match (&result, target) {
                    (Ok(Switched::Now), Target::Back { timeout, .. }) => {
                        app.hardware.pending = None;
                        let text = if timeout {
                            tr.hw_back_timeout
                        } else {
                            tr.hw_back
                        };
                        (
                            text.replace("{name}", &name).replace("{value}", &value),
                            true,
                        )
                    }
                    (Ok(Switched::Now), _) => {
                        // Going back returns to the mode kept last, not to one
                        // tried and not kept.
                        let kept = app
                            .hardware
                            .pending
                            .as_ref()
                            .map_or(now, |pending| pending.previous);
                        app.hardware.seq += 1;
                        let seq = app.hardware.seq;
                        app.hardware.pending = Some(PendingChange {
                            device: device.clone(),
                            name: name.clone(),
                            what,
                            mode: asked,
                            previous: kept,
                            until: Instant::now() + KEEP_FOR,
                            seq,
                        });
                        app.watch_pending(seq, cx);
                        (
                            tr.hw_set_ok
                                .replace("{name}", &name)
                                .replace("{value}", &value),
                            true,
                        )
                    }
                    // Windows would switch only after a restart: nothing
                    // changed or was saved, so nothing waits for "Keep". Not
                    // a failure.
                    (Ok(Switched::AtRestart), _) => (
                        tr.hw_set_restart
                            .replace("{name}", &name)
                            .replace("{value}", &value),
                        true,
                    ),
                    (Err(RateError::NotSupported), _) => (
                        tr.hw_set_unsupported
                            .replace("{name}", &name)
                            .replace("{value}", &value),
                        false,
                    ),
                    (Err(RateError::Failed(code)), _) => (
                        tr.hw_set_failed
                            .replace("{name}", &name)
                            .replace("{code}", &code.to_string()),
                        false,
                    ),
                };
                // A way back that failed, or that waits for a restart, leaves
                // nothing to wait for (the window puts it back again when it
                // closes, see `display::revert_untried`).
                if result != Ok(Switched::Now) && matches!(target, Target::Back { .. }) {
                    app.hardware.pending = None;
                }
                settings_store::set_notice_in(cx, LogTag::Windows, text, ok);
                cx.notify();
            });
        })
        .detach();
    }

    /// Counts the seconds of a pending change down, a redraw each second, and
    /// goes back when they run out. Ends as soon as that change is kept, gone
    /// back from, or followed by another.
    fn watch_pending(&mut self, seq: u64, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                let left = this
                    .update(cx, |app, _| {
                        app.hardware
                            .pending
                            .as_ref()
                            .filter(|pending| pending.seq == seq)
                            .map(|pending| pending.until.saturating_duration_since(Instant::now()))
                    })
                    .ok()
                    .flatten();
                let Some(left) = left else {
                    break;
                };
                // Wakes on the whole seconds, so the number shown is right;
                // past the end, until the way back is done (another change
                // being set holds it a moment).
                let step = match left.as_millis() % 1000 {
                    0 if left.is_zero() => Duration::from_millis(250),
                    0 => Duration::from_secs(1),
                    rest => Duration::from_millis(rest as u64),
                };
                cx.background_executor().timer(step).await;
                let _ = this.update(cx, |app, cx| {
                    let Some(pending) = app
                        .hardware
                        .pending
                        .as_ref()
                        .filter(|pending| pending.seq == seq)
                    else {
                        return;
                    };
                    if Instant::now() >= pending.until {
                        app.revert_change(true, cx);
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    }
}

pub fn render(
    app: &mut AflaApp,
    ui: &Ui,
    tr: &'static Tr,
    s: afla_core::settings::Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !app.hardware.colors.asked {
        app.hardware.colors.asked = true;
        colors::read(cx);
    }
    let p = ui.p;
    let state = &app.hardware;
    let info = Page::Hardware.info(s.language, s.mode);

    let mut refresh = card(&p).gap_4().child(
        h_flex()
            .gap_3()
            .items_center()
            .child(icon_badge(IconName::Monitor, p.accent, 40., &p))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(section_title(tr.hw_refresh_title))
                    .child(body_text(tr.hw_refresh_text, &p)),
            )
            .child(button(
                "hw-reload",
                tr.hw_reload,
                Some(IconName::RefreshCw),
                ButtonKind::Secondary,
                cx.listener(|this, _: &ClickEvent, _, cx| {
                    this.hardware.refresh();
                    colors::read(cx);
                    cx.notify();
                }),
                ui,
                cx,
            )),
    );

    // More than one monitor: which one the rest of the card is about.
    if state.monitors.len() > 1 {
        let options = state
            .monitors
            .iter()
            .map(|monitor| {
                let label = if monitor.primary {
                    format!("{} ({})", monitor.name, tr.hw_primary)
                } else {
                    monitor.name.clone()
                };
                (index_of(&state.monitors, &monitor.device), label.into())
            })
            .collect();
        let chosen = state
            .chosen
            .as_ref()
            .map(|device| index_of(&state.monitors, device))
            .unwrap_or(0);
        let this = cx.entity().downgrade();
        let devices: Vec<String> = state.monitors.iter().map(|m| m.device.clone()).collect();
        refresh = refresh.child(v_flex().gap_2().child(label(tr.hw_monitor, &p)).child(
            h_flex().child(segmented(
                "hw-monitor",
                options,
                chosen,
                ui,
                cx,
                move |index: usize, cx| {
                    let device = devices.get(index).cloned();
                    let _ = this.update(cx, |app, cx| {
                        app.hardware.chosen = device;
                        cx.notify();
                    });
                },
            )),
        ));
    }

    match state.chosen() {
        None => refresh = refresh.child(body_text(tr.hw_no_monitors, &p)),
        Some(monitor) => {
            refresh = refresh.child(monitor_block(monitor, state, ui, tr, cx));
            refresh = refresh.children(turn_block(app, monitor, ui, tr.at(), cx));
        }
    }
    refresh = refresh.child(notice_banner(notice(cx), &p));

    // The two things to check when the highest rate is missing.
    let missing = hint(
        IconName::MonitorCog,
        tr.hw_missing_title,
        tr.hw_missing_text.to_string(),
        &p,
    );
    let mut cable_text = tr.hw_cable_text.to_string();
    if let Some(monitor) = state.chosen()
        && display::maybe_on_motherboard(monitor, &state.adapters)
    {
        let other = state
            .adapters
            .iter()
            .find(|adapter| **adapter != monitor.adapter)
            .cloned()
            .unwrap_or_default();
        cable_text = format!(
            "{}\n{cable_text}",
            tr.hw_cable_warning
                .replace("{name}", &monitor.name)
                .replace("{adapter}", &monitor.adapter)
                .replace("{other}", &other)
        );
    }
    let cable = hint(IconName::Cable, tr.hw_cable_title, cable_text, &p);

    let colors = state
        .chosen()
        .map(|monitor| colors::colors_card(app, monitor, ui, tr.at(), cx).into_any_element());
    let video = colors::video_card(app, ui, tr.at(), cx).map(IntoElement::into_any_element);
    let blocks = [
        page_header(info.title, tr.hw_subtitle, &p).into_any_element(),
        refresh.into_any_element(),
    ]
    .into_iter()
    .chain(colors)
    .chain(video)
    .chain([missing.into_any_element(), cable.into_any_element()])
    .collect();
    page("hardware", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

fn index_of(monitors: &[Monitor], device: &str) -> usize {
    monitors
        .iter()
        .position(|monitor| monitor.device == device)
        .unwrap_or(0)
}

fn label(text: &'static str, p: &Palette) -> Div {
    div()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .child(text)
}

/// How many resolutions the picker offers at most (the largest ones).
const RESOLUTION_CHOICES: usize = 5;

/// The chosen monitor: its card, whether it uses its largest resolution and
/// highest rate, and the ones to pick from. While a change waits for "Keep",
/// that is the one main action; otherwise the largest resolution comes first.
fn monitor_block(
    monitor: &Monitor,
    state: &HardwareState,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let waiting = state.pending.is_some();
    let this = cx.entity().downgrade();

    // Resolution.
    let current = (monitor.width, monitor.height);
    let biggest = monitor.max_resolution();
    let res_status = if monitor.at_max_resolution() {
        badge(
            tr.hw_res_at_max.replace("{value}", &size_label(current)),
            Tone::Success,
            &p,
        )
    } else {
        badge(
            tr.hw_res_below_max
                .replace("{current}", &size_label(current))
                .replace("{max}", &size_label(biggest)),
            Tone::Accent,
            &p,
        )
    };
    let options = monitor
        .resolution_choices(RESOLUTION_CHOICES)
        .into_iter()
        .map(|size| (size, size_label(size).into()))
        .collect();
    let target = monitor.clone();
    let res_picker = segmented("hw-resolution", options, current, ui, cx, {
        let this = this.clone();
        move |(width, height): (u32, u32), cx| {
            let monitor = target.clone();
            let _ = this.update(cx, |app, cx| {
                app.change_monitor(&monitor, Target::Resolution(width, height), cx)
            });
        }
    });
    let res_below = !monitor.at_max_resolution();
    let target = monitor.clone();
    let res_button = (res_below && !waiting).then(|| {
        button(
            "hw-use-max-resolution",
            tr.hw_use_value.replace("{value}", &size_label(biggest)),
            Some(IconName::Maximize),
            ButtonKind::Primary,
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.change_monitor(&target, Target::Resolution(biggest.0, biggest.1), cx);
            }),
            ui,
            cx,
        )
    });

    // Rate.
    let rate_status = if monitor.at_max() {
        badge(
            tr.hw_at_max
                .replace("{hz}", &monitor.current_hz.to_string()),
            Tone::Success,
            &p,
        )
    } else {
        badge(
            tr.hw_below_max
                .replace("{current}", &monitor.current_hz.to_string())
                .replace("{max}", &monitor.max_hz().to_string()),
            Tone::Accent,
            &p,
        )
    };
    let options = monitor
        .rates
        .iter()
        .map(|hz| (*hz, format!("{hz} Hz").into()))
        .collect();
    let target = monitor.clone();
    let rate_picker = segmented(
        "hw-rate",
        options,
        monitor.current_hz,
        ui,
        cx,
        move |hz: u32, cx| {
            let monitor = target.clone();
            let _ = this.update(cx, |app, cx| {
                app.change_monitor(&monitor, Target::Rate(hz), cx)
            });
        },
    );
    let max = monitor.max_hz();
    let target = monitor.clone();
    let rate_button = (!monitor.at_max() && !waiting).then(|| {
        button(
            "hw-use-max",
            tr.hw_use_max.replace("{hz}", &max.to_string()),
            Some(IconName::Gauge),
            // One main action: the resolution first, it changes the rates.
            if res_below {
                ButtonKind::Secondary
            } else {
                ButtonKind::Primary
            },
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.change_monitor(&target, Target::Rate(max), cx);
            }),
            ui,
            cx,
        )
    });

    let section = |title: &'static str, status: Div, picker: Div, action: Option<AnyElement>| {
        v_flex()
            .gap_2()
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .flex_wrap()
                    .child(label(title, &p))
                    .child(status),
            )
            .child(h_flex().flex_wrap().child(picker))
            .when_some(action, |section, action| {
                section.child(h_flex().child(action))
            })
    };
    v_flex()
        .gap_4()
        .child(
            v_flex()
                .gap_1()
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(monitor.name.clone()),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(p.muted)
                        .child(monitor.adapter.clone()),
                ),
        )
        .child(section(
            tr.hw_resolution,
            res_status,
            res_picker,
            res_button.map(IntoElement::into_any_element),
        ))
        .child(section(
            tr.hw_rate,
            rate_status,
            rate_picker,
            rate_button.map(IntoElement::into_any_element),
        ))
        .when(state.busy, |block| {
            block.child(body_text(tr.hw_setting, &p))
        })
}

/// How the chosen monitor is turned; the question after a turn takes its place.
/// Nothing for a screen that shows the same as another.
fn turn_block(
    app: &AflaApp,
    monitor: &Monitor,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    if let Some(question) = screens::pending(app, ui, at, cx) {
        return Some(question);
    }
    let spots = &app.hardware.spots;
    let spot = spots.iter().find(|spot| spot.device == monitor.device)?;
    let id = spot.now.id.clone();
    let this = cx.entity().downgrade();
    let picker = segmented(
        "hw-turn",
        screens::turns(at),
        spot.now.turn,
        ui,
        cx,
        move |turn, cx| {
            let _ = this.update(cx, |app, cx| screens::turn(app, &id, turn, cx));
        },
    );
    Some(
        v_flex()
            .gap_2()
            .child(label(crate::i18n::personalize::SCREEN_TURN[at], &ui.p))
            .child(h_flex().flex_wrap().child(picker)),
    )
}

impl AflaApp {
    /// The confirmation of a change waiting for "Keep", for the panel that
    /// opens under the notifications bell (the author's request of 11/12/2026):
    /// it shows on any page, until the change is kept or undone.
    pub(crate) fn hardware_keep_panel(
        &self,
        ui: &Ui,
        tr: &'static Tr,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let pending = self.hardware.pending.as_ref()?;
        Some(keep_box(pending, self.hardware.busy, ui, tr, cx))
    }
}

/// The new resolution or rate waiting for "Keep": the seconds left, a bar
/// that empties in step with them, "Keep" and "Go back".
fn keep_box(
    pending: &PendingChange,
    busy: bool,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let left = pending.until.saturating_duration_since(Instant::now());
    let seconds = left.as_secs_f32().ceil() as u32;
    let until = pending.until;
    let share = move || {
        until
            .saturating_duration_since(Instant::now())
            .as_secs_f32()
            / KEEP_FOR.as_secs_f32()
    };
    // A clock, not a movement: it runs at its real speed whatever the
    // animation speed, linear, and with animations off it moves a step a
    // second with the number.
    let fill = div()
        .h_full()
        .rounded_full()
        .bg(p.accent)
        .w(relative(share()));
    let fill = if ui.m.off() || left.is_zero() {
        fill.into_any_element()
    } else {
        // GPUI times the animation from its first frame and ends it when this
        // duration has passed, so the duration is the whole `KEEP_FOR`, never
        // the time left at this render, which would end it halfway.
        fill.with_animation(
            ElementId::Name(format!("hw-keep-{}", pending.seq).into()),
            Animation::new(KEEP_FOR),
            move |fill, _| fill.w(relative(share())),
        )
        .into_any_element()
    };
    let text = tr
        .hw_keep_text
        .replace("{name}", &pending.name)
        .replace("{value}", &pending.label())
        .replace("{previous}", &pending.previous_label())
        .replace("{seconds}", &seconds.to_string());
    v_flex()
        .gap_3()
        .p_4()
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    Icon::new(IconName::Timer)
                        .size(size_px(16.))
                        .text_color(p.accent),
                )
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tr.hw_keep_title.replace("{value}", &pending.label())),
                ),
        )
        .child(body_text(text, &p))
        .child(
            div()
                .h(size_px(4.))
                .w_full()
                .rounded_full()
                .bg(p.track)
                .child(fill),
        )
        .when(!busy, |block| {
            block.child(
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .child(button(
                        "hw-keep",
                        tr.hw_keep,
                        Some(IconName::Check),
                        ButtonKind::Primary,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.keep_change(cx)),
                        ui,
                        cx,
                    ))
                    .child(button(
                        "hw-go-back",
                        tr.hw_go_back,
                        Some(IconName::Undo2),
                        ButtonKind::Secondary,
                        cx.listener(|this, _: &ClickEvent, _, cx| this.revert_change(false, cx)),
                        ui,
                        cx,
                    )),
            )
        })
}

/// A card with advice: an icon, a title and its text, one paragraph a line.
fn hint(icon: IconName, title: &'static str, text: String, p: &Palette) -> Div {
    let mut lines = v_flex().gap_1();
    for line in text.lines() {
        lines = lines.child(body_text(line.to_string(), p));
    }
    card(p).child(
        h_flex()
            .gap_3()
            .items_start()
            .child(icon_badge(icon, p.accent, 36., p))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(section_title(title))
                    .child(lines),
            ),
    )
}
