//! The whole keyboard for the Linux desktop: which key each one is there, and
//! what of the keys heard goes to it.

use std::collections::{BTreeSet, VecDeque};
use std::time::Duration;

use crate::input::{EXTENDED, Key, PAUSE};

/// Linux answers each key. Without an answer for this long it is stuck, and
/// the keyboard goes back to Windows.
pub const LONGEST: Duration = Duration::from_millis(500);

const CTRL: [u16; 2] = [29, 97];
const ALT: [u16; 2] = [56, 100];
const ENTER: [u16; 2] = [28, 96];
/// Del, and the one of the number pad.
const DEL: [u16; 2] = [111, 83];

/// The key as Linux calls it (`input-event-codes.h`). None for those that turn
/// the PC off or put it to sleep, and for those Linux has no name for.
pub fn code(key: Key) -> Option<u16> {
    if key == PAUSE {
        return Some(119);
    }
    let Some(place) = key.checked_sub(EXTENDED) else {
        return Some(match key {
            // Up to F12 the two count the same way.
            0x01..=0x53 | 0x56..=0x58 => key,
            // Alt + Print Screen.
            0x54 => 99,
            0x59 => 117,
            // F13 to F23, and F24.
            0x64..=0x6e => key - 0x64 + 183,
            0x76 => 194,
            // The keys of Japanese, Korean and Brazilian keyboards.
            0x70 => 93,
            0x71 => 123,
            0x72 => 122,
            0x73 => 89,
            0x79 => 92,
            0x7b => 94,
            0x7d => 124,
            0x7e => 121,
            _ => return None,
        });
    };
    Some(match place {
        0x1c => 96,
        0x1d => 97,
        0x35 => 98,
        0x37 => 99,
        0x38 => 100,
        0x46 => 119,
        // Home, the arrows, the pages, Ins and Del.
        0x47..=0x49 => place - 0x47 + 102,
        0x4b => 105,
        0x4d => 106,
        0x4f..=0x53 => place - 0x4f + 107,
        // The two Windows keys and the menu one.
        0x5b..=0x5d => place - 0x5b + 125,
        // Media: previous, next, mute, calculator, play, stop, volume.
        0x10 => 165,
        0x19 => 163,
        0x20 => 113,
        0x21 => 140,
        0x22 => 164,
        0x24 => 166,
        0x2e => 114,
        0x30 => 115,
        // Browser: home, search, favorites, refresh, stop, forward, back.
        0x32 => 172,
        0x65 => 217,
        0x66 => 156,
        0x67 => 173,
        0x68 => 128,
        0x69 => 159,
        0x6a => 158,
        // This PC, mail, music.
        0x6b => 157,
        0x6c => 155,
        0x6d => 226,
        _ => return None,
    })
}

/// What becomes of a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    /// To Linux: its code there, and whether it goes down.
    There(u16, bool),
    /// Ctrl + Alt + Enter: the keyboard goes back to Windows.
    Back,
}

/// The keys down in Linux, and since when each one waits for its answer.
#[derive(Debug, Default)]
pub struct Typing {
    down: BTreeSet<u16>,
    waits: VecDeque<Duration>,
}

impl Typing {
    /// Only what changes goes there: Linux repeats a key held down by itself.
    pub fn hear(&mut self, key: Key, down: bool, now: Duration) -> Option<Goes> {
        let code = code(key)?;
        let changed = if down {
            let held = |keys: [u16; 2]| keys.iter().any(|key| self.down.contains(key));
            if held(CTRL) && held(ALT) {
                if ENTER.contains(&code) {
                    return Some(Goes::Back);
                }
                // Ctrl + Alt + Del is Windows' own.
                if DEL.contains(&code) {
                    return None;
                }
            }
            self.down.insert(code)
        } else {
            self.down.remove(&code)
        };
        if !changed {
            return None;
        }
        self.waits.push_back(now);
        Some(Goes::There(code, down))
    }

    /// Linux let go of every key: their releases have nowhere to go.
    pub fn let_go(&mut self) {
        self.down.clear();
    }

    pub fn answered(&mut self) {
        self.waits.pop_front();
    }

    pub fn stuck(&self, now: Duration) -> bool {
        (self.waits.front()).is_some_and(|since| now.saturating_sub(*since) > LONGEST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const T: Duration = Duration::ZERO;

    #[test]
    fn each_key_has_its_name_in_linux() {
        for (key, name) in [
            (0x01, 1),              // Esc
            (0x1e, 30),             // A
            (0x45, 69),             // Num Lock
            (0x56, 86),             // < beside the left Shift
            (0x58, 88),             // F12
            (0x64, 183),            // F13
            (0x6e, 193),            // F23
            (0x76, 194),            // F24
            (PAUSE, 119),           // Pause
            (0x37, 55),             // * of the number pad
            (0x37 | EXTENDED, 99),  // Print Screen
            (0x1c | EXTENDED, 96),  // Enter of the number pad
            (0x38 | EXTENDED, 100), // AltGr
            (0x47 | EXTENDED, 102), // Home
            (0x48 | EXTENDED, 103), // Up
            (0x49 | EXTENDED, 104), // Page Up
            (0x4b | EXTENDED, 105), // Left
            (0x4d | EXTENDED, 106), // Right
            (0x4f | EXTENDED, 107), // End
            (0x50 | EXTENDED, 108), // Down
            (0x51 | EXTENDED, 109), // Page Down
            (0x52 | EXTENDED, 110), // Ins
            (0x53 | EXTENDED, 111), // Del
            (0x5b | EXTENDED, 125), // Windows
            (0x5c | EXTENDED, 126), // right Windows
            (0x5d | EXTENDED, 127), // menu
            (0x20 | EXTENDED, 113), // mute
            (0x22 | EXTENDED, 164), // play
            (0x30 | EXTENDED, 115), // volume up
        ] {
            assert_eq!(code(key), Some(name), "{key:#x}");
        }
        // Off, sleep and wake up stay with the PC.
        for key in [0x5e, 0x5f, 0x63] {
            assert_eq!(code(key | EXTENDED), None);
        }
    }

    /// The display has room for 255 keys, 8 of them before the first.
    #[test]
    fn every_key_fits_and_none_is_another() {
        let mut all: Vec<u16> = (0..0x200).filter_map(code).collect();
        assert!(all.iter().all(|code| (1..=247).contains(code)));
        all.sort();
        let twice: Vec<u16> = (all.windows(2))
            .filter(|two| two[0] == two[1])
            .map(|two| two[0])
            .collect();
        // Print Screen, which has another place with Alt.
        assert_eq!(twice, [99]);
    }

    #[test]
    fn a_key_goes_there_once_and_comes_back_up() {
        let mut typing = Typing::default();
        let windows = 0x5b | EXTENDED;
        assert_eq!(typing.hear(windows, true, T), Some(Goes::There(125, true)));
        assert_eq!(typing.hear(windows, true, T), None);
        assert_eq!(
            typing.hear(windows, false, T),
            Some(Goes::There(125, false))
        );
        assert_eq!(typing.hear(windows, false, T), None);
    }

    #[test]
    fn only_ctrl_alt_enter_comes_back() {
        for (ctrl, alt, enter) in [(0x1d, 0x38, 0x1c), (0x11d, 0x138, 0x11c)] {
            let mut typing = Typing::default();
            assert_ne!(typing.hear(enter, true, T), Some(Goes::Back));
            typing.hear(enter, false, T);
            typing.hear(alt, true, T);
            assert_ne!(typing.hear(enter, true, T), Some(Goes::Back));
            typing.hear(enter, false, T);
            typing.hear(ctrl, true, T);
            assert_eq!(typing.hear(enter, true, T), Some(Goes::Back));
        }
    }

    #[test]
    fn ctrl_alt_del_stays_with_windows() {
        for del in [0x153, 0x53] {
            let mut typing = Typing::default();
            typing.hear(0x1d, true, T);
            typing.hear(0x38, true, T);
            assert_eq!(typing.hear(del, true, T), None);
            assert_eq!(typing.hear(del, false, T), None);
        }
        assert!(Typing::default().hear(0x153, true, T).is_some());
    }

    /// The window was behind another: what was held is already up there.
    #[test]
    fn what_was_let_go_of_is_not_released_twice() {
        let mut typing = Typing::default();
        typing.hear(0x1d, true, T);
        typing.hear(0x38, true, T);
        typing.let_go();
        assert_eq!(typing.hear(0x1d, false, T), None);
        // Nor does it count for the shortcut.
        assert_eq!(typing.hear(0x1c, true, T), Some(Goes::There(28, true)));
    }

    #[test]
    fn without_an_answer_for_half_a_second_it_is_stuck() {
        let at = Duration::from_millis;
        let mut typing = Typing::default();
        assert!(!typing.stuck(at(9000)));
        typing.hear(0x1e, true, at(100));
        typing.hear(0x1e, false, at(400));
        assert!(!typing.stuck(at(600)));
        assert!(typing.stuck(at(601)));
        // The answer to the first; the second still waits.
        typing.answered();
        assert!(!typing.stuck(at(900)));
        assert!(typing.stuck(at(901)));
        typing.answered();
        assert!(!typing.stuck(at(9000)));
    }
}
