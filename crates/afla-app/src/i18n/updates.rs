//! Texts of the app's own updates: the button in the title bar, the window of
//! a new version and its line in Settings › About.

use super::Both;

/// The button in the title bar, as the update goes on.
pub const PILL_GETTING: Both = [
    "Scarico la {version} · {percent}%",
    "Downloading {version} · {percent}%",
];
pub const PILL_READY: Both = ["Riavvia per aggiornare", "Restart to update"];
pub const PILL_RESTARTING: Both = ["Riavvio...", "Restarting..."];
pub const PILL_FAILED: Both = ["Aggiornamento non riuscito", "Update failed"];
pub const TIP_GETTING: Both = [
    "Puoi continuare a usare l'app",
    "You can go on using the app",
];
pub const TIP_READY: Both = [
    "L'app si chiude e si riapre con la versione {version}",
    "The app closes and opens again with version {version}",
];
pub const TIP_FAILED: Both = [
    "Vedi cosa è successo e riprova",
    "See what happened and try again",
];

/// What the window says over its buttons.
pub const FOUND: Both = [
    "Aggiorna la scarica e la controlla. Poi scegli tu quando riavviare. Impostazioni, profilo e backup restano.",
    "Update downloads it and checks it. Then you choose when to restart. Settings, profile and backups stay.",
];
pub const GETTING: Both = [
    "Scarico la nuova versione: {done} di {size}. Puoi chiudere questa finestra e continuare a usare l'app.",
    "Downloading the new version: {done} of {size}. You can close this window and go on using the app.",
];
pub const READY: Both = [
    "La nuova versione è scaricata e controllata. Riavvia adesso, oppure si installa la prossima volta che apri l'app.",
    "The new version is downloaded and checked. Restart now, or it installs the next time you open the app.",
];
pub const READY_PRO: Both = [
    "In Pro, dopo il riavvio Windows ti chiede una volta il permesso per la parte amministratore.",
    "In Pro, after the restart Windows asks you once for the administrator part.",
];
pub const PAGE: Both = [
    "Questa copia dell'app non può aggiornarsi da sola: scarica la nuova versione dalla sua pagina e installala sopra.",
    "This copy of the app can't update itself: download the new version from its page and install it over this one.",
];
/// Why it stopped, in the order of [`afla_core::updates::Problem`].
pub const PROBLEMS: [Both; 4] = [
    [
        "Il download si è interrotto. Controlla la connessione e lo spazio libero, poi riprova.",
        "The download stopped. Check the connection and the free space, then try again.",
    ],
    [
        "Il file scaricato non è quello pubblicato su GitHub: l'app l'ha buttato e non ha installato niente. Riprova.",
        "The downloaded file isn't the one published on GitHub: the app threw it away and installed nothing. Try again.",
    ],
    [
        "Un'altra finestra dell'app non si è chiusa, quindi non è cambiato niente. Chiudila e riprova.",
        "Another window of the app didn't close, so nothing changed. Close it and try again.",
    ],
    [
        "La nuova versione non è partita. L'app ha rimesso quella di prima: impostazioni e dati sono al loro posto.",
        "The new version didn't start. The app put the previous one back: your settings and data are in place.",
    ],
];

pub const STOP: Both = ["Annulla il download", "Cancel the download"];
pub const CLOSE: Both = ["Chiudi", "Close"];
pub const NEXT_TIME: Both = ["Alla prossima apertura", "Next time I open it"];
pub const RETRY: Both = ["Riprova", "Try again"];
pub const OPEN_PAGE: Both = ["Apri la pagina", "Open the page"];

/// The question when a job is running.
pub const BUSY_TEXT: Both = [
    "Se riavvii adesso, quello che l'app sta facendo si ferma a metà. L'aggiornamento può aspettare: si installa alla prossima apertura.",
    "If you restart now, what the app is doing stops halfway. The update can wait: it installs the next time you open the app.",
];
pub const BUSY_YES: Both = ["Riavvia lo stesso", "Restart anyway"];

/// The Windows notification, sent while only the icon is left.
pub const TOAST_READY: Both = [
    "La versione {version} è scaricata. Si installa quando apri AFLA TWEAKS.",
    "Version {version} is downloaded. It installs when you open AFLA TWEAKS.",
];
/// The log.
pub const LOG_FAILED: Both = [
    "Aggiornamento alla {version} non riuscito",
    "Update to {version} failed",
];
