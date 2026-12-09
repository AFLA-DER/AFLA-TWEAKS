//! Stopping and starting Windows services around a cleanup (administrator).
//! A service is started again only if it was running before: one the user or
//! Windows had stopped or disabled stays as it was (the author's rule of
//! 9/12/2026).
//!
//! Each stopped service is also written to a journal file until it runs
//! again: a resident ended in the middle of a cleanup (stuck and replaced, or
//! killed) can't start its services again, so the next resident does it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// How long a service may take to stop or start.
#[cfg(windows)]
const WAIT_SECONDS: u64 = 30;

/// The journal's file, and the services stopped and not yet running again.
static JOURNAL: Mutex<(Option<PathBuf>, Vec<String>)> = Mutex::new((None, Vec::new()));

/// The journal's name in the resident's folder.
pub const JOURNAL_FILE: &str = "servizi-fermati.txt";

/// Keeps the journal in `dir` from now on (the resident's protected folder).
pub fn keep_journal(dir: &Path) {
    if let Ok(mut journal) = JOURNAL.lock() {
        journal.0 = Some(dir.join(JOURNAL_FILE));
    }
}

fn note(name: &str, stopped: bool) {
    let Ok(mut journal) = JOURNAL.lock() else {
        return;
    };
    let (path, names) = &mut *journal;
    if stopped {
        names.push(name.to_string());
    } else if let Some(at) = names.iter().position(|known| known == name) {
        names.remove(at);
    }
    if let Some(path) = path {
        let _ = if names.is_empty() {
            std::fs::remove_file(path).or_else(|error| match error.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(error),
            })
        } else {
            crate::atomic_file::write(path, names.join("\n").as_bytes())
        };
    }
}

/// Starts the services a resident before this one stopped and left stopped.
/// Only names that `allowed` accepts: the file is never trusted to name any
/// service. The journal then keeps only those that failed to start, for the
/// next resident to try again; says which failed.
pub fn recover(allowed: impl Fn(&str) -> bool) -> Vec<String> {
    let path = JOURNAL.lock().ok().and_then(|journal| journal.0.clone());
    let Some(path) = path else {
        return Vec::new();
    };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Vec::new();
    };
    let mut left = Vec::new();
    let mut failed = Vec::new();
    for name in text
        .lines()
        .map(str::trim)
        .filter(|name| allowed(name))
        .rev()
    {
        if let Err(error) = start(name) {
            left.insert(0, name.to_string());
            failed.push(format!("{name}: {error}"));
        }
    }
    let _ = std::fs::remove_file(&path);
    for name in left {
        note(&name, true);
    }
    failed
}

/// The services a cleanup stopped. Each one is started again by
/// `start_again`, or when this goes away for any other reason (an error, a
/// panic): a service that was running never stays stopped.
#[derive(Default)]
pub struct Stopped(Vec<String>);

impl Stopped {
    /// Stops the service if it runs. One asked to stop is started again
    /// later even if it was slow to stop.
    pub fn stop(&mut self, name: &str) -> Result<(), String> {
        #[cfg(windows)]
        {
            // In the journal once it is known to run and before it is asked
            // to stop: a resident ended right after still leaves its name.
            match imp::stop(name, || note(name, true)) {
                Ok(running) => {
                    if running {
                        self.0.push(name.to_string());
                    }
                    Ok(())
                }
                Err((asked, error)) => {
                    if asked {
                        self.0.push(name.to_string());
                    } else {
                        note(name, false);
                    }
                    Err(error)
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            Ok(())
        }
    }

    /// Starts them again, the last stopped first, and says which failed.
    pub fn start_again(mut self) -> Vec<String> {
        let names = std::mem::take(&mut self.0);
        names
            .into_iter()
            .rev()
            .filter_map(|name| start_noted(&name).err())
            .collect()
    }
}

impl Drop for Stopped {
    fn drop(&mut self) {
        for name in self.0.drain(..).rev() {
            let _ = start_noted(&name);
        }
    }
}

/// Starts a service this cleanup stopped; out of the journal once it runs.
fn start_noted(name: &str) -> Result<(), String> {
    start(name)?;
    note(name, false);
    Ok(())
}

/// Starts the service and waits until it runs.
pub fn start(name: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        imp::start(name)
    }
    #[cfg(not(windows))]
    {
        let _ = name;
        Ok(())
    }
}

/// The running instances of a per-user service (`CDPUserSvc_1a2b3`) that
/// belong to this process's session: another signed-in account's stay.
pub fn running_user_instances(prefix: &str) -> Vec<String> {
    #[cfg(windows)]
    {
        imp::running_user_instances(prefix)
    }
    #[cfg(not(windows))]
    {
        let _ = prefix;
        Vec::new()
    }
}

#[cfg(windows)]
mod imp {
    use std::time::{Duration, Instant};

    use windows::Win32::Foundation::ERROR_SERVICE_ALREADY_RUNNING;
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Services::{
        CloseServiceHandle, ControlService, ENUM_SERVICE_STATUS_PROCESSW, ENUM_SERVICE_TYPE,
        EnumServicesStatusExW, OpenSCManagerW, OpenServiceW, QueryServiceStatus,
        SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE,
        SERVICE_CONTROL_STOP, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START,
        SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE, SERVICE_STOP,
        SERVICE_STOPPED, StartServiceW,
    };
    use windows::core::HSTRING;

    use super::WAIT_SECONDS;

    /// Every kind of service, per-user instances included (SERVICE_TYPE_ALL).
    const EVERY_TYPE: ENUM_SERVICE_TYPE = ENUM_SERVICE_TYPE(0x3FF);

    struct Handle(SC_HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle came from OpenSCManagerW or OpenServiceW.
            unsafe {
                let _ = CloseServiceHandle(self.0);
            }
        }
    }

    fn manager(access: u32) -> Result<Handle, String> {
        // SAFETY: local machine, default database; the handle is closed on drop.
        unsafe { OpenSCManagerW(None, None, access) }
            .map(Handle)
            .map_err(|error| error.message().to_string())
    }

    fn open(name: &str) -> Result<Handle, String> {
        let scm = manager(SC_MANAGER_CONNECT)?;
        let access = SERVICE_STOP | SERVICE_START | SERVICE_QUERY_STATUS;
        // SAFETY: the name lives until the call returns.
        unsafe { OpenServiceW(scm.0, &HSTRING::from(name), access) }
            .map(Handle)
            .map_err(|error| format!("{name}: {}", error.message()))
    }

    fn state(service: &Handle) -> Result<SERVICE_STATUS_CURRENT_STATE, String> {
        let mut status = SERVICE_STATUS::default();
        // SAFETY: the status lives until the call returns.
        unsafe { QueryServiceStatus(service.0, &mut status) }
            .map(|()| status.dwCurrentState)
            .map_err(|error| error.message().to_string())
    }

    fn wait_for(
        service: &Handle,
        name: &str,
        wanted: SERVICE_STATUS_CURRENT_STATE,
    ) -> Result<(), String> {
        let since = Instant::now();
        while state(service)? != wanted {
            if since.elapsed() > Duration::from_secs(WAIT_SECONDS) {
                return Err(format!("{name}: no answer within {WAIT_SECONDS} s"));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        Ok(())
    }

    /// `Ok(true)`: it ran and is now stopped. The error says whether it was
    /// asked to stop all the same.
    /// `running` is called once the service is known to run, before it is
    /// asked to stop.
    pub fn stop(name: &str, running: impl FnOnce()) -> Result<bool, (bool, String)> {
        let service = open(name).map_err(|error| (false, error))?;
        if state(&service).map_err(|error| (false, error))? == SERVICE_STOPPED {
            return Ok(false);
        }
        running();
        let mut status = SERVICE_STATUS::default();
        // SAFETY: the status lives until the call returns.
        unsafe { ControlService(service.0, SERVICE_CONTROL_STOP, &mut status) }
            .map_err(|error| (false, format!("{name}: {}", error.message())))?;
        wait_for(&service, name, SERVICE_STOPPED).map_err(|error| (true, error))?;
        Ok(true)
    }

    pub fn start(name: &str) -> Result<(), String> {
        let service = open(name)?;
        // SAFETY: no arguments are passed.
        if let Err(error) = unsafe { StartServiceW(service.0, None) } {
            // Already started again by Windows (a trigger): that is fine.
            if error.code() != ERROR_SERVICE_ALREADY_RUNNING.to_hresult() {
                return Err(format!("{name}: {}", error.message()));
            }
        }
        wait_for(&service, name, SERVICE_RUNNING)
    }

    pub fn running_user_instances(prefix: &str) -> Vec<String> {
        let Ok(scm) = manager(SC_MANAGER_ENUMERATE_SERVICE) else {
            return Vec::new();
        };
        let mut session = 0u32;
        // SAFETY: plain out parameter.
        if unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }.is_err() {
            return Vec::new();
        }
        let mut needed = 0u32;
        let mut count = 0u32;
        // SAFETY: the first call only asks for the size.
        let _ = unsafe {
            EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                EVERY_TYPE,
                SERVICE_STATE_ALL,
                None,
                &mut needed,
                &mut count,
                None,
                None,
            )
        };
        if needed == 0 {
            return Vec::new();
        }
        // u64 items keep the buffer aligned for the structures written in it.
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        // SAFETY: the buffer has `needed` bytes and lives until it is read below.
        let listed = unsafe {
            EnumServicesStatusExW(
                scm.0,
                SC_ENUM_PROCESS_INFO,
                EVERY_TYPE,
                SERVICE_STATE_ALL,
                Some(std::slice::from_raw_parts_mut(
                    buffer.as_mut_ptr().cast::<u8>(),
                    needed as usize,
                )),
                &mut needed,
                &mut count,
                None,
                None,
            )
        };
        if listed.is_err() {
            return Vec::new();
        }
        // SAFETY: Windows wrote `count` structures at the start of the buffer.
        let entries = unsafe {
            std::slice::from_raw_parts(
                buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                count as usize,
            )
        };
        let prefix = prefix.to_lowercase();
        entries
            .iter()
            .filter(|entry| entry.ServiceStatusProcess.dwCurrentState == SERVICE_RUNNING)
            .filter_map(|entry| {
                // SAFETY: the name points into the same buffer.
                let name = unsafe { entry.lpServiceName.to_string() }.ok()?;
                let pid = entry.ServiceStatusProcess.dwProcessId;
                let mut owner = 0u32;
                // SAFETY: plain out parameter.
                let same =
                    unsafe { ProcessIdToSessionId(pid, &mut owner) }.is_ok() && owner == session;
                (name.to_lowercase().starts_with(&prefix) && same).then_some(name)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_journal_starts_only_allowed_services_and_keeps_those_that_fail() {
        let dir = std::env::temp_dir().join(format!("afla-journal-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        super::keep_journal(&dir);
        let file = dir.join(super::JOURNAL_FILE);
        // A name the file can't make the resident start, and one it may
        // (which does not exist, so starting it fails and is reported).
        std::fs::write(&file, "Spooler\nAFLA-no-such-service").unwrap();
        let failed = super::recover(|name| name == "AFLA-no-such-service");
        assert_eq!(failed.len(), 1);
        assert!(failed[0].starts_with("AFLA-no-such-service"));
        // The one that failed stays for the next resident; Spooler is gone.
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "AFLA-no-such-service"
        );
        // The journal follows what is stopped and running again.
        super::note("wuauserv", true);
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "AFLA-no-such-service\nwuauserv"
        );
        super::note("wuauserv", false);
        super::note("AFLA-no-such-service", false);
        assert!(!file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
