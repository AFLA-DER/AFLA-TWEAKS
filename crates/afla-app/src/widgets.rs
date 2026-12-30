//! The design system: sizes, the red hover glow and every reusable piece
//! (panels, headers, rows, buttons, badges, choices, gauges).
//!
//! The full rules live in `DESIGN.md`, in the private docs vault. In short:
//! - corners: panels 16 px, tiles 12 px, controls 10 px, options in a group 8 px;
//! - spacing uses GPUI steps (1 step = 1/4 rem = 4 px at 100%), so it follows the
//!   text size setting: pages `p_7` with `gap_5`, cards `p_5` with `gap_4`;
//! - text sizes use the text classes or `text_px`, control sizes `size_px`, never `px`;
//! - the chosen item is lifted (lighter fill + light top edge), never colored;
//! - everything clickable glows red under the mouse, fading in and out.

use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use afla_core::settings::AnimationLevel;
use gpui_kit::assets::IconName;
use gpui_kit::component::{Icon, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::motion::{Motion, ease_out};
use crate::party::live::{self, What};
use crate::theme::Palette;

pub const MONO: &str = "JetBrains Mono";

/// Corner radius of panels and cards.
pub const R_PANEL: f32 = 16.;
/// Corner radius of tiles and choice cards inside a panel.
pub const R_TILE: f32 = 12.;
/// Corner radius of buttons, inputs, menu items and notices.
pub const R_CONTROL: f32 = 10.;
/// Corner radius of the options inside a segmented control.
pub const R_INNER: f32 = 8.;
/// Widest a reading page (settings, backup, upcoming sections) gets.
pub const PAGE_MAX_WIDTH: f32 = 960.;

/// Whether tooltips may show where they are being built (see `SafeTooltip`).
#[derive(Default)]
pub struct TooltipGate {
    /// A modal or popup was open in the last frame.
    pub modal_open: bool,
    /// The modals and popups themselves are being built now.
    pub building_overlays: bool,
}
impl Global for TooltipGate {}

/// No tooltips under an open modal. GPUI drops a tooltip already shown when
/// the mouse is pressed, but not one waiting for its delay: after a click that
/// opens a modal it shows up over the modal and stays until the mouse moves.
/// Leaving the tooltip out while the modal is open removes it at once.
pub trait SafeTooltip: StatefulInteractiveElement + Sized {
    fn safe_tooltip(
        self,
        cx: &App,
        build: impl Fn(&mut Window, &mut App) -> AnyView + 'static,
    ) -> Self {
        let allowed = cx
            .try_global::<TooltipGate>()
            .is_none_or(|gate| !gate.modal_open || gate.building_overlays);
        if allowed { self.tooltip(build) } else { self }
    }
}
impl<T: StatefulInteractiveElement + Sized> SafeTooltip for T {}

/// A text size given in pixels at 100%, scaled with the text size setting.
pub fn text_px(size: f32) -> Rems {
    rems(size / crate::theme::REM_PX)
}

/// A size or distance given in pixels at 100% (control heights, icons, menu
/// widths) that grows and shrinks with the text size setting, so text always fits.
pub fn size_px(size: f32) -> Rems {
    rems(size / crate::theme::REM_PX)
}

/// Draws `content` as at 100% text size (1 rem = 16 px), whatever the size chosen.
///
/// For gpui-kit sliders: their knob is 1 rem wide but placed with fixed pixel
/// offsets made for 16 px, so at any other text size it sat off the track and
/// off its value (the knob "moved" when the size changed).
pub fn at_base_size(content: impl IntoElement) -> FixedRem {
    FixedRem(content.into_any_element(), crate::theme::REM_PX)
}

/// Draws `content` with 1 rem = `rem_px` (and text of that size), whatever the
/// text size chosen: what doesn't move while the text size slider is dragged.
pub fn with_rem(rem_px: f32, content: impl IntoElement) -> FixedRem {
    FixedRem(content.into_any_element(), rem_px)
}

pub struct FixedRem(AnyElement, f32);

impl FixedRem {
    fn text(&self) -> Option<TextStyleRefinement> {
        Some(TextStyleRefinement {
            font_size: Some(px(self.1).into()),
            ..Default::default()
        })
    }
}

impl Element for FixedRem {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let (rem, text) = (px(self.1), self.text());
        let layout = window.with_rem_size(Some(rem), |window| {
            window.with_text_style(text, |window| self.0.request_layout(window, cx))
        });
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let (rem, text) = (px(self.1), self.text());
        window.with_rem_size(Some(rem), |window| {
            window.with_text_style(text, |window| self.0.prepaint(window, cx))
        });
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _layout: &mut (),
        _prepaint: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let (rem, text) = (px(self.1), self.text());
        window.with_rem_size(Some(rem), |window| {
            window.with_text_style(text, |window| self.0.paint(window, cx))
        });
    }
}

/// An element id made of two names, e.g. ("page", "dashboard").
pub fn id2(prefix: &str, name: &str) -> ElementId {
    ElementId::Name(format!("{prefix}-{name}").into())
}

/// What every page needs to draw itself.
#[derive(Clone)]
pub struct Ui {
    pub p: Palette,
    pub m: Motion,
    pub hover: Hover,
    /// Scroll position of the current page.
    pub scroll: ScrollHandle,
}

// ---------------------------------------------------------------- Hover glow

/// How strongly an element glows follows the clock, not an animation wrapped
/// around it: GPUI keeps an element's click state under its place in the tree,
/// and a wrapper that changed with the hover (fade in, fade out) made a new place,
/// so a click whose mouse moved by a pixel between down and up was lost.
#[derive(Clone, Debug)]
struct Fade {
    key: SharedString,
    since: Instant,
    /// The glow when this fade started (0-1), so a fade never jumps.
    from: f32,
}

/// Which clickable element is under the mouse, and the one it just left (its
/// glow fades out). Only one fades at a time: a quick sweep over a list leaves
/// no trail of lit rows.
#[derive(Clone, Debug)]
pub struct Hover {
    current: Option<Fade>,
    leaving: Option<Fade>,
    /// The element the mouse went down on, and whether GPUI said "left" while
    /// the button was down (it does at every move, even of one pixel).
    pressed: Option<(SharedString, bool)>,
    fade_in: Duration,
    fade_out: Duration,
}

impl Default for Hover {
    fn default() -> Self {
        Self {
            current: None,
            leaving: None,
            pressed: None,
            fade_in: Duration::from_millis(GLOW_IN_MS as u64),
            fade_out: Duration::from_millis(GLOW_OUT_MS as u64),
        }
    }
}

/// Glow fade in and out at 1x, in Full animations (ms).
const GLOW_IN_MS: f32 = 200.;
const GLOW_OUT_MS: f32 = 160.;

/// How far a fade of `length` started at `since` has gone, 0-1.
fn fade_ratio(since: Instant, length: Duration) -> f32 {
    if length.is_zero() {
        return 1.;
    }
    (since.elapsed().as_secs_f32() / length.as_secs_f32()).min(1.)
}

impl Hover {
    /// `current` starts fully lit (screenshots of a hovered element).
    pub fn new(current: Option<SharedString>) -> Self {
        Self {
            current: current.map(|key| Fade {
                key,
                since: Instant::now(),
                from: 1.,
            }),
            ..Self::default()
        }
    }

    /// Follows the animation setting: call before drawing.
    pub fn set_motion(&mut self, m: Motion) {
        (self.fade_in, self.fade_out) = match m.level {
            AnimationLevel::Off => (Duration::ZERO, Duration::ZERO),
            AnimationLevel::Minimal => (m.ms(120.), m.ms(100.)),
            AnimationLevel::Full | AnimationLevel::Auto => (m.ms(GLOW_IN_MS), m.ms(GLOW_OUT_MS)),
        };
    }

    pub fn is(&self, key: &str) -> bool {
        self.current.as_ref().is_some_and(|lit| lit.key == key)
    }

    /// How strongly `key` glows now: 0 = resting, 1 = fully lit.
    pub fn level(&self, key: &str) -> f32 {
        if let Some(lit) = self.current.as_ref().filter(|lit| lit.key == key) {
            return lit.from
                + (1. - lit.from) * crate::motion::ease(fade_ratio(lit.since, self.fade_in));
        }
        match self.leaving.as_ref().filter(|left| left.key == key) {
            Some(left) => {
                left.from * (1. - crate::motion::ease(fade_ratio(left.since, self.fade_out)))
            }
            None => 0.,
        }
    }

    /// A glow is still fading, so the window must draw the next frame.
    pub fn animating(&self) -> bool {
        self.current
            .as_ref()
            .is_some_and(|lit| lit.from < 1. && fade_ratio(lit.since, self.fade_in) < 1.)
            || self
                .leaving
                .as_ref()
                .is_some_and(|left| left.from > 0. && fade_ratio(left.since, self.fade_out) < 1.)
    }

    /// Records a hover change. Returns true when something changed.
    pub fn set(&mut self, key: SharedString, hovered: bool) -> bool {
        if hovered {
            if self.is(&key) {
                return false;
            }
            if self
                .pressed
                .as_ref()
                .is_some_and(|(pressed, _)| *pressed != key)
            {
                self.pressed = None;
            }
            let from = self.level(&key);
            if let Some(old) = self.current.clone() {
                self.leave(old.key);
            }
            if self.leaving.as_ref().is_some_and(|left| left.key == key) {
                self.leaving = None;
            }
            self.current = Some(Fade {
                key,
                since: Instant::now(),
                from,
            });
            true
        } else if let Some((_, said_left)) =
            self.pressed.as_mut().filter(|(pressed, _)| *pressed == key)
        {
            // Pressed: GPUI says "left" at any move while the button is down. The
            // element stays lit; the release settles where the mouse really is.
            *said_left = true;
            false
        } else if self.is(&key) {
            self.leave(key);
            self.current = None;
            true
        } else {
            false
        }
    }

    /// Starts the fade out of `key` from its glow now (call before `current` changes).
    fn leave(&mut self, key: SharedString) {
        let from = self.level(&key);
        self.leaving = Some(Fade {
            key,
            since: Instant::now(),
            from,
        });
    }

    /// The mouse went down on `key`.
    pub fn press(&mut self, key: SharedString) {
        self.pressed = Some((key, false));
    }

    /// The mouse button went down on `key` and is still down (GPUI reports a
    /// "left" at every move while the button is down, so that can't tell).
    pub fn is_pressed(&self, key: &str) -> bool {
        self.pressed
            .as_ref()
            .is_some_and(|(pressed, _)| pressed.as_ref() == key)
    }

    /// The mouse button came up. If GPUI said "left" during the press, the glow
    /// starts fading; GPUI says "entered" again right after if the mouse is
    /// still there, and the glow goes on from where it was. Returns true when
    /// something changed.
    pub fn release(&mut self) -> bool {
        match self.pressed.take() {
            Some((key, true)) => self.set(key, false),
            _ => false,
        }
    }

    pub fn clear(&mut self) {
        self.current = None;
        self.leaving = None;
        self.pressed = None;
    }

    /// Ends the fading glow at once, keeping the element under the mouse:
    /// called when a menu or panel opens or closes, so its rows don't replay
    /// the fade of an earlier visit.
    pub fn forget_leaving(&mut self) {
        self.leaving = None;
    }
}

/// A view that owns a [`Hover`], so its elements can glow.
pub trait HoverHost: 'static + Sized {
    fn hover_mut(&mut self) -> &mut Hover;
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum GlowKind {
    /// Buttons, menu items, options: red tint, red border, soft outer glow.
    Control,
    /// Clickable panels: a faint tint, red border, wide outer glow.
    Card,
    /// The main button: its deeper red fill brightens, with a brand-red outer glow.
    Fill,
    /// A clickable panel that glows in its own color instead of red (a tweak's
    /// card glows in the color of its risk level).
    CardIn(Hsla),
}

/// How an element looks when the mouse is not over it.
#[derive(Clone)]
pub struct Rest {
    pub bg: Hsla,
    pub border: Hsla,
    pub shadow: Vec<BoxShadow>,
}

impl Rest {
    /// No fill of its own: the color of what is behind it. It must be opaque,
    /// or the glow drawn under the element would show through.
    pub fn on(background: Hsla) -> Self {
        Self {
            bg: background,
            border: background,
            shadow: Vec::new(),
        }
    }

    pub fn panel(p: &Palette) -> Self {
        Self {
            bg: p.surface,
            border: p.border,
            shadow: p.card_shadow(),
        }
    }

    /// The chosen item: lifted, with a light top edge.
    pub fn selected(p: &Palette) -> Self {
        Self {
            bg: p.selected,
            border: p.selected,
            shadow: p.selected_shadow(),
        }
    }
}

/// Accent mixed into a control's fill under the mouse. Kept low enough that
/// every text color stays at 4.5:1 on it (checked by the tests in `theme.rs`).
pub(crate) fn hover_tint(p: &Palette) -> f32 {
    p.wash * if p.is_dark { 0.14 } else { 0.06 }
}

/// Accent mixed into a clickable panel's fill under the mouse.
pub(crate) fn card_tint(p: &Palette) -> f32 {
    p.wash * if p.is_dark { 0.05 } else { 0.03 }
}

/// The fill of an element held down: a little deeper (checked at 4.5:1 for
/// its text by the tests in `theme.rs`).
pub(crate) fn pressed(bg: Hsla, p: &Palette) -> Hsla {
    bg.blend(gpui_kit::black().opacity(if p.is_dark { 0.18 } else { 0.06 }))
}

/// Mixes `amount` of `color` into `base`, also when `base` is transparent.
pub(crate) fn tint(base: Hsla, color: Hsla, amount: f32) -> Hsla {
    if base.a < 0.01 {
        color.opacity(amount)
    } else {
        base.blend(color.opacity(amount))
    }
}

pub(crate) fn glow_shadow(color: Hsla, blur: f32, inset: bool) -> BoxShadow {
    BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset,
    }
}

/// The look at glow strength `t` (0 = resting, 1 = fully lit).
fn glow_style(kind: GlowKind, rest: &Rest, p: &Palette, t: f32) -> (Hsla, Hsla, Vec<BoxShadow>) {
    let red = p.accent;
    let dark = p.is_dark;
    let mut shadow = rest.shadow.clone();
    // The outer glow follows Settings › Appearance › Glow; border and tint stay.
    let t_glow = t * p.glow_factor;
    let (bg, border) = match kind {
        GlowKind::Control => {
            let glow = if dark { 0.40 } else { 0.24 };
            shadow.push(glow_shadow(red.opacity(glow * t_glow), 16., false));
            (
                tint(rest.bg, red, hover_tint(p) * t),
                tint(rest.border, red, 0.6 * t),
            )
        }
        GlowKind::Card => {
            let glow = if dark { 0.30 } else { 0.16 };
            shadow.push(glow_shadow(red.opacity(glow * t_glow), 30., false));
            (
                tint(rest.bg, red, card_tint(p) * t),
                tint(rest.border, red, 0.5 * t),
            )
        }
        GlowKind::CardIn(color) => {
            let glow = if dark { 0.34 } else { 0.20 };
            shadow.push(glow_shadow(color.opacity(glow * t_glow), 30., false));
            (
                tint(rest.bg, color, card_tint(p) * t),
                tint(rest.border, color, 0.55 * t),
            )
        }
        GlowKind::Fill => {
            let glow = if dark { 0.40 } else { 0.24 };
            shadow.push(glow_shadow(red.opacity(glow * t_glow), 16., false));
            (tint(rest.bg, p.accent_hover, t), tint(rest.border, red, t))
        }
    };
    (bg, border, shadow)
}

/// Gives a clickable element its resting look and the red glow under the mouse.
/// The element sets its own border width; `glow` sets the colors and shadows.
pub fn glow<T: HoverHost>(
    element: Stateful<Div>,
    key: impl Into<SharedString>,
    kind: GlowKind,
    rest: Rest,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    let key: SharedString = key.into();
    let p = ui.p;
    let listen_key = key.clone();
    let press_key = key.clone();
    let element = element
        .on_hover(cx.listener(move |this: &mut T, hovered: &bool, _, cx| {
            if this.hover_mut().set(listen_key.clone(), *hovered) {
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this: &mut T, _, _, cx| {
                this.hover_mut().press(press_key.clone());
                cx.notify();
            }),
        )
        .on_mouse_up(MouseButton::Left, cx.listener(release_hover::<T>))
        .on_mouse_up_out(MouseButton::Left, cx.listener(release_hover::<T>));
    let (mut bg, border, mut shadow) = glow_style(kind, &rest, &p, ui.hover.level(&key));
    // Held down: a little deeper, as if pressed in (Apple's guidelines and
    // Emil's skill: a press always shows; 1/12/2026). GPUI can't scale an
    // element to 97% as the skill asks, and moving it would break the many
    // elements placed absolutely, so the press shows in its fill and a soft
    // shadow along its top inside edge, at once.
    if ui.hover.is_pressed(&key) {
        bg = pressed(bg, &p);
        shadow.push(BoxShadow {
            color: p.press_shadow,
            offset: point(px(0.), px(1.)),
            blur_radius: px(3.),
            spread_radius: px(0.),
            inset: true,
        });
    }
    element
        .bg(bg)
        .border_color(border)
        .shadow(shadow)
        .into_any_element()
}

fn release_hover<T: HoverHost>(
    this: &mut T,
    _: &MouseUpEvent,
    _: &mut Window,
    cx: &mut Context<T>,
) {
    // Always drawn again: the pressed look goes away.
    this.hover_mut().release();
    cx.notify();
}

// ---------------------------------------------------------------- Layout

/// A scrolling page: 28 px padding, 20 px between blocks. Each block is a direct
/// child of the scroll area, so `scroll.scroll_to_top_of_item(index)` can bring
/// any block into view (the search uses it). With a `max_width` the blocks stand
/// in the middle of the space beside the menu.
pub fn page(
    id: &'static str,
    max_width: Option<f32>,
    blocks: Vec<AnyElement>,
    scroll: &ScrollHandle,
) -> AnyElement {
    crate::party::column(max_width);
    let mut column = v_flex()
        .id(id)
        .size_full()
        .p_7()
        .gap_5()
        .overflow_y_scroll()
        .track_scroll(scroll);
    for block in blocks {
        let wrapper = v_flex().w_full().flex_shrink_0().child(block);
        column = column.child(match max_width {
            Some(width) => wrapper.max_w(size_px(width)).mx_auto(),
            None => wrapper,
        });
    }
    scroll_frame(id, column, scroll)
}

/// Draws the window again after the drawing going on, for what measures the
/// page while it is drawn: there `Window::refresh` does nothing.
pub fn redraw_after(window: &Window) {
    window.on_next_frame(|window, _| window.refresh());
}

/// The measured widths of the grids that count their columns (`fitting_grid`).
#[derive(Default)]
struct GridWidths(std::collections::HashMap<&'static str, f32>);
impl Global for GridWidths {}

fn columns_in(width: Option<f32>, max_columns: u16, min_column: f32) -> u16 {
    width.map_or(max_columns, |width| {
        ((width / min_column).floor() as u16).clamp(1, max_columns)
    })
}

/// A grid of up to `max_columns` columns, as many as fit with each at least
/// `min_column` px wide (already at the text size): fewer in a narrow window
/// or with big text, so a card never gets too thin to read. It measures its
/// width and redraws when the count changes.
pub fn fitting_grid(id: &'static str, max_columns: u16, min_column: f32, cx: &App) -> Div {
    let (columns, measure) = fitting_columns(id, max_columns, min_column, cx);
    div()
        .relative()
        .w_full()
        .grid()
        .grid_cols(columns)
        .child(measure)
}

/// The columns of a `fitting_grid`, for a page that lays them out by itself,
/// and what measures the relative element it is a child of.
pub fn fitting_columns(
    id: &'static str,
    max_columns: u16,
    min_column: f32,
    cx: &App,
) -> (u16, impl IntoElement + use<>) {
    let width = cx
        .try_global::<GridWidths>()
        .and_then(|widths| widths.0.get(id).copied());
    let measure = canvas(
        move |area, window, cx| {
            let width = f32::from(area.size.width);
            let before = cx.default_global::<GridWidths>().0.insert(id, width);
            if columns_in(before, max_columns, min_column)
                != columns_in(Some(width), max_columns, min_column)
            {
                redraw_after(window);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    (columns_in(width, max_columns, min_column), measure)
}

/// A head taller than this share of its page scrolls with the list instead
/// (big text in a small window), so the list never loses its room.
const HEAD_MAX_SHARE: f32 = 0.5;

/// What `page_with_head` measured, by page: its head's height and the page's.
#[derive(Default)]
struct HeadHeights(std::collections::HashMap<&'static str, (f32, f32)>);
impl Global for HeadHeights {}

fn head_fits(heights: Option<(f32, f32)>) -> bool {
    heights.is_none_or(|(head, page)| head <= page * HEAD_MAX_SHARE)
}

/// Notes the height of what it fills (`head`: the head, else the page) and
/// redraws when the head starts or stops fitting.
fn measure_head(id: &'static str, head: bool) -> impl IntoElement {
    canvas(
        move |area, window, cx| {
            let heights = cx.default_global::<HeadHeights>().0.entry(id).or_default();
            let before = head_fits(Some(*heights));
            let height = f32::from(area.size.height);
            if head {
                heights.0 = height;
            } else {
                heights.1 = height;
            }
            if head_fits(Some(*heights)) != before {
                redraw_after(window);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A page whose `head` blocks stay at the top while the `blocks` under them
/// scroll (Programs: the tabs, filters and choices stay at hand, the user's
/// request of 28/11/2026). A line under the head shows where the list starts.
/// A head taller than half the page (big text, small window) scrolls with the
/// list, as on any page.
pub fn page_with_head(
    id: &'static str,
    max_width: Option<f32>,
    head: Vec<AnyElement>,
    blocks: Vec<AnyElement>,
    scroll: &ScrollHandle,
    p: &Palette,
    cx: &App,
) -> AnyElement {
    let fit = |block: AnyElement| {
        let wrapper = v_flex().w_full().flex_shrink_0().child(block);
        match max_width {
            Some(width) => wrapper.max_w(size_px(width)).mx_auto(),
            None => wrapper,
        }
    };
    let fits = head_fits(
        cx.try_global::<HeadHeights>()
            .and_then(|heights| heights.0.get(id).copied()),
    );
    let head = v_flex()
        .relative()
        .w_full()
        .flex_shrink_0()
        .gap_4()
        .children(head.into_iter().map(fit))
        .child(measure_head(id, true));
    let column = v_flex()
        .id(id)
        .size_full()
        .p_7()
        .gap_5()
        .overflow_y_scroll()
        .track_scroll(scroll);
    let (fixed, column) = if fits {
        let fixed = div()
            .flex_shrink_0()
            .w_full()
            .px_7()
            .pt_7()
            .pb_4()
            .border_b_1()
            .border_color(p.border)
            .child(head);
        (Some(fixed), column)
    } else {
        (None, column.child(head))
    };
    let column = column.children(blocks.into_iter().map(fit));
    v_flex()
        .relative()
        .size_full()
        .children(fixed)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .child(scroll_frame(id, column, scroll)),
        )
        .child(measure_head(id, false))
        .into_any_element()
}

/// What `page_with_sticky` measured, by page.
#[derive(Clone, Copy, Debug, Default)]
struct Sticky {
    /// Top of the scrolling frame and its height.
    frame_top: f32,
    frame_height: f32,
    /// Top of the bar's place in the page, and the bar's height.
    slot_top: f32,
    bar_height: f32,
    /// The bar is pinned to the top (as drawn last).
    pinned: bool,
}

#[derive(Default)]
struct StickyPages(std::collections::HashMap<&'static str, Sticky>);
impl Global for StickyPages {}

/// A page whose `top` (title) scrolls away while its `bar` (search, filters,
/// layout) stays pinned at the top once it gets there: only the bar is fixed
/// (proposal 7, the user's choice of 28/11/2026). A bar taller than half the
/// page (big text, small window) scrolls with it, as on any page.
#[allow(clippy::too_many_arguments)]
pub fn page_with_sticky(
    id: &'static str,
    max_width: Option<f32>,
    top: AnyElement,
    bar: AnyElement,
    blocks: Vec<AnyElement>,
    scroll: &ScrollHandle,
    p: &Palette,
    cx: &App,
) -> AnyElement {
    let fit = |block: AnyElement| {
        let wrapper = v_flex().w_full().flex_shrink_0().child(block);
        match max_width {
            Some(width) => wrapper.max_w(size_px(width)).mx_auto(),
            None => wrapper,
        }
    };
    let state = cx
        .try_global::<StickyPages>()
        .and_then(|pages| pages.0.get(id).copied())
        .unwrap_or_default();
    let pinned = state.pinned;
    let (in_place, on_top) = if pinned {
        (None, Some(bar))
    } else {
        (Some(bar), None)
    };
    // Where the bar sits in the page: the bar, or a gap of its height while
    // it is pinned above. Its place is measured at every frame.
    let slot = div()
        .relative()
        .w_full()
        .flex_shrink_0()
        .when(pinned, |slot| slot.h(px(state.bar_height)))
        .children(in_place.map(fit))
        .child(
            canvas(
                move |area, window, cx| {
                    let pages = cx.default_global::<StickyPages>();
                    let sticky = pages.0.entry(id).or_default();
                    sticky.slot_top = f32::from(area.origin.y);
                    if !sticky.pinned {
                        sticky.bar_height = f32::from(area.size.height);
                    }
                    let should = sticky.slot_top < sticky.frame_top - 0.5
                        && sticky.bar_height <= sticky.frame_height * HEAD_MAX_SHARE;
                    if should != sticky.pinned {
                        sticky.pinned = should;
                        redraw_after(window);
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full(),
        );
    let column = v_flex()
        .id(id)
        .size_full()
        .p_7()
        .gap_5()
        .overflow_y_scroll()
        .track_scroll(scroll)
        .child(fit(top))
        .child(slot)
        .children(blocks.into_iter().map(fit));
    let frame_measure = canvas(
        move |area, _, cx| {
            let pages = cx.default_global::<StickyPages>();
            let sticky = pages.0.entry(id).or_default();
            sticky.frame_top = f32::from(area.origin.y);
            sticky.frame_height = f32::from(area.size.height);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    let mut page = div()
        .relative()
        .size_full()
        .child(frame_measure)
        .child(scroll_frame(id, column, scroll));
    if let Some(bar) = on_top {
        page = page.child(
            div()
                .absolute()
                .top_0()
                .left_0()
                // The scrollbar stays free on the right; the bar lines up
                // with the page under it.
                .right(size_px(14.))
                .pl_7()
                .pr(size_px(14.))
                .py_3()
                .bg(p.background)
                .border_b_1()
                .border_color(p.border)
                .shadow(vec![glow_shadow(p.bar_shadow, 18., false)])
                // A click on the bar never reaches the row scrolled under it;
                // the wheel still scrolls the page.
                .block_mouse_except_scroll()
                .child(fit(bar)),
        );
    }
    page.into_any_element()
}

/// The least a long list keeps of its page, in a short window or with large
/// text: a few rows.
pub const LIST_MIN_HEIGHT: f32 = 340.;

/// A page as tall as the window, whose last block is a long list that takes the
/// room left. When the list would get less than `LIST_MIN_HEIGHT`, which it
/// asks for itself, the page scrolls.
pub fn list_page(key: &'static str, page: Div, scroll: &ScrollHandle) -> AnyElement {
    let page = page
        .id(key)
        .size_full()
        .overflow_y_scroll()
        .track_scroll(scroll);
    scroll_frame(key, page, scroll)
}

/// Puts the scrollbar on a frame that doesn't scroll, so it stays along the
/// edge instead of moving with the content; the wheel glides it (`key`
/// names its glide, see smooth_scroll.rs). The scrollbar has an arrow at each
/// end, as in classic Windows ([`ScrollRail`]).
pub fn scroll_frame(
    key: &'static str,
    area: impl IntoElement,
    scroll: &ScrollHandle,
) -> AnyElement {
    crate::app::wheel_scrolls(div(), scroll)
        .relative()
        .size_full()
        .child(crate::smooth_scroll::layer(key, scroll))
        .child(area)
        .child(ScrollRail {
            key,
            handle: scroll.clone(),
        })
        .into_any_element()
}

/// Height of a gpui-kit table's rows and header, which grows with the text.
pub fn table_row(cx: &App) -> Pixels {
    px(32. * crate::settings_store::settings(cx).text_factor())
}

/// The scrollbar with arrows for a gpui-kit table, which must be drawn with
/// `.scrollbar_visible(false, true)`: placed over the table's right edge,
/// from under its header (one row) to the bottom.
pub fn table_rail<D: gpui_kit::component::table::TableDelegate>(
    key: &'static str,
    table: &Entity<gpui_kit::component::table::TableState<D>>,
    cx: &App,
) -> AnyElement {
    let state = table.read(cx);
    // With no rows the list isn't drawn: its sizes are stale or zero, and
    // the rail would ask for a new frame forever.
    if state.delegate().rows_count(cx) == 0 {
        return div().into_any_element();
    }
    // The rows scroll with the list's base handle.
    let rows = state.vertical_scroll_handle.0.borrow().base_handle.clone();
    div()
        .absolute()
        .top(table_row(cx))
        .right_0()
        // Leaves the table's horizontal scrollbar its right end.
        .bottom(gpui_kit::component::scroll::Scrollbar::width())
        .w(px(SCROLL_ARROW))
        .child(ScrollRail::new(key, &rows))
        .into_any_element()
}

/// A long list that draws only the rows in view, with the scrollbar with
/// arrows. It fills the height left in its column.
pub fn fast_list(
    key: &'static str,
    rows: UniformList,
    scroll: &UniformListScrollHandle,
) -> AnyElement {
    let base = scroll.0.borrow().base_handle.clone();
    crate::app::wheel_scrolls(div(), &base)
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .child(crate::smooth_scroll::layer(key, &base))
        .child(rows.track_scroll(scroll).size_full().pr(px(SCROLL_ARROW)))
        .child(ScrollRail::new(key, &base))
        .into_any_element()
}

/// Height of the arrow at each end of a scrollbar (px), as wide as the track.
pub const SCROLL_ARROW: f32 = 16.;
/// How far one click on a scrollbar arrow moves the content (px).
const SCROLL_STEP: f32 = 48.;

/// A vertical scrollbar with an arrow at the top and one at the bottom (the
/// author's request, 1/12/2026): a click scrolls a step, and an arrow fades
/// when its end is reached, so the limits show. Shown only when the content
/// is taller than the frame.
///
/// gpui-kit's scrollbar is drawn between the arrows: it takes the room left
/// as its track, and is told the content is two arrows shorter, so the thumb
/// still runs from the very top to the very bottom of the content.
#[derive(IntoElement)]
pub struct ScrollRail {
    key: &'static str,
    handle: ScrollHandle,
}

impl ScrollRail {
    /// The scrollbar of the area that `handle` scrolls; `key` must be unique.
    pub fn new(key: &'static str, handle: &ScrollHandle) -> Self {
        Self {
            key,
            handle: handle.clone(),
        }
    }
}

impl RenderOnce for ScrollRail {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = *cx.global::<Palette>();
        let handle = self.handle;
        // The sizes come from the last frame: a new area (a page just opened)
        // isn't measured yet, so one more frame draws its scrollbar at once
        // instead of at the next refresh.
        if handle.bounds().size.height <= px(0.) {
            window.request_animation_frame();
        }
        let max = handle.max_offset().y;
        // The area, laid out before this, may scroll less or more than drawn here.
        let measured = handle.clone();
        let measure = canvas(
            move |_, window, _| {
                if (measured.max_offset().y - max).abs() > px(0.5) {
                    redraw_after(window);
                }
            },
            |_, _, _, _| {},
        )
        .absolute();
        let rail = div()
            .absolute()
            .top_0()
            .right_0()
            .bottom_0()
            .w(px(SCROLL_ARROW))
            .child(measure);
        if max <= px(0.) {
            return rail;
        }
        let offset = handle.offset().y;
        let bounds = handle.bounds();
        let content = max + bounds.size.height;
        let tr = crate::i18n::tr(cx);
        let arrow = |up: bool| {
            // Offsets go negative as the content moves up.
            let at_end = if up {
                offset >= px(-0.5)
            } else {
                offset <= -max + px(0.5)
            };
            let handle = handle.clone();
            // Icon only, so a tooltip says what it does (DESIGN-SYSTEM.md).
            let tip = if up { tr.scroll_up } else { tr.scroll_down };
            div()
                .id((self.key, if up { 0usize } else { 1 }))
                .role(Role::Button)
                .aria_label(tip)
                .safe_tooltip(cx, move |window, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(tip).build(window, cx)
                })
                .absolute()
                .right_0()
                .when(up, |arrow| arrow.top_0())
                .when(!up, |arrow| arrow.bottom_0())
                .size(px(SCROLL_ARROW))
                .flex()
                .items_center()
                .justify_center()
                .when(!at_end, |arrow| {
                    arrow
                        .cursor_pointer()
                        .hover(move |style| style.text_color(p.accent))
                })
                .text_color(if at_end { p.dim.opacity(0.35) } else { p.muted })
                .on_click(move |_, window, _| {
                    let now = handle.offset();
                    let max = handle.max_offset().y;
                    let step = px(if up { SCROLL_STEP } else { -SCROLL_STEP });
                    handle.set_offset(point(now.x, (now.y + step).clamp(-max, px(0.))));
                    window.refresh();
                })
                .child(
                    Icon::new(if up {
                        IconName::ChevronUp
                    } else {
                        IconName::ChevronDown
                    })
                    .size(px(12.)),
                )
        };
        rail.child(arrow(true))
            .child(
                div()
                    .absolute()
                    .top(px(SCROLL_ARROW))
                    .bottom(px(SCROLL_ARROW))
                    .right_0()
                    .w(px(SCROLL_ARROW))
                    .child(
                        gpui_kit::component::scroll::Scrollbar::vertical(&handle)
                            .viewport_from_layout()
                            .scroll_size(size(bounds.size.width, content - px(2. * SCROLL_ARROW))),
                    ),
            )
            .child(arrow(false))
    }
}

/// Fading red glow around a panel, to show where a search result landed.
pub fn flash_card(card: Div, key: &str, active: bool, p: &Palette, m: Motion) -> AnyElement {
    if !active {
        return card.into_any_element();
    }
    let p = *p;
    if m.off() {
        return card.border_color(p.accent).into_any_element();
    }
    card.with_animation(
        id2("flash", key),
        Animation::new(m.ms(2600.)),
        move |card, t| {
            // Holds for a moment, then fades.
            let a = 1.0 - ease_out(((t - 0.35) / 0.65).clamp(0.0, 1.0));
            let mut shadow = p.card_shadow();
            shadow.push(glow_shadow(
                p.accent.opacity(0.45 * a * p.glow_factor),
                30.,
                false,
            ));
            card.border_color(tint(p.border, p.accent, 0.9 * a))
                .shadow(shadow)
        },
    )
    .into_any_element()
}

/// Page title and one line under it.
pub fn page_header(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    v_flex()
        .gap_1()
        .child(
            div()
                .text_size(text_px(28.))
                .line_height(text_px(34.))
                .font_weight(FontWeight::BOLD)
                .child(title.into()),
        )
        .when(p.party, |head| head.child(crate::party::dress::streamer()))
        .child(div().text_sm().text_color(p.muted).child(subtitle.into()))
}

/// [`page_header`] with the page's own commands beside it, on the line of the
/// words under the title; below them when there is no room.
pub fn page_header_with(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    side: impl IntoElement,
    p: &Palette,
) -> Div {
    h_flex()
        .w_full()
        .flex_wrap()
        .gap_4()
        .items_end()
        .child(
            page_header(title, subtitle, p)
                .flex_1()
                .min_w(size_px(280.)),
        )
        .child(side)
}

/// A panel: thin border, light top edge, soft shadow.
pub fn card(p: &Palette) -> Div {
    v_flex()
        .p(size_px(if p.compact { 14. } else { 20. }))
        .gap(size_px(if p.compact { 10. } else { 16. }))
        .rounded(px(R_PANEL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border)
        .shadow(p.card_shadow())
        .children(crate::party::dress::on_card(p))
}

/// The title of a panel.
pub fn section_title(text: impl Into<SharedString>) -> Div {
    div()
        .text_lg()
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// The head of a panel: its icon, its title and what it is for. What it can do
/// goes beside, as one more child.
pub fn headline(
    icon: IconName,
    title: impl Into<SharedString>,
    words: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    headline_in(icon, p.accent, title, words, p)
}

/// The same with its icon in another color, as green for what is fine.
pub fn headline_in(
    icon: IconName,
    color: Hsla,
    title: impl Into<SharedString>,
    words: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    let words: SharedString = words.into();
    h_flex().flex_wrap().gap_4().items_center().child(
        h_flex()
            .flex_1()
            .min_w(size_px(260.))
            .gap_4()
            .items_center()
            .child(icon_badge(icon, color, 40., p))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(section_title(title))
                    .when(!words.is_empty(), |text| text.child(body_text(words, p))),
            ),
    )
}

/// Something to know before going on, inside a panel: a sign and a sentence.
pub fn attention(text: impl Into<SharedString>, p: &Palette) -> Div {
    h_flex()
        .gap_3()
        .items_start()
        .px_3()
        .py_2()
        .rounded(px(R_CONTROL))
        .bg(p.danger.opacity(0.08))
        .border_1()
        .border_color(p.danger.opacity(0.30))
        .child(
            Icon::new(IconName::TriangleAlert)
                .size(size_px(16.))
                .mt(size_px(2.))
                .flex_shrink_0()
                .text_color(p.danger_text),
        )
        .child(div().flex_1().min_w_0().text_sm().child(text.into()))
}

/// Plain explanatory text inside a panel.
pub fn body_text(text: impl Into<SharedString>, p: &Palette) -> Div {
    div().text_sm().text_color(p.muted).child(text.into())
}

/// Small uppercase label above a value or a group.
pub fn eyebrow(text: &str, p: &Palette) -> Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.dim)
        .child(text.to_uppercase())
}

/// Height of a row of the long lists: name and one line under it.
pub fn row_height(p: &Palette) -> Rems {
    size_px(if p.compact { 46. } else { 58. })
}

/// One row of a list inside a panel, separated by a line from the one above.
pub fn list_row(p: &Palette) -> Div {
    h_flex()
        .gap_3()
        .py(size_px(if p.compact { 6. } else { 12. }))
        .items_center()
        .border_t_1()
        .border_color(p.border)
}

/// Title and subtitle of a list row.
pub fn row_text(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    p: &Palette,
) -> Div {
    v_flex()
        .flex_1()
        .min_w_0()
        .child(
            div()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title.into()),
        )
        .child(
            div()
                .truncate()
                .text_xs()
                .text_color(p.dim)
                .child(subtitle.into()),
        )
}

/// Why a list is empty, or what the app is doing: an icon and a sentence.
pub fn status_line(icon: IconName, text: impl Into<SharedString>, p: &Palette) -> Div {
    h_flex()
        .gap_3()
        .items_center()
        .child(
            Icon::new(icon)
                .size(size_px(16.))
                .flex_shrink_0()
                .text_color(p.dim),
        )
        .child(body_text(text, p).flex_1().min_w_0())
}

/// A check mark and a sentence, for "what it will do" lists.
pub fn feature_line(text: impl Into<SharedString>, p: &Palette) -> Div {
    h_flex()
        .gap_3()
        .items_center()
        .child(
            Icon::new(IconName::CircleCheck)
                .size(size_px(18.))
                .text_color(p.green_text),
        )
        .child(div().flex_1().min_w_0().text_sm().child(text.into()))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Success,
}

/// A small rounded label: version, "Coming soon", "In use".
pub fn badge(text: impl Into<SharedString>, tone: Tone, p: &Palette) -> Div {
    let (fg, color) = match tone {
        Tone::Neutral => (p.muted, None),
        Tone::Accent => (p.accent_text, Some(p.accent)),
        Tone::Success => (p.green_text, Some(p.green)),
    };
    let (bg, border) = match color {
        Some(color) => (color.opacity(0.12), color.opacity(0.30)),
        None => (p.raised, p.border),
    };
    div()
        .flex_shrink_0()
        .px_2()
        .py(size_px(2.))
        .rounded_full()
        .bg(bg)
        .border_1()
        .border_color(border)
        .text_color(fg)
        .text_size(text_px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}

/// A tinted rounded square holding an icon.
pub fn icon_badge(icon: IconName, color: Hsla, size: f32, p: &Palette) -> Div {
    div()
        .size(size_px(size))
        .flex_shrink_0()
        .rounded(size_px(size * 0.3))
        .bg(color.opacity(if p.is_dark { 0.14 } else { 0.10 }))
        .border_1()
        .border_color(color.opacity(0.28))
        .flex()
        .items_center()
        .justify_center()
        .child(Icon::new(icon).text_color(color).size(size_px(size * 0.5)))
}

/// A program icon, or a neutral placeholder when the program has none.
pub fn app_icon(image: Option<Arc<Image>>, size: f32, p: &Palette) -> AnyElement {
    match image {
        Some(image) => img(image)
            .size(size_px(size))
            .flex_shrink_0()
            .into_any_element(),
        None => div()
            .size(size_px(size))
            .flex_shrink_0()
            .rounded(size_px(size * 0.25))
            .bg(p.raised)
            .flex()
            .items_center()
            .justify_center()
            .child(
                Icon::new(IconName::AppWindow)
                    .text_color(p.dim)
                    .size(size_px(size * 0.6)),
            )
            .into_any_element(),
    }
}

// ---------------------------------------------------------------- Tables

/// A table column's title as the app sorts (the author's request, 1/12/2026):
/// its name and, only on the sorted column, an arrow pointing down when it
/// sorts from the highest (`Some(true)`) or up from the lowest
/// (`Some(false)`). The others show no arrow. gpui-kit's own sort icon (a
/// small double chevron on every column) is not used: the columns are left
/// without `sort`, and a click on the whole title sorts (see
/// [`sort_clicked`]). On columns of numbers, aligned right, the arrow comes
/// before the name so the names stay lined up with the numbers.
pub fn sort_title(name: SharedString, sorted: Option<bool>, right: bool, p: &Palette) -> Div {
    let arrow = sorted.map(|descending| {
        Icon::new(if descending {
            IconName::ArrowDown
        } else {
            IconName::ArrowUp
        })
        .size(size_px(13.))
        .flex_shrink_0()
        .text_color(p.text)
    });
    let name = div().min_w_0().truncate().child(name);
    let title = h_flex().w_full().gap_1().items_center();
    if right {
        title.justify_end().children(arrow).child(name)
    } else {
        title.child(name).children(arrow)
    }
}

/// A click on column `clicked`, the table being sorted by `(column,
/// descending)`: a new column starts from the highest, the same column turns
/// around, and so on in a loop.
/// A column title that sorts when clicked (see [`sort_title`]).
pub fn sort_button(
    key: &'static str,
    text: &'static str,
    sorted: Option<bool>,
    right: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    p: &Palette,
) -> Stateful<Div> {
    let lit = p.accent_text;
    sort_title(text.into(), sorted, right, p)
        .w_auto()
        .id(key)
        .role(Role::Button)
        .aria_label(text)
        .cursor_pointer()
        .text_color(if sorted.is_some() { p.text } else { p.dim })
        .hover(move |title| title.text_color(lit))
        .on_click(on_click)
}

pub fn sort_clicked((column, descending): (usize, bool), clicked: usize) -> (usize, bool) {
    (clicked, clicked != column || !descending)
}

pub fn usage_bar(percent: f32, color: Hsla, height: f32, p: &Palette) -> Div {
    div()
        .h(size_px(height))
        .w_full()
        .rounded_full()
        .bg(p.track)
        .child(
            div()
                .h_full()
                .rounded_full()
                .w(relative((percent / 100.0).clamp(0.0, 1.0)))
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(color.opacity(0.55), 0.),
                    linear_color_stop(color, 1.),
                ))
                // A fuse that burns up to here; the bubbles are in `live`.
                .when(p.party, |bar| {
                    let end = div().size(size_px(height)).rounded_full().bg(p.warm());
                    bar.flex().justify_end().child(end)
                }),
        )
        .when(p.party, |bar| {
            bar.relative()
                .child(live::mark(What::Bar((percent / 100.).clamp(0., 1.))))
        })
}

/// The same bar while nobody knows how much is left: a piece goes along it, or
/// with fewer animations all of it is half lit.
pub fn moving_bar(id: &'static str, color: Hsla, height: f32, ui: &Ui) -> AnyElement {
    const PIECE: f32 = 0.3;
    let bar = div()
        .h(size_px(height))
        .w_full()
        .rounded_full()
        .overflow_hidden()
        .bg(ui.p.track)
        .when(ui.p.party, |bar| {
            bar.relative().child(live::mark(What::Sparkler))
        });
    let piece = div().h_full().rounded_full().bg(color);
    if !ui.m.full() {
        return bar
            .child(piece.w_full().bg(color.opacity(0.45)))
            .into_any_element();
    }
    let goes = Animation::new(ui.m.ms(crate::motion::MOVING_BAR_MS)).repeat();
    bar.child(
        piece
            .relative()
            .w(relative(PIECE))
            .with_animation(id, goes, |piece, t| {
                piece.left(relative((1. + PIECE) * t - PIECE))
            }),
    )
    .into_any_element()
}

// ---------------------------------------------------------------- Controls

/// What a button is for; see the button rules in the archived DESIGN-2026-11.md (point 8.1).
/// Labels are never red: red is for the main button's fill, borders and icons.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    /// The one main action of a view: red fill, white text and icon.
    Primary,
    /// Every other action: raised fill, strong border.
    Secondary,
    /// Destructive actions (delete, clear): border, tint and icon in the accent.
    Danger,
    /// Light actions inside panels and lists: no fill or border until the mouse
    /// is over it, red icon.
    Ghost,
    /// Like Ghost, on the page background instead of a panel.
    Link,
    /// One of several choices, chosen (`true`) or not: lifted like the chosen
    /// part of [`segmented`], never red.
    Choice(bool),
}

/// Height of a regular button, and of a small one (inside chips, small panels
/// and list headers).
const BUTTON_HEIGHT: f32 = 34.;
const SMALL_BUTTON_HEIGHT: f32 = 28.;

/// A rounded button; every kind glows red under the mouse.
#[allow(clippy::too_many_arguments)]
pub fn button<T: HoverHost>(
    key: impl Into<SharedString>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    kind: ButtonKind,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    sized_button(key, label, icon, kind, false, on_click, ui, cx)
}

/// The same, 28 px tall: for chips, small panels and list headers.
#[allow(clippy::too_many_arguments)]
pub fn small_button<T: HoverHost>(
    key: impl Into<SharedString>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    kind: ButtonKind,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    sized_button(key, label, icon, kind, true, on_click, ui, cx)
}

#[allow(clippy::too_many_arguments)]
fn sized_button<T: HoverHost>(
    key: impl Into<SharedString>,
    label: impl Into<SharedString>,
    icon: Option<IconName>,
    kind: ButtonKind,
    small: bool,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    let p = &ui.p;
    let key: SharedString = key.into();
    // (resting look, label color, icon color)
    let (rest, fg, icon_color) = match kind {
        ButtonKind::Primary => (
            Rest {
                bg: p.accent_fill,
                border: if p.party { p.warm() } else { p.accent_fill },
                shadow: Vec::new(),
            },
            p.on_accent,
            p.on_accent,
        ),
        ButtonKind::Secondary => (
            Rest {
                bg: p.raised,
                border: p.border_strong,
                shadow: Vec::new(),
            },
            p.text,
            p.text,
        ),
        ButtonKind::Danger => (
            Rest {
                bg: p.surface.blend(p.accent_wash(0.08)),
                border: p.accent.opacity(0.55),
                shadow: Vec::new(),
            },
            p.text,
            p.accent,
        ),
        ButtonKind::Ghost => (Rest::on(p.surface), p.text, p.accent),
        ButtonKind::Link => (Rest::on(p.background), p.text, p.accent),
        ButtonKind::Choice(true) => (Rest::selected(p), p.text, p.accent),
        ButtonKind::Choice(false) => (
            Rest {
                border: p.border,
                ..Rest::on(p.surface)
            },
            p.muted,
            p.dim,
        ),
    };
    let element = h_flex()
        .id(ElementId::Name(key.clone()))
        .flex_shrink_0()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .cursor_pointer()
        .on_click(move |event, window, cx| {
            if kind != ButtonKind::Danger {
                let main = kind == ButtonKind::Primary;
                crate::party::dress::pressed(main, event, window, cx);
            }
            on_click(event, window, cx);
        })
        .map(|button| {
            if small {
                button
                    .h(size_px(SMALL_BUTTON_HEIGHT))
                    .px_3()
                    .gap_1p5()
                    .text_xs()
            } else {
                button.h(size_px(BUTTON_HEIGHT)).px_4().gap_2().text_sm()
            }
        })
        .when_some(icon, |button, icon| {
            button.child(
                Icon::new(icon)
                    .size(size_px(if small { 13. } else { 15. }))
                    .text_color(icon_color),
            )
        })
        .child(label.into())
        .when(p.party, |button| match kind {
            ButtonKind::Primary => button.relative().child(live::mark(What::Wick)),
            ButtonKind::Danger => button.relative().child(live::mark(What::Danger)),
            _ => button,
        });
    let glow_kind = if kind == ButtonKind::Primary {
        GlowKind::Fill
    } else {
        GlowKind::Control
    };
    glow(element, key, glow_kind, rest, ui, cx)
}

/// A click action that can be stored or left out.
pub type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

/// An icon-only button: a 28 px rounded square (30 px in the title bar), grey
/// icon turning red under the mouse, always with a tooltip. `on` is the color
/// behind it. With `on_click` = None it is shown disabled: dim icon, no glow.
#[allow(clippy::too_many_arguments)]
pub fn icon_button<T: HoverHost>(
    key: impl Into<SharedString>,
    icon: IconName,
    tooltip: &'static str,
    size: f32,
    on: Hsla,
    on_click: Option<ClickHandler>,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    let p = &ui.p;
    let key: SharedString = key.into();
    let enabled = on_click.is_some();
    let element = div()
        .id(ElementId::Name(key.clone()))
        // A button for screen readers, named by its tooltip (it has no text).
        .role(Role::Button)
        .aria_label(tooltip)
        .flex_shrink_0()
        .size(size_px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .safe_tooltip(cx, move |window, cx| {
            gpui_kit::component::tooltip::Tooltip::new(tooltip).build(window, cx)
        })
        .child(
            Icon::new(icon)
                .size(size_px(size * 0.5))
                .text_color(if !enabled {
                    p.track
                } else if ui.hover.is(&key) {
                    p.accent
                } else {
                    p.muted
                }),
        );
    match on_click {
        Some(on_click) => glow(
            element.cursor_pointer().on_click(on_click),
            key,
            GlowKind::Control,
            Rest::on(on),
            ui,
            cx,
        ),
        None => element.bg(on).border_color(on).into_any_element(),
    }
}

/// The result of the last action, in green (done) or red (failed).
pub fn notice_banner(notice: Option<crate::settings_store::Notice>, p: &Palette) -> Option<Div> {
    let notice = notice?;
    let color = if notice.ok {
        p.green_text
    } else {
        p.danger_text
    };
    Some(
        h_flex()
            .gap_2()
            .items_center()
            .px_3()
            .py_2()
            .rounded(px(R_CONTROL))
            .bg(color.opacity(0.10))
            .border_1()
            .border_color(color.opacity(0.35))
            .text_sm()
            // The icon and border carry the color; the text stays plain and readable.
            .text_color(p.text)
            .child(
                Icon::new(if notice.ok {
                    IconName::CircleCheck
                } else {
                    IconName::CircleAlert
                })
                .size(size_px(16.))
                .text_color(color),
            )
            .child(div().flex_1().min_w_0().child(notice.text)),
    )
}

/// Wheel movement over each view button, turned into steps (a touchpad's
/// small moves add up).
#[derive(Default)]
struct ViewWheels(std::collections::HashMap<&'static str, crate::zoom_bar::WheelZoom>);
impl Global for ViewWheels {}

/// The choice of how a list is laid out: List, Grid, Tiles (Programs ›
/// Installed, Optimization). One button (the user's request, 29/11/2026): the
/// view's name, then its three icons side by side, the chosen one lit; a
/// click on an icon picks it, the wheel over the button goes to the next or
/// the one before, round and round.
pub fn layout_choice<T: HoverHost>(
    id: &'static str,
    current: afla_core::settings::ViewLayout,
    ui: &Ui,
    tr: &'static crate::i18n::Tr,
    cx: &mut Context<T>,
    on_select: impl Fn(afla_core::settings::ViewLayout, &mut App) + 'static,
) -> AnyElement {
    use afla_core::settings::ViewLayout;
    let p = ui.p;
    let views = [
        (ViewLayout::List, tr.view_list, IconName::List),
        (ViewLayout::Grid, tr.view_grid, IconName::LayoutGrid),
        (ViewLayout::Tiles, tr.view_tiles, IconName::Grid3x3),
    ];
    let on_select = Rc::new(on_select);
    let name = views
        .iter()
        .find(|(view, _, _)| *view == current)
        .map_or(tr.view_list, |(_, name, _)| *name);
    // The icons glow like every icon button (red icon, red edge, soft glow),
    // tracked apart from the app's hover: that one follows a single element,
    // and the button around them would stop glowing while the mouse is on an
    // icon. Their resting fill is the button's own, lit or not.
    let around = tint(p.background, p.accent, hover_tint(&p) * ui.hover.level(id));
    let inner = cx.global::<crate::switch::Switches>().hover.clone();
    let mut icons = h_flex().gap_0p5().items_center();
    for (view, label, icon) in views {
        let on = view == current;
        let select = on_select.clone();
        let key: SharedString = format!("{id}-{view:?}").into();
        let rest = if on {
            Rest {
                bg: p.selected,
                border: p.border_strong,
                shadow: Vec::new(),
            }
        } else {
            Rest::on(around)
        };
        let level = inner.level(&key);
        let (mut bg, mut border, shadow) = glow_style(GlowKind::Control, &rest, &p, level);
        // Fully at rest it has no fill of its own, so the glow of the icon
        // next to it isn't cut by a dark square; once it glows the fill is
        // opaque again, as every glowing element needs.
        if !on && level <= 0. {
            (bg, border) = (transparent_black(), transparent_black());
        }
        let (hover_key, press_key) = (key.clone(), key.clone());
        icons =
            icons.child(
                div()
                    .id(ElementId::Name(key.clone()))
                    .role(Role::Button)
                    .aria_label(label)
                    .size(size_px(30.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(R_CONTROL))
                    .border_1()
                    .cursor_pointer()
                    .bg(bg)
                    .border_color(border)
                    .shadow(shadow)
                    .on_hover(move |hovered, window, cx| {
                        let inner = &mut cx.global_mut::<crate::switch::Switches>().hover;
                        if inner.set(hover_key.clone(), *hovered) {
                            window.refresh();
                        }
                    })
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        cx.global_mut::<crate::switch::Switches>()
                            .hover
                            .press(press_key.clone())
                    })
                    .on_mouse_up(MouseButton::Left, release_inner_hover)
                    .on_mouse_up_out(MouseButton::Left, release_inner_hover)
                    .safe_tooltip(cx, move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(label).build(window, cx)
                    })
                    .on_click(move |_, _, cx| {
                        cx.stop_propagation();
                        select(view, cx);
                    })
                    .child(Icon::new(icon).size(size_px(15.)).text_color(
                        if on || inner.is(&key) {
                            p.accent
                        } else {
                            p.dim
                        },
                    )),
            );
    }
    let wheel_select = on_select.clone();
    let button = h_flex()
        .id(id)
        .h(size_px(38.))
        .pl_3()
        .pr_1()
        .gap_2()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .on_scroll(move |event: &ScrollEvent, _, cx| {
            // Down: the next view; up: the one before; past the last, the first.
            let steps = cx
                .default_global::<ViewWheels>()
                .0
                .entry(id)
                .or_default()
                .steps(event.delta);
            if steps != 0 {
                let at = views
                    .iter()
                    .position(|(view, _, _)| *view == current)
                    .unwrap_or(0) as i32;
                let next = views[(at - steps).rem_euclid(views.len() as i32) as usize].0;
                wheel_select(next, cx);
            }
            cx.stop_propagation();
        })
        // Room for the longest name: the button keeps its size.
        .child(
            div()
                .w(size_px(64.))
                .truncate()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .child(name),
        )
        .child(icons);
    glow(
        button,
        id,
        GlowKind::Control,
        Rest {
            border: p.border,
            ..Rest::on(p.background)
        },
        ui,
        cx,
    )
}

/// The mouse button came up after a press on an icon inside `layout_choice`.
fn release_inner_hover(_: &MouseUpEvent, window: &mut Window, cx: &mut App) {
    if cx.global_mut::<crate::switch::Switches>().hover.release() {
        window.refresh();
    }
}

pub fn segmented<T: HoverHost, V: Copy + PartialEq + 'static>(
    id: &'static str,
    options: Vec<(V, SharedString)>,
    selected: V,
    ui: &Ui,
    cx: &mut Context<T>,
    on_select: impl Fn(V, &mut App) + 'static,
) -> Div {
    let options = options
        .into_iter()
        .map(|(value, label)| (value, label, None, None, None))
        .collect();
    segmented_inner(id, options, selected, ui, cx, on_select)
}

/// A row of mutually exclusive choices in a sunken well; the chosen one is
/// lifted. Each option may have its own font, an icon before its label (red
/// when chosen) and a count after it.
type SegmentOption<V> = (
    V,
    SharedString,
    Option<&'static str>,
    Option<Mark>,
    Option<usize>,
);

/// Like [`segmented`], each option with how many items it holds after its
/// label and, if given, an icon before it (the Optimization page's filter).
pub fn segmented_with_counts<T: HoverHost, V: Copy + PartialEq + 'static>(
    id: &'static str,
    options: Vec<(V, SharedString, Option<IconName>, usize)>,
    selected: V,
    ui: &Ui,
    cx: &mut Context<T>,
    on_select: impl Fn(V, &mut App) + 'static,
) -> Div {
    let options = options
        .into_iter()
        .map(|(value, label, icon, count)| {
            (value, label, None, icon.map(Mark::Lucide), Some(count))
        })
        .collect();
    segmented_inner(id, options, selected, ui, cx, on_select)
}

/// Like [`segmented`], with a flag before each language.
pub fn segmented_with_icons<T: HoverHost, V: Copy + PartialEq + 'static>(
    id: &'static str,
    options: Vec<(V, SharedString, IconName)>,
    selected: V,
    ui: &Ui,
    cx: &mut Context<T>,
    on_select: impl Fn(V, &mut App) + 'static,
) -> Div {
    let options = options
        .into_iter()
        .map(|(value, label, icon)| (value, label, None, Some(Mark::Lucide(icon)), None))
        .collect();
    segmented_inner(id, options, selected, ui, cx, on_select)
}

pub fn segmented_with_flags<T: HoverHost, V: Copy + PartialEq + 'static>(
    id: &'static str,
    options: Vec<(V, SharedString, &'static str)>,
    selected: V,
    ui: &Ui,
    cx: &mut Context<T>,
    on_select: impl Fn(V, &mut App) + 'static,
) -> Div {
    let options = options
        .into_iter()
        .map(|(value, label, flag)| (value, label, None, Some(Mark::Flag(flag)), None))
        .collect();
    segmented_inner(id, options, selected, ui, cx, on_select)
}

/// Like [`segmented`], with a dot of its color before each option.
pub fn segmented_with_colors<T: HoverHost, V: Copy + PartialEq + 'static>(
    id: &'static str,
    options: Vec<(V, SharedString, Hsla)>,
    selected: V,
    ui: &Ui,
    cx: &mut Context<T>,
    on_select: impl Fn(V, &mut App) + 'static,
) -> Div {
    let options = options
        .into_iter()
        .map(|(value, label, color)| (value, label, None, Some(Mark::Color(color)), None))
        .collect();
    segmented_inner(id, options, selected, ui, cx, on_select)
}

/// Like [`segmented`], with each option written in its own font (the font picker).
pub fn segmented_with_fonts<T: HoverHost, V: Copy + PartialEq + 'static>(
    id: &'static str,
    options: Vec<(V, SharedString, Option<&'static str>)>,
    selected: V,
    ui: &Ui,
    cx: &mut Context<T>,
    on_select: impl Fn(V, &mut App) + 'static,
) -> Div {
    let options = options
        .into_iter()
        .map(|(value, label, font)| (value, label, font, None, None))
        .collect();
    segmented_inner(id, options, selected, ui, cx, on_select)
}

fn segmented_inner<T: HoverHost, V: Copy + PartialEq + 'static>(
    id: &'static str,
    options: Vec<SegmentOption<V>>,
    selected: V,
    ui: &Ui,
    cx: &mut Context<T>,
    on_select: impl Fn(V, &mut App) + 'static,
) -> Div {
    let p = ui.p;
    let on_select = Rc::new(on_select);
    let mut row = h_flex()
        .flex_wrap()
        .p_1()
        .gap_1()
        .rounded(px(R_CONTROL))
        .bg(p.background)
        .border_1()
        .border_color(p.border);
    for (index, (value, label, font, icon, count)) in options.into_iter().enumerate() {
        let active = value == selected;
        let on_select = on_select.clone();
        let key: SharedString = format!("{id}-{index}").into();
        let option = div()
            .id(ElementId::Name(key.clone()))
            .px_3()
            .py(size_px(5.))
            .rounded(px(R_INNER))
            .border_1()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .text_color(if active { p.text } else { p.muted })
            .on_click(move |_, _, cx| on_select(value, cx))
            .when_some(font, |option, font| option.font_family(font))
            .when_some(icon, |option, icon| {
                let color = if active { p.accent } else { p.dim };
                option
                    .flex()
                    .items_center()
                    .gap(size_px(7.))
                    .child(icon.render(color))
            })
            .child(label)
            .when_some(count, |option, count| {
                option.flex().items_center().gap(size_px(7.)).child(
                    div()
                        .text_size(text_px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if active { p.muted } else { p.dim })
                        .child(count.to_string()),
                )
            });
        let rest = if active {
            Rest {
                bg: if p.is_dark { p.selected } else { p.surface },
                ..Rest::selected(&p)
            }
        } else {
            Rest::on(p.background)
        };
        row = row.child(glow(option, key, GlowKind::Control, rest, ui, cx));
    }
    row
}

/// A large clickable option (theme, mode): lifted when chosen.
pub fn choice_card<T: HoverHost>(
    key: impl Into<SharedString>,
    selected: bool,
    content: Stateful<Div>,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    let p = &ui.p;
    let rest = if selected {
        Rest {
            border: p.border_strong,
            ..Rest::selected(p)
        }
    } else {
        Rest {
            bg: p.surface,
            border: p.border,
            shadow: Vec::new(),
        }
    };
    let element = content.rounded(px(R_TILE)).border_1().cursor_pointer();
    glow(element, key, GlowKind::Control, rest, ui, cx)
}

// ---------------------------------------------------------------- Proposals
//
// The pieces below wait for the author's OK in the design catalog
// (archived DESIGN-SYSTEM.md §1, law 1, and §8 "Da creare"): until then only the
// catalog draws them. Once approved, the copies written in the pages move onto
// them (step 9 of the archived PIANO-0.1.md).

/// Height of the search box in lists and panels, and on the home page (px at 100%).
pub const SEARCH_SMALL: f32 = 36.;
pub const SEARCH_LARGE: f32 = 52.;
/// The X of the big search box.
pub const SEARCH_CLEAR_LARGE: f32 = 36.;

/// The search box: glass, field and, once something is typed, an X that
/// empties it. 36 px in lists and panels with a 28 px X, 52 px on the home
/// page with a 36 px X (the author's request, 1/12/2026: the big box gets a
/// big X). While it has the keyboard or holds text, the glass and the edge
/// turn red.
pub fn search_box<T: HoverHost>(
    key: &'static str,
    input: &Entity<gpui_kit::component::input::InputState>,
    large: bool,
    clear_label: &'static str,
    window: &Window,
    ui: &Ui,
    cx: &mut Context<T>,
) -> Div {
    let p = ui.p;
    let state = input.read(cx);
    let typed = !state.value().is_empty();
    let active = typed || state.focus_handle(cx).is_focused(window);
    let bg = if large { p.surface } else { p.background };
    let clear_input = input.clone();
    let clear = typed.then(|| {
        icon_button(
            format!("{key}-clear"),
            IconName::Close,
            clear_label,
            if large { SEARCH_CLEAR_LARGE } else { 28. },
            bg,
            Some(Box::new(move |_, window, cx| {
                clear_input.update(cx, |input, cx| {
                    input.set_value("", window, cx);
                    // `set_value` says nothing to who listens to the field.
                    cx.emit(gpui_kit::component::input::InputEvent::Change);
                });
                window.refresh();
            })),
            ui,
            cx,
        )
    });
    h_flex()
        .w_full()
        .h(size_px(if large { SEARCH_LARGE } else { SEARCH_SMALL }))
        // The X sits as far from the edge as from the top and the bottom.
        .pl(size_px(if large { 20. } else { 12. }))
        .pr(size_px(if large {
            (SEARCH_LARGE - SEARCH_CLEAR_LARGE) / 2.
        } else {
            4.
        }))
        .gap(size_px(if large { 12. } else { 8. }))
        .items_center()
        .rounded(px(if large { R_PANEL } else { R_CONTROL }))
        .bg(bg)
        .border_1()
        .border_color(if active { p.accent } else { p.border_strong })
        .when(large, |field| field.shadow(p.card_shadow()))
        .child(
            Icon::new(IconName::Search)
                .size(size_px(if large { 18. } else { 15. }))
                .text_color(if active { p.accent } else { p.dim }),
        )
        .child(
            div().flex_1().min_w_0().child(
                gpui_kit::component::input::Input::new(input)
                    .appearance(false)
                    .px_0()
                    .when(large, |field| field.text_base())
                    .when(!large, |field| field.text_sm()),
            ),
        )
        .children(clear)
}

/// A square tick box.
pub fn check_box(on: bool, p: &Palette) -> Div {
    tick(on, 18., 12., p).rounded(px(5.))
}

/// The round mark of a choice: empty, or red with a tick when picked.
pub fn check_mark(selected: bool, p: &Palette) -> Div {
    tick(selected, 22., 14., p).rounded_full()
}

/// What the tick box and the round mark share: `size` px wide, empty with a
/// strong edge, or red with a white tick `icon` px wide.
fn tick(on: bool, size: f32, icon: f32, p: &Palette) -> Div {
    div()
        .flex_shrink_0()
        .size(size_px(size))
        .border_1()
        .flex()
        .items_center()
        .justify_center()
        .map(|mark| {
            if on {
                mark.bg(p.accent_fill).border_color(p.accent_fill).child(
                    Icon::new(IconName::Check)
                        .size(size_px(icon))
                        .text_color(p.on_accent),
                )
            } else {
                mark.border_color(p.border_strong)
            }
        })
}

/// A one-line text field with its label above: 36 px, red edge while it has
/// the keyboard.
pub fn text_field(
    label: impl Into<SharedString>,
    input: &Entity<gpui_kit::component::input::InputState>,
    window: &Window,
    p: &Palette,
    cx: &App,
) -> Div {
    let focused = input.read(cx).focus_handle(cx).is_focused(window);
    v_flex()
        .gap_2()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .child(label.into()),
        )
        .child(
            h_flex()
                .h(size_px(36.))
                .px_3()
                .items_center()
                .rounded(px(R_CONTROL))
                .bg(p.background)
                .border_1()
                .border_color(if focused { p.accent } else { p.border_strong })
                .child(
                    div().flex_1().min_w_0().child(
                        gpui_kit::component::input::Input::new(input)
                            .appearance(false)
                            .px_0()
                            .text_sm(),
                    ),
                ),
        )
}

/// A panel floating over the page: menus, title-bar panels, the menu of the
/// icon by the clock. Panel corners, strong edge, card shadow and the brand
/// glow at 0.30 (DESIGN-SYSTEM.md §3.3).
pub fn floating_panel(p: &Palette) -> Div {
    let mut shadow = p.card_shadow();
    shadow.extend(p.glow(crate::theme::PANEL_GLOW));
    v_flex()
        .p_1()
        .gap_0p5()
        .rounded(px(R_PANEL))
        .bg(p.surface)
        .border_1()
        .border_color(p.border_strong)
        .shadow(shadow)
        .when(p.party, |panel| panel.child(live::mark(What::Cover)))
}

/// The dropdown that is open, by its key.
struct OpenDropdown(Option<SharedString>);

impl Default for OpenDropdown {
    /// Development builds only: AFLA_DEV_DROPDOWN=key starts with one open.
    fn default() -> Self {
        Self(crate::app::dev_env("AFLA_DEV_DROPDOWN").map(SharedString::from))
    }
}

impl Global for OpenDropdown {}

/// A button with the value in use that opens the others under it: for more
/// values than `segmented` has room for. An option may have a small note.
pub fn dropdown<T: HoverHost, V: Clone + PartialEq + 'static>(
    key: impl Into<SharedString>,
    shown: impl Into<SharedString>,
    options: Vec<(V, SharedString, Option<SharedString>)>,
    now: Option<V>,
    ui: &Ui,
    cx: &mut Context<T>,
    pick: impl Fn(&mut T, V, &mut Window, &mut Context<T>) + 'static,
) -> AnyElement {
    let p = ui.p;
    let key: SharedString = key.into();
    let open = cx.default_global::<OpenDropdown>().0.as_ref() == Some(&key);
    let own = key.clone();
    let button = small_button(
        key.clone(),
        shown,
        Some(IconName::ChevronsUpDown),
        ButtonKind::Secondary,
        cx.listener(move |_, _: &ClickEvent, _, cx| {
            cx.default_global::<OpenDropdown>().0 = (!open).then(|| own.clone());
            cx.notify();
        }),
        ui,
        cx,
    );
    let panel = open.then(|| {
        let pick = Rc::new(pick);
        let mut rows = Vec::new();
        for (index, (value, name, note)) in options.into_iter().enumerate() {
            let picture = div().size(size_px(16.)).flex_shrink_0().children(
                (now.as_ref() == Some(&value)).then(|| {
                    Icon::new(IconName::Check)
                        .size(size_px(16.))
                        .text_color(p.accent)
                }),
            );
            let pick = pick.clone();
            rows.push(menu_row_pictured(
                format!("{key}-{index}"),
                picture.into_any_element(),
                name,
                note,
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.default_global::<OpenDropdown>().0 = None;
                    pick(this, value.clone(), window, cx);
                    cx.notify();
                }),
                ui,
                cx,
            ));
        }
        let own = key.clone();
        let list = floating_panel(&p)
            .id("dropdown-list")
            .min_w(size_px(200.))
            .max_h(size_px(300.))
            .occlude()
            .on_mouse_down_out(cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                // Its button closes it by itself.
                if !this.hover_mut().is(&own) {
                    cx.default_global::<OpenDropdown>().0 = None;
                    cx.notify();
                }
            }))
            .children(rows);
        let place = anchored()
            .snap_to_window_with_margin(px(12.))
            .child(crate::app::scroll_area("dropdown-list", list));
        deferred(div().absolute().top(size_px(36.)).left_0().child(place)).with_priority(3)
    });
    div()
        .relative()
        .flex_shrink_0()
        .child(button)
        .children(panel)
        .into_any_element()
}

/// The small menu of a right click, at the mouse and inside the window. A
/// click anywhere else closes it. No dimming (see `modal`).
#[allow(clippy::too_many_arguments)]
pub fn context_menu<T: 'static>(
    position: Point<Pixels>,
    wide: f32,
    title: Option<SharedString>,
    rows: Vec<AnyElement>,
    close: fn(&mut T),
    window: &Window,
    p: &Palette,
    cx: &mut Context<T>,
) -> AnyElement {
    let factor = crate::settings_store::settings(cx).text_factor();
    let viewport = window.viewport_size();
    let width = px(wide * factor);
    let lines = rows.len() + usize::from(title.is_some());
    let height = px((20. + 38. * lines as f32) * factor);
    let x = position.x.min(viewport.width - width - px(8.)).max(px(8.));
    let y = (position.y)
        .min(viewport.height - height - px(8.))
        .max(px(8.));
    let menu = floating_panel(p)
        .id("context-menu")
        .absolute()
        .left(x)
        .top(y)
        .w(width)
        .occlude()
        .children(title.map(|title| {
            div()
                .px_3()
                .pt_2()
                .pb_1()
                .text_xs()
                .text_color(p.muted)
                .truncate()
                .child(title)
        }))
        .children(rows);
    let shut = cx.listener(move |this: &mut T, _: &MouseDownEvent, _, cx| {
        close(this);
        cx.notify();
    });
    let shut = Rc::new(shut);
    let right = shut.clone();
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .id("context-menu-backdrop")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                    shut(event, window, cx)
                })
                .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                    right(event, window, cx)
                }),
        )
        .child(menu)
        .into_any_element()
}

/// One row of a floating panel: icon and name, 36 px, the icon red and the row
/// glowing under the mouse.
pub fn menu_row<T: HoverHost>(
    key: impl Into<SharedString>,
    icon: IconName,
    label: impl Into<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    menu_row_with(key, icon, label, None, on_click, ui, cx)
}

/// The same with a small note at its right end, such as its shortcut.
pub fn menu_row_with<T: HoverHost>(
    key: impl Into<SharedString>,
    icon: IconName,
    label: impl Into<SharedString>,
    note: Option<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    let p = ui.p;
    let key: SharedString = key.into();
    let icon = Icon::new(icon)
        .size(size_px(16.))
        .text_color(if ui.hover.is(&key) { p.accent } else { p.muted });
    menu_row_pictured(key, icon.into_any_element(), label, note, on_click, ui, cx)
}

/// The same with any picture at its start, as a program's own icon.
pub fn menu_row_pictured<T: HoverHost>(
    key: impl Into<SharedString>,
    picture: AnyElement,
    label: impl Into<SharedString>,
    note: Option<SharedString>,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    let p = ui.p;
    let key: SharedString = key.into();
    let element = h_flex()
        .id(ElementId::Name(key.clone()))
        .w_full()
        .h(size_px(36.))
        .px_3()
        .gap_3()
        .items_center()
        .rounded(px(R_CONTROL))
        .border_1()
        .cursor_pointer()
        .text_sm()
        .on_click(on_click)
        .child(picture)
        .child(label.into())
        .children(note.map(|note| {
            div()
                .ml_auto()
                .pl_4()
                .text_xs()
                .text_color(p.dim)
                .child(note)
        }));
    glow(element, key, GlowKind::Control, Rest::on(p.surface), ui, cx)
}

/// What a [`scroll_strip`] must bring into view: one of its children.
pub type Reveal = std::rc::Rc<std::cell::Cell<Option<usize>>>;

/// A row that never wraps: when it is longer than its place it scrolls
/// sideways, with the wheel or with an arrow at each end, and glides there.
pub fn scroll_strip<T: HoverHost>(
    key: &'static str,
    row: Stateful<Div>,
    handle: &ScrollHandle,
    reveal: &Reveal,
    ui: &Ui,
    cx: &mut Context<T>,
) -> Div {
    let p = ui.p;
    let longer = handle.max_offset().x > px(0.5);
    let tr = crate::i18n::tr(cx);
    let arrow = |left: bool, cx: &mut Context<T>| {
        let offset = handle.offset().x;
        let at_end = if left {
            offset >= px(-0.5)
        } else {
            offset <= -handle.max_offset().x + px(0.5)
        };
        let to = handle.clone();
        let click: ClickHandler = Box::new(move |_, window, cx| {
            cx.stop_propagation();
            // Most of what is in view, from where it is already going.
            let step = to.bounds().size.width * 0.7;
            let from = crate::smooth_scroll::heading(key, &to, Axis::Horizontal, cx);
            let target = if left { from + step } else { from - step };
            crate::smooth_scroll::glide_to(key, &to, Axis::Horizontal, target, window, cx);
        });
        icon_button(
            format!("{key}-{}", if left { "left" } else { "right" }),
            if left {
                IconName::ChevronLeft
            } else {
                IconName::ChevronRight
            },
            if left {
                tr.scroll_left
            } else {
                tr.scroll_right
            },
            26.,
            p.surface,
            (!at_end).then_some(click),
            ui,
            cx,
        )
    };
    let left = longer.then(|| arrow(true, cx));
    let right = longer.then(|| arrow(false, cx));
    let (after, reveal) = (handle.clone(), reveal.clone());
    h_flex()
        .min_w_0()
        .gap_1()
        .items_center()
        .children(left)
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .child(crate::smooth_scroll::layer_along(
                    key,
                    handle,
                    Axis::Horizontal,
                ))
                .child(row.w_full().overflow_x_scroll().track_scroll(handle))
                .child(
                    // Once the row is laid out: the arrows come or go, then
                    // what was asked for glides into view.
                    canvas(
                        move |_, window, cx| {
                            if (after.max_offset().x > px(0.5)) != longer {
                                window.request_animation_frame();
                                return;
                            }
                            let Some(item) = reveal.take().and_then(|at| after.bounds_for_item(at))
                            else {
                                return;
                            };
                            let (view, now) = (after.bounds(), after.offset().x);
                            let target = if item.left() + now < view.left() {
                                view.left() - item.left()
                            } else if item.right() + now > view.right() {
                                view.right() - item.right()
                            } else {
                                return;
                            };
                            let axis = Axis::Horizontal;
                            crate::smooth_scroll::glide_to(key, &after, axis, target, window, cx);
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_0(),
                ),
        )
        .children(right)
}

/// A loading indicator ("Urto", chosen by the author on 1/12/2026): three
/// balls in a row; the outer ones swing out and knock back in turn, like
/// Newton's cradle. The balls are white, or black on the Light theme; the
/// energy has the highlight color: the left ball while it swings, then at the
/// knock it passes through the middle ball, which flashes for a moment, into
/// the right one, and back. The color grows from the middle of a ball and the
/// two never mix: halfway between white and red is pink (28/12/2026).
///
/// Drawn as vector paths on a canvas: GPUI rounds the position of boxes to
/// whole screen pixels, so a ball moved as a box steps 0.8 px at a time at
/// 125%; paths keep their fractional position and glide (1/12/2026, the
/// author found the first version jerky).
///
/// It follows the clock (`since`), so whoever shows it asks for the next frame
/// while it is on screen. With animations Minimal or Off nothing moves: the
/// balls only light up, one after the other and back (28/12/2026).
pub fn loading_balls(since: Instant, p: &Palette, m: Motion) -> Div {
    const BALL: f32 = 12.;
    const GAP: f32 = 1.;
    /// Room above the balls for the swing, and on each side.
    const JUMP: f32 = 8.;
    const SIDE: f32 = 12.;
    /// How far the outer balls swing out and up.
    const SWING: f32 = 10.;
    const LIFT: f32 = 4.;
    /// The length of a color change, as a share of the 1.2 s cycle (72 ms).
    const FADE: f32 = 0.06;
    let smooth = |x: f32| {
        let x = x.clamp(0., 1.);
        x * x * (3. - 2. * x)
    };

    // Each ball: its middle (from the stage's corner), its half width and
    // height, and how much of it is lit (0-1).
    let rest = |index: usize| SIDE + BALL / 2. + index as f32 * (BALL + GAP);
    let floor = JUMP + BALL / 2.;
    let phase = (since.elapsed().as_secs_f32() * m.speed / 1.2).rem_euclid(1.);
    let balls: [(f32, f32, f32, f32, f32); 3] = if !m.full() {
        // Four turns a cycle: left, middle, right, middle.
        let turn = |at: f32| {
            let away = (phase * 4. - at).rem_euclid(4.);
            smooth(1. - away.min(4. - away))
        };
        let red = [turn(0.), turn(1.).max(turn(3.)), turn(2.)];
        [0, 1, 2].map(|index| (rest(index), floor, BALL / 2., BALL / 2., red[index]))
    } else {
        // How far out a swing is (0-1): out and back in half a cycle, fastest
        // at the knock, as a pendulum.
        let swing = |from: f32| {
            let t = phase - from;
            if (0. ..0.5).contains(&t) {
                (t * 2. * std::f32::consts::PI).sin().max(0.)
            } else {
                0.
            }
        };
        let (left, right) = (swing(0.), swing(0.5));
        // The energy: the left ball holds it while it swings and gives it at
        // the knock (0.5); the middle one flashes; the right one takes it,
        // and gives it back at the next knock (1.0).
        let left_red = if phase < 0.5 {
            smooth((phase - FADE / 2.) / FADE)
        } else {
            1. - smooth((phase - 0.5) / FADE)
        };
        let right_red = if phase >= 0.5 {
            smooth((phase - 0.5 - FADE / 2.) / FADE)
        } else {
            1. - smooth(phase / FADE)
        };
        let flash = [0., 0.5, 1.]
            .iter()
            .map(|knock| {
                let x = (phase - knock - FADE / 3.) / (FADE * 0.8);
                (1. - x * x).max(0.)
            })
            .fold(0f32, f32::max);
        // The middle ball gives a little at each knock.
        let squash = [0., 0.5, 1.]
            .iter()
            .map(|knock| (1. - ((phase - knock) / 0.04).abs()).max(0.))
            .fold(0f32, f32::max);
        [
            (
                rest(0) - SWING * left,
                floor - LIFT * left * left,
                BALL / 2.,
                BALL / 2.,
                left_red,
            ),
            (
                rest(1),
                floor + BALL / 2. * 0.05 * smooth(squash),
                BALL / 2. * (1. - 0.08 * smooth(squash)),
                BALL / 2. * (1. + 0.05 * smooth(squash)),
                smooth(flash),
            ),
            (
                rest(2) + SWING * right,
                floor - LIFT * right * right,
                BALL / 2.,
                BALL / 2.,
                right_red,
            ),
        ]
    };

    let (plain, lit, glow) = (p.text, p.accent, p.glow_factor);
    let light = !p.is_dark;
    let paint = move |bounds: Bounds<Pixels>, _: (), window: &mut Window, _: &mut App| {
        let ellipse = |x: f32, y: f32, rx: f32, ry: f32| {
            let mut path = PathBuilder::fill();
            let at = |dx: f32| bounds.origin + point(px(x + dx), px(y));
            path.move_to(at(-rx));
            path.arc_to(point(px(rx), px(ry)), px(0.), false, true, at(rx));
            path.arc_to(point(px(rx), px(ry)), px(0.), false, true, at(-rx));
            path.close();
            path.build().ok()
        };
        // A soft halo around the energy, in three rings (dark themes), under
        // every ball: over a white one, or on Light, thin red turns pink.
        for (x, y, rx, ry, k) in balls {
            if k > 0.01 && glow > 0. && !light {
                for (grow, alpha) in [(5., 0.06), (3., 0.10), (1.5, 0.16)] {
                    if let Some(path) = ellipse(x, y, rx + grow, ry + grow) {
                        window.paint_path(path, lit.opacity(alpha * k * glow));
                    }
                }
            }
        }
        for (x, y, rx, ry, k) in balls {
            // Once all lit, nothing of the plain color shows at the edge.
            if k < 0.99
                && let Some(path) = ellipse(x, y, rx, ry)
            {
                window.paint_path(path, plain);
            }
            if k > 0.01
                && let Some(path) = ellipse(x, y, rx * k, ry * k)
            {
                window.paint_path(path, lit);
            }
        }
    };
    div()
        .relative()
        .flex_shrink_0()
        .w(size_px(3. * BALL + 2. * GAP + 2. * SIDE))
        .h(size_px(JUMP + BALL))
        .child(canvas(|_, _, _| (), paint).size_full())
        .children(p.party.then(|| live::mark(What::Sparkler)))
}

/// GitHub's own yellow for a star, and the ink on it: the same in both themes.
pub const STAR: u32 = 0xE3B341;
pub const STAR_INK: u32 = 0x1F1A0B;

// ---------------------------------------------------------------- Gauges

// ---------------------------------------------------------------- Links

/// The mark on a link button: a Lucide icon or a brand icon file (`assets.rs`).
#[derive(Clone, Copy)]
pub enum Mark {
    Lucide(IconName),
    Brand(&'static str),
    /// A picture in its own colors (a flag).
    Flag(&'static str),
    /// A dot of this color, whatever the choice.
    Color(Hsla),
}

impl Mark {
    fn render(self, color: Hsla) -> AnyElement {
        match self {
            Mark::Lucide(name) => Icon::new(name)
                .size(size_px(15.))
                .text_color(color)
                .into_any_element(),
            Mark::Brand(path) => svg()
                .path(path)
                .flex_shrink_0()
                .size(size_px(15.))
                .text_color(color)
                .into_any_element(),
            Mark::Flag(path) => flag(path, 14.).into_any_element(),
            Mark::Color(color) => div()
                .flex_shrink_0()
                .size(size_px(12.))
                .rounded_full()
                .bg(color)
                .into_any_element(),
        }
    }
}

/// A flag `height` px high.
pub fn flag(path: &'static str, height: f32) -> Img {
    img(path)
        .flex_shrink_0()
        .w(size_px(height * 1.5))
        .h(size_px(height))
        .rounded(size_px(2.))
}

/// A button that opens one of the project's pages in the browser. While its
/// address isn't set yet (`links.rs`) it looks the same but doesn't react, and
/// its tooltip says so.
#[allow(clippy::too_many_arguments)]
pub fn link_button<T: HoverHost>(
    key: &'static str,
    label: &'static str,
    mark: Mark,
    url: Option<&'static str>,
    primary: bool,
    not_ready: &'static str,
    ui: &Ui,
    cx: &mut Context<T>,
) -> AnyElement {
    let p = ui.p;
    let (rest, fg) = if primary {
        (
            Rest {
                bg: p.accent_fill,
                border: p.accent_fill,
                shadow: Vec::new(),
            },
            p.on_accent,
        )
    } else {
        (
            Rest {
                bg: p.raised,
                border: p.border_strong,
                shadow: Vec::new(),
            },
            p.text,
        )
    };
    let element = h_flex()
        .id(key)
        .flex_shrink_0()
        .gap_2()
        .items_center()
        .h(size_px(34.))
        .px_4()
        .rounded(px(R_CONTROL))
        .border_1()
        .text_sm()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(mark.render(fg))
        .child(label);
    match url {
        Some(url) => glow(
            element
                .cursor_pointer()
                .on_click(move |_, _, cx| cx.open_url(url)),
            key,
            if primary {
                GlowKind::Fill
            } else {
                GlowKind::Control
            },
            rest,
            ui,
            cx,
        ),
        None => element
            .bg(rest.bg)
            .border_color(rest.border)
            .safe_tooltip(cx, move |window, cx| {
                gpui_kit::component::tooltip::Tooltip::new(not_ready).build(window, cx)
            })
            .into_any_element(),
    }
}

#[cfg(test)]
mod hover_tests {
    use super::Hover;
    use gpui_kit::SharedString;

    fn key(name: &'static str) -> SharedString {
        SharedString::from(name)
    }

    #[test]
    fn only_the_last_element_left_fades() {
        let mut hover = Hover::default();
        for name in ["a", "b", "c"] {
            hover.set(key(name), true);
        }
        hover.set(key("c"), false);
        // "a" and "b" were swept past: no trail of lit rows.
        assert_eq!(hover.level("a"), 0.);
        assert_eq!(hover.level("b"), 0.);
        assert!(hover.leaving.as_ref().is_some_and(|left| left.key == "c"));
    }

    #[test]
    fn a_press_keeps_the_glow_until_the_release() {
        let mut hover = Hover::new(Some(key("row")));
        hover.press(key("row"));
        // GPUI says "left" at any move while the button is down.
        assert!(!hover.set(key("row"), false));
        assert!(hover.is("row"));
        // Released: the glow starts fading; GPUI says "entered" again if the
        // mouse is still there, and the glow goes on from where it was.
        assert!(hover.release());
        assert!(!hover.is("row"));
        assert!(hover.set(key("row"), true));
        assert!(hover.level("row") > 0.9);
    }

    #[test]
    fn a_glow_fades_out_from_where_it_was() {
        let mut hover = Hover::new(Some(key("row")));
        assert!(hover.set(key("row"), false));
        assert!(hover.level("row") > 0.9);
        assert!(hover.animating());
    }

    #[test]
    fn a_plain_click_changes_nothing() {
        let mut hover = Hover::new(Some(key("row")));
        hover.press(key("row"));
        assert!(!hover.release());
        assert!(hover.is("row"));
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{HEAD_MAX_SHARE, columns_in, head_fits};

    #[test]
    fn grids_take_as_many_columns_as_fit() {
        // Not measured yet: the most.
        assert_eq!(columns_in(None, 3, 280.), 3);
        assert_eq!(columns_in(Some(1200.), 3, 280.), 3);
        assert_eq!(columns_in(Some(600.), 3, 280.), 2);
        // Never fewer than one, however narrow.
        assert_eq!(columns_in(Some(100.), 3, 280.), 1);
    }

    #[test]
    fn a_tall_head_scrolls_with_the_page() {
        assert!(head_fits(None));
        assert!(head_fits(Some((200., 800.))));
        assert!(head_fits(Some((800. * HEAD_MAX_SHARE, 800.))));
        assert!(!head_fits(Some((600., 800.))));
    }
}
