//! Darmoshark's newer mice.

use std::time::Duration;

use afla_core::darmoshark::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(1000);

pub struct Link {
    talk: Talk,
    product: u16,
    name: String,
}

fn say(talk: &Talk, sent: &Packet) -> Result<Packet, Trouble> {
    talk.ask(sent, WITHIN, |heard| answer(sent, heard))
}

fn meet(talk: &Talk, product: u16) -> Result<Mouse, Trouble> {
    who(product, &say(talk, &ask_status())?).map_err(|asleep| match asleep {
        true => Trouble::Asleep,
        false => Trouble::Refused,
    })
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == size_of::<Packet>();
    let mut found: Vec<_> = (parts.iter())
        .filter(|part| (part.vendor, part.usage) == (VENDOR, USAGE) && known(part.product))
        .filter(|part| long(part.lengths.input) && long(part.lengths.output))
        .collect();
    found.sort_by_key(|part| !on_cable(part.product));
    let part = *found.first()?;
    Some(part.talk().and_then(|talk| {
        let product = part.product;
        let name = meet(&talk, product)?.name();
        Ok(Link {
            talk,
            product,
            name,
        })
    }))
}

impl Link {
    fn memory(&self) -> Result<(Mouse, [Packet; 2]), Trouble> {
        let mouse = meet(&self.talk, self.product)?;
        let [sensor, system] = mouse.asks().map(|sent| say(&self.talk, &sent));
        Ok((mouse, [sensor?, system?]))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let mouse = meet(&self.talk, self.product)?;
        Ok(battery(&say(&self.talk, &mouse.ask_battery())?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let (mouse, memory) = self.memory()?;
        let mut state = mouse.state(&memory).ok_or(Trouble::Refused)?;
        state.battery = self.battery().ok().flatten();
        Ok(state)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let (mouse, memory) = self.memory()?;
        if mouse
            .state(&memory)
            .is_none_or(|now| now.profile != profile)
        {
            return Err(Trouble::Refused);
        }
        let packet = mouse.tell(change, &memory).ok_or(Trouble::Refused)?;
        say(&self.talk, &packet)?;
        say(&self.talk, &mouse.save())?;
        Ok(())
    }
}
