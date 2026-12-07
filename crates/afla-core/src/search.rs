//! Text matching for the in-app search: ignores case and accents, and ranks
//! matches in the title above matches in the keywords.

/// Lowercase, without accents, with punctuation turned into spaces.
pub fn normalize(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        })
        .collect()
}

/// How well `query` matches an entry, or `None` when some word of the query
/// is missing. Every word of the query must appear in the title or keywords.
/// An empty query matches everything with score 0.
pub fn score(query: &str, title: &str, keywords: &str) -> Option<u32> {
    let query = normalize(query);
    let title = normalize(title);
    let keywords = normalize(keywords);
    let title_words: Vec<&str> = title.split_whitespace().collect();
    let keyword_words: Vec<&str> = keywords.split_whitespace().collect();

    let mut total = 0;
    for word in query.split_whitespace() {
        total += if title_words.contains(&word) {
            100
        } else if title_words.iter().any(|title| title.starts_with(word)) {
            70
        } else if title.contains(word) {
            40
        } else if keyword_words
            .iter()
            .any(|keyword| keyword.starts_with(word))
        {
            25
        } else if keywords.contains(word) {
            10
        } else {
            return None;
        };
    }
    let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
    if !query.is_empty() && title.starts_with(&query) {
        total += 50;
    }
    Some(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_case_and_accents() {
        assert!(score("velocita", "Velocità animazioni", "").is_some());
        assert!(score("MODALITÀ", "modalita", "").is_some());
    }

    #[test]
    fn every_word_must_match() {
        assert!(score("tema scuro", "Tema", "scuro chiaro oled").is_some());
        assert!(score("tema blu", "Tema", "scuro chiaro oled").is_none());
    }

    #[test]
    fn title_ranks_above_keywords() {
        let in_title = score("back", "Backup", "").unwrap();
        let in_keywords = score("back", "Preset", "backup export").unwrap();
        assert!(in_title > in_keywords);
    }

    #[test]
    fn empty_query_matches_everything() {
        assert_eq!(score("  ", "Dashboard", ""), Some(0));
    }
}
