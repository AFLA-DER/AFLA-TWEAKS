//! AULA's keyboards, each of the four ways after it said which one it is.

use std::time::Duration;

use afla_core::aula_keys::{f75, f99, hero, hfd};
use afla_core::keyboard::{Knob, State};
use afla_core::mouse::Answer;

use super::Speaks;
use crate::hid::{Open, Part, Talk, Trouble};

const WITHIN: Duration = Duration::from_secs(1);

pub fn connect(parts: &[Part]) -> Option<Result<Box<dyn Speaks>, Trouble>> {
    // Its ids, its part and how long its packets are, all as expected.
    let find = |vendor: u16, product: u16, usage: (u16, u16), length: usize, feature: bool| {
        parts.iter().find(|part| {
            let lengths = part.lengths;
            let fits = match feature {
                true => usize::from(lengths.feature) == length,
                false => [lengths.input, lengths.output].map(usize::from) == [length; 2],
            };
            (part.vendor, part.product, part.usage) == (vendor, product, usage) && fits
        })
    };
    if let Some(part) = find(
        hero::VENDOR,
        hero::PRODUCT,
        hero::USAGE,
        hero::LENGTH,
        false,
    ) {
        return Hero::connect(part).transpose();
    }
    if let Some(part) = find(f75::VENDOR, f75::PRODUCT, f75::USAGE, f75::LENGTH, true) {
        return F75::connect(part).transpose();
    }
    if let Some(part) = find(f99::VENDOR, f99::PRODUCT, f99::USAGE, f99::LENGTH, false) {
        return F99::connect(part).transpose();
    }
    [(hfd::CABLE, false), (hfd::RECEIVER, true)]
        .into_iter()
        .find_map(|((product, usage, size), receiver)| {
            let part = find(hfd::VENDOR, product, usage, size, false)?;
            Hfd::connect(part, size, receiver).transpose()
        })
}

fn boxed(keyboard: impl Speaks + 'static) -> Option<Box<dyn Speaks>> {
    Some(Box::new(keyboard))
}

fn state(name: &str, knobs: afla_core::aula_keys::Knobs, effects: &[&'static str]) -> State {
    State {
        name: format!("AULA {name}"),
        battery: None,
        knobs,
        effects: effects.to_vec(),
    }
}

struct Hero(Talk);

impl Hero {
    fn connect(part: &Part) -> Result<Option<Box<dyn Speaks>>, Trouble> {
        let keyboard = Hero(part.talk()?);
        let model = keyboard.say(&hero::ask_model())?;
        Ok(boxed(keyboard).filter(|_| model.starts_with(&hero::MODEL)))
    }

    fn say(&self, packet: &hero::Packet) -> Result<Vec<u8>, Trouble> {
        self.0.ask(packet, WITHIN, |heard| {
            hero::answer(packet, heard).map(<[u8]>::to_vec)
        })
    }

    fn memory(&self) -> Result<hero::Memory, Trouble> {
        let [light, rate, win_lock] = hero::asks();
        Ok(hero::Memory {
            light: self.say(&light)?,
            rate: self.say(&rate)?,
            win_lock: self.say(&win_lock)?,
        })
    }
}

impl Speaks for Hero {
    fn read(&self) -> Result<State, Trouble> {
        let knobs = hero::knobs(&self.memory()?);
        Ok(state("HERO 68 XS", knobs, &hero::EFFECTS))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let packet = hero::tell(&self.memory()?, knob, value).ok_or(Trouble::Refused)?;
        self.say(&packet)?;
        Ok(())
    }
}

struct F75(Open);

impl F75 {
    fn connect(part: &Part) -> Result<Option<Box<dyn Speaks>>, Trouble> {
        let keyboard = F75(part.open()?);
        let identity = keyboard.say(&f75::ask_identity(), |data| data == f75::IDENTITY)?;
        Ok(boxed(keyboard).filter(|_| identity == f75::IDENTITY))
    }

    /// Asked again while the answer isn't ready.
    fn say(&self, packet: &f75::Packet, ready: fn(&[u8]) -> bool) -> Result<Vec<u8>, Trouble> {
        let ask = || {
            self.0.ask(packet, |heard| {
                match f75::answer(packet, heard).filter(|data| ready(data)) {
                    Some(_) => Answer::Yes,
                    None => Answer::Other,
                }
            })
        };
        let reply = ask().or_else(|_| ask()).or_else(|_| ask())?;
        let data = f75::answer(packet, &reply).ok_or(Trouble::Refused)?;
        Ok(data.to_vec())
    }

    fn page(&self) -> Result<Vec<u8>, Trouble> {
        self.say(&f75::ask_light(), f75::is_page)
    }
}

impl Speaks for F75 {
    fn read(&self) -> Result<State, Trouble> {
        Ok(state("F75", f75::knobs(&self.page()?), &f75::EFFECTS))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let page = self.page()?;
        let packet = f75::tell(&page, knob, value).ok_or(Trouble::Refused)?;
        self.0.tell(&packet)?;
        std::thread::sleep(Duration::from_millis(80));
        // Some take longer to keep it.
        if self.page()? == page {
            std::thread::sleep(Duration::from_millis(320));
        }
        Ok(())
    }
}

struct F99(Talk);

impl F99 {
    fn connect(part: &Part) -> Result<Option<Box<dyn Speaks>>, Trouble> {
        let keyboard = F99(part.talk()?);
        let ours = keyboard.is_ours()?;
        Ok(boxed(keyboard).filter(|_| ours))
    }

    /// The receiver can be paired with another keyboard at any time.
    fn is_ours(&self) -> Result<bool, Trouble> {
        Ok(self.say(&f99::ask_identity())?.get(5) == Some(&f99::MODEL))
    }

    /// Sends a question and puts the pieces of its answer together.
    fn say(&self, frame: &f99::Frame) -> Result<Vec<u8>, Trouble> {
        self.0.tell(frame, WITHIN)?;
        let mut pieces = std::collections::BTreeMap::new();
        loop {
            let piece = self.0.hear(WITHIN, |heard| f99::piece(frame, heard))?;
            let total = usize::from(piece.total);
            pieces.insert(piece.index, piece.data);
            if pieces.len() >= total {
                return Ok(pieces.into_values().flatten().collect());
            }
        }
    }

    fn page(&self) -> Result<Vec<u8>, Trouble> {
        if !self.is_ours()? {
            return Err(Trouble::Refused);
        }
        let mut page = self.say(&f99::ask_light())?;
        page.truncate(f99::PAGE);
        match f99::is_page(&page) {
            true => Ok(page),
            false => Err(Trouble::Refused),
        }
    }
}

impl Speaks for F99 {
    fn read(&self) -> Result<State, Trouble> {
        Ok(state("F99 Pro", f99::knobs(&self.page()?), &f99::EFFECTS))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let frames = f99::tell(&self.page()?, knob, value).ok_or(Trouble::Refused)?;
        for frame in frames {
            self.0.tell(&frame, WITHIN)?;
            std::thread::sleep(Duration::from_millis(20));
        }
        std::thread::sleep(Duration::from_millis(50));
        Ok(())
    }
}

struct Hfd {
    talk: Talk,
    size: usize,
    receiver: bool,
}

impl Hfd {
    fn connect(
        part: &Part,
        size: usize,
        receiver: bool,
    ) -> Result<Option<Box<dyn Speaks>>, Trouble> {
        let talk = part.talk()?;
        let keyboard = Hfd {
            talk,
            size,
            receiver,
        };
        let info = keyboard.say(&hfd::ask_info(size))?;
        Ok(boxed(keyboard).filter(|_| hfd::is_ours(&info)))
    }

    /// Sends the pieces one by one, each after the answer to the one before.
    fn say(&self, chunks: &[hfd::Chunk]) -> Result<Vec<u8>, Trouble> {
        let mut block = Vec::new();
        for chunk in chunks {
            let ask = || {
                self.talk.ask(&chunk.packet, WITHIN, |heard| {
                    hfd::answer(chunk, heard).map(<[u8]>::to_vec)
                })
            };
            block.extend(ask().or_else(|_| ask())?);
            if self.receiver {
                std::thread::sleep(Duration::from_millis(25));
            }
        }
        Ok(block)
    }

    fn memory(&self) -> Result<hfd::Memory, Trouble> {
        let block = |block| self.say(&hfd::ask(block, self.size));
        Ok(hfd::Memory {
            mode: block(hfd::MODE)?,
            light: block(hfd::LIGHT)?,
            keys: block(hfd::KEYS)?,
        })
    }
}

impl Speaks for Hfd {
    fn read(&self) -> Result<State, Trouble> {
        let knobs = hfd::knobs(&self.memory()?);
        Ok(state("MINI60HE MAX", knobs, &hfd::EFFECTS))
    }

    fn tell(&self, knob: Knob, value: u32) -> Result<(), Trouble> {
        let memory = self.memory()?;
        let chunks = hfd::tell(&memory, knob, value, self.size).ok_or(Trouble::Refused)?;
        self.say(&chunks)?;
        let settle = if self.receiver { 180 } else { 20 };
        std::thread::sleep(Duration::from_millis(settle));
        Ok(())
    }
}
