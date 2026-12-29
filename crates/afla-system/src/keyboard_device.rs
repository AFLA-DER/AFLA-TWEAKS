//! Keyboards that keep their settings inside: finding the first one that
//! answers, reading it and changing one value at a time.

use std::time::Duration;
mod logitech;
mod mchose;
mod razer;
mod wooting;
mod wuque;

use afla_core::keyboard::{Knob, State};

use crate::hid::{self, Part, Trouble};

mod arbiter;
mod atk;
mod attackshark;
mod aula;
mod dareu;
mod holtek;
mod redragon;

/// What every family can do.
trait Speaks: Send {
    fn read(&self) -> Result<State, Trouble>;
    /// Sends the change; `change` then reads the value again.
    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble>;
}

type Connect = fn(&[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>>;

/// A new family is a module and a line here.
const FAMILIES: [Connect; 12] = [
    wooting::connect,
    wuque::connect,
    razer::connect,
    logitech::connect,
    mchose::connect,
    aula::connect,
    redragon::connect,
    dareu::connect,
    attackshark::connect,
    atk::connect,
    arbiter::connect,
    holtek::connect,
];

fn connect() -> Result<Box<dyn Speaks>, Trouble> {
    let parts = hid::parts();
    let mut trouble = Trouble::Asleep;
    for family in FAMILIES {
        match family(&parts) {
            Some(Ok(keyboard)) => return Ok(keyboard),
            Some(Err(other)) => trouble = other,
            None => {}
        }
    }
    Err(trouble)
}

pub fn read() -> Result<State, Trouble> {
    connect()?.read()
}

/// Changes one value of the keyboard with this name and reads it again.
pub fn change(name: &str, knob: Knob, value: u32) -> Result<(), Trouble> {
    // Some disconnect for a moment after a change.
    const TRIES: u32 = 8;
    const WAIT: Duration = Duration::from_millis(250);
    let keyboard = connect()?;
    let before = keyboard.read()?;
    if before.name != name || !before.takes(knob, value) {
        return Err(Trouble::Refused);
    }
    keyboard.tell(knob, value)?;
    drop(keyboard);
    let mut last = Trouble::Refused;
    for _ in 0..TRIES {
        match read() {
            Ok(after) if after.name == name => {
                let now = after.knobs.get(&knob).map(|setting| setting.now);
                if now == Some(value) {
                    return Ok(());
                }
                last = Trouble::Refused;
            }
            Ok(_) => return Err(Trouble::Refused),
            Err(trouble) => last = trouble,
        }
        std::thread::sleep(WAIT);
    }
    Err(last)
}
