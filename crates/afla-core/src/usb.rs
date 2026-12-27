//! Where the USB devices of a PC are plugged in, and whether another port
//! would suit them better.

/// Who the ports of a controller belong to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Processor,
    Chipset,
    /// A card, or a chip of its own on the board.
    Other,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Speed {
    /// 1.5 Mbit/s.
    Low,
    /// 12 Mbit/s.
    #[default]
    Full,
    /// 480 Mbit/s.
    High,
    /// 5 Gbit/s or more.
    Super,
}

/// What a hub says of one of its ports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    pub used: bool,
    pub hub: bool,
    pub speed: Speed,
    /// How often the PC asks the device for news, in millionths of a second.
    pub every_us: Option<u32>,
}

/// What a device is for, besides keyboards and mice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    #[default]
    Other,
    Disk,
    Sound,
    Camera,
    Bluetooth,
    Network,
    Printer,
    Controller,
}

impl Kind {
    /// From the names Windows gives to the classes of its parts.
    pub fn from_classes(classes: &[String]) -> Self {
        // A camera has a microphone too, and a headset some keys.
        [
            ("Camera", Kind::Camera),
            ("Image", Kind::Camera),
            ("DiskDrive", Kind::Disk),
            ("CDROM", Kind::Disk),
            ("Printer", Kind::Printer),
            ("Bluetooth", Kind::Bluetooth),
            ("Net", Kind::Network),
            ("MEDIA", Kind::Sound),
            ("AudioEndpoint", Kind::Sound),
            ("XnaComposite", Kind::Controller),
            ("XboxComposite", Kind::Controller),
        ]
        .into_iter()
        .find(|(class, _)| classes.iter().any(|one| one.eq_ignore_ascii_case(class)))
        .map_or(Kind::Other, |(_, kind)| kind)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Device {
    pub name: String,
    pub kind: Kind,
    pub keyboard: bool,
    pub mouse: bool,
    pub speed: Speed,
    /// Made for a faster port than the one it is in.
    pub slowed: bool,
    pub every_us: Option<u32>,
    /// The hubs on its way, those built in the PC left out.
    pub hubs: usize,
    /// Built in the PC: it can't be moved.
    pub built_in: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Controller {
    pub place: Place,
    /// Ports on the outside of the PC with nothing in them.
    pub free: usize,
    pub devices: Vec<Device>,
}

/// What to do with a device, the most useful first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advice {
    BuiltIn,
    /// It needs a faster port.
    Slowed,
    /// It goes through a hub.
    Hub,
    Fine,
}

impl Device {
    pub fn advice(&self) -> Advice {
        if self.built_in {
            Advice::BuiltIn
        } else if self.slowed {
            Advice::Slowed
        } else if self.hubs > 0 && (self.keyboard || self.mouse) {
            Advice::Hub
        } else {
            Advice::Fine
        }
    }

    /// The most signals a second this connection carries.
    pub fn most_hertz(&self) -> Option<u32> {
        self.every_us.map(|every| 1_000_000 / every.max(1))
    }
}

/// Reads the answer to `IOCTL_USB_GET_NODE_CONNECTION_INFORMATION_EX`: the
/// port's number, the device's descriptor, and one entry for each open pipe.
pub fn port(answer: &[u8]) -> Option<Port> {
    const HEAD: usize = 35;
    const PIPE: usize = 11;
    /// The way in, and a pipe the PC asks at a steady pace.
    const IN: u8 = 0x80;
    const INTERRUPT: u8 = 3;
    let head = answer.get(..HEAD)?;
    let speed = match head[23] {
        0 => Speed::Low,
        1 => Speed::Full,
        2 => Speed::High,
        _ => Speed::Super,
    };
    let pipes = u32::from_le_bytes(head[27..31].try_into().ok()?) as usize;
    let status = u32::from_le_bytes(head[31..35].try_into().ok()?);
    let every_us = (answer[HEAD..].as_chunks::<PIPE>().0.iter().take(pipes))
        .filter(|pipe| pipe[2] & IN != 0 && pipe[3] & 3 == INTERRUPT && pipe[6] > 0)
        .map(|pipe| match speed {
            Speed::Low | Speed::Full => u32::from(pipe[6]) * 1000,
            Speed::High | Speed::Super => 125 << (pipe[6].min(16) - 1),
        })
        .min();
    Some(Port {
        used: status != 0,
        hub: head[24] != 0,
        speed,
        every_us,
    })
}

/// Who a controller belongs to, from its instance ID and those above it.
pub fn place(chain: &[String]) -> Place {
    let chain: Vec<String> = chain.iter().map(|id| id.to_uppercase()).collect();
    // The chipsets of AMD's desktop boards and the switch that leads to them.
    let amd = |id: &String| id.contains(r"VEN_1022&DEV_43") || id.contains(r"VEN_1022&DEV_57");
    let Some(own) = chain.first() else {
        return Place::Other;
    };
    if chain.iter().any(amd) {
        return Place::Chipset;
    }
    if own.starts_with(r"PCI\VEN_1022") {
        return Place::Processor;
    }
    let behind = chain.get(1).is_some_and(|id| id.starts_with(r"PCI\"));
    if own.starts_with(r"PCI\VEN_8086") && !behind {
        // Intel's chipset is always device 20, its processor device 13.
        if own.ends_with("&A0") {
            return Place::Chipset;
        }
        if own.ends_with("&68") {
            return Place::Processor;
        }
    }
    Place::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_is_what_its_most_telling_part_is() {
        let kind = |classes: &[&str]| {
            Kind::from_classes(
                &classes
                    .iter()
                    .map(|one| one.to_string())
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(kind(&["USB", "MEDIA", "Camera"]), Kind::Camera);
        assert_eq!(kind(&["MEDIA", "HIDClass", "Keyboard"]), Kind::Sound);
        assert_eq!(kind(&["USB", "diskdrive"]), Kind::Disk);
        assert_eq!(kind(&["HIDClass", "Mouse"]), Kind::Other);
        assert_eq!(kind(&[]), Kind::Other);
    }

    fn answer(speed: u8, hub: u8, status: u32, pipes: &[[u8; 7]]) -> Vec<u8> {
        let mut bytes = vec![0; 35];
        bytes[23] = speed;
        bytes[24] = hub;
        bytes[27..31].copy_from_slice(&(pipes.len() as u32).to_le_bytes());
        bytes[31..35].copy_from_slice(&status.to_le_bytes());
        for pipe in pipes {
            bytes.extend(pipe);
            bytes.extend([0; 4]);
        }
        // Room Windows leaves at the end.
        bytes.extend([0xff; 40]);
        bytes
    }

    #[test]
    fn a_port_says_who_is_there_and_how_often_it_is_heard() {
        // Fast receiver: a way out, then two ways in every 8 and every 1.
        let pipes = [
            [7, 5, 0x01, 3, 64, 0, 1],
            [7, 5, 0x82, 3, 64, 0, 4],
            [7, 5, 0x83, 3, 64, 0, 1],
        ];
        let fast = port(&answer(2, 0, 1, &pipes)).unwrap();
        assert_eq!((fast.speed, fast.every_us), (Speed::High, Some(125)));
        let slow = port(&answer(1, 0, 1, &pipes[1..2])).unwrap();
        assert_eq!((slow.speed, slow.every_us), (Speed::Full, Some(4000)));
        let empty = port(&answer(0, 0, 0, &[])).unwrap();
        assert!(!empty.used && empty.every_us.is_none());
        assert!(port(&answer(2, 1, 1, &[])).unwrap().hub);
        assert_eq!(port(&[0; 10]), None);
    }

    #[test]
    fn a_controller_is_put_in_its_place() {
        let of = |chain: &[&str]| place(&chain.iter().map(|id| id.to_string()).collect::<Vec<_>>());
        let root = r"ACPI\PNP0A08\0";
        let bridge = r"PCI\VEN_1022&DEV_14B7\3&11583659&0&41";
        assert_eq!(
            of(&[r"PCI\VEN_1022&DEV_161D\4&31F4EC98&0&0341", bridge, root]),
            Place::Processor
        );
        assert_eq!(
            of(&[r"PCI\VEN_1022&DEV_43EE\5&1&0&0008", bridge, root]),
            Place::Chipset
        );
        assert_eq!(
            of(&[
                r"PCI\VEN_1022&DEV_149C\6&1&0&0",
                r"PCI\VEN_1022&DEV_57AD\4&1",
                root
            ]),
            Place::Chipset
        );
        assert_eq!(
            of(&[r"PCI\VEN_8086&DEV_7AE0\3&11583659&0&A0", root]),
            Place::Chipset
        );
        assert_eq!(
            of(&[r"PCI\VEN_8086&DEV_A71E\3&11583659&0&68", root]),
            Place::Processor
        );
        assert_eq!(
            of(&[r"PCI\VEN_1B21&DEV_2142\4&1&0&00E0", bridge, root]),
            Place::Other
        );
        assert_eq!(of(&[]), Place::Other);
    }

    #[test]
    fn only_what_can_be_moved_gets_an_advice() {
        let mouse = Device {
            mouse: true,
            hubs: 1,
            every_us: Some(125),
            ..Default::default()
        };
        assert_eq!(mouse.advice(), Advice::Hub);
        assert_eq!(mouse.most_hertz(), Some(8000));
        let disk = Device {
            mouse: false,
            ..mouse.clone()
        };
        assert_eq!(disk.advice(), Advice::Fine);
        let slowed = Device {
            slowed: true,
            ..disk
        };
        assert_eq!(slowed.advice(), Advice::Slowed);
        let built_in = Device {
            built_in: true,
            ..mouse
        };
        assert_eq!(built_in.advice(), Advice::BuiltIn);
    }
}
