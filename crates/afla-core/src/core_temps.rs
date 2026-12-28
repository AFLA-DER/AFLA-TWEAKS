//! The temperature of each core of the processor: what the numbers read from
//! it mean. Windows doesn't give them to programs: they are read through
//! PawnIO (`afla_system::core_temps`).

use serde::{Deserialize, Serialize};

/// One reading, in degrees Celsius.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CoreTemps {
    /// One for each core, in order; `None` when that core gave no good reading.
    /// Empty when none of them can be read.
    pub cores: Vec<Option<f64>>,
    /// The whole processor's.
    pub package: Option<f64>,
    /// The version of a table whose places are not known: what is needed to add
    /// this processor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<u32>,
}

impl CoreTemps {
    /// How many cores gave a reading.
    pub fn read(&self) -> usize {
        self.cores.iter().flatten().count()
    }

    /// The processor's degrees: its own sensor, else the hottest core's.
    pub fn hottest(&self) -> Option<f64> {
        let cores = self.cores.iter().flatten().copied().max_by(f64::total_cmp);
        self.package.or(cores)
    }
}

/// A list where no core answered is no list.
pub fn unless_silent(cores: Vec<Option<f64>>) -> Vec<Option<f64>> {
    if cores.iter().any(Option::is_some) {
        cores
    } else {
        Vec::new()
    }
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

/// The registers that say which cores of each die were turned off by the maker,
/// one bit each: a six-core processor has eight places in its table, and those
/// two may be filled. Addresses from the ryzen_monitor project.
pub fn ryzen_off_registers(version: u32) -> &'static [u64] {
    match version >> 8 {
        0x3808 => &[0x3008_1D98, 0x3208_1D98],
        0x3809 => &[0x3008_1D98],
        0x2408 => &[0x3008_1A38, 0x3208_1A38],
        0x2409 => &[0x3008_1A38],
        _ => &[],
    }
}

/// The cores' temperatures from the table. A processor sold with some cores
/// off may keep their places filled: `off` says which ones (a bit each). When
/// it doesn't add up nobody can tell which is which, and nothing is better
/// than another core's number.
pub fn ryzen_cores(table: &[u8], version: u32, cores: usize, off: u32) -> Vec<Option<f64>> {
    let Some((first, places)) = ryzen_places(version) else {
        return Vec::new();
    };
    let read: Vec<Option<f64>> = (0..places)
        .map(|place| {
            let at = first + place * 4;
            let bytes = table.get(at..at + 4)?.try_into().ok()?;
            real(f64::from(f32::from_le_bytes(bytes)))
        })
        .collect();
    let on = |place: &usize| off & (1 << place) == 0;
    if off != 0 && (0..places).filter(on).count() == cores {
        return unless_silent((0..places).filter(on).map(|place| read[place]).collect());
    }
    if read.iter().flatten().count() == cores {
        read.into_iter().filter(Option::is_some).collect()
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
        let read = ryzen_cores(&table(0x45_0005, &[51.5; 8]), 0x45_0005, 8, 0);
        assert_eq!(read, [Some(51.5); 8]);
        // Two cores off, their places at zero: still six known ones.
        let read = ryzen_cores(&table(0x38_0905, &[40.; 6]), 0x38_0905, 6, 0);
        assert_eq!(read.len(), 6);
        // Two cores off, their places filled: nobody can tell which.
        assert!(ryzen_cores(&table(0x38_0905, &[40.; 8]), 0x38_0905, 6, 0).is_empty());
        // The processor says which: they are left out, the others keep their
        // order.
        let filled = table(0x38_0905, &[40., 41., 42., 43., 44., 45., 46., 47.]);
        let read = ryzen_cores(&filled, 0x38_0905, 6, 0b0010_0100);
        assert_eq!(read, [40., 41., 43., 44., 46., 47.].map(Some));
        // It says something that doesn't add up: not trusted.
        assert!(ryzen_cores(&filled, 0x38_0905, 6, 0b1).is_empty());
        // A version nobody measured, and a table cut short.
        assert!(ryzen_cores(&[0; 4096], 0x99_0001, 8, 0).is_empty());
        assert!(ryzen_cores(&[0; 16], 0x45_0005, 8, 0).is_empty());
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
    fn a_core_without_a_reading_keeps_its_place() {
        let cores = unless_silent(vec![Some(50.), None, Some(52.)]);
        assert_eq!(cores, [Some(50.), None, Some(52.)]);
        let temps = CoreTemps {
            cores,
            ..CoreTemps::default()
        };
        assert_eq!(temps.read(), 2);
        assert!(unless_silent(vec![None; 4]).is_empty());
        // The window and the resident talk in JSON; an old answer still reads.
        let json = serde_json::to_string(&temps).unwrap();
        assert_eq!(serde_json::from_str::<CoreTemps>(&json).unwrap(), temps);
        let old: CoreTemps = serde_json::from_str(r#"{"cores":[40.5],"package":null}"#).unwrap();
        assert_eq!(old.cores, [Some(40.5)]);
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
