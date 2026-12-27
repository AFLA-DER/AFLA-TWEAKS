//! Macros: the keys and the mouse steps they play, where, what starts them and
//! how they repeat.
//! `afla_system::macro_player` plays them.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::input::{ESC, EXTENDED, Event, Key, PAUSE, What};

/// Pixels from the upper left corner: of the inside of the macro's window, or
/// of the main screen when it has no program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    #[default]
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

impl Button {
    pub const ALL: [Button; 5] = [
        Button::Left,
        Button::Right,
        Button::Middle,
        Button::Back,
        Button::Forward,
    ];
}

/// What a step does. In the file each is known by the name of its first field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Act {
    Key {
        key: Key,
        down: bool,
    },
    /// One click, or two or three quick ones; `at` nowhere is where the
    /// pointer already is.
    Click {
        click: Button,
        times: u8,
        hold_ms: u32,
        at: Option<Point>,
    },
    Drag {
        drag: Button,
        from: Point,
        to: Point,
        ms: u32,
    },
    Move {
        go: Point,
        ms: u32,
    },
    /// Notches of the wheel; more than 0 is away from the user.
    Wheel {
        wheel: i32,
        at: Option<Point>,
    },
}

impl Act {
    /// How long it takes by itself.
    pub fn lasts_ms(&self) -> u32 {
        match *self {
            Act::Key { .. } => 0,
            Act::Click { times, hold_ms, .. } => {
                hold_ms * u32::from(times) + BETWEEN_CLICKS_MS * u32::from(times.max(1) - 1)
            }
            Act::Drag { ms, .. } => ms + 2 * AROUND_DRAG_MS,
            Act::Move { ms, .. } => ms,
            Act::Wheel { wheel, .. } => wheel.unsigned_abs() * BETWEEN_NOTCHES_MS,
        }
    }

    /// The places it goes to.
    pub fn places(&self) -> Vec<Point> {
        match *self {
            Act::Key { .. } => Vec::new(),
            Act::Click { at, .. } | Act::Wheel { at, .. } => at.into_iter().collect(),
            Act::Drag { from, to, .. } => vec![from, to],
            Act::Move { go, .. } => vec![go],
        }
    }

    fn is_mouse(&self) -> bool {
        !matches!(self, Act::Key { .. })
    }

    fn within_limits(self) -> Self {
        match self {
            Act::Key { .. } => self,
            Act::Click {
                click,
                times,
                hold_ms,
                at,
            } => Act::Click {
                click,
                times: times.clamp(1, 3),
                hold_ms: hold_ms.clamp(SHORTEST_HOLD_MS, LONGEST_WAIT_MS),
                at,
            },
            Act::Drag { drag, from, to, ms } => Act::Drag {
                drag,
                from,
                to,
                ms: ms.clamp(SHORTEST_DRAG_MS, LONGEST_WAIT_MS),
            },
            Act::Move { go, ms } => Act::Move {
                go,
                ms: ms.min(LONGEST_WAIT_MS),
            },
            Act::Wheel { wheel, at } => Act::Wheel {
                wheel: wheel.clamp(-MOST_NOTCHES, MOST_NOTCHES),
                at,
            },
        }
    }
}

/// A step and the wait before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stroke {
    #[serde(flatten)]
    pub act: Act,
    pub wait_ms: u32,
}

impl Stroke {
    pub fn key(key: Key, down: bool, wait_ms: u32) -> Self {
        let act = Act::Key { key, down };
        Self { act, wait_ms }
    }
}

/// How a macro reaches its program.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Way {
    /// Only while the program is in front, with the real mouse and keyboard.
    #[default]
    Front,
    /// Messages to its window, also behind the others: the pointer stays the
    /// user's.
    Window,
}

/// The program a macro is for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Target {
    pub name: String,
    /// The program, or the folder of a game.
    pub file: PathBuf,
    pub folder: bool,
    pub way: Way,
}

pub const MOST_MACROS: usize = 30;
pub const MOST_TIMES: u32 = 1_000;
pub const LONGEST_WAIT_MS: u32 = 5_000;
/// How long a key added by hand stays down, and the wait before it.
pub const TAP_MS: u32 = 50;
pub const MOST_NOTCHES: i32 = 50;
pub const SHORTEST_HOLD_MS: u32 = 10;
pub const SHORTEST_DRAG_MS: u32 = 50;
/// Two clicks this close are a double click for Windows, whatever its setting.
pub const BETWEEN_CLICKS_MS: u32 = 60;
pub const BETWEEN_NOTCHES_MS: u32 = 20;
/// The button rests this long where a drag starts and where it ends: many
/// programs miss it otherwise.
pub const AROUND_DRAG_MS: u32 = 40;
const MOST_STROKES: usize = 400;
const LONGEST_MS: u32 = 60_000;
const LONGEST_GAP_MS: u32 = 60_000;
const LONGEST_NAME: usize = 40;
/// A macro that repeats takes at least this long each time, or it would leave
/// no room for anything else.
pub const SHORTEST_TURN: Duration = Duration::from_millis(20);

/// The key that starts a macro, and the ones held with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trigger {
    pub key: Key,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Ctrl, Alt, Shift and Win, on both sides.
pub(crate) const HELD_WITH: [Key; 8] = [0x1d, 0x11d, 0x38, 0x138, 0x2a, 0x36, 0x15b, 0x15c];
/// A button of the mouse that starts a macro, among the keys: the wheel's, and
/// the two at the side.
pub const STARTING_BUTTONS: [(Key, Button); 3] = [
    (0x402, Button::Middle),
    (0x403, Button::Back),
    (0x404, Button::Forward),
];
const F1: Key = 0x3b;
const F11: Key = 0x57;
const F12: Key = 0x58;

impl Trigger {
    /// What starts and stops a measurement until the user chooses: the last of
    /// the shortcuts `Macros::free` gives out.
    pub const MEASURE: Self = Self {
        key: F11,
        ctrl: true,
        alt: true,
        shift: false,
    };

    /// The first version of the app had only Ctrl + Alt + F1 … F11.
    fn from_slot(slot: u8) -> Option<Self> {
        Some(Self {
            key: match slot {
                1..=10 => F1 + Key::from(slot) - 1,
                11 => F11,
                _ => return None,
            },
            ctrl: true,
            alt: true,
            shift: false,
        })
    }

    /// The button of the mouse that starts it, instead of a key.
    pub fn button(&self) -> Option<Button> {
        let mut all = STARTING_BUTTONS.iter();
        (all.find(|(key, _)| *key == self.key)).map(|(_, button)| *button)
    }

    pub fn of_button(button: Button) -> Option<Self> {
        let mut all = STARTING_BUTTONS.iter();
        (all.find(|(_, one)| *one == button)).map(|(key, _)| Self {
            key: *key,
            ..Self::default()
        })
    }

    /// The key just pressed with the ones held; `None` until it is a key that
    /// can start something.
    pub fn pressed(key: Key, held: &BTreeSet<Key>) -> Option<Self> {
        let any = |keys: [Key; 2]| keys.iter().any(|key| held.contains(key));
        (!HELD_WITH.contains(&key)).then(|| Self {
            key,
            ctrl: any([0x1d, 0x11d]),
            alt: any([0x38, 0x138]),
            shift: any([0x2a, 0x36]),
        })
    }

    pub fn alone(&self) -> bool {
        !(self.ctrl || self.alt || self.shift)
    }

    /// Windows takes the key away from every program: alone, only one the PC
    /// can be used without.
    fn is_spare(&self) -> bool {
        let function = (F1..=0x44).contains(&self.key) || self.key == F11;
        // ScrLk, Pause, Ins, and the numbers at the side.
        function || matches!(self.key, 0x46 | PAUSE | 0x152 | 0x47..=0x53 | 0x37 | 0x135)
    }

    /// Why it can't be a shortcut.
    pub fn problem(&self) -> Option<Problem> {
        if self.key == 0 || HELD_WITH.contains(&self.key) {
            Some(Problem::NoTrigger)
        } else if matches!(self.key, F12 | ESC) {
            Some(Problem::Reserved)
        } else if !(self.ctrl || self.alt || self.is_spare() || self.button().is_some()) {
            Some(Problem::NeedsMore)
        } else {
            None
        }
    }

    /// "Ctrl + Alt + F1"; `label` says what is on the last key.
    pub fn title(&self, label: impl Fn(Key) -> String) -> String {
        let mut title = String::new();
        for (held, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ] {
            if held {
                title += name;
                title += " + ";
            }
        }
        if matches!(self.key, 0x47..=0x53 | 0x37 | 0x135 | 0x11c) {
            title += "Num ";
        }
        title + &label(self.key)
    }
}

/// How many times a macro plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    #[default]
    Once,
    Times(u32),
    /// While its key is down.
    Held,
    /// Until its key is pressed again.
    Loop,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macro {
    pub name: String,
    pub trigger: Trigger,
    pub repeat: Repeat,
    /// The wait between one time and the next.
    pub gap_ms: u32,
    pub strokes: Vec<Stroke>,
    /// `None`: it plays wherever the user is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<Target>,
    /// Only in files of the first version, in place of `trigger`.
    #[serde(skip_serializing)]
    pub slot: Option<u8>,
}

/// Why a macro can't be saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    NoKeys,
    NoTrigger,
    /// F12 belongs to debuggers and Esc ends a recording.
    Reserved,
    /// Alone, this key is needed to write.
    NeedsMore,
    /// Ctrl, Alt or Shift would mix with the keys played.
    HeldAlone,
    /// It would start itself again: Num 7 without NumLock is Home.
    Itself,
    /// Another macro starts with it.
    Used,
    /// It waits for a program that was not chosen.
    NoProgram,
    /// In a window of its own it can't click where the pointer is.
    NoPlace,
}

impl Macro {
    /// Keys pressed and mouse steps.
    pub fn steps(&self) -> usize {
        let counts = |one: &&Stroke| !matches!(one.act, Act::Key { down: false, .. });
        self.strokes.iter().filter(counts).count()
    }

    /// How long one time lasts.
    pub fn lasts(&self) -> Duration {
        let one = |one: &Stroke| u64::from(one.wait_ms) + u64::from(one.act.lasts_ms());
        Duration::from_millis(self.strokes.iter().map(one).sum())
    }

    /// Whether it leaves the pointer and the keyboard to the user.
    pub fn is_apart(&self) -> bool {
        (self.target.as_ref()).is_some_and(|target| target.way == Way::Window)
    }

    /// Another program, or none. The places chosen in the old one mean nothing
    /// in the new one.
    pub fn aim(&mut self, target: Option<Target>) {
        let file = |target: &Option<Target>| target.as_ref().map(|one| one.file.clone());
        let same = file(&self.target) == file(&target);
        self.target = target;
        if same {
            return;
        }
        for stroke in &mut self.strokes {
            if let Act::Click { at, .. } | Act::Wheel { at, .. } = &mut stroke.act {
                *at = None;
            }
        }
        (self.strokes).retain(|one| !matches!(one.act, Act::Drag { .. } | Act::Move { .. }));
    }

    /// The wait before the next time.
    pub fn gap(&self) -> Duration {
        let gap = Duration::from_millis(self.gap_ms.into());
        gap.max(SHORTEST_TURN.saturating_sub(self.lasts()))
    }

    /// Alone, before looking at the other macros.
    fn problem(&self) -> Option<Problem> {
        let trigger = self.trigger;
        let itself = |one: &Stroke| match one.act {
            Act::Key { key, .. } => trigger.button().is_none() && (key ^ trigger.key) & 0x7f == 0,
            Act::Click { click: button, .. } | Act::Drag { drag: button, .. } => {
                trigger.button() == Some(button)
            }
            _ => false,
        };
        if self.steps() == 0 {
            Some(Problem::NoKeys)
        } else if let Some(problem) = trigger.problem() {
            Some(problem)
        } else if self.repeat == Repeat::Held && !trigger.alone() {
            Some(Problem::HeldAlone)
        } else if !self.is_apart() && self.strokes.iter().any(itself) {
            Some(Problem::Itself)
        } else if (self.target.as_ref()).is_some_and(|one| one.file.as_os_str().is_empty()) {
            Some(Problem::NoProgram)
        } else if self.is_apart()
            && (self.strokes.iter()).any(|one| one.act.is_mouse() && one.act.places().is_empty())
        {
            Some(Problem::NoPlace)
        } else {
            None
        }
    }

    /// Every key that goes down comes up, and nothing is out of its limits.
    fn made_safe(mut self) -> Self {
        self.strokes = balanced(self.strokes);
        if let Repeat::Times(times) = &mut self.repeat {
            *times = (*times).clamp(2, MOST_TIMES);
        }
        self.gap_ms = self.gap_ms.min(LONGEST_GAP_MS);
        self.name = self.name.trim().chars().take(LONGEST_NAME).collect();
        self
    }

    /// Presses and lets go `key` after the stroke `after`, or at the end.
    /// Where the new press is.
    pub fn insert(&mut self, key: Key, after: Option<usize>) -> usize {
        let tap = [true, false].map(|down| Stroke::key(key, down, TAP_MS));
        self.put(&tap, after)
    }

    /// Adds a mouse step after the stroke `after`, or at the end. Where it is.
    pub fn insert_act(&mut self, act: Act, after: Option<usize>) -> usize {
        let wait_ms = TAP_MS;
        self.put(&[Stroke { act, wait_ms }], after)
    }

    fn put(&mut self, new: &[Stroke], after: Option<usize>) -> usize {
        let at = after.map_or(self.strokes.len(), |after| {
            (after + 1).min(self.strokes.len())
        });
        self.strokes.splice(at..at, new.iter().copied());
        at
    }

    /// Takes away a press with its release, or a release with its press.
    pub fn remove(&mut self, at: usize) {
        if let Some(other) = self.partner(at) {
            self.strokes.remove(at.max(other));
            self.strokes.remove(at.min(other));
        } else if at < self.strokes.len() {
            self.strokes.remove(at);
        }
    }

    /// Takes away more strokes at once, each with its press or its release.
    pub fn remove_all(&mut self, steps: &BTreeSet<usize>) {
        let gone = self.with_partners(steps);
        let mut at = 0..;
        self.strokes
            .retain(|_| at.next().is_none_or(|at| !gone.contains(&at)));
    }

    /// Another key in place of the chosen ones, pressed and let go. The other
    /// kinds of steps stay.
    pub fn rekey(&mut self, steps: &BTreeSet<usize>, to: Key) {
        if !sendable(to) {
            return;
        }
        for at in self.with_partners(steps) {
            if let Some(Act::Key { key, .. }) = self.strokes.get_mut(at).map(|one| &mut one.act) {
                *key = to;
            }
        }
        // Two keys held together can be the same one now.
        self.strokes = balanced(std::mem::take(&mut self.strokes));
    }

    fn with_partners(&self, steps: &BTreeSet<usize>) -> BTreeSet<usize> {
        let partners = steps.iter().filter_map(|at| self.partner(*at));
        steps.iter().copied().chain(partners).collect()
    }

    fn partner(&self, at: usize) -> Option<usize> {
        let Act::Key { key, down } = self.strokes.get(at)?.act else {
            return None;
        };
        let other = Act::Key { key, down: !down };
        let same = |(_, one): &(usize, &Stroke)| one.act == other;
        let mut all = self.strokes.iter().enumerate();
        if down {
            all.skip(at).find(same).map(|(at, _)| at)
        } else {
            all.rfind(|other| other.0 < at && same(other))
                .map(|(at, _)| at)
        }
    }

    /// Moves a stroke one place; false where the same key would come up
    /// before it goes down, or at the ends.
    pub fn move_by_one(&mut self, at: usize, later: bool) -> bool {
        let to = if later { at + 1 } else { at.wrapping_sub(1) };
        let (Some(one), Some(other)) = (self.strokes.get(at), self.strokes.get(to)) else {
            return false;
        };
        if let (Act::Key { key, .. }, Act::Key { key: other, .. }) = (one.act, other.act)
            && key == other
        {
            return false;
        }
        self.strokes.swap(at, to);
        true
    }
}

/// Whether what is searched is in the words of a step or of a macro: every word
/// typed starts one of them, so that "a" is the key A and not every "drag".
pub fn finds(words: &str, query: &str) -> bool {
    let split = |text: &str| -> Vec<String> {
        let parts = text.split_whitespace().flat_map(|part| match part {
            // The key, and not what is between two numbers.
            "," => vec![part],
            _ => part.split(',').filter(|one| !one.is_empty()).collect(),
        });
        parts.map(str::to_lowercase).collect()
    };
    let words = split(words);
    (split(query).iter()).all(|one| words.iter().any(|word| word.starts_with(one)))
}

/// What was heard while recording, as a macro plays it. The first wait has
/// nothing before it to be measured from.
pub fn strokes(heard: &[Event]) -> Vec<Stroke> {
    let mut last: Option<Duration> = None;
    let mut heard: Vec<Stroke> = (heard.iter())
        .filter_map(|event| match event.what {
            What::Key { key, down } => {
                let since = last.map_or(0, |last| event.at.saturating_sub(last).as_millis());
                last = Some(event.at);
                Some(Stroke::key(key, down, since as u32))
            }
            _ => None,
        })
        .collect();
    // A key held since before the recording: its release is no step.
    let first = heard
        .iter()
        .position(|one| matches!(one.act, Act::Key { down: true, .. }));
    heard.drain(..first.unwrap_or(heard.len()));
    if let Some(first) = heard.first_mut() {
        first.wait_ms = 0;
    }
    balanced(heard)
}

/// Pause has a code of its own that can't be sent back.
fn sendable(key: Key) -> bool {
    key & !(EXTENDED | 0x7f) == 0 && key & 0x7f != 0
}

/// Every key that goes down comes up, and it neither waits nor lasts too long.
/// A press repeated while its key is down gives its wait to the next step.
fn balanced(all: Vec<Stroke>) -> Vec<Stroke> {
    let mut strokes: Vec<Stroke> = Vec::new();
    let mut held = BTreeSet::new();
    let mut total = 0;
    let mut waited: u32 = 0;
    for Stroke { act, wait_ms } in all {
        let act = act.within_limits();
        waited = waited.saturating_add(wait_ms);
        if let Act::Key { key, down } = act
            && (!sendable(key) || down == held.contains(&key))
        {
            continue;
        }
        let wait_ms = std::mem::take(&mut waited).min(LONGEST_WAIT_MS);
        let lasts = wait_ms + act.lasts_ms();
        // Room is left to let every key go.
        if strokes.len() + held.len() + 1 >= MOST_STROKES || total + lasts > LONGEST_MS {
            break;
        }
        total += lasts;
        match act {
            Act::Key { key, down: true } => drop(held.insert(key)),
            Act::Key { key, .. } => drop(held.remove(&key)),
            _ => {}
        }
        strokes.push(Stroke { act, wait_ms });
    }
    strokes.extend(held.into_iter().map(|key| Stroke::key(key, false, 10)));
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macros {
    pub on: bool,
    pub list: Vec<Macro>,
}

/// Whether two macros can have the same key: each only with its own program in
/// front, and only one program is.
fn apart(one: &Macro, other: &Macro) -> bool {
    match (&one.target, &other.target) {
        (Some(one), Some(other)) => {
            one.way == Way::Front && other.way == Way::Front && one.file != other.file
        }
        _ => false,
    }
}

impl Macros {
    /// A file changed by hand can't leave a key down or play what the page
    /// would not save.
    pub fn from_json(text: &str) -> Self {
        let read: Self = serde_json::from_str(text).unwrap_or_default();
        let mut all = Self {
            on: read.on,
            list: Vec::new(),
        };
        for mut one in read.list {
            if let Some(trigger) = one.slot.take().and_then(Trigger::from_slot) {
                one.trigger = trigger;
            }
            let _ = all.save(None, one);
        }
        all
    }

    /// Why `one` can't take the place `at`, or a new one.
    pub fn problem(&self, at: Option<usize>, one: &Macro) -> Option<Problem> {
        one.problem().or_else(|| {
            let mut others = self.list.iter().enumerate();
            others
                .any(|(other, has)| {
                    Some(other) != at && has.trigger == one.trigger && !apart(has, one)
                })
                .then_some(Problem::Used)
        })
    }

    pub fn is_full(&self) -> bool {
        self.list.len() >= MOST_MACROS
    }

    pub fn save(&mut self, at: Option<usize>, one: Macro) -> Result<(), Problem> {
        let one = one.made_safe();
        if let Some(problem) = self.problem(at, &one) {
            return Err(problem);
        }
        if let Some(place) = at.and_then(|at| self.list.get_mut(at)) {
            *place = one;
        } else if !self.is_full() {
            self.list.push(one);
        }
        Ok(())
    }

    /// The first of Ctrl + Alt + F1 … F11 without a macro.
    pub fn free(&self) -> Trigger {
        (1..=11)
            .filter_map(Trigger::from_slot)
            .find(|free| self.list.iter().all(|one| one.trigger != *free))
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::sign;

    const A: Key = 0x1e;
    const B: Key = 0x30;

    fn key(ms: u64, key: Key, down: bool) -> Event {
        Event {
            at: Duration::from_millis(ms),
            what: What::Key { key, down },
        }
    }

    fn tapping(key: Key, trigger: Trigger) -> Macro {
        let mut one = Macro {
            trigger,
            ..Default::default()
        };
        one.insert(key, None);
        one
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
        assert_eq!(
            made,
            [
                Stroke::key(A, true, 0),
                Stroke::key(A, false, 100),
                Stroke::key(B, true, 5000),
                Stroke::key(B, false, 10)
            ]
        );
        let many: Vec<Event> = (0..5000)
            .map(|ms| key(ms, 0x10 + (ms / 2 % 20) as Key, ms % 2 == 0))
            .collect();
        let long = strokes(&many);
        assert!(long.len() <= MOST_STROKES);
        let down = |one: &&Stroke| matches!(one.act, Act::Key { down: true, .. });
        assert_eq!(long.iter().filter(down).count() * 2, long.len());
        assert_eq!(strokes(&[key(0, PAUSE, true), key(9, PAUSE, false)]), []);
    }

    #[test]
    fn the_esc_that_ends_a_recording_is_not_in_it() {
        let mut heard = vec![key(0, A, true), key(50, A, false), key(100, ESC, true)];
        heard.push(key(130, ESC, true));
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
            {"trigger":{"key":16},"strokes":[{"key":31,"down":true,"wait_ms":0}]},
            {"trigger":{"key":63},"repeat":{"times":90000},
             "strokes":[{"key":31,"down":true,"wait_ms":0}]},
            {"slot":3,"strokes":[]}]}"#;
        let read = Macros::from_json(text);
        assert_eq!(read.list.len(), 2);
        // The first version's file becomes Ctrl + Alt + F2.
        let first = &read.list[0];
        assert_eq!(
            first.trigger.title(|key| sign(key).unwrap().into()),
            "Ctrl + Alt + F2"
        );
        assert_eq!(first.repeat, Repeat::Once);
        assert_eq!(first.strokes.len(), 2);
        assert!(first.lasts() < Duration::from_secs(10));
        assert_eq!(read.list[1].repeat, Repeat::Times(MOST_TIMES));
        assert_eq!(Some(read.free()), Trigger::from_slot(1));
        assert_eq!(Macros::from_json("no"), Macros::default());
        assert!(!Macros::default().on);
        let written = serde_json::to_string(&read).unwrap();
        assert_eq!(Macros::from_json(&written), read);
    }

    #[test]
    fn a_trigger_never_takes_a_key_needed_to_write() {
        let none = BTreeSet::new();
        let with = |keys: &[Key]| keys.iter().copied().collect::<BTreeSet<_>>();
        assert_eq!(Trigger::pressed(0x1d, &none), None);
        let all = Macros::default();
        let check = |trigger, repeat| {
            let mut one = tapping(A, trigger);
            one.repeat = repeat;
            all.problem(None, &one)
        };
        let q = |held: &[Key]| Trigger::pressed(0x10, &with(held)).unwrap();
        let f5 = |held: &[Key]| Trigger::pressed(0x3f, &with(held)).unwrap();
        assert_eq!(check(q(&[]), Repeat::Once), Some(Problem::NeedsMore));
        assert_eq!(check(q(&[0x2a]), Repeat::Once), Some(Problem::NeedsMore));
        assert_eq!(check(q(&[0x1d]), Repeat::Once), None);
        assert_eq!(check(f5(&[]), Repeat::Held), None);
        assert_eq!(check(f5(&[0x1d]), Repeat::Held), Some(Problem::HeldAlone));
        assert_eq!(
            check(Trigger::default(), Repeat::Once),
            Some(Problem::NoTrigger)
        );
        let f12 = Trigger::pressed(F12, &with(&[0x1d])).unwrap();
        assert_eq!(check(f12, Repeat::Once), Some(Problem::Reserved));
        let itself = Trigger::pressed(A, &with(&[0x1d])).unwrap();
        assert_eq!(check(itself, Repeat::Once), Some(Problem::Itself));
    }

    #[test]
    fn two_macros_never_start_with_the_same_key() {
        let mut all = Macros::default();
        let first = tapping(A, all.free());
        all.save(None, first.clone()).unwrap();
        assert_eq!(all.save(None, first.clone()), Err(Problem::Used));
        assert_eq!(all.save(Some(0), tapping(B, first.trigger)), Ok(()));
        assert_eq!(all.list.len(), 1);
        assert_eq!(all.list[0].strokes[0], Stroke::key(B, true, TAP_MS));
        while !all.is_full() && all.free() != Trigger::default() {
            all.save(None, tapping(A, all.free())).unwrap();
        }
        assert_eq!(all.list.len(), 11);
    }

    #[test]
    fn the_keys_of_a_macro_can_be_changed() {
        let mut one = tapping(A, Trigger::default());
        assert_eq!(one.insert(B, Some(0)), 1);
        let order = |one: &Macro| {
            (one.strokes.iter())
                .map(|one| match one.act {
                    Act::Key { key, down } => (key, down),
                    _ => (0, false),
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(order(&one), [(A, true), (B, true), (B, false), (A, false)]);
        // B can't come up before it goes down.
        assert!(!one.move_by_one(1, true));
        assert!(one.move_by_one(1, false));
        assert_eq!(order(&one)[0], (B, true));
        assert!(!one.move_by_one(0, false));
        one.remove(2);
        assert_eq!(order(&one), [(A, true), (A, false)]);
        one.remove(0);
        assert!(one.strokes.is_empty());
    }

    #[test]
    fn a_loop_leaves_room_for_the_rest() {
        let mut one = tapping(A, Trigger::default());
        assert_eq!(one.gap(), Duration::ZERO);
        for stroke in &mut one.strokes {
            stroke.wait_ms = 0;
        }
        assert_eq!(one.gap(), SHORTEST_TURN);
        one.gap_ms = 300;
        assert_eq!(one.gap(), Duration::from_millis(300));
    }

    const P: Point = Point { x: -40, y: 900 };

    fn click(at: Option<Point>) -> Act {
        Act::Click {
            click: Button::Left,
            times: 2,
            hold_ms: 30,
            at,
        }
    }

    fn aimed(way: Way, file: &str) -> Option<Target> {
        Some(Target {
            name: "Game".into(),
            file: file.into(),
            folder: true,
            way,
        })
    }

    /// A file as the versions before the mouse wrote it.
    #[test]
    fn a_macro_of_only_keys_reads_as_before() {
        let text = r#"{"on":true,"list":[{"name":"Email","trigger":{"key":59,"ctrl":true,
            "alt":true,"shift":false},"repeat":{"times":3},"gap_ms":200,"strokes":[
            {"key":30,"down":true,"wait_ms":0},{"key":30,"down":false,"wait_ms":80}]}]}"#;
        let read = Macros::from_json(text);
        let one = &read.list[0];
        assert_eq!(
            one.strokes,
            [Stroke::key(A, true, 0), Stroke::key(A, false, 80)]
        );
        assert_eq!((one.target.clone(), one.steps()), (None, 1));
    }

    #[test]
    fn mouse_steps_are_written_and_read_whole() {
        let mut one = tapping(A, Macros::default().free());
        for act in [
            click(Some(P)),
            click(None),
            Act::Drag {
                drag: Button::Right,
                from: P,
                to: Point { x: 3, y: 4 },
                ms: 300,
            },
            Act::Move { go: P, ms: 0 },
            Act::Wheel {
                wheel: -3,
                at: None,
            },
        ] {
            one.insert_act(act, None);
        }
        one.target = aimed(Way::Front, r"C:\Games\Game");
        let mut all = Macros::default();
        all.save(None, one.clone()).unwrap();
        assert_eq!(all.list[0], one);
        let text = serde_json::to_string(&all).unwrap();
        assert_eq!(Macros::from_json(&text), all);
        assert_eq!(one.steps(), 6);
    }

    #[test]
    fn mouse_steps_stay_within_their_limits() {
        let mut one = Macro::default();
        let wild = Act::Click {
            click: Button::Left,
            times: 200,
            hold_ms: 0,
            at: None,
        };
        one.insert_act(wild, None);
        one.insert_act(
            Act::Wheel {
                wheel: i32::MIN,
                at: None,
            },
            None,
        );
        let safe = one.made_safe();
        assert_eq!(
            safe.strokes[0].act,
            Act::Click {
                click: Button::Left,
                times: 3,
                hold_ms: SHORTEST_HOLD_MS,
                at: None
            }
        );
        let least = Act::Wheel {
            wheel: -MOST_NOTCHES,
            at: None,
        };
        assert_eq!(safe.strokes[1].act, least);
        assert!(safe.lasts() > Duration::from_secs(1));
    }

    #[test]
    fn a_macro_in_its_own_window_needs_a_program_and_places() {
        let all = Macros::default();
        let mut one = Macro {
            trigger: all.free(),
            target: aimed(Way::Window, ""),
            ..Default::default()
        };
        one.insert_act(click(None), None);
        assert_eq!(all.problem(None, &one), Some(Problem::NoProgram));
        one.aim(aimed(Way::Window, "game.exe"));
        assert_eq!(all.problem(None, &one), Some(Problem::NoPlace));
        one.strokes.clear();
        one.insert_act(click(Some(P)), None);
        one.insert_act(Act::Move { go: P, ms: 0 }, None);
        assert_eq!(all.problem(None, &one), None);
        // The same program another way keeps the places; another one doesn't.
        one.aim(aimed(Way::Front, "game.exe"));
        assert_eq!(one.strokes.len(), 2);
        one.aim(None);
        assert_eq!(one.strokes.len(), 1);
        assert!(one.strokes[0].act.places().is_empty());
    }

    #[test]
    fn one_key_can_start_a_macro_in_each_program() {
        let mut all = Macros::default();
        let with = |target| Macro {
            target,
            ..tapping(A, Macros::default().free())
        };
        all.save(None, with(aimed(Way::Front, "one.exe"))).unwrap();
        all.save(None, with(aimed(Way::Front, "two.exe"))).unwrap();
        for target in [
            aimed(Way::Front, "one.exe"),
            aimed(Way::Window, "three.exe"),
            None,
        ] {
            assert_eq!(all.problem(None, &with(target)), Some(Problem::Used));
        }
    }

    #[test]
    fn a_side_button_starts_a_macro_that_does_not_click_it() {
        let trigger = Trigger::of_button(Button::Back).unwrap();
        assert_eq!(trigger.button(), Some(Button::Back));
        assert_eq!(Trigger::of_button(Button::Left), None);
        let mut one = Macro {
            trigger,
            repeat: Repeat::Held,
            ..Default::default()
        };
        one.insert_act(click(None), None);
        let all = Macros::default();
        assert_eq!(all.problem(None, &one), None);
        let back = Act::Click {
            click: Button::Back,
            times: 1,
            hold_ms: 30,
            at: None,
        };
        one.insert_act(back, None);
        assert_eq!(all.problem(None, &one), Some(Problem::Itself));
    }

    #[test]
    fn many_steps_change_together() {
        let mut one = Macro::default();
        one.insert(A, None);
        one.insert_act(click(None), None);
        one.insert(B, None);
        // The press of A and the release of B: their other halves follow.
        one.rekey(&[0, 2, 4].into(), 0x20);
        let keys = |one: &Macro| -> Vec<Key> {
            let keys = one.strokes.iter().filter_map(|one| match one.act {
                Act::Key { key, .. } => Some(key),
                _ => None,
            });
            keys.collect()
        };
        assert_eq!(keys(&one), [0x20; 4]);
        // Pause can't be sent: nothing changes.
        one.rekey(&[0].into(), PAUSE);
        assert_eq!(keys(&one), [0x20; 4]);
        one.remove_all(&[1, 2].into());
        assert_eq!((one.strokes.len(), keys(&one).len()), (2, 2));
        // Two keys held together become one.
        one.strokes = [(A, true), (B, true), (A, false), (B, false)]
            .map(|(key, down)| Stroke::key(key, down, 10))
            .to_vec();
        one.rekey(&[0, 1].into(), 0x20);
        assert_eq!(one.strokes.len(), 2);
    }

    #[test]
    fn a_search_finds_a_key_or_a_place() {
        for (words, query, found) in [
            ("↓ A", "a", true),
            ("↓ Alt", "a", true),
            ("Trascina 5, 8 → 9, 7", "a", false),
            ("Clic 420, 310", "420, 310", true),
            ("Clic 420, 310", "420,310", true),
            ("Clic 420, 310", "clic 42", true),
            ("Clic 420, 310", "310 500", false),
            ("↓ ,", ",", true),
            ("Clic 420, 310", ",", false),
            ("↑ B", " ", true),
        ] {
            assert_eq!(finds(words, query), found, "{words} / {query}");
        }
    }
}
