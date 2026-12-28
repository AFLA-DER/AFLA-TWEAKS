//! The bytes every process sends and receives, as Windows tells them to the
//! administrator (its "Kernel-Network" events: how much and whose, never
//! what). They are followed only while someone asks: the Network page.

pub use imp::read;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The programs open now by process number: a file, or only its name when
/// Windows keeps the rest. What moves the network test's data counts as this
/// program.
pub fn programs() -> HashMap<u32, PathBuf> {
    let mut programs = crate::mouse_watch::Programs::default();
    programs.look();
    let mut programs = programs.by_number();
    if let Ok(own) = std::env::current_exe() {
        add_helpers(&mut programs, &crate::network::helpers(), &own);
    }
    programs
}

/// The test's data moves in processes that end before the list is read; a
/// number Windows gave to another program since then is that program's.
fn add_helpers(programs: &mut HashMap<u32, PathBuf>, helpers: &[u32], own: &Path) {
    for pid in helpers {
        let is_other = |file: &PathBuf| {
            !(file.file_name()).is_some_and(|name| name.eq_ignore_ascii_case("curl.exe"))
        };
        if !programs.get(pid).is_some_and(is_other) {
            programs.insert(*pid, own.to_path_buf());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_network_test_counts_as_this_program() {
        let own = Path::new(r"C:\AFLA\afla-tweaks.exe");
        let mut programs = HashMap::from([
            (1, PathBuf::from(r"C:\Windows\System32\curl.exe")),
            (2, PathBuf::from(r"C:\Windows\System32\curl.exe")),
            (3, PathBuf::from(r"C:\Game\game.exe")),
        ]);
        // 1 moves data now, 3 is a number used again, 4 has ended.
        add_helpers(&mut programs, &[1, 3, 4], own);
        assert_eq!(programs[&1], own);
        assert!(programs[&2].ends_with("curl.exe"));
        assert!(programs[&3].ends_with("game.exe"));
        assert_eq!(programs[&4], own);
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use afla_core::net_usage::{Moved, Reading, event};
    use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_SUCCESS, WIN32_ERROR};
    use windows::Win32::System::Diagnostics::Etw::{
        CONTROLTRACE_HANDLE, CloseTrace, ControlTraceW, EVENT_CONTROL_CODE_ENABLE_PROVIDER,
        EVENT_RECORD, EVENT_TRACE_CONTROL_STOP, EVENT_TRACE_LOGFILEW, EVENT_TRACE_PROPERTIES,
        EVENT_TRACE_REAL_TIME_MODE, EnableTraceEx2, OpenTraceW, PROCESS_TRACE_MODE_EVENT_RECORD,
        PROCESS_TRACE_MODE_REAL_TIME, ProcessTrace, StartTraceW, TRACE_LEVEL_INFORMATION,
        WNODE_FLAG_TRACED_GUID,
    };
    use windows::core::{GUID, HSTRING, PWSTR};

    const NAME: &str = "AFLA TWEAKS network";
    const KERNEL_NETWORK: GUID = GUID::from_u128(0x7dd42a49_5329_4832_8dfd_43d979153a88);
    /// Its events on IPv4 and on IPv6.
    const ADDRESSES: u64 = 0x10 | 0x20;
    /// Nobody asked for this long: the page was closed.
    const QUIET: Duration = Duration::from_secs(6);

    struct Watch {
        since: Instant,
        asked: Instant,
        moved: BTreeMap<u32, Moved>,
    }

    static WATCH: Mutex<Option<Watch>> = Mutex::new(None);

    /// What moved until now; the first time it starts to follow.
    pub fn read() -> Result<Reading, String> {
        let mut watch = WATCH.lock().map_err(|_| "network watch")?;
        if let Some(watch) = &mut *watch {
            watch.asked = Instant::now();
            return Ok(Reading {
                at_ms: watch.since.elapsed().as_millis() as u64,
                moved: watch.moved.clone(),
            });
        }
        let session = start()?;
        *watch = Some(Watch {
            since: Instant::now(),
            asked: Instant::now(),
            moved: BTreeMap::new(),
        });
        let threads = std::thread::Builder::new()
            .name("network events".into())
            .spawn(follow)
            .and_then(|_| {
                std::thread::Builder::new()
                    .name("network watch".into())
                    .spawn(move || stop_when_quiet(session))
            });
        if let Err(error) = threads {
            stop(session);
            *watch = None;
            return Err(error.to_string());
        }
        Ok(Reading::default())
    }

    /// A session's description, with room for its name after it.
    #[repr(C)]
    struct Session {
        properties: EVENT_TRACE_PROPERTIES,
        name: [u16; 64],
    }

    impl Session {
        fn new() -> Self {
            let mut session = Self {
                properties: EVENT_TRACE_PROPERTIES::default(),
                name: [0; 64],
            };
            let all = &mut session.properties;
            all.Wnode.BufferSize = size_of::<Self>() as u32;
            all.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
            // The clock's own ticks.
            all.Wnode.ClientContext = 1;
            all.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
            // Events arrive at least every second.
            all.FlushTimer = 1;
            // Room for a fast line, in KB each: with Windows' own sizes a full
            // buffer loses events, and with them bytes.
            all.BufferSize = 256;
            all.MinimumBuffers = 32;
            all.MaximumBuffers = 128;
            all.LoggerNameOffset = std::mem::offset_of!(Self, name) as u32;
            session
        }
    }

    fn check(what: &str, code: WIN32_ERROR) -> Result<(), String> {
        match code {
            ERROR_SUCCESS => Ok(()),
            code => Err(format!("{what}: {}", code.to_hresult().message())),
        }
    }

    fn stop(session: CONTROLTRACE_HANDLE) {
        let mut about = Session::new();
        let name = HSTRING::from(NAME);
        // SAFETY: the description lives until the call returns, with its room.
        let _ = unsafe {
            ControlTraceW(
                session,
                &name,
                &mut about.properties,
                EVENT_TRACE_CONTROL_STOP,
            )
        };
    }

    fn start() -> Result<CONTROLTRACE_HANDLE, String> {
        let name = HSTRING::from(NAME);
        let mut session = CONTROLTRACE_HANDLE::default();
        let mut open = || {
            let mut about = Session::new();
            // SAFETY: as above; Windows writes the name in the room after it.
            unsafe { StartTraceW(&mut session, &name, &mut about.properties) }
        };
        let mut code = open();
        if code == ERROR_ALREADY_EXISTS {
            // Left by a process that was ended: Windows keeps the session.
            stop(CONTROLTRACE_HANDLE::default());
            code = open();
        }
        check("StartTrace", code)?;
        // SAFETY: the session was opened above.
        let code = unsafe {
            EnableTraceEx2(
                session,
                &KERNEL_NETWORK,
                EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
                TRACE_LEVEL_INFORMATION as u8,
                ADDRESSES,
                0,
                0,
                None,
            )
        };
        check("EnableTrace", code).inspect_err(|_| {
            stop(session);
        })?;
        Ok(session)
    }

    /// Hears the events until the session is stopped.
    fn follow() {
        let mut name: Vec<u16> = NAME.encode_utf16().chain([0]).collect();
        let mut about = EVENT_TRACE_LOGFILEW {
            LoggerName: PWSTR(name.as_mut_ptr()),
            ..Default::default()
        };
        about.Anonymous1.ProcessTraceMode =
            PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        about.Anonymous2.EventRecordCallback = Some(heard);
        // SAFETY: the name and the description live until the trace is closed;
        // ProcessTrace returns when the session is stopped.
        unsafe {
            let trace = OpenTraceW(&mut about);
            // INVALID_PROCESSTRACE_HANDLE: the session is already gone.
            if trace.Value != u64::MAX {
                let _ = ProcessTrace(&[trace], None, None);
                let _ = CloseTrace(trace);
            }
        }
    }

    unsafe extern "system" fn heard(record: *mut EVENT_RECORD) {
        // SAFETY: Windows gives one event, alive until this returns, with as
        // many bytes as it says.
        let (id, data) = unsafe {
            let Some(record) = record.as_ref() else {
                return;
            };
            if record.UserData.is_null() {
                return;
            }
            let length = usize::from(record.UserDataLength);
            let data = std::slice::from_raw_parts(record.UserData.cast::<u8>(), length);
            (record.EventHeader.EventDescriptor.Id, data)
        };
        if let Some((pid, bytes, down)) = event(id, data)
            && let Ok(mut watch) = WATCH.lock()
            && let Some(watch) = &mut *watch
        {
            let moved = watch.moved.entry(pid).or_default();
            match down {
                true => moved.down += bytes,
                false => moved.up += bytes,
            }
        }
    }

    fn stop_when_quiet(session: CONTROLTRACE_HANDLE) {
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let Ok(mut watch) = WATCH.lock() else { break };
            if (watch.as_ref()).is_none_or(|watch| watch.asked.elapsed() > QUIET) {
                *watch = None;
                break;
            }
        }
        stop(session);
    }

    #[cfg(test)]
    mod tests {
        /// Needs the administrator.
        #[test]
        #[ignore = "follows this PC's network for a few seconds"]
        fn who_uses_the_network() {
            super::read().unwrap();
            std::thread::sleep(std::time::Duration::from_secs(5));
            println!("{:#?}", super::read().unwrap());
        }

        /// Needs the administrator.
        #[test]
        #[ignore = "runs the whole network test, up to some hundreds of MB"]
        fn the_test_and_the_list_say_the_same() {
            use crate::network::{Phase, helpers, test};
            use std::sync::Mutex;
            use std::sync::atomic::AtomicBool;
            use std::time::Instant;

            super::read().unwrap();
            // Megabits per second: the test's own and the list's, by phase.
            let live = Mutex::new(Vec::new());
            let over = AtomicBool::new(false);
            let start = Instant::now();
            let report = std::thread::scope(|scope| {
                scope.spawn(|| {
                    let mut before = super::read().unwrap();
                    while !over.load(std::sync::atomic::Ordering::Relaxed) {
                        std::thread::sleep(std::time::Duration::from_secs(2));
                        let now = super::read().unwrap();
                        let own = helpers();
                        let sum = |reading: &afla_core::net_usage::Reading| {
                            let mine = own.iter().filter_map(|pid| reading.moved.get(pid));
                            mine.fold((0, 0), |sum, one| (sum.0 + one.down, sum.1 + one.up))
                        };
                        let (new, old) = (sum(&now), sum(&before));
                        let ms = (now.at_ms - before.at_ms) as f64;
                        let mbit = |bytes: u64| bytes as f64 * 8. / 1000. / ms;
                        println!(
                            "{:5.1} s  list: down {:7.1} up {:7.1}  test: {:?}",
                            start.elapsed().as_secs_f32(),
                            mbit(new.0 - old.0),
                            mbit(new.1 - old.1),
                            live.lock().unwrap().last()
                        );
                        before = now;
                    }
                });
                let report = test(&AtomicBool::new(false), |step| {
                    if matches!(step.phase, Phase::Download | Phase::Upload) {
                        live.lock().unwrap().push((step.phase, step.speed));
                    }
                });
                over.store(true, std::sync::atomic::Ordering::Relaxed);
                report.unwrap()
            });
            println!("result: down {:?} up {:?}", report.down, report.up);
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn read() -> Result<afla_core::net_usage::Reading, String> {
        Err("Windows only".into())
    }
}
