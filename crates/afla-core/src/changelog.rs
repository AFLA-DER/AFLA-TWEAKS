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
        version: "0.3.0",
        date: None,
        title: text(
            "Servizi, riparazioni, disco, rete e driver",
            "Services, repairs, disk, network and drivers",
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
                "Controllo dei driver nella pagina Hardware; in Pro si installano da lì.",
                "A driver check in the Hardware page; in Pro they are installed from there.",
            ),
            text(
                "Ottimizzazioni in sei categorie, dodici nuove.",
                "Optimizations in six categories, twelve of them new.",
            ),
            text(
                "Programmi riconosce molte più app installate e le ordina per ogni colonna.",
                "Programs recognizes many more installed apps and sorts them by every column.",
            ),
            text(
                "Aggiornamenti dell'app cercati una volta al giorno o a ogni avvio; le note si leggono in Impostazioni.",
                "App updates checked once a day or at every launch; the notes can be read in Settings.",
            ),
        ],
    },
    Release {
        version: "0.2.1",
        date: None,
        title: text("Cerca aggiornamenti", "Check for updates"),
        changes: &[
            text(
                "Pulsante \"Cerca aggiornamenti\" in Impostazioni › Info, anche con gli aggiornamenti manuali.",
                "A \"Check for updates\" button in Settings › About, with manual updates too.",
            ),
            text(
                "Con gli aggiornamenti automatici l'app cerca circa una volta al giorno anche in sottofondo.",
                "With automatic updates the app also checks about once a day in the background.",
            ),
            text(
                "Le note di una versione nuova si leggono nella lingua dell'app, senza codici.",
                "The notes of a new version read in the app's language, without codes.",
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
            "Services, repairs, disk, network and drivers"
        );
        assert_eq!(older().len(), 4);
    }
}
