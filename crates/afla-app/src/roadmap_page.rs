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
        items: &[item(
            IconName::Gauge,
            ["FPS nei giochi", "FPS in games"],
            [
                "Fotogrammi al secondo e scatti dentro Monitor live, anche nella registrazione.",
                "Frames per second and stutters in Live monitor, in its recording too.",
            ],
        )],
    },
    Group {
        title: ["Più avanti", "Further ahead"],
        text: [
            "Idee già decise, che chiedono più prove prima di arrivare su un PC vero.",
            "Ideas already decided that need more testing before they reach a real PC.",
        ],
        items: &[item(
            IconName::Microchip,
            ["BIOS, UEFI e firmware", "BIOS, UEFI and firmware"],
            [
                "Impostazioni e aggiornamento dove il produttore del PC lo permette, con i rischi scritti prima.",
                "Settings and updates where the PC's maker allows it, with the risks written first.",
            ],
        )],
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
