//! Texts of "Download and reinstall", under the updates in Settings.

use super::Both;

pub const ROW: Both = ["Reinstalla l'app", "Reinstall the app"];
pub const ROW_TEXT: Both = [
    "Per chi usa una copia di prova o ha l'app che non funziona bene: rimette l'ultima versione pubblica. Impostazioni, macro e backup restano.",
    "For a trial copy, or an app that doesn't work well: puts back the latest public version. Settings, macros and backups stay.",
];
pub const GO: Both = ["Scarica e reinstalla", "Download and reinstall"];

pub const IN_USE: Both = ["Versione in uso", "Version in use"];
pub const TO_INSTALL: Both = ["Verrà installata", "To be installed"];
pub const IDENTICAL: Both = [
    "uguale a quella pubblicata",
    "the same as the published one",
];
pub const DIFFERENT: Both = [
    "file diverso da quello pubblicato",
    "not the published file",
];
pub const OLDER: Both = [
    "La versione pubblica è più vecchia di quella che usi. Le funzioni arrivate dopo non ci saranno, e le loro impostazioni possono tornare a quelle di base. Prima di chiudersi l'app salva un backup.",
    "The public version is older than the one you use. What came later will be missing, and its settings may go back to the defaults. Before closing, the app saves a backup.",
];
pub const BUSY: Both = [
    "L'app sta ancora lavorando: se continui, quello che sta facendo si ferma a metà.",
    "The app is still working: if you go on, what it is doing stops halfway.",
];

pub const ASKING: Both = [
    "Chiedo a GitHub qual è l'ultima versione.",
    "Asking GitHub which version is the latest.",
];
pub const HOW: Both = [
    "L'app scarica l'installer da GitHub e controlla che sia quello pubblicato. Poi si chiude e lo apre: lì premi Aggiorna. Impostazioni, macro e backup restano, se non scegli l'installazione pulita.",
    "The app downloads the installer from GitHub and checks that it is the published one. Then it closes and opens it: press Update there. Settings, macros and backups stay, unless you choose the clean install.",
];
pub const GETTING: Both = [
    "Scarico l'installer: {done} di {size}.",
    "Downloading the installer: {done} of {size}.",
];
pub const LEAVING: Both = [
    "Installer controllato: si apre, e questa finestra si chiude.",
    "Installer checked: it opens, and this window closes.",
];

/// Why it stopped, in the order of `reinstall::Problem`.
pub const PROBLEMS: [Both; 5] = [
    [
        "GitHub non risponde. Controlla la connessione, e che un firewall non blocchi curl.exe, poi riprova. L'app in uso non è cambiata.",
        "GitHub doesn't answer. Check the connection, and that no firewall blocks curl.exe, then try again. The app in use has not changed.",
    ],
    [
        "L'ultima versione non ha un file che l'app possa controllare. L'app in uso non è cambiata.",
        "The latest version has no file the app can check. The app in use has not changed.",
    ],
    [
        "Il download si è interrotto. Controlla la connessione, il firewall e lo spazio libero, poi riprova. L'app in uso non è cambiata.",
        "The download stopped. Check the connection, the firewall and the free space, then try again. The app in use has not changed.",
    ],
    [
        "Il file scaricato non è quello pubblicato su GitHub: l'app l'ha buttato. L'app in uso non è cambiata.",
        "The downloaded file isn't the one published on GitHub: the app threw it away. The app in use has not changed.",
    ],
    [
        "L'installer non si è aperto. L'app in uso non è cambiata.",
        "The installer didn't open. The app in use has not changed.",
    ],
];
/// The log.
pub const LOG_FAILED: Both = ["Reinstallazione non riuscita", "Reinstall failed"];
