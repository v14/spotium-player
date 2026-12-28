//! A song's words in other languages, which Spotify sends beside its own
//! transcription.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::lyrics::Lyrics;

/// The words in one language, a line for each line of the lyrics.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Translation {
    pub language: String,
    pub lines: Vec<String>,
}

/// The translations in Spotify's answer that fit `lyrics` line by line.
pub fn from_spotify(json: &serde_json::Value, lyrics: &Lyrics) -> Vec<Translation> {
    let Some(json) = json.get("lyrics") else {
        return Vec::new();
    };
    let words = |line: &serde_json::Value| {
        let text = line.as_str().or_else(|| line.get("words")?.as_str());
        text.unwrap_or_default().trim().to_string()
    };
    let list = |json: &serde_json::Value| -> Vec<String> {
        let lines = json.get("lines").and_then(|lines| lines.as_array());
        lines.into_iter().flatten().map(words).collect()
    };
    let said = list(json);
    // The lyrics leave out the lines without words.
    let kept: Vec<usize> = (0..said.len())
        .filter(|&at| !said[at].is_empty() && said[at] != "\u{266a}")
        .collect();
    let same = kept.len() == lyrics.lines.len()
        && kept
            .iter()
            .zip(&lyrics.lines)
            .all(|(&at, line)| said[at] == line.text);
    if !same {
        return Vec::new();
    }
    let others = json.get("alternatives").and_then(|list| list.as_array());
    others
        .into_iter()
        .flatten()
        .filter_map(|other| {
            let language = other.get("language")?.as_str()?;
            let theirs = list(other);
            if language.is_empty() || theirs.iter().all(String::is_empty) {
                return None;
            }
            let line = |&at: &usize| theirs.get(at).cloned().unwrap_or_default();
            Some(Translation {
                language: language.to_string(),
                lines: kept.iter().map(line).collect(),
            })
        })
        .collect()
}

pub fn cached(path: &Path) -> Option<Vec<Translation>> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

pub fn store(path: &Path, found: &[Translation]) {
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Ok(text) = serde_json::to_string(found) {
        let _ = std::fs::write(path, text);
    }
}

/// Whether two codes are one language: "pt" and "pt-BR" are.
pub fn same_language(one: &str, other: &str) -> bool {
    let short = |code: &str| {
        let code = code.split(['-', '_']).next().unwrap_or_default();
        code.to_ascii_lowercase()
    };
    short(one) == short(other)
}

/// The language's English name, or its code when it is not a known one.
pub fn language_name(code: &str) -> String {
    let short = code.split(['-', '_']).next().unwrap_or_default();
    let name = NAMES
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(short));
    name.map_or_else(|| code.to_string(), |(_, name)| (*name).to_string())
}

const NAMES: &[(&str, &str)] = &[
    ("af", "Afrikaans"),
    ("ar", "Arabic"),
    ("bg", "Bulgarian"),
    ("bn", "Bengali"),
    ("ca", "Catalan"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("de", "German"),
    ("el", "Greek"),
    ("en", "English"),
    ("es", "Spanish"),
    ("et", "Estonian"),
    ("fa", "Persian"),
    ("fi", "Finnish"),
    ("fil", "Filipino"),
    ("fr", "French"),
    ("he", "Hebrew"),
    ("hi", "Hindi"),
    ("hr", "Croatian"),
    ("hu", "Hungarian"),
    ("id", "Indonesian"),
    ("is", "Icelandic"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("ko", "Korean"),
    ("lt", "Lithuanian"),
    ("lv", "Latvian"),
    ("ms", "Malay"),
    ("nb", "Norwegian"),
    ("nl", "Dutch"),
    ("no", "Norwegian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("sr", "Serbian"),
    ("sv", "Swedish"),
    ("sw", "Swahili"),
    ("ta", "Tamil"),
    ("te", "Telugu"),
    ("th", "Thai"),
    ("tr", "Turkish"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("vi", "Vietnamese"),
    ("zh", "Chinese"),
    ("zu", "Zulu"),
];

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn translations_follow_the_lines_that_have_words() {
        let answer = json!({ "lyrics": {
            "syncType": "LINE_SYNCED",
            "lines": [
                { "startTimeMs": "0", "words": "\u{266a}" },
                { "startTimeMs": "10", "words": "uno" },
                { "startTimeMs": "20", "words": "" },
                { "startTimeMs": "30", "words": "dos" },
            ],
            "alternatives": [
                { "language": "en", "lines": ["", "one", "", "two"] },
                { "language": "de", "lines": ["", "eins"] },
                { "language": "fr", "lines": [] },
            ],
        }});
        let lyrics = crate::lyrics::from_spotify(&answer).unwrap();
        let found = from_spotify(&answer, &lyrics);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].lines, ["one", "two"]);
        assert_eq!(found[1].lines, ["eins", ""]);
        let other = Lyrics::default();
        assert!(from_spotify(&answer, &other).is_empty(), "other words");
        assert!(from_spotify(&json!({}), &lyrics).is_empty());
    }

    #[test]
    fn languages_have_names() {
        assert!(same_language("pt", "pt-BR"));
        assert!(!same_language("pt", "pl"));
        assert_eq!(language_name("es-419"), "Spanish");
        assert_eq!(language_name("xx"), "xx");
    }
}
