//! The Display page's custom sizes, the size for each game, the night light
//! and the color management: `[Italian, English]`.

use super::Both;

pub const OWN: Both = ["Risoluzione su misura", "Custom resolution"];
pub const OWN_NOTE: Both = [
    "Per i giochi in 4:3, 5:4 o 1:1. L'immagine viene allargata fino a riempire lo schermo, senza bande nere.",
    "For games in 4:3, 5:4 or 1:1. The picture is stretched to fill the screen, without black bars.",
];
pub const WIDTH: Both = ["Larghezza", "Width"];
pub const HEIGHT: Both = ["Altezza", "Height"];
pub const TRY: Both = ["Prova", "Try it"];
/// "{pixels}", "{share}" and "{native}": the monitor's size.
pub const PIXELS: Both = [
    "{pixels} pixel, il {share}% di {native}",
    "{pixels} pixels, {share}% of {native}",
];
/// "{low}" and "{native}".
pub const OUT_OF_RANGE: Both = [
    "Scrivi una misura pari fra {low} e {native}.",
    "Type an even size between {low} and {native}.",
];
pub const LISTED: Both = ["Il driver la offre già.", "The driver already offers it."];
pub const TO_ADD: Both = [
    "Il driver non la offre: \"Prova\" la aggiunge al suo elenco. Lo schermo può restare nero per qualche secondo.",
    "The driver doesn't offer it: \"Try it\" adds it to its list. The screen may stay black for a few seconds.",
];
pub const NOT_NVIDIA: Both = [
    "Il driver non la offre e l'app può aggiungerla solo con le schede NVIDIA. Con AMD e Intel creala nel loro programma: poi la trovi qui.",
    "The driver doesn't offer it, and the app can only add it with NVIDIA cards. With AMD and Intel, make it in their program: then you find it here.",
];
pub const ADDED: Both = ["Aggiunte al driver", "Added to the driver"];
pub const REMOVE: Both = ["Togli dal driver", "Remove from the driver"];
pub const ADD_FAILED: Both = [
    "Il driver non ha accettato la risoluzione",
    "The driver did not accept the resolution",
];
pub const REMOVE_FAILED: Both = [
    "Il driver non ha tolto la risoluzione",
    "The driver did not remove the resolution",
];

pub const GAMES: Both = ["Risoluzione per gioco", "Resolution for each game"];
pub const GAMES_TEXT: Both = [
    "Quando apri il gioco lo schermo prende la sua risoluzione, quando lo chiudi torna com'era. Funziona finché AFLA TWEAKS è aperta, anche solo con l'icona vicino all'orologio.",
    "When you open the game the screen takes its resolution, and when you close it all goes back. It works while AFLA TWEAKS is open, even with just the icon by the clock.",
];
pub const GAMES_GONE: Both = [
    "Il driver non offre più questa risoluzione: scegline un'altra.",
    "The driver no longer offers this resolution: pick another one.",
];
pub const NOT_HERE: Both = ["Schermo scollegato", "Screen not connected"];

pub const NIGHT: Both = ["Luce notturna", "Night light"];
pub const NIGHT_TEXT: Both = [
    "Colori più caldi e meno luce blu la sera, su tutti gli schermi. È quella di Windows.",
    "Warmer colors and less blue light in the evening, on all the screens. It is Windows' own.",
];
pub const NIGHT_UNKNOWN: Both = [
    "Windows non ha ancora le impostazioni della luce notturna, o le scrive in un modo che l'app non conosce. Accendila una volta dalle Impostazioni di Windows, poi premi \"Rileggi\".",
    "Windows has no night light settings yet, or writes them in a way the app doesn't know. Turn it on once in Windows Settings, then press \"Read again\".",
];
pub const NIGHT_WINDOWS: Both = ["Apri in Windows", "Open in Windows"];
pub const STRENGTH: Both = ["Intensità della luce notturna", "Night light strength"];
pub const STRENGTH_NOTE: Both = [
    "Più è alta, più l'immagine è calda.",
    "The higher, the warmer the picture.",
];
pub const WHEN: Both = ["Accensione automatica", "Turn on by itself"];
pub const WHEN_NOTE: Both = [
    "\"Dal tramonto\" usa la posizione, se in Windows è attiva.",
    "\"From sunset\" uses your location, if it is on in Windows.",
];
/// In the order of `Schedule`.
pub const SCHEDULES: [Both; 3] = [
    ["Mai", "Never"],
    ["Dal tramonto all'alba", "From sunset to sunrise"],
    ["A orari scelti", "At set hours"],
];
pub const FROM: Both = ["Si accende alle", "Turns on at"];
pub const TO: Both = ["Si spegne alle", "Turns off at"];

pub const COLORS: Both = ["Gestione dei colori", "Color management"];
/// "{name}": the monitor.
pub const COLORS_TEXT: Both = [
    "Come Windows traduce i colori per lo schermo {name}.",
    "How Windows translates the colors for the screen {name}.",
];
pub const PROFILE: Both = ["Profilo colore", "Color profile"];
pub const PROFILE_NOTE: Both = [
    "Un file .icm o .icc, del produttore del monitor o fatto con una sonda.",
    "An .icm or .icc file, from the monitor's maker or made with a probe.",
];
pub const NO_PROFILE: Both = ["Quello di Windows (sRGB)", "Windows' own (sRGB)"];
pub const IMPORT: Both = ["Importa", "Import"];
pub const NOT_A_PROFILE: Both = [
    "Questo file non è un profilo colore: scegline uno .icm o .icc.",
    "This file is not a color profile: pick an .icm or .icc one.",
];
pub const PROFILE_FAILED: Both = [
    "Il profilo colore non è cambiato",
    "The color profile did not change",
];
pub const WIDE: Both = [
    "Gestione automatica del colore per le app",
    "Automatic color management for apps",
];
pub const WIDE_NOTE: Both = [
    "Colori più precisi anche nelle app che non li gestiscono. Con l'HDR acceso ci pensa già l'HDR.",
    "More accurate colors, also in apps that don't manage them. With HDR on, HDR already does it.",
];
pub const CALIBRATE: Both = ["Calibrazione schermo", "Display calibration"];
pub const CALIBRATE_NOTE: Both = [
    "La procedura guidata di Windows per gamma, luminosità, contrasto e grigi. Trascinala sullo schermo da calibrare.",
    "Windows' guided steps for gamma, brightness, contrast and grays. Drag it to the screen to calibrate.",
];
pub const START: Both = ["Avvia", "Start"];

pub const HDR_CALIBRATE: Both = ["Calibra l'HDR", "Calibrate HDR"];
pub const HDR_GET: Both = ["Scarica la calibrazione HDR", "Get HDR calibration"];
/// No screen of the PC has HDR.
pub const HDR_VIDEO_NO_SCREEN: Both = [
    "I video HDR del browser e delle app. Conta solo su uno schermo con l'HDR: qui non ce n'è nessuno collegato.",
    "HDR videos in the browser and in apps. It only counts on a screen with HDR: none is connected here.",
];
