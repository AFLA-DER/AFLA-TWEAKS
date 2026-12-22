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
}

pub fn tools(cx: &App) -> &'static Tools {
    match crate::settings_store::settings(cx).language {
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
    /// Copied, moved, deleted, renamed, folder made.
    pub done: [&'static str; 5],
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
            "Guarda cosa occupa spazio. Doppio clic per entrare in una cartella o aprire un file.",
            "Il peso di ogni cartella e file, misurato in pochi secondi. Doppio clic per aprire, Ctrl o Maiusc per sceglierne più di uno.",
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
        show: "Mostra in Esplora file",
        copy: "Copia",
        cut: "Taglia",
        paste: "Incolla qui",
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
        ],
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
            "See what takes up space. Double-click to enter a folder or open a file.",
            "The size of every folder and file, measured in a few seconds. Double-click to open, Ctrl or Shift to pick more than one.",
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
        show: "Show in File Explorer",
        copy: "Copy",
        cut: "Cut",
        paste: "Paste here",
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
        ],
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
            [
                services.subtitle,
                services.start_text,
                services.undo_text,
                tools.repairs.subtitle,
                tools.storage.subtitle,
            ]
            .into_iter()
            .chain(repairs)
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
