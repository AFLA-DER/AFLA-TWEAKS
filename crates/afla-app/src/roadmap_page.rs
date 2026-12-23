//! "Coming next": the one page about what the app doesn't do yet. Nothing
//! here can be clicked, and no date is promised.

use gpui_kit::assets::IconName;
use gpui_kit::component::v_flex;
use gpui_kit::*;

use crate::i18n::Both;
use crate::pages::Page;
use crate::settings_store::settings;
use crate::widgets::*;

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
                IconName::Gauge,
                ["FPS nei giochi", "FPS in games"],
                [
                    "Fotogrammi al secondo e scatti dentro Monitor live, anche nella registrazione.",
                    "Frames per second and stutters in Live monitor, in its recording too.",
                ],
            ),
            item(
                IconName::Thermometer,
                [
                    "Temperatura di ogni core del processore",
                    "Temperature of each processor core",
                ],
                [
                    "Windows non la dà ai programmi: serve un driver firmato, che sarà una scelta tua.",
                    "Windows doesn't give it to programs: it takes a signed driver, which will be your choice.",
                ],
            ),
            item(
                IconName::Power,
                [
                    "Avvio spiegato voce per voce",
                    "Startup explained entry by entry",
                ],
                [
                    "In Programmi › Avvio, quanto pesa ogni programma sull'accensione e a cosa serve.",
                    "In Programs › Startup, how much each program weighs on the start and what it is for.",
                ],
            ),
            item(
                IconName::DatabaseBackup,
                ["Backup del sistema", "System backup"],
                [
                    "Copia dei driver installati, punto di ripristino anche per i tweak senza amministratore e ritorno guidato, una modifica alla volta.",
                    "A copy of the installed drivers, a restore point for the tweaks without administrator rights too, and a guided way back, one change at a time.",
                ],
            ),
            item(
                IconName::PanelBottom,
                [
                    "Barra delle applicazioni e menu Start",
                    "Taskbar and Start menu",
                ],
                [
                    "Le loro opzioni in Personalizzazione, accanto a quelle che ci sono già.",
                    "Their options in Personalization, next to the ones already there.",
                ],
            ),
            item(
                IconName::CalendarClock,
                ["Pulizia programmata", "Scheduled cleanup"],
                [
                    "Ogni settimana o ogni mese, con le cartelle da non toccare mai.",
                    "Every week or every month, with the folders never to touch.",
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
                IconName::Microchip,
                ["BIOS, UEFI e firmware", "BIOS, UEFI and firmware"],
                [
                    "Impostazioni e aggiornamento dove il produttore del PC lo permette, con i rischi scritti prima.",
                    "Settings and updates where the PC's maker allows it, with the risks written first.",
                ],
            ),
            item(
                IconName::Cpu,
                [
                    "Driver AMD installati dall'app",
                    "AMD drivers installed by the app",
                ],
                [
                    "Come oggi per NVIDIA: scaricati, controllati e installati. Per ora l'app apre la pagina ufficiale.",
                    "As for NVIDIA today: downloaded, checked and installed. For now the app opens the official page.",
                ],
            ),
            item(
                IconName::Palette,
                [
                    "Colore d'accento e righe compatte",
                    "Accent color and compact rows",
                ],
                [
                    "Il colore dell'app a scelta, e meno spazio tra le righe per gli schermi piccoli.",
                    "The app's color of your choice, and less space between rows for small screens.",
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
    let mut blocks = vec![page_header(info.title, info.short, &p).into_any_element()];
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
        blocks.push(
            card(&p)
                .child(
                    v_flex()
                        .gap_1()
                        .child(section_title(group.title[at]))
                        .child(body_text(group.text[at], &p)),
                )
                .children(rows)
                .into_any_element(),
        );
    }
    page("roadmap", Some(PAGE_MAX_WIDTH), blocks, &ui.scroll)
}
