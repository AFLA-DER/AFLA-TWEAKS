//! The Keyboard and Mouse pages: what the tests count, how the keyboard is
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
/// The history of the rate: this many values, each over this long.
pub const SLICES: usize = 60;
const SLICE: Duration = Duration::from_millis(100);
/// Steps of the sensor in one signal: fewer, and the mouse may have had
/// nothing to say at its next turn.
const FAST: u32 = 4;
/// Fast signals enough to say how many never came.
const FAST_ENOUGH: usize = 100;

/// Whether Fn is down in a report of an ASUS keyboard: Windows never hears
/// that key, but the keyboard also sends a map of all the ones that are down.
pub fn asus_fn(report: &[u8]) -> Option<bool> {
    let map = report.strip_prefix(&[0x5d, 0x0a])?;
    Some(map.get(15)? & 0x80 != 0)
}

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
    Move {
        device: isize,
        far: u32,
    },
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event {
    pub at: Duration,
    pub what: What,
}

/// Which keys a test keeps for itself: while the app is in front, every one
/// that goes down. Nothing outside may be left with a key that never comes up,
/// so a release is kept only when its press was. `K`: how the keys are told
/// apart.
#[derive(Clone, Debug)]
pub struct Gate<K> {
    kept: BTreeSet<K>,
    closing: bool,
}

impl<K: Ord> Gate<K> {
    pub fn new() -> Self {
        Self {
            kept: BTreeSet::new(),
            closing: false,
        }
    }

    /// Whether this key stops here.
    pub fn keeps(&mut self, key: K, down: bool, in_front: bool) -> bool {
        if !down {
            return self.kept.remove(&key);
        }
        if !in_front {
            // Another window has the keys now, the release of this one too.
            self.kept.remove(&key);
            return false;
        }
        if self.closing {
            // It repeats, under a finger that is still there.
            return self.kept.contains(&key);
        }
        self.kept.insert(key);
        true
    }

    /// The test is over: only the keys already kept still are, until they come
    /// up. False when there is none.
    pub fn close(&mut self) -> bool {
        self.closing = true;
        !self.kept.is_empty()
    }
}

impl<K: Ord> Default for Gate<K> {
    fn default() -> Self {
        Self::new()
    }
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
    /// When each signal came, and whether the mouse was moving fast.
    times: VecDeque<(Duration, bool)>,
    device: isize,
    pub now: Option<f32>,
    pub best: Option<f32>,
    /// Signals in each `SLICE` of time, the last ones.
    slices: VecDeque<(u128, u32)>,
}

/// How even the signals are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    /// The rate the mouse is set to, as far as the signals tell.
    pub set: u32,
    /// Milliseconds between two signals: the usual and the longest wait.
    pub usual: f32,
    pub worst: f32,
    /// Out of a hundred, the signals that did not come while the mouse moved
    /// fast; `None` until it did for long enough.
    pub missing: Option<f32>,
}

impl Rate {
    fn moved(&mut self, device: isize, far: u32, at: Duration) {
        let last = self.times.back().map(|(last, _)| *last);
        if self.device != device || last.is_none_or(|last| at.saturating_sub(last) > STILL) {
            self.times.clear();
        }
        self.device = device;
        self.times.push_back((at, far >= FAST));
        let slice = at.as_millis() / SLICE.as_millis();
        match self.slices.back_mut() {
            Some((last, count)) if *last == slice => *count += 1,
            _ => self.slices.push_back((slice, 1)),
        }
        while (self.slices.front())
            .is_some_and(|(first, _)| slice.saturating_sub(*first) >= SLICES as u128)
        {
            self.slices.pop_front();
        }
        while self
            .times
            .front()
            .is_some_and(|(first, _)| at.saturating_sub(*first) > RATE_OVER)
        {
            self.times.pop_front();
        }
        let first = self.times.front().map_or(at, |(first, _)| *first);
        let over = at.saturating_sub(first);
        if over >= RATE_AT_LEAST {
            let now = (self.times.len() - 1) as f32 / over.as_secs_f32();
            self.now = Some(now);
            self.best = Some(self.best.unwrap_or(0.).max(now));
        }
    }

    /// The rate in the last few seconds, a value for each slice of time.
    pub fn history(&self) -> [f32; SLICES] {
        let last = self.slices.back().map_or(0, |(last, _)| *last);
        let mut history = [0.; SLICES];
        for (slice, count) in &self.slices {
            let back = (last - slice) as usize;
            if back < SLICES {
                history[SLICES - 1 - back] = *count as f32 / SLICE.as_secs_f32();
            }
        }
        history
    }

    /// `None` until the mouse has moved long enough.
    pub fn pace(&self) -> Option<Pace> {
        const RATES: [u32; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
        let ((first, _), (last, _)) = (self.times.front()?, self.times.back()?);
        if last.saturating_sub(*first) < RATE_AT_LEAST {
            return None;
        }
        // Each wait, and whether the mouse was fast before and after it.
        let times = self.times.iter().zip(self.times.iter().skip(1));
        let all: Vec<(f32, bool)> = times
            .map(|((one, fast), (next, still))| {
                ((*next - *one).as_secs_f32() * 1000., *fast && *still)
            })
            .collect();
        let mut waits: Vec<f32> = all.iter().map(|(wait, _)| *wait).collect();
        waits.sort_by(f32::total_cmp);
        let usual = waits[waits.len() / 2];
        // The nearest by ratio: 700 is nearer to 500 than to 1000.
        let off = |rate: &u32| (*rate as f32 * usual / 1000.).ln().abs();
        let set = (RATES.into_iter()).min_by(|one, other| off(one).total_cmp(&off(other)))?;
        let every = 1000. / set as f32;
        // A wait as long as two or more has empty turns in it. Signals that
        // come right after another were only late, as when the PC was busy:
        // each fills one of them.
        let fast: Vec<f32> = (all.iter().filter(|(_, fast)| *fast))
            .map(|(wait, _)| *wait)
            .collect();
        let turns = fast.iter().map(|wait| (wait / every).round() - 1.);
        let lost = turns.sum::<f32>().max(0.);
        let missing = (fast.len() >= FAST_ENOUGH).then(|| 100. * lost / (lost + fast.len() as f32));
        Some(Pace {
            set,
            usual,
            worst: *waits.last()?,
            missing,
        })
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
    /// The last step of the wheel: which one it was, and whether it went up.
    pub fn last_turn(&self) -> Option<(u32, bool)> {
        let (_, up) = self.last_wheel?;
        Some((self.up + self.down, up))
    }

    /// As `KeyTest::new_clock`.
    pub fn new_clock(&mut self) {
        self.held = Default::default();
        for switch in &mut self.buttons {
            switch.released = None;
        }
        self.last_wheel = None;
        self.rate.times.clear();
        self.rate.slices.clear();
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
            What::Move { device, far } => self.rate.moved(device, far, event.at),
            What::Lost => self.held = Default::default(),
            _ => {}
        }
    }
}

/// The signs that Italian keyboards have in their own language.
pub fn italian_sign(key: Key) -> Option<&'static str> {
    Some(match key {
        0x1c | 0x11c => "Invio",
        0x3a => "Bloc Maiusc",
        0x2a | 0x36 => "Maiusc",
        0x137 => "Stamp",
        0x46 => "Scorr",
        PAUSE => "Pausa",
        0x153 => "Canc",
        0x14f => "Fine",
        0x149 => "Pag ↑",
        0x151 => "Pag ↓",
        _ => return None,
    })
}

/// The sign on a key that writes no character, as on most keyboards; `None`
/// for the others.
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
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Setting {
    PointerSpeed,
    /// How far one notch of the wheel goes, in lines.
    WheelLines,
    /// How close two clicks must be, in milliseconds.
    DoubleClick,
    /// 1 when the left and the right button are exchanged.
    SwapButtons,
    /// How soon a key held down starts to repeat; 0 is the soonest.
    RepeatDelay,
    RepeatSpeed,
}

impl Setting {
    /// `WheelLines` when a notch goes a whole screen.
    pub const WHOLE_SCREEN: u32 = u32::MAX;

    pub const ALL: [Setting; 6] = [
        Setting::PointerSpeed,
        Setting::WheelLines,
        Setting::DoubleClick,
        Setting::SwapButtons,
        Setting::RepeatDelay,
        Setting::RepeatSpeed,
    ];

    /// The keyboard's; the others are of the mouse.
    pub fn is_of_keys(self) -> bool {
        matches!(self, Setting::RepeatDelay | Setting::RepeatSpeed)
    }

    /// The values Windows takes.
    pub fn range(self) -> (u32, u32) {
        match self {
            Setting::PointerSpeed => (1, 20),
            Setting::WheelLines => (1, 20),
            Setting::DoubleClick => (200, 900),
            Setting::SwapButtons => (0, 1),
            Setting::RepeatDelay => (0, 3),
            Setting::RepeatSpeed => (0, 31),
        }
    }

    pub fn takes(self, value: u32) -> bool {
        let (least, most) = self.range();
        (least..=most).contains(&value)
            || self == Setting::WheelLines && value == Self::WHOLE_SCREEN
    }

    /// Its place among the originals.
    pub fn key(self) -> &'static str {
        match self {
            Setting::PointerSpeed => "input/pointer-speed",
            Setting::WheelLines => "input/wheel-lines",
            Setting::DoubleClick => "input/double-click",
            Setting::SwapButtons => "input/swap-buttons",
            Setting::RepeatDelay => "input/repeat-delay",
            Setting::RepeatSpeed => "input/repeat-speed",
        }
    }
}

/// The names of the keyboards and the mice of a PC.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Names {
    pub keyboards: Vec<String>,
    pub mice: Vec<String>,
}

impl Names {
    /// What a device really is. Many mice also say they are a keyboard, for
    /// their macros, and some keyboards a mouse: then the name decides, if it
    /// can.
    pub fn kind(name: &str, keyboard: bool, mouse: bool) -> (bool, bool) {
        let low = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
        let is_mouse = has(&["mouse", "mice"]);
        let is_keyboard = has(&["key", "kbd", "tastiera"]);
        let unclear = is_mouse == is_keyboard;
        (
            keyboard && (unclear || is_keyboard || !mouse),
            mouse && (unclear || is_mouse || !keyboard),
        )
    }

    /// Adds a device by its own words.
    pub fn add(&mut self, name: &str, maker: &str, keyboard: bool, mouse: bool) {
        const NOBODY: [&str; 4] = ["receiver", "composite", "usb device", "wireless device"];
        let (name, maker) = (name.trim(), maker.trim());
        if name.is_empty() {
            return;
        }
        let low = name.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|word| low.contains(word));
        let title = if has(&NOBODY) && !low.contains(&maker.to_lowercase()) {
            format!("{maker} {name}")
        } else {
            name.to_string()
        };
        let (keyboard, mouse) = Self::kind(name, keyboard, mouse);
        for (list, wanted) in [(&mut self.keyboards, keyboard), (&mut self.mice, mouse)] {
            if wanted && !list.contains(&title) {
                list.push(title.clone());
            }
        }
    }
}

/// The part of the Keyboard page on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardView {
    /// What each key does, and how.
    #[default]
    #[serde(alias = "test")]
    Keys,
    /// How deep each key acts, for magnetic switches.
    Depth,
    Lights,
}

/// Which supported devices are listed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proof {
    #[default]
    All,
    /// Someone has used the app with one.
    Verified,
    /// They only follow the public commands of their family.
    Theory,
}

/// The part of the Mouse page on screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseView {
    #[default]
    #[serde(alias = "test")]
    Settings,

    /// What the mouse does in each game.
    Games,
    /// The battery by the clock.
    Icon,
}

/// The settings beside the drawing of the mouse, a group at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseGroup {
    #[default]
    Dpi,
    Sensor,
    /// What each button does.
    Buttons,
    /// Windows' own settings.
    Pointer,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_keeps_every_key_and_leaves_none_down_outside() {
        let mut gate = Gate::new();
        // Held since before the test: its release is for who saw it go down.
        assert!(!gate.keeps(1, false, true));
        assert!(gate.keeps(1, true, true));
        assert!(gate.keeps(1, true, true)); // it repeats
        assert!(gate.keeps(1, false, true));
        // Another window comes in front with a key down: the next one goes by,
        // and what the other window sees go down it sees come up.
        assert!(gate.keeps(2, true, true));
        assert!(!gate.keeps(2, true, false));
        assert!(!gate.keeps(2, false, false));
        // Without repeating, its release is of no use to anyone.
        assert!(gate.keeps(3, true, true));
        assert!(gate.keeps(3, false, false));
    }

    #[test]
    fn a_test_that_ends_keeps_only_what_is_still_down() {
        let mut gate = Gate::new();
        assert!(gate.keeps(1, true, true));
        assert!(gate.close());
        assert!(gate.keeps(1, true, true));
        assert!(!gate.keeps(2, true, true));
        assert!(!gate.keeps(2, false, true));
        assert!(gate.keeps(1, false, true));
        assert!(!gate.close());
        assert!(!gate.keeps(1, true, true));
    }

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
                mouse.hear(at(start + ms, moved(1)));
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
    fn a_device_is_named_once_and_in_its_place() {
        let mut names = Names::default();
        names.add("R5 Ultra Mouse 2.4G ", "Attack Shark", true, true);
        names.add("N-KEY Device", "ASUSTeK", true, true);
        names.add("USB Receiver", "Logitech", true, true);
        names.add("K8", "Keychron", true, false);
        names.add("K8", "Keychron", true, false);
        names.add("", "Nobody", false, true);
        assert_eq!(
            names.keyboards,
            ["N-KEY Device", "Logitech USB Receiver", "K8"]
        );
        assert_eq!(names.mice, ["R5 Ultra Mouse 2.4G", "Logitech USB Receiver"]);
    }

    #[test]
    fn the_pace_finds_the_signals_that_did_not_come() {
        let mut test = MouseTest::default();
        assert_eq!(test.rate.pace(), None);
        for ms in (0..1000).filter(|ms| ms % 100 != 7) {
            // Never exactly on time.
            let at = Duration::from_micros(ms * 1000 + ms % 3 * 100);
            test.hear(Event { at, what: moved(1) });
        }
        let pace = test.rate.pace().unwrap();
        assert_eq!(pace.set, 1000);
        assert!((pace.usual - 1.).abs() < 0.2, "{pace:?}");
        assert!((1.8..2.3).contains(&pace.worst), "{pace:?}");
        assert!((pace.missing.unwrap() - 1.).abs() < 0.1, "{pace:?}");
        let history = test.rate.history();
        assert!((history[SLICES - 1] - 990.).abs() < 1.);
        assert_eq!(history[0], 0.);
    }

    /// The PC was busy for a while and then got them all together: late, not
    /// lost. A slow hand has nothing to say at some turns.
    #[test]
    fn late_signals_and_slow_movements_are_not_missing() {
        let mut test = MouseTest::default();
        for ms in 0..1000u64 {
            let busy = (500..520).contains(&ms);
            test.hear(at(if busy { 520 } else { ms }, moved(1)));
        }
        let pace = test.rate.pace().unwrap();
        assert!(pace.missing.unwrap() < 0.2, "{pace:?}");
        let mut test = MouseTest::default();
        for ms in (0..1000).filter(|ms| ms % 3 != 0) {
            let what = What::Move { device: 1, far: 1 };
            test.hear(at(ms, what));
        }
        assert_eq!(test.rate.pace().unwrap().missing, None);
    }

    fn moved(device: isize) -> What {
        What::Move { device, far: 9 }
    }

    #[test]
    fn the_rate_counts_only_a_steady_movement_of_one_mouse() {
        let mut test = MouseTest::default();
        for ms in 0..400 {
            test.hear(at(ms, moved(1)));
        }
        assert_eq!(test.rate.now, None, "too short to say");
        // A pause: it starts over.
        for ms in 2000..3500 {
            test.hear(at(ms, moved(1)));
        }
        assert!((test.rate.now.unwrap() - 1000.).abs() < 2.);
        // Another mouse, 125 times a second.
        for step in 0..150 {
            test.hear(at(3500 + step * 8, moved(2)));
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

    /// As a ROG Strix G513 sends them.
    #[test]
    fn fn_is_in_the_map_of_an_asus_keyboard() {
        let mut report = [0; 32];
        report[..2].copy_from_slice(&[0x5d, 0x0a]);
        assert_eq!(asus_fn(&report), Some(false));
        // Another key.
        report[12] = 0x20;
        assert_eq!(asus_fn(&report), Some(false));
        report[17] = 0x80;
        assert_eq!(asus_fn(&report), Some(true));
        // Fn + F5 as a command, and a report too short.
        assert_eq!(asus_fn(&[0x5a, 0xae, 0, 0, 0, 0x10]), None);
        assert_eq!(asus_fn(&report[..10]), None);
    }
}
