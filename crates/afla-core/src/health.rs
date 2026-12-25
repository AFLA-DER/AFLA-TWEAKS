//! A one-word verdict on the PC for the home page: all good, or the one thing
//! worth a look. Only lasting conditions count, like little free disk space or
//! memory nearly used up: a busy processor is normal while gaming, so it is
//! shown but never flagged.

use crate::SystemSnapshot;

/// Free share of the Windows drive below which it counts as low on space, when
/// it is not an SSD: those have their own limit in `advice`.
pub const DISK_FREE_PERCENT: f32 = 20.0;
/// Share of memory in use from which it counts as almost full.
pub const MEMORY_FULL_PERCENT: f32 = 90.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Health {
    Good,
    LowDiskSpace,
    MemoryAlmostFull,
}

impl Health {
    /// The most useful thing to say about this reading. The disk comes first:
    /// it lasts until the user acts, while memory frees up when apps close.
    pub fn of(snapshot: &SystemSnapshot) -> Health {
        let low_disk = snapshot.system_disk().is_some_and(|disk| {
            let free = 100.0 - disk.used_percent();
            crate::advice::low_ssd(disk) || (disk.total_bytes > 0 && free < DISK_FREE_PERCENT)
        });
        let memory = snapshot.memory;
        let memory_full = memory.total_bytes > 0 && memory.used_percent() >= MEMORY_FULL_PERCENT;
        if low_disk {
            Health::LowDiskSpace
        } else if memory_full {
            Health::MemoryAlmostFull
        } else {
            Health::Good
        }
    }

    pub fn is_good(self) -> bool {
        self == Health::Good
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DiskReading, MemoryReading};

    /// A disk and a memory of 100 bytes each, with that much in use.
    fn snapshot(disk_used: u64, memory_used: u64) -> SystemSnapshot {
        SystemSnapshot {
            memory: MemoryReading {
                used_bytes: memory_used,
                total_bytes: 100,
            },
            disks: vec![DiskReading {
                mount: "C:\\".into(),
                total_bytes: 100,
                available_bytes: 100 - disk_used,
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_normal_pc_is_good() {
        assert_eq!(Health::of(&snapshot(60, 50)), Health::Good);
        // Exactly 20% free is still enough.
        assert_eq!(Health::of(&snapshot(80, 89)), Health::Good);
    }

    #[test]
    fn little_free_space_or_full_memory_is_flagged() {
        assert_eq!(Health::of(&snapshot(81, 50)), Health::LowDiskSpace);
        assert_eq!(Health::of(&snapshot(50, 95)), Health::MemoryAlmostFull);
    }

    #[test]
    fn an_ssd_needs_more_free_space() {
        let mut ssd = snapshot(76, 50);
        assert_eq!(Health::of(&ssd), Health::Good);
        ssd.disks[0].is_ssd = Some(true);
        assert_eq!(Health::of(&ssd), Health::LowDiskSpace);
        ssd.disks[0].available_bytes = 25;
        assert_eq!(Health::of(&ssd), Health::Good);
    }

    #[test]
    fn the_disk_comes_before_memory() {
        assert_eq!(Health::of(&snapshot(95, 95)), Health::LowDiskSpace);
    }

    #[test]
    fn missing_readings_are_not_a_problem() {
        assert_eq!(Health::of(&SystemSnapshot::default()), Health::Good);
    }
}
