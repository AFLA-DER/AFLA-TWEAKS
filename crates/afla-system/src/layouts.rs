//! The keyboard layouts of Windows: which there are, which is in use and what
//! each key writes in one of them.
//!
//! A layout is read from its own file. Asking Windows to load it instead
//! would add it to the user's list.

use std::collections::BTreeMap;

use afla_core::input::{Key, sign};
use windows::Win32::Foundation::{ERROR_SUCCESS, FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{HSTRING, PCWSTR, s, w};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    /// Its number in Windows, like 0x00000410.
    pub id: u32,
    pub name: String,
}

const PLACE: PCWSTR = w!(r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts");

/// Every layout of this Windows, by name.
pub fn all() -> Vec<Layout> {
    let mut found = Vec::new();
    let mut place = HKEY::default();
    // SAFETY: a key opened to read and closed below.
    unsafe {
        if RegOpenKeyExW(HKEY_LOCAL_MACHINE, PLACE, None, KEY_READ, &mut place) != ERROR_SUCCESS {
            return found;
        }
        for index in 0.. {
            let mut name = [0u16; 32];
            let mut len = name.len() as u32;
            let into = Some(windows::core::PWSTR(name.as_mut_ptr()));
            if RegEnumKeyExW(place, index, into, &mut len, None, None, None, None) != ERROR_SUCCESS
            {
                break;
            }
            let id = String::from_utf16_lossy(&name[..len as usize]);
            let Ok(id) = u32::from_str_radix(&id, 16) else {
                continue;
            };
            if let Some(name) = name_of(id) {
                found.push(Layout { id, name });
            }
        }
        let _ = RegCloseKey(place);
    }
    found.sort_by_cached_key(|one| one.name.to_lowercase());
    found
}

fn name_of(id: u32) -> Option<String> {
    let translated = text(id, w!("Layout Display Name")).and_then(|place| {
        let mut name = [0u16; 128];
        // SAFETY: the buffer is as long as said.
        unsafe { SHLoadIndirectString(&HSTRING::from(place), &mut name, None) }.ok()?;
        let end = name.iter().position(|unit| *unit == 0)?;
        Some(String::from_utf16_lossy(&name[..end]))
    });
    translated
        .filter(|name| !name.is_empty())
        .or_else(|| text(id, w!("Layout Text")))
}

fn text(id: u32, value: PCWSTR) -> Option<String> {
    let key = HSTRING::from(format!(
        r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts\{id:08x}"
    ));
    let mut buffer = [0u16; 260];
    let mut size = size_of_val(&buffer) as u32;
    // SAFETY: the size is the buffer's, in bytes.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            &key,
            value,
            RRF_RT_REG_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    let end = buffer.iter().position(|unit| *unit == 0)?;
    (read == ERROR_SUCCESS && end > 0).then(|| String::from_utf16_lossy(&buffer[..end]))
}

/// The layout Windows uses now, in the window in front.
pub fn in_use() -> u32 {
    // SAFETY: plain numbers; the layout may change at any time.
    let handle = unsafe {
        let thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        GetKeyboardLayout(thread).0 as usize as u32
    };
    let (device, language) = (handle >> 16, handle & 0xffff);
    if device & 0xf000 != 0xf000 {
        // The layout's own number, or a standard one for another language.
        return if device == 0 { language } else { device };
    }
    // A layout beyond the first of its language is known by "Layout Id".
    let wanted = format!("{:04x}", device & 0xfff);
    all()
        .into_iter()
        .map(|one| one.id)
        .find(|id| text(*id, w!("Layout Id")).is_some_and(|has| has.eq_ignore_ascii_case(&wanted)))
        .unwrap_or(language)
}

/// The file's tables, as `kbd.h` of the Windows driver kit describes them.
#[repr(C)]
struct Tables {
    modifiers: *const u8,
    characters: *const Characters,
    dead: *const u8,
    names: [*const u8; 3],
    places: *const u16,
    places_len: u8,
}

/// The keys that write a given number of characters each.
#[repr(C)]
struct Characters {
    rows: *const u8,
    count: u8,
    size: u8,
}

struct Library(HMODULE);

impl Drop for Library {
    fn drop(&mut self) {
        // SAFETY: loaded once by us.
        let _ = unsafe { FreeLibrary(self.0) };
    }
}

/// What each key of the drawing writes in a layout.
pub fn letters(id: u32) -> Option<BTreeMap<Key, String>> {
    let file = text(id, w!("Layout File"))?;
    // Only a name: the file is looked for in System32 and nowhere else.
    if file.contains(['\\', '/', ':']) {
        return None;
    }
    // SAFETY: Windows' own file, which only holds tables; they are read within
    // the lengths and the end marks `kbd.h` gives them, before it is let go.
    unsafe {
        let library = LoadLibraryExW(&HSTRING::from(file), None, LOAD_LIBRARY_SEARCH_SYSTEM32);
        let library = Library(library.ok()?);
        let tables = GetProcAddress(library.0, s!("KbdLayerDescriptor"))?;
        let tables: extern "system" fn() -> *const Tables = std::mem::transmute(tables);
        let tables = tables().as_ref()?;
        if tables.places.is_null() || tables.characters.is_null() {
            return None;
        }
        let places = std::slice::from_raw_parts(tables.places, tables.places_len.into());
        let written = characters(tables.characters);
        Some(
            places
                .iter()
                .enumerate()
                .filter(|(place, _)| sign(*place as Key).is_none())
                .filter_map(|(place, code)| {
                    let letter = written.get(&(*code as u8))?;
                    Some((place as Key, letter.clone()))
                })
                .collect(),
        )
    }
}

/// The first character of each virtual key.
///
/// # Safety
/// `group` points to the tables of a loaded layout.
unsafe fn characters(mut group: *const Characters) -> BTreeMap<u8, String> {
    /// `WCH_DEAD`: an accent, written in the next row.
    const ACCENT: u16 = 0xf001;
    let mut found = BTreeMap::new();
    // SAFETY: the groups end with an empty one, and the rows with a zero.
    unsafe {
        while !(*group).rows.is_null() && (*group).size >= 4 {
            let size = usize::from((*group).size);
            let mut row = (*group).rows;
            let first = |row: *const u8| row.add(2).cast::<u16>().read_unaligned();
            while *row != 0 {
                let mut unit = first(row);
                if unit == ACCENT {
                    unit = first(row.add(size));
                }
                if let Some(letter) = char::from_u32(unit.into())
                    && letter > ' '
                    && !(0xe000..0xf900).contains(&unit)
                    && *row != 0xff
                {
                    // "ß" would become two letters.
                    let upper: String = letter.to_uppercase().collect();
                    let shown = if upper.chars().count() == 1 {
                        upper
                    } else {
                        letter.into()
                    };
                    found.entry(*row).or_insert(shown);
                }
                row = row.add(size);
            }
            group = group.add(1);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_layouts_say_what_is_printed_on_their_keys() {
        // The same keys on an Italian, American, German and French keyboard.
        for (id, keys) in [
            (
                0x0410,
                [(0x10, "Q"), (0x1a, "È"), (0x27, "Ò"), (0x29, "\\")],
            ),
            (0x0409, [(0x10, "Q"), (0x1a, "["), (0x27, ";"), (0x29, "`")]),
            (0x0407, [(0x15, "Z"), (0x1a, "Ü"), (0x27, "Ö"), (0x0c, "ß")]),
            (0x040c, [(0x10, "A"), (0x1e, "Q"), (0x27, "M"), (0x1a, "^")]),
        ] {
            let letters = letters(id).unwrap();
            for (key, letter) in keys {
                assert_eq!(letters[&key], letter, "{id:x} {key:x}");
            }
        }
        assert_eq!(letters(0xdead_beef), None);
    }

    #[test]
    fn every_layout_of_this_windows_can_be_read() {
        let all = all();
        assert!(all.len() > 100, "{}", all.len());
        let mut few = Vec::new();
        for one in &all {
            let count = letters(one.id).map(|all| all.len());
            assert!(count.is_some(), "{one:?}");
            if count < Some(30) {
                few.push((one.id, one.name.clone(), count));
            }
        }
        // Only old scripts, out of the first 65536 characters.
        assert!(few.len() <= 10, "{few:x?}");
        assert!(all.iter().any(|one| one.id == in_use()));
    }
}
