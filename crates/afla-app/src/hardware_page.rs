//! The Display page: the monitors (the user's requests), where they are and how
//! they are turned, their refresh rate (10/12/2026) and resolution (11/12/2026),
//! their colors and HDR (25/12/2026), and what to check when the highest
//! resolution or rate is missing.

use std::time::{Duration, Instant};

use afla_core::log::LogTag;
use afla_core::screens::Placed;
use afla_system::display::layout::{self, INCHES, Spot};
use afla_system::display::{self, Monitor, RateError, Switched};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::app::AflaApp;
use crate::i18n::Tr;
use crate::i18n::graphics as text;
use crate::motion::reveal;
use crate::pages::Page;
use crate::personalize_page::screens::{self, Spotted};
use crate::settings_store::{self, notice};
use crate::theme::Palette;
use crate::widgets::{
    ButtonKind, MONO, PAGE_MAX_WIDTH, R_TILE, Tone, Ui, attention, badge, body_text, button, card,
    fitting_grid, headline, icon_badge, icon_button, notice_banner, page, page_header_with,
    section_title, segmented, size_px, small_button,
};

pub mod colors;
pub mod custom;
pub mod night;
pub mod picture;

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
    /// The diagonals corrected by hand (`settings_store::screen_sizes`).
    sizes: std::collections::BTreeMap<String, u16>,
    pub colors: colors::Colors,
    pub custom: custom::Custom,
    /// The window with the picture to set the colors by.
    picture: Option<AnyWindowHandle>,
    /// The monitor shown, by its Windows name.
    pub chosen: Option<String>,
    /// A change is being made.
    pub busy: bool,
    /// A change made but not kept yet.
    pending: Option<PendingChange>,
    /// Tells a pending change from the ones before it.
    seq: u64,
    /// How many times the monitors were read: only the newest counts.
    reads: u64,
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

/// What Windows says of the screens, and the diagonals corrected by hand.
struct Screens {
    monitors: Vec<Monitor>,
    adapters: Vec<String>,
    spots: Vec<Spot>,
    sizes: std::collections::BTreeMap<String, u16>,
}

impl Screens {
    fn read() -> Self {
        Self {
            monitors: display::monitors(),
            adapters: display::adapters(),
            spots: layout::spots().unwrap_or_default(),
            sizes: settings_store::screen_sizes(),
        }
    }
}

/// Reads the monitors again off the window's thread: the page opens at once,
/// with what was there.
pub fn refresh_later(app: &mut AflaApp, cx: &mut Context<AflaApp>) {
    app.hardware.reads += 1;
    let read = app.hardware.reads;
    let task = cx.background_executor().spawn(async { Screens::read() });
    cx.spawn(async move |this, cx| {
        let screens = task.await;
        let _ = this.update(cx, |this, cx| {
            // Read again since: this one is old.
            if this.hardware.reads == read {
                this.hardware.show(screens);
                cx.notify();
            }
        });
    })
    .detach();
}

impl HardwareState {
    /// A change waits for "Keep", or is being made.
    pub fn on_trial(&self) -> bool {
        self.busy || self.pending.is_some()
    }

    /// Reads the monitors again; keeps the chosen one if it is still there.
    pub fn refresh(&mut self) {
        self.reads += 1;
        self.show(Screens::read());
    }

    fn show(&mut self, screens: Screens) {
        self.monitors = screens.monitors;
        self.adapters = screens.adapters;
        self.spots = screens.spots;
        self.sizes = screens.sizes;
        if !self
            .monitors
            .iter()
            .any(|monitor| Some(&monitor.device) == self.chosen.as_ref())
        {
            self.chosen = self.monitors.first().map(|monitor| monitor.device.clone());
        }
    }

    /// The diagonals corrected by hand, also for the drawing of Personalize.
    pub fn know_sizes(&mut self, sizes: std::collections::BTreeMap<String, u16>) {
        self.sizes = sizes;
    }

    /// How big a screen is, in tenths of an inch: as corrected, or as it says.
    pub fn inches(&self, spot: &Spot) -> Option<u16> {
        let corrected = self.sizes.get(&spot.now.id).copied();
        corrected
            .filter(|inches| INCHES.contains(inches))
            .or(spot.inches)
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
        // An arrangement drawn and not applied has the old size.
        self.look.arranging.forget();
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
                app.look.arranging.glide();
                app.hardware.refresh();
                colors::after_switch(cx);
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
    window: &mut Window,
    ui: &Ui,
    tr: &'static Tr,
    s: afla_core::settings::Settings,
    cx: &mut Context<AflaApp>,
) -> AnyElement {
    if !app.hardware.colors.asked {
        app.hardware.colors.asked = true;
        screens::dev_draft(app);
        colors::read(cx);
    }
    let p = ui.p;
    // Its place in the drawing; none when Windows gives no place to it.
    let number = {
        let state = &app.hardware;
        (state.spots.iter()).position(|spot| Some(&spot.device) == state.chosen.as_ref())
    };
    if let Some(number) = number {
        screens::choose(app, number);
    }
    let info = Page::Hardware.info(s.language, s.mode);
    let header = page_header_with(
        info.title,
        tr.hw_subtitle,
        button(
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
        ),
        &p,
    );
    let mut blocks = vec![header.into_any_element()];
    match app.hardware.chosen().cloned().as_ref() {
        None => {
            let none = card(&p).child(body_text(tr.hw_no_monitors, &p));
            blocks.push(none.into_any_element());
        }
        Some(monitor) => {
            let at = tr.at();
            let custom = custom::row(app, monitor, ui, at, window, cx);
            blocks.push(screens_card(app, monitor, number, custom, ui, tr, cx).into_any_element());
            blocks.push(custom::games_card(app, ui, at, window, cx).into_any_element());
            let colors = colors::colors_card(app, monitor, number, ui, at, cx);
            blocks.push(colors.into_any_element());
            let managed = night::management_card(app, monitor, number, ui, at, cx);
            blocks.extend(managed.map(|managed| reveal(managed, "hw-managed", ui.m)));
            let hdr = colors::hdr_card(app, monitor, number, ui, at, cx);
            blocks.extend(hdr.map(|hdr| reveal(hdr, "hw-hdr", ui.m)));
        }
    }
    let light = night::night_card(app, ui, tr.at(), window, cx);
    blocks.extend(light.map(|light| reveal(light, "hw-night-card", ui.m)));
    let video = colors::video_card(app, ui, tr.at(), cx);
    blocks.extend(video.map(|video| reveal(video, "hw-videos", ui.m)));
    let filter = colors::filter_card(app, ui, tr.at(), window, cx);
    blocks.extend(filter.map(|filter| reveal(filter, "hw-filter", ui.m)));
    blocks.push(help(ui, tr, s, cx).into_any_element());
    page("hardware", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}

/// How tall the drawing of the screens is.
const MAP_HEIGHT: f32 = 290.;
/// The room for the names of the settings: their controls start in line.
const NAMES: f32 = 250.;

/// "1 · LG ULTRAGEAR": the number a monitor has in the drawing, and its name.
fn named(monitor: &Monitor, number: Option<usize>) -> String {
    match number {
        Some(number) => format!("{} · {}", number + 1, monitor.name),
        None => monitor.name.clone(),
    }
}

/// The monitors as they stand on the desk, to drag and to turn; a click picks
/// the one the page is about.
fn map(app: &AflaApp, ui: &Ui, tr: &'static Tr, cx: &mut Context<AflaApp>) -> Div {
    let p = ui.p;
    let at = tr.at();
    let state = &app.hardware;
    let line = |said: String, color: Hsla| {
        div()
            .max_w_full()
            .truncate()
            .font_family(MONO)
            .text_xs()
            .text_color(color)
            .child(said)
    };
    let text_size = f32::from(crate::settings_store::settings(cx).text_scale) / 100.;
    let inside = |index: usize, screen: &Placed, wide: f32| {
        let Some(spot) = state.spots.get(index) else {
            return Vec::new();
        };
        let here = Some(&spot.device) == state.chosen.as_ref();
        let dim = if here { p.muted } else { p.dim };
        // The chosen one is lit from its corner, like a screen turned on.
        let light = here.then(|| {
            div()
                .absolute()
                .size_full()
                .bg(linear_gradient(
                    160.,
                    linear_color_stop(p.accent.opacity(0.24), 0.),
                    linear_color_stop(p.accent.opacity(0.), 0.75),
                ))
                .into_any_element()
        });
        let hz = (state.monitors.iter())
            .find(|monitor| monitor.device == spot.device)
            .map(|monitor| format!("{} Hz", monitor.current_hz));
        let name = div()
            .max_w_full()
            .truncate()
            .text_sm()
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(if here { p.text } else { p.muted })
            .child(spot.name.clone());
        let measure = size_label((screen.width as u32, screen.height as u32));
        let mut lines = vec![name, line(measure, dim)];
        let inches = state.inches(spot).map(|inches| inches_label(inches, at));
        let last: Vec<String> = hz.into_iter().chain(inches).collect();
        if !last.is_empty() {
            lines.push(line(last.join(" · "), dim));
        }
        // Whole lines or none: a small box has room for the number alone.
        let wide = wide / text_size;
        let tall = wide * screen.height as f32 / screen.width.max(1) as f32;
        let room = match tall {
            _ if wide < 84. => 0,
            ..68. => 0,
            ..90. => 1,
            ..112. => 2,
            _ => 3,
        };
        let said = v_flex()
            .size_full()
            .relative()
            .items_center()
            .justify_center()
            .px_2()
            .child(
                div()
                    .font_family(MONO)
                    .text_size(size_px(34.))
                    .line_height(size_px(40.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(if here { p.text } else { p.muted })
                    .child(format!("{}", index + 1)),
            )
            .children(lines.into_iter().take(room))
            .into_any_element();
        light.into_iter().chain([said]).collect()
    };
    let drawing = screens::board(app, Spotted::Display, MAP_HEIGHT, inside, ui, at, cx);
    // Those that show the same as another have no place of their own.
    let hidden = state.monitors.len() != state.spots.len();
    let picker = hidden.then(|| {
        let this = cx.entity().downgrade();
        let names = (state.monitors.iter().enumerate())
            .map(|(index, monitor)| (index, monitor.name.clone().into()));
        let chosen = (state.monitors.iter())
            .position(|monitor| Some(&monitor.device) == state.chosen.as_ref());
        h_flex().flex_wrap().child(segmented(
            "hw-monitors",
            names.collect(),
            chosen.unwrap_or_default(),
            ui,
            cx,
            move |index: usize, cx| {
                let _ = this.update(cx, |app, cx| {
                    let monitor = app.hardware.monitors.get(index);
                    app.hardware.chosen = monitor.map(|monitor| monitor.device.clone());
                    cx.notify();
                });
            },
        ))
    });
    let said = if state.spots.len() > 1 {
        text::PICK[at]
    } else {
        text::PICK_ONE[at]
    };
    v_flex()
        .gap_3()
        .child(drawing)
        .child(div().text_xs().text_color(p.dim).child(said))
        .children(picker)
        .children(screens::apply_bar(app, ui, at, cx))
}

/// `15,5"`: a diagonal, from tenths of an inch.
fn inches_label(tenths: u16, at: usize) -> String {
    let whole = tenths / 10;
    match tenths % 10 {
        0 => format!("{whole}\""),
        part if at == 0 => format!("{whole},{part}\""),
        part => format!("{whole}.{part}\""),
    }
}

/// A setting: its name and what it is on the left, its control on the right,
/// under it in a narrow window.
fn setting(name: &'static str, note: &'static str, control: Div, p: &Palette) -> Div {
    h_flex()
        .flex_wrap()
        .gap_4()
        .items_start()
        .pt_4()
        .border_t_1()
        .border_color(p.border)
        .child(
            v_flex()
                .w(size_px(NAMES))
                .gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(name))
                .when(!note.is_empty(), |words| {
                    words.child(div().text_xs().text_color(p.muted).child(note))
                }),
        )
        .child(control.flex_1().min_w(size_px(300.)))
}

/// The drawing of the screens and, under it, the chosen one's settings.
fn screens_card(
    app: &AflaApp,
    monitor: &Monitor,
    number: Option<usize>,
    custom: Div,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let state = &app.hardware;
    let badge_or_number = match number {
        Some(number) => h_flex()
            .size(size_px(44.))
            .flex_shrink_0()
            .items_center()
            .justify_center()
            .rounded(px(R_TILE))
            .bg(p.accent_wash(0.14))
            .font_family(MONO)
            .text_size(size_px(20.))
            .font_weight(FontWeight::BOLD)
            .text_color(p.accent_text)
            .child(format!("{}", number + 1))
            .into_any_element(),
        None => icon_badge(IconName::Monitor, p.accent, 44., &p).into_any_element(),
    };
    let name = h_flex()
        .gap_4()
        .items_center()
        .child(badge_or_number)
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .child(section_title(monitor.name.clone()))
                .child(body_text(monitor.adapter.clone(), &p)),
        )
        .when(monitor.primary, |name| {
            name.child(badge(tr.hw_primary, Tone::Neutral, &p))
        });
    let motherboard = display::maybe_on_motherboard(monitor, &state.adapters).then(|| {
        let other = (state.adapters.iter()).find(|adapter| **adapter != monitor.adapter);
        attention(
            tr.hw_cable_warning
                .replace("{name}", &monitor.name)
                .replace("{adapter}", &monitor.adapter)
                .replace("{other}", other.map_or("", String::as_str)),
            &p,
        )
    });
    let waiting = state.pending.is_some() || app.look.arranging.on_trial();
    let [resolution, rate] = mode_rows(monitor, waiting, ui, tr, cx);
    let about = v_flex()
        .gap_4()
        .child(name)
        .children(motherboard)
        .child(resolution)
        .child(custom)
        .child(rate)
        .children(number.and_then(|number| turn_row(app, number, ui, tr.at(), cx)))
        .children(number.and_then(|number| size_row(app, number, ui, tr.at(), cx)));
    // Another screen's settings come in as a page does.
    let id = ElementId::Name(format!("hw-about-{}", monitor.device).into());
    card(&p)
        .gap_4()
        .child(map(app, ui, tr, cx))
        .children(screens::pending(app, ui, tr.at(), cx))
        .child(reveal(about, id, ui.m))
        .when(state.busy, |card| card.child(body_text(tr.hw_setting, &p)))
        .children(notice_banner(notice(cx), &p))
}

/// How many resolutions the picker offers at most (the largest ones).
const RESOLUTION_CHOICES: usize = 5;

/// The chosen monitor's resolution and rate: the ones to pick from and
/// whether it uses the highest. While a change waits for "Keep", that is the
/// one main action; otherwise the largest resolution comes first.
fn mode_rows(
    monitor: &Monitor,
    waiting: bool,
    ui: &Ui,
    tr: &'static Tr,
    cx: &mut Context<AflaApp>,
) -> [Div; 2] {
    let p = ui.p;
    let at = tr.at();
    let explain = settings_store::settings(cx).explain;
    let this = cx.entity().downgrade();
    // The choices, then "at its highest" or the way there.
    let control = |picker: Div, highest: bool, said: String, action: Option<AnyElement>| {
        v_flex()
            .gap_2()
            .child(h_flex().flex_wrap().child(picker))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap_3()
                    .items_center()
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .text_sm()
                            .when(highest, |said| {
                                said.child(
                                    Icon::new(IconName::CircleCheck)
                                        .size(size_px(15.))
                                        .text_color(p.green_text),
                                )
                            })
                            .text_color(if highest { p.muted } else { p.text })
                            .child(said),
                    )
                    .children(action),
            )
    };

    let current = (monitor.width, monitor.height);
    let biggest = monitor.max_resolution();
    let sharpest = monitor.at_max_resolution();
    let options = monitor
        .resolution_choices(RESOLUTION_CHOICES)
        .into_iter()
        .map(|size| (size, size_label(size).into()))
        .collect();
    let target = monitor.clone();
    let picker = segmented("hw-resolution", options, current, ui, cx, {
        let this = this.clone();
        move |(width, height): (u32, u32), cx| {
            let monitor = target.clone();
            let _ = this.update(cx, |app, cx| {
                app.change_monitor(&monitor, Target::Resolution(width, height), cx)
            });
        }
    });
    let said = if sharpest {
        tr.hw_res_at_max.replace("{value}", &size_label(current))
    } else {
        tr.hw_res_below_max
            .replace("{current}", &size_label(current))
            .replace("{max}", &size_label(biggest))
    };
    let target = monitor.clone();
    let action = (!sharpest && !waiting).then(|| {
        small_button(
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
    let resolution = setting(
        tr.hw_resolution,
        explain.pick(text::SIZE_NOTE[at]),
        control(picker, sharpest, said, action),
        &p,
    );

    let options = monitor
        .rates
        .iter()
        .map(|hz| (*hz, format!("{hz} Hz").into()))
        .collect();
    let target = monitor.clone();
    let picker = segmented(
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
    let said = if monitor.at_max() {
        tr.hw_at_max
            .replace("{hz}", &monitor.current_hz.to_string())
    } else {
        tr.hw_below_max
            .replace("{current}", &monitor.current_hz.to_string())
            .replace("{max}", &max.to_string())
    };
    let target = monitor.clone();
    let action = (!monitor.at_max() && !waiting).then(|| {
        small_button(
            "hw-use-max",
            tr.hw_use_max.replace("{hz}", &max.to_string()),
            Some(IconName::Gauge),
            // One main action: the resolution first, it changes the rates.
            if sharpest {
                ButtonKind::Primary
            } else {
                ButtonKind::Secondary
            },
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.change_monitor(&target, Target::Rate(max), cx);
            }),
            ui,
            cx,
        )
    });
    let rate = setting(
        tr.hw_rate,
        explain.pick(text::RATE_NOTE[at]),
        control(picker, monitor.at_max(), said, action),
        &p,
    );
    [resolution, rate]
}

/// How the chosen monitor is turned in the drawing, as its arrow does. Nothing
/// while a change waits for its answer.
fn turn_row(
    app: &AflaApp,
    number: usize,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    if app.look.arranging.on_trial() || app.hardware.on_trial() {
        return None;
    }
    let this = cx.entity().downgrade();
    let picker = segmented(
        "hw-turn",
        screens::turns(at),
        screens::turn_of(app, number)?,
        ui,
        cx,
        move |turn, cx| {
            let _ = this.update(cx, |app, cx| screens::turn(app, number, turn, cx));
        },
    );
    Some(setting(
        crate::i18n::personalize::SCREEN_TURN[at],
        text::TURN_NOTE[at],
        h_flex().flex_wrap().child(picker),
        &ui.p,
    ))
}

/// How big the chosen screen is, for the drawing alone: to correct when the
/// monitor says it wrong. Of no use with one screen.
fn size_row(
    app: &AflaApp,
    number: usize,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Option<Div> {
    let p = ui.p;
    let state = &app.hardware;
    let spot = (state.spots.get(number)).filter(|_| state.spots.len() > 1)?;
    let now = state.inches(spot);
    let mut set = |key, icon, name, to: Option<u16>| {
        let id = spot.now.id.clone();
        icon_button(
            key,
            icon,
            name,
            30.,
            p.surface,
            Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.look.arranging.glide();
                let sizes = &mut this.hardware.sizes;
                match to {
                    Some(to) => sizes.insert(id.clone(), to),
                    None => sizes.remove(&id),
                };
                settings_store::save_screen_sizes(sizes);
                cx.notify();
            }))),
            ui,
            cx,
        )
    };
    // By half an inch, from one that is common when there is none.
    let from = now.unwrap_or(235);
    let less = (from.div_ceil(5) * 5 - 5).max(*INCHES.start());
    let more = (from / 5 * 5 + 5).min(*INCHES.end());
    let control = h_flex()
        .gap_2()
        .items_center()
        .child(set(
            "hw-size-less",
            IconName::Minus,
            text::INCHES_LESS[at],
            Some(less),
        ))
        .child(
            h_flex()
                .min_w(size_px(64.))
                .justify_center()
                .font_family(MONO)
                .child(now.map_or("?".to_string(), |now| inches_label(now, at))),
        )
        .child(set(
            "hw-size-more",
            IconName::Plus,
            text::INCHES_MORE[at],
            Some(more),
        ))
        .children(state.sizes.contains_key(&spot.now.id).then(|| {
            set(
                "hw-size-read",
                IconName::RotateCcw,
                text::INCHES_READ[at],
                None,
            )
        }));
    Some(setting(
        text::INCHES[at],
        text::INCHES_NOTE[at],
        control,
        &p,
    ))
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

/// What to check when the highest resolution or rate is missing, and where
/// the cable goes.
fn help(
    ui: &Ui,
    tr: &'static Tr,
    s: afla_core::settings::Settings,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let hint = |icon: IconName, title: &'static str, text: &'static str| {
        h_flex()
            .gap_3()
            .items_start()
            .child(
                Icon::new(icon)
                    .size(size_px(18.))
                    .mt(size_px(2.))
                    .flex_shrink_0()
                    .text_color(p.accent),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .children(text.lines().map(|line| body_text(line, &p))),
            )
    };
    card(&p)
        .child(headline(IconName::LifeBuoy, text::HELP[tr.at()], "", &p))
        .child(
            fitting_grid("hw-help", 2, 340. * s.text_factor(), cx)
                .gap_6()
                .child(hint(
                    IconName::MonitorCog,
                    tr.hw_missing_title,
                    tr.hw_missing_text,
                ))
                .child(hint(IconName::Cable, tr.hw_cable_title, tr.hw_cable_text)),
        )
}
