//! The lights of ASUS's own ROG and TUF keyboards. Nobody has tried one with
//! this app yet.
//!
//! These keyboards never say how they are lit, nor what their keys were
//! changed to: the keys are left out, because the app couldn't check them.

use crate::asus_mouse::Paired;
use crate::key_lights::{AsusEffect, AsusGlow, AsusSpeed, rgb};

/// Every packet, the number of the report first. Those with a number other
/// than zero are a byte shorter.
pub const LONGEST: usize = 65;

/// How a keyboard wants its lights told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    Usual,
    /// The effects that move come in pieces.
    Pieces,
    /// The same as the usual one, with speeds of its own.
    Tuf,
    /// The TUF K1, which has five zones and fewer effects.
    K1,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    products: &'static [u16],
    /// Its numbers behind the receiver it shares with a mouse.
    omni: &'static [u16],
    way: Way,
}

const fn model(name: &'static str, products: &'static [u16], way: Way) -> Model {
    Model {
        name,
        products,
        omni: &[],
        way,
    }
}

const fn shared(
    name: &'static str,
    products: &'static [u16],
    omni: &'static [u16],
    way: Way,
) -> Model {
    Model {
        name,
        products,
        omni,
        way,
    }
}

pub const MODELS: [Model; 28] = [
    shared("ROG Azoth", &[0x1a83, 0x1a85], &[0x1a85], Way::Pieces),
    shared("ROG Azoth Extreme", &[0x1b3f], &[0x1b42], Way::Pieces),
    shared("ROG Azoth Extreme SE", &[0x1cef], &[0x1cf1], Way::Pieces),
    model("ROG Azoth X", &[0x1c24, 0x1c25], Way::Pieces),
    model("ROG Claymore II", &[0x196b], Way::Tuf),
    model("ROG Falchion", &[0x193c, 0x193e], Way::Usual),
    model("ROG Falchion Ace", &[0x1a64], Way::Usual),
    model("ROG Falchion Ace 75 HE", &[0x1c7d], Way::Pieces),
    model("ROG Falchion Ace HFX", &[0x1b7e], Way::Pieces),
    shared("ROG Falchion RX", &[0x1b04], &[0x1b06], Way::Pieces),
    model("ROG Strix Flare", &[0x1875], Way::Usual),
    model("ROG Strix Flare COD", &[0x18af], Way::Usual),
    model("ROG Strix Flare PNK LTD", &[0x18cf], Way::Usual),
    model("ROG Strix Flare II", &[0x19fe], Way::Usual),
    model("ROG Strix Flare II Animate", &[0x19fc], Way::Usual),
    model("ROG Strix Scope II", &[0x1ab3], Way::Pieces),
    model("ROG Strix Scope II RX", &[0x1ab5], Way::Pieces),
    shared("ROG Strix Scope II 96", &[0x1aae], &[0x1ab0], Way::Pieces),
    shared(
        "ROG Strix Scope II 96 RX",
        &[0x1b78],
        &[0x1b7a],
        Way::Pieces,
    ),
    model("ROG Strix Scope RX", &[0x1951], Way::Usual),
    model("ROG Strix Scope RX EVA Edition", &[0x1a55], Way::Usual),
    model("ROG Strix Scope RX EVA-02 Edition", &[0x1b12], Way::Usual),
    model("ROG Strix Scope RX TKL", &[0x1a05, 0x1a07], Way::Usual),
    model("TUF Gaming K1", &[0x1945], Way::K1),
    model("TUF Gaming K3", &[0x194b], Way::Tuf),
    model("TUF Gaming K3 Gen II", &[0x1b30], Way::Tuf),
    model(
        "TUF Gaming K3 Gen II Miku Edition",
        &[0x1c5e, 0x1c60],
        Way::Tuf,
    ),
    model("ASUS TX 98", &[0x1b3a], Way::Tuf),
];

pub fn find(product: u16) -> Option<&'static Model> {
    let mut all = MODELS.iter();
    all.find(|model| model.products.contains(&product))
}

/// The keyboard among the devices of a shared receiver, and the number of its
/// reports.
pub fn behind_omni(all: &[Paired]) -> Option<(&'static Model, u8)> {
    all.iter().find_map(|one| {
        let model = MODELS
            .iter()
            .find(|model| model.omni.contains(&one.product))?;
        Some((model, one.id))
    })
}

/// A whole packet, as long as this report is.
fn packet(id: u8, bytes: &[u8]) -> Vec<u8> {
    let mut packet = vec![0; if id == 0 { LONGEST } else { LONGEST - 1 }];
    packet[0] = id;
    packet[1..1 + bytes.len()].copy_from_slice(bytes);
    packet
}

/// Asks for the version: only the part that takes the lights answers.
pub fn ask_version(id: u8) -> Vec<u8> {
    packet(id, &[0x12, 0])
}

/// Whether it took the packet. `None` for the answer to something else.
pub fn answer(sent: &[u8], heard: &[u8]) -> Option<bool> {
    let heard = heard.get(..6)?;
    if heard[0] != sent[0] {
        return None;
    }
    match heard[1..3] {
        [0xff, 0xaa] => Some(false),
        [a, b] if sent[1..3] == [a, b] => Some(sent[1] != 0x12 || heard[5] != 0xfa),
        _ => None,
    }
}

/// Every level of brightness, as a percentage.
const LEVELS: [u8; 4] = [0, 33, 66, 100];

impl Model {
    pub fn effects(&self) -> &'static [AsusEffect] {
        match self.way {
            Way::K1 => &AsusEffect::BOARDS[..4],
            _ => &AsusEffect::BOARDS,
        }
    }

    /// The effect, then the order to keep it. `None` for an effect this
    /// keyboard doesn't have.
    pub fn glow(&self, id: u8, glow: AsusGlow) -> Option<Vec<Vec<u8>>> {
        if !self.effects().contains(&glow.effect) {
            return None;
        }
        let slow = AsusSpeed::ALL.iter().position(|one| *one == glow.speed)?;
        let speeds = match self.way {
            Way::K1 => [0, 1, 2],
            Way::Tuf => [12, 8, 4],
            _ => [255, 30, 10],
        };
        let speed = speeds[slow];
        let light = LEVELS[usize::from(glow.level).min(LEVELS.len() - 1)];
        let effect = match (self.way, glow.effect) {
            // It knows the wave by the number the others give to another one.
            (Way::K1, AsusEffect::Wave) => 3,
            (_, effect) => number(effect)?,
        };
        let [red, green, blue] = rgb(glow.color);
        // One color, or all of them.
        let many = u8::from(!glow.effect.has_color());
        let head = [0x51, 0x2c, effect, 0, speed, light, many];
        let with = |rest: &[u8]| packet(id, &[&head, rest].concat());
        let pieces = match glow.effect {
            AsusEffect::Wave | AsusEffect::Ripple => 2,
            AsusEffect::Quicksand => 1,
            _ => 0,
        };
        let mut all = match self.way {
            Way::K1 if glow.effect == AsusEffect::Wave => {
                let head = [0x51, 0x2c, effect, 0, speed, light, 0, 0, 0];
                let with = |rest: &[u8]| packet(id, &[&head, rest].concat());
                // Five colors: the last one goes first, by itself.
                let rest = [
                    [1, 255, 0, 0],
                    [2, 255, 255, 0],
                    [3, 0, 255, 0],
                    [4, 0, 0, 255],
                ];
                vec![with(&[5, 255, 0, 255]), with(&rest.concat())]
            }
            Way::K1 => vec![with(&[0, red, green, blue])],
            Way::Pieces if pieces > 0 => (0..=pieces)
                .rev()
                .map(|left| {
                    if left == pieces {
                        let head = [0x51, 0x2c, effect, left, speed, light, 1, 0, 2];
                        packet(id, &head)
                    } else {
                        packet(id, &[0x51, 0x2c, effect, left])
                    }
                })
                .collect(),
            _ if many == 1 => vec![with(&[0, 2])],
            // The second color and the background stay dark.
            _ => vec![with(&[0, 2, red, green, blue])],
        };
        all.push(packet(id, &[0x50, 0x55]));
        Some(all)
    }
}

/// The number these keyboards know an effect with.
fn number(effect: AsusEffect) -> Option<u8> {
    let known = [
        (AsusEffect::Still, 0),
        (AsusEffect::Breathe, 1),
        (AsusEffect::Cycle, 2),
        (AsusEffect::React, 3),
        (AsusEffect::Wave, 4),
        (AsusEffect::Ripple, 5),
        (AsusEffect::Stars, 6),
        (AsusEffect::Quicksand, 7),
        (AsusEffect::Current, 8),
        (AsusEffect::Rain, 9),
    ];
    let mut known = known.into_iter();
    known.find_map(|(one, number)| (one == effect).then_some(number))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn glow(effect: AsusEffect) -> AsusGlow {
        AsusGlow {
            effect,
            color: 0x55ff,
            ..Default::default()
        }
    }

    #[test]
    fn the_lights_are_told_then_kept() {
        let flare = find(0x1875).unwrap();
        let [effect, keep] = &flare.glow(0, glow(AsusEffect::Still)).unwrap()[..] else {
            panic!();
        };
        let wanted = [0, 0x51, 0x2c, 0, 0, 30, 100, 0, 0, 2, 0, 255, 0, 0];
        assert_eq!(effect[..14], wanted);
        assert_eq!(
            (effect.len(), keep[..4].to_vec()),
            (65, vec![0, 0x50, 0x55, 0])
        );
        let wave = flare.glow(0, glow(AsusEffect::Wave)).unwrap();
        assert_eq!(wave[0][..11], [0, 0x51, 0x2c, 4, 0, 30, 100, 1, 0, 2, 0]);
        let slow = AsusGlow {
            speed: AsusSpeed::Slow,
            level: 0,
            ..glow(AsusEffect::Rain)
        };
        let k3 = find(0x194b).unwrap().glow(0, slow).unwrap();
        assert_eq!(k3[0][3..8], [9, 0, 12, 0, 0]);
    }

    #[test]
    fn some_take_what_moves_in_pieces() {
        let azoth = find(0x1a83).unwrap();
        let wave = azoth.glow(2, glow(AsusEffect::Ripple)).unwrap();
        assert_eq!(wave.len(), 4);
        assert_eq!(wave[0][..10], [2, 0x51, 0x2c, 5, 2, 30, 100, 1, 0, 2]);
        assert_eq!(wave[1][..7], [2, 0x51, 0x2c, 5, 1, 0, 0]);
        assert_eq!(wave[2][..7], [2, 0x51, 0x2c, 5, 0, 0, 0]);
        assert!(wave.iter().all(|packet| packet.len() == 64));
        assert_eq!(azoth.glow(0, glow(AsusEffect::Quicksand)).unwrap().len(), 3);
        assert_eq!(azoth.glow(0, glow(AsusEffect::Still)).unwrap().len(), 2);
    }

    #[test]
    fn the_k1_has_its_own_way() {
        let k1 = find(0x1945).unwrap();
        let still = &k1.glow(0, glow(AsusEffect::Still)).unwrap()[0];
        assert_eq!(still[..12], [0, 0x51, 0x2c, 0, 0, 1, 100, 0, 0, 0, 255, 0]);
        let wave = k1.glow(0, glow(AsusEffect::Wave)).unwrap();
        assert_eq!(wave[0][3..15], [3, 0, 1, 100, 0, 0, 0, 5, 255, 0, 255, 0]);
        assert_eq!(wave[1][10..18], [1, 255, 0, 0, 2, 255, 255, 0]);
        assert_eq!(k1.glow(0, glow(AsusEffect::Rain)), None);
    }

    /// Only the lights and the order to keep them, whatever is chosen.
    #[test]
    fn no_packet_touches_anything_else() {
        for model in &MODELS {
            for effect in model.effects() {
                for packet in model.glow(0, glow(*effect)).unwrap() {
                    assert!(matches!(packet[1..3], [0x51, 0x2c] | [0x50, 0x55]));
                }
            }
            // A laptop's own effect.
            assert_eq!(model.glow(0, glow(AsusEffect::Pulse)), None);
        }
    }

    #[test]
    fn an_answer_is_of_its_own_packet() {
        let sent = ask_version(0);
        let mut heard = sent.clone();
        assert_eq!(answer(&sent, &heard), Some(true));
        heard[5] = 0xfa;
        assert_eq!(answer(&sent, &heard), Some(false));
        assert_eq!(answer(&sent, &[0, 0xff, 0xaa, 0, 0, 0]), Some(false));
        assert_eq!(answer(&sent, &[0, 0x51, 0x2c, 0, 0, 0]), None);
        assert_eq!(answer(&sent, &heard[..4]), None);
    }

    #[test]
    fn every_number_is_of_one_keyboard() {
        let all = MODELS.iter().flat_map(|model| model.products);
        let mut all: Vec<u16> = all.copied().collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
        // No mouse has one of them.
        assert!((all.iter()).all(|one| crate::asus_mouse::find(*one, "").is_none()));
        let paired = [(0x1a92, 3), (0x1b06, 2)].map(|(product, id)| Paired { product, id });
        let (model, id) = behind_omni(&paired).unwrap();
        assert_eq!((model.name, id), ("ROG Falchion RX", 2));
        assert_eq!(find(0x19b6), None);
    }
}
