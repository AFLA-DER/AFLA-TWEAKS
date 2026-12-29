//! The mice and keyboards the app can set inside, and which ones someone has
//! really tried.

use afla_core::input::Proof;
use afla_core::magnetic::{self, KEYCHRON, LEMOKEY};
use afla_core::mouse::MODELS;

use super::*;

/// A family, or one model of it.
struct Row {
    icon: IconName,
    name: &'static str,
    models: String,
    /// What the app can set.
    sets: &'static str,
}

const SHARK: &str = "Attack Shark";

/// The models someone has used the app with, each with what was tried.
fn verified(at: usize) -> Vec<Row> {
    let tried = MODELS.into_iter().filter(|model| model.tried);
    tried
        .map(|model| Row {
            icon: IconName::Mouse,
            name: model.name,
            models: text::SHARK_TRIED[at].into(),
            sets: text::SETS_SHARK[at],
        })
        .collect()
}

/// Those that only follow the public commands of their family.
fn in_theory(at: usize) -> Vec<Row> {
    let sharks = MODELS.into_iter().filter(|model| !model.tried);
    let sharks = sharks.map(|model| model.name.trim_start_matches(SHARK).trim());
    let magnetic = |maker| magnetic::names(maker).collect::<Vec<_>>().join(", ");
    let row = |icon, name, models, sets: Both| Row {
        icon,
        name,
        models,
        sets: sets[at],
    };
    let (mouse, keyboard) = (IconName::Mouse, IconName::Keyboard);
    let (mice, inside) = (text::SETS_MICE, text::SETS_MAGNETIC);
    vec![
        row(
            mouse,
            SHARK,
            sharks.collect::<Vec<_>>().join(", "),
            text::SETS_SHARK,
        ),
        row(mouse, "Logitech", text::MODELS_LOGITECH[at].into(), mice),
        row(mouse, "Razer", text::MODELS_RAZER[at].into(), mice),
        row(keyboard, "Keychron HE", magnetic(KEYCHRON), inside),
        row(keyboard, "Lemokey HE", magnetic(LEMOKEY), inside),
        row(
            keyboard,
            text::FAMILY_VIA[at],
            text::MODELS_VIA[at].into(),
            text::SETS_VIA,
        ),
        row(
            keyboard,
            text::FAMILY_ASUS[at],
            text::MODELS_ASUS[at].into(),
            text::SETS_ASUS,
        ),
    ]
}

pub fn filter(shown: Proof, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> AnyElement {
    let all = [
        (Proof::All, IconName::List),
        (Proof::Verified, IconName::BadgeCheck),
        (Proof::Theory, IconName::Info),
    ];
    let all = (all.into_iter().zip(text::PROOFS))
        .map(|((proof, icon), name)| (proof, name[at].into(), icon))
        .collect();
    segmented_with_icons("supported-proof", all, shown, ui, cx, |proof, cx| {
        settings_store::save_view(cx, |s| s.supported = proof);
    })
    .into_any_element()
}

pub fn render(shown: Proof, ui: &Ui, at: usize, cx: &mut Context<AflaApp>) -> Vec<AnyElement> {
    let p = ui.p;
    let list = |rows: Vec<Row>| v_flex().children(rows.into_iter().map(|one| row(one, at, &p)));
    let mut blocks = Vec::new();
    if shown != Proof::Theory {
        let (title, words) = (text::VERIFIED[at], text::VERIFIED_TEXT[at]);
        let head = headline_in(IconName::BadgeCheck, p.green, title, words, &p);
        blocks.push(card(&p).child(head).child(list(verified(at))));
    }
    if shown != Proof::Verified {
        let (title, words) = (text::IN_THEORY[at], text::IN_THEORY_TEXT[at]);
        let head = headline(IconName::Info, title, words, &p);
        blocks.push(card(&p).child(head).child(list(in_theory(at))));
    }
    blocks.push(
        card(&p)
            .child(body_text(text::EVERY_OTHER[at], &p))
            .child(tell_us(
                "supported-tell-us",
                text::TELL_IT_WORKS,
                ui,
                at,
                cx,
            )),
    );
    blocks
        .into_iter()
        .map(|one| one.into_any_element())
        .collect()
}

fn row(row: Row, at: usize, p: &Palette) -> Div {
    list_row(p)
        .child(icon_badge(row.icon, p.accent, 34., p))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(row.name))
                .child(div().text_sm().child(row.models))
                .child(body_text(text::IT_SETS[at].replace("{what}", row.sets), p)),
        )
}

#[cfg(test)]
mod tests {
    use super::{in_theory, verified};

    #[test]
    fn a_model_is_in_one_list_only() {
        for at in [0, 1] {
            let (verified, theory) = (verified(at), in_theory(at));
            let names: Vec<_> = verified.iter().map(|row| row.name).collect();
            assert_eq!(names, ["Attack Shark R5 Ultra"]);
            assert_eq!(theory[0].models, "M5 Ultra, R6, R8");
            assert!(theory.iter().all(|row| !row.models.is_empty()));
        }
    }
}
