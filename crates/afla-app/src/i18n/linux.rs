//! Texts of the Linux page (Windows Subsystem for Linux, Pro).

use afla_core::distributions::Family;
use afla_core::linux::{Limit, Stage};

use super::Both;

/// Simple, normal, technical.
pub const SUBTITLE: [Both; 3] = [
    [
        "Un vero Linux dentro Windows, con la sua scrivania in una finestra. Non tocca il tuo Windows e si toglie quando vuoi.",
        "A real Linux inside Windows, with its desktop in a window. It leaves your Windows alone and you can remove it whenever you want.",
    ],
    [
        "Usa Linux dentro Windows, con la sua scrivania in una finestra o nel terminale: senza un altro PC e senza dividere il disco. L'app usa i comandi ufficiali di Microsoft.",
        "Use Linux inside Windows, with its desktop in a window or in the terminal: without another PC and without splitting the disk. The app uses Microsoft's official commands.",
    ],
    [
        "Sottosistema Windows per Linux (WSL 2). Installazione con wsl.exe, scrivania XFCE in Xephyr mostrata da WSLg, limiti di tutto Linux nel file .wslconfig e di ogni distribuzione con un cgroup.",
        "Windows Subsystem for Linux (WSL 2). Installed with wsl.exe, an XFCE desktop in Xephyr shown by WSLg, limits of all of Linux in the .wslconfig file and of each distribution with a cgroup.",
    ],
];
pub const STATE: Both = ["Stato", "State"];
pub const READING: Both = ["Leggo lo stato…", "Reading the state…"];
/// The package, Windows' component, the processor's virtualization.
pub const PARTS: [Both; 3] = [
    ["Pacchetto WSL di Microsoft", "Microsoft's WSL package"],
    [
        "Piattaforma macchina virtuale di Windows",
        "Windows' Virtual Machine Platform",
    ],
    [
        "Virtualizzazione del processore",
        "Processor virtualization",
    ],
];
pub const VERSION: Both = ["Versione", "Version"];
pub const ON: Both = ["Attiva", "On"];
pub const OFF: Both = ["Spenta", "Off"];
pub const MISSING: Both = ["Non installato", "Not installed"];
pub const AFTER_RESTART: Both = ["Dopo il riavvio", "After the restart"];

/// What to do next, and why.
pub fn next(stage: Stage) -> [Both; 2] {
    match stage {
        Stage::Firmware => [
            [
                "Accendi la virtualizzazione nel BIOS",
                "Turn on virtualization in the BIOS",
            ],
            [
                "Linux ne ha bisogno e da Windows non si accende. Nel BIOS si chiama Intel VT-x, Intel Virtualization Technology, AMD-V o SVM Mode. Il manuale della scheda madre dice dove si trova.",
                "Linux needs it, and it can't be turned on from Windows. In the BIOS it is called Intel VT-x, Intel Virtualization Technology, AMD-V or SVM Mode. The motherboard's manual says where it is.",
            ],
        ],
        Stage::Install => [
            ["Prepara Windows per Linux", "Get Windows ready for Linux"],
            [
                "Parte il comando di Microsoft \"wsl --install --no-distribution\": scarica quello che manca e accende la parte di Windows che serve. Windows chiede il permesso di amministratore. Può volerci qualche minuto, poi serve un riavvio.",
                "It runs Microsoft's command \"wsl --install --no-distribution\": it downloads what is missing and turns on the part of Windows it needs. Windows asks for the administrator's permission. It can take a few minutes, then a restart is needed.",
            ],
        ],
        Stage::Restart => [
            ["Riavvia il PC per finire", "Restart the PC to finish"],
            [
                "Windows accende quello che serve a Linux solo dopo un riavvio. L'app non riavvia mai da sola: puoi farlo anche più tardi.",
                "Windows turns on what Linux needs only after a restart. The app never restarts by itself: you can also do it later.",
            ],
        ],
        Stage::Services => [
            [
                "Alcuni servizi di Linux sono disattivati",
                "Some of Linux's services are disabled",
            ],
            [
                "Senza questi servizi Linux non parte. L'app li mette su Manuale (partono solo quando servono) e li avvia subito: non devi riavviare il PC. Come erano prima resta salvato nella pagina Servizi. I servizi:",
                "Without these services Linux doesn't start. The app sets them to Manual (they run only when needed) and starts them at once: no need to restart the PC. How they were stays saved on the Services page. The services:",
            ],
        ],
        Stage::Hypervisor => [
            [
                "Windows non ha avviato la virtualizzazione",
                "Windows didn't start its virtualization",
            ],
            [
                "I componenti ci sono, ma l'hypervisor di Windows è spento: di solito l'ha spento una guida per i giochi. Se Linux non parte, apri il Terminale come amministratore, scrivi \"bcdedit /set hypervisorlaunchtype auto\" e riavvia.",
                "The components are there, but Windows' hypervisor is off: usually a gaming guide turned it off. If Linux doesn't start, open Terminal as administrator, type \"bcdedit /set hypervisorlaunchtype auto\" and restart.",
            ],
        ],
        Stage::Ready => [
            ["Tutto pronto", "All set"],
            [
                "Puoi installare una distribuzione dall'elenco qui sotto.",
                "You can install a distribution from the list below.",
            ],
        ],
    }
}

pub const ENABLE: Both = ["Prepara Windows", "Get Windows ready"];
pub const ENABLING: Both = [
    "Windows sta installando quello che serve. Può volerci qualche minuto…",
    "Windows is installing what it needs. It can take a few minutes…",
];
pub const ENABLED: Both = [
    "Linux: Windows è pronto. Manca il riavvio.",
    "Linux: Windows is ready. It only needs a restart.",
];
pub const RESTART: Both = ["Riavvia il PC", "Restart the PC"];
pub const RESTART_TITLE: Both = ["Riavviare il PC adesso?", "Restart the PC now?"];
pub const RESTART_TEXT: Both = [
    "Windows chiude le app aperte: salva prima il tuo lavoro. Dopo il riavvio torna qui per scegliere la distribuzione.",
    "Windows closes the open apps: save your work first. After the restart come back here to choose the distribution.",
];
pub const RESTART_YES: Both = ["Riavvia ora", "Restart now"];
pub const SERVICES: Both = ["Riattiva servizi", "Turn the services on"];
pub const WAKING: Both = [
    "Riattivo i servizi e li avvio. Se prima serve il punto di ripristino di oggi, può volerci un minuto…",
    "Turning the services on and starting them. If today's restore point is needed first, it can take a minute…",
];
pub const AWAKE: Both = [
    "Servizi di Linux riattivati: non serve riavviare",
    "Linux's services are on again: no restart needed",
];
/// "{name}": the service. "{error}": what Windows said.
pub const NOT_ON_MANUAL: Both = [
    "Il servizio {name} non si è riattivato: {error}",
    "The service {name} didn't turn on again: {error}",
];
pub const NOT_STARTED: Both = [
    "Il servizio {name} ora è su Manuale ma non è partito: {error}. Riavvia il PC e riprova.",
    "The service {name} is now on Manual but didn't start: {error}. Restart the PC and try again.",
];
pub const AGAIN: Both = ["Controlla di nuovo", "Check again"];

pub const MINE: Both = ["Sul tuo PC", "On your PC"];
pub const NONE: Both = [
    "Nessuna distribuzione installata.",
    "No distribution installed.",
];
pub const DEFAULT: Both = ["Predefinita", "Default"];
/// "{size}": the room its disk takes.
pub const TAKES: Both = ["{size} sul disco", "{size} on the disk"];
pub const OWNED: Both = [
    "Appartiene a un altro programma: si toglie da lì.",
    "It belongs to another program: remove it from there.",
];
pub const OPEN: Both = ["Apri in finestra", "Open desktop"];
pub const FULL_SCREEN: Both = [
    "Schermo intero (Ctrl + Alt + Invio)",
    "Full screen (Ctrl + Alt + Enter)",
];
pub const LEAVE_FULL_SCREEN: Both = [
    "Per uscire dallo schermo intero premi Ctrl + Alt + Invio",
    "Press Ctrl + Alt + Enter to leave the full screen",
];
/// The window's button that gives Linux Windows' own keys too.
pub const KEYBOARD: Both = [
    "Schermo intero con tutta la tastiera, anche il tasto Windows e Alt + Tab",
    "Full screen with the whole keyboard, the Windows key and Alt + Tab too",
];
pub const LEAVE_KEYBOARD: Both = [
    "Tutta la tastiera va a Linux. Per uscire premi Ctrl + Alt + Invio",
    "The whole keyboard goes to Linux. Press Ctrl + Alt + Enter to leave",
];
/// The window was left open by an app that is closed now.
pub const KEYBOARD_ALONE: Both = [
    "Per dare a Linux tutta la tastiera apri AFLA TWEAKS e premi Apri in finestra",
    "To give Linux the whole keyboard open AFLA TWEAKS and press Open desktop",
];
pub const TERMINAL: Both = ["Terminale", "Terminal"];
pub const HAS_DESKTOP: Both = ["Con la scrivania", "With a desktop"];
pub const HAS_TERMINAL: Both = ["Solo terminale", "Terminal only"];
/// "{name}": the distribution, here and in all that follows.
pub const OPENING: Both = [
    "Apro la scrivania di {name}…",
    "Opening the desktop of {name}…",
];
pub const NOT_OPEN: Both = [
    "La scrivania di {name} non si è aperta: {error}",
    "The desktop of {name} didn't open: {error}",
];
/// Something of it runs now.
pub const IS_OPEN: Both = ["Aperta", "Open"];
pub const WINDOWLESS: Both = [
    "WSL ha le finestre di Linux spente: nel file .wslconfig della tua cartella utente c'è guiApplications=false. Toglilo e riprova.",
    "WSL has Linux's windows turned off: the .wslconfig file in your user folder has guiApplications=false. Remove it and try again.",
];
pub const FIRST_TIME: Both = [
    "Una distribuzione senza un tuo utente chiede nome e password la prima volta che apri il terminale.",
    "A distribution without a user of yours asks for a name and a password the first time you open its terminal.",
];

// A desktop for a distribution already here.
pub const ADD_TITLE: Both = ["Aprire {name} in una finestra?", "Open {name} in a window?"];
pub const ADD_TEXT: Both = [
    "Per aprirla in una finestra manca la scrivania: l'app la installa dentro Linux con un browser, dai siti ufficiali della distribuzione. Di solito sono da 200 a 400 MB da scaricare e da 1 a 2 GB sul disco. Quando ha finito si apre da sola. I tuoi file in Linux restano come sono e il terminale continua a funzionare.",
    "To open it in a window it needs a desktop: the app installs it inside Linux with a browser, from the distribution's official sites. It is usually 200 to 400 MB to download and 1 to 2 GB on the disk. When it is done it opens by itself. Your files in Linux stay as they are and the terminal keeps working.",
];
pub const ADD_YES: Both = ["Aggiungi e apri", "Add and open"];
pub const ADDED: Both = [
    "Scrivania aggiunta a {name}: la apro",
    "Desktop added to {name}: opening it",
];

// Closing every Linux.
pub const CLOSE_TITLE: Both = ["Chiudere tutto Linux?", "Close all of Linux?"];
pub const CLOSE_WHY: Both = [
    "WSL non riesce a mostrare la scrivania di {name} finché non riparte da zero.",
    "WSL can't show the desktop of {name} until it starts again from scratch.",
];
pub const CLOSE_TEXT: Both = [
    "Si chiudono tutte le distribuzioni aperte, anche quelle di Docker, con i programmi che stanno usando: salva prima il lavoro che hai lì dentro. Windows e le sue app non si toccano.",
    "Every open distribution closes, Docker's too, with the programs running in it: save the work you have in there first. Windows and its apps are left alone.",
];
/// "{names}": the distributions running now.
pub const RUNNING: Both = ["Aperte adesso: {names}", "Open now: {names}"];
pub const CLOSE_YES: Both = ["Chiudi Linux", "Close Linux"];
pub const CLOSED: Both = [
    "Linux chiuso: i nuovi limiti valgono dalla prossima apertura",
    "Linux closed: the new limits hold from the next time you open it",
];

// How much of the PC it may use.
pub const LIMITS: Both = ["Prestazioni", "Performance"];
pub const LIMITS_TEXT: Both = [
    "Quanto del tuo PC usa adesso tutto Linux e quanto può usarne al massimo, con ogni distribuzione aperta e anche Docker. Dalla sua riga puoi dare di meno a una sola distribuzione.",
    "How much of your PC all of Linux uses now and the most it may use, with every open distribution and Docker too. From its row you can give less to a single distribution.",
];
/// Of a single distribution.
pub const ONE_TEXT: Both = [
    "Quanto del tuo PC può usare al massimo questa distribuzione. La puoi cambiare quando vuoi dalla sua riga.",
    "The most of your PC this distribution may use. You can change it whenever you want from its row.",
];
/// "{all}": what all of Linux may use.
pub const ONE_NOTE: Both = [
    "Al massimo {all}, quanto può usarne tutto Linux.",
    "At most {all}, as much as all of Linux may use.",
];
pub const ONE_WHEN: Both = [
    "Vale per quello che apri da questa pagina. I processori cambiano subito, la RAM dalla prossima apertura.",
    "It holds for what you open from this page. The processors change at once, the RAM from the next time you open it.",
];
pub const ALL_CLOSED: Both = [
    "Linux è chiuso: non usa niente del tuo PC.",
    "Linux is closed: it uses nothing of your PC.",
];
pub const RAM_NOW: Both = ["RAM usata ora", "RAM in use now"];
pub const CPU_NOW: Both = ["Processore usato ora", "Processor in use now"];
/// "{size}" in use of "{all}".
pub const OF: Both = ["{size} di {all}", "{size} of {all}"];
pub fn limit(limit: Limit) -> Both {
    match limit {
        Limit::Processors => ["Processori", "Processors"],
        Limit::Memory => ["RAM", "RAM"],
    }
}
/// "{all}": how many the PC has.
pub const PROCESSORS_NOTE: Both = [
    "Il tuo PC ne ha {all}, contati come fa Windows. Quelli che non dai restano liberi per le altre app.",
    "Your PC has {all}, counted as Windows does. The ones you don't give stay free for the other apps.",
];
/// "{half}": half of the PC's, the usual value.
pub const MEMORY_ROW: Both = [
    "Di norma {half}, metà di quella del PC. Linux la prende solo quando gli serve.",
    "Normally {half}, half of the PC's. Linux takes it only when it needs it.",
];
pub const MEMORY_LOW: Both = [
    "Basta per il terminale. Per la scrivania servono almeno 2 GB, meglio 4 col browser.",
    "Enough for the terminal. The desktop needs at least 2 GB, better 4 with the browser.",
];
pub const USUAL: Both = ["Valori di WSL", "WSL's own values"];
pub const LIMITS_WAIT: Both = [
    "Linux è aperto: i nuovi limiti valgono da quando lo chiudi e lo riapri.",
    "Linux is open: the new limits hold once you close it and open it again.",
];
pub const CLOSE_ALL: Both = ["Chiudi Linux ora…", "Close Linux now…"];
pub const REMOVE: Both = ["Rimuovi", "Remove"];
/// "{name}": the distribution.
pub const REMOVE_TITLE: Both = ["Rimuovere {name}?", "Remove {name}?"];
pub const REMOVE_TEXT: Both = [
    "Cancella per sempre tutti i file dentro questa distribuzione: documenti, programmi e impostazioni di Linux. Non vanno nel Cestino e non si recuperano. I file di Windows restano dove sono.",
    "This permanently deletes every file inside this distribution: Linux's documents, programs and settings. They don't go to the Recycle Bin and can't be recovered. Windows' files stay where they are.",
];
pub const TYPE_NAME: Both = [
    "Per confermare scrivi il nome: {name}",
    "To confirm, type its name: {name}",
];
pub const REMOVE_YES: Both = ["Cancella tutto", "Delete everything"];
pub const NOT_THE_NAME: Both = [
    "Il nome scritto non è uguale: non ho rimosso niente.",
    "The name you typed doesn't match: nothing was removed.",
];
pub const REMOVING: Both = ["Rimuovo {name}…", "Removing {name}…"];
pub const REMOVED: Both = ["Linux rimosso: {name}", "Linux removed: {name}"];

pub const LIST: Both = ["Da installare", "To install"];
pub const LIST_TEXT: Both = [
    "L'elenco di Microsoft. Clicca una distribuzione per vedere com'è, cosa le serve e il suo sito. Se non sai quale scegliere, Ubuntu ha più guide di tutte.",
    "Microsoft's list. Click a distribution to see what it looks like, what it needs and its site. If you don't know which to choose, Ubuntu has the most guides.",
];
pub const LIST_WAITS: Both = [
    "Per installare, prima completa i passi in Stato.",
    "To install, first finish the steps in State.",
];
pub const LIST_READING: Both = [
    "Chiedo l'elenco a Microsoft…",
    "Asking Microsoft for the list…",
];
pub const LIST_FAILED: Both = [
    "L'elenco non è arrivato. Controlla la connessione e riprova.",
    "The list didn't arrive. Check the connection and try again.",
];
pub const INSTALL: Both = ["Installa", "Install"];
pub const INSTALLED: Both = ["Installata", "Installed"];
/// Linux itself, the account, the desktop: what is being done, what a stop
/// leaves and what a failure does ("{error}").
pub const STEPS: [Both; 3] = [
    ["Installo {name}…", "Installing {name}…"],
    [
        "Creo il tuo utente in {name}…",
        "Making your user in {name}…",
    ],
    [
        "Aggiungo la scrivania a {name}: può volerci qualche minuto…",
        "Adding the desktop to {name}: it can take a few minutes…",
    ],
];
pub const STOPPED: [Both; 3] = [
    [
        "Installazione annullata: {name}",
        "Installation cancelled: {name}",
    ],
    ["", ""],
    [
        "Scrivania non aggiunta: {name} si apre nel terminale",
        "Desktop not added: {name} opens in the terminal",
    ],
];
pub const FAILED: [Both; 3] = [
    [
        "{name} non è stata installata: {error}",
        "{name} was not installed: {error}",
    ],
    [
        "{name} è installata, ma il tuo utente non è stato creato: {error}. Te lo chiede Linux la prima volta che apri il terminale.",
        "{name} is installed, but your user was not made: {error}. Linux asks for it the first time you open the terminal.",
    ],
    [
        "{name} si apre nel terminale, ma la scrivania non è stata aggiunta: {error}. Puoi riprovare dalla sua riga.",
        "{name} opens in the terminal, but the desktop was not added: {error}. You can try again from its row.",
    ],
];
pub const DONE: Both = ["Linux installato: {name}", "Linux installed: {name}"];
pub const STOP: Both = ["Annulla", "Cancel"];

// Before an installation.
pub const SETUP: Both = ["Installa {name}", "Install {name}"];
pub const HOW: Both = ["Come vuoi usarlo", "How you want to use it"];
/// The name of the choice, and what it means.
pub const WITH_DESKTOP: [Both; 2] = [
    ["Con la scrivania", "With a desktop"],
    [
        "Menu, icone, file e un browser, in una finestra di Windows. Di solito da 200 a 400 MB in più da scaricare e da 1 a 2 GB sul disco.",
        "Menu, icons, files and a browser, in a window of Windows. Usually 200 to 400 MB more to download and 1 to 2 GB on the disk.",
    ],
];
pub const WITHOUT_DESKTOP: [Both; 2] = [
    ["Solo il terminale", "Only the terminal"],
    [
        "Si usa scrivendo i comandi e occupa meno. La scrivania puoi aggiungerla anche dopo.",
        "You use it by typing commands and it takes less room. You can also add the desktop later.",
    ],
];
pub const ONLY_TERMINAL: Both = [
    "Nel terminale: è pensata per i server, e l'app non le aggiunge una scrivania. Se vuoi le finestre scegli Ubuntu, Debian, Fedora, openSUSE, Arch o Kali.",
    "In the terminal: it is made for servers, and the app doesn't add a desktop to it. If you want windows choose Ubuntu, Debian, Fedora, openSUSE, Arch or Kali.",
];
pub const ACCOUNT: Both = ["Il tuo utente in Linux", "Your user in Linux"];
pub const ACCOUNT_NOTE: Both = [
    "La password serve per installare programmi dentro Linux. L'app la passa a Linux e non la salva da nessuna parte: non dimenticarla.",
    "The password is for installing programs inside Linux. The app hands it to Linux and saves it nowhere: don't forget it.",
];
pub const USER: Both = ["Nome utente", "User name"];
pub const PASSWORD: Both = ["Password", "Password"];
pub const PASSWORD_AGAIN: Both = ["Ripeti la password", "Repeat the password"];
pub const USER_WRONG: Both = [
    "Lettere minuscole senza accenti, numeri, _ e -. Comincia con una lettera. Alcuni nomi, come root, sono già di Linux.",
    "Lowercase letters without accents, numbers, _ and -. It starts with a letter. Some names, such as root, are Linux's own.",
];
pub const PASSWORD_WRONG: Both = ["Scrivi una password", "Type a password"];
pub const NOT_THE_SAME: Both = [
    "Le due password non sono uguali",
    "The two passwords are not the same",
];
/// After what there is to download.
pub const AND_DESKTOP: Both = [
    ", più da 200 a 400 MB per la scrivania",
    ", plus 200 to 400 MB for the desktop",
];

/// In the catalog of Programs, and in "Tailored services".
pub const IN_THE_APP: Both = ["Si apre nella pagina Linux", "Opens on the Linux page"];

/// Next to a distribution's name: what there is to download.
pub const DOWNLOAD_SHORT: Both = ["{size} da scaricare", "{size} to download"];

// The sheet of a distribution.
/// The desktop, or only the terminal.
pub const PREVIEW: [Both; 2] = [
    [
        "Disegno: la scrivania XFCE in una finestra di Windows, con il terminale aperto. Se preferisci puoi installare solo il terminale.",
        "A drawing: the XFCE desktop in a window of Windows, with the terminal open. If you prefer you can install only the terminal.",
    ],
    [
        "Disegno: si usa così, scrivendo i comandi nella sua finestra. È pensata per i server: l'app non le aggiunge una scrivania.",
        "A drawing: you use it like this, typing commands in its window. It is made for servers: the app doesn't add a desktop to it.",
    ],
];
/// On the drawn desktop.
pub const DRAWN: Both = ["Home", "Home"];
pub const USED: Both = ["Come si usa", "How it is used"];
pub const IN_A_WINDOW: Both = [
    "Scrivania in una finestra, o terminale",
    "Desktop in a window, or terminal",
];
pub const DOWNLOAD: Both = ["Da scaricare", "To download"];
pub const ON_DISK: Both = [
    "Spazio appena installata",
    "Room it takes when just installed",
];
pub const ABOUT_SIZE: Both = ["Circa {size}, poi cresce", "About {size}, then it grows"];
pub const MEMORY: Both = [
    "RAM minima per chi la fa",
    "Least RAM according to its maker",
];
pub const NOT_SAID: Both = ["Non la dichiara", "Not stated"];
pub const MEMORY_HERE: Both = [
    "RAM che può usare su questo PC",
    "RAM it can use on this PC",
];
pub const UP_TO: Both = ["Fino a {size}", "Up to {size}"];
pub const PROCESSOR: Both = ["Processore", "Processor"];
/// This PC has it, this PC does not.
pub const AVX2: [Both; 2] = [
    ["Serve AVX2: il tuo lo ha", "It needs AVX2: yours has it"],
    [
        "Serve AVX2: il tuo non lo ha, non partirebbe",
        "It needs AVX2: yours doesn't have it, it wouldn't start",
    ],
];
pub const UPDATES: Both = ["Aggiornamenti", "Updates"];
/// "{year}": the last one with free security updates.
pub const UPDATES_UNTIL: Both = ["Di sicurezza fino al {year}", "Security ones until {year}"];
pub const UPDATES_ENDED: Both = [
    "Gratuiti finiti nel {year}: meglio una più recente",
    "Free ones ended in {year}: better a newer one",
];
pub const PROGRAMS: Both = ["I programmi si installano con", "Programs install with"];
pub const WSL_NAME: Both = ["Nome per il comando wsl", "Name for the wsl command"];
pub const MEMORY_NOTE: Both = [
    "La RAM minima vale per un PC intero con solo quel sistema. Dentro Windows Linux prende la memoria che gli serve, fino al limite scelto in Prestazioni.",
    "The least RAM is for a whole PC with only that system. Inside Windows, Linux takes the memory it needs, up to the limit chosen in Performance.",
];
pub const LOGO_NOTE: Both = [
    "Il nome e il logo sono dei loro proprietari e servono solo a riconoscerla: AFLA TWEAKS non è collegata a loro.",
    "The name and the logo belong to their owners and are here only to recognize it: AFLA TWEAKS is not affiliated with them.",
];
pub const SITE: Both = ["Vai al sito", "Go to its site"];
pub const UNKNOWN: Both = [
    "È nell'elenco di Microsoft, ma l'app non ha ancora la sua scheda: per saperne di più cerca il suo nome su Internet.",
    "It is on Microsoft's list, but the app has no sheet for it yet: to know more, look up its name on the Internet.",
];

pub fn made_by(family: Family) -> Both {
    match family {
        Family::Ubuntu => [
            "Di Canonical, nata da Debian",
            "By Canonical, born from Debian",
        ],
        Family::Debian => [
            "Di una comunità di volontari",
            "By a community of volunteers",
        ],
        Family::Kali => ["Di OffSec, nata da Debian", "By OffSec, born from Debian"],
        Family::Fedora => [
            "Della comunità Fedora, con Red Hat",
            "By the Fedora community, with Red Hat",
        ],
        Family::Alma => [
            "Della fondazione AlmaLinux, compatibile con Red Hat Enterprise Linux",
            "By the AlmaLinux foundation, compatible with Red Hat Enterprise Linux",
        ],
        Family::Rocky => [
            "Di CIQ, compatibile con Red Hat Enterprise Linux",
            "By CIQ, compatible with Red Hat Enterprise Linux",
        ],
        Family::OpenSuse => [
            "Della comunità openSUSE, con SUSE",
            "By the openSUSE community, with SUSE",
        ],
        Family::Suse => ["Di SUSE, per le aziende", "By SUSE, for companies"],
        Family::Arch => [
            "Di una comunità di volontari",
            "By a community of volunteers",
        ],
        Family::Elxr => [
            "Del progetto eLxr, nata da Debian",
            "By the eLxr project, born from Debian",
        ],
        Family::Azure => [
            "Di Microsoft, nata da Fedora",
            "By Microsoft, born from Fedora",
        ],
    }
}

pub fn about(family: Family) -> Both {
    match family {
        Family::Ubuntu => [
            "La scelta più semplice per cominciare: quasi tutte le guide per Linux in Windows usano Ubuntu, e i programmi sono pronti da installare. Le versioni con la scritta LTS restano uguali per anni e ricevono solo correzioni.",
            "The simplest choice to begin with: almost every guide to Linux inside Windows uses Ubuntu, and its programs are ready to install. The versions marked LTS stay the same for years and only receive fixes.",
        ],
        Family::Debian => [
            "Leggera e molto stabile: i programmi sono un po' meno recenti, ma provati a lungo. È la base di Ubuntu e di Kali, quindi i comandi sono gli stessi.",
            "Light and very stable: its programs are a little older, but tested for long. It is the base of Ubuntu and Kali, so the commands are the same.",
        ],
        Family::Kali => [
            "Fatta per chi studia o lavora nella sicurezza informatica. Parte con poco: gli strumenti si aggiungono dopo, a gruppi. Per imparare Linux da zero è meglio Ubuntu.",
            "Made for those who study or work in computer security. It starts small: the tools are added later, in groups. To learn Linux from scratch Ubuntu is better.",
        ],
        Family::Fedora => [
            "Porta le novità di Linux prima di altre, restando affidabile. Buona per programmare con strumenti recenti; ogni versione dura circa un anno, poi si passa alla successiva.",
            "It brings what is new in Linux before others, and stays reliable. Good for programming with recent tools; each version lasts about a year, then you move to the next one.",
        ],
        Family::Alma => [
            "Uguale nell'uso a Red Hat Enterprise Linux, ma gratuita: serve a chi prepara o prova programmi per i server delle aziende. Ogni versione dura dieci anni. Kitten è l'anteprima della prossima.",
            "Used like Red Hat Enterprise Linux, but free: for those who prepare or test programs for companies' servers. Each version lasts ten years. Kitten is the preview of the next one.",
        ],
        Family::Rocky => [
            "Rocky Linux preparata e firmata da CIQ, gratuita e pensata per i server delle aziende. È tra le più grandi da scaricare di questo elenco: se vuoi solo provare Linux, scegline un'altra.",
            "Rocky Linux prepared and signed by CIQ, free and meant for companies' servers. It is among the largest downloads of this list: if you only want to try Linux, choose another one.",
        ],
        Family::OpenSuse => [
            "Tumbleweed si aggiorna di continuo, Leap è la versione che cambia poco e dura di più. Sono tra le più piccole da scaricare.",
            "Tumbleweed updates all the time, Leap is the version that changes little and lasts longer. They are among the smallest downloads.",
        ],
        Family::Suse => [
            "La versione per le aziende di SUSE. Per ricevere aggiornamenti e assistenza va registrata con un codice di SUSE: per uso personale è più comoda openSUSE.",
            "SUSE's version for companies. To receive updates and support it must be registered with a code from SUSE: for personal use openSUSE is more convenient.",
        ],
        Family::Arch => [
            "Parte quasi vuota e si costruisce pezzo per pezzo, sempre con le ultime versioni. Per chi conosce già Linux o vuole impararlo a fondo. Si apre come amministratore: l'utente lo crei tu.",
            "It starts almost empty and you build it piece by piece, always with the latest versions. For those who already know Linux or want to learn it in depth. It opens as the administrator: you create the user yourself.",
        ],
        Family::Elxr => [
            "Pensata per dispositivi e server lontani dai grandi data center. Usa i comandi di Debian. Per uso personale conviene Debian o Ubuntu.",
            "Made for devices and servers far from the large data centers. It uses Debian's commands. For personal use Debian or Ubuntu is a better choice.",
        ],
        Family::Azure => [
            "Il Linux che Microsoft usa nel suo cloud Azure. Utile se prepari programmi che gireranno lì; per il resto Ubuntu ha molte più guide.",
            "The Linux Microsoft uses in its Azure cloud. Useful if you prepare programs that will run there; for the rest Ubuntu has many more guides.",
        ],
    }
}

/// How it changes, when its maker's page gives no year.
pub fn updates(family: Family) -> Option<Both> {
    Some(match family {
        Family::Arch | Family::Kali => ["Di continuo", "All the time"],
        Family::Debian => [
            "Circa 5 anni per versione",
            "About 5 years for each version",
        ],
        Family::OpenSuse => [
            "Tumbleweed di continuo, Leap per 24 mesi",
            "Tumbleweed all the time, Leap for 24 months",
        ],
        Family::Fedora => ["Per circa un anno", "For about a year"],
        Family::Suse => [
            "Dopo la registrazione a SUSE",
            "After registering with SUSE",
        ],
        _ => return None,
    })
}
