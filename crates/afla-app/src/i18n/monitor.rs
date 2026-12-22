//! Texts of the Live monitor page.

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
/// Before the processor's name.
pub const PROCESSOR: Both = [
    "{cores} core, {threads} thread",
    "{cores} cores, {threads} threads",
];
pub const TRAFFIC: Both = ["Velocità di rete in", "Network speed in"];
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
        Quantity::Threads => ["Thread dei programmi", "Programs' threads"],
        Quantity::Handles => ["Handle", "Handles"],
        Quantity::CoreUsage(_) => ["Utilizzo thread", "Use of thread"],
        Quantity::CoreFrequency(_) => ["Frequenza thread", "Frequency of thread"],
    }
}
