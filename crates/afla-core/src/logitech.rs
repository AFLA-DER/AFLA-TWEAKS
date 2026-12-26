//! How Logitech's mice are asked about their settings: "HID++ 2.0", which
//! nearly all of them have spoken since 2012. A mouse says by itself what it
//! can do: each ability has a number of its own, and the mouse says at which
//! place of its list it keeps it.

use crate::mouse::Battery;

pub const VENDOR: u16 = 0x046d;
pub const MESSAGE: usize = 20;
/// The device is this one when it has no receiver; behind one, 1 to 6.
pub const DIRECT: u8 = 0xff;
/// Tells our questions from those of other programs.
const OURS: u8 = 0x8;

/// The abilities, by their number.
pub const NAME: u16 = 0x0005;
pub const BATTERY: u16 = 0x1000;
pub const BATTERY_NEW: u16 = 0x1004;
pub const DPI: u16 = 0x2201;
pub const DPI_NEW: u16 = 0x2202;
pub const RATE: u16 = 0x8060;
pub const RATE_NEW: u16 = 0x8061;
/// The settings kept inside the mouse.
pub const ONBOARD: u16 = 0x8100;

pub type Message = [u8; MESSAGE];
/// The bytes of an answer.
pub type Told = [u8; 16];

/// Asks for function `function` of the ability at `place`; at place 0 there
/// is always the list of the others.
pub fn message(device: u8, place: u8, function: u8, rest: &[u8]) -> Message {
    let mut bytes = [0; MESSAGE];
    bytes[..4].copy_from_slice(&[0x11, device, place, function << 4 | OURS]);
    bytes[4..4 + rest.len()].copy_from_slice(rest);
    bytes
}

/// `None` when it is not the answer to `sent`; an error when the mouse
/// refuses.
pub fn answer(sent: &Message, heard: &[u8]) -> Option<Result<Told, u8>> {
    let heard: &Message = heard.first_chunk()?;
    if heard[1] != sent[1] {
        None
    } else if heard[2..4] == sent[2..4] {
        Some(Ok(*heard.last_chunk()?))
    } else if matches!(heard[2], 0xff | 0x8f) && heard[3..5] == sent[2..4] {
        Some(Err(heard[5]))
    } else {
        None
    }
}

/// What a mouse answers when asked its kind.
pub const MOUSE: u8 = 3;

/// The two batteries put the charge in different places.
pub fn told_battery(which: u16, told: &Told) -> Option<Battery> {
    (1..=100).contains(&told[0]).then_some(Battery {
        percent: told[0],
        // Charging, slowly or nearly done.
        charging: matches!(told[2], 1 | 2) || (which == BATTERY && matches!(told[2], 3 | 4)),
    })
}

/// The lowest and the highest DPI of a list where a number above 0xe000 is
/// the step between its neighbors.
pub fn range(list: &[u16]) -> Option<(u16, u16)> {
    const STEP: u16 = 0xe000;
    let values = || (list.iter().copied()).filter(|one| (1..STEP).contains(one));
    Some((values().min()?, values().max()?))
}

/// The big-endian numbers of a list, which ends with a zero.
pub fn numbers(bytes: &[u8]) -> Vec<u16> {
    (bytes.as_chunks::<2>().0.iter())
        .map(|pair| u16::from_be_bytes(*pair))
        .take_while(|one| *one != 0)
        .collect()
}

const FAST: [u16; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];

/// The polling rates a mouse has, lowest first.
pub fn rates(which: u16, told: &Told) -> Vec<u16> {
    if which == RATE {
        // One bit for each thousandth of a second between two signals.
        return ([8, 4, 2, 1].into_iter())
            .filter(|every| told[0] >> (every - 1) & 1 != 0)
            .map(|every| 1000 / every)
            .collect();
    }
    let has = u16::from_be_bytes([told[0], told[1]]);
    (FAST.into_iter().enumerate())
        .filter(|(place, _)| has >> place & 1 != 0)
        .map(|(_, rate)| rate)
        .collect()
}

pub fn told_rate(which: u16, told: &Told) -> Option<u16> {
    match (which, told[0]) {
        (RATE, every @ (1 | 2 | 4 | 8)) => Some(1000 / u16::from(every)),
        (RATE, _) => None,
        (_, place) => FAST.get(usize::from(place)).copied(),
    }
}

/// The byte that stands for a polling rate.
pub fn rate(which: u16, rate: u16) -> Option<u8> {
    let place = FAST.iter().position(|one| *one == rate)?;
    match which {
        RATE => (rate <= 1000).then(|| (1000 / rate) as u8),
        _ => Some(place as u8),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(bytes: &[u8]) -> Told {
        let mut told = [0; 16];
        told[..bytes.len()].copy_from_slice(bytes);
        told
    }

    #[test]
    fn an_answer_is_told_from_the_others() {
        let sent = message(1, 0, 0, &DPI.to_be_bytes());
        assert_eq!(sent[..6], [0x11, 1, 0, 0x08, 0x22, 0x01]);
        let mut heard = sent;
        heard[4] = 9;
        assert_eq!(answer(&sent, &heard).unwrap().unwrap()[0], 9);
        // Another program's question, another device, a movement.
        heard[3] = 0x01;
        assert_eq!(answer(&sent, &heard), None);
        assert_eq!(answer(&sent, &message(2, 0, 0, &[])), None);
        assert_eq!(answer(&sent, &[0x11, 1]), None);
        let mut refused = message(1, 0xff, 0, &[0x08, 5]);
        refused[3] = 0;
        assert_eq!(answer(&sent, &refused), Some(Err(5)));
    }

    #[test]
    fn what_a_mouse_says_is_read() {
        let list = numbers(&[0, 200, 0xe0, 50, 0x64, 0, 0, 0, 1]);
        assert_eq!(list, [200, 0xe032, 25_600]);
        assert_eq!(range(&list), Some((200, 25_600)));
        assert_eq!(range(&[]), None);
        let battery = told_battery(BATTERY_NEW, &told(&[80, 4, 0])).unwrap();
        assert_eq!((battery.percent, battery.charging), (80, false));
        assert!(told_battery(BATTERY, &told(&[80, 50, 1])).unwrap().charging);
        assert_eq!(told_battery(BATTERY, &told(&[0])), None);
    }

    #[test]
    fn a_rate_is_read_as_it_was_said() {
        assert_eq!(rates(RATE, &told(&[0b1000_1011])), [125, 250, 500, 1000]);
        assert_eq!(rates(RATE_NEW, &told(&[0, 0b100_1000])), [1000, 8000]);
        for which in [RATE, RATE_NEW] {
            for one in FAST {
                let Some(byte) = rate(which, one) else {
                    assert!(which == RATE && one > 1000);
                    continue;
                };
                assert_eq!(told_rate(which, &told(&[byte])), Some(one));
            }
        }
        assert_eq!(rate(RATE_NEW, 333), None);
        assert_eq!(told_rate(RATE, &told(&[0])), None);
    }
}
