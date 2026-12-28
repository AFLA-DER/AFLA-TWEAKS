//! Texts of the drives' wear (Live monitor).

use super::Both;

pub const TITLE: Both = ["Usura dei dischi", "Disk wear"];
pub const TEXT: Both = [
    "Quello che ogni disco dice di sé. Clicca su un disco per tutti i dettagli.",
    "What each drive says about itself. Click a drive for all the details.",
];
pub const READING: Both = ["Leggo i dischi…", "Reading the drives…"];
pub const NONE: Both = [
    "Windows non elenca nessun disco.",
    "Windows lists no drives.",
];
pub const REFRESH: Both = ["Aggiorna", "Refresh"];
/// In the order of `Verdict`.
pub const VERDICTS: [Both; 4] = [
    ["Si sta guastando", "Failing"],
    ["Da tenere d'occhio", "Keep an eye on it"],
    ["In salute", "Healthy"],
    ["Non lo dice", "It doesn't say"],
];
pub const MEANINGS: [Both; 4] = [
    [
        "Il disco stesso segnala un guasto vicino. Fai subito una copia dei tuoi file e poi cambialo.",
        "The drive itself reports a failure ahead. Copy your files right away, then replace it.",
    ],
    [
        "Ha quasi finito le scritture per cui è garantito, oppure ha perso qualche dato. Funziona ancora: tieni una copia dei file importanti.",
        "It has almost used up the writes it is rated for, or it lost some data. It still works: keep a copy of the important files.",
    ],
    [
        "Nessun problema segnalato. L'usura dice quante delle scritture previste dal produttore sono già state fatte: anche al 100% un disco può continuare a funzionare.",
        "No problems reported. The wear says how many of the writes planned by the maker are already done: a drive can keep working even at 100%.",
    ],
    [
        "Questo disco non comunica il suo stato a Windows. Succede con quelli esterni e con alcuni modelli vecchi.",
        "This drive doesn't tell Windows its state. It happens with external ones and some old models.",
    ],
];
pub const PRO: Both = [
    "Alcuni dischi dicono l'usura solo all'amministratore: si legge in modalità Pro.",
    "Some drives tell their wear only to the administrator: it is read in Pro mode.",
];
pub const SSD: Both = ["SSD", "SSD"];
pub const DISK: Both = ["Disco rigido", "Hard disk"];
pub const DRIVE: Both = ["Disco", "Drive"];
pub const USED: Both = ["Usura", "Wear"];
pub const HOURS: Both = ["Ore d'uso", "Hours of use"];
pub const DEGREES: Both = ["Temperatura", "Temperature"];
pub const WRITTEN: Both = ["Dati scritti", "Data written"];
pub const READ: Both = ["Dati letti", "Data read"];
pub const STARTS: Both = ["Accensioni", "Times turned on"];
pub const CUT_OFF: Both = ["Spegnimenti improvvisi", "Sudden power losses"];
pub const ERRORS: Both = ["Errori sui dati", "Data errors"];
pub const SPARE: Both = ["Celle di riserva", "Spare cells"];
