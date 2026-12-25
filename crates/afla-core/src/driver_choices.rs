//! What goes on the PC with a graphics driver (PRD §6.2): the parts of the
//! maker's package and a few settings of the driver. Nothing but the driver
//! is needed; what each choice does is in `afla_system::driver_setup`.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::drivers::Vendor;

/// Something the user can add to the driver, in the order the app shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DriverChoice {
    /// NVIDIA's platform controllers: Dynamic Boost and the like.
    LaptopPower,
    /// Sound through the monitor's cable.
    HdmiAudio,
    PhysX,
    /// The USB-C port some cards have.
    UsbC,
    /// NVIDIA App or AMD Software. NVIDIA's brings its telemetry along.
    MakerApp,
    /// Parts of AMD Software.
    Recording,
    VirtualReality,
    ProcessorTuning,
    /// AMD's User Experience Program.
    Telemetry,
    /// AMD's drivers for a laptop's microphone, camera and AI processor.
    LaptopDevices,
    /// The sound of the monitor never sleeps.
    AudioAwake,
    NoAnsel,
    NoHdcp,
    /// AMD's card doesn't go in its deepest sleep.
    NoUlps,
}

impl DriverChoice {
    /// What there is for a maker.
    pub fn of(vendor: Vendor) -> &'static [Self] {
        match vendor {
            Vendor::Nvidia => &[
                Self::LaptopPower,
                Self::HdmiAudio,
                Self::PhysX,
                Self::UsbC,
                Self::MakerApp,
                Self::AudioAwake,
                Self::NoAnsel,
                Self::NoHdcp,
            ],
            Vendor::Amd => &[
                Self::HdmiAudio,
                Self::UsbC,
                Self::MakerApp,
                Self::Recording,
                Self::VirtualReality,
                Self::ProcessorTuning,
                Self::Telemetry,
                Self::LaptopDevices,
                Self::AudioAwake,
                Self::NoUlps,
            ],
            Vendor::Intel => &[],
        }
    }

    /// A setting of the driver, not a part of the package.
    pub fn is_setting(self) -> bool {
        matches!(
            self,
            Self::AudioAwake | Self::NoAnsel | Self::NoHdcp | Self::NoUlps
        )
    }

    /// What it can't be without.
    pub fn needs(self) -> Option<Self> {
        match self {
            Self::Recording | Self::VirtualReality | Self::ProcessorTuning | Self::Telemetry => {
                Some(Self::MakerApp)
            }
            Self::AudioAwake => Some(Self::HdmiAudio),
            _ => None,
        }
    }
}

/// Which driver to get, as the window asks for it. The resident looks for it
/// again by itself: no address comes from here.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wish {
    /// The graphics card (`Device::id`).
    pub card: String,
    pub version: String,
    pub studio: bool,
}

/// What the user picked.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Picked(BTreeSet<DriverChoice>);

impl Picked {
    /// Only the driver, and on a laptop what manages its power.
    pub fn first(vendor: Vendor, laptop: bool) -> Self {
        let mut picked = Self::default();
        if laptop && vendor == Vendor::Nvidia {
            picked.0.insert(DriverChoice::LaptopPower);
        }
        picked
    }

    pub fn has(&self, choice: DriverChoice) -> bool {
        self.0.contains(&choice)
    }

    /// Adds a choice with what it needs, or takes it off with what needs it.
    pub fn set(&mut self, choice: DriverChoice, on: bool) {
        if on {
            self.0.insert(choice);
            self.0.extend(choice.needs());
        } else {
            self.0
                .retain(|other| *other != choice && other.needs() != Some(choice));
        }
    }

    /// Only what exists for a maker, each with what it needs: this comes from
    /// another program.
    pub fn valid(self, vendor: Vendor) -> Self {
        let mut valid = Self::default();
        for choice in self.0 {
            if DriverChoice::of(vendor).contains(&choice) {
                valid.set(choice, true);
            }
        }
        valid
    }

    /// Whether the maker's telemetry comes along.
    pub fn telemetry(&self, vendor: Vendor) -> bool {
        match vendor {
            Vendor::Nvidia => self.has(DriverChoice::MakerApp),
            _ => self.has(DriverChoice::Telemetry),
        }
    }

    /// Whether a folder of NVIDIA's package goes on. Its installer takes the
    /// parts it finds: one the app doesn't know stays out.
    pub fn keeps_nvidia(&self, folder: &str) -> bool {
        let with = |choice| self.has(choice);
        match folder.to_lowercase().as_str() {
            "display.driver" | "nvi2" | "msvcrt" => true,
            "nvpcf" => with(DriverChoice::LaptopPower),
            "hdaudio" => with(DriverChoice::HdmiAudio),
            "physx" => with(DriverChoice::PhysX),
            "ppc" => with(DriverChoice::UsbC),
            "nvapp" | "nvapp.messagebus" | "nvbackend" | "nvcontainer" | "nvcpl" | "nvdlisr"
            | "nvtelemetry" | "nvvad" | "shadowplay" | "frameviewsdk" => {
                with(DriverChoice::MakerApp)
            }
            _ => false,
        }
    }

    /// Whether a package of AMD's manifests goes on, by its name and type.
    pub fn keeps_amd(&self, name: &str, kind: &str) -> bool {
        let with = |choice| self.has(choice);
        match name {
            "AMD Display Driver" => true,
            "AMD HDMI Audio Driver" => with(DriverChoice::HdmiAudio),
            "AMD Navi UCSI Driver" => with(DriverChoice::UsbC),
            "AMD DVR64" => with(DriverChoice::Recording),
            "AMD WVR64" => with(DriverChoice::VirtualReality),
            "RyzenMasterSDK" => with(DriverChoice::ProcessorTuning),
            "AMD User Experience Program Installer" => with(DriverChoice::Telemetry),
            _ if kind == "DRIVER" => with(DriverChoice::LaptopDevices),
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picked(choices: &[DriverChoice]) -> Picked {
        let mut picked = Picked::default();
        for choice in choices {
            picked.set(*choice, true);
        }
        picked
    }

    #[test]
    fn only_the_driver_and_the_laptops_power_come_by_themselves() {
        let laptop = Picked::first(Vendor::Nvidia, true);
        assert_eq!(laptop, picked(&[DriverChoice::LaptopPower]));
        assert!(!laptop.telemetry(Vendor::Nvidia));
        for (vendor, laptop) in [(Vendor::Nvidia, false), (Vendor::Amd, true)] {
            assert_eq!(Picked::first(vendor, laptop), Picked::default());
        }
    }

    #[test]
    fn a_choice_brings_what_it_needs_and_takes_away_what_needs_it() {
        let mut picks = picked(&[DriverChoice::Recording]);
        assert!(picks.has(DriverChoice::MakerApp));
        picks.set(DriverChoice::MakerApp, false);
        assert_eq!(picks, Picked::default());
    }

    #[test]
    fn a_choice_of_another_maker_is_dropped() {
        let mixed = picked(&[DriverChoice::PhysX, DriverChoice::NoUlps]);
        assert_eq!(
            mixed.clone().valid(Vendor::Amd),
            picked(&[DriverChoice::NoUlps])
        );
        assert_eq!(mixed.valid(Vendor::Intel), Picked::default());
        // Written by hand, without what it needs.
        let alone: Picked = serde_json::from_str(r#"["recording"]"#).unwrap();
        assert!(alone.valid(Vendor::Amd).has(DriverChoice::MakerApp));
    }

    #[test]
    fn telemetry_and_unknown_parts_stay_out_of_nvidias_package() {
        let driver = Picked::default();
        let folders = |picks: &Picked| {
            [
                "Display.Driver",
                "NVI2",
                "MSVCRT",
                "NVPCF",
                "HDAudio",
                "NvTelemetry",
                "NvApp",
                "NvContainer",
                "GFExperience",
            ]
            .into_iter()
            .filter(|folder| picks.keeps_nvidia(folder))
            .count()
        };
        assert_eq!(folders(&driver), 3);
        assert_eq!(folders(&picked(&[DriverChoice::LaptopPower])), 4);
        assert_eq!(folders(&picked(&[DriverChoice::MakerApp])), 6);
    }

    #[test]
    fn amds_telemetry_and_laptop_drivers_are_apart_from_its_app() {
        let app = picked(&[DriverChoice::MakerApp]);
        assert!(app.keeps_amd("AMD Display Driver", "DRIVER"));
        assert!(app.keeps_amd("AMD Settings", "MSI"));
        assert!(!app.keeps_amd("AMD User Experience Program Installer", "MSI"));
        assert!(!app.keeps_amd("AMD ACP BUS2", "DRIVER"));
        assert!(!app.telemetry(Vendor::Amd));
        assert!(picked(&[DriverChoice::Telemetry]).telemetry(Vendor::Amd));
    }
}
