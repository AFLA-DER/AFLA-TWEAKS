//! Every section of the app, including the ones still to be built.

use afla_core::settings::{Language, UiMode};
use gpui_kit::assets::IconName;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Dashboard,
    Monitor,
    Processes,
    Startup,
    Services,
    Tasks,
    Cleaner,
    Storage,
    Optimize,
    Power,
    Personalize,
    Debloat,
    Network,
    Programs,
    Diagnostics,
    Hardware,
    Backup,
    Logs,
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Overview,
    System,
    Cleanup,
    Optimize,
    Connect,
    Diagnostics,
    App,
    /// Base mode only: the pages still to come (see `Page::menu_section`).
    Upcoming,
}

pub struct PageInfo {
    pub title: &'static str,
    /// One line for tiles and the dashboard.
    pub short: &'static str,
    pub description: &'static str,
    pub features: [&'static str; 4],
}

impl Page {
    pub const ALL: [Page; 19] = [
        Page::Dashboard,
        Page::Monitor,
        Page::Processes,
        Page::Startup,
        Page::Services,
        Page::Tasks,
        Page::Cleaner,
        Page::Storage,
        Page::Optimize,
        Page::Power,
        Page::Personalize,
        Page::Debloat,
        Page::Network,
        Page::Programs,
        Page::Diagnostics,
        Page::Hardware,
        Page::Backup,
        Page::Logs,
        Page::Settings,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Page::Dashboard => "dashboard",
            Page::Monitor => "monitor",
            Page::Processes => "processes",
            Page::Startup => "startup",
            Page::Services => "services",
            Page::Tasks => "tasks",
            Page::Cleaner => "cleaner",
            Page::Storage => "storage",
            Page::Optimize => "optimize",
            Page::Power => "power",
            Page::Personalize => "personalize",
            Page::Debloat => "debloat",
            Page::Network => "network",
            Page::Programs => "programs",
            Page::Diagnostics => "diagnostics",
            Page::Hardware => "hardware",
            Page::Backup => "backup",
            Page::Logs => "logs",
            Page::Settings => "settings",
        }
    }

    pub fn section(self) -> Section {
        match self {
            Page::Dashboard | Page::Monitor | Page::Hardware => Section::Overview,
            Page::Processes | Page::Startup | Page::Services | Page::Tasks => Section::System,
            Page::Cleaner | Page::Storage | Page::Debloat => Section::Cleanup,
            Page::Optimize | Page::Power | Page::Personalize => Section::Optimize,
            Page::Network | Page::Programs => Section::Connect,
            Page::Diagnostics => Section::Diagnostics,
            Page::Backup | Page::Logs | Page::Settings => Section::App,
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Page::Dashboard => IconName::House,
            Page::Monitor => IconName::Activity,
            Page::Processes => IconName::AppWindow,
            Page::Startup => IconName::Rocket,
            Page::Services => IconName::Cog,
            Page::Tasks => IconName::CalendarClock,
            Page::Cleaner => IconName::BrushCleaning,
            Page::Storage => IconName::HardDrive,
            Page::Optimize => IconName::Zap,
            Page::Power => IconName::BatteryCharging,
            Page::Personalize => IconName::Palette,
            Page::Debloat => IconName::PackageX,
            Page::Network => IconName::Wifi,
            Page::Programs => IconName::Package,
            Page::Diagnostics => IconName::Stethoscope,
            Page::Hardware => IconName::Microchip,
            Page::Backup => IconName::DatabaseBackup,
            Page::Logs => IconName::Terminal,
            Page::Settings => IconName::Settings,
        }
    }

    /// Technical sections shown only in Pro mode.
    pub fn pro_only(self) -> bool {
        matches!(
            self,
            Page::Monitor
                | Page::Services
                | Page::Tasks
                | Page::Debloat
                | Page::Diagnostics
                | Page::Logs
        )
    }

    pub fn visible_in(self, mode: UiMode) -> bool {
        mode == UiMode::Pro || !self.pro_only()
    }

    /// Settings opens from the gear button in the title bar, not from the menu.
    pub fn in_sidebar(self) -> bool {
        self != Page::Settings
    }

    /// The menu section that lists it. In Base mode the pages still to come
    /// are gathered under "Coming soon", at the end (the user's choice,
    /// 28/11/2026); in Pro each stays in its own section.
    pub fn menu_section(self, mode: UiMode) -> Section {
        if mode == UiMode::Base && !self.ready() {
            Section::Upcoming
        } else {
            self.section()
        }
    }

    /// Pages that already work in this version.
    pub fn ready(self) -> bool {
        matches!(
            self,
            Page::Dashboard
                | Page::Hardware
                | Page::Cleaner
                | Page::Processes
                | Page::Optimize
                | Page::Programs
                | Page::Backup
                | Page::Logs
                | Page::Settings
        )
    }

    pub fn planned_version(self) -> &'static str {
        match self {
            Page::Startup => "0.2",
            Page::Monitor | Page::Storage | Page::Hardware => "0.3",
            Page::Services | Page::Tasks => "0.4",
            Page::Power => "0.5",
            Page::Personalize | Page::Debloat => "0.6",
            Page::Network | Page::Diagnostics => "0.8",
            Page::Dashboard
            | Page::Processes
            | Page::Optimize
            | Page::Programs
            | Page::Backup
            | Page::Logs
            | Page::Cleaner
            | Page::Settings => "0.0.1",
        }
    }

    pub fn info(self, language: Language, mode: UiMode) -> PageInfo {
        match language {
            Language::It => self.info_it(mode),
            Language::En => self.info_en(mode),
        }
    }

    fn info_it(self, mode: UiMode) -> PageInfo {
        let p = |title, short, description, features| PageInfo {
            title,
            short,
            description,
            features,
        };
        match self {
            Page::Dashboard => p(
                "Home",
                "Il tuo PC a colpo d'occhio, a modo tuo",
                "",
                [""; 4],
            ),
            Page::Processes => p(
                if mode == UiMode::Pro {
                    "Processi"
                } else {
                    "App in esecuzione"
                },
                "Cosa sta usando il PC adesso",
                "",
                [""; 4],
            ),
            Page::Settings => p(
                "Impostazioni",
                "Tema, lingua, modalità e animazioni",
                "",
                [""; 4],
            ),
            Page::Backup => p(
                "Backup",
                "Salva e ripristina impostazioni e preset",
                "",
                [""; 4],
            ),
            Page::Logs => p(
                "Logs",
                "Tutto quello che l'app ha fatto, con l'ora",
                "",
                [""; 4],
            ),
            Page::Monitor => p(
                "Monitor live",
                "Grafici dettagliati in tempo reale",
                "Tutti i sensori del PC su grafici in tempo reale, per capire cosa succede mentre giochi o lavori.",
                [
                    "Grafici per ogni core del processore",
                    "Temperature di CPU, GPU e SSD (con driver opzionale)",
                    "Attività dei dischi e velocità di rete",
                    "Storico delle sessioni esportabile",
                ],
            ),
            Page::Startup => p(
                "App all'avvio",
                "Avvio di Windows più veloce",
                "Scopri cosa parte insieme a Windows e disattiva quello che non ti serve, con un clic e sempre reversibile.",
                [
                    "Programmi dal Registro e dalla cartella Esecuzione automatica",
                    "Impatto stimato sui tempi di avvio",
                    "Disattivazione reversibile con un clic",
                    "Spiegazione chiara di ogni voce",
                ],
            ),
            Page::Services => p(
                "Servizi",
                "Servizi di Windows",
                "Tutti i servizi di Windows con stato, tipo di avvio e descrizione. Ogni modifica chiede conferma e si può annullare.",
                [
                    "Stato, tipo di avvio e account di ogni servizio",
                    "Avvio, arresto e cambio del tipo di avvio",
                    "Servizi sconosciuti messi in evidenza",
                    "Ripristino dei valori originali",
                ],
            ),
            Page::Tasks => p(
                "Attività pianificate",
                "Cosa parte da solo in background",
                "Le attività che Windows e i programmi eseguono automaticamente, con orari, condizioni e programma eseguito.",
                [
                    "Elenco completo con prossima esecuzione",
                    "Percorso e firma del programma eseguito",
                    "Attivazione e disattivazione reversibili",
                    "Filtro per attività di terze parti",
                ],
            ),
            Page::Cleaner => p(
                "Pulizia",
                "Libera spazio in sicurezza",
                "Trova file temporanei e cache. Prima vedi quanto spazio liberi, poi decidi: i tuoi file personali non vengono mai toccati.",
                [
                    "Tutti i file temporanei del tuo account",
                    "Cache delle miniature di Esplora file",
                    "Spazio da liberare mostrato prima di eliminare",
                    "I file rimasti, con la ragione",
                ],
            ),
            Page::Storage => p(
                "Spazio disco",
                "Scopri cosa occupa spazio",
                "Analizza le unità e mostra le cartelle e i file più pesanti, con ricerca dei duplicati.",
                [
                    "Mappa delle cartelle per dimensione",
                    "File più grandi e duplicati",
                    "Apri la posizione o sposta nel Cestino",
                    "Esportazione di un report",
                ],
            ),
            Page::Optimize => p(
                "Ottimizzazione",
                "Ritocchi sicuri e reversibili",
                "Ritocchi sicuri a Windows per giochi e uso quotidiano. Ognuno salva il valore originale e si annulla con un clic.",
                [
                    "Profili Gaming, Lavoro e Generale",
                    "Benefici e rischi spiegati per ogni modifica",
                    "Misura delle prestazioni prima e dopo",
                    "Ripristino completo in qualsiasi momento",
                ],
            ),
            Page::Power => p(
                "Energia",
                "Profili energetici su misura",
                "Gestisci i piani energetici di Windows e passa al volo tra prestazioni massime e risparmio.",
                [
                    "Profili Gaming, Lavoro e Risparmio",
                    "Parametri del processore modificabili",
                    "Passaggio rapido tra profili",
                    "Backup e ripristino dei piani",
                ],
            ),
            Page::Personalize => p(
                "Personalizzazione",
                "Windows come piace a te",
                "Barra delle applicazioni, menu Start, Esplora file, menu contestuale, effetti visivi e privacy, in un unico posto.",
                [
                    "Barra delle applicazioni e menu Start",
                    "Esplora file e menu contestuale",
                    "Animazioni ed effetti visivi",
                    "Notifiche e impostazioni privacy",
                ],
            ),
            Page::Debloat => p(
                "Debloat",
                "Rimuovi le app preinstallate",
                "Rimuovi le app preinstallate che non usi e le funzionalità superflue di Windows, con profili pronti.",
                [
                    "App preinstallate e funzionalità opzionali",
                    "Profili di debloat pronti all'uso",
                    "Rimozione dei residui",
                    "Reinstallazione quando possibile",
                ],
            ),
            Page::Network => p(
                "Rete",
                "Velocità e diagnostica della rete",
                "Misura la tua connessione e trova i problemi: speed test, ping, jitter, perdita di pacchetti, DNS e gateway.",
                [
                    "Speed test, ping, jitter e perdita di pacchetti",
                    "Test di DNS e gateway",
                    "Gestione dei server DNS",
                    "Traffico in tempo reale per app",
                ],
            ),
            Page::Programs => p(
                "Programmi",
                "Cerca, installa e aggiorna programmi con WinGet",
                "Cerca nel catalogo di WinGet, il gestore di pacchetti ufficiale di Windows, poi installa e aggiorna i programmi che scegli. La disinstallazione arriva in un prossimo aggiornamento.",
                [
                    "Ricerca nel catalogo WinGet",
                    "Aggiornamento di tutte le app in un clic",
                    "Disinstallazione completa",
                    "Storico delle operazioni",
                ],
            ),
            Page::Diagnostics => p(
                "Diagnostica",
                "Errori, crash e riparazioni",
                "Eventi di sistema, crash e schermate blu, errori dei driver e riparazioni guidate di Windows.",
                [
                    "Visualizzatore eventi semplificato",
                    "Analisi di crash e schermate blu",
                    "Riparazioni guidate con SFC, DISM e CHKDSK",
                    "Storico degli errori risolti",
                ],
            ),
            Page::Hardware => p(
                "Hardware",
                "Componenti e driver",
                "La scheda completa del tuo PC: processore, scheda video, memoria, scheda madre, BIOS, dischi e periferiche.",
                [
                    "Dettagli di CPU, GPU, RAM e scheda madre",
                    "Salute e temperature dei dischi",
                    "Elenco dei driver con versione e data",
                    "Benchmark e storico dei risultati",
                ],
            ),
        }
    }

    fn info_en(self, mode: UiMode) -> PageInfo {
        let p = |title, short, description, features| PageInfo {
            title,
            short,
            description,
            features,
        };
        match self {
            Page::Dashboard => p("Home", "Your PC at a glance, your way", "", [""; 4]),
            Page::Processes => p(
                if mode == UiMode::Pro {
                    "Processes"
                } else {
                    "Running apps"
                },
                "What's using your PC right now",
                "",
                [""; 4],
            ),
            Page::Settings => p(
                "Settings",
                "Theme, language, mode and animations",
                "",
                [""; 4],
            ),
            Page::Backup => p(
                "Backup",
                "Save and restore settings and presets",
                "",
                [""; 4],
            ),
            Page::Logs => p("Logs", "Everything the app did, with the time", "", [""; 4]),
            Page::Monitor => p(
                "Live monitor",
                "Detailed real-time charts",
                "Every sensor of your PC on real-time charts, to see what happens while you play or work.",
                [
                    "A chart for every processor core",
                    "CPU, GPU and SSD temperatures (optional driver)",
                    "Disk activity and network speed",
                    "Exportable session history",
                ],
            ),
            Page::Startup => p(
                "Startup apps",
                "Faster Windows startup",
                "See what starts with Windows and turn off what you don't need, in one click and always reversible.",
                [
                    "Programs from the Registry and the Startup folder",
                    "Estimated impact on boot time",
                    "One-click, reversible disabling",
                    "A clear explanation of every entry",
                ],
            ),
            Page::Services => p(
                "Services",
                "Windows services",
                "Every Windows service with status, startup type and description. Every change asks for confirmation and can be undone.",
                [
                    "Status, startup type and account of each service",
                    "Start, stop and change the startup type",
                    "Unknown services highlighted",
                    "Restore original values",
                ],
            ),
            Page::Tasks => p(
                "Scheduled tasks",
                "What runs by itself in the background",
                "The tasks Windows and your programs run automatically, with schedules, conditions and the program they launch.",
                [
                    "Full list with next run time",
                    "Path and signature of the launched program",
                    "Reversible enabling and disabling",
                    "Filter for third-party tasks",
                ],
            ),
            Page::Cleaner => p(
                "Cleanup",
                "Free up space safely",
                "Find temporary files and caches. First see how much space you free, then decide: your personal files are never touched.",
                [
                    "All your account's temporary files",
                    "File Explorer's thumbnail cache",
                    "Space to free shown before deleting",
                    "The files left, with the reason",
                ],
            ),
            Page::Storage => p(
                "Storage",
                "See what takes up space",
                "Scans your drives and shows the biggest folders and files, with duplicate search.",
                [
                    "Folder map by size",
                    "Largest files and duplicates",
                    "Open location or move to Recycle Bin",
                    "Export a report",
                ],
            ),
            Page::Optimize => p(
                "Optimization",
                "Safe, reversible tweaks",
                "Safe Windows tweaks for games and everyday use. Each one saves the original value and undoes in one click.",
                [
                    "Gaming, Work and General profiles",
                    "Benefits and risks explained for every change",
                    "Performance measured before and after",
                    "Full restore at any time",
                ],
            ),
            Page::Power => p(
                "Power",
                "Tailored power profiles",
                "Manage Windows power plans and switch instantly between maximum performance and saving battery.",
                [
                    "Gaming, Work and Power saver profiles",
                    "Editable processor settings",
                    "Quick profile switching",
                    "Back up and restore plans",
                ],
            ),
            Page::Personalize => p(
                "Personalization",
                "Windows the way you like it",
                "Taskbar, Start menu, File Explorer, context menu, visual effects and privacy, all in one place.",
                [
                    "Taskbar and Start menu",
                    "File Explorer and context menu",
                    "Animations and visual effects",
                    "Notifications and privacy settings",
                ],
            ),
            Page::Debloat => p(
                "Debloat",
                "Remove preinstalled apps",
                "Remove preinstalled apps you don't use and unneeded Windows features, with ready-made profiles.",
                [
                    "Preinstalled apps and optional features",
                    "Ready-to-use debloat profiles",
                    "Leftover cleanup",
                    "Reinstall when supported",
                ],
            ),
            Page::Network => p(
                "Network",
                "Network speed and diagnostics",
                "Measure your connection and find problems: speed test, ping, jitter, packet loss, DNS and gateway.",
                [
                    "Speed test, ping, jitter and packet loss",
                    "DNS and gateway tests",
                    "DNS server management",
                    "Live traffic per app",
                ],
            ),
            Page::Programs => p(
                "Programs",
                "Search, install and update programs with WinGet",
                "Search the catalog of WinGet, the official Windows package manager, then install and update the programs you pick. Uninstalling comes in a next update.",
                [
                    "Search the WinGet catalog",
                    "Update every app in one click",
                    "Complete uninstall",
                    "Operation history",
                ],
            ),
            Page::Diagnostics => p(
                "Diagnostics",
                "Errors, crashes and repairs",
                "System events, crashes and blue screens, driver errors and guided Windows repairs.",
                [
                    "Simplified Event Viewer",
                    "Crash and blue screen analysis",
                    "Guided repairs with SFC, DISM and CHKDSK",
                    "History of fixed errors",
                ],
            ),
            Page::Hardware => p(
                "Hardware",
                "Components and drivers",
                "The full spec sheet of your PC: processor, graphics card, memory, motherboard, BIOS, drives and devices.",
                [
                    "CPU, GPU, RAM and motherboard details",
                    "Drive health and temperatures",
                    "Driver list with version and date",
                    "Benchmarks and result history",
                ],
            ),
        }
    }
}

impl Section {
    pub const ALL: [Section; 8] = [
        Section::Overview,
        Section::System,
        Section::Cleanup,
        Section::Optimize,
        Section::Connect,
        Section::Diagnostics,
        Section::App,
        Section::Upcoming,
    ];

    pub fn label(self, tr: &crate::i18n::Tr) -> &'static str {
        match self {
            Section::Overview => tr.sec_overview,
            Section::System => tr.sec_system,
            Section::Cleanup => tr.sec_cleanup,
            Section::Optimize => tr.sec_optimize,
            Section::Connect => tr.sec_connect,
            Section::Diagnostics => tr.sec_diagnostics,
            Section::App => tr.sec_app,
            Section::Upcoming => tr.sec_upcoming,
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Section::Overview => "overview",
            Section::System => "system",
            Section::Cleanup => "cleanup",
            Section::Optimize => "optimize",
            Section::Connect => "connect",
            Section::Diagnostics => "diagnostics",
            Section::App => "app",
            Section::Upcoming => "upcoming",
        }
    }

    /// Shown on the section tabs of the top menu.
    pub fn icon(self) -> IconName {
        match self {
            Section::Overview => IconName::Gauge,
            Section::System => IconName::Cpu,
            Section::Cleanup => IconName::BrushCleaning,
            Section::Optimize => IconName::Zap,
            Section::Connect => IconName::Globe,
            Section::Diagnostics => IconName::Stethoscope,
            Section::App => IconName::Layers,
            Section::Upcoming => IconName::Clock,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_mode_gathers_the_pages_to_come() {
        for page in Page::ALL {
            let base = page.menu_section(UiMode::Base);
            assert_eq!(base == Section::Upcoming, !page.ready(), "{page:?}");
            // Pro keeps every page in its own section.
            assert_eq!(page.menu_section(UiMode::Pro), page.section(), "{page:?}");
        }
        assert!(Page::ALL.iter().any(|page| !page.ready()));
    }
}
