//! Windows' night light. Windows gives no function for it: its settings are two
//! binary values of the user's registry, written in Microsoft's Bond format
//! (compact binary). Read strictly: a layout not known here is never written.

/// When it turns on by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Schedule {
    Off,
    /// From sunset to sunrise: needs the location.
    Sunset,
    Hours,
}

/// The coldest and the warmest color, in kelvin, for 0 and 100%.
const COLD: u32 = 6500;
const WARM: u32 = 1200;
/// Windows' own strength when nobody chose one.
const STRENGTH: u32 = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NightLight {
    pub on: bool,
    pub schedule: Schedule,
    /// Minutes from midnight.
    pub from: u16,
    pub to: u16,
    /// From 0 to 100.
    pub strength: u32,
}

impl NightLight {
    /// For the originals.
    pub fn to_text(&self) -> String {
        let schedule = match self.schedule {
            Schedule::Off => 0,
            Schedule::Sunset => 1,
            Schedule::Hours => 2,
        };
        format!(
            "{},{schedule},{},{},{}",
            u8::from(self.on),
            self.from,
            self.to,
            self.strength
        )
    }

    pub fn from_text(text: &str) -> Option<Self> {
        let numbers: Option<Vec<u16>> = text.split(',').map(|one| one.parse().ok()).collect();
        let [on, schedule, from, to, strength] = numbers?.try_into().ok()?;
        let day = 24 * 60;
        (on < 2 && from < day && to < day && strength <= 100).then_some(())?;
        Some(Self {
            on: on == 1,
            schedule: match schedule {
                0 => Schedule::Off,
                1 => Schedule::Sunset,
                2 => Schedule::Hours,
                _ => return None,
            },
            from,
            to,
            strength: strength.into(),
        })
    }
}

const MAGIC: [u8; 4] = [0x43, 0x42, 1, 0];
/// Before the time of the last change, and between it and the list's length.
const BEFORE_TIME: [u8; 6] = [0x0A, 2, 1, 0, 0x2A, 6];
const BEFORE_LENGTH: [u8; 3] = [0x2A, 0x2B, 0x0E];
const END: [u8; 3] = [0, 0, 0];

// Bond's types.
const BOOL: u8 = 2;
const STRUCT: u8 = 10;
const INT8: u8 = 14;
const INT16: u8 = 15;
const INT32: u8 = 16;

// The fields of the settings, by number.
const SCHEDULED: u16 = 0;
const SUNSET: u16 = 10;
const FROM: u16 = 20;
const TO: u16 = 30;
const KELVIN: u16 = 40;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Field {
    id: u16,
    kind: u8,
    /// As written; a struct ends with its stop.
    value: Vec<u8>,
}

fn varint(bytes: &mut &[u8]) -> Option<u64> {
    let mut found = 0u64;
    for at in 0..10 {
        let (first, rest) = bytes.split_first()?;
        *bytes = rest;
        found |= u64::from(first & 0x7F) << (at * 7);
        if first & 0x80 == 0 {
            return Some(found);
        }
    }
    None
}

fn to_varint(mut number: u64) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let low = (number & 0x7F) as u8;
        number >>= 7;
        if number == 0 {
            bytes.push(low);
            return bytes;
        }
        bytes.push(low | 0x80);
    }
}

/// The fields up to the stop.
fn fields(bytes: &mut &[u8]) -> Option<Vec<Field>> {
    let mut found = Vec::new();
    loop {
        let (first, rest) = bytes.split_first()?;
        *bytes = rest;
        if *first == 0 {
            return Some(found);
        }
        let id = match first >> 5 {
            6 => {
                let (id, rest) = bytes.split_first()?;
                *bytes = rest;
                u16::from(*id)
            }
            7 => return None,
            id => u16::from(id),
        };
        let kind = first & 0x1F;
        let all = *bytes;
        match kind {
            BOOL | 3 | INT8 => *bytes = bytes.get(1..)?,
            4..=6 | INT16..=17 => {
                varint(bytes)?;
            }
            STRUCT => {
                fields(bytes)?;
            }
            _ => return None,
        }
        let value = all[..all.len() - bytes.len()].to_vec();
        found.push(Field { id, kind, value });
    }
}

fn written(fields: &[Field]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for field in fields {
        if field.id < 6 {
            bytes.push((field.id as u8) << 5 | field.kind);
        } else {
            bytes.extend([6 << 5 | field.kind, field.id as u8]);
        }
        bytes.extend(&field.value);
    }
    bytes.push(0);
    bytes
}

fn opened(value: &[u8]) -> Option<Vec<Field>> {
    let mut rest = value
        .strip_prefix(&MAGIC)?
        .strip_prefix(BEFORE_TIME.as_slice())?;
    varint(&mut rest)?;
    rest = rest.strip_prefix(BEFORE_LENGTH.as_slice())?;
    let length = varint(&mut rest)? as usize;
    let (mut inside, end) = rest.split_at_checked(length)?;
    if end != END {
        return None;
    }
    inside = inside.strip_prefix(&MAGIC)?;
    let found = fields(&mut inside)?;
    inside.is_empty().then_some(found)
}

fn closed(fields: &[Field], now_unix: u64) -> Vec<u8> {
    let inside = [MAGIC.to_vec(), written(fields)].concat();
    [
        MAGIC.to_vec(),
        BEFORE_TIME.to_vec(),
        to_varint(now_unix),
        BEFORE_LENGTH.to_vec(),
        to_varint(inside.len() as u64),
        inside,
        END.to_vec(),
    ]
    .concat()
}

fn put(fields: &mut Vec<Field>, id: u16, kind: u8, value: Option<Vec<u8>>) {
    fields.retain(|field| field.id != id);
    if let Some(value) = value {
        let at = fields.partition_point(|field| field.id < id);
        fields.insert(at, Field { id, kind, value });
    }
}

fn find(fields: &[Field], id: u16) -> Option<&Field> {
    fields.iter().find(|field| field.id == id)
}

/// Hours and minutes; a zero is not written.
fn time(fields: &[Field], id: u16, other: u16) -> Option<u16> {
    let Some(field) = find(fields, id) else {
        return Some(other);
    };
    let inside = self::fields(&mut field.value.as_slice())?;
    let part = |id| find(&inside, id).map_or(0, |part| u16::from(part.value[0]));
    let (hours, minutes) = (part(0), part(1));
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

fn to_time(minutes: u16) -> Vec<u8> {
    let parts = [minutes / 60, minutes % 60];
    let parts: Vec<Field> = (parts.into_iter().zip(0u16..))
        .filter(|(part, _)| *part > 0)
        .map(|(part, id)| Field {
            id,
            kind: INT8,
            value: vec![part as u8],
        })
        .collect();
    written(&parts)
}

/// `None`: a layout of a later Windows.
pub fn read(state: &[u8], settings: &[u8]) -> Option<NightLight> {
    let state = opened(state)?;
    let settings = opened(settings)?;
    let flag = |id| find(&settings, id).map(|field| field.value == [1]);
    let schedule = match (flag(SCHEDULED), flag(SUNSET)) {
        (Some(true), Some(false)) => Schedule::Hours,
        (Some(true), _) => Schedule::Sunset,
        _ => Schedule::Off,
    };
    let strength = match find(&settings, KELVIN) {
        None => STRENGTH,
        Some(field) => {
            // Written doubled, as Bond does with numbers that have a sign.
            let kelvin = varint(&mut field.value.as_slice())? as u32 / 2;
            let kelvin = kelvin.clamp(WARM, COLD);
            ((COLD - kelvin) * 100 + (COLD - WARM) / 2) / (COLD - WARM)
        }
    };
    Some(NightLight {
        on: find(&state, 0).is_some(),
        schedule,
        from: time(&settings, FROM, 21 * 60)?,
        to: time(&settings, TO, 7 * 60)?,
        strength,
    })
}

/// The state with the light on or off.
pub fn with_state(state: &[u8], on: bool, now_unix: u64) -> Option<Vec<u8>> {
    let mut fields = opened(state)?;
    put(&mut fields, 0, INT32, on.then(|| vec![0]));
    Some(closed(&fields, now_unix))
}

/// The settings with these ones; what is not known here stays as it is.
pub fn with_settings(settings: &[u8], to: &NightLight, now_unix: u64) -> Option<Vec<u8>> {
    let before = read(&closed(&[], 0), settings)?;
    let mut fields = opened(settings)?;
    let scheduled = to.schedule != Schedule::Off;
    put(&mut fields, SCHEDULED, BOOL, scheduled.then(|| vec![1]));
    if scheduled {
        let hours = to.schedule == Schedule::Hours;
        put(&mut fields, SUNSET, BOOL, hours.then(|| vec![0]));
    }
    put(&mut fields, FROM, STRUCT, Some(to_time(to.from)));
    put(&mut fields, TO, STRUCT, Some(to_time(to.to)));
    // One nobody chose stays absent.
    if to.strength != before.strength {
        let kelvin = COLD - to.strength.min(100) * (COLD - WARM) / 100;
        put(
            &mut fields,
            KELVIN,
            INT16,
            Some(to_varint(u64::from(kelvin) * 2)),
        );
    }
    Some(closed(&fields, now_unix))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As a PC had them on 28/12/2026: off, no schedule, 21:00 and 7:00.
    const STATE: [u8; 41] = [
        0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6, 0xBC, 0xC5, 0xC9, 0xD9, 6, 0x2A, 0x2B, 0x0E,
        0x13, 0x43, 0x42, 1, 0, 0xD0, 0x0A, 2, 0xC6, 0x14, 0xD6, 0xEF, 0xD6, 0xA1, 0xE9, 0xD9,
        0xE5, 0xEE, 1, 0, 0, 0, 0,
    ];
    const SETTINGS: [u8; 43] = [
        0x43, 0x42, 1, 0, 0x0A, 2, 1, 0, 0x2A, 6, 0xB4, 0x93, 0xE8, 0xCF, 6, 0x2A, 0x2B, 0x0E,
        0x15, 0x43, 0x42, 1, 0, 0xCA, 0x14, 0x0E, 0x15, 0, 0xCA, 0x1E, 0x0E, 7, 0, 0xCA, 0x32, 0,
        0xCA, 0x3C, 0, 0, 0, 0, 0,
    ];
    /// The time in `STATE`.
    const AT: u64 = 1_798_464_188;

    #[test]
    fn a_real_pc_is_read() {
        let found = read(&STATE, &SETTINGS).unwrap();
        assert_eq!(
            found,
            NightLight {
                on: false,
                schedule: Schedule::Off,
                from: 21 * 60,
                to: 7 * 60,
                strength: 48,
            }
        );
    }

    #[test]
    fn on_adds_what_windows_adds_and_off_takes_it_away() {
        let on = with_state(&STATE, true, AT).unwrap();
        assert_eq!((on[18], &on[23..25]), (0x15, [0x10, 0].as_slice()));
        assert!(read(&on, &SETTINGS).unwrap().on);
        assert_eq!(with_state(&on, false, AT).unwrap(), STATE);
    }

    #[test]
    fn every_setting_comes_back_as_written() {
        for schedule in [Schedule::Off, Schedule::Sunset, Schedule::Hours] {
            for strength in [0, 1, 48, 50, 99, 100] {
                let to = NightLight {
                    on: false,
                    schedule,
                    from: 0,
                    to: 23 * 60 + 45,
                    strength,
                };
                let bytes = with_settings(&SETTINGS, &to, AT).unwrap();
                assert_eq!(read(&STATE, &bytes), Some(to));
                assert_eq!(NightLight::from_text(&to.to_text()), Some(to));
                // The sunset and the sunrise Windows found stay.
                assert!(bytes.windows(2).any(|pair| pair == [0xCA, 0x3C]));
            }
        }
    }

    #[test]
    fn an_unknown_layout_is_never_written() {
        let mut other = SETTINGS.to_vec();
        other[23] = 0xCB;
        assert_eq!(read(&STATE, &other), None);
        assert_eq!(with_state(&STATE[..30], true, AT), None);
        assert_eq!(with_state(&[], true, AT), None);
        for text in ["", "1,0,0,0", "1,3,0,0,0", "1,0,1440,0,0", "2,0,0,0,0"] {
            assert_eq!(NightLight::from_text(text), None, "{text}");
        }
    }
}
