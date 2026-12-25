//! Where the main window was and how big it was, so it reopens the same way.
//! Kept apart from the settings: presets and backups don't carry it.

use serde::{Deserialize, Serialize};

/// Smallest window the app allows, in logical pixels. As wide as a Full HD
/// screen turned upright at 150%: a wider minimum would leave the buttons on
/// the right off that screen.
pub const MIN_WIDTH: f32 = 720.;
pub const MIN_HEIGHT: f32 = 680.;

/// Window position and size in logical pixels (desktop coordinates). When
/// `maximized` is true, the rectangle is the size it returns to when restored.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
}

impl WindowState {
    /// Rejects broken values: not a number, or a position Windows uses for
    /// minimized windows (-32000). Too-small sizes grow to the minimum.
    pub fn sanitized(self) -> Option<Self> {
        let values = [self.x, self.y, self.width, self.height];
        if values.iter().any(|value| !value.is_finite())
            || self.x < -16000.
            || self.y < -16000.
            || self.width > 20000.
            || self.height > 20000.
        {
            return None;
        }
        Some(Self {
            width: self.width.max(MIN_WIDTH),
            height: self.height.max(MIN_HEIGHT),
            ..self
        })
    }

    pub fn from_json(text: &str) -> Option<Self> {
        serde_json::from_str::<WindowState>(text).ok()?.sanitized()
    }

    /// Of a window smaller than the app's own: only broken values refused.
    pub fn from_json_any_size(text: &str) -> Option<Self> {
        let state = serde_json::from_str::<WindowState>(text).ok()?;
        state.sanitized()?;
        Some(state)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// True when the left part of the title bar is on one of the screens
    /// (x, y, width, height), so the window can still be grabbed and moved.
    pub fn is_reachable(&self, screens: &[(f32, f32, f32, f32)]) -> bool {
        // A strip of the title bar next to the menu and logo buttons.
        let (left, top) = (self.x + 40., self.y + 4.);
        let (right, bottom) = (left + 160., top + 28.);
        screens.iter().any(|&(x, y, width, height)| {
            left < x + width && right > x && top < y + height && bottom > y
        })
    }

    /// Moved and, if needed, shrunk so the whole window fits in `screen`
    /// (x, y, width, height of its usable area). Restoring a maximized window
    /// then never puts part of it off the screen.
    pub fn fit_into(self, screen: (f32, f32, f32, f32)) -> Self {
        let (x, y, width, height) = screen;
        let fitted_width = self.width.min(width).max(MIN_WIDTH.min(width));
        let fitted_height = self.height.min(height).max(MIN_HEIGHT.min(height));
        Self {
            x: self.x.clamp(x, (x + width - fitted_width).max(x)),
            y: self.y.clamp(y, (y + height - fitted_height).max(y)),
            width: fitted_width,
            height: fitted_height,
            ..self
        }
    }

    /// First launch: maximized on `screen`, returning to a window of about 85%
    /// of it, centered, when the user makes it smaller.
    pub fn first_launch(screen: (f32, f32, f32, f32)) -> Self {
        let (x, y, width, height) = screen;
        let (w, h) = (width * 0.85, height * 0.85);
        Self {
            x: x + (width - w) / 2.,
            y: y + (height - h) / 2.,
            width: w,
            height: h,
            maximized: true,
        }
        .fit_into(screen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(x: f32, y: f32, width: f32, height: f32) -> WindowState {
        WindowState {
            x,
            y,
            width,
            height,
            maximized: false,
        }
    }

    #[test]
    fn round_trips_through_json() {
        let saved = WindowState {
            maximized: true,
            ..state(120., 80., 1400., 900.)
        };
        assert_eq!(WindowState::from_json(&saved.to_json()), Some(saved));
    }

    #[test]
    fn rejects_minimized_and_broken_values() {
        assert!(state(-32000., -32000., 1320., 860.).sanitized().is_none());
        assert!(state(f32::NAN, 0., 1320., 860.).sanitized().is_none());
        assert!(WindowState::from_json("not json").is_none());
    }

    #[test]
    fn grows_to_the_minimum_size() {
        let fixed = state(0., 0., 300., 200.).sanitized().unwrap();
        assert_eq!((fixed.width, fixed.height), (MIN_WIDTH, MIN_HEIGHT));
    }

    #[test]
    fn the_smallest_window_fits_a_full_hd_screen_turned_upright() {
        for scale in [1., 1.25, 1.5] {
            let screen = (0., 0., 1080. / scale, 1872. / scale);
            let fitted = state(0., 0., 1400., 860.).fit_into(screen);
            assert!(fitted.width <= screen.2 && fitted.width >= MIN_WIDTH);
        }
    }

    #[test]
    fn checks_the_window_is_on_a_screen() {
        let screens = [(0., 0., 1920., 1080.)];
        assert!(state(100., 100., 1320., 860.).is_reachable(&screens));
        // Left on a second monitor that is no longer connected.
        assert!(!state(2200., 100., 1320., 860.).is_reachable(&screens));
        // Mostly off the left edge, but the title bar strip is still visible.
        assert!(state(-100., 100., 1320., 860.).is_reachable(&screens));
    }

    #[test]
    fn a_window_too_big_or_off_the_edge_is_brought_back() {
        let screen = (0., 0., 1536., 816.);
        let fitted = state(900., -40., 1600., 900.).fit_into(screen);
        assert_eq!((fitted.width, fitted.height), (1536., 816.));
        assert_eq!((fitted.x, fitted.y), (0., 0.));
        let moved = state(1000., 300., 1200., 700.).fit_into(screen);
        assert_eq!((moved.x, moved.y), (336., 116.));
        // On a second screen to the right, it stays there.
        let right = state(2000., 50., 1300., 800.).fit_into((1920., 0., 1920., 1040.));
        assert_eq!((right.x, right.y), (2000., 50.));
    }

    #[test]
    fn the_first_launch_is_maximized_over_a_centered_window() {
        let screen = (0., 0., 1536., 816.);
        let first = WindowState::first_launch(screen);
        assert!(first.maximized);
        assert!(first.width >= MIN_WIDTH && first.height >= MIN_HEIGHT);
        assert!(first.x >= 0. && first.y >= 0.);
        assert!(first.x + first.width <= 1536. && first.y + first.height <= 816.);
    }
}
