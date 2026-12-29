//! Mice of Attack Shark, AJAZZ, Lingbao and XINMENG with the same inside.

use std::thread::sleep;
use std::time::Duration;

use afla_core::gearhub::*;
use afla_core::mouse::{Battery, Change, State};

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

const WAIT: Duration = Duration::from_millis(10);
/// Between two looks at a receiver that is busy.
const BUSY: Duration = Duration::from_millis(100);
const LOOKS: usize = 8;

pub struct Link {
    wire: Wire,
    model: &'static Model,
    name: String,
}

struct Wire {
    open: Open,
    on_cable: bool,
}

/// The one on its cable before the receiver; only one that says who it is.
pub fn connect(parts: &[Part]) -> Option<Result<Link, Trouble>> {
    let mut known: Vec<_> = (parts.iter())
        .filter(|part| {
            part.vendor == VENDOR
                && (CABLES.contains(&part.product) || RECEIVERS.contains(&part.product))
                && part.usage == USAGE
                && usize::from(part.lengths.feature) == size_of::<Frame>()
        })
        .collect();
    known.sort_by_key(|part| !CABLES.contains(&part.product));
    known.into_iter().find_map(|part| {
        let wire = Wire {
            open: part.open().ok()?,
            on_cable: CABLES.contains(&part.product),
        };
        match wire.ask(&ask_who()) {
            Ok(heard) => told_who(&heard).map(|model| {
                Ok(Link {
                    wire,
                    model,
                    name: model.full_name(),
                })
            }),
            Err(Trouble::Asleep) => Some(Err(Trouble::Asleep)),
            Err(_) => None,
        }
    })
}

impl Wire {
    fn receiver(&self) -> Result<Receiver, Trouble> {
        self.open.tell(&ask_receiver())?;
        sleep(WAIT);
        Ok(told_receiver(&self.open.page(0)?))
    }

    /// Until the receiver is as wanted.
    fn until(&self, wanted: impl Fn(&Receiver) -> bool) -> Result<(), Trouble> {
        for _ in 0..LOOKS {
            if wanted(&self.receiver()?) {
                return Ok(());
            }
            sleep(BUSY);
        }
        Err(Trouble::Failed("the receiver is busy".into()))
    }

    fn tell(&self, frame: &Frame) -> Result<(), Trouble> {
        if !self.on_cable {
            if !self.receiver()?.is_on {
                return Err(Trouble::Asleep);
            }
            self.open.tell(&for_the_mouse())?;
            sleep(WAIT * 5);
            self.until(|receiver| receiver.is_free)?;
        }
        self.open.tell(frame)?;
        sleep(WAIT);
        Ok(())
    }

    fn ask(&self, frame: &Frame) -> Result<Frame, Trouble> {
        self.tell(frame)?;
        if !self.on_cable {
            self.until(|receiver| receiver.has_answer)?;
            self.open.tell(&take_answer())?;
            sleep(WAIT);
        }
        let heard = self.open.page(0)?;
        is_answer(frame, &heard)
            .then_some(heard)
            .ok_or_else(|| Trouble::Failed("no answer".into()))
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        if self.on_cable {
            return Ok(None);
        }
        let receiver = self.receiver()?;
        if !receiver.is_on {
            return Err(Trouble::Asleep);
        }
        Ok(receiver.battery)
    }
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        let options = self.wire.ask(&self.model.ask_options())?;
        let dpi = self.wire.ask(&self.model.ask_dpi(&options))?;
        Memory::new(self.model, self.wire.on_cable, options, dpi).ok_or(Trouble::Refused)
    }
}

impl Speaks for Link {
    fn name(&self) -> &str {
        &self.name
    }

    fn battery(&self) -> Result<Option<Battery>, Trouble> {
        self.wire.battery()
    }

    fn read(&self) -> Result<State, Trouble> {
        Ok(self.memory()?.state(self.wire.battery()?))
    }

    fn tell(&self, profile: u8, change: &Change) -> Result<(), Trouble> {
        let memory = self.memory()?;
        if memory.state(None).profile != profile {
            return Err(Trouble::Refused);
        }
        for frame in memory.tell(change).ok_or(Trouble::Refused)? {
            self.wire.tell(&frame)?;
            // The mouse writes it down before it answers again.
            sleep(WAIT * 5);
        }
        Ok(())
    }
}
