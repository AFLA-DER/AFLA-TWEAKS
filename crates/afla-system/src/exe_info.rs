//! Icon and friendly name of a program, read from its .exe file.

use std::path::Path;

/// What Windows shows for a program: its icon, its description (e.g. "Google
/// Chrome" for chrome.exe) and who made it (e.g. "Google LLC").
#[derive(Clone, Debug, Default)]
pub struct ExeInfo {
    /// 32x32 icon as PNG bytes.
    pub icon_png: Option<Vec<u8>>,
    pub description: Option<String>,
    pub company: Option<String>,
}

/// The icon number `index` of a file (.exe, .dll, .ico) as PNG, at the size
/// Windows calls large; a negative number is a resource id. Call it from a
/// background thread.
pub fn icon_png_at(path: &Path, index: i32) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        windows_impl::icon_png_at(path, index)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, index);
        None
    }
}

/// The icon Explorer shows for a file (a shortcut's is its program's), as PNG.
/// Call it from a background thread.
pub fn shell_icon_png(path: &Path) -> Option<Vec<u8>> {
    #[cfg(windows)]
    {
        windows_impl::shell_icon_png(path)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// What the maker calls the program, from its version information.
pub fn description(path: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        windows_impl::version_strings(path).0
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Who made a program or library, from its version information.
pub fn company(path: &Path) -> Option<String> {
    #[cfg(windows)]
    {
        windows_impl::version_strings(path).1
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        None
    }
}

/// Reads the icon, description and company of an executable. Never fails: missing
/// pieces are `None`. Call it from a background thread.
pub fn read_exe_info(path: &Path) -> ExeInfo {
    #[cfg(windows)]
    {
        let (description, company) = windows_impl::version_strings(path);
        ExeInfo {
            icon_png: windows_impl::icon_png(path),
            description,
            company,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        ExeInfo::default()
    }
}

pub(crate) fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgba).ok()?;
    }
    Some(out)
}

#[cfg(windows)]
pub(crate) use windows_impl::read_bitmap;

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn reads_icon_and_description_of_explorer() {
        let info = read_exe_info(Path::new(r"C:\Windows\explorer.exe"));
        let png = info.icon_png.expect("explorer.exe has an icon");
        assert!(png.starts_with(b"\x89PNG"));
        assert!(info.description.is_some());
        assert!(
            info.company
                .is_some_and(|company| company.contains("Microsoft"))
        );
    }

    #[test]
    fn the_shell_gives_an_icon() {
        let png = shell_icon_png(Path::new(r"C:\Windows\explorer.exe")).unwrap();
        assert!(png.starts_with(b"\x89PNG"));
        assert!(shell_icon_png(Path::new(r"C:\does-not-exist\nothing.exe")).is_none());
    }

    #[test]
    fn missing_file_gives_nothing() {
        let info = read_exe_info(Path::new(r"C:\does-not-exist\nothing.exe"));
        assert!(info.icon_png.is_none());
        assert!(info.description.is_none());
    }
}

#[cfg(windows)]
mod windows_impl {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC,
        DeleteObject, GetDIBits, GetObjectW, HBITMAP,
    };
    use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
    use windows::Win32::Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
    };
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::UI::Shell::{
        ExtractIconExW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SHGetFileInfoW,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO};
    use windows::core::PCWSTR;

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn icon_png(path: &Path) -> Option<Vec<u8>> {
        icon_png_at(path, 0)
    }

    pub fn icon_png_at(path: &Path, index: i32) -> Option<Vec<u8>> {
        let path_w = wide(path.as_os_str());
        let mut icon = HICON::default();
        // SAFETY: `path_w` is NUL-terminated and outlives the call; we ask for one large icon.
        let count =
            unsafe { ExtractIconExW(PCWSTR(path_w.as_ptr()), index, Some(&mut icon), None, 1) };
        if count == 0 || icon.is_invalid() {
            return None;
        }
        let result = icon_to_png(icon);
        // SAFETY: we own the icon returned by ExtractIconExW.
        unsafe {
            let _ = DestroyIcon(icon);
        }
        result
    }

    pub fn shell_icon_png(path: &Path) -> Option<Vec<u8>> {
        let path_w = wide(path.as_os_str());
        let mut info = SHFILEINFOW::default();
        // SAFETY: COM is started for this thread and ended below when it was
        // us; `path_w` is NUL-terminated and `info` is as big as said.
        let found = unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let found = SHGetFileInfoW(
                PCWSTR(path_w.as_ptr()),
                FILE_FLAGS_AND_ATTRIBUTES(0),
                Some(&mut info),
                size_of::<SHFILEINFOW>() as u32,
                SHGFI_ICON | SHGFI_LARGEICON,
            );
            if com.is_ok() {
                CoUninitialize();
            }
            found
        };
        if found == 0 || info.hIcon.is_invalid() {
            return None;
        }
        let result = icon_to_png(info.hIcon);
        // SAFETY: SHGetFileInfoW gives the icon to us.
        unsafe {
            let _ = DestroyIcon(info.hIcon);
        }
        result
    }

    fn icon_to_png(icon: HICON) -> Option<Vec<u8>> {
        let mut info = ICONINFO::default();
        // SAFETY: `icon` is a valid icon handle.
        unsafe { GetIconInfo(icon, &mut info) }.ok()?;
        let color = info.hbmColor;
        let mask = info.hbmMask;
        let pixels = if color.is_invalid() {
            None
        } else {
            read_bitmap(color).map(|(width, height, mut bgra)| {
                // Icons without an alpha channel take transparency from the mask.
                if bgra.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 0)
                    && let Some((_, _, mask_bits)) = read_bitmap(mask)
                {
                    for (pixel, mask_pixel) in bgra
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(mask_bits.as_chunks::<4>().0.iter())
                    {
                        pixel[3] = if mask_pixel[0] == 0 { 255 } else { 0 };
                    }
                }
                (width, height, bgra)
            })
        };
        // SAFETY: GetIconInfo created these bitmaps for us; we must delete them.
        unsafe {
            if !color.is_invalid() {
                let _ = DeleteObject(color.into());
            }
            if !mask.is_invalid() {
                let _ = DeleteObject(mask.into());
            }
        }
        let (width, height, bgra) = pixels?;
        let rgba: Vec<u8> = bgra
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| [pixel[2], pixel[1], pixel[0], pixel[3]])
            .collect();
        super::encode_png(width, height, &rgba)
    }

    /// Reads a bitmap as top-down 32-bit BGRA pixels.
    pub fn read_bitmap(bitmap: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
        let mut header = BITMAP::default();
        // SAFETY: `header` is a BITMAP and the size matches.
        let read = unsafe {
            GetObjectW(
                bitmap.into(),
                std::mem::size_of::<BITMAP>() as i32,
                Some(&mut header as *mut BITMAP as *mut c_void),
            )
        };
        if read == 0 || header.bmWidth <= 0 || header.bmHeight <= 0 {
            return None;
        }
        let (width, height) = (header.bmWidth as u32, header.bmHeight as u32);
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width as i32,
                biHeight: -(height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; (width * height * 4) as usize];
        // SAFETY: the buffer holds width*height 32-bit pixels, as requested in `info`.
        let lines = unsafe {
            let dc = CreateCompatibleDC(None);
            let lines = GetDIBits(
                dc,
                bitmap,
                0,
                height,
                Some(pixels.as_mut_ptr() as *mut c_void),
                &mut info,
                DIB_RGB_COLORS,
            );
            let _ = DeleteDC(dc);
            lines
        };
        (lines > 0).then_some((width, height, pixels))
    }

    /// The "FileDescription" and "CompanyName" in the program's version information.
    pub fn version_strings(path: &Path) -> (Option<String>, Option<String>) {
        let Some((data, language, code_page)) = version_block(path) else {
            return (None, None);
        };
        let read = |key: &str| version_string(&data, language, code_page, key);
        (read("FileDescription"), read("CompanyName"))
    }

    fn version_block(path: &Path) -> Option<(Vec<u8>, u16, u16)> {
        let path_w = wide(path.as_os_str());
        // SAFETY: `path_w` is NUL-terminated.
        let size = unsafe { GetFileVersionInfoSizeW(PCWSTR(path_w.as_ptr()), None) };
        if size == 0 {
            return None;
        }
        let mut data = vec![0u8; size as usize];
        // SAFETY: `data` has the size Windows asked for.
        unsafe {
            GetFileVersionInfoW(
                PCWSTR(path_w.as_ptr()),
                None,
                size,
                data.as_mut_ptr() as *mut c_void,
            )
        }
        .ok()?;

        // Language and code page of the first translation.
        let (language, code_page) = {
            let query = wide(std::ffi::OsStr::new("\\VarFileInfo\\Translation"));
            let mut buffer: *mut c_void = std::ptr::null_mut();
            let mut length = 0u32;
            // SAFETY: `data` holds the version block; Windows returns a pointer into it.
            let found = unsafe {
                VerQueryValueW(
                    data.as_ptr() as *const c_void,
                    PCWSTR(query.as_ptr()),
                    &mut buffer,
                    &mut length,
                )
            };
            if !found.as_bool() || buffer.is_null() || length < 4 {
                (0x0409u16, 0x04B0u16)
            } else {
                // SAFETY: the translation entry is two u16 values.
                let pair = unsafe { std::slice::from_raw_parts(buffer as *const u16, 2) };
                (pair[0], pair[1])
            }
        };

        Some((data, language, code_page))
    }

    fn version_string(data: &[u8], language: u16, code_page: u16, key: &str) -> Option<String> {
        let query = wide(std::ffi::OsStr::new(&format!(
            "\\StringFileInfo\\{language:04x}{code_page:04x}\\{key}"
        )));
        let mut buffer: *mut c_void = std::ptr::null_mut();
        let mut length = 0u32;
        // SAFETY: as above.
        let found = unsafe {
            VerQueryValueW(
                data.as_ptr() as *const c_void,
                PCWSTR(query.as_ptr()),
                &mut buffer,
                &mut length,
            )
        };
        if !found.as_bool() || buffer.is_null() || length == 0 {
            return None;
        }
        // SAFETY: Windows returns `length` UTF-16 units, including the terminating NUL.
        let units = unsafe { std::slice::from_raw_parts(buffer as *const u16, length as usize) };
        let text = String::from_utf16_lossy(units)
            .trim_end_matches('\0')
            .trim()
            .to_string();
        (!text.is_empty()).then_some(text)
    }
}
