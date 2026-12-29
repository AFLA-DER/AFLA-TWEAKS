//! ASUS's ROG, TUF and ProArt mice, on a cable, on their receiver or on the
//! one they share with a keyboard.

use std::time::Duration;

use afla_core::asus_mouse::*;
use afla_core::mouse::{Battery, Change, State};

use super::{Speaks, maybe};
use crate::hid::{Part, Talk, Trouble};

pub struct Link {
    talk: Talk,
    mouse: Mouse,
}

/// The one on its cable before the others.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let ours = |page: u16| {
        let ours = parts.iter().filter(move |part| part.vendor == VENDOR);
        ours.filter(move |part| part.usage.0 == page)
    };
    let mut known: Vec<_> = ours(PAGE)
        .filter_map(|part| {
            let mouse = if part.product == OMNI {
                ours(OMNI_PAGE).find_map(|receiver| behind(receiver, part))?
            } else {
                find(part.product, &part.says())?
            };
            // The same number has more than one part: only one takes these.
            let fits = usize::from(part.lengths.output) == mouse.ask_profile().bytes().len();
            fits.then_some((part, mouse))
        })
        .collect();
    known.sort_by_key(|(_, mouse)| !mouse.on_cable);
    let (part, mouse) = known.into_iter().next()?;
    Some(part.talk().map(|talk| Link { talk, mouse }))
}

/// The mouse of a shared receiver: one part of it says which one it is, and
/// the mouse's own part how fast it may speak.
fn behind(receiver: &Part, mouse: &Part) -> Option<Mouse> {
    if receiver.product != OMNI {
        return None;
    }
    let ask = |part: &Part, packet: Packet| {
        let fits = usize::from(part.lengths.output) == packet.bytes().len();
        fits.then(|| say(&part.talk().ok()?, &packet).ok())?
    };
    let paired = told_paired(&ask(receiver, ASK_PAIRED)?);
    let boosted = ask(mouse, ASK_BOOST).is_some_and(|heard| told_boost(&heard));
    behind_omni(&paired, boosted)
}

fn say(talk: &Talk, packet: &Packet) -> Result<Vec<u8>, Trouble> {
    const WITHIN: Duration = Duration::from_millis(300);
    const TRIES: usize = 3;
    for _ in 0..TRIES {
        match talk.ask(packet.bytes(), WITHIN, |heard| packet.answer(heard))? {
            Heard::Yes(reply) => return Ok(reply),
            Heard::No => return Err(Trouble::Refused),
            Heard::Asleep => std::thread::sleep(Duration::from_millis(60)),
        }
    }
    Err(Trouble::Asleep)
}

impl Link {
    fn say(&self, packet: &Packet) -> Result<Vec<u8>, Trouble> {
        say(&self.talk, packet)
    }

    /// `None` for what this mouse doesn't have.
    fn hear(&self, packet: Option<Packet>) -> Result<Option<Vec<u8>>, Trouble> {
        match packet {
            Some(packet) => maybe(self.say(&packet)),
            None => Ok(None),
        }
    }

    /// In the air without a charge there is only the receiver.
    fn power(&self) -> Result<Option<Vec<u8>>, Trouble> {
        let power = self.hear(self.mouse.ask_power())?;
        let empty = |power: &Vec<u8>| self.mouse.battery(power).is_none();
        if !self.mouse.on_cable && power.as_ref().is_some_and(empty) {
            return Err(Trouble::Asleep);
        }
        Ok(power)
    }

    fn answers(&self) -> Result<Answers, Trouble> {
        Ok(Answers {
            power: self.power()?,
            profile: self.hear(Some(self.mouse.ask_profile()))?,
            settings: self.hear(Some(self.mouse.ask_settings()))?,
            two_ways: self.hear(self.mouse.ask_two_ways())?,
            colors: self.hear(self.mouse.ask_colors())?,
        })
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.mouse.model.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(self.power()?.and_then(|power| self.mouse.battery(&power)))
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.mouse.state(&self.answers()?))
    }

    /// These mice take changes only for the set in use.
    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let answers = self.answers()?;
        let now = self.mouse.state(&answers);
        if now.profile != profile {
            return Err(Trouble::Refused);
        }
        let packets = self.mouse.tell(change, &now, answers.power.as_deref());
        for packet in packets.ok_or(Trouble::Refused)? {
            self.say(&packet)?;
        }
        Ok(())
    }
}
