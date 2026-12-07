//! The search engine a Firefox-family browser (Firefox, Zen, Floorp,
//! LibreWolf, Waterfox) is set to, read from its profile (the user's choice,
//! 29/11/2026): "Cerca versione" opens a tab with it, since those browsers
//! open a new window for a search given on their command line. Pure logic,
//! with tests; the files are read in `afla_system::browser`.
//!
//! The profile in use is in `profiles.ini`; its engines are in
//! `search.json.mozlz4`: "mozLz40\0", the size, then an LZ4 block of JSON.

use serde_json::Value;

/// Google: when the browser's own engine can't be told.
pub const GOOGLE: &str = "https://www.google.com/search?q={searchTerms}";

/// The profile folder in use from `profiles.ini`: the install's default,
/// else the profile marked default. With whether the path is relative to
/// the folder of `profiles.ini`.
pub fn profile_from_ini(ini: &str) -> Option<(String, bool)> {
    let mut section = String::new();
    let mut install_default: Option<String> = None;
    let mut profiles: Vec<(String, bool, bool)> = Vec::new(); // path, relative, default
    let mut current: Option<(String, bool, bool)> = None;
    for line in ini.lines().map(str::trim) {
        if let Some(name) = line
            .strip_prefix('[')
            .and_then(|line| line.strip_suffix(']'))
        {
            if let Some(profile) = current.take() {
                profiles.push(profile);
            }
            section = name.to_string();
            if section.starts_with("Profile") {
                current = Some((String::new(), true, false));
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if section.starts_with("Install") && key == "Default" && install_default.is_none() {
            install_default = Some(value.to_string());
        }
        if let Some(profile) = current.as_mut() {
            match key {
                "Path" => profile.0 = value.to_string(),
                "IsRelative" => profile.1 = value == "1",
                "Default" => profile.2 = value == "1",
                _ => {}
            }
        }
    }
    if let Some(profile) = current.take() {
        profiles.push(profile);
    }
    if let Some(path) = install_default {
        let relative = profiles
            .iter()
            .find(|profile| profile.0 == path)
            .is_none_or(|profile| profile.1);
        return Some((path, relative));
    }
    profiles
        .into_iter()
        .find(|profile| profile.2 && !profile.0.is_empty())
        .map(|profile| (profile.0, profile.1))
}

/// The JSON inside a `.mozlz4` file.
pub fn mozlz4_decode(bytes: &[u8]) -> Option<Vec<u8>> {
    let rest = bytes.strip_prefix(b"mozLz40\0")?;
    let size = u32::from_le_bytes(rest.get(..4)?.try_into().ok()?) as usize;
    lz4_block(rest.get(4..)?, size)
}

/// An LZ4 block, `size` bytes once decompressed.
pub fn lz4_block(input: &[u8], size: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let mut at = 0;
    let length = |at: &mut usize, start: usize| -> Option<usize> {
        let mut length = start;
        if start == 15 {
            loop {
                let byte = *input.get(*at)?;
                *at += 1;
                length += usize::from(byte);
                if byte != 255 {
                    break;
                }
            }
        }
        Some(length)
    };
    while at < input.len() {
        let token = input[at];
        at += 1;
        let literals = length(&mut at, usize::from(token >> 4))?;
        out.extend_from_slice(input.get(at..at + literals)?);
        at += literals;
        if at >= input.len() {
            break;
        }
        let offset = usize::from(u16::from_le_bytes([*input.get(at)?, *input.get(at + 1)?]));
        at += 2;
        if offset == 0 || offset > out.len() {
            return None;
        }
        let matched = length(&mut at, usize::from(token & 15))? + 4;
        let start = out.len() - offset;
        for index in 0..matched {
            let byte = out[start + index];
            out.push(byte);
        }
        if out.len() > size.max(1) * 2 {
            return None;
        }
    }
    (out.len() == size).then_some(out)
}

/// The address of a well-known engine by its id or name, as Firefox calls
/// it ("google", "ddg", "DuckDuckGo", "bing").
fn known_engine(name: &str) -> Option<&'static str> {
    let name = name.to_lowercase();
    let pairs: [(&str, &str); 10] = [
        ("google", GOOGLE),
        ("ddg", "https://duckduckgo.com/?q={searchTerms}"),
        ("duckduckgo", "https://duckduckgo.com/?q={searchTerms}"),
        ("bing", "https://www.bing.com/search?q={searchTerms}"),
        (
            "startpage",
            "https://www.startpage.com/sp/search?query={searchTerms}",
        ),
        ("ecosia", "https://www.ecosia.org/search?q={searchTerms}"),
        ("qwant", "https://www.qwant.com/?q={searchTerms}"),
        ("brave", "https://search.brave.com/search?q={searchTerms}"),
        ("kagi", "https://kagi.com/search?q={searchTerms}"),
        (
            "perplexity",
            "https://www.perplexity.ai/search?q={searchTerms}",
        ),
    ];
    pairs
        .iter()
        .find(|(key, _)| name.starts_with(key))
        .map(|(_, template)| *template)
}

/// The search address of the default engine in `search.json`, with
/// `{searchTerms}` where the words go: the engine's own address when the file
/// has it (engines the user added), else a well-known engine's.
pub fn default_engine_template(json: &str) -> Option<String> {
    let value: Value = serde_json::from_str(json).ok()?;
    let meta = value.get("metaData")?;
    let wanted = meta
        .get("defaultEngineId")
        .or_else(|| meta.get("current"))
        // Not changed by the user: the browser's own default.
        .or_else(|| meta.get("appDefaultEngineId"))
        .and_then(Value::as_str)?;
    let engines = value.get("engines").and_then(Value::as_array);
    let engine = engines.and_then(|engines| {
        engines.iter().find(|engine| {
            ["id", "_name"].iter().any(|key| {
                engine
                    .get(*key)
                    .and_then(Value::as_str)
                    .is_some_and(|name| name.eq_ignore_ascii_case(wanted))
            })
        })
    });
    if let Some(engine) = engine {
        let own = engine
            .get("_urls")
            .and_then(Value::as_array)
            .and_then(|urls| {
                urls.iter().find(|url| {
                    url.get("type")
                        .and_then(Value::as_str)
                        .is_none_or(|kind| kind == "text/html")
                })
            })
            .and_then(|url| url.get("template").and_then(Value::as_str));
        if let Some(template) = own.filter(|template| template.starts_with("https://")) {
            let template = if template.contains("{searchTerms}") {
                template.to_string()
            } else {
                // The words as a parameter of their own.
                let param = engine
                    .get("_urls")
                    .and_then(Value::as_array)
                    .and_then(|urls| urls.first())
                    .and_then(|url| url.get("params"))
                    .and_then(Value::as_array)
                    .and_then(|params| {
                        params.iter().find(|param| {
                            param.get("value").and_then(Value::as_str) == Some("{searchTerms}")
                        })
                    })
                    .and_then(|param| param.get("name").and_then(Value::as_str))?
                    .to_string();
                let joint = if template.contains('?') { '&' } else { '?' };
                format!("{template}{joint}{param}={{searchTerms}}")
            };
            return Some(template);
        }
        if let Some(name) = engine.get("_name").and_then(Value::as_str)
            && let Some(template) = known_engine(name)
        {
            return Some(template.to_string());
        }
    }
    known_engine(wanted).map(str::to_string)
}

/// `template` with `query` in place of `{searchTerms}`, percent-encoded.
pub fn search_url(template: &str, query: &str) -> String {
    let encoded: String = query
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (byte as char).to_string()
            }
            b' ' => "+".to_string(),
            other => format!("%{other:02X}"),
        })
        .collect();
    template.replace("{searchTerms}", &encoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_in_use_is_found() {
        let ini = "[Profile0]\nIsRelative=1\nPath=Profiles/abc.Default (release)\n\
                   [InstallF0DC]\nDefault=Profiles/abc.Default (release)\n\
                   [Profile1]\nIsRelative=1\nPath=Profiles/xyz.Default Profile\nDefault=1\n";
        assert_eq!(
            profile_from_ini(ini),
            Some(("Profiles/abc.Default (release)".to_string(), true))
        );
        let ini = "[Profile0]\nIsRelative=0\nPath=D:\\FF\nDefault=1\n";
        assert_eq!(profile_from_ini(ini), Some((r"D:\FF".to_string(), false)));
        assert_eq!(profile_from_ini("[General]\n"), None);
    }

    #[test]
    fn lz4_blocks_are_decompressed() {
        // "abcabcabcabc": 3 literals, then a match of 9 at offset 3.
        let block = [0x35, b'a', b'b', b'c', 3, 0];
        assert_eq!(lz4_block(&block, 12).as_deref(), Some(&b"abcabcabcabc"[..]));
        // Literals only.
        let block = [0x40, b't', b'e', b's', b't'];
        assert_eq!(lz4_block(&block, 4).as_deref(), Some(&b"test"[..]));
        let mut file = b"mozLz40\0".to_vec();
        file.extend_from_slice(&4u32.to_le_bytes());
        file.extend_from_slice(&block);
        assert_eq!(mozlz4_decode(&file).as_deref(), Some(&b"test"[..]));
        assert_eq!(mozlz4_decode(b"not lz4"), None);
        // A broken block is refused, not read past its end.
        assert_eq!(lz4_block(&[0xF0], 100), None);
    }

    #[test]
    fn the_default_engine_gives_its_address() {
        let builtin = r#"{"engines":[{"id":"ddg","_name":"DuckDuckGo","_isAppProvided":true}],
                          "metaData":{"defaultEngineId":"ddg"}}"#;
        assert_eq!(
            default_engine_template(builtin).as_deref(),
            Some("https://duckduckgo.com/?q={searchTerms}")
        );
        let added = r#"{"engines":[{"id":"x1","_name":"Mio","_urls":[{"template":"https://cerca.example/s","params":[{"name":"q","value":"{searchTerms}"}]}]}],
                        "metaData":{"defaultEngineId":"x1"}}"#;
        assert_eq!(
            default_engine_template(added).as_deref(),
            Some("https://cerca.example/s?q={searchTerms}")
        );
        let untouched = r#"{"engines":[{"id":"google","_name":"Google"},{"id":"ddg","_name":"DuckDuckGo"}],
                            "metaData":{"appDefaultEngineId":"ddg"}}"#;
        assert_eq!(
            default_engine_template(untouched).as_deref(),
            Some("https://duckduckgo.com/?q={searchTerms}")
        );
        let old = r#"{"engines":[],"metaData":{"current":"Bing"}}"#;
        assert_eq!(
            default_engine_template(old).as_deref(),
            Some("https://www.bing.com/search?q={searchTerms}")
        );
        assert_eq!(default_engine_template(r#"{"metaData":{}}"#), None);
        assert_eq!(
            search_url(GOOGLE, "7-Zip latest version"),
            "https://www.google.com/search?q=7-Zip+latest+version"
        );
        assert_eq!(
            search_url(GOOGLE, "C++ & co"),
            "https://www.google.com/search?q=C%2B%2B+%26+co"
        );
    }
}
