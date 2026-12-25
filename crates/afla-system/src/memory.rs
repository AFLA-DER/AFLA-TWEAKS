//! The PC's memory modules, from the table of its firmware. No administrator.

use afla_core::memory::Slot;

/// Its slots, read once: they can't change while the PC is on. Empty when the
/// firmware does not list them.
pub fn slots() -> &'static [Slot] {
    static SLOTS: std::sync::OnceLock<Vec<Slot>> = std::sync::OnceLock::new();
    SLOTS.get_or_init(|| {
        let table = table();
        // Before the table, 8 bytes: its version and its length.
        afla_core::memory::slots(table.get(8..).unwrap_or_default())
    })
}

#[cfg(windows)]
fn table() -> Vec<u8> {
    use windows::Win32::System::SystemInformation::{
        FIRMWARE_TABLE_PROVIDER, GetSystemFirmwareTable,
    };
    let provider = FIRMWARE_TABLE_PROVIDER(u32::from_be_bytes(*b"RSMB"));
    // SAFETY: without a buffer it only says how big the table is.
    let size = unsafe { GetSystemFirmwareTable(provider, 0, None) };
    let mut table = vec![0; size as usize];
    // SAFETY: the buffer is as big as it says.
    let written = unsafe { GetSystemFirmwareTable(provider, 0, Some(&mut table)) };
    table.truncate(written as usize);
    table
}

#[cfg(not(windows))]
fn table() -> Vec<u8> {
    Vec::new()
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn this_pc_lists_its_memory() {
        let slots = super::slots();
        println!("{slots:#?}");
        // A virtual machine may list none; what is listed has a size.
        for module in slots.iter().filter_map(|slot| slot.module.as_ref()) {
            assert!(module.bytes.is_none_or(|bytes| bytes > 0));
        }
    }
}
