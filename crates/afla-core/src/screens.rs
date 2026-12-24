//! Where the screens are, how big and how turned (Personalization ›
//! Background, since 0.4.0): Windows wants them side by side, touching, never
//! one over the other, with the main one at 0, 0.

use serde::{Deserialize, Serialize};

/// How a screen is turned, as Windows' settings name it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Turn {
    #[default]
    Landscape,
    Portrait,
    LandscapeFlipped,
    PortraitFlipped,
}

impl Turn {
    pub const ALL: [Turn; 4] = [
        Turn::Landscape,
        Turn::Portrait,
        Turn::LandscapeFlipped,
        Turn::PortraitFlipped,
    ];

    /// Width and height change places.
    pub fn sideways(self) -> bool {
        matches!(self, Turn::Portrait | Turn::PortraitFlipped)
    }

    /// A size of the panel as the desktop has it with this turn; the same way
    /// round for the other direction.
    pub fn size(self, (width, height): (i32, i32)) -> (i32, i32) {
        if self.sideways() {
            (height, width)
        } else {
            (width, height)
        }
    }
}

/// A screen on the desktop, in pixels.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    /// Windows' own path of the monitor.
    pub id: String,
    pub x: i32,
    pub y: i32,
    /// As the desktop has them: already turned.
    pub width: i32,
    pub height: i32,
    pub turn: Turn,
}

impl Placed {
    fn right(&self) -> i32 {
        self.x + self.width
    }

    fn bottom(&self) -> i32 {
        self.y + self.height
    }

    fn at(&self, (x, y): (i32, i32)) -> Self {
        Self {
            x,
            y,
            ..self.clone()
        }
    }

    /// The empty space towards `other` on both axes (0 when they face or
    /// cross each other there).
    fn gap(&self, other: &Self) -> (i32, i32) {
        let apart = |start: i32, end: i32, from: i32, to: i32| (from - end).max(start - to).max(0);
        (
            apart(self.x, self.right(), other.x, other.right()),
            apart(self.y, self.bottom(), other.y, other.bottom()),
        )
    }

    fn overlaps(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// Side by side, with at least a stretch of an edge in common.
    fn touches(&self, other: &Self) -> bool {
        !self.overlaps(other)
            && self.gap(other) == (0, 0)
            && (self.x < other.right() && other.x < self.right()
                || self.y < other.bottom() && other.y < self.bottom())
    }
}

/// How much of an edge two screens share at least, in pixels, so the mouse
/// always finds the way across.
const SHARED: i32 = 100;

/// Edges closer than this part of the screen line up.
const PULL: i32 = 12;

/// The place nearest to where `screen` is that touches one of `others` and
/// covers none.
pub fn settle(screen: &Placed, others: &[Placed]) -> (i32, i32) {
    // Along an edge: where it is, kept beside the other, and lined up with
    // its start, its end or its middle when almost there.
    let along = |at: i32, size: i32, start: i32, length: i32| {
        let shared = SHARED.min(size).min(length);
        let near = [start, start + length - size, start + (length - size) / 2]
            .into_iter()
            .min_by_key(|place| (place - at).abs())
            .filter(|place| (place - at).abs() <= size / PULL);
        near.unwrap_or(at)
            .clamp(start - size + shared, start + length - shared)
    };
    others
        .iter()
        .flat_map(|other| {
            let y = along(screen.y, screen.height, other.y, other.height);
            let x = along(screen.x, screen.width, other.x, other.width);
            [
                (other.x - screen.width, y),
                (other.right(), y),
                (x, other.y - screen.height),
                (x, other.bottom()),
            ]
        })
        .filter(|&place| {
            let there = screen.at(place);
            !others.iter().any(|other| there.overlaps(other))
        })
        .min_by_key(|(x, y)| {
            let (dx, dy) = (i64::from(x - screen.x), i64::from(y - screen.y));
            dx * dx + dy * dy
        })
        .unwrap_or((screen.x, screen.y))
}

/// Puts the screens as Windows wants them after one was moved, resized or
/// turned: each stays where it is when it can, otherwise goes to the nearest
/// place. `main` ends at 0, 0.
pub fn arrange(screens: &mut [Placed], main: usize) {
    let Some(first) = screens.get(main).cloned() else {
        return;
    };
    let mut done = vec![first.clone()];
    let mut left: Vec<usize> = (0..screens.len()).filter(|&one| one != main).collect();
    while !left.is_empty() {
        // The nearest to those already there goes next.
        let Some(next) = (0..left.len()).min_by_key(|&place| {
            let screen = &screens[left[place]];
            done.iter()
                .map(|other| {
                    let (dx, dy) = screen.gap(other);
                    i64::from(dx) + i64::from(dy)
                })
                .min()
        }) else {
            return;
        };
        let index = left.swap_remove(next);
        let screen = &screens[index];
        let fine = done.iter().any(|other| screen.touches(other))
            && !done.iter().any(|other| screen.overlaps(other));
        if !fine {
            screens[index] = screen.at(settle(screen, &done));
        }
        done.push(screens[index].clone());
    }
    for screen in screens {
        screen.x -= first.x;
        screen.y -= first.y;
    }
}

/// The box that holds them all: left, top, width and height.
pub fn around(screens: &[Placed]) -> (i32, i32, i32, i32) {
    let left = screens.iter().map(|one| one.x).min().unwrap_or(0);
    let top = screens.iter().map(|one| one.y).min().unwrap_or(0);
    let right = screens.iter().map(Placed::right).max().unwrap_or(1);
    let bottom = screens.iter().map(Placed::bottom).max().unwrap_or(1);
    (left, top, (right - left).max(1), (bottom - top).max(1))
}

/// Kept as text among the originals.
pub fn to_text(screens: &[Placed]) -> String {
    serde_json::to_string(screens).unwrap_or_default()
}

pub fn from_text(text: &str) -> Option<Vec<Placed>> {
    serde_json::from_str(text).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen(x: i32, y: i32, width: i32, height: i32) -> Placed {
        Placed {
            id: format!("{x},{y}"),
            x,
            y,
            width,
            height,
            turn: Turn::Landscape,
        }
    }

    fn places(screens: &[Placed]) -> Vec<(i32, i32)> {
        screens.iter().map(|one| (one.x, one.y)).collect()
    }

    /// What Windows asks for: none over another, and all reachable.
    fn valid(screens: &[Placed]) -> bool {
        let clear = |at: usize| {
            screens[at + 1..]
                .iter()
                .all(|other| !screens[at].overlaps(other))
        };
        let mut reached = vec![0];
        let mut from = 0;
        while from < reached.len() {
            for next in 0..screens.len() {
                if !reached.contains(&next) && screens[reached[from]].touches(&screens[next]) {
                    reached.push(next);
                }
            }
            from += 1;
        }
        (0..screens.len()).all(clear) && reached.len() == screens.len()
    }

    #[test]
    fn a_screen_dropped_near_another_lines_up_with_it() {
        let main = screen(0, 0, 1920, 1080);
        // A little too far and a little too low: on the right, in line.
        assert_eq!(
            settle(&screen(2100, 40, 1920, 1080), std::slice::from_ref(&main)),
            (1920, 0)
        );
        // Dropped over it, near the top: above it.
        assert_eq!(
            settle(&screen(10, -900, 1920, 1080), std::slice::from_ref(&main)),
            (0, -1080)
        );
        // Far down the side: it keeps a stretch of the edge.
        assert_eq!(
            settle(&screen(1920, 1070, 1920, 1080), std::slice::from_ref(&main)),
            (1920, 980)
        );
    }

    #[test]
    fn a_change_leaves_no_hole_and_nothing_over_another() {
        // Three in a row, the middle one taken to the far right.
        let mut row = [
            screen(0, 0, 1920, 1080),
            screen(5900, 30, 1920, 1080),
            screen(3840, 0, 1920, 1080),
        ];
        arrange(&mut row, 0);
        assert!(valid(&row), "{row:?}");
        assert_eq!(places(&row), [(0, 0), (3840, 0), (1920, 0)]);
        // The main one gets bigger, then smaller: its neighbour follows.
        let mut two = [screen(0, 0, 2560, 1440), screen(1920, 0, 1920, 1080)];
        arrange(&mut two, 0);
        assert_eq!(places(&two), [(0, 0), (2560, 0)]);
        two[0].width = 1280;
        two[0].height = 720;
        arrange(&mut two, 0);
        assert_eq!(places(&two), [(0, 0), (1280, 0)]);
    }

    #[test]
    fn the_main_screen_is_at_zero_even_when_it_is_the_one_moved() {
        let mut two = [screen(1950, 300, 1920, 1080), screen(-1920, 0, 1920, 1080)];
        arrange(&mut two, 0);
        assert_eq!((two[0].x, two[0].y), (0, 0));
        assert!(valid(&two), "{two:?}");
        assert_eq!(around(&two).2, 3840);
        arrange(&mut [], 0);
    }

    #[test]
    fn a_turned_screen_swaps_its_sides_and_its_text_comes_back() {
        assert_eq!(Turn::Portrait.size((1920, 1080)), (1080, 1920));
        assert_eq!(Turn::LandscapeFlipped.size((1920, 1080)), (1920, 1080));
        for turn in Turn::ALL {
            assert_eq!(turn.size(turn.size((1920, 1080))), (1920, 1080));
            let one = Placed {
                turn,
                ..screen(1, 2, 3, 4)
            };
            assert_eq!(
                from_text(&to_text(std::slice::from_ref(&one))),
                Some(vec![one])
            );
        }
        assert_eq!(from_text("no"), None);
    }
}
