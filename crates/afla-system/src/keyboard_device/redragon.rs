//! The Hall-effect keyboards of Redragon and Wraith.

use std::time::Duration;

use afla_core::keyboard::{Knob, State};
use afla_core::redragon_keys::*;

use super::Speaks;
use crate::hid::{Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_secs(1);

struct Link {
    talk: Talk,
    model: &'static Model,
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let part = parts.iter().find(|part| {
        let lengths = [part.lengths.input, part.lengths.output].map(usize::from);
        (part.vendor, part.product, part.usage) == (VENDOR, PRODUCT, USAGE)
            && lengths == [LENGTH; 2]
    })?;
    open(part).transpose()
}

fn open(part: &Part) -> Result<Option<Box<dyn Speaks>>, Trouble> {
    let talk = part.talk()?;
    talk.tell(&ask_identity(), WITHIN)?;
    let mut pages = [None, None];
    let model = loop {
        let (page, text) = talk.hear(WITHIN, identity)?;
        pages[usize::from(page)] = Some(text);
        if let [Some(identity), Some(build)] = &pages {
            break find(identity, build);
        }
    };
    Ok(model.map(|model| Box::new(Link { talk, model }) as Box<dyn Speaks>))
}

impl Link {
    fn say(&self, packet: &Packet) -> Result<Vec<u8>, Trouble> {
        self.talk.ask(packet, WITHIN, |heard| {
            answer(packet, heard).map(<[u8]>::to_vec)
        })
    }

    fn memory(&self) -> Result<Memory, Trouble> {
        Ok(Memory {
            modes: self.say(&ask_modes())?,
            light: self.say(&ask_light())?,
            rate: self.say(&ask_rate())?,
        })
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(State {
            name: format!("{} {}", self.model.maker, self.model.name),
            knobs: knobs(&self.memory()?),
            ..Default::default()
        })
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let packet = tell(&self.memory()?, knob, value).ok_or(Trouble::Refused)?;
        self.talk.tell(&packet, WITHIN)?;
        std::thread::sleep(Duration::from_millis(50));
        Ok(())
    }
}
