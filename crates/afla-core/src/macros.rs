//! Macros: the keys they play, what starts them and how they repeat.
//! `afla_system::input` plays them.

use std::collections::BTreeSet;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::input::{ESC, EXTENDED, Event, Key, PAUSE, What};

/// A press or a release, and the wait before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stroke {
    pub key: Key,
    pub down: bool,
    pub wait_ms: u32,
}

pub const MOST_MACROS: usize = 30;
pub const MOST_TIMES: u32 = 1_000;
pub const LONGEST_WAIT_MS: u32 = 5_000;
/// How long a key added by hand stays down, and the wait before it.
pub const TAP_MS: u32 = 50;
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
const HELD_WITH: [Key; 8] = [0x1d, 0x11d, 0x38, 0x138, 0x2a, 0x36, 0x15b, 0x15c];
const F1: Key = 0x3b;
const F11: Key = 0x57;
const F12: Key = 0x58;

impl Trigger {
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
}

impl Macro {
    /// Keys pressed, and how long one time lasts.
    pub fn presses(&self) -> usize {
        self.strokes.iter().filter(|stroke| stroke.down).count()
    }

    pub fn lasts(&self) -> Duration {
        Duration::from_millis(self.strokes.iter().map(|one| u64::from(one.wait_ms)).sum())
    }

    /// The wait before the next time.
    pub fn gap(&self) -> Duration {
        let gap = Duration::from_millis(self.gap_ms.into());
        gap.max(SHORTEST_TURN.saturating_sub(self.lasts()))
    }

    /// Alone, before looking at the other macros.
    fn problem(&self) -> Option<Problem> {
        let trigger = self.trigger;
        if self.strokes.iter().all(|stroke| !stroke.down) {
            Some(Problem::NoKeys)
        } else if trigger.key == 0 || HELD_WITH.contains(&trigger.key) {
            Some(Problem::NoTrigger)
        } else if matches!(trigger.key, F12 | ESC) {
            Some(Problem::Reserved)
        } else if !(trigger.ctrl || trigger.alt || trigger.is_spare()) {
            Some(Problem::NeedsMore)
        } else if self.repeat == Repeat::Held && !trigger.alone() {
            Some(Problem::HeldAlone)
        } else if self
            .strokes
            .iter()
            .any(|one| (one.key ^ trigger.key) & 0x7f == 0)
        {
            Some(Problem::Itself)
        } else {
            None
        }
    }

    /// Every key that goes down comes up, and nothing is out of its limits.
    fn made_safe(mut self) -> Self {
        let mut at = Duration::ZERO;
        let heard: Vec<Event> = self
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
        // The first wait has nothing before it to be measured from.
        let first = self.strokes.first().map_or(0, |one| one.wait_ms);
        self.strokes = strokes(&heard);
        if let Some(stroke) = self.strokes.first_mut() {
            stroke.wait_ms = first.min(LONGEST_WAIT_MS);
        }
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
        let at = after.map_or(self.strokes.len(), |after| {
            (after + 1).min(self.strokes.len())
        });
        let tap = [true, false].map(|down| Stroke {
            key,
            down,
            wait_ms: TAP_MS,
        });
        self.strokes.splice(at..at, tap);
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

    fn partner(&self, at: usize) -> Option<usize> {
        let one = self.strokes.get(at)?;
        let same = |(_, other): &(usize, &Stroke)| other.key == one.key && other.down != one.down;
        let mut all = self.strokes.iter().enumerate();
        if one.down {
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
        if one.key == other.key {
            return false;
        }
        self.strokes.swap(at, to);
        true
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
        let sendable = key & !(EXTENDED | 0x7f) == 0 && key & 0x7f != 0;
        if !sendable || down == held.contains(&key) {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Macros {
    pub on: bool,
    pub list: Vec<Macro>,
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
                .any(|(other, has)| Some(other) != at && has.trigger == one.trigger)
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
        assert_eq!(all.list[0].strokes[0].key, B);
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
                .map(|one| (one.key, one.down))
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
}
