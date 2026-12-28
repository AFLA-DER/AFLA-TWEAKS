//! Processes: reads each one's priority and graphics use for the monitor, and
//! acts on one only when the user asks (priority, ending it, showing its file,
//! restarting Windows Explorer).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use afla_core::ProcessInfo;
use afla_core::processes::{Priority, ProcessKind, is_critical};

/// How the administrator's process says "closed" and "protected".
pub const GONE: &str = "gone";
pub const PROTECTED: &str = "protected";

/// Why an action on a process didn't happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProcessError {
    /// A Windows process the app won't touch, or one Windows protects.
    Protected,
    /// Windows refused because the app runs without administrator rights:
    /// started as administrator, it may be allowed.
    NeedsAdmin,
    /// The process has already closed.
    Gone,
    /// Anything else, with the system's message and code.
    Failed(String),
}

impl std::fmt::Display for ProcessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProcessError::Protected => write!(f, "protected process"),
            ProcessError::NeedsAdmin => write!(f, "needs administrator rights"),
            ProcessError::Gone => write!(f, "the process has closed"),
            ProcessError::Failed(detail) => write!(f, "{detail}"),
        }
    }
}

/// The Windows folder (usually C:\Windows), as the system reports it: never
/// from `%SystemRoot%`, which the user's account can change, and the
/// resident runs programs from this folder with the administrator.
pub fn windows_dir() -> PathBuf {
    crate::recovery::windows_folder().unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

/// What the monitor reads of a process besides `sysinfo`, with one handle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessDetails {
    /// Its priority class.
    pub priority: Option<Priority>,
    /// Memory only it uses, its private working set: what Task Manager's
    /// "Memory" column shows. The full working set also counts memory shared
    /// with other processes (system libraries), so it reads much higher.
    pub private_memory: Option<u64>,
}

/// Priority and private memory of a process, when Windows lets us read them.
pub fn details_of(pid: u32) -> ProcessDetails {
    imp::details_of(pid)
}

/// A process's priority class, when Windows lets us read it.
pub fn priority_of(pid: u32) -> Option<Priority> {
    details_of(pid).priority
}

/// The processes that own a window on the desktop (visible, titled, not a
/// tool window): the "apps", as Task Manager calls them.
pub fn window_pids() -> HashSet<u32> {
    imp::window_pids()
}

/// The app runs with administrator rights.
pub fn is_elevated() -> bool {
    imp::is_elevated()
}

/// Whether another program does; `None` when Windows doesn't say.
#[cfg(windows)]
pub fn is_other_elevated(pid: u32) -> Option<bool> {
    imp::is_other_elevated(pid)
}

/// Starts the app again as administrator (Windows asks the user first).
/// `Ok(true)`: the new copy is starting, close this one. `Ok(false)`: the user
/// said no in Windows' prompt.
pub fn relaunch_as_admin() -> Result<bool, ProcessError> {
    let exe = std::env::current_exe().map_err(|error| ProcessError::Failed(error.to_string()))?;
    imp::run_as_admin(&exe)
}

/// Opens a file as a double click on it does. Not on the window's thread.
pub fn open_file(path: &Path) -> Result<(), ProcessError> {
    imp::open_file(path)
}

/// Starts a program as administrator, after Windows' own prompt; `false`:
/// the user said no. Off the window's thread: it waits for the answer.
pub fn run_as_admin(program: &Path) -> Result<bool, ProcessError> {
    imp::run_as_admin(program)
}

/// "Access denied" for a process that isn't one of Windows' core ones: without
/// administrator rights, those rights may be all that is missing.
fn explain(error: ProcessError) -> ProcessError {
    match error {
        ProcessError::Protected if !is_elevated() => ProcessError::NeedsAdmin,
        error => error,
    }
}

/// Changes a process's priority class. It lasts until the process closes.
pub fn set_priority(process: &ProcessInfo, priority: Priority) -> Result<(), ProcessError> {
    // Real time can freeze the PC: never set from here.
    if priority == Priority::Realtime || is_critical(process, &windows_dir()) {
        return Err(ProcessError::Protected);
    }
    imp::set_priority(process.pid, process.exe_path.as_deref(), priority).map_err(explain)
}

/// The same for the administrator's process, which only gets a number and the
/// program it had: what the process really runs is read again here.
pub fn set_priority_of(pid: u32, expected: &Path, priority: Priority) -> Result<(), ProcessError> {
    let actual = imp::path_of(pid).ok_or(ProcessError::Gone)?;
    if !actual
        .as_os_str()
        .eq_ignore_ascii_case(expected.as_os_str())
    {
        return Err(ProcessError::Gone);
    }
    let name = actual.file_name().unwrap_or_default();
    let process = ProcessInfo {
        pid,
        name: name.to_string_lossy().into_owned(),
        cpu_percent: 0.,
        memory_bytes: 0,
        exe_path: Some(actual),
        gpu_percent: None,
        priority: None,
        publisher: None,
        kind: ProcessKind::Background,
    };
    set_priority(&process, priority)
}

/// Ends a process, as Task Manager's "End task" does: unsaved work in it is
/// lost. Windows' core processes are refused before asking Windows.
pub fn end_process(process: &ProcessInfo) -> Result<(), ProcessError> {
    if is_critical(process, &windows_dir()) {
        return Err(ProcessError::Protected);
    }
    imp::end(process.pid, process.exe_path.as_deref()).map_err(explain)
}

/// Ends a process by its number only, when its program is `expected` (the
/// installer closing another copy of the app, after the user said yes).
pub fn end_pid(pid: u32, expected: &Path) -> Result<(), ProcessError> {
    imp::end(pid, Some(expected)).map_err(explain)
}

/// Opens File Explorer on the program's folder, with its file selected.
pub fn show_in_folder(path: &Path) -> Result<(), ProcessError> {
    imp::show_in_folder(path)
}

/// Closes Windows Explorer (desktop, taskbar, open folders) the way its own
/// hidden "Exit Explorer" command does, then starts it again.
pub fn restart_explorer() -> Result<(), ProcessError> {
    without_explorer(|| {})
}

/// The same, with `work` done while Explorer is closed: for the files it
/// keeps open.
pub fn without_explorer(work: impl FnOnce()) -> Result<(), ProcessError> {
    imp::without_explorer(work)
}

/// Measures how busy each process keeps the graphics card, from the "GPU
/// Engine" performance counters Task Manager also reads. Keep one alive and
/// call [`GpuUsage::sample`] at a steady interval: the first reading is empty.
pub struct GpuUsage(imp::GpuQuery);

impl GpuUsage {
    pub fn new() -> Option<Self> {
        imp::GpuQuery::open().map(Self)
    }

    /// Busiest engine per process (PID), 0-100.
    pub fn sample(&mut self) -> HashMap<u32, f32> {
        self.0.sample()
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::{HashMap, HashSet};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;

    use afla_core::processes::{Priority, busiest_engines, gpu_engine_pid};
    use windows::Win32::Foundation::{
        CloseHandle, E_ACCESSDENIED, E_INVALIDARG, HANDLE, HWND, LPARAM, WAIT_OBJECT_0, WPARAM,
    };
    use windows::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows::Win32::System::Com::{
        COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize,
    };
    use windows::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
    };
    use windows::Win32::System::Threading::{
        ABOVE_NORMAL_PRIORITY_CLASS, BELOW_NORMAL_PRIORITY_CLASS, GetCurrentProcess,
        GetExitCodeProcess, GetPriorityClass, HIGH_PRIORITY_CLASS, IDLE_PRIORITY_CLASS,
        NORMAL_PRIORITY_CLASS, OpenProcess, OpenProcessToken, PROCESS_ACCESS_RIGHTS,
        PROCESS_CREATION_FLAGS, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE,
        QueryFullProcessImageNameW, REALTIME_PRIORITY_CLASS, SetPriorityClass, TerminateProcess,
        WaitForSingleObject,
    };
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, FindWindowW, GW_OWNER, GWL_EXSTYLE, GetWindow, GetWindowLongW,
        GetWindowTextLengthW, GetWindowThreadProcessId, IsWindowVisible, PostMessageW,
        SW_SHOWNORMAL, WM_USER, WS_EX_TOOLWINDOW,
    };
    use windows::core::{BOOL, PCWSTR, PWSTR, w};

    use super::{ProcessError, windows_dir};
    use crate::counters::Counters;

    /// An open process handle, closed when dropped.
    struct Process(HANDLE);

    impl Drop for Process {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    fn error_of(error: windows::core::Error) -> ProcessError {
        match error.code() {
            code if code == E_ACCESSDENIED => ProcessError::Protected,
            code if code == E_INVALIDARG => ProcessError::Gone,
            code => ProcessError::Failed(format!("{} (0x{:08X})", error.message(), code.0)),
        }
    }

    fn open(pid: u32, access: PROCESS_ACCESS_RIGHTS) -> Result<Process, ProcessError> {
        unsafe { OpenProcess(access, false, pid) }
            .map(Process)
            .map_err(error_of)
    }

    /// Opens the process and checks it still runs the same program: a closed
    /// process's number can be given to another one.
    fn open_same(
        pid: u32,
        expected: Option<&Path>,
        access: PROCESS_ACCESS_RIGHTS,
    ) -> Result<Process, ProcessError> {
        let process = open(pid, access | PROCESS_QUERY_LIMITED_INFORMATION)?;
        if let (Some(expected), Some(actual)) = (expected, image_path(&process))
            && !actual
                .to_string_lossy()
                .eq_ignore_ascii_case(&expected.to_string_lossy())
        {
            return Err(ProcessError::Gone);
        }
        Ok(process)
    }

    pub fn path_of(pid: u32) -> Option<std::path::PathBuf> {
        image_path(&open(pid, PROCESS_QUERY_LIMITED_INFORMATION).ok()?)
    }

    fn image_path(process: &Process) -> Option<std::path::PathBuf> {
        let mut buffer = vec![0u16; 1024];
        let mut size = buffer.len() as u32;
        unsafe {
            QueryFullProcessImageNameW(
                process.0,
                PROCESS_NAME_WIN32,
                PWSTR(buffer.as_mut_ptr()),
                &mut size,
            )
        }
        .ok()?;
        Some(String::from_utf16_lossy(&buffer[..size as usize]).into())
    }

    fn class_of(priority: Priority) -> PROCESS_CREATION_FLAGS {
        match priority {
            Priority::Idle => IDLE_PRIORITY_CLASS,
            Priority::BelowNormal => BELOW_NORMAL_PRIORITY_CLASS,
            Priority::Normal => NORMAL_PRIORITY_CLASS,
            Priority::AboveNormal => ABOVE_NORMAL_PRIORITY_CLASS,
            Priority::High => HIGH_PRIORITY_CLASS,
            Priority::Realtime => REALTIME_PRIORITY_CLASS,
        }
    }

    pub fn details_of(pid: u32) -> super::ProcessDetails {
        let Ok(process) = open(pid, PROCESS_QUERY_LIMITED_INFORMATION) else {
            return super::ProcessDetails::default();
        };
        super::ProcessDetails {
            priority: priority_of(&process),
            private_memory: private_memory(&process),
        }
    }

    fn private_memory(process: &Process) -> Option<u64> {
        let mut counters = PROCESS_MEMORY_COUNTERS_EX2 {
            cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32,
            ..Default::default()
        };
        unsafe {
            GetProcessMemoryInfo(
                process.0,
                &mut counters as *mut PROCESS_MEMORY_COUNTERS_EX2 as *mut PROCESS_MEMORY_COUNTERS,
                counters.cb,
            )
        }
        .ok()?;
        Some(counters.PrivateWorkingSetSize as u64)
    }

    fn priority_of(process: &Process) -> Option<Priority> {
        let class = PROCESS_CREATION_FLAGS(unsafe { GetPriorityClass(process.0) });
        [
            Priority::Idle,
            Priority::BelowNormal,
            Priority::Normal,
            Priority::AboveNormal,
            Priority::High,
            Priority::Realtime,
        ]
        .into_iter()
        .find(|priority| class_of(*priority) == class)
    }

    pub fn set_priority(
        pid: u32,
        expected: Option<&Path>,
        priority: Priority,
    ) -> Result<(), ProcessError> {
        let process = open_same(pid, expected, PROCESS_SET_INFORMATION)?;
        unsafe { SetPriorityClass(process.0, class_of(priority)) }.map_err(error_of)
    }

    pub fn end(pid: u32, expected: Option<&Path>) -> Result<(), ProcessError> {
        let process = open_same(pid, expected, PROCESS_TERMINATE)?;
        match unsafe { TerminateProcess(process.0, 1) }.map_err(error_of) {
            // Windows says "access denied" for a process that has just closed.
            Err(ProcessError::Protected) if has_exited(&process) => Err(ProcessError::Gone),
            result => result,
        }
    }

    fn has_exited(process: &Process) -> bool {
        const STILL_ACTIVE: u32 = 259;
        let mut code = 0u32;
        unsafe { GetExitCodeProcess(process.0, &mut code) }.is_ok() && code != STILL_ACTIVE
    }

    pub fn show_in_folder(path: &Path) -> Result<(), ProcessError> {
        // Explorer wants the path in quotes right after "/select,".
        Command::new(windows_dir().join("explorer.exe"))
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()
            .map(|_| ())
            .map_err(|error| ProcessError::Failed(error.to_string()))
    }

    pub fn without_explorer(work: impl FnOnce()) -> Result<(), ProcessError> {
        // The taskbar's window belongs to the shell. The message is the one
        // behind Explorer's hidden "Exit Explorer" command: it closes cleanly,
        // and Windows doesn't start it again by itself (we do, below).
        const EXIT_EXPLORER: u32 = WM_USER + 436;
        if let Ok(tray) = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) } {
            let mut pid = 0u32;
            unsafe { GetWindowThreadProcessId(tray, Some(&mut pid)) };
            let shell = open(pid, PROCESS_SYNCHRONIZE | PROCESS_TERMINATE).ok();
            unsafe { PostMessageW(Some(tray), EXIT_EXPLORER, WPARAM(0), LPARAM(0)) }
                .map_err(error_of)?;
            if let Some(shell) = shell
                && unsafe { WaitForSingleObject(shell.0, 5000) } != WAIT_OBJECT_0
            {
                // Still there after 5 s: end it, as Task Manager would.
                unsafe {
                    let _ = TerminateProcess(shell.0, 1);
                    WaitForSingleObject(shell.0, 3000);
                }
            }
        }
        work();
        Command::new(windows_dir().join("explorer.exe"))
            .spawn()
            .map(|_| ())
            .map_err(|error| ProcessError::Failed(error.to_string()))
    }

    pub fn window_pids() -> HashSet<u32> {
        unsafe extern "system" fn collect(window: HWND, found: LPARAM) -> BOOL {
            // SAFETY: `found` is the set passed to EnumWindows below, alive for the call.
            let found = unsafe { &mut *(found.0 as *mut HashSet<u32>) };
            let shown = unsafe {
                IsWindowVisible(window).as_bool()
                    && GetWindow(window, GW_OWNER).is_err()
                    && GetWindowTextLengthW(window) > 0
                    && (GetWindowLongW(window, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0) == 0
            };
            if shown {
                let mut pid = 0u32;
                unsafe { GetWindowThreadProcessId(window, Some(&mut pid)) };
                found.insert(pid);
            }
            BOOL(1)
        }
        let mut found: HashSet<u32> = HashSet::new();
        unsafe {
            let _ = EnumWindows(
                Some(collect),
                LPARAM(&mut found as *mut HashSet<u32> as isize),
            );
        }
        found
    }

    pub fn is_elevated() -> bool {
        // SAFETY: a number that means this process, never to close.
        elevated(unsafe { GetCurrentProcess() }).unwrap_or(false)
    }

    /// `None`: Windows doesn't say.
    pub fn is_other_elevated(pid: u32) -> Option<bool> {
        // SAFETY: the handle is closed when it is dropped.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }.ok()?;
        elevated(Process(process).0)
    }

    fn elevated(process: HANDLE) -> Option<bool> {
        let mut token = HANDLE::default();
        unsafe { OpenProcessToken(process, TOKEN_QUERY, &mut token) }.ok()?;
        let token = Process(token);
        let mut elevation = TOKEN_ELEVATION::default();
        let mut size = 0u32;
        let read = unsafe {
            GetTokenInformation(
                token.0,
                TokenElevation,
                Some(&mut elevation as *mut TOKEN_ELEVATION as *mut std::ffi::c_void),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            )
        };
        read.ok()?;
        Some(elevation.TokenIsElevated != 0)
    }

    pub fn open_file(path: &Path) -> Result<(), ProcessError> {
        // SAFETY: the shell's extensions want a single-threaded apartment,
        // started and stopped on this thread.
        let started = unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).is_ok()
        };
        let code = shell_execute(PCWSTR::null(), path);
        if started {
            unsafe { CoUninitialize() };
        }
        match code {
            code if code > 32 => Ok(()),
            code => Err(ProcessError::Failed(format!("ShellExecute ({code})"))),
        }
    }

    /// Windows' answer: above 32 when it started.
    fn shell_execute(verb: PCWSTR, program: &Path) -> isize {
        let wide =
            |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
        let exe = wide(program);
        let folder = wide(program.parent().unwrap_or(program));
        // SAFETY: both texts end with a zero and outlive the call.
        let result = unsafe {
            ShellExecuteW(
                None,
                verb,
                PCWSTR(exe.as_ptr()),
                PCWSTR::null(),
                PCWSTR(folder.as_ptr()),
                SW_SHOWNORMAL,
            )
        };
        result.0 as isize
    }

    pub fn run_as_admin(program: &Path) -> Result<bool, ProcessError> {
        // "runas": Windows shows its own prompt.
        // Above 32: started. SE_ERR_ACCESSDENIED (5): the user said no.
        match shell_execute(w!("runas"), program) {
            code if code > 32 => Ok(true),
            5 => Ok(false),
            code => Err(ProcessError::Failed(format!("ShellExecute runas ({code})"))),
        }
    }

    pub struct GpuQuery(Counters);

    // The handles are only used from the thread that samples.
    unsafe impl Send for GpuQuery {}

    impl GpuQuery {
        pub fn open() -> Option<Self> {
            Counters::open(&[r"\GPU Engine(*)\Utilization Percentage"]).map(Self)
        }

        pub fn sample(&mut self) -> HashMap<u32, f32> {
            if !self.0.collect() {
                return HashMap::new();
            }
            let values = self.0.values(0);
            busiest_engines(
                values
                    .iter()
                    .filter_map(|(name, value)| Some((gpu_engine_pid(name)?, *value))),
            )
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::collections::HashMap;
    use std::path::Path;

    use afla_core::processes::Priority;

    use super::ProcessError;

    fn unsupported() -> ProcessError {
        ProcessError::Failed("only on Windows".into())
    }

    pub fn details_of(_: u32) -> super::ProcessDetails {
        super::ProcessDetails::default()
    }
    pub fn window_pids() -> std::collections::HashSet<u32> {
        Default::default()
    }
    pub fn is_elevated() -> bool {
        false
    }
    pub fn run_as_admin(_: &Path) -> Result<bool, ProcessError> {
        Err(unsupported())
    }
    pub fn open_file(_: &Path) -> Result<(), ProcessError> {
        Err(unsupported())
    }
    pub fn set_priority(_: u32, _: Option<&Path>, _: Priority) -> Result<(), ProcessError> {
        Err(unsupported())
    }
    pub fn end(_: u32, _: Option<&Path>) -> Result<(), ProcessError> {
        Err(unsupported())
    }
    pub fn show_in_folder(_: &Path) -> Result<(), ProcessError> {
        Err(unsupported())
    }
    pub fn without_explorer(_: impl FnOnce()) -> Result<(), ProcessError> {
        Err(unsupported())
    }

    pub struct GpuQuery;

    impl GpuQuery {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn sample(&mut self) -> HashMap<u32, f32> {
            HashMap::new()
        }
    }
}

// Tests act only on processes they start themselves (ping), never on the
// user's programs, and never restart Explorer or open windows.
#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    fn ping() -> std::process::Child {
        Command::new(windows_dir().join(r"System32\PING.EXE"))
            .args(["-n", "60", "127.0.0.1"])
            .stdout(Stdio::null())
            .spawn()
            .expect("ping starts")
    }

    fn info(child: &std::process::Child) -> ProcessInfo {
        ProcessInfo {
            pid: child.id(),
            name: "PING.EXE".into(),
            cpu_percent: 0.,
            memory_bytes: 0,
            exe_path: Some(windows_dir().join(r"System32\PING.EXE")),
            gpu_percent: None,
            priority: None,
            publisher: None,
            kind: afla_core::processes::ProcessKind::Windows,
        }
    }

    #[test]
    fn private_memory_is_read_and_smaller_than_the_working_set() {
        let mut child = ping();
        std::thread::sleep(Duration::from_millis(200));
        let private = details_of(child.id()).private_memory.expect("readable");
        assert!(private > 0);
        let mut system = sysinfo::System::new().unwrap();
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let working_set = system
            .process(sysinfo::Pid::from_u32(child.id()))
            .map(|process| process.memory())
            .unwrap_or(0);
        assert!(private <= working_set, "{private} > {working_set}");
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn the_app_knows_whether_it_is_administrator() {
        // Just callable here; the answer depends on how the tests were started.
        let _ = is_elevated();
        let _ = window_pids();
    }

    #[test]
    fn priority_is_read_and_changed() {
        let mut child = ping();
        let process = info(&child);
        // The child inherits the test runner's class: GitHub's runner starts below normal.
        set_priority(&process, Priority::Normal).unwrap();
        assert_eq!(priority_of(process.pid), Some(Priority::Normal));
        set_priority(&process, Priority::BelowNormal).unwrap();
        assert_eq!(priority_of(process.pid), Some(Priority::BelowNormal));
        assert_eq!(
            set_priority(&process, Priority::Realtime),
            Err(ProcessError::Protected)
        );
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn a_process_is_ended() {
        let mut child = ping();
        let process = info(&child);
        end_process(&process).unwrap();
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait().unwrap() {
                assert_eq!(status.code(), Some(1));
                break;
            }
            assert!(started.elapsed() < Duration::from_secs(5), "still running");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(end_process(&process), Err(ProcessError::Gone));
    }

    #[test]
    fn another_program_with_the_same_number_is_left_alone() {
        let mut child = ping();
        let mut process = info(&child);
        process.exe_path = Some(r"C:\Program Files\Other\other.exe".into());
        assert_eq!(end_process(&process), Err(ProcessError::Gone));
        assert!(child.try_wait().unwrap().is_none());
        let _ = child.kill();
        let _ = child.wait();
    }

    #[test]
    fn core_windows_processes_are_refused() {
        let system = ProcessInfo {
            pid: 4,
            name: "System".into(),
            cpu_percent: 0.,
            memory_bytes: 0,
            exe_path: None,
            gpu_percent: None,
            priority: None,
            publisher: None,
            kind: afla_core::processes::ProcessKind::Windows,
        };
        assert_eq!(end_process(&system), Err(ProcessError::Protected));
        assert_eq!(
            set_priority(&system, Priority::High),
            Err(ProcessError::Protected)
        );
    }

    #[test]
    fn gpu_usage_can_be_sampled() {
        // A PC without the GPU counters (some VMs) simply has no GPU column data.
        let Some(mut gpu) = GpuUsage::new() else {
            return;
        };
        std::thread::sleep(Duration::from_millis(300));
        let readings = gpu.sample();
        assert!(readings.values().all(|value| (0.0..=100.0).contains(value)));
    }
}
