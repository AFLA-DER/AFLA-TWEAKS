//! What changed in each version of AFLA TWEAKS, newest first. Built into the
//! app: reading it needs no connection. Since 28/11/2026 the "What's new"
//! window shows made-up examples instead (the user's request); this history
//! goes back on show when they are replaced.
//!
//! When the version in Cargo.toml changes, add its entry at the top: a test
//! fails until the newest entry matches the app's version.

use crate::settings::Language;

/// A sentence in Italian and English.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    pub it: &'static str,
    pub en: &'static str,
}

impl Text {
    pub fn get(self, language: Language) -> &'static str {
        match language {
            Language::It => self.it,
            Language::En => self.en,
        }
    }
}

const fn text(it: &'static str, en: &'static str) -> Text {
    Text { it, en }
}

/// One version and what it brought.
#[derive(Clone, Copy, Debug)]
pub struct Release {
    pub version: &'static str,
    /// Day it was published (YYYY-MM-DD); `None` while it is still in development.
    pub date: Option<&'static str>,
    pub title: Text,
    pub changes: &'static [Text],
}

/// Every version, newest first.
pub const RELEASES: &[Release] = &[
    Release {
        version: "0.5.1",
        date: Some("2026-12-31"),
        title: text(
            "Tema di Capodanno e tante correzioni",
            "New Year theme and many fixes",
        ),
        changes: &[
            text(
                "Il tema di Capodanno, con il conto alla rovescia nella barra del titolo e a tutto schermo.",
                "The New Year theme, with the countdown in the title bar and on the whole screen.",
            ),
            text(
                "Tasto destro su un programma installato: Avvia app e Apri percorso file.",
                "Right click an installed program: Start app and Open file location.",
            ),
            text(
                "Otto effetti in più per le luci della tastiera e macro più semplici.",
                "Eight more keyboard light effects and simpler macros.",
            ),
            text(
                "PawnIO per le temperature si installa anche dalla prima configurazione.",
                "PawnIO for the temperatures can be installed from the first setup too.",
            ),
            text(
                "I pulsanti della finestra rispondono sempre al clic.",
                "The window's buttons always take the click.",
            ),
        ],
    },
    Release {
        version: "0.5.0",
        date: Some("2026-12-30"),
        title: text(
            "Consigli nella Home, Linux con la scrivania, tastiera e mouse, misura mentre giochi",
            "Advice in Home, Linux with a desktop, keyboard and mouse, measuring while you play",
        ),
        changes: &[
            text(
                "Consigli nella Home: al massimo tre cose da sistemare, dalla più importante, con il pulsante giusto.",
                "Advice in Home: at most three things to fix, the most important first, with the right button.",
            ),
            text(
                "I moduli nella scheda della memoria di Monitor live: slot, velocità e una stima del profilo XMP o EXPO.",
                "The modules in Live monitor's memory card: slots, speed and an estimate of the XMP or EXPO profile.",
            ),
            text(
                "Misura durante un'app, in Monitor live: parte e si ferma da sola o con una scorciatoia, con i limiti che scegli.",
                "Measure while using an app, in Live monitor: it starts and stops by itself or with a shortcut, with the limits you choose.",
            ),
            text(
                "I giochi dell'Epic Games Launcher tra i programmi installati.",
                "The Epic Games Launcher's games among the installed programs.",
            ),
            text(
                "Catalogo dei programmi rifatto: 48 consigliati, categorie nuove e il tag open source.",
                "The programs catalog redone: 48 recommended, new categories and the open source tag.",
            ),
            text(
                "Servizi su misura, in Pro: dici cosa usi e quali app partono con il PC, l'app disattiva il resto.",
                "Tailored services, in Pro: say what you use and which apps start with the PC, the app disables the rest.",
            ),
            text(
                "Pagina Linux, in Pro: installi una distribuzione, la usi in una finestra con la sua scrivania e scegli quanto PC può usare.",
                "Linux page, in Pro: install a distribution, use it in a window with its desktop and choose how much of the PC it may use.",
            ),
            text(
                "Test dei dischi: le stesse prove di CrystalDiskMark, con i risultati salvati per confrontarli.",
                "Disk test: the same tests as CrystalDiskMark, with the results saved to compare them.",
            ),
            text(
                "Pagine Tastiera, Mouse, Macro e USB: tasti e pulsanti da cambiare, prove, luci, switch magnetici e profili per gioco.",
                "Keyboard, Mouse, Macros and USB pages: keys and buttons to change, tests, lights, magnetic switches and profiles for each game.",
            ),
            text(
                "Batteria del mouse accanto all'orologio: icona, numero o immagini tue, quanto dura ancora e avvisi all'80% e al 20%.",
                "The mouse's battery by the clock: icon, number or your own pictures, how long it still lasts and reminders at 80% and 20%.",
            ),
            text(
                "Modalità daltonico nella pagina Schermo: filtro, intensità e rinforzo dei colori. E il carattere OpenDyslexic.",
                "Color blind mode in the Display page: filter, intensity and color boost. And the OpenDyslexic font.",
            ),
            text(
                "Energia: i piani AFLA-PERFORMANCE, AFLA-BALANCED e AFLA-ECO, che non spengono lo schermo e non sospendono il PC.",
                "Power: the plans AFLA-PERFORMANCE, AFLA-BALANCED and AFLA-ECO, which never turn off the screen or put the PC to sleep.",
            ),
            text(
                "Driver: scegli quale versione del driver NVIDIA o AMD installare, anche una più vecchia.",
                "Drivers: choose which version of the NVIDIA or AMD driver to install, an older one too.",
            ),
            text(
                "Filtri e ricerca in Diagnostica › Affidabilità.",
                "Filters and search in Diagnostics › Reliability.",
            ),
            text(
                "Node.js, il JDK di Java e gli altri programmi installati per tutti gli utenti ora si disinstallano.",
                "Node.js, Java's JDK and the other programs installed for every user can now be uninstalled.",
            ),
        ],
    },
    Release {
        version: "0.4.1",
        date: Some("2026-12-26"),
        title: text(
            "Correzioni: driver AMD, temperature dei core, colori e schermo intero",
            "Fixes: AMD drivers, core temperatures, colors and full screen",
        ),
        changes: &[
            text(
                "Temperature dei core: spariscono appena le spegni, e i Ryzen 3000 e 5000 da 6 o 12 core indicano quali core leggere.",
                "Core temperatures: they go as soon as you turn them off, and 6 or 12-core Ryzen 3000 and 5000 say which cores to read.",
            ),
            text(
                "Colori dello schermo: \"Rimetti com'era\" riporta quelli che avevi prima di usare l'app.",
                "Screen colors: \"Put back as it was\" brings back the ones you had before using the app.",
            ),
            text(
                "Spazio su disco: F11 usa davvero tutto lo schermo, e si esce con F11, con Esc o cambiando pagina.",
                "Disk space: F11 really uses the whole screen, and F11, Esc or another page leaves it.",
            ),
            text(
                "Selettore per il colore del rettangolo di selezione, con tinta, intensità, luminosità e codice.",
                "A picker for the color of the selection rectangle, with hue, saturation, lightness and code.",
            ),
            text(
                "Installazione pulita: puoi scegliere un file da importare al primo avvio.",
                "Clean installation: you can choose a file to import at the first start.",
            ),
            text(
                "Driver AMD: l'app riconosce la scheda nel pacchetto ufficiale e installa la versione che scegli.",
                "AMD drivers: the app recognizes the card in the official package and installs the version you choose.",
            ),
            text(
                "Driver: riattivi una scheda video disattivata, reinstalli la versione che hai, il file scaricato resta fino all'installazione e puoi aprirne la cartella.",
                "Drivers: turn a disabled graphics card on, reinstall the version you have, the downloaded file stays until it is installed and you can open its folder.",
            ),
        ],
    },
    Release {
        version: "0.4.0",
        date: Some("2026-12-25"),
        title: text(
            "Impostazioni rifatte, backup del sistema e il tuo colore",
            "Settings rebuilt, system backup and your own color",
        ),
        changes: &[
            text(
                "Colore dell'app rosso, verde o a scelta, solo tra quelli che si vedono bene, e righe compatte.",
                "App color red, green or your own, only among those that show well, and compact rows.",
            ),
            text(
                "L'app si aggiorna da sola: scarica la versione nuova, la controlla e si riavvia quando vuoi tu.",
                "The app updates itself: it downloads the new version, checks it and restarts when you want.",
            ),
            text(
                "Impostazioni in nove parti: l'aspetto sta tutto insieme e le opzioni di una pagina stanno in quella pagina.",
                "Settings in nine parts: the looks are all together and the options of a page are on that page.",
            ),
            text(
                "Esporta e importa solo quello che scegli: aspetto, preferenze, profilo, tweak e altro.",
                "Export and import only what you pick: looks, preferences, profile, tweaks and more.",
            ),
            text(
                "Backup del sistema: punti di ripristino, copia dei driver e modifiche annullate una alla volta.",
                "System backup: restore points, a copy of the drivers and changes undone one at a time.",
            ),
            text(
                "Spazio su disco con icone, miniature, mappa, anteprima, vista piena e file nascosti a scelta.",
                "Disk space with icons, thumbnails, a map, a preview, a full view and hidden files if you want them.",
            ),
            text(
                "Programmi › Avvio spiega ogni voce: a cosa serve, chi l'ha firmata e quanto pesa.",
                "Programs › Startup explains each entry: what it is for, who signed it and what it weighs.",
            ),
            text(
                "Personalizzazione cambia anche la barra, il menu Start e la disposizione degli schermi, con anteprime in una finestra a parte.",
                "Personalization also changes the taskbar, the Start menu and the arrangement of the screens, with previews in their own window.",
            ),
            text(
                "Pulizia programmata ogni settimana o ogni mese, e cartelle da non toccare mai.",
                "Scheduled cleanup every week or every month, and folders never to touch.",
            ),
            text(
                "Driver NVIDIA e AMD cercati per la tua scheda e installati dall'app con le sole parti che scegli; installazione pulita anche per AMD.",
                "NVIDIA and AMD drivers looked up for your card and installed by the app with only the parts you pick; clean installation for AMD too.",
            ),
            text(
                "Temperatura di ogni core in Monitor live, con PawnIO, che si installa solo dopo un sì.",
                "Temperature of each core in Live monitor, with PawnIO, installed only after a yes.",
            ),
            text(
                "Installer e disinstallazione ridisegnati, con il kit d'emergenza a portata di clic.",
                "Installer and uninstaller redrawn, with the emergency kit a click away.",
            ),
            text(
                "Collegamento sul desktop dall'installer, da Start e dalle Impostazioni.",
                "Desktop shortcut from the installer, from Start and from Settings.",
            ),
            text(
                "Corretta la chiusura improvvisa durante la Pulizia.",
                "Fixed the sudden closing during Cleanup.",
            ),
        ],
    },
    Release {
        version: "0.3.0",
        date: Some("2026-12-23"),
        title: text(
            "Undici pagine nuove o rifatte: tutti i menu funzionano",
            "Eleven new or rebuilt pages: every menu works",
        ),
        changes: &[
            text(
                "Livello di spiegazione semplice, normale o tecnico per ottimizzazioni, servizi, riparazioni, rete e driver.",
                "A simple, normal or technical explanation level for optimizations, services, repairs, the network and drivers.",
            ),
            text(
                "Spazio su disco: misura un disco intero e apre, copia, sposta, rinomina ed elimina file e cartelle.",
                "Disk space: measures a whole drive and opens, copies, moves, renames and deletes files and folders.",
            ),
            text(
                "Pagine nuove Rete, Riparazioni e Servizi; in Pro la pagina Rete cambia anche il DNS.",
                "New Network, Repairs and Services pages; in Pro the Network page also changes the DNS.",
            ),
            text(
                "Pagina Driver: controllo dei driver, e in Pro si installano da lì.",
                "Drivers page: a driver check, and in Pro they are installed from there.",
            ),
            text(
                "Ottimizzazione si chiama Tweak: sei categorie e tredici voci nuove.",
                "Optimization is now called Tweaks: six categories and thirteen new entries.",
            ),
            text(
                "Programmi riconosce molte più app installate e le ordina per ogni colonna.",
                "Programs recognizes many more installed apps and sorts them by every column.",
            ),
            text(
                "Aggiornamenti dell'app cercati una volta al giorno, a ogni avvio o con il pulsante \"Cerca aggiornamenti\"; le note si leggono in Impostazioni, nella lingua dell'app.",
                "App updates checked once a day, at every launch or with the \"Check for updates\" button; the notes can be read in Settings, in the app's language.",
            ),
            text(
                "Pagina Download: coda dei programmi da riordinare, mettere in pausa e riprovare.",
                "Downloads page: a queue of programs to reorder, pause and try again.",
            ),
            text(
                "Monitor live: grafici, frequenze, temperature e consumi, con minimi, medi e massimi nel tempo che scegli.",
                "Live monitor: graphs, frequencies, temperatures and power, with lowest, average and highest over the time you choose.",
            ),
            text(
                "Energia: i piani di Windows con ogni loro impostazione, e due piani consigliati per fisso e portatile.",
                "Power: Windows' plans with every setting they have, and two suggested plans for desktops and laptops.",
            ),
            text(
                "Personalizzazione: sfondo, rettangolo di selezione, opzioni dei file ed effetti visivi.",
                "Personalization: background, selection rectangle, file options and visual effects.",
            ),
            text(
                "Attività pianificate: cosa parte da solo sul PC; in Pro si accendono, si spengono e si avviano.",
                "Scheduled tasks: what runs by itself on the PC; in Pro they are turned on, turned off and started.",
            ),
            text(
                "Diagnostica: l'affidabilità giorno per giorno e tutti i registri eventi di Windows.",
                "Diagnostics: reliability day by day and all of Windows' event logs.",
            ),
            text(
                "L'icona vicino all'orologio apre l'app con un doppio clic; in Impostazioni si può scegliere un clic solo.",
                "The icon by the clock opens the app with a double click; a single click can be chosen in Settings.",
            ),
            text(
                "Disinstallazione: i programmi ancora aperti vengono indicati e si chiudono con un tasto.",
                "Uninstalling: programs still open are named, and a button closes them.",
            ),
        ],
    },
    Release {
        version: "0.2.0",
        date: Some("2026-12-21"),
        title: text(
            "Le ottimizzazioni con amministratore",
            "Optimizations with administrator rights",
        ),
        changes: &[
            text(
                "Dieci ottimizzazioni con amministratore, solo in Pro, con il kit d'emergenza prima di ognuna e un punto di ripristino al giorno.",
                "Ten optimizations with administrator rights, Pro only, with the emergency kit before each one and a restore point a day.",
            ),
            text(
                "Pulizia con dodici voci, e in Pro i dispositivi fantasma.",
                "Cleanup with twelve items, and phantom devices in Pro.",
            ),
            text(
                "Icona nell'area di notifica con il menu del clic destro.",
                "An icon in the notification area with a right-click menu.",
            ),
            text(
                "Pagina Hardware con frequenza e risoluzione degli schermi, e la pagina Ottimizzazione rifatta.",
                "Hardware page with the screens' refresh rate and resolution, and the Optimization page redone.",
            ),
        ],
    },
    Release {
        version: "0.1.0",
        date: Some("2026-12-07"),
        title: text(
            "La prima versione da installare",
            "The first version to install",
        ),
        changes: &[
            text(
                "Pulizia dei file temporanei e della cache delle miniature: prima la stima, poi la pulizia ad app chiusa, con la ragione di ogni file rimasto.",
                "Cleanup of temporary files and the thumbnail cache: first the estimate, then the cleanup with the app closed, with the reason for every file left.",
            ),
            text(
                "Programmi › Avvio: i programmi che partono con Windows, da accendere e spegnere come in Gestione attività.",
                "Programs › Startup: the programs that start with Windows, switched on and off as in Task Manager.",
            ),
            text(
                "Dieci ottimizzazioni nuove senza amministratore, ognuna provata applicando, controllando e annullando.",
                "Ten new optimizations without administrator, each one tested by applying, checking and undoing it.",
            ),
            text(
                "Installazione, aggiornamento che tiene i dati e disinstallazione con il ripristino di un backup.",
                "Install, update keeping your data and uninstall with the restore of a backup.",
            ),
            text(
                "Internet solo col tuo permesso: senza, nessuna chiamata a GitHub, WinGet o Google.",
                "Internet only with your permission: without it, no calls to GitHub, WinGet or Google.",
            ),
        ],
    },
    Release {
        version: "0.0.1",
        date: None,
        title: text("Il primo prototipo", "The first prototype"),
        changes: &[
            text(
                "Home essenziale: saluto per ora del giorno, ricerca al centro, ottimizzazioni attive, ultimo backup e aiuto su Discord.",
                "A clean Home: a greeting for the time of day, search in the middle, active optimizations, the last backup and help on Discord.",
            ),
            text(
                "Impostazioni divise in sette parti: Aspetto, Account, Home, Download, Accessibilità, Permessi e Info.",
                "Settings in seven parts: Appearance, Account, Home, Downloads, Accessibility, Permissions and About.",
            ),
            text(
                "Prima apertura guidata: lingua, profilo, tema, menu, aggiornamenti automatici o manuali e community Discord.",
                "A guided first launch: language, profile, theme, menu, automatic or manual updates and the Discord community.",
            ),
            text(
                "Profilo con nome e immagine, notifiche e download nella barra del titolo, che si personalizza col tasto destro.",
                "A profile with name and picture, notifications and downloads in the title bar, customizable with a right click.",
            ),
            text(
                "Avanti e indietro tra le pagine con i tasti laterali del mouse o Alt + frecce.",
                "Back and forward between pages with the mouse side buttons or Alt + arrows.",
            ),
            text(
                "Ottimizzazione: sei ritocchi sicuri, ognuno si annulla con un clic.",
                "Optimization: six safe tweaks, each one undone in a click.",
            ),
            text(
                "Ogni ottimizzazione ha la sua scheda, con il colore del rischio nell'angolo e uno slider ON/OFF da cliccare o trascinare.",
                "Every optimization has its own card, with the risk color in the corner and an ON/OFF slider to click or drag.",
            ),
            text(
                "Backup consigliato alla prima apertura, backup automatici con limiti e avviso quando manca: ora salvano anche le ottimizzazioni accese.",
                "A backup suggested on first launch, automatic backups with limits and a reminder when one is missing: they now also keep which optimizations are on.",
            ),
            text(
                "Ctrl + Z annulla l'ultima modifica; tutte le scorciatoie si cambiano in Impostazioni › Scorciatoie.",
                "Ctrl + Z undoes the last change; every shortcut can be changed in Settings › Shortcuts.",
            ),
            text(
                "Modalità Pro: la pagina Logs con tutto quello che l'app ha fatto, all'ora esatta, e gli errori con il codice.",
                "Pro mode: the Logs page with everything the app did, to the second, and errors with their code.",
            ),
            text(
                "Monitor dal vivo di processore, memoria, disco, scheda video e processi.",
                "Live monitor of processor, memory, disk, graphics card and processes.",
            ),
            text(
                "Ricerca in tutta l'app con Ctrl + K.",
                "Search the whole app with Ctrl + K.",
            ),
            text(
                "Temi Scuro, OLED e Chiaro; testo dal 25% al 200%; animazioni che seguono Windows.",
                "Dark, OLED and Light themes; text from 25% to 200%; animations that follow Windows.",
            ),
            text(
                "Menu a sinistra, a destra o in alto, anche fluttuante.",
                "Menu on the left, on the right or at the top, also floating.",
            ),
            text(
                "Backup e preset delle impostazioni.",
                "Backups and presets of your settings.",
            ),
            text(
                "Notifiche lette che spariscono con un'animazione, clic più affidabili e scorrimento con la rotella anche negli elenchi.",
                "Read notifications fade away, clicks are more reliable and the wheel button also scrolls lists.",
            ),
        ],
    },
];

/// The newest version.
pub fn latest() -> &'static Release {
    &RELEASES[0]
}

/// The versions before the newest one, newest first.
pub fn older() -> &'static [Release] {
    &RELEASES[1..]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(version: &str) -> Vec<u32> {
        version
            .split('.')
            .map(|part| part.parse().expect("version numbers only"))
            .collect()
    }

    #[test]
    fn newest_entry_is_the_app_version() {
        assert_eq!(latest().version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn versions_go_from_newest_to_oldest() {
        for pair in RELEASES.windows(2) {
            assert!(parts(pair[0].version) > parts(pair[1].version));
        }
    }

    #[test]
    fn every_entry_is_complete_in_both_languages() {
        for release in RELEASES {
            assert!(
                !release.changes.is_empty(),
                "{} has no changes",
                release.version
            );
            for line in std::iter::once(&release.title).chain(release.changes) {
                assert!(
                    !line.it.is_empty() && !line.en.is_empty(),
                    "{}",
                    release.version
                );
            }
            if let Some(date) = release.date {
                let date: Vec<&str> = date.split('-').collect();
                assert!(date.len() == 3 && date[0].len() == 4, "{}", release.version);
            }
        }
        assert_eq!(
            latest().title.get(Language::En),
            "New Year theme and many fixes"
        );
        assert_eq!(older().len(), 7);
    }

    /// The release workflow runs the tests from the version's tag: without
    /// its date, the version's GitHub button would lead to the list of
    /// versions instead of its own page.
    #[test]
    fn a_tagged_version_has_its_date() {
        if std::env::var("GITHUB_REF_TYPE").as_deref() == Ok("tag") {
            assert!(latest().date.is_some(), "{} has no date", latest().version);
        }
    }
}
