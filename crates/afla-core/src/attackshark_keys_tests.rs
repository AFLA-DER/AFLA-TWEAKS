use super::*;

fn answer(data: &[u8]) -> Vec<u8> {
    let mut answer = vec![0; LENGTH];
    answer[1..=data.len()].copy_from_slice(data);
    answer
}

fn memory(model: &Model) -> Memory {
    let mut depths = vec![0; SLOTS];
    depths[..82].fill(300);
    Memory {
        rate: match model.kind {
            Kind::Mg68 => answer(&[RATE, 0, 3]),
            _ => Vec::new(),
        },
        light: match model.kind {
            Kind::Hall => Vec::new(),
            _ => answer(&[LIGHT, 1, 2, 3, 0x17, 9, 8, 7]),
        },
        depths: match model.kind {
            Kind::Hall => depths,
            _ => Vec::new(),
        },
        counts: 200,
    }
}

#[test]
fn every_model_says_back_what_it_was_told() {
    for model in &MODELS {
        let memory = memory(model);
        let now = knobs(model, &memory);
        assert!(!now.is_empty());
        for (knob, setting) in &now {
            let values = match setting.choices.is_empty() {
                true => vec![0, 0xff_ffff],
                false => setting.choices.clone(),
            };
            for value in values {
                let sent = tell(model, &memory, *knob, value).unwrap();
                let mut after = memory.clone();
                match sent[0][1] {
                    SET_RATE => after.rate = answer(&[RATE, 0, sent[0][3]]),
                    SET_LIGHT => {
                        let mut data = sent[0][1..9].to_vec();
                        data[0] = LIGHT;
                        after.light = answer(&data);
                    }
                    SET_DEPTHS => {
                        assert_eq!(sent.len(), 5);
                        assert_eq!(sent[4][5], 1, "kept with the last page");
                        after.depths = sent
                            .iter()
                            .flat_map(|page| page[9..].as_chunks::<2>().0.to_vec())
                            .map(u16::from_le_bytes)
                            .take(SLOTS)
                            .collect();
                        assert_eq!(after.depths[82..], memory.depths[82..]);
                    }
                    other => panic!("command {other:#x} is not a setting"),
                }
                assert_eq!(knobs(model, &after)[knob].now, value, "{knob:?}");
            }
        }
        assert_eq!(tell(model, &memory, Knob::Sleep, 60), None);
    }
}

#[test]
fn only_known_numbers_are_known() {
    let mut heard = [0; LENGTH];
    heard[1..4].copy_from_slice(&[INFO, 0x1c, 0x0b]);
    heard[9] = 5;
    let (model, version) = told_info(0x502d, &heard).unwrap();
    assert_eq!((model.name, version), ("R82 HE", 0x0500));
    assert!(told_info(0x4015, &heard).is_none());
    assert_eq!(counts(model, version), Some(200));
    assert_eq!(counts(model, 0x0201), None);
    assert_eq!(counts(&MODELS[2], 0), None);
}

#[test]
fn answers_belong_to_their_question() {
    let info = ask_info();
    assert_eq!(info[1..9], [INFO, 0, 0, 0, 0, 0, 0, !INFO]);
    assert!(answers(&info, &info));
    assert!(!answers(&ask_light(), &info));
    let depths = ask_depths(1);
    assert!(!answers(&depths, &depths), "the question given back");
    assert!(answers(&depths, &[0; LENGTH]));
}

#[test]
fn keys_with_different_depths_show_none() {
    let model = &MODELS[1];
    let mut memory = memory(model);
    memory.depths[3] = 200;
    assert!(knobs(model, &memory).is_empty());
    memory.depths[3] = 300;
    memory.depths.truncate(96);
    assert!(knobs(model, &memory).is_empty());
}
