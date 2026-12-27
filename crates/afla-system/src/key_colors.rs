//! A color for each key: reading them, changing them and showing them.

use std::collections::BTreeMap;

use afla_core::board::Size;
use afla_core::key_colors::*;
use afla_core::key_inside::MAKERS;
use afla_core::key_lights::{Channel, Value, answer, ask, tell};
use afla_core::keymap::{Keymap, Place};
use afla_core::magnetic;

use crate::hid::{self, Part, Talk, Trouble};
use crate::via::{self, Answers, id, is_via, say};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colors {
    pub name: String,
    pub id: String,
    /// What its keys mean, to know which ones they are.
    pub keymap: Keymap,
    pub size: Option<Size>,
    /// The light of each key.
    pub lights: BTreeMap<Place, u8>,
    pub kind: Kind,
    /// One for each light.
    pub colors: Vec<Color>,
}

fn is_known(part: &Part) -> bool {
    is_via(part) && MAKERS.contains(&part.vendor)
}

/// The first keyboard with a color for each key.
pub fn colors() -> Option<Colors> {
    let _one = via::alone();
    (hid::parts().iter())
        .filter(|part| is_known(part))
        .find_map(|part| {
            let talk = part.talk().ok()?;
            let has = say(&talk, ask_features(), features).ok()?;
            let keymap = has.then(|| via::keymap(&talk, part.vendor, part.product))?;
            let keymap = keymap.ok()?;
            let (kind, colors) = read(&talk).ok()?;
            let name = part.open_shared().map(|open| open.names().0);
            Some(Colors {
                name: name.unwrap_or_default(),
                id: id(part),
                size: magnetic::model(part.vendor, part.product).map(|model| model.size),
                lights: places(&talk, &keymap, colors.len()).ok()?,
                keymap,
                kind,
                colors,
            })
        })
}

fn places(
    who: &dyn Answers,
    keymap: &Keymap,
    count: usize,
) -> Result<BTreeMap<Place, u8>, Trouble> {
    let mut all = BTreeMap::new();
    for row in 0..keymap.rows {
        let lights = say(who, ask_where(row), found)?;
        let lights = (0..keymap.columns).zip(lights);
        all.extend(
            lights
                .filter_map(|(column, light)| Some(((row, column), light?)))
                .filter(|(_, light)| usize::from(*light) < count),
        );
    }
    Ok(all)
}

fn read(who: &dyn Answers) -> Result<(Kind, Vec<Color>), Trouble> {
    let count = say(who, ask_count(), one)?;
    let kind = Kind::from_number(say(who, ask_kind(), one)?).unwrap_or_default();
    let mut all = Vec::new();
    for from in (0..count).step_by(AT_ONCE) {
        let some = ask_colors(from, (count - from).min(AT_ONCE as u8));
        all.extend(say(who, some, afla_core::key_colors::colors)?);
    }
    Ok((kind, all))
}

fn open(id: &str) -> Result<Talk, Trouble> {
    (hid::parts().iter())
        .find(|part| is_known(part) && via::id(part) == id)
        .ok_or(Trouble::Asleep)?
        .talk()
}

/// Changes the colors and what they do, reads them again and keeps them.
pub fn change(id: &str, kind: Kind, to: &[Color]) -> Result<(), Trouble> {
    let _one = via::alone();
    change_on(&open(id)?, kind, to)
}

fn change_on(who: &dyn Answers, kind: Kind, to: &[Color]) -> Result<(), Trouble> {
    let (now, colors) = read(who)?;
    if colors.len() != to.len() {
        return Err(Trouble::Refused);
    }
    let mut all = tell_colors(&colors, to);
    all.extend((now != kind).then(|| tell_kind(kind)));
    for sent in all {
        via::tell(who, sent, done)?;
    }
    if read(who)? != (kind, to.to_vec()) {
        return Err(Trouble::Refused);
    }
    via::tell(who, save(), done)
}

/// Makes the keyboard show them. It gives no name to its effects, but this one
/// is before the last, and it stops at the last when asked for more.
pub fn show(id: &str) -> Result<(), Trouble> {
    let _one = via::alone();
    show_on(&open(id)?)
}

fn show_on(who: &dyn Answers) -> Result<(), Trouble> {
    const LIGHTS: Channel = Channel::RgbMatrix;
    let effect = |sent| say(who, sent, answer)?.map_err(|()| Trouble::Refused);
    let before = effect(ask(LIGHTS, Value::Effect))?;
    effect(tell(LIGHTS, Value::Effect, 0xff))?;
    let last = effect(ask(LIGHTS, Value::Effect))?;
    if !(2..0xff).contains(&last) {
        effect(tell(LIGHTS, Value::Effect, before))?;
        return Err(Trouble::Refused);
    }
    effect(tell(LIGHTS, Value::Effect, last - 1))?;
    if effect(ask(LIGHTS, Value::Effect))? != last - 1 {
        return Err(Trouble::Refused);
    }
    effect(afla_core::key_lights::save(LIGHTS)).map(|_| ())
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use afla_core::key_lights::Report;

    use super::*;

    /// The lights as the maker's published firmware keeps them.
    struct Fake {
        colors: RefCell<Vec<Color>>,
        kind: RefCell<u8>,
        effect: RefCell<u8>,
    }

    impl Fake {
        const EFFECTS: u8 = 24;
    }

    impl Answers for Fake {
        fn hear(&self, sent: &Report, is: &dyn Fn(&[u8]) -> bool) -> Result<Report, Trouble> {
            let mut heard = *sent;
            let mut colors = self.colors.borrow_mut();
            let (from, count) = (usize::from(sent[3]), usize::from(sent[4]));
            match (sent[1], sent[2]) {
                (7, 3) if sent[3] == 2 => {
                    *self.effect.borrow_mut() = sent[4].min(Self::EFFECTS);
                }
                (8, 3) if sent[3] == 2 => heard[4] = *self.effect.borrow(),
                (9, 3) => {}
                (0xa8, command) => {
                    match command {
                        2 => {}
                        5 => heard[4] = colors.len() as u8,
                        6 => {
                            heard[4..].fill(0xff);
                            for column in 0..15.min(colors.len() - from * 15) {
                                heard[4 + column] = (from * 15 + column) as u8;
                            }
                        }
                        7 => heard[4] = *self.kind.borrow(),
                        8 => *self.kind.borrow_mut() = sent[3],
                        9 => heard[4..4 + count * 3]
                            .copy_from_slice(colors[from..from + count].as_flattened()),
                        10 => colors[from..from + count]
                            .copy_from_slice(&sent[5..].as_chunks().0[..count]),
                        _ => heard[1] = 0xff,
                    }
                    heard[3] = 0;
                }
                _ => heard[1] = 0xff,
            }
            is(&heard).then_some(heard).ok_or(Trouble::Asleep)
        }
    }

    fn fake() -> Fake {
        Fake {
            colors: RefCell::new(vec![[0, 255, 255]; 40]),
            kind: RefCell::new(0),
            effect: RefCell::new(3),
        }
    }

    #[test]
    fn colors_go_to_their_keys() {
        let fake = fake();
        let keymap = Keymap {
            rows: 3,
            columns: 15,
            ..Default::default()
        };
        let lights = places(&fake, &keymap, 40).unwrap();
        assert_eq!((lights.len(), lights[&(2, 3)]), (40, 33));
        let mut to = fake.colors.borrow().clone();
        to[33] = [170, 255, 255];
        assert_eq!(change_on(&fake, Kind::Touch, &to), Ok(()));
        assert_eq!(read(&fake), Ok((Kind::Touch, to)));
        assert!(change_on(&fake, Kind::Still, &[[0; 3]; 4]).is_err());
    }

    #[test]
    fn the_effect_of_the_keys_is_before_the_last() {
        let fake = fake();
        assert_eq!(show_on(&fake), Ok(()));
        assert_eq!(*fake.effect.borrow(), Fake::EFFECTS - 1);
    }

    /// `cargo test -p afla-system key_colors:: -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's keyboards"]
    fn what_this_pc_has() {
        println!("{:#?}", colors());
    }
}
