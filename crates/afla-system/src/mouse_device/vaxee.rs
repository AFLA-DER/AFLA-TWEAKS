//! VAXEE's wireless mice.

use std::time::Duration;

use afla_core::mouse::{Answer, Battery, Change, State};
use afla_core::vaxee::*;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

/// How long the mouse takes to have an answer ready.
const WAIT: Duration = Duration::from_millis(100);

pub struct Link {
    open: Open,
    product: u16,
    name: String,
}

fn say(open: &Open, sent: &Packet) -> Result<Packet, Trouble> {
    open.ask_every(sent, WAIT, |heard| match answers(sent, heard) {
        true => Answer::Yes,
        false => Answer::Other,
    })
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut found: Vec<_> = (parts.iter())
        .filter(|part| (part.vendor, part.usage) == (VENDOR, USAGE) && known(part.product))
        .filter(|part| usize::from(part.lengths.feature) == size_of::<Packet>())
        .collect();
    found.sort_by_key(|part| !on_cable(part.product));
    let part = *found.first()?;
    Some(part.open().and_then(|open| {
        let name = name(&say(&open, &ask_model())?).ok_or(Trouble::Refused)?;
        let product = part.product;
        Ok(Link {
            open,
            product,
            name,
        })
    }))
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        Memory::read(self.product, |sent| say(&self.open, sent))?.ok_or(Trouble::Refused)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let [steps, charging] = ask_battery().map(|sent| say(&self.open, &sent));
        Ok(battery(&steps?, &charging?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let mut state = self.memory()?.state(&self.name);
        state.battery = self.battery().ok().flatten();
        Ok(state)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if memory.state(&self.name).profile != profile {
            return Err(Trouble::Refused);
        }
        for packet in memory.tell(change).ok_or(Trouble::Refused)? {
            self.open.tell(&packet)?;
            std::thread::sleep(WAIT);
        }
        Ok(())
    }
}
