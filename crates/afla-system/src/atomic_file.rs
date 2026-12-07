//! Writes a file so a crash never leaves it half written (TRD §5.4).
//!
//! The text goes to a temporary file in the same folder, is flushed to disk,
//! and then replaces the target in one step (`MoveFileExW` with
//! `MOVEFILE_REPLACE_EXISTING`). A reader sees the old file or the new one,
//! never a mix.

use std::io::Write as _;
use std::path::{Path, PathBuf};

/// Replaces `path` with `bytes`, creating the folder when it's missing.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temp = temp_path(path);
    let result = (|| {
        let mut file = std::fs::File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        replace(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// `settings.json` becomes `settings.json.<pid>.tmp`: same folder, so the
/// move is a rename on one volume, and one name per process.
fn temp_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    path.with_file_name(name)
}

#[cfg(windows)]
fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows::Win32::Storage::FileSystem::{
        MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
    };
    use windows::core::PCWSTR;
    let wide =
        |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain(Some(0)).collect() };
    let (from, to) = (wide(from), wide(to));
    unsafe {
        MoveFileExW(
            PCWSTR(from.as_ptr()),
            PCWSTR(to.as_ptr()),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    }
    .map_err(|error| std::io::Error::from_raw_os_error(error.code().0 & 0xFFFF))
}

#[cfg(not(windows))]
fn replace(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::rename(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHILD: &str = "AFLA_ATOMIC_CHILD";

    fn content(letter: char) -> String {
        // About 4 MB, so a write takes long enough to be killed halfway.
        format!("{{\"fill\":\"{}\"}}", letter.to_string().repeat(4_000_000))
    }

    #[test]
    fn replaces_and_leaves_no_temp_file() {
        let dir = std::env::temp_dir().join(format!("afla-atomic-{}", std::process::id()));
        let path = dir.join("sub").join("settings.json");
        write(&path, b"one").unwrap();
        write(&path, b"two").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        let names: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["settings.json"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Run only as the child of `survives_a_kill_halfway`: writes forever.
    #[test]
    #[ignore]
    fn child_writes_forever() {
        let Some(path) = std::env::var_os(CHILD) else {
            return;
        };
        let (a, b) = (content('a'), content('b'));
        loop {
            write(Path::new(&path), a.as_bytes()).unwrap();
            write(Path::new(&path), b.as_bytes()).unwrap();
        }
    }

    /// TRD §5.4 proof: kill the writer at random moments; the file must
    /// always hold one whole version.
    #[test]
    fn survives_a_kill_halfway() {
        let dir = std::env::temp_dir().join(format!("afla-kill-{}", std::process::id()));
        let path = dir.join("settings.json");
        let (a, b) = (content('a'), content('b'));
        write(&path, a.as_bytes()).unwrap();
        for round in 0..6 {
            let mut child = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "atomic_file::tests::child_writes_forever"])
                .args(["--ignored", "--nocapture"])
                .env(CHILD, &path)
                .stdout(std::process::Stdio::null())
                .spawn()
                .unwrap();
            std::thread::sleep(std::time::Duration::from_millis(150 + round * 70));
            child.kill().unwrap();
            child.wait().unwrap();
            let text = std::fs::read_to_string(&path).unwrap();
            assert!(
                text == a || text == b,
                "round {round}: file is half written"
            );
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}
