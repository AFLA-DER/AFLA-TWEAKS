//! The bytes every process sends and receives, as Windows tells them to the
//! administrator (its "Kernel-Network" events: how much and whose, never
//! what). They are followed only while someone asks: the Network page.

pub use imp::read;

/// The programs open now by process number: a file, or only its name when
/// Windows keeps the rest.
pub fn programs() -> std::collections::HashMap<u32, std::path::PathBuf> {
    let mut programs = crate::mouse_watch::Programs::default();
    programs.look();
    programs.by_number()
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
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn read() -> Result<afla_core::net_usage::Reading, String> {
        Err("Windows only".into())
    }
}
