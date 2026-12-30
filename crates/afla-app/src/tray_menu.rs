//! The menu of the icon by the clock: a small window of its own, with three
//! rows (open the app, Settings, exit) in a floating panel, opened beside the
//! click on that click's monitor. The mouse's battery opens the same window
//! with the mouse in it (`mouse_card`).
//!
//! It closes when it stops being the active window (a click elsewhere), on Esc,
//! and after a row's action. A menu that never
//! became active (Windows refused it the foreground) closes by itself once a
//! second has passed and the mouse is not over it, since a click elsewhere
//! could not reach it.
//!
//! The window is exactly as big as the panel, so what takes a picture of a
//! window finds the panel and nothing around it: the corners, the border and
//! the shadow are the ones Windows gives to its own menus.
//!
//! The panel has no glow around it, and its rows none either: the row under
//! the mouse lights its name and icon red (the author's choice, 19/12/2026).
//!
//! It logs on standard error how long it took to show from the click
//! (`tray-menu visible <ms> ms <cold|warm|spare>`), read by `tools\measure.ps1`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use afla_core::tray::{Monitor, now_us, popup_bounds};
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::*;

use crate::i18n::input as text;
use crate::motion::Motion;
use crate::mouse_card::{self, Facts};
use crate::party::paint::Brush;
use crate::party::small::{self, Small};
use crate::theme::{Palette, REM_PX, TEXT_PX};
use crate::widgets::{Hover, HoverHost, Ui, size_px, text_px};

/// Width of the panel at 100% text size, as in the design catalog.
const PANEL_WIDTH: f32 = 260.;
/// Height of a row at 100% text size (`row`).
const ROW_HEIGHT: f32 = 36.;
/// The panel's padding and the gap between its rows at 100% text size
/// (`widgets::floating_panel`: `p_1`, `gap_0p5`).
const PANEL_PADDING: f32 = 4.;
const ROW_GAP: f32 = 2.;
/// How many rows the menu has: `render` builds exactly this many, and the
/// window is sized for them.
const MENU_ROWS: usize = 3;
/// How long, after its first frame, a menu may stay without having been the
/// active window before it closes by itself; with the mouse over it, it waits
/// as long again, until the mouse has gone.
const ACTIVATION_WAIT: Duration = Duration::from_secs(1);
/// The menu shows after at most this long even if its first frame gave no sign.
const COVERED_MAX: Duration = Duration::from_millis(250);

/// What the rows do. A click closes the menu and runs its row's action before
/// the menu's window is gone, so a process that started only for the menu can
/// open the main window without first running out of windows (and quitting).
pub struct MenuActions {
    pub open: Rc<dyn Fn(&mut App)>,
    pub settings: Rc<dyn Fn(&mut App)>,
    pub exit: Rc<dyn Fn(&mut App)>,
}

/// The menu on screen, if any: a new one closes it.
#[derive(Default)]
struct OpenMenu(Option<AnyWindowHandle>);
impl Global for OpenMenu {}

/// Set in the spare process (`--spare`): its menu is timed as "spare".
pub struct SpareProcess;
impl Global for SpareProcess {}

/// What the panel holds.
enum Content {
    Menu(MenuActions),
    Mouse(Facts, Rc<dyn Fn(&mut App)>),
}

impl Content {
    /// The panel's size at 100% text size.
    fn size(&self) -> (f32, f32) {
        match self {
            Content::Menu(_) => (PANEL_WIDTH, rows_height(MENU_ROWS)),
            Content::Mouse(facts, _) => {
                let facts = facts.height() + ROW_GAP + ROW_HEIGHT + 2. * PANEL_PADDING;
                (mouse_card::WIDTH, facts)
            }
        }
    }
}

pub struct TrayMenu {
    content: Rc<Content>,
    /// When the click happened, in microseconds since the Unix epoch.
    at_us: u64,
    /// For the timing line: "cold" when this process started for the menu,
    /// so GPUI started with it; "spare" when it waited for it with GPUI
    /// started; "warm" in a process that has windows.
    kind: &'static str,
    drawn: bool,
    /// The menu has been the active window: losing that closes it.
    activated: bool,
    /// Holds the keyboard, for Esc.
    focus: FocusHandle,
    hover: Hover,
    /// The New Year theme, when it is on.
    small: Option<Rc<RefCell<Small>>>,
    /// The row under the mouse.
    on: Option<&'static str>,
    scroll: ScrollHandle,
    _activation: Subscription,
}

impl HoverHost for TrayMenu {
    fn hover_mut(&mut self) -> &mut Hover {
        &mut self.hover
    }
}

/// Opens the menu for a click at `anchor` (physical pixels): beside it, inside
/// the work area of its monitor, at that monitor's scale. A menu already open
/// closes. `at_us` is when the click happened (now when not given).
pub fn open(cx: &mut App, anchor: (i32, i32), at_us: Option<u64>, actions: MenuActions) {
    let at_us = at_us.unwrap_or_else(now_us);
    open_with(cx, anchor, at_us, Content::Menu(actions));
}

/// The same window with the mouse in it. `page` opens its page, at once when
/// nothing is known about the mouse.
pub fn open_mouse(cx: &mut App, anchor: (i32, i32), at_us: u64, page: Rc<dyn Fn(&mut App)>) {
    match Facts::saved() {
        Some(facts) => open_with(cx, anchor, at_us, Content::Mouse(facts, page)),
        None => page(cx),
    }
}

fn open_with(cx: &mut App, anchor: (i32, i32), at_us: u64, content: Content) {
    let old = cx.try_global::<OpenMenu>().and_then(|menu| menu.0);
    // Cold: no window but an old menu, so this process started for the menu.
    let cold = cx.windows().iter().all(|window| Some(*window) == old);
    let kind = match (cold, cx.has_global::<SpareProcess>()) {
        (false, _) => "warm",
        (true, true) => "spare",
        (true, false) => "cold",
    };
    let settings = crate::settings_store::settings(cx);
    let (width, mut height) = content.size();
    if settings.party {
        height += small::SKY;
    }
    let panel = panel_size((width, height), settings.text_factor());
    let placed = afla_system::tray::monitor_at(anchor.0, anchor.1).and_then(|monitor| {
        // GPUI names each display by its HMONITOR, as monitor_at names the
        // monitor (gpui-pre-windows display.rs: display_id_for_monitor).
        let id = DisplayId::new(monitor.id as u64);
        let display = cx
            .displays()
            .into_iter()
            .find(|display| display.id() == id)?;
        let bounds = menu_bounds(
            anchor,
            &monitor,
            f32::from(display.bounds().size.width),
            panel,
        );
        Some((id, bounds))
    });
    let placed = placed.or_else(|| {
        // Only if the click's monitor is unknown to Windows or to GPUI: the
        // corner of a screen's work area, where the clock usually is.
        eprintln!("tray-menu: no monitor for {anchor:?}, opening in a corner");
        let display = fallback_display(cx)?;
        Some((display.id(), corner_bounds(display.visible_bounds(), panel)))
    });
    let Some((display_id, bounds)) = placed else {
        eprintln!("tray-menu: no screen to open on");
        close_old(old, cx);
        return;
    };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        focus: true,
        // Shown at once, Windows drew its own square frame for a moment
        // before `like_a_menu` changed it (the user's report, 22/12/2026).
        show: false,
        kind: WindowKind::PopUp,
        is_movable: false,
        is_resizable: false,
        display_id: Some(display_id),
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let content = Rc::new(content);
    let opened = cx.open_window(options, |window, cx| {
        // Covered until its first frame is on it (`render`): neither the
        // frame Windows draws nor an empty window ever shows.
        if let Some(hwnd) = hwnd(window) {
            afla_system::tray::cover(hwnd, true);
        }
        // Puts the window in its place, shows it and gives it the keyboard.
        window.activate_window();
        cx.new(|cx: &mut Context<TrayMenu>| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            let activation = cx.observe_window_activation(window, |menu, window, _| {
                if in_front(window) {
                    menu.activated = true;
                } else if menu.activated {
                    window.remove_window();
                }
            });
            TrayMenu {
                content,
                at_us,
                kind,
                drawn: false,
                activated: false,
                focus,
                hover: Hover::default(),
                small: (settings.party)
                    .then(|| Rc::new(RefCell::new(Small::new(settings.party_flashes)))),
                on: None,
                scroll: ScrollHandle::new(),
                _activation: activation,
            }
        })
    });
    // The old menu goes only now: closed first, it could be the process's
    // last window, and the process would quit.
    close_old(old, cx);
    let handle: AnyWindowHandle = match opened {
        Ok(handle) => handle.into(),
        Err(error) => {
            eprintln!("tray-menu: could not open: {error}");
            return;
        }
    };
    log_phase("opened", at_us, now_us());
    cx.set_global(OpenMenu(Some(handle)));
    cx.spawn(async move |cx| {
        cx.background_executor().timer(COVERED_MAX).await;
        cx.update(|cx| handle.update(cx, |_, window, cx| show(window, cx)).ok());
    })
    .detach();
    // AFLA_DEV_MENU_AUTOCLOSE_MS=500 closes it by itself, so measured runs
    // follow each other without a click.
    if let Some(ms) =
        crate::app::dev_env("AFLA_DEV_MENU_AUTOCLOSE_MS").and_then(|text| text.parse().ok())
    {
        cx.spawn(async move |cx| {
            cx.background_executor()
                .timer(Duration::from_millis(ms))
                .await;
            cx.update(|cx| close(handle, cx));
        })
        .detach();
    }
}

/// The menu is the window in front of the user. GPUI's "active" alone is not
/// enough: a menu Windows kept from the front is still its thread's active
/// window, and would never close.
fn in_front(window: &Window) -> bool {
    window.is_window_active() && afla_system::tray::foreground_is_this_thread()
}

/// Uncovers the menu, now that it is in its place, in the frame of a menu.
fn show(window: &Window, cx: &App) {
    if let Some(hwnd) = hwnd(window) {
        let p = cx.global::<Palette>();
        let edge = if p.party { p.warm() } else { p.border_strong };
        afla_system::tray::like_a_menu(hwnd, rgb_of(edge));
    }
    uncover(window);
}

pub fn uncover(window: &Window) {
    if let Some(hwnd) = hwnd(window) {
        afla_system::tray::cover(hwnd, false);
    }
}

/// The window's Win32 handle (HWND) as a number; None off Windows.
pub fn hwnd(window: &Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// Closes a menu; one already closed is left alone.
fn close(handle: AnyWindowHandle, cx: &mut App) {
    handle
        .update(cx, |_, window, _| window.remove_window())
        .ok();
}

fn close_old(old: Option<AnyWindowHandle>, cx: &mut App) {
    if let Some(old) = old {
        close(old, cx);
    }
}

/// The screen for a menu whose monitor is unknown: the one AFLA_DEV_DISPLAY
/// names, else the main one.
fn fallback_display(cx: &App) -> Option<Rc<dyn PlatformDisplay>> {
    crate::dev_display(cx)
        .and_then(|id| cx.displays().into_iter().find(|display| display.id() == id))
        .or_else(|| cx.primary_display())
}

/// A color as Windows wants it: 0xBBGGRR.
fn rgb_of(color: Hsla) -> u32 {
    let color = Rgba::from(color);
    let byte = |part: f32| (part.clamp(0., 1.) * 255.).round() as u32;
    byte(color.r) | byte(color.g) << 8 | byte(color.b) << 16
}

/// The panel's height at 100% text size for `rows` rows:
/// the rows, the gaps between them and the padding above and below.
fn rows_height(rows: usize) -> f32 {
    rows as f32 * ROW_HEIGHT + rows.saturating_sub(1) as f32 * ROW_GAP + 2. * PANEL_PADDING
}

/// The panel's logical size at `text_factor` (the text size setting, 1 at
/// 100%): the rows, padding and gaps grow with the text.
fn panel_size((width, height): (f32, f32), text_factor: f32) -> (f32, f32) {
    (width * text_factor, height * text_factor)
}

/// A monitor's scale from its width in physical pixels and in GPUI's logical
/// pixels, rounded to a whole DPI as GPUI computes it (dpi / 96). An unusable
/// width gives 1.
fn display_scale(physical_width: i32, logical_width: f32) -> f32 {
    let dpi = (physical_width as f32 / logical_width * 96.).round();
    if dpi.is_finite() && dpi > 0. {
        dpi / 96.
    } else {
        1.
    }
}

/// The menu's window, in GPUI's logical pixels, for a click at `anchor` on
/// `monitor`, which GPUI shows `logical_width` wide: beside the click, inside
/// the work area.
fn menu_bounds(
    anchor: (i32, i32),
    monitor: &Monitor,
    logical_width: f32,
    panel: (f32, f32),
) -> Bounds<Pixels> {
    let scale = display_scale(monitor.rect.right - monitor.rect.left, logical_width);
    let (x, y) = popup_bounds(anchor, monitor, panel, scale);
    Bounds::new(point(px(x), px(y)), size(px(panel.0), px(panel.1)))
}

/// The menu's window in the bottom-right corner of `work` (a screen without
/// its taskbar, in logical pixels).
fn corner_bounds(work: Bounds<Pixels>, panel: (f32, f32)) -> Bounds<Pixels> {
    let right = f32::from(work.origin.x + work.size.width);
    let bottom = f32::from(work.origin.y + work.size.height);
    Bounds::new(
        point(px(right - panel.0), px(bottom - panel.1)),
        size(px(panel.0), px(panel.1)),
    )
}

/// A row's name or icon at `lit` (0 = resting, 1 = under the mouse): from its
/// resting color to red.
fn lit_color(rest: Hsla, red: Hsla, lit: f32) -> Hsla {
    rest.blend(red.opacity(lit.clamp(0., 1.)))
}

/// A menu that never became the active window closes by itself only when the
/// mouse is not over it.
fn closes_unused(activated: bool, hovered: bool) -> bool {
    !activated && !hovered
}

/// Milliseconds from `at_us` to `now_us`; negative if the clock went back.
fn elapsed_ms(at_us: u64, now_us: u64) -> f64 {
    (i128::from(now_us) - i128::from(at_us)) as f64 / 1000.
}

/// One timing line on standard error, `tray-menu phase <name> <ms> ms`, with
/// the time from the click (`at_us`) to `now_us`.
pub(crate) fn log_phase(phase: &str, at_us: u64, now_us: u64) {
    timing_line(&format!(
        "tray-menu phase {phase} {:.1} ms",
        elapsed_ms(at_us, now_us)
    ));
}

/// A timing line on standard error and, in development builds with
/// AFLA_DEV_MENU_LOG=<file>, at the end of that file: a menu the resident
/// starts has no standard error the measuring script can read.
fn timing_line(line: &str) {
    eprintln!("{line}");
    if let Some(path) = crate::app::dev_env("AFLA_DEV_MENU_LOG") {
        use std::io::Write as _;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path);
        if let Ok(mut file) = file {
            let _ = writeln!(file, "{line}");
        }
    }
}

/// One row, 36 px, icon and name: under the mouse both turn red, with no fill,
/// border or glow. A click closes the menu, then runs the row's action.
fn row(
    key: &'static str,
    icon: IconName,
    label: &'static str,
    action: &Rc<dyn Fn(&mut App)>,
    ui: &Ui,
    cx: &mut Context<TrayMenu>,
) -> AnyElement {
    let p = ui.p;
    let lit = ui.hover.level(key);
    let action = action.clone();
    h_flex()
        .id(key)
        .h(size_px(ROW_HEIGHT))
        .px_3()
        .gap_3()
        .items_center()
        .cursor_pointer()
        .text_sm()
        .text_color(lit_color(p.text, p.accent, lit))
        .on_hover(cx.listener(move |menu, hovered: &bool, window, cx| {
            if *hovered && menu.on.replace(key) != Some(key) {
                menu.sparkle(window, cx);
            }
            if menu.hover.set(key.into(), *hovered) {
                cx.notify();
            }
        }))
        // GPUI says "left" at every move while the button is down: the row
        // stays lit until the release (widgets::Hover).
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |menu, _, _, _| menu.hover.press(key.into())),
        )
        .on_mouse_up(MouseButton::Left, cx.listener(release))
        .on_mouse_up_out(MouseButton::Left, cx.listener(release))
        .on_click(move |_, window, cx| {
            // The window goes once this click is handled, after the action.
            window.remove_window();
            action(cx);
        })
        .child(
            Icon::new(icon)
                .size(size_px(16.))
                .text_color(lit_color(p.muted, p.accent, lit)),
        )
        .child(label)
        .into_any_element()
}

/// The mouse button came up: a row GPUI saw left during the press goes dark,
/// and lights again if the mouse is still on it.
fn release(menu: &mut TrayMenu, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<TrayMenu>) {
    if menu.hover.release() {
        cx.notify();
    }
}

impl TrayMenu {
    /// Sparks from the icon of the row the mouse came on.
    fn sparkle(&self, window: &Window, cx: &App) {
        if let Some(small) = &self.small
            && Motion::of(cx).full()
        {
            // The icon: the panel's padding, the row's, half of its 16 px.
            let x = f32::from(window.rem_size()) / REM_PX * (PANEL_PADDING + 12. + 8.);
            let y = f32::from(window.mouse_position().y);
            small.borrow_mut().lights([x, y]);
        }
    }

    /// The menu is drawn: it shows.
    fn shown(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        show(window, cx);
        timing_line(&format!(
            "tray-menu visible {:.1} ms {}",
            elapsed_ms(self.at_us, now_us()),
            self.kind
        ));
        // A menu Windows kept from the front never becomes active, so no
        // click elsewhere could close it: it goes by itself, but not from
        // under the mouse.
        cx.spawn_in(window, async move |menu, cx| {
            loop {
                cx.background_executor().timer(ACTIVATION_WAIT).await;
                let waiting = menu.update_in(cx, |menu, window, _| {
                    // Active once: losing that closes it.
                    menu.activated |= in_front(window);
                    if closes_unused(menu.activated, window.is_window_hovered()) {
                        eprintln!("tray-menu: never active, closed");
                        window.remove_window();
                        return false;
                    }
                    !menu.activated
                });
                if !matches!(waiting, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }
}

impl Render for TrayMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.drawn {
            self.drawn = true;
            log_phase("first-render", self.at_us, now_us());
            // The first frame drawn in the window's place: the next one finds
            // it on the window, and the menu is uncovered.
            cx.on_next_frame(window, |_, window, cx| {
                cx.on_next_frame(window, |menu, window, cx| menu.shown(window, cx));
            });
        }
        let settings = crate::settings_store::settings(cx);
        // What gpui-kit's root would set: the rem follows the text size.
        window.set_rem_size(px(REM_PX * settings.text_factor()));
        let p = *cx.global::<Palette>();
        let tr = crate::i18n::tr(cx);
        let m = Motion::of(cx);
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
        let content = self.content.clone();
        let rows = match &*content {
            Content::Menu(actions) => {
                // Exactly MENU_ROWS rows, the number the window is sized for.
                let rows: [_; MENU_ROWS] = [
                    (
                        "tray-open",
                        IconName::AppWindow,
                        tr.tray_open,
                        &actions.open,
                    ),
                    (
                        "tray-settings",
                        IconName::Settings,
                        tr.settings_tooltip,
                        &actions.settings,
                    ),
                    ("tray-exit", IconName::Power, tr.tray_exit, &actions.exit),
                ];
                rows.map(|(key, icon, label, action)| row(key, icon, label, action, &ui, cx))
                    .into()
            }
            Content::Mouse(facts, page) => {
                let at = crate::i18n::at(cx);
                let name = text::CARD_PAGE[at];
                let page = row("tray-mouse", IconName::Mouse, name, page, &ui, cx);
                let clock = self.small.as_ref().map(|small| small.borrow().clock());
                vec![facts.render(&p, settings.language, clock), page]
            }
        };
        let factor = settings.text_factor();
        let sky = self.small.clone().map(|small| {
            let high = small::SKY * factor;
            let size = [f32::from(window.viewport_size().width), high];
            if small.borrow_mut().step(m, size) {
                window.request_animation_frame();
            }
            let over = small.clone();
            let sky = div()
                .relative()
                .flex_none()
                .w_full()
                .h(px(high))
                .overflow_hidden()
                .child(
                    canvas(
                        |_, _, _| {},
                        move |_, _, window, _| {
                            small.borrow().paint_sky(&mut Brush { window, p }, size);
                        },
                    )
                    .size_full(),
                )
                .child(
                    div()
                        .absolute()
                        .top(relative(0.31))
                        .left_0()
                        .w_full()
                        .text_center()
                        .text_sm()
                        .font_weight(FontWeight::BOLD)
                        .child(small::words(crate::i18n::at(cx))),
                );
            let over = canvas(
                |_, _, _| {},
                move |_, _, window, _| over.borrow().paint_over(&mut Brush { window, p }),
            );
            (sky, over.absolute().size_full())
        });
        let (sky, over) = sky.unzip();
        // As `floating_panel`, inside the frame Windows draws.
        let rows = v_flex().flex_1().p_1().gap_0p5().children(rows);
        v_flex()
            .relative()
            .size_full()
            .bg(p.surface)
            .track_focus(&self.focus)
            .on_key_down(|event: &KeyDownEvent, window, _| {
                if event.keystroke.key == "escape" {
                    window.remove_window();
                }
            })
            .text_color(p.text)
            .font_family(settings.font.family())
            .text_size(text_px(TEXT_PX))
            .children(sky)
            .child(rows)
            .children(over)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        MENU_ROWS, PANEL_WIDTH, closes_unused, corner_bounds, display_scale, elapsed_ms, lit_color,
        menu_bounds, panel_size, rgb_of, rows_height,
    };
    use crate::theme::Palette;
    use afla_core::settings::ThemeChoice;
    use afla_core::tray::{Monitor, RectPx};
    use gpui_kit::{Bounds, point, px, rgb, size};

    #[test]
    fn windows_wants_the_blue_first() {
        assert_eq!(rgb_of(rgb(0xFF8001).into()), 0x0001_80FF);
    }

    #[test]
    fn a_row_turns_red_under_the_mouse() {
        let p = Palette::new(ThemeChoice::Dark);
        assert_eq!(lit_color(p.text, p.accent, 0.), p.text);
        assert_eq!(lit_color(p.muted, p.accent, 1.), p.accent);
        assert_eq!(lit_color(p.muted, p.accent, 3.), p.accent);
        let half = lit_color(p.text, p.accent, 0.5);
        assert!(half != p.text && half != p.accent);
    }

    #[test]
    fn an_unused_menu_waits_for_the_mouse_to_leave() {
        // Never active, the mouse elsewhere: it goes.
        assert!(closes_unused(false, false));
        // The mouse over it: it stays.
        assert!(!closes_unused(false, true));
        // Active: losing that closes it, not the timer.
        assert!(!closes_unused(true, false));
    }

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RectPx {
        RectPx {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn the_window_fits_the_panel_at_every_text_size() {
        assert_eq!(menu_size(1.), (260., 120.));
        assert_eq!(menu_size(2.), (520., 240.));
        assert_eq!(menu_size(0.5), (130., 60.));
    }

    fn menu_size(text_factor: f32) -> (f32, f32) {
        panel_size((PANEL_WIDTH, rows_height(MENU_ROWS)), text_factor)
    }

    #[test]
    fn the_window_is_as_tall_as_its_rows() {
        // Three rows of 36 px, two 2 px gaps, 4 px padding above and below.
        assert_eq!(MENU_ROWS, 3);
        assert_eq!(rows_height(3), 120.);
        // The window placed on a 100% monitor: the panel and nothing else.
        let monitor = Monitor {
            id: 1,
            rect: rect(0, 0, 1920, 1080),
            work: rect(0, 0, 1920, 1032),
        };
        let bounds = menu_bounds((1800, 1060), &monitor, 1920., menu_size(1.));
        assert_eq!(f32::from(bounds.size.height), rows_height(3));
        assert_eq!(f32::from(bounds.size.width), 260.);
    }

    #[test]
    fn the_scale_is_a_whole_dpi() {
        assert_eq!(display_scale(1920, 1920.), 1.);
        assert_eq!(display_scale(2400, 1920.), 1.25);
        assert_eq!(display_scale(2880, 1920.), 1.5);
        // 175%: GPUI's logical width is not a whole number.
        assert_eq!(display_scale(3840, 3840. / 1.75), 1.75);
        // An unusable width counts as 100%.
        assert_eq!(display_scale(1920, 0.), 1.);
        assert_eq!(display_scale(0, 1920.), 1.);
    }

    #[test]
    fn the_menu_opens_beside_the_click_flush_with_the_taskbar() {
        // 1920x1080 logical at 150%, taskbar at the bottom, a right click on
        // an icon near the clock.
        let monitor = Monitor {
            id: 7,
            rect: rect(0, 0, 2880, 1620),
            work: rect(0, 0, 2880, 1548),
        };
        let bounds = menu_bounds((2700, 1590), &monitor, 1920., menu_size(1.));
        let (x, y) = (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
        // The window (390x180 physical) is pushed left from the screen's edge
        // and sits on the taskbar.
        assert_eq!((x * 1.5, y * 1.5), (2490., 1368.));
        assert_eq!((y + 120.) * 1.5, 1548.);
        // GPUI keeps the bounds only when their centre is on the given screen.
        let centre = bounds.center();
        let centre = (
            (f32::from(centre.x) * 1.5) as i32,
            (f32::from(centre.y) * 1.5) as i32,
        );
        assert!(centre.0 >= 0 && centre.0 < 2880 && centre.1 >= 0 && centre.1 < 1548);
    }

    #[test]
    fn without_a_monitor_the_menu_sits_in_the_corner_of_the_work_area() {
        // A second screen left of the main one, with its taskbar at the bottom.
        let work = Bounds::new(point(px(-1920.), px(0.)), size(px(1920.), px(1032.)));
        let bounds = corner_bounds(work, (260., 120.));
        assert_eq!(f32::from(bounds.origin.x), -260.);
        assert_eq!(f32::from(bounds.origin.y), 1032. - 120.);
        assert_eq!(f32::from(bounds.size.width), 260.);
        assert_eq!(f32::from(bounds.size.height), 120.);
        // GPUI keeps the bounds only when their centre is on the given screen.
        assert!(work.contains(&bounds.center()));
    }

    #[test]
    fn times_count_from_the_click() {
        assert_eq!(elapsed_ms(1_000_000, 1_250_500), 250.5);
        assert_eq!(elapsed_ms(5_000, 5_000), 0.);
        // A clock that went back shows as a negative time, not as zero.
        assert_eq!(elapsed_ms(2_000, 1_000), -1.);
    }
}
