//! Wooting's keyboards: questions go as packets of settings and are answered
//! by input reports; changes go as output reports.

use std::time::Duration;

use afla_core::keyboard::{Knob, State};
use afla_core::wooting_keys::*;

use super::Speaks;
use crate::hid::{Open, Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(400);

struct Link {
    open: Open,
    talk: Talk,
    name: &'static str,
    /// How long its packets of settings and its output reports are.
    lengths: (usize, usize),
    /// The profile in use when it was found.
    slot: u8,
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let (part, name) = parts
        .iter()
        .filter(|part| part.vendor == VENDOR && part.usage == USAGE)
        .filter(|part| part.lengths.feature >= 8 && part.lengths.output >= 33)
        .find_map(|part| Some((part, model(part.product)?)))?;
    let found = || {
        let mut link = Link {
            open: part.open()?,
            talk: part.talk()?,
            name,
            lengths: (part.lengths.feature.into(), part.lengths.output.into()),
            slot: 0,
        };
        link.slot = link.profile()?;
        Ok(Box::new(link) as Box<dyn Speaks>)
    };
    Some(found())
}

impl Link {
    /// `None` for what this keyboard says it can't.
    fn ask(&self, ask: Ask, slot: u8) -> Result<Option<Vec<u8>>, Trouble> {
        let mut report = ask.report(slot).to_vec();
        report.resize(self.lengths.0, 0);
        self.open.tell(&report)?;
        let heard = |heard: &[u8]| ask.answer(heard).map(|told| told.map(<[u8]>::to_vec));
        self.talk.hear(WITHIN, heard)
    }

    fn profile(&self) -> Result<u8, Trouble> {
        let told = self.ask(Ask::Profile, 0)?;
        told.as_deref()
            .and_then(told_profile)
            .ok_or(Trouble::Refused)
    }

    fn blob(&self, ask: Ask) -> Result<Option<Vec<u8>>, Trouble> {
        let told = self.ask(ask, self.slot)?;
        Ok(told.as_deref().and_then(blob).map(<[u8]>::to_vec))
    }

    fn base(&self) -> Result<Vec<u8>, Trouble> {
        if self.profile()? != self.slot {
            return Err(Trouble::Refused);
        }
        self.blob(Ask::Base)?.ok_or(Trouble::Refused)
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        let base = self.base()?;
        let version = self.ask(Ask::Version, 0)?;
        let recent = version.as_deref().is_some_and(told_recent);
        let (depths, triggers) = match recent {
            true => (self.blob(Ask::Depths)?, self.blob(Ask::Triggers)?),
            false => (None, None),
        };
        Ok(state(
            self.name,
            &base,
            depths.as_deref(),
            triggers.as_deref(),
        ))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        if !self.read()?.takes(knob, value) {
            return Err(Trouble::Refused);
        }
        let message = changed(&self.base()?, knob, value);
        let report = message.and_then(|message| write(self.slot, &message));
        let mut report = report.ok_or(Trouble::Refused)?;
        report.resize(self.lengths.1.max(report.len()), 0);
        self.talk.tell(&report, WITHIN)?;
        // It writes to its memory.
        std::thread::sleep(Duration::from_millis(100));
        Ok(())
    }
}
