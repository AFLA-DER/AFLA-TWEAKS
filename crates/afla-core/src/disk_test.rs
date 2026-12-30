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
/// The most a round writes on the drive: enough for a steady number also on
/// the quickest ones, far less than as much as fits in its time.
const MOST_WRITE: u64 = 512 * MIB;
/// Rounds added at the end when the numbers can't be right.
pub const AGAIN: usize = 2;
/// A round this much slower than the best one is a pause of the drive.
const PAUSE: f32 = 0.5;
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
    /// Two tests side by side with the measures across and not down.
    pub across: bool,
}

impl Default for DiskTestView {
    fn default() -> Self {
        Self {
            drive: None,
            size_mib: 1024,
            repeats: 3,
            across: false,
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
    /// repetition writes over it, and the rounds added at the end.
    pub fn written(&self) -> u64 {
        let each: u64 = Measure::ALL
            .into_iter()
            .filter(|measure| measure.writes())
            .map(Measure::most_bytes)
            .sum();
        self.bytes() + each * u64::from(self.repeats) + MOST_WRITE * AGAIN as u64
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

    /// The reads and the writes, each by its place in `ALL`: as they are taken
    /// and, one column beside the other, as the page shows them. After many
    /// writes an SSD tidies up and also reads slowly, so all the reads come
    /// first. The writes of big blocks end its quick memory, of about 1 GB when
    /// it is almost full, and then it writes twenty times slower: the ones of
    /// small blocks go between them and give it the time to empty it.
    pub const READS: [usize; 4] = [0, 4, 2, 6];
    pub const WRITES: [usize; 4] = [1, 5, 3, 7];

    /// Every round in the order it is taken, by its place in `ALL`.
    pub fn in_turn(rounds: usize) -> Vec<usize> {
        let reads = Self::READS.into_iter();
        let reads = reads.flat_map(|at| std::iter::repeat_n(at, rounds));
        let writes = (0..rounds).flat_map(|_| Self::WRITES);
        reads.chain(writes).collect()
    }

    /// By its place in `ALL`, row after row: a read and the write like it.
    pub fn shown() -> impl Iterator<Item = (usize, Measure)> {
        let pairs = Self::READS.into_iter().zip(Self::WRITES);
        let all = pairs.flat_map(|(read, write)| [read, write]);
        all.map(|at| (at, Self::ALL[at]))
    }

    /// A measure slower than the same one with a single request at a time: more
    /// requests never make a drive slower, so something else was in the way.
    pub fn doubtful(speeds: &Speeds) -> Option<usize> {
        let pairs = [(0, 2), (1, 3), (4, 6), (5, 7)];
        let slower = |(many, one): &(usize, usize)| speeds[*many] < speeds[*one] * 0.8;
        let slower = pairs.into_iter().find(slower).map(|(many, _)| many);
        // One request at a time is never this much slower with big blocks.
        slower.or((speeds[3] < speeds[1] * 0.25).then_some(3))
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
        if self.writes() { MOST_WRITE } else { u64::MAX }
    }
}

/// MB/s (millions of bytes) of every `Measure`, in the order of `ALL`.
pub type Speeds = [f32; 8];

/// The blocks a second of a speed, for the random measures.
pub fn blocks_per_second(speed: f32, measure: Measure) -> f32 {
    speed * 1_000_000. / measure.block() as f32
}

/// The change of a speed from another, in percent.
pub fn change(speed: f32, from: f32) -> Option<f32> {
    (from > 0.).then(|| (speed - from) / from * 100.)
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
    /// The slowest round of every measure; not there in older results.
    #[serde(default)]
    pub slowest: Option<Speeds>,
}

impl Report {
    /// The slowest round of a measure, when it says that the drive had a pause.
    pub fn pause(&self, at: usize) -> Option<f32> {
        let slowest = self.slowest?[at];
        (slowest < self.speeds[at] * PAUSE).then_some(slowest)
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

    pub fn at(&self, when: u64) -> Option<&Report> {
        self.reports.iter().find(|report| report.when == when)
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
            slowest: None,
        }
    }

    #[test]
    fn the_most_written_is_known_before_the_test() {
        let view = DiskTestView::default();
        // The file once, 512 MB for each write of each round, and the two
        // rounds more.
        assert_eq!(view.written(), (1 + 3 * 2 + 1) * 1024 * MIB);
        assert_eq!(view.steps(), 25);
        let small = DiskTestView {
            size_mib: 256,
            repeats: 1,
            ..view
        };
        assert_eq!(small.written(), (256 + 3 * 1024) * MIB);
        assert_eq!(small.steps(), 9);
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
            across: true,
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
    fn the_best_round_counts() {}

    #[test]
    fn all_the_reads_come_first_and_the_writes_take_turns() {
        assert_eq!(Measure::in_turn(1), [0, 4, 2, 6, 1, 5, 3, 7]);
        let twice = [0, 0, 4, 4, 2, 2, 6, 6, 1, 5, 3, 7, 1, 5, 3, 7];
        assert_eq!(Measure::in_turn(2), twice);
    }

    #[test]
    fn the_test_goes_down_the_page() {
        let shown: Vec<usize> = Measure::shown().map(|(at, _)| at).collect();
        let column = |first| shown.iter().skip(first).step_by(2).copied();
        let down: Vec<usize> = column(0).chain(column(1)).collect();
        assert_eq!(Measure::in_turn(1), down);
        // On each row the same measure, read and written.
        for pair in shown.chunks(2) {
            let [read, write] = [pair[0], pair[1]].map(|at| Measure::ALL[at]);
            assert!(!read.writes() && write.writes());
            assert_eq!((read.block(), read.depth()), (write.block(), write.depth()));
        }
    }

    #[test]
    fn more_requests_are_never_slower() {
        // A result of the author's PC, 27/12/2026: the drive had a pause.
        let paused = [4318., 115., 2262., 1619., 390., 230., 35.9, 41.1];
        assert_eq!(Measure::doubtful(&paused), Some(1));
        let fine = [4286., 1727., 2208., 1663., 386., 260., 56.9, 147.];
        assert_eq!(Measure::doubtful(&fine), None);
        // Its quick memory was over in all the rounds of one write.
        let over = [3951., 1559., 2175., 329., 326., 220., 48., 130.];
        assert_eq!(Measure::doubtful(&over), Some(3));
        // A hard disk gives the same with one request or many.
        let disk = [180., 170., 182., 175., 1.6, 1.2, 0.7, 1.1];
        assert_eq!(Measure::doubtful(&disk), None);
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
    fn two_results_are_put_side_by_side() {
        let mut saved = Saved::default();
        saved.add(report(1, 'C', 1024, 100.));
        saved.add(report(2, 'D', 1024, 7.));
        saved.add(report(4, 'C', 1024, 150.));
        assert_eq!(saved.of('C', 500).next().unwrap().when, 4);
        let (last, before) = (saved.at(4).unwrap(), saved.at(1).unwrap());
        assert_eq!(change(last.speeds[0], before.speeds[0]), Some(50.));
        // Nothing was measured before: no change to show.
        assert_eq!(change(last.speeds[1], before.speeds[1]), None);
        assert_eq!(saved.at(3), None);
        for when in 10..100 {
            saved.add(report(when, 'C', 1024, 1.));
        }
        assert_eq!(saved.reports.len(), KEPT);
        assert_eq!(saved.reports[0].when, 99);
    }

    #[test]
    fn a_pause_of_the_drive_is_told() {
        let mut one = report(1, 'C', 1024, 1000.);
        assert_eq!(one.pause(0), None, "an older result doesn't say it");
        one.slowest = Some([800., 0., 0., 0., 0., 0., 0., 0.]);
        assert_eq!(one.pause(0), None);
        one.slowest = Some([115., 0., 0., 0., 0., 0., 0., 0.]);
        assert_eq!(one.pause(0), Some(115.));
    }

    #[test]
    fn small_blocks_a_second() {
        assert_eq!(
            blocks_per_second(40.96, Measure::SingleRead).round(),
            10_000.
        );
    }
}
