//! Every section of the app.

use afla_core::settings::{Language, UiMode};
use gpui_kit::assets::IconName;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Monitor,
    Processes,
    Optimize,
    Power,
    Personalize,
    Services,
    Tasks,
    Programs,
    /// Windows Subsystem for Linux.
    Linux,
    Downloads,
    Cleaner,
    Storage,
    DiskTest,
    /// The monitors: their refresh rate and resolution.
    Hardware,
    Keyboard,
    Mouse,
    /// Keys and clicks that repeat by themselves.
    Macros,
    /// Which port each USB device is in.
    Usb,
    /// The mice and keyboards the app can set inside.
    Supported,
    Network,
    Drivers,
    Diagnostics,
    Repairs,
    Backup,
    Logs,
    /// What is still to come.
    Roadmap,
    Settings,
}

/// The groups of the menu, in its order (redone on 22/12/2026, when the
/// author asked for clearer ones). At most seven: more would cut the names in
/// the bar at the top.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Overview,
    Windows,
    Programs,
    Disk,
    Devices,
    Problems,
    App,
}

pub struct PageInfo {
    pub title: &'static str,
    /// One line for tiles and the dashboard.
    pub short: &'static str,
}

impl Page {
    /// In the order of the menu.
    pub const ALL: [Page; 28] = [
        Page::Dashboard,
        Page::Monitor,
        Page::Processes,
        Page::Optimize,
        Page::Power,
        Page::Personalize,
        Page::Services,
        Page::Tasks,
        Page::Programs,
        Page::Linux,
        Page::Downloads,
        Page::Cleaner,
        Page::Storage,
        Page::DiskTest,
        Page::Hardware,
        Page::Keyboard,
        Page::Mouse,
        Page::Macros,
        Page::Usb,
        Page::Supported,
        Page::Network,
        Page::Drivers,
        Page::Diagnostics,
        Page::Repairs,
        Page::Backup,
        Page::Logs,
        Page::Roadmap,
        Page::Settings,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Page::Dashboard => "dashboard",
            Page::Monitor => "monitor",
            Page::Processes => "processes",
            Page::Services => "services",
            Page::Tasks => "tasks",
            Page::Cleaner => "cleaner",
            Page::Storage => "storage",
            Page::DiskTest => "disk-test",
            Page::Optimize => "optimize",
            Page::Power => "power",
            Page::Personalize => "personalize",
            Page::Network => "network",
            Page::Programs => "programs",
            Page::Linux => "linux",
            Page::Downloads => "downloads",
            Page::Diagnostics => "diagnostics",
            Page::Repairs => "repairs",
            Page::Hardware => "hardware",
            Page::Drivers => "drivers",
            Page::Keyboard => "keyboard",
            Page::Mouse => "mouse",
            Page::Macros => "macros",
            Page::Usb => "usb",
            Page::Supported => "supported",
            Page::Backup => "backup",
            Page::Logs => "logs",
            Page::Roadmap => "roadmap",
            Page::Settings => "settings",
        }
    }

    pub fn section(self) -> Section {
        match self {
            Page::Dashboard | Page::Monitor | Page::Processes => Section::Overview,
            Page::Optimize | Page::Power | Page::Personalize | Page::Services | Page::Tasks => {
                Section::Windows
            }
            Page::Programs | Page::Linux | Page::Downloads => Section::Programs,
            Page::Cleaner | Page::Storage | Page::DiskTest => Section::Disk,
            Page::Hardware
            | Page::Keyboard
            | Page::Mouse
            | Page::Macros
            | Page::Usb
            | Page::Supported
            | Page::Network
            | Page::Drivers => Section::Devices,
            Page::Diagnostics | Page::Repairs => Section::Problems,
            Page::Backup | Page::Logs | Page::Roadmap | Page::Settings => Section::App,
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Page::Dashboard => IconName::House,
            Page::Monitor => IconName::Activity,
            Page::Processes => IconName::AppWindow,
            Page::Services => IconName::Cog,
            Page::Tasks => IconName::CalendarClock,
            Page::Cleaner => IconName::BrushCleaning,
            Page::Storage => IconName::HardDrive,
            Page::DiskTest => IconName::Timer,
            Page::Optimize => IconName::Zap,
            Page::Power => IconName::BatteryCharging,
            Page::Personalize => IconName::Palette,
            Page::Network => IconName::Wifi,
            Page::Programs => IconName::Package,
            Page::Linux => IconName::SquareTerminal,
            Page::Downloads => IconName::Download,
            Page::Diagnostics => IconName::Stethoscope,
            Page::Repairs => IconName::Wrench,
            Page::Hardware => IconName::Monitor,
            Page::Drivers => IconName::Microchip,
            Page::Keyboard => IconName::Keyboard,
            Page::Mouse => IconName::Mouse,
            Page::Macros => IconName::Repeat,
            Page::Usb => IconName::Usb,
            Page::Supported => IconName::BadgeCheck,
            Page::Backup => IconName::DatabaseBackup,
            Page::Logs => IconName::Terminal,
            Page::Roadmap => IconName::Map,
            Page::Settings => IconName::Settings,
        }
    }

    /// Shown only in Pro: what changes the system with the administrator, the
    /// macros and the technical log.
    pub fn pro_only(self) -> bool {
        matches!(
            self,
            Page::Services | Page::Tasks | Page::Linux | Page::Macros | Page::Logs
        )
    }

    /// The pages of the keyboard, the mouse, the macros, the USB ports and the
    /// supported devices, which share what is read of the devices.
    pub fn is_input(self) -> bool {
        matches!(
            self,
            Page::Keyboard | Page::Mouse | Page::Macros | Page::Usb | Page::Supported
        )
    }

    pub fn visible_in(self, mode: UiMode) -> bool {
        mode == UiMode::Pro || !self.pro_only()
    }

    /// Settings and Downloads open from the title bar (Settings' button, the
    /// profile's menu), not from the menu.
    pub fn in_sidebar(self) -> bool {
        !matches!(self, Page::Settings | Page::Downloads)
    }

    pub fn info(self, language: Language, mode: UiMode) -> PageInfo {
        let pro = mode == UiMode::Pro;
        let (it, en) = match self {
            Page::Dashboard => (
                ("Home", "Il tuo PC a colpo d'occhio, a modo tuo"),
                ("Home", "Your PC at a glance, your way"),
            ),
            Page::Monitor => (
                ("Monitor live", "Uso, frequenze e temperature adesso"),
                ("Live monitor", "Usage, clocks and temperatures now"),
            ),
            Page::Processes if pro => (
                ("Processi", "Cosa sta usando il PC adesso"),
                ("Processes", "What's using your PC right now"),
            ),
            Page::Processes => (
                ("App in esecuzione", "Cosa sta usando il PC adesso"),
                ("Running apps", "What's using your PC right now"),
            ),
            Page::Optimize => (
                ("Tweak", "Ritocchi sicuri e reversibili"),
                ("Tweaks", "Safe, reversible tweaks"),
            ),
            Page::Power => (
                ("Energia", "Piani energetici, processore e sospensione"),
                ("Power", "Power plans, processor and sleep"),
            ),
            Page::Personalize => (
                ("Personalizzazione", "Sfondo, selezione, file ed effetti"),
                ("Personalization", "Wallpaper, selection, files and effects"),
            ),
            Page::Services => (
                ("Servizi", "Servizi di Windows"),
                ("Services", "Windows services"),
            ),
            Page::Tasks => (
                ("Attività pianificate", "Cosa parte da solo in background"),
                ("Scheduled tasks", "What runs by itself in the background"),
            ),
            Page::Programs => (
                ("Programmi", "Cerca, installa, aggiorna e togli programmi"),
                ("Programs", "Find, install, update and remove programs"),
            ),
            Page::Linux => (
                ("Linux", "Linux dentro Windows, con i comandi di Microsoft"),
                ("Linux", "Linux inside Windows, with Microsoft's commands"),
            ),
            Page::Downloads => (
                ("Download", "Coda, ordine e velocità"),
                ("Downloads", "Queue, order and speed"),
            ),
            Page::Cleaner => (
                ("Pulizia", "Libera spazio in sicurezza"),
                ("Cleanup", "Free up space safely"),
            ),
            Page::Storage => (
                ("Spazio su disco", "Cosa occupa spazio, e i tuoi file"),
                ("Disk space", "See what takes up space"),
            ),
            Page::DiskTest => (
                ("Test dei dischi", "Velocità di lettura e scrittura"),
                ("Disk test", "How fast a drive reads and writes"),
            ),
            Page::Hardware => (
                ("Schermo", "Risoluzione, orientamento e colori"),
                ("Display", "Resolution, orientation and colors"),
            ),
            Page::Drivers => (
                ("Driver", "Versioni, aggiornamenti e installazione"),
                ("Drivers", "Versions, updates and installation"),
            ),
            Page::Keyboard => (
                ("Tastiera", "Cosa fa ogni tasto, luci e prova"),
                ("Keyboard", "What each key does, lights and test"),
            ),
            Page::Mouse => (
                ("Mouse", "DPI, pulsanti, profili e prova"),
                ("Mouse", "DPI, buttons, profiles and test"),
            ),
            Page::Macros => (
                ("Macro", "Tasti e clic che si ripetono da soli"),
                ("Macros", "Keys and clicks that repeat by themselves"),
            ),
            Page::Usb => (
                ("USB", "Dove sono collegati i dispositivi"),
                ("USB", "Where your devices are plugged in"),
            ),
            Page::Supported => (
                (
                    "Dispositivi supportati",
                    "Mouse e tastiere verificati e in teoria",
                ),
                (
                    "Supported devices",
                    "Mice and keyboards, verified and in theory",
                ),
            ),
            Page::Network => (
                ("Rete", "Test di velocità, stabilità e DNS"),
                ("Network", "Speed, steadiness and DNS test"),
            ),
            Page::Diagnostics => (
                ("Diagnostica", "Affidabilità ed eventi di Windows"),
                ("Diagnostics", "Windows' reliability and events"),
            ),
            Page::Repairs => (
                (
                    "Riparazioni",
                    "Rimette a posto Windows, la rete e i dispositivi",
                ),
                ("Repairs", "Puts Windows, the network and devices right"),
            ),
            Page::Backup => (
                ("Backup", "Salva e ripristina impostazioni e preset"),
                ("Backup", "Save and restore settings and presets"),
            ),
            Page::Logs => (
                ("Log", "Tutto quello che l'app ha fatto, con l'ora"),
                ("Logs", "Everything the app did, with the time"),
            ),
            Page::Roadmap => (
                ("In arrivo", "Cosa deve ancora arrivare nell'app"),
                ("Coming next", "What is still to come to the app"),
            ),
            Page::Settings => (
                ("Impostazioni", "Tema, lingua, modalità e animazioni"),
                ("Settings", "Theme, language, mode and animations"),
            ),
        };
        let (title, short) = match language {
            Language::It => it,
            Language::En => en,
        };
        PageInfo { title, short }
    }
}

impl Section {
    pub const ALL: [Section; 7] = [
        Section::Overview,
        Section::Windows,
        Section::Programs,
        Section::Disk,
        Section::Devices,
        Section::Problems,
        Section::App,
    ];

    pub fn label(self, tr: &crate::i18n::Tr) -> &'static str {
        tr.sections[self as usize]
    }

    pub fn id(self) -> &'static str {
        match self {
            Section::Overview => "overview",
            Section::Windows => "windows",
            Section::Programs => "programs",
            Section::Disk => "disk",
            Section::Devices => "devices",
            Section::Problems => "problems",
            Section::App => "app",
        }
    }

    /// Shown on the section tabs of the top menu.
    pub fn icon(self) -> IconName {
        match self {
            Section::Overview => IconName::Gauge,
            Section::Windows => IconName::Zap,
            Section::Programs => IconName::Package,
            Section::Disk => IconName::HardDrive,
            Section::Devices => IconName::Cpu,
            Section::Problems => IconName::Stethoscope,
            Section::App => IconName::Layers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_lists_every_page_once_section_by_section() {
        let mut order: Vec<Section> = Page::ALL.map(Page::section).to_vec();
        order.dedup();
        assert_eq!(order, Section::ALL);
        for page in Page::ALL {
            let same = Page::ALL.iter().filter(|other| other.id() == page.id());
            assert_eq!(same.count(), 1, "{page:?}");
        }
        // No section is empty in Base.
        for section in Section::ALL {
            assert!(Page::ALL.iter().any(|page| {
                page.section() == section && page.visible_in(UiMode::Base) && page.in_sidebar()
            }));
        }
    }
}
