//! What the app knows of the Linux distributions Microsoft lists: who makes
//! them, what they need, how they are used. Read on their makers' own sites
//! and on the packages themselves (27/12/2026).

/// Distributions of the same maker, used the same way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Ubuntu,
    Debian,
    Kali,
    Fedora,
    Alma,
    /// Rocky Linux as CIQ sells and supports it.
    Rocky,
    OpenSuse,
    Suse,
    Arch,
    Elxr,
    Azure,
}

impl Family {
    pub const ALL: [Family; 11] = [
        Family::Ubuntu,
        Family::Debian,
        Family::Kali,
        Family::Fedora,
        Family::Alma,
        Family::Rocky,
        Family::OpenSuse,
        Family::Suse,
        Family::Arch,
        Family::Elxr,
        Family::Azure,
    ];

    /// How the names `wsl` uses begin, in lower case.
    fn start(self) -> &'static str {
        match self {
            Family::Ubuntu => "ubuntu",
            Family::Debian => "debian",
            Family::Kali => "kali",
            Family::Fedora => "fedora",
            Family::Alma => "almalinux",
            Family::Rocky => "rlcplus",
            Family::OpenSuse => "opensuse",
            Family::Suse => "suse",
            Family::Arch => "arch",
            Family::Elxr => "elxr",
            Family::Azure => "azurelinux",
        }
    }

    /// `None` for one the app does not know (Microsoft adds new ones).
    pub fn of(name: &str) -> Option<Self> {
        let name = name.to_lowercase();
        Self::ALL
            .into_iter()
            .find(|family| name.starts_with(family.start()))
    }

    pub fn site(self) -> &'static str {
        match self {
            Family::Ubuntu => "https://ubuntu.com/desktop/wsl",
            Family::Debian => "https://www.debian.org/",
            Family::Kali => "https://www.kali.org/docs/wsl/",
            Family::Fedora => "https://fedoraproject.org/",
            Family::Alma => "https://almalinux.org/",
            Family::Rocky => "https://ciq.com/products/rocky-linux/plus",
            Family::OpenSuse => "https://www.opensuse.org/",
            Family::Suse => "https://www.suse.com/products/server/",
            Family::Arch => "https://archlinux.org/",
            Family::Elxr => "https://elxr.org/",
            Family::Azure => "https://github.com/microsoft/azurelinux",
        }
    }

    /// The maker's color, as 0xRRGGBB; none where the app shows no logo.
    pub fn color(self) -> Option<u32> {
        Some(match self {
            Family::Ubuntu => 0xE95420,
            Family::Debian => 0xA81D33,
            Family::Kali => 0x367BF0,
            Family::Fedora => 0x3C6EB4,
            Family::Alma => 0x0F4266,
            Family::OpenSuse => 0x73BA25,
            Family::Suse => 0x0C322C,
            Family::Arch => 0x1793D1,
            Family::Rocky | Family::Elxr | Family::Azure => return None,
        })
    }

    /// The least memory its maker asks for to put it on a whole PC, in MB.
    pub fn memory_mb(self) -> Option<u64> {
        Some(match self {
            Family::Ubuntu | Family::Alma => 1536,
            Family::Debian | Family::Arch => 512,
            Family::Kali => 128,
            Family::Fedora | Family::Rocky => 4096,
            Family::OpenSuse => 2048,
            Family::Suse => 1024,
            Family::Elxr | Family::Azure => return None,
        })
    }

    /// What installs its programs.
    pub fn packages(self) -> &'static str {
        match self {
            Family::Ubuntu | Family::Debian | Family::Kali | Family::Elxr => "apt",
            Family::Fedora | Family::Alma | Family::Rocky | Family::Azure => "dnf",
            Family::OpenSuse | Family::Suse => "zypper",
            Family::Arch => "pacman",
        }
    }

    /// What a desktop in a window takes, for those the app knows the names of:
    /// XFCE, a browser, the window that holds them and what makes them look of
    /// today. `None`: only the terminal, as on those made for servers.
    pub fn desktop(self, italian: bool) -> Option<Vec<&'static str>> {
        const DEBIAN: &[&str] = &[
            "xfce4",
            "xfce4-terminal",
            "mousepad",
            "xfce4-screenshooter",
            "xserver-xephyr",
            "libxtst6",
            "x11-xkb-utils",
            "dbus-x11",
            "xclip",
            "librsvg2-common",
            "locales",
            "python3-gi",
            "gir1.2-gtk-3.0",
            "arc-theme",
            "papirus-icon-theme",
            "xfce4-whiskermenu-plugin",
            "fonts-inter",
        ];
        const FEDORA: &[&str] = &[
            "xfce4-session",
            "xfce4-panel",
            "xfce4-settings",
            "xfce4-appfinder",
            "xfce4-terminal",
            "xfdesktop",
            "xfwm4",
            "Thunar",
            "mousepad",
            "xfce4-screenshooter",
            "firefox",
            "xorg-x11-server-Xephyr",
            "libXtst",
            "setxkbmap",
            "dbus-daemon",
            "xclip",
            "librsvg2",
            "python3-gobject",
            "gtk3",
            "arc-theme",
            "papirus-icon-theme",
            "xfce4-whiskermenu-plugin",
            "rsms-inter-fonts",
        ];
        const SUSE: &[&str] = &[
            "xfce4-session",
            "xfce4-panel",
            "xfce4-settings",
            "xfce4-appfinder",
            "xfce4-terminal",
            "xfdesktop",
            "xfwm4",
            "thunar",
            "mousepad",
            "xfce4-screenshooter",
            "MozillaFirefox",
            "xorg-x11-server-extra",
            "libXtst6",
            "setxkbmap",
            "dbus-1-daemon",
            "dbus-1-tools",
            "xclip",
            "glibc-locale",
            "python3-gobject",
            "python3-gobject-Gdk",
            "typelib-1_0-Gtk-3_0",
            "materia-gtk-theme",
            "papirus-icon-theme",
            "xfce4-whiskermenu-plugin",
            "inter-fonts",
        ];
        const ARCH: &[&str] = &[
            "xfce4-session",
            "xfce4-panel",
            "xfce4-settings",
            "xfce4-appfinder",
            "xfce4-terminal",
            "xfdesktop",
            "xfwm4",
            "thunar",
            "mousepad",
            "xfce4-screenshooter",
            "firefox",
            "xorg-server-xephyr",
            "libxtst",
            "xorg-setxkbmap",
            "xclip",
            "librsvg",
            "ttf-dejavu",
            "sudo",
            "python-gobject",
            "gtk3",
            "materia-gtk-theme",
            "papirus-icon-theme",
            "xfce4-whiskermenu-plugin",
            "inter-font",
        ];
        // The last ones: the browser, where it isn't above, and what speaks
        // Italian. Ubuntu's Firefox is a snap, which takes more than a package.
        let (all, more, own): (_, &[&str], &[&str]) = match self {
            Family::Debian | Family::Kali => (DEBIAN, &["firefox-esr"], &["firefox-esr-l10n-it"]),
            Family::Ubuntu => (DEBIAN, &["epiphany-browser"], &["language-pack-gnome-it"]),
            Family::Fedora => (FEDORA, &[], &["glibc-langpack-it"]),
            Family::OpenSuse => (SUSE, &[], &["MozillaFirefox-translations-common"]),
            Family::Arch => (ARCH, &[], &["firefox-i18n-it"]),
            Family::Alma | Family::Rocky | Family::Suse | Family::Elxr | Family::Azure => {
                return None;
            }
        };
        let own = if italian { own } else { &[] };
        Some([all, more, own].concat())
    }

    /// The two commands of the first day: its updates, and a program.
    pub fn commands(self) -> [&'static str; 2] {
        match self.packages() {
            "apt" => ["sudo apt update", "sudo apt install git"],
            "dnf" => ["sudo dnf upgrade", "sudo dnf install git"],
            "zypper" => ["sudo zypper update", "sudo zypper install git"],
            // Arch opens as root, without `sudo`.
            _ => ["pacman -Syu", "pacman -S git"],
        }
    }

    /// What its terminal writes before a command.
    pub fn prompt(self) -> &'static str {
        match self {
            Family::Ubuntu | Family::Debian | Family::Elxr => "alex@pc:~$",
            Family::Kali => "┌──(alex㉿pc)-[~]\n└─$",
            Family::OpenSuse | Family::Suse => "alex@pc:~>",
            Family::Arch => "[root@pc ~]#",
            Family::Fedora | Family::Alma | Family::Rocky | Family::Azure => "[alex@pc ~]$",
        }
    }
}

/// How much a package weighs and how much it takes once unpacked, in bytes.
/// The weight is only for the package with that SHA-256 (its first 16
/// digits): of another one the app asks its server.
struct Known {
    name: &'static str,
    sha: &'static str,
    weight: u64,
    unpacked: u64,
}

const fn known(name: &'static str, sha: &'static str, weight: u64, unpacked: u64) -> Known {
    Known {
        name,
        sha,
        weight,
        unpacked,
    }
}

const KNOWN: [Known; 22] = [
    known("Ubuntu", "48d56724b5c8e60f", 418_495_746, 1_313_351_680),
    known(
        "Ubuntu-26.04",
        "48d56724b5c8e60f",
        418_495_746,
        1_313_351_680,
    ),
    known(
        "Ubuntu-24.04",
        "bb415d824822c4b8",
        388_975_696,
        1_275_596_800,
    ),
    known(
        "Ubuntu-22.04",
        "4499c4fe257f2fc8",
        360_684_292,
        1_205_944_320,
    ),
    known(
        "Ubuntu-20.04",
        "a9073f3726aab966",
        347_069_407,
        1_142_169_600,
    ),
    known(
        "openSUSE-Tumbleweed",
        "8dc758983be62edd",
        61_477_332,
        297_216_000,
    ),
    known(
        "openSUSE-Leap-16.1",
        "f37cb553c0eef872",
        57_270_344,
        280_565_760,
    ),
    known(
        "RLCPlus-9",
        "202ba60ac09205b3",
        1_516_487_334,
        2_127_144_960,
    ),
    known(
        "RLCPlus-10",
        "2b181172c9aa3160",
        1_144_283_802,
        1_725_102_080,
    ),
    known(
        "SUSE-Linux-Enterprise-15-SP7",
        "613cd876a2337739",
        98_599_732,
        645_642_240,
    ),
    known(
        "SUSE-Linux-Enterprise-16.1",
        "7f248a1c02d82b53",
        70_324_900,
        325_324_800,
    ),
    known("kali-linux", "894b95fd3de55893", 251_988_805, 799_252_480),
    known("Debian", "5ec7dc68216e75d1", 89_228_801, 237_998_080),
    known("AlmaLinux-8", "77a662e2947a1482", 129_055_022, 344_419_840),
    known("AlmaLinux-9", "bfb570358d90c4be", 110_994_907, 285_941_248),
    known(
        "AlmaLinux-Kitten-10",
        "ada0914f1331fddf",
        116_669_366,
        305_596_928,
    ),
    known("AlmaLinux-10", "14e41c8b2ee7797e", 117_966_223, 308_110_336),
    known("archlinux", "6708abd8ea7ed1af", 118_589_312, 567_009_280),
    known(
        "FedoraLinux-45",
        "d20e476140d4cb12",
        170_807_901,
        498_534_400,
    ),
    known(
        "FedoraLinux-44",
        "2e5b153ba4b63995",
        162_846_319,
        473_999_360,
    ),
    known("eLxr", "f94e0c44be515504", 99_220_576, 267_632_640),
    known("AzureLinux-4", "72475ebd5c2f985a", 176_682_312, 520_458_240),
];

fn short(sha: &str) -> String {
    let sha = sha.to_lowercase();
    sha.trim_start_matches("0x").chars().take(16).collect()
}

/// What the package with this SHA-256 weighs, if the app knows it.
pub fn weight(sha: &str) -> Option<u64> {
    let sha = short(sha);
    let found = KNOWN.iter().find(|one| one.sha == sha)?;
    Some(found.weight)
}

/// About how much it takes on the disk just installed.
pub fn unpacked(name: &str) -> Option<u64> {
    let found = KNOWN.iter().find(|one| one.name == name)?;
    Some(found.unpacked)
}

/// The year its maker's free security updates end, where it says one.
pub fn updates_until(name: &str) -> Option<u16> {
    Some(match name {
        "Ubuntu" | "Ubuntu-26.04" => 2031,
        "Ubuntu-24.04" => 2029,
        "Ubuntu-22.04" => 2027,
        "Ubuntu-20.04" => 2025,
        "AlmaLinux-8" => 2029,
        "AlmaLinux-9" => 2032,
        "AlmaLinux-10" => 2035,
        _ => return None,
    })
}

/// The versions 10 of the Red Hat family are built for x86-64-v3: without
/// AVX2 and its companions they do not start.
pub fn needs_avx2(name: &str) -> bool {
    ["AlmaLinux-10", "AlmaLinux-Kitten-10", "RLCPlus-10"].contains(&name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_finds_its_own_family() {
        for (name, family) in [
            ("Ubuntu-24.04", Family::Ubuntu),
            ("openSUSE-Leap-16.1", Family::OpenSuse),
            ("SUSE-Linux-Enterprise-16.1", Family::Suse),
            ("AlmaLinux-Kitten-10", Family::Alma),
            ("kali-linux", Family::Kali),
            ("archlinux", Family::Arch),
            ("FedoraLinux-45", Family::Fedora),
            ("AzureLinux-4", Family::Azure),
        ] {
            assert_eq!(Family::of(name), Some(family), "{name}");
        }
        assert_eq!(Family::of("docker-desktop"), None);
        assert_eq!(Family::of("Brand new"), None);
        assert!(KNOWN.iter().all(|one| Family::of(one.name).is_some()));
    }

    #[test]
    fn a_weight_is_only_for_that_very_package() {
        let ubuntu = "0x48D56724B5C8E60F24893e83e73bbb58";
        assert_eq!(weight(ubuntu), Some(418_495_746));
        assert_eq!(weight("48d56724b5c8e60a"), None);
        assert_eq!(weight(""), None);
        // Unpacked it is never lighter.
        assert!(KNOWN.iter().all(|one| one.unpacked > one.weight));
        assert!(KNOWN.iter().all(|one| one.sha == short(one.sha)));
    }

    #[test]
    fn a_desktop_is_only_where_its_programs_are_known() {
        for family in Family::ALL {
            let servers = matches!(
                family,
                Family::Alma | Family::Rocky | Family::Suse | Family::Elxr | Family::Azure
            );
            assert_eq!(family.desktop(true).is_none(), servers, "{family:?}");
            let Some(names) = family.desktop(true) else {
                continue;
            };
            // They reach a command line as they are.
            assert!(names.iter().all(|name| crate::linux::valid_name(name)));
            assert_eq!(family.desktop(false).unwrap().len(), names.len() - 1);
        }
    }

    #[test]
    fn sites_are_the_makers_own_and_safe() {
        for family in Family::ALL {
            assert!(family.site().starts_with("https://"));
        }
    }
}
