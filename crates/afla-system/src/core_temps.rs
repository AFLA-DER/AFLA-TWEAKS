//! Reads the temperature of each core of the processor through PawnIO: a
//! signed driver, free and open source, that runs only modules signed by its
//! author. The app installs it only after the user's yes, and brings neither
//! the driver nor the modules with it. Reading needs the administrator, so it
//! runs in the resident, which only answers with degrees: no address, no
//! register and no command comes from the window.

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::JoinHandle;
use std::time::Duration;

use afla_core::core_temps::CoreTemps;

use crate::cleanup::run_quietly;
use crate::drivers::{download, system32};
use crate::recovery::{kit_dir, secure_folder};

/// PawnIO in WinGet's catalog.
pub const PAWNIO: &str = "namazso.PawnIO";

/// PawnIO's modules, always this release: any other file is refused.
const MODULES: &str =
    "https://github.com/namazso/PawnIO.Modules/releases/download/0.2.12/release_0_2_12.zip";
const MODULES_SHA256: &str = "09698897ce19b92f1043a2e322cfcf0b1fe823e0b576971b178a65244fb0af9d";
/// The ones the app uses, with their license: for the cores and for the
/// memory's chips (`ram_chip`). They come together.
const FILES: [&str; 6] = [
    "COPYING",
    "RyzenSMU.bin",
    "AMDFamily17.bin",
    "IntelMSR.bin",
    "SmbusPIIX4.bin",
    "SmbusI801.bin",
];

/// What the modules are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum For {
    Cores,
    Memory,
}

impl For {
    /// Those it needs: who turned the cores on with an older version of the
    /// app has only theirs.
    fn files(self) -> &'static [&'static str] {
        match self {
            Self::Cores => &FILES[..4],
            Self::Memory => &FILES[4..],
        }
    }
}

/// Without questions for this long the driver is let go.
const IDLE: Duration = Duration::from_secs(10);
const WITHIN: Duration = Duration::from_secs(5);

/// What the PC still lacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing {
    PawnIo,
    Modules,
    Nothing,
}

pub fn missing(what: For) -> Missing {
    if !imp::library().is_some_and(|library| library.is_file()) {
        Missing::PawnIo
    } else if !has_modules(&folder(), what.files()) {
        Missing::Modules
    } else {
        Missing::Nothing
    }
}

/// Where the modules are: only administrators write there.
fn folder() -> PathBuf {
    kit_dir().join("PawnIO")
}

fn has_modules(folder: &Path, names: &[&str]) -> bool {
    names.iter().all(|name| folder.join(name).is_file())
}

/// Downloads PawnIO's modules and keeps those the app uses. When it fails only
/// those that were already there stay.
pub(crate) fn prepare(what: For) -> Result<(), String> {
    let folder = folder();
    if has_modules(&folder, what.files()) {
        return Ok(());
    }
    let new: Vec<&str> = FILES
        .into_iter()
        .filter(|name| !folder.join(name).is_file())
        .collect();
    secure_folder(&kit_dir())?;
    secure_folder(&folder)?;
    let zip = folder.join("moduli.zip");
    let more = ["--location", "--proto-redir", "=https", "--max-time", "120"];
    let done = download(MODULES, &zip, &more).and_then(|()| unpack(&zip, &folder));
    let _ = std::fs::remove_file(&zip);
    if done.is_err() {
        remove_from(&folder, &new);
    }
    done
}

fn unpack(zip: &Path, folder: &Path) -> Result<(), String> {
    if crate::install::sha256_file(zip).as_deref() != Some(MODULES_SHA256) {
        return Err("PawnIO's modules are not the expected file".into());
    }
    let (from, to) = (zip.to_string_lossy(), folder.to_string_lossy());
    let mut args = vec!["-xf", &from, "-C", &to];
    args.extend(FILES);
    let tar = system32("tar.exe");
    let (code, _, error) = run_quietly(&tar, None, &args, Duration::from_secs(30))?;
    if code == 0 && has_modules(folder, &FILES) {
        Ok(())
    } else {
        Err(format!("tar {code}: {}", error.trim()))
    }
}

/// Deletes the modules; PawnIO is a program of its own and stays.
pub(crate) fn remove() {
    remove_from(&folder(), &FILES);
}

fn remove_from(folder: &Path, names: &[&str]) {
    for name in names {
        let _ = std::fs::remove_file(folder.join(name));
    }
    // Only when nothing is left in it.
    let _ = std::fs::remove_dir(folder);
}

/// PawnIO's own uninstaller, beside its library.
fn uninstaller() -> Result<PathBuf, String> {
    imp::library()
        .map(|library| library.with_file_name("uninstall.exe"))
        .filter(|program| program.is_file())
        .ok_or_else(|| "PawnIO's uninstaller is not there".into())
}

/// Uninstalls PawnIO, for every program that uses it, and the app's modules
/// with it. For the resident, which has the rights.
pub(crate) fn uninstall() -> Result<(), String> {
    let program = uninstaller()?;
    let_go();
    // As in Windows' own entry for it.
    let args = ["-uninstall", "-silent"];
    let (code, _, error) = run_quietly(&program, None, &args, Duration::from_secs(120))?;
    if !gone() {
        return Err(format!("PawnIO {code}: {}", error.trim()));
    }
    remove();
    Ok(())
}

/// The same from the window, where there is no resident with the rights:
/// Windows asks the user. The modules (84 KB) stay, in a folder of the
/// administrator's, until the app itself is uninstalled.
pub fn uninstall_as_admin() -> Result<(), String> {
    let program = uninstaller()?;
    let done = crate::schedule::run_elevated(&program.to_string_lossy(), "-uninstall -silent");
    // It may ask for a restart with a code that is not zero.
    if done.is_err() && program.is_file() {
        return done;
    }
    gone().then_some(()).ok_or_else(|| "PawnIO".into())
}

/// The uninstaller may end a moment before its last file.
fn gone() -> bool {
    let there = || imp::library().is_some_and(|library| library.is_file());
    for _ in 0..40 {
        if !there() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    !there()
}

type Answer = Sender<Result<CoreTemps, String>>;
type Reading = (Sender<Answer>, JoinHandle<()>);

/// The thread that holds the driver while someone asks.
static READER: Mutex<Option<Reading>> = Mutex::new(None);

/// Closes the driver now, without waiting for `IDLE`.
fn let_go() {
    let reader = READER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .take();
    if let Some((sender, thread)) = reader {
        drop(sender);
        let _ = thread.join();
    }
}

/// One reading. The driver stays open between readings close to each other.
pub fn read() -> Result<CoreTemps, String> {
    let (reply, answer) = channel();
    let mut reader = READER
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let sent = reader
        .as_ref()
        .is_some_and(|(reader, _)| reader.send(reply.clone()).is_ok());
    if !sent {
        let (sender, inbox) = channel();
        let _ = sender.send(reply.clone());
        let thread = std::thread::Builder::new()
            .name("afla-core-temps".into())
            .spawn(move || serve(&inbox))
            .map_err(|error| error.to_string())?;
        *reader = Some((sender, thread));
    }
    drop((reader, reply));
    answer
        .recv_timeout(WITHIN)
        .unwrap_or_else(|_| Err("no answer from the driver".into()))
}

fn serve(inbox: &Receiver<Answer>) {
    let reader = imp::Reader::open();
    while let Ok(answer) = inbox.recv_timeout(IDLE) {
        match &reader {
            Ok(reader) => {
                let _ = answer.send(reader.read());
            }
            // The next question tries again from the start.
            Err(error) => {
                let _ = answer.send(Err(error.clone()));
                break;
            }
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::PathBuf;

    use afla_core::core_temps::CoreTemps;

    pub fn library() -> Option<PathBuf> {
        None
    }

    pub struct Reader;

    impl Reader {
        pub fn open() -> Result<Self, String> {
            Err("Windows only".into())
        }

        pub fn read(&self) -> Result<CoreTemps, String> {
            Err("Windows only".into())
        }
    }
}

/// PawnIO itself, for the other readings too (`ram_chip`).
#[cfg(windows)]
pub(crate) mod driver {
    pub(crate) use super::imp::{Library, Lock, Module, failed, processor};
}

#[cfg(windows)]
mod imp {
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::Duration;

    use afla_core::core_temps::{
        CoreTemps, intel, intel_valid, ryzen_cores, ryzen_off_registers, ryzen_package,
        ryzen_places, unless_silent,
    };
    use windows::Win32::Foundation::{
        CloseHandle, FreeLibrary, HANDLE, HMODULE, WAIT_ABANDONED, WAIT_OBJECT_0,
    };
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32,
        LoadLibraryExW,
    };
    use windows::Win32::System::SystemInformation::{
        GetLogicalProcessorInformation, RelationProcessorCore, SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
    };
    use windows::Win32::System::Threading::{
        CreateMutexW, GetCurrentThread, OpenMutexW, ReleaseMutex, SYNCHRONIZATION_SYNCHRONIZE,
        SetThreadAffinityMask, WaitForSingleObject,
    };
    use windows::Win32::UI::Shell::FOLDERID_ProgramFiles;
    use windows::core::{HRESULT, HSTRING, PCSTR, PCWSTR, s, w};

    /// What Windows gives for any function of a library.
    type Function = unsafe extern "system" fn() -> isize;
    type Open = unsafe extern "system" fn(*mut HANDLE) -> HRESULT;
    type Load = unsafe extern "system" fn(HANDLE, *const u8, usize) -> HRESULT;
    type Execute = unsafe extern "system" fn(
        HANDLE,
        PCSTR,
        *const u64,
        usize,
        *mut u64,
        usize,
        *mut usize,
    ) -> HRESULT;
    type Close = unsafe extern "system" fn(HANDLE) -> HRESULT;

    const PROCESSOR: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    /// The table's page: no module gives more.
    const TABLE: usize = 4096 / 8;
    /// The register with a Ryzen's temperature.
    const RYZEN_TEMPERATURE: u64 = 0x5_9800;
    const INTEL_CORE: u64 = 0x19C;
    const INTEL_LIMIT: u64 = 0x1A2;
    const INTEL_PACKAGE: u64 = 0x1B1;

    /// PawnIO's library in Program Files, where only administrators write:
    /// the folder comes from Windows, not from a variable the user can set.
    pub fn library() -> Option<PathBuf> {
        let folder = crate::shortcuts::known(&FOLDERID_ProgramFiles).ok()?;
        Some(folder.join(r"PawnIO\PawnIOLib.dll"))
    }

    pub(crate) fn failed(what: &str, code: HRESULT) -> String {
        format!("PawnIO, {what}: 0x{:08X}", code.0)
    }

    /// What Windows says of the processor.
    pub(crate) fn processor(name: &str) -> String {
        crate::installed::machine_text(PROCESSOR, name).unwrap_or_default()
    }

    /// PawnIO's library, as its header (`PawnIOLib.h`) declares it.
    pub(crate) struct Library {
        module: HMODULE,
        open: Open,
        load: Load,
        execute: Execute,
        close: Close,
    }

    impl Library {
        pub(crate) fn load() -> Result<Rc<Self>, String> {
            let path = library()
                .filter(|path| path.is_file())
                .ok_or("PawnIO is not installed")?;
            let flags = LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32;
            // SAFETY: a full path, and only Windows' folders for what it needs.
            let module = unsafe { LoadLibraryExW(&HSTRING::from(path.as_os_str()), None, flags) }
                .map_err(|error| format!("PawnIO: {}", error.message()))?;
            // SAFETY: the names and their signatures are those of the header.
            let found = unsafe {
                (|| {
                    Some(Self {
                        module,
                        open: std::mem::transmute::<Function, Open>(GetProcAddress(
                            module,
                            s!("pawnio_open"),
                        )?),
                        load: std::mem::transmute::<Function, Load>(GetProcAddress(
                            module,
                            s!("pawnio_load"),
                        )?),
                        execute: std::mem::transmute::<Function, Execute>(GetProcAddress(
                            module,
                            s!("pawnio_execute"),
                        )?),
                        close: std::mem::transmute::<Function, Close>(GetProcAddress(
                            module,
                            s!("pawnio_close"),
                        )?),
                    })
                })()
            };
            match found {
                Some(library) => Ok(Rc::new(library)),
                None => {
                    // SAFETY: loaded above, and nothing of it is in use.
                    let _ = unsafe { FreeLibrary(module) };
                    Err("PawnIO's library is not the expected one".into())
                }
            }
        }
    }

    impl Drop for Library {
        fn drop(&mut self) {
            // SAFETY: loaded in `load`; no module outlives it (they hold it).
            let _ = unsafe { FreeLibrary(self.module) };
        }
    }

    /// A module at work in the driver.
    pub(crate) struct Module {
        library: Rc<Library>,
        handle: HANDLE,
    }

    impl Module {
        pub(crate) fn load(library: &Rc<Library>, name: &str) -> Result<Self, String> {
            let file = super::folder().join(name);
            let blob =
                std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
            let mut handle = HANDLE::default();
            // SAFETY: the handle is written only on success.
            let code = unsafe { (library.open)(&mut handle) };
            if code.is_err() {
                return Err(failed("open", code));
            }
            let module = Self {
                library: library.clone(),
                handle,
            };
            // SAFETY: the blob and its size; the driver checks its signature.
            let code = unsafe { (library.load)(handle, blob.as_ptr(), blob.len()) };
            if code.is_err() {
                return Err(failed(name, code));
            }
            Ok(module)
        }

        /// Calls `name`, which gives back at most `N` numbers.
        pub(crate) fn call<const N: usize>(
            &self,
            name: PCSTR,
            input: &[u64],
        ) -> Result<[u64; N], String> {
            self.send(name, input).map_err(|code| failed("read", code))
        }

        /// The same, for who needs to know how it failed.
        pub(crate) fn send<const N: usize>(
            &self,
            name: PCSTR,
            input: &[u64],
        ) -> Result<[u64; N], HRESULT> {
            let mut output = [0; N];
            let mut returned = 0;
            // SAFETY: both buffers come with their own sizes.
            let code = unsafe {
                (self.library.execute)(
                    self.handle,
                    name,
                    input.as_ptr(),
                    input.len(),
                    output.as_mut_ptr(),
                    N,
                    &mut returned,
                )
            };
            if code.is_ok() { Ok(output) } else { Err(code) }
        }
    }

    impl Drop for Module {
        fn drop(&mut self) {
            // SAFETY: opened in `load`.
            let _ = unsafe { (self.library.close)(self.handle) };
        }
    }

    /// The lock every monitoring program takes to talk to one of the PC's
    /// buses, so two of them never mix their questions.
    pub(crate) struct Lock(HANDLE);

    impl Lock {
        pub(crate) fn open(name: PCWSTR) -> Result<Self, String> {
            // SAFETY: a constant name; the handle is closed in `drop`.
            unsafe {
                OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, name)
                    .or_else(|_| CreateMutexW(None, false, name))
            }
            .map(Self)
            .map_err(|error| error.message())
        }

        pub(crate) fn hold<T>(
            &self,
            work: impl FnOnce() -> Result<T, String>,
        ) -> Result<T, String> {
            // SAFETY: a handle of ours; released below by this same thread.
            let got = unsafe { WaitForSingleObject(self.0, 500) };
            if got != WAIT_OBJECT_0 && got != WAIT_ABANDONED {
                return Err("another monitoring program is reading the PC's sensors".into());
            }
            let done = work();
            // SAFETY: taken above.
            let _ = unsafe { ReleaseMutex(self.0) };
            done
        }
    }

    impl Drop for Lock {
        fn drop(&mut self) {
            // SAFETY: opened in `open`.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// The threads of each core, as Windows' masks.
    fn cores() -> Vec<usize> {
        let mut size = 0;
        // SAFETY: the first call only asks for the size.
        let _ = unsafe { GetLogicalProcessorInformation(None, &mut size) };
        let one = size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
        let mut list =
            vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); (size as usize).div_ceil(one)];
        // SAFETY: the buffer holds the size Windows asked for.
        if unsafe { GetLogicalProcessorInformation(Some(list.as_mut_ptr()), &mut size) }.is_err() {
            return Vec::new();
        }
        list.iter()
            .filter(|entry| entry.Relationship == RelationProcessorCore)
            .map(|entry| entry.ProcessorMask)
            .collect()
    }

    enum Kind {
        Ryzen {
            registers: Module,
            /// Its power manager, its table's version and which cores are off,
            /// when it answers.
            manager: Option<(Module, u32, u32)>,
            bus: Lock,
        },
        Intel(Module),
    }

    pub struct Reader {
        kind: Kind,
        model: String,
        cores: Vec<usize>,
    }

    impl Reader {
        pub fn open() -> Result<Self, String> {
            let library = Library::load()?;
            let kind = match processor("VendorIdentifier").as_str() {
                "AuthenticAMD" => {
                    let bus = Lock::open(w!(r"Global\Access_PCI"))?;
                    // A Ryzen the module or the app doesn't know still has the
                    // whole processor's temperature.
                    let registers = Module::load(&library, "AMDFamily17.bin")?;
                    let manager = Module::load(&library, "RyzenSMU.bin").and_then(|module| {
                        let [version, _] = bus.hold(|| {
                            tries(|| module.call::<2>(s!("ioctl_resolve_pm_table"), &[]))
                        })?;
                        let version = version as u32;
                        let mut off = 0;
                        for (die, register) in ryzen_off_registers(version).iter().enumerate() {
                            let read = || registers.call::<1>(s!("ioctl_read_smn"), &[*register]);
                            // Without an answer the table is read as it is.
                            let [map] = bus.hold(|| tries(read)).unwrap_or_default();
                            off |= (map as u32 & 0xFF) << (die * 8);
                        }
                        Ok((module, version, off))
                    });
                    Kind::Ryzen {
                        registers,
                        manager: manager.ok(),
                        bus,
                    }
                }
                "GenuineIntel" => Kind::Intel(Module::load(&library, "IntelMSR.bin")?),
                _ => return Err("this processor is not one the app can read".into()),
            };
            Ok(Self {
                kind,
                model: processor("ProcessorNameString"),
                cores: cores(),
            })
        }

        pub fn read(&self) -> Result<CoreTemps, String> {
            match &self.kind {
                Kind::Ryzen {
                    registers,
                    manager,
                    bus,
                } => {
                    let [register] = bus
                        .hold(|| registers.call::<1>(s!("ioctl_read_smn"), &[RYZEN_TEMPERATURE]))?;
                    let cores = match manager {
                        Some((manager, version, off)) if ryzen_places(*version).is_some() => {
                            // Asks for a fresh table, then copies it.
                            bus.hold(|| {
                                tries(|| manager.call::<0>(s!("ioctl_update_pm_table"), &[]))
                            })?;
                            let table = manager.call::<TABLE>(s!("ioctl_read_pm_table"), &[])?;
                            let bytes: Vec<u8> =
                                table.iter().flat_map(|word| word.to_le_bytes()).collect();
                            ryzen_cores(&bytes, *version, self.cores.len(), *off)
                        }
                        _ => Vec::new(),
                    };
                    let table = manager.as_ref().map(|(_, version, _)| *version);
                    Ok(CoreTemps {
                        table: table.filter(|_| cores.is_empty()),
                        cores,
                        package: ryzen_package(register, &self.model),
                    })
                }
                Kind::Intel(module) => {
                    let read = |register| {
                        module
                            .call::<1>(s!("ioctl_read_msr"), &[register])
                            .map(|[value]| value)
                    };
                    let limit = read(INTEL_LIMIT)?;
                    let mut cores = Vec::new();
                    // Where this thread could run before the first move.
                    let mut before = 0;
                    for mask in &self.cores {
                        // SAFETY: only this thread moves, to a mask Windows gave.
                        let old = unsafe { SetThreadAffinityMask(GetCurrentThread(), *mask) };
                        if before == 0 {
                            before = old;
                        }
                        // A core that does not answer keeps its place, without a
                        // number: the others go on.
                        let status = (old != 0).then(|| read(INTEL_CORE).ok()).flatten();
                        cores.push(
                            status
                                .filter(|status| intel_valid(*status))
                                .and_then(|status| {
                                    intel(status, read(INTEL_LIMIT).unwrap_or(limit))
                                }),
                        );
                    }
                    if before != 0 {
                        // SAFETY: the mask it had.
                        unsafe { SetThreadAffinityMask(GetCurrentThread(), before) };
                    }
                    let package = read(INTEL_PACKAGE).ok();
                    Ok(CoreTemps {
                        cores: unless_silent(cores),
                        package: package.and_then(|status| intel(status, limit)),
                        table: None,
                    })
                }
            }
        }
    }

    /// The power manager answers one question at a time: busy is not broken.
    fn tries<T>(mut ask: impl FnMut() -> Result<T, String>) -> Result<T, String> {
        for _ in 0..4 {
            if let Ok(answer) = ask() {
                return Ok(answer);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        ask()
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn windows_tells_the_cores_and_their_threads() {
            let cores = super::cores();
            assert_eq!(
                Some(cores.len()),
                sysinfo::System::physical_core_count().ok()
            );
            assert!(cores.iter().all(|mask| *mask != 0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_expected_modules_are_unpacked() {
        let dir = std::env::temp_dir().join(format!("afla-modules-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zip = dir.join("moduli.zip");
        std::fs::write(&zip, b"something else").unwrap();
        assert!(unpack(&zip, &dir).unwrap_err().contains("expected"));
        assert!(!has_modules(&dir, &FILES));
        // What was there before a download that failed stays.
        std::fs::remove_file(&zip).unwrap();
        for name in FILES {
            std::fs::write(dir.join(name), name).unwrap();
        }
        remove_from(&dir, For::Memory.files());
        assert!(has_modules(&dir, For::Cores.files()));
        assert!(!has_modules(&dir, For::Memory.files()));
        remove_from(&dir, &FILES);
        assert!(!dir.exists());
    }

    /// The uninstaller would find it in use.
    #[test]
    fn the_driver_is_let_go_at_once() {
        let (sender, inbox) = channel::<Answer>();
        let thread = std::thread::spawn(move || while inbox.recv_timeout(IDLE).is_ok() {});
        *READER.lock().unwrap() = Some((sender, thread));
        let start = std::time::Instant::now();
        let_go();
        assert!(start.elapsed() < IDLE / 2);
        assert!(READER.lock().unwrap().is_none());
    }

    /// Asks GitHub, writes in a folder of its own.
    #[test]
    #[ignore]
    fn the_modules_are_where_the_app_looks() {
        let dir = std::env::temp_dir().join(format!("afla-modules-net-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let zip = dir.join("moduli.zip");
        let more = ["--location", "--proto-redir", "=https", "--max-time", "120"];
        download(MODULES, &zip, &more).unwrap();
        unpack(&zip, &dir).unwrap();
        assert!(has_modules(&dir, &FILES));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Needs PawnIO, the modules and the administrator.
    #[test]
    #[ignore]
    fn reads_this_pcs_cores() {
        println!("{:?}", read());
        println!("{:?}", read());
    }
}
