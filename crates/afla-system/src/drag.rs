//! Dragging a file out of the app, onto the desktop, a folder or another
//! program: Windows' own drag and drop, with a small picture under the mouse.

/// The picture under the mouse, 4 bytes a pixel, blue first, its colors
/// already multiplied by how solid they are, as Windows wants them.
pub struct Shadow {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::Win32::Foundation::{COLORREF, POINT, SIZE};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, DeleteObject,
        HBITMAP,
    };
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance, IDataObject};
    use windows::Win32::System::Ole::DROPEFFECT_COPY;
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
    use windows::Win32::UI::Shell::{
        BHID_DataObject, CLSID_DragDropHelper, IDragSourceHelper, IShellItem,
        SHCreateItemFromParsingName, SHDRAGIMAGE, SHDoDragDrop,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetCursorPos, GetWindowThreadProcessId, WindowFromPoint,
    };
    use windows::core::HSTRING;

    use super::Shadow;

    /// The file as Windows drags it, with the picture when there is one.
    pub(super) fn data(path: &Path, shadow: Option<&Shadow>) -> windows::core::Result<IDataObject> {
        // SAFETY: plain COM calls with arguments that live through them.
        let data: IDataObject = unsafe {
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
            item.BindToHandler(None, &BHID_DataObject)?
        };
        if let Some(shadow) = shadow {
            // Without it Windows shows the file's icon: not worth stopping.
            let _ = put_shadow(&data, shadow);
        }
        Ok(data)
    }

    fn put_shadow(data: &IDataObject, shadow: &Shadow) -> windows::core::Result<()> {
        let bitmap = bitmap(shadow)?;
        let image = SHDRAGIMAGE {
            sizeDragImage: SIZE {
                cx: shadow.width as i32,
                cy: shadow.height as i32,
            },
            ptOffset: POINT {
                x: shadow.width as i32 / 2,
                y: shadow.height as i32 / 2,
            },
            hbmpDragImage: bitmap,
            // No color stands for "see-through": the bitmap says it itself.
            crColorKey: COLORREF(0xFFFF_FFFF),
        };
        // SAFETY: the image and the bitmap are valid; once it succeeds the
        // helper owns the bitmap, else it is deleted here.
        unsafe {
            let put = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER).and_then(
                |helper: IDragSourceHelper| helper.InitializeFromBitmap(&raw const image, data),
            );
            if put.is_err() {
                let _ = DeleteObject(bitmap.into());
            }
            put
        }
    }

    fn bitmap(shadow: &Shadow) -> windows::core::Result<HBITMAP> {
        let bytes = shadow.width as usize * shadow.height as usize * 4;
        if bytes == 0 || bytes != shadow.bgra.len() {
            return Err(windows::Win32::Foundation::E_INVALIDARG.into());
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: shadow.width as i32,
                // Negative: the first row is the top one.
                biHeight: -(shadow.height as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = std::ptr::null_mut();
        // SAFETY: Windows makes a bitmap of exactly this size and gives where
        // its pixels are; they are copied before anything else uses it.
        unsafe {
            let bitmap = CreateDIBSection(
                None,
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut pixels,
                None,
                0,
            )?;
            std::ptr::copy_nonoverlapping(shadow.bgra.as_ptr(), pixels.cast::<u8>(), bytes);
            Ok(bitmap)
        }
    }

    /// The mouse is on a window of ours: nothing left the app.
    fn over_this_app() -> bool {
        let (mut place, mut process) = (POINT::default(), 0);
        // SAFETY: plain questions, written in variables of ours.
        unsafe {
            if GetCursorPos(&raw mut place).is_ok() {
                GetWindowThreadProcessId(WindowFromPoint(place), Some(&raw mut process));
            }
        }
        process == std::process::id()
    }

    pub fn file(path: &Path, shadow: Option<&Shadow>) -> Result<bool, String> {
        // Let go meanwhile: Windows would drop it at once, wherever the mouse is.
        // SAFETY: it only reads the state of a button.
        if unsafe { GetAsyncKeyState(i32::from(VK_LBUTTON.0)) } >= 0 {
            return Ok(false);
        }
        let data = data(path, shadow).map_err(|error| error.message())?;
        // SAFETY: called on the window's thread, where OLE is ready; it returns
        // when the user lets go.
        unsafe { SHDoDragDrop(None, &data, None, DROPEFFECT_COPY) }
            .map(|effect| effect == DROPEFFECT_COPY && !over_this_app())
            .map_err(|error| error.message())
    }
}

/// Drags a copy of the file until the user lets go; whether something outside
/// this app took it. On the window's thread, outside of its drawing: it
/// goes on answering Windows meanwhile.
#[cfg(windows)]
pub fn file(path: &std::path::Path, shadow: Option<&Shadow>) -> Result<bool, String> {
    imp::file(path, shadow)
}

#[cfg(not(windows))]
pub fn file(_: &std::path::Path, _: Option<&Shadow>) -> Result<bool, String> {
    Err("only on Windows".into())
}

#[cfg(all(test, windows))]
mod tests {
    use windows::Win32::System::Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
    use windows::Win32::System::Ole::{CF_HDROP, OleInitialize, OleUninitialize};

    use super::{Shadow, imp};

    #[test]
    fn windows_gets_a_file_with_its_picture() {
        let path = std::env::temp_dir().join(format!("afla-drag-{}.png", std::process::id()));
        std::fs::write(&path, b"x").unwrap();
        // SAFETY: OLE is started and ended on this test's own thread.
        unsafe { OleInitialize(None) }.unwrap();
        let shadow = Shadow {
            width: 4,
            height: 2,
            bgra: vec![255; 32],
        };
        let data = imp::data(&path, Some(&shadow)).unwrap();
        let files = FORMATETC {
            cfFormat: CF_HDROP.0,
            ptd: std::ptr::null_mut(),
            dwAspect: DVASPECT_CONTENT.0,
            lindex: -1,
            tymed: TYMED_HGLOBAL.0 as u32,
        };
        // SAFETY: the format is valid while it is read.
        assert!(unsafe { data.QueryGetData(&raw const files) }.is_ok());
        drop(data);
        // SAFETY: as above.
        unsafe { OleUninitialize() };
        let _ = std::fs::remove_file(&path);
    }
}
