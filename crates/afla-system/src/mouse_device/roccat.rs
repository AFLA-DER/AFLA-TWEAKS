//! ROCCAT's Kone Pro Air, on its cable or on its receiver.

use std::time::Duration;

use afla_core::mouse::{Battery, Change, State};
use afla_core::roccat::*;

use super::{Speaks, maybe};
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(400);

pub struct Link {
    talk: Talk,
    model: &'static Model,
}

/// The one on its cable before the others.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == size_of::<Packet>();
    let (part, model) = (parts.iter())
        .filter(|part| long(part.lengths.input) && long(part.lengths.output))
        .filter_map(|part| Some((part, find(part.vendor, part.product)?)))
        .filter(|(part, model)| part.usage == (model.page, USAGE))
        .min_by_key(|(_, model)| !model.on_cable)?;
    Some(part.talk().map(|talk| Link { talk, model }))
}

impl Link {
    /// The mouse sometimes drops a packet, and each one can be sent again.
    fn say(&self, packet: &Packet) -> Result<Vec<u8>, Trouble> {
        const TRIES: usize = 3;
        let ask = || (self.talk).ask(packet, WITHIN, |heard| answer(packet, heard));
        let mut heard = ask();
        for _ in 1..TRIES {
            if heard != Err(Trouble::Asleep) {
                break;
            }
            heard = ask();
        }
        match heard? {
            Heard::Yes(reply) => Ok(reply),
            Heard::Asleep => Err(Trouble::Asleep),
            Heard::No => Err(Trouble::Refused),
        }
    }

    fn state(&self, info: &[u8], charge: Option<Battery>) -> Result<State, Trouble> {
        state(self.model, info, charge)
            .ok_or_else(|| Trouble::Failed("the mouse says settings that make no sense".into()))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        "ROCCAT Kone Pro Air"
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(maybe(self.say(&ask_battery()))?.and_then(|heard| battery(&heard)))
    }

    fn read(&self) -> Result<State, Trouble> {
        let info = self.say(&ask_info())?;
        self.state(&info, self.battery()?)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let info = self.say(&ask_info())?;
        if self.state(&info, None)?.profile != profile {
            return Err(Trouble::Refused);
        }
        let table = self.say(&ask_table())?;
        for packet in tell(change, &info, &table).ok_or(Trouble::Refused)? {
            self.say(&packet)?;
            std::thread::sleep(Duration::from_millis(60));
        }
        Ok(())
    }
}
