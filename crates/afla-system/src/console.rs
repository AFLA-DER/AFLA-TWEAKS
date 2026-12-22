//! Runs a console program inside a pseudo console (ConPTY) that is never
//! shown, and hands over everything it draws. WinGet draws its progress only
//! in a console, never into a pipe: `winget::install` reads it from here.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// Runs `command_line` (the program and its arguments, as typed in a
/// terminal) in a hidden pseudo console; `on_output` gets every piece it
/// draws, on this thread. Blocks until the program ends and returns its exit
/// code. `stop` ends the program early, like closing its console. An error
/// means nothing ran: no pseudo console, or no such program (`ErrorKind::NotFound`).
#[cfg(windows)]
pub fn run(
    command_line: &str,
    stop: Arc<AtomicBool>,
    mut on_output: impl FnMut(&[u8]),
) -> std::io::Result<u32> {
    use std::fs::File;
    use std::io::Read as _;
    use std::os::windows::io::FromRawHandle as _;

    use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
    use windows::Win32::System::Console::{COORD, ClosePseudoConsole, CreatePseudoConsole, HPCON};
    use windows::Win32::System::Pipes::CreatePipe;
    use windows::Win32::System::Threading::{
        CreateProcessW, DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT,
        GetExitCodeProcess, InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST,
        PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE, PROCESS_INFORMATION, STARTF_USESTDHANDLES,
        STARTUPINFOEXW, TerminateProcess, UpdateProcThreadAttribute, WaitForSingleObject,
    };
    use windows::core::{PCWSTR, PWSTR};

    // A Win32 error inside an HRESULT becomes the plain error, so "file not
    // found" reads as NotFound.
    fn io_error(error: windows::core::Error) -> std::io::Error {
        let code = error.code().0 as u32;
        if code & 0xFFFF_0000 == 0x8007_0000 {
            std::io::Error::from_raw_os_error((code & 0xFFFF) as i32)
        } else {
            std::io::Error::other(error)
        }
    }

    unsafe {
        let (mut input_read, mut input_write) = (HANDLE::default(), HANDLE::default());
        CreatePipe(&mut input_read, &mut input_write, None, 0).map_err(io_error)?;
        // Nothing is ever typed in, but the console needs somewhere to read
        // from; the file closes this end when it drops.
        let _input = File::from_raw_handle(input_write.0);
        let (mut output_read, mut output_write) = (HANDLE::default(), HANDLE::default());
        if let Err(error) = CreatePipe(&mut output_read, &mut output_write, None, 0) {
            let _ = CloseHandle(input_read);
            return Err(io_error(error));
        }
        let output = File::from_raw_handle(output_read.0);
        let console = CreatePseudoConsole(COORD { X: 120, Y: 30 }, input_read, output_write, 0);
        // The console keeps its own copies of these ends.
        let _ = CloseHandle(input_read);
        let _ = CloseHandle(output_write);
        let console = console.map_err(io_error)?;

        let mut size = 0;
        let _ = InitializeProcThreadAttributeList(None, 1, None, &mut size);
        let mut buffer = vec![0usize; size.div_ceil(size_of::<usize>())];
        let list = LPPROC_THREAD_ATTRIBUTE_LIST(buffer.as_mut_ptr().cast());
        let attached =
            InitializeProcThreadAttributeList(Some(list), 1, None, &mut size).and_then(|()| {
                UpdateProcThreadAttribute(
                    list,
                    0,
                    PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE as usize,
                    Some(console.0 as *const core::ffi::c_void),
                    size_of::<HPCON>(),
                    None,
                    None,
                )
            });
        if let Err(error) = attached {
            ClosePseudoConsole(console);
            return Err(io_error(error));
        }
        let mut startup = STARTUPINFOEXW::default();
        startup.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
        // Standard handles set, and empty: the program uses the pseudo
        // console, never ours (a debug build has a console of its own).
        startup.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
        startup.lpAttributeList = list;
        let mut command: Vec<u16> = command_line.encode_utf16().chain([0]).collect();
        let mut process = PROCESS_INFORMATION::default();
        let started = CreateProcessW(
            PCWSTR::null(),
            Some(PWSTR(command.as_mut_ptr())),
            None,
            None,
            false,
            EXTENDED_STARTUPINFO_PRESENT,
            None,
            PCWSTR::null(),
            &startup.StartupInfo,
            &mut process,
        );
        DeleteProcThreadAttributeList(list);
        if let Err(error) = started {
            ClosePseudoConsole(console);
            return Err(io_error(error));
        }
        let _ = CloseHandle(process.hThread);

        // Reading goes on in its own thread until the console has said all;
        // the console closes only once the program has ended, while the
        // reading still goes on (closing it first can hang).
        let (sender, pieces) = std::sync::mpsc::channel::<Vec<u8>>();
        let reader = std::thread::spawn(move || {
            let mut output = output;
            let mut buffer = [0u8; 4096];
            while let Ok(read) = output.read(&mut buffer) {
                if read == 0 || sender.send(buffer[..read].to_vec()).is_err() {
                    break;
                }
            }
        });
        let (process_handle, console_handle) = (process.hProcess.0 as isize, console.0);
        let waiter = std::thread::spawn(move || {
            let process = HANDLE(process_handle as *mut core::ffi::c_void);
            let mut code = 1;
            while WaitForSingleObject(process, 200) == WAIT_TIMEOUT {
                if stop.load(Ordering::Relaxed) {
                    let _ = TerminateProcess(process, STOPPED);
                }
            }
            let _ = GetExitCodeProcess(process, &mut code);
            let _ = CloseHandle(process);
            ClosePseudoConsole(HPCON(console_handle));
            code
        });
        for piece in pieces {
            on_output(&piece);
        }
        let _ = reader.join();
        Ok(waiter.join().unwrap_or(1))
    }
}

/// The exit code of a program ended early: Windows' "cancelled by the user".
#[cfg(windows)]
const STOPPED: u32 = 1223;

#[cfg(not(windows))]
pub fn run(
    _command_line: &str,
    _stop: Arc<AtomicBool>,
    _on_output: impl FnMut(&[u8]),
) -> std::io::Result<u32> {
    Err(std::io::ErrorKind::Unsupported.into())
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn runs_a_program_hidden_and_returns_what_it_drew_and_its_code() {
        let mut output = Vec::new();
        let code = super::run(
            "cmd.exe /d /c echo ciao-dalla-console& exit 3",
            Default::default(),
            |piece| output.extend_from_slice(piece),
        )
        .expect("a pseudo console");
        assert_eq!(code, 3);
        assert!(String::from_utf8_lossy(&output).contains("ciao-dalla-console"));
    }

    #[test]
    fn a_stopped_program_ends_at_once() {
        let started = std::time::Instant::now();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
        let code = super::run("ping.exe -n 30 127.0.0.1", stop, |_| {}).expect("a console");
        assert_eq!(code, super::STOPPED);
        assert!(started.elapsed().as_secs() < 10);
    }

    #[test]
    fn a_missing_program_is_not_found() {
        let error = super::run("afla-no-such-program.exe", Default::default(), |_| {}).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
}
