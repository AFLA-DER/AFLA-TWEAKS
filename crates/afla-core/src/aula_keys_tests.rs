use super::*;

fn hex(text: &str) -> Vec<u8> {
    text.split_whitespace()
        .map(|byte| u8::from_str_radix(byte, 16).unwrap())
        .collect()
}

/// Some values of a setting: the ends and the middle of a long list.
fn some(setting: &Setting) -> Vec<u32> {
    let list = &setting.choices;
    if list.is_empty() {
        return vec![0, 0x12_34_56, 0xff_ffff];
    }
    let at = [0, 1, list.len() / 2, list.len() - 1];
    at.iter().filter_map(|at| list.get(*at).copied()).collect()
}

#[test]
fn hero_packets_are_the_known_ones() {
    let sent = hero::ask_model();
    assert_eq!(sent[..8], hex("09 82 01 00 01 00 06 00"));
    assert_eq!(sent[63], 0x6c);
    let mut heard = hex("09 82 01 00 01 00 06 12 00 00 00 00 10");
    heard.resize(64, 0);
    heard[63] = 0x4a;
    assert_eq!(hero::answer(&sent, &heard), Some(&hero::MODEL[..]));
    heard[63] = 0x4b;
    assert_eq!(hero::answer(&sent, &heard), None);
    assert_eq!(hero::answer(&sent, &heard[..20]), None);
    assert_eq!(hero::answer(&hero::asks()[0], &sent), None);
}

fn hero_memory() -> hero::Memory {
    hero::Memory {
        light: vec![1, 0, 1, 2, 3, 10, 2],
        rate: vec![0],
        win_lock: vec![0],
    }
}

#[test]
fn hero_says_back_what_it_was_told() {
    let memory = hero_memory();
    for (knob, setting) in hero::knobs(&memory) {
        for value in some(&setting) {
            let packet = hero::tell(&memory, knob, value).unwrap();
            assert_eq!(packet[1], 0x04, "only writes of settings");
            assert!([0x01, 0x15, 0x17].contains(&packet[2]));
            let data = packet[7..7 + usize::from(packet[6])].to_vec();
            let mut after = memory.clone();
            match packet[2] {
                0x01 => after.light = data,
                0x17 => after.rate = data,
                _ => after.win_lock = data,
            }
            assert_eq!(hero::knobs(&after)[&knob].now, value, "{knob:?}");
        }
    }
    assert_eq!(hero::knobs(&memory).len(), 5);
    assert_eq!(hero::tell(&memory, Knob::Effect, 19), None);
    assert_eq!(hero::tell(&memory, Knob::Rate, 3000), None);
    assert_eq!(hero::tell(&memory, Knob::Sleep, 60), None);
}

fn f75_page() -> Vec<u8> {
    let mut page = vec![0; 128];
    page[10] = 1;
    page[0x3a] = 4;
    page[0x3b] = 0x23;
    page[24] = 4;
    page[126..].copy_from_slice(&[0x5a, 0xa5]);
    page
}

#[test]
fn f75_answers_are_the_known_ones() {
    let heard = hex("06 82 01 00 01 00 06 00 03 00 00 00 00 cd");
    let sent = f75::ask_identity();
    assert_eq!(f75::answer(&sent, &heard), Some(&f75::IDENTITY[..]));
    assert_eq!(f75::answer(&sent, &heard[..13]), None);
    assert_eq!(f75::answer(&f75::ask_light(), &heard), None);
}

#[test]
fn f75_says_back_what_it_was_told() {
    let page = f75_page();
    for (knob, setting) in f75::knobs(&page) {
        for value in some(&setting) {
            let packet = f75::tell(&page, knob, value).unwrap();
            assert_eq!(packet[..3], [6, 0x04, 0], "only the light page");
            let after = &packet[8..136];
            assert_eq!(f75::knobs(after)[&knob].now, value, "{knob:?}");
            assert_eq!(after[0x3b], 0x23, "speed and color stay");
        }
    }
    assert_eq!(f75::knobs(&page).len(), 4);
    assert_eq!(f75::tell(&page, Knob::Effect, 16), None);
    assert_eq!(f75::tell(&page, Knob::Color, 0), None);
    assert!(f75::knobs(&page[..100]).is_empty());
}

#[test]
fn f99_says_back_what_it_was_told() {
    let mut page = f75_page();
    page[0x0a] = 2;
    page[0x3c] = 5;
    for (knob, setting) in f99::knobs(&page) {
        for value in some(&setting) {
            let frames = f99::tell(&page, knob, value).unwrap();
            assert!(frames.iter().all(|frame| frame[..2] == [0x13, 0x04]));
            let after: Vec<u8> = frames
                .iter()
                .flat_map(|frame| frame[5..5 + usize::from(frame[4] & 0x0f)].to_vec())
                .collect();
            assert_eq!(f99::knobs(&after)[&knob].now, value, "{knob:?}");
        }
    }
    assert_eq!(f99::tell(&page, Knob::Effect, 19), None);
    let asked = f99::ask_light();
    let mut heard = asked;
    assert_eq!(f99::piece(&asked, &heard).unwrap().total, 1);
    heard[19] ^= 1;
    assert_eq!(f99::piece(&asked, &heard), None);
    assert_eq!(f99::piece(&asked, &heard[..19]), None);
    assert_eq!(f99::piece(&f99::ask_identity(), &asked), None);
}

fn hfd_memory() -> hfd::Memory {
    let mut mode = vec![0; 56];
    mode[1] = 0x80;
    mode[3] = 10;
    mode[5] = 3;
    let mut light = vec![0; 16];
    light[0] = 1;
    light[9] = 3;
    light[14..].copy_from_slice(&[0xaa, 0x55]);
    let mut keys = vec![0; 1024];
    for key in keys.as_chunks_mut::<8>().0.iter_mut().take(61) {
        *key = [1, 0, 150, 0, 20, 0, 30, 0];
    }
    hfd::Memory { mode, light, keys }
}

#[test]
fn hfd_says_back_what_it_was_told() {
    let memory = hfd_memory();
    let knobs = hfd::knobs(&memory);
    assert_eq!(knobs.len(), 10);
    for size in [65, 33] {
        for (knob, setting) in &knobs {
            for value in some(setting) {
                let chunks = hfd::tell(&memory, *knob, value, size).unwrap();
                let command = chunks[0].packet[2];
                assert!([0x21, 0x23, 0x27].contains(&command));
                let data: Vec<u8> = chunks
                    .iter()
                    .flat_map(|chunk| chunk.packet[9..9 + chunk.length].to_vec())
                    .collect();
                let mut after = memory.clone();
                match command {
                    0x21 => after.mode = data,
                    0x23 => after.light = data,
                    _ => after.keys = data,
                }
                assert_eq!(hfd::knobs(&after)[knob].now, value, "{knob:?}");
                assert_eq!(after.keys[61 * 8..], memory.keys[61 * 8..]);
            }
        }
    }
    assert_eq!(hfd::tell(&memory, Knob::Depth, 400, 65), None);
}

#[test]
fn hfd_shows_a_depth_only_when_all_keys_share_it() {
    let mut memory = hfd_memory();
    memory.keys[2] = 100;
    assert!(!hfd::knobs(&memory).contains_key(&Knob::Depth));
    assert_eq!(hfd::tell(&memory, Knob::Depth, 100, 65), None);
}

#[test]
fn hfd_knows_its_answers() {
    let asked = &hfd::ask(hfd::LIGHT, 65)[0];
    let mut heard = asked.packet.clone();
    heard[1] = 0x55;
    assert_eq!(hfd::answer(asked, &heard).map(<[u8]>::len), Some(16));
    assert_eq!(hfd::answer(asked, &heard[..12]), None);
    heard[2] = 0x11;
    assert_eq!(hfd::answer(asked, &heard), None);
}
