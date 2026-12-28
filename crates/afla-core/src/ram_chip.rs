//! What the small chip of a memory module (SPD) says of its speeds: the one it
//! starts at and those of its XMP and EXPO profiles. Reading it is in
//! `afla_system::ram_chip`. The chip never says which profile the BIOS uses:
//! `memory::profile` works that out from the speed in use.

use serde::{Deserialize, Serialize};

/// Where the profiles of a DDR5 chip start, and its size.
pub const DDR5_PROFILES: usize = 0x280;
pub const DDR5_SIZE: usize = 0x400;
/// The same for DDR4.
pub const DDR4_PROFILES: usize = 0x180;
pub const DDR4_SIZE: usize = 0x200;

/// One module, in MT/s.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chip {
    /// Without any profile.
    pub base: u32,
    /// Slowest first, each once. `None`: the motherboard didn't let the app
    /// read them.
    pub profiles: Option<Vec<u32>>,
}

/// What the chips said, kept with the modules they were read from.
#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub modules: Vec<String>,
    pub chips: Vec<Chip>,
}

/// Whether two speeds are the same one: every source rounds in its own way.
pub fn alike(one: u32, other: u32) -> bool {
    one.abs_diff(other) * 200 <= one.max(other) * 3
}

/// The speed of a DDR5 module from the picoseconds of its clock; `None` when
/// no module can have it.
fn ddr5_speed(spd: &[u8], at: usize) -> Option<u32> {
    let clock = u32::from(u16::from_le_bytes([*spd.get(at)?, *spd.get(at + 1)?]));
    // All of them are multiples of 100.
    (180..=700)
        .contains(&clock)
        .then(|| (2_000_000 / clock + 50) / 100 * 100)
}

/// DDR4 counts in 125 ps steps, with a correction in ps.
fn ddr4_speed(spd: &[u8], steps: usize, fine: usize) -> Option<u32> {
    let clock = i32::from(*spd.get(steps)?) * 125 + i32::from(*spd.get(fine)? as i8);
    if !(350..=1300).contains(&clock) {
        return None;
    }
    let speed = 2_000_000 / clock as u32;
    let hundred = speed / 100 * 100;
    // They end in 00, 33 or 66.
    [hundred, hundred + 33, hundred + 66, hundred + 100]
        .into_iter()
        .min_by_key(|known| known.abs_diff(speed))
}

fn sorted(mut speeds: Vec<u32>) -> Vec<u32> {
    speeds.sort_unstable();
    speeds.dedup();
    speeds
}

/// Its base speed, from the first page alone.
pub fn ddr5_base(spd: &[u8]) -> Result<u32, String> {
    ddr5_speed(spd, 20).ok_or_else(|| "the module's speed makes no sense".into())
}

/// A whole DDR5 chip; what was not read may be zero before `DDR5_PROFILES`,
/// the base speed aside.
pub fn ddr5(spd: &[u8; DDR5_SIZE]) -> Result<Chip, String> {
    const EXPO: usize = 0x340;
    let xmp = spd[DDR5_PROFILES..].starts_with(&[0x0C, 0x4A]);
    let expo = spd[EXPO..].starts_with(b"EXPO");
    let mut places = Vec::new();
    if xmp {
        let on = spd[DDR5_PROFILES + 3];
        // The third one is where EXPO goes.
        let last = if expo { 2 } else { 3 };
        places.extend(
            (0..last)
                .filter(|index| on >> index & 1 == 1)
                .map(|index| 0x2C0 + index * 0x40 + 5),
        );
    }
    if expo {
        // Which ones are on is written in a byte the sources don't agree on:
        // the speed tells.
        places.extend([0x34E, 0x376]);
    }
    let speeds: Vec<u32> = places
        .into_iter()
        .filter_map(|at| ddr5_speed(spd, at))
        .collect();
    // It says it has profiles: without one that makes sense, it isn't "none".
    if (xmp || expo) && speeds.is_empty() {
        return Err("the module's profiles make no sense".into());
    }
    Ok(Chip {
        base: ddr5_base(spd)?,
        profiles: Some(sorted(speeds)),
    })
}

/// A whole DDR4 chip, under the same rule.
pub fn ddr4(spd: &[u8; DDR4_SIZE]) -> Result<Chip, String> {
    let xmp = spd[DDR4_PROFILES..].starts_with(&[0x0C, 0x4A]);
    let mut speeds = Vec::new();
    if xmp {
        let on = spd[DDR4_PROFILES + 2];
        for (index, start) in [0x189, 0x1B8].into_iter().enumerate() {
            if on >> index & 1 == 1 {
                speeds.extend(ddr4_speed(spd, start + 3, start + 0x26));
            }
        }
        if speeds.is_empty() {
            return Err("the module's profiles make no sense".into());
        }
    }
    Ok(Chip {
        base: ddr4_speed(spd, 18, 125).ok_or("the module's speed makes no sense")?,
        profiles: Some(sorted(speeds)),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ddr5_with(clocks: &[(usize, u16)], bytes: &[(usize, &[u8])]) -> [u8; DDR5_SIZE] {
        let mut spd = [0; DDR5_SIZE];
        spd[20..22].copy_from_slice(&416u16.to_le_bytes());
        for (at, clock) in clocks {
            spd[*at..at + 2].copy_from_slice(&clock.to_le_bytes());
        }
        for (at, text) in bytes {
            spd[*at..at + text.len()].copy_from_slice(text);
        }
        spd
    }

    #[test]
    fn a_ddr5_module_without_profiles_has_none() {
        let chip = ddr5(&ddr5_with(&[], &[])).unwrap();
        assert_eq!((chip.base, chip.profiles), (4800, Some(vec![])));
    }

    #[test]
    fn reads_xmp_and_expo_of_ddr5() {
        // Two XMP profiles on; the third is off, whatever is written there.
        let xmp: &[(usize, &[u8])] = &[(0x280, &[0x0C, 0x4A, 0x30, 0b011])];
        let spd = ddr5_with(&[(0x2C5, 312), (0x305, 333), (0x345, 250)], xmp);
        assert_eq!(ddr5(&spd).unwrap().profiles, Some(vec![6000, 6400]));
        let expo: &[(usize, &[u8])] = &[(0x340, b"EXPO")];
        let spd = ddr5_with(&[(0x34E, 333), (0x376, 0)], expo);
        assert_eq!(ddr5(&spd).unwrap().profiles, Some(vec![6000]));
        // Both, the same speed: said once. EXPO is not a third XMP profile.
        let both: &[(usize, &[u8])] = &[(0x280, &[0x0C, 0x4A, 0x30, 0b111]), (0x340, b"EXPO")];
        let spd = ddr5_with(&[(0x2C5, 333), (0x305, 357), (0x34E, 333)], both);
        assert_eq!(ddr5(&spd).unwrap().profiles, Some(vec![5600, 6000]));
    }

    #[test]
    fn profiles_that_make_no_sense_are_not_none() {
        let xmp: &[(usize, &[u8])] = &[(0x280, &[0x0C, 0x4A, 0x30, 1])];
        assert!(ddr5(&ddr5_with(&[(0x2C5, 9)], xmp)).is_err());
        assert!(ddr5(&ddr5_with(&[], &[(0x340, b"EXPO")])).is_err());
        assert!(ddr5(&[0; DDR5_SIZE]).is_err());
        assert!(ddr5(&[0xFF; DDR5_SIZE]).is_err());
        assert!(ddr4(&[0; DDR4_SIZE]).is_err());
        assert!(ddr4(&[0xFF; DDR4_SIZE]).is_err());
    }

    #[test]
    fn reads_xmp_of_ddr4() {
        let mut spd = [0; DDR4_SIZE];
        // 2666: 6 steps, no correction.
        spd[18] = 6;
        assert_eq!(
            ddr4(&spd).unwrap(),
            Chip {
                base: 2666,
                profiles: Some(vec![])
            }
        );
        spd[0x180..0x184].copy_from_slice(&[0x0C, 0x4A, 0b11, 0x20]);
        assert!(ddr4(&spd).is_err());
        // 3600: 5 steps less 69 ps; 3200: 5 steps.
        (spd[0x18C], spd[0x1AF]) = (5, -69i8 as u8);
        spd[0x1BB] = 5;
        assert_eq!(ddr4(&spd).unwrap().profiles, Some(vec![3200, 3600]));
        spd[0x182] = 1;
        assert_eq!(ddr4(&spd).unwrap().profiles, Some(vec![3600]));
    }

    #[test]
    fn the_usual_speeds_come_out_as_they_are_sold() {
        for (clock, speed) in [
            (416, 4800),
            (384, 5200),
            (357, 5600),
            (333, 6000),
            (312, 6400),
            (277, 7200),
            (250, 8000),
        ] {
            let spd = ddr5_with(&[(20, clock)], &[]);
            assert_eq!(ddr5_base(&spd), Ok(speed));
        }
        for (steps, fine, speed) in [
            (8, -63i8, 2133),
            (7, -42, 2400),
            (6, 0, 2666),
            (6, -68, 2933),
            (5, 42, 3000),
            (5, 0, 3200),
            (5, -89, 3733),
            (4, 0, 4000),
        ] {
            let spd = [steps, fine as u8];
            assert_eq!(ddr4_speed(&spd, 0, 1), Some(speed), "{speed}");
        }
        assert!(alike(6000, 6006) && alike(2667, 2666) && alike(4800, 4808));
        assert!(!alike(6000, 6200) && !alike(3600, 3666) && !alike(4800, 5200));
    }
}
