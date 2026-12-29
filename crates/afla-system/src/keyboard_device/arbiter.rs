//! Arbiter Studio's magnetic keyboards.

use std::time::Duration;

use afla_core::arbiter_keys::*;
use afla_core::keyboard::{Knob, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_secs(1);

struct Link {
    talk: Talk,
    model: &'static Model,
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let (part, model) = parts.iter().find_map(|part| {
        let lengths = [part.lengths.input, part.lengths.output].map(usize::from);
        let fits = part.usage.1 == USAGE && lengths == [LENGTH; 2];
        let model = find(part.vendor, part.product, part.usage.0)?;
        fits.then_some((part, model))
    })?;
    Some(
        part.talk()
            .map(|talk| Box::new(Link { talk, model }) as Box<dyn Speaks>),
    )
}

impl Link {
    fn say(&self, packet: &Packet) -> Result<Vec<u8>, Trouble> {
        self.talk.ask(packet, WITHIN, |heard| {
            answer(packet, heard).map(<[u8]>::to_vec)
        })
    }

    fn memory(&self) -> Result<Memory, Trouble> {
        let light = self.say(&ask_light())?;
        let mut travel = Vec::new();
        for packet in self.model.ask_travel() {
            travel.extend(entries(&self.say(&packet)?));
        }
        Ok(Memory { light, travel })
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(State {
            name: format!("Arbiter {}", self.model.name),
            knobs: knobs(self.model, &self.memory()?),
            effects: EFFECTS.to_vec(),
            ..Default::default()
        })
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let memory = self.memory()?;
        let packets = tell(self.model, &memory, knob, value).ok_or(Trouble::Refused)?;
        for packet in &packets {
            self.say(packet)?;
        }
        Ok(())
    }
}
