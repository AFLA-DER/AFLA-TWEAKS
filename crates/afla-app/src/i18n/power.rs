//! Texts of the Power page.

use afla_core::power;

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
pub const SUGGESTED: Both = ["Piani AFLA", "AFLA plans"];
pub const SUGGESTED_TEXT: Both = [
    "Per PC fissi e portatili. Nessuno dei tre spegne lo schermo o sospende il PC da solo. L'app li crea accanto ai tuoi piani, che restano come sono.",
    "For desktops and laptops. None of the three turns off the screen or puts the PC to sleep by itself. The app makes them next to your plans, which stay as they are.",
];
pub const ADVISED: Both = ["Consigliato", "Recommended"];
/// These three in the order of `Suggested`: who it is for, what it does,
/// and what changes on battery.
pub const SUGGESTED_FOR: [Both; 3] = [
    [
        "Il massimo che Windows permette, per giochi e lavori pesanti. Consuma e scalda di più.",
        "The most Windows allows, for games and heavy work. It uses more power and runs hotter.",
    ],
    [
        "Veloce quando serve, tranquillo quando non fai niente.",
        "Fast when needed, calm when you do nothing.",
    ],
    [
        "Consuma e scalda il meno possibile, per scrivere, navigare e guardare video. Nei giochi rallenta.",
        "Uses as little power and heat as it can, for writing, browsing and videos. Slower in games.",
    ],
];
pub const SUGGESTED_FACTS: [[Both; 3]; 3] = [
    [
        [
            "Processore sempre al 100%, turbo boost al massimo",
            "Processor always at 100%, turbo boost at its highest",
        ],
        [
            "Dischi, PCI Express, USB e Wi-Fi senza risparmio",
            "Disks, PCI Express, USB and Wi-Fi with no saving",
        ],
        [
            "Nessun core parcheggiato: rispondono tutti subito",
            "No parked cores: they all answer at once",
        ],
    ],
    [
        [
            "Processore dal 5 al 100%, con il turbo boost",
            "Processor from 5 to 100%, with turbo boost",
        ],
        [
            "Risparmia un po' su PCI Express e USB",
            "Saves a little on PCI Express and USB",
        ],
        [
            "Disco rigido fermo dopo 20 minuti che non lo usi",
            "Hard disk at rest after 20 minutes unused",
        ],
    ],
    [
        [
            "Processore al massimo al 99%, senza turbo boost",
            "Processor up to 99%, without turbo boost",
        ],
        [
            "Risparmio più alto su PCI Express e USB",
            "The highest saving on PCI Express and USB",
        ],
        [
            "Meno calore e ventole più silenziose",
            "Less heat and quieter fans",
        ],
    ],
];
pub const SUGGESTED_BATTERY: [Both; 3] = [
    [
        "Al massimo anche a batteria, che dura molto meno",
        "At its most on battery too, which lasts much less",
    ],
    ["A batteria risparmia di più", "On battery it saves more"],
    [
        "A batteria il processore si ferma all'80%",
        "On battery the processor stops at 80%",
    ],
];
pub const CREATE: Both = ["Crea e usa", "Create and use"];
pub const SETTINGS_OF: Both = ["Impostazioni di \"{name}\"", "Settings of \"{name}\""];
/// A group of the plan: its name, and what it is good for.
pub fn section(id: &str) -> [Both; 2] {
    match id {
        power::PROCESSOR => [
            ["Processore", "Processor"],
            [
                "Per temperature più basse metti il massimo al 99% invece del 100%: di solito spegne il turbo boost. Il processore scalda molto meno e perde un po' di velocità nei lavori pesanti.",
                "For lower temperatures set the maximum to 99% instead of 100%: it usually turns turbo boost off. The processor runs much cooler and loses some speed in heavy work.",
            ],
        ],
        power::SCREEN => [
            ["Schermo", "Display"],
            [
                "Quando si spegne da solo e quanto è luminoso.",
                "When it turns off by itself, and how bright it is.",
            ],
        ],
        power::DISK => [
            ["Dischi", "Drives"],
            [
                "Dopo quanto un disco fermo va a riposo. Con \"Mai\" un disco rigido risponde subito, senza ripartire ogni volta.",
                "How long before an unused drive rests. With \"Never\" a hard disk answers at once, without spinning up each time.",
            ],
        ],
        power::SLEEP => [
            ["Sospensione", "Sleep"],
            [
                "Dopo quanto il PC va a riposo e che cosa può risvegliarlo.",
                "How long before the PC goes to sleep, and what can wake it.",
            ],
        ],
        power::PCIE => [
            ["PCI Express", "PCI Express"],
            [
                "Il risparmio sul collegamento di scheda video e SSD. Spento, rispondono prima e consumano un po' di più.",
                "The saving on the link of the graphics card and SSDs. Off, they answer sooner and use a little more power.",
            ],
        ],
        power::USB => [
            ["USB", "USB"],
            [
                "Se una periferica si stacca o si risveglia tardi, spegni la sospensione selettiva.",
                "If a device disconnects or wakes up late, turn selective suspend off.",
            ],
        ],
        power::GRAPHICS => [
            ["Grafica", "Graphics"],
            [
                "Quanto risparmia la grafica integrata nel processore.",
                "How much the processor's integrated graphics saves.",
            ],
        ],
        power::WIFI => [
            ["Wi-Fi", "Wi-Fi"],
            [
                "Con le prestazioni massime la rete è più stabile e la batteria dura un po' meno.",
                "At maximum performance the network is steadier and the battery lasts a little less.",
            ],
        ],
        power::BUTTONS => [
            ["Pulsanti e coperchio", "Buttons and lid"],
            [
                "Che cosa fa il PC quando premi l'accensione o chiudi il coperchio.",
                "What the PC does when you press the power button or close the lid.",
            ],
        ],
        power::BATTERY => [
            ["Batteria", "Battery"],
            [
                "A quale carica Windows ti avvisa, e che cosa fa quando sta per finire.",
                "At which charge Windows warns you, and what it does when it is about to run out.",
            ],
        ],
        _ => [
            ["Risparmio energia", "Energy saver"],
            [
                "Con quanta carica parte da solo e quanto abbassa lo schermo.",
                "At which charge it starts by itself, and how much it dims the screen.",
            ],
        ],
    }
}
pub const MAXIMUM: Both = ["Massimo", "Maximum"];
pub const MINIMUM: Both = ["Minimo", "Minimum"];
/// Plugged in, then on battery.
pub const SUPPLY: [Both; 2] = [["Collegato", "Plugged in"], ["A batteria", "On battery"]];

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
