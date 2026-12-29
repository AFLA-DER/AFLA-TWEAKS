//! MCHOSE's keyboards: output reports, answered by input reports.

use std::time::Duration;

use afla_core::keyboard::{Knob, State};
use afla_core::mchose_keys::*;

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(400);

struct Link {
    talk: Talk,
    model: Model,
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let (part, model) = parts
        .iter()
        .filter(|part| part.usage == PAGE)
        .filter(|part| usize::from(part.lengths.output) == REPORT)
        .filter(|part| usize::from(part.lengths.input) == REPORT)
        .find_map(|part| Some((part, model(part.vendor, part.product)?)))?;
    let link = part.talk().map(|talk| Link { talk, model });
    Some(link.map(|link| Box::new(link) as Box<dyn Speaks>))
}

impl Link {
    fn say(&self, sent: &Report) -> Result<Vec<u8>, Trouble> {
        self.talk.ask(sent, WITHIN, |heard| answer(sent, heard))
    }

    fn block(&self, area: Area, profile: usize, size: usize) -> Result<Vec<u8>, Trouble> {
        let mut block = Vec::new();
        for sent in reads(area, start(area, profile), size) {
            block.extend(self.say(&sent)?);
        }
        Ok(block)
    }

    fn profile(&self) -> Result<usize, Trouble> {
        told_profile(&self.block(Area::Base, 0, BASE)?).ok_or(Trouble::Refused)
    }

    /// The profile in use and what it holds.
    fn said(&self) -> Result<(usize, Said), Trouble> {
        let profile = self.profile()?;
        let config = self.block(Area::Config, profile, CONFIG)?;
        let defaults = self.block(Area::Defaults, profile, DEFAULTS)?;
        let travel = match places(self.model, &defaults) {
            Some(places) => Some((self.block(Area::Travel, profile, TRAVEL)?, places)),
            None => None,
        };
        Ok((profile, Said { config, travel }))
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(state(self.model, &self.said()?.1))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let (profile, said) = self.said()?;
        let (area, new) = changed(self.model, &said, knob, value).ok_or(Trouble::Refused)?;
        let old = match (area, said.travel) {
            (Area::Travel, Some((table, _))) => table,
            _ => said.config,
        };
        let all = writes(area, start(area, profile), &old, &new).ok_or(Trouble::Refused)?;
        if self.profile()? != profile {
            return Err(Trouble::Refused);
        }
        for sent in all {
            self.say(&sent)?;
        }
        Ok(())
    }
}
