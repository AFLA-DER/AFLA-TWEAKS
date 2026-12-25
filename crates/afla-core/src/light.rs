//! Brightness, contrast and gamma of a screen through Windows' own curve (the
//! "gamma ramp"): it works on every graphics card, for the colors its driver
//! has no setting for. The curve also carries the calibration of who made one,
//! so ours goes over the one found, which comes back when they are undone.

use crate::graphics::{Level, Part, Saved};

/// 256 values for each of red, green and blue.
pub const SIZE: usize = 768;
const EACH: usize = 256;
/// Windows refuses a curve further than half the scale from a straight one.
const FURTHEST: i32 = 0x7E00;
/// Drivers round what they keep.
const CLOSE: u16 = 0x180;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    /// 0 to 100, 50 as it was.
    pub brightness: i32,
    /// The same.
    pub contrast: i32,
    /// In hundredths, 100 as it was.
    pub gamma: i32,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            brightness: 50,
            contrast: 50,
            gamma: 100,
        }
    }
}

impl Light {
    pub fn with(mut self, part: Part, value: i32) -> Self {
        match part {
            Part::Brightness => self.brightness = value,
            Part::Contrast => self.contrast = value,
            Part::Gamma => self.gamma = value,
            _ => {}
        }
        self
    }

    /// The one chosen for a screen.
    pub fn saved(saved: &[Saved], id: &str) -> Self {
        (saved.iter().filter(|one| one.light && one.id == id))
            .fold(Self::default(), |light, one| {
                light.with(one.part, one.value)
            })
    }

    /// The one the levels of a screen say.
    pub fn of(levels: &[Level]) -> Self {
        (levels.iter().filter(|level| level.light)).fold(Self::default(), |light, level| {
            light.with(level.part, level.now)
        })
    }

    pub fn levels(self) -> [Level; 3] {
        let level = |part, now, min, max, default| Level {
            part,
            now,
            min,
            max,
            default,
            step: 1,
            light: true,
        };
        [
            level(Part::Brightness, self.brightness, 0, 100, 50),
            level(Part::Contrast, self.contrast, 0, 100, 50),
            level(Part::Gamma, self.gamma, 50, 200, 100),
        ]
    }

    /// What a color between 0 and 1 becomes.
    fn shape(self, x: f32) -> f32 {
        let x = x.powf(100. / self.gamma.max(1) as f32);
        let slope = 2f32.powf((self.contrast - 50) as f32 / 50.);
        let lift = (self.brightness - 50) as f32 / 200.;
        ((x - 0.5) * slope + 0.5 + lift).clamp(0., 1.)
    }

    /// The curve with this light over `base`.
    pub fn over(self, base: &[u16]) -> Vec<u16> {
        if self == Self::default() || base.len() != SIZE {
            return base.to_vec();
        }
        (0..SIZE)
            .map(|at| {
                let (channel, step) = (at / EACH * EACH, at % EACH);
                let place = self.shape(step as f32 / 255.) * 255.;
                let low = place.floor() as usize;
                let [from, to] = [low, (low + 1).min(255)].map(|one| base[channel + one] as f32);
                let value = (from + (to - from) * place.fract()).round() as i32;
                let straight = step as i32 * 257;
                value
                    .clamp(straight - FURTHEST, straight + FURTHEST)
                    .clamp(0, 0xFFFF) as u16
            })
            .collect()
    }
}

/// The curve that changes nothing.
pub fn straight() -> Vec<u16> {
    (0..SIZE).map(|at| (at % EACH * 257) as u16).collect()
}

fn same(one: &[u16], other: &[u16]) -> bool {
    one.len() == other.len()
        && (one.iter().zip(other)).all(|(one, other)| one.abs_diff(*other) <= CLOSE)
}

/// What a screen's curve is made of: the one found before ours, and our light
/// over it. `found`: the one noted with the light chosen. A curve that is not
/// ours has no light of ours.
pub fn read(now: &[u16], found: Option<Vec<u16>>, chosen: Light) -> (Vec<u16>, Light) {
    let found = found.unwrap_or_else(straight);
    if same(now, &chosen.over(&found)) {
        (found, chosen)
    } else {
        (now.to_vec(), Light::default())
    }
}

/// Whether Windows forgot the light chosen: its curve is the one before ours,
/// or straight. Another program's stays.
pub fn forgotten(now: &[u16], found: Option<Vec<u16>>, chosen: Light) -> bool {
    let found = found.unwrap_or_else(straight);
    chosen != Light::default()
        && !same(now, &chosen.over(&found))
        && (same(now, &found) || same(now, &straight()))
}

/// Whether Windows took the curve asked.
pub fn taken(now: &[u16], asked: &[u16]) -> bool {
    same(now, asked)
}

pub fn to_text(curve: &[u16]) -> String {
    curve.iter().map(|value| format!("{value:04x}")).collect()
}

pub fn from_text(text: &str) -> Option<Vec<u16>> {
    if text.len() != SIZE * 4 || !text.is_ascii() {
        return None;
    }
    (0..SIZE)
        .map(|at| u16::from_str_radix(&text[at * 4..at * 4 + 4], 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(brightness: i32, contrast: i32, gamma: i32) -> Light {
        Light {
            brightness,
            contrast,
            gamma,
        }
    }

    #[test]
    fn every_light_is_one_windows_takes_and_can_be_read() {
        for brightness in [0, 25, 50, 75, 100] {
            for contrast in [0, 25, 50, 75, 100] {
                for gamma in [50, 80, 100, 150, 200] {
                    let curve = light(brightness, contrast, gamma).over(&straight());
                    for channel in curve.chunks(EACH) {
                        assert!(channel.is_sorted());
                        // White never gets darker than half, nor black
                        // lighter: the way back stays readable.
                        assert!(channel[255] >= 0x7000 && channel[0] <= 0x9000);
                        assert!(channel[255] - channel[0] >= 0x4000);
                        for (step, value) in channel.iter().enumerate() {
                            assert!((*value as i32 - step as i32 * 257).abs() <= FURTHEST);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn each_setting_goes_the_way_its_name_says() {
        let middle = |light: Light| light.over(&straight())[128];
        assert!(middle(light(60, 50, 100)) > middle(Light::default()));
        assert!(middle(light(50, 50, 130)) > middle(Light::default()));
        let steep = light(50, 70, 100).over(&straight());
        assert!(steep[60] < straight()[60] && steep[200] > straight()[200]);
    }

    #[test]
    fn a_calibration_is_kept_under_the_light_and_comes_back() {
        // Half the blue, as a warm calibration does.
        let mut warm = straight();
        warm[512..].iter_mut().for_each(|value| *value /= 2);
        assert_eq!(Light::default().over(&warm), warm);
        let chosen = light(60, 50, 100);
        let ours = chosen.over(&warm);
        assert!(ours[700] < ours[100 + 88]);
        assert_eq!(
            read(&ours, Some(warm.clone()), chosen),
            (warm.clone(), chosen)
        );
        // Another program's curve becomes the one to go over.
        let (found, now) = read(&warm, None, chosen);
        assert_eq!((found, now), (warm.clone(), Light::default()));
        assert!(forgotten(&warm, Some(warm.clone()), chosen));
        assert!(forgotten(&straight(), Some(warm.clone()), chosen));
        assert!(!forgotten(&ours, Some(warm.clone()), chosen));
        assert!(!forgotten(&warm, None, chosen));
        assert!(!forgotten(&warm, Some(warm.clone()), Light::default()));
    }

    #[test]
    fn a_curve_survives_its_text() {
        let curve = light(70, 40, 120).over(&straight());
        assert_eq!(from_text(&to_text(&curve)), Some(curve));
        assert_eq!(from_text("12"), None);
    }

    #[test]
    fn only_the_light_s_own_settings_make_it() {
        let saved = |part, value, light| Saved {
            id: "a".into(),
            part,
            value,
            light,
        };
        // AMD's driver has its own brightness: not ours too.
        let all = [
            saved(Part::Brightness, 90, false),
            saved(Part::Gamma, 120, true),
        ];
        assert_eq!(Light::saved(&all, "a"), light(50, 50, 120));
        assert_eq!(Light::saved(&all, "b"), Light::default());
        assert_eq!(Light::of(&light(1, 2, 60).levels()), light(1, 2, 60));
    }
}
