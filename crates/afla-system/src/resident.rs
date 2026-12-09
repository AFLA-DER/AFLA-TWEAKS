//! PROTOTYPE (block 3 of the 0.2 plan): the resident process of TRD §3 and its pipe (TRD §5).
//!
//! The resident has no window and no GPUI: it waits on a named pipe and answers one
//! JSON line per request. The pipe's DACL lets in only the user's SID and SYSTEM, and
//! the resident hangs up on any client whose program is not its own file.
//! Only the commands needed to measure the cost of the split exist: `hello`, `ping`,
//! `stats` and `quit`.
//!
//! Until the notification area icon exists (block 8), the resident serves one
//! window and exits when that window's connection closes: so a closed or crashed
//! window never leaves an invisible resident behind, elevated in Pro.

use crate::admin_tweaks::{AdminError, AdminTweaks, admin_tweak};
use afla_core::cleanup::{CleanupItem, CleanupReport};
use std::io::{BufRead, BufReader, Write};
use std::time::{Duration, Instant};

pub use serde_json;

/// Exit code when the SID given with `--user-sid` is not the resident's own (TRD §4.2).
pub const WRONG_USER: i32 = 3;

/// The copy started by `open_window_test`: writes [`report_path`] and exits.
pub const REPORT_ARG: &str = "--elevation-report";

/// Where that copy writes "admin=<bool> sid=<sid> pid=<pid>".
pub fn report_path() -> std::path::PathBuf {
    std::env::temp_dir().join("afla-elevation-report.txt")
}

/// Writes this process's rights to [`report_path`].
pub fn write_report() -> i32 {
    let text = format!(
        "admin={} sid={} pid={}",
        imp::is_elevated(),
        imp::current_sid().unwrap_or_default(),
        std::process::id()
    );
    i32::from(std::fs::write(report_path(), text).is_err())
}

/// The pipe of one resident of one user.
pub fn pipe_name(sid: &str, token: &str) -> String {
    format!(r"\\.\pipe\AFLA-TWEAKS-{sid}-{token}")
}

/// One answer to one request, as the line the resident writes.
fn answer(id: u64, request: &str, admin: &mut AdminTweaks) -> (String, bool) {
    let request = serde_json::from_str::<serde_json::Value>(request).unwrap_or_default();
    let kind = request.get("kind").and_then(|k| k.as_str());
    // Only ids of the common catalog that need the administrator: never a key
    // or value from the message (TRD §5.2).
    let tweak = request
        .get("tweak_id")
        .and_then(|t| t.as_str())
        .unwrap_or_default();
    let (body, quit) = match kind {
        Some(kind @ ("tweak_state" | "apply_tweak" | "restore_tweak")) => {
            let result = match kind {
                "apply_tweak" => {
                    let flag =
                        |name: &str| request.get(name).and_then(|w| w.as_bool()).unwrap_or(false);
                    // The user chose "Turn it on and continue" (PRD §6.6).
                    if flag("enable_protection") && admin_tweak(tweak).is_some() {
                        crate::recovery::enable_system_protection()
                            .map_err(AdminError::Failed)
                            .and_then(|()| match admin.apply(tweak, false) {
                                // Still off after turning it on: no second notice.
                                Err(AdminError::ProtectionOff) => Err(AdminError::Failed(
                                    "System Protection could not be turned on".into(),
                                )),
                                other => other,
                            })
                    } else {
                        admin.apply(tweak, flag("without_restore_point"))
                    }
                }
                "restore_tweak" => admin.restore(tweak),
                _ => Ok(()),
            };
            match result.and_then(|()| admin.state(tweak)) {
                Ok(applied) => (serde_json::json!({ "ok": true, "applied": applied }), false),
                Err(error) => (
                    serde_json::json!({ "ok": false, "err": error.code() }),
                    false,
                ),
            }
        }
        // Only names of the items that need the administrator: never a path
        // (TRD §5.2).
        Some(kind @ ("cleanup_scan" | "cleanup_run")) => {
            let items: Vec<CleanupItem> = request
                .get("items")
                .and_then(|items| items.as_array())
                .into_iter()
                .flatten()
                .filter_map(|key| CleanupItem::from_key(key.as_str()?))
                .filter(|item| item.needs_admin())
                .collect();
            let body = if kind == "cleanup_scan" {
                let sweeps: serde_json::Map<String, serde_json::Value> = items
                    .iter()
                    .map(|item| {
                        let sweep = crate::cleanup::scan(*item);
                        (item.key().to_string(), serde_json::json!(sweep))
                    })
                    .collect();
                serde_json::json!({ "ok": true, "sweeps": sweeps })
            } else {
                let mut report = CleanupReport::default();
                for item in items {
                    crate::cleanup::run(item, &mut report);
                }
                serde_json::json!({ "ok": true, "report": report })
            };
            (body, false)
        }
        // Only instance IDs, and only those that are phantoms when it runs
        // (`devices::remove` lists them again).
        Some("devices_remove") => {
            let ids: Vec<String> = request
                .get("ids")
                .and_then(|ids| ids.as_array())
                .into_iter()
                .flatten()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect();
            let (removed, failed) = crate::devices::remove(&ids);
            (
                serde_json::json!({ "ok": true, "removed": removed, "failed": failed }),
                false,
            )
        }
        Some("hello") => (
            serde_json::json!({
                "ok": true,
                "version": env!("CARGO_PKG_VERSION"),
                "sid": imp::current_sid().unwrap_or_default(),
                "admin": imp::is_elevated(),
                "pid": std::process::id(),
            }),
            false,
        ),
        Some("ping") => (serde_json::json!({ "ok": true }), false),
        Some("stats") => (imp::stats(), false),
        // Starts this program without the administrator, through the desktop shell
        // (TRD §3.3); the copy writes its own rights to a file and exits.
        Some("open_window_test") => (
            match imp::launch_unelevated(REPORT_ARG) {
                Ok(()) => serde_json::json!({ "ok": true }),
                Err(error) => serde_json::json!({ "ok": false, "err": error }),
            },
            false,
        ),
        Some("quit") => (serde_json::json!({ "ok": true }), true),
        _ => (
            serde_json::json!({ "ok": false, "err": "unknown_command" }),
            false,
        ),
    };
    (finish(body, id), quit)
}

fn finish(mut body: serde_json::Value, id: u64) -> String {
    body["v"] = 1.into();
    body["id"] = id.into();
    body.to_string()
}

/// Runs the resident until `quit` or until its window goes away. Returns the
/// process exit code.
pub fn serve(user_sid: &str, token: &str, parent: u32) -> i32 {
    let Ok(own) = imp::current_sid() else {
        return 1;
    };
    if !own.eq_ignore_ascii_case(user_sid) {
        return WRONG_USER;
    }
    if !valid_token(token) {
        return 1;
    }
    // The window that started it goes away (even while Windows' request is
    // still open, before any connection): the resident goes too.
    imp::exit_with(parent);
    // Nobody connects in time: the window gave up on this resident.
    let connected = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = connected.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_CLIENT_WITHIN);
        if !seen.load(std::sync::atomic::Ordering::Relaxed) {
            std::process::exit(0);
        }
    });
    let Ok(pipe) = imp::accept(&own, token) else {
        return 2;
    };
    connected.store(true, std::sync::atomic::Ordering::Relaxed);
    let mut reader = BufReader::new(&pipe);
    let mut writer = &pipe;
    let mut line = String::new();
    let mut id = 0u64;
    let mut admin = AdminTweaks::new(&own, crate::recovery::kit_dir());
    while reader.read_line(&mut line).is_ok_and(|read| read > 0) {
        id += 1;
        let (reply, quit) = answer(id, line.trim_end(), &mut admin);
        line.clear();
        if writeln!(writer, "{reply}").is_err() || quit {
            break;
        }
    }
    // `quit`, or the window went away (closed or crashed).
    0
}

/// Why a resident could not be started.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StartError {
    /// The user answered "No" to Windows' request for the administrator.
    Cancelled,
    /// The resident runs as another account than the window (TRD §4.2): a
    /// standard account where someone typed an administrator's password.
    WrongUser,
    /// Anything else, with the technical message.
    Failed(String),
}

/// A resident just started, connected and checked.
pub struct Started {
    pub client: Client,
    pub pid: u32,
    pub admin: bool,
}

/// How long a started resident has to answer, counted after Windows' request
/// for the administrator has been answered.
const ANSWER_WITHIN: Duration = Duration::from_secs(10);

/// A resident nobody connects to within this time exits by itself.
const FIRST_CLIENT_WITHIN: Duration = Duration::from_secs(30);

/// A new random part for a pipe's name: each resident gets its own pipe, so a
/// program that knows the user's SID can't create the pipe first and wait.
pub fn new_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    let part = || {
        let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
        hasher.write_u128(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |time| time.as_nanos()),
        );
        hasher.finish()
    };
    format!("{:016x}{:016x}", part(), part())
}

fn valid_token(token: &str) -> bool {
    token.len() == 32 && token.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// The arguments that start a resident for this window.
pub fn resident_args(sid: &str, token: &str) -> String {
    format!(
        "--resident --user-sid {sid} --pipe {token} --parent-pid {}",
        std::process::id()
    )
}

/// Starts a resident for this user (as administrator if asked: Windows asks
/// the user) and waits for its `hello`. Blocks: never call it on the UI thread.
pub fn start(sid: &str, admin: bool) -> Result<Started, StartError> {
    let token = new_token();
    let process = imp::launch(&resident_args(sid, &token), admin)?;
    let pid = process.pid();
    let since = Instant::now();
    loop {
        if let Some(code) = process.exit_code() {
            return Err(if code == WRONG_USER as u32 {
                StartError::WrongUser
            } else {
                StartError::Failed(format!("resident exited with code {code}"))
            });
        }
        if let Ok(mut client) = Client::connect(sid, &token)
            && let Ok(hello) = client.request("hello")
            // Only the resident just started counts.
            && hello["pid"].as_u64() == Some(u64::from(pid))
        {
            if hello["version"].as_str() != Some(env!("CARGO_PKG_VERSION")) {
                let _ = client.request("quit");
                return Err(StartError::Failed("resident of another version".into()));
            }
            let admin = hello["admin"].as_bool() == Some(true);
            return Ok(Started { client, pid, admin });
        }
        if since.elapsed() > ANSWER_WITHIN {
            return Err(StartError::Failed(format!(
                "no answer in {} s",
                ANSWER_WITHIN.as_secs()
            )));
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The longest wait for the resident's answer to one request. Past it the
/// request fails as `TimedOut` and the connection must be dropped: a late
/// answer would be read as the answer to the next request.
pub const REPLY_WITHIN: Duration = Duration::from_secs(10);

/// The window's side of the pipe.
pub struct Client {
    pipe: std::fs::File,
    /// Bytes read past the end of the last answer.
    pending: Vec<u8>,
}

impl Client {
    /// Connects to the user's resident; fails at once if it is not there, or if
    /// the program on the other side is not this same file.
    pub fn connect(sid: &str, token: &str) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(pipe_name(sid, token))?;
        if !imp::server_is_us(&file) {
            return Err(std::io::Error::other("pipe served by another program"));
        }
        Ok(Self {
            pipe: file,
            pending: Vec::new(),
        })
    }

    /// Sends one request and waits for its answer, at most `REPLY_WITHIN`.
    pub fn request(&mut self, kind: &str) -> std::io::Result<serde_json::Value> {
        self.request_with(kind, serde_json::json!({}))
    }

    /// Sends one request with extra fields (such as `tweak_id`) and waits for
    /// its answer, at most `REPLY_WITHIN`.
    pub fn request_with(
        &mut self,
        kind: &str,
        fields: serde_json::Value,
    ) -> std::io::Result<serde_json::Value> {
        self.request_within(kind, fields, REPLY_WITHIN)
    }

    /// Like `request_with`, with its own longest wait: a tweak may first make
    /// a restore point, which takes Windows tens of seconds.
    pub fn request_within(
        &mut self,
        kind: &str,
        mut fields: serde_json::Value,
        within: Duration,
    ) -> std::io::Result<serde_json::Value> {
        fields["v"] = 1.into();
        fields["kind"] = kind.into();
        let line = fields.to_string();
        writeln!(self.pipe, "{line}")?;
        let reply = self.read_reply(within)?;
        serde_json::from_slice(&reply).map_err(std::io::Error::other)
    }

    /// Reads one line. A blocking read could wait forever on a stuck
    /// resident, so it reads only the bytes already there, checking every 2 ms.
    fn read_reply(&mut self, within: Duration) -> std::io::Result<Vec<u8>> {
        use std::io::Read;
        let since = Instant::now();
        loop {
            if let Some(end) = self.pending.iter().position(|&b| b == b'\n') {
                let rest = self.pending.split_off(end + 1);
                return Ok(std::mem::replace(&mut self.pending, rest));
            }
            let waiting = imp::bytes_waiting(&self.pipe)? as usize;
            if waiting > 0 {
                let start = self.pending.len();
                self.pending.resize(start + waiting, 0);
                let read = self.pipe.read(&mut self.pending[start..])?;
                self.pending.truncate(start + read);
                continue;
            }
            if since.elapsed() > within {
                return Err(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!("no answer within {} s", within.as_secs()),
                ));
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

pub use imp::{current_sid, is_admin_account, is_elevated, launch};

#[cfg(windows)]
mod imp {
    use std::fs::File;
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_CANCELLED, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree, STILL_ACTIVE,
    };
    use windows::Win32::Security::Authorization::{
        ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        SDDL_REVISION_1,
    };
    use windows::Win32::Security::{
        GetTokenInformation, PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES, TOKEN_ELEVATION,
        TOKEN_QUERY, TOKEN_USER, TokenElevation, TokenUser,
    };
    use windows::Win32::Storage::FileSystem::PIPE_ACCESS_DUPLEX;
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, GetNamedPipeClientProcessId,
        GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
        PIPE_TYPE_BYTE, PIPE_WAIT, PeekNamedPipe,
    };
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetExitCodeProcess, GetProcessHandleCount, GetProcessId,
        GetProcessTimes, OpenProcess, OpenProcessToken, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    fn token_info<T>(
        class: windows::Win32::Security::TOKEN_INFORMATION_CLASS,
    ) -> Result<Vec<u8>, String> {
        // SAFETY: the token handle is closed below; the buffer is sized by the first call.
        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token)
                .map_err(|error| error.to_string())?;
            let mut needed = 0u32;
            let _ = GetTokenInformation(token, class, None, 0, &mut needed);
            let mut buffer = vec![0u8; (needed as usize).max(std::mem::size_of::<T>())];
            let result = GetTokenInformation(
                token,
                class,
                Some(buffer.as_mut_ptr().cast()),
                buffer.len() as u32,
                &mut needed,
            );
            let _ = CloseHandle(token);
            result.map_err(|error| error.to_string())?;
            Ok(buffer)
        }
    }

    /// The SID of the account this process runs as, as text (S-1-5-21-...).
    pub fn current_sid() -> Result<String, String> {
        let buffer = token_info::<TOKEN_USER>(TokenUser)?;
        // SAFETY: the buffer holds a TOKEN_USER; the string is freed with LocalFree.
        unsafe {
            let user = &*(buffer.as_ptr() as *const TOKEN_USER);
            let mut text = PWSTR::null();
            ConvertSidToStringSidW(user.User.Sid, &mut text).map_err(|error| error.to_string())?;
            let sid = text.to_string().map_err(|error| error.to_string());
            let _ = LocalFree(Some(HLOCAL(text.0.cast())));
            sid
        }
    }

    /// Whether this account can get the administrator's rights for itself (TRD
    /// §4.1): an administrator with UAC, or already elevated. A standard account
    /// would get them only with another account's password: never asked.
    pub fn is_admin_account() -> bool {
        use windows::Win32::Security::{
            CheckTokenMembership, CreateWellKnownSid, PSID, TOKEN_ELEVATION_TYPE,
            TokenElevationType, TokenElevationTypeDefault, WinBuiltinAdministratorsSid,
        };
        let kind = token_info::<TOKEN_ELEVATION_TYPE>(TokenElevationType)
            // SAFETY: the buffer holds a TOKEN_ELEVATION_TYPE.
            .map(|buffer| unsafe {
                std::ptr::read_unaligned(buffer.as_ptr() as *const TOKEN_ELEVATION_TYPE)
            });
        match kind {
            Ok(kind) if kind != TokenElevationTypeDefault => true,
            // No split token: UAC off, or the built-in Administrator. Membership decides.
            _ => {
                let mut sid = [0u8; 68];
                let mut size = sid.len() as u32;
                let psid = PSID(sid.as_mut_ptr().cast());
                let mut member = false.into();
                // SAFETY: the SID buffer is sized for any well-known SID.
                unsafe {
                    CreateWellKnownSid(WinBuiltinAdministratorsSid, None, Some(psid), &mut size)
                        .is_ok()
                        && CheckTokenMembership(None, psid, &mut member).is_ok()
                        && member.as_bool()
                }
            }
        }
    }

    /// Whether this process has the administrator's rights.
    pub fn is_elevated() -> bool {
        token_info::<TOKEN_ELEVATION>(TokenElevation)
            // SAFETY: the buffer holds a TOKEN_ELEVATION.
            .map(|buffer| unsafe {
                std::ptr::read_unaligned(buffer.as_ptr() as *const TOKEN_ELEVATION).TokenIsElevated
                    != 0
            })
            .unwrap_or(false)
    }

    fn image_of(pid: u32) -> Option<String> {
        // SAFETY: the process handle is closed before returning.
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 1024];
            let mut size = buffer.len() as u32;
            let result = QueryFullProcessImageNameW(
                process,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut size,
            );
            let _ = CloseHandle(process);
            result.ok()?;
            Some(String::from_utf16_lossy(&buffer[..size as usize]))
        }
    }

    fn is_own_image(pid: u32) -> bool {
        let Ok(own) = std::env::current_exe() else {
            return false;
        };
        image_of(pid).is_some_and(|image| image.eq_ignore_ascii_case(&own.to_string_lossy()))
    }

    /// Whether the process serving this pipe is this same program file.
    /// Bytes waiting to be read on the pipe, without waiting for any.
    pub fn bytes_waiting(pipe: &File) -> std::io::Result<u32> {
        use std::os::windows::io::AsRawHandle;
        let mut available = 0u32;
        // SAFETY: the handle belongs to `pipe`, alive for the call; no buffer is read.
        unsafe {
            PeekNamedPipe(
                HANDLE(pipe.as_raw_handle()),
                None,
                0,
                None,
                Some(&mut available),
                None,
            )
        }
        .map_err(std::io::Error::other)?;
        Ok(available)
    }

    pub fn server_is_us(pipe: &File) -> bool {
        use std::os::windows::io::AsRawHandle;
        let mut pid = 0u32;
        // SAFETY: the handle belongs to `pipe`, alive for the call.
        let known = unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid) };
        known.is_ok() && is_own_image(pid)
    }

    /// Waits for the next client on the user's pipe. Hangs up on any client whose
    /// program is not this same file, and waits again.
    pub fn accept(sid: &str, token: &str) -> Result<File, String> {
        use windows::Win32::Storage::FileSystem::FILE_FLAG_FIRST_PIPE_INSTANCE;
        // Full access for the user and SYSTEM only; P: no inherited entries.
        // Medium integrity label: an elevated resident's pipe would otherwise be
        // labeled High, and the window (medium) could not write to it.
        let sddl = HSTRING::from(format!("D:P(A;;GA;;;{sid})(A;;GA;;;SY)S:(ML;;NW;;;ME)"));
        loop {
            // SAFETY: the descriptor is freed with LocalFree; the pipe handle is
            // either given to a File (which closes it) or closed here.
            unsafe {
                let mut descriptor = PSECURITY_DESCRIPTOR::default();
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    &sddl,
                    SDDL_REVISION_1,
                    &mut descriptor,
                    None,
                )
                .map_err(|error| error.to_string())?;
                let attributes = SECURITY_ATTRIBUTES {
                    nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                    lpSecurityDescriptor: descriptor.0,
                    bInheritHandle: false.into(),
                };
                let pipe = CreateNamedPipeW(
                    &HSTRING::from(super::pipe_name(sid, token)),
                    // Fails if anyone else already created this name.
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    1,
                    4096,
                    4096,
                    0,
                    Some(&attributes),
                );
                let _ = LocalFree(Some(HLOCAL(descriptor.0)));
                if pipe.is_invalid() {
                    return Err(windows::core::Error::from_thread().to_string());
                }
                if let Err(error) = ConnectNamedPipe(pipe, None)
                    && error.code() != ERROR_PIPE_CONNECTED.to_hresult()
                {
                    let _ = CloseHandle(pipe);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
                let mut pid = 0u32;
                let same = GetNamedPipeClientProcessId(pipe, &mut pid).is_ok() && is_own_image(pid);
                if !same {
                    let _ = CloseHandle(pipe);
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    continue;
                }
                return Ok(File::from_raw_handle(pipe.0));
            }
        }
    }

    /// Ends this process when the process `parent` ends (or at once if it
    /// can't be watched).
    pub fn exit_with(parent: u32) {
        use windows::Win32::System::Threading::{
            INFINITE, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        // SAFETY: the handle is only waited on, then the process exits.
        let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, parent) };
        let Ok(handle) = handle else {
            std::process::exit(0);
        };
        let handle = handle.0 as usize;
        std::thread::spawn(move || {
            // SAFETY: the handle stays open for the life of the process.
            unsafe { WaitForSingleObject(HANDLE(handle as *mut _), INFINITE) };
            std::process::exit(0);
        });
    }

    /// The resident's own weight: memory, CPU time and handles.
    pub fn stats() -> serde_json::Value {
        // SAFETY: plain queries on the current process.
        unsafe {
            let process = GetCurrentProcess();
            let mut memory = PROCESS_MEMORY_COUNTERS_EX::default();
            let _ = GetProcessMemoryInfo(
                process,
                &mut memory as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
                std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
            );
            let (mut created, mut exited, mut kernel, mut user) = Default::default();
            let _ = GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user);
            let ticks = |time: windows::Win32::Foundation::FILETIME| {
                ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64
            };
            let mut handles = 0u32;
            let _ = GetProcessHandleCount(process, &mut handles);
            serde_json::json!({
                "ok": true,
                "private_bytes": memory.PrivateUsage,
                "working_set_bytes": memory.WorkingSetSize,
                "cpu_ms": (ticks(kernel) + ticks(user)) / 10_000,
                "handles": handles,
            })
        }
    }

    /// Starts this same program with `parameters` as the desktop shell's user,
    /// so without the administrator even from an elevated process: asks Explorer
    /// (`IShellWindows` > desktop view > `IShellDispatch2::ShellExecute`) to start it.
    pub fn launch_unelevated(parameters: &str) -> Result<(), String> {
        use std::mem::ManuallyDrop;
        use windows::Win32::System::Com::{
            CLSCTX_LOCAL_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
            IDispatch, IServiceProvider,
        };
        use windows::Win32::System::Variant::{VARIANT, VT_BSTR, VariantClear};
        use windows::Win32::UI::Shell::{
            IShellBrowser, IShellDispatch2, IShellFolderViewDual, IShellWindows,
            SID_STopLevelBrowser, SVGIO_BACKGROUND, SWC_DESKTOP, SWFO_NEEDDISPATCH, ShellWindows,
        };
        use windows::core::{BSTR, Interface};

        let exe = std::env::current_exe().map_err(|error| error.to_string())?;
        let text = |error: windows::core::Error| error.to_string();
        // SAFETY: COM calls on this thread; the VARIANT holding a BSTR is cleared below.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let shell_windows: IShellWindows =
                CoCreateInstance(&ShellWindows, None, CLSCTX_LOCAL_SERVER).map_err(text)?;
            let empty = VARIANT::default();
            let mut hwnd = 0i32;
            let desktop = shell_windows
                .FindWindowSW(&empty, &empty, SWC_DESKTOP, &mut hwnd, SWFO_NEEDDISPATCH)
                .map_err(text)?;
            let provider: IServiceProvider = desktop.cast().map_err(text)?;
            let browser: IShellBrowser =
                provider.QueryService(&SID_STopLevelBrowser).map_err(text)?;
            let view = browser.QueryActiveShellView().map_err(text)?;
            let background: IDispatch = view.GetItemObject(SVGIO_BACKGROUND).map_err(text)?;
            let folder_view: IShellFolderViewDual = background.cast().map_err(text)?;
            let shell: IShellDispatch2 = folder_view
                .Application()
                .map_err(text)?
                .cast()
                .map_err(text)?;
            let mut args = VARIANT::default();
            (*args.Anonymous.Anonymous).vt = VT_BSTR;
            (*args.Anonymous.Anonymous).Anonymous.bstrVal =
                ManuallyDrop::new(BSTR::from(parameters));
            let result = shell.ShellExecute(
                &BSTR::from(exe.to_string_lossy().as_ref()),
                &args,
                &empty,
                &empty,
                &empty,
            );
            let _ = VariantClear(&mut args);
            result.map_err(text)
        }
    }

    /// A started process; its handle is closed when this is dropped.
    pub struct Process(HANDLE);

    impl Process {
        pub fn pid(&self) -> u32 {
            // SAFETY: the handle is open until drop.
            unsafe { GetProcessId(self.0) }
        }

        /// The exit code once the process has ended, None while it runs.
        pub fn exit_code(&self) -> Option<u32> {
            let mut code = 0u32;
            // SAFETY: the handle is open until drop.
            unsafe { GetExitCodeProcess(self.0, &mut code) }.ok()?;
            (code != STILL_ACTIVE.0 as u32).then_some(code)
        }
    }

    impl Drop for Process {
        fn drop(&mut self) {
            // SAFETY: the handle came from ShellExecuteExW and is closed once.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// Starts this same program with `parameters`, as administrator if asked
    /// (Windows asks the user).
    pub fn launch(parameters: &str, admin: bool) -> Result<Process, super::StartError> {
        use super::StartError;
        let exe = std::env::current_exe().map_err(|error| StartError::Failed(error.to_string()))?;
        let file = HSTRING::from(exe.as_os_str());
        let parameters = HSTRING::from(parameters);
        let verb = HSTRING::from(if admin { "runas" } else { "open" });
        let mut info = SHELLEXECUTEINFOW {
            cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(parameters.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        // SAFETY: the strings outlive the call; the process handle goes to Process.
        unsafe { ShellExecuteExW(&mut info) }.map_err(|error| {
            if error.code() == ERROR_CANCELLED.to_hresult() {
                StartError::Cancelled
            } else {
                StartError::Failed(error.to_string())
            }
        })?;
        if info.hProcess.is_invalid() {
            return Err(StartError::Failed(
                "no handle to the started process".into(),
            ));
        }
        Ok(Process(info.hProcess))
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn current_sid() -> Result<String, String> {
        Err("Windows only".into())
    }
    pub fn is_elevated() -> bool {
        false
    }
    pub fn is_admin_account() -> bool {
        false
    }
    pub fn accept(_sid: &str, _token: &str) -> Result<std::fs::File, String> {
        Err("Windows only".into())
    }
    pub fn exit_with(_parent: u32) {}
    pub fn stats() -> serde_json::Value {
        serde_json::json!({ "ok": false })
    }
    pub struct Process;
    impl Process {
        pub fn pid(&self) -> u32 {
            0
        }
        pub fn exit_code(&self) -> Option<u32> {
            Some(1)
        }
    }
    pub fn server_is_us(_pipe: &std::fs::File) -> bool {
        false
    }
    pub fn bytes_waiting(_pipe: &std::fs::File) -> std::io::Result<u32> {
        Err(std::io::Error::other("Windows only"))
    }
    pub fn launch(_parameters: &str, _admin: bool) -> Result<Process, super::StartError> {
        Err(super::StartError::Failed("Windows only".into()))
    }
    pub fn launch_unelevated(_parameters: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::Client;
    use std::io::Write;
    use std::time::{Duration, Instant};

    fn client_and_writer() -> (Client, std::io::PipeWriter) {
        let (reader, writer) = std::io::pipe().unwrap();
        let pipe = std::fs::File::from(std::os::windows::io::OwnedHandle::from(reader));
        (
            Client {
                pipe,
                pending: Vec::new(),
            },
            writer,
        )
    }

    #[test]
    fn a_silent_resident_times_out() {
        let (mut client, mut writer) = client_and_writer();
        writer.write_all(b"{\"half\":").unwrap();
        let since = Instant::now();
        let error = client.read_reply(Duration::from_millis(100)).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::TimedOut);
        assert!(since.elapsed() < Duration::from_secs(2));
    }

    #[test]
    fn answers_are_read_one_line_at_a_time() {
        let (mut client, mut writer) = client_and_writer();
        writer.write_all(b"{\"a\":1}\n{\"b\":2}\n").unwrap();
        let within = Duration::from_secs(1);
        assert_eq!(client.read_reply(within).unwrap(), b"{\"a\":1}\n");
        assert_eq!(client.read_reply(within).unwrap(), b"{\"b\":2}\n");
    }
}
