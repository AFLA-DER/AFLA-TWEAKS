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
pub const RENEW: Both = ["Ripristina", "Restore"];
pub const RENEW_AND_USE: Both = ["Ripristina e usa", "Restore and use"];
pub const PLAN_CHANGED: Both = ["Modificato", "Changed"];
pub const DONE_RENEW: Both = ["Piano ripristinato e in uso", "Plan restored and in use"];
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
/// What a setting does, in easy words and in full: Windows' own words are hard
/// to read, or missing. `None` for those only the whole list shows.
pub fn about(id: &str) -> Option<[Both; 2]> {
    Some(match id {
        power::PROCESSOR_MAX => [
            [
                "Quanto può correre il processore quando serve.",
                "How fast the processor may run when needed.",
            ],
            [
                "Il tetto di velocità del processore. Al 99% di solito il turbo boost non parte: meno calore, un po' meno velocità.",
                "The processor's speed ceiling. At 99% turbo boost usually doesn't start: less heat, a little less speed.",
            ],
        ],
        power::PROCESSOR_MIN => [
            [
                "Quanto resta veloce il processore quando non fai niente.",
                "How fast the processor stays when you do nothing.",
            ],
            [
                "Sotto questo livello il processore non scende. Un valore basso consuma e scalda meno quando il PC è fermo.",
                "The processor doesn't go below this level. A low value uses less power and runs cooler while the PC is idle.",
            ],
        ],
        power::PROCESSOR_BOOST => [
            [
                "La spinta extra del processore nei momenti pesanti.",
                "The processor's extra push in heavy moments.",
            ],
            [
                "Come il processore supera la sua velocità di base. Più è aggressivo, più è rapido e più scalda; spento, resta alla velocità di base.",
                "How the processor goes past its base speed. The more aggressive, the faster and hotter; off, it stays at base speed.",
            ],
        ],
        power::PROCESSOR_COOLING => [
            [
                "Contro il calore: prima la ventola o prima il processore più lento.",
                "Against heat: the fan first, or a slower processor first.",
            ],
            [
                "Attivo: la ventola accelera prima che il processore rallenti. Passivo: il processore rallenta prima, e il PC resta più silenzioso.",
                "Active: the fan speeds up before the processor slows down. Passive: the processor slows down first, and the PC stays quieter.",
            ],
        ],
        "0cc5b647-c1df-4637-891a-dec35c318583" => [
            [
                "Quanti core restano sempre svegli.",
                "How many cores always stay awake.",
            ],
            [
                "La parte di core che Windows non mette mai a riposo. Al 100% rispondono tutti subito; più in basso si consuma meno.",
                "The share of cores Windows never puts to rest. At 100% they all answer at once; lower uses less power.",
            ],
        ],
        power::SCREEN_OFF => [
            [
                "Dopo quanto si spegne lo schermo se non tocchi niente.",
                "How long until the screen turns off when you touch nothing.",
            ],
            [
                "Il tempo senza mouse né tastiera prima che lo schermo si spenga. Il PC resta acceso e continua a lavorare.",
                "The time without mouse or keyboard before the screen turns off. The PC stays on and keeps working.",
            ],
        ],
        "aded5e82-b909-4619-9949-f5d71dac0bcb" => [
            ["Quanto è luminoso lo schermo.", "How bright the screen is."],
            [
                "La luminosità dello schermo del portatile con questo piano. Più è bassa, più dura la batteria.",
                "The laptop screen's brightness with this plan. The lower it is, the longer the battery lasts.",
            ],
        ],
        "f1fbfde2-a960-4165-9f88-50667911ce96" => [
            [
                "Quanto si abbassa la luce poco prima che lo schermo si spenga.",
                "How much the light drops just before the screen turns off.",
            ],
            [
                "La luminosità dello schermo attenuato, l'avviso che sta per spegnersi. Basta muovere il mouse per farla tornare.",
                "The brightness of the dimmed screen, the sign that it is about to turn off. Move the mouse to bring it back.",
            ],
        ],
        "fbd9aa66-9553-4097-ba44-ed6e9d65eab8" => [
            [
                "Lo schermo si regola da solo con la luce della stanza.",
                "The screen adjusts by itself to the light in the room.",
            ],
            [
                "Windows cambia la luminosità con il sensore di luce. Funziona solo se il PC ne ha uno.",
                "Windows changes the brightness with the light sensor. It works only if the PC has one.",
            ],
        ],
        power::DISK_OFF => [
            [
                "Dopo quanto un disco che non usi si ferma.",
                "How long until a drive you don't use stops.",
            ],
            [
                "Il tempo prima che un disco fermo vada a riposo. Un disco rigido impiega qualche secondo a ripartire; con un SSD cambia poco.",
                "The time before an unused drive rests. A hard disk takes a few seconds to start again; with an SSD little changes.",
            ],
        ],
        power::SLEEP_AFTER => [
            [
                "Dopo quanto il PC si addormenta se non lo usi.",
                "How long until the PC goes to sleep when you don't use it.",
            ],
            [
                "Il tempo senza attività prima della sospensione. Programmi e file restano aperti in memoria e il PC riparte in pochi secondi.",
                "The idle time before sleep. Programs and files stay open in memory and the PC is back in a few seconds.",
            ],
        ],
        "94ac6d29-73ce-41a6-809f-6363ba21b47e" => [
            [
                "Una copia di sicurezza sul disco mentre il PC dorme.",
                "A safety copy on the drive while the PC sleeps.",
            ],
            [
                "In sospensione Windows salva anche la memoria sul disco: se manca la corrente ritrovi tutto aperto. Serve soprattutto ai PC fissi.",
                "In sleep Windows also saves the memory to the drive: if the power goes, everything is still open. Mostly for desktops.",
            ],
        ],
        power::HIBERNATE_AFTER => [
            [
                "Dopo quanto il PC salva tutto sul disco e si spegne.",
                "How long until the PC saves everything to the drive and turns off.",
            ],
            [
                "Dopo questo tempo il PC passa all'ibernazione: salva sul disco ciò che è aperto e si spegne. Non consuma, ma riparte più lentamente.",
                "After this time the PC hibernates: it saves what is open to the drive and turns off. It uses no power, but starts more slowly.",
            ],
        ],
        "bd3b718a-0680-4d9d-8ab2-e1d2b4ac806d" => [
            [
                "Se Windows può svegliare il PC da solo.",
                "Whether Windows may wake the PC by itself.",
            ],
            [
                "Attività pianificate e aggiornamenti possono risvegliare il PC sospeso. Disattivalo se si accende da solo di notte.",
                "Scheduled tasks and updates can wake the sleeping PC. Turn it off if it wakes by itself at night.",
            ],
        ],
        power::PCIE_SAVING => [
            [
                "Risparmia corrente sul collegamento di scheda video e SSD.",
                "Saves power on the link of the graphics card and SSD.",
            ],
            [
                "A riposo il collegamento PCI Express dorme e si risveglia quando serve. Spento risponde prima; al massimo risparmia di più.",
                "At rest the PCI Express link sleeps and wakes when needed. Off, it answers sooner; at its highest it saves more.",
            ],
        ],
        "48e6b7a6-50f5-4782-a5d4-53bb8f07e226" => [
            [
                "Spegne le periferiche USB che non stai usando.",
                "Turns off the USB devices you are not using.",
            ],
            [
                "Windows sospende da sola la singola porta USB ferma. Disattivala se mouse, cuffie o dischi si staccano o ripartono tardi.",
                "Windows suspends just the idle USB port. Turn it off if a mouse, headset or drive disconnects or wakes late.",
            ],
        ],
        "12bbebe6-58d6-4636-95bb-3217ef867c1a" => [
            [
                "Quanto il Wi-Fi risparmia corrente.",
                "How much power the Wi-Fi saves.",
            ],
            [
                "Più risparmio fa durare la batteria ma può aumentare il ritardo della rete. Con le prestazioni massime la scheda resta sempre pronta.",
                "More saving makes the battery last but can add network delay. At maximum performance the card is always ready.",
            ],
        ],
        power::LID => [
            [
                "Che cosa succede quando chiudi il portatile.",
                "What happens when you close the laptop.",
            ],
            [
                "L'azione alla chiusura del coperchio. Con \"Nessuna\" il PC resta acceso, utile con uno schermo esterno.",
                "The action when the lid closes. With \"Do nothing\" the PC stays on, useful with an external screen.",
            ],
        ],
        power::POWER_BUTTON => [
            [
                "Che cosa succede quando premi l'accensione.",
                "What happens when you press the power button.",
            ],
            [
                "L'azione di una pressione breve sul pulsante. Tenendolo premuto a lungo il PC si spegne di colpo comunque.",
                "The action of a short press. Holding it down turns the PC off at once in any case.",
            ],
        ],
        "96996bc0-ad50-47ec-923b-6f41874dd9eb" => [
            [
                "Che cosa succede quando premi il tasto della sospensione.",
                "What happens when you press the sleep key.",
            ],
            [
                "L'azione del tasto di sospensione, quello con la luna su molte tastiere.",
                "The action of the sleep key, the one with a moon on many keyboards.",
            ],
        ],
        "a7066653-8d6c-40a8-910e-a1f54b84c7e5" => [
            [
                "Che cosa fa il pulsante di spegnimento nel menu Start.",
                "What the power button in the Start menu does.",
            ],
            [
                "L'azione proposta dal pulsante del menu Start. Windows 11 mostra comunque l'elenco con tutte le scelte.",
                "The action offered by the Start menu's button. Windows 11 shows the list with all the choices anyway.",
            ],
        ],
        "5dbb7c9f-38e9-40d2-9749-4f8a0e9f640f" => [
            [
                "Un avviso quando la batteria è quasi finita.",
                "A warning when the battery is almost empty.",
            ],
            [
                "Windows mostra una notifica al livello \"quasi scarica\", l'ultimo prima dello spegnimento.",
                "Windows shows a notification at the critical level, the last one before the PC turns off.",
            ],
        ],
        "637ea02f-bbcb-4015-8e2c-a1c7b9c0b546" => [
            [
                "Che cosa fa il PC quando la batteria sta per finire.",
                "What the PC does when the battery is about to run out.",
            ],
            [
                "L'azione al livello \"quasi scarica\". L'ibernazione salva sul disco ciò che è aperto, lo spegnimento no.",
                "The action at the critical level. Hibernation saves what is open to the drive, turning off doesn't.",
            ],
        ],
        "8183ba9a-e910-48da-8769-14ae6dc1170a" => [
            [
                "A quale carica la batteria è considerata bassa.",
                "At which charge the battery counts as low.",
            ],
            [
                "La percentuale del primo avviso di batteria in esaurimento.",
                "The percentage of the first low battery warning.",
            ],
        ],
        "9a66d8d7-4ff7-4ef9-b5a2-5a326ca2a469" => [
            [
                "A quale carica la batteria è quasi finita.",
                "At which charge the battery is almost empty.",
            ],
            [
                "La percentuale a cui Windows fa l'operazione per batteria quasi scarica. Troppo bassa, il PC può spegnersi prima.",
                "The percentage at which Windows takes the critical battery action. Too low, the PC may turn off before it.",
            ],
        ],
        "bcded951-187b-4d05-bccc-f7e51960c258" => [
            [
                "Un avviso quando la batteria comincia a scarseggiare.",
                "A warning when the battery starts to run low.",
            ],
            [
                "Windows mostra una notifica al livello di batteria in esaurimento.",
                "Windows shows a notification at the low battery level.",
            ],
        ],
        "d8742dcb-3e6a-4b3c-b3fe-374623cdcf06" => [
            [
                "Che cosa fa il PC quando la batteria è bassa.",
                "What the PC does when the battery is low.",
            ],
            [
                "L'azione al primo livello, quello della batteria in esaurimento. Di solito nessuna: c'è ancora tempo per collegare il caricatore.",
                "The action at the first level, the low battery one. Usually none: there is still time to plug in the charger.",
            ],
        ],
        "f3c5027d-cd16-4930-aa6b-90db844a8f00" => [
            [
                "La scorta di carica da non toccare.",
                "The charge kept in reserve.",
            ],
            [
                "Sotto questa percentuale Windows avvisa che si sta usando la riserva: salva il lavoro.",
                "Below this percentage Windows warns that the reserve is in use: save your work.",
            ],
        ],
        "13d09884-f74e-474a-a852-b6bde8ad03a8" => [
            [
                "Quanto si abbassa la luce quando il PC risparmia.",
                "How much the light drops when the PC is saving.",
            ],
            [
                "La luminosità dello schermo mentre il risparmio energia è attivo, rispetto a quella che hai scelto.",
                "The screen's brightness while energy saver is on, compared to the one you chose.",
            ],
        ],
        "5c5bb349-ad29-4ee2-9d0b-2b25270f7a81" => [
            [
                "Se il risparmio parte in ogni caso o solo quando serve.",
                "Whether saving starts in any case or only when needed.",
            ],
            [
                "Decide quanto è severo il risparmio energia di Windows quando è attivo con questo piano.",
                "Decides how strict Windows' energy saver is when it is on with this plan.",
            ],
        ],
        "e69653ca-cf7f-4f05-aa73-cb833fa90ad4" => [
            [
                "Sotto quale carica il PC comincia a risparmiare da solo.",
                "Below which charge the PC starts saving by itself.",
            ],
            [
                "La percentuale di batteria a cui il risparmio energia si accende da solo. A 0 non parte mai da solo.",
                "The battery percentage at which energy saver turns on by itself. At 0 it never starts by itself.",
            ],
        ],
        _ => return None,
    })
}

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
    "L'ibernazione e l'avvio rapido si accendono e si spengono da Tweak, categoria Energia.",
    "Hibernation and fast startup are turned on and off in Tweaks, Power category.",
];
pub const OPEN_TWEAKS: Both = ["Apri Tweak", "Open Tweaks"];
pub const DONE_USE: Both = ["Piano in uso", "Plan in use"];
pub const DONE_COPY: Both = ["Piano creato", "Plan created"];
pub const DONE_NAME: Both = ["Piano rinominato", "Plan renamed"];
pub const DONE_DELETE: Both = ["Piano eliminato", "Plan deleted"];
pub const DONE_RESTORE: Both = ["Piano rimesso com'era", "Plan put back as it was"];
