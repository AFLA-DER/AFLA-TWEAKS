//! The effects the app draws by itself on the keyboard inside an ASUS laptop:
//! which color each part of it has, and how often it may change. They are sent
//! as still colors and never kept by the keyboard, which has its own effect
//! back when they end.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::key_lights::{ASUS_REPORT, AsusGlow, asus_packet, rgb};

/// The parts of a keyboard with zones, from the left.
pub const ZONES: usize = 4;
pub type Rgb = [u8; 3];
/// The color of each zone; a keyboard without them shows what they have in
/// common.
pub type Frame = [Rgb; ZONES];

/// Nothing drawn here changes sooner than this after the last change. A flash
/// is two changes, there and back: at most 6 changes in any second are at most
/// the 3 flashes that are safe for who is photosensitive (WCAG 2.3.1).
pub const STEP: Duration = Duration::from_millis(170);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drawn {
    /// How hot the processor is.
    Heat,
    /// Which graphics cards the laptop has on.
    Cards,
    /// The colors of the screen.
    Ambient,
    /// The laptop's charge.
    Battery,
    /// Each zone follows a part of the sound, from the bass.
    Spectrum,
    /// The chosen color follows how loud the sound is.
    Beat,
    /// From one color to another.
    Gradient,
    /// One zone after the other.
    Zones,
}

impl Drawn {
    pub const ALL: [Drawn; 8] = [
        Drawn::Heat,
        Drawn::Cards,
        Drawn::Ambient,
        Drawn::Battery,
        Drawn::Spectrum,
        Drawn::Beat,
        Drawn::Gradient,
        Drawn::Zones,
    ];

    /// Whether it shows the chosen color.
    pub fn has_color(self) -> bool {
        matches!(self, Drawn::Beat | Drawn::Gradient)
    }

    /// Whether its light goes up and down with the sound.
    pub fn flashes(self) -> bool {
        matches!(self, Drawn::Spectrum | Drawn::Beat)
    }

    /// How long until it is worth looking again.
    pub fn every(self) -> Duration {
        match self {
            Drawn::Heat => Duration::from_secs(2),
            Drawn::Cards | Drawn::Battery => Duration::from_secs(5),
            _ => STEP,
        }
    }
}

/// What draws the effects needs to know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Show {
    pub glow: Option<AsusGlow>,
    /// The user lets the app read the temperature of each core.
    pub cores: bool,
}

impl Show {
    pub fn drawn(&self) -> Option<Drawn> {
        self.glow?.drawn
    }
}

/// Lets a change through only when `STEP` has passed since the last one.
#[derive(Default)]
pub struct Pace(Option<Duration>);

impl Pace {
    pub fn ready(&mut self, now: Duration) -> bool {
        let ready = self.0.is_none_or(|last| now >= last + STEP);
        if ready {
            self.0 = Some(now);
        }
        ready
    }
}

/// The packets that show a frame: a still color for each zone, then the order
/// to take them. Never the one to keep them, or the keyboard's memory would
/// wear out.
pub fn packets(frame: &Frame, zones: bool) -> Vec<[u8; ASUS_REPORT]> {
    let still =
        |zone: u8, [red, green, blue]: Rgb| asus_packet(&[0xb3, zone, 0, red, green, blue, 0xeb]);
    let mut all: Vec<_> = if zones {
        (1..)
            .zip(frame)
            .map(|(zone, color)| still(zone, *color))
            .collect()
    } else {
        let sum = |part: usize| {
            frame
                .iter()
                .map(|color| usize::from(color[part]))
                .sum::<usize>()
        };
        vec![still(0, [0, 1, 2].map(|part| (sum(part) / ZONES) as u8))]
    };
    all.push(asus_packet(&[0xb5]));
    all
}

/// A full color between red (0) and blue (1), through yellow and green.
fn warm_to_cold(part: f64) -> Rgb {
    const BLUE: f64 = 170.;
    rgb(u16::from_be_bytes([(part.clamp(0., 1.) * BLUE) as u8, 255]))
}

/// Blue up to 40 degrees, red from 90. White when the PC doesn't say it.
pub fn heat(degrees: Option<f64>) -> Rgb {
    degrees.map_or([255; 3], |degrees| warm_to_cold((90. - degrees) / 50.))
}

/// Green when full, red when empty. White without a battery.
pub fn charge(percent: Option<u8>) -> Rgb {
    percent.map_or([255; 3], |percent| warm_to_cold(f64::from(percent) / 200.))
}

/// Green: only the integrated card. Yellow: both. Red: only the dedicated one.
pub fn cards(integrated: bool, dedicated: bool) -> Rgb {
    match (integrated, dedicated) {
        (true, true) => [255, 255, 0],
        (false, true) => [255, 0, 0],
        _ => [0, 255, 0],
    }
}

fn mix(from: Rgb, to: Rgb, part: f32) -> Rgb {
    [0, 1, 2].map(|at| {
        let [from, to] = [from[at], to[at]].map(f32::from);
        (from + (to - from) * part).round() as u8
    })
}

/// One color at each end; without zones, slowly from one to the other and back.
pub fn gradient(glow: AsusGlow, zones: bool, now: Duration) -> Frame {
    const THERE: f32 = 6.;
    let [from, to] = [glow.color, glow.second].map(rgb);
    std::array::from_fn(|zone| {
        let part = if zones {
            zone as f32 / (ZONES - 1) as f32
        } else {
            let turn = (now.as_secs_f32() / THERE) % 2.;
            turn.min(2. - turn)
        };
        mix(from, to, part)
    })
}

/// One zone is white, a second each.
pub fn one_zone(now: Duration) -> Frame {
    let lit = now.as_secs() as usize % ZONES;
    std::array::from_fn(|zone| [if zone == lit { 255 } else { 0 }; 3])
}

/// The colors of a picture of the screen (blue, green, red and a byte more for
/// each pixel), halfway from the ones shown before. Vivid pixels count more:
/// a plain average is almost always gray.
pub fn screen(pixels: &[u8], width: usize, before: &Frame) -> Frame {
    let mut sums = [[0u32; 4]; ZONES];
    for (at, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
        let [blue, green, red] = [pixel[0], pixel[1], pixel[2]];
        let vivid = red.max(green).max(blue) - red.min(green).min(blue);
        let weight = 16 + u32::from(vivid);
        let sum = &mut sums[at % width * ZONES / width];
        for (sum, part) in sum.iter_mut().zip([red, green, blue]) {
            *sum += u32::from(part) * weight;
        }
        sum[3] += weight;
    }
    std::array::from_fn(|zone| {
        let [red, green, blue, weight] = sums[zone];
        let now = [red, green, blue].map(|sum| (sum / weight.max(1)) as u8);
        mix(before[zone], now, 0.5)
    })
}

/// Hears how strong each part of the sound is, from the bass.
#[derive(Default)]
pub struct Ear {
    low: [f32; ZONES - 1],
    /// The strongest part lately: the levels are measured against it.
    most: f32,
    levels: [f32; ZONES],
}

impl Ear {
    /// The levels, 0 to 1, after these samples: they rise at once and fall
    /// little by little.
    pub fn hear(&mut self, samples: &[f32], rate: u32) -> [f32; ZONES] {
        /// Where a part ends and the next begins, in hertz.
        const EDGES: [f32; ZONES - 1] = [150., 600., 2500.];
        /// Below this it is as good as silence.
        const QUIET: f32 = 0.005;
        /// Music is weaker the higher it goes.
        const LIFT: [f32; ZONES] = [1., 1.2, 1.6, 2.5];
        let pass = EDGES.map(|edge| 1. - (-std::f32::consts::TAU * edge / rate as f32).exp());
        let mut sums = [0f32; ZONES];
        for sample in samples {
            let mut under = 0.;
            for (at, pass) in pass.into_iter().enumerate() {
                self.low[at] += pass * (sample - self.low[at]);
                sums[at] += (self.low[at] - under).powi(2);
                under = self.low[at];
            }
            sums[ZONES - 1] += (sample - under).powi(2);
        }
        let count = samples.len().max(1) as f32;
        let strong: [f32; ZONES] = std::array::from_fn(|at| (sums[at] / count).sqrt() * LIFT[at]);
        self.most = (strong.into_iter()).fold((self.most * 0.99).max(QUIET), f32::max);
        for (level, strong) in self.levels.iter_mut().zip(strong) {
            let now = if strong < QUIET {
                0.
            } else {
                strong / self.most
            };
            *level = now.max(*level * 0.6);
        }
        self.levels
    }
}

/// Bass in red, then green, light blue and purple. Without zones they add up.
pub fn spectrum(levels: [f32; ZONES], zones: bool) -> Frame {
    const COLORS: [u16; ZONES] = [0x00ff, 0x55ff, 0x80ff, 0xc4ff];
    let frame = std::array::from_fn(|zone| mix([0; 3], rgb(COLORS[zone]), levels[zone]));
    if zones {
        return frame;
    }
    let sum = |part| {
        frame
            .iter()
            .fold(0u8, |sum, one: &Rgb| sum.saturating_add(one[part]))
    };
    [[sum(0), sum(1), sum(2)]; ZONES]
}

/// The chosen color, never all dark.
pub fn beat(levels: [f32; ZONES], color: u16) -> Frame {
    let loud = levels.iter().sum::<f32>() / ZONES as f32;
    [mix([0; 3], rgb(color), 0.1 + loud * 0.9); ZONES]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// However often it is asked, and whatever the moment: black and white in
    /// turn are the worst that can be drawn.
    #[test]
    fn nothing_flashes_more_than_three_times_in_a_second() {
        for ask_every in [1, 7, 33, 100, 169, 170, 171, 400] {
            let mut pace = Pace::default();
            let changes: Vec<u64> = (0..20_000)
                .step_by(ask_every)
                .filter(|now| pace.ready(Duration::from_millis(*now)))
                .collect();
            assert!(changes.len() > 40);
            for from in &changes {
                let second = from..&(from + 1000);
                let count = changes.iter().filter(|now| second.contains(now)).count();
                assert!(
                    count / 2 <= 3,
                    "{count} changes, asked every {ask_every} ms"
                );
            }
        }
    }

    #[test]
    fn a_frame_is_shown_but_never_kept() {
        let frame = [[1, 2, 3], [4, 5, 6], [7, 8, 9], [40, 80, 120]];
        let sent = packets(&frame, true);
        assert_eq!(sent.len(), 5);
        assert_eq!(sent[0][..9], [0x5d, 0xb3, 1, 0, 1, 2, 3, 0xeb, 0]);
        assert_eq!(sent[3][..8], [0x5d, 0xb3, 4, 0, 40, 80, 120, 0xeb]);
        assert_eq!(sent[4][..3], [0x5d, 0xb5, 0]);
        let whole = packets(&frame, false);
        assert_eq!(whole.len(), 2);
        assert_eq!(whole[0][..8], [0x5d, 0xb3, 0, 0, 13, 23, 34, 0xeb]);
        assert!(sent.iter().chain(&whole).all(|packet| packet[1] != 0xb4));
    }

    #[test]
    fn heat_and_charge_have_their_colors() {
        let (red, green, blue) = ([255, 0, 0], [0, 255, 0], [0, 0, 255]);
        assert_eq!(
            [heat(Some(20.)), heat(Some(65.)), heat(Some(99.))],
            [blue, green, red]
        );
        assert_eq!([charge(Some(100)), charge(Some(0))], [green, red]);
        assert_eq!([heat(None), charge(None)], [[255; 3]; 2]);
    }

    #[test]
    fn a_gradient_goes_from_one_color_to_the_other() {
        let glow = AsusGlow {
            color: 0x00ff,
            second: 0xaaff,
            ..Default::default()
        };
        let still = gradient(glow, true, Duration::from_secs(5));
        assert_eq!((still[0], still[3]), ([255, 0, 0], [0, 0, 255]));
        assert_eq!(still[1], [170, 0, 85]);
        for (second, wanted) in [(0, [255, 0, 0]), (6, [0, 0, 255]), (12, [255, 0, 0])] {
            let whole = gradient(glow, false, Duration::from_secs(second));
            assert_eq!(whole, [wanted; ZONES], "{second} s");
        }
    }

    #[test]
    fn each_zone_has_its_part_of_the_screen() {
        // Red on the left half, black elsewhere, on two lines.
        let line: Vec<u8> = (0..8)
            .flat_map(|x| [0, 0, if x < 4 { 255 } else { 0 }, 0])
            .collect();
        let shown = screen(&line.repeat(2), 8, &[[0; 3]; ZONES]);
        assert_eq!(shown, [[128, 0, 0], [128, 0, 0], [0; 3], [0; 3]]);
        assert_eq!(screen(&[], 8, &shown)[0], [64, 0, 0]);
    }

    #[test]
    fn the_sound_goes_to_the_zone_of_its_height() {
        let rate = 48_000;
        for (hertz, zone) in [(60., 0), (300., 1), (1200., 2), (8000., 3)] {
            let samples: Vec<f32> = (0..rate / 6)
                .map(|at| (std::f32::consts::TAU * hertz * at as f32 / rate as f32).sin() * 0.5)
                .collect();
            let mut ear = Ear::default();
            let levels = ear.hear(&samples, rate);
            assert_eq!(
                levels.iter().position(|level| *level == 1.),
                Some(zone),
                "{hertz} Hz: {levels:?}"
            );
            // Then silence.
            let levels = (0..20).fold([1.; ZONES], |_, _| ear.hear(&[], rate));
            assert!(levels.iter().all(|level| *level < 0.01));
        }
    }

    #[test]
    fn one_zone_at_a_time_is_lit() {
        let lit = |second| one_zone(Duration::from_secs(second)).map(|color| color[0] > 0);
        assert_eq!(lit(0), [true, false, false, false]);
        assert_eq!(lit(7), [false, false, false, true]);
    }
}
