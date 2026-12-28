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
    /// Turned as asked. Its foot stays where it was, as on a desk: upright it
    /// gets taller, and the others stay low.
    pub fn turned(&mut self, turn: Turn) {
        let foot = self.bottom();
        let panel = self.turn.size((self.width, self.height));
        (self.width, self.height) = turn.size(panel);
        self.turn = turn;
        self.y = foot - self.height;
    }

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

/// A panel's real sides, in tenths of a millimeter, from its diagonal in tenths
/// of an inch and from its pixels.
pub fn panel(inches: u16, (wide, high): (i32, i32)) -> (i32, i32) {
    let (wide, high) = (wide.max(1) as f32, high.max(1) as f32);
    let unit = f32::from(inches) * 25.4 / wide.hypot(high);
    ((wide * unit).round() as i32, (high * unit).round() as i32)
}

/// Where a screen starts along the edge of another, from the start of that one,
/// once both have other lengths. `from` and `to`: its length and the other's.
/// What was in line stays in line: at the `pivot` before all.
fn along(at: i32, from: (i32, i32), to: (i32, i32), pivot: fn((i32, i32)) -> i32) -> i32 {
    let lines: [fn((i32, i32)) -> i32; 3] = [pivot, |_| 0, |(own, other)| other - own];
    if let Some(line) = lines.into_iter().find(|line| line(from) == at) {
        return line(to);
    }
    // Between the pivot and where they would stop touching.
    let end = |(own, other): (i32, i32)| if at < pivot(from) { -own } else { other };
    let part = (at - pivot(from)) as f32 / (end(from) - pivot(from)) as f32;
    pivot(to) + (part * (end(to) - pivot(to)) as f32).round() as i32
}

/// The same arrangement with screens of other sizes: from the pixels Windows
/// counts to the real sides (`panel`), and back. `sizes`: as turned. The first
/// one ends at 0, 0.
pub fn resized(screens: &[Placed], sizes: &[(i32, i32)]) -> Vec<Placed> {
    let mut all: Vec<Placed> = (screens.iter().zip(sizes))
        .map(|(screen, &(width, height))| Placed {
            x: 0,
            y: 0,
            width,
            height,
            ..screen.clone()
        })
        .collect();
    let mut done = vec![0];
    while done.len() < all.len() {
        let left = || (0..all.len()).filter(|one| !done.contains(one));
        let beside = (done.iter())
            .flat_map(|&other| left().map(move |one| (one, other)))
            .find(|&(one, other)| screens[one].touches(&screens[other]));
        // Windows leaves none apart; it would go on the right.
        let Some((one, other)) = beside.or_else(|| left().next().map(|one| (one, done[0]))) else {
            break;
        };
        let (was, by) = (&screens[one], &screens[other]);
        let (now, near) = (&all[one], &all[other]);
        let place = if was.right() == by.x || was.x == by.right() || beside.is_none() {
            // Side by side: on the same desk.
            let foot = |(own, other): (i32, i32)| other - own;
            let (from, to) = ((was.height, by.height), (now.height, near.height));
            let y = near.y + along(was.y - by.y, from, to, foot);
            let left = was.right() == by.x;
            (
                if left {
                    near.x - now.width
                } else {
                    near.right()
                },
                y,
            )
        } else {
            // One over the other: around the same middle.
            let middle = |(own, other): (i32, i32)| (other - own) / 2;
            let (from, to) = ((was.width, by.width), (now.width, near.width));
            let x = near.x + along(was.x - by.x, from, to, middle);
            let over = was.bottom() == by.y;
            (
                x,
                if over {
                    near.y - now.height
                } else {
                    near.bottom()
                },
            )
        };
        let placed = now.at(place);
        let others: Vec<Placed> = done.iter().map(|&one| all[one].clone()).collect();
        let covers = others.iter().any(|other| placed.overlaps(other));
        let place = if covers {
            settle(&placed, &others)
        } else {
            place
        };
        all[one] = placed.at(place);
        done.push(one);
    }
    all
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

/// Width to height, as 4:3.
pub type Shape = (u32, u32);

/// The shapes of the custom resolutions worth trying in games, widest first.
pub const SHAPES: [Shape; 4] = [(16, 10), (4, 3), (5, 4), (1, 1)];

/// What to try on a screen of `native` size: for each shape as tall as the
/// screen, then as tall as the sizes games know.
pub fn suggested((width, height): (u32, u32)) -> Vec<(Shape, Vec<(u32, u32)>)> {
    SHAPES
        .into_iter()
        .map(|shape| {
            let mut sizes: Vec<(u32, u32)> = Vec::new();
            for tall in [height, 1440, 1080, 1024, 960] {
                // Even numbers: the drivers want them.
                let size = ((tall * shape.0 / shape.1).next_multiple_of(2), tall);
                // Exact ones, besides the one as tall as the screen.
                let whole = (tall * shape.0).is_multiple_of(shape.1) || tall == height;
                let fits = tall <= height && size.0 < width;
                if whole && fits && !sizes.contains(&size) && sizes.len() < 3 {
                    sizes.push(size);
                }
            }
            (shape, sizes)
        })
        .filter(|(_, sizes)| !sizes.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_shapes_to_try_fit_the_screen() {
        let full = suggested((1920, 1080));
        let of = |shape| &full.iter().find(|(one, _)| *one == shape).unwrap().1;
        assert_eq!(of((4, 3))[0], (1440, 1080));
        assert_eq!(of((5, 4))[..2], [(1350, 1080), (1280, 1024)]);
        assert_eq!(of((1, 1))[0], (1080, 1080));
        for native in [
            (3440, 1440),
            (2560, 1440),
            (1280, 1024),
            (1366, 768),
            (1080, 1920),
        ] {
            for (_, sizes) in suggested(native) {
                assert!(
                    sizes
                        .iter()
                        .all(|(w, h)| *w < native.0 && *h <= native.1 && w % 2 == 0)
                );
            }
        }
    }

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
    fn a_screen_turned_upright_goes_up_and_leaves_the_others_low() {
        for turned in [0, 1] {
            let mut two = [screen(0, 0, 1920, 1080), screen(1920, 0, 1920, 1080)];
            two[turned].turned(Turn::Portrait);
            arrange(&mut two, 0);
            assert!(valid(&two), "{two:?}");
            assert_eq!(two[0].bottom(), two[1].bottom());
            // And back as it was.
            two[turned].turned(Turn::Landscape);
            arrange(&mut two, 0);
            assert_eq!(places(&two), [(0, 0), (1920, 0)]);
        }
    }

    #[test]
    fn real_sizes_keep_the_arrangement_and_go_back_to_the_same_pixels() {
        // A laptop of 15.5" and a monitor of 24": as many pixels, other sides.
        let (laptop, monitor) = (panel(155, (1920, 1080)), panel(240, (1920, 1080)));
        assert!((laptop.0 - 3431).abs() <= 2 && (monitor.1 - 2989).abs() <= 2);
        let pixels = [(1920, 1080), (1920, 1080), (2560, 1440)];
        let real = [laptop, monitor, panel(270, (2560, 1440))];
        let first = screen(0, 0, 1920, 1080);
        let third = screen(-2560, -360, 2560, 1440);
        for second in [
            (1920, 0),
            (1920, 7),
            (1920, -500),
            (0, -1080),
            (300, 1080),
            (-900, -1440 - 1080),
        ] {
            let mut screens = vec![
                first.clone(),
                screen(second.0, second.1, 1920, 1080),
                third.clone(),
            ];
            arrange(&mut screens, 0);
            let drawn = resized(&screens, &real);
            assert!(valid(&drawn), "{drawn:?}");
            let back = resized(&drawn, &pixels);
            assert!(valid(&back), "{back:?}");
            // Real sizes that would cover one another push one aside.
            if second.1 == -1080 {
                continue;
            }
            for (one, other) in back.iter().zip(&screens) {
                let near = (one.x - other.x).abs() <= 2 && (one.y - other.y).abs() <= 2;
                assert!(near, "{second:?} {screens:?} {drawn:?} {back:?}");
            }
        }
        // On the same desk: feet in line.
        let two = [first, screen(1920, 0, 1920, 1080)];
        let drawn = resized(&two, &real[..2]);
        assert_eq!(drawn[0].bottom(), drawn[1].bottom());
        assert!(drawn[1].y < 0);
        assert!(resized(&[], &[]).is_empty());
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
