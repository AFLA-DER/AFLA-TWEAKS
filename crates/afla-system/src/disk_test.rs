//! The speed of a drive, measured on one temporary file the way
//! CrystalDiskMark does (its DiskSpd with `-S -W0`): Windows' cache is left out
//! (`FILE_FLAG_NO_BUFFERING`), so the drive answers and not the memory, while
//! the drive's own cache works as always: with `FILE_FLAG_WRITE_THROUGH` the
//! writes gave numbers of their own, that no other program shows. The file goes
//! away when its handle closes, however that happens.

use std::cell::Cell;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use afla_core::disk_test::{AGAIN, DiskTestView, MIB, Measure, Speeds};
use windows::Win32::Foundation::{ERROR_IO_PENDING, GENERIC_READ, GENERIC_WRITE, HANDLE};
use windows::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom};
use windows::Win32::Storage::FileSystem::{
    CREATE_NEW, CreateFileW, DELETE, FILE_FLAG_DELETE_ON_CLOSE, FILE_FLAG_NO_BUFFERING,
    FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, ReadFile, WriteFile,
};
use windows::Win32::System::IO::{
    CancelIoEx, CreateIoCompletionPort, GetQueuedCompletionStatus, OVERLAPPED,
};
use windows::Win32::System::Memory::{
    MEM_COMMIT, MEM_RELEASE, MEM_RESERVE, PAGE_READWRITE, VirtualAlloc, VirtualFree,
};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
use windows::core::{Error, HSTRING, Owned};

/// Only a file with this name is ever deleted by `sweep`.
const NAME: &str = "afla-tweaks-disk-test.tmp";
/// The longest a measure lasts.
const TIME: Duration = Duration::from_secs(3);
/// What an SSD gets to put in order what it was just given, before the next
/// measure: without it, that one pays for the writes of this one.
const REST: Duration = Duration::from_secs(3);
/// The same before a round added at the end.
const LONG_REST: Duration = Duration::from_secs(10);
/// How often the speed of the moment is told.
const TOLD: Duration = Duration::from_millis(250);
/// How often a drive that doesn't answer lets the user stop.
const WAIT_MS: u32 = 200;

/// Where the test file goes: the user's temporary folder on its own drive,
/// since only an administrator can write in the root of Windows' one.
pub fn file_on(letter: char) -> PathBuf {
    let temp = std::env::temp_dir();
    let there = temp
        .to_string_lossy()
        .chars()
        .next()
        .is_some_and(|first| first.eq_ignore_ascii_case(&letter));
    if there {
        temp.join(NAME)
    } else {
        PathBuf::from(format!("{letter}:\\")).join(NAME)
    }
}

/// Deletes the test file a power cut left; true when it is no longer there.
pub fn sweep(path: &Path) -> bool {
    if path.file_name().is_none_or(|name| name != NAME) {
        return true;
    }
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(error) => error.kind() == std::io::ErrorKind::NotFound,
    }
}

/// Where the test is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    /// 0 while the file is written, then one for every round of every measure.
    pub at: usize,
    /// None: the file is being written.
    pub measure: Option<Measure>,
    /// How much of the file is written, in percent.
    pub filled: u8,
    /// MB/s of the moment; none while the drive rests before a measure.
    pub now: Option<f32>,
    /// The rounds finished of every measure.
    pub rounds: [u8; 8],
    /// The best rounds so far, 0 for what wasn't measured yet.
    pub speeds: Speeds,
}

/// What the test found: the best round of every measure and the slowest one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub speeds: Speeds,
    pub slowest: Speeds,
}

/// Runs the whole test on `path`, on a thread of its own: it stays tied to the
/// first core. `None`: stopped by the user.
pub fn run(
    path: &Path,
    view: DiskTestView,
    stop: &AtomicBool,
    step: impl Fn(Step),
) -> Result<Option<Found>, String> {
    test(path, view, stop, step).map_err(|error| error.message())
}

fn test(
    path: &Path,
    view: DiskTestView,
    stop: &AtomicBool,
    step: impl Fn(Step),
) -> windows::core::Result<Option<Found>> {
    stay_on_one_core();
    // Declared first, so that the memory outlives the file.
    let mut memory = Memory::new(Measure::Read.depth() * MIB as usize)?;
    memory.randomize()?;
    let file = TestFile::create(path)?;
    let size = view.bytes();
    let (mut speeds, mut slowest) = (Speeds::default(), [f32::MAX; 8]);
    let mut rounds = [0; 8];
    // One block after the other: a file that grows is written in order.
    let fill = Job {
        write: true,
        random: false,
        block: MIB as u32,
        depth: 1,
        size,
        most: size,
        time: None,
    };
    let meter = Meter::new();
    let filling = |filled: u64| {
        if let Some(now) = meter.read(filled) {
            step(Step {
                at: 0,
                measure: None,
                filled: (filled * 100 / size) as u8,
                now: Some(now),
                rounds,
                speeds,
            });
        }
    };
    if file.measure(&memory, &fill, stop, filling)?.is_none() {
        return Ok(None);
    }
    let turns = Measure::in_turn(view.repeats.into());
    let mut last = None;
    for round in 0..turns.len() + AGAIN {
        let (at, wait) = match turns.get(round) {
            Some(at) => (*at, if last == Some(*at) { None } else { Some(REST) }),
            // The numbers can't be right: once more, after a longer rest.
            None => match Measure::doubtful(&speeds) {
                Some(at) => (at, Some(LONG_REST)),
                None => break,
            },
        };
        last = Some(at);
        let measure = Measure::ALL[at];
        let tell = |now| {
            step(Step {
                at: 1 + round.min(turns.len() - 1),
                measure: Some(measure),
                filled: 100,
                now,
                rounds,
                speeds,
            });
        };
        tell(None);
        if wait.is_some_and(|wait| !rest(wait, stop)) {
            return Ok(None);
        }
        let job = Job {
            write: measure.writes(),
            random: measure.random(),
            block: measure.block(),
            depth: measure.depth(),
            size,
            most: measure.most_bytes(),
            time: Some(TIME),
        };
        let meter = Meter::new();
        let moved = |done| {
            if let Some(now) = meter.read(done) {
                tell(Some(now));
            }
        };
        let Some(speed) = file.measure(&memory, &job, stop, moved)? else {
            return Ok(None);
        };
        speeds[at] = speeds[at].max(speed);
        slowest[at] = slowest[at].min(speed);
        rounds[at] += 1;
    }
    Ok(Some(Found { speeds, slowest }))
}

/// The speed of the moment, from the bytes moved so far.
struct Meter(Cell<(Instant, u64)>);

impl Meter {
    fn new() -> Self {
        Self(Cell::new((Instant::now(), 0)))
    }

    /// MB/s since the last time it answered; `None` when that was just now.
    fn read(&self, done: u64) -> Option<f32> {
        let (since, before) = self.0.get();
        let passed = since.elapsed();
        if passed < TOLD {
            return None;
        }
        self.0.set((Instant::now(), done));
        Some(((done - before) as f64 / passed.as_secs_f64() / 1e6) as f32)
    }
}

/// As DiskSpd does: a thread that wakes up on a core of its own every time
/// waits some 17 µs more for each small block, a fifth of the whole. Without it
/// the numbers are only a little lower, so a refusal is no reason to stop.
fn stay_on_one_core() {
    // SAFETY: both only concern the calling thread.
    unsafe { SetThreadAffinityMask(GetCurrentThread(), 1) };
}

/// Waits; false when the user stops the test meanwhile.
fn rest(wait: Duration, stop: &AtomicBool) -> bool {
    let started = Instant::now();
    while started.elapsed() < wait && !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(u64::from(WAIT_MS)));
    }
    !stop.load(Ordering::Relaxed)
}

/// Memory aligned to a page, as a file without a cache wants it.
struct Memory {
    start: *mut u8,
    len: usize,
}

impl Memory {
    fn new(len: usize) -> windows::core::Result<Self> {
        // SAFETY: a new area, given back in `drop`.
        let start = unsafe { VirtualAlloc(None, len, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE) };
        if start.is_null() {
            return Err(Error::from_thread());
        }
        Ok(Self {
            start: start.cast(),
            len,
        })
    }

    /// Data no drive can squeeze: some would look faster than they are.
    fn randomize(&mut self) -> windows::core::Result<()> {
        // SAFETY: the area is `len` bytes long and only `self` uses it now.
        let bytes = unsafe { std::slice::from_raw_parts_mut(self.start, self.len) };
        // SAFETY: the slice is valid for the length it carries.
        unsafe { BCryptGenRandom(None, bytes, BCRYPT_USE_SYSTEM_PREFERRED_RNG) }.ok()
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: allocated in `new`; `measure` returns only when Windows has
        // finished with it.
        let _ = unsafe { VirtualFree(self.start.cast::<c_void>(), 0, MEM_RELEASE) };
    }
}

struct Job {
    write: bool,
    random: bool,
    block: u32,
    depth: usize,
    /// Bytes of the file.
    size: u64,
    /// Bytes to move at most.
    most: u64,
    time: Option<Duration>,
}

struct TestFile {
    // Closed first: it deletes the file.
    file: Owned<HANDLE>,
    port: Owned<HANDLE>,
}

impl TestFile {
    /// Fails when the file is there already: nothing is ever overwritten.
    fn create(path: &Path) -> windows::core::Result<Self> {
        // SAFETY: the name is a valid string for the call, and the handles
        // are owned right away.
        unsafe {
            let file = Owned::new(CreateFileW(
                &HSTRING::from(path),
                // `FILE_GENERIC_WRITE` also appends, which goes against no cache.
                GENERIC_READ.0 | GENERIC_WRITE.0 | DELETE.0,
                FILE_SHARE_NONE,
                None,
                CREATE_NEW,
                FILE_FLAG_NO_BUFFERING | FILE_FLAG_OVERLAPPED | FILE_FLAG_DELETE_ON_CLOSE,
                None,
            )?);
            let port = Owned::new(CreateIoCompletionPort(*file, None, 0, 1)?);
            Ok(Self { file, port })
        }
    }

    /// MB/s of a job; `None` when the user stopped it.
    fn measure(
        &self,
        memory: &Memory,
        job: &Job,
        stop: &AtomicBool,
        moved: impl Fn(u64),
    ) -> windows::core::Result<Option<f32>> {
        assert!(job.depth * job.block as usize <= memory.len);
        let blocks = job.size / u64::from(job.block);
        let mut random = Random::new();
        let mut next = 0u64;
        // Never grows: Windows keeps the address of each while it works.
        let mut slots = vec![OVERLAPPED::default(); job.depth];
        let base = slots.as_mut_ptr();
        let (mut asked, mut done, mut flying) = (0u64, 0u64, 0usize);
        let mut failed: Option<Error> = None;
        let mut stopped = false;
        let mut cancelled = false;
        let started = Instant::now();
        let mut free: Vec<usize> = (0..job.depth).rev().collect();
        loop {
            stopped |= stop.load(Ordering::Relaxed);
            let going = failed.is_none()
                && !stopped
                && job.time.is_none_or(|time| started.elapsed() < time);
            while going && failed.is_none() && asked < job.most {
                let Some(slot) = free.pop() else { break };
                let block = if job.random {
                    random.below(blocks)
                } else {
                    next % blocks
                };
                next += 1;
                match self.ask(memory, job, block, base, slot) {
                    Ok(()) => {
                        asked += u64::from(job.block);
                        flying += 1;
                    }
                    Err(error) => {
                        free.push(slot);
                        failed = Some(error);
                    }
                }
            }
            if flying == 0 {
                break;
            }
            if (stopped || failed.is_some()) && !cancelled {
                cancelled = true;
                // SAFETY: cancels only what was asked on this file.
                let _ = unsafe { CancelIoEx(*self.file, None) };
            }
            let (mut bytes, mut key, mut which) = (0u32, 0usize, std::ptr::null_mut());
            // SAFETY: the pointers live through the call. Nothing asked is
            // forgotten: the loop ends only when `flying` is 0.
            let answer = unsafe {
                GetQueuedCompletionStatus(*self.port, &mut bytes, &mut key, &mut which, WAIT_MS)
            };
            if which.is_null() {
                moved(done);
                // No answer yet: the time is up or the user may want to stop.
                continue;
            }
            // SAFETY: Windows gives back one of the addresses in `slots`.
            free.push(unsafe { which.offset_from(base) } as usize);
            flying -= 1;
            match answer {
                Ok(()) => {
                    done += u64::from(bytes);
                    moved(done);
                }
                Err(error) if !cancelled => failed = Some(error),
                Err(_) => {}
            }
        }
        if let Some(error) = failed {
            return Err(error);
        }
        let seconds = started.elapsed().as_secs_f64();
        Ok((!stopped).then(|| (done as f64 / seconds / 1e6) as f32))
    }

    fn ask(
        &self,
        memory: &Memory,
        job: &Job,
        block: u64,
        slots: *mut OVERLAPPED,
        slot: usize,
    ) -> windows::core::Result<()> {
        let len = job.block as usize;
        let place = block * u64::from(job.block);
        // SAFETY: `slot` is free, so Windows uses neither its `OVERLAPPED`
        // nor its piece of memory, and both stay until its answer comes.
        let answer = unsafe {
            let overlapped = slots.add(slot);
            *overlapped = OVERLAPPED::default();
            (*overlapped).Anonymous.Anonymous.Offset = place as u32;
            (*overlapped).Anonymous.Anonymous.OffsetHigh = (place >> 32) as u32;
            let bytes = std::slice::from_raw_parts_mut(memory.start.add(slot * len), len);
            if job.write {
                WriteFile(*self.file, Some(bytes), None, Some(overlapped))
            } else {
                ReadFile(*self.file, Some(bytes), None, Some(overlapped))
            }
        };
        match answer {
            // Windows answers through the port even when it is done at once.
            Err(error) if error.code() != ERROR_IO_PENDING.to_hresult() => Err(error),
            _ => Ok(()),
        }
    }
}

/// Scattered places in the file; nothing here needs to be secret.
struct Random(u64);

impl Random {
    fn new() -> Self {
        use std::hash::{BuildHasher, Hasher, RandomState};
        Self(RandomState::new().build_hasher().finish() | 1)
    }

    fn below(&mut self, end: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_test_file_is_swept() {
        let dir = std::env::temp_dir().join(format!("afla-sweep-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (ours, other) = (dir.join(NAME), dir.join("letter.txt"));
        std::fs::write(&ours, "x").unwrap();
        std::fs::write(&other, "x").unwrap();
        assert!(sweep(&ours) && !ours.exists());
        assert!(sweep(&ours), "already gone");
        assert!(sweep(&other) && other.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_file_is_on_the_drive_asked_for() {
        for letter in ['C', 'D'] {
            let path = file_on(letter);
            let first = path.to_string_lossy().chars().next().unwrap();
            assert!(first.eq_ignore_ascii_case(&letter));
            assert_eq!(path.file_name().unwrap(), NAME);
        }
    }

    /// Writes about 5 GB at most on the drive of the temporary folder.
    #[test]
    #[ignore = "writes on the real drive"]
    fn measures_and_leaves_nothing() {
        let path = std::env::temp_dir().join("afla-tweaks-disk-test-check.tmp");
        let view = DiskTestView {
            size_mib: 256,
            repeats: 1,
            ..Default::default()
        };
        let (seen, steps) = (Cell::new(false), Cell::new(0));
        let Found { speeds, slowest } = run(&path, view, &AtomicBool::new(false), |step| {
            seen.set(seen.get() || path.exists());
            steps.set(step.at);
        })
        .unwrap()
        .unwrap();
        println!("MB/s: {speeds:?}, slowest {slowest:?}");
        assert!(speeds.iter().all(|speed| *speed > 0.));
        assert!(seen.get() && !path.exists());
        assert_eq!(steps.get() + 1, view.steps());

        // Stopped halfway through the writing: nothing stays either.
        let stop = AtomicBool::new(false);
        let answer = run(&path, view, &stop, |step| {
            stop.store(step.filled > 10, Ordering::Relaxed);
        });
        assert_eq!(answer, Ok(None));
        assert!(!path.exists());
    }

    /// The whole usual test with the speed of every moment, to see where a
    /// drive slows down. Writes about 10 GB.
    #[test]
    #[ignore = "writes on the real drive"]
    fn tells_every_moment() {
        let path = std::env::temp_dir().join("afla-tweaks-disk-test-moments.tmp");
        let (started, last) = (Instant::now(), Cell::new(usize::MAX));
        let found = run(
            &path,
            DiskTestView::default(),
            &AtomicBool::new(false),
            |step| {
                if last.replace(step.at) != step.at {
                    print!(
                        "\n{:6.1} s {:?}",
                        started.elapsed().as_secs_f32(),
                        step.measure
                    );
                }
                print!(" {:.0}", step.now.unwrap_or(0.));
            },
        );
        println!("\n{found:?}");
        assert!(!path.exists());
    }

    #[test]
    fn a_file_already_there_is_never_overwritten() {
        let path = std::env::temp_dir().join(format!("afla-there-{}.tmp", std::process::id()));
        std::fs::write(&path, "mine").unwrap();
        let answer = run(
            &path,
            DiskTestView::default(),
            &AtomicBool::new(false),
            |_| {},
        );
        assert!(answer.is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"mine");
        std::fs::remove_file(&path).unwrap();
    }
}
