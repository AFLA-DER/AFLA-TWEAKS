//! Cosmic Byte's keyboard with a Holtek chip.

use std::time::Duration;

use afla_core::holtek_keys::*;
use afla_core::keyboard::{Knob, State};
use afla_core::mouse::Answer;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

struct Link(Open);

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let part = parts.iter().find(|part| {
        (part.vendor, part.product, part.usage) == (VENDOR, PRODUCT, USAGE)
            && usize::from(part.lengths.feature) == LENGTH
    })?;
    Some(
        part.open()
            .map(|open| Box::new(Link(open)) as Box<dyn Speaks>),
    )
}

impl Link {
    fn light(&self) -> Result<Packet, Trouble> {
        let sent = ask_light();
        self.0.ask(&sent, |heard| match answers(&sent, heard) {
            true => Answer::Yes,
            false => Answer::Other,
        })
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(State {
            name: "Cosmic Byte CB-GK-31 Artemis".into(),
            knobs: knobs(&self.light()?),
            effects: EFFECTS.to_vec(),
            ..Default::default()
        })
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let packet = tell(&self.light()?, knob, value).ok_or(Trouble::Refused)?;
        self.0.tell(&packet)?;
        std::thread::sleep(Duration::from_millis(15));
        Ok(())
    }
}
