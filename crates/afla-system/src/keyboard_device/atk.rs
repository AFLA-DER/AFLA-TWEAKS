//! ATK's magnetic keyboards and those made with them.

use std::time::Duration;

use afla_core::atk_keys::*;
use afla_core::keyboard::{Knob, State};

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_millis(500);

struct Link {
    talk: Talk,
    name: String,
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let (part, (maker, model)) = parts.iter().find_map(|part| {
        let lengths = [part.lengths.input, part.lengths.output].map(usize::from);
        let ours = (part.vendor, part.usage) == (VENDOR, USAGE) && lengths == [LENGTH; 2];
        ours.then(|| Some((part, find(part.product)?)))?
    })?;
    let name = format!("{maker} {model}");
    Some(
        part.talk()
            .map(|talk| Box::new(Link { talk, name }) as Box<dyn Speaks>),
    )
}

impl Link {
    fn say(&self, packet: &Packet) -> Result<Vec<u8>, Trouble> {
        self.talk.ask(packet, WITHIN, |heard| {
            answer(packet, heard).map(|reply| reply.to_vec())
        })
    }

    /// Not every one has lights or sleeps.
    fn memory(&self) -> Result<Memory, Trouble> {
        Ok(Memory {
            feature: self.say(&ask_feature())?,
            sleep: self.say(&ask_sleep()).unwrap_or_default(),
            light: self.say(&ask_light()).unwrap_or_default(),
        })
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(State {
            name: self.name.clone(),
            knobs: knobs(&self.memory()?),
            ..Default::default()
        })
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let packet = tell(&self.memory()?, knob, value).ok_or(Trouble::Refused)?;
        self.say(&packet)?;
        std::thread::sleep(Duration::from_millis(30));
        Ok(())
    }
}
