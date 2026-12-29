//! Razer's keyboards.

use afla_core::keyboard::{Knob, State};
use afla_core::razer::{REPORT, Rates, Report, VENDOR, answer};
use afla_core::razer_keys::*;

use super::Speaks;
use crate::hid::{Open, Part, Trouble};

struct Link {
    open: Open,
    id: u8,
    name: &'static str,
}

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    let known = (parts.iter())
        .filter(|part| part.vendor == VENDOR && usize::from(part.lengths.feature) == REPORT)
        .filter(|part| takes(part.product, part.usage))
        .filter_map(|part| Some((part, model(part.product)?)));
    let mut trouble = None;
    for (part, name) in known {
        // Windows keeps a keyboard for itself, but lets these packets through.
        let Ok(open) = part.open_shared() else {
            continue;
        };
        for id in IDS {
            let sent = ask_firmware(id);
            match open.ask(&sent, |heard| answer(&sent, heard)) {
                Ok(_) => return Some(Ok(Box::new(Link { open, id, name }))),
                Err(Trouble::Asleep) => trouble = Some(Trouble::Asleep),
                Err(_) => {}
            }
        }
    }
    trouble.map(Err)
}

impl Link {
    /// `None` for what this keyboard doesn't have.
    fn hear(&self, sent: Report) -> Result<Option<Report>, Trouble> {
        match self.open.ask(&sent, |heard| answer(&sent, heard)) {
            Ok(heard) => Ok(Some(heard)),
            Err(Trouble::Asleep) => Err(Trouble::Asleep),
            Err(_) => Ok(None),
        }
    }

    fn told(&self) -> Result<Told, Trouble> {
        let mut told = Told::default();
        for way in [Lights::Newer, Lights::Older] {
            if let Some(heard) = self.hear(way.ask(self.id))? {
                told.brightness = Some((way, way.told(&heard)));
                break;
            }
        }
        for way in [Rates::Fast, Rates::Usual] {
            let heard = self.hear(way.ask(self.id))?;
            told.rate = heard.and_then(|heard| Some((way, told_rate(way, &heard)?)));
            if told.rate.is_some() {
                break;
            }
        }
        Ok(told)
    }
}

impl Speaks for Link {
    fn read(&self) -> Result<State, Trouble> {
        Ok(self.told()?.state(self.name))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let sent = self.told()?.tell(self.id, knob, value);
        let sent = sent.ok_or(Trouble::Refused)?;
        self.hear(sent)?.ok_or(Trouble::Refused)?;
        Ok(())
    }
}
