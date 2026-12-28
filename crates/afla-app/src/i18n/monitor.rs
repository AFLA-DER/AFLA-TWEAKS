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
/// While it turns on, step by step.
pub const CORE_WORK: [Both; 3] = [
    ["Installo PawnIO…", "Installing PawnIO…"],
    ["Scarico i moduli…", "Downloading the modules…"],
    ["Provo a leggere…", "Trying to read…"],
];
pub const CORE_ASK: [Both; 2] = [
    ["Installare PawnIO?", "Install PawnIO?"],
    [
        "Scaricare i moduli di PawnIO?",
        "Download PawnIO's modules?",
    ],
];
pub const CORE_ASK_TEXT: [Both; 2] = [
    [
        "PawnIO è un programma a parte, gratuito e con il codice aperto: un driver firmato che permette di leggere i sensori del processore. Lavora dentro Windows con i diritti più alti, perciò installalo solo se ti serve.\n\nL'app lo installa con WinGet, poi scarica da GitHub i suoi moduli firmati (84 KB) e ne controlla l'impronta. Microsoft e GitHub ricevono l'indirizzo IP del PC. Windows ti chiederà i diritti di amministratore. Se continui accetti la licenza di PawnIO.\n\nL'app lo usa solo per leggere. Per tornare indietro spegni questa voce e disinstalla PawnIO dalla pagina Programmi.",
        "PawnIO is a separate program, free and with open source code: a signed driver that lets programs read the processor's sensors. It works inside Windows with the highest rights, so install it only if you need it.\n\nThe app installs it with WinGet, then downloads its signed modules from GitHub (84 KB) and checks their fingerprint. Microsoft and GitHub receive the PC's IP address. Windows will ask for administrator rights. By going on you accept PawnIO's license.\n\nThe app only uses it to read. To go back, turn this off and uninstall PawnIO from the Programs page.",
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

/// The guess on the profile, and why.
pub fn profile(profile: Profile) -> [Both; 2] {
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
                "La memoria va già alla velocità massima che dichiara: se ha un profilo, è quasi certamente attivo. Molte memorie, come quelle dei portatili, non ne hanno uno e a questa velocità non ne hanno bisogno.",
                "The memory already runs at the highest speed it declares: if it has a profile, it is almost certainly on. Many modules, like those of laptops, have none and at this speed they don't need one.",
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
