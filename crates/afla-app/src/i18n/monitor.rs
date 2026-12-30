//! Texts of the Live monitor page.

use afla_core::memory::Profile;
use afla_core::monitor::{Part, Quantity};

use super::Both;

pub const SUBTITLE: Both = [
    "Uso, frequenze, temperature, potenza e traffico del PC, adesso.",
    "The PC's use, frequencies, temperatures, power and traffic, right now.",
];
pub const GRAPHS: Both = ["Grafici", "Graphs"];
pub const COMPLETE: Both = ["Completa", "Complete"];
pub const LENGTH: Both = ["Durata della misura", "Length of the measurement"];
pub const OTHER: Both = ["Altro", "Other"];
pub const MINUTES: Both = ["min", "min"];
pub const START: Both = ["Avvia la misura", "Start measuring"];
pub const STOP: Both = ["Ferma", "Stop"];
pub const RESET: Both = ["Azzera", "Start over"];
pub const COPY: Both = ["Copia i risultati", "Copy the results"];
pub const COPIED: Both = ["Risultati copiati", "Results copied"];
pub const LIVE: Both = [
    "Minimi, medi e massimi degli ultimi {time}. Con \"Avvia la misura\" li conti per il tempo che vuoi.",
    "Lowest, average and highest of the last {time}. \"Start measuring\" counts them for as long as you want.",
];
pub const RUNNING: Both = [
    "Misura in corso: {time} di {limit}. Continua anche se cambi pagina o riduci la finestra.",
    "Measuring: {time} of {limit}. It goes on even if you change page or minimize the window.",
];
pub const DONE: Both = ["Misura finita: {time}", "Measurement finished: {time}"];
pub const DONE_NOTICE: Both = [
    "Misura finita. I minimi, i medi e i massimi sono in Monitor live, vista completa.",
    "Measurement finished. The lowest, average and highest values are in Live monitor, complete view.",
];
pub const CORES: Both = [
    "Mostra ogni thread del processore",
    "Show every processor thread",
];
pub const CORES_TEXT: Both = [
    "Una riga per ogni thread nella vista Completa.",
    "A row for every thread in the Complete view.",
];
/// Before the processor's name.
pub const PROCESSOR: Both = [
    "{cores} core, {threads} thread",
    "{cores} cores, {threads} threads",
];
pub const TRAFFIC: Both = ["Velocità di rete", "Network speed"];
pub const TRAFFIC_TEXT: Both = [
    "Gli operatori la dicono in bit, i download in byte: un byte sono 8 bit.",
    "Providers give it in bits, downloads in bytes: a byte is 8 bits.",
];
pub const BYTES: Both = ["Byte", "Bytes"];
pub const BITS: Both = ["Bit", "Bits"];
pub const COLUMNS: [Both; 5] = [
    ["Sensore", "Sensor"],
    ["Adesso", "Now"],
    ["Minimo", "Lowest"],
    ["Medio", "Average"],
    ["Massimo", "Highest"],
];
pub const READING: Both = ["Lettura dei sensori in corso", "Reading the sensors"];
pub const FAILED: Both = [
    "Windows non dà i contatori delle prestazioni. In Riparazioni puoi ricostruire WMI, poi riavvia il PC.",
    "Windows doesn't give its performance counters. In Repairs you can rebuild WMI, then restart the PC.",
];
pub const HOT: Both = [
    "Il processore è molto caldo. In Energia puoi limitarlo al 99%: di solito scalda molto meno e perde poca velocità.",
    "The processor is very hot. In Power you can cap it at 99%: it usually runs much cooler and loses little speed.",
];
pub const OPEN_POWER: Both = ["Apri Energia", "Open Power"];
pub const ABOUT: Both = [
    "La temperatura del processore è quella che il firmware del PC dichiara a Windows, non quella di ogni core. Se una voce manca, il tuo PC non la comunica.",
    "The processor's temperature is the one the PC's firmware gives Windows, not that of each core. If an entry is missing, your PC doesn't provide it.",
];

pub const ABOUT_CORES: Both = [
    "Le temperature del processore e dei suoi core arrivano dai suoi sensori, letti con PawnIO. Se una voce manca, il tuo PC non la comunica.",
    "The temperatures of the processor and its cores come from its own sensors, read with PawnIO. If an entry is missing, your PC doesn't provide it.",
];
pub const CORES_SHOWN: Both = ["Temperatura dei core", "Temperature of the cores"];
/// The processor is not in `afla_core::core_temps`; "{table}" says which one it
/// is to whoever adds it.
pub const CORES_UNKNOWN: Both = [
    "L'app non conosce ancora le temperature dei singoli core di questo processore (tabella {table}): vedi solo quella complessiva.",
    "The app doesn't know the temperature of each core of this processor yet (table {table}): you only see the overall one.",
];
/// No core gave a reading, and there is no table to name.
pub const CORES_SILENT: Both = [
    "I singoli core di questo processore non danno la loro temperatura all'app: vedi solo quella complessiva.",
    "The cores of this processor don't give the app their temperature: you only see the overall one.",
];
pub const CORES_PARTLY: Both = [
    "Hanno risposto {read} core su {cores}: gli altri non danno una temperatura valida in questo momento.",
    "{read} cores out of {cores} answered: the others give no valid temperature right now.",
];
pub const CORES_FAILED: Both = [
    "Temperature dei core non lette",
    "Core temperatures not read",
];

pub const CORE_TEMPS: Both = ["Temperatura di ogni core", "Temperature of each core"];
pub const CORE_TEMPS_TEXT: Both = [
    "Windows non la dà ai programmi. L'app la legge con PawnIO, un driver gratuito e aperto che si installa solo dopo il tuo sì, e la mostra in Monitor live.",
    "Windows doesn't give it to programs. The app reads it with PawnIO, a free and open driver installed only after your yes, and shows it in Live monitor.",
];
pub const CORE_PRO: Both = ["Serve la modalità Pro", "It needs Pro mode"];
/// Asked without the resident that has the administrator's rights.
pub const NEEDS_RIGHTS: Both = [
    "serve la modalità Pro con i permessi di amministratore.",
    "it needs Pro mode with administrator rights.",
];
/// While it turns on, step by step.
pub const CORE_WORK: [Both; 4] = [
    ["Installo PawnIO…", "Installing PawnIO…"],
    ["Scarico i moduli…", "Downloading the modules…"],
    ["Provo a leggere…", "Trying to read…"],
    ["Disinstallo PawnIO…", "Uninstalling PawnIO…"],
];
pub const PAWNIO: Both = [
    "Temperature del processore: PawnIO",
    "Processor temperatures: PawnIO",
];
pub const PAWNIO_TEXT: Both = [
    "Un driver gratuito e aperto, obbligatorio per leggere le temperature di ogni core. L'app lo usa solo per leggere: queste e, se lo chiedi, il chip della RAM.",
    "A free and open driver, required to read the temperature of each core. The app only uses it to read: these and, if you ask, the RAM's chip.",
];
/// In the first-run setup: going on installs it.
pub const PAWNIO_SETUP: Both = [
    "Obbligatorio per leggere le temperature di ogni core. Andando avanti l'app installa PawnIO, un driver gratuito, e accetti la sua licenza.\nWindows ti chiederà i diritti di amministratore. PawnIO è firmato, ha il codice aperto e lavora dentro Windows con i diritti più alti; l'app lo usa solo per leggere. Arriva con WinGet, e i suoi moduli firmati da GitHub: Microsoft e GitHub ricevono l'indirizzo IP del PC. Senza PawnIO il resto dell'app funziona. Lo disinstalli quando vuoi da Impostazioni › Permessi.",
    "Required to read the temperature of each core. Going on, the app installs PawnIO, a free driver, and you accept its license.\nWindows will ask for administrator rights. PawnIO is signed, has open source code and works inside Windows with the highest rights; the app only uses it to read. It comes with WinGet, and its signed modules from GitHub: Microsoft and GitHub receive the PC's IP address. Without PawnIO the rest of the app works. Uninstall it any time in Settings › Permissions.",
];
/// The same line in Base, where the setup installs nothing.
pub const PAWNIO_SETUP_BASE: Both = [
    "Obbligatorio per leggere le temperature di ogni core. È un driver gratuito e aperto, e funziona solo in modalità Pro: se passi a Pro, lo installi da Monitor live.",
    "Required to read the temperature of each core. It is a free and open driver and works only in Pro mode: if you switch to Pro, install it from Live monitor.",
];
/// What the temperatures still need, in the order of `Missing`.
pub const PAWNIO_NEEDED: [Both; 3] = [
    [
        "Per leggerle serve PawnIO, un driver gratuito e aperto.",
        "Reading them takes PawnIO, a free and open driver.",
    ],
    [
        "PawnIO è installato: mancano i suoi moduli firmati (84 KB).",
        "PawnIO is installed: its signed modules are missing (84 KB).",
    ],
    [
        "PawnIO è installato e la lettura è spenta.",
        "PawnIO is installed and the reading is off.",
    ],
];
pub const PAWNIO_GET: [Both; 3] = [
    ["Installa PawnIO", "Install PawnIO"],
    ["Scarica i moduli", "Download the modules"],
    ["Leggi le temperature", "Read the temperatures"],
];
pub const PAWNIO_REMOVE: Both = ["Disinstalla", "Uninstall"];
pub const PAWNIO_REMOVE_ASK: Both = ["Disinstallare PawnIO?", "Uninstall PawnIO?"];
pub const PAWNIO_REMOVE_TEXT: Both = [
    "L'app non leggerà più le temperature di ogni core né il chip della RAM. PawnIO è uno solo per tutto il PC: se lo usa anche un altro programma, per esempio per le ventole, smetterà di funzionare anche lì.\n\nPuoi reinstallarlo quando vuoi da Monitor live.",
    "The app will no longer read the temperature of each core or the RAM's chip. There is one PawnIO for the whole PC: if another program uses it too, for example for the fans, it will stop working there as well.\n\nYou can install it again any time from Live monitor.",
];
pub const PAWNIO_REMOVED: Both = ["PawnIO disinstallato", "PawnIO uninstalled"];
pub const PAWNIO_KEPT: Both = ["PawnIO non disinstallato", "PawnIO not uninstalled"];
pub const CORE_ASK: [Both; 2] = [
    ["Installare PawnIO?", "Install PawnIO?"],
    [
        "Scaricare i moduli di PawnIO?",
        "Download PawnIO's modules?",
    ],
];
pub const CORE_ASK_TEXT: [Both; 2] = [
    [
        "PawnIO è un programma a parte, gratuito e con il codice aperto: un driver firmato che permette di leggere i sensori del processore. Lavora dentro Windows con i diritti più alti, perciò installalo solo se ti serve.\n\nL'app lo installa con WinGet, poi scarica da GitHub i suoi moduli firmati (84 KB) e ne controlla l'impronta. Microsoft e GitHub ricevono l'indirizzo IP del PC. Windows ti chiederà i diritti di amministratore. Se continui accetti la licenza di PawnIO.\n\nL'app lo usa solo per leggere. Lo disinstalli quando vuoi da Impostazioni › Permessi.",
        "PawnIO is a separate program, free and with open source code: a signed driver that lets programs read the processor's sensors. It works inside Windows with the highest rights, so install it only if you need it.\n\nThe app installs it with WinGet, then downloads its signed modules from GitHub (84 KB) and checks their fingerprint. Microsoft and GitHub receive the PC's IP address. Windows will ask for administrator rights. By going on you accept PawnIO's license.\n\nThe app only uses it to read. Uninstall it any time in Settings › Permissions.",
    ],
    [
        "PawnIO è già su questo PC. L'app scarica da GitHub i suoi moduli firmati (84 KB), ne controlla l'impronta e li tiene in una cartella protetta. GitHub riceve l'indirizzo IP del PC.\n\nL'app li usa solo per leggere le temperature. Per tornare indietro spegni questa voce.",
        "PawnIO is already on this PC. The app downloads its signed modules from GitHub (84 KB), checks their fingerprint and keeps them in a protected folder. GitHub receives the PC's IP address.\n\nThe app only uses them to read the temperatures. To go back, turn this off.",
    ],
];
pub const CORE_YES: [Both; 2] = [
    ["Installa e attiva", "Install and turn on"],
    ["Scarica e attiva", "Download and turn on"],
];
pub const CORE_ON: Both = [
    "Temperature di {cores} core attive: le trovi in Monitor live.",
    "Temperatures of {cores} cores on: find them in Live monitor.",
];
pub const CORE_ONLY_PACKAGE: Both = [
    "Attiva, ma di questo processore l'app sa leggere solo la temperatura complessiva.",
    "On, but the app can only read this processor's overall temperature.",
];
pub const CORE_FAILED: Both = [
    "Temperature dei core non attivate",
    "Core temperatures not turned on",
];
/// Told when another window of the app did it.
pub const CORE_ELSEWHERE: Both = ["Moduli di PawnIO scaricati", "PawnIO's modules downloaded"];

pub fn part(part: Part) -> Both {
    match part {
        Part::Cpu => ["Processore", "Processor"],
        Part::Memory => ["Memoria", "Memory"],
        Part::Gpu(_) => ["Scheda video", "Graphics card"],
        Part::Disk(_) => ["Disco", "Disk"],
        Part::Network => ["Rete", "Network"],
        Part::Battery => ["Batteria", "Battery"],
    }
}

pub const MODULES: Both = ["Moduli", "Modules"];
/// "{used}": the slots with a module; "{slots}": all of them.
pub const SLOTS: Both = [
    "{used} slot occupati su {slots}",
    "{used} of {slots} slots in use",
];
pub const SOLDERED: Both = ["saldati alla scheda madre", "soldered to the motherboard"];
pub const SLOTS_UNKNOWN: Both = [
    "Il firmware di questo PC non elenca i moduli: non si può sapere quanti sono.",
    "This PC's firmware doesn't list the modules: there is no way to know how many there are.",
];
pub const EMPTY_SLOT: Both = ["Libero", "Free"];
/// "{number}": counted from 1.
pub const SLOT: Both = ["Slot {number}", "Slot {number}"];
/// "{speed}": in MT/s.
pub const RATED: Both = ["dichiarato per {speed}", "declared for {speed}"];
pub const PROFILE: Both = ["Profilo XMP o EXPO", "XMP or EXPO profile"];

pub const RAM_READ: Both = ["Leggi dal chip", "Read from the chip"];
pub const RAM_AGAIN: Both = ["Rileggi dal chip", "Read the chip again"];
pub const RAM_READ_TEXT: Both = [
    "I profili sono scritti nel chip dei moduli. L'app li legge con PawnIO: gira la pagina del chip e poi la rimette, senza toccare i dati salvati. Provato finora solo su DDR5 con processore AMD.",
    "The profiles are written in the modules' chip. The app reads them with PawnIO: it turns the chip's page and then puts it back, without touching the saved data. Tried so far only on DDR5 with an AMD processor.",
];
pub const RAM_ASK_TEXT: [Both; 2] = [
    [
        "PawnIO è un programma a parte, gratuito e con il codice aperto: un driver firmato che permette di leggere i componenti del PC. Lavora dentro Windows con i diritti più alti, perciò installalo solo se ti serve.\n\nL'app lo installa con WinGet, poi scarica da GitHub i suoi moduli firmati (84 KB) e ne controlla l'impronta. Microsoft e GitHub ricevono l'indirizzo IP del PC. Windows ti chiederà i diritti di amministratore. Se continui accetti la licenza di PawnIO.\n\nCon PawnIO l'app legge il chip dei moduli di RAM. Per arrivare ai profili deve girare la pagina del chip: è l'unica cosa che scrive, e alla fine la rimette com'era. Lo disinstalli quando vuoi da Impostazioni › Permessi.",
        "PawnIO is a separate program, free and with open source code: a signed driver that lets programs read the PC's parts. It works inside Windows with the highest rights, so install it only if you need it.\n\nThe app installs it with WinGet, then downloads its signed modules from GitHub (84 KB) and checks their fingerprint. Microsoft and GitHub receive the PC's IP address. Windows will ask for administrator rights. By going on you accept PawnIO's license.\n\nWith PawnIO the app reads the chip of the RAM modules. To reach the profiles it has to turn the chip's page: it is the only thing it writes, and at the end it puts it back. Uninstall it any time in Settings › Permissions.",
    ],
    [
        "PawnIO è già su questo PC. L'app scarica da GitHub i suoi moduli firmati (84 KB), ne controlla l'impronta e li tiene in una cartella protetta. GitHub riceve l'indirizzo IP del PC.\n\nPoi legge il chip dei moduli di RAM. Per arrivare ai profili deve girare la pagina del chip: è l'unica cosa che scrive, e alla fine la rimette com'era.",
        "PawnIO is already on this PC. The app downloads its signed modules from GitHub (84 KB), checks their fingerprint and keeps them in a protected folder. GitHub receives the PC's IP address.\n\nThen it reads the chip of the RAM modules. To reach the profiles it has to turn the chip's page: it is the only thing it writes, and at the end it puts it back.",
    ],
];
pub const RAM_YES: [Both; 2] = [
    ["Installa e leggi", "Install and read"],
    ["Scarica e leggi", "Download and read"],
];
pub const RAM_DONE: Both = [
    "Chip della RAM letto: il profilo è nella scheda della memoria.",
    "RAM chip read: the profile is in the memory card.",
];
pub const RAM_NOT_BACK: Both = [
    "La pagina del chip della RAM non è tornata com'era. Non riavviare il PC: salva il lavoro, spegnilo del tutto, stacca l'alimentazione per qualche secondo e riaccendilo.",
    "The RAM chip's page did not go back. Don't restart the PC: save your work, shut it down completely, unplug the power for a few seconds and turn it on again.",
];
pub const RAM_FAILED: Both = ["Chip della RAM non letto", "RAM chip not read"];

/// What can be said of the profile, and why.
pub fn profile(profile: Profile, at: usize) -> (&'static str, String) {
    let [state, why] = profile_words(profile);
    let (best, now) = match profile {
        Profile::On(speed) | Profile::Same(speed) => (speed, speed),
        Profile::Off { best, now } | Profile::Other { best, now } => (best, now),
        _ => (0, 0),
    };
    let why = why[at]
        .replace("{best}", &format!("{best} MT/s"))
        .replace("{now}", &format!("{now} MT/s"));
    (state[at], why)
}

/// "{best}": the speed of the profile; "{now}": the one in use.
fn profile_words(profile: Profile) -> [Both; 2] {
    match profile {
        Profile::ProbablyOn => [
            ["Probabilmente attivo", "Probably on"],
            [
                "La memoria va più veloce della velocità dichiarata.",
                "The memory runs faster than its declared speed.",
            ],
        ],
        Profile::AtMost => [
            ["Probabilmente attivo", "Probably on"],
            [
                "La memoria va alla velocità massima che dichiara, e di solito a questa velocità si arriva solo con un profilo.",
                "The memory runs at the highest speed it declares, and that speed is usually reached only with a profile.",
            ],
        ],
        Profile::Standard => [
            ["Non si può sapere", "There is no way to know"],
            [
                "La memoria va già alla velocità massima che dichiara, ma a questa velocità vanno anche i moduli senza profilo, come quelli di molti portatili.",
                "The memory already runs at the highest speed it declares, but modules without a profile, like those of many laptops, run at this speed too.",
            ],
        ],
        Profile::Absent => [
            ["Nessun profilo", "No profile"],
            [
                "Letto dal chip: questi moduli non hanno un profilo XMP o EXPO. Nel BIOS non c'è niente da accendere.",
                "Read from the chip: these modules have no XMP or EXPO profile. There is nothing to turn on in the BIOS.",
            ],
        ],
        Profile::On(_) => [
            ["Quasi certamente attivo", "Almost certainly on"],
            [
                "Letto dal chip: la memoria va a {now}, la velocità di un suo profilo, più alta di quella di base. Quale profilo è scelto si vede solo nel BIOS.",
                "Read from the chip: the memory runs at {now}, the speed of one of its profiles, higher than the base one. Only the BIOS shows which profile is chosen.",
            ],
        ],
        Profile::Off { .. } => [
            ["Quasi certamente spento", "Almost certainly off"],
            [
                "Letto dal chip: c'è un profilo da {best}, ma la memoria va a {now}. Si accende nel BIOS, non da qui. A volte il limite è del processore o della scheda madre.",
                "Read from the chip: there is a profile for {best}, but the memory runs at {now}. It is turned on in the BIOS, not here. Sometimes the limit is the processor's or the motherboard's.",
            ],
        ],
        Profile::Same(_) => [
            ["Non si può sapere", "There is no way to know"],
            [
                "Letto dal chip: il profilo va a {best}, come senza profilo. Dalla velocità non si capisce se è attivo: si vede nel BIOS.",
                "Read from the chip: the profile runs at {best}, the same as without it. The speed doesn't tell whether it is on: the BIOS shows it.",
            ],
        ],
        Profile::Other { .. } => [
            ["Velocità diversa dai profili", "Not a profile's speed"],
            [
                "Letto dal chip: la memoria va a {now}, che non è la velocità di nessun suo profilo. Il più veloce è da {best}. Può averla scelta chi ha impostato il BIOS, o la scheda madre.",
                "Read from the chip: the memory runs at {now}, which is not the speed of any of its profiles. The fastest is for {best}. Whoever set up the BIOS may have chosen it, or the motherboard.",
            ],
        ],
        Profile::Mixed => [
            ["Moduli diversi", "Different modules"],
            [
                "Letto dal chip: i moduli non hanno un profilo in comune, quindi di solito il BIOS non può usarne uno per tutti.",
                "Read from the chip: the modules have no profile in common, so the BIOS usually can't use one for all of them.",
            ],
        ],
        Profile::Locked => [
            ["Non si può sapere", "There is no way to know"],
            [
                "La scheda madre protegge il chip dei moduli e l'app non può arrivare ai profili. Lo stato si vede nel BIOS.",
                "The motherboard protects the modules' chip and the app can't reach the profiles. The BIOS shows the state.",
            ],
        ],
        Profile::MaybeOff => [
            ["Potrebbe essere spento", "It may be off"],
            [
                "La memoria va più piano della velocità dichiarata. Il profilo si accende nel BIOS, non da qui. A volte il limite è del processore o della scheda madre.",
                "The memory runs slower than its declared speed. The profile is turned on in the BIOS, not here. Sometimes the limit is the processor's or the motherboard's.",
            ],
        ],
        Profile::Unknown => [
            ["Non si può sapere", "There is no way to know"],
            [
                "Il PC non dice a che velocità va la memoria. Lo stato si vede nel BIOS.",
                "The PC doesn't say how fast the memory runs. The BIOS shows it.",
            ],
        ],
    }
}

/// The name of a measure; that of one of the processor's threads comes with
/// its number after it, as Task Manager numbers them.
pub fn quantity(quantity: Quantity) -> Both {
    match quantity {
        Quantity::Usage => ["Utilizzo", "Use"],
        Quantity::Frequency => ["Frequenza", "Frequency"],
        Quantity::TopFrequency => ["Core più veloce", "Fastest core"],
        Quantity::MemoryFrequency => ["Frequenza memoria", "Memory frequency"],
        Quantity::Temperature => ["Temperatura", "Temperature"],
        Quantity::Power => ["Potenza", "Power"],
        Quantity::Fan => ["Ventola", "Fan"],
        Quantity::Used => ["In uso", "In use"],
        Quantity::Available => ["Disponibile", "Available"],
        Quantity::Committed => ["Riservata", "Committed"],
        Quantity::Cached => ["Cache", "Cached"],
        Quantity::Read => ["Lettura", "Read"],
        Quantity::Write => ["Scrittura", "Write"],
        Quantity::Response => ["Tempo di risposta", "Response time"],
        Quantity::Download => ["Download", "Download"],
        Quantity::Upload => ["Upload", "Upload"],
        Quantity::Charge => ["Carica", "Charge"],
        Quantity::Discharge => ["Consumo", "Drain"],
        Quantity::Charging => ["Ricarica", "Charging"],
        Quantity::Health => ["Salute", "Health"],
        Quantity::FullCapacity => ["Capacità attuale", "Capacity now"],
        Quantity::DesignCapacity => ["Capacità da nuova", "Capacity when new"],
        Quantity::Cycles => ["Cicli di ricarica", "Charge cycles"],
        Quantity::Processes => ["Processi", "Processes"],
        Quantity::Threads => ["Thread totali", "Total threads"],
        Quantity::Handles => ["Handle", "Handles"],
        Quantity::CoreTemperature(_) => ["Temperatura core", "Temperature of core"],
        Quantity::CoreUsage(_) => ["Utilizzo thread", "Use of thread"],
        Quantity::CoreFrequency(_) => ["Frequenza thread", "Frequency of thread"],
    }
}
