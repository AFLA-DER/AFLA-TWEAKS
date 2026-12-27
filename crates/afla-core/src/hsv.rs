//! A color as the color picker holds it: hue, saturation and value. It stays
//! in these terms while it is chosen: a grey or a black has no hue of its own,
//! and through red, green and blue the hue would jump away. And the colors the
//! user keeps in it.

use serde::{Deserialize, Serialize};

use crate::look::Rgb;

/// Each from 0 to 1; the hue goes around.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hsv {
    pub hue: f32,
    pub saturation: f32,
    pub value: f32,
}

impl Hsv {
    /// `color`, with what it can't say taken from `before`: the hue of a grey,
    /// the hue and the saturation of black.
    pub fn of(color: Rgb, before: Self) -> Self {
        let [red, green, blue] = color.0.map(|part| f32::from(part) / 255.);
        let most = red.max(green).max(blue);
        let range = most - red.min(green).min(blue);
        if most == 0. {
            return Self {
                value: 0.,
                ..before
            };
        }
        let hue = if range == 0. {
            before.hue
        } else if most == red {
            ((green - blue) / range).rem_euclid(6.) / 6.
        } else if most == green {
            ((blue - red) / range + 2.) / 6.
        } else {
            ((red - green) / range + 4.) / 6.
        };
        Self {
            hue,
            saturation: range / most,
            value: most,
        }
    }

    pub fn rgb(self) -> Rgb {
        let turn = self.hue.rem_euclid(1.) * 6.;
        let part = |shift: f32| {
            let away = (shift + turn).rem_euclid(6.);
            let less = away.min(4. - away).clamp(0., 1.);
            (self.value * (1. - self.saturation * less) * 255.).round() as u8
        };
        Rgb([part(5.), part(3.), part(1.)])
    }
}

/// How many colors the color picker keeps.
pub const SAVED: usize = 7;

/// The colors kept, the newest first, with no hole between them. In the file:
/// a list of "#RRGGBB".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Saved(pub [Option<Rgb>; SAVED]);

impl Saved {
    pub fn has(&self, color: Rgb) -> bool {
        self.0.contains(&Some(color))
    }

    /// With `color` first, where the oldest leaves when the places run out; or
    /// without it, when it was kept already.
    pub fn keep(self, color: Rgb) -> Self {
        let new = (!self.has(color)).then_some(color);
        let others = self.0.into_iter().flatten().filter(|one| *one != color);
        Self::of(new.into_iter().chain(others))
    }

    fn of(mut colors: impl Iterator<Item = Rgb>) -> Self {
        Self(std::array::from_fn(|_| colors.next()))
    }
}

impl Serialize for Saved {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().flatten().map(|color| color.hex()))
    }
}

/// What isn't a color is left out and keeps the other settings.
impl<'de> Deserialize<'de> for Saved {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let all = value.as_array().into_iter().flatten();
        Ok(Self::of(all.filter_map(|one| Rgb::from_hex(one.as_str()?))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_color_comes_first_and_the_oldest_goes() {
        let color = |n: u8| Rgb([n, 0, 0]);
        let mut all = Saved::default();
        for n in 0..=SAVED as u8 {
            all = all.keep(color(n));
        }
        assert_eq!(all.0[0], Some(color(SAVED as u8)));
        assert!(!all.has(color(0)) && all.0.iter().all(Option::is_some));
        // Kept already: it goes, and no hole stays.
        let all = all.keep(color(3));
        assert!(!all.has(color(3)) && all.0[SAVED - 1].is_none());
        let file = serde_json::to_string(&all).unwrap();
        assert_eq!(serde_json::from_str::<Saved>(&file).unwrap(), all);
        let odd: Saved = serde_json::from_str(r##"[1, "x", "#0A0B0C"]"##).unwrap();
        assert_eq!(odd.0[0], Some(Rgb([10, 11, 12])));
        assert_eq!(
            serde_json::from_str::<Saved>("3").unwrap(),
            Saved::default()
        );
    }

    #[test]
    fn every_color_comes_back_the_same() {
        for number in (0..0x1_00_00_00_u32).step_by(997) {
            let [_, red, green, blue] = number.to_be_bytes();
            let color = Rgb([red, green, blue]);
            assert_eq!(Hsv::of(color, Hsv::default()).rgb(), color);
        }
        let red = Hsv {
            hue: 1.,
            saturation: 1.,
            value: 1.,
        };
        assert_eq!(red.rgb(), Rgb([255, 0, 0]));
    }

    #[test]
    fn a_color_without_a_hue_keeps_the_one_before() {
        let before = Hsv {
            hue: 0.6,
            saturation: 0.8,
            value: 0.5,
        };
        let grey = Hsv::of(Rgb([80, 80, 80]), before);
        assert_eq!((grey.hue, grey.saturation), (0.6, 0.));
        let black = Hsv::of(Rgb([0, 0, 0]), before);
        assert_eq!((black.hue, black.saturation, black.value), (0.6, 0.8, 0.));
    }
}
