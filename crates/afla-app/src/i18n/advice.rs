//! Texts of the home page's advice.

use afla_core::advice::{Advice, Failures, Topic};
use afla_core::format::bytes;

use super::Both;

pub const TITLE: Both = ["Consigli", "Advice"];
pub const IGNORE: Both = ["Ignora", "Ignore"];
/// "{page}": the page's name.
pub const OPEN: Both = ["Apri {page}", "Open {page}"];
pub const STARTUP: Both = ["Avvio", "Startup"];
/// "{shown}" of "{all}".
pub const COUNT: Both = ["{shown} di {all}", "{shown} of {all}"];
/// "{count}": how many are ignored.
pub const SHOW_IGNORED: Both = [
    "Rimetti gli ignorati: {count}",
    "Bring back ignored: {count}",
];
pub const WAITING: Both = ["Controllo il PC…", "Checking the PC…"];
pub const WELL: Both = ["Tutto a posto", "All good"];
pub const NOTHING_ELSE: Both = ["Nient'altro da segnalare", "Nothing else to report"];
pub const NOTHING_READ: Both = [
    "Niente da segnalare tra i dati letti",
    "Nothing to report in what was read",
];
/// "{topics}": by comma.
pub const UNREAD: Both = ["Non riesco a leggere: {topics}.", "Can't read: {topics}."];
pub const NOT_CHECKED: Both = ["Non controllo: {topics}.", "Not checked: {topics}."];
pub const FAILED: Both = ["La scelta non è stata salvata", "The choice was not saved"];
/// The switch among the home page's options.
pub const OPTION: Both = [
    "Sotto la ricerca: al massimo tre cose da sistemare, dalla più importante. L'app legge soltanto.",
    "Under the search: at most three things to fix, the most important first. The app only reads.",
];

/// What was not read or not checked, inside a sentence.
pub fn topic(topic: Topic) -> Both {
    match topic {
        Topic::Disks => ["salute dei dischi", "health of the drives"],
        Topic::Refresh | Topic::Motherboard => ["schermi", "screens"],
        Topic::Startup => ["programmi all'avvio", "startup programs"],
        Topic::PowerSaving => ["risparmio energia", "power saving"],
        Topic::SsdSpace => ["spazio sui dischi", "space on the drives"],
        Topic::MemoryApp => ["memoria in uso", "memory in use"],
        Topic::HotProcessor => ["temperatura del processore", "processor temperature"],
        Topic::OneModule => ["moduli di memoria", "memory modules"],
        Topic::SlowCable => ["velocità della rete", "network speed"],
        Topic::MechanicalWindows => ["tipo di disco di Windows", "type of Windows' drive"],
        Topic::Restart => ["riavvio in sospeso", "pending restart"],
        Topic::HotCard => [
            "temperatura della scheda video",
            "graphics card temperature",
        ],
        Topic::OldDriver => ["driver della scheda video", "graphics driver"],
        Topic::Tweaks => ["tweak", "tweaks"],
        Topic::Failures => ["blocchi degli ultimi giorni", "failures of the last days"],
        Topic::GHelper => ["modello del PC", "model of the PC"],
    }
}

/// Why it is not checked, in brackets.
pub fn why_not(topic: Topic) -> Option<Both> {
    match topic {
        Topic::HotProcessor => Some(["si accende in modalità Pro", "turned on in Pro mode"]),
        Topic::HotCard => Some(["è a riposo o non la dice", "it is asleep or doesn't say it"]),
        Topic::OldDriver => Some([
            "si controlla dalla pagina Driver",
            "checked from the Drivers page",
        ]),
        _ => None,
    }
}

/// What it says, and why or what to do.
pub fn advice(advice: &Advice, at: usize) -> (String, &'static str) {
    let (title, text): (Both, Both) = match advice {
        Advice::Disk { .. } => (
            [
                "Il disco {name} segnala problemi",
                "The drive {name} reports problems",
            ],
            [
                "Copia subito i tuoi file su un altro disco: questo potrebbe smettere di funzionare.",
                "Copy your files to another drive now: this one may stop working.",
            ],
        ),
        Advice::Refresh { .. } => (
            [
                "{name} va a {hz} Hz e può arrivare a {max}",
                "{name} runs at {hz} Hz and can reach {max}",
            ],
            [
                "Con più Hz il movimento sullo schermo è più fluido.",
                "With more Hz, movement on the screen is smoother.",
            ],
        ),
        Advice::Startup { .. } => (
            [
                "{count} programmi partono con Windows",
                "{count} programs start with Windows",
            ],
            [
                "Spegni quelli che non ti servono subito: l'avvio pesa meno.",
                "Turn off those you don't need at once: starting up gets lighter.",
            ],
        ),
        Advice::PowerSaving => (
            ["Il risparmio energia è attivo", "Power saving is on"],
            [
                "Il PC è collegato alla corrente, ma Windows ne limita le prestazioni.",
                "The PC is plugged in, but Windows holds its performance back.",
            ],
        ),
        Advice::SsdSpace { .. } => (
            [
                "Sul disco {name} restano {size}",
                "{size} left on drive {name}",
            ],
            [
                "Con meno di un quarto dello spazio libero, un SSD può rallentare.",
                "With less than a quarter of its space free, an SSD can slow down.",
            ],
        ),
        Advice::MemoryApp { .. } => (
            [
                "{name} usa {size} di memoria",
                "{name} uses {size} of memory",
            ],
            [
                "È almeno metà del totale, e la memoria è quasi piena. Se non ti serve, chiudilo.",
                "That's at least half of it, and the memory is almost full. If you don't need it, close it.",
            ],
        ),
        Advice::HotProcessor { .. } => (
            [
                "Il processore è arrivato a {degrees} °C",
                "The processor reached {degrees} °C",
            ],
            [
                "È rimasto molto caldo per qualche minuto. Controlla ventole, polvere e prese d'aria.",
                "It stayed very hot for some minutes. Check fans, dust and air vents.",
            ],
        ),
        Advice::Motherboard { .. } => (
            [
                "{name} sembra collegato alla scheda madre",
                "{name} seems plugged into the motherboard",
            ],
            [
                "Sposta il cavo su un'uscita della scheda video, che è più veloce.",
                "Move the cable to an output of the graphics card, which is faster.",
            ],
        ),
        Advice::OneModule => (
            [
                "C'è un solo modulo di memoria",
                "There is only one memory module",
            ],
            [
                "Uno uguale nello slot libero può rendere la memoria più veloce.",
                "A matching one in the free slot can make the memory faster.",
            ],
        ),
        Advice::SlowCable { .. } => (
            [
                "Il cavo di rete va a 100 Mbps",
                "The network cable runs at 100 Mbps",
            ],
            [
                "Quasi tutte le schede arrivano a 1000. Prova un altro cavo o un'altra presa del router.",
                "Almost every card reaches 1000. Try another cable or another port of the router.",
            ],
        ),
        Advice::MechanicalWindows => (
            [
                "Windows sta su un disco meccanico",
                "Windows is on a mechanical drive",
            ],
            [
                "Su un SSD l'avvio e l'apertura dei programmi sono molto più veloci.",
                "On an SSD, starting up and opening programs are much faster.",
            ],
        ),
        Advice::Restart { waiting: true, .. } => (
            [
                "Windows aspetta un riavvio",
                "Windows is waiting for a restart",
            ],
            [
                "Un aggiornamento finisce solo dopo.",
                "An update finishes only after it.",
            ],
        ),
        Advice::Restart { .. } => (
            [
                "Windows non si riavvia da {count} giorni",
                "Windows hasn't restarted for {count} days",
            ],
            [
                "Scegli Riavvia il sistema: con l'avvio rapido, Arresta non basta.",
                "Choose Restart: with fast startup, Shut down is not enough.",
            ],
        ),
        Advice::HotCard { .. } => (
            [
                "La scheda video è arrivata a {degrees} °C",
                "The graphics card reached {degrees} °C",
            ],
            [
                "È rimasta molto calda per qualche minuto. Controlla ventole, polvere e prese d'aria.",
                "It stayed very hot for some minutes. Check fans, dust and air vents.",
            ],
        ),
        Advice::OldDriver { .. } => (
            [
                "C'è il driver {version} per {name}",
                "Driver {version} is out for {name}",
            ],
            [
                "Quello che usi ha più di sei mesi.",
                "The one you use is more than six months old.",
            ],
        ),
        Advice::Tweaks { count: 1 } => (
            ["Windows ha annullato un tweak", "Windows undid a tweak"],
            [
                "L'avevi acceso tu. Puoi riaccenderlo.",
                "You had turned it on. You can turn it on again.",
            ],
        ),
        Advice::Tweaks { .. } => (
            [
                "Windows ha annullato {count} tweak",
                "Windows undid {count} tweaks",
            ],
            [
                "Li avevi accesi tu. Puoi riaccenderli.",
                "You had turned them on. You can turn them on again.",
            ],
        ),
        Advice::Failures(Failures {
            program: Some(_), ..
        }) => (
            [
                "{name}: {count} blocchi in 7 giorni",
                "{name}: {count} failures in 7 days",
            ],
            [
                "Guarda quando è successo e quale errore ha dato.",
                "See when it happened and which error it gave.",
            ],
        ),
        Advice::Failures(_) => (
            [
                "Windows si è fermato {count} volte in 7 giorni",
                "Windows stopped {count} times in 7 days",
            ],
            [
                "Arresti improvvisi o schermate di errore. Guarda quando è successo.",
                "Sudden shutdowns or error screens. See when it happened.",
            ],
        ),
        Advice::GHelper => (
            [
                "Sul tuo portatile ASUS puoi usare G-Helper",
                "You can use G-Helper on your ASUS laptop",
            ],
            [
                "Regola ventole, prestazioni e batteria al posto di Armoury Crate: meglio non usarli insieme. Una volta installato si apre con Win+R, scrivendo ghelper.",
                "It sets fans, performance and battery in place of Armoury Crate: better not to use both. Once installed, it opens with Win+R, typing ghelper.",
            ],
        ),
    };
    let (mut name, mut size, mut degrees) = (String::new(), 0, 0.);
    let (mut count, mut version) = (0, "");
    let (mut hz, mut max) = (0, 0);
    match advice {
        Advice::Disk { name: found } | Advice::Motherboard { screen: found } => {
            name.clone_from(found);
        }
        Advice::Refresh { screen } => {
            name.clone_from(&screen.name);
            (hz, max) = (screen.hz, screen.max_hz);
        }
        Advice::SsdSpace { drive, free } => (name, size) = (drive.clone(), *free),
        Advice::MemoryApp { name: found, bytes } => (name, size) = (found.clone(), *bytes),
        Advice::HotProcessor { degrees: found } | Advice::HotCard { degrees: found } => {
            degrees = *found;
        }
        Advice::OldDriver {
            card,
            version: found,
        } => (name, version) = (card.clone(), found),
        Advice::Startup { count: found } | Advice::Tweaks { count: found } => count = *found,
        Advice::Restart { days, .. } => count = *days as usize,
        Advice::Failures(failures) => {
            name = failures.program.clone().unwrap_or_default();
            count = failures.count;
        }
        Advice::PowerSaving
        | Advice::OneModule
        | Advice::SlowCable { .. }
        | Advice::MechanicalWindows
        | Advice::GHelper => {}
    }
    let title = title[at]
        .replace("{size}", &bytes(size))
        .replace("{degrees}", &format!("{degrees:.0}"))
        .replace("{count}", &count.to_string())
        .replace("{version}", version)
        .replace("{hz}", &hz.to_string())
        .replace("{max}", &max.to_string())
        // Last: a name is not a text to fill in.
        .replace("{name}", &name);
    (title, text[at])
}
