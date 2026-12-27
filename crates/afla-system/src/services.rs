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

/// What this PC says of how it is used, for "Tailored services". What
/// is not here is not known, and counts as used.
#[cfg(windows)]
pub fn plan_facts() -> afla_core::service_plan::Facts {
    use std::collections::{BTreeMap, HashSet};

    use afla_core::service_plan::{Facts, Use, app_folder};
    use windows::Win32::NetworkManagement::IpHelper::{IF_TYPE_IEEE80211, IF_TYPE_WWANPP};
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    use crate::installed::registry::{dword, string, subkeys};

    const SERVICES: &str = r"SYSTEM\CurrentControlSet\Services";
    // Windows' classes of devices.
    const BLUETOOTH: &str = "{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}";
    const SCANNER: &str = "{6bdd1fc6-810f-11d0-bec7-08002be2092f}";
    const CAMERA: &str = "{ca3e7ab9-b4c3-4ae6-8251-579ef933890f}";
    const BIOMETRIC: &str = "{53d29ef7-377c-4d14-864b-eb3a85769359}";
    const CARD_READER: &str = "{50dd5230-ba8a-11d1-bf5d-0000f805f530}";
    const SENSOR: &str = "{5175d334-c371-4806-b3ba-71fd53c9258d}";

    let number = |key: &str, name: &str| dword(HKEY_LOCAL_MACHINE, key, name);
    let start = |name: &str| number(&format!(r"{SERVICES}\{name}"), "Start");
    let mut uses = BTreeMap::new();
    // Already turned off, or not on this PC: not used. The answers below know
    // better.
    for use_ in Use::ALL {
        uses.insert(use_, start(use_.main()).is_some_and(|start| start != 4));
    }
    // Rare ones, or of no use to the user: asked, never supposed.
    for use_ in [Use::Fax, Use::Maps, Use::Diagnostics] {
        uses.insert(use_, false);
    }
    let devices = crate::devices::with_drivers();
    // No device at all: they could not be read.
    if !devices.is_empty() {
        let has = |class: &str| {
            devices
                .iter()
                .any(|device| device.key.to_lowercase().starts_with(class))
        };
        uses.insert(Use::Camera, has(CAMERA) || has(SCANNER));
        uses.insert(Use::Biometrics, has(BIOMETRIC));
        uses.insert(Use::Cards, has(CARD_READER));
        uses.insert(Use::Tablet, has(SENSOR));
        // Kept only if it was not turned off.
        if !has(BLUETOOTH) {
            uses.insert(Use::Bluetooth, false);
        }
    }
    if let Some(kinds) = crate::network::card_kinds() {
        uses.insert(Use::Wifi, kinds.contains(&IF_TYPE_IEEE80211));
        uses.insert(Use::Sim, kinds.contains(&IF_TYPE_WWANPP));
    }
    let deny = number(
        r"SYSTEM\CurrentControlSet\Control\Terminal Server",
        "fDenyTSConnections",
    );
    uses.insert(Use::RemoteControl, deny == Some(0));
    let domain = string(
        HKEY_LOCAL_MACHINE,
        &format!(r"{SERVICES}\Tcpip\Parameters"),
        "Domain",
    );
    let joined = r"SYSTEM\CurrentControlSet\Control\CloudDomainJoin\JoinInfo";
    uses.insert(
        Use::Work,
        domain.is_some_and(|domain| !domain.is_empty())
            || !subkeys(HKEY_LOCAL_MACHINE, joined).is_empty(),
    );
    let flights = number(
        r"SOFTWARE\Microsoft\WindowsSelfHost\Applicability",
        "IsBuildFlightingEnabled",
    );
    uses.insert(Use::Insider, flights == Some(1));
    // Its own machines, Linux, or this Windows is inside one.
    let guest = string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Virtual Machine\Guest\Parameters",
        "HostName",
    );
    uses.insert(
        Use::Virtual,
        guest.is_some()
            || ["vmms", "vmcompute", "WSLService"]
                .iter()
                .any(|name| start(name).is_some_and(|start| start != 4)),
    );

    let mut starting: HashSet<String> = crate::startup::list()
        .iter()
        .filter(|entry| entry.enabled && !entry.windows)
        .filter_map(|entry| match entry.command.to_lowercase() {
            // A shortcut has the app's name, not its folder.
            link if link.ends_with(".lnk") => Path::new(&link)
                .file_stem()
                .map(|name| name.to_string_lossy().to_string()),
            _ => app_folder(&entry.command),
        })
        .collect();
    // The Store's apps keep theirs elsewhere: 2 is on, 4 is on by a policy.
    const STORE: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";
    for app in subkeys(HKEY_CURRENT_USER, STORE) {
        let key = format!(r"{STORE}\{app}");
        let on = subkeys(HKEY_CURRENT_USER, &key).iter().any(|task| {
            let state = dword(HKEY_CURRENT_USER, &format!(r"{key}\{task}"), "State");
            matches!(state, Some(2 | 4))
        });
        if let Some(name) = app.split('_').next().filter(|_| on) {
            starting.insert(name.to_lowercase());
        }
    }

    starting.extend(started_by_services());

    Facts {
        uses,
        online_by_wifi: crate::network::wifi_connected(),
        protected: subkeys(HKEY_LOCAL_MACHINE, SERVICES)
            .into_iter()
            .filter(|name| {
                number(&format!(r"{SERVICES}\{name}"), "LaunchProtected").is_some_and(|by| by != 0)
            })
            .map(|name| name.to_lowercase())
            .collect(),
        starting,
    }
}

/// The apps with a program open that their own service started: they need no
/// startup entry (Wallpaper Engine with its high priority start).
#[cfg(windows)]
fn started_by_services() -> Vec<String> {
    let Ok(mut system) = sysinfo::System::new() else {
        return Vec::new();
    };
    system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let app = |process: &sysinfo::Process| {
        afla_core::service_plan::app_folder(&process.exe()?.to_string_lossy())
    };
    // Services live in session 0, the user's programs in another one.
    let service = |pid: sysinfo::Pid| crate::resident::session_of(pid.as_u32()) == Some(0);
    system
        .processes()
        .iter()
        .filter_map(|(pid, process)| {
            let parent = process.parent().filter(|parent| service(*parent))?;
            let own = app(process).filter(|_| !service(*pid))?;
            (app(system.process(parent)?).as_ref() == Some(&own)).then_some(own)
        })
        .collect()
}

#[cfg(not(windows))]
pub fn plan_facts() -> afla_core::service_plan::Facts {
    Default::default()
}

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

/// Stops a service and the running ones that need it, does `between`, then
/// starts them all again, even if one was slow to stop.
pub fn restart(name: &str, between: impl FnOnce()) -> Result<(), String> {
    #[cfg(windows)]
    {
        let needing = imp::dependents(name)?;
        let stopped = imp::stop_all(name);
        if stopped.is_ok() {
            between();
        }
        let mut result = stopped.and_then(|()| start(name));
        for other in needing.iter().rev() {
            result = result.and(start(other));
        }
        result
    }
    #[cfg(not(windows))]
    {
        let _ = (name, between);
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

/// The Services page (PRD §6.9): the list with what Windows says of each, and
/// the changes the resident makes.
#[cfg(windows)]
#[cfg(test)]
use imp::is_model;
pub use imp::{known, list, runnable, set_start, start_values, stop_all};

#[cfg(windows)]
mod imp {
    use std::collections::{HashMap, HashSet};
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use afla_core::services::{Service, StartKind};
    use windows::Win32::Foundation::ERROR_SERVICE_ALREADY_RUNNING;
    use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, REG_DWORD, RegSetKeyValueW};
    use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows::Win32::System::Services::{
        ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
        ENUM_SERVICE_STATUS_PROCESSW, ENUM_SERVICE_STATUSW, ENUM_SERVICE_TYPE,
        EnumDependentServicesW, EnumServicesStatusExW, OpenSCManagerW, OpenServiceW,
        QUERY_SERVICE_CONFIGW, QueryServiceConfig2W, QueryServiceConfigW, QueryServiceStatus,
        SC_ENUM_PROCESS_INFO, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE,
        SERVICE_ACTIVE, SERVICE_CHANGE_CONFIG, SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
        SERVICE_CONFIG_DESCRIPTION, SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO,
        SERVICE_DESCRIPTIONW, SERVICE_ENUMERATE_DEPENDENTS, SERVICE_ERROR, SERVICE_NO_CHANGE,
        SERVICE_QUERY_CONFIG, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START,
        SERVICE_START_TYPE, SERVICE_STATE_ALL, SERVICE_STATUS, SERVICE_STATUS_CURRENT_STATE,
        SERVICE_STOP, SERVICE_STOPPED, StartServiceW,
    };
    use windows::core::HSTRING;

    use super::WAIT_SECONDS;
    use crate::installed::registry;

    /// Where the registry keeps the services.
    const KEY: &str = r"SYSTEM\CurrentControlSet\Services\";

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
        open_for(&scm, name, access)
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

    /// One service as the service manager lists it.
    struct Listed {
        name: String,
        title: String,
        kind: u32,
        running: bool,
        pid: u32,
    }

    /// Reads a list the service manager writes in a buffer: `ask` is called
    /// first without one, to learn its size.
    fn read_list<T, R>(
        ask: impl Fn(Option<&mut [u8]>, &mut u32, &mut u32) -> windows::core::Result<()>,
        read: impl Fn(&T) -> Option<R>,
    ) -> Vec<R> {
        let (mut needed, mut count) = (0u32, 0u32);
        let _ = ask(None, &mut needed, &mut count);
        if needed == 0 {
            return Vec::new();
        }
        // u64 items keep the buffer aligned for the structures written in it.
        let mut buffer = vec![0u64; (needed as usize).div_ceil(8)];
        // SAFETY: the same memory seen as bytes, `needed` of them.
        let bytes = unsafe {
            std::slice::from_raw_parts_mut(buffer.as_mut_ptr().cast::<u8>(), needed as usize)
        };
        if ask(Some(bytes), &mut needed, &mut count).is_err() {
            return Vec::new();
        }
        // SAFETY: Windows wrote `count` structures at the start of the buffer,
        // and their texts point into it.
        let entries =
            unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<T>(), count as usize) };
        entries.iter().filter_map(read).collect()
    }

    /// Every service, drivers left out.
    fn listed() -> Vec<Listed> {
        /// The bits of drivers in a service's type.
        const DRIVERS: u32 = 0x0F;
        let Ok(scm) = manager(SC_MANAGER_ENUMERATE_SERVICE) else {
            return Vec::new();
        };
        read_list(
            |buffer, needed, count| {
                // SAFETY: the buffer, when there is one, lives until the call returns.
                unsafe {
                    EnumServicesStatusExW(
                        scm.0,
                        SC_ENUM_PROCESS_INFO,
                        EVERY_TYPE,
                        SERVICE_STATE_ALL,
                        buffer,
                        needed,
                        count,
                        None,
                        None,
                    )
                }
            },
            |entry: &ENUM_SERVICE_STATUS_PROCESSW| {
                let status = &entry.ServiceStatusProcess;
                if status.dwServiceType.0 & DRIVERS != 0 {
                    return None;
                }
                Some(Listed {
                    // SAFETY: the texts point into the buffer being read.
                    name: unsafe { entry.lpServiceName.to_string() }.ok()?,
                    // SAFETY: as above.
                    title: unsafe { entry.lpDisplayName.to_string() }.unwrap_or_default(),
                    kind: status.dwServiceType.0,
                    running: status.dwCurrentState == SERVICE_RUNNING,
                    pid: status.dwProcessId,
                })
            },
        )
    }

    /// A signed-in account's copy of a per-user service (`CDPUserSvc_1a2b3`).
    const USER_INSTANCE: u32 = 0x80;
    /// A per-user service, copies and their model alike.
    const USER_SERVICE: u32 = 0x40;

    /// The running services of this process's session.
    fn in_this_session(services: &[Listed]) -> impl Iterator<Item = &Listed> {
        let mut session = 0u32;
        // SAFETY: plain out parameter.
        let known = unsafe { ProcessIdToSessionId(std::process::id(), &mut session) }.is_ok();
        services.iter().filter(move |service| {
            let mut owner = 0u32;
            known
                && service.running
                // SAFETY: plain out parameter.
                && unsafe { ProcessIdToSessionId(service.pid, &mut owner) }.is_ok()
                && owner == session
        })
    }

    pub fn running_user_instances(prefix: &str) -> Vec<String> {
        let prefix = prefix.to_lowercase();
        in_this_session(&listed())
            .filter(|service| service.name.to_lowercase().starts_with(&prefix))
            .map(|service| service.name.clone())
            .collect()
    }

    /// The end of the names of this account's copies (`_1a2b3`).
    fn session_suffix(services: &[Listed]) -> Option<String> {
        in_this_session(services)
            .find(|service| service.kind & USER_INSTANCE != 0)
            .and_then(|service| Some(service.name[service.name.rfind('_')?..].to_string()))
    }

    /// The service's exact name, if this PC has it: never a driver's.
    pub fn known(name: &str) -> Option<String> {
        listed()
            .into_iter()
            .map(|service| service.name)
            .find(|known| known.eq_ignore_ascii_case(name))
    }

    /// The service to start or stop for `name`: this account's copy of a
    /// per-user one, whose model never runs.
    pub fn runnable(name: &str) -> Option<String> {
        let services = listed();
        let service = services
            .iter()
            .find(|service| service.name.eq_ignore_ascii_case(name))?;
        if !is_model(service.kind) {
            return Some(service.name.clone());
        }
        Some(format!("{}{}", service.name, session_suffix(&services)?))
    }

    fn open_for(scm: &Handle, name: &str, access: u32) -> Result<Handle, String> {
        // SAFETY: the name lives until the call returns.
        unsafe { OpenServiceW(scm.0, &HSTRING::from(name), access) }
            .map(Handle)
            .map_err(|error| format!("{name}: {}", error.message()))
    }

    /// The running services that need `name`, in the order to stop them.
    pub fn dependents(name: &str) -> Result<Vec<String>, String> {
        let scm = manager(SC_MANAGER_CONNECT)?;
        let service = open_for(&scm, name, SERVICE_ENUMERATE_DEPENDENTS)?;
        Ok(read_list(
            |buffer, needed, count| {
                let size = buffer.as_ref().map_or(0, |bytes| bytes.len() as u32);
                let place = buffer.map(|bytes| bytes.as_mut_ptr().cast());
                // SAFETY: the buffer, when there is one, lives until the call returns.
                unsafe {
                    EnumDependentServicesW(service.0, SERVICE_ACTIVE, place, size, needed, count)
                }
            },
            // SAFETY: the name points into the buffer being read.
            |entry: &ENUM_SERVICE_STATUSW| unsafe { entry.lpServiceName.to_string() }.ok(),
        ))
    }

    /// Stops the service, after the running ones that need it.
    pub fn stop_all(name: &str) -> Result<(), String> {
        for dependent in dependents(name)? {
            stop(&dependent, || {}).map_err(|(_, error)| error)?;
        }
        stop(name, || {}).map(|_| ()).map_err(|(_, error)| error)
    }

    /// Of the two ways Microsoft gives for the model of a per-user service,
    /// the registry is for when the service manager refuses.
    pub fn set_start(name: &str, kind: StartKind) -> Result<(), String> {
        let key = format!("{KEY}{name}");
        configure(name, kind).or_else(|error| {
            match registry::dword(HKEY_LOCAL_MACHINE, &key, "Type") {
                Some(of) if is_model(of) => write_start(&key, kind),
                _ => Err(error),
            }
        })
    }

    pub fn is_model(kind: u32) -> bool {
        kind & USER_SERVICE != 0 && kind & USER_INSTANCE == 0
    }

    fn write_start(key: &str, kind: StartKind) -> Result<(), String> {
        let delayed = match kind {
            StartKind::Automatic => Some(("DelayedAutostart", 0)),
            StartKind::Delayed => Some(("DelayedAutostart", 1)),
            _ => None,
        };
        for (name, value) in [("Start", kind.number())].into_iter().chain(delayed) {
            // SAFETY: the texts and the number live until the call returns.
            unsafe {
                RegSetKeyValueW(
                    HKEY_LOCAL_MACHINE,
                    &HSTRING::from(key),
                    &HSTRING::from(name),
                    REG_DWORD.0,
                    Some((&raw const value).cast()),
                    size_of::<u32>() as u32,
                )
            }
            .ok()
            .map_err(|error| format!("{key}: {}", error.message()))?;
        }
        Ok(())
    }

    fn configure(name: &str, kind: StartKind) -> Result<(), String> {
        let scm = manager(SC_MANAGER_CONNECT)?;
        let service = open_for(&scm, name, SERVICE_CHANGE_CONFIG)?;
        let failed = |error: windows::core::Error| format!("{name}: {}", error.message());
        // SAFETY: everything but the start type is "no change".
        unsafe {
            ChangeServiceConfigW(
                service.0,
                ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
                SERVICE_START_TYPE(kind.number()),
                SERVICE_ERROR(SERVICE_NO_CHANGE),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            )
        }
        .map_err(failed)?;
        if matches!(kind, StartKind::Automatic | StartKind::Delayed) {
            let delayed = SERVICE_DELAYED_AUTO_START_INFO {
                fDelayedAutostart: (kind == StartKind::Delayed).into(),
            };
            // SAFETY: the structure lives until the call returns.
            unsafe {
                ChangeServiceConfig2W(
                    service.0,
                    SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                    Some((&raw const delayed).cast()),
                )
            }
            .map_err(failed)?;
        }
        Ok(())
    }

    /// `Start` and `DelayedAutostart` as the registry holds them.
    pub fn start_values(name: &str) -> Option<(u32, Option<u32>)> {
        let key = format!("{KEY}{name}");
        Some((
            registry::dword(HKEY_LOCAL_MACHINE, &key, "Start")?,
            registry::dword(HKEY_LOCAL_MACHINE, &key, "DelayedAutostart"),
        ))
    }

    /// Calls `ask` for a structure with its texts after it, and reads it.
    fn read_config<T, R>(
        ask: impl Fn(&mut [u8], &mut u32) -> windows::core::Result<()>,
        read: impl Fn(&T) -> R,
    ) -> Option<R> {
        // 8 KB is the most Windows gives for either of the two asked here.
        let mut buffer = vec![0u64; 1024];
        // SAFETY: the same memory seen as bytes.
        let bytes =
            unsafe { std::slice::from_raw_parts_mut(buffer.as_mut_ptr().cast::<u8>(), 8192) };
        ask(bytes, &mut 0).ok()?;
        // SAFETY: Windows wrote the structure at the start of the buffer.
        Some(read(unsafe { &*buffer.as_ptr().cast::<T>() }))
    }

    fn text(place: windows::core::PWSTR) -> String {
        if place.is_null() {
            return String::new();
        }
        // SAFETY: a text of Windows' in the buffer being read.
        unsafe { place.to_string() }.unwrap_or_default()
    }

    /// Texts one after the other, each ended by a zero, until an empty one.
    fn texts(mut place: windows::core::PWSTR) -> Vec<String> {
        let mut found = Vec::new();
        while !place.is_null() {
            let one = text(place);
            if one.is_empty() {
                break;
            }
            // SAFETY: the next text starts after this one's zero.
            place.0 = unsafe { place.0.add(one.encode_utf16().count() + 1) };
            found.push(one);
        }
        found
    }

    pub fn list() -> Vec<Service> {
        let services = listed();
        let Ok(scm) = manager(SC_MANAGER_CONNECT) else {
            return Vec::new();
        };
        let suffix = session_suffix(&services);
        let running: HashSet<&str> = services
            .iter()
            .filter(|service| service.running)
            .map(|service| service.name.as_str())
            .collect();
        // Many services share a program: each is read once.
        let mut makers: HashMap<PathBuf, String> = HashMap::new();
        services
            .iter()
            .filter(|service| service.kind & USER_INSTANCE == 0)
            .filter_map(|service| {
                let (start, delayed) = start_values(&service.name)?;
                let handle = open_for(&scm, &service.name, SERVICE_QUERY_CONFIG).ok();
                let config = handle.as_ref().and_then(|handle| {
                    read_config(
                        |bytes, needed| {
                            let size = bytes.len() as u32;
                            let place = bytes.as_mut_ptr().cast();
                            // SAFETY: Windows writes at most `size` bytes.
                            unsafe { QueryServiceConfigW(handle.0, Some(place), size, needed) }
                        },
                        |config: &QUERY_SERVICE_CONFIGW| {
                            (
                                text(config.lpBinaryPathName),
                                text(config.lpServiceStartName),
                                texts(config.lpDependencies),
                            )
                        },
                    )
                });
                let (command, account, mut needs) = config.unwrap_or_default();
                // A name after "+" is a group of drivers, not a service.
                needs.retain(|name| !name.starts_with('+'));
                let description = handle.as_ref().and_then(|handle| {
                    read_config(
                        |bytes, needed| {
                            let level = SERVICE_CONFIG_DESCRIPTION;
                            // SAFETY: Windows writes at most the buffer's bytes.
                            unsafe { QueryServiceConfig2W(handle.0, level, Some(bytes), needed) }
                        },
                        |described: &SERVICE_DESCRIPTIONW| text(described.lpDescription),
                    )
                });
                let file = program(&service.name, &command);
                let company = makers
                    .entry(file.clone())
                    .or_insert_with(|| crate::exe_info::company(&file).unwrap_or_default())
                    .clone();
                // The model of a per-user service never runs: its copy does.
                let own = suffix
                    .as_ref()
                    .map(|suffix| format!("{}{suffix}", service.name));
                Some(Service {
                    running: service.running
                        || own.is_some_and(|own| running.contains(own.as_str())),
                    windows: is_windows(&file, &company),
                    start: StartKind::from_registry(start, delayed == Some(1))?,
                    name: service.name.clone(),
                    title: service.title.clone(),
                    description: description.unwrap_or_default(),
                    company,
                    command,
                    account,
                    needs,
                })
            })
            .collect()
    }

    /// The file that does the work: for one hosted by `svchost`, its library.
    fn program(name: &str, command: &str) -> PathBuf {
        let program = afla_core::startup::program_path(command);
        if program.to_lowercase().ends_with(r"\svchost.exe") {
            let library = [format!(r"{KEY}{name}\Parameters"), format!("{KEY}{name}")]
                .iter()
                .find_map(|key| registry::string(HKEY_LOCAL_MACHINE, key, "ServiceDll"));
            if let Some(library) = library {
                return PathBuf::from(library);
            }
        }
        PathBuf::from(program)
    }

    /// Microsoft's file in Windows' folder, or Defender's in its own.
    fn is_windows(file: &Path, company: &str) -> bool {
        let path = file.to_string_lossy().to_lowercase();
        let windows = crate::processes::windows_dir()
            .to_string_lossy()
            .to_lowercase();
        company.to_lowercase().contains("microsoft")
            && (path.starts_with(&format!(r"{windows}\")) || path.contains(r"\windows defender"))
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_per_user_service_and_its_copies() {
        // The model, this account's copy, a common service.
        assert!(super::is_model(0x60));
        assert!(!super::is_model(0xE0));
        assert!(!super::is_model(0x20));
    }

    /// Reads only: what would be proposed on this PC with no answer given.
    #[test]
    #[ignore]
    fn prints_the_plan_of_this_pc() {
        let since = std::time::Instant::now();
        let facts = super::plan_facts();
        println!("{:?}\n{facts:#?}", since.elapsed());
        let list = super::list();
        let none = std::collections::HashMap::new();
        for row in afla_core::service_plan::plan(&list, &none, &facts, &Default::default()) {
            let service = row.service;
            println!(
                "{}\t{:?}\t{:?}\t{}",
                service.name, service.start, row.state, row.picked
            );
        }
    }

    /// Reads only: lists the real services of this PC.
    #[test]
    #[ignore]
    fn prints_the_real_services() {
        let since = std::time::Instant::now();
        let list = super::list();
        println!("{} services in {:?}", list.len(), since.elapsed());
        for s in list {
            println!(
                "{}\t{:?}\t{}\t{}\t{}\t{}\t{:?}\t{}",
                s.name, s.start, s.running, s.windows, s.company, s.title, s.needs, s.description
            );
        }
    }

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
