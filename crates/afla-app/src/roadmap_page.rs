//! "Coming next": the one page about what the app doesn't do yet. Nothing
//! here can be clicked, and no date is promised.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::*;

use crate::i18n::Both;
use crate::pages::Page;
use crate::settings_store::settings;
use crate::widgets::*;

/// Two columns of text side by side need more room than one.
const COLUMNS_MAX_WIDTH: f32 = 1200.;

struct Item {
    icon: IconName,
    title: Both,
    text: Both,
}

struct Group {
    title: Both,
    text: Both,
    items: &'static [Item],
}

const fn item(icon: IconName, title: Both, text: Both) -> Item {
    Item { icon, title, text }
}

const GROUPS: [Group; 2] = [
    Group {
        title: ["Prossimi passi", "Next steps"],
        text: [
            "Le prime cose su cui si lavora dopo questa versione.",
            "The first things to work on after this version.",
        ],
        items: &[
            item(
                IconName::Package,
                ["Windows su misura", "Windows made to measure"],
                [
                    "Una ISO di Windows 11 preparata da te, a partire da quella ufficiale: cosa togliere e cosa lasciare.",
                    "A Windows 11 ISO prepared by you from the official one: what to take out and what to leave in.",
                ],
            ),
            item(
                IconName::Gauge,
                ["Overlay nei giochi", "Overlay in games"],
                [
                    "FPS, scatti, uso e temperature sopra il gioco. Scegli tu cosa mostrare, dove, con quali colori e grandezza.",
                    "FPS, stutters, usage and temperatures over the game. You choose what to show, where, in which colors and size.",
                ],
            ),
            item(
                IconName::Gamepad2,
                ["Ottimizza i giochi", "Optimize games"],
                [
                    "Le impostazioni grafiche di giochi come Apex Legends, con tre scelte: qualità, prestazioni o suggerite per il tuo PC. Quelle di prima si rimettono con un clic.",
                    "The graphics settings of games such as Apex Legends, in three choices: quality, performance or suggested for your PC. The ones from before come back with a click.",
                ],
            ),
            item(
                IconName::MonitorCog,
                ["Impostazioni della scheda video", "Graphics card settings"],
                [
                    "Le voci del driver NVIDIA o AMD spiegate una per una, con quelle consigliate e il ritorno ai valori di prima.",
                    "The NVIDIA or AMD driver's settings explained one by one, with the suggested ones and a way back to the values from before.",
                ],
            ),
            item(
                IconName::HeartPulse,
                ["Usura dei dischi", "Disk wear"],
                [
                    "Usura, ore d'uso e temperatura di ogni SSD e disco. Oggi la Home avvisa solo se Windows segnala un problema.",
                    "Wear, hours of use and temperature of each SSD and disk. Today Home only warns when Windows reports a problem.",
                ],
            ),
            item(
                IconName::Thermometer,
                ["Avviso di temperatura", "Temperature warning"],
                [
                    "Una notifica se il processore o la scheda video restano troppo caldi, mentre fai altro. Oggi lo dice la Home.",
                    "A notification if the processor or the graphics card stays too hot while you do something else. Today Home says it.",
                ],
            ),
        ],
    },
    Group {
        title: ["Più avanti", "Further ahead"],
        text: [
            "Idee già decise, che chiedono più prove prima di arrivare su un PC vero.",
            "Ideas already decided that need more testing before they reach a real PC.",
        ],
        items: &[
            item(
                IconName::Trophy,
                ["Riepilogo della partita", "Game summary"],
                [
                    "Alla fine del gioco: FPS medi, momenti peggiori e confronto con la volta prima. Oggi Monitor live misura già uso e temperature mentre giochi.",
                    "When the game ends: average FPS, worst moments and a comparison with the last time. Today Live monitor already measures usage and temperatures while you play.",
                ],
            ),
            item(
                IconName::Rocket,
                ["Profili dei giochi", "Game profiles"],
                [
                    "All'avvio di un gioco cambia piano di energia, notifiche e overlay. Alla fine rimette tutto com'era.",
                    "When a game starts it changes power plan, notifications and overlay. When it ends, everything goes back.",
                ],
            ),
            item(
                IconName::Turtle,
                ["Perché il PC è lento adesso", "Why the PC is slow now"],
                [
                    "Guarda processore, memoria, disco, temperature e avvio, e dice la causa più probabile.",
                    "Looks at processor, memory, disk, temperatures and startup, and says the most likely cause.",
                ],
            ),
            item(
                IconName::ListClock,
                ["Cosa è cambiato", "What changed"],
                [
                    "Un diario di programmi, driver e aggiornamenti installati, accanto agli errori.",
                    "A diary of the programs, drivers and updates installed, next to the errors.",
                ],
            ),
            item(
                IconName::Wifi,
                ["Chi usa Internet", "Who uses the Internet"],
                [
                    "Quale programma sta scaricando o caricando in questo momento.",
                    "Which program is downloading or uploading right now.",
                ],
            ),
            item(
                IconName::ListChecks,
                ["PC nuovo in pochi passi", "New PC in a few steps"],
                [
                    "Una guida tra driver, programmi, tweak e backup, con un sì per ogni passo.",
                    "A guide through drivers, programs, tweaks and backup, with a yes for each step.",
                ],
            ),
            item(
                IconName::Microchip,
                ["BIOS, UEFI e firmware", "BIOS, UEFI and firmware"],
                [
                    "Impostazioni e aggiornamento dove il produttore del PC lo permette, con i rischi scritti prima.",
                    "Settings and updates where the PC's maker allows it, with the risks written first.",
                ],
            ),
        ],
    },
];

pub fn render(ui: &Ui, cx: &App) -> AnyElement {
    let p = ui.p;
    let s = settings(cx);
    let at = s.language as usize;
    let info = Page::Roadmap.info(s.language, s.mode);
    let mut groups = fitting_grid("roadmap-groups", 2, 400. * s.text_factor(), cx).gap_5();
    for group in &GROUPS {
        let rows = group.items.iter().map(|item| {
            list_row(&p)
                .gap_4()
                .child(icon_badge(item.icon, p.accent, 36., &p))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(item.title[at]),
                        )
                        .child(body_text(item.text[at], &p)),
                )
        });
        groups = groups.child(
            card(&p)
                .min_w_0()
                .child(
                    v_flex()
                        .gap_1()
                        .child(section_title(group.title[at]))
                        .child(body_text(group.text[at], &p)),
                )
                .children(rows),
        );
    }
    let blocks = vec![
        page_header(info.title, info.short, &p).into_any_element(),
        groups.into_any_element(),
    ];
    page("roadmap", Some(COLUMNS_MAX_WIDTH), blocks, &ui.scroll)
}
