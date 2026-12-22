//! Texts of the Power page.

use super::Both;

pub const SUBTITLE: Both = [
    "Scegli il piano energetico e cambialo con un clic: processore, schermo, sospensione e tutto il resto.",
    "Choose the power plan and change it with a click: processor, screen, sleep and everything else.",
];
pub const READING: Both = ["Leggo i piani energetici…", "Reading the power plans…"];
pub const PLANS: Both = ["I tuoi piani", "Your plans"];
pub const PLANS_TEXT: Both = [
    "Quello in uso decide ora come il PC consuma. Clicca su un piano per vedere e cambiare le sue impostazioni.",
    "The one in use decides how the PC consumes power now. Click a plan to see and change its settings.",
];
pub const IN_USE: Both = ["In uso", "In use"];
pub const OURS: Both = ["Creato qui", "Made here"];
pub const USE: Both = ["Usa", "Use"];
pub const COPY: Both = ["Duplica", "Duplicate"];
pub const RENAME: Both = ["Rinomina", "Rename"];
pub const DELETE: Both = ["Elimina", "Delete"];
pub const COPY_NAME: Both = ["(copia)", "(copy)"];
pub const NAME: Both = ["Nome del piano", "Plan name"];
pub const SAVE: Both = ["Salva", "Save"];
pub const DELETE_TITLE: Both = ["Eliminare questo piano?", "Delete this plan?"];
pub const DELETE_TEXT: Both = [
    "Il piano \"{name}\" e le sue impostazioni spariscono da Windows. Non si può annullare.",
    "The plan \"{name}\" and its settings disappear from Windows. This can't be undone.",
];
pub const SUGGESTED: Both = ["Piani consigliati", "Suggested plans"];
pub const SUGGESTED_TEXT: Both = [
    "L'app li crea accanto ai tuoi, partendo dal \"Bilanciato\" di Windows: i tuoi piani restano come sono.",
    "The app makes them next to yours, starting from Windows' \"Balanced\": your plans stay as they are.",
];
pub const FITS: Both = ["Adatto a questo PC", "Fits this PC"];
/// In the order of `Suggested::ALL`.
pub const SUGGESTED_NAMES: [Both; 2] = [["PC fisso", "Desktop PC"], ["Portatile", "Laptop"]];
pub const PLAN_NAMES: [Both; 2] = [
    ["AFLA · Fisso", "AFLA · Desktop"],
    ["AFLA · Portatile", "AFLA · Laptop"],
];
pub const SUGGESTED_FACTS: [[Both; 3]; 2] = [
    [
        [
            "Processore fino al 100%, che a riposo rallenta fino al 5%",
            "Processor up to 100%, slowing down to 5% at rest",
        ],
        [
            "Dischi, PCI Express e PC sempre pronti, senza sospensione",
            "Disks, PCI Express and the PC always ready, with no sleep",
        ],
        [
            "Schermo spento dopo 15 minuti",
            "Screen off after 15 minutes",
        ],
    ],
    [
        [
            "Processore al massimo al 99%: meno calore e ventole più silenziose",
            "Processor capped at 99%: less heat and quieter fans",
        ],
        [
            "A batteria: schermo spento dopo 3 minuti, sospensione dopo 10",
            "On battery: screen off after 3 minutes, sleep after 10",
        ],
        [
            "Collegato: schermo spento dopo 10 minuti, sospensione dopo 30",
            "Plugged in: screen off after 10 minutes, sleep after 30",
        ],
    ],
];
pub const CREATE: Both = ["Crea e usa", "Create and use"];
pub const SETTINGS_OF: Both = ["Impostazioni di \"{name}\"", "Settings of \"{name}\""];
pub const PROCESSOR: Both = ["Processore", "Processor"];
pub const COOLER: Both = [
    "Per temperature più basse metti il massimo al 99% invece del 100%: di solito spegne il turbo boost. Il processore scalda molto meno e perde un po' di velocità nei lavori pesanti.",
    "For lower temperatures set the maximum to 99% instead of 100%: it usually turns turbo boost off. The processor runs much cooler and loses some speed in heavy work.",
];
pub const MAXIMUM: Both = ["Massimo", "Maximum"];
pub const MINIMUM: Both = ["Minimo", "Minimum"];
/// Plugged in, then on battery.
pub const SUPPLY: [Both; 2] = [["Collegato", "Plugged in"], ["A batteria", "On battery"]];
pub const MAIN: Both = ["Le più usate", "The most used"];
pub const ALL: Both = ["Tutte le impostazioni", "All settings"];
pub const ALL_TEXT: Both = [
    "Tutto quello che Windows ha nelle impostazioni avanzate del piano.",
    "Everything Windows has in the plan's advanced settings.",
];
pub const HIDDEN: Both = [
    "Anche quelle nascoste da Windows",
    "Also those Windows hides",
];
pub const HIDDEN_BADGE: Both = ["Nascosta", "Hidden"];
pub const OTHER_GROUP: Both = ["Altro", "Other"];
pub const NEVER: Both = ["Mai", "Never"];
pub const TYPED: Both = ["Un altro valore", "Another value"];
pub const TYPED_MINUTES: Both = ["Un altro valore, in minuti", "Another value, in minutes"];
pub const TYPED_HINT: Both = ["Premi Invio per applicarlo.", "Press Enter to apply it."];
pub const BEFORE: Both = ["Prima della tua modifica:", "Before your change:"];
pub const RESTORE: Both = ["Rimetti com'era", "Put it back"];
pub const RESTORE_ALL: Both = ["Rimetti il piano com'era", "Put the plan back"];
pub const CHANGED: Both = ["Modificata", "Changed"];
pub const NO_DESCRIPTION: Both = [
    "Windows non ha una descrizione per questa impostazione.",
    "Windows has no description for this setting.",
];
pub const TWEAKS: Both = [
    "Ibernazione, avvio rapido, USB e Wi-Fi si cambiano anche da Tweak, categoria Energia.",
    "Hibernation, fast startup, USB and Wi-Fi can also be changed from Tweaks, Power category.",
];
pub const OPEN_TWEAKS: Both = ["Apri Tweak", "Open Tweaks"];
pub const DONE_USE: Both = ["Piano in uso", "Plan in use"];
pub const DONE_COPY: Both = ["Piano creato", "Plan created"];
pub const DONE_NAME: Both = ["Piano rinominato", "Plan renamed"];
pub const DONE_DELETE: Both = ["Piano eliminato", "Plan deleted"];
pub const DONE_RESTORE: Both = ["Piano rimesso com'era", "Plan put back as it was"];
