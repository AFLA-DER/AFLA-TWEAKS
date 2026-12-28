//! Which program uses the Internet: the bytes of each process, read by the
//! administrator's part, turned into the speed of each program.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Bytes since the reading began.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moved {
    pub down: u64,
    pub up: u64,
}

/// All the processes at one moment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    /// Milliseconds since the reading began; it starts again from zero when
    /// the reading does.
    pub at_ms: u64,
    /// By process number.
    pub moved: BTreeMap<u32, Moved>,
}

/// A program now, all its processes together.
#[derive(Clone, Debug, PartialEq)]
pub struct Usage {
    pub name: String,
    /// One of its processes, for its icon and its place.
    pub pid: u32,
    /// Bytes a second.
    pub down: f64,
    pub up: f64,
    /// Bytes since the page opened.
    pub total: Moved,
}

/// What each program does between two readings, the busiest first. `name`:
/// a process's program; none when it has closed.
pub fn usage(before: &Reading, now: &Reading, name: impl Fn(u32) -> Option<String>) -> Vec<Usage> {
    // The reading began again meanwhile.
    let started_again = now.at_ms < before.at_ms;
    let seconds = now.at_ms.saturating_sub(before.at_ms) as f64 / 1000.;
    let mut found: BTreeMap<String, Usage> = BTreeMap::new();
    for (pid, moved) in &now.moved {
        let Some(name) = name(*pid) else { continue };
        let old = before.moved.get(pid).copied().unwrap_or_default();
        let speed = |now: u64, old: u64| match seconds > 0. && !started_again {
            true => now.saturating_sub(old) as f64 / seconds,
            false => 0.,
        };
        let one = found.entry(name.to_lowercase()).or_insert_with(|| Usage {
            name,
            pid: *pid,
            down: 0.,
            up: 0.,
            total: Moved::default(),
        });
        one.down += speed(moved.down, old.down);
        one.up += speed(moved.up, old.up);
        one.total.down += moved.down;
        one.total.up += moved.up;
    }
    let mut found: Vec<Usage> = found.into_values().collect();
    found.sort_by(|a, b| {
        let speed = (b.down + b.up).total_cmp(&(a.down + a.up));
        speed.then((b.total.down + b.total.up).cmp(&(a.total.down + a.total.up)))
    });
    found
}

/// The process and the size in an event of Windows' "Kernel-Network"; `true`:
/// data that came in.
pub fn event(id: u16, data: &[u8]) -> Option<(u32, u64, bool)> {
    // TCP and UDP, on both kinds of addresses.
    let down = match id {
        10 | 26 | 42 | 58 => false,
        11 | 27 | 43 | 59 => true,
        _ => return None,
    };
    let number = |at: usize| Some(u32::from_le_bytes(data.get(at..at + 4)?.try_into().ok()?));
    Some((number(0)?, u64::from(number(4)?), down))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(at_ms: u64, moved: &[(u32, u64, u64)]) -> Reading {
        let moved = moved
            .iter()
            .map(|&(pid, down, up)| (pid, Moved { down, up }));
        Reading {
            at_ms,
            moved: moved.collect(),
        }
    }

    fn name(pid: u32) -> Option<String> {
        match pid {
            1 => Some("Browser".into()),
            2 => Some("browser".into()),
            3 => Some("Game".into()),
            _ => None,
        }
    }

    #[test]
    fn processes_of_a_program_are_one_row() {
        let before = reading(1000, &[(1, 1000, 0), (3, 500, 500)]);
        let now = reading(
            3000,
            &[(1, 5000, 200), (2, 2000, 0), (3, 500, 500), (9, 9, 9)],
        );
        let found = usage(&before, &now, name);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "Browser");
        assert_eq!((found[0].down, found[0].up), (3000., 100.));
        assert_eq!(
            found[0].total,
            Moved {
                down: 7000,
                up: 200
            }
        );
        assert_eq!((found[1].down, found[1].up), (0., 0.));
    }

    #[test]
    fn a_reading_that_began_again_has_no_speed() {
        let found = usage(
            &reading(9000, &[(1, 9000, 0)]),
            &reading(10, &[(1, 50, 0)]),
            name,
        );
        assert_eq!(found[0].down, 0.);
    }

    #[test]
    fn events_are_read() {
        let mut data = 77u32.to_le_bytes().to_vec();
        data.extend(1500u32.to_le_bytes());
        data.extend([0; 8]);
        assert_eq!(event(11, &data), Some((77, 1500, true)));
        assert_eq!(event(58, &data), Some((77, 1500, false)));
        assert_eq!(event(12, &data), None);
        assert_eq!(event(10, &data[..6]), None);
    }
}
