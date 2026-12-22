//! The texts of the pages new in 0.3.0. An explanation is a group of three,
//! simple, normal and technical (`ExplainLevel::pick`); names, buttons and
//! warnings are the same at every level.

use afla_core::settings::Language;
use gpui_kit::App;

/// An explanation at the three levels.
pub type Levels = [&'static str; 3];

pub struct Tools {
    pub services: Services,
}

pub fn tools(cx: &App) -> &'static Tools {
    match crate::settings_store::settings(cx).language {
        Language::It => &IT,
        Language::En => &EN,
    }
}

pub struct Services {
    pub subtitle: Levels,
    pub search: &'static str,
    pub reading: &'static str,
    pub empty: &'static str,
    /// All, Windows, other programs.
    pub owners: [&'static str; 3],
    /// All, running, stopped, changed by the app.
    pub states: [&'static str; 4],
    pub any_start: &'static str,
    /// In the order of `StartKind::ALL`.
    pub starts: [&'static str; 4],
    /// Name, state, start type, origin.
    pub columns: [&'static str; 4],
    pub running: &'static str,
    pub stopped: &'static str,
    pub changed: &'static str,
    pub essential: &'static str,
    /// Before the file's maker, under the description.
    pub source_windows: &'static str,
    pub source_other: &'static str,
    pub no_description: &'static str,
    pub key_name: &'static str,
    pub command: &'static str,
    pub account: &'static str,
    pub needs: &'static str,
    pub needed_by: &'static str,
    pub start_title: &'static str,
    pub start_text: Levels,
    pub apply: &'static str,
    pub restore: &'static str,
    /// Before the original start type.
    pub original: &'static str,
    pub start_now: &'static str,
    pub stop_now: &'static str,
    pub stop_yes: &'static str,
    /// Before the services that stop too.
    pub stops_too: &'static str,
    pub essential_warning: &'static str,
    pub essential_yes: &'static str,
    pub undo_text: Levels,
    pub done_start: &'static str,
    pub done_restore: &'static str,
    pub done_run: &'static str,
    pub done_stop: &'static str,
    pub no_point: &'static str,
    pub working: &'static str,
}

static IT: Tools = Tools {
    services: Services {
        subtitle: [
            "I programmi che lavorano in silenzio, senza finestra. Clicca su uno per sapere a cosa serve e per cambiarlo.",
            "Tutti i servizi di questo PC, di Windows e dei programmi. Clicca su uno per i dettagli, per avviarlo o fermarlo e per decidere quando parte.",
            "Servizi Win32 letti dal Service Control Manager (EnumServicesStatusEx), driver esclusi. I servizi per utente compaiono una volta, con lo stato della tua copia.",
        ],
        search: "Cerca per nome o descrizione",
        reading: "Leggo i servizi…",
        empty: "Nessun servizio con questi filtri.",
        owners: ["Tutti", "Di Windows", "Di altri programmi"],
        states: ["Tutti", "In esecuzione", "Fermi", "Modificati da te"],
        any_start: "Ogni avvio",
        starts: [
            "Automatico",
            "Automatico ritardato",
            "Manuale",
            "Disattivato",
        ],
        columns: ["NOME", "STATO", "AVVIO", "ORIGINE"],
        running: "In esecuzione",
        stopped: "Fermo",
        changed: "Modificato",
        essential: "Essenziale",
        source_windows: "Descrizione scritta dentro Windows, autore del file:",
        source_other: "Descrizione registrata in Windows dal programma, autore del file:",
        no_description: "Windows non ha una descrizione per questo servizio.",
        key_name: "Nome del servizio",
        command: "Programma",
        account: "Account",
        needs: "Ha bisogno di",
        needed_by: "Serve a",
        start_title: "Quando parte",
        start_text: [
            "Automatico: parte con il PC. Ritardato: parte poco dopo. Manuale: parte solo quando serve. Disattivato: non parte mai.",
            "Automatico: parte con Windows. Ritardato: parte un paio di minuti dopo, così l'avvio è più leggero. Manuale: lo avvia Windows o un programma quando serve. Disattivato: non può partire.",
            "Valori Start e DelayedAutostart del servizio, scritti con ChangeServiceConfig: 2 automatico (ritardato con DelayedAutostart = 1), 3 su richiesta o per evento trigger, 4 disattivato.",
        ],
        apply: "Applica",
        restore: "Rimetti l'originale",
        original: "Prima della tua modifica:",
        start_now: "Avvia ora",
        stop_now: "Ferma ora",
        stop_yes: "Sì, ferma",
        stops_too: "Si fermano anche i servizi che ne hanno bisogno:",
        essential_warning: "Windows ha bisogno di questo servizio. Se lo fermi o lo disattivi, il PC può perdere la rete, la protezione o l'accesso, oppure non avviarsi più. Continua solo se sai come tornare indietro con il kit d'emergenza.",
        essential_yes: "Ho capito, continua",
        undo_text: [
            "L'app si segna com'era: puoi rimetterlo a posto da qui quando vuoi.",
            "Prima di cambiare l'avvio l'app crea il punto di ripristino del giorno e salva l'originale nel kit d'emergenza. Avviare o fermare vale fino al prossimo riavvio.",
            "Prima della scrittura: SRSetRestorePoint (uno al giorno, se Protezione sistema è attiva) e valori Start/DelayedAutostart in valori.json e ripristina.cmd del kit. Avvio e arresto usano StartService e ControlService e non cambiano la configurazione.",
        ],
        done_start: "Avvio cambiato",
        done_restore: "Avvio originale rimesso",
        done_run: "Servizio avviato",
        done_stop: "Servizio fermato",
        no_point: "senza punto di ripristino: Protezione sistema è spenta",
        working: "Lavoro in corso…",
    },
};

static EN: Tools = Tools {
    services: Services {
        subtitle: [
            "The programs that work silently, without a window. Click one to learn what it does and to change it.",
            "Every service on this PC, from Windows and from programs. Click one for its details, to start or stop it and to choose when it starts.",
            "Win32 services read from the Service Control Manager (EnumServicesStatusEx), drivers left out. Per-user services show once, with the state of your copy.",
        ],
        search: "Search by name or description",
        reading: "Reading the services…",
        empty: "No service matches these filters.",
        owners: ["All", "From Windows", "From other programs"],
        states: ["All", "Running", "Stopped", "Changed by you"],
        any_start: "Any startup",
        starts: ["Automatic", "Automatic, delayed", "Manual", "Disabled"],
        columns: ["NAME", "STATUS", "STARTUP", "SOURCE"],
        running: "Running",
        stopped: "Stopped",
        changed: "Changed",
        essential: "Essential",
        source_windows: "Description written inside Windows, file made by:",
        source_other: "Description registered in Windows by the program, file made by:",
        no_description: "Windows has no description for this service.",
        key_name: "Service name",
        command: "Program",
        account: "Account",
        needs: "Needs",
        needed_by: "Needed by",
        start_title: "When it starts",
        start_text: [
            "Automatic: starts with the PC. Delayed: starts shortly after. Manual: starts only when needed. Disabled: never starts.",
            "Automatic: starts with Windows. Delayed: starts a couple of minutes later, so startup is lighter. Manual: Windows or a program starts it when needed. Disabled: it can't start.",
            "The service's Start and DelayedAutostart values, written with ChangeServiceConfig: 2 automatic (delayed with DelayedAutostart = 1), 3 on demand or by trigger, 4 disabled.",
        ],
        apply: "Apply",
        restore: "Put the original back",
        original: "Before your change:",
        start_now: "Start now",
        stop_now: "Stop now",
        stop_yes: "Yes, stop it",
        stops_too: "The services that need it stop too:",
        essential_warning: "Windows needs this service. If you stop or disable it, the PC can lose its network, its protection or sign-in, or may no longer start. Go on only if you know how to go back with the emergency kit.",
        essential_yes: "I understand, continue",
        undo_text: [
            "The app remembers how it was: you can put it back from here whenever you like.",
            "Before changing the startup, the app makes the day's restore point and saves the original in the emergency kit. Starting or stopping lasts until the next restart.",
            "Before writing: SRSetRestorePoint (one a day, if System Protection is on) and the Start/DelayedAutostart values in the kit's valori.json and ripristina.cmd. Start and stop use StartService and ControlService and don't change the configuration.",
        ],
        done_start: "Startup changed",
        done_restore: "Original startup put back",
        done_run: "Service started",
        done_stop: "Service stopped",
        no_point: "without a restore point: System Protection is off",
        working: "Working…",
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_explanation_has_three_different_levels_in_two_languages() {
        let levels = |tools: &Tools| {
            let services = &tools.services;
            vec![services.subtitle, services.start_text, services.undo_text]
        };
        for (it, en) in levels(&IT).into_iter().zip(levels(&EN)) {
            for text in [it, en] {
                assert!(text[0] != text[1] && text[1] != text[2], "{}", text[1]);
            }
            for level in 0..3 {
                assert_ne!(it[level], en[level]);
            }
        }
    }
}
