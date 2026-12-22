//! Files on Windows' clipboard, as File Explorer puts them there: what is
//! copied in the Disk space page can be pasted in Explorer, and the other way
//! round (PRD §6.5). On the window's thread.

#[cfg(windows)]
pub use imp::{clear, get, has_files, put};

#[cfg(windows)]
mod imp {
    use std::ffi::OsString;
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::path::PathBuf;
    use std::time::Duration;

    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable,
        OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
    };
    use windows::Win32::System::Ole::{CF_HDROP, DROPEFFECT_COPY, DROPEFFECT_MOVE};
    use windows::Win32::UI::Shell::{DROPFILES, DragQueryFileW, HDROP};
    use windows::core::w;

    /// The clipboard, closed when dropped.
    struct Open;

    impl Open {
        fn new() -> Result<Self, String> {
            let mut result = Ok(());
            // Another program may hold it for a moment.
            for _ in 0..5 {
                // SAFETY: closed by Drop.
                result = unsafe { OpenClipboard(None) };
                if result.is_ok() {
                    return Ok(Self);
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(result.map_or_else(|error| error.message(), |()| String::new()))
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: open since `new`.
            let _ = unsafe { CloseClipboard() };
        }
    }

    /// Whether they are to be moved, in Explorer's own format.
    fn effect_format() -> u32 {
        // SAFETY: a fixed text.
        unsafe { RegisterClipboardFormatW(w!("Preferred DropEffect")) }
    }

    /// Memory of the kind the clipboard takes, holding `bytes`.
    fn global(bytes: &[u8]) -> Result<HGLOBAL, String> {
        // SAFETY: as long as `bytes`, written between lock and unlock.
        unsafe {
            let memory =
                GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|error| error.message())?;
            let to = GlobalLock(memory);
            if to.is_null() {
                let _ = GlobalFree(Some(memory));
                return Err(std::io::Error::last_os_error().to_string());
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), to.cast(), bytes.len());
            let _ = GlobalUnlock(memory);
            Ok(memory)
        }
    }

    /// A DROPFILES: the header, then each path and its zero, then one more.
    fn drop_files(paths: &[PathBuf]) -> Vec<u8> {
        let header = DROPFILES {
            pFiles: size_of::<DROPFILES>() as u32,
            fWide: true.into(),
            ..Default::default()
        };
        // SAFETY: a plain structure with no padding, read as its bytes.
        let mut bytes = unsafe {
            std::slice::from_raw_parts((&raw const header).cast::<u8>(), size_of::<DROPFILES>())
        }
        .to_vec();
        for path in paths {
            for unit in path.as_os_str().encode_wide().chain([0]) {
                bytes.extend(unit.to_le_bytes());
            }
        }
        bytes.extend([0, 0]);
        bytes
    }

    fn paths_in(files: HDROP) -> Vec<PathBuf> {
        // SAFETY: `files` is valid while the caller holds it; the buffers are
        // as long as Windows says, and one more for the zero.
        unsafe {
            (0..DragQueryFileW(files, u32::MAX, None))
                .map(|at| {
                    let mut text = vec![0; DragQueryFileW(files, at, None) as usize + 1];
                    let length = DragQueryFileW(files, at, Some(&mut text)) as usize;
                    PathBuf::from(OsString::from_wide(&text[..length]))
                })
                .collect()
        }
    }

    /// Puts files and folders there, to be copied or (`cut`) moved.
    pub fn put(paths: &[PathBuf], cut: bool) -> Result<(), String> {
        let _open = Open::new()?;
        // SAFETY: the clipboard is open.
        unsafe { EmptyClipboard() }.map_err(|error| error.message())?;
        let effect = if cut {
            DROPEFFECT_MOVE
        } else {
            DROPEFFECT_COPY
        };
        for (format, bytes) in [
            (u32::from(CF_HDROP.0), drop_files(paths)),
            (effect_format(), effect.0.to_le_bytes().to_vec()),
        ] {
            let memory = global(&bytes)?;
            // SAFETY: from here the memory is Windows', unless it refuses it.
            if let Err(error) = unsafe { SetClipboardData(format, Some(HANDLE(memory.0))) } {
                let _ = unsafe { GlobalFree(Some(memory)) };
                return Err(error.message());
            }
        }
        Ok(())
    }

    /// Whether there are files to paste. It doesn't open the clipboard.
    pub fn has_files() -> bool {
        // SAFETY: only a question.
        unsafe { IsClipboardFormatAvailable(CF_HDROP.0.into()) }.is_ok()
    }

    /// The files there, and whether they are to be moved.
    pub fn get() -> Option<(Vec<PathBuf>, bool)> {
        let _open = Open::new().ok()?;
        // SAFETY: what the clipboard returns is its own and valid while open.
        unsafe {
            let files = GetClipboardData(CF_HDROP.0.into()).ok()?;
            let paths = paths_in(HDROP(files.0));
            let cut = GetClipboardData(effect_format()).is_ok_and(|effect| {
                let memory = HGLOBAL(effect.0);
                if GlobalSize(memory) < 4 {
                    return false;
                }
                let from = GlobalLock(memory).cast::<u32>();
                if from.is_null() {
                    return false;
                }
                let effect = from.read_unaligned();
                let _ = GlobalUnlock(memory);
                effect & DROPEFFECT_MOVE.0 != 0
            });
            (!paths.is_empty()).then_some((paths, cut))
        }
    }

    /// Empties it: what was cut has been moved.
    pub fn clear() {
        if let Ok(_open) = Open::new() {
            // SAFETY: the clipboard is open.
            let _ = unsafe { EmptyClipboard() };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// Without the clipboard, which is the user's.
        #[test]
        fn windows_reads_back_the_files_written() {
            let paths = [r"C:\Uno\due.txt", r"D:\Perché no", r"C:\"].map(PathBuf::from);
            let memory = global(&drop_files(&paths)).unwrap();
            assert_eq!(paths_in(HDROP(memory.0)), paths);
            let _ = unsafe { GlobalFree(Some(memory)) };
        }
    }
}
