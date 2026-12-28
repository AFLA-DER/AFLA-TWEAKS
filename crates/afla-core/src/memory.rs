//! The memory modules as the PC's firmware lists them (SMBIOS), and a guess on
//! their overclocking profile (XMP on Intel, EXPO on AMD). The profile itself
//! is not listed anywhere Windows can read: only the speeds are.

/// A module of the PC, or an empty slot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Slot {
    /// Its name on the motherboard, e.g. "DIMM 0"; many boards repeat it.
    pub name: String,
    /// The channel it is on, e.g. "P0 CHANNEL A".
    pub bank: String,
    /// `None`: nothing in the slot.
    pub module: Option<Module>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Module {
    /// `None` when the firmware does not say.
    pub bytes: Option<u64>,
    /// "DDR5", or empty.
    pub kind: &'static str,
    /// Part of the motherboard, not in a slot.
    pub soldered: bool,
    /// MT/s it is declared for.
    pub rated: Option<u32>,
    /// MT/s it works at now.
    pub speed: Option<u32>,
    pub maker: String,
    pub model: String,
}

/// What the speeds say of the profile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Faster than declared.
    ProbablyOn,
    /// As fast as declared: on, if these modules have one.
    AtMost,
    /// Slower than declared.
    MaybeOff,
    /// A speed is missing.
    Unknown,
}

/// The guess for the whole PC; `None` with soldered memory, that has no
/// profiles.
pub fn profile(slots: &[Slot]) -> Option<Profile> {
    let modules: Vec<&Module> = slots
        .iter()
        .filter_map(|slot| slot.module.as_ref())
        .collect();
    if modules.is_empty() || modules.iter().any(|module| module.soldered) {
        return None;
    }
    let speeds: Option<Vec<(u32, u32)>> = modules
        .iter()
        .map(|module| Some((module.speed?, module.rated?)))
        .collect();
    let Some(speeds) = speeds else {
        return Some(Profile::Unknown);
    };
    Some(if speeds.iter().any(|(now, rated)| now < rated) {
        Profile::MaybeOff
    } else if speeds.iter().any(|(now, rated)| now > rated) {
        Profile::ProbablyOn
    } else {
        Profile::AtMost
    })
}

/// One module alone with a slot free next to it: a second one would let the
/// processor read two at a time.
pub fn alone_with_a_free_slot(slots: &[Slot]) -> bool {
    let mut modules = slots.iter().filter_map(|slot| slot.module.as_ref());
    let one = modules.next().is_some_and(|module| !module.soldered);
    one && modules.next().is_none() && slots.iter().any(|slot| slot.module.is_none())
}

/// One structure of the table: its bytes and its texts.
struct Entry<'a> {
    kind: u8,
    handle: u16,
    data: &'a [u8],
    texts: Vec<&'a [u8]>,
}

impl Entry<'_> {
    fn byte(&self, at: usize) -> Option<u8> {
        self.data.get(at).copied()
    }

    fn word(&self, at: usize) -> Option<u16> {
        let bytes = self.data.get(at..at + 2)?;
        Some(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    fn long(&self, at: usize) -> Option<u32> {
        let bytes = self.data.get(at..at + 4)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// The text whose number is at this place; empty when the maker left it
    /// out or wrote a stand-in for it.
    fn text(&self, at: usize) -> String {
        let number = usize::from(self.byte(at).unwrap_or(0));
        let bytes = number
            .checked_sub(1)
            .and_then(|index| self.texts.get(index));
        let text = String::from_utf8_lossy(bytes.copied().unwrap_or_default());
        let text = text.trim();
        let filler = [
            "unknown",
            "undefined",
            "not specified",
            "to be filled by o.e.m.",
        ];
        if filler.contains(&text.to_lowercase().as_str()) {
            return String::new();
        }
        text.to_string()
    }

    /// A speed: the short field, or the long one when it is too fast for it.
    fn speed(&self, short: usize, long: usize) -> Option<u32> {
        match self.word(short)? {
            0 => None,
            0xFFFF => self.long(long).filter(|speed| *speed > 0),
            speed => Some(speed.into()),
        }
    }
}

/// Cuts the table into its structures; stops at the first that does not hold.
fn entries(table: &[u8]) -> Vec<Entry<'_>> {
    let mut all = Vec::new();
    let mut rest = table;
    while let [kind, length, low, high, ..] = *rest {
        let length = usize::from(length);
        if length < 4 || length > rest.len() {
            break;
        }
        let (data, after) = rest.split_at(length);
        // The texts, each ended by a zero; one more zero ends them all.
        let Some(end) = after.windows(2).position(|pair| pair == [0, 0]) else {
            break;
        };
        all.push(Entry {
            kind,
            handle: u16::from_le_bytes([low, high]),
            data,
            texts: after[..end].split(|byte| *byte == 0).collect(),
        });
        rest = &after[end + 2..];
    }
    all
}

/// The slots of the main memory, from the firmware's table. Empty when it
/// lists none.
pub fn slots(table: &[u8]) -> Vec<Slot> {
    const ARRAY: u8 = 16;
    const DEVICE: u8 = 17;
    /// The use of an array: the system's memory, not a cache or a flash.
    const SYSTEM: u8 = 3;
    let entries = entries(table);
    let main: Vec<u16> = entries
        .iter()
        .filter(|entry| entry.kind == ARRAY && entry.byte(5) == Some(SYSTEM))
        .map(|entry| entry.handle)
        .collect();
    entries
        .iter()
        .filter(|entry| entry.kind == DEVICE)
        .filter(|entry| entry.word(4).is_some_and(|array| main.contains(&array)))
        .map(|entry| Slot {
            name: entry.text(0x10),
            bank: entry.text(0x11),
            module: module(entry),
        })
        .collect()
}

fn module(entry: &Entry<'_>) -> Option<Module> {
    const KB: u64 = 1024;
    let bytes = match entry.word(0x0C)? {
        0 => return None,
        0xFFFF => None,
        // Too big for this field: in megabytes further on.
        0x7FFF => entry
            .long(0x1C)
            .map(|size| u64::from(size & 0x7FFF_FFFF) * KB * KB),
        size if size & 0x8000 != 0 => Some(u64::from(size & 0x7FFF) * KB),
        size => Some(u64::from(size) * KB * KB),
    };
    let (kind, low_power) = match entry.byte(0x12).unwrap_or(0) {
        0x18 => ("DDR3", false),
        0x1A => ("DDR4", false),
        0x1B => ("LPDDR", true),
        0x1C => ("LPDDR2", true),
        0x1D => ("LPDDR3", true),
        0x1E => ("LPDDR4", true),
        0x22 => ("DDR5", false),
        0x23 => ("LPDDR5", true),
        _ => ("", false),
    };
    // A chip, a row of chips or a die; LPDDR comes on a module only as CAMM.
    let form = entry.byte(0x0E).unwrap_or(0);
    let soldered = matches!(form, 0x05 | 0x0B | 0x10) || (low_power && form != 0x11);
    Some(Module {
        bytes,
        kind,
        soldered,
        rated: entry.speed(0x15, 0x54),
        speed: entry.speed(0x20, 0x58),
        maker: entry.text(0x17),
        model: entry.text(0x1A),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GB: u64 = 1024 * 1024 * 1024;

    fn structure(
        kind: u8,
        handle: u16,
        body: &[(usize, &[u8])],
        len: usize,
        texts: &str,
    ) -> Vec<u8> {
        let mut data = vec![0; len];
        (data[0], data[1]) = (kind, len as u8);
        data[2..4].copy_from_slice(&handle.to_le_bytes());
        for (at, bytes) in body {
            data[*at..at + bytes.len()].copy_from_slice(bytes);
        }
        data.extend(texts.replace('|', "\0").as_bytes());
        data.extend([0, 0]);
        data
    }

    fn array(handle: u16, purpose: u8) -> Vec<u8> {
        structure(16, handle, &[(5, &[purpose])], 23, "")
    }

    /// `size` in megabytes, 0 for an empty slot.
    fn device(array: u16, size: u16, form: u8, kind: u8, rated: u16, now: u16) -> Vec<u8> {
        let body: [(usize, &[u8]); 9] = [
            (0x04, &array.to_le_bytes()),
            (0x0C, &size.to_le_bytes()),
            (0x0E, &[form]),
            (0x10, &[1, 2]),
            (0x12, &[kind]),
            (0x15, &rated.to_le_bytes()),
            (0x17, &[3]),
            (0x1A, &[4]),
            (0x20, &now.to_le_bytes()),
        ];
        structure(17, 9, &body, 0x5C, "DIMM 0|P0 CHANNEL A|Micron|Unknown")
    }

    fn table(parts: &[Vec<u8>]) -> Vec<u8> {
        [parts.concat(), structure(127, 1, &[], 4, "")].concat()
    }

    #[test]
    fn reads_the_modules_and_the_empty_slots() {
        let slots = slots(&table(&[
            array(1, 3),
            device(1, 8192, 0x0D, 0x22, 4800, 4800),
            device(1, 0, 0x0D, 0x02, 0, 0),
        ]));
        assert_eq!(slots.len(), 2);
        assert_eq!(
            (&*slots[0].name, &*slots[0].bank),
            ("DIMM 0", "P0 CHANNEL A")
        );
        let module = slots[0].module.clone().unwrap();
        assert_eq!(module.bytes, Some(8 * GB));
        assert_eq!((module.kind, module.soldered), ("DDR5", false));
        assert_eq!((module.rated, module.speed), (Some(4800), Some(4800)));
        assert_eq!((&*module.maker, &*module.model), ("Micron", ""));
        assert!(slots[1].module.is_none());
        assert!(alone_with_a_free_slot(&slots));
    }

    #[test]
    fn big_modules_and_high_speeds_use_the_long_fields() {
        let mut big = device(1, 0x7FFF, 0x09, 0x22, 0xFFFF, 0xFFFF);
        big[0x1C..0x20].copy_from_slice(&(48u32 * 1024).to_le_bytes());
        big[0x54..0x58].copy_from_slice(&70_000u32.to_le_bytes());
        big[0x58..0x5C].copy_from_slice(&66_000u32.to_le_bytes());
        let module = slots(&table(&[array(1, 3), big]))[0]
            .module
            .clone()
            .unwrap();
        assert_eq!(module.bytes, Some(48 * GB));
        assert_eq!((module.rated, module.speed), (Some(70_000), Some(66_000)));
    }

    #[test]
    fn a_flash_is_not_memory_and_a_broken_table_stops() {
        let good = table(&[
            array(1, 3),
            array(2, 5),
            device(1, 8192, 0x09, 0x1A, 3200, 3200),
            device(2, 16, 0x09, 0x09, 0, 0),
        ]);
        assert_eq!(slots(&good).len(), 1);
        for cut in 0..good.len() {
            slots(&good[..cut]);
        }
        assert!(slots(&[17, 2, 0, 0, 0, 0]).is_empty());
    }

    #[test]
    fn soldered_memory_has_no_profile_and_no_free_slot() {
        let soldered = slots(&table(&[
            array(1, 3),
            device(1, 8192, 0x0B, 0x23, 6400, 5200),
            device(1, 0, 0x0D, 0x02, 0, 0),
        ]));
        assert!(soldered[0].module.as_ref().unwrap().soldered);
        assert_eq!(profile(&soldered), None);
        assert!(!alone_with_a_free_slot(&soldered));
        assert_eq!(profile(&[]), None);
    }

    #[test]
    fn the_speeds_say_what_can_be_said_of_the_profile() {
        let of = |rated: Option<u32>, speed: Option<u32>| {
            profile(&[Slot {
                module: Some(Module {
                    rated,
                    speed,
                    ..Module::default()
                }),
                ..Slot::default()
            }])
        };
        assert_eq!(of(Some(4800), Some(6000)), Some(Profile::ProbablyOn));
        assert_eq!(of(Some(3600), Some(2133)), Some(Profile::MaybeOff));
        assert_eq!(of(Some(4800), Some(4800)), Some(Profile::AtMost));
        assert_eq!(of(None, Some(4800)), Some(Profile::Unknown));
    }
}
