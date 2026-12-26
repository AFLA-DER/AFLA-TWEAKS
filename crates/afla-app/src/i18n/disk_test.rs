//! Texts of the Disk test page.

use super::Both;

/// Simple, normal, technical.
pub const SUBTITLE: [Both; 3] = [
    [
        "Scopri quanto è veloce un disco. I tuoi file non vengono toccati.",
        "See how fast a drive is. Your files are not touched.",
    ],
    [
        "Misura la velocità di lettura e scrittura di un disco con un solo file temporaneo, cancellato alla fine.",
        "Measures how fast a drive reads and writes with a single temporary file, deleted at the end.",
    ],
    [
        "Letture e scritture senza la cache di Windows (NO_BUFFERING, WRITE_THROUGH) su un solo file temporaneo, cancellato alla chiusura.",
        "Reads and writes without Windows' cache (NO_BUFFERING, WRITE_THROUGH) on a single temporary file, deleted on close.",
    ],
];
pub const DRIVE: Both = ["Disco", "Drive"];
pub const FREE: Both = ["liberi", "free"];
pub const SIZE: Both = ["File di prova", "Test file"];
pub const REPEATS: Both = ["Ripetizioni", "Repetitions"];
/// "{size}", "{drive}".
pub const WRITES: Both = [
    "Questa prova scrive al massimo {size} su {drive} e poi cancella il file, anche se la fermi.",
    "This test writes {size} at most on {drive}, then deletes the file, even if you stop it.",
];
pub const WEAR: Both = [
    "Ogni scrittura consuma un po' gli SSD e le chiavette. Una prova ogni tanto non conta, decine al giorno sì.",
    "Every write wears SSDs and sticks a little. A test now and then doesn't matter, dozens a day do.",
];
/// "{size}": the room it needs.
pub const NO_ROOM: Both = [
    "Non c'è abbastanza spazio: servono {size} liberi, per non riempire il disco. Scegli un file più piccolo o libera spazio.",
    "There isn't enough room: {size} must be free, so that the drive doesn't fill up. Choose a smaller file or free some space.",
];
pub const START: Both = ["Avvia la prova", "Start the test"];
pub const STOP: Both = ["Ferma", "Stop"];
pub const FILLING: Both = ["Preparo il file di prova", "Preparing the test file"];
pub const STOPPED: Both = [
    "Prova del disco fermata: il file temporaneo è stato cancellato.",
    "Disk test stopped: the temporary file was deleted.",
];
pub const DONE: Both = ["Prova del disco finita", "Disk test done"];
pub const FAILED: Both = ["Prova del disco non riuscita", "The disk test failed"];
pub const BUSY: Both = [
    "Durante la prova non usare programmi pesanti: cambiano i numeri.",
    "Don't use heavy programs during the test: they change the numbers.",
];

/// In the order of `Measure::ALL`: name, then what it means.
pub const MEASURES: [(Both, [Both; 3]); 6] = [
    (
        ["Lettura", "Read"],
        [
            [
                "Aprire o copiare un file grande, come un film.",
                "Opening or copying a big file, like a movie.",
            ],
            [
                "File grandi letti di seguito: video, copie, caricamento dei giochi.",
                "Big files read in order: videos, copies, loading games.",
            ],
            [
                "Sequenziale, blocchi da 1 MB, 8 richieste insieme.",
                "Sequential, 1 MB blocks, 8 requests at once.",
            ],
        ],
    ),
    (
        ["Scrittura", "Write"],
        [
            ["Salvare un file grande.", "Saving a big file."],
            [
                "File grandi scritti di seguito: copie, download, registrazioni.",
                "Big files written in order: copies, downloads, recordings.",
            ],
            [
                "Sequenziale, blocchi da 1 MB, 8 richieste insieme.",
                "Sequential, 1 MB blocks, 8 requests at once.",
            ],
        ],
    ),
    (
        ["Lettura, molti file piccoli", "Read, many small files"],
        [
            [
                "Tanti programmi che leggono insieme.",
                "Many programs reading at once.",
            ],
            [
                "Tante piccole letture insieme, come quando Windows ha molto da fare.",
                "Many small reads at once, as when Windows is very busy.",
            ],
            [
                "Casuale, blocchi da 4 KB, 32 richieste insieme.",
                "Random, 4 KB blocks, 32 requests at once.",
            ],
        ],
    ),
    (
        ["Scrittura, molti file piccoli", "Write, many small files"],
        [
            [
                "Tanti programmi che salvano insieme.",
                "Many programs saving at once.",
            ],
            [
                "Tante piccole scritture insieme, come durante un'installazione.",
                "Many small writes at once, as during an installation.",
            ],
            [
                "Casuale, blocchi da 4 KB, 32 richieste insieme.",
                "Random, 4 KB blocks, 32 requests at once.",
            ],
        ],
    ),
    (
        [
            "Lettura, un file piccolo alla volta",
            "Read, one small file at a time",
        ],
        [
            [
                "Il numero che senti di più: avvio di Windows e dei programmi.",
                "The number you feel most: starting Windows and programs.",
            ],
            [
                "Una piccola lettura alla volta: conta per l'avvio di Windows e dei programmi.",
                "One small read at a time: it matters when Windows and programs start.",
            ],
            [
                "Casuale, blocchi da 4 KB, una richiesta alla volta.",
                "Random, 4 KB blocks, one request at a time.",
            ],
        ],
    ),
    (
        [
            "Scrittura, un file piccolo alla volta",
            "Write, one small file at a time",
        ],
        [
            [
                "Salvare documenti e impostazioni.",
                "Saving documents and settings.",
            ],
            [
                "Una piccola scrittura alla volta: documenti, impostazioni, database.",
                "One small write at a time: documents, settings, databases.",
            ],
            [
                "Casuale, blocchi da 4 KB, una richiesta alla volta.",
                "Random, 4 KB blocks, one request at a time.",
            ],
        ],
    ),
];
/// "{count}": small blocks a second.
pub const BLOCKS: Both = ["{count} al secondo", "{count} a second"];

pub const HISTORY: Both = ["Prove salvate", "Saved tests"];
pub const HISTORY_TEXT: Both = [
    "Scegli con quale prova confrontare l'ultima. Si confrontano solo prove con un file della stessa grandezza.",
    "Choose which test to compare the last one with. Only tests with a file of the same size are compared.",
];
pub const LAST: Both = ["Ultima", "Last"];
pub const COMPARED: Both = ["A confronto", "Compared"];
pub const COMPARE: Both = ["Confronta", "Compare"];
/// "{when}": the test it is compared with.
pub const AGAINST: Both = ["Confronto con {when}", "Compared with {when}"];
pub const NORMAL_CHANGES: Both = [
    "Differenze fino al 10% sono normali. Un SSD quasi pieno, caldo o appena usato molto scrive più piano.",
    "Differences up to 10% are normal. An SSD that is almost full, hot or just heavily used writes more slowly.",
];
