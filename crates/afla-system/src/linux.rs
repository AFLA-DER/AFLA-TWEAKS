//! Windows Subsystem for Linux, with Microsoft's own `wsl.exe`. What is on
//! the PC is read from the registry: without the package, Windows' stub of
//! `wsl.exe` would ask to install it whatever its arguments are.
//!
//! The distributions belong to the user who installs them: everything here
//! runs in the window's process, never in the resident.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use afla_core::distributions::Family;
use afla_core::install_progress::{ConsoleReader, InstallEvent};
use afla_core::linux::{
    Facts, Limit, Limits, Online, WEIGHT_LINE, online as read_list, progress, quoted, valid_name,
    valid_user, weights,
};

/// The list `wsl --list --online` reads.
const LIST: &str =
    "https://raw.githubusercontent.com/microsoft/WSL/master/distributions/DistributionInfo.json";

/// Microsoft's list of distributions. What each one weighs is known, was in
/// the list `kept` from the last time, or is asked to its own server.
pub fn online(kept: &[Online]) -> Result<Vec<Online>, String> {
    let json = crate::drivers::read(LIST, &[])?;
    let list = read_list(&json).ok_or_else(|| "DistributionInfo.json".to_string())?;
    Ok(weigh(list, kept))
}

fn weigh(mut list: Vec<Online>, kept: &[Online]) -> Vec<Online> {
    for one in list.iter_mut().filter(|one| one.bytes.is_none()) {
        one.bytes = (kept.iter())
            .find(|before| before.sha == one.sha && !one.sha.is_empty())
            .and_then(|before| before.bytes);
    }
    let unknown: Vec<usize> = (0..list.len())
        .filter(|at| list[*at].bytes.is_none() && list[*at].url.starts_with("https://"))
        .collect();
    if !unknown.is_empty() {
        let mut args = vec!["--silent", "--location", "--head", "--parallel"];
        args.extend(["--max-time", "15", "--write-out", WEIGHT_LINE]);
        args.extend(unknown.iter().map(|at| list[*at].url.as_str()));
        let curl = crate::drivers::system32("curl.exe");
        let within = std::time::Duration::from_secs(20);
        // Without an answer the page only says nothing of the weight.
        let said = crate::cleanup::run_quietly(&curl, None, &args, within);
        let said = said.map(|(_, said, _)| said).unwrap_or_default();
        for (at, bytes) in weights(&said) {
            if let Some(at) = unknown.get(at) {
                list[*at].bytes = Some(bytes);
            }
        }
    }
    list
}

/// Whether the processor has what x86-64-v3 asks for.
pub fn has_avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::is_x86_feature_detected as has;
        has!("avx2")
            && has!("bmi1")
            && has!("bmi2")
            && has!("fma")
            && has!("lzcnt")
            && has!("movbe")
    }
    #[cfg(not(target_arch = "x86_64"))]
    false
}

/// Where WSL reads how much of the PC it may use.
fn config() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("USERPROFILE")?).join(".wslconfig"))
}

/// The file's text; none when there is no file.
fn config_text() -> Result<String, String> {
    match std::fs::read_to_string(config().ok_or("USERPROFILE")?) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(format!(".wslconfig: {error}"))
        }
        read => Ok(read.unwrap_or_default()),
    }
}

/// The limits of now, also when the page is not open.
pub fn limits() -> Limits {
    afla_core::linux::limits(&config_text().unwrap_or_default())
}

/// Writes a limit and leaves the rest of the file as it is. It holds from the
/// next time Linux starts.
pub fn set_limit(limit: Limit, value: Option<u32>) -> Result<(), String> {
    let text = afla_core::linux::with_limit(&config_text()?, limit, value);
    let file = config().ok_or("USERPROFILE")?;
    let written = if text.is_empty() {
        std::fs::remove_file(file).or_else(|error| match error.kind() {
            std::io::ErrorKind::NotFound => Ok(()),
            _ => Err(error),
        })
    } else {
        std::fs::write(file, text)
    };
    written.map_err(|error| format!(".wslconfig: {error}"))
}

/// How the desktop opens.
pub struct Look<'a> {
    pub title: &'a str,
    /// "1280x720".
    pub size: String,
    pub dpi: u32,
    /// The keyboard's, as Linux calls it.
    pub layout: &'a str,
    /// "it_IT.UTF-8".
    pub locale: &'a str,
}

/// Why the desktop did not open.
#[derive(Debug, PartialEq, Eq)]
pub enum Shut {
    /// The windows of Linux are off in `.wslconfig`.
    Windowless,
    /// It has no desktop: never added, or removed from inside.
    Missing,
    /// WSL started badly and something else runs in it: only closing every
    /// Linux helps.
    Stale,
    Failed(String),
}

#[cfg(windows)]
pub fn facts() -> Facts {
    use afla_core::linux::Distribution;
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

    use crate::installed::registry::{dword, string, subkeys};

    const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    let start = |name: &str| {
        let key = format!(r"SYSTEM\CurrentControlSet\Services\{name}");
        dword(HKEY_LOCAL_MACHINE, &key, "Start")
    };
    let default = string(HKEY_CURRENT_USER, LXSS, "DefaultDistribution");
    let mut distributions: Vec<Distribution> = subkeys(HKEY_CURRENT_USER, LXSS)
        .into_iter()
        .filter_map(|id| {
            let key = format!(r"{LXSS}\{id}");
            // 1: installed, not on its way in or out.
            let installed = dword(HKEY_CURRENT_USER, &key, "State") == Some(1);
            let text = |name: &str| string(HKEY_CURRENT_USER, &key, name);
            let name = text("DistributionName").filter(|_| installed)?;
            let file = text("VhdFileName").unwrap_or_else(|| "ext4.vhdx".into());
            let disk = text("BasePath").map(|folder| PathBuf::from(folder).join(file));
            Some(Distribution {
                name,
                version: dword(HKEY_CURRENT_USER, &key, "Version").unwrap_or(2),
                default: default.as_ref() == Some(&id),
                bytes: disk.and_then(|disk| Some(std::fs::metadata(disk).ok()?.len())),
            })
        })
        .collect();
    distributions.sort_by_key(|one| one.name.to_lowercase());
    let hypervisor = hypervisor();
    let package = string(HKEY_LOCAL_MACHINE, &format!(r"{LXSS}\MSI"), "Version");
    Facts {
        running: match distributions.is_empty() || package.is_none() {
            true => Vec::new(),
            false => running(),
        },
        package,
        // The same signs WSL looks for: `vfpext` is missing when only
        // Hyper-V is on.
        platform: ["HNS", "vmcompute", "vfpext"]
            .iter()
            .all(|name| start(name).is_some()),
        // A key that WSL writes and that is gone after the restart.
        restart: string(HKEY_CURRENT_USER, &format!(r"{LXSS}\InstallStatus"), "")
            .is_some_and(|names| names.contains("VirtualMachinePlatform")),
        virtualization: hypervisor || firmware(),
        hypervisor,
        disabled: ["HNS", "vmcompute", "WSLService"]
            .into_iter()
            .filter(|name| start(name) == Some(4))
            .map(String::from)
            .collect(),
        memory: sysinfo::System::new().map_or(0, |mut system| {
            system.refresh_memory();
            system.total_memory()
        }),
        processors: std::thread::available_parallelism().map_or(1, |count| count.get() as u32),
        limits: limits(),
        distributions,
    }
}

/// Whether the BIOS leaves the processor's virtualization on. With a
/// hypervisor running Windows may say no: it is the hypervisor's.
#[cfg(windows)]
fn firmware() -> bool {
    use windows::Win32::System::Threading::{IsProcessorFeaturePresent, PF_VIRT_FIRMWARE_ENABLED};
    unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) }.as_bool()
}

/// A hypervisor runs under this Windows (bit 31 of ECX, function 1).
#[cfg(all(windows, target_arch = "x86_64"))]
fn hypervisor() -> bool {
    std::arch::x86_64::__cpuid(1).ecx >> 31 == 1
}

#[cfg(all(windows, not(target_arch = "x86_64")))]
fn hypervisor() -> bool {
    false
}

/// `wsl.exe` of Microsoft's package, or Windows' own that installs it.
#[cfg(windows)]
fn program() -> PathBuf {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    crate::installed::registry::string(
        HKEY_LOCAL_MACHINE,
        r"SOFTWARE\Microsoft\Windows\CurrentVersion\Lxss\MSI",
        "InstallLocation",
    )
    .map(|folder| PathBuf::from(folder).join("wsl.exe"))
    .filter(|program| program.is_file())
    .unwrap_or_else(|| crate::drivers::system32("wsl.exe"))
}

/// Installs the package and turns on Windows' component, without any
/// distribution: Windows asks for the administrator. How it went is for
/// `facts` to say: `wsl` answers 0 also when it still needs a restart.
#[cfg(windows)]
pub fn enable() -> Result<(), String> {
    crate::schedule::run_elevated(&program().to_string_lossy(), "--install --no-distribution")
}

/// Runs `wsl` hidden: its exit code and the last line it wrote.
#[cfg(windows)]
fn run(
    arguments: &str,
    stop: Arc<AtomicBool>,
    mut percent: impl FnMut(u8),
) -> Result<(u32, String), String> {
    let mut reader = ConsoleReader::default();
    let command = format!("\"{}\" {arguments}", program().display());
    let code = crate::console::run(&command, stop, |piece| {
        reader.feed(piece, |event| {
            if let InstallEvent::Percent(done) = event {
                percent(done);
            }
        });
    })
    .map_err(|error| error.to_string())?;
    // What the last line of all was, if it did not end.
    reader.feed(b"\n", |_| {});
    Ok((code, reader.last_line().to_string()))
}

/// Installs a distribution of the list, without opening it.
#[cfg(windows)]
pub fn install(name: &str, stop: Arc<AtomicBool>, percent: impl FnMut(u8)) -> Result<(), String> {
    if !valid_name(name) {
        return Err(name.to_string());
    }
    let before = facts().distributions.len();
    let (code, said) = run(&format!("--install -d {name} --no-launch"), stop, percent)?;
    // Without a component `wsl` skips the distribution and still answers 0.
    if facts().distributions.len() > before {
        Ok(())
    } else {
        Err(format!("{said} (wsl: {code})"))
    }
}

/// Removes a distribution and every file in it.
#[cfg(windows)]
pub fn remove(name: &str) -> Result<(), String> {
    if !valid_name(name) {
        return Err(name.to_string());
    }
    let (code, said) = run(&format!("--unregister {name}"), Default::default(), |_| {})?;
    if facts().distributions.iter().any(|one| one.name == name) {
        Err(format!("{said} (wsl: {code})"))
    } else {
        Ok(())
    }
}

#[cfg(windows)]
fn hidden() -> std::process::Command {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut command = std::process::Command::new(program());
    command
        .creation_flags(CREATE_NO_WINDOW)
        .env("WSL_UTF8", "1")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    command
}

/// The distributions running now.
#[cfg(windows)]
pub fn running() -> Vec<String> {
    let said = hidden().args(["--list", "--running", "--quiet"]).output();
    let said = said.map(|said| said.stdout).unwrap_or_default();
    let said = String::from_utf8_lossy(&said).into_owned();
    // A sentence, not a name: none runs.
    (said.lines().map(str::trim))
        .filter(|name| valid_name(name))
        .map(String::from)
        .collect()
}

/// Closes every distribution, and the virtual machine they share.
#[cfg(windows)]
pub fn shutdown() -> Result<(), String> {
    let done = hidden().arg("--shutdown").status();
    done.map(|_| ()).map_err(|error| error.to_string())
}

/// Starts a script in a distribution, hidden. The script and the words before
/// it go in through its input: nothing of them is on a command line, on the
/// disk or in a log.
#[cfg(windows)]
fn script(
    name: &str,
    root: bool,
    words: &[(&str, &str)],
    script: &str,
) -> Result<(std::process::Child, std::sync::mpsc::Receiver<String>), String> {
    use std::io::{BufRead as _, Write as _};
    if !valid_name(name) {
        return Err(name.to_string());
    }
    let mut command = hidden();
    command.args(["-d", name]);
    if root {
        command.args(["-u", "root"]);
    }
    command.args(["--exec", "sh", "-s"]);
    command.stdin(std::process::Stdio::piped());
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let mut text = String::new();
    for (word, value) in words {
        text += &format!("{word}={}\n", quoted(value));
    }
    text += &script.replace('\r', "");
    let mut input = child.stdin.take().ok_or("stdin")?;
    let output = child.stdout.take().ok_or("stdout")?;
    // Closed right after: the script has it all.
    let written = input.write_all(text.as_bytes());
    drop(input);
    let (send, lines) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in std::io::BufReader::new(output).split(b'\n') {
            let Ok(line) = line else { break };
            let line = String::from_utf8_lossy(&line).trim().to_string();
            if send.send(line).is_err() {
                break;
            }
        }
    });
    // What it said tells more than a closed input.
    if let Err(error) = written
        && lines.recv_timeout(Duration::from_secs(1)).is_err()
    {
        return Err(error.to_string());
    }
    Ok((child, lines))
}

/// Runs a script to its end. The error is the last thing it said.
#[cfg(windows)]
fn finish(
    name: &str,
    words: &[(&str, &str)],
    text: &str,
    stop: &AtomicBool,
    mut percent: impl FnMut(u8),
) -> Result<(), String> {
    use std::sync::mpsc::RecvTimeoutError;
    let (mut child, lines) = script(name, true, words, text)?;
    let mut last = String::new();
    loop {
        match lines.recv_timeout(Duration::from_millis(200)) {
            Ok(line) => match progress(&line) {
                Some(done) => percent(done),
                None if !line.is_empty() => last = line,
                None => {}
            },
            Err(RecvTimeoutError::Timeout) if stop.load(Ordering::Relaxed) => {
                let _ = child.kill();
                let _ = child.wait();
                // What it started inside would go on.
                let _ = hidden().args(["--terminate", name]).status();
                return Err(last);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    let code = child.wait().map_err(|error| error.to_string())?;
    code.success().then_some(()).ok_or(last)
}

/// Makes the person's account in a distribution just installed and opens it
/// with that from now on. The password is only handed to Linux.
#[cfg(windows)]
pub fn account(name: &str, user: &str, pass: &str) -> Result<(), String> {
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;

    use crate::installed::registry::{dword, string, subkeys};

    // A line of its own would be another user's.
    if !valid_user(user) || pass.is_empty() || pass.contains(['\n', '\r', '\0']) {
        return Err(user.to_string());
    }
    let words = [("user", user), ("pass", pass)];
    let text = include_str!("linux/account.sh");
    finish(name, &words, text, &AtomicBool::new(false), |_| {})?;
    let chosen = format!("--manage {name} --set-default-user {user}");
    let (code, said) = run(&chosen, Default::default(), |_| {})?;
    if code != 0 {
        return Err(format!("{said} (wsl: {code})"));
    }
    // It would ask for an account the first time it opens: there is one.
    const LXSS: &str = r"Software\Microsoft\Windows\CurrentVersion\Lxss";
    for id in subkeys(HKEY_CURRENT_USER, LXSS) {
        let key = format!(r"{LXSS}\{id}");
        if string(HKEY_CURRENT_USER, &key, "DistributionName").as_deref() == Some(name)
            && dword(HKEY_CURRENT_USER, &key, "RunOOBE") == Some(1)
        {
            crate::tweaks::write_dword(&key, "RunOOBE", Some(0))?;
        }
    }
    Ok(())
}

/// Puts a desktop and a browser in a distribution whose programs are known.
/// Begun again after a stop, it goes on from there.
#[cfg(windows)]
pub fn desktop(
    name: &str,
    italian: bool,
    locale: &str,
    stop: &AtomicBool,
    percent: impl FnMut(u8),
) -> Result<(), String> {
    let family = Family::of(name).ok_or(name)?;
    let packages = family.desktop(italian).ok_or(name)?.join(" ");
    let words = [
        ("with", family.packages()),
        ("packages", &packages),
        ("locale", locale),
    ];
    let text = include_str!("linux/desktop.sh");
    finish(name, &words, text, stop, percent)?;
    rest(name)
}

/// Closes a distribution just set up, so that it starts anew: with others
/// running, only itself.
#[cfg(windows)]
pub fn rest(name: &str) -> Result<(), String> {
    let done = hidden().args(["--terminate", name]).status();
    done.map_err(|error| error.to_string())?;
    if running().is_empty() {
        shutdown()
    } else {
        Ok(())
    }
}

/// Opens the desktop in a window of its own and brings it to the front; one
/// already open only comes to the front. `close_all` closes every Linux
/// before.
#[cfg(windows)]
pub fn open_desktop(name: &str, look: &Look, close_all: bool) -> Result<(), Shut> {
    let failed = |error: String| Shut::Failed(error);
    let alone = close_all || running().is_empty();
    // Its virtual machine may still be on: started again in there, WSL can
    // show windows that nobody sees.
    if alone {
        shutdown().map_err(failed)?;
    }
    let dpi = look.dpi.to_string();
    let mut anyway = "";
    loop {
        let words = [
            ("size", look.size.as_str()),
            ("dpi", &dpi),
            ("layout", look.layout),
            ("locale", look.locale),
            ("title", look.title),
            ("anyway", anyway),
        ];
        let text = include_str!("linux/session.sh");
        // The window lives as long as this program: it is left running.
        let (_session, lines) = script(name, false, &words, text).map_err(failed)?;
        let mut last = String::new();
        let said = loop {
            match lines.recv_timeout(Duration::from_secs(60)) {
                Ok(line) if line.starts_with("afla:") => break line,
                Ok(line) if !line.is_empty() => last = line,
                Ok(_) => {}
                Err(_) => return Err(Shut::Failed(last)),
            }
        };
        match said.as_str() {
            "afla:open" | "afla:already" => {
                raise(&format!("{} ({name})", look.title));
                return Ok(());
            }
            "afla:windowless" => return Err(Shut::Windowless),
            "afla:missing" => return Err(Shut::Missing),
            _ if anyway.is_empty() && alone => {
                shutdown().map_err(failed)?;
                anyway = "yes";
            }
            _ => return Err(Shut::Stale),
        }
    }
}

/// Brings a window of Linux to the front, once it is there.
#[cfg(windows)]
fn raise(title: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow,
    };
    use windows::core::{HSTRING, PCWSTR};
    let title = HSTRING::from(title);
    for _ in 0..40 {
        // SAFETY: a window that closes meanwhile only makes the calls fail.
        unsafe {
            if let Ok(window) = FindWindowW(PCWSTR::null(), &title) {
                if IsIconic(window).as_bool() {
                    let _ = ShowWindow(window, SW_RESTORE);
                }
                let _ = SetForegroundWindow(window);
                return;
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Opens a distribution's terminal in a window of its own. One without an
/// account asks there for a user name and a password.
#[cfg(windows)]
pub fn open(name: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NEW_CONSOLE: u32 = 0x10;
    if !valid_name(name) {
        return Err(name.to_string());
    }
    std::process::Command::new(program())
        .args(["-d", name, "--cd", "~"])
        .creation_flags(CREATE_NEW_CONSOLE)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(not(windows))]
mod other {
    use super::*;

    pub fn facts() -> Facts {
        Facts::default()
    }
    pub fn enable() -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn install(_: &str, _: Arc<AtomicBool>, _: impl FnMut(u8)) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn remove(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn open(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn running() -> Vec<String> {
        Vec::new()
    }
    pub fn shutdown() -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn account(_: &str, _: &str, _: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn desktop(
        _: &str,
        _: bool,
        _: &str,
        _: &AtomicBool,
        _: impl FnMut(u8),
    ) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn rest(_: &str) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn open_desktop(_: &str, _: &Look, _: bool) -> Result<(), Shut> {
        Err(Shut::Failed("Windows only".into()))
    }
}
#[cfg(not(windows))]
pub use other::*;

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn a_strange_name_never_runs() {
        for name in ["", "--shutdown", "a & b"] {
            assert!(install(name, Default::default(), |_| {}).is_err());
            assert!(remove(name).is_err());
            assert!(open(name).is_err());
            assert!(script(name, true, &[], "").is_err());
        }
        for (user, pass) in [
            ("root", "x"),
            ("a b", "x"),
            ("gio", ""),
            ("gio", "x\nroot:y"),
        ] {
            assert!(account("Nowhere", user, pass).is_err(), "{user} {pass:?}");
        }
    }

    #[test]
    #[ignore = "reads this PC"]
    fn what_is_here() {
        let facts = facts();
        println!("{:?}\n{facts:#?}\n{:?}", facts.stage(), program());
    }

    #[test]
    #[ignore = "opens the desktop of the distribution in AFLA_TEST_LINUX"]
    fn a_desktop_opens_once() {
        let name = std::env::var("AFLA_TEST_LINUX").unwrap();
        let look = Look {
            title: "Test",
            size: "1200x700".into(),
            dpi: 96,
            layout: "it",
            locale: "it_IT.UTF-8",
        };
        println!("before: {:?}", running());
        for _ in 0..2 {
            let began = std::time::Instant::now();
            println!("{:?}", open_desktop(&name, &look, false));
            println!("{:?} {:?}", began.elapsed(), running());
        }
        println!("{:?}", account(&name, "gio", "x"));
    }

    #[test]
    #[ignore = "asks GitHub"]
    fn weights_come_from_the_servers() {
        let json = crate::drivers::read(LIST, &[]).unwrap();
        let known = read_list(&json).unwrap();
        // As if the app knew none.
        let mut list = known.clone();
        list.iter_mut().for_each(|one| one.bytes = None);
        let list = weigh(list, &[]);
        for (one, known) in list.iter().zip(&known) {
            println!("{} {:?} {:?}", one.name, one.bytes, known.bytes);
        }
        assert!(list.iter().filter(|one| one.bytes.is_some()).count() > 15);
    }

    #[test]
    #[ignore = "asks GitHub"]
    fn the_list_is_there() {
        let list = online(&[]).unwrap();
        println!("{list:#?}");
        assert!(list.iter().any(|one| one.name == "Ubuntu"));
        assert!(list.iter().all(|one| one.bytes.is_some()));
    }
}
