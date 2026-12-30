//! While the app or its icon by the clock runs: gives the mouse the settings
//! of the game that is open, puts them back after it, and writes down the
//! battery now and then. It looks at which programs are open, never inside
//! them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::{Duration, Instant, SystemTime};

use afla_core::mouse::{Charge, Charges};
use afla_core::mouse_profiles::{Applied, Profile, Profiles, Step, Told, step};
use windows::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{PCWSTR, w};

use crate::hid::Trouble;
use crate::mouse_device::{self, Link};

pub const PROFILES: &str = "mouse-profiles.json";
pub const CHARGES: &str = "mouse-battery.json";
pub const APPLIED: &str = "mouse-before.json";
const LOOK_EVERY: Duration = Duration::from_secs(3);
const RETRY_AFTER: Duration = Duration::from_secs(10);
/// Seconds between two readings of the battery; 0: none
/// (`battery_icon::Look::reads_every`).
static BATTERY_EVERY: AtomicU16 = AtomicU16::new(0);

/// How often to read the battery, as the user chose: never without its icon.
pub fn read_battery_every(seconds: u16) {
    BATTERY_EVERY.store(seconds, Ordering::Relaxed);
}

/// Starts to watch, on a thread that lasts as long as the program. The window
/// and the icon by the clock both call it: only one of them works at a time.
/// `tell` hears of each profile the mouse has taken.
pub fn start(folder: PathBuf, tell: fn(&Profile)) {
    let _ = std::thread::Builder::new()
        .name("mouse watch".into())
        .spawn(move || {
            wait_for_turn(w!(r"Local\AFLA TWEAKS mouse"));
            Watch {
                folder,
                profiles: Profiles::default(),
                read_at: None,
                applied: None,
                pending: false,
                again_at: None,
                programs: Programs::default(),
                told: Told::default(),
                tell,
            }
            .run()
        });
}

/// Until no other process of the app does this work.
pub(crate) fn wait_for_turn(name: PCWSTR) {
    loop {
        // SAFETY: the handle is kept until the process ends, and with it the turn.
        let mine = unsafe {
            CreateMutexW(None, false, name).is_ok_and(|mutex| {
                let turn = WaitForSingleObject(mutex, 0);
                let mine = turn == WAIT_OBJECT_0 || turn == WAIT_ABANDONED;
                if !mine {
                    let _ = CloseHandle(mutex);
                }
                mine
            })
        };
        if mine {
            return;
        }
        std::thread::sleep(Duration::from_secs(30));
    }
}

struct Watch {
    folder: PathBuf,
    profiles: Profiles,
    /// When the profiles' file was last written.
    read_at: Option<SystemTime>,
    applied: Option<Applied>,
    /// The mouse didn't take all of `applied` yet.
    pending: bool,
    /// Not before this, after the mouse didn't answer.
    again_at: Option<Instant>,
    programs: Programs,
    told: Told,
    tell: fn(&Profile),
}

impl Watch {
    fn run(mut self) {
        let text = std::fs::read_to_string(self.folder.join(APPLIED));
        self.applied = text.ok().and_then(|text| serde_json::from_str(&text).ok());
        self.pending = self.applied.is_some();
        if let Some(applied) = &self.applied {
            self.told.knows(applied);
        }
        let mut battery_at: Option<Instant> = None;
        loop {
            self.reload();
            let wait = self.again_at.is_some_and(|at| at > Instant::now());
            if !wait && (self.applied.is_some() || !self.profiles.is_idle()) {
                let front = self.programs.look();
                let running = self.programs.files();
                let applied = self.applied.as_ref();
                let next = |applied| step(&self.profiles, &running, front.as_deref(), applied);
                let wanted = next(None) != Step::Nothing;
                let done = match next(applied) {
                    Step::Nothing if self.pending => self.finish(),
                    Step::Nothing => Ok(()),
                    Step::Restore => self.restore(),
                    Step::Apply(profile) => self.apply(profile),
                };
                // The mouse sleeps, is away or belongs to another program.
                self.again_at = done.err().map(|_| Instant::now() + RETRY_AFTER);
                let applied = self.applied.as_ref();
                if let Some(profile) = self.told.news(applied, wanted, self.pending) {
                    (self.tell)(profile);
                }
            }
            let every = Duration::from_secs(BATTERY_EVERY.load(Ordering::Relaxed).into());
            if !every.is_zero() && battery_at.is_none_or(|at| at.elapsed() >= every) {
                battery_at = Some(Instant::now());
                if let Some(Ok(link)) = mouse_device::connect()
                    && let Ok(Some(battery)) = link.battery()
                {
                    note_battery(&self.folder, link.name(), battery);
                }
            }
            std::thread::sleep(LOOK_EVERY);
        }
    }

    fn reload(&mut self) {
        let path = self.folder.join(PROFILES);
        let written = std::fs::metadata(&path)
            .and_then(|file| file.modified())
            .ok();
        if written != self.read_at {
            self.read_at = written;
            self.profiles = std::fs::read_to_string(&path)
                .map(|text| Profiles::from_json(&text))
                .unwrap_or_default();
        }
    }

    fn apply(&mut self, profile: Profile) -> Result<(), Trouble> {
        let link = link()?;
        let state = link.read()?;
        let changes = profile.changes(&state);
        let applied = Applied {
            profile,
            mouse: state.name.clone(),
            set: state.profile,
            changes,
        };
        if state.locked {
            // It takes nothing.
            self.told.knows(&applied);
        }
        // Written before the mouse changes: it can always go back.
        self.keep(Some(applied));
        self.finish()
    }

    /// Changes what the mouse has not taken yet.
    fn finish(&mut self) -> Result<(), Trouble> {
        self.pending = true;
        if let Some(applied) = &self.applied {
            let link = link()?;
            let state = link.read()?;
            if state.name == applied.mouse && state.profile == applied.set {
                for (change, _) in &applied.changes {
                    if change.before(&state).as_ref() != Some(change) {
                        link.change(applied.set, change)?;
                    }
                }
            }
        }
        self.pending = false;
        Ok(())
    }

    fn restore(&mut self) -> Result<(), Trouble> {
        let Some(applied) = &self.applied else {
            return Ok(());
        };
        let link = link()?;
        // Another mouse, or another of its sets: nothing of ours is there.
        let state = link.read()?;
        if state.name == applied.mouse && state.profile == applied.set {
            for change in applied.back(&state) {
                link.change(applied.set, &change)?;
            }
        }
        self.keep(None);
        self.pending = false;
        Ok(())
    }

    fn keep(&mut self, applied: Option<Applied>) {
        let path = self.folder.join(APPLIED);
        match applied
            .as_ref()
            .and_then(|one| serde_json::to_string(one).ok())
        {
            Some(text) => {
                if crate::atomic_file::write(&path, text.as_bytes()).is_err() {
                    return;
                }
            }
            None => {
                let _ = std::fs::remove_file(&path);
            }
        }
        self.applied = applied;
    }
}

fn link() -> Result<Link, Trouble> {
    mouse_device::connect().unwrap_or(Err(Trouble::Asleep))
}

/// Adds the battery of now to its history.
pub fn note_battery(folder: &Path, mouse: &str, battery: afla_core::mouse::Battery) {
    let path = folder.join(CHARGES);
    let mut all: Charges = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let Ok(now) = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH) else {
        return;
    };
    let one = Charge {
        at: now.as_secs(),
        percent: battery.percent,
        charging: battery.charging,
    };
    if all.add(mouse, one)
        && let Ok(text) = serde_json::to_string(&all)
    {
        let _ = crate::atomic_file::write(&path, text.as_bytes());
    }
}

/// The files of the open programs, by their number: each is asked only once.
#[derive(Default)]
pub(crate) struct Programs {
    open: HashMap<u32, PathBuf>,
}

impl Programs {
    pub(crate) fn by_number(self) -> HashMap<u32, PathBuf> {
        self.open
    }

    /// Whether one of the open programs is this.
    pub(crate) fn has(&self, is: impl Fn(&Path) -> bool) -> bool {
        self.open.values().any(|file| is(file))
    }

    pub(crate) fn files(&self) -> Vec<PathBuf> {
        self.open.values().cloned().collect()
    }

    /// Looks again; the file of the program in front.
    pub(crate) fn look(&mut self) -> Option<PathBuf> {
        let mut now = HashMap::new();
        let mut front = 0;
        // SAFETY: Windows fills structures whose size is said; the handle is
        // closed.
        unsafe {
            GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut front));
            let all = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
            let mut one = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut more = Process32FirstW(all, &mut one).is_ok();
            while more {
                let end = (one.szExeFile.iter().position(|unit| *unit == 0)).unwrap_or(0);
                let name = String::from_utf16_lossy(&one.szExeFile[..end]);
                let pid = one.th32ProcessID;
                // Windows gives old numbers to new programs.
                let known = (self.open.remove(&pid)).filter(|file| file.ends_with(&name));
                let file = known.unwrap_or_else(|| file_of(pid).unwrap_or_else(|| name.into()));
                now.insert(pid, file);
                more = Process32NextW(all, &mut one).is_ok();
            }
            let _ = CloseHandle(all);
        }
        self.open = now;
        self.open.get(&front).cloned()
    }
}

pub(crate) fn file_of(pid: u32) -> Option<PathBuf> {
    let mut path = [0u16; 1024];
    let mut len = path.len() as u32;
    // SAFETY: the buffer is as long as said; the handle is closed.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let into = windows::core::PWSTR(path.as_mut_ptr());
        let read = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, into, &mut len);
        let _ = CloseHandle(process);
        read.ok()?;
    }
    Some(String::from_utf16_lossy(&path[..len as usize]).into())
}

/// The name alone, for a program that lets nobody look at it.
pub(crate) fn name_of(pid: u32) -> Option<PathBuf> {
    let mut open = Programs::default();
    open.look();
    open.by_number().remove(&pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_very_program_is_among_the_open_ones() {
        let own = std::env::current_exe().unwrap();
        let mut programs = Programs::default();
        for _ in 0..2 {
            programs.look();
            assert_eq!(programs.open.get(&std::process::id()), Some(&own));
        }
    }

    #[test]
    fn the_battery_is_written_down() {
        let folder = std::env::temp_dir().join(format!("afla-battery-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let battery = afla_core::mouse::Battery {
            percent: 80,
            charging: false,
        };
        note_battery(&folder, "a", battery);
        let text = std::fs::read_to_string(folder.join(CHARGES)).unwrap();
        let read: Charges = serde_json::from_str(&text).unwrap();
        assert_eq!(read.list[0].percent, 80);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
