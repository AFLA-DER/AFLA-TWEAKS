//! The lights of the keyboards: finding them, reading them where they can be
//! read, and changing them.

use std::collections::BTreeMap;
use std::time::Duration;

use afla_core::asus_boards::{self, Model};
use afla_core::asus_mouse;
use afla_core::key_lights::*;
use afla_core::key_show::{self, Frame};
use afla_core::mouse::Answer;

use crate::hid::{self, Part, Talk, Trouble};
use crate::via::{id, is_via};

const WITHIN: Duration = Duration::from_millis(250);
/// The page of the devices whose lights Windows itself manages.
const LAMPS: u16 = 0x59;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Via(Channel, BTreeMap<Value, u16>),
    /// Whether it takes effects and colors too, not only the brightness.
    Asus {
        effects: bool,
        /// It has four parts, each with its color.
        zones: bool,
    },
    /// An ASUS keyboard sold by itself.
    Board(&'static Model),
    /// Windows' own settings have its lights.
    Windows,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Light {
    pub name: String,
    /// The maker's number and the model's.
    pub id: String,
    pub kind: Kind,
}

fn is_asus(part: &Part) -> bool {
    part.vendor == ASUS
        && part.usage.0 == ASUS_PAGE
        && usize::from(part.lengths.feature) == ASUS_REPORT
        && part.has_feature(ASUS_ID)
}

/// The lights this app can change, and those Windows can.
pub fn lights() -> Vec<Light> {
    let _one = crate::via::alone();
    let mut lights: Vec<Light> = Vec::new();
    let parts = hid::parts();
    if let Some(board) = board(&parts) {
        lights.push(Light {
            name: board.model.name.into(),
            id: id(board.part),
            kind: Kind::Board(board.model),
        });
    }
    for part in &parts {
        let kind = if is_via(part) {
            via(part)
        } else if is_asus(part) {
            let takes = parts.iter().find(|part| has_effects(part));
            Some(Kind::Asus {
                effects: takes.is_some(),
                zones: takes.is_some_and(has_zones),
            })
        } else if part.usage.0 == LAMPS {
            Some(Kind::Windows)
        } else {
            None
        };
        let id = id(part);
        if let Some(kind) = kind
            && !lights.iter().any(|light| light.id == id)
        {
            let name = part.open_shared().map(|open| open.names().0);
            lights.push(Light {
                name: name.unwrap_or_default(),
                id,
                kind,
            });
        }
    }
    lights
}

/// The first kind of lights the keyboard says it has.
fn via(part: &Part) -> Option<Kind> {
    let talk = part.talk().ok()?;
    let read = |channel, value| {
        let sent = ask(channel, value);
        talk.ask(&sent, WITHIN, |heard| answer(&sent, heard))
            .ok()?
            .ok()
    };
    Channel::ALL.into_iter().find_map(|channel| {
        let brightness = read(channel, Value::Brightness)?;
        let mut now = BTreeMap::from([(Value::Brightness, brightness)]);
        for value in [Value::Effect, Value::Speed, Value::Color] {
            now.extend(read(channel, value).map(|heard| (value, heard)));
        }
        Some(Kind::Via(channel, now))
    })
}

/// Changes one value of the VIA keyboard `id` and reads it again.
pub fn change(id: &str, value: Value, to: u16) -> Result<(), Trouble> {
    let _one = crate::via::alone();
    let part = (hid::parts().into_iter())
        .find(|part| is_via(part) && crate::via::id(part) == id)
        .ok_or(Trouble::Asleep)?;
    let Some(Kind::Via(channel, _)) = via(&part) else {
        return Err(Trouble::Refused);
    };
    let talk = part.talk()?;
    let say = |sent: Report| {
        talk.ask(&sent, WITHIN, |heard| answer(&sent, heard))?
            .map_err(|()| Trouble::Refused)
    };
    say(tell(channel, value, to))?;
    if say(ask(channel, value))? != to {
        return Err(Trouble::Refused);
    }
    say(save(channel)).map(|_| ())
}

/// Changes the brightness of the ASUS keyboard.
pub fn asus(level: u8) -> Result<(), Trouble> {
    let part = (hid::parts().into_iter())
        .find(is_asus)
        .ok_or(Trouble::Asleep)?;
    part.open_shared()?.tell(&asus_brightness(level))
}

/// Whether it takes the effects too. It says so among the packets of settings,
/// but hears them as the ones without an answer.
fn has_effects(part: &Part) -> bool {
    part.vendor == ASUS
        && part.usage.0 == ASUS_PAGE
        && usize::from(part.lengths.output) == ASUS_REPORT
        && part.has_feature(ASUS_EFFECTS_ID)
}

/// Changes effect, color and speed of the ASUS keyboard.
pub fn asus_effect(glow: AsusGlow) -> Result<(), Trouble> {
    let part = (hid::parts().into_iter())
        .find(has_effects)
        .ok_or(Trouble::Refused)?;
    let talk = part.talk()?;
    (asus_glow(glow).iter()).try_for_each(|packet| talk.tell(packet, WITHIN))
}

/// Asked as a setting: nothing changes. Who doesn't answer has none.
fn has_zones(part: &Part) -> bool {
    let known = |heard: &_| match asus_zones(heard) {
        Some(_) => Answer::Yes,
        None => Answer::Other,
    };
    let heard = (part.open_shared()).and_then(|open| open.ask(&asus_ask_kind(), known));
    heard.is_ok_and(|heard| asus_zones(&heard) == Some(true))
}

/// The keyboard of an ASUS laptop, open to draw on it.
pub(crate) struct Keyboard {
    talk: Talk,
    pub zones: bool,
}

impl Keyboard {
    pub fn open() -> Result<Self, Trouble> {
        let parts = hid::parts();
        let part = parts.iter().find(|part| has_effects(part));
        let part = part.ok_or(Trouble::Asleep)?;
        Ok(Self {
            zones: has_zones(part),
            talk: part.talk()?,
        })
    }

    pub fn show(&self, frame: &Frame) -> Result<(), Trouble> {
        let packets = key_show::packets(frame, self.zones);
        (packets.iter()).try_for_each(|packet| self.talk.tell(packet, WITHIN))
    }
}

/// An ASUS keyboard, with the part of it that takes the lights.
struct Board<'a> {
    model: &'static Model,
    part: &'a Part,
    /// The number of its reports.
    report: u8,
}

/// The first one that answers.
fn board(parts: &[Part]) -> Option<Board<'_>> {
    let ours = |product: Option<u16>| {
        let ours = parts.iter().filter(|part| part.vendor == ASUS);
        ours.filter(move |part| {
            part.usage.0 >= 0xff00 && product.is_none_or(|product| part.product == product)
        })
    };
    let answers = |board: &Board| {
        let ask = asus_boards::ask_version(board.report);
        say(board.part, &[ask]).is_ok()
    };
    let by_itself = ours(None).filter_map(|part| {
        let model = asus_boards::find(part.product)?;
        Some(Board {
            model,
            part,
            report: 0,
        })
    });
    by_itself.into_iter().find(answers).or_else(|| {
        let receiver = ours(Some(asus_mouse::OMNI));
        let mut receiver = receiver.filter(|part| part.usage.0 == asus_mouse::OMNI_PAGE);
        let (model, report) = receiver.find_map(|part| {
            let ask = asus_mouse::ASK_PAIRED;
            if usize::from(part.lengths.output) != ask.bytes().len() {
                return None;
            }
            let heard = |heard: &[u8]| ask.answer(heard);
            match part.talk().ok()?.ask(ask.bytes(), WITHIN, heard).ok()? {
                asus_mouse::Heard::Yes(reply) => {
                    asus_boards::behind_omni(&asus_mouse::told_paired(&reply))
                }
                _ => None,
            }
        })?;
        let parts = ours(Some(asus_mouse::OMNI));
        let mut boards = parts.map(|part| Board {
            model,
            part,
            report,
        });
        boards.find(answers)
    })
}

/// Sends the packets in turn, each after the answer to the one before.
fn say(part: &Part, packets: &[Vec<u8>]) -> Result<(), Trouble> {
    let long = usize::from(part.lengths.output);
    if packets.iter().any(|packet| packet.len() != long) {
        return Err(Trouble::Refused);
    }
    let talk = part.talk()?;
    packets.iter().try_for_each(|packet| {
        let heard = |heard: &[u8]| asus_boards::answer(packet, heard);
        match talk.ask(packet, WITHIN, heard)? {
            true => Ok(()),
            false => Err(Trouble::Refused),
        }
    })
}

/// Changes the lights of the ASUS keyboard sold by itself.
pub fn asus_board(glow: AsusGlow) -> Result<(), Trouble> {
    let parts = hid::parts();
    let board = board(&parts).ok_or(Trouble::Asleep)?;
    let packets = board.model.glow(board.report, glow);
    say(board.part, &packets.ok_or(Trouble::Refused)?)
}

#[cfg(test)]
mod tests {
    /// `cargo test -p afla-system key_lights:: -- --ignored --nocapture`
    #[test]
    #[ignore = "reads this PC's keyboards"]
    fn what_this_pc_has() {
        println!("{:#?}", super::lights());
    }
}
