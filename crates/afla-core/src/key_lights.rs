//! The lights of a keyboard, for the two families this app can talk to:
//! keyboards that VIA can set up (their firmware is QMK), and those inside
//! ASUS laptops. The packets change only the lights.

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

fn report(bytes: &[u8]) -> Report {
    let mut report = [0; VIA_REPORT];
    report[1..1 + bytes.len()].copy_from_slice(bytes);
    report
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
    fn every_value_has_its_name() {
        for value in Value::ALL {
            assert_eq!(Value::from_key(value.key()), Some(value));
        }
    }
}
