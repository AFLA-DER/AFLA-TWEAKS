//! What can go on the PC with a graphics driver, and the window that asks for
//! it after a clean installation's restart. Italian first, then English.

use afla_core::driver_choices::DriverChoice;
use afla_core::drivers::Vendor;

pub type Pair = [&'static str; 2];

/// Where each maker's license can be read.
pub fn license_page(vendor: Vendor) -> &'static str {
    match vendor {
        Vendor::Amd => "https://www.amd.com/en/legal/eula/amd-software-eula.html",
        _ => "https://www.nvidia.com/en-us/drivers/geforce-license/",
    }
}

/// The name of a choice and what it does.
pub fn choice(choice: DriverChoice, vendor: Vendor) -> (Pair, Pair) {
    let amd = vendor == Vendor::Amd;
    match choice {
        DriverChoice::LaptopPower => (
            ["Funzioni per portatili", "Laptop features"],
            [
                "Dynamic Boost: divide la potenza tra processore e scheda video. Su un portatile lasciala.",
                "Dynamic Boost: shares the power between processor and graphics card. Keep it on a laptop.",
            ],
        ),
        DriverChoice::HdmiAudio => (
            ["Audio HDMI e DisplayPort", "HDMI and DisplayPort audio"],
            [
                "Serve se l'audio esce dal monitor o dalla TV.",
                "Needed if the sound comes from the monitor or the TV.",
            ],
        ),
        DriverChoice::PhysX => (
            ["PhysX", "PhysX"],
            [
                "Effetti fisici di alcuni giochi, quasi tutti vecchi.",
                "Physics effects of some games, almost all old.",
            ],
        ),
        DriverChoice::UsbC => (
            [
                "Porta USB-C della scheda video",
                "The graphics card's USB-C port",
            ],
            [
                "Solo per le schede che ne hanno una.",
                "Only for the cards that have one.",
            ],
        ),
        DriverChoice::MakerApp if amd => (
            ["AMD Software", "AMD Software"],
            [
                "L'app Adrenalin, con le impostazioni della scheda. Senza, resta solo il driver.",
                "The Adrenalin app, with the card's settings. Without it there is only the driver.",
            ],
        ),
        DriverChoice::MakerApp => (
            ["App NVIDIA", "NVIDIA App"],
            [
                "Overlay, registrazione e DLSS. Porta con sé la telemetria di NVIDIA, che le serve per funzionare.",
                "Overlay, recording and DLSS. It brings NVIDIA's telemetry along, which it needs to work.",
            ],
        ),
        DriverChoice::Recording => (
            ["Registrazione e streaming", "Recording and streaming"],
            [
                "Registra i giochi da AMD Software.",
                "Records games from AMD Software.",
            ],
        ),
        DriverChoice::VirtualReality => (
            ["Visori VR senza fili", "Wireless VR headsets"],
            [
                "Manda i giochi a un visore dalla rete di casa.",
                "Sends games to a headset over the home network.",
            ],
        ),
        DriverChoice::ProcessorTuning => (
            ["Regolazione del processore", "Processor tuning"],
            [
                "Permette ad AMD Software di regolare i processori Ryzen.",
                "Lets AMD Software tune Ryzen processors.",
            ],
        ),
        DriverChoice::Telemetry => (
            ["Telemetria di AMD", "AMD's telemetry"],
            [
                "Manda ad AMD dati su come usi il PC. Non serve ai giochi.",
                "Sends AMD data on how you use the PC. Games don't need it.",
            ],
        ),
        DriverChoice::LaptopDevices => (
            [
                "Microfono, fotocamera e NPU AMD",
                "AMD microphone, camera and NPU",
            ],
            [
                "Driver per i dispositivi AMD di alcuni portatili. Di solito li dà il produttore del portatile.",
                "Drivers for the AMD devices of some laptops. The laptop's maker usually gives them.",
            ],
        ),
        DriverChoice::AudioAwake => (
            [
                "Audio del monitor sempre pronto",
                "Monitor sound always ready",
            ],
            [
                "Non lo mette a riposo: evita il ritardo quando parte un suono. Consuma un po' di più.",
                "Never puts it to sleep: no delay when a sound starts. It uses a little more power.",
            ],
        ),
        DriverChoice::NoAnsel => (
            ["Spegni Ansel", "Turn off Ansel"],
            [
                "Lo strumento di NVIDIA per le foto nei giochi.",
                "NVIDIA's tool for photos in games.",
            ],
        ),
        DriverChoice::NoHdcp => (
            ["Spegni HDCP", "Turn off HDCP"],
            [
                "La protezione anticopia sul cavo del monitor. Senza, i film in streaming possono non vedersi o perdere qualità.",
                "The copy protection on the monitor's cable. Without it streaming films may not play or lose quality.",
            ],
        ),
        DriverChoice::NoUlps => (
            ["Spegni ULPS", "Turn off ULPS"],
            [
                "Il riposo profondo della scheda AMD. Può aiutare se lo schermo non si riaccende; consuma di più.",
                "The AMD card's deep sleep. It can help if the screen doesn't wake up; it uses more power.",
            ],
        ),
    }
}

pub const DRIVER: Pair = ["Driver video", "Graphics driver"];
pub const DRIVER_NOTE: Pair = [
    "Sempre: fa funzionare la scheda.",
    "Always: it makes the card work.",
];
pub const SETTINGS: Pair = ["Impostazioni del driver", "Driver settings"];
pub const SETTINGS_NOTE: Pair = [
    "Le puoi rimettere com'erano dalla pagina Driver.",
    "You can put them back as they were from the Drivers page.",
];
pub const NO_TELEMETRY: Pair = [
    "I programmi di telemetria di {maker} non vengono installati.",
    "{maker}'s telemetry programs are not installed.",
];
/// NVIDIA's app from before may survive its own clean installation.
pub const OLD_APP: Pair = [
    "Se avevi già l'app NVIDIA, la sua telemetria può essere rimasta: la togli dalla pagina Programmi.",
    "If you already had the NVIDIA App, its telemetry may still be there: you can remove it from the Programs page.",
];
pub const TELEMETRY: Pair = [
    "Con questa scelta si installa anche la telemetria di {maker}.",
    "With this choice {maker}'s telemetry is installed too.",
];
pub const LICENSE: Pair = [
    "Installando accetti la licenza di {maker}.",
    "By installing you accept {maker}'s license.",
];
pub const READ_LICENSE: Pair = ["Leggi la licenza", "Read the license"];
pub const ACCEPT: Pair = ["Accetta e installa", "Accept and install"];

pub const TITLE: Pair = [
    "Cosa installo con il driver {maker}?",
    "What should I install with the {maker} driver?",
];
pub const TEXT: Pair = [
    "Il vecchio driver è stato tolto. Scegli cosa aggiungere a quello nuovo: lo installa AFLA TWEAKS, senza altri programmi da aprire. Se chiudi questa finestra, la domanda torna al prossimo accesso.",
    "The old driver is gone. Choose what to add to the new one: AFLA TWEAKS installs it, with no other program to open. If you close this window, the question comes back at the next sign-in.",
];
pub const FLICKER: Pair = [
    "Durante l'installazione lo schermo può sfarfallare o diventare nero per qualche secondo. È normale: aspetta e non spegnere il PC.",
    "During the installation the screen may flicker or go black for a few seconds. It is normal: wait and don't turn off the PC.",
];
pub const SHADERS: Pair = [
    "Le cache degli shader sono state svuotate: al primo avvio i giochi le ricompilano, quindi possono caricare più lentamente e andare a scatti per qualche minuto.",
    "The shader caches were emptied: games compile them again the first time, so they may load more slowly and stutter for a few minutes.",
];
pub const BY_HAND: Pair = [
    "Preferisci fare da te? Apri il programma di {maker}.",
    "Prefer to do it yourself? Open {maker}'s program.",
];
/// The same, when the installation from the Drivers page failed.
pub const BY_PAGE: Pair = [
    "Puoi scaricare il driver dalla pagina ufficiale e installarlo tu.",
    "You can download the driver from the official page and install it yourself.",
];
/// What to pick in NVIDIA's installer, then in AMD's.
const ADVICE: [Pair; 2] = [
    [
        "Nel programma di NVIDIA scegli \"Personalizzata\", poi \"Esegui un'installazione pulita\".",
        "In NVIDIA's program pick \"Custom\", then \"Perform a clean installation\".",
    ],
    [
        "Nel programma di AMD, tra le opzioni aggiuntive, scegli quanto installare: solo il driver, il minimo o tutto.",
        "In AMD's program, among the additional options, pick how much to install: only the driver, the minimum or everything.",
    ],
];
pub fn advice(vendor: Vendor) -> Pair {
    ADVICE[usize::from(vendor == Vendor::Amd)]
}
pub const FOLLOW: Pair = ["Segui il programma di {maker}", "Follow {maker}'s program"];
pub const FOLLOW_TEXT: Pair = [
    "Si apre tra poco. Se non lo vedi, guarda nella barra delle applicazioni. Quando lo chiudi, qui compare com'è andata.",
    "It opens in a moment. If you don't see it, look in the taskbar. When you close it, how it went appears here.",
];
pub const OPEN_MAKERS: Pair = ["Apri il programma di {maker}", "Open {maker}'s program"];
pub const GIVE_UP: Pair = ["Non installare", "Don't install"];
pub const INSTALLING: Pair = [
    "Installo il driver {maker}…",
    "Installing the {maker} driver…",
];
pub const INSTALLING_TEXT: Pair = [
    "Può durare diversi minuti. L'installazione continua anche se questa finestra sparisce: alla fine compare un avviso.",
    "It can take several minutes. The installation goes on even if this window disappears: a message appears at the end.",
];
pub const DONE: Pair = [
    "Il driver {maker} è installato",
    "The {maker} driver is installed",
];
pub const DONE_TEXT: Pair = [
    "Riavvia il PC per finire. Le impostazioni della scheda video sono tornate quelle di fabbrica.",
    "Restart the PC to finish. The graphics card's settings are back to the factory ones.",
];
pub const MISSED: Pair = ["Non installati:", "Not installed:"];
pub const FAILED: Pair = [
    "Il driver {maker} non è stato installato",
    "The {maker} driver was not installed",
];
pub const FAILED_TEXT: Pair = [
    "Lo schermo funziona con il driver di base di Windows. Riprova, oppure apri il programma di {maker}. Una copia del driver di prima è nella cartella \"AFLA TWEAKS Ripristino\\Driver\\backup\" del disco di Windows.",
    "The screen works with Windows' basic driver. Try again, or open {maker}'s program. A copy of the previous driver is in the folder \"AFLA TWEAKS Ripristino\\Driver\\backup\" on the Windows drive.",
];
pub const RETRY: Pair = ["Riprova", "Try again"];
pub const RESTART: Pair = ["Riavvia ora", "Restart now"];
pub const LATER: Pair = ["Riavvio dopo", "Restart later"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_says_what_it_does_in_both_languages() {
        for vendor in [Vendor::Nvidia, Vendor::Amd] {
            for one in DriverChoice::of(vendor) {
                let (name, note) = choice(*one, vendor);
                assert!(!name[0].is_empty() && !name[1].is_empty());
                assert_ne!(note[0], note[1], "{one:?}");
            }
        }
    }
}
