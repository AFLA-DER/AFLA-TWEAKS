//! What the program schedule changes in Windows (see `afla_core::schedule`),
//! only when the user saves a schedule or puts something off:
//! - Task Scheduler tasks, made with `schtasks.exe` from an XML definition,
//!   that start the app at the chosen time as the user, without
//!   administrator rights;
//! - for "at sign-in", a value in the user's Run key;
//! - the download speed cap of Delivery Optimization, through an elevated
//!   PowerShell (Windows asks for administrator rights).
//!
//! Also the check that keeps a second copy of the app, started by a task,
//! from running beside the open one.

use std::process::Command;

/// The folder of the app's tasks in Task Scheduler.
pub const TASK_FOLDER: &str = r"AFLA TWEAKS";
/// The regular update check.
pub const CHECK_TASK: &str = r"AFLA TWEAKS\Controllo aggiornamenti";
/// The notice before the automatic updates (the app starts then, to tell).
pub const CHECK_NOTICE_TASK: &str = r"AFLA TWEAKS\Controllo aggiornamenti avviso";
/// The cleanup that starts by itself.
pub const CLEANUP_TASK: &str = r"AFLA TWEAKS\Pulizia";
/// The argument a task starts the app with.
pub const SCHEDULED_ARG: &str = "--scheduled";
/// The Run value for "at sign-in".
pub(crate) const RUN_VALUE: &str = "AFLA TWEAKS (aggiornamenti)";
/// The Run value of "Start with Windows": `"<exe>" --resident`, the launcher
/// (`afla_core::tray::autostart_command`).
pub const STARTUP_VALUE: &str = "AFLA TWEAKS";
/// The RunOnce value of the second try on the files a cleanup left.
const ONCE_VALUE: &str = "AFLA TWEAKS (pulizia)";
/// Legacy: the argument older versions wrote in the "Start with Windows"
/// value. `afla_core::tray::role` maps it to the launcher, and the app
/// rewrites the value on its first sync.
pub const STARTUP_ARG: &str = "--startup";
/// Legacy: ...and, after it, to open minimized. The launcher now reads "Start
/// in background" from the settings.
pub const BACKGROUND_ARG: &str = "--background";

/// The task of a put-off job.
pub fn later_task(id: u64) -> String {
    format!(r"{TASK_FOLDER}\Più tardi {id}")
}

/// The task that starts the app for a put-off job's notice before.
pub fn notice_task(id: u64) -> String {
    format!(r"{TASK_FOLDER}\Più tardi {id} avviso")
}

fn hidden(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    #[cfg(not(windows))]
    let _ = command;
}

pub(crate) fn run(args: &[&str]) -> Result<(), String> {
    let mut command = Command::new("schtasks.exe");
    command.args(args);
    hidden(&mut command);
    let output = command.output().map_err(|error| error.to_string())?;
    if output.status.success() {
        Ok(())
    } else {
        let text = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(if text.is_empty() {
            format!("schtasks: {}", output.status)
        } else {
            text
        })
    }
}

/// Makes (or replaces) the task `name` from its XML definition.
pub fn set_task(name: &str, xml: &str) -> Result<(), String> {
    let path = std::env::temp_dir().join(format!(
        "afla-task-{}-{}.xml",
        std::process::id(),
        name.len()
    ));
    // Task Scheduler reads the definition as UTF-16 with its mark.
    let mut bytes = vec![0xFF, 0xFE];
    for unit in xml.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(&path, bytes).map_err(|error| error.to_string())?;
    let result = run(&[
        "/Create",
        "/TN",
        name,
        "/XML",
        &path.to_string_lossy(),
        "/F",
    ]);
    let _ = std::fs::remove_file(&path);
    result
}

/// Removes the task `name`; one that isn't there is no error.
pub fn delete_task(name: &str) {
    let _ = run(&["/Delete", "/TN", name, "/F"]);
}

/// Starts the app at sign-in with `command` (`None` stops that), through the
/// user's Run key.
pub fn set_logon_start(command: Option<&str>) -> Result<(), String> {
    imp::set_run_value(RUN_VALUE, command)
}

/// Starts the app at sign-in with `command` ("Start with Windows"; `None`
/// stops that), through the user's Run key.
pub fn set_startup(command: Option<&str>) -> Result<(), String> {
    imp::set_run_value(STARTUP_VALUE, command)
}

/// Runs `command` once, at the next sign-in, before the programs that start
/// with Windows (`None` forgets it). Windows deletes the value by itself.
pub fn set_once(command: Option<&str>) -> Result<(), String> {
    imp::set_value(imp::RUN_ONCE_KEY, ONCE_VALUE, command)
}

/// Caps Delivery Optimization's foreground downloads at `kilobytes_per_second`
/// (`None`: back to Windows' own adjustment), with `Set-DOMaxForegroundBandwidth`
/// in an elevated PowerShell. Windows asks the user for administrator rights;
/// refusing them is an error. Windows PowerShell comes from System32 and
/// loads only Windows' own modules, as everything run with the administrator.
pub fn set_download_cap(kilobytes_per_second: Option<u32>) -> Result<(), String> {
    let cap = match kilobytes_per_second {
        Some(rate) => format!("Set-DOMaxForegroundBandwidth -MaxForegroundBandwidth {rate}"),
        None => "Set-DOMaxForegroundBandwidth -Reset".to_string(),
    };
    let (exe, modules) = crate::recovery::system_powershell().ok_or("no Windows folder")?;
    let script = format!("{}; {cap}", crate::recovery::only_windows_modules(&modules));
    imp::run_elevated(
        &exe.to_string_lossy(),
        &format!("-NoProfile -NonInteractive -WindowStyle Hidden -Command \"{script}\""),
    )
}

/// Whether this is the only copy of the app running. A copy started by a
/// task asks first: with the app already open, the open one does the work.
/// Call once; the answer holds while the process lives.
pub fn only_copy() -> bool {
    imp::only_copy()
}

/// Runs `program` with `parameters` as administrator (Windows asks the user)
/// and waits for it; an exit code other than 0, or a refusal, is an error.
pub(crate) use imp::run_elevated;

/// The same, for who tells the exit codes apart; `None`: the user said no.
pub(crate) use imp::elevated;

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, ERROR_CANCELLED, GetLastError,
    };
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW,
    };
    use windows::Win32::System::Threading::{
        CreateMutexW, GetExitCodeProcess, INFINITE, WaitForSingleObject,
    };
    use windows::Win32::UI::Shell::{
        SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;
    use windows::core::{Error, HSTRING, PCWSTR};

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    pub const RUN_ONCE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\RunOnce";

    pub fn set_run_value(name: &str, command: Option<&str>) -> Result<(), String> {
        set_value(RUN_KEY, name, command)
    }

    pub fn set_value(key: &str, name: &str, command: Option<&str>) -> Result<(), String> {
        let (key, name) = (HSTRING::from(key), HSTRING::from(name));
        // SAFETY: the strings live until the calls return; the data size is in bytes.
        let status = unsafe {
            match command {
                Some(command) => {
                    let data: Vec<u16> = command.encode_utf16().chain([0]).collect();
                    RegSetKeyValueW(
                        HKEY_CURRENT_USER,
                        &key,
                        &name,
                        REG_SZ.0,
                        Some(data.as_ptr().cast()),
                        (data.len() * 2) as u32,
                    )
                }
                None => RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name),
            }
        };
        // Deleting a value that isn't there is fine.
        if status.is_ok() || (command.is_none() && status.0 == 2) {
            Ok(())
        } else {
            Err(format!("0x{:08X}", status.0))
        }
    }

    pub fn run_elevated(program: &str, parameters: &str) -> Result<(), String> {
        match elevated(program, parameters)? {
            Some(0) => Ok(()),
            Some(code) => {
                let name = std::path::Path::new(program)
                    .file_stem()
                    .unwrap_or_default();
                Err(format!("{}: 0x{code:08X}", name.to_string_lossy()))
            }
            None => Err(Error::from(ERROR_CANCELLED).message()),
        }
    }

    pub fn elevated(program: &str, parameters: &str) -> Result<Option<u32>, String> {
        let (verb, file, params) = (
            HSTRING::from("runas"),
            HSTRING::from(program),
            HSTRING::from(parameters),
        );
        let mut info = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            lpVerb: PCWSTR(verb.as_ptr()),
            lpFile: PCWSTR(file.as_ptr()),
            lpParameters: PCWSTR(params.as_ptr()),
            nShow: SW_HIDE.0,
            ..Default::default()
        };
        // SAFETY: the strings outlive the call; the process handle is waited on, then closed.
        unsafe {
            if let Err(error) = ShellExecuteExW(&mut info) {
                let no = error.code() == ERROR_CANCELLED.to_hresult();
                return if no { Ok(None) } else { Err(error.message()) };
            }
            if info.hProcess.is_invalid() {
                return Ok(Some(0));
            }
            WaitForSingleObject(info.hProcess, INFINITE);
            let mut code = 1;
            let _ = GetExitCodeProcess(info.hProcess, &mut code);
            let _ = CloseHandle(info.hProcess);
            Ok(Some(code))
        }
    }

    pub fn only_copy() -> bool {
        let name = HSTRING::from(r"Local\AFLA-TWEAKS-running");
        // SAFETY: the mutex stays open for the life of the process, on purpose.
        unsafe {
            match CreateMutexW(None, false, &name) {
                Ok(_) => GetLastError() != ERROR_ALREADY_EXISTS,
                Err(_) => true,
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub const RUN_ONCE_KEY: &str = "";

    pub fn set_run_value(_name: &str, _command: Option<&str>) -> Result<(), String> {
        Ok(())
    }

    pub fn set_value(_key: &str, _name: &str, _command: Option<&str>) -> Result<(), String> {
        Ok(())
    }

    pub fn run_elevated(_program: &str, _parameters: &str) -> Result<(), String> {
        Err("Windows only".to_string())
    }

    pub fn elevated(_program: &str, _parameters: &str) -> Result<Option<u32>, String> {
        Err("Windows only".to_string())
    }

    pub fn only_copy() -> bool {
        true
    }
}

/// Real checks on this PC, run on purpose only:
/// `cargo test -p afla-system -- --ignored schedule::`
#[cfg(all(test, windows))]
mod tests {
    use std::process::Command;

    use afla_core::schedule::{TaskWhen, task_xml};

    /// Removes the test task whatever happens.
    struct Gone(&'static str);
    impl Drop for Gone {
        fn drop(&mut self) {
            super::delete_task(self.0);
        }
    }

    fn query(name: &str) -> Option<String> {
        let output = Command::new("schtasks.exe")
            .args(["/Query", "/TN", name, "/XML"])
            .output()
            .ok()?;
        output
            .status
            .success()
            .then(|| String::from_utf8_lossy(&output.stdout).to_string())
    }

    #[test]
    #[ignore = "makes and removes real Task Scheduler tasks"]
    fn tasks_are_made_read_and_removed() {
        const NAME: &str = r"AFLA TWEAKS\Prova da cancellare";
        let _gone = Gone(NAME);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let program = r"C:\Windows\System32\notepad.exe";
        // Each kind the app makes; the daily and weekly ones at 3:33, the
        // single one a year away, and every one removed at once.
        for when in [
            TaskWhen::Once {
                at: now + 365 * 86_400,
            },
            TaskWhen::Daily {
                minutes: 3 * 60 + 33,
            },
            TaskWhen::Weekly {
                weekday: 6,
                minutes: 3 * 60 + 33,
            },
        ] {
            let xml = task_xml(when, now, 3600, program, super::SCHEDULED_ARG, "Prova");
            super::set_task(NAME, &xml).unwrap_or_else(|error| panic!("{when:?}: {error}"));
            let made = query(NAME).expect("the task is there");
            assert!(made.contains("notepad.exe"), "{made}");
            assert!(made.contains(super::SCHEDULED_ARG));
            super::delete_task(NAME);
            assert!(query(NAME).is_none(), "{when:?} still there");
        }
    }

    fn foreground_cap() -> String {
        let output = Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-Command",
                "(Get-DOConfig).DownloadForegroundLimitBps",
            ])
            .output()
            .expect("PowerShell");
        String::from_utf8_lossy(&output.stdout).trim().to_string()
    }

    #[test]
    #[ignore = "sets and resets Windows' download cap (two administrator prompts)"]
    fn the_download_cap_is_set_and_reset() {
        let before = foreground_cap();
        super::set_download_cap(Some(2500)).expect("set (administrator prompt accepted)");
        let capped = foreground_cap();
        super::set_download_cap(None).expect("reset (administrator prompt accepted)");
        let after = foreground_cap();
        eprintln!("before {before}, capped {capped}, after {after}");
        assert_ne!(capped, before);
        assert_eq!(after, before);
    }
}
