//! G-Wolves' newest mice, on a cable or on their receiver.

use std::time::Duration;

use afla_core::gwolves::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

pub struct Link {
    talk: Talk,
    model: &'static str,
    on_cable: bool,
    name: String,
}

fn say(talk: &Talk, sent: &Report) -> Result<Report, Trouble> {
    const WITHIN: Duration = Duration::from_millis(500);
    let heard = talk.ask(sent, WITHIN, |heard| answer(sent, heard))?;
    heard.map_err(|()| Trouble::Refused)
}

/// The one on its cable before the receiver.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == LENGTH;
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| part.vendor == VENDOR && part.usage.0 == USAGE_PAGE)
        .filter(|part| long(part.lengths.output) && long(part.lengths.input))
        .filter(|part| part.product == RECEIVER || on_cable(part.product).is_some())
        .collect();
    known.sort_by_key(|part| part.product == RECEIVER);
    let part = *known.first()?;
    let link = part.talk().and_then(|talk| {
        let cable = on_cable(part.product);
        let model = match cable {
            Some(model) => model,
            None => behind(&say(&talk, &hello())?).ok_or(Trouble::Refused)?,
        };
        Ok(Link {
            talk,
            model,
            on_cable: cable.is_some(),
            name: format!("G-Wolves {model}"),
        })
    });
    Some(link)
}

impl Link {
    /// The step in use and what the mouse holds.
    fn look(&self) -> Result<(u8, State), Trouble> {
        let count = say(&self.talk, &ask_count())?;
        let used = say(&self.talk, &ask_active())?;
        let used = active(&count, &used).ok_or(Trouble::Asleep)?;
        let rate = say(&self.talk, &ask_rate())?;
        let step = say(&self.talk, &ask_step(used))?;
        let state = state(self.model, self.on_cable, used, &rate, &step);
        Ok((used, state.ok_or(Trouble::Asleep)?))
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        Ok(battery(&say(&self.talk, &ask_power())?))
    }

    fn read(&self) -> Result<State, Trouble> {
        let (_, mut state) = self.look()?;
        state.battery = self.battery().ok().flatten();
        Ok(state)
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let (used, state) = self.look()?;
        if state.profile != profile {
            return Err(Trouble::Refused);
        }
        let sent = tell(change, used, &state).ok_or(Trouble::Refused)?;
        say(&self.talk, &sent).map(drop)
    }
}
