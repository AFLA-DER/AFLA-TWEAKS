//! The temperature of each core of the processor: what the numbers read from
//! it mean. Windows doesn't give them to programs: they are read through
//! PawnIO (`afla_system::core_temps`).

use serde::{Deserialize, Serialize};

/// One reading, in degrees Celsius.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CoreTemps {
    /// One for each core; empty when this processor's places are not known.
    pub cores: Vec<f64>,
    /// The whole processor's.
    pub package: Option<f64>,
}

/// Leaves out what can't be a working processor's temperature.
fn real(degrees: f64) -> Option<f64> {
    (5. ..=125.).contains(&degrees).then_some(degrees)
}

/// Where a Ryzen keeps its cores' temperatures in the table of its power
/// manager, by the table's version: the first byte, and how many places it
/// has. From the RyzenAdj and ryzen_monitor projects; 0x450005 measured by us
/// on a Ryzen 7 6800HS, one core at work at a time.
pub fn ryzen_places(version: u32) -> Option<(usize, usize)> {
    Some(match version {
        0x37_0000..=0x37_0004 => (0x340, 8),
        0x37_0005 => (0x35C, 8),
        0x38_0804 => (201 * 4, 16),
        0x38_0805 => (204 * 4, 16),
        0x38_0904 => (185 * 4, 8),
        0x38_0905 => (188 * 4, 8),
        0x3F_0000 => (0x258, 4),
        0x40_0004 | 0x40_0005 => (0x360, 8),
        0x45_0005 => (0x3AC, 8),
        0x5D_0008 | 0x5D_0009 | 0x5D_000B => (0xA38, 12),
        0x64_020C => (0xC10, 16),
        0x24_0803 => (179 * 4, 16),
        0x24_0903 => (163 * 4, 8),
        _ => return None,
    })
}

/// The cores' temperatures from the table. A processor sold with some cores
/// off may keep their places filled: then nobody can tell which is which, and
/// nothing is better than another core's number.
pub fn ryzen_cores(table: &[u8], version: u32, cores: usize) -> Vec<f64> {
    let Some((first, places)) = ryzen_places(version) else {
        return Vec::new();
    };
    let read: Vec<f64> = (0..places)
        .filter_map(|place| {
            let at = first + place * 4;
            let bytes = table.get(at..at + 4)?.try_into().ok()?;
            real(f64::from(f32::from_le_bytes(bytes)))
        })
        .collect();
    if read.len() == cores {
        read
    } else {
        Vec::new()
    }
}

/// A Ryzen's temperature from its register, as Linux's k10temp reads it. The
/// first models add some degrees to run their fans sooner.
pub fn ryzen_package(register: u64, model: &str) -> Option<f64> {
    let eighths = (register >> 21) & 0x7FF;
    let mut degrees = eighths as f64 / 8.;
    if register & (1 << 19) != 0 || register & 0x3_0000 == 0x3_0000 {
        degrees -= 49.;
    }
    const ADDED: [(&str, f64); 6] = [
        ("Ryzen 5 1600X", 20.),
        ("Ryzen 7 1700X", 20.),
        ("Ryzen 7 1800X", 20.),
        ("Ryzen 7 2700X", 10.),
        ("Threadripper 19", 27.),
        ("Threadripper 29", 27.),
    ];
    let added = ADDED.iter().find(|(name, _)| model.contains(name));
    real(degrees - added.map_or(0., |(_, added)| *added))
}

/// An Intel core's or package's temperature: how far it is from its limit
/// (`status`), and the limit (`target`).
pub fn intel(status: u64, target: u64) -> Option<f64> {
    let limit = (target >> 16) & 0xFF;
    let below = (status >> 16) & 0x7F;
    real(limit as f64 - below as f64)
}

/// Whether an Intel core says its reading is good.
pub fn intel_valid(status: u64) -> bool {
    status & (1 << 31) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(version: u32, degrees: &[f32]) -> Vec<u8> {
        let (first, _) = ryzen_places(version).unwrap();
        let mut table = vec![0; 4096];
        for (at, value) in degrees.iter().enumerate() {
            table[first + at * 4..][..4].copy_from_slice(&value.to_le_bytes());
        }
        table
    }

    #[test]
    fn a_ryzens_cores_are_read_from_their_places() {
        let read = ryzen_cores(&table(0x45_0005, &[51.5; 8]), 0x45_0005, 8);
        assert_eq!(read, [51.5; 8]);
        // Two cores off, their places at zero: still six known ones.
        let read = ryzen_cores(&table(0x38_0905, &[40.; 6]), 0x38_0905, 6);
        assert_eq!(read.len(), 6);
        // Two cores off, their places filled: nobody can tell which.
        assert!(ryzen_cores(&table(0x38_0905, &[40.; 8]), 0x38_0905, 6).is_empty());
        // A version nobody measured, and a table cut short.
        assert!(ryzen_cores(&[0; 4096], 0x99_0001, 8).is_empty());
        assert!(ryzen_cores(&[0; 16], 0x45_0005, 8).is_empty());
    }

    #[test]
    fn every_known_table_fits_what_is_read() {
        for version in 0..0x70_0000 {
            if let Some((first, places)) = ryzen_places(version) {
                assert!(first + places * 4 <= 4096, "{version:X}");
            }
        }
    }

    #[test]
    fn registers_become_degrees() {
        // 60 °C, plain and with the range that starts at -49.
        assert_eq!(ryzen_package(480 << 21, "AMD Ryzen 7 5800X"), Some(60.));
        let shifted = (109 * 8) << 21 | 1 << 19;
        assert_eq!(ryzen_package(shifted, "AMD Ryzen 9 7950X"), Some(60.));
        assert_eq!(ryzen_package(480 << 21, "AMD Ryzen 7 1800X"), Some(40.));
        assert_eq!(ryzen_package(0, "AMD Ryzen 7 5800X"), None);
        // 100 °C of limit, 38 below it.
        let status = 1 << 31 | 38 << 16;
        assert_eq!(intel(status, 100 << 16), Some(62.));
        assert!(intel_valid(status) && !intel_valid(38 << 16));
        assert_eq!(intel(0, 0), None);
    }
}
