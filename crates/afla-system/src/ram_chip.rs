//! Reads the speeds a memory module declares in its own chip (SPD), through
//! PawnIO and the motherboard's slow bus (SMBus). Only the resident does it,
//! and only when the user asks; it answers with speeds and nothing else.
//!
//! The profiles are not on the chip's first page, so the app has to turn it,
//! and that is a write: the only one it can send ([`Ask`]). DDR5 and DDR4 turn
//! the page in two different ways, and the DDR5 one sent to a DDR4 chip would
//! write over its data: each is sent only to chips that said what they are, on
//! a PC whose firmware says the same.

use std::time::Duration;

use afla_core::memory::Slot;
use afla_core::ram_chip::{self, Chip};

/// Everything the app can ask of the bus. `slot`: 0 to 7.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Read {
        slot: u8,
        at: u8,
    },
    /// Answered only while the DDR4 chips are on their first page.
    Ddr4First,
    /// Writes: turns the page of one DDR5 chip, 0 to 7.
    Ddr5Turn {
        slot: u8,
        page: u8,
    },
    /// Writes: turns the page of all the DDR4 chips together.
    Ddr4Turn {
        second: bool,
    },
}

/// Where a DDR5 chip keeps its page. On a DDR4 one this is data.
const DDR5_PAGE: u8 = 0x0B;

impl Ask {
    /// The address, whether it reads, the register, the kind of message and
    /// what is written; `None` for what must never leave the app.
    fn message(self) -> Option<[u64; 5]> {
        const ONE_BYTE: u64 = 1;
        const REGISTER: u64 = 2;
        let chip = |slot: u8| (slot < 8).then_some(0x50 + u64::from(slot));
        Some(match self {
            Self::Read { slot, at } => [chip(slot)?, 1, at.into(), REGISTER, 0],
            Self::Ddr4First => [0x36, 1, 0, ONE_BYTE, 0],
            Self::Ddr5Turn { slot, page } if page < 8 => {
                [chip(slot)?, 0, DDR5_PAGE.into(), REGISTER, page.into()]
            }
            Self::Ddr5Turn { .. } => return None,
            Self::Ddr4Turn { second } => [0x36 + u64::from(second), 0, 0, ONE_BYTE, 0],
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Fault {
    /// Nothing at that address, or it did not want to answer.
    Silent,
    Failed(String),
}

impl From<Fault> for String {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Silent => "a memory module stopped answering".into(),
            Fault::Failed(why) => why,
        }
    }
}

trait Wire {
    fn send(&self, ask: Ask) -> Result<u8, Fault>;

    /// Lets a chip settle.
    fn wait(&self) {
        std::thread::sleep(Duration::from_millis(5));
    }

    /// Reading again does no harm: the bus may have been busy.
    fn read(&self, slot: u8, at: u8) -> Result<u8, Fault> {
        let mut last = self.send(Ask::Read { slot, at });
        for _ in 0..2 {
            if !matches!(last, Err(Fault::Failed(_))) {
                break;
            }
            self.wait();
            last = self.send(Ask::Read { slot, at });
        }
        last
    }

    /// The first two bytes of what is in the slot.
    fn first_two(&self, slot: u8) -> Result<Option<[u8; 2]>, String> {
        match self.read(slot, 0) {
            Err(Fault::Silent) => Ok(None),
            Err(fault) => Err(fault.into()),
            Ok(first) => Ok(Some([first, self.read(slot, 1)?])),
        }
    }
}

/// How a DDR5 chip introduces itself.
const DDR5_CHIP: [u8; 2] = [0x51, 0x18];

/// Turns the page of a DDR5 chip and checks it did.
fn turn_ddr5(wire: &impl Wire, slot: u8, page: u8) -> Result<(), String> {
    for _ in 0..3 {
        let _ = wire.send(Ask::Ddr5Turn { slot, page });
        wire.wait();
        if wire.read(slot, DDR5_PAGE) == Ok(page) {
            return Ok(());
        }
    }
    Err("a memory chip did not turn its page".into())
}

/// The chips of DDR5 modules. `locked`: the motherboard forbids writing to
/// them, so only the first page can be read.
fn read_ddr5(wire: &impl Wire, locked: bool) -> Result<Vec<Chip>, String> {
    let mut chips = Vec::new();
    for slot in 0..8 {
        if wire.first_two(slot)? != Some(DDR5_CHIP) {
            continue;
        }
        let before = wire.read(slot, DDR5_PAGE)?;
        // Beyond the pages: a way of answering the app doesn't know.
        if before > 7 || (locked && before != 0) {
            return Err("a memory chip answers in a way the app doesn't know".into());
        }
        let mut spd = [0; ram_chip::DDR5_SIZE];
        let byte = |at: usize| wire.read(slot, 0x80 | (at % 0x80) as u8);
        if locked {
            for at in [20, 21] {
                spd[at] = byte(at)?;
            }
            chips.push(Chip {
                base: ram_chip::ddr5_base(&spd)?,
                profiles: None,
            });
            continue;
        }
        let first_page = [20, 21];
        let rest = ram_chip::DDR5_PROFILES..ram_chip::DDR5_SIZE;
        let mut read = || {
            for page in [0, 5, 6, 7] {
                turn_ddr5(wire, slot, page)?;
                for at in first_page.into_iter().chain(rest.clone()) {
                    if at / 0x80 == usize::from(page) {
                        spd[at] = byte(at)?;
                    }
                }
                // Another program may have turned it in the meantime.
                if wire.read(slot, DDR5_PAGE)? != page {
                    return Err("another program is reading the memory".to_string());
                }
            }
            Ok(())
        };
        let done = read();
        turn_ddr5(wire, slot, before)?;
        done?;
        chips.push(ram_chip::ddr5(&spd)?);
    }
    Ok(chips)
}

/// Whether the DDR4 chips are on their first page.
fn ddr4_first(wire: &impl Wire) -> Result<bool, String> {
    match wire.send(Ask::Ddr4First) {
        Ok(_) => Ok(true),
        Err(Fault::Silent) => Ok(false),
        Err(fault) => Err(fault.into()),
    }
}

/// Some modules turn the page without saying so: what counts is where they are
/// afterwards.
fn turn_ddr4(wire: &impl Wire, second: bool) -> Result<(), String> {
    for _ in 0..3 {
        let _ = wire.send(Ask::Ddr4Turn { second });
        wire.wait();
        if ddr4_first(wire) == Ok(!second) {
            return Ok(());
        }
    }
    Err("the memory chips did not turn their page".into())
}

/// The chips of `modules` DDR4 modules; not one page is turned unless all of
/// them were found.
fn read_ddr4(wire: &impl Wire, modules: usize) -> Result<Vec<Chip>, String> {
    const DDR4: u8 = 0x0C;
    let mut found = Vec::new();
    for slot in 0..8 {
        match wire.first_two(slot)? {
            None => {}
            Some(DDR5_CHIP) => return Err("DDR5 chips where the PC says DDR4".into()),
            Some(_) if wire.read(slot, 2)? != DDR4 => {}
            Some(_) => found.push((slot, [0; ram_chip::DDR4_SIZE])),
        }
    }
    if found.len() != modules {
        return Err(answered(found.len(), modules));
    }
    if !ddr4_first(wire)? {
        return Err("another program is reading the memory".into());
    }
    for (slot, spd) in &mut found {
        for at in [18, 125] {
            spd[at] = wire.read(*slot, at as u8)?;
        }
    }
    let mut read = || {
        turn_ddr4(wire, true)?;
        for (slot, spd) in &mut found {
            for (at, byte) in spd.iter_mut().enumerate().skip(ram_chip::DDR4_PROFILES) {
                *byte = wire.read(*slot, (at % 0x100) as u8)?;
            }
        }
        if ddr4_first(wire)? {
            return Err("another program is reading the memory".to_string());
        }
        Ok(())
    };
    let done = read();
    // Whatever happened: some PCs don't start again with the second page on.
    turn_ddr4(wire, false).map_err(|_| NOT_BACK)?;
    done?;
    found.iter().map(|(_, spd)| ram_chip::ddr4(spd)).collect()
}

/// The window shows it in the user's language.
pub const NOT_BACK: &str = "ram_page_not_back";

fn answered(some: usize, all: usize) -> String {
    format!("{some} memory modules out of {all} answered")
}

/// The kind of the PC's modules, when they are all alike and in slots, and how
/// many they are.
fn kind(slots: &[Slot]) -> Result<(&'static str, usize), String> {
    let modules: Vec<_> = slots
        .iter()
        .filter_map(|slot| slot.module.as_ref())
        .collect();
    match modules.first() {
        Some(first)
            if matches!(first.kind, "DDR5" | "DDR4")
                && modules
                    .iter()
                    .all(|module| module.kind == first.kind && !module.soldered) =>
        {
            Ok((first.kind, modules.len()))
        }
        _ => Err("only DDR4 and DDR5 modules in slots can be read".into()),
    }
}

/// Whether this PC's memory is of a kind the app can read.
pub fn can_read(slots: &[Slot]) -> bool {
    kind(slots).is_ok()
}

/// One for each module, or why not. Under a second; never on the window's
/// thread.
pub fn read() -> Result<Vec<Chip>, String> {
    let (kind, modules) = kind(crate::memory::slots())?;
    let chips = imp::with_bus(|bus| match kind {
        "DDR4" => read_ddr4(bus, modules),
        _ => read_ddr5(bus, bus.locked()?),
    })?;
    if chips.len() != modules {
        return Err(answered(chips.len(), modules));
    }
    Ok(chips)
}

#[cfg(not(windows))]
mod imp {
    use super::{Ask, Fault, Wire};

    pub struct Bus;

    impl Bus {
        pub fn locked(&self) -> Result<bool, String> {
            Err("Windows only".into())
        }
    }

    impl Wire for Bus {
        fn send(&self, _: Ask) -> Result<u8, Fault> {
            Err(Fault::Silent)
        }
    }

    pub fn with_bus<T>(_: impl FnOnce(&Bus) -> Result<T, String>) -> Result<T, String> {
        Err("Windows only".into())
    }
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::ERROR_NO_SUCH_DEVICE;
    use windows::core::{s, w};

    use super::{Ask, Fault, Wire};
    use crate::core_temps::driver::{Library, Lock, Module, failed, processor};

    pub struct Bus {
        module: Module,
        intel: bool,
    }

    impl Bus {
        fn open() -> Result<Self, String> {
            let intel = match processor("VendorIdentifier").as_str() {
                "AuthenticAMD" => false,
                "GenuineIntel" => true,
                _ => return Err("this processor is not one the app can read".into()),
            };
            let name = if intel {
                "SmbusI801.bin"
            } else {
                "SmbusPIIX4.bin"
            };
            Ok(Self {
                module: Module::load(&Library::load()?, name)?,
                intel,
            })
        }

        /// Whether the motherboard forbids writing to the modules' chips.
        pub fn locked(&self) -> Result<bool, String> {
            if !self.intel {
                return Ok(false);
            }
            let [on] = self.module.call::<1>(s!("ioctl_write_protection"), &[])?;
            Ok(on != 0)
        }
    }

    impl Wire for Bus {
        fn send(&self, ask: Ask) -> Result<u8, Fault> {
            let message = ask
                .message()
                .ok_or_else(|| Fault::Failed("refused".into()))?;
            self.module
                .send::<1>(s!("ioctl_smbus_xfer"), &message)
                .map(|[value]| value as u8)
                .map_err(|code| {
                    if code == ERROR_NO_SUCH_DEVICE.to_hresult() {
                        Fault::Silent
                    } else {
                        Fault::Failed(failed("memory", code))
                    }
                })
        }
    }

    /// Does `work` while no other program that respects the lock uses the bus.
    pub fn with_bus<T>(work: impl FnOnce(&Bus) -> Result<T, String>) -> Result<T, String> {
        let lock = Lock::open(w!(r"Global\Access_SMBUS.HTP.Method"))?;
        lock.hold(|| {
            let bus = Bus::open()?;
            if !bus.intel {
                // Asks which of the bus's branches is in use, without changing it:
                // the memory is on the first.
                let ask = [u64::MAX];
                let [branch] = bus.module.call::<1>(s!("ioctl_piix4_port_sel"), &ask)?;
                if branch != 0 {
                    return Err("another program is using the motherboard's bus".into());
                }
            }
            work(&bus)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// A made-up bus. Every chip has its bytes; `ddr5` chips have a page each,
    /// the others one for all.
    #[derive(Default)]
    struct Fake {
        chips: Vec<(u8, Vec<u8>)>,
        ddr5: bool,
        pages: RefCell<[u8; 8]>,
        writes: RefCell<Vec<Ask>>,
        /// Fails for good after this many messages; page turns still work.
        breaks_after: Option<usize>,
        sent: RefCell<usize>,
        /// Turns the page without saying yes.
        shy: bool,
        /// DDR4 chips that never go back to the first page.
        stuck: bool,
        /// Another program turns the page back after this many messages.
        meddled_after: Option<usize>,
    }

    impl Wire for Fake {
        fn send(&self, ask: Ask) -> Result<u8, Fault> {
            assert!(ask.message().is_some());
            *self.sent.borrow_mut() += 1;
            let sent = *self.sent.borrow();
            let mut pages = self.pages.borrow_mut();
            if self.meddled_after == Some(sent) {
                *pages = [0; 8];
            }
            match ask {
                Ask::Read { slot, at } => {
                    let chip = self.chips.iter().find(|(place, _)| *place == slot);
                    let (_, data) = chip.ok_or(Fault::Silent)?;
                    let page = usize::from(pages[usize::from(slot)]);
                    let broken = self.breaks_after.is_some_and(|after| sent > after);
                    if broken && (!self.ddr5 || at != DDR5_PAGE) {
                        return Err(Fault::Failed("broken".into()));
                    }
                    Ok(match (self.ddr5, at) {
                        (true, 0) => 0x51,
                        (true, 1) => 0x18,
                        (true, DDR5_PAGE) => page as u8,
                        (true, at) if at >= 0x80 => data[page * 0x80 + usize::from(at - 0x80)],
                        (true, _) => 0,
                        (false, at) => data[page * 0x100 + usize::from(at)],
                    })
                }
                Ask::Ddr4First => {
                    assert!(!self.ddr5);
                    if pages[0] == 0 {
                        Ok(0)
                    } else {
                        Err(Fault::Silent)
                    }
                }
                Ask::Ddr5Turn { slot, page } => {
                    // On a DDR4 chip this would write over its data.
                    assert!(self.ddr5);
                    self.writes.borrow_mut().push(ask);
                    pages[usize::from(slot)] = page;
                    Ok(0)
                }
                Ask::Ddr4Turn { second } => {
                    assert!(!self.ddr5);
                    self.writes.borrow_mut().push(ask);
                    *pages = [u8::from(second || self.stuck); 8];
                    if self.shy { Err(Fault::Silent) } else { Ok(0) }
                }
            }
        }

        fn wait(&self) {}
    }

    fn ddr5(expo: bool) -> Vec<u8> {
        let mut spd = vec![0; ram_chip::DDR5_SIZE];
        spd[20..22].copy_from_slice(&416u16.to_le_bytes());
        if expo {
            spd[0x340..0x344].copy_from_slice(b"EXPO");
            spd[0x34E..0x350].copy_from_slice(&333u16.to_le_bytes());
        }
        spd
    }

    fn ddr4(xmp: bool) -> Vec<u8> {
        let mut spd = vec![0; ram_chip::DDR4_SIZE];
        (spd[0], spd[1], spd[2], spd[18]) = (0x23, 0x11, 0x0C, 6);
        if xmp {
            spd[0x180..0x183].copy_from_slice(&[0x0C, 0x4A, 1]);
            (spd[0x18C], spd[0x1AF]) = (5, -69i8 as u8);
        }
        spd
    }

    fn chip(base: u32, profiles: &[u32]) -> Chip {
        Chip {
            base,
            profiles: Some(profiles.to_vec()),
        }
    }

    #[test]
    fn only_page_turns_are_ever_written() {
        let mut writes = Vec::new();
        for slot in 0..=255 {
            for page in 0..=255 {
                writes.extend(Ask::Ddr5Turn { slot, page }.message());
                assert!(
                    Ask::Read { slot, at: page }
                        .message()
                        .is_none_or(|ask| ask[1] == 1 && (0x50..=0x57).contains(&ask[0]))
                );
            }
        }
        assert_eq!(writes.len(), 64);
        assert!(writes.iter().all(|[address, read, register, _, page]| {
            (0x50..=0x57).contains(address) && (*read, *register) == (0, 0x0B) && *page < 8
        }));
        assert_eq!(Ask::Ddr4First.message(), Some([0x36, 1, 0, 1, 0]));
        let turn = |second| Ask::Ddr4Turn { second }.message().unwrap();
        assert_eq!(
            (turn(false), turn(true)),
            ([0x36, 0, 0, 1, 0], [0x37, 0, 0, 1, 0])
        );
    }

    #[test]
    fn ddr5_is_read_and_its_page_put_back() {
        let fake = Fake {
            chips: vec![(0, ddr5(false)), (2, ddr5(true))],
            ddr5: true,
            pages: RefCell::new([0, 0, 3, 0, 0, 0, 0, 0]),
            ..Fake::default()
        };
        assert_eq!(
            read_ddr5(&fake, false),
            Ok(vec![chip(4800, &[]), chip(4800, &[6000])])
        );
        assert_eq!(fake.pages.borrow()[..3], [0, 0, 3]);
    }

    #[test]
    fn a_locked_ddr5_gives_its_base_speed_and_is_not_written() {
        let fake = Fake {
            chips: vec![(1, ddr5(true))],
            ddr5: true,
            ..Fake::default()
        };
        let only_base = Chip {
            base: 4800,
            profiles: None,
        };
        assert_eq!(read_ddr5(&fake, true), Ok(vec![only_base]));
        assert!(fake.writes.borrow().is_empty());
        fake.pages.borrow_mut()[1] = 2;
        assert!(read_ddr5(&fake, true).is_err());
        assert!(fake.writes.borrow().is_empty());
    }

    #[test]
    fn a_chip_that_is_not_ddr5_is_never_written_as_one() {
        let fake = Fake {
            chips: vec![(0, ddr4(true))],
            ..Fake::default()
        };
        assert_eq!(read_ddr5(&fake, false), Ok(vec![]));
        assert!(fake.writes.borrow().is_empty());
    }

    #[test]
    fn ddr4_is_read_and_its_page_put_back() {
        for shy in [false, true] {
            let fake = Fake {
                chips: vec![(0, ddr4(true)), (1, ddr4(false))],
                shy,
                ..Fake::default()
            };
            assert_eq!(
                read_ddr4(&fake, 2),
                Ok(vec![chip(2666, &[3600]), chip(2666, &[])])
            );
            let turn = |second| Ask::Ddr4Turn { second };
            assert_eq!(*fake.writes.borrow(), [turn(true), turn(false)]);
            assert_eq!(*fake.pages.borrow(), [0; 8]);
        }
    }

    #[test]
    fn ddr4_is_left_alone_when_something_does_not_add_up() {
        let untouched = |fake: Fake, modules| {
            assert!(read_ddr4(&fake, modules).is_err());
            assert!(fake.writes.borrow().is_empty());
        };
        // A module that does not answer.
        let one = || vec![(0, ddr4(true))];
        untouched(
            Fake {
                chips: one(),
                ..Fake::default()
            },
            2,
        );
        // Another program left them on the second page.
        untouched(
            Fake {
                chips: one(),
                pages: RefCell::new([1; 8]),
                ..Fake::default()
            },
            1,
        );
        // Something that is not DDR4 memory.
        let mut other = ddr4(true);
        other[2] = 0x0B;
        untouched(
            Fake {
                chips: vec![(0, other)],
                ..Fake::default()
            },
            1,
        );
        // DDR5 chips where the firmware says DDR4.
        untouched(
            Fake {
                chips: vec![(0, ddr5(true))],
                ddr5: true,
                ..Fake::default()
            },
            1,
        );
    }

    #[test]
    fn the_page_goes_back_even_when_reading_fails() {
        for (is_ddr5, data) in [(true, ddr5(true)), (false, ddr4(true))] {
            let fake = Fake {
                chips: vec![(0, data)],
                ddr5: is_ddr5,
                breaks_after: Some(60),
                ..Fake::default()
            };
            let read = if is_ddr5 {
                read_ddr5(&fake, false)
            } else {
                read_ddr4(&fake, 1)
            };
            assert!(read.unwrap_err().contains("broken"));
            assert!(fake.writes.borrow().len() > 1);
            assert_eq!(*fake.pages.borrow(), [0; 8]);
        }
    }

    #[test]
    fn ddr4_chips_that_stay_on_the_second_page_have_their_own_error() {
        let fake = Fake {
            chips: vec![(0, ddr4(true))],
            stuck: true,
            ..Fake::default()
        };
        assert_eq!(read_ddr4(&fake, 1), Err(NOT_BACK.into()));
    }

    #[test]
    fn a_page_turned_by_another_program_is_noticed() {
        for (is_ddr5, data) in [(true, ddr5(true)), (false, ddr4(true))] {
            let fake = Fake {
                chips: vec![(0, data)],
                ddr5: is_ddr5,
                meddled_after: Some(60),
                ..Fake::default()
            };
            let read = if is_ddr5 {
                read_ddr5(&fake, false)
            } else {
                read_ddr4(&fake, 1)
            };
            assert!(read.unwrap_err().contains("another program"));
        }
    }

    #[test]
    fn only_modules_of_one_known_kind_in_slots_are_read() {
        let slot = |kind, soldered| Slot {
            module: Some(afla_core::memory::Module {
                kind,
                soldered,
                ..Default::default()
            }),
            ..Slot::default()
        };
        let empty = Slot::default();
        assert_eq!(
            kind(&[slot("DDR5", false), empty.clone(), slot("DDR5", false)]),
            Ok(("DDR5", 2))
        );
        assert_eq!(kind(&[slot("DDR4", false)]), Ok(("DDR4", 1)));
        for other in [
            vec![slot("DDR5", false), slot("DDR4", false)],
            vec![slot("LPDDR5", true)],
            vec![slot("DDR4", true)],
            vec![slot("DDR3", false)],
            vec![empty],
        ] {
            assert!(!can_read(&other));
        }
    }

    /// Needs PawnIO, the modules and the administrator.
    #[test]
    #[ignore]
    fn reads_this_pcs_memory() {
        println!("{:?}", read());
    }
}
