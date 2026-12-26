//! The Keyboard and mouse page: what the tests count, how the keyboard is
//! drawn and what a macro holds. Listening, settings and playing are in
//! `afla_system::input`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// A key by its place on the keyboard (scan code), the same in every
/// language. `EXTENDED` marks the ones Windows sends with an E0 in front.
pub type Key = u16;
pub const EXTENDED: Key = 0x100;
/// Its code has an E1 in front, the only one.
pub const PAUSE: Key = 0x21d;
pub const ESC: Key = 0x01;
/// How long Esc is held to end a test from the keyboard.
pub const HOLD: Duration = Duration::from_millis(1500);

/// A press this soon after the release is the switch bouncing, not a finger.
pub const BOUNCE: Duration = Duration::from_millis(40);
/// A wheel step the other way this soon is the wheel skipping back.
const WHEEL_BACK: Duration = Duration::from_millis(60);
/// Without movement for this long, the count of the rate starts over.
const STILL: Duration = Duration::from_millis(60);
const RATE_OVER: Duration = Duration::from_secs(1);
const RATE_AT_LEAST: Duration = Duration::from_millis(500);

/// What a test hears. `Lost`: the window is no longer in front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Key {
        key: Key,
        down: bool,
    },
    /// 0 left, 1 right, 2 wheel, 3 back, 4 forward.
    Button {
        button: usize,
        down: bool,
    },
    /// Up or away from the user is positive.
    Wheel(i16),
    /// The mouse it comes from: two are never counted together.
    Move(isize),
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: Duration,
    pub what: What,
}

/// Presses and releases of one switch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Switch {
    pub presses: u32,
    /// Presses right after a release: the switch is wearing out.
    pub bounces: u32,
    released: Option<Duration>,
}

impl Switch {
    fn press(&mut self, at: Duration) {
        self.presses += 1;
        if self
            .released
            .is_some_and(|last| at.saturating_sub(last) < BOUNCE)
        {
            self.bounces += 1;
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyTest {
    pub held: BTreeSet<Key>,
    pub keys: BTreeMap<Key, Switch>,
    /// The most keys down together.
    pub together: usize,
    /// Since when Esc is down.
    esc: Option<Duration>,
}

impl KeyTest {
    pub fn hear(&mut self, event: Event) {
        match event.what {
            What::Key { key, down: true } => {
                // A key held down repeats: that is not a press.
                if self.held.insert(key) {
                    self.keys.entry(key).or_default().press(event.at);
                    self.together = self.together.max(self.held.len());
                    self.esc = (key == ESC).then_some(event.at);
                }
            }
            What::Key { key, down: false } => {
                self.held.remove(&key);
                if let Some(switch) = self.keys.get_mut(&key) {
                    switch.released = Some(event.at);
                }
                if key == ESC {
                    self.esc = None;
                }
            }
            // The releases go to the other window: nothing stays down here.
            What::Lost => {
                self.held.clear();
                self.esc = None;
            }
            _ => {}
        }
    }

    /// The clock starts again with every test: what was counted stays, the
    /// times don't, or the first press would look like a double one.
    pub fn new_clock(&mut self) {
        self.held.clear();
        self.esc = None;
        for switch in self.keys.values_mut() {
            switch.released = None;
        }
    }

    /// Esc is held alone long enough to leave the test.
    pub fn wants_out(&self, now: Duration) -> bool {
        self.held.len() == 1
            && self
                .esc
                .is_some_and(|since| now.saturating_sub(since) >= HOLD)
    }

    pub fn bounces(&self) -> impl Iterator<Item = (Key, u32)> {
        self.keys
            .iter()
            .filter(|(_, switch)| switch.bounces > 0)
            .map(|(key, switch)| (*key, switch.bounces))
    }
}

/// How many times a second the mouse says where it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rate {
    times: VecDeque<Duration>,
    device: isize,
    pub now: Option<f32>,
    pub best: Option<f32>,
}

impl Rate {
    fn moved(&mut self, device: isize, at: Duration) {
        let last = self.times.back().copied();
        if self.device != device || last.is_none_or(|last| at.saturating_sub(last) > STILL) {
            self.times.clear();
        }
        self.device = device;
        self.times.push_back(at);
        while self
            .times
            .front()
            .is_some_and(|first| at.saturating_sub(*first) > RATE_OVER)
        {
            self.times.pop_front();
        }
        let first = self.times.front().copied().unwrap_or(at);
        let over = at.saturating_sub(first);
        if over >= RATE_AT_LEAST {
            let now = (self.times.len() - 1) as f32 / over.as_secs_f32();
            self.now = Some(now);
            self.best = Some(self.best.unwrap_or(0.).max(now));
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MouseTest {
    pub buttons: [Switch; 5],
    pub held: [bool; 5],
    pub up: u32,
    pub down: u32,
    /// Steps that went back by themselves.
    pub skips: u32,
    last_wheel: Option<(Duration, bool)>,
    pub rate: Rate,
}

impl MouseTest {
    /// As `KeyTest::new_clock`.
    pub fn new_clock(&mut self) {
        self.held = Default::default();
        for switch in &mut self.buttons {
            switch.released = None;
        }
        self.last_wheel = None;
        self.rate.times.clear();
    }

    pub fn hear(&mut self, event: Event) {
        match event.what {
            What::Button { button, down } if button < self.buttons.len() => {
                self.held[button] = down;
                if down {
                    self.buttons[button].press(event.at);
                } else {
                    self.buttons[button].released = Some(event.at);
                }
            }
            What::Wheel(step) if step != 0 => {
                let up = step > 0;
                if up {
                    self.up += 1;
                } else {
                    self.down += 1;
                }
                if self.last_wheel.is_some_and(|(last, was_up)| {
                    was_up != up && event.at.saturating_sub(last) < WHEEL_BACK
                }) {
                    self.skips += 1;
                }
                self.last_wheel = Some((event.at, up));
            }
            What::Move(device) => self.rate.moved(device, event.at),
            What::Lost => self.held = Default::default(),
            _ => {}
        }
    }
}

/// A row of the drawn keyboard: the key and its width; key 0 is a gap.
pub type Row = &'static [(Key, f32)];

/// How wide the drawing is, in keys.
pub const BOARD_WIDTH: f32 = 23.;

/// A keyboard with every key of the big ones; what a smaller one doesn't have
/// stays off. Letters, arrows and numbers of the side, row by row.
pub const BOARD: [Row; 6] = [
    &[
        (ESC, 1.),
        (0, 1.),
        (0x3b, 1.),
        (0x3c, 1.),
        (0x3d, 1.),
        (0x3e, 1.),
        (0, 0.5),
        (0x3f, 1.),
        (0x40, 1.),
        (0x41, 1.),
        (0x42, 1.),
        (0, 0.5),
        (0x43, 1.),
        (0x44, 1.),
        (0x57, 1.),
        (0x58, 1.),
        (0, 0.5),
        (0x137, 1.),
        (0x46, 1.),
        (PAUSE, 1.),
    ],
    &[
        (0x29, 1.),
        (0x02, 1.),
        (0x03, 1.),
        (0x04, 1.),
        (0x05, 1.),
        (0x06, 1.),
        (0x07, 1.),
        (0x08, 1.),
        (0x09, 1.),
        (0x0a, 1.),
        (0x0b, 1.),
        (0x0c, 1.),
        (0x0d, 1.),
        (0x0e, 2.),
        (0, 0.5),
        (0x152, 1.),
        (0x147, 1.),
        (0x149, 1.),
        (0, 0.5),
        (0x45, 1.),
        (0x135, 1.),
        (0x37, 1.),
        (0x4a, 1.),
    ],
    &[
        (0x0f, 1.5),
        (0x10, 1.),
        (0x11, 1.),
        (0x12, 1.),
        (0x13, 1.),
        (0x14, 1.),
        (0x15, 1.),
        (0x16, 1.),
        (0x17, 1.),
        (0x18, 1.),
        (0x19, 1.),
        (0x1a, 1.),
        (0x1b, 1.),
        (0, 1.5),
        (0, 0.5),
        (0x153, 1.),
        (0x14f, 1.),
        (0x151, 1.),
        (0, 0.5),
        (0x47, 1.),
        (0x48, 1.),
        (0x49, 1.),
        (0x4e, 1.),
    ],
    &[
        (0x3a, 1.75),
        (0x1e, 1.),
        (0x1f, 1.),
        (0x20, 1.),
        (0x21, 1.),
        (0x22, 1.),
        (0x23, 1.),
        (0x24, 1.),
        (0x25, 1.),
        (0x26, 1.),
        (0x27, 1.),
        (0x28, 1.),
        (0x2b, 1.),
        (0x1c, 1.25),
        (0, 4.),
        (0x4b, 1.),
        (0x4c, 1.),
        (0x4d, 1.),
    ],
    &[
        (0x2a, 1.25),
        (0x56, 1.),
        (0x2c, 1.),
        (0x2d, 1.),
        (0x2e, 1.),
        (0x2f, 1.),
        (0x30, 1.),
        (0x31, 1.),
        (0x32, 1.),
        (0x33, 1.),
        (0x34, 1.),
        (0x35, 1.),
        (0x36, 2.75),
        (0, 1.5),
        (0x148, 1.),
        (0, 1.5),
        (0x4f, 1.),
        (0x50, 1.),
        (0x51, 1.),
        (0x11c, 1.),
    ],
    &[
        (0x1d, 1.25),
        (0x15b, 1.25),
        (0x38, 1.25),
        (0x39, 6.25),
        (0x138, 1.25),
        (0x15c, 1.25),
        (0x15d, 1.25),
        (0x11d, 1.25),
        (0, 0.5),
        (0x14b, 1.),
        (0x150, 1.),
        (0x14d, 1.),
        (0, 0.5),
        (0x52, 2.),
        (0x53, 1.),
    ],
];

pub fn on_board(key: Key) -> bool {
    BOARD
        .iter()
        .flat_map(|row| row.iter())
        .any(|(one, _)| *one == key)
}

/// The sign on a key that writes no character, the same in every language;
/// `None` for the others.
pub fn sign(key: Key) -> Option<&'static str> {
    const F: [&str; 10] = ["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10"];
    Some(match key {
        ESC => "Esc",
        0x3b..=0x44 => F[usize::from(key - 0x3b)],
        0x57 => "F11",
        0x58 => "F12",
        0x0e => "←",
        0x0f => "Tab",
        0x1c | 0x11c => "Enter",
        0x3a => "Caps",
        0x2a | 0x36 => "Shift",
        0x1d | 0x11d => "Ctrl",
        0x38 => "Alt",
        0x138 => "Alt Gr",
        0x15b | 0x15c => "Win",
        0x15d => "Menu",
        0x39 => "",
        0x137 => "PrtSc",
        0x46 => "ScrLk",
        PAUSE => "Pause",
        0x152 => "Ins",
        0x153 => "Del",
        0x147 => "Home",
        0x14f => "End",
        0x149 => "PgUp",
        0x151 => "PgDn",
        0x148 => "↑",
        0x150 => "↓",
        0x14b => "←",
        0x14d => "→",
        0x45 => "Num",
        0x135 => "/",
        0x37 => "*",
        0x4a => "-",
        0x4e => "+",
        0x47 => "7",
        0x48 => "8",
        0x49 => "9",
        0x4b => "4",
        0x4c => "5",
        0x4d => "6",
        0x4f => "1",
        0x50 => "2",
        0x51 => "3",
        0x52 => "0",
        0x53 => ".",
        _ => return None,
    })
}

/// A setting of the mouse or the keyboard, all of the user's own account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    PointerSpeed,
    /// How soon a key held down starts to repeat; 0 is the soonest.
    RepeatDelay,
    RepeatSpeed,
}

impl Setting {
    pub const ALL: [Setting; 3] = [
        Setting::PointerSpeed,
        Setting::RepeatDelay,
        Setting::RepeatSpeed,
    ];

    /// The values Windows takes.
    pub fn range(self) -> (u32, u32) {
        match self {
            Setting::PointerSpeed => (1, 20),
            Setting::RepeatDelay => (0, 3),
            Setting::RepeatSpeed => (0, 31),
        }
    }

    /// Its place among the originals.
    pub fn key(self) -> &'static str {
        match self {
            Setting::PointerSpeed => "input/pointer-speed",
            Setting::RepeatDelay => "input/repeat-delay",
            Setting::RepeatSpeed => "input/repeat-speed",
        }
    }
}

/// The makers with a program of their own that WinGet has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Maker {
    Asus,
    Corsair,
    Logitech,
    Microsoft,
    Razer,
    SteelSeries,
}

impl Maker {
    /// From the number every USB device carries.
    pub fn from_vendor(id: u16) -> Option<Self> {
        Some(match id {
            0x0b05 => Maker::Asus,
            0x1b1c => Maker::Corsair,
            0x046d => Maker::Logitech,
            0x045e => Maker::Microsoft,
            0x1532 => Maker::Razer,
            0x1038 => Maker::SteelSeries,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Maker::Asus => "ASUS",
            Maker::Corsair => "Corsair",
            Maker::Logitech => "Logitech",
            Maker::Microsoft => "Microsoft",
            Maker::Razer => "Razer",
            Maker::SteelSeries => "SteelSeries",
        }
    }

    /// Its program, by the name WinGet finds it with.
    pub fn program(self) -> &'static str {
        match self {
            Maker::Asus => "Armoury Crate",
            Maker::Corsair => "Corsair iCUE",
            Maker::Logitech => "Logitech G HUB",
            Maker::Microsoft => "Mouse and Keyboard Center",
            Maker::Razer => "Razer Synapse",
            Maker::SteelSeries => "SteelSeries GG",
        }
    }
}

/// The number of the maker in the name Windows gives a device
/// (`\\?\HID#VID_046D&PID_C08B&MI_00#…`).
pub fn vendor(device: &str) -> Option<u16> {
    let device = device.to_ascii_uppercase();
    let at = device.find("VID_")? + 4;
    u16::from_str_radix(device.get(at..at + 4)?, 16).ok()
}

/// The part of the page on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InputTab {
    #[default]
    Keyboard,
    Mouse,
    Adjust,
    /// Only in Pro.
    Macros,
}

/// A press or a release in a macro, and the wait before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stroke {
    pub key: Key,
    pub down: bool,
    pub wait_ms: u32,
}

/// One macro for each of Ctrl + Alt + F1 … F11: they never clash. Windows
/// keeps F12 for debuggers.
pub const MACROS: u8 = 11;
const MOST_STROKES: usize = 400;
const LONGEST_WAIT_MS: u32 = 5_000;
const LONGEST_MS: u32 = 60_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Macro {
    /// 1 … 11: the F key that plays it.
    pub slot: u8,
    pub strokes: Vec<Stroke>,
}

impl Macro {
    pub fn shortcut(slot: u8) -> String {
        format!("Ctrl + Alt + F{slot}")
    }

    /// Keys pressed, and how long it lasts.
    pub fn presses(&self) -> usize {
        self.strokes.iter().filter(|stroke| stroke.down).count()
    }

    pub fn lasts(&self) -> Duration {
        Duration::from_millis(self.strokes.iter().map(|one| u64::from(one.wait_ms)).sum())
    }
}

/// What was heard while recording, as a macro plays it: every key that goes
/// down comes up, and it neither waits nor lasts too long.
pub fn strokes(heard: &[Event]) -> Vec<Stroke> {
    let mut strokes: Vec<Stroke> = Vec::new();
    let mut held = BTreeSet::new();
    let mut last: Option<Duration> = None;
    let mut total = 0;
    for event in heard {
        let What::Key { key, down } = event.what else {
            continue;
        };
        // Pause has a code of its own that can't be sent back.
        if key == PAUSE || down == held.contains(&key) {
            continue;
        }
        // Room is left to let every key go.
        if strokes.len() + held.len() + 1 >= MOST_STROKES {
            break;
        }
        let since = last.map_or(0, |last| event.at.saturating_sub(last).as_millis() as u32);
        let wait_ms = since.min(LONGEST_WAIT_MS);
        if total + wait_ms > LONGEST_MS {
            break;
        }
        total += wait_ms;
        last = Some(event.at);
        if down {
            held.insert(key);
        } else {
            held.remove(&key);
        }
        strokes.push(Stroke { key, down, wait_ms });
    }
    strokes.extend(held.into_iter().map(|key| Stroke {
        key,
        down: false,
        wait_ms: 10,
    }));
    strokes
}

/// Without the Esc held to end the recording.
pub fn without_way_out(heard: &mut Vec<Event>) {
    let press = What::Key {
        key: ESC,
        down: true,
    };
    if let Some(at) = heard
        .iter()
        .rposition(|event| matches!(event.what, What::Key { key, .. } if key != ESC))
    {
        heard.truncate(at + 1);
    } else if heard.iter().any(|event| event.what == press) {
        heard.clear();
    }
}

/// What the file of the macros holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macros {
    pub on: bool,
    pub list: Vec<Macro>,
}

impl Macros {
    /// A file changed by hand can't leave a key down or play for hours.
    pub fn from_json(text: &str) -> Self {
        let mut read: Self = serde_json::from_str(text).unwrap_or_default();
        let mut slots = BTreeSet::new();
        read.list.retain(|one| {
            (1..=MACROS).contains(&one.slot) && !one.strokes.is_empty() && slots.insert(one.slot)
        });
        for one in &mut read.list {
            let mut at = Duration::ZERO;
            let heard: Vec<Event> = one
                .strokes
                .iter()
                .map(|stroke| {
                    at += Duration::from_millis(u64::from(stroke.wait_ms));
                    let (key, down) = (stroke.key, stroke.down);
                    Event {
                        at,
                        what: What::Key { key, down },
                    }
                })
                .collect();
            one.strokes = strokes(&heard);
        }
        read
    }

    /// The first F key without a macro.
    pub fn free(&self) -> Option<u8> {
        (1..=MACROS).find(|slot| self.list.iter().all(|one| one.slot != *slot))
    }

    pub fn add(&mut self, one: Macro) {
        self.list.push(one);
        self.list.sort_by_key(|one| one.slot);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The second test starts from zero, before the times of the first one.
    #[test]
    fn a_second_test_does_not_mix_with_the_first() {
        let at = |ms, what| Event {
            at: Duration::from_millis(ms),
            what,
        };
        let key = |down| What::Key { key: 0x1e, down };
        let button = |down| What::Button { button: 0, down };
        let mut keys = KeyTest::default();
        let mut mouse = MouseTest::default();
        for start in [20_000, 100] {
            keys.new_clock();
            mouse.new_clock();
            keys.hear(at(start, key(true)));
            keys.hear(at(start + 80, key(false)));
            mouse.hear(at(start, button(true)));
            mouse.hear(at(start + 80, button(false)));
            mouse.hear(at(start, What::Wheel(if start == 100 { -1 } else { 1 })));
            mouse.rate.now = None;
            for ms in 0..1200 {
                mouse.hear(at(start + ms, What::Move(1)));
            }
            let now = mouse.rate.now.unwrap();
            assert!((950. ..1050.).contains(&now), "{now}");
        }
        assert_eq!((keys.keys[&0x1e].presses, keys.bounces().count()), (2, 0));
        assert_eq!((mouse.buttons[0].presses, mouse.buttons[0].bounces), (2, 0));
        assert_eq!((mouse.up, mouse.down, mouse.skips), (1, 1, 0));
    }

    const A: Key = 0x1e;
    const B: Key = 0x30;

    fn at(ms: u64, what: What) -> Event {
        Event {
            at: Duration::from_millis(ms),
            what,
        }
    }

    fn key(ms: u64, key: Key, down: bool) -> Event {
        at(ms, What::Key { key, down })
    }

    #[test]
    fn a_held_key_is_one_press_and_a_bounce_is_seen() {
        let mut test = KeyTest::default();
        for ms in [0, 500, 530, 560] {
            test.hear(key(ms, A, true));
        }
        test.hear(key(600, A, false));
        assert_eq!(test.keys[&A].presses, 1);
        // 200 ms is a person, 10 ms is the switch.
        test.hear(key(800, A, true));
        test.hear(key(850, A, false));
        assert_eq!(test.bounces().count(), 0);
        test.hear(key(860, A, true));
        assert_eq!(test.bounces().collect::<Vec<_>>(), [(A, 1)]);
    }

    #[test]
    fn keys_together_are_counted_and_none_stays_down() {
        let mut test = KeyTest::default();
        test.hear(key(0, A, true));
        test.hear(key(5, B, true));
        test.hear(key(9, A, false));
        assert_eq!((test.held.len(), test.together), (1, 2));
        test.hear(at(20, What::Lost));
        assert!(test.held.is_empty());
        assert_eq!(test.together, 2);
    }

    #[test]
    fn esc_held_alone_ends_the_test() {
        let now = Duration::from_millis;
        let mut test = KeyTest::default();
        test.hear(key(100, ESC, true));
        // Windows repeats it: the count doesn't start over.
        test.hear(key(1000, ESC, true));
        assert!(!test.wants_out(now(1500)));
        assert!(test.wants_out(now(1600)));
        test.hear(key(1600, A, true));
        assert!(!test.wants_out(now(1700)));
        test.hear(key(1700, A, false));
        test.hear(key(1700, ESC, false));
        assert!(!test.wants_out(now(9000)));
    }

    #[test]
    fn the_rate_counts_only_a_steady_movement_of_one_mouse() {
        let mut test = MouseTest::default();
        for ms in 0..400 {
            test.hear(at(ms, What::Move(1)));
        }
        assert_eq!(test.rate.now, None, "too short to say");
        // A pause: it starts over.
        for ms in 2000..3500 {
            test.hear(at(ms, What::Move(1)));
        }
        assert!((test.rate.now.unwrap() - 1000.).abs() < 2.);
        // Another mouse, 125 times a second.
        for step in 0..150 {
            test.hear(at(3500 + step * 8, What::Move(2)));
        }
        assert!((test.rate.now.unwrap() - 125.).abs() < 2.);
        assert!((test.rate.best.unwrap() - 1000.).abs() < 2.);
    }

    #[test]
    fn a_double_click_nobody_made_and_a_wheel_that_skips() {
        let mut test = MouseTest::default();
        let click = |ms, down| at(ms, What::Button { button: 0, down });
        for event in [click(0, true), click(80, false), click(200, true)] {
            test.hear(event);
        }
        assert_eq!(test.buttons[0].bounces, 0);
        test.hear(click(260, false));
        test.hear(click(275, true));
        assert_eq!((test.buttons[0].presses, test.buttons[0].bounces), (3, 1));
        for (ms, step) in [(0, 120), (100, 120), (130, -120), (900, -120)] {
            test.hear(at(1000 + ms, What::Wheel(step)));
        }
        assert_eq!((test.up, test.down, test.skips), (2, 2, 1));
        // An unknown button is not counted and doesn't stop the app.
        test.hear(at(
            3000,
            What::Button {
                button: 9,
                down: true,
            },
        ));
    }

    #[test]
    fn the_drawn_keyboard_is_even_and_has_each_key_once() {
        let mut seen = BTreeSet::new();
        for row in BOARD {
            let width: f32 = row.iter().map(|(_, width)| width).sum();
            assert!(width <= BOARD_WIDTH, "{width}");
            for (key, _) in row.iter().filter(|(key, _)| *key != 0) {
                assert!(seen.insert(*key), "{key:x} twice");
            }
        }
        assert_eq!(seen.len(), 105);
        assert!(on_board(PAUSE) && !on_board(0x120));
        // 0 stands for a gap: never a key.
        assert!(!seen.contains(&0));
    }

    #[test]
    fn a_macro_lets_every_key_go() {
        let heard = [
            key(1000, B, false), // held since before the recording
            key(1100, A, true),
            key(1130, A, true), // repeated
            key(1200, A, false),
            key(60_000, B, true), // a long pause is cut
        ];
        let made = strokes(&heard);
        let seen: Vec<_> = made
            .iter()
            .map(|one| (one.key, one.down, one.wait_ms))
            .collect();
        assert_eq!(
            seen,
            [
                (A, true, 0),
                (A, false, 100),
                (B, true, 5000),
                (B, false, 10)
            ]
        );
        let many: Vec<Event> = (0..5000)
            .map(|ms| key(ms, 0x10 + (ms / 2 % 20) as Key, ms % 2 == 0))
            .collect();
        let long = strokes(&many);
        assert!(long.len() <= MOST_STROKES);
        let down = long.iter().filter(|one| one.down).count();
        assert_eq!(down * 2, long.len());
    }

    #[test]
    fn the_esc_that_ends_a_recording_is_not_in_it() {
        let mut heard = vec![
            key(0, A, true),
            key(50, A, false),
            key(500, ESC, true),
            key(900, ESC, true),
        ];
        without_way_out(&mut heard);
        assert_eq!(heard.len(), 2);
        let mut only = vec![key(0, ESC, true)];
        without_way_out(&mut only);
        assert!(only.is_empty());
    }

    #[test]
    fn a_macro_file_changed_by_hand_is_made_safe() {
        let text = r#"{"on":true,"list":[
            {"slot":2,"strokes":[{"key":30,"down":true,"wait_ms":4000000}]},
            {"slot":2,"strokes":[{"key":31,"down":true,"wait_ms":0}]},
            {"slot":40,"strokes":[{"key":31,"down":true,"wait_ms":0}]},
            {"slot":3,"strokes":[]}]}"#;
        let read = Macros::from_json(text);
        assert_eq!(read.list.len(), 1);
        assert_eq!(read.list[0].strokes.len(), 2);
        assert!(read.list[0].lasts() < Duration::from_secs(10));
        assert_eq!(read.free(), Some(1));
        assert_eq!(Macros::from_json("no"), Macros::default());
        assert!(!Macros::default().on);
    }

    #[test]
    fn the_maker_is_in_the_name_of_the_device() {
        let id = vendor(r"\\?\HID#VID_046D&PID_C08B&MI_00#7&2#{378de44c}");
        assert_eq!(id.and_then(Maker::from_vendor), Some(Maker::Logitech));
        assert_eq!(vendor(r"\\?\ACPI#ATK3001#4&1#{884b96c3}"), None);
        assert_eq!(vendor("VID_04"), None);
        assert_eq!(Maker::from_vendor(0x373e), None);
    }
}
