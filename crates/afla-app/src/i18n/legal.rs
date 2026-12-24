//! The app's legal texts (PRD §6.10): the terms of use, the legal notice and
//! the note above the license, whose own text stays in English (the Free
//! Software Foundation recognizes no translation as official). A change here
//! needs a new `installer::LEGAL_VERSION`: the app then asks again.

use super::Both;

/// A numbered paragraph: its title and its text.
pub type Clause = (Both, Both);

pub const TERMS: [Clause; 10] = [
    (
        ["Che cosa accetti", "What you accept"],
        [
            "Questi termini regolano l'uso di AFLA TWEAKS (\"l'app\"), distribuita gratuitamente da AFLA DER (\"l'autore\"). Accettandoli dichiari di aver letto anche l'avviso legale e la licenza. Se non sei d'accordo, non installare l'app; se l'hai già installata, puoi disinstallarla quando vuoi.",
            "These terms govern the use of AFLA TWEAKS (\"the app\"), distributed free of charge by AFLA DER (\"the author\"). By accepting them you confirm that you have also read the legal notice and the license. If you don't agree, don't install the app; if it is already installed, you can uninstall it at any time.",
        ],
    ),
    (
        ["Rapporto con la licenza", "Relation to the license"],
        [
            "L'app è software libero con licenza GNU GPL, versione 3 o successiva. La licenza ti dà il diritto di usare, studiare, copiare, modificare e distribuire il programma. Questi termini non limitano nessuno di quei diritti: se una frase di questo testo è in contrasto con la licenza, vale la licenza.",
            "The app is free software under the GNU GPL, version 3 or later. The license gives you the right to use, study, copy, modify and distribute the program. These terms limit none of those rights: if a sentence of this text conflicts with the license, the license prevails.",
        ],
    ),
    (
        [
            "Su quali computer puoi usarla",
            "On which computers you may use it",
        ],
        [
            "Usa l'app solo su computer tuoi, o su computer per i quali il proprietario ti ha autorizzato a cambiare le impostazioni. In azienda o a scuola chiedi prima a chi gestisce il computer. Se sei minorenne, chiedi a un genitore o a chi ne fa le veci.",
            "Use the app only on computers of your own, or on computers whose owner has authorized you to change the settings. At work or at school, first ask whoever manages the computer. If you are a minor, ask a parent or guardian.",
        ],
    ),
    (
        ["Le modifiche le scegli tu", "You choose the changes"],
        [
            "Nessuna modifica parte senza una tua scelta: la confermi ogni volta, oppure accendi tu quelle che poi si ripetono da sole, come la pulizia programmata e gli aggiornamenti dell'app e dei programmi. Prima di confermare leggi la spiegazione e il livello di rischio indicati nell'app, e tieni una copia dei tuoi file importanti su un altro disco.",
            "No change starts without your choice: you confirm it each time, or you turn on the ones that then repeat by themselves, such as the scheduled cleanup and the updates of the app and of the programs. Before confirming, read the explanation and the risk level shown in the app, and keep a copy of your important files on another drive.",
        ],
    ),
    (
        [
            "Programmi e servizi di altri",
            "Programs and services of others",
        ],
        [
            "Dall'app puoi scaricare programmi e driver e usare servizi che appartengono ad altri, per esempio Microsoft, NVIDIA, AMD, GitHub e Cloudflare. Ognuno ha le proprie condizioni e la propria informativa sulla privacy, che accetti con il suo fornitore. L'autore non li controlla. AFLA TWEAKS non è affiliata a queste aziende; i loro nomi e marchi appartengono ai rispettivi proprietari.",
            "From the app you can download programs and drivers and use services that belong to others, for example Microsoft, NVIDIA, AMD, GitHub and Cloudflare. Each has its own terms and privacy notice, which you accept with its provider. The author does not control them. AFLA TWEAKS is not affiliated with these companies; their names and trademarks belong to their respective owners.",
        ],
    ),
    (
        ["I tuoi dati", "Your data"],
        [
            "L'autore non raccoglie e non riceve i tuoi dati: l'app non ha account e non invia statistiche. Impostazioni, profilo, registri e backup restano sul tuo computer. Quando usi una funzione che va su Internet, come la ricerca di aggiornamenti, il download di programmi e driver o il test della rete, il servizio contattato riceve, come per ogni sito, il tuo indirizzo IP e i dati tecnici della richiesta, e li tratta secondo la propria informativa.",
            "The author does not collect or receive your data: the app has no accounts and sends no statistics. Settings, profile, logs and backups stay on your computer. When you use a feature that goes on the Internet, such as the search for updates, the download of programs and drivers or the network test, the service contacted receives, as any website does, your IP address and the technical data of the request, and handles them under its own privacy notice.",
        ],
    ),
    (
        ["Prezzo e donazioni", "Price and donations"],
        [
            "L'app è gratuita. Le donazioni sono libere: non comprano funzioni, assistenza o garanzie.",
            "The app is free of charge. Donations are voluntary: they buy no features, support or warranties.",
        ],
    ),
    (
        ["Nome e logo", "Name and logo"],
        [
            "La licenza riguarda il codice, non il nome \"AFLA TWEAKS\" e il suo logo. Chi distribuisce una versione modificata deve usare un nome e un logo diversi, in modo che nessuno la scambi per quella dell'autore.",
            "The license covers the code, not the name \"AFLA TWEAKS\" and its logo. Whoever distributes a modified version must use a different name and logo, so that nobody mistakes it for the author's.",
        ],
    ),
    (
        ["Se il testo cambia", "If the text changes"],
        [
            "Se questi testi cambiano in modo importante, una nuova versione dell'app te li mostra e ti chiede di nuovo se li accetti. La versione che hai accettato vale fino a quel momento.",
            "If these texts change in an important way, a new version of the app shows them to you and asks again whether you accept them. The version you accepted applies until then.",
        ],
    ),
    (
        ["Legge applicabile", "Governing law"],
        [
            "Si applica la legge italiana. Se sei un consumatore, restano validi i diritti che la legge del paese in cui vivi ti garantisce e che non si possono togliere con un accordo, compreso quello di rivolgerti al giudice del luogo in cui vivi. Se una parte di questi termini non è valida, le altre restano valide.",
            "Italian law applies. If you are a consumer, you keep the rights that the law of the country where you live guarantees you and that an agreement cannot take away, including the right to go to the court of the place where you live. If a part of these terms is not valid, the others stay valid.",
        ],
    ),
];

pub const NOTICE: [Clause; 6] = [
    (
        ["Che cosa può cambiare l'app", "What the app can change"],
        [
            "AFLA TWEAKS modifica impostazioni di Windows e del computer. Può cambiare il registro, i servizi e le attività pianificate, installare o togliere programmi e driver, eliminare file durante la pulizia, regolare energia e schermi e usare le impostazioni di avvio. Le versioni future potranno intervenire anche su firmware, BIOS e impostazioni del kernel.",
            "AFLA TWEAKS changes settings of Windows and of the computer. It can change the registry, the services and the scheduled tasks, install or remove programs and drivers, delete files during the cleanup, adjust power and displays and use the boot settings. Future versions may also act on firmware, BIOS and kernel settings.",
        ],
    ),
    (
        ["Quali rischi ci sono", "What the risks are"],
        [
            "Alcune modifiche possono rendere instabile il sistema, impedire l'avvio di Windows, far perdere dati, ridurre la sicurezza o danneggiare l'hardware. Alcune possono far decadere la garanzia del produttore o violare le regole di un gioco o di un programma. Il risultato cambia da un computer all'altro: l'autore non promette un aumento delle prestazioni.",
            "Some changes can make the system unstable, stop Windows from starting, cause data loss, reduce security or damage the hardware. Some can void the manufacturer's warranty or break the rules of a game or a program. The result varies from one computer to another: the author promises no performance gain.",
        ],
    ),
    (
        ["Come tornare indietro", "How to go back"],
        [
            "Prima di ogni modifica l'app salva i valori originali, quando è possibile, e ti propone un backup. Prima delle modifiche di sistema ti propone anche un punto di ripristino di Windows. Questi aiuti riducono il rischio ma non lo eliminano e non sostituiscono una copia dei tuoi file. Le azioni che non si possono annullare, come l'eliminazione di file, sono segnalate prima della conferma.",
            "Before every change the app saves the original values, when possible, and offers you a backup. Before system changes it also offers a Windows restore point. These aids reduce the risk but do not remove it, and they don't replace a copy of your files. Actions that cannot be undone, such as deleting files, are pointed out before you confirm.",
        ],
    ),
    (
        ["Nessuna garanzia", "No warranty"],
        [
            "Come prevedono gli articoli 15 e 16 della licenza GNU GPL, l'app è fornita \"così com'è\", senza garanzie di alcun tipo, né espresse né implicite, comprese quelle di commerciabilità e di idoneità a uno scopo particolare, nei limiti consentiti dalla legge.",
            "As sections 15 and 16 of the GNU GPL provide, the app is provided \"as is\", without warranties of any kind, express or implied, including those of merchantability and fitness for a particular purpose, to the extent permitted by law.",
        ],
    ),
    (
        ["Limiti di responsabilità", "Limits of liability"],
        [
            "Nei limiti massimi consentiti dalla legge, l'autore non risponde dei danni causati dall'uso dell'app o dall'impossibilità di usarla, compresi la perdita di dati, i danni all'hardware e il mancato guadagno. Questo limite non vale nei casi in cui la legge non lo permette: in particolare per dolo o colpa grave (articolo 1229 del codice civile italiano), per i danni alla vita e alla salute delle persone e per i diritti che la legge riconosce ai consumatori.",
            "To the maximum extent permitted by law, the author is not liable for damages caused by the use of the app or by the impossibility of using it, including data loss, hardware damage and loss of profit. This limit does not apply where the law does not allow it: in particular for willful misconduct or gross negligence (article 1229 of the Italian Civil Code), for harm to people's life and health and for the rights the law grants to consumers.",
        ],
    ),
    (
        ["Informazioni, non consulenza", "Information, not advice"],
        [
            "Le spiegazioni e i consigli mostrati nell'app sono informazioni generali e non sostituiscono l'assistenza del produttore del computer o di un tecnico. Se non sei sicuro di una modifica, non farla.",
            "The explanations and suggestions shown in the app are general information and do not replace the support of the computer's manufacturer or of a technician. If you are not sure about a change, don't make it.",
        ],
    ),
];

pub const TERMS_TITLE: Both = ["Termini d'uso", "Terms of use"];
pub const NOTICE_TITLE: Both = ["Avviso legale", "Legal notice"];
pub const LICENSE_TITLE: Both = ["Licenza", "License"];
/// The whole license, as the Free Software Foundation publishes it.
pub const LICENSE_TEXT: &str = include_str!("../../../../LICENSE");
pub const LICENSE_NOTE: Both = [
    "AFLA TWEAKS - Copyright (C) 2026 AFLA DER. Questo programma è software libero: puoi ridistribuirlo e modificarlo secondo la GNU General Public License pubblicata dalla Free Software Foundation, versione 3 o, a tua scelta, qualsiasi versione successiva. È distribuito nella speranza che sia utile, ma SENZA ALCUNA GARANZIA. Il testo ufficiale della licenza, qui sotto, è solo in inglese. Per usare il programma non serve accettarla: serve rispettarla se lo copi o lo modifichi per distribuirlo.",
    "AFLA TWEAKS - Copyright (C) 2026 AFLA DER. This program is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version. It is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY. The official text of the license is below. You don't need to accept it to use the program: you must follow it if you copy or modify the program to distribute it.",
];

pub const DOCS_TITLE: Both = [
    "Termini, avviso legale e licenza",
    "Terms, notice and license",
];
pub const DOCS_AGREE: Both = ["Accetto", "I accept"];
/// Under the documents, before the last one is open.
pub const DOCS_HINT: Both = [
    "Apri tutti e tre i documenti per poter accettare.",
    "Open all three documents to be able to accept.",
];
pub const DOCS_ALL_READ: Both = [
    "Accetti i termini d'uso e l'avviso legale.",
    "You accept the terms of use and the legal notice.",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texts_are_whole_in_both_languages() {
        for (title, text) in TERMS.iter().chain(&NOTICE) {
            for at in 0..2 {
                assert!(!title[at].is_empty() && text[at].len() > 80, "{title:?}");
                assert!(text[at].ends_with('.'), "{title:?}");
            }
        }
    }

    /// The license is the FSF's text, not a cut one.
    #[test]
    fn the_license_is_complete() {
        assert!(LICENSE_TEXT.contains("GNU GENERAL PUBLIC LICENSE"));
        assert!(LICENSE_TEXT.contains("15. Disclaimer of Warranty."));
        assert!(LICENSE_TEXT.contains("END OF TERMS AND CONDITIONS"));
    }
}
