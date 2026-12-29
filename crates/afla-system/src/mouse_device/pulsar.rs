//! Pulsar's mice with packets of their own, on a cable or on their receiver.

use std::time::Duration;

use afla_core::mouse::{Answer, Battery, Change, State};
use afla_core::pulsar::*;

use super::Speaks;
use crate::hid::{Open, Part, Talk, Trouble};

enum Wire {
    Xs1(Open),
    Pro(Talk),
}

pub struct Link {
    wire: Wire,
    model: &'static Model,
    name: String,
}

/// The one on its cable before the others.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| part.vendor == VENDOR)
        .filter_map(|part| Some((part, find(part.product)?)))
        .filter(|(part, model)| {
            let long = |len: u16| usize::from(len) == LENGTH;
            let lengths = part.lengths;
            match model.kind {
                Kind::Xs1 => part.usage == XS1_USAGE && long(lengths.feature),
                Kind::Pro => {
                    (model.on_cable || part.usage == PRO_USAGE)
                        && long(lengths.output)
                        && long(lengths.input)
                }
            }
        })
        .collect();
    known.sort_by_key(|(_, model)| !model.on_cable);
    let (part, model) = known.into_iter().next()?;
    let wire = match model.kind {
        Kind::Xs1 => part.open().map(Wire::Xs1),
        Kind::Pro => part.talk().map(Wire::Pro),
    };
    let name = format!("Pulsar {}", model.name);
    Some(wire.map(|wire| Link { wire, model, name }))
}

impl Link {
    fn say(&self, report: &Report) -> Result<[u8; LENGTH - 1], Trouble> {
        const WITHIN: Duration = Duration::from_millis(500);
        let heard = match &self.wire {
            Wire::Xs1(open) => {
                let known = |heard: &Report| match answer(Kind::Xs1, report, heard) {
                    Some(_) => Answer::Yes,
                    None => Answer::Other,
                };
                let heard = open.ask(report, known)?;
                answer(Kind::Xs1, report, &heard).ok_or(Trouble::Refused)?
            }
            Wire::Pro(talk) => {
                talk.ask(report, WITHIN, |heard| answer(Kind::Pro, report, heard))?
            }
        };
        heard.map_err(|()| Trouble::Refused)
    }

    /// Everything the mouse says: what it doesn't answer to, apart from its
    /// DPI, is left out.
    fn memory(&self) -> Result<Memory, Trouble> {
        let mut memory = Memory::new();
        let asked = self.model.ask(Ask::Dpi).ok_or(Trouble::Refused)?;
        memory.insert(Ask::Dpi, self.say(&asked)?);
        if !self.model.fits(&memory) {
            return Err(Trouble::Asleep);
        }
        for what in Ask::ALL {
            if what != Ask::Dpi
                && let Some(asked) = self.model.ask(what)
                && let Ok(heard) = self.say(&asked)
            {
                memory.insert(what, heard);
            }
        }
        Ok(memory)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let mut memory = Memory::new();
        if let Some(asked) = self.model.ask(Ask::Battery) {
            memory.insert(Ask::Battery, self.say(&asked)?);
        }
        Ok(self.model.battery(&memory))
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.model.state(&self.memory()?))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if self.model.state(&memory).profile != profile {
            return Err(Trouble::Refused);
        }
        let reports = self.model.tell(change, &memory).ok_or(Trouble::Refused)?;
        for report in reports {
            match &self.wire {
                // These have no answer to wait for.
                Wire::Xs1(open) => open.tell(&report)?,
                Wire::Pro(_) => {
                    self.say(&report)?;
                }
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        Ok(())
    }
}
