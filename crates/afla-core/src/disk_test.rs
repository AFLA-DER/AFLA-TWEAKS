//! The Disk test page: what is measured, how much it writes and the results
//! that are kept. The test itself is in `afla_system::disk_test`.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

pub const MIB: u64 = 1024 * 1024;
/// Sizes of the test file, in MiB. All under the 4 GB a FAT32 stick takes.
pub const SIZES: [u32; 3] = [256, 1024, 2048];
pub const REPEATS: [u8; 3] = [1, 3, 5];
/// What stays free on the drive while the test file is there.
pub const SPARE: u64 = 1024 * MIB;
/// The most a measure writes on the drive: enough for a steady number also on
/// the quickest ones, far less than as much as fits in its time.
const MOST_WRITE: u64 = 2048 * MIB;
const MOST_RANDOM_WRITE: u64 = 512 * MIB;
/// Results kept in all, the newest first.
const KEPT: usize = 40;

/// What the user chose, kept for the next time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiskTestView {
    /// None: Windows' own drive.
    pub drive: Option<char>,
    pub size_mib: u32,
    pub repeats: u8,
}

impl Default for DiskTestView {
    fn default() -> Self {
        Self {
            drive: None,
            size_mib: 1024,
            repeats: 3,
        }
    }
}

impl DiskTestView {
    /// A file changed by hand can't ask for a huge test.
    pub fn sanitized(mut self) -> Self {
        let default = Self::default();
        if !SIZES.contains(&self.size_mib) {
            self.size_mib = default.size_mib;
        }
        if !REPEATS.contains(&self.repeats) {
            self.repeats = default.repeats;
        }
        self.drive = self
            .drive
            .filter(char::is_ascii_alphabetic)
            .map(|letter| letter.to_ascii_uppercase());
        self
    }

    pub fn bytes(&self) -> u64 {
        u64::from(self.size_mib) * MIB
    }

    /// The most the whole test writes: the file once, then what every
    /// repetition writes over it.
    pub fn written(&self) -> u64 {
        let each: u64 = Measure::ALL
            .into_iter()
            .filter(|measure| measure.writes())
            .map(Measure::most_bytes)
            .sum();
        self.bytes() + each * u64::from(self.repeats)
    }

    pub fn fits(&self, free: u64) -> bool {
        free >= self.bytes() + SPARE
    }

    /// The file's own writing and every measure of every repetition.
    pub fn steps(&self) -> usize {
        1 + usize::from(self.repeats) * Measure::ALL.len()
    }
}

/// One of the numbers of the test: the same four pairs CrystalDiskMark takes,
/// with the same blocks and requests, so that the numbers can be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Measure {
    /// Big blocks, some asked for at once.
    Read,
    Write,
    /// Big blocks, one after the other.
    PlainRead,
    PlainWrite,
    /// Small blocks, many asked for at once.
    RandomRead,
    RandomWrite,
    /// Small blocks, one after the other: as programs mostly do.
    SingleRead,
    SingleWrite,
}

impl Measure {
    /// In the order they are shown and kept.
    pub const ALL: [Measure; 8] = [
        Measure::Read,
        Measure::Write,
        Measure::PlainRead,
        Measure::PlainWrite,
        Measure::RandomRead,
        Measure::RandomWrite,
        Measure::SingleRead,
        Measure::SingleWrite,
    ];

    /// In the order they are taken: after many writes an SSD tidies up and also
    /// reads slowly, so all the reads come first.
    pub fn in_turn() -> impl Iterator<Item = (usize, Measure)> {
        let of = |writes| {
            let all = Self::ALL.into_iter().enumerate();
            all.filter(move |(_, measure)| measure.writes() == writes)
        };
        of(false).chain(of(true))
    }

    pub fn writes(self) -> bool {
        matches!(
            self,
            Measure::Write | Measure::PlainWrite | Measure::RandomWrite | Measure::SingleWrite
        )
    }

    pub fn random(self) -> bool {
        matches!(
            self,
            Measure::RandomRead | Measure::RandomWrite | Measure::SingleRead | Measure::SingleWrite
        )
    }

    /// Bytes of a block.
    pub fn block(self) -> u32 {
        if self.random() { 4096 } else { MIB as u32 }
    }

    /// Blocks asked for at once.
    pub fn depth(self) -> usize {
        match self {
            Measure::Read | Measure::Write => 8,
            Measure::RandomRead | Measure::RandomWrite => 32,
            _ => 1,
        }
    }

    /// Reading does not wear a drive: only the time stops it.
    pub fn most_bytes(self) -> u64 {
        match (self.writes(), self.random()) {
            (false, _) => u64::MAX,
            (true, false) => MOST_WRITE,
            (true, true) => MOST_RANDOM_WRITE,
        }
    }
}

/// MB/s (millions of bytes) of every `Measure`, in the order of `ALL`.
pub type Speeds = [f32; 8];

/// The blocks a second of a speed, for the random measures.
pub fn blocks_per_second(speed: f32, measure: Measure) -> f32 {
    speed * 1_000_000. / measure.block() as f32
}

/// The best round of a measure, as the other programs count: what else the PC
/// was doing only makes a round slower.
pub fn best(rounds: impl IntoIterator<Item = f32>) -> f32 {
    rounds.into_iter().fold(0., f32::max)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// Seconds since 1970.
    pub when: u64,
    pub drive: char,
    /// The drive's size: another stick with the same letter is another drive.
    pub total: u64,
    pub size_mib: u32,
    pub repeats: u8,
    pub speeds: Speeds,
}

impl Report {
    /// Same drive and same file size: the numbers can be put side by side.
    pub fn comparable(&self, other: &Report) -> bool {
        self.drive == other.drive && self.total == other.total && self.size_mib == other.size_mib
    }

    /// The change of a measure from `before`, in percent.
    pub fn change(&self, before: &Report, at: usize) -> Option<f32> {
        let from = before.speeds[at];
        (from > 0.).then(|| (self.speeds[at] - from) / from * 100.)
    }
}

/// What the file of the results holds.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    /// The test file of a test that is running, or that a power cut left.
    pub pending: Option<PathBuf>,
    /// The newest first.
    #[serde(deserialize_with = "readable")]
    pub reports: Vec<Report>,
}

/// Leaves out the results of a test made otherwise, with other measures.
fn readable<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<Report>, D::Error> {
    let reports = Vec::<serde_json::Value>::deserialize(from)?;
    let read = reports.into_iter().map(serde_json::from_value);
    Ok(read.filter_map(Result::ok).collect())
}

impl Saved {
    pub fn add(&mut self, report: Report) {
        self.reports.insert(0, report);
        self.reports.truncate(KEPT);
    }

    /// The results of a drive, the newest first.
    pub fn of(&self, drive: char, total: u64) -> impl Iterator<Item = &Report> {
        self.reports
            .iter()
            .filter(move |report| report.drive == drive && report.total == total)
    }

    /// The result before `report` it can be compared with.
    pub fn before(&self, report: &Report) -> Option<&Report> {
        let at = self.reports.iter().position(|other| other == report)?;
        self.reports[at + 1..]
            .iter()
            .find(|other| other.comparable(report))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(when: u64, drive: char, size_mib: u32, read: f32) -> Report {
        Report {
            when,
            drive,
            total: 500,
            size_mib,
            repeats: 1,
            speeds: [read, 0., 0., 0., 0., 0., 0., 0.],
        }
    }

    #[test]
    fn the_most_written_is_known_before_the_test() {
        let view = DiskTestView::default();
        // The file once, then twice 2 GB and twice 512 MB in each round.
        assert_eq!(view.written(), (1 + 3 * 5) * 1024 * MIB);
        assert_eq!(view.steps(), 25);
        let small = DiskTestView {
            size_mib: 256,
            repeats: 1,
            ..view
        };
        assert_eq!(small.written(), (256 + 5 * 1024) * MIB);
    }

    #[test]
    fn the_file_needs_its_size_and_some_room_to_spare() {
        let view = DiskTestView::default();
        assert!(view.fits(2048 * MIB));
        assert!(!view.fits(2048 * MIB - 1));
    }

    #[test]
    fn odd_choices_go_back_to_the_usual_ones() {
        let view = DiskTestView {
            drive: Some('d'),
            size_mib: 999_999,
            repeats: 200,
        }
        .sanitized();
        assert_eq!((view.size_mib, view.repeats), (1024, 3));
        assert_eq!(view.drive, Some('D'));
        let odd = DiskTestView {
            drive: Some('\\'),
            ..view
        };
        assert_eq!(odd.sanitized().drive, None);
    }

    #[test]
    fn the_best_round_counts() {
        assert_eq!(best([900., 10., 500.]), 900.);
        assert_eq!(best([]), 0.);
    }

    #[test]
    fn all_the_reads_come_before_the_writes() {
        let turn: Vec<usize> = Measure::in_turn().map(|(at, _)| at).collect();
        assert_eq!(turn, [0, 2, 4, 6, 1, 3, 5, 7]);
    }

    #[test]
    fn results_of_an_older_test_are_left_out() {
        let mut saved = Saved::default();
        saved.add(report(1, 'C', 1024, 100.));
        let mut json = serde_json::to_value(&saved).unwrap();
        let mut old = json["reports"][0].clone();
        old["speeds"] = serde_json::json!([1., 2., 3., 4., 5., 6.]);
        json["reports"].as_array_mut().unwrap().push(old);
        assert_eq!(serde_json::from_value::<Saved>(json).unwrap(), saved);
    }

    #[test]
    fn a_result_is_compared_with_the_last_like_it() {
        let mut saved = Saved::default();
        saved.add(report(1, 'C', 1024, 100.));
        saved.add(report(2, 'D', 1024, 7.));
        saved.add(report(3, 'C', 256, 9.));
        saved.add(report(4, 'C', 1024, 150.));
        let last = saved.of('C', 500).next().unwrap();
        let before = saved.before(last).unwrap();
        assert_eq!(before.when, 1);
        assert_eq!(last.change(before, 0), Some(50.));
        // Nothing was measured before: no change to show.
        assert_eq!(last.change(before, 1), None);
        assert!(saved.before(before).is_none());
        for when in 10..100 {
            saved.add(report(when, 'C', 1024, 1.));
        }
        assert_eq!(saved.reports.len(), KEPT);
        assert_eq!(saved.reports[0].when, 99);
    }

    #[test]
    fn small_blocks_a_second() {
        assert_eq!(
            blocks_per_second(40.96, Measure::SingleRead).round(),
            10_000.
        );
    }
}
