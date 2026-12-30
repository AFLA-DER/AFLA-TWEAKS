//! The lights of a keyboard, for the two families this app can talk to:
//! keyboards that VIA can set up (their firmware is QMK), and those inside
//! ASUS laptops; `asus_boards` has ASUS's other ones. The packets change only the lights.

use serde::{Deserialize, Serialize};

use crate::key_show::Drawn;

/// The part of a VIA keyboard that takes these packets.
pub const VIA_USAGE: (u16, u16) = (0xff60, 0x61);
/// The number of the report, always 0, and then its bytes.
pub const VIA_REPORT: usize = 33;
pub type Report = [u8; VIA_REPORT];

pub const ASUS: u16 = 0x0b05;
pub const ASUS_PAGE: u16 = 0xff31;
/// The number of the report that also holds the brightness.
pub const ASUS_ID: u8 = 0x5a;
pub const ASUS_REPORT: usize = 64;
/// Off, then three levels.
pub const ASUS_LEVELS: u8 = 4;

/// Which kind of lights a VIA keyboard has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Backlight = 1,
    RgbLight = 2,
    RgbMatrix = 3,
    LedMatrix = 5,
}

impl Channel {
    pub const ALL: [Channel; 4] = [
        Channel::RgbMatrix,
        Channel::LedMatrix,
        Channel::RgbLight,
        Channel::Backlight,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Value {
    /// 0 to 255.
    Brightness = 1,
    /// Its number; the names are the keyboard's own secret.
    Effect = 2,
    /// 0 to 255.
    Speed = 3,
    /// Hue and saturation, one byte each.
    Color = 4,
}

impl Value {
    pub const ALL: [Value; 4] = [Value::Brightness, Value::Effect, Value::Speed, Value::Color];

    /// Its name in the list of original values.
    pub fn key(self) -> &'static str {
        match self {
            Value::Brightness => "brightness",
            Value::Effect => "effect",
            Value::Speed => "speed",
            Value::Color => "color",
        }
    }

    pub fn from_key(key: &str) -> Option<Value> {
        Value::ALL.into_iter().find(|value| value.key() == key)
    }
}

const SET: u8 = 7;
const GET: u8 = 8;
const SAVE: u8 = 9;

pub(crate) fn report(bytes: &[u8]) -> Report {
    let mut report = [0; VIA_REPORT];
    report[1..1 + bytes.len()].copy_from_slice(bytes);
    report
}

/// The answer that begins with the first `count` bytes of what was sent.
pub(crate) fn echoed<'a>(
    sent: &Report,
    heard: &'a [u8],
    count: usize,
) -> Option<&'a [u8; VIA_REPORT]> {
    let heard: &Report = heard.first_chunk()?;
    (heard[1..=count] == sent[1..=count]).then_some(heard)
}

pub fn ask(channel: Channel, value: Value) -> Report {
    report(&[GET, channel as u8, value as u8])
}

pub fn tell(channel: Channel, value: Value, to: u16) -> Report {
    let [high, low] = to.to_be_bytes();
    match value {
        Value::Color => report(&[SET, channel as u8, value as u8, high, low]),
        _ => report(&[SET, channel as u8, value as u8, low]),
    }
}

/// Keeps the lights as they are when the keyboard is unplugged.
pub fn save(channel: Channel) -> Report {
    report(&[SAVE, channel as u8])
}

/// `None` when it is not the answer to `sent`; an error when the keyboard
/// doesn't have it.
pub fn answer(sent: &Report, heard: &[u8]) -> Option<Result<u16, ()>> {
    let heard: &Report = heard.first_chunk()?;
    if heard[2..4] != sent[2..4] {
        return None;
    }
    let color = sent[3] == Value::Color as u8;
    match heard[1] {
        0xff => Some(Err(())),
        command if command == sent[1] && color => {
            Some(Ok(u16::from_be_bytes([heard[4], heard[5]])))
        }
        command if command == sent[1] => Some(Ok(heard[4].into())),
        _ => None,
    }
}

/// The brightness of an ASUS keyboard, which never says the one it has.
pub fn asus_brightness(level: u8) -> [u8; ASUS_REPORT] {
    let mut report = [0; ASUS_REPORT];
    let level = level.min(ASUS_LEVELS - 1);
    report[..5].copy_from_slice(&[ASUS_ID, 0xba, 0xc5, 0xc4, level]);
    report
}

/// The number of the report that holds the effects.
pub const ASUS_EFFECTS_ID: u8 = 0x5d;

/// The effects of the ASUS keyboards, by the numbers a laptop knows them with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AsusEffect {
    #[default]
    Still = 0,
    Breathe = 1,
    Cycle = 2,
    Wave = 3,
    Stars = 4,
    Rain = 5,
    React = 6,
    Ripple = 8,
    Pulse = 10,
    /// These two only the keyboards sold by themselves have.
    Quicksand = 100,
    Current = 101,
}

impl AsusEffect {
    /// What every laptop with colors is expected to have.
    pub const LAPTOP: [AsusEffect; 5] = [
        AsusEffect::Still,
        AsusEffect::Breathe,
        AsusEffect::Cycle,
        AsusEffect::Wave,
        AsusEffect::Pulse,
    ];
    /// Those of the keyboards sold by themselves.
    pub const BOARDS: [AsusEffect; 10] = [
        AsusEffect::Still,
        AsusEffect::Breathe,
        AsusEffect::Cycle,
        AsusEffect::Wave,
        AsusEffect::React,
        AsusEffect::Ripple,
        AsusEffect::Stars,
        AsusEffect::Quicksand,
        AsusEffect::Current,
        AsusEffect::Rain,
    ];

    /// Whether it shows the chosen color; the others show them all.
    pub fn has_color(self) -> bool {
        !matches!(
            self,
            AsusEffect::Cycle | AsusEffect::Wave | AsusEffect::Ripple | AsusEffect::Quicksand
        )
    }

    pub fn has_speed(self) -> bool {
        !matches!(self, AsusEffect::Still | AsusEffect::Pulse)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AsusSpeed {
    Slow = 0xe1,
    #[default]
    Medium = 0xeb,
    Fast = 0xf5,
}

impl AsusSpeed {
    pub const ALL: [AsusSpeed; 3] = [AsusSpeed::Slow, AsusSpeed::Medium, AsusSpeed::Fast];
}

/// How an ASUS keyboard is lit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AsusGlow {
    pub effect: AsusEffect,
    /// The one the app draws in its place, only on a laptop: `effect` comes back
    /// after it.
    pub drawn: Option<Drawn>,
    /// Hue and saturation, as in `Value::Color`.
    pub color: u16,
    /// The other end of a gradient.
    pub second: u16,
    pub speed: AsusSpeed,
    /// One of `ASUS_LEVELS`. A laptop is told it by itself.
    pub level: u8,
}

impl Default for AsusGlow {
    fn default() -> Self {
        AsusGlow {
            effect: AsusEffect::Still,
            drawn: None,
            color: 0x00ff,
            second: 0xaaff,
            speed: AsusSpeed::Medium,
            level: ASUS_LEVELS - 1,
        }
    }
}

/// A whole packet about the effects.
pub(crate) fn asus_packet(bytes: &[u8]) -> [u8; ASUS_REPORT] {
    let mut packet = [0; ASUS_REPORT];
    packet[0] = ASUS_EFFECTS_ID;
    packet[1..1 + bytes.len()].copy_from_slice(bytes);
    packet
}

/// The effect, then the order to take it and the one to keep it.
pub fn asus_glow(glow: AsusGlow) -> [[u8; ASUS_REPORT]; 3] {
    let [red, green, blue] = rgb(glow.color);
    // The zero after the first number means the whole keyboard.
    let effect = [
        0xb3,
        0,
        glow.effect as u8,
        red,
        green,
        blue,
        glow.speed as u8,
    ];
    [&effect[..], &[0xb5], &[0xb4]].map(asus_packet)
}

/// Asks an ASUS laptop which kind of keyboard it has.
pub fn asus_ask_kind() -> [u8; ASUS_REPORT] {
    asus_packet(&[0x05, 0x20, 0x31, 0, 0x20])
}

/// Whether the keyboard has four zones. `None` for the answer to something else.
pub fn asus_zones(heard: &[u8; ASUS_REPORT]) -> Option<bool> {
    (heard[..4] == asus_ask_kind()[..4]).then_some(heard[9] == 2)
}

/// A full color given as hue and saturation, as 0xRRGGBB.
pub fn full_rgb(color: u16) -> u32 {
    let [red, green, blue] = rgb(color);
    u32::from_be_bytes([0, red, green, blue])
}

/// The hue and the saturation of 0xRRGGBB: how bright it is gets lost.
pub fn color_of_rgb(rgb: u32) -> u16 {
    let [_, red, green, blue] = rgb.to_be_bytes().map(f32::from);
    let most = red.max(green).max(blue);
    let far = most - red.min(green).min(blue);
    if far == 0. {
        return 0;
    }
    let turn = if most == red {
        ((green - blue) / far).rem_euclid(6.)
    } else if most == green {
        (blue - red) / far + 2.
    } else {
        (red - green) / far + 4.
    };
    let [hue, saturation] = [turn / 6., far / most].map(|part| (part * 255.).round() as u8);
    u16::from_be_bytes([hue, saturation])
}

/// Red, green and blue of a full color given as hue and saturation.
pub(crate) fn rgb(color: u16) -> [u8; 3] {
    let [hue, saturation] = color.to_be_bytes().map(|one| f32::from(one) / 255.);
    [5., 3., 1.].map(|from| {
        let at = (from + hue * 6.) % 6.;
        let taken = at.min(4. - at).clamp(0., 1.);
        ((1. - saturation * taken) * 255.).round() as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_light_is_read_as_it_was_said() {
        for (value, to) in [(Value::Brightness, 200), (Value::Color, 0x55ff)] {
            let sent = tell(Channel::RgbMatrix, value, to);
            assert_eq!(sent[..4], [0, 7, 3, value as u8]);
            assert_eq!(answer(&sent, &sent), Some(Ok(to)));
        }
        let sent = ask(Channel::Backlight, Value::Brightness);
        let mut heard = sent;
        heard[1] = 0xff;
        assert_eq!(answer(&sent, &heard), Some(Err(())));
        // The answer to something else, and one cut short.
        assert_eq!(answer(&sent, &ask(Channel::Backlight, Value::Effect)), None);
        assert_eq!(answer(&sent, &heard[..8]), None);
    }

    #[test]
    fn asus_levels_stay_in_their_place() {
        assert_eq!(asus_brightness(2)[..5], [0x5a, 0xba, 0xc5, 0xc4, 2]);
        assert_eq!(asus_brightness(9)[4], 3);
    }

    #[test]
    fn an_asus_effect_is_told_then_taken_then_kept() {
        let glow = AsusGlow {
            effect: AsusEffect::Breathe,
            color: 0x55ff,
            speed: AsusSpeed::Fast,
            // What the app draws is not for the keyboard to know.
            drawn: Some(Drawn::Heat),
            ..Default::default()
        };
        let [effect, take, keep] = asus_glow(glow);
        assert_eq!(effect[..9], [0x5d, 0xb3, 0, 1, 0, 255, 0, 0xf5, 0]);
        assert_eq!(
            (take[..3].to_vec(), keep[..3].to_vec()),
            (vec![0x5d, 0xb5, 0], vec![0x5d, 0xb4, 0])
        );
    }

    #[test]
    fn an_asus_laptop_says_whether_it_has_zones() {
        let mut heard = asus_ask_kind();
        assert_eq!(heard[..7], [0x5d, 5, 0x20, 0x31, 0, 0x20, 0]);
        assert_eq!(asus_zones(&heard), Some(false));
        heard[9] = 2;
        assert_eq!(asus_zones(&heard), Some(true));
        heard[1] = 0xb3;
        assert_eq!(asus_zones(&heard), None);
    }

    #[test]
    fn a_color_becomes_red_green_and_blue() {
        for (color, wanted) in [
            (0x00ff, [255, 0, 0]),
            (0x55ff, [0, 255, 0]),
            (0xaaff, [0, 0, 255]),
            (0x0000, [255, 255, 255]),
            (0xffff, [255, 0, 0]),
        ] {
            assert_eq!(rgb(color), wanted, "{color:04x}");
        }
        let [red, green, blue] = rgb(0x2bff);
        assert!(red > 250 && green > 250 && blue == 0, "yellow");
        for color in [0x00ff, 0x12ff, 0x28ff, 0x55ff, 0x80ff, 0xaaff, 0xc4ff, 0] {
            assert_eq!(color_of_rgb(full_rgb(color)), color, "{color:04x}");
        }
        assert_eq!(
            (full_rgb(0x55ff), color_of_rgb(0x20_0000)),
            (0xff00, 0x00ff)
        );
    }

    #[test]
    fn every_value_has_its_name() {
        for value in Value::ALL {
            assert_eq!(Value::from_key(value.key()), Some(value));
        }
    }
}
