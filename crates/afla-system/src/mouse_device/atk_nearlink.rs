//! The newer mice of ATK and VXE.

use std::time::Duration;

use afla_core::atk_nearlink::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(700);
/// The mouse writes it down before it answers again.
const SETTLING: Duration = Duration::from_millis(120);

pub struct Link {
    wire: Wire,
    model: &'static Model,
    name: String,
    fastest: u16,
}

struct Wire {
    talk: Talk,
    to: To,
}

/// The first that says it is a mouse the app knows: plugged in by itself, or
/// behind what is plugged in.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let long = |len: u16| usize::from(len) == size_of::<Frame>();
    let mut own = parts.iter().filter(|part| {
        (part.vendor, part.usage) == (VENDOR, USAGE)
            && long(part.lengths.input)
            && long(part.lengths.output)
    });
    own.find_map(|part| {
        let mut wire = Wire {
            talk: part.talk().ok()?,
            to: To::Plugged,
        };
        let (to, fastest) = told_link(&wire.ask(&ask_link()).ok()?)?;
        wire.to = to;
        let model = told_who(&wire.ask(&ask_who(to)).ok()?)?;
        Some(Ok(Link {
            wire,
            model,
            name: full_name(model),
            fastest,
        }))
    })
}

impl Wire {
    fn ask(&self, frame: &Frame) -> Result<Vec<u8>, Trouble> {
        let heard = (self.talk).ask(frame, WITHIN, |heard| answer(frame, heard))?;
        heard.map_err(|()| Trouble::Refused)
    }
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        let to = self.wire.to;
        let settings = self.wire.ask(&ask_settings(to))?;
        let mut steps = Vec::new();
        for chunk in 0..CHUNKS {
            steps.extend(self.wire.ask(&ask_steps(to, chunk))?);
        }
        Memory::new(self.model, to, self.fastest, settings, steps).ok_or(Trouble::Refused)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        let [percent, charging] = ask_battery(self.wire.to);
        let percent = self.wire.ask(&percent)?;
        Ok(told_battery(&percent, &self.wire.ask(&charging)?))
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.memory()?.state(self.battery()?))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if memory.state(None).profile != profile {
            return Err(Trouble::Refused);
        }
        for frame in memory.tell(change).ok_or(Trouble::Refused)? {
            self.wire.talk.tell(&frame, WITHIN)?;
            std::thread::sleep(SETTLING);
        }
        Ok(())
    }
}
