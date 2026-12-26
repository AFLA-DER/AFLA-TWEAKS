//! Keyboards with magnetic switches: reading how each key acts and changing it.

use std::time::Duration;

use afla_core::input::Key;
use afla_core::key_lights::{Report, VIA_REPORT, VIA_USAGE};
use afla_core::magnetic::*;

use crate::hid::{self, Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(250);

/// A key, where it is wired and how it acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wired {
    pub place: Place,
    /// The key of the drawing; `None` for one it doesn't have, as Fn.
    pub key: Option<Key>,
    pub switch: Switch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keyboard {
    pub name: String,
    /// The maker's number and the model's.
    pub id: String,
    pub model: Model,
    /// The set of values in use, one of three.
    pub profile: u8,
    /// The values of the keys that have none of their own.
    pub whole: Switch,
    pub keys: Vec<Wired>,
}

fn id(part: &Part) -> String {
    format!("{:04x}-{:04x}", part.vendor, part.product)
}

fn is_known(part: &Part) -> Option<Model> {
    (part.usage == VIA_USAGE
        && usize::from(part.lengths.output) == VIA_REPORT
        && usize::from(part.lengths.input) == VIA_REPORT)
        .then(|| model(part.vendor, part.product))
        .flatten()
}

/// Sends a message and reads its own answer.
fn say<T>(
    talk: &Talk,
    sent: Report,
    answer: impl Fn(&Report, &[u8]) -> Option<T>,
) -> Result<T, Trouble> {
    talk.ask(&sent, WITHIN, |heard| answer(&sent, heard))
}

/// The first keyboard with magnetic switches this app can set.
pub fn keyboard() -> Option<Keyboard> {
    let (part, model) = hid::parts()
        .into_iter()
        .find_map(|part| is_known(&part).map(|model| (part, model)))?;
    let talk = part.talk().ok()?;
    let name = part.open_shared().map(|open| open.names().0);
    let (profile, whole, keys) = read(&talk, model).ok()?;
    Some(Keyboard {
        name: name.unwrap_or_default(),
        id: id(&part),
        model,
        profile,
        whole,
        keys,
    })
}

/// The set of values in use, when they are laid out as this app knows them.
fn profile(talk: &Talk, model: Model) -> Result<u8, Trouble> {
    let now = say(talk, ask_info(), info)?;
    if !now.is_of(model) {
        return Err(Trouble::Refused);
    }
    Ok(now.profile)
}

fn read(talk: &Talk, model: Model) -> Result<(u8, Switch, Vec<Wired>), Trouble> {
    let profile = profile(talk, model)?;
    let mut all = all_switches(talk, model, profile)?.into_iter();
    let whole = all.next().ok_or(Trouble::Refused)?;
    let layer = say(talk, ask_layer(), layer)?;
    let mut meanings = Vec::new();
    for from in (0..model.keys()).step_by(MEANINGS.into()) {
        let count = MEANINGS.min(model.keys() - from);
        meanings.extend(say(talk, ask_keys(model, layer, from, count), keys)?);
    }
    let wired = (all.zip(meanings).enumerate())
        // No key is there.
        .filter(|(_, (_, meaning))| *meaning != 0)
        .map(|(at, (switch, meaning))| Wired {
            place: place(model, at),
            key: drawn(meaning),
            switch,
        });
    Ok((profile, whole, wired.collect()))
}

fn place(model: Model, at: usize) -> Place {
    let columns = usize::from(model.columns);
    ((at / columns) as u8, (at % columns) as u8)
}

/// The values of the whole keyboard and then of every place.
fn all_switches(talk: &Talk, model: Model, profile: u8) -> Result<Vec<Switch>, Trouble> {
    let count = model.keys() + 1;
    let mut all = Vec::with_capacity(count.into());
    for from in (0..count).step_by(AT_ONCE.into()) {
        let sent = ask_switches(profile, from, AT_ONCE.min(count - from));
        for bytes in say(talk, sent, switches)? {
            all.push(Switch::read(bytes).ok_or(Trouble::Refused)?);
        }
    }
    // The whole keyboard has nothing else to follow.
    if all[0].mode == Mode::Whole {
        return Err(Trouble::Refused);
    }
    Ok(all)
}

fn open(id: &str) -> Result<(Talk, Model), Trouble> {
    let (part, model) = (hid::parts().into_iter())
        .find_map(|part| {
            let model = is_known(&part).filter(|_| self::id(&part) == id)?;
            Some((part, model))
        })
        .ok_or(Trouble::Asleep)?;
    Ok((part.talk()?, model))
}

/// Gives their values to some keys of the set `of` and reads them again. They
/// last until the keyboard is unplugged, unless it has to `keep` them.
pub fn change(id: &str, of: u8, keys: &[(Place, Switch)], keep: bool) -> Result<(), Trouble> {
    let (talk, model) = open(id)?;
    profile(&talk, model)?;
    let fits = |((row, column), switch): &(Place, Switch)| {
        *row < model.rows && *column < model.columns && switch.fits()
    };
    if !keys.iter().all(fits) {
        return Err(Trouble::Refused);
    }
    let tell = |sent| match say(&talk, sent, done)? {
        true => Ok(()),
        false => Err(Trouble::Refused),
    };
    for (switch, places) in together(keys) {
        tell(afla_core::magnetic::tell(of, switch, &places))?;
    }
    let now = all_switches(&talk, model, of)?;
    let at = |(row, column): Place| {
        1 + usize::from(row) * usize::from(model.columns) + usize::from(column)
    };
    if !keys
        .iter()
        .all(|(place, switch)| now[at(*place)] == *switch)
    {
        return Err(Trouble::Refused);
    }
    if keep { tell(save(of)) } else { Ok(()) }
}

/// The keys with the same values go in one message.
fn together(keys: &[(Place, Switch)]) -> Vec<(Switch, Vec<Place>)> {
    let mut groups: std::collections::BTreeMap<Switch, Vec<Place>> = Default::default();
    for (place, switch) in keys {
        groups.entry(*switch).or_default().push(*place);
    }
    groups.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_with_the_same_values_go_together() {
        let one = Switch {
            mode: Mode::Fixed,
            depth: 20,
            press: 4,
            release: 4,
        };
        let other = Switch { depth: 10, ..one };
        let groups = together(&[((0, 1), one), ((2, 3), other), ((4, 5), one)]);
        let wanted = vec![(other, vec![(2, 3)]), (one, vec![(0, 1), (4, 5)])];
        assert_eq!(groups, wanted);
    }

    #[test]
    fn a_place_is_its_row_and_its_column() {
        let model = model(0x3434, 0x0e60).unwrap();
        assert_eq!((place(model, 14), place(model, 15)), ((0, 14), (1, 0)));
    }

    /// `cargo test -p afla-system magnetic:: -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's keyboards"]
    fn what_this_pc_has() {
        println!("{:#?}", keyboard());
    }
}
