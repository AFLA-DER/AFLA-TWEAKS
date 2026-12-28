//! Animation levels (off, minimal, full) and speed (0.5x-2x) from Settings.

use std::time::Duration;

use afla_core::settings::AnimationLevel;
use gpui_kit::*;

use crate::settings_store::settings;

#[derive(Clone, Copy, Debug)]
pub struct Motion {
    pub level: AnimationLevel,
    pub speed: f32,
}

impl Motion {
    pub fn of(cx: &App) -> Self {
        let settings = settings(cx);
        Self {
            level: crate::settings_store::animation_level(cx),
            speed: settings.animation_speed.max(0.1),
        }
    }

    pub fn full(&self) -> bool {
        self.level == AnimationLevel::Full
    }

    pub fn off(&self) -> bool {
        self.level == AnimationLevel::Off
    }

    /// A duration given at 1x, adjusted to the chosen speed.
    pub fn ms(&self, ms: f32) -> Duration {
        Duration::from_secs_f32((ms / 1000.0 / self.speed).max(0.001))
    }
}

// Durations at 1x (ms) and distances (px at 100%) of the animations written
// inside the pages. They live here so the design catalog plays them with the
// very same numbers (archived DESIGN-SYSTEM.md §10). Pairs are (Full, Minimal).
//
// Since 1/12/2026 they follow the design skills the author chose (Emil
// Kowalski's emil-design-eng and choreograph, Apple's guidelines): interface
// motion under 300 ms, exits faster than entrances, no motion on actions
// started from the keyboard, and with Minimal animations fades only, nothing
// that moves.

/// A list dropping under a tab or a search box: fades in, 4 px down.
pub const DROPDOWN_MS: f32 = 150.;
pub const DROPDOWN_DROP: f32 = 4.;
/// The centered search panel opening from a click: fades in, 8 px down. From
/// the keyboard (Ctrl + K) it opens at once.
pub const SEARCH_OPEN_MS: (f32, f32) = (150., 120.);
pub const SEARCH_OPEN_DROP: f32 = 8.;
/// The floating menu opening: fades in, sliding 12 px from its side.
pub const FLOATING_MENU_MS: (f32, f32) = (200., 120.);
pub const FLOATING_MENU_SLIDE: f32 = 12.;
/// The first-run setup: its panel rises 16 px; each step slides 24 px from
/// the side it comes from. Seen once, so it may take its time (Emil: rare
/// moments can carry more motion).
pub const SETUP_PANEL_MS: (f32, f32) = (420., 180.);
pub const SETUP_PANEL_RISE: f32 = 16.;
pub const SETUP_STEP_MS: (f32, f32) = (320., 160.);
pub const SETUP_STEP_SLIDE: f32 = 24.;
/// The text size sign: it shows at once (keys and the wheel), stays a second,
/// then fades.
pub const ZOOM_SIGN_MS: f32 = 1150.;
pub const ZOOM_SIGN_FADE_MS: f32 = 150.;
/// A corner button calling for attention (the Discord hint): steady, then one
/// pulse after a wait.
pub const HINT_WAIT_MS: f32 = 2500.;
pub const HINT_PULSE_MS: f32 = 900.;
/// The installer: the lock of the Install button opens and goes away once the
/// legal notice is accepted (Full, Minimal); and the pulse on the unticked box
/// when Install is pressed too early.
pub const UNLOCK_MS: (f32, f32) = (750., 250.);
pub const ACCEPT_PULSE_MS: f32 = 1100.;
/// The Optimization page (9/12/2026). Its optimizations rise 8 px into place
/// when the page opens or the filter changes, 24 ms apart (fades only with
/// Minimal); the risk levels of "apply in one go" light up 70 ms apart; after "apply in one go" a light sweeps the
/// optimizations it turned on, 110 ms apart.
pub const OPT_RISE_MS: (f32, f32) = (240., 150.);
pub const OPT_RISE: f32 = 8.;
pub const OPT_STAGGER_MS: f32 = 24.;
/// At most this many optimizations wait for their turn to rise.
pub const OPT_STAGGER_MAX: usize = 16;
pub const OPT_LEVEL_MS: f32 = 200.;
pub const OPT_LEVEL_STAGGER_MS: f32 = 70.;
pub const OPT_SWEEP_MS: f32 = 520.;
pub const OPT_SWEEP_STEP_MS: f32 = 110.;
/// A number turned as on a wheel (Keyboard and Mouse pages, 26/12/2026): the new one
/// comes in 8 px from the side it was turned. Short: a wheel turns many times.
pub const REEL_MS: (f32, f32) = (120., 90.);
pub const REEL_SHIFT: f32 = 8.;
/// The drawing of the screens (25/12/2026): after one is let go or turned, each
/// goes to its new place. Full only: with the others they are there at once.
pub const SCREENS_GLIDE_MS: f32 = 240.;

/// The rocket of "Star it on GitHub" (28/12/2026): it lights on the button,
/// flies out through the top, and its smoke goes. Long because it is seen once
/// or twice, and it speeds up as rockets do. Full only.
pub const STAR_IGNITION_MS: f32 = 420.;
pub const STAR_FLIGHT_MS: f32 = 1300.;
pub const STAR_SMOKE_MS: f32 = 750.;

/// A bottom button of the home page once pressed (28/12/2026): the heart beats,
/// Discord turns once around itself, the star shines; the page opens after the
/// first two, or the browser would cover them. Below Full only the color
/// changes, for `PRESS_HOLD_MS`, and the page opens at once.
pub const HEART_MS: f32 = 900.;
pub const SPIN_MS: f32 = 650.;
pub const STAR_SHINE_MS: f32 = 1500.;
pub const PRESS_HOLD_MS: f32 = 900.;

/// A bar for work whose length nobody knows (27/12/2026): a piece goes along it
/// once in this time, evenly. Full only.
pub const MOVING_BAR_MS: f32 = 1600.;

impl Motion {
    /// A (Full, Minimal) duration pair at the current level and speed.
    pub fn pick(&self, (full, minimal): (f32, f32)) -> Duration {
        self.ms(if self.full() { full } else { minimal })
    }
}

/// CSS `ease`, cubic-bezier(0.25, 0.1, 0.25, 1): for a color or a glow
/// changing under the mouse (Emil's rule: hover and color changes use ease).
pub fn ease(t: f32) -> f32 {
    cubic_bezier(0.25, 0.1, 0.25, 1., t)
}

/// 1 - (1 - t)^4: fast start, gentle landing.
pub fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(4)
}

pub use afla_core::easing::cubic_bezier;

/// A strong ease-out, CSS cubic-bezier(0.23, 1, 0.32, 1): about 77% of the
/// way by a quarter of the time, then a long soft landing (from Emil
/// Kowalski's skill, used since 1/12/2026 for the page entrance).
pub fn ease_out_strong(t: f32) -> f32 {
    cubic_bezier(0.23, 1., 0.32, 1., t)
}

/// A panel opening from its button (the title bar's panels, the Programs
/// popups; 1/12/2026, they used to appear at once): 150 ms, fading in and
/// coming from `from` px (negative: from above), like a dropdown. With
/// Minimal animations a fade only.
pub const POP_MS: f32 = 150.;
pub const POP_SHIFT: f32 = 4.;
/// A dialog in the middle of the window fades in (it stays where it is: it
/// has no button to come from).
pub const MODAL_FADE_MS: f32 = 200.;

pub fn pop_in<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
    from: f32,
    m: Motion,
) -> AnyElement {
    if m.off() {
        return element.into_any_element();
    }
    let from = if m.full() { from } else { 0. };
    element
        .with_animation(
            id,
            Animation::new(m.ms(POP_MS)).with_easing(ease_out_strong),
            move |element, t| element.opacity(t).mt(px(from * (1. - t))),
        )
        .into_any_element()
}

/// The page entrance at 1x, one for the whole page: its blocks come in
/// together (the author's choice of 1/12/2026, after the choreograph skill:
/// a page opened tens of times a day gets no cascade, and one entrance per
/// container). Before: 520 ms + 60 ms a block and 18 px, then 280 ms a block
/// with delays up to 150 ms and 10 px, both inside a second entrance of the
/// whole page.
pub const REVEAL_MS: f32 = 180.;
pub const REVEAL_RISE: f32 = 6.;
/// Minimal: a fade only.
pub const REVEAL_FADE_MS: f32 = 120.;

/// Fades a page in, rising a little (Full) or in place (Minimal).
pub fn reveal<E: IntoElement + Styled + 'static>(
    element: E,
    id: impl Into<ElementId>,
    m: Motion,
) -> AnyElement {
    match m.level {
        AnimationLevel::Off => element.into_any_element(),
        AnimationLevel::Minimal => element
            .with_animation(id, Animation::new(m.ms(REVEAL_FADE_MS)), |element, t| {
                element.opacity(t)
            })
            .into_any_element(),
        AnimationLevel::Full | AnimationLevel::Auto => element
            .relative()
            .with_animation(
                id,
                Animation::new(m.ms(REVEAL_MS)).with_easing(ease_out_strong),
                |element, t| element.opacity(t).top(px((1.0 - t) * REVEAL_RISE)),
            )
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::{ease_out, ease_out_strong};

    #[test]
    fn the_strong_curve_starts_firmer_than_the_old_one() {
        assert!(ease_out_strong(0.).abs() < 1e-3);
        assert!((ease_out_strong(1.) - 1.).abs() < 1e-3);
        // About 77.5% by a quarter of the time (worked out by hand), against
        // 68% for 1 - (1 - t)^4.
        assert!((ease_out_strong(0.25) - 0.775).abs() < 0.01);
        assert!(ease_out_strong(0.25) > ease_out(0.25));
    }
}
