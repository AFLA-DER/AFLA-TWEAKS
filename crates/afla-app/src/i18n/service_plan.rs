//! Texts of "Tailored services".

use afla_core::service_plan::{Left, Use};

use super::Both;

pub const TITLE: Both = ["Servizi su misura", "Tailored services"];
/// Simple, normal, technical.
pub const ASK: [Both; 3] = [
    [
        "Spunta quello che usi. Il resto si spegne, così il PC ha meno cose accese. Se non sai cosa scegliere, lascia la spunta.",
        "Tick what you use. The rest is turned off, so the PC has less running. If you are not sure, leave the tick.",
    ],
    [
        "Spunta quello che usi su questo PC: ho già spuntato quello che risulta in uso. I servizi di ciò che non usi vengono disattivati. Se hai un dubbio, lascia la spunta: il servizio resta fermo finché non serve. Nel prossimo passo vedi l'elenco e scegli.",
        "Tick what you use on this PC: what seems to be in use is ticked already. The services of what you don't use are disabled. If in doubt, leave the tick: the service stays stopped until it is needed. In the next step you see the list and choose.",
    ],
    [
        "Senza spunta: Start = 4 (SERVICE_DISABLED). Con la spunta: Start = 3 (SERVICE_DEMAND_START) o invariato. Le spunte iniziali vengono da dispositivi presenti, schede di rete, dominio, Desktop remoto e avvio attuale dei servizi.",
        "Unticked: Start = 4 (SERVICE_DISABLED). Ticked: Start = 3 (SERVICE_DEMAND_START) or unchanged. The first ticks come from the devices present, the network cards, the domain, Remote Desktop and how the services start now.",
    ],
];
/// The apps' own services, and what their ticks mean.
pub const APPS: Both = ["App che partono con il PC", "Apps that start with the PC"];
pub const APPS_NOTE: Both = [
    "Spunta quelle che devono partire da sole, come Wallpaper Engine. Le altre non partono più con il PC, e il loro servizio va su Manuale.",
    "Tick those that must start by themselves, such as Wallpaper Engine. The others no longer start with the PC, and their service goes to Manual.",
];
pub const PROGRAMS: Both = ["App all'avvio", "Apps at startup"];
pub const STARTS: Both = ["Parte con il PC", "Starts with the PC"];
pub const STAYS: Both = ["Non parte più con il PC", "No longer starts with the PC"];
pub const USES: Both = ["Cosa usi", "What you use"];
pub const DEFENDER: Both = [
    "Microsoft Defender non si spegne da qui: Windows protegge i suoi servizi. Si gestisce da Sicurezza di Windows e si mette da parte da solo se installi un altro antivirus.",
    "Microsoft Defender can't be turned off here: Windows protects its services. It is managed in Windows Security and steps aside by itself if you install another antivirus.",
];
pub const OPEN_SECURITY: Both = ["Apri Sicurezza di Windows", "Open Windows Security"];
pub const NEXT: Both = ["Vedi le modifiche", "See the changes"];
pub const PREVIOUS: Both = ["Indietro", "Back"];
pub const UNDO: Both = [
    "Prima l'app crea il punto di ripristino del giorno e salva com'era ogni servizio. Nessun servizio viene fermato adesso: vale dal prossimo riavvio. Puoi rimetterli com'erano, tutti o uno alla volta.",
    "First the app makes the day's restore point and saves how each service was. No service is stopped now: it takes effect from the next restart. You can put them back, all or one at a time.",
];
/// "{count}": how many are ticked.
pub const APPLY: Both = ["Applica ({count})", "Apply ({count})"];
pub const RESTORE_ALL: Both = ["Rimetti tutti ({count})", "Put all back ({count})"];
pub const RESTORE: Both = ["Rimetti", "Put back"];
pub const ALL: Both = ["Spunta tutti", "Tick all"];
pub const NONE: Both = ["Togli tutti", "Untick all"];
pub const DISABLE: Both = ["Da disattivare", "To disable"];
pub const MANUAL: Both = [
    "Su Manuale: partono quando servono",
    "On Manual: they start when needed",
];
pub const AUTOMATIC: Both = ["Su Automatico", "On Automatic"];
pub const OTHERS: Both = [
    "Di altri programmi, su Manuale",
    "Of other programs, on Manual",
];
pub const OTHERS_NOTE: Both = [
    "Qualche programma può non riuscire ad avviare da solo il suo servizio. Se smette di funzionare, rimetti quel servizio. Le parti dei driver sono senza spunta.",
    "Some programs may not be able to start their service by themselves. If one stops working, put that service back. The parts of drivers are unticked.",
];
pub const DONE: Both = ["Già cambiati da qui", "Already changed from here"];
pub const LEFT: Both = ["Lasciati come sono", "Left as they are"];
pub const NOTHING: Both = [
    "I servizi sono già a posto per come usi il PC.",
    "The services are already right for how you use the PC.",
];
/// "{at}" of "{all}".
pub const WORKING: Both = ["{at} di {all}…", "{at} of {all}…"];
pub const SET: Both = ["Servizi e app cambiati", "Services and apps changed"];
pub const BACK: Both = ["Servizi rimessi com'erano", "Services put back"];
pub const FAILED: Both = ["Non cambiati", "Not changed"];

/// The question and what it is about.
pub fn question(use_: Use) -> [Both; 2] {
    match use_ {
        Use::Wifi => [
            ["Wi-Fi", "Wi-Fi"],
            [
                "Reti e schermi senza fili",
                "Wireless networks and displays",
            ],
        ],
        Use::Bluetooth => [
            ["Bluetooth", "Bluetooth"],
            ["Cuffie, mouse, controller", "Headphones, mice, controllers"],
        ],
        Use::Sharing => [
            ["Cartelle condivise", "Shared folders"],
            [
                "Altri PC della rete aprono file o stampanti di questo",
                "Other PCs on the network open files or printers of this one",
            ],
        ],
        Use::Vpn => [
            ["VPN", "VPN"],
            [
                "Di Windows o di un programma",
                "Windows' own or a program's",
            ],
        ],
        Use::Hotspot => [
            ["Hotspot", "Hotspot"],
            [
                "Dai Internet ad altri da questo PC",
                "You give the Internet to others from this PC",
            ],
        ],
        Use::RemoteControl => [
            ["Desktop remoto", "Remote Desktop"],
            [
                "Controlli questo PC da un altro",
                "You control this PC from another one",
            ],
        ],
        Use::Printing => [
            ["Stampa", "Printing"],
            ["Stampanti e stampa in PDF", "Printers and printing to PDF"],
        ],
        Use::Camera => [
            ["Fotocamera o scanner", "Camera or scanner"],
            [
                "Webcam, videochiamate, scansioni",
                "Webcam, video calls, scans",
            ],
        ],
        Use::Biometrics => [
            ["Impronta o viso", "Fingerprint or face"],
            [
                "Per accedere a Windows; il PIN resta",
                "To sign in to Windows; the PIN stays",
            ],
        ],
        Use::Cards => [
            ["Smart card o NFC", "Smart card or NFC"],
            [
                "Carta d'identità elettronica, firma digitale",
                "Electronic ID, digital signature",
            ],
        ],
        Use::Sim => [
            ["SIM nel PC", "SIM in the PC"],
            [
                "Internet dalla rete del cellulare",
                "Internet from the mobile network",
            ],
        ],
        Use::Tablet => [
            ["Penna o schermo che ruota", "Pen or rotating screen"],
            [
                "Tablet, 2 in 1, luminosità automatica",
                "Tablets, 2-in-1s, automatic brightness",
            ],
        ],
        Use::Midi => [
            ["Strumenti MIDI", "MIDI instruments"],
            [
                "Tastiere e controller musicali",
                "Musical keyboards and controllers",
            ],
        ],
        Use::Xbox => [
            ["Xbox e Game Bar", "Xbox and Game Bar"],
            [
                "Game Pass, salvataggi, chat, registrazioni",
                "Game Pass, saves, chat, recordings",
            ],
        ],
        Use::Casting => [
            ["TV e casse in rete", "TVs and speakers on the network"],
            [
                "Trasmetti video e musica ad altri dispositivi",
                "You play video and music on other devices",
            ],
        ],
        Use::Phone => [
            ["Telefono collegato", "Linked phone"],
            [
                "Chiamate e messaggi dal PC",
                "Calls and messages from the PC",
            ],
        ],
        Use::Mail => [
            [
                "Posta e Calendario di Windows",
                "Windows' Mail and Calendar",
            ],
            ["Con Contatti", "With People"],
        ],
        Use::Maps => [
            ["Mappe scaricate", "Downloaded maps"],
            ["Da usare senza Internet", "To use without the Internet"],
        ],
        Use::Location => [
            ["Posizione", "Location"],
            ["Meteo, Trova il mio dispositivo", "Weather, Find my device"],
        ],
        Use::Search => [
            ["Ricerca veloce dei file", "Fast file search"],
            [
                "Senza, la ricerca di Windows è più lenta",
                "Without it, Windows' search is slower",
            ],
        ],
        Use::Ai => [
            ["Funzioni IA di Windows", "Windows' AI features"],
            [
                "Microsoft non dice cosa smette senza",
                "Microsoft doesn't say what stops without it",
            ],
        ],
        Use::Virtual => [
            ["Hyper-V, Linux o Docker", "Hyper-V, Linux or Docker"],
            [
                "O Windows in una macchina virtuale",
                "Or Windows in a virtual machine",
            ],
        ],
        Use::Work => [
            ["PC di lavoro o scuola", "Work or school PC"],
            ["Gestito da un'organizzazione", "Managed by an organization"],
        ],
        Use::Backup => [
            ["Backup di Windows", "Windows' backup"],
            [
                "Cronologia file e immagine del disco",
                "File History and disk image",
            ],
        ],
        Use::Parental => [
            ["Controllo genitori", "Parental controls"],
            [
                "Limiti per l'account di un minore",
                "Limits for a child's account",
            ],
        ],
        Use::Insider => [
            ["Windows Insider", "Windows Insider"],
            ["Versioni di prova di Windows", "Test versions of Windows"],
        ],
        Use::Fax => [
            ["Fax", "Fax"],
            ["Mandi o ricevi fax", "You send or receive faxes"],
        ],
        Use::Diagnostics => [
            ["Diagnostica a Microsoft", "Diagnostics to Microsoft"],
            [
                "Dati di utilizzo; serve a Windows Insider",
                "Usage data; Windows Insider needs it",
            ],
        ],
    }
}

/// What to know before changing it; the others show Windows' description.
pub fn note(name: &str) -> Option<Both> {
    Some(match name.to_lowercase().as_str() {
        "themes" => [
            "Non riparte da solo: dopo il riavvio l'aspetto di Windows può cambiare.",
            "It doesn't start again by itself: after a restart Windows may look different.",
        ],
        "sysmain" => [
            "Prepara in memoria i programmi che usi di più. Microsoft consiglia di tenerlo.",
            "It gets the programs you use most ready in memory. Microsoft advises to keep it.",
        ],
        "shellhwdetection" => [
            "Quando colleghi una chiavetta, Windows può non chiederti cosa fare.",
            "When you plug in a USB drive, Windows may not ask what to do.",
        ],
        "cbdhsvc" => [
            "La cronologia degli Appunti (Win+V) può non essere subito pronta.",
            "The clipboard history (Win+V) may not be ready at once.",
        ],
        "trkwks" => [
            "Tiene aggiornati i collegamenti ai file che sposti.",
            "It keeps the shortcuts to the files you move up to date.",
        ],
        "edgeupdate" => ["Edge può aggiornarsi più tardi.", "Edge may update later."],
        "iphlpsvc" => [
            "Serve alla chat vocale Xbox, a IPv6 e all'inoltro delle porte.",
            "It is for the Xbox voice chat, IPv6 and port forwarding.",
        ],
        _ => return None,
    })
}

pub fn left(why: &Left) -> Both {
    match why {
        Left::Protected => ["Windows non lo permette", "Windows doesn't allow it"],
        Left::Chosen => ["Scelto da te", "Chosen by you"],
        Left::InUse => ["In uso adesso", "In use now"],
        // The name of the one that needs it comes after.
        Left::Needed(_) => ["Serve a", "Needed by"],
        Left::Driver => ["Driver", "Driver"],
        Left::Starting => ["Parte con il PC", "Starts with the PC"],
    }
}
