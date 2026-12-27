//! Texts of the Linux page (Windows Subsystem for Linux, Pro).

use afla_core::distributions::Family;
use afla_core::linux::Stage;

use super::Both;

/// Simple, normal, technical.
pub const SUBTITLE: [Both; 3] = [
    [
        "Linux dentro Windows, in una finestra. Non tocca il tuo Windows e si toglie quando vuoi.",
        "Linux inside Windows, in a window. It leaves your Windows alone and you can remove it whenever you want.",
    ],
    [
        "Usa Linux dentro Windows, senza un altro PC e senza dividere il disco. L'app usa i comandi ufficiali di Microsoft.",
        "Use Linux inside Windows, without another PC and without splitting the disk. The app uses Microsoft's official commands.",
    ],
    [
        "Sottosistema Windows per Linux (WSL 2). Stato letto dal registro (Lxss) e dai servizi; modifiche solo con wsl.exe.",
        "Windows Subsystem for Linux (WSL 2). State read from the registry (Lxss) and the services; changes only through wsl.exe.",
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
pub const OPEN: Both = ["Apri", "Open"];
pub const FIRST_TIME: Both = [
    "La prima volta Linux chiede un nome utente e una password: si scrivono nella sua finestra e l'app non li vede.",
    "The first time Linux asks for a user name and a password: you type them in its own window and the app doesn't see them.",
];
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
pub const INSTALLING: Both = ["Installo {name}…", "Installing {name}…"];
pub const DONE: Both = ["Linux installato: {name}", "Linux installed: {name}"];
pub const STOP: Both = ["Annulla", "Cancel"];
pub const STOPPED: Both = [
    "Installazione annullata: {name}",
    "Installation cancelled: {name}",
];

/// In the catalog of Programs, and in "Tailored services".
pub const IN_THE_APP: Both = ["Si apre nella pagina Linux", "Opens on the Linux page"];

/// Next to a distribution's name: what there is to download.
pub const DOWNLOAD_SHORT: Both = ["{size} da scaricare", "{size} to download"];

// The sheet of a distribution.
pub const PREVIEW: Both = [
    "Anteprima: in Windows si usa così, scrivendo i comandi nella sua finestra. Non ha una scrivania sua, ma i programmi Linux con finestre si aprono tra quelle di Windows.",
    "Preview: inside Windows you use it like this, typing commands in its window. It has no desktop of its own, but Linux programs with windows open among those of Windows.",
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
    "La RAM minima vale per un PC intero con solo quel sistema. Dentro Windows Linux prende la memoria che gli serve e, se non cambi le impostazioni di WSL, al massimo metà di quella del PC.",
    "The least RAM is for a whole PC with only that system. Inside Windows, Linux takes the memory it needs and, unless you change WSL's settings, at most half of the PC's.",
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
