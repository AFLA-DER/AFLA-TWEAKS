//! Texts of the Linux page (Windows Subsystem for Linux, Pro).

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
                "Senza questi servizi Linux non parte. In Servizi su misura trovi già spuntato \"Hyper-V, Linux o Docker\": controlla l'elenco e applica, poi riavvia. I servizi:",
                "Without these services Linux doesn't start. In Tailored services \"Hyper-V, Linux or Docker\" is already ticked: check the list and apply, then restart. The services:",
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
pub const SERVICES: Both = ["Apri Servizi su misura", "Open Tailored services"];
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
    "L'elenco di Microsoft, aggiornato adesso. Ogni distribuzione occupa di solito da 1 a 5 GB. Se non sai quale scegliere, Ubuntu ha più guide di tutte.",
    "Microsoft's list, updated now. Each distribution usually takes 1 to 5 GB. If you don't know which to choose, Ubuntu has the most guides.",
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
