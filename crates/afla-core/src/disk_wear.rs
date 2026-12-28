//! How worn each drive is, as its own electronics say it.

use serde::{Deserialize, Serialize};

/// A drive of the PC; `None`: it does not say, or only to the administrator.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiskWear {
    /// Windows' number: \\.\PhysicalDrive0.
    pub number: u32,
    pub name: String,
    pub ssd: Option<bool>,
    pub healthy: Option<bool>,
    /// Out of a hundred, the writes it was made for that are gone. It can go
    /// past a hundred and still work.
    pub used: Option<u8>,
    pub hours: Option<u64>,
    pub degrees: Option<f64>,
    /// Bytes since it was new.
    pub written: Option<u64>,
    pub read: Option<u64>,
    pub starts: Option<u64>,
    /// Turned off without a warning, as when the power goes.
    pub cut_off: Option<u64>,
    /// Data it could not give back.
    pub errors: Option<u64>,
    /// Out of a hundred, the spare cells left.
    pub spare: Option<u8>,
}

/// What deserves the user's eye, the worst first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// The drive itself says it is failing.
    Failing,
    /// Its writes are almost over, or it lost some data.
    Worn,
    Good,
    /// It said nothing.
    Unknown,
}

/// From here on the user should think of a new one.
pub const WORN: u8 = 80;

impl DiskWear {
    pub fn verdict(&self) -> Verdict {
        if self.healthy == Some(false) {
            Verdict::Failing
        } else if self.used.is_some_and(|used| used >= WORN)
            || self.errors.is_some_and(|errors| errors > 0)
        {
            Verdict::Worn
        } else if self.used.is_some() || self.healthy.is_some() {
            Verdict::Good
        } else {
            Verdict::Unknown
        }
    }

    /// Takes from `other`, the same drive read in another way, what is
    /// missing here.
    pub fn fill(&mut self, other: &DiskWear) {
        self.used = self.used.or(other.used);
        self.hours = self.hours.or(other.hours);
        self.degrees = self.degrees.or(other.degrees);
        self.starts = self.starts.or(other.starts);
        self.errors = self.errors.or(other.errors);
    }

    /// Reads an NVMe drive's health page (page 2, 512 bytes).
    pub fn read_nvme(&mut self, page: &[u8]) -> bool {
        // Bytes of a "data unit": a thousand sectors.
        const UNIT: u64 = 512_000;
        const ZERO_CELSIUS: f64 = 273.;
        let long = |at: usize| -> Option<u64> {
            let bytes = page.get(at..at + 16)?.try_into().ok()?;
            u64::try_from(u128::from_le_bytes(bytes)).ok()
        };
        // A page of zeros is a drive that did not answer.
        if page.len() < 512 || page.iter().all(|byte| *byte == 0) {
            return false;
        }
        let kelvin = u16::from_le_bytes([page[1], page[2]]);
        self.degrees = (kelvin > 0).then(|| f64::from(kelvin) - ZERO_CELSIUS);
        self.spare = Some(page[3]);
        self.used = Some(page[5]);
        self.read = long(32).map(|units| units.saturating_mul(UNIT));
        self.written = long(48).map(|units| units.saturating_mul(UNIT));
        self.starts = long(112);
        self.hours = long(128);
        self.cut_off = long(144);
        self.errors = long(160);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_nvme_page_is_read() {
        let mut page = [0u8; 512];
        let mut disk = DiskWear::default();
        assert!(!disk.read_nvme(&page));
        assert!(!disk.read_nvme(&[1; 100]));
        page[1..3].copy_from_slice(&313u16.to_le_bytes());
        page[3] = 100;
        page[5] = 7;
        page[48..64].copy_from_slice(&2_000_000u128.to_le_bytes());
        page[128..144].copy_from_slice(&4_321u128.to_le_bytes());
        assert!(disk.read_nvme(&page));
        assert_eq!(disk.degrees, Some(40.));
        assert_eq!((disk.used, disk.spare), (Some(7), Some(100)));
        assert_eq!(disk.written, Some(1_024_000_000_000));
        assert_eq!(disk.hours, Some(4_321));
        assert_eq!(disk.verdict(), Verdict::Good);
    }

    #[test]
    fn the_verdict_says_the_worst() {
        let of = |healthy, used, errors| {
            let disk = DiskWear {
                healthy,
                used,
                errors,
                ..DiskWear::default()
            };
            disk.verdict()
        };
        assert_eq!(of(None, None, None), Verdict::Unknown);
        assert_eq!(of(Some(true), None, None), Verdict::Good);
        assert_eq!(of(Some(true), Some(WORN), None), Verdict::Worn);
        assert_eq!(of(Some(true), Some(1), Some(2)), Verdict::Worn);
        assert_eq!(of(Some(false), Some(1), None), Verdict::Failing);
    }
}
