//! Windows' event logs, read with its own `Evt` functions, and its
//! reliability history, from WMI. Reading changes nothing; clearing a log and
//! turning one on or off need the administrator, so the resident does it.

#[cfg(windows)]
pub use imp::{clear, detail, export, log_info, logs, read, reliability};
#[cfg(windows)]
pub(crate) use imp::{disk_counters, disks, physical_disks};

/// The file with the logs' original settings, in the kit's folder.
pub(crate) const ORIGINALS: &str = "registri.json";

/// What of a log the app can change.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LogSettings {
    pub on: bool,
    pub max_bytes: u64,
}

/// The settings of the logs the app changed, as they were before.
pub fn originals(kit_dir: &std::path::Path) -> std::collections::BTreeMap<String, LogSettings> {
    crate::recovery::originals(kit_dir, ORIGINALS)
}

fn settings(name: &str) -> Result<LogSettings, String> {
    log_info(name)
        .map(|log| LogSettings {
            on: log.enabled,
            max_bytes: log.max_bytes,
        })
        .ok_or_else(|| format!("{name}: not found"))
}

/// Turns a log on or off, or changes how big it can grow, its settings first
/// kept in the kit.
pub fn set_log(
    kit_dir: &std::path::Path,
    name: &str,
    on: Option<bool>,
    max_bytes: Option<u64>,
) -> Result<(), String> {
    // Windows' own limits: steps of 64 KB, from 1 MB to 4 GB here.
    let fits = |bytes: u64| (1 << 20..=4 << 30).contains(&bytes) && bytes.is_multiple_of(64 << 10);
    if (on.is_none() && max_bytes.is_none()) || !max_bytes.is_none_or(fits) {
        return Err("not allowed".into());
    }
    let now = settings(name)?;
    let to = LogSettings {
        on: on.unwrap_or(now.on),
        max_bytes: max_bytes.unwrap_or(now.max_bytes),
    };
    write_settings(kit_dir, name, Some(to))
}

/// Puts a log's settings back as they were before the app.
pub fn restore_log(kit_dir: &std::path::Path, name: &str) -> Result<(), String> {
    write_settings(kit_dir, name, None)
}

fn write_settings(
    kit_dir: &std::path::Path,
    name: &str,
    to: Option<LogSettings>,
) -> Result<(), String> {
    imp::may_change(name)?;
    crate::recovery::change(
        kit_dir,
        ORIGINALS,
        name,
        to,
        || settings(name),
        |to| imp::write_log(name, to),
    )
}

/// The copies of the logs the app emptied, in the kit's folder: everyone
/// reads them, only administrators change them.
pub const COPIES: &str = "registri-eventi";

/// A new file for the copy of a log.
pub fn copy_path(kit_dir: &std::path::Path, log: &str, unix: u64) -> std::path::PathBuf {
    let name: String = log
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .take(100)
        .collect();
    kit_dir.join(COPIES).join(format!("{name}-{unix}.evtx"))
}

#[cfg(windows)]
mod imp {
    use std::collections::HashMap;
    use std::path::Path;

    use crate::com::Com;
    use afla_core::advice::DriveHealth;
    use afla_core::disk_wear::DiskWear;
    use afla_core::events::{
        Event, EventDetail, Kind, LogInfo, Record, Reliability, SECURITY, Source, event_data,
        main_query, wmi_time,
    };
    use windows::Win32::Foundation::ERROR_NO_MORE_ITEMS;
    use windows::Win32::Security::{LookupAccountSidW, PSID, SID_NAME_USE};
    use windows::Win32::System::Com::{
        CLSCTX_INPROC_SERVER, CoCreateInstance, CoSetProxyBlanket, EOAC_NONE,
        RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, SAFEARRAY,
    };
    use windows::Win32::System::EventLog::*;
    use windows::Win32::System::Ole::SafeArrayGetElement;
    use windows::Win32::System::Variant::{VARIANT, VT_ARRAY, VT_BSTR};
    use windows::Win32::System::Wmi::{
        IWbemClassObject, IWbemLocator, WBEM_FLAG_FORWARD_ONLY, WBEM_FLAG_RETURN_IMMEDIATELY,
        WbemLocator,
    };
    use windows::core::{BSTR, HSTRING, PCWSTR, PWSTR};

    fn text_of(error: windows::core::Error) -> String {
        error.message()
    }

    /// A handle of the event functions, closed when dropped.
    pub(super) struct Handle(EVT_HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: opened by these functions and closed once.
            let _ = unsafe { EvtClose(self.0) };
        }
    }

    /// Calls a function that fills a text and says how long it is: first for
    /// the length, then for the text.
    fn filled(
        mut fill: impl FnMut(Option<&mut [u16]>, *mut u32) -> windows::core::Result<()>,
    ) -> Option<String> {
        let mut used = 0u32;
        let _ = fill(None, &mut used);
        if used == 0 {
            return None;
        }
        let mut text = vec![0u16; used as usize];
        fill(Some(&mut text), &mut used).ok()?;
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        Some(String::from_utf16_lossy(&text[..end]))
    }

    fn open(source: &Source, query: &str) -> Result<Handle, String> {
        let (path, query, kind) = match source {
            Source::Main => (None, main_query(query), EvtQueryChannelPath),
            Source::Log(name) => (Some(name), query.to_string(), EvtQueryChannelPath),
            Source::File(file) => (Some(file), query.to_string(), EvtQueryFilePath),
        };
        let path = path.map(HSTRING::from);
        let path = path
            .as_ref()
            .map_or(PCWSTR::null(), |path| PCWSTR(path.as_ptr()));
        // Of the two together, one that can't be read leaves the other; alone,
        // it is an error to tell.
        let tolerate = match source {
            Source::Main => EvtQueryTolerateQueryErrors.0,
            _ => 0,
        };
        let flags = kind.0 | EvtQueryReverseDirection.0 | tolerate;
        // SAFETY: both texts live through the call.
        unsafe { EvtQuery(None, path, &HSTRING::from(query), flags) }
            .map(Handle)
            .map_err(text_of)
    }

    /// The next events of an answer, at most `room`.
    fn next(results: &Handle, room: usize) -> Result<Vec<Handle>, String> {
        let mut found = vec![0isize; room];
        let mut count = 0u32;
        // SAFETY: Windows fills at most as many as there is room for.
        match unsafe { EvtNext(results.0, &mut found, 10_000, 0, &mut count) } {
            Ok(()) => {}
            Err(error) if error.code() == ERROR_NO_MORE_ITEMS.to_hresult() => count = 0,
            Err(error) => return Err(text_of(error)),
        }
        found.truncate(count as usize);
        Ok(found
            .into_iter()
            .map(|event| Handle(EVT_HANDLE(event)))
            .collect())
    }

    /// The system values of an event, as long as `memory` lives.
    fn values<'a>(
        context: &Handle,
        event: &Handle,
        memory: &'a mut Vec<u64>,
    ) -> Result<&'a [EVT_VARIANT], String> {
        let (mut used, mut count) = (0u32, 0u32);
        for _ in 0..2 {
            let bytes = (memory.len() * 8) as u32;
            // SAFETY: the memory is `bytes` long and aligned for the values.
            let result = unsafe {
                EvtRender(
                    Some(context.0),
                    event.0,
                    EvtRenderEventValues.0,
                    bytes,
                    Some(memory.as_mut_ptr().cast()),
                    &mut used,
                    &mut count,
                )
            };
            match result {
                // SAFETY: Windows wrote `count` values at the start.
                Ok(()) => {
                    return Ok(unsafe {
                        std::slice::from_raw_parts(memory.as_ptr().cast(), count as usize)
                    });
                }
                Err(error) if used <= bytes => return Err(text_of(error)),
                Err(_) => memory.resize(used as usize / 8 + 1, 0),
            }
        }
        Err("event too long".into())
    }

    fn xml(event: &Handle) -> Option<String> {
        filled(|text, used| {
            let (bytes, memory) = match text {
                Some(text) => ((text.len() * 2) as u32, Some(text.as_mut_ptr().cast())),
                None => (0, None),
            };
            let mut count = 0u32;
            // SAFETY: the memory is `bytes` long.
            let result = unsafe {
                EvtRender(
                    None,
                    event.0,
                    EvtRenderEventXml.0,
                    bytes,
                    memory,
                    used,
                    &mut count,
                )
            };
            // This one counts bytes; the text needs units of two.
            unsafe { *used = (*used).div_ceil(2) };
            result
        })
    }

    /// The programs that write events, with the texts of their messages.
    #[derive(Default)]
    struct Publishers(HashMap<String, Option<Handle>>);

    impl Publishers {
        fn text(
            &mut self,
            source: &str,
            event: &Handle,
            what: EVT_FORMAT_MESSAGE_FLAGS,
        ) -> Option<String> {
            let publisher = self.0.entry(source.to_string()).or_insert_with(|| {
                // SAFETY: the name lives through the call.
                unsafe {
                    EvtOpenPublisherMetadata(None, &HSTRING::from(source), PCWSTR::null(), 0, 0)
                }
                .ok()
                .map(Handle)
            });
            let publisher = publisher.as_ref()?;
            let text = filled(|text, used| {
                // SAFETY: both handles are open, the text as long as it says.
                unsafe {
                    EvtFormatMessage(
                        Some(publisher.0),
                        Some(event.0),
                        0,
                        None,
                        what.0,
                        text,
                        used,
                    )
                }
            })?;
            Some(text.trim().to_string())
        }
    }

    const TICKS_1970: u64 = 116_444_736_000_000_000;

    /// The newest events that answer the question, at most `count`.
    pub fn read(source: &Source, query: &str, count: usize) -> Result<Vec<Event>, String> {
        let results = open(source, query)?;
        // SAFETY: a context for the values every event has.
        let context = unsafe { EvtCreateRenderContext(None, EvtRenderContextSystem.0) }
            .map(Handle)
            .map_err(text_of)?;
        let mut publishers = Publishers::default();
        let mut memory = vec![0u64; 512];
        let mut events = Vec::new();
        while events.len() < count {
            let found = next(&results, (count - events.len()).min(64))?;
            if found.is_empty() {
                break;
            }
            for handle in &found {
                let found = values(&context, handle, &mut memory)?;
                let value = |which: EVT_SYSTEM_PROPERTY_ID| {
                    found
                        .get(which.0 as usize)
                        .filter(|value| value.Type != EvtVarTypeNull.0 as u32)
                        .map(|value| value.Anonymous)
                };
                // SAFETY: each of these values always has the type read here
                // (Microsoft Learn, EVT_SYSTEM_PROPERTY_ID).
                let mut event = unsafe {
                    let text = |which| {
                        value(which)
                            .and_then(|value| value.StringVal.to_string().ok())
                            .unwrap_or_default()
                    };
                    Event {
                        log: text(EvtSystemChannel),
                        record: value(EvtSystemEventRecordId).map_or(0, |v| v.UInt64Val),
                        time: value(EvtSystemTimeCreated).map_or(0, |v| {
                            (v.FileTimeVal.saturating_sub(TICKS_1970) / 10_000) as i64
                        }),
                        level: value(EvtSystemLevel).map_or(0, |v| v.ByteVal),
                        source: text(EvtSystemProviderName),
                        id: value(EvtSystemEventID).map_or(0, |v| v.UInt16Val.into()),
                        computer: text(EvtSystemComputer),
                        process: value(EvtSystemProcessID).map_or(0, |v| v.UInt32Val),
                        thread: value(EvtSystemThreadID).map_or(0, |v| v.UInt32Val),
                        message: String::new(),
                    }
                };
                event.message = publishers
                    .text(&event.source, handle, EvtFormatMessageEvent)
                    .filter(|text| !text.is_empty())
                    .unwrap_or_else(|| event_data(&xml(handle).unwrap_or_default()).join("\n"));
                events.push(event);
            }
        }
        Ok(events)
    }

    /// What only an open event shows.
    pub fn detail(source: &Source, event: &Event) -> Result<EventDetail, String> {
        // The two logs together number their events apart.
        let source = match source {
            Source::Main => &Source::Log(event.log.clone()),
            other => other,
        };
        let query = format!("*[System[(EventRecordID={})]]", event.record);
        let results = open(source, &query)?;
        let found = next(&results, 1)?;
        let handle = found.first().ok_or("the event is no longer in the log")?;
        let mut publishers = Publishers::default();
        let mut text = |what| {
            publishers
                .text(&event.source, handle, what)
                .unwrap_or_default()
        };
        // SAFETY: a context for the values every event has.
        let context = unsafe { EvtCreateRenderContext(None, EvtRenderContextSystem.0) }
            .map(Handle)
            .map_err(text_of)?;
        let mut memory = vec![0u64; 512];
        let user = values(&context, handle, &mut memory)?
            .get(EvtSystemUserID.0 as usize)
            .filter(|value| value.Type == EvtVarTypeSid.0 as u32)
            // SAFETY: of that type, and `memory` is still here.
            .and_then(|value| account(unsafe { value.Anonymous.SidVal }))
            .unwrap_or_default();
        Ok(EventDetail {
            user,
            task: text(EvtFormatMessageTask),
            opcode: text(EvtFormatMessageOpcode),
            keywords: text(EvtFormatMessageKeyword),
            xml: xml(handle).unwrap_or_default(),
        })
    }

    /// `NT AUTHORITY\SYSTEM`, from an account's number.
    fn account(sid: PSID) -> Option<String> {
        let (mut name, mut domain) = ([0u16; 256], [0u16; 256]);
        let (mut name_len, mut domain_len) = (256u32, 256u32);
        let mut kind = SID_NAME_USE::default();
        // SAFETY: both texts are as long as said.
        unsafe {
            LookupAccountSidW(
                None,
                sid,
                Some(PWSTR(name.as_mut_ptr())),
                &mut name_len,
                Some(PWSTR(domain.as_mut_ptr())),
                &mut domain_len,
                &mut kind,
            )
        }
        .ok()?;
        let text = |text: &[u16], len: u32| String::from_utf16_lossy(&text[..len as usize]);
        let (name, domain) = (text(&name, name_len), text(&domain, domain_len));
        Some(if domain.is_empty() {
            name
        } else {
            format!(r"{domain}\{name}")
        })
    }

    /// A number a log or its settings have.
    fn number(
        read: impl Fn(u32, *mut EVT_VARIANT, *mut u32) -> windows::core::Result<()>,
    ) -> Option<u64> {
        // Room for the values that come with a text behind.
        let mut memory = [EVT_VARIANT::default(); 32];
        let mut used = 0u32;
        read(size_of_val(&memory) as u32, memory.as_mut_ptr(), &mut used).ok()?;
        let value = memory[0];
        // SAFETY: each number is read as the type Windows says it has.
        unsafe {
            match EVT_VARIANT_TYPE(value.Type as i32) {
                kind if kind == EvtVarTypeBoolean => {
                    Some(value.Anonymous.BooleanVal.as_bool().into())
                }
                kind if kind == EvtVarTypeUInt32 => Some(value.Anonymous.UInt32Val.into()),
                kind if kind == EvtVarTypeUInt64 => Some(value.Anonymous.UInt64Val),
                _ => None,
            }
        }
    }

    fn config(name: &str) -> Result<Handle, String> {
        // SAFETY: the name lives through the call.
        unsafe { EvtOpenChannelConfig(None, &HSTRING::from(name), 0) }
            .map(Handle)
            .map_err(text_of)
    }

    fn setting(config: &Handle, which: EVT_CHANNEL_CONFIG_PROPERTY_ID) -> Option<u64> {
        // SAFETY: the memory is as long as `number` says.
        number(|size, memory, used| unsafe {
            EvtGetChannelConfigProperty(config.0, which, 0, size, Some(memory), used)
        })
    }

    /// A log's settings and size; none when it isn't on this PC.
    pub fn log_info(name: &str) -> Option<LogInfo> {
        let config = config(name).ok()?;
        // SAFETY: the name lives through the call.
        let log =
            unsafe { EvtOpenLog(None, &HSTRING::from(name), EvtOpenChannelPath.0) }.map(Handle);
        let of_log = |which| {
            let log = log.as_ref().ok()?;
            // SAFETY: the memory is as long as `number` says.
            number(|size, memory, used| unsafe {
                EvtGetLogInfo(log.0, which, size, Some(memory), used)
            })
        };
        Some(LogInfo {
            enabled: setting(&config, EvtChannelConfigEnabled) == Some(1),
            classic: setting(&config, EvtChannelConfigClassicEventlog) == Some(1),
            max_bytes: setting(&config, EvtChannelLoggingConfigMaxSize).unwrap_or(0),
            records: of_log(EvtLogNumberOfLogRecords),
            bytes: of_log(EvtLogFileSize),
            name: name.to_string(),
        })
    }

    /// Every log of this PC, by name.
    pub fn logs() -> Result<Vec<LogInfo>, String> {
        // SAFETY: a plain list of this PC's logs.
        let list = unsafe { EvtOpenChannelEnum(None, 0) }
            .map(Handle)
            .map_err(text_of)?;
        let mut found = Vec::new();
        let mut name = [0u16; 512];
        loop {
            let mut used = 0u32;
            // SAFETY: the name is as long as said.
            match unsafe { EvtNextChannelPath(list.0, Some(&mut name), &mut used) } {
                Ok(()) => {
                    let end = (used as usize).saturating_sub(1).min(name.len());
                    found.extend(log_info(&String::from_utf16_lossy(&name[..end])));
                }
                Err(error) if error.code() == ERROR_NO_MORE_ITEMS.to_hresult() => break,
                Err(error) => return Err(text_of(error)),
            }
        }
        found.sort_by_key(|log| log.name.to_lowercase());
        Ok(found)
    }

    /// Writes the events that answer the question in a new `.evtx` file.
    pub fn export(source: &Source, query: &str, file: &Path) -> Result<(), String> {
        let (path, query, kind) = match source {
            Source::Main => (None, main_query(query), EvtExportLogChannelPath),
            Source::Log(name) => (Some(name), query.to_string(), EvtExportLogChannelPath),
            Source::File(from) => (Some(from), query.to_string(), EvtExportLogFilePath),
        };
        let path = path.map(HSTRING::from);
        let path = path
            .as_ref()
            .map_or(PCWSTR::null(), |path| PCWSTR(path.as_ptr()));
        // SAFETY: the texts live through the call.
        unsafe {
            EvtExportLog(
                None,
                path,
                &HSTRING::from(query),
                &HSTRING::from(file.as_os_str()),
                kind.0 | EvtExportLogTolerateQueryErrors.0,
            )
        }
        .map_err(text_of)
    }

    /// Only a log this PC has; never the security one, which says who did
    /// what on the PC.
    pub(super) fn may_change(name: &str) -> Result<Handle, String> {
        if name.eq_ignore_ascii_case(SECURITY) {
            return Err("the security log is only read".into());
        }
        config(name)
    }

    /// Empties a log, its events first copied to `copy`.
    pub fn clear(name: &str, copy: &Path) -> Result<(), String> {
        may_change(name)?;
        // SAFETY: both texts live through the call.
        unsafe {
            EvtClearLog(
                None,
                &HSTRING::from(name),
                &HSTRING::from(copy.as_os_str()),
                0,
            )
        }
        .map_err(text_of)
    }

    /// Writes what is different from now. Windows' own five stay on.
    pub(super) fn write_log(name: &str, to: &super::LogSettings) -> Result<(), String> {
        let config = may_change(name)?;
        let write = |which, value, kind: EVT_VARIANT_TYPE| {
            let value = EVT_VARIANT {
                Anonymous: value,
                Count: 0,
                Type: kind.0 as u32,
            };
            // SAFETY: the value has the type this setting wants.
            unsafe { EvtSetChannelConfigProperty(config.0, which, 0, &value) }.map_err(text_of)
        };
        if setting(&config, EvtChannelConfigEnabled) != Some(to.on.into()) {
            if setting(&config, EvtChannelConfigClassicEventlog) == Some(1) {
                return Err("this log stays on".into());
            }
            let on = EVT_VARIANT_0 {
                BooleanVal: to.on.into(),
            };
            write(EvtChannelConfigEnabled, on, EvtVarTypeBoolean)?;
        }
        if setting(&config, EvtChannelLoggingConfigMaxSize) != Some(to.max_bytes) {
            let size = EVT_VARIANT_0 {
                UInt64Val: to.max_bytes,
            };
            write(EvtChannelLoggingConfigMaxSize, size, EvtVarTypeUInt64)?;
        }
        // SAFETY: an open configuration of this log.
        unsafe { EvtSaveChannelConfig(config.0, 0) }.map_err(text_of)
    }

    // ------------------------------------------------------------ Reliability

    /// Runs `row` on every answer of a WMI question. `place`: where WMI
    /// keeps the classes asked about.
    fn ask(
        place: &str,
        question: &str,
        mut row: impl FnMut(&IWbemClassObject),
    ) -> Result<(), String> {
        let _com = Com::start();
        // SAFETY: plain COM calls; every object is released when dropped.
        unsafe {
            let locator: IWbemLocator =
                CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER).map_err(text_of)?;
            let empty = BSTR::new();
            let services = locator
                .ConnectServer(&BSTR::from(place), &empty, &empty, &empty, 0, &empty, None)
                .map_err(text_of)?;
            // The numbers are Windows' "default" authentication (WinNT, none).
            CoSetProxyBlanket(
                &services,
                10,
                0,
                None,
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            )
            .map_err(text_of)?;
            let answers = services
                .ExecQuery(
                    &BSTR::from("WQL"),
                    &BSTR::from(question),
                    WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                    None,
                )
                .map_err(text_of)?;
            loop {
                let mut found = [None];
                let mut count = 0u32;
                answers
                    .Next(30_000, &mut found, &mut count)
                    .ok()
                    .map_err(text_of)?;
                match &found[0] {
                    Some(found) if count == 1 => row(found),
                    _ => return Ok(()),
                }
            }
        }
    }

    fn field(row: &IWbemClassObject, name: &str) -> VARIANT {
        let mut value = VARIANT::default();
        // SAFETY: Windows fills the value; a missing one stays empty.
        let _ = unsafe { row.Get(&HSTRING::from(name), 0, &mut value, None, None) };
        value
    }

    fn text(row: &IWbemClassObject, name: &str) -> String {
        let value = field(row, name);
        // SAFETY: read as a text only when it is one.
        unsafe {
            let inner = &value.Anonymous.Anonymous;
            if inner.vt == VT_BSTR {
                inner.Anonymous.bstrVal.to_string()
            } else {
                String::new()
            }
        }
    }

    /// The fourth text of a list: Windows Installer's outcome.
    fn outcome(row: &IWbemClassObject) -> String {
        let value = field(row, "InsertionStrings");
        let mut text = BSTR::new();
        // SAFETY: read as a list of texts only when it is one; Windows checks
        // the position and copies the text.
        unsafe {
            let inner = &value.Anonymous.Anonymous;
            if inner.vt.0 == VT_ARRAY.0 | VT_BSTR.0 {
                let list: *mut SAFEARRAY = inner.Anonymous.parray;
                let _ = SafeArrayGetElement(list, &3i32, (&raw mut text).cast());
            }
        }
        text.to_string()
    }

    /// The PC's drives, and whether each says it is healthy.
    pub fn physical_disks() -> Result<Vec<DriveHealth>, String> {
        let disks = disks()?.into_iter().map(|disk| DriveHealth {
            name: disk.name,
            healthy: disk.healthy,
        });
        Ok(disks.collect())
    }

    const STORAGE: &str = r"ROOT\Microsoft\Windows\Storage";

    /// The PC's drives, with what Windows knows of each.
    pub fn disks() -> Result<Vec<DiskWear>, String> {
        const HEALTHY: i32 = 0;
        const WARNING: i32 = 1;
        const UNHEALTHY: i32 = 2;
        const DISK: i32 = 3;
        const SSD: i32 = 4;
        let mut found = Vec::new();
        ask(
            STORAGE,
            "SELECT DeviceId, FriendlyName, HealthStatus, MediaType FROM MSFT_PhysicalDisk",
            |row| {
                let healthy = match i32::try_from(&field(row, "HealthStatus")) {
                    Ok(HEALTHY) => Some(true),
                    Ok(WARNING | UNHEALTHY) => Some(false),
                    _ => None,
                };
                let ssd = match i32::try_from(&field(row, "MediaType")) {
                    Ok(SSD) => Some(true),
                    Ok(DISK) => Some(false),
                    _ => None,
                };
                found.push(DiskWear {
                    number: text(row, "DeviceId").parse().unwrap_or(u32::MAX),
                    name: text(row, "FriendlyName").trim().to_string(),
                    ssd,
                    healthy,
                    ..DiskWear::default()
                });
            },
        )?;
        found.sort_by_key(|disk| disk.number);
        Ok(found)
    }

    /// What the drives count of themselves, for the administrator only.
    pub fn disk_counters() -> Result<Vec<DiskWear>, String> {
        let mut found = Vec::new();
        ask(
            STORAGE,
            "SELECT DeviceId, Wear, PowerOnHours, Temperature, StartStopCycleCount, \
             ReadErrorsUncorrected FROM MSFT_StorageReliabilityCounter",
            |row| {
                // A 64-bit number comes as a text, the others as they are.
                let number = |name: &str| {
                    let value = i32::try_from(&field(row, name)).ok();
                    let value = value.and_then(|value| u64::try_from(value).ok());
                    value.or_else(|| text(row, name).parse().ok())
                };
                found.push(DiskWear {
                    number: text(row, "DeviceId").parse().unwrap_or(u32::MAX),
                    used: number("Wear").and_then(|wear| u8::try_from(wear).ok()),
                    hours: number("PowerOnHours").filter(|hours| *hours > 0),
                    degrees: number("Temperature")
                        .filter(|degrees| *degrees > 0)
                        .map(|degrees| degrees as f64),
                    starts: number("StartStopCycleCount").filter(|starts| *starts > 0),
                    errors: number("ReadErrorsUncorrected"),
                    ..DiskWear::default()
                });
            },
        )?;
        Ok(found)
    }

    /// Windows' reliability history: about a year at most.
    pub fn reliability() -> Result<Reliability, String> {
        let mut found = Reliability::default();
        ask(
            r"ROOT\CIMV2",
            "SELECT TimeGenerated, SystemStabilityIndex FROM Win32_ReliabilityStabilityMetrics",
            |row| {
                let index = f64::try_from(&field(row, "SystemStabilityIndex"));
                if let (Some(time), Ok(index)) = (wmi_time(&text(row, "TimeGenerated")), index) {
                    found.index.push((time, index));
                }
            },
        )?;
        ask(
            r"ROOT\CIMV2",
            "SELECT TimeGenerated, SourceName, EventIdentifier, ProductName, Message, \
             InsertionStrings FROM Win32_ReliabilityRecords",
            |row| {
                let Some(time) = wmi_time(&text(row, "TimeGenerated")) else {
                    return;
                };
                let source = text(row, "SourceName");
                // The low half is the number people know.
                let id = i32::try_from(&field(row, "EventIdentifier")).unwrap_or(0) as u32 & 0xFFFF;
                found.records.push(Record {
                    time,
                    kind: Kind::of(&source, id, &outcome(row)),
                    source,
                    id,
                    product: text(row, "ProductName"),
                    message: text(row, "Message").trim().to_string(),
                });
            },
        )?;
        found
            .records
            .sort_by_key(|record| std::cmp::Reverse(record.time));
        Ok(found)
    }
}

#[cfg(all(test, windows))]
mod tests {
    use afla_core::events::{Period, Source, query};

    use super::*;

    /// Read-only: the logs everyone can read answer, newest first.
    #[test]
    fn reads_the_main_logs() {
        let question = query([true; 5], Period::All, "").unwrap();
        for source in [Source::Main, Source::Log("Application".into())] {
            let events = read(&source, &question, 20).unwrap();
            assert!(events.len() <= 20);
            // In the order they were written: Windows itself writes some with an
            // earlier time than the one before.
            assert!(
                events
                    .windows(2)
                    .all(|pair| { pair[0].log != pair[1].log || pair[0].record > pair[1].record })
            );
            if let Some(event) = events.first() {
                assert!(event.record > 0 && !event.source.is_empty());
                assert!(detail(&source, event).unwrap().xml.starts_with("<Event"));
            }
        }
        assert!(read(&Source::Log("no such log".into()), &question, 1).is_err());
    }

    #[test]
    fn copies_stay_in_their_folder() {
        let path = copy_path(std::path::Path::new("kit"), r"..\..\a/b Microsoft-X", 5);
        assert_eq!(
            path.parent().unwrap(),
            std::path::Path::new("kit").join(COPIES)
        );
        assert_eq!(path.file_name().unwrap(), "------a-b-Microsoft-X-5.evtx");
    }

    /// Nothing is changed: each is refused before Windows is asked.
    #[test]
    fn the_security_log_and_unknown_ones_are_not_changed() {
        let nowhere = std::path::Path::new("nowhere.evtx");
        assert!(clear("security", nowhere).is_err());
        assert!(clear("no such log", nowhere).is_err());
        let kit = std::env::temp_dir().join("afla-no-kit");
        assert!(set_log(&kit, "Security", None, Some(1 << 20)).is_err());
        assert!(set_log(&kit, "no such log", Some(true), None).is_err());
    }

    /// Read-only, by hand: how long it takes on this PC; counts only.
    #[test]
    #[ignore = "reads all of this PC's history"]
    fn what_this_pc_has() {
        let since = std::time::Instant::now();
        let lap = |what: &str| println!("{what}: {:?}", since.elapsed());
        let found = reliability().unwrap();
        lap("reliability");
        println!(
            "{} hours, {} records",
            found.index.len(),
            found.records.len()
        );
        for kind in afla_core::events::Kind::ALL {
            let count = found.records.iter().filter(|r| r.kind == kind).count();
            println!("{kind:?}: {count}");
        }
        let logs = logs().unwrap();
        lap("logs");
        let full = logs.iter().filter(|log| log.records > Some(0)).count();
        println!("{} logs, {full} with events", logs.len());
        let question = query([true; 5], Period::All, "").unwrap();
        let events = read(&Source::Main, &question, 500).unwrap();
        lap("500 events");
        let empty = events.iter().filter(|e| e.message.is_empty()).count();
        println!("{} events, {empty} without a text", events.len());
        let file = std::env::temp_dir().join(format!("afla-events-{}.evtx", std::process::id()));
        export(&Source::Main, &question, &file).unwrap();
        lap("export");
        let source = Source::File(file.display().to_string());
        println!("{} from the file", read(&source, "*", 50).unwrap().len());
        std::fs::remove_file(&file).unwrap();
    }
}
