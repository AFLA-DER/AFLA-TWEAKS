//! Wuque's keyboards: output reports, answered by input reports.

use std::time::Duration;

use afla_core::keyboard::{Knob, State};
use afla_core::wuque_keys::*;

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(400);

struct Link {
    talk: Talk,
    name: &'static str,
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let (part, name) = parts
        .iter()
        .filter(|part| PAGES.contains(&part.usage.0) && part.usage.1 == USAGE)
        .filter(|part| usize::from(part.lengths.output) == REPORT)
        .find_map(|part| Some((part, model(part.vendor, part.product)?)))?;
    let link = part.talk().map(|talk| Link { talk, name });
    Some(link.map(|link| Box::new(link) as Box<dyn Speaks>))
}

impl Link {
    fn ask(&self, sent: Report) -> Result<Vec<u8>, Trouble> {
        let heard = |heard: &[u8]| answer(&sent, heard).map(|told| told.map(<[u8]>::to_vec));
        self.talk.ask(&sent, WITHIN, heard)?.ok_or(Trouble::Refused)
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        let now = self.ask(ask_rate())?;
        let list = self.ask(ask_rates())?;
        Ok(state(self.name, &now, &list))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let sent = tell(knob, value).ok_or(Trouble::Refused)?;
        self.ask(sent)?;
        Ok(())
    }
}
