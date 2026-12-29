//! Two keys that are never down together, as the ones that go left and right:
//! inside a magnetic keyboard, or by Windows on every one.

use std::fmt::Debug;

use afla_core::magnetic::{Pair, Wins};

use super::keys::changed_row;
use super::*;

/// Left and right in games: A and D by their places.
const SIDEWAYS: [Key; 2] = [0x1e, 0x20];

pub struct Pairs<'a, K> {
    pub all: Vec<Pair<K>>,
    /// The keys chosen on the drawing.
    pub chosen: Vec<K>,
    /// Who can win.
    pub ways: &'static [Wins],
    pub name: &'a dyn Fn(&K) -> String,
    /// What the app has to see for it, if it isn't the keyboard's work.
    pub sees: Option<&'static str>,
    pub put: fn(&mut AflaApp, Vec<Pair<K>>, &mut Context<AflaApp>),
    /// Chooses these keys on the drawing.
    pub pick: fn(&mut AflaApp, [Key; 2], &mut Context<AflaApp>),
}

pub fn card_of<K: Copy + Debug + PartialEq + 'static>(
    pairs: Pairs<K>,
    ui: &Ui,
    at: usize,
    cx: &mut Context<AflaApp>,
) -> Div {
    let p = ui.p;
    let Pairs {
        all,
        chosen,
        ways,
        name,
        sees,
        put,
        pick,
    } = pairs;
    let both = |pair: &Pair<K>| pair.keys.each_ref().map(name).join(" + ");
    let wins = |pair: &Pair<K>, wins: Wins| {
        let [first, second] = pair.keys.each_ref().map(name);
        let place = Wins::ALL.iter().position(|one| *one == wins).unwrap_or(0);
        (text::WINS[place][at])
            .replace("{first}", &first)
            .replace("{second}", &second)
    };
    let two = match chosen[..] {
        [one, other] => {
            let has = |pair: &&Pair<K>| pair.keys.contains(&one) && pair.keys.contains(&other);
            let new = Pair {
                keys: [one, other],
                wins: Wins::Last,
            };
            Some((all.iter().find(has).copied(), new))
        }
        _ => None,
    };
    let chooser = two.map(|(has, new)| {
        let pair = has.unwrap_or(new);
        let ways = [None].into_iter().chain(ways.iter().copied().map(Some));
        let ways: Vec<_> = ways
            .enumerate()
            .map(|(place, way)| {
                let words = way.map_or(text::WINS_BOTH[at].into(), |way| wins(&pair, way));
                let on = way == has.map(|pair| pair.wins);
                let mut others = all.clone();
                others.retain(|one| Some(*one) != has);
                others.extend(way.map(|wins| Pair { wins, ..pair }));
                small_button(
                    format!("pair-{place}"),
                    words,
                    None,
                    ButtonKind::Choice(on),
                    cx.listener(move |this, _: &ClickEvent, _, cx| put(this, others.clone(), cx)),
                    ui,
                    cx,
                )
            })
            .collect();
        v_flex()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(both(&pair)))
            .child(h_flex().flex_wrap().gap_2().children(ways))
            .into_any_element()
    });
    let start = || {
        h_flex()
            .flex_wrap()
            .gap_3()
            .items_center()
            .child(body_text(text::OPPOSITES_PICK[at], &p))
            .child(small_button(
                "pair-sideways",
                text::OPPOSITES_SIDEWAYS[at],
                None,
                ButtonKind::Secondary,
                cx.listener(move |this, _: &ClickEvent, _, cx| pick(this, SIDEWAYS, cx)),
                ui,
                cx,
            ))
            .into_any_element()
    };
    let chooser = chooser.unwrap_or_else(start);
    let rows: Vec<_> = all
        .iter()
        .map(|pair| {
            let mut others = all.clone();
            others.retain(|one| one != pair);
            let remove: ClickHandler = Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                put(this, others.clone(), cx);
            }));
            changed_row(
                format!("pair-remove-{:?}", pair.keys),
                both(pair),
                wins(pair, pair.wins),
                text::PAIR_REMOVE[at],
                remove,
                ui,
                cx,
            )
        })
        .collect();
    card(&p)
        .gap_4()
        .child(headline(
            IconName::ArrowLeftRight,
            text::OPPOSITES[at],
            text::OPPOSITES_TEXT[at],
            &p,
        ))
        .child(attention(text::OPPOSITES_CHEAT[at], &p))
        .children(sees.map(|sees| body_text(sees, &p)))
        .child(chooser)
        .when(!rows.is_empty(), |card| {
            card.child(h_flex().flex_wrap().gap_2().children(rows))
        })
}
