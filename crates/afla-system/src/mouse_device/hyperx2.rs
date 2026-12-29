//! HyperX's Pulsefire Haste 2 S and Haste 2 Wireless.

use std::time::Duration;

use afla_core::hyperx2::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(500);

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
        .filter(|(part, model)| part.usage == model.usage)
        .min_by_key(|(_, model)| !model.on_cable)?;
    Some(part.talk().map(|talk| Link { talk, model }))
}

impl Link {
    fn say(&self, what: What) -> Result<Vec<u8>, Trouble> {
        (self.talk).ask(&ask(what), WITHIN, |heard| answer(what, heard))
    }

    /// A receiver answers for a mouse that isn't there.
    fn there(&self) -> Result<(), Trouble> {
        if self.model.on_cable || is_there(&self.say(THERE_READ)?) {
            Ok(())
        } else {
            Err(Trouble::Asleep)
        }
    }

    fn state(
        &self,
        table: &[u8],
        sensor: &[u8],
        charge: Option<Battery>,
    ) -> Result<State, Trouble> {
        state(self.model, table, sensor, charge)
            .ok_or_else(|| Trouble::Failed("the mouse says settings that make no sense".into()))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        self.model.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        self.there()?;
        Ok(battery(&self.say(BATTERY_READ)?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let charge = self.battery()?;
        let table = self.say(TABLE_READ)?;
        self.state(&table, &self.say(SENSOR_READ)?, charge)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        self.there()?;
        let table = self.say(TABLE_READ)?;
        let sensor = self.say(SENSOR_READ)?;
        if self.state(&table, &sensor, None)?.profile != profile {
            return Err(Trouble::Refused);
        }
        let packet = tell(self.model, change, &table, &sensor).ok_or(Trouble::Refused)?;
        self.talk.tell(&packet, WITHIN)?;
        // The mouse takes a moment to save.
        std::thread::sleep(Duration::from_millis(60));
        Ok(())
    }
}
