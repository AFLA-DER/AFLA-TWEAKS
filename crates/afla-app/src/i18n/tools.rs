//! The texts of the pages new in 0.3.0. An explanation is a group of three,
//! simple, normal and technical (`ExplainLevel::pick`); names, buttons and
//! warnings are the same at every level.

use afla_core::repairs::Repair;
use afla_core::settings::Language;
use gpui_kit::App;

/// An explanation at the three levels.
pub type Levels = [&'static str; 3];

pub struct Tools {
    pub services: Services,
    pub repairs: Repairs,
    pub storage: Storage,
    pub network: Network,
    pub drivers: Drivers,
}

pub fn tools(cx: &App) -> &'static Tools {
    for_language(crate::settings_store::settings(cx).language)
}

pub fn for_language(language: Language) -> &'static Tools {
    match language {
        Language::It => &IT,
        Language::En => &EN,
    }
}

pub struct Services {
    pub subtitle: Levels,
    pub search: &'static str,
    pub reading: &'static str,
    pub empty: &'static str,
    /// All, Windows, other programs.
    pub owners: [&'static str; 3],
    /// All, running, stopped, changed by the app.
    pub states: [&'static str; 4],
    pub any_start: &'static str,
    /// In the order of `StartKind::ALL`.
    pub starts: [&'static str; 4],
    /// Name, state, start type, origin.
    pub columns: [&'static str; 4],
    pub running: &'static str,
    pub stopped: &'static str,
    pub changed: &'static str,
    pub essential: &'static str,
    /// Before the file's maker, under the description.
    pub source_windows: &'static str,
    pub source_other: &'static str,
    pub no_description: &'static str,
    pub key_name: &'static str,
    pub command: &'static str,
    pub account: &'static str,
    pub needs: &'static str,
    pub needed_by: &'static str,
    pub start_title: &'static str,
    pub start_text: Levels,
    pub apply: &'static str,
    pub restore: &'static str,
    /// Before the original start type.
    pub original: &'static str,
    pub start_now: &'static str,
    pub stop_now: &'static str,
    pub stop_yes: &'static str,
    /// Before the services that stop too.
    pub stops_too: &'static str,
    pub essential_warning: &'static str,
    pub essential_yes: &'static str,
    pub undo_text: Levels,
    pub done_start: &'static str,
    pub done_restore: &'static str,
    pub done_run: &'static str,
    pub done_stop: &'static str,
    pub no_point: &'static str,
    pub working: &'static str,
}

/// One repair of the Repairs page.
pub struct RepairText {
    pub title: &'static str,
    pub what: Levels,
    /// What is lost or stops working: asked before going on.
    pub warning: Option<&'static str>,
}

pub struct Repairs {
    pub subtitle: Levels,
    /// In the order of `RepairGroup::ALL`.
    pub groups: [&'static str; 3],
    /// In the order of `Repair::ALL`.
    pub all: [RepairText; 14],
    pub go: &'static str,
    pub yes: &'static str,
    pub running: &'static str,
    /// For the two that read all of Windows.
    pub running_long: &'static str,
    /// Another one is running.
    pub wait: &'static str,
    pub undo_hosts: &'static str,
    /// In the order of `RepairOutcome`: done, healthy, repaired, not repaired.
    pub outcomes: [&'static str; 4],
    /// SFC found damaged files it has no good copy of.
    pub sfc_next: &'static str,
    pub undone: &'static str,
    pub failed: &'static str,
    pub restart: &'static str,
    pub elsewhere: &'static str,
}

// "Restart into the BIOS", on top of the Repairs page.
pub const BIOS: super::Both = ["Riavvia nel BIOS", "Restart into the BIOS"];
pub const BIOS_WHAT: super::Both = [
    "Apre le impostazioni della scheda madre (BIOS o UEFI) senza premere tasti all'avvio. Vale una volta sola: al riavvio dopo torna Windows.",
    "Opens the motherboard's settings (BIOS or UEFI) without pressing keys at startup. It works once: the next restart is Windows again.",
];
pub const BIOS_ASK: super::Both = [
    "Il PC si riavvia subito: salva prima il tuo lavoro. Windows chiede il permesso di amministratore. Nel BIOS cambia solo ciò che conosci; per uscire senza cambiare nulla scegli \"Exit without saving\".",
    "The PC restarts right away: save your work first. Windows asks for administrator permission. In the BIOS change only what you know; to leave without changes choose \"Exit without saving\".",
];
pub const BIOS_YES: super::Both = ["Riavvia ora", "Restart now"];
pub const BIOS_OLD: super::Both = [
    "Questo PC usa un BIOS vecchio, senza UEFI: Windows non può aprirlo. Riavvia e premi il tasto indicato all'avvio, di solito Canc, F2 o F10.",
    "This PC has an old BIOS, without UEFI: Windows can't open it. Restart and press the key shown at startup, usually Del, F2 or F10.",
];
pub const BIOS_FAILED: super::Both = [
    "Il PC non si è riavviato nel BIOS:",
    "The PC didn't restart into the BIOS:",
];

impl Repairs {
    pub fn of(&self, repair: Repair) -> &RepairText {
        &self.all[repair as usize]
    }
}

pub struct Storage {
    pub subtitle: Levels,
    /// Name, size, modified: the order of `StorageSort`.
    pub columns: [&'static str; 3],
    pub free_of: [&'static str; 2],
    pub measuring: &'static str,
    /// "N files measured in S s".
    pub measured: [&'static str; 2],
    /// Folders this account can't read, after their number.
    pub denied: &'static str,
    pub reading: &'static str,
    pub empty: &'static str,
    pub unreadable: &'static str,
    pub refresh: &'static str,
    pub up: &'static str,
    pub open: &'static str,
    pub open_admin: &'static str,
    pub new_tab: &'static str,
    pub close_tab: &'static str,
    /// The path bar: writing a path, and one that leads nowhere.
    pub write_path: &'static str,
    pub path_missing: &'static str,
    pub copy_path: &'static str,
    pub select_all: &'static str,
    pub properties: &'static str,
    /// The menu's row, and what follows the name of the shortcut made.
    pub make_shortcut: &'static str,
    pub shortcut_name: &'static str,
    /// "N items".
    /// One, then more.
    pub items: [&'static str; 2],
    /// Enter, Delete and Shift as the keyboard writes them.
    pub keys: [&'static str; 3],
    pub show: &'static str,
    pub copy: &'static str,
    pub cut: &'static str,
    pub paste: &'static str,
    pub rename: &'static str,
    pub delete: &'static str,
    pub new_folder: &'static str,
    pub selected: &'static str,
    /// Why a selection can't be renamed, moved or deleted.
    pub kept: &'static str,
    pub working: &'static str,
    pub cloud: &'static str,
    pub link: &'static str,
    pub delete_title: &'static str,
    pub delete_text: &'static str,
    pub delete_yes: &'static str,
    pub bad_name: &'static str,
    pub failed: &'static str,
    /// Copied, moved, deleted, renamed, folder made, shortcut made.
    pub done: [&'static str; 6],
}

pub struct Network {
    pub subtitle: Levels,
    pub consent_title: &'static str,
    pub consent: &'static str,
    /// Cable, Wi-Fi, something else: the order of `Medium`.
    pub mediums: [&'static str; 3],
    pub offline: &'static str,
    pub gateway: &'static str,
    pub dns: &'static str,
    pub start: &'static str,
    pub again: &'static str,
    pub stop: &'static str,
    pub data: &'static str,
    /// Delay, download, upload, DNS: the order of `Phase`.
    pub phases: [&'static str; 4],
    pub failed: &'static str,
    /// Delay, jitter, loss, download, upload, bufferbloat.
    pub names: [&'static str; 6],
    pub what: [Levels; 6],
    pub grades: [&'static str; 3],
    pub unknown: &'static str,
    pub dns_title: &'static str,
    pub dns_text: Levels,
    pub in_use: &'static str,
    pub fastest: &'static str,
    pub local_dns: &'static str,
    pub no_answer: &'static str,
    pub copy: &'static str,
    pub windows_settings: &'static str,
    pub advice: &'static str,
    /// Cable, router, loss, bufferbloat, provider, slow cable, VPN, DNS, all
    /// good: the order of `Advice`.
    pub tips: [(&'static str, Levels); 9],
    pub optimize: &'static str,
    pub optimize_text: &'static str,
    /// Changing the DNS (Pro).
    pub dns_card: &'static str,
    /// In place of `dns_text` while there are no times.
    pub dns_hint: &'static str,
    pub dns_base: &'static str,
    pub dns_other: &'static str,
    pub use_it: &'static str,
    pub automatic: &'static str,
    pub before: &'static str,
    pub ask_title: &'static str,
    pub ask_automatic: &'static str,
    /// What each service does, in the order of `PUBLIC_DNS`.
    pub services: [&'static str; 5],
    /// What a service does, in the order of `DnsTrait`.
    pub traits: [&'static str; 4],
    /// Its name beside the icon, in the same order.
    pub trait_names: [&'static str; 4],
    pub ask_text: &'static str,
    pub ask_automatic_text: &'static str,
    pub ask_yes: &'static str,
    pub working: &'static str,
    pub done: &'static str,
    pub done_before: &'static str,
    /// The resident's `dns_no_card` and `dns_not_used`.
    pub no_card: &'static str,
    pub not_used: &'static str,
    pub elsewhere: &'static str,
}

pub struct Drivers {
    pub title: &'static str,
    pub text: Levels,
    pub consent_title: &'static str,
    pub consent: &'static str,
    pub check: &'static str,
    pub checking: &'static str,
    pub nothing: &'static str,
    pub check_failed: &'static str,
    /// "Installed: 621.47 of 28/11/2026".
    pub installed: &'static str,
    pub of: &'static str,
    pub basic: &'static str,
    /// Before the name of who signed the driver, when it is not its maker.
    pub signed_by: &'static str,
    pub unknown_card: &'static str,
    pub page: &'static str,
    pub download: &'static str,
    pub offers: &'static str,
    pub offers_text: Levels,
    pub generic: &'static str,
    pub firmware: &'static str,
    pub firmware_text: &'static str,
    pub windows_update: &'static str,
    pub install: &'static str,
    pub install_all: &'static str,
    pub pro: &'static str,
    /// NVIDIA Profile Inspector.
    pub inspector_text: Levels,
    pub inspector_page: &'static str,
    pub inspector_open: &'static str,
    pub inspector_failed: &'static str,
    /// Before its folder.
    pub inspector_folder: &'static str,
    pub inspector_default: &'static str,
    pub inspector_change: &'static str,
    pub inspector_refused: &'static str,
    pub ask_updates: &'static str,
    pub ask_updates_text: &'static str,
    pub ask_maker: &'static str,
    pub ask_maker_text: &'static str,
    pub working: &'static str,
    pub downloading: &'static str,
    pub installer_open: &'static str,
    pub done: &'static str,
    pub done_maker: &'static str,
    pub reboot: &'static str,
    pub failed: &'static str,
    /// Another program asked the resident for it.
    pub elsewhere: &'static str,
    pub clean_button: &'static str,
    pub ask_clean: &'static str,
    pub ask_clean_text: &'static str,
    pub prepare: &'static str,
    pub unpacking: &'static str,
    pub backing_up: &'static str,
    /// Before the versions to pick from, and NVIDIA's for creative programs.
    pub version: &'static str,
    pub studio: &'static str,
    pub settings_changed: &'static str,
    pub settings_undo: &'static str,
    pub settings_undoing: &'static str,
    pub settings_undone: &'static str,
    pub ask_restart: &'static str,
    pub ask_restart_text: &'static str,
    pub bitlocker_on: &'static str,
    pub restart_now: &'static str,
    pub restarting: &'static str,
    /// What is read after the restart, outside the app.
    pub clean: afla_system::clean_driver::Texts,
}

static IT: Tools = Tools {
    services: Services {
        subtitle: [
            "I programmi che lavorano in silenzio, senza finestra. Clicca su uno per sapere a cosa serve e per cambiarlo.",
            "Tutti i servizi di questo PC, di Windows e dei programmi. Clicca su uno per i dettagli, per avviarlo o fermarlo e per decidere quando parte.",
            "Servizi Win32 letti dal Service Control Manager (EnumServicesStatusEx), driver esclusi. I servizi per utente compaiono una volta, con lo stato della tua copia.",
        ],
        search: "Cerca per nome o descrizione",
        reading: "Leggo i servizi…",
        empty: "Nessun servizio con questi filtri.",
        owners: ["Tutti", "Di Windows", "Di altri programmi"],
        states: ["Tutti", "In esecuzione", "Fermi", "Modificati da te"],
        any_start: "Ogni avvio",
        starts: [
            "Automatico",
            "Automatico ritardato",
            "Manuale",
            "Disattivato",
        ],
        columns: ["NOME", "STATO", "AVVIO", "ORIGINE"],
        running: "In esecuzione",
        stopped: "Fermo",
        changed: "Modificato",
        essential: "Essenziale",
        source_windows: "Descrizione scritta dentro Windows, autore del file:",
        source_other: "Descrizione registrata in Windows dal programma, autore del file:",
        no_description: "Windows non ha una descrizione per questo servizio.",
        key_name: "Nome del servizio",
        command: "Programma",
        account: "Account",
        needs: "Ha bisogno di",
        needed_by: "Serve a",
        start_title: "Quando parte",
        start_text: [
            "Automatico: parte con il PC. Ritardato: parte poco dopo. Manuale: parte solo quando serve. Disattivato: non parte mai.",
            "Automatico: parte con Windows. Ritardato: parte un paio di minuti dopo, così l'avvio è più leggero. Manuale: lo avvia Windows o un programma quando serve. Disattivato: non può partire.",
            "Valori Start e DelayedAutostart del servizio, scritti con ChangeServiceConfig: 2 automatico (ritardato con DelayedAutostart = 1), 3 su richiesta o per evento trigger, 4 disattivato.",
        ],
        apply: "Applica",
        restore: "Rimetti l'originale",
        original: "Prima della tua modifica:",
        start_now: "Avvia ora",
        stop_now: "Ferma ora",
        stop_yes: "Sì, ferma",
        stops_too: "Si fermano anche i servizi che ne hanno bisogno:",
        essential_warning: "Windows ha bisogno di questo servizio. Se lo fermi o lo disattivi, il PC può perdere la rete, la protezione o l'accesso, oppure non avviarsi più. Continua solo se sai come tornare indietro con il kit d'emergenza.",
        essential_yes: "Ho capito, continua",
        undo_text: [
            "L'app si segna com'era: puoi rimetterlo a posto da qui quando vuoi.",
            "Prima di cambiare l'avvio l'app crea il punto di ripristino del giorno e salva l'originale nel kit d'emergenza. Avviare o fermare vale fino al prossimo riavvio.",
            "Prima della scrittura: SRSetRestorePoint (uno al giorno, se Protezione sistema è attiva) e valori Start/DelayedAutostart in valori.json e ripristina.cmd del kit. Avvio e arresto usano StartService e ControlService e non cambiano la configurazione.",
        ],
        done_start: "Avvio cambiato",
        done_restore: "Avvio originale rimesso",
        done_run: "Servizio avviato",
        done_stop: "Servizio fermato",
        no_point: "senza punto di ripristino: Protezione sistema è spenta",
        working: "Lavoro in corso…",
    },
    repairs: Repairs {
        subtitle: [
            "Qualcosa non funziona? Scegli il problema e premi Ripara.",
            "Le riparazioni di Windows, una alla volta. Prima di quelle che cambiano il sistema l'app crea il punto di ripristino del giorno.",
            "Strumenti di Windows eseguiti dal processo residente con i diritti di amministratore, senza finestre. SRSetRestorePoint una volta al giorno prima di SFC, DISM, WMI, hosts, TCP/IP e schede di rete.",
        ],
        groups: ["Windows", "Rete", "Dispositivi"],
        all: [
            RepairText {
                title: "File di Windows (SFC)",
                what: [
                    "Controlla se i file di Windows sono rovinati e li aggiusta. Dura fino a mezz'ora.",
                    "Confronta i file di sistema con le copie originali e rimette a posto quelli danneggiati. Dura da 5 a 30 minuti.",
                    "sfc /scannow. L'esito viene dalle righe [SR] di CBS.log, non dal testo tradotto.",
                ],
                warning: None,
            },
            RepairText {
                title: "Immagine di Windows (DISM)",
                what: [
                    "Ripara la scorta di file buoni che Windows usa per aggiustarsi. Serve Internet.",
                    "Ripara l'archivio da cui SFC prende le copie originali, scaricando da Windows Update quello che manca. Usalo prima di SFC se SFC non riesce a riparare tutto.",
                    "Dism /Online /Cleanup-Image /RestoreHealth /NoRestart /English. Origine: Windows Update o quella impostata nei criteri. Codice 3010: serve un riavvio.",
                ],
                warning: None,
            },
            RepairText {
                title: "WMI",
                what: [
                    "Aggiusta l'archivio dove Windows tiene le informazioni sul PC. Aiuta se i programmi non leggono i componenti.",
                    "Controlla l'archivio delle informazioni di sistema e, se è rovinato, lo ricostruisce tenendo i dati leggibili.",
                    "winmgmt /salvagerepository: verifica la coerenza e ricostruisce solo se serve, unendo il contenuto leggibile. Mai /resetrepository, che toglierebbe le classi registrate dai programmi.",
                ],
                warning: None,
            },
            RepairText {
                title: "Microsoft Defender",
                what: [
                    "Scarica di nuovo le informazioni che l'antivirus di Windows usa per riconoscere i virus.",
                    "Toglie le definizioni dei virus arrivate a metà e scarica quelle aggiornate da Microsoft. Le tue impostazioni restano. Non funziona se usi un altro antivirus.",
                    "MpCmdRun -RemoveDefinitions -DynamicSignatures, poi -SignatureUpdate. Esclusioni e criteri non cambiano. Se WinDefend è in modalità passiva o spento il comando fallisce.",
                ],
                warning: None,
            },
            RepairText {
                title: "Ricerca di Windows",
                what: [
                    "Rifà l'elenco dei file che Windows usa per cercare. I tuoi file non cambiano.",
                    "Ricostruisce l'indice della ricerca da zero. Finché non ha finito, anche per qualche ora, la ricerca può non trovare tutto.",
                    "Ferma WSearch, scrive SetupCompletedSuccessfully = 0 in HKLM\\SOFTWARE\\Microsoft\\Windows Search e lo riavvia: l'indice viene ricreato. Se il servizio era disattivato torna automatico ritardato, con l'originale nel kit.",
                ],
                warning: None,
            },
            RepairText {
                title: "Cache delle icone",
                what: [
                    "Per icone bianche o sbagliate: Windows le ridisegna.",
                    "Cancella le icone memorizzate da Windows, che le ricrea da solo.",
                    "Chiude Explorer, elimina IconCache.db e iconcache_*.db del tuo account e lo riavvia.",
                ],
                warning: Some(
                    "Desktop e barra delle applicazioni spariscono per qualche secondo e le cartelle aperte si chiudono.",
                ),
            },
            RepairText {
                title: "Microsoft Store",
                what: [
                    "Riporta lo Store come nuovo. Le app installate restano.",
                    "Cancella i dati dell'app Microsoft Store, come il pulsante Reimposta di Windows. Le app installate dallo Store restano.",
                    "Reset-AppxPackage su Microsoft.WindowsStore per il tuo account.",
                ],
                warning: Some(
                    "Lo Store si chiude e perde le sue impostazioni: potrebbe chiederti di nuovo l'accesso. Non si può annullare.",
                ),
            },
            RepairText {
                title: "Memoria degli indirizzi (DNS)",
                what: [
                    "Per i siti che non si aprono: Windows dimentica gli indirizzi vecchi e li chiede di nuovo.",
                    "Svuota gli indirizzi dei siti memorizzati da Windows, che li richiede al server DNS.",
                    "ipconfig /flushdns: svuota la cache del client DNS. I server DNS configurati non cambiano.",
                ],
                warning: None,
            },
            RepairText {
                title: "File hosts",
                what: [
                    "Toglie i blocchi e gli indirizzi aggiunti a mano o dai programmi. L'app ne tiene una copia.",
                    "Rimette il file hosts com'è in un Windows appena installato. Se conteneva indirizzi, una copia va nella cartella del kit d'emergenza e puoi rimetterla da qui.",
                    "Riscrive %windir%\\System32\\drivers\\etc\\hosts con il testo originale e svuota la cache DNS. Copia in hosts-<data unix>.txt nella cartella del kit.",
                ],
                warning: Some(
                    "I siti bloccati e gli indirizzi scritti nel file hosts, da te o da un programma, smettono di valere.",
                ),
            },
            RepairText {
                title: "TCP/IP",
                what: [
                    "Riporta le regole di Internet di Windows come nuove. Serve un riavvio.",
                    "Azzera le impostazioni TCP/IP e Winsock, spesso rovinate da VPN e antivirus. Serve un riavvio.",
                    "netsh interface ipv4 reset, ipv6 reset e winsock reset. Prima, netsh interface dump va in rete-<data unix>.txt nella cartella del kit: si rimette con netsh -f <file>.",
                ],
                warning: Some(
                    "Gli indirizzi IP e i DNS scritti a mano si perdono: l'app ne salva una copia nella cartella del kit d'emergenza. VPN e antivirus possono chiedere di essere reinstallati.",
                ),
            },
            RepairText {
                title: "Schede di rete",
                what: [
                    "Toglie tutte le schede di rete: Windows le ritrova da solo al riavvio. È l'ultima cosa da provare.",
                    "Rimuove tutte le schede di rete, che Windows installa di nuovo al riavvio. Provala per ultima, dopo TCP/IP.",
                    "netcfg -d: rimuove tutti i dispositivi di rete e le loro associazioni. Prima, netsh interface dump va in rete-<data unix>.txt nella cartella del kit.",
                ],
                warning: Some(
                    "La connessione si interrompe finché non riavvii il PC. Indirizzi scritti a mano, reti virtuali e VPN vanno rimessi. Tieni pronta la password del Wi-Fi: Windows potrebbe chiederla di nuovo.",
                ),
            },
            RepairText {
                title: "Coda di stampa",
                what: [
                    "Per le stampe bloccate: svuota la coda e fa ripartire la stampa.",
                    "Ferma il servizio di stampa, toglie i documenti in coda e lo riavvia.",
                    "Riavvia Spooler ed elimina i file .spl e .shd di System32\\spool\\PRINTERS. Se il servizio era disattivato torna automatico, con l'originale nel kit.",
                ],
                warning: Some(
                    "I documenti in attesa di stampa vengono tolti dalla coda: andranno stampati di nuovo.",
                ),
            },
            RepairText {
                title: "Bluetooth",
                what: [
                    "Spegne e riaccende il Bluetooth. I dispositivi già abbinati restano.",
                    "Riavvia il servizio Bluetooth e la scheda. Gli abbinamenti restano.",
                    "Riavvia bthserv con i servizi dipendenti, poi pnputil /restart-device /class Bluetooth. Se il servizio era disattivato torna manuale, con l'originale nel kit.",
                ],
                warning: Some(
                    "Mouse, tastiera e cuffie Bluetooth si scollegano per qualche secondo.",
                ),
            },
            RepairText {
                title: "Audio",
                what: [
                    "Per quando non si sente più niente: fa ripartire i suoni di Windows.",
                    "Riavvia i servizi audio di Windows. Il suono si ferma per un momento e qualche programma va riaperto.",
                    "Riavvia AudioEndpointBuilder e Audiosrv. Se erano disattivati tornano automatici, con l'originale nel kit.",
                ],
                warning: None,
            },
        ],
        go: "Ripara",
        yes: "Sì, ripara",
        running: "In corso…",
        running_long: "In corso… può durare anche mezz'ora. Puoi usare il PC, ma non spegnerlo.",
        wait: "Aspetta che finisca la riparazione in corso.",
        undo_hosts: "Rimetti il file di prima",
        outcomes: [
            "Riparazione completata",
            "Controllato: era tutto a posto",
            "Trovato e riparato",
            "Qualcosa è ancora danneggiato",
        ],
        sfc_next: "Fai la riparazione dell'immagine di Windows (DISM), poi ripeti questa.",
        undone: "Rimesso il file di prima",
        failed: "Non riuscita",
        restart: "Riavvia il PC per finire.",
        elsewhere: "Riparazione",
    },
    storage: Storage {
        subtitle: [
            "Guarda cosa occupa spazio. Doppio clic per entrare in una cartella o aprire un file, tasto destro per tutto il resto.",
            "Il peso di ogni cartella e file, misurato in pochi secondi. Doppio clic per aprire, tasto destro per le azioni, + per un'altra scheda.",
            "Lettura parallela con FindFirstFileExW, senza aprire i file. Dimensioni logiche: i collegamenti non sono seguiti, i file di OneDrive solo nel cloud valgono zero, gli hard link (WinSxS) sono contati per ogni nome.",
        ],
        columns: ["NOME", "DIMENSIONE", "MODIFICATO"],
        free_of: ["liberi su", "Unità"],
        measuring: "Misuro…",
        measured: ["file misurati in", "s"],
        denied: "cartelle che Windows non lascia leggere",
        reading: "Leggo la cartella…",
        empty: "Questa cartella è vuota.",
        unreadable: "Non posso leggere questa cartella",
        refresh: "Misura di nuovo",
        up: "Cartella superiore",
        open: "Apri",
        open_admin: "Esegui come amministratore",
        new_tab: "Apri in una nuova scheda",
        close_tab: "Chiudi la scheda",
        write_path: "Scrivi il percorso (Ctrl + L)",
        path_missing: "Percorso non trovato",
        copy_path: "Copia come percorso",
        select_all: "Seleziona tutto",
        properties: "Proprietà",
        make_shortcut: "Crea collegamento",
        shortcut_name: "collegamento",
        items: ["elemento", "elementi"],
        keys: ["Invio", "Canc", "Maiusc"],
        show: "Mostra in Esplora file",
        copy: "Copia",
        cut: "Taglia",
        paste: "Incolla",
        rename: "Rinomina",
        delete: "Elimina",
        new_folder: "Nuova cartella",
        selected: "Selezionati",
        kept: "Windows, i programmi o il tuo account usano questa cartella: da qui non si sposta né si elimina. I programmi si tolgono dalla pagina Programmi.",
        working: "Lavoro in corso…",
        cloud: "Nel cloud",
        link: "Collegamento",
        delete_title: "Spostare nel Cestino?",
        delete_text: "Puoi rimetterli a posto dal Cestino finché non lo svuoti. Se qualcosa è troppo grande per il Cestino, Windows te lo chiede prima di eliminarlo per sempre.",
        delete_yes: "Sposta nel Cestino",
        bad_name: "Windows non accetta questo nome.",
        failed: "Non riuscito",
        done: [
            "Copiato",
            "Spostato",
            "Nel Cestino",
            "Rinominato",
            "Cartella creata",
            "Collegamento creato",
        ],
    },
    network: Network {
        subtitle: [
            "Controlla quanto è veloce e stabile la tua connessione, e cosa puoi fare per migliorarla.",
            "Misura latenza, velocità, stabilità e DNS in circa mezzo minuto, poi ti dice cosa migliorare.",
            "Ping ICMP a riposo e sotto carico verso 1.1.1.1, sei connessioni in parallelo verso speed.cloudflare.com (HTTPS in download, HTTP in upload), query DNS di tipo A sulla porta UDP 53.",
        ],
        consent_title: "Rete: usare Internet per il test?",
        consent: "Quando premi \"Avvia il test\", l'app scambia dati finti con il server di prova di Cloudflare (speed.cloudflare.com e 1.1.1.1) e chiede l'indirizzo di quattro siti noti ai DNS che usi e a Cloudflare, Google, Quad9, OpenDNS e AdGuard. Ricevono l'indirizzo IP del PC e queste richieste, nient'altro. Un test usa al massimo circa 600 MB. Si toglie da Impostazioni › Permessi.",
        mediums: ["Cavo", "Wi-Fi", "Altra connessione"],
        offline: "Nessuna connessione a Internet trovata.",
        gateway: "Router",
        dns: "DNS",
        start: "Avvia il test",
        again: "Ripeti il test",
        stop: "Ferma",
        data: "Dura circa mezzo minuto e usa al massimo circa 600 MB. Per un risultato giusto, ferma download, giochi e video.",
        phases: [
            "Misuro la latenza…",
            "Provo il download…",
            "Provo l'upload…",
            "Confronto i DNS…",
        ],
        failed: "Il test non ha avuto risposte: controlla che il PC sia collegato a Internet.",
        names: [
            "Latenza",
            "Jitter",
            "Pacchetti persi",
            "Download",
            "Upload",
            "Bufferbloat",
        ],
        what: [
            [
                "Quanto ci mette la rete a rispondere. Più è bassa, più i giochi sono pronti.",
                "Il tempo di andata e ritorno di un messaggio. Sotto 30 ms è ottima per giocare.",
                "Mediana di 100 echo ICMP verso 1.1.1.1, a connessione libera.",
            ],
            [
                "Quanto la risposta cambia da un momento all'altro. Se è alto, giochi e chiamate vanno a scatti.",
                "La variazione della latenza tra un messaggio e il successivo. Sotto 5 ms è stabile.",
                "Media delle differenze assolute tra echo ICMP consecutivi.",
            ],
            [
                "Dati che non arrivano. Dovrebbe essere zero.",
                "I messaggi rimasti senza risposta. Anche l'1% si sente nei giochi e nelle chiamate.",
                "Quota di echo ICMP senza risposta entro 1000 ms.",
            ],
            [
                "Quanto in fretta ricevi: giochi da scaricare, video, pagine.",
                "La velocità con cui il PC riceve dati.",
                "Dati ricevuti su sei connessioni HTTPS, escluso il primo quarto della prova.",
            ],
            [
                "Quanto in fretta invii: dirette, foto, copie nel cloud.",
                "La velocità con cui il PC invia dati.",
                "Dati inviati su sei connessioni HTTPS, escluso il primo quarto della prova.",
            ],
            [
                "Quanto rallenta tutto quando qualcuno in casa scarica o carica.",
                "La latenza che si aggiunge mentre la connessione è occupata, con un voto da A+ a F.",
                "Mediana sotto carico meno mediana a riposo, la peggiore tra download e upload.",
            ],
        ],
        grades: ["Buono", "Discreto", "Da migliorare"],
        unknown: "Non misurabile",
        dns_title: "Il DNS più veloce",
        dns_text: [
            "Il DNS trova l'indirizzo dei siti. Uno veloce apre prima le pagine, ma non cambia download e giochi.",
            "Tempo medio di risposta dalla tua connessione. Un DNS veloce accelera l'apertura dei siti, non la velocità né la latenza nei giochi.",
            "Mediana di 12 query A su UDP 53, anche verso nomi già in cache. Differenze di pochi millisecondi non si notano.",
        ],
        in_use: "In uso",
        fastest: "Più veloce",
        local_dns: "Router o provider",
        no_answer: "Nessuna risposta",
        copy: "Copia indirizzo",
        windows_settings: "Impostazioni di rete di Windows",
        advice: "Consigli",
        tips: [
            (
                "Usa un cavo di rete",
                [
                    "Il Wi-Fi è meno stabile. Se puoi, collega il PC al router con un cavo.",
                    "Un cavo LAN toglie interferenze e sbalzi del Wi-Fi. Se non puoi, avvicinati al router e usa la rete a 5 o 6 GHz.",
                    "Il Wi-Fi è half-duplex e ritrasmette i frame persi: jitter e code crescono. Un cavo Cat 5e basta per 1 Gbit/s.",
                ],
            ),
            (
                "Controlla il router",
                [
                    "Il router risponde lentamente. Prova a spegnerlo, aspettare 30 secondi e riaccenderlo.",
                    "Il ritardo nasce già tra PC e router: riavvialo, aggiornalo e controlla cavo o segnale Wi-Fi.",
                    "Mediana oltre 10 ms o perdita oltre il 2% verso il gateway: il problema è nella rete locale, non nel provider.",
                ],
            ),
            (
                "Si perdono dati",
                [
                    "Una parte dei dati non arriva. Riavvia il router; se continua, chiama il tuo operatore.",
                    "Ripeti il test con un cavo. Se la perdita resta, segnala il problema al provider.",
                    "Perdita ICMP oltre l'1% verso 1.1.1.1. Confrontala con quella verso il gateway per capire il tratto colpevole.",
                ],
            ),
            (
                "Riduci il bufferbloat",
                [
                    "Quando qualcuno scarica, tutto rallenta. Nel router cerca la voce \"QoS\" e accendila.",
                    "Accendi QoS o SQM nel router e limita la velocità a circa il 90% di quella misurata. Evita grandi download mentre giochi.",
                    "Le code del router si riempiono: servono SQM con fq_codel o CAKE, con limiti al 85-95% della banda reale.",
                ],
            ),
            (
                "La latenza dipende dalla linea",
                [
                    "Il PC e il router vanno bene: il ritardo è della linea. Chiedi al tuo operatore se c'è di meglio, come la fibra.",
                    "Il router risponde subito, quindi il ritardo è dopo: tipo di linea o percorso del provider. La fibra ha la latenza più bassa.",
                    "Gateway rapido e RTT alto verso 1.1.1.1: accesso (FWA, satellite, FTTC) o instradamento del provider.",
                ],
            ),
            (
                "Il cavo limita la velocità",
                [
                    "Il cavo o la presa vanno piano. Prova un cavo di rete nuovo.",
                    "Il collegamento con il router è a 100 Mbit/s e il download lo riempie. Un cavo Cat 5e o migliore arriva a 1 Gbit/s.",
                    "Link negoziato a 100 Mbit/s o meno: di solito una coppia interrotta, un cavo Cat 5 o una porta Fast Ethernet.",
                ],
            ),
            (
                "Forse usi una VPN",
                [
                    "Se hai una VPN accesa, spegnila e ripeti il test.",
                    "La connessione non è un cavo né un Wi-Fi: una VPN o un telefono in mezzo aggiungono ritardo. Ripeti il test senza.",
                    "L'interfaccia verso Internet non è di tipo Ethernet o 802.11: tunnel VPN, PPP o rete mobile.",
                ],
            ),
            (
                "Cambia DNS",
                [
                    "C'è un DNS più veloce del tuo. Lo trovi in cima all'elenco qui sotto.",
                    "Nell'elenco qui sotto: in Pro premi Usa. In Base copia l'indirizzo e impostalo in Windows: Impostazioni di rete, la tua connessione, Assegnazione server DNS, Modifica, Manuale.",
                    "Impostalo per interfaccia o nel router. Alcuni DNS filtrano: Quad9 i siti dannosi, AdGuard anche la pubblicità.",
                ],
            ),
            (
                "La connessione va bene",
                [
                    "Non c'è niente da sistemare.",
                    "Nessun valore fuori posto. Ripeti il test la sera, quando la linea è più usata.",
                    "Tutti i valori sono entro le soglie. Una misura sola non descrive la linea: ripetila in orari diversi.",
                ],
            ),
        ],
        optimize: "Vai ai tweak di rete",
        optimize_text: "In Tweak trovi le regolazioni di Windows per la rete, che puoi annullare quando vuoi.",
        dns_card: "DNS",
        dns_hint: "Il DNS trova l'indirizzo dei siti. Avvia il test per vedere quale risponde prima.",
        dns_base: "Per cambiare DNS da qui passa alla modalità Pro. In alternativa copia l'indirizzo e scrivilo nelle impostazioni di Windows.",
        dns_other: "Qui l'app non può cambiare il DNS: la connessione in uso non è un cavo o un Wi-Fi, forse c'è una VPN.",
        use_it: "Usa",
        automatic: "Automatico (dal router)",
        before: "Rimetti quelli di prima",
        ask_title: "Usare il DNS di",
        ask_automatic: "Usare il DNS automatico?",
        services: [
            "Veloce, senza filtri.",
            "Senza filtri.",
            "Blocca i siti pericolosi conosciuti.",
            "Blocca i siti di truffa conosciuti.",
            "Blocca pubblicità e tracciamento; qualche sito può non funzionare bene.",
        ],
        traits: [
            "Blocca pubblicità e tracciamento",
            "Sicurezza: blocca i siti pericolosi conosciuti",
            "Privacy: dichiara di non conservare il tuo indirizzo IP completo",
            "Va bene per i giochi: di norma non blocca nessun sito, quindi giochi e launcher si collegano. Il ping in partita non cambia",
        ],
        trait_names: ["Senza pubblicità", "Sicurezza", "Privacy", "Giochi"],
        ask_text: "Il DNS cambia solo per la connessione in uso. Da quel momento questo servizio vede i nomi dei siti che apri, al posto di quello di adesso. Sulle reti di aziende, scuole e hotel alcuni siti interni o la pagina di accesso possono non aprirsi: in quel caso torna all'automatico. I DNS di adesso restano salvati e li rimetti da questa pagina.",
        ask_automatic_text: "La connessione in uso userà il DNS che le dà il router, di solito quello del tuo operatore. I DNS di adesso restano salvati e li rimetti da questa pagina.",
        ask_yes: "Cambia DNS",
        working: "Cambio il DNS…",
        done: "DNS cambiato",
        done_before: "DNS di prima rimessi",
        no_card: "La connessione in uso non è un cavo o un Wi-Fi: il DNS non è stato cambiato.",
        not_used: "Windows ha continuato a usare altri DNS, forse impostati solo per questa rete. È tornato tutto come prima: cambiali dalle impostazioni di rete di Windows.",
        elsewhere: "DNS cambiato",
    },
    drivers: Drivers {
        title: "Controllo dei driver",
        text: [
            "I driver fanno parlare Windows con i pezzi del PC. Qui vedi se ce ne sono di nuovi.",
            "Confronta i driver installati con quelli di Windows Update e, per le schede NVIDIA e AMD, con l'ultima versione del produttore. La ricerca può durare un minuto.",
            "Windows Update Agent (IsInstalled=0, Type='Driver') confrontato per hardware ID e data con i driver in uso; per ogni scheda NVIDIA il servizio di ricerca ufficiale (Game Ready WHQL e Studio), per ogni scheda AMD la sua pagina ufficiale (Adrenalin). Prima di installare, l'hardware ID della scheda si cerca nell'INF del pacchetto.",
        ],
        consent_title: "Driver: usare Internet per il controllo?",
        consent: "Quando premi \"Controlla i driver\", l'app chiede a Windows Update di cercare i driver per questo PC: Microsoft riceve gli identificativi dei componenti, come quando lo fa Windows. Se hai una scheda NVIDIA o AMD chiede al sito del produttore qual è l'ultima versione; \"Scarica e installa\" di AMD Software lo chiede solo ad AMD. Tutti ricevono l'indirizzo IP del PC. Niente si installa senza un altro tuo clic. Si toglie da Impostazioni › Permessi.",
        check: "Controlla i driver",
        checking: "Cerco i driver: può durare un minuto…",
        nothing: "Windows Update non ha driver più recenti di quelli installati.",
        check_failed: "Windows Update non ha risposto",
        installed: "Installato:",
        of: "del",
        basic: "Manca il driver del produttore: Windows usa quello di base, che mostra solo il desktop.",
        signed_by: "Attenzione: questo driver non è firmato dal suo produttore ma da",
        unknown_card: "Non trovo il driver di questa scheda sul sito di {maker}: usa la pagina ufficiale.",
        page: "Pagina ufficiale",
        download: "Scarica e installa",
        offers: "Da Windows Update",
        offers_text: [
            "Driver scelti da Microsoft e dai produttori. Se il PC va bene, non è obbligatorio installarli.",
            "Driver che i produttori pubblicano su Windows Update. Se tutto funziona, aggiornare non è obbligatorio.",
            "Proposte WHQL con data successiva al driver in uso, estensioni INF comprese. La classificazione dei driver (rank) resta a Windows.",
        ],
        generic: "Ora usa un driver generico di Windows",
        firmware: "Firmware",
        firmware_text: "È il programma interno del PC o di un dispositivo. Se l'aggiornamento si interrompe può non accendersi più: AFLA TWEAKS non lo installa. Fallo da Windows Update, con il portatile collegato alla corrente.",
        windows_update: "Apri Windows Update",
        install: "Installa",
        install_all: "Installa tutti",
        pro: "Per installare da qui passa alla modalità Pro, oppure usa Windows Update.",
        inspector_text: [
            "Programma gratuito di un altro autore, per esperti: cambia le impostazioni nascoste del driver NVIDIA, gioco per gioco. Se non sai cosa fa un'impostazione, lasciala com'è. Windows chiede il permesso ogni volta che lo apri.",
            "Programma gratuito di un altro autore, per esperti: le impostazioni del driver che NVIDIA non mostra, gioco per gioco. Prima di cambiare qualcosa esporta il profilo. Windows chiede il permesso ogni volta che lo apri.",
            "Modifica il database dei profili del driver con la NVIDIA Driver Settings API. Codice aperto (MIT), pacchetto WinGet Orbmu2k.nvidiaProfileInspector: WinGet controlla lo SHA-256 del file. Serve l'amministratore a ogni avvio. I profili si esportano e si importano come file .nip. Si aggiorna e si toglie da Programmi › Installati.",
        ],
        inspector_page: "Pagina del progetto",
        inspector_open: "Apri",
        inspector_failed: "NVIDIA Profile Inspector non si è aperto",
        inspector_folder: "Cartella:",
        inspector_default: "quella di WinGet, nel tuo profilo di Windows",
        inspector_change: "Scegli la cartella",
        inspector_refused: "Non puoi scrivere nella cartella scelta senza l'amministratore: scegline un'altra.",
        ask_updates: "Installare questi driver?",
        ask_updates_text: "Windows li scarica da Windows Update e li installa. Lo schermo, l'audio o la rete possono interrompersi per qualche secondo. Prima l'app crea il punto di ripristino del giorno, se Protezione sistema è accesa. Per tornare indietro: Gestione dispositivi › Proprietà del dispositivo › Driver › Ripristina driver.",
        ask_maker: "Installare il driver {maker}?",
        ask_maker_text: "L'app scarica il driver dal sito di {maker}, controlla la firma e che sia per la tua scheda, poi installa da sola le parti che scegli qui. Quelle già installate restano. Il file scaricato si elimina solo quando il driver è installato.\n\nDurante l'installazione lo schermo può sfarfallare o diventare nero per qualche secondo: è normale, non spegnere il PC. Chiudi prima i giochi. Servono 10 GB liberi. L'installazione automatica è sperimentale: non è ancora stata provata su un PC reale.",
        working: "Installo i driver: può durare qualche minuto. Non spegnere il PC.",
        downloading: "Scarico il driver da {maker}:",
        installer_open: "Installo il driver {maker}: lo schermo può sfarfallare o diventare nero. Non spegnere il PC.",
        done: "Driver installati",
        done_maker: "Driver {maker} {version} installato. Riavvia il PC per finire.",
        reboot: "Riavvia il PC per finire.",
        failed: "Non riuscito",
        elsewhere: "Installazione di driver",
        clean_button: "Installazione pulita",
        ask_clean: "Installazione pulita del driver {maker}",
        ask_clean_text: "Serve solo se il driver dà problemi. L'app scarica e controlla il driver nuovo, copia quello attuale, poi riavvia il PC in modalità provvisoria. Lì, dopo una tua conferma, toglie il driver {maker}. Quando torni in Windows normale, l'app ti chiede quali parti vuoi, telemetria compresa, e le installa da sola.\n\nLo schermo può sfarfallare o diventare nero per qualche secondo: è normale. Le cache degli shader si svuotano: al primo avvio i giochi le ricompilano, quindi possono caricare più lentamente e andare a scatti per qualche minuto. Le impostazioni della scheda tornano quelle di fabbrica.\n\nQuesta funzione è sperimentale: non è ancora stata provata su un PC reale. Servono 15 GB liberi. Per ora non si riavvia niente.",
        prepare: "Prepara",
        unpacking: "Apro e controllo il pacchetto di {maker}: può durare qualche minuto…",
        backing_up: "Copio il driver attuale…",
        version: "Versione",
        studio: "Studio",
        settings_changed: "Con il driver hai cambiato alcune sue impostazioni.",
        settings_undo: "Rimettile com'erano",
        settings_undoing: "Rimetto le impostazioni del driver com'erano…",
        settings_undone: "Impostazioni del driver rimesse com'erano. Riavvia il PC per finire.",
        ask_restart: "Riavviare in modalità provvisoria?",
        ask_restart_text: "È tutto pronto. Salva il lavoro e chiudi i programmi: il PC si riavvia tra 5 secondi. Nella modalità provvisoria lo schermo ha una risoluzione bassa, manca Internet e il PIN può non funzionare: tieni pronta la password del tuo account. Se qualcosa va storto, basta un altro riavvio per tornare a Windows normale.",
        bitlocker_on: "Questo disco è protetto da BitLocker. La protezione resta sospesa per due riavvii, poi torna da sola: nel frattempo chi ha in mano il PC potrebbe leggere il disco. Tieni a portata la chiave di ripristino (account.microsoft.com/devices/recoverykey).",
        restart_now: "Riavvia ora",
        restarting: "Il PC si riavvia tra pochi secondi…",
        clean: afla_system::clean_driver::Texts {
            remove: "Togliere ora il driver {maker}?\n\nCon Sì l'app elimina il driver e svuota le cache degli shader: i giochi le ricompilano al primo avvio. Può durare qualche minuto e lo schermo può sfarfallare o diventare nero per qualche secondo.\nCon No non cambia niente e il PC torna a Windows normale.",
            removing: "Tolgo il pacchetto",
            caches: "Svuoto le cache degli shader…",
            not_removed: "Windows non ha lasciato togliere il driver: non è cambiato niente.\n\nRiavviare ora in Windows normale?",
            unchanged: "Non è cambiato niente.\n\nRiavviare ora in Windows normale?",
            restart: "Il vecchio driver è stato tolto.\n\nRiavviare ora in Windows normale? Dopo l'accesso AFLA TWEAKS si apre da solo e ti chiede cosa installare.",
            still_safe: "Windows è ancora in modalità provvisoria: il driver si installa in Windows normale.\n\nRiavviare ora?",
            no_safe_mode: "Windows non è partito in modalità provvisoria: il driver non è stato toccato. Puoi riprovare da AFLA TWEAKS, pagina Driver.",
            no_window: "La finestra per scegliere cosa installare non si apre.\n\nInstallare solo il driver {maker}, senza telemetria? Con Sì accetti la licenza di {maker}. Lo schermo può sfarfallare o diventare nero per qualche secondo; alla fine compare un avviso.\nCon No la domanda torna al prossimo accesso.",
            done: "Il driver {maker} è installato. Riavvia il PC per finire.\n\nAl primo avvio i giochi ricompilano le cache degli shader e possono andare a scatti per qualche minuto.",
            missed: "Non installati:",
            not_installed: "Il driver {maker} non è stato installato. Lo schermo funziona con il driver di base di Windows. La domanda torna al prossimo accesso; oppure scarica il driver dal sito di {maker}.",
            backup: "Una copia del driver precedente è nella cartella \"AFLA TWEAKS Ripristino\\Driver\\backup\" del disco di Windows.",
        },
    },
};

static EN: Tools = Tools {
    services: Services {
        subtitle: [
            "The programs that work silently, without a window. Click one to learn what it does and to change it.",
            "Every service on this PC, from Windows and from programs. Click one for its details, to start or stop it and to choose when it starts.",
            "Win32 services read from the Service Control Manager (EnumServicesStatusEx), drivers left out. Per-user services show once, with the state of your copy.",
        ],
        search: "Search by name or description",
        reading: "Reading the services…",
        empty: "No service matches these filters.",
        owners: ["All", "From Windows", "From other programs"],
        states: ["All", "Running", "Stopped", "Changed by you"],
        any_start: "Any startup",
        starts: ["Automatic", "Automatic, delayed", "Manual", "Disabled"],
        columns: ["NAME", "STATUS", "STARTUP", "SOURCE"],
        running: "Running",
        stopped: "Stopped",
        changed: "Changed",
        essential: "Essential",
        source_windows: "Description written inside Windows, file made by:",
        source_other: "Description registered in Windows by the program, file made by:",
        no_description: "Windows has no description for this service.",
        key_name: "Service name",
        command: "Program",
        account: "Account",
        needs: "Needs",
        needed_by: "Needed by",
        start_title: "When it starts",
        start_text: [
            "Automatic: starts with the PC. Delayed: starts shortly after. Manual: starts only when needed. Disabled: never starts.",
            "Automatic: starts with Windows. Delayed: starts a couple of minutes later, so startup is lighter. Manual: Windows or a program starts it when needed. Disabled: it can't start.",
            "The service's Start and DelayedAutostart values, written with ChangeServiceConfig: 2 automatic (delayed with DelayedAutostart = 1), 3 on demand or by trigger, 4 disabled.",
        ],
        apply: "Apply",
        restore: "Put the original back",
        original: "Before your change:",
        start_now: "Start now",
        stop_now: "Stop now",
        stop_yes: "Yes, stop it",
        stops_too: "The services that need it stop too:",
        essential_warning: "Windows needs this service. If you stop or disable it, the PC can lose its network, its protection or sign-in, or may no longer start. Go on only if you know how to go back with the emergency kit.",
        essential_yes: "I understand, continue",
        undo_text: [
            "The app remembers how it was: you can put it back from here whenever you like.",
            "Before changing the startup, the app makes the day's restore point and saves the original in the emergency kit. Starting or stopping lasts until the next restart.",
            "Before writing: SRSetRestorePoint (one a day, if System Protection is on) and the Start/DelayedAutostart values in the kit's valori.json and ripristina.cmd. Start and stop use StartService and ControlService and don't change the configuration.",
        ],
        done_start: "Startup changed",
        done_restore: "Original startup put back",
        done_run: "Service started",
        done_stop: "Service stopped",
        no_point: "without a restore point: System Protection is off",
        working: "Working…",
    },
    repairs: Repairs {
        subtitle: [
            "Something not working? Pick the problem and press Repair.",
            "Windows' repairs, one at a time. Before those that change the system, the app makes the day's restore point.",
            "Windows' own tools, run by the resident process as administrator, with no windows. SRSetRestorePoint once a day before SFC, DISM, WMI, hosts, TCP/IP and network cards.",
        ],
        groups: ["Windows", "Network", "Devices"],
        all: [
            RepairText {
                title: "Windows files (SFC)",
                what: [
                    "Checks whether Windows' files are damaged and fixes them. It takes up to half an hour.",
                    "Compares system files with their original copies and puts damaged ones right. It takes 5 to 30 minutes.",
                    "sfc /scannow. The result comes from the [SR] lines of CBS.log, not from translated text.",
                ],
                warning: None,
            },
            RepairText {
                title: "Windows image (DISM)",
                what: [
                    "Repairs the stock of good files Windows uses to fix itself. It needs the Internet.",
                    "Repairs the store SFC takes the original copies from, downloading what is missing from Windows Update. Use it before SFC if SFC can't repair everything.",
                    "Dism /Online /Cleanup-Image /RestoreHealth /NoRestart /English. Source: Windows Update or the one set by policy. Code 3010: a restart is needed.",
                ],
                warning: None,
            },
            RepairText {
                title: "WMI",
                what: [
                    "Fixes the archive where Windows keeps information about the PC. It helps if programs can't read the components.",
                    "Checks the archive of system information and, if it is damaged, builds it again keeping the data it can read.",
                    "winmgmt /salvagerepository: checks consistency and rebuilds only if needed, merging the readable content. Never /resetrepository, which would drop the classes programs registered.",
                ],
                warning: None,
            },
            RepairText {
                title: "Microsoft Defender",
                what: [
                    "Downloads again what Windows' antivirus uses to recognize viruses.",
                    "Removes virus definitions that arrived incomplete and downloads the current ones from Microsoft. Your settings stay. It doesn't work if you use another antivirus.",
                    "MpCmdRun -RemoveDefinitions -DynamicSignatures, then -SignatureUpdate. Exclusions and policies don't change. If WinDefend is passive or off, the command fails.",
                ],
                warning: None,
            },
            RepairText {
                title: "Windows Search",
                what: [
                    "Makes again the list of files Windows searches in. Your files don't change.",
                    "Builds the search index again from scratch. Until it finishes, even for a few hours, search may not find everything.",
                    "Stops WSearch, writes SetupCompletedSuccessfully = 0 in HKLM\\SOFTWARE\\Microsoft\\Windows Search and starts it again: the index is rebuilt. If the service was disabled it goes back to automatic delayed, with the original in the kit.",
                ],
                warning: None,
            },
            RepairText {
                title: "Icon cache",
                what: [
                    "For white or wrong icons: Windows draws them again.",
                    "Deletes the icons Windows has stored; it makes them again by itself.",
                    "Closes Explorer, deletes your account's IconCache.db and iconcache_*.db, then starts it again.",
                ],
                warning: Some(
                    "The desktop and the taskbar disappear for a few seconds and open folders close.",
                ),
            },
            RepairText {
                title: "Microsoft Store",
                what: [
                    "Makes the Store like new. Installed apps stay.",
                    "Deletes the Microsoft Store app's data, like Windows' own Reset button. Apps installed from the Store stay.",
                    "Reset-AppxPackage on Microsoft.WindowsStore for your account.",
                ],
                warning: Some(
                    "The Store closes and loses its settings: it may ask you to sign in again. This can't be undone.",
                ),
            },
            RepairText {
                title: "Address memory (DNS)",
                what: [
                    "For sites that don't open: Windows forgets old addresses and asks for them again.",
                    "Clears the site addresses Windows has stored; it asks the DNS server for them again.",
                    "ipconfig /flushdns: clears the DNS client cache. The configured DNS servers don't change.",
                ],
                warning: None,
            },
            RepairText {
                title: "Hosts file",
                what: [
                    "Removes blocks and addresses added by hand or by programs. The app keeps a copy.",
                    "Makes the hosts file as in a freshly installed Windows. If it had addresses, a copy goes in the emergency kit's folder and you can put it back from here.",
                    "Writes %windir%\\System32\\drivers\\etc\\hosts again with the original text and clears the DNS cache. Copy in hosts-<unix time>.txt in the kit's folder.",
                ],
                warning: Some(
                    "Blocked sites and addresses written in the hosts file, by you or by a program, no longer apply.",
                ),
            },
            RepairText {
                title: "TCP/IP",
                what: [
                    "Makes Windows' Internet rules like new. It needs a restart.",
                    "Resets the TCP/IP and Winsock settings, often damaged by VPNs and antivirus programs. It needs a restart.",
                    "netsh interface ipv4 reset, ipv6 reset and winsock reset. First, netsh interface dump goes in rete-<unix time>.txt in the kit's folder: put it back with netsh -f <file>.",
                ],
                warning: Some(
                    "IP addresses and DNS servers set by hand are lost: the app saves a copy in the emergency kit's folder. VPNs and antivirus programs may need to be reinstalled.",
                ),
            },
            RepairText {
                title: "Network cards",
                what: [
                    "Removes every network card: Windows finds them again by itself at restart. It is the last thing to try.",
                    "Removes every network card; Windows installs them again at restart. Try it last, after TCP/IP.",
                    "netcfg -d: removes every network device and its bindings. First, netsh interface dump goes in rete-<unix time>.txt in the kit's folder.",
                ],
                warning: Some(
                    "The connection stops until you restart the PC. Addresses set by hand, virtual networks and VPNs must be set up again. Have your Wi-Fi password ready: Windows may ask for it again.",
                ),
            },
            RepairText {
                title: "Print queue",
                what: [
                    "For stuck prints: clears the queue and gets printing going again.",
                    "Stops the print service, removes the documents in the queue and starts it again.",
                    "Restarts Spooler and deletes the .spl and .shd files in System32\\spool\\PRINTERS. If the service was disabled it goes back to automatic, with the original in the kit.",
                ],
                warning: Some(
                    "The documents waiting to print are removed from the queue: you will have to print them again.",
                ),
            },
            RepairText {
                title: "Bluetooth",
                what: [
                    "Turns Bluetooth off and on again. Paired devices stay.",
                    "Restarts the Bluetooth service and the adapter. Pairings stay.",
                    "Restarts bthserv and the services that need it, then pnputil /restart-device /class Bluetooth. If the service was disabled it goes back to manual, with the original in the kit.",
                ],
                warning: Some(
                    "Bluetooth mice, keyboards and headsets disconnect for a few seconds.",
                ),
            },
            RepairText {
                title: "Audio",
                what: [
                    "For when you can't hear anything: gets Windows' sounds going again.",
                    "Restarts Windows' audio services. Sound stops for a moment and some programs must be opened again.",
                    "Restarts AudioEndpointBuilder and Audiosrv. If they were disabled they go back to automatic, with the original in the kit.",
                ],
                warning: None,
            },
        ],
        go: "Repair",
        yes: "Yes, repair",
        running: "Working…",
        running_long: "Working… it can take half an hour. You can use the PC, but don't turn it off.",
        wait: "Wait for the current repair to finish.",
        undo_hosts: "Put the previous file back",
        outcomes: [
            "Repair completed",
            "Checked: everything was fine",
            "Found and repaired",
            "Something is still damaged",
        ],
        sfc_next: "Run the Windows image repair (DISM), then this one again.",
        undone: "Previous file put back",
        failed: "Failed",
        restart: "Restart the PC to finish.",
        elsewhere: "Repair",
    },
    storage: Storage {
        subtitle: [
            "See what takes up space. Double-click to enter a folder or open a file, right-click for everything else.",
            "The size of every folder and file, measured in a few seconds. Double-click to open, right-click for the actions, + for another tab.",
            "Parallel reading with FindFirstFileExW, without opening files. Logical sizes: links are not followed, OneDrive files only in the cloud count as zero, hard links (WinSxS) count once per name.",
        ],
        columns: ["NAME", "SIZE", "MODIFIED"],
        free_of: ["free of", "Drive"],
        measuring: "Measuring…",
        measured: ["files measured in", "s"],
        denied: "folders Windows doesn't let you read",
        reading: "Reading the folder…",
        empty: "This folder is empty.",
        unreadable: "I can't read this folder",
        refresh: "Measure again",
        up: "Parent folder",
        open: "Open",
        open_admin: "Run as administrator",
        new_tab: "Open in a new tab",
        close_tab: "Close the tab",
        write_path: "Write the path (Ctrl + L)",
        path_missing: "Path not found",
        copy_path: "Copy as path",
        select_all: "Select all",
        properties: "Properties",
        make_shortcut: "Create shortcut",
        shortcut_name: "shortcut",
        items: ["item", "items"],
        keys: ["Enter", "Del", "Shift"],
        show: "Show in File Explorer",
        copy: "Copy",
        cut: "Cut",
        paste: "Paste",
        rename: "Rename",
        delete: "Delete",
        new_folder: "New folder",
        selected: "Selected",
        kept: "Windows, programs or your account use this folder: it can't be moved or deleted from here. Programs are removed from the Programs page.",
        working: "Working…",
        cloud: "In the cloud",
        link: "Link",
        delete_title: "Move to the Recycle Bin?",
        delete_text: "You can put them back from the Recycle Bin until you empty it. If something is too big for the Recycle Bin, Windows asks before deleting it for good.",
        delete_yes: "Move to the Recycle Bin",
        bad_name: "Windows doesn't accept this name.",
        failed: "Failed",
        done: [
            "Copied",
            "Moved",
            "In the Recycle Bin",
            "Renamed",
            "Folder made",
            "Shortcut created",
        ],
    },
    network: Network {
        subtitle: [
            "Check how fast and steady your connection is, and what you can do to improve it.",
            "Measures delay, speed, steadiness and DNS in about half a minute, then tells you what to improve.",
            "ICMP pings at rest and under load to 1.1.1.1, six parallel connections to speed.cloudflare.com (HTTPS for the download, HTTP for the upload), type A DNS queries on UDP port 53.",
        ],
        consent_title: "Network: use the Internet for the test?",
        consent: "When you press \"Start the test\", the app exchanges made-up data with Cloudflare's test server (speed.cloudflare.com and 1.1.1.1) and asks the address of four well-known sites to the DNS you use and to Cloudflare, Google, Quad9, OpenDNS and AdGuard. They receive your PC's IP address and these requests, nothing else. A test uses at most about 600 MB. Take it back in Settings › Permissions.",
        mediums: ["Cable", "Wi-Fi", "Other connection"],
        offline: "No Internet connection found.",
        gateway: "Router",
        dns: "DNS",
        start: "Start the test",
        again: "Test again",
        stop: "Stop",
        data: "It takes about half a minute and uses at most about 600 MB. For a fair result, stop downloads, games and videos.",
        phases: [
            "Measuring the delay…",
            "Trying the download…",
            "Trying the upload…",
            "Comparing DNS servers…",
        ],
        failed: "The test got no answers: check that the PC is connected to the Internet.",
        names: [
            "Latency",
            "Jitter",
            "Lost packets",
            "Download",
            "Upload",
            "Bufferbloat",
        ],
        what: [
            [
                "How long the network takes to answer. The lower it is, the snappier games feel.",
                "The round trip of a message. Under 30 ms is great for gaming.",
                "Median of 100 ICMP echoes to 1.1.1.1 with the connection idle.",
            ],
            [
                "How much the answer changes from one moment to the next. When high, games and calls stutter.",
                "How much latency varies between one message and the next. Under 5 ms is steady.",
                "Mean absolute difference between consecutive ICMP echoes.",
            ],
            [
                "Data that doesn't arrive. It should be zero.",
                "Messages left without an answer. Even 1% is felt in games and calls.",
                "Share of ICMP echoes without a reply within 1000 ms.",
            ],
            [
                "How quickly you receive: game downloads, videos, pages.",
                "The speed at which the PC receives data.",
                "Data received over six HTTPS connections, without the first quarter of the run.",
            ],
            [
                "How quickly you send: live streams, photos, cloud copies.",
                "The speed at which the PC sends data.",
                "Data sent over six HTTPS connections, without the first quarter of the run.",
            ],
            [
                "How much everything slows down when someone at home downloads or uploads.",
                "The latency added while the connection is busy, with a grade from A+ to F.",
                "Median under load minus median at rest, the worse of download and upload.",
            ],
        ],
        grades: ["Good", "Fair", "To improve"],
        unknown: "Can't be measured",
        dns_title: "The fastest DNS",
        dns_text: [
            "DNS finds the address of sites. A fast one opens pages sooner, but doesn't change downloads and games.",
            "Typical answer time from your connection. A fast DNS speeds up opening sites, not the speed nor the latency in games.",
            "Median of 12 type A queries over UDP 53, names already cached included. A few milliseconds make no visible difference.",
        ],
        in_use: "In use",
        fastest: "Fastest",
        local_dns: "Router or provider",
        no_answer: "No answer",
        copy: "Copy address",
        windows_settings: "Windows network settings",
        advice: "Advice",
        tips: [
            (
                "Use a network cable",
                [
                    "Wi-Fi is less steady. If you can, connect the PC to the router with a cable.",
                    "A LAN cable removes Wi-Fi interference and spikes. If you can't, move closer to the router and use the 5 or 6 GHz network.",
                    "Wi-Fi is half-duplex and resends lost frames, so jitter and queues grow. A Cat 5e cable is enough for 1 Gbit/s.",
                ],
            ),
            (
                "Check the router",
                [
                    "The router answers slowly. Try turning it off, waiting 30 seconds and turning it on again.",
                    "The delay already starts between the PC and the router: restart it, update it and check the cable or Wi-Fi signal.",
                    "Median over 10 ms or loss over 2% to the gateway: the problem is in the local network, not at the provider.",
                ],
            ),
            (
                "Data is getting lost",
                [
                    "Part of the data doesn't arrive. Restart the router; if it goes on, call your provider.",
                    "Test again with a cable. If the loss stays, report it to your provider.",
                    "ICMP loss over 1% to 1.1.1.1. Compare it with the loss to the gateway to find the stretch at fault.",
                ],
            ),
            (
                "Reduce bufferbloat",
                [
                    "When someone downloads, everything slows down. Look for \"QoS\" in the router and turn it on.",
                    "Turn on QoS or SQM in the router and cap the speed at about 90% of the one measured. Avoid big downloads while gaming.",
                    "The router's queues fill up: you need SQM with fq_codel or CAKE, capped at 85-95% of the real bandwidth.",
                ],
            ),
            (
                "The latency comes from the line",
                [
                    "The PC and the router are fine: the delay is on the line. Ask your provider for something better, such as fiber.",
                    "The router answers at once, so the delay comes after it: the kind of line or the provider's route. Fiber has the lowest latency.",
                    "Quick gateway and high RTT to 1.1.1.1: access technology (fixed wireless, satellite, FTTC) or provider routing.",
                ],
            ),
            (
                "The cable limits the speed",
                [
                    "The cable or the socket is slow. Try a new network cable.",
                    "The link to the router runs at 100 Mbit/s and the download fills it. A Cat 5e cable or better reaches 1 Gbit/s.",
                    "Link negotiated at 100 Mbit/s or less: usually a broken pair, a Cat 5 cable or a Fast Ethernet port.",
                ],
            ),
            (
                "You may be using a VPN",
                [
                    "If you have a VPN on, turn it off and test again.",
                    "The connection is neither a cable nor Wi-Fi: a VPN or a phone in between adds delay. Test again without it.",
                    "The interface to the Internet is not Ethernet or 802.11: a VPN tunnel, PPP or mobile network.",
                ],
            ),
            (
                "Change DNS",
                [
                    "There is a DNS faster than yours. It is at the top of the list below.",
                    "In the list below: in Pro press Use. In Base copy the address and set it in Windows: network settings, your connection, DNS server assignment, Edit, Manual.",
                    "Set it per interface or in the router. Some filter: Quad9 malicious sites, AdGuard ads too.",
                ],
            ),
            (
                "The connection is fine",
                [
                    "There is nothing to fix.",
                    "No value is out of place. Test again in the evening, when the line is busier.",
                    "Every value is within its threshold. One measurement doesn't describe a line: repeat it at different times.",
                ],
            ),
        ],
        optimize: "Go to the network tweaks",
        optimize_text: "In Tweaks you find Windows' settings for the network, which you can undo whenever you want.",
        dns_card: "DNS",
        dns_hint: "DNS finds the address of sites. Start the test to see which one answers first.",
        dns_base: "To change DNS from here switch to Pro mode. Otherwise copy the address and type it in Windows' settings.",
        dns_other: "The app can't change the DNS here: the connection in use is neither a cable nor Wi-Fi, maybe there is a VPN.",
        use_it: "Use",
        automatic: "Automatic (from the router)",
        before: "Put the previous ones back",
        ask_title: "Use the DNS of",
        ask_automatic: "Use the automatic DNS?",
        services: [
            "Fast, no filters.",
            "No filters.",
            "Blocks known dangerous sites.",
            "Blocks known scam sites.",
            "Blocks ads and tracking; some sites may not work well.",
        ],
        traits: [
            "Blocks ads and tracking",
            "Security: blocks known dangerous sites",
            "Privacy: states it doesn't keep your full IP address",
            "Fine for games: it normally blocks no site, so games and launchers connect. The ping in a match doesn't change",
        ],
        trait_names: ["No ads", "Security", "Privacy", "Games"],
        ask_text: "The DNS changes only for the connection in use. From then on this service sees the names of the sites you open, in place of the current one. On company, school and hotel networks some internal sites or the sign-in page may not open: in that case go back to automatic. The current DNS servers stay saved and you put them back from this page.",
        ask_automatic_text: "The connection in use will use the DNS its router gives, usually your provider's. The current DNS servers stay saved and you put them back from this page.",
        ask_yes: "Change DNS",
        working: "Changing the DNS…",
        done: "DNS changed",
        done_before: "Previous DNS servers put back",
        no_card: "The connection in use is neither a cable nor Wi-Fi: the DNS was not changed.",
        not_used: "Windows went on using other DNS servers, maybe set for this network only. Everything is back as it was: change them in Windows' network settings.",
        elsewhere: "DNS changed",
    },
    drivers: Drivers {
        title: "Driver check",
        text: [
            "Drivers let Windows talk to the parts of the PC. Here you see whether there are new ones.",
            "Compares the installed drivers with Windows Update's and, for NVIDIA and AMD cards, with the maker's latest version. The search can take a minute.",
            "Windows Update Agent (IsInstalled=0, Type='Driver') matched by hardware ID and date with the drivers in use; for each NVIDIA card the official lookup service (WHQL Game Ready and Studio), for each AMD card its official page (Adrenalin). Before installing, the card's hardware ID is looked up in the package's INF.",
        ],
        consent_title: "Drivers: use the Internet to check?",
        consent: "When you press \"Check the drivers\", the app asks Windows Update to look for this PC's drivers: Microsoft receives the identifiers of the components, as when Windows does it. If you have an NVIDIA or AMD card it asks the maker's site which version is the latest; \"Download and install\" for AMD Software asks AMD only. All of them receive the PC's IP address. Nothing is installed without another click of yours. Take it back in Settings › Permissions.",
        check: "Check the drivers",
        checking: "Looking for drivers: it can take a minute…",
        nothing: "Windows Update has no drivers newer than the installed ones.",
        check_failed: "Windows Update didn't answer",
        installed: "Installed:",
        of: "of",
        basic: "The maker's driver is missing: Windows uses its basic one, which only shows the desktop.",
        signed_by: "Careful: this driver is not signed by its maker but by",
        unknown_card: "I can't find this card's driver on {maker}'s site: use the official page.",
        page: "Official page",
        download: "Download and install",
        offers: "From Windows Update",
        offers_text: [
            "Drivers picked by Microsoft and the makers. If the PC works well, you don't have to install them.",
            "Drivers the makers publish on Windows Update. If everything works, updating is not required.",
            "WHQL offers dated after the driver in use, INF extensions included. Driver ranking stays up to Windows.",
        ],
        generic: "It now uses a generic Windows driver",
        firmware: "Firmware",
        firmware_text: "It is the inner program of the PC or of a device. If the update is interrupted it may not turn on again: AFLA TWEAKS doesn't install it. Do it from Windows Update, with the laptop plugged in.",
        windows_update: "Open Windows Update",
        install: "Install",
        install_all: "Install all",
        pro: "To install from here switch to Pro mode, or use Windows Update.",
        inspector_text: [
            "A free program by another author, for experts: it changes the hidden settings of the NVIDIA driver, game by game. If you don't know what a setting does, leave it as it is. Windows asks for permission each time you open it.",
            "A free program by another author, for experts: the driver settings NVIDIA doesn't show, game by game. Export the profile before you change anything. Windows asks for permission each time you open it.",
            "Edits the driver's profile database through the NVIDIA Driver Settings API. Open source (MIT), WinGet package Orbmu2k.nvidiaProfileInspector: WinGet checks the file's SHA-256. It needs the administrator at every start. Profiles are exported and imported as .nip files. Update or remove it in Programs › Installed.",
        ],
        inspector_page: "Project page",
        inspector_open: "Open",
        inspector_failed: "NVIDIA Profile Inspector didn't open",
        inspector_folder: "Folder:",
        inspector_default: "WinGet's own, in your Windows profile",
        inspector_change: "Choose the folder",
        inspector_refused: "You can't write in the chosen folder without the administrator: pick another one.",
        ask_updates: "Install these drivers?",
        ask_updates_text: "Windows downloads them from Windows Update and installs them. The screen, the sound or the network may stop for a few seconds. First the app makes the day's restore point, if System Protection is on. To go back: Device Manager › the device's Properties › Driver › Roll Back Driver.",
        ask_maker: "Install the {maker} driver?",
        ask_maker_text: "The app downloads the driver from {maker}'s site, checks its signature and that it is for your card, then installs the parts you pick here by itself. Those already installed stay. The downloaded file is deleted only once the driver is installed.\n\nDuring the installation the screen may flicker or go black for a few seconds: it is normal, don't turn off the PC. Close your games first. It needs 10 GB of free space. The automatic installation is experimental: it has not been tried on a real PC yet.",
        working: "Installing the drivers: it can take a few minutes. Don't turn off the PC.",
        downloading: "Downloading the driver from {maker}:",
        installer_open: "Installing the {maker} driver: the screen may flicker or go black. Don't turn off the PC.",
        done: "Drivers installed",
        done_maker: "{maker} driver {version} installed. Restart the PC to finish.",
        reboot: "Restart the PC to finish.",
        failed: "Failed",
        elsewhere: "Driver installation",
        clean_button: "Clean installation",
        ask_clean: "Clean installation of the {maker} driver",
        ask_clean_text: "Only needed if the driver gives problems. The app downloads and checks the new driver, copies the current one, then restarts the PC in safe mode. There, after you confirm, it removes the {maker} driver. Back in normal Windows, the app asks which parts you want, telemetry included, and installs them by itself.\n\nThe screen may flicker or go black for a few seconds: it is normal. The shader caches are emptied: games compile them again the first time, so they may load more slowly and stutter for a few minutes. The card's settings go back to the factory ones.\n\nThis feature is experimental: it has not been tried on a real PC yet. It needs 15 GB of free space. Nothing restarts for now.",
        prepare: "Get ready",
        unpacking: "Opening and checking {maker}'s package: it can take a few minutes…",
        backing_up: "Copying the current driver…",
        version: "Version",
        studio: "Studio",
        settings_changed: "You changed some of the driver's settings along with it.",
        settings_undo: "Put them back",
        settings_undoing: "Putting the driver's settings back…",
        settings_undone: "Driver settings back as they were. Restart the PC to finish.",
        ask_restart: "Restart in safe mode?",
        ask_restart_text: "Everything is ready. Save your work and close your programs: the PC restarts in 5 seconds. In safe mode the screen has a low resolution, there is no Internet and the PIN may not work: have your account's password at hand. If something goes wrong, one more restart brings back normal Windows.",
        bitlocker_on: "BitLocker protects this drive. The protection is suspended for two restarts, then comes back by itself: meanwhile whoever holds the PC could read the drive. Keep the recovery key at hand (account.microsoft.com/devices/recoverykey).",
        restart_now: "Restart now",
        restarting: "The PC restarts in a few seconds…",
        clean: afla_system::clean_driver::Texts {
            remove: "Remove the {maker} driver now?\n\nWith Yes the app deletes the driver and empties the shader caches: games compile them again the first time. It can take a few minutes and the screen may flicker or go black for a few seconds.\nWith No nothing changes and the PC goes back to normal Windows.",
            removing: "Removing the package",
            caches: "Emptying the shader caches…",
            not_removed: "Windows didn't let the driver be removed: nothing changed.\n\nRestart in normal Windows now?",
            unchanged: "Nothing changed.\n\nRestart in normal Windows now?",
            restart: "The old driver is gone.\n\nRestart in normal Windows now? After you sign in, AFLA TWEAKS opens by itself and asks what to install.",
            still_safe: "Windows is still in safe mode: the driver is installed in normal Windows.\n\nRestart now?",
            no_safe_mode: "Windows didn't start in safe mode: the driver was not touched. You can try again from AFLA TWEAKS, Drivers page.",
            no_window: "The window to choose what to install doesn't open.\n\nInstall only the {maker} driver, without telemetry? With Yes you accept {maker}'s license. The screen may flicker or go black for a few seconds; a message appears at the end.\nWith No the question comes back at the next sign-in.",
            done: "The {maker} driver is installed. Restart the PC to finish.\n\nThe first time, games compile their shader caches again and may stutter for a few minutes.",
            missed: "Not installed:",
            not_installed: "The {maker} driver was not installed. The screen works with Windows' basic driver. The question comes back at the next sign-in; or download the driver from {maker}'s site.",
            backup: "A copy of the previous driver is in the folder \"AFLA TWEAKS Ripristino\\Driver\\backup\" on the Windows drive.",
        },
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_explanation_has_three_different_levels_in_two_languages() {
        let levels = |tools: &Tools| {
            let services = &tools.services;
            let repairs = tools.repairs.all.iter().map(|repair| repair.what);
            let network = &tools.network;
            let tips = network.tips.iter().map(|tip| tip.1);
            [
                services.subtitle,
                services.start_text,
                services.undo_text,
                tools.repairs.subtitle,
                tools.storage.subtitle,
                network.subtitle,
                network.dns_text,
                tools.drivers.text,
                tools.drivers.offers_text,
            ]
            .into_iter()
            .chain(repairs)
            .chain(network.what)
            .chain(tips)
            .collect::<Vec<_>>()
        };
        for (it, en) in levels(&IT).into_iter().zip(levels(&EN)) {
            for text in [it, en] {
                assert!(text[0] != text[1] && text[1] != text[2], "{}", text[1]);
            }
            for level in 0..3 {
                assert_ne!(it[level], en[level]);
            }
        }
    }
}
