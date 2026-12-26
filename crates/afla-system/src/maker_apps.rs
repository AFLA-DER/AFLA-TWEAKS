//! The graphics card makers' own programs (Drivers page): NVIDIA's app, its
//! old control panel and AMD's app. The first two come from the Microsoft
//! Store, through WinGet; AMD's comes with its driver.

use std::path::{Path, PathBuf};

use afla_core::drivers::Vendor;
use afla_core::input::Maker;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MakerApp {
    NvidiaApp,
    NvidiaPanel,
    AmdSoftware,
}

/// The panel's package in the Store, without its version.
const PANEL_FAMILY: &str = "NVIDIACorp.NVIDIAControlPanel_56jybvy8sckqj";
const PANEL_ENTRY: &str = "NVIDIACorp.NVIDIAControlPanel";

impl MakerApp {
    pub const ALL: [MakerApp; 3] = [
        MakerApp::NvidiaApp,
        MakerApp::NvidiaPanel,
        MakerApp::AmdSoftware,
    ];

    pub fn vendor(self) -> Vendor {
        match self {
            MakerApp::NvidiaApp | MakerApp::NvidiaPanel => Vendor::Nvidia,
            MakerApp::AmdSoftware => Vendor::Amd,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            MakerApp::NvidiaApp => "NVIDIA App",
            MakerApp::NvidiaPanel => "NVIDIA Control Panel",
            MakerApp::AmdSoftware => "AMD Software: Adrenalin Edition",
        }
    }

    /// Its id in the Store's catalog, when it can be had by itself.
    pub fn id(self) -> Option<&'static str> {
        match self {
            MakerApp::NvidiaApp => Some("XP8CLZL93F5Z4P"),
            MakerApp::NvidiaPanel => Some("9NF8H0H7WMLT"),
            MakerApp::AmdSoftware => None,
        }
    }

    /// Where it goes under Program Files.
    fn program(self) -> &'static str {
        match self {
            MakerApp::NvidiaApp => r"NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe",
            // With the drivers from before the Store.
            MakerApp::NvidiaPanel => r"NVIDIA Corporation\Control Panel Client\nvcplui.exe",
            MakerApp::AmdSoftware => r"AMD\CNext\CNext\RadeonSoftware.exe",
        }
    }
}

/// What to open for a program that is on this PC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opens {
    Program(PathBuf),
    /// A Store app, by the name Windows starts it with.
    Store(String),
}

/// Whether it is on this PC, and how it opens. Off the window's thread.
pub fn find(app: MakerApp) -> Option<Opens> {
    if app == MakerApp::NvidiaPanel && crate::installed::has_family(PANEL_FAMILY) {
        return Some(Opens::Store(format!("{PANEL_FAMILY}!{PANEL_ENTRY}")));
    }
    let program = program_files()?.join(app.program());
    program.is_file().then_some(Opens::Program(program))
}

/// Armoury Crate's package in the Store, without its version.
const ARMOURY_FAMILY: &str = "B9ECED6F.ArmouryCrate_qmba6cd70vzyy";

/// The same for the program of a keyboard's or a mouse's maker. The ones whose
/// place isn't known here are looked for in Programs.
pub fn find_input(maker: Maker) -> Option<Opens> {
    let program = match maker {
        Maker::Asus => {
            return crate::installed::has_family(ARMOURY_FAMILY)
                .then(|| Opens::Store(format!("{ARMOURY_FAMILY}!App")));
        }
        Maker::Corsair => r"Corsair\Corsair iCUE5 Software\iCUE.exe",
        Maker::Logitech => r"LGHUB\lghub.exe",
        Maker::SteelSeries => r"SteelSeries\GG\SteelSeriesGG.exe",
        Maker::Microsoft | Maker::Razer => return None,
    };
    let program = program_files()?.join(program);
    program.is_file().then_some(Opens::Program(program))
}

/// Opens it as Start does.
pub fn open(what: &Opens) -> Result<(), String> {
    match what {
        Opens::Program(program) => {
            crate::processes::open_file(program).map_err(|error| error.to_string())
        }
        Opens::Store(name) => {
            std::process::Command::new(crate::processes::windows_dir().join("explorer.exe"))
                .arg(Path::new(r"shell:AppsFolder").join(name))
                .spawn()
                .map(|_| ())
                .map_err(|error| error.to_string())
        }
    }
}

#[cfg(windows)]
fn program_files() -> Option<PathBuf> {
    crate::shortcuts::known(&windows::Win32::UI::Shell::FOLDERID_ProgramFiles).ok()
}

#[cfg(not(windows))]
fn program_files() -> Option<PathBuf> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "reads this PC"]
    fn what_is_here() {
        for app in MakerApp::ALL {
            println!("{app:?}: {:?}", find(app));
        }
    }
}
