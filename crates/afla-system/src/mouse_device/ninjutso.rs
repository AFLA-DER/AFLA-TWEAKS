//! Ninjutso's newer mice, on a cable or on their receiver.

use std::time::Duration;

use afla_core::mouse::{Answer, Battery, Change, State};
use afla_core::ninjutso::*;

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
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| part.vendor == VENDOR && part.usage.0 >= 0xff00)
        .filter(|part| usize::from(part.lengths.feature) == LENGTH)
        .filter(|part| is_receiver(part.product) || on_cable(part.product).is_some())
        .collect();
    known.sort_by_key(|part| is_receiver(part.product));
    let part = *known.first()?;
    let link = part.open().and_then(|open| {
        let model = match on_cable(part.product) {
            Some(model) => model,
            None => behind(&say(&open, &ask_paired())?).ok_or(Trouble::Refused)?,
        };
        let name = format!("Ninjutso {}", model.name);
        Ok(Link { open, model, name })
    });
    Some(link)
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        let ask = |sent: Report| say(&self.open, &sent).map(|heard| heard[8]);
        let profile = ask(ask_profile())?;
        let count = Memory::count(&say(&self.open, &ask_count(profile))?);
        let mut stages = Vec::new();
        for stage in 0..count.ok_or(Trouble::Asleep)? {
            let heard = say(&self.open, &ask_dpi(profile, stage))?;
            stages.push([heard[8], heard[9], heard[10]]);
        }
        Ok(Memory {
            profile,
            active: ask(ask_active(profile))?,
            rate: ask(ask_rate(profile))?,
            sync: ask(ask_sync(profile)).ok(),
            sleep: ask(ask_sleep(profile)).ok(),
            stages,
        })
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let percent = say(&self.open, &ask_percent())?;
        let charging = say(&self.open, &ask_charging())?;
        Ok(battery(&percent, &charging))
    }

    fn read(&self) -> Result<State, Trouble> {
        let mut state = (self.model.state(&self.memory()?)).ok_or(Trouble::Asleep)?;
        state.battery = self.battery().ok().flatten();
        Ok(state)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if memory.profile != profile {
            return Err(Trouble::Refused);
        }
        let reports = self.model.tell(change, &memory).ok_or(Trouble::Refused)?;
        let done = reports.iter().try_for_each(|report| {
            let sent = self.open.tell(report);
            std::thread::sleep(Duration::from_millis(30));
            sent
        });
        // A paused mouse is woken even when something failed.
        if done.is_err() && matches!(change, Change::Stages(_)) {
            let _ = self.open.tell(&resume());
        }
        done
    }
}
