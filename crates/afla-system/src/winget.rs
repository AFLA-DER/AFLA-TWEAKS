//! Runs `winget`, the Windows package manager, for the Programs page:
//! searches, lists, and installs or updates the programs the user chose. Also
//! downloads programs' icons.
//!
//! Every call blocks while `winget` or `curl.exe` runs (search and list take
//! a few seconds, an install minutes): call them off the window's thread.

use std::io::Read as _;
use std::process::{Command, Stdio};

use afla_core::install_progress::{ConsoleReader, InstallEvent};
use afla_core::winget::{
    INSTALL_DONE_CODES, InstallKind, InstalledPackage, Origin, Package, favicon_url, install_args,
    parse_installed, parse_packages, source_of,
};

/// Why WinGet couldn't answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WingetError {
    /// `winget` isn't on this PC (it comes with "App Installer").
    Missing,
    /// It ran but failed: its last message, or its exit code.
    Failed(String),
}

impl std::fmt::Display for WingetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WingetError::Missing => write!(f, "winget not found"),
            WingetError::Failed(message) => write!(f, "{message}"),
        }
    }
}

/// WinGet's exit code for "no package found" (APPINSTALLER_CLI_ERROR_NO_APPLICATIONS_FOUND):
/// an empty answer, not a failure.
const NO_PACKAGES_FOUND: u32 = 0x8A15_0014;

/// Most results a search asks for.
const SEARCH_LIMIT: &str = "50";

/// Most time an icon download may take, in seconds.
const ICON_TIMEOUT_SECS: &str = "10";

/// No console window flashes while a command runs.
fn hide_window(command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = command;
}

/// Runs `winget` with these arguments and returns what it printed. Always only
/// the "winget" source (the Microsoft Store source would first ask the user to
/// accept its terms) and never interactive.
fn run(args: &[&str]) -> Result<String, WingetError> {
    run_with(args, true)
}

/// `winget` with `args`; `catalog_only`: only WinGet's own catalog.
fn run_with(args: &[&str], catalog_only: bool) -> Result<String, WingetError> {
    let mut command = Command::new("winget");
    command.args(args).arg("--disable-interactivity");
    if catalog_only {
        command.args(["--source", "winget"]);
    }
    hide_window(&mut command);
    let output = command.output().map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => WingetError::Missing,
        _ => WingetError::Failed(error.to_string()),
    })?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    match output.status.code().map(|code| code as u32) {
        Some(0) => Ok(text),
        Some(NO_PACKAGES_FOUND) => Ok(String::new()),
        code => {
            let message = text
                .lines()
                .map(|line| line.rsplit('\r').next().unwrap_or(line).trim())
                .rfind(|line| !line.is_empty())
                .map(str::to_string);
            Err(WingetError::Failed(match (message, code) {
                (Some(message), Some(code)) => format!("{message} (0x{code:08X})"),
                (Some(message), None) => message,
                (None, Some(code)) => format!("0x{code:08X}"),
                (None, None) => "winget stopped".to_string(),
            }))
        }
    }
}

/// Packages whose name, id, moniker or tags match `query`.
pub fn search(query: &str) -> Result<Vec<Package>, WingetError> {
    // "--query" keeps a text starting with "-" from being read as an option.
    run(&["search", "--query", query, "--count", SEARCH_LIMIT]).map(|text| parse_packages(&text))
}

/// The installed programs WinGet knows, with the updates it offers.
pub fn installed() -> Result<Vec<InstalledPackage>, WingetError> {
    // Every source: also what Windows lists by itself and Store apps (the
    // user's request, 29/11/2026), not only WinGet's catalog.
    let mut list = run_with(&["list", "--accept-source-agreements"], false)
        .map(|text| parse_installed(&text))?;
    // Who makes what WinGet doesn't recognize, to tell it is installed.
    let entries = crate::installed::every_entry();
    // WinGet too lists a Steam game until Steam closes.
    list.retain(|package| {
        crate::installed::steam_id(&package.id).is_none()
            || (entries.iter()).any(|entry| entry.arp_id.eq_ignore_ascii_case(&package.id))
    });
    for package in list.iter_mut().filter(|p| p.id.starts_with("ARP\\")) {
        package.publisher = entries
            .iter()
            .find(|entry| entry.arp_id.eq_ignore_ascii_case(&package.id))
            .and_then(|entry| entry.publisher.clone())
            .unwrap_or_default();
    }
    // Neither WinGet nor Windows lists the games of the Epic Games launcher.
    let games = crate::epic::games().into_iter();
    list.extend(games.map(|(game, version)| InstalledPackage {
        name: game.name,
        id: game.arp_id,
        version,
        available: None,
        origin: Origin::Epic,
        system: false,
        publisher: String::new(),
    }));
    Ok(list)
}

/// Installs or updates `id` with WinGet (`silent`: no installer windows),
/// telling `on_event` what WinGet shows: the download's percent and sizes,
/// and when it works with no known end. `folder`: where to put it, for the
/// programs that let WinGet choose. Windows may ask for administrator
/// rights, for installers that need them. Blocks until WinGet ends, or until
/// `stop`: only while it downloads, never with an installer at work.
///
/// WinGet draws its progress only in a console (into a pipe it prints none:
/// the bar used to sit at 0% for the whole download), so it runs in a hidden
/// one. If that console can't be made, it runs as before, without progress.
pub fn install(
    kind: InstallKind,
    id: &str,
    silent: bool,
    folder: Option<&std::path::Path>,
    stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    mut on_event: impl FnMut(InstallEvent),
) -> Result<(), WingetError> {
    let mut args = install_args(kind, id, silent);
    args.push("--disable-interactivity".to_string());
    if let Some(folder) = folder {
        args.extend(["--location".to_string(), folder.display().to_string()]);
    }
    // Programs WinGet's catalog doesn't have ("ARP\…", "MSIX\…") are
    // uninstalled by Windows' own entry: no source then.
    if kind != InstallKind::Uninstall {
        args.extend(["--source", source_of(id)].map(String::from));
    }
    if !silent {
        let_installer_come_forward();
    }
    let mut reader = ConsoleReader::default();
    let command_line = std::iter::once("winget".to_string())
        .chain(args.iter().map(|arg| quoted(arg)))
        .collect::<Vec<_>>()
        .join(" ");
    let code = match crate::console::run(&command_line, stop, |piece| {
        reader.feed(piece, &mut on_event)
    }) {
        Ok(code) => code,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Err(WingetError::Missing);
        }
        Err(_) => install_piped(&args, &mut reader)?,
    };
    match code {
        code if INSTALL_DONE_CODES.contains(&code) => Ok(()),
        code if reader.last_line().is_empty() => Err(WingetError::Failed(format!("0x{code:08X}"))),
        code => Err(WingetError::Failed(format!(
            "{} (0x{code:08X})",
            reader.last_line()
        ))),
    }
}

/// `install` without a console: WinGet's messages only, no progress.
fn install_piped(args: &[String], reader: &mut ConsoleReader) -> Result<u32, WingetError> {
    let mut command = Command::new("winget");
    command
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    hide_window(&mut command);
    let mut child = command.spawn().map_err(|error| match error.kind() {
        std::io::ErrorKind::NotFound => WingetError::Missing,
        _ => WingetError::Failed(error.to_string()),
    })?;
    if let Some(mut stdout) = child.stdout.take() {
        let mut buffer = [0u8; 4096];
        while let Ok(read) = stdout.read(&mut buffer) {
            if read == 0 {
                break;
            }
            reader.feed(&buffer[..read], |_| {});
        }
    }
    let status = child
        .wait()
        .map_err(|error| WingetError::Failed(error.to_string()))?;
    status
        .code()
        .map(|code| code as u32)
        .ok_or_else(|| WingetError::Failed("winget stopped".to_string()))
}

/// An argument for a command line, in quotes when it has spaces.
fn quoted(arg: &str) -> String {
    if arg.contains([' ', '"']) {
        format!("\"{}\"", arg.replace('"', "\\\""))
    } else {
        arg.to_string()
    }
}

/// Windows keeps a background program's windows behind the one in front: the
/// installer's windows, opened by WinGet for the user, may come forward.
fn let_installer_come_forward() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        let _ = AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// The website of a package, from `winget show`.
pub fn homepage(id: &str) -> Result<Option<String>, WingetError> {
    run(&["show", "--id", id, "--exact"]).map(|text| afla_core::winget::homepage(&text))
}

/// Downloads a site's icon (PNG or JPEG) from Google's favicon service, with the
/// `curl.exe` that ships with Windows. Sends only the site's address.
pub fn favicon(site: &str) -> Result<Vec<u8>, String> {
    let mut command = Command::new("curl.exe");
    command.args([
        "--silent",
        "--show-error",
        "--fail",
        "--location",
        "--max-time",
        ICON_TIMEOUT_SECS,
        "--user-agent",
        "AFLA-TWEAKS-icons",
        &favicon_url(site),
    ]);
    hide_window(&mut command);
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
    // Some sites have only a JPEG (cpuid.com); it is drawn by its content, so
    // the cache's ".png" name does no harm.
    const JPEG_SIGNATURE: [u8; 3] = [0xFF, 0xD8, 0xFF];
    if !output.stdout.starts_with(&PNG_SIGNATURE) && !output.stdout.starts_with(&JPEG_SIGNATURE) {
        return Err("not a picture".into());
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the real WinGet (it looks the package up, nothing is downloaded or
    /// installed): `cargo test -p afla-system -- --ignored`.
    #[test]
    #[ignore = "runs winget"]
    fn a_missing_package_fails_with_winget_s_message_not_its_spinner() {
        let mut events = Vec::new();
        let result = install(
            InstallKind::Install,
            "AFLA.Smoke.DoesNotExist",
            true,
            None,
            Default::default(),
            |event| events.push(event),
        );
        let Err(WingetError::Failed(message)) = result else {
            panic!("expected a failure, got {result:?}");
        };
        assert!(message.ends_with("(0x8A150014)"), "{message}");
        assert!(
            message.chars().filter(|c| c.is_alphabetic()).count() > 10,
            "{message}"
        );
        assert!(
            !events
                .iter()
                .any(|event| matches!(event, InstallEvent::Percent(_)))
        );
    }
}
