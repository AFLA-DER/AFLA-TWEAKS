//! ATK, Pulsar, VGN, Scyrox and the others built on CompX's radio.

use std::time::Duration;

use afla_core::compx::*;
use afla_core::mouse::{Battery, Change, State};

use super::{Speaks, maybe};
use crate::hid::{Open, Part, Talk, Trouble};

/// The way in and the way out: one part, or two.
struct Wire {
    /// Where packets go, when it isn't where answers come from.
    out: Option<Open>,
    talk: Talk,
}

pub struct Link {
    wire: Wire,
    mouse: Mouse,
    name: String,
}

/// The first of them that says who it is, the one on its cable before the
/// others. One that is asleep only when no other answers.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut trouble = None;
    let mut found: Vec<Link> = Vec::new();
    let mut seen = Vec::new();
    for part in parts.iter().filter(|part| part.usage.0 >= 0xff00) {
        let device = (part.vendor, part.product);
        let Some(known) = find(device.0, device.1) else {
            continue;
        };
        if seen.contains(&device) {
            continue;
        }
        let Some(wire) = wire(parts, part) else {
            continue;
        };
        seen.push(device);
        match wire.and_then(|wire| meet(wire, known, device)) {
            Ok(Some(link)) => found.push(link),
            Ok(None) => {}
            Err(other) => trouble = trouble.or(Some(other)),
        }
    }
    found.sort_by_key(|link| !link.mouse.on_cable);
    let first = found.into_iter().next().map(Ok);
    first.or(trouble.map(Err))
}

/// `None` for a part that has nothing to do with the settings.
fn wire(parts: &[Part], part: &Part) -> Option<Result<Wire, Trouble>> {
    let long = |len: u16| usize::from(len) == LONGEST;
    if long(part.lengths.output) && long(part.lengths.input) {
        return Some(part.talk().map(|talk| Wire { out: None, talk }));
    }
    if !long(part.lengths.feature) {
        return None;
    }
    // Packets go in as settings, and answers come from this part or another.
    let same = |one: &&Part| (one.vendor, one.product) == (part.vendor, part.product);
    let ours = parts.iter().filter(same);
    let back = ours.filter(|one| one.usage.0 >= 0xff00 && long(one.lengths.input));
    let back = back.min_by_key(|one| *one != part)?;
    let both = back.hear_only().and_then(|talk| Ok((part.open()?, talk)));
    Some(both.map(|(out, talk)| Wire {
        out: Some(out),
        talk,
    }))
}

fn meet(wire: Wire, known: Known, device: (u16, u16)) -> Result<Option<Link>, Trouble> {
    let who = match known {
        Known::Mouse(mouse) => Who::Mouse(mouse),
        Known::Ask(ask) => match wire.say(&ask) {
            Ok(reply) => told(device.0, device.1, &reply),
            // Not one that knows this question.
            Err(Trouble::Refused) => Who::Unknown,
            Err(trouble) => return Err(trouble),
        },
    };
    match who {
        Who::Mouse(mouse) => {
            let name = format!("{} {}", mouse.maker, mouse.name).trim().into();
            Ok(Some(Link { wire, mouse, name }))
        }
        Who::Asleep => Err(Trouble::Asleep),
        Who::Unknown => Ok(None),
    }
}

impl Wire {
    fn say(&self, packet: &Packet) -> Result<Vec<u8>, Trouble> {
        const WITHIN: Duration = Duration::from_millis(500);
        let answer = |heard: &[u8]| packet.answer(heard);
        let heard = match &self.out {
            Some(out) => {
                out.tell(packet.bytes())?;
                self.talk.hear(WITHIN, answer)?
            }
            None => self.talk.ask(packet.bytes(), WITHIN, answer)?,
        };
        match heard {
            Heard::Yes(reply) => Ok(reply),
            Heard::No => Err(Trouble::Refused),
        }
    }
}

/// While it is there the mouse knows that a program is asking.
struct Taken<'a>(&'a Link);

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        if let Some(packet) = self.0.mouse.take(false) {
            let _ = self.0.wire.say(&packet);
        }
    }
}

impl Link {
    fn take(&self) -> Result<Taken<'_>, Trouble> {
        if let Some(packet) = self.mouse.take(true) {
            let reply = self.wire.say(&packet)?;
            if !Mouse::is_awake(&reply) {
                return Err(Trouble::Asleep);
            }
        }
        Ok(Taken(self))
    }

    fn heard(&self) -> Result<State, Trouble> {
        let mut memory = Memory::default();
        let power = maybe(self.wire.say(&self.mouse.ask_power()))?;
        for ask in self.mouse.asks() {
            if let Some(reply) = maybe(self.wire.say(&ask))? {
                memory.keep(&ask, &reply);
            }
        }
        Ok(self.mouse.state(&memory, power.as_deref()))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let _taken = self.take()?;
        let power = maybe(self.wire.say(&self.mouse.ask_power()))?;
        Ok(power.and_then(|power| self.mouse.battery(&power)))
    }

    fn read(&self) -> Result<State, Trouble> {
        let _taken = self.take()?;
        self.heard()
    }

    fn tell(&self, _profile: u8, change: &Change) -> Result<(), Trouble> {
        let _taken = self.take()?;
        let now = self.heard()?;
        let packets = self.mouse.tell(change, &now).ok_or(Trouble::Refused)?;
        for packet in packets {
            self.wire.say(&packet)?;
        }
        Ok(())
    }
}
