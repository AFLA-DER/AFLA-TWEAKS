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

/// The pipe of one user's resident.
pub fn pipe_name(sid: &str) -> String {
    format!(r"\\.\pipe\AFLA-TWEAKS-{sid}")
}

/// One answer to one request, as the line the resident writes.
fn answer(id: u64, request: &str) -> (String, bool) {
    let request = serde_json::from_str::<serde_json::Value>(request).unwrap_or_default();
    let kind = request.get("kind").and_then(|k| k.as_str());
    // Only ids of the resident's own catalog: never a key or value from the message.
    let tweak = request
        .get("tweak_id")
        .and_then(|t| t.as_str())
        .and_then(|wanted| TWEAKS.iter().find(|tweak| tweak.id == wanted));
    let (body, quit) = match kind {
        Some(kind @ ("tweak_state" | "apply_tweak" | "restore_tweak")) => {
            let Some(tweak) = tweak else {
                let body = serde_json::json!({ "ok": false, "err": "unknown_tweak" });
                return (finish(body, id), false);
            };
            let result = match kind {
                "apply_tweak" => imp::set_dword(tweak.key, tweak.value, Some(tweak.applied)),
                "restore_tweak" => imp::set_dword(tweak.key, tweak.value, None),
                _ => Ok(()),
            };
            match result.and_then(|()| imp::get_dword(tweak.key, tweak.value)) {
                Ok(now) => (serde_json::json!({ "ok": true, "value": now }), false),
                Err(error) => (serde_json::json!({ "ok": false, "err": error }), false),
            }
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

/// One machine-wide setting the resident may change (prototype: one entry).
struct Tweak {
    id: &'static str,
    key: &'static str,
    value: &'static str,
    applied: u32,
}

/// The resident's own catalog: the window can only name these ids (TRD §5.2).
const TWEAKS: &[Tweak] = &[Tweak {
    id: "consumer_features",
    key: r"SOFTWARE\Policies\Microsoft\Windows\CloudContent",
    value: "DisableWindowsConsumerFeatures",
    applied: 1,
}];

/// Runs the resident until `quit` or until its window goes away. Returns the
/// process exit code.
pub fn serve(user_sid: &str) -> i32 {
    let Ok(own) = imp::current_sid() else {
        return 1;
    };
    if !own.eq_ignore_ascii_case(user_sid) {
        return WRONG_USER;
    }
    let Ok(pipe) = imp::accept(&own) else {
        return 2;
    };
    let mut reader = BufReader::new(&pipe);
    let mut writer = &pipe;
    let mut line = String::new();
    let mut id = 0u64;
    while reader.read_line(&mut line).is_ok_and(|read| read > 0) {
        id += 1;
        let (reply, quit) = answer(id, line.trim_end());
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

/// Starts a resident for this user (as administrator if asked: Windows asks
/// the user) and waits for its `hello`. Blocks: never call it on the UI thread.
pub fn start(sid: &str, admin: bool) -> Result<Started, StartError> {
    let process = imp::launch(&format!("--resident --user-sid {sid}"), admin)?;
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
        if let Ok(mut client) = Client::connect(sid)
            && let Ok(hello) = client.request("hello")
            // Only the resident just started counts (not one still closing).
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

/// The window's side of the pipe.
pub struct Client {
    reader: BufReader<std::fs::File>,
}

impl Client {
    /// Connects to the user's resident; fails at once if it is not there, or if
    /// the program on the other side is not this same file.
    pub fn connect(sid: &str) -> std::io::Result<Self> {
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(pipe_name(sid))?;
        if !imp::server_is_us(&file) {
            return Err(std::io::Error::other("pipe served by another program"));
        }
        Ok(Self {
            reader: BufReader::new(file),
        })
    }

    /// Sends one request and waits for its answer.
    pub fn request(&mut self, kind: &str) -> std::io::Result<serde_json::Value> {
        self.request_with(kind, serde_json::json!({}))
    }

    /// Sends one request with extra fields (such as `tweak_id`) and waits for its answer.
    pub fn request_with(
        &mut self,
        kind: &str,
        mut fields: serde_json::Value,
    ) -> std::io::Result<serde_json::Value> {
        fields["v"] = 1.into();
        fields["kind"] = kind.into();
        let line = fields.to_string();
        writeln!(self.reader.get_mut(), "{line}")?;
        let mut reply = String::new();
        self.reader.read_line(&mut reply)?;
        serde_json::from_str(&reply).map_err(std::io::Error::other)
    }
}

pub use imp::{current_sid, is_admin_account, is_elevated, launch};

#[cfg(windows)]
mod imp {
    use std::fs::File;
    use std::os::windows::io::FromRawHandle;

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_CANCELLED, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree,
        STILL_ACTIVE,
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
        GetNamedPipeServerProcessId, PIPE_READMODE_BYTE,
        PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows::Win32::System::Threading::{
        GetCurrentProcess, GetExitCodeProcess, GetProcessHandleCount, GetProcessId,
        GetProcessTimes, OpenProcess,
        OpenProcessToken, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{HSTRING, PCWSTR, PWSTR};

    fn token_info<T>(class: windows::Win32::Security::TOKEN_INFORMATION_CLASS) -> Result<Vec<u8>, String> {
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

    /// A DWORD under HKLM, or None if the value is not there.
    pub fn get_dword(key: &str, value: &str) -> Result<Option<u32>, String> {
        use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
        use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_DWORD, RegGetValueW};
        let mut data = 0u32;
        let mut size = 4u32;
        // SAFETY: the buffer is a u32 and its size is given.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                &HSTRING::from(key),
                &HSTRING::from(value),
                RRF_RT_REG_DWORD,
                None,
                Some((&mut data as *mut u32).cast()),
                Some(&mut size),
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            Ok(None)
        } else if status.is_ok() {
            Ok(Some(data))
        } else {
            Err(format!("RegGetValueW {}", status.0))
        }
    }

    /// Sets a DWORD under HKLM, or deletes it with None (Windows' default).
    pub fn set_dword(key: &str, value: &str, data: Option<u32>) -> Result<(), String> {
        use windows::Win32::Foundation::ERROR_FILE_NOT_FOUND;
        use windows::Win32::System::Registry::{
            HKEY_LOCAL_MACHINE, REG_DWORD, RegDeleteKeyValueW, RegSetKeyValueW,
        };
        // SAFETY: the data pointer and size describe a u32.
        let status = unsafe {
            match data {
                Some(data) => RegSetKeyValueW(
                    HKEY_LOCAL_MACHINE,
                    &HSTRING::from(key),
                    &HSTRING::from(value),
                    REG_DWORD.0,
                    Some((&data as *const u32).cast()),
                    4,
                ),
                None => RegDeleteKeyValueW(HKEY_LOCAL_MACHINE, &HSTRING::from(key), &HSTRING::from(value)),
            }
        };
        if status.is_ok() || (data.is_none() && status == ERROR_FILE_NOT_FOUND) {
            Ok(())
        } else {
            Err(format!("registry write {}", status.0))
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
            .map(|buffer| unsafe { *(buffer.as_ptr() as *const TOKEN_ELEVATION_TYPE) });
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
            .map(|buffer| unsafe { (*(buffer.as_ptr() as *const TOKEN_ELEVATION)).TokenIsElevated != 0 })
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
    pub fn server_is_us(pipe: &File) -> bool {
        use std::os::windows::io::AsRawHandle;
        let mut pid = 0u32;
        // SAFETY: the handle belongs to `pipe`, alive for the call.
        let known =
            unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid) };
        known.is_ok() && is_own_image(pid)
    }

    /// Waits for the next client on the user's pipe. Hangs up on any client whose
    /// program is not this same file, and waits again.
    pub fn accept(sid: &str) -> Result<File, String> {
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
                    &HSTRING::from(super::pipe_name(sid)),
                    PIPE_ACCESS_DUPLEX,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    PIPE_UNLIMITED_INSTANCES,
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
                    continue;
                }
                let mut pid = 0u32;
                let same = GetNamedPipeClientProcessId(pipe, &mut pid).is_ok() && is_own_image(pid);
                if !same {
                    let _ = CloseHandle(pipe);
                    continue;
                }
                return Ok(File::from_raw_handle(pipe.0));
            }
        }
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
            let shell: IShellDispatch2 = folder_view.Application().map_err(text)?.cast().map_err(text)?;
            let mut args = VARIANT::default();
            (*args.Anonymous.Anonymous).vt = VT_BSTR;
            (*args.Anonymous.Anonymous).Anonymous.bstrVal = ManuallyDrop::new(BSTR::from(parameters));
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
        let exe =
            std::env::current_exe().map_err(|error| StartError::Failed(error.to_string()))?;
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
    pub fn accept(_sid: &str) -> Result<std::fs::File, String> {
        Err("Windows only".into())
    }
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
    pub fn launch(_parameters: &str, _admin: bool) -> Result<Process, super::StartError> {
        Err(super::StartError::Failed("Windows only".into()))
    }
    pub fn launch_unelevated(_parameters: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn get_dword(_key: &str, _value: &str) -> Result<Option<u32>, String> {
        Err("Windows only".into())
    }
    pub fn set_dword(_key: &str, _value: &str, _data: Option<u32>) -> Result<(), String> {
        Err("Windows only".into())
    }
}
