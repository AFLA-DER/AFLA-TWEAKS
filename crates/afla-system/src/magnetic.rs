//! Keyboards with magnetic switches: reading how each key acts and changing it.

use afla_core::keymap::Keymap;
use afla_core::magnetic::*;

use crate::hid::{self, Part, Talk, Trouble};
use crate::via::{self, Answers, id, is_via, say};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keyboard {
    pub name: String,
    pub id: String,
    pub model: Model,
    /// What its keys mean, to know which ones they are.
    pub keymap: Keymap,
    /// The set of values in use, and how many there are.
    pub profile: u8,
    pub profiles: u8,
    /// The values of the keys that have none of their own.
    pub whole: Switch,
    pub keys: Vec<(Place, Acts)>,
    pub pairs: Vec<Pair>,
    /// How many keys can have steps, and how many pairs there can be.
    pub most: (usize, usize),
    /// How it works as a game controller, when it can.
    pub pad: Option<PadMode>,
}

fn is_known(part: &Part) -> Option<Model> {
    (is_via(part))
        .then(|| model(part.vendor, part.product))
        .flatten()
}

/// The first keyboard with magnetic switches this app can set.
pub fn keyboard() -> Option<Keyboard> {
    let _one = via::alone();
    let (part, model) = hid::parts()
        .into_iter()
        .find_map(|part| is_known(&part).map(|model| (part, model)))?;
    let talk = part.talk().ok()?;
    let name = part.open_shared().map(|open| open.names().0);
    let keymap = via::keymap(&talk, part.vendor, part.product).ok()?;
    let info = whose(&talk, model).ok()?;
    let now = read(&talk, model, &info, info.profile).ok()?;
    let place = |at: usize| {
        let columns = usize::from(model.columns);
        ((at / columns) as u8, (at % columns) as u8)
    };
    let real: Vec<Place> = keymap.places().collect();
    let keys = (now.keys.iter().enumerate())
        .map(|(at, acts)| (place(at), *acts))
        .filter(|(place, _)| real.contains(place))
        .collect();
    Some(Keyboard {
        name: name.unwrap_or_default(),
        id: id(&part),
        model,
        keymap,
        profile: info.profile,
        profiles: info.profiles,
        whole: now.whole,
        keys,
        most: (now.steps.into(), now.pairs.len()),
        pairs: now.pairs.into_iter().flatten().collect(),
        pad: say(&talk, ask_pad(), pad).ok(),
    })
}

/// What it says of its sets of values, when they are laid out as this app
/// knows them.
fn whose(who: &dyn Answers, model: Model) -> Result<Info, Trouble> {
    let now = say(who, ask_info(), info)?;
    if now.is_of(model) {
        Ok(now)
    } else {
        Err(Trouble::Refused)
    }
}

fn read(who: &dyn Answers, model: Model, info: &Info, of: u8) -> Result<Profile, Trouble> {
    let count = info.bytes(model);
    let mut all = Vec::with_capacity(count.into());
    for from in (0..count).step_by(AT_ONCE.into()) {
        let sent = ask_bytes(of, from, AT_ONCE.min(count - from));
        all.extend(say(who, sent, bytes)?);
    }
    Profile::read(info, model, &all).ok_or(Trouble::Refused)
}

fn open(id: &str) -> Result<(Talk, Model), Trouble> {
    let (part, model) = (hid::parts().into_iter())
        .find_map(|part| {
            let model = is_known(&part).filter(|_| via::id(&part) == id)?;
            Some((part, model))
        })
        .ok_or(Trouble::Asleep)?;
    Ok((part.talk()?, model))
}

/// Gives their values to some keys of the set `of`, leaves only these `pairs`
/// when they are given, and reads all again. They last until the keyboard is
/// unplugged, unless it has to `keep` them.
pub fn change(
    id: &str,
    of: u8,
    keys: &[(Place, Acts)],
    pairs: Option<&[Pair]>,
    keep: bool,
) -> Result<(), Trouble> {
    let _one = via::alone();
    let (talk, model) = open(id)?;
    let info = whose(&talk, model)?;
    let tell = |sent| via::tell(&talk, sent, done);
    let now = read(&talk, model, &info, of)?;
    let all = (now.change(of, model, keys, pairs)).ok_or(Trouble::Refused)?;
    all.into_iter().try_for_each(tell)?;
    if !read(&talk, model, &info, of)?.has(model, keys, pairs) {
        return Err(Trouble::Refused);
    }
    if keep { tell(save(of)) } else { Ok(()) }
}

/// Uses another of its sets of values.
pub fn choose(id: &str, profile: u8) -> Result<(), Trouble> {
    let _one = via::alone();
    let (talk, model) = open(id)?;
    via::tell(&talk, afla_core::magnetic::choose(profile), done)?;
    if whose(&talk, model)?.profile == profile {
        Ok(())
    } else {
        Err(Trouble::Refused)
    }
}

/// How it works as a game controller. The keyboard keeps it.
pub fn set_pad(id: &str, mode: PadMode) -> Result<(), Trouble> {
    let _one = via::alone();
    let (talk, _) = open(id)?;
    say(&talk, tell_pad(mode), pad_told)?;
    if say(&talk, ask_pad(), pad)? == mode {
        Ok(())
    } else {
        Err(Trouble::Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `cargo test -p afla-system magnetic:: -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's keyboards"]
    fn what_this_pc_has() {
        println!("{:#?}", keyboard());
    }
}
