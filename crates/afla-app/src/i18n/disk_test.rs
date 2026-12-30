//! Texts of the Disk test page.

use super::Both;

/// Simple, normal, technical.
pub const SUBTITLE: [Both; 3] = [
    [
        "Scopri quanto è veloce un disco. I tuoi file non vengono toccati.",
        "See how fast a drive is. Your files are not touched.",
    ],
    [
        "Misura quanto è veloce un disco con le stesse prove di CrystalDiskMark e un solo file temporaneo, cancellato alla fine.",
        "Measures how fast a drive is with the same tests as CrystalDiskMark and a single temporary file, deleted at the end.",
    ],
    [
        "Le prove predefinite di CrystalDiskMark, senza la cache di Windows (NO_BUFFERING), su un solo file temporaneo cancellato alla chiusura. Conta il giro migliore; le scritture grandi si alternano a quelle piccole, così la cache SLC ha il tempo di svuotarsi.",
        "CrystalDiskMark's default tests, without Windows' cache (NO_BUFFERING), on a single temporary file deleted on close. The best round counts; big writes take turns with small ones, so that the SLC cache has the time to empty.",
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
    "Le letture vanno in ordine, le scritture a turno per dare respiro all'SSD: un valore può cambiare fino al suo ultimo giro. Non usare programmi pesanti: cambiano i numeri.",
    "Reads go in order, writes take turns to give the SSD a rest: a number can change until its last round. Don't use heavy programs: they change the numbers.",
];

/// In the order of `Measure::ALL`: name, then what it means.
pub const MEASURES: [(Both, [Both; 3]); 8] = [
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
                "SEQ1M Q8T1: sequenziale, blocchi da 1 MB, 8 richieste insieme.",
                "SEQ1M Q8T1: sequential, 1 MB blocks, 8 requests at once.",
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
                "SEQ1M Q8T1: sequenziale, blocchi da 1 MB, 8 richieste insieme.",
                "SEQ1M Q8T1: sequential, 1 MB blocks, 8 requests at once.",
            ],
        ],
    ),
    (
        ["Lettura, un blocco alla volta", "Read, one block at a time"],
        [
            [
                "Un programma comune che apre un file grande.",
                "An ordinary program opening a big file.",
            ],
            [
                "Un file grande letto un pezzo dopo l'altro, come fanno molti programmi.",
                "A big file read piece after piece, as many programs do.",
            ],
            [
                "SEQ1M Q1T1: sequenziale, blocchi da 1 MB, una richiesta alla volta.",
                "SEQ1M Q1T1: sequential, 1 MB blocks, one request at a time.",
            ],
        ],
    ),
    (
        [
            "Scrittura, un blocco alla volta",
            "Write, one block at a time",
        ],
        [
            [
                "Un programma comune che salva un file grande.",
                "An ordinary program saving a big file.",
            ],
            [
                "Un file grande scritto un pezzo dopo l'altro, come fanno molti programmi.",
                "A big file written piece after piece, as many programs do.",
            ],
            [
                "SEQ1M Q1T1: sequenziale, blocchi da 1 MB, una richiesta alla volta.",
                "SEQ1M Q1T1: sequential, 1 MB blocks, one request at a time.",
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
                "RND4K Q32T1: casuale, blocchi da 4 KB, 32 richieste insieme.",
                "RND4K Q32T1: random, 4 KB blocks, 32 requests at once.",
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
                "RND4K Q32T1: casuale, blocchi da 4 KB, 32 richieste insieme.",
                "RND4K Q32T1: random, 4 KB blocks, 32 requests at once.",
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
                "RND4K Q1T1: casuale, blocchi da 4 KB, una richiesta alla volta.",
                "RND4K Q1T1: random, 4 KB blocks, one request at a time.",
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
                "RND4K Q1T1: casuale, blocchi da 4 KB, una richiesta alla volta.",
                "RND4K Q1T1: random, 4 KB blocks, one request at a time.",
            ],
        ],
    ),
];
/// "{count}": small blocks a second.
pub const BLOCKS: Both = ["{count} al secondo", "{count} a second"];

pub const HISTORY: Both = ["Prove salvate", "Saved tests"];
pub const HISTORY_TEXT: Both = [
    "Aprine una per rivedere tutti i numeri, o mettila a confronto con quella sullo schermo.",
    "Open one to see all its numbers again, or compare it with the one on screen.",
];
pub const DELETE: Both = ["Elimina", "Delete"];
pub const DELETE_ALL: Both = ["Elimina tutte", "Delete all"];
/// After the first click.
pub const DELETE_SURE: Both = ["Sicuro? Elimina", "Sure? Delete"];
pub const OPEN: Both = ["Apri", "Open"];
pub const SHOWN: Both = ["Sullo schermo", "On screen"];
pub const COMPARED: Both = ["A confronto", "Compared"];
pub const COMPARE: Both = ["Confronta", "Compare"];
pub const COMPARISON: Both = ["Confronto", "Comparison"];
pub const COMPARE_CLOSE: Both = ["Chiudi il confronto", "Close the comparison"];
pub const DOWN: Both = ["Verticale", "Vertical"];
pub const ACROSS: Both = ["Orizzontale", "Horizontal"];
pub const OTHER_FILE: Both = [
    "Le due prove usano un file di grandezza diversa: con un file più grande è normale che i numeri siano più bassi.",
    "The two tests use files of different sizes: with a bigger file lower numbers are normal.",
];
/// The test that is running.
pub const THIS: Both = ["Questa prova", "This test"];
pub const NOW: Both = ["Adesso", "Now"];
/// The drive is given a moment before the next measure.
pub const RESTS: Both = ["Pausa per il disco", "The drive is resting"];
pub const ROUND: Both = ["Giro {n} di {of}", "Round {n} of {of}"];
/// "{speed}": the slowest round, of a read and of a write.
pub const PAUSE: [Both; 2] = [
    [
        "In un giro è scesa a {speed}: qualcos'altro usava il disco.",
        "In one round it went down to {speed}: something else was using the drive.",
    ],
    [
        "In un giro è scesa a {speed}: succede quando la memoria veloce dell'SSD finisce, e prima se il disco è quasi pieno.",
        "In one round it went down to {speed}: it happens when the SSD's quick memory is over, and sooner if the drive is almost full.",
    ],
];
pub const NORMAL_CHANGES: Both = [
    "Differenze fino al 10% sono normali. Un SSD quasi pieno, caldo o appena usato molto scrive più piano.",
    "Differences up to 10% are normal. An SSD that is almost full, hot or just heavily used writes more slowly.",
];
