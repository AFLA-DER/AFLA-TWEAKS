//! The in-app search: every page, setting and optimization, with the words
//! (Italian and English) that find them.

use afla_core::settings::{Settings, UiMode};
use afla_core::tweaks::TweakId;
use gpui_kit::assets::IconName;

use crate::i18n::{Tr, for_level, settings as text, transfer};
use crate::optimize_page::{tweak_icon, tweak_text};
use crate::page_options::PageOptions;
use crate::pages::Page;
use crate::settings_page::SettingsTab;

/// A setting the search can bring into view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingAnchor {
    Theme,
    Font,
    Glow,
    TitleLine,
    Mode,
    MenuPosition,
    Sidebar,
    Shortcut,
    TitleBar,
    SearchBar,
    Profile,
    Home,
    Downloads,
    Language,
    Explain,
    TextSize,
    Animations,
    Speed,
    SmoothScroll,
    Refresh,
    Permissions,
    About,
    Startup,
    Updates,
    News,
    Reset,
    Accent,
    Compact,
    Notifications,
    Export,
    Import,
    Backups,
    DeleteData,
    CleanupAuto,
    CleanupKeep,
    DesktopLink,
}

/// Where a setting is: a part of Settings, or the options of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Settings(SettingsTab),
    Options(PageOptions),
}

impl SettingAnchor {
    pub const ALL: [SettingAnchor; 36] = [
        SettingAnchor::Theme,
        SettingAnchor::Font,
        SettingAnchor::Glow,
        SettingAnchor::TitleLine,
        SettingAnchor::Mode,
        SettingAnchor::MenuPosition,
        SettingAnchor::Sidebar,
        SettingAnchor::Shortcut,
        SettingAnchor::TitleBar,
        SettingAnchor::SearchBar,
        SettingAnchor::Profile,
        SettingAnchor::Home,
        SettingAnchor::Downloads,
        SettingAnchor::Language,
        SettingAnchor::Explain,
        SettingAnchor::News,
        SettingAnchor::TextSize,
        SettingAnchor::Animations,
        SettingAnchor::Speed,
        SettingAnchor::SmoothScroll,
        SettingAnchor::Refresh,
        SettingAnchor::Permissions,
        SettingAnchor::About,
        SettingAnchor::Startup,
        SettingAnchor::Updates,
        SettingAnchor::Reset,
        SettingAnchor::Accent,
        SettingAnchor::Compact,
        SettingAnchor::Notifications,
        SettingAnchor::Export,
        SettingAnchor::Import,
        SettingAnchor::Backups,
        SettingAnchor::DeleteData,
        SettingAnchor::CleanupAuto,
        SettingAnchor::CleanupKeep,
        SettingAnchor::DesktopLink,
    ];

    /// Where it is, and the panel that holds it, as an index of the blocks
    /// there (0 is the title).
    pub fn place(self) -> (Place, usize) {
        let tab = Place::Settings;
        match self {
            Self::Theme | Self::Accent => (tab(SettingsTab::Appearance), 1),
            Self::Mode => (tab(SettingsTab::Appearance), 2),
            Self::Font | Self::Glow | Self::TitleLine | Self::Compact | Self::TextSize => {
                (tab(SettingsTab::Appearance), 3)
            }
            Self::MenuPosition | Self::Sidebar | Self::Shortcut => {
                (tab(SettingsTab::Appearance), 4)
            }
            Self::TitleBar | Self::SearchBar => (tab(SettingsTab::Appearance), 5),
            Self::Animations | Self::Speed | Self::SmoothScroll => {
                (tab(SettingsTab::Appearance), 6)
            }
            Self::Language | Self::Explain => (tab(SettingsTab::General), 1),
            Self::Startup | Self::DesktopLink => (tab(SettingsTab::General), 2),
            Self::Profile => (tab(SettingsTab::Account), 1),
            Self::Notifications => (tab(SettingsTab::Notifications), 1),
            Self::Permissions => (tab(SettingsTab::Permissions), 1),
            Self::Export => (tab(SettingsTab::Data), 1),
            Self::Import => (tab(SettingsTab::Data), 2),
            Self::Reset | Self::DeleteData => (tab(SettingsTab::Data), 3),
            Self::News => (tab(SettingsTab::News), 1),
            Self::About => (tab(SettingsTab::About), 1),
            Self::Updates => (tab(SettingsTab::About), 2),
            Self::Home => (Place::Options(PageOptions::Home), 0),
            Self::Refresh => (Place::Options(PageOptions::Monitor), 0),
            Self::Downloads => (Place::Options(PageOptions::Downloads), 0),
            Self::Backups => (Place::Options(PageOptions::Backup), 0),
            Self::CleanupAuto => (Place::Options(PageOptions::Cleanup), 0),
            Self::CleanupKeep => (Place::Options(PageOptions::Cleanup), 1),
        }
    }

    /// Key of the panel that glows after the search lands there.
    pub fn panel_key(self) -> &'static str {
        match self {
            Self::Theme | Self::Accent => "settings-theme",
            Self::Font | Self::Glow | Self::TitleLine | Self::Compact | Self::TextSize => {
                "settings-look"
            }
            Self::Mode => "settings-mode",
            Self::MenuPosition | Self::Sidebar | Self::Shortcut => "settings-menu",
            Self::TitleBar | Self::SearchBar => "settings-title-bar",
            Self::Profile => "settings-profile",
            Self::Home => "settings-home",
            Self::Downloads => "settings-downloads",
            Self::Language | Self::Explain => "settings-reading",
            Self::News => "settings-news",
            Self::Animations | Self::Speed | Self::SmoothScroll => "settings-animations",
            Self::Refresh => "settings-monitoring",
            Self::Notifications => "settings-notify",
            Self::Permissions => "settings-permissions",
            Self::About => "settings-about",
            Self::Startup | Self::DesktopLink => "settings-startup",
            Self::CleanupAuto => "settings-cleanup",
            Self::CleanupKeep => "settings-keep",
            Self::Updates => "settings-updates",
            Self::Export => "settings-export",
            Self::Import => "settings-import",
            Self::Backups => "settings-backup",
            Self::Reset | Self::DeleteData => "settings-data",
        }
    }

    fn title(self, tr: &'static Tr) -> &'static str {
        match self {
            Self::Theme => tr.theme,
            Self::Font => tr.font,
            Self::Glow => tr.glow_title,
            Self::TitleLine => tr.title_line,
            Self::Mode => tr.mode,
            Self::MenuPosition => tr.menu_position,
            Self::Sidebar => tr.sidebar,
            Self::Shortcut => tr.shortcut,
            Self::TitleBar => tr.title_bar_title,
            Self::SearchBar => tr.search_bar,
            Self::Profile => tr.profile_title,
            Self::Home => tr.tab_home,
            Self::Downloads => tr.tab_downloads,
            Self::Language => tr.language,
            Self::Explain => tr.explain_title,
            Self::News => tr.news_tab,
            Self::TextSize => tr.text_size,
            Self::Animations => tr.animations,
            Self::Speed => tr.anim_speed,
            Self::SmoothScroll => tr.smooth_scroll,
            Self::Refresh => tr.refresh,
            Self::Permissions => tr.tab_permissions,
            Self::About => tr.about,
            Self::Startup => tr.startup_title,
            Self::Updates => tr.update_mode,
            Self::Reset => tr.reset,
            Self::Accent => text::ACCENT[tr.at()],
            Self::Compact => text::DENSITY[tr.at()],
            Self::Notifications => text::TAB_NOTIFY[tr.at()],
            Self::Export => transfer::EXPORT[tr.at()],
            Self::Import => transfer::IMPORT[tr.at()],
            Self::Backups => tr.auto_backup_title,
            Self::DeleteData => text::DELETE[tr.at()],
            Self::CleanupAuto => text::CLEAN_AUTO[tr.at()],
            Self::CleanupKeep => text::KEEP[tr.at()],
            Self::DesktopLink => text::DESKTOP_LINK[tr.at()],
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Theme => IconName::Palette,
            Self::Font => IconName::Type,
            Self::Glow => IconName::Sun,
            Self::TitleLine => IconName::Minus,
            Self::Mode => IconName::SlidersHorizontal,
            Self::MenuPosition => IconName::PanelTop,
            Self::Sidebar => IconName::PanelLeft,
            Self::Shortcut => IconName::Keyboard,
            Self::TitleBar => IconName::AppWindow,
            Self::SearchBar => IconName::Search,
            Self::Profile => IconName::UserRound,
            Self::Home => IconName::House,
            Self::Downloads => IconName::Download,
            Self::Language => IconName::Languages,
            Self::Explain => IconName::GraduationCap,
            Self::News => IconName::ScrollText,
            Self::TextSize => IconName::ALargeSmall,
            Self::Animations | Self::Speed => IconName::Sparkles,
            Self::SmoothScroll => IconName::MousePointer2,
            Self::Refresh => IconName::RefreshCw,
            Self::Permissions => IconName::ShieldCheck,
            Self::About => IconName::Info,
            Self::Startup => IconName::Power,
            Self::Updates => IconName::RefreshCw,
            Self::Reset => IconName::RotateCcw,
            Self::Accent => IconName::Palette,
            Self::Compact => IconName::List,
            Self::Notifications => IconName::Bell,
            Self::Export => IconName::Upload,
            Self::Import => IconName::Download,
            Self::Backups => IconName::DatabaseBackup,
            Self::DeleteData => IconName::Trash,
            Self::CleanupAuto => IconName::CalendarClock,
            Self::CleanupKeep => IconName::Folder,
            Self::DesktopLink => IconName::Monitor,
        }
    }

    /// Words in both languages that lead here.
    fn keywords(self) -> &'static str {
        match self {
            Self::Theme => {
                "capodanno new year fuochi artificio fireworks festa party countdown lampi flashes tema theme scuro dark chiaro light oled nero black colori colors aspetto appearance"
            }
            Self::Language => "lingua language italiano italian inglese english",
            Self::Explain => {
                "livello level spiegazione spiegazioni explanation explanations semplice simple normale normal tecnico technical dettagli details testi texts aiuto help"
            }
            Self::News => {
                "note notes versione version versioni versions novita news patch changelog cambiamenti changes cronologia history"
            }
            Self::Glow => {
                "bagliore glow luce light rosso red effetto effect brillare shine neon alone halo"
            }
            Self::TitleLine => {
                "linea line barra bar titolo title separatore separator bordo border grigia grey rossa red finestra window"
            }
            Self::Font => {
                "carattere font tipo typeface scrittura segoe archivo bahnschrift verdana mono opendyslexic dislessia dislessico dyslexia dyslexic accessibilita accessibility"
            }
            Self::TextSize => {
                "dimensione size testo text grande large piccolo small zoom leggibilita readability cursore slider percentuale percent scala scale accessibilita accessibility"
            }
            Self::MenuPosition => {
                "posizione position menu sinistra left destra right alto top barra bar"
            }
            Self::Sidebar => {
                "menu laterale sidebar icone icons fluttuante floating larghezza width nascondi hide maniglia handle"
            }
            Self::Shortcut => {
                "scorciatoia shortcut tasti keys tastiera keyboard menu fluttuante floating ctrl"
            }
            Self::TitleBar => {
                "barra titolo title bar pulsanti buttons personalizza customize ordine order nascondi hide notifiche notifications profilo profile"
            }
            Self::SearchBar => "ricerca search barra bar centro center alto top cerca find",
            Self::Mode => "modalita mode base pro esperto expert semplice simple",
            Self::Profile => {
                "profilo profile nome name immagine image picture avatar foto photo account utente user"
            }
            Self::Home => {
                "home pagina iniziale start page saluto greeting discord aiuto help notte night ricerca search nascondi hide supporta support stella star backup consigli advice suggerimenti tips"
            }
            Self::Downloads => {
                "download scaricamenti winget programmi programs installa install aggiorna update"
            }
            Self::Animations => {
                "animazioni animations effetti effects movimento motion windows automatiche automatic accessibilita accessibility"
            }
            Self::Speed => "velocita speed animazioni animations veloce fast lento slow",
            Self::SmoothScroll => {
                "scorrimento scroll scrolling fluido smooth morbido rotella wheel mouse pagine pages leggere read accessibilita accessibility"
            }
            Self::Refresh => {
                "aggiornamento refresh frequenza interval monitor monitoraggio monitoring dati data temperatura temperature gradi degrees celsius fahrenheit core sensori sensors pawnio"
            }
            Self::Permissions => {
                "permessi permissions amministratore administrator admin internet rete network privacy dati data cartella folder telemetria telemetry uac richiesta prompt conferma confirm copia protetta protected windows senza without modalita mode request pawnio driver temperature icone icons"
            }
            Self::About => {
                "informazioni about info versione version licenza license autore author community discord dona donate"
            }
            Self::Startup => {
                "avvio startup automatico automatic windows accesso sign in login pagina page iniziale start ultima last lavoro job conferma confirm background sottofondo ridotta minimized esecuzione automatica chiudi chiusura close x finestra window area di notifica notification tray icona icon esci exit clic doppio singolo click double single orologio clock miniatura del tutto completely"
            }
            Self::Updates => {
                "aggiornamenti updates automatici automatic manuali manual versione version github nuova new cerca controlla check search"
            }
            Self::Reset => "ripristina reset predefinite defaults azzera",
            Self::Accent => {
                "colore color accento accent rosso red verde green blu blue tinta hue contrasto contrast personalizza customize selettore picker"
            }
            Self::Compact => {
                "righe rows compatte compact densita density spazio space piccole small elenco list"
            }
            Self::Notifications => {
                "notifiche notifications avvisi notices campanella bell suono sound silenzioso silent windows"
            }
            Self::Export => {
                "esporta export file salva save trasferisci transfer impostazioni settings account tweak tweaks preset altro another pc"
            }
            Self::Import => {
                "importa import file apri open riprendi preset salvati saved copia copy trasferisci transfer impostazioni settings account tweak tweaks"
            }
            Self::Backups => {
                "backup automatico automatic copia copy quanti how many spazio space limite limit"
            }
            Self::DeleteData => {
                "cancella delete elimina remove dati data privacy azzera wipe profilo profile"
            }
            Self::CleanupAuto => {
                "pulizia cleanup programmata scheduled automatica automatic settimana week mese month orario time temporanei temporary cestino recycle bin"
            }
            Self::CleanupKeep => {
                "cartelle folders escludi exclude escluse excluded proteggi protect pulizia cleanup non toccare keep"
            }
            Self::DesktopLink => {
                "collegamento shortcut link desktop scrivania icona icon apri open"
            }
        }
    }
}

/// Where a result takes the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Page(Page),
    /// Programs › Startup, the programs that start with Windows.
    StartupList,
    /// Repairs, with "Restart into the BIOS" asking.
    Bios,
    Setting(SettingAnchor),
    Tweak(TweakId),
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub title: &'static str,
    /// Where it lives, e.g. "Impostazioni › Aspetto".
    pub path: String,
    pub icon: IconName,
    pub target: Target,
    keywords: String,
}

/// Extra words for pages, in both languages.
fn page_keywords(page: Page) -> &'static str {
    match page {
        Page::Dashboard => {
            "home dashboard panoramica overview inizio start benvenuto welcome ciao hi saluto greeting ottimizzazioni attive active backup"
        }
        Page::Monitor => {
            "monitor grafici charts tempo reale live temperature temperatura temperatures frequenza clock mhz ghz cpu gpu ram memoria memory disco disk rete network uso usage prestazioni performance minimo minimum medio average massimo maximum registra record ventola fan watt moduli modules slot xmp expo ddr4 ddr5 profilo misura misurare measure gioco game giochi games background sottofondo scorciatoia shortcut durata limite limiti limits benchmark usura dischi wear disk health salute smart ssd nvme ore hours scritti written"
        }
        Page::Processes => {
            "processi processes app task manager gestione attivita chiudi termina end task priorita priority gpu riavvia esplora risorse restart windows explorer percorso file location"
        }
        Page::Services => {
            "servizi su misura manuale tailored on manual services windows avvio automatico manuale disattivato ritardato startup automatic manual disabled delayed ferma avvia stop start spooler svchost"
        }
        Page::Tasks => {
            "attivita pianificate scheduled tasks utilita di pianificazione task scheduler automatico automatic avvio startup trigger esegui run disattiva disable"
        }
        Page::Cleaner => "pulizia cleanup cleaner file temporanei temp cache spazio",
        Page::Storage => {
            "spazio disco storage disk cartelle folders grandi large file files copia copy sposta move elimina delete rinomina rename esplora explorer unita drive percorso path scheda tab estensioni extensions nascosti hidden sistema system anteprima preview icone icons mappa map vista piena full view schermo intero full screen f11"
        }
        Page::Optimize => {
            "ottimizzazione optimization ottimizza tweak tweaks debloat bloatware prestazioni performance gaming gioco veloce fast"
        }
        Page::Power => {
            "energia power batteria battery piano piani plan plans combinazione risparmio saver bilanciato balanced prestazioni performance processore processor minimo minimum massimo maximum 99 temperatura temperature sospensione sleep schermo display coperchio lid pulsante button turbo boost"
        }
        Page::Personalize => {
            "personalizzazione personalization aspetto appearance windows barra delle applicazioni taskbar menu start ricerca search termina attività end task consigli recommendations sfondo wallpaper desktop rettangolo selezione selection rectangle colore color estensioni extensions nascosti hidden collegamento shortcut freccia arrow effetti visivi visual effects opzioni prestazioni performance options ombre shadows anteprime thumbnails"
        }
        Page::Downloads => {
            "download downloads scaricamenti coda queue ordine order velocita speed limite limit pausa pause winget installazioni installs"
        }
        Page::Roadmap => {
            "in arrivo coming next soon roadmap futuro future novita prossime versioni next versions idee ideas"
        }
        Page::Network => {
            "rete network internet wifi dns cambia change velocita speed test speedtest ping latenza latency jitter bufferbloat pacchetti persi packet loss download upload cavo cable lan router connessione connection chi usa internet who uses programma program scarica carica traffico traffic banda bandwidth consumo dati data usage"
        }
        Page::Programs => {
            "programmi programs installa install aggiorna update winget download scarica app consigliate recommended icone icons browser giochi games disinstalla debloat preinstallate preinstalled bloatware rimuovi remove uninstall peso size aggiornamenti automatici automatic updates pianifica schedule più tardi later limite velocita speed limit tracce traces residui leftovers registro registry microsoft store origine source sistema system avvio startup esecuzione automatica"
        }
        Page::DiskTest => {
            "test dischi disco disk drive benchmark velocita speed lettura read scrittura write sequenziale sequential casuale random ssd nvme hdd chiavetta usb stick lento slow"
        }
        Page::Keyboard => {
            "tastiera keyboard test prova tasti keys tasto rotto broken key ghosting rollover ripetizione repeat velocita speed riassegna rimappa remap reassign cambia tasto change key disattiva disable tasto windows win key blocco maiuscole caps lock multimediali media volume scorciatoia shortcut luci lights led rgb switch meccanici mechanical magnetici magnetic hall effect attivazione actuation rilascio rapido rapid trigger dks socd snap tap levetta stick gamepad controller fn keychron lemokey logitech razer corsair steelseries asus colore color layout qwerty lingua language dispositivi supportati supported devices compatibili compatible compatibilita compatibility verificati verified teorici in theory modelli models elenco lista list"
        }
        Page::Mouse => {
            "mouse puntatore pointer cursore cursor test prova doppio clic double click rotella wheel scroll righe lines frequenza polling rate hz dpi velocita speed accelerazione acceleration precisione precision pulsanti buttons laterali side riassegna rimappa remap reassign mancino left handed scambia swap logitech razer corsair steelseries asus attack shark batteria battery icona icon disegno drawing stile style numero number percentuale percentage simbolo sign immagine image personalizzata custom orologio clock carica charge ricarica avviso reminder profili profiles gioco game ritardo delay latenza latency sensore sensor distacco lift off debounce colore color dispositivi supportati supported devices compatibili compatible compatibilita compatibility verificati verified teorici in theory modelli models elenco lista list"
        }
        Page::Macros => {
            "macro macros autoclicker clicker clic automatici auto click trascinamento drag ripeti repeat registra record tasti keys mouse automatico automation scorciatoia shortcut"
        }
        Page::Usb => {
            "usb porta porte port ports hub ricevitore receiver chiavetta stick dongle disco esterno external drive connettore connector chipset processore processor velocita speed lento slow dispositivi devices collegati connected"
        }
        Page::Linux => {
            "linux wsl sottosistema subsystem ubuntu debian fedora arch kali distribuzione distribution terminale terminal bash virtualizzazione virtualization hyper-v docker scrivania desktop finestra window xfce utente user password ram memoria memory processori processors prestazioni performance limiti limits"
        }
        Page::Repairs => {
            "ripara riparazioni repair fix sfc dism wmi defender antivirus ricerca search icone icons cache microsoft store dns hosts tcp ip winsock schede di rete network adapters reset spooler stampa print bluetooth audio suono sound"
        }
        Page::Diagnostics => {
            "diagnostica diagnostics problemi problems errori errors affidabilita reliability stabilita stability eventi events visualizzatore viewer event log registro crash arresto anomalo blocco freeze schermata blu blue screen bsod avvisi warnings xml evtx cosa e cambiato what changed diario diary installato installed aggiornato updated rimosso removed"
        }
        Page::Drivers => {
            "driver drivers aggiorna update installa install scheda video gpu graphics card nvidia amd intel profile inspector nvidiaprofileinspector pannello di controllo control panel nvidia app adrenalin amd software profili profiles firmware componenti components dispositivi devices"
        }
        Page::Hardware => {
            "hardware monitor schermo display frequenza refresh rate hz 144 hertz risoluzione resolution 1080p 1440p 4k nitidezza cavo cable hdmi displayport ruota rotate orientamento orientation verticale portrait colori colors vivacità vibrance digital saturazione saturation tonalità hue luminosità brightness contrasto contrast gamma brillantezza hdr streaming calibra calibrate calibrazione calibration immagine di prova test picture trascina drag disposizione arrangement rtx video super resolution vsr amd upscale daltonismo daltonico daltonici modalita mode color blind blindness filtro filtri filter filters deuteranopia protanopia tritanopia accessibilita accessibility risoluzione personalizzata su misura custom stretched allungata 4:3 5:4 1:1 16:10 bande nere black bars pixel luce notturna night light blu blue profilo colore color profile icc icm gestione automatica del colore color management dccw taratura"
        }
        Page::Backup => {
            "backup ripristina restore esporta export importa import salva save punto di ripristino restore point system restore copia dei driver copy drivers torna indietro undo annulla modifiche changes"
        }
        Page::Logs => {
            "logs log registro errori errors cronologia history eventi events codice code"
        }
        Page::Settings => "impostazioni settings preferenze preferences opzioni options",
    }
}

pub fn tweak_keywords(id: TweakId) -> &'static str {
    match id {
        TweakId::GameMode => "gioco game gaming modalita mode fps prestazioni",
        TweakId::GameDvr => {
            "xbox game bar registrazione recording dvr cattura capture gioco gaming"
        }
        TweakId::StartupDelay => "avvio startup ritardo delay accesso sign in boot veloce",
        TweakId::MenuDelay => "menu ritardo delay reattivo snappy veloce fast",
        TweakId::WindowAnimations => {
            "animazioni animations finestre windows riduci minimize ingrandisci maximize"
        }
        TweakId::PointerPrecision => {
            "mouse puntatore pointer precisione precision accelerazione acceleration mira aim"
        }
        TweakId::AdsSuggestions => {
            "annunci pubblicita ads suggerimenti suggestions consigli promozioni start blocco lock"
        }
        TweakId::SearchHighlights => "ricerca search immagini pictures evidenziazioni highlights",
        TweakId::FileExtensions => "estensioni extensions file esplora explorer tipo type",
        TweakId::HiddenFiles => "nascosti hidden file cartelle folders esplora explorer",
        TweakId::Transparency => "trasparenza transparency effetti effects finestre windows",
        TweakId::AeroShake => "scuoti shake finestre windows riduci minimize",
        TweakId::ClassicContextMenu => {
            "menu contestuale context clic destro right click classico classic"
        }
        TweakId::StorageSense => {
            "sensore memoria storage sense pulizia cleanup spazio space temporanei temp cestino"
        }
        TweakId::AccessibilityHotkeys => {
            "accessibilita accessibility tasti keys maiusc shift permanenti sticky filtri filter"
        }
        TweakId::CallDucking => "chiamate calls audio suoni sound volume ducking comunicazioni",
        TweakId::ActivityHistory => "cronologia attivita activity history timeline privacy",
        TweakId::RemoteAssistance => {
            "assistenza remota remote assistance controllo control sicurezza security"
        }
        TweakId::LongPaths => "percorsi lunghi long paths 260 caratteri characters file",
        TweakId::OfficeTelemetry => {
            "office telemetria telemetry diagnostica diagnostic word excel privacy"
        }
        TweakId::DeferFeatureUpdates => {
            "aggiornamenti updates funzionalita feature rinvia defer anno year windows update"
        }
        TweakId::ActiveHours => {
            "orario attivita active hours riavvio restart aggiornamenti updates windows update"
        }
        TweakId::UpdateSharing => {
            "condivisione sharing aggiornamenti updates ottimizzazione recapito delivery optimization p2p"
        }
        TweakId::IndexOnBattery => {
            "indicizzazione indexing batteria battery portatile laptop ricerca"
        }
        TweakId::RemovableIndexing => {
            "indicizzazione indexing chiavette usb rimovibili removable dischi drives ricerca"
        }
        TweakId::SearchLocation => "ricerca search posizione location privacy",
        TweakId::GpuScheduling => {
            "scheda video gpu hags programmazione scheduling accelerazione hardware giochi games grafica graphics"
        }
        TweakId::UsbSuspend => {
            "usb sospensione selettiva selective suspend mouse tastiera keyboard cuffie headset energia power"
        }
        TweakId::PciePower => "pci express pcie aspm link energia power scheda video gpu ssd nvme",
        TweakId::DiskSleep => "disco disk hard drive hdd sospensione sleep energia power",
        TweakId::WifiPower => "wifi wireless rete network energia power latenza latency ping",
        TweakId::PowerThrottling => {
            "power throttling energia power secondo piano background processore cpu ecoqos"
        }
        TweakId::FastStartup => "avvio rapido fast startup spegnimento shutdown accensione boot",
        TweakId::LocalNames => {
            "llmnr multicast nomi names rete network sicurezza security dns locale local"
        }
        TweakId::NetworkThrottling => {
            "networkthrottlingindex limite rete network throttling multimedia audio video velocita speed"
        }
        TweakId::TcpDelays => {
            "nagle tcp ack nodelay tcpackfrequency rete network latenza latency ping giochi games"
        }
        TweakId::OverlayPlanes => {
            "mpo multiplane overlay sfarfallio flicker schermo nero black screen dwm grafica graphics"
        }
        TweakId::Hibernation => {
            "ibernazione hibernation hiberfil hiberfil.sys spazio disco disk space energia power batteria battery"
        }
        TweakId::ShortcutArrow => {
            "freccia frecce collegamento collegamenti shortcut arrow overlay icona icone icon desktop"
        }
        _ => crate::i18n::more_tweaks::words(id).map_or("", |words| words.search),
    }
}

/// Every searchable item for the current language and mode.
pub fn entries(s: Settings) -> Vec<Entry> {
    let tr = for_level(s.language, s.explain);
    let settings_title = Page::Settings.info(s.language, s.mode).title;
    let mut entries = Vec::new();

    for page in Page::ALL {
        if !page.visible_in(s.mode) {
            continue;
        }
        let info = page.info(s.language, s.mode);
        entries.push(Entry {
            title: info.title,
            path: page.section().label(tr).to_string(),
            icon: page.icon(),
            target: Target::Page(page),
            keywords: format!("{} {}", info.short, page_keywords(page)),
        });
    }
    // Before the settings: on a tie with "Start with Windows" (AFLA's own
    // startup) the list of programs comes first. It is the one a user looks
    // for, and the home page's search may have room for one row only.
    if Page::Programs.visible_in(s.mode) {
        let programs = Page::Programs.info(s.language, s.mode);
        entries.push(Entry {
            title: tr.startup_tab,
            path: programs.title.to_string(),
            icon: IconName::Power,
            target: Target::StartupList,
            keywords: "avvio startup esecuzione automatica autorun accesso sign in login app programmi programs".to_string(),
        });
    }
    if Page::Repairs.visible_in(s.mode) {
        entries.push(Entry {
            title: crate::i18n::tools::BIOS[s.language as usize],
            path: Page::Repairs.info(s.language, s.mode).title.to_string(),
            icon: IconName::CircuitBoard,
            target: Target::Bios,
            keywords: "bios uefi firmware setup riavvia restart reboot scheda madre motherboard entra enter avvio boot xmp".to_string(),
        });
    }
    for anchor in SettingAnchor::ALL {
        entries.push(Entry {
            title: anchor.title(tr),
            path: match anchor.place().0 {
                Place::Settings(tab) => format!("{settings_title} › {}", tab.title(tr)),
                Place::Options(options) => {
                    options.page().info(s.language, s.mode).title.to_string()
                }
            },
            icon: anchor.icon(),
            target: Target::Setting(anchor),
            keywords: anchor.keywords().to_string(),
        });
    }
    for id in TweakId::ALL {
        if (id.pro_only() && s.mode != UiMode::Pro) || !afla_system::tweaks::on_this_pc(id) {
            continue;
        }
        let (title, description) = tweak_text(id, s.language);
        let page = match id {
            _ if id.on_page() => Page::Optimize,
            TweakId::PointerPrecision => Page::Mouse,
            TweakId::UsbSuspend | TweakId::PciePower | TweakId::DiskSleep | TweakId::WifiPower => {
                Page::Power
            }
            _ => Page::Personalize,
        };
        entries.push(Entry {
            title,
            path: page.info(s.language, s.mode).title.to_string(),
            icon: tweak_icon(id),
            target: match page {
                Page::Optimize => Target::Tweak(id),
                page => Target::Page(page),
            },
            keywords: format!("{description} {}", tweak_keywords(id)),
        });
    }
    entries
}

/// What to show while nothing has been typed yet.
const SUGGESTED: [Target; 6] = [
    Target::Page(Page::Processes),
    Target::Page(Page::Optimize),
    Target::Setting(SettingAnchor::Theme),
    Target::Tweak(TweakId::GameDvr),
    Target::Setting(SettingAnchor::Mode),
    Target::Page(Page::Backup),
];

/// Best matches for `query`, or suggestions when it is empty.
pub fn results(query: &str, s: Settings) -> Vec<Entry> {
    let all = entries(s);
    if query.trim().is_empty() {
        return SUGGESTED
            .iter()
            .filter_map(|target| all.iter().find(|entry| entry.target == *target).cloned())
            .collect();
    }
    let mut scored: Vec<(u32, Entry)> = all
        .into_iter()
        .filter_map(|entry| {
            let score = afla_core::search::score(query, entry.title, &entry.keywords)?;
            Some((score, entry))
        })
        .collect();
    scored.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    scored.into_iter().take(8).map(|(_, entry)| entry).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use afla_core::settings::Language;

    #[test]
    fn permissions_are_found_by_the_words_of_the_pro_setting() {
        // The setting's own label and the words around it, in both languages,
        // list Permissions among the results shown.
        for language in [Language::It, Language::En] {
            // Base hides the Office item, the only one whose check reads the registry.
            let s = Settings {
                language,
                mode: UiMode::Base,
                ..Settings::default()
            };
            let label = crate::i18n::for_language(language).perm_protected;
            for query in [label, "richiesta di windows", "without windows request"] {
                assert!(
                    results(query, s)
                        .iter()
                        .any(|entry| entry.target == Target::Setting(SettingAnchor::Permissions)),
                    "{language:?}: {query}"
                );
            }
        }
    }

    #[test]
    fn startup_words_find_the_startup_list_first() {
        // The startup list lives in Programs › Startup since the page of its
        // own went; the home page's search may show one row only.
        for (language, query) in [(Language::It, "avvio"), (Language::En, "startup")] {
            for mode in [UiMode::Base, UiMode::Pro] {
                let s = Settings {
                    language,
                    mode,
                    ..Settings::default()
                };
                let found = results(query, s);
                assert_eq!(
                    found.first().map(|entry| entry.target),
                    Some(Target::StartupList),
                    "{language:?} {mode:?}: {:?}",
                    found.iter().map(|entry| entry.title).collect::<Vec<_>>()
                );
            }
        }
    }

    #[test]
    fn what_the_x_does_is_found_by_the_notification_area() {
        // "Chiudendo la finestra" and the clicks live in the startup panel.
        assert_eq!(SettingAnchor::Startup.panel_key(), "settings-startup");
        for language in [Language::It, Language::En] {
            let s = Settings {
                language,
                mode: UiMode::Base,
                ..Settings::default()
            };
            for query in [
                "area di notifica",
                "notification area",
                "tray",
                "chiudi finestra",
                "close window",
                "doppio clic",
                "double click",
            ] {
                assert!(
                    results(query, s)
                        .iter()
                        .any(|entry| entry.target == Target::Setting(SettingAnchor::Startup)),
                    "{language:?}: {query}"
                );
            }
        }
    }
}
