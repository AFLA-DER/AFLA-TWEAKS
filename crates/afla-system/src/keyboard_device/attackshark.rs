//! Attack Shark's keyboards and IROK's MG68.

use std::time::Duration;

use afla_core::attackshark_keys::*;
use afla_core::keyboard::{Knob, State};
use afla_core::mouse::Answer;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

struct Link {
    open: Open,
    model: &'static Model,
    version: u16,
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let part = parts.iter().find(|part| {
        part.vendor == VENDOR
            && PRODUCTS.contains(&part.product)
            && part.usage == USAGE
            && usize::from(part.lengths.feature) == LENGTH
    })?;
    open(part).transpose()
}

fn open(part: &Part) -> Result<Option<Box<dyn Speaks>>, Trouble> {
    let open = part.open()?;
    let info = say(&open, &ask_info())?;
    Ok(told_info(part.product, &info).map(|(model, version)| {
        let link = Link {
            open,
            model,
            version,
        };
        Box::new(link) as Box<dyn Speaks>
    }))
}

fn say(open: &Open, packet: &Packet) -> Result<Packet, Trouble> {
    let ask = || {
        open.ask(packet, |heard| match answers(packet, heard) {
            true => Answer::Yes,
            false => Answer::Other,
        })
    };
    ask().or_else(|_| ask())
}

impl Link {
    fn memory(&self) -> Result<Memory, Trouble> {
        let mut memory = Memory::default();
        match self.model.kind {
            Kind::K85 => memory.light = say(&self.open, &ask_light())?.to_vec(),
            Kind::Mg68 => {
                memory.light = say(&self.open, &ask_light())?.to_vec();
                memory.rate = say(&self.open, &ask_rate())?.to_vec();
            }
            Kind::Hall => {
                let Some(counts) = counts(self.model, self.version) else {
                    return Ok(memory);
                };
                memory.counts = counts;
                for page in 0..4 {
                    let heard = say(&self.open, &ask_depths(page))?;
                    let values = heard[1..].as_chunks::<2>().0;
                    memory
                        .depths
                        .extend(values.iter().map(|value| u16::from_le_bytes(*value)));
                }
            }
        }
        Ok(memory)
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(State {
            name: format!("{} {}", self.model.maker, self.model.name),
            knobs: knobs(self.model, &self.memory()?),
            effects: self.model.effects(),
            ..Default::default()
        })
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let memory = self.memory()?;
        let packets = tell(self.model, &memory, knob, value).ok_or(Trouble::Refused)?;
        for packet in &packets {
            self.open.tell(packet)?;
            std::thread::sleep(Duration::from_millis(25));
        }
        std::thread::sleep(Duration::from_millis(200));
        // The lights are said as before for up to a second.
        if matches!(
            knob,
            Knob::Effect | Knob::Speed | Knob::Brightness | Knob::Color
        ) {
            for _ in 0..10 {
                let now = knobs(self.model, &self.memory()?);
                if now.get(&knob).is_some_and(|setting| setting.now == value) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(200));
            }
        }
        Ok(())
    }
}
