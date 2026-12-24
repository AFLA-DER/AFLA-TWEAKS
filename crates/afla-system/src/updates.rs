//! Asks GitHub for the latest release, with the `curl.exe` that ships with
//! Windows 10 and 11 (no network library in the app). Called only with
//! automatic updates, or when the user clicks "Check now"; it sends nothing
//! but the request itself. Then it downloads the new version, checks it and
//! puts it in place of the old one, which comes back if the new one fails.

use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use afla_core::updates::UpdateFile;

use crate::install;

/// Most time the check may take, in seconds.
const TIMEOUT_SECS: &str = "10";

/// The body of a GET to `url` (a GitHub "latest release" address), or why it failed.
pub fn fetch(url: &str) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("only https addresses are allowed".into());
    }
    let mut command = Command::new("curl.exe");
    command.args([
        "--silent",
        "--show-error",
        "--fail",
        "--location",
        "--max-time",
        TIMEOUT_SECS,
        "--user-agent",
        "AFLA-TWEAKS-update-check",
        "--header",
        "Accept: application/vnd.github+json",
        url,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        /// No console window flashes while curl runs.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    String::from_utf8(output.stdout).map_err(|error| error.to_string())
}

/// Why the setup file of an update could not be kept.
#[derive(Debug)]
pub enum GetError {
    /// It didn't arrive, or the disk refused it.
    Download(String),
    /// It isn't the file GitHub describes.
    Damaged,
    /// The user stopped it.
    Stopped,
}

/// Downloads `file` into `folder` as [`install::NEW_EXE_NAME`], and keeps it
/// only if its size and its SHA-256 are GitHub's. `arrived` gets the bytes so
/// far; `stop` ends it. While another copy of the app downloads, it waits for
/// that one. Blocks: never on the window's thread.
pub fn get(
    file: &UpdateFile,
    folder: &Path,
    arrived: impl Fn(u64),
    stop: &AtomicBool,
) -> Result<(), GetError> {
    let part = folder.join(install::NEW_PART_NAME);
    // The window and the background check may find the version together.
    let _alone = loop {
        if let Some(turn) = Turn::named(DOWNLOAD_NAME) {
            break turn;
        }
        if stop.load(Ordering::Relaxed) {
            return Err(GetError::Stopped);
        }
        arrived(std::fs::metadata(&part).map_or(0, |meta| meta.len()));
        std::thread::sleep(Duration::from_millis(300));
    };
    if is_waiting(file, folder) {
        return Ok(());
    }
    let done = get_part(file, &part, arrived, stop).and_then(|()| {
        if !is_file(&part, file) {
            return Err(GetError::Damaged);
        }
        let new = folder.join(install::NEW_EXE_NAME);
        std::fs::rename(&part, new).map_err(|error| GetError::Download(error.to_string()))
    });
    if done.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    done
}

fn get_part(
    file: &UpdateFile,
    part: &Path,
    arrived: impl Fn(u64),
    stop: &AtomicBool,
) -> Result<(), GetError> {
    let failed = |error: std::io::Error| GetError::Download(error.to_string());
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Nobody else while it is written.
        options.share_mode(0);
    }
    let mut to = options.open(part).map_err(failed)?;
    let mut command = Command::new(crate::drivers::system32("curl.exe"));
    command
        .args([
            "--silent",
            "--show-error",
            "--fail",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "20",
            // A minute under 1 KB/s: the line is gone.
            "--speed-limit",
            "1000",
            "--speed-time",
            "60",
            "--user-agent",
            "AFLA-TWEAKS-update",
            &file.url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut curl = command.spawn().map_err(failed)?;
    let copied = copy_all(&mut curl, &mut to, file.size, arrived, stop);
    if copied.is_err() {
        let _ = curl.kill();
    }
    let output = curl.wait_with_output().map_err(failed)?;
    copied?;
    if !output.status.success() {
        let why = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(GetError::Download(why));
    }
    to.sync_all().map_err(failed)
}

fn copy_all(
    curl: &mut Child,
    to: &mut File,
    size: u64,
    arrived: impl Fn(u64),
    stop: &AtomicBool,
) -> Result<(), GetError> {
    let failed = |error: std::io::Error| GetError::Download(error.to_string());
    let Some(mut from) = curl.stdout.take() else {
        return Err(GetError::Download("no output".into()));
    };
    let mut buffer = vec![0u8; 64 * 1024];
    let mut total = 0u64;
    loop {
        let read = from.read(&mut buffer).map_err(failed)?;
        if stop.load(Ordering::Relaxed) {
            return Err(GetError::Stopped);
        }
        if read == 0 {
            return Ok(());
        }
        total += read as u64;
        if total > size {
            return Err(GetError::Damaged);
        }
        to.write_all(&buffer[..read]).map_err(failed)?;
        arrived(total);
    }
}

/// Whether `path` is `file`, byte for byte.
fn is_file(path: &Path, file: &UpdateFile) -> bool {
    std::fs::metadata(path).is_ok_and(|meta| meta.len() == file.size)
        && install::sha256_file(path).is_some_and(|sha256| sha256 == file.sha256)
}

/// Whether the downloaded version waits in `folder`, whole and right.
pub fn is_waiting(file: &UpdateFile, folder: &Path) -> bool {
    is_file(&folder.join(install::NEW_EXE_NAME), file)
}

/// How long the new version is watched after its start: if it ends with an
/// error, the old one comes back.
const WATCH: Duration = Duration::from_secs(8);

/// Puts the version waiting in `folder` in place and starts it. If it can't be
/// put there, or it ends at once with an error, the previous program is back
/// in its place, not started. `ready` runs between the two.
pub fn replace(file: &UpdateFile, folder: &Path, ready: impl FnOnce()) -> Result<(), String> {
    if !is_waiting(file, folder) {
        return Err("the downloaded file changed".into());
    }
    install::put_new_in_place(folder)?;
    ready();
    start_watched(&folder.join(install::EXE_NAME)).inspect_err(|_| {
        if let Err(error) = install::put_old_back(folder) {
            eprintln!("The previous version could not be put back: {error}");
        }
    })
}

fn start_watched(exe: &Path) -> Result<(), String> {
    let mut command = Command::new(exe);
    command.current_dir(exe.parent().unwrap_or(Path::new(".")));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let since = Instant::now();
    while since.elapsed() < WATCH {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("the new version ended: {status}")),
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(_) => break,
        }
    }
    Ok(())
}

/// Held by the process that replaces the program, until the new one starts.
pub struct Turn(#[cfg(windows)] windows::Win32::Foundation::HANDLE);

const TURN_NAME: &str = r"Local\AFLA-TWEAKS-updating";
/// Held while the new version is downloaded.
const DOWNLOAD_NAME: &str = r"Local\AFLA-TWEAKS-downloading";

impl Turn {
    /// `None`: another process is already at it.
    pub fn take() -> Option<Self> {
        Self::named(TURN_NAME)
    }

    fn named(name: &str) -> Option<Self> {
        #[cfg(windows)]
        {
            use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
            use windows::Win32::System::Threading::CreateMutexW;
            // SAFETY: the name lives until the call returns; the handle is
            // closed here or by `Drop`.
            unsafe {
                let handle = CreateMutexW(None, false, &windows::core::HSTRING::from(name));
                let taken = GetLastError() == ERROR_ALREADY_EXISTS;
                let handle = handle.ok()?;
                if taken {
                    let _ = CloseHandle(handle);
                    return None;
                }
                Some(Self(handle))
            }
        }
        #[cfg(not(windows))]
        {
            let _ = name;
            Some(Self())
        }
    }
}

#[cfg(windows)]
impl Drop for Turn {
    fn drop(&mut self) {
        // SAFETY: the handle is this value's own, closed once.
        let _ = unsafe { windows::Win32::Foundation::CloseHandle(self.0) };
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A folder with a "previous version" in it, deleted at the end.
    struct Folder(PathBuf);
    impl Folder {
        fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("afla-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).unwrap();
            std::fs::write(path.join(install::EXE_NAME), b"previous").unwrap();
            Self(path)
        }
        /// Puts `program` where a downloaded version waits.
        fn wait(&self, program: &Path) -> UpdateFile {
            let new = self.0.join(install::NEW_EXE_NAME);
            std::fs::copy(program, &new).unwrap();
            UpdateFile {
                url: String::new(),
                size: std::fs::metadata(&new).unwrap().len(),
                sha256: install::sha256_file(&new).unwrap(),
            }
        }
        fn program(&self) -> Vec<u8> {
            std::fs::read(self.0.join(install::EXE_NAME)).unwrap()
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_version_that_starts_takes_the_place_of_the_old_one() {
        let folder = Folder::new("update-good");
        let good = crate::drivers::system32("hostname.exe");
        let file = folder.wait(&good);
        let mut told = false;
        replace(&file, &folder.0, || told = true).unwrap();
        assert!(told);
        assert_eq!(folder.program(), std::fs::read(good).unwrap());
        assert!(!folder.0.join(install::NEW_EXE_NAME).exists());
    }

    #[test]
    fn a_version_that_fails_leaves_the_old_one() {
        // Without arguments it ends with an error, like a crash.
        let folder = Folder::new("update-crash");
        let file = folder.wait(&crate::drivers::system32("find.exe"));
        assert!(replace(&file, &folder.0, || ()).is_err());
        assert_eq!(folder.program(), b"previous");

        // Not a program: Windows refuses to start it.
        let folder = Folder::new("update-refused");
        let text = folder.0.join("text");
        std::fs::write(&text, b"not a program").unwrap();
        let file = folder.wait(&text);
        assert!(replace(&file, &folder.0, || ()).is_err());
        assert_eq!(folder.program(), b"previous");
    }

    #[test]
    fn a_file_changed_after_the_download_is_never_used() {
        let folder = Folder::new("update-changed");
        let file = folder.wait(&crate::drivers::system32("hostname.exe"));
        assert!(is_waiting(&file, &folder.0));
        std::fs::write(folder.0.join(install::NEW_EXE_NAME), b"another").unwrap();
        assert!(!is_waiting(&file, &folder.0));
        assert!(replace(&file, &folder.0, || ()).is_err());
        assert_eq!(folder.program(), b"previous");
    }

    #[test]
    fn only_one_process_replaces_the_program() {
        let turn = Turn::take().unwrap();
        assert!(Turn::take().is_none());
        drop(turn);
        assert!(Turn::take().is_some());
    }

    #[test]
    fn a_download_waits_for_the_one_of_another_copy() {
        let folder = Folder::new("update-together");
        let file = folder.wait(&crate::drivers::system32("hostname.exe"));
        let other = Turn::named(DOWNLOAD_NAME).unwrap();
        let stop = AtomicBool::new(true);
        assert!(matches!(
            get(&file, &folder.0, |_| (), &stop),
            Err(GetError::Stopped)
        ));
        drop(other);
        // The other copy already got it: no address is asked.
        let go = AtomicBool::new(false);
        assert!(get(&file, &folder.0, |_| (), &go).is_ok());
    }

    /// Asks GitHub for a small file of a real release, through its redirect:
    /// `cargo test -p afla-system -- --ignored updates::`
    #[test]
    #[ignore = "uses the Internet"]
    fn a_real_file_arrives_and_a_wrong_one_is_thrown_away() {
        let folder = Folder::new("update-get");
        let mut file = UpdateFile {
            url: "https://github.com/AFLA-DER/AFLA-TWEAKS/releases/download/v0.3.0/AFLA-TWEAKS-0.3.0-setup.exe.sha256".into(),
            size: 95,
            sha256: "d4a8383ef5a11019ae5c2a0accaff17010af849fed04f27a8a83308cf37d5ba3".into(),
        };
        let go = AtomicBool::new(false);
        let last = std::cell::Cell::new(0);
        get(&file, &folder.0, |bytes| last.set(bytes), &go).unwrap();
        assert_eq!(last.get(), 95);
        assert!(is_waiting(&file, &folder.0));

        file.sha256 = "0".repeat(64);
        assert!(matches!(
            get(&file, &folder.0, |_| (), &go),
            Err(GetError::Damaged)
        ));
        assert!(!folder.0.join(install::NEW_PART_NAME).exists());
        let stop = AtomicBool::new(true);
        assert!(matches!(
            get(&file, &folder.0, |_| (), &stop),
            Err(GetError::Stopped)
        ));
        file.url.push_str(".missing");
        assert!(matches!(
            get(&file, &folder.0, |_| (), &go),
            Err(GetError::Download(_))
        ));
    }
}
