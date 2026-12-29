//! The mice and keyboards the app can set inside, and which ones someone has
//! really tried.

use afla_core::compx;
use afla_core::input::Proof;
use afla_core::magnetic::{self, KEYCHRON, LEMOKEY};
use afla_core::xvi::{self, MODELS};
use afla_core::{
    ajazz, ajazz_aj200p, arbiter_keys, asus_boards, asus_mouse, atk_keys, atk_nearlink,
    attackshark_keys, aula, aula_keys, bytech, corsair_bragi, dareu_keys, darmoshark, eightbitdo,
    endgame, finalmouse, gearhub, gwolves, holtek_keys, huawei, hyperx, hyperx2, incott,
    intellimouse, keychron, kone_xp, ksnake, logitech_keys, mchose, mchose_keys, mm712, motospeed,
    ninjutso, pulsar, rapoo, razer_keys, redgear, redragon, redragon_compx, redragon_keys,
    redragon_m690, roccat, sinowealth, utechsmart, vaxee, wallhack, wlmouse_4k, wooting_keys,
    wuque_keys, xiaomi,
};

use super::*;

/// A family, or one model of it.
struct Row {
    icon: IconName,
    name: String,
    models: String,
    /// What the app can set.
    sets: &'static str,
}

/// The models someone has used the app with, each with what was tried.
fn verified(at: usize) -> Vec<Row> {
    let tried = MODELS.iter().filter(|model| model.tried);
    tried
        .map(|model| Row {
            icon: IconName::Mouse,
            name: format!("{} {}", model.maker, model.name),
            models: text::SHARK_TRIED[at].into(),
            sets: text::SETS_SHARK[at],
        })
        .collect()
}

/// The makers in the order they come, each with its models written once.
fn by_maker(
    all: impl Iterator<Item = (&'static str, &'static str)>,
) -> Vec<(&'static str, String)> {
    let mut makers: Vec<(&str, Vec<&str>)> = Vec::new();
    for (maker, name) in all {
        let place = makers.iter().position(|one| one.0 == maker);
        let place = place.unwrap_or_else(|| {
            makers.push((maker, Vec::new()));
            makers.len() - 1
        });
        if !makers[place].1.contains(&name) {
            makers[place].1.push(name);
        }
    }
    let joined = makers.into_iter();
    joined
        .map(|(maker, names)| (maker, names.join(", ")))
        .collect()
}

/// Those that only follow the commands of their family.
fn in_theory(at: usize) -> Vec<Row> {
    let magnetic = |maker| magnetic::names(maker).collect::<Vec<_>>().join(", ");
    let row = |icon, name: &str, models, sets: Both| Row {
        icon,
        name: name.into(),
        models,
        sets: sets[at],
    };
    let (mouse, keyboard) = (IconName::Mouse, IconName::Keyboard);
    let (mice, inside) = (text::SETS_MICE, text::SETS_MAGNETIC);
    let untried = MODELS.iter().filter(|model| !model.tried);
    let untried = untried.map(|model| (model.maker, model.name));
    let asus = asus_mouse::MODELS.iter().map(|model| ("ASUS", model.name));
    let mut rows: Vec<Row> = by_maker(untried.chain(compx::names()).chain(asus).chain(own_mice()))
        .into_iter()
        .map(|(maker, models)| {
            let sets = match maker {
                "ASUS" => text::SETS_ASUS_MICE,
                _ if xvi::has_colors(maker) => text::SETS_SHARK,
                _ => text::SETS_SENSOR,
            };
            row(mouse, maker, models, sets)
        })
        .collect();
    let boards = asus_boards::MODELS.iter().map(|model| model.name);
    let boards = boards.collect::<Vec<_>>().join(", ");
    rows.extend([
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
        row(keyboard, "ASUS", boards, text::SETS_ASUS),
    ]);
    let own = by_maker(own_keyboards());
    rows.extend(
        (own.into_iter()).map(|(maker, models)| row(keyboard, maker, models, text::SETS_OWN)),
    );
    rows.extend([row(
        keyboard,
        text::FAMILY_ASUS[at],
        text::MODELS_ASUS[at].into(),
        text::SETS_ASUS,
    )]);
    rows
}

/// The mice of the makers with commands of their own.
fn own_mice() -> impl Iterator<Item = (&'static str, &'static str)> {
    let all: [Vec<_>; 37] = [
        ajazz::names().collect(),
        ajazz_aj200p::names().collect(),
        aula::names().collect(),
        bytech::names().collect(),
        corsair_bragi::names().collect(),
        darmoshark::names().collect(),
        eightbitdo::names().collect(),
        endgame::names().collect(),
        gwolves::names().collect(),
        huawei::names().collect(),
        hyperx::names().collect(),
        hyperx2::names().collect(),
        incott::names().collect(),
        intellimouse::names().collect(),
        keychron::names().collect(),
        kone_xp::names().collect(),
        mchose::names().collect(),
        mm712::names().collect(),
        ninjutso::names().collect(),
        pulsar::names().collect(),
        rapoo::names().collect(),
        redragon::names().collect(),
        redragon_compx::names().collect(),
        redragon_m690::names().collect(),
        roccat::names().collect(),
        sinowealth::names().collect(),
        utechsmart::names().collect(),
        vaxee::names().collect(),
        finalmouse::names().collect(),
        ksnake::names().collect(),
        atk_nearlink::names().collect(),
        gearhub::names().collect(),
        redgear::names().collect(),
        motospeed::names().collect(),
        wallhack::names().collect(),
        wlmouse_4k::names().collect(),
        xiaomi::names().collect(),
    ];
    all.into_iter().flatten()
}

fn own_keyboards() -> impl Iterator<Item = (&'static str, &'static str)> {
    let all: [Vec<_>; 12] = [
        arbiter_keys::names().collect(),
        atk_keys::names().collect(),
        attackshark_keys::names().collect(),
        aula_keys::names().collect(),
        dareu_keys::names().collect(),
        holtek_keys::names().collect(),
        logitech_keys::names().collect(),
        mchose_keys::names().collect(),
        razer_keys::names().collect(),
        redragon_keys::names().collect(),
        wooting_keys::names().collect(),
        wuque_keys::names().collect(),
    ];
    all.into_iter().flatten()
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
            let names: Vec<_> = verified.iter().map(|row| row.name.as_str()).collect();
            assert_eq!(names, ["Attack Shark R5 Ultra"]);
            assert_eq!(theory[0].name, "Attack Shark");
            assert_eq!(
                theory[0].models,
                "M5 Ultra, R6, R8, RS3 Ultra, V2 Air, V8, R2, R3, X3 Pro"
            );
            assert!(theory.iter().all(|row| !row.models.is_empty()));
            let mut names: Vec<_> = theory
                .iter()
                .map(|row| (row.name.as_str(), row.sets))
                .collect();
            names.sort_unstable();
            assert!(names.windows(2).all(|two| two[0] != two[1]));
        }
    }
}
