use super::*;

/// Every mouse there is, as it would say it is.
fn mice() -> Vec<Mouse> {
    let hello = |cid: u8, mid: u8, kind: u8| {
        let mut reply = [0; LONGEST];
        reply[..2].copy_from_slice(&[8, command::HELLO]);
        reply[10..13].copy_from_slice(&[cid, mid, kind]);
        reply
    };
    let mut all: Vec<Mouse> = ATK
        .iter()
        .filter_map(|row| atk(row.vendor, row.product, row.code))
        .collect();
    for (vendor, products) in [
        (COMPX, (0xf500..=0xfb60).collect::<Vec<u16>>()),
        (ENDGAME, (0x1960..=0x1982).collect()),
        (HATOR, vec![0x0cec]),
        (DAREU, vec![0x1114, 0x1117, 0x1154, 0x1196]),
    ] {
        for product in products {
            match find(vendor, product) {
                Some(Known::Mouse(mouse)) => all.push(mouse),
                Some(Known::Ask(ask)) if ask.0[1] == command::HELLO => {
                    let codes = [7, 10, 14, 0x17, 0x3e, 0x7c].into_iter();
                    let codes = codes.flat_map(|cid| (0..=0x2f).map(move |mid| (cid, mid)));
                    all.extend(codes.filter_map(|(cid, mid)| {
                        match told(vendor, product, &hello(cid, mid, 5)) {
                            Who::Mouse(mouse) => Some(mouse),
                            _ => None,
                        }
                    }));
                }
                _ => {}
            }
        }
    }
    for (_, codes) in PULSAR {
        let [cid, mid] = codes[0].to_be_bytes();
        let Who::Mouse(mouse) = told(PULSAR_VENDOR, 0x5401, &hello(cid, mid, 3)) else {
            panic!("{cid:x} {mid:x}");
        };
        all.push(mouse);
    }
    for (cid, mid) in [(0x2a, 2), (0x27, 1), (8, 7), (0, 0)] {
        if let Who::Mouse(mouse) = told(ARESON, 0xfa7c, &hello(cid, mid, 0)) {
            all.push(mouse);
        }
    }
    // Many makers share this number.
    let areson = |cid, mid| told(ARESON, 0xfa7c, &hello(cid, mid, 0));
    assert_eq!(areson(99, 99), Who::Unknown);
    assert_eq!(areson(0x57, 3), areson(0, 0));
    // The same one behind many numbers is tried once.
    let mut once: Vec<Mouse> = Vec::new();
    for one in all {
        if !once
            .iter()
            .any(|has| has.has == one.has && has.fastest == one.fastest)
        {
            once.push(one);
        }
    }
    once
}

/// The memory of a mouse with something in every place.
fn memory(mouse: &Mouse) -> Memory {
    let mut memory = Memory::default();
    let lift = mouse.has.lifts.first().map_or(1, |(code, _)| *code);
    let values = [
        (place::RATE, 1),
        (place::COUNT, 4),
        (place::STAGE, 1),
        (place::LIFT, lift),
        (place::DEBOUNCE, 2),
        (place::MOTION, 1),
        (place::SLEEP, 6),
        (place::SNAP, 0),
        (place::RIPPLE, 0),
        (place::AWAKE, 6),
    ];
    for (at, value) in values {
        memory.0.extend([(at, value), (at + 1, rest(&[value]))]);
    }
    for (stage, dpi) in (0..).zip([400, 800, 1600, 3200]) {
        let row = mouse.has.scale.pack([dpi; 2]).unwrap();
        memory.0.extend((mouse.stage_at(stage).0..).zip(row));
    }
    memory
}

#[test]
fn every_mouse_says_back_what_it_was_told() {
    let mice = mice();
    assert!(mice.len() > 20, "{}", mice.len());
    for mouse in mice {
        let has = memory(&mouse);
        let now = mouse.state(&has, None);
        assert_eq!(now.stages, [400, 800, 1600, 3200].map(|dpi| [dpi; 2]));
        let mut wanted = vec![
            Change::Stages(now.with_dpi(2400).unwrap()),
            Change::Stages(vec![[now.dpi.1; 2]; 4]),
            Change::Stages(vec![[now.dpi.0; 2]; 4]),
        ];
        for dial in now.dials.keys() {
            let values = match now.choices(*dial) {
                _ if *dial == Dial::Stage => vec![1, 2, 3, 4],
                [] => vec![0, 1],
                all => all.to_vec(),
            };
            wanted.extend(values.into_iter().map(|value| Change::Dial(*dial, value)));
        }
        for change in wanted {
            let packets = mouse.tell(&change, &now);
            let packets = packets.unwrap_or_else(|| panic!("{mouse:?} {change:?}"));
            let mut then = has.clone();
            for packet in packets {
                assert_eq!(packet.0[1], command::WRITE);
                then.keep(&packet, &packet.0);
            }
            let then = mouse.state(&then, None);
            assert_eq!(change.before(&then), Some(change), "{mouse:?}");
            assert_eq!(then.dials.len(), now.dials.len());
        }
    }
}

#[test]
fn every_dpi_offered_can_be_said() {
    for mouse in mice() {
        let scale = mouse.has.scale;
        let (least, most, step) = scale.range();
        for dpi in (least..=most).step_by(step.into()) {
            let row = scale.pack([dpi, least]);
            let row = row.unwrap_or_else(|| panic!("{scale:?} {dpi}"));
            assert_eq!(scale.unpack(&row), Some([dpi, least]));
        }
        assert_eq!(
            scale.pack([most.saturating_add(step); 2]),
            None,
            "{scale:?}"
        );
        assert_eq!(scale.pack([0; 2]), None);
    }
}

#[test]
fn the_dpi_is_written_as_the_makers_do() {
    let tens = Scale::Tens { most: 42_000 };
    assert_eq!(tens.pack([800; 2]), Some(vec![79, 79, 0, 0xb7]));
    let doubled = Scale::Fifties {
        least: 50,
        most: 42_000,
    };
    let row = vec![0xa3, 0xa3, 0x55, 0xba];
    assert_eq!(doubled.pack([42_000; 2]), Some(row));
    let wide = vec![0x3f, 6, 0x3f, 6, 0, 0xcb];
    assert_eq!(NEWEST.pack([1600; 2]), Some(wide));
    let uneven = |row: [u8; 4]| Scale::Uneven.unpack(&row);
    assert_eq!(uneven([0xe7, 0xe7, 0xcc, 0xbb]), Some([10_000; 2]));
    assert_eq!(uneven([0x65, 0x65, 0x22, 0x69]), Some([10_100; 2]));
    // Not whole.
    assert_eq!(tens.unpack(&[79, 79, 0, 0]), None);
}

/// Clearing, pairing and updating have commands of their own, and the memory
/// holds more than settings.
#[test]
fn no_packet_can_reset_the_mouse() {
    for mouse in mice() {
        let now = mouse.state(&memory(&mouse), None);
        let values = (0..=300).chain([500, 600, 1000, 1200, 1800, 2000, 4000, 8000, u16::MAX]);
        let changes = values
            .flat_map(|value| Dial::ALL.map(|dial| Change::Dial(dial, value)))
            .chain([Change::Stages(vec![[1000; 2]; 4])]);
        let told = changes.filter_map(|change| mouse.tell(&change, &now));
        let asked = mouse.asks().into_iter().chain([mouse.ask_power()]);
        let asked = asked.chain(mouse.take(true)).chain(mouse.take(false));
        for packet in told.flatten().chain(asked) {
            let [_, what, _, high, low, len, ..] = packet.0;
            let at = u16::from_be_bytes([high, low]);
            let known = match what {
                command::TAKE | command::POWER | command::READ => true,
                command::WRITE if at >= place::WIDE_DPI => {
                    mouse.has.scale.is_wide() && len == 6 && at < place::WIDE_DPI + 48
                }
                command::WRITE => at < 44 || (169..=184).contains(&at),
                _ => false,
            };
            assert!(known, "{packet:x?}");
            assert_eq!(rest(&packet.0[..16]), packet.0[16]);
        }
    }
}

#[test]
fn a_value_the_mouse_does_not_have_makes_no_packet() {
    let Some(Known::Mouse(mouse)) = find(ENDGAME, 0x1961) else {
        panic!();
    };
    let mut has = memory(&mouse);
    let now = mouse.state(&has, None);
    for (dial, value) in [
        (Dial::Rate, 2000),
        (Dial::Stage, 5),
        (Dial::Stage, 0),
        (Dial::MotionSync, 1),
        (Dial::Sleep, 60),
        (Dial::LiftOff, 7),
    ] {
        assert_eq!(mouse.tell(&Change::Dial(dial, value), &now), None);
    }
    for stages in [vec![[800; 2]; 3], vec![[13_000; 2]; 4], vec![[825; 2]; 4]] {
        assert_eq!(mouse.tell(&Change::Stages(stages), &now), None);
    }
    // A step that isn't whole: no DPI at all, rather than a wrong one.
    has.0.insert(15, 0);
    let now = mouse.state(&has, None);
    assert!(now.stages.is_empty() && !now.dials.contains_key(&Dial::Stage));
    assert_eq!(mouse.state(&Memory::default(), None).dials.len(), 0);
}

#[test]
fn a_mouse_is_known_by_what_it_answers() {
    let who = |vendor, product, code: [u8; 2]| {
        let mut reply = [0; LONGEST];
        reply[..2].copy_from_slice(&[8, command::WHO]);
        reply[6..8].copy_from_slice(&code);
        told(vendor, product, &reply)
    };
    let name = |who| match who {
        Who::Mouse(mouse) => format!("{} {}", mouse.maker, mouse.name),
        other => format!("{other:?}"),
    };
    assert_eq!(name(who(ATK_VENDOR, 0x11d9, [1, 3])), "ATK A9 Ultimate");
    assert_eq!(name(who(COMPX, 0xf58a, [2, 8])), "VXE R1 Pro");
    // The receiver alone, a mouse nobody knows, a cut answer.
    assert_eq!(who(ATK_VENDOR, 0x11d9, [0, 0]), Who::Asleep);
    assert_eq!(who(ATK_VENDOR, 0x11d9, [99, 99]), Who::Unknown);
    assert_eq!(told(ATK_VENDOR, 0x11d9, &[8, 0x10]), Who::Unknown);
    // Numbers that many makers share.
    assert_eq!(who(COMPX, 0xf506, [99, 99]), Who::Unknown);
    // This one keeps all but the DPI and the sleep elsewhere.
    let Who::Mouse(mouse) = who(ATK_VENDOR, 0x1085, [2, 32]) else {
        panic!();
    };
    let dials = mouse.state(&memory(&mouse), None).dials;
    assert_eq!(
        dials.into_keys().collect::<Vec<_>>(),
        [Dial::Stage, Dial::Sleep]
    );
    for (vendor, product) in [(COMPX, 0x1234), (0x046d, 0xc077), (PULSAR_VENDOR, 0x5405)] {
        assert_eq!(find(vendor, product), None);
    }
}

#[test]
fn an_answer_is_of_its_own_packet() {
    let Some(Known::Mouse(mouse)) = find(COMPX, 0xfb57) else {
        panic!();
    };
    let asks = mouse.asks();
    let heard = asks[0].0;
    assert!(matches!(asks[0].answer(&heard), Some(Heard::Yes(_))));
    assert_eq!(asks[1].answer(&heard), None);
    assert_eq!(asks[0].answer(&heard[..9]), None);
    let mut no = heard;
    no[2] = 1;
    assert_eq!(asks[0].answer(&no), Some(Heard::No));
    let mut power = mouse.ask_power().0;
    power[6..8].copy_from_slice(&[80, 1]);
    let battery = Battery {
        percent: 80,
        charging: true,
    };
    assert_eq!(mouse.battery(&power), Some(battery));
    power[6] = 0;
    assert_eq!(mouse.battery(&power), None);
}
