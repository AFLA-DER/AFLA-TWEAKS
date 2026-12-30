//! Letters made of one line, for the fireworks that write. The table was drawn
//! by thinning a font's capitals (30/12/2026): a letter a line, its width and
//! its strokes, in hundredths of a capital's height.

use std::collections::HashMap;
use std::sync::LazyLock;

/// A point of a letter: x from its left side, y from the top of a capital, a
/// capital is 1 high.
pub type Point = [f32; 2];

pub struct Letter {
    pub width: f32,
    strokes: Vec<Vec<Point>>,
    /// The length of all its strokes.
    pub length: f32,
}

/// Between a letter and the next.
pub const GAP: f32 = 0.13;
pub const SPACE: f32 = 0.42;

/// Two open hands, the palm up, kept in the table beside the letters: these
/// characters mean nothing elsewhere, so no name has them.
pub const LEFT_HAND: &str = "\u{E006}";
pub const RIGHT_HAND: &str = "\u{E007}";

static LETTERS: LazyLock<HashMap<char, Letter>> = LazyLock::new(|| {
    include_str!("letters.txt")
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ' ');
            let letter = parts.next()?.chars().next()?;
            let hundredth = |text: &str| text.parse::<f32>().ok().map(|n| n / 100.);
            let width = hundredth(parts.next()?)?;
            let strokes: Vec<Vec<Point>> = parts
                .next()?
                .split('|')
                .map(|stroke| {
                    stroke
                        .split(' ')
                        .filter_map(|point| {
                            let (x, y) = point.split_once(',')?;
                            Some([hundredth(x)?, hundredth(y)?])
                        })
                        .collect()
                })
                .collect();
            let length = strokes.iter().map(|stroke| long(stroke)).sum();
            Some((
                letter,
                Letter {
                    width,
                    strokes,
                    length,
                },
            ))
        })
        .collect()
});

pub fn letter(which: char) -> Option<&'static Letter> {
    LETTERS.get(&which)
}

pub fn distance(a: Point, b: Point) -> f32 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}

fn long(line: &[Point]) -> f32 {
    line.windows(2).map(|two| distance(two[0], two[1])).sum()
}

/// `count` points at the same distance along some lines.
pub fn along(lines: &[Vec<Point>], count: usize) -> Vec<Point> {
    let total: f32 = lines.iter().map(|line| long(line)).sum();
    let mut segments = lines.iter().flat_map(|line| line.windows(2));
    let Some(mut now) = segments.next() else {
        return Vec::new();
    };
    let mut done = 0.;
    (0..count)
        .map(|index| {
            let wanted = (index as f32 + 0.5) / count as f32 * total;
            while done + distance(now[0], now[1]) < wanted {
                let Some(next) = segments.next() else {
                    break;
                };
                done += distance(now[0], now[1]);
                now = next;
            }
            let part = ((wanted - done) / distance(now[0], now[1]).max(1e-6)).clamp(0., 1.);
            [
                now[0][0] + (now[1][0] - now[0][0]) * part,
                now[0][1] + (now[1][1] - now[0][1]) * part,
            ]
        })
        .collect()
}

impl Letter {
    pub fn points(&self, count: usize) -> Vec<Point> {
        along(&self.strokes, count)
    }
}

/// The text as the fireworks write it, in capitals; none when a letter of it
/// is not in the table.
pub fn written(text: &str) -> Option<String> {
    let capitals: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_uppercase();
    (!capitals.is_empty() && capitals.chars().all(|c| c == ' ' || letter(c).is_some()))
        .then_some(capitals)
}

/// How wide a written text is, for a capital 1 high.
pub fn width(text: &str) -> f32 {
    let letters: f32 = text
        .chars()
        .map(|c| letter(c).map_or(SPACE, |letter| letter.width) + GAP)
        .sum();
    (letters - GAP).max(0.1)
}

/// The height of a capital that fits the text in a box.
pub fn fit(text: &str, wide: f32, high: f32) -> f32 {
    high.min(wide / width(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_letter_has_a_line_inside_its_width() {
        assert!(LETTERS.len() > 170);
        for (which, letter) in LETTERS.iter() {
            assert!(letter.length > 0.05, "{which}");
            for [x, y] in letter.points(30) {
                assert!((-0.1..=letter.width + 0.1).contains(&x), "{which}: x {x}");
                assert!((-0.5..=1.5).contains(&y), "{which}: y {y}");
            }
        }
        for which in ('A'..='Z').chain('0'..='9') {
            assert!(letter(which).is_some(), "{which}");
        }
    }

    #[test]
    fn the_points_are_evenly_spread_along_the_strokes() {
        let line = vec![vec![[0., 0.], [1., 0.]], vec![[0., 1.], [3., 1.]]];
        let points = along(&line, 4);
        assert_eq!(points, vec![[0.5, 0.], [0.5, 1.], [1.5, 1.], [2.5, 1.]]);
        assert!(along(&[], 4).is_empty());
    }

    #[test]
    fn a_name_the_table_does_not_have_is_not_written() {
        assert_eq!(written(" Buon  anno ").as_deref(), Some("BUON ANNO"));
        assert_eq!(written("Zoë").as_deref(), Some("ZOË"));
        assert_eq!(written("Straße").as_deref(), Some("STRASSE"));
        assert_eq!(written("李雷"), None);
        assert_eq!(written("  "), None);
    }

    #[test]
    fn a_text_fits_its_box() {
        let size = fit("BUON ANNO", 900., 200.);
        assert!(width("BUON ANNO") * size <= 900.01 && size <= 200.);
        assert_eq!(fit("I", 900., 200.), 200.);
    }
}
