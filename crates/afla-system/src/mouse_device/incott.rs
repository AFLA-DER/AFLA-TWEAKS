//! Incott's mice, on a cable or on their receiver.

use std::time::Duration;

use afla_core::incott::*;
use afla_core::mouse::{Answer, Battery, Change, State};

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

pub struct Link {
    open: Open,
    model: Model,
    name: String,
}

fn say(open: &Open, sent: &Report) -> Result<Report, Trouble> {
    open.ask(sent, |heard| match answers(sent, heard) {
        true => Answer::Yes,
        false => Answer::Other,
    })
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let [receiver, _] = PRODUCTS;
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| part.vendor == VENDOR && PRODUCTS.contains(&part.product))
        .filter(|part| part.usage.0 == USAGE_PAGE)
        .filter(|part| usize::from(part.lengths.feature) == LENGTH)
        .collect();
    known.sort_by_key(|part| part.product == receiver);
    let part = *known.first()?;
    let link = part.open().and_then(|open| {
        let heard = say(&open, &ask_who())?;
        let model = who(&heard, part.product != receiver).ok_or(Trouble::Refused)?;
        let name = format!("Incott {}", model.name);
        Ok(Link { open, model, name })
    });
    Some(link)
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        let ask = |sent: Report| say(&self.open, &sent);
        let (count, active) = cycle(&ask(ask_cycle())?).ok_or(Trouble::Asleep)?;
        let mut stages = Vec::new();
        for stage in 0..count {
            let across = dpi(&ask(ask_dpi(stage, 1))?);
            stages.push([across, dpi(&ask(ask_dpi(stage, 2))?)]);
        }
        let byte = |sent| ask(sent).map(|heard| heard[3]).ok();
        Ok(Memory {
            active,
            stages,
            rate: ask(ask_rate())?[2],
            lift: byte(ask_lift()),
            ripple: byte(ask_ripple()),
            snap: byte(ask_snap()),
            sync: byte(ask_sync()),
            debounce: byte(ask_debounce()),
            sleep: ask(ask_sleep())
                .map(|heard| u16::from_le_bytes([heard[3], heard[4]]))
                .ok(),
        })
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(battery(&say(&self.open, &ask_battery())?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let mut state = (self.model.state(&self.memory()?)).ok_or(Trouble::Asleep)?;
        state.battery = self.battery().ok().flatten();
        Ok(state)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        let reports = self.model.tell(change, &memory).ok_or(Trouble::Refused)?;
        if profile != 1 {
            return Err(Trouble::Refused);
        }
        for report in reports {
            self.open.tell(&report)?;
            std::thread::sleep(Duration::from_millis(30));
        }
        Ok(())
    }
}
