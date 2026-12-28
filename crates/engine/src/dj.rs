//! What Spotify's DJ says. Its lines come as scripts in the metadata of the
//! songs they belong to; the player speaks them and says when. The scripts
//! are read here from this device's own playback state, for the interface to
//! show as words. They are what the DJ tells the listener: never logged.

use std::collections::HashMap;

use librespot_protocol::player::{PlayerState, ProvidedTrack};

/// The kinds of line: before a song, after "Let DJ pick", and after a song.
const KINDS: [&str; 3] = ["intro", "jump", "outro"];

/// The words of the lines around the song that plays.
#[derive(Default)]
pub(crate) struct Lines {
    /// By song and kind.
    words: HashMap<(String, String), String>,
    /// The line being spoken.
    spoken: Option<(String, String)>,
}

impl Lines {
    /// The DJ starts or stops speaking. Returns the words, empty while they
    /// are not known.
    pub fn speak(&mut self, line: Option<(&str, &str)>) -> Option<String> {
        self.spoken = line.map(|(uri, kind)| (uri.to_owned(), kind.to_owned()));
        let spoken = self.spoken.as_ref()?;
        Some(self.words.get(spoken).cloned().unwrap_or_default())
    }

    /// Reads the scripts of the song that plays and those after it. Returns
    /// the words of the line being spoken when they were not known before.
    pub fn adopt(&mut self, state: &PlayerState) -> Option<String> {
        let kept = self
            .spoken
            .clone()
            .and_then(|spoken| Some((spoken.clone(), self.words.get(&spoken)?.clone())));
        let known = kept.is_some();
        self.words = kept.into_iter().collect();
        let track: Option<&ProvidedTrack> = state.track.as_ref();
        for track in track.into_iter().chain(&state.next_tracks) {
            for kind in KINDS {
                let Some(script) = track.metadata.get(&format!("narration.{kind}.ssml")) else {
                    continue;
                };
                let words = words(script);
                if !words.is_empty() {
                    self.words
                        .entry((track.uri.clone(), kind.to_owned()))
                        .or_insert(words);
                }
            }
        }
        if known {
            return None;
        }
        self.words.get(self.spoken.as_ref()?).cloned()
    }
}

/// The words of a speech script (SSML), without its marks for the voice.
fn words(script: &str) -> String {
    let mut text = String::with_capacity(script.len());
    let mut rest = script;
    while let Some(at) = rest.find(['<', '&']) {
        text.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with('<') {
            // A mark such as a pause also parts two words.
            text.push(' ');
            rest = rest.find('>').map_or("", |end| &rest[end + 1..]);
            continue;
        }
        let entity = rest
            .find(';')
            .filter(|&end| end <= 8)
            .and_then(|end| Some((decoded(&rest[1..end])?, end)));
        match entity {
            Some((letter, end)) => {
                text.push(letter);
                rest = &rest[end + 1..];
            }
            None => {
                text.push('&');
                rest = &rest[1..];
            }
        }
    }
    text.push_str(rest);
    let mut line = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        // A mark around a word leaves the full stop after it on its own.
        let closes = word.chars().all(|letter| ",.!?;:".contains(letter));
        if !line.is_empty() && !closes {
            line.push(' ');
        }
        line.push_str(word);
    }
    line
}

fn decoded(entity: &str) -> Option<char> {
    Some(match entity {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let number = entity.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                None => number.parse().ok()?,
            };
            char::from_u32(code)?
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(uri: &str, scripts: &[(&str, &str)]) -> ProvidedTrack {
        ProvidedTrack {
            uri: uri.to_owned(),
            metadata: scripts
                .iter()
                .map(|(kind, script)| (format!("narration.{kind}.ssml"), (*script).to_owned()))
                .collect(),
            ..ProvidedTrack::default()
        }
    }

    fn playing(track: ProvidedTrack, next: Vec<ProvidedTrack>) -> PlayerState {
        PlayerState {
            track: Some(track).into(),
            next_tracks: next,
            ..PlayerState::default()
        }
    }

    #[test]
    fn a_script_is_shown_as_its_words() {
        assert_eq!(
            words(
                "<speak>Hey,<break time=\"200ms\"/>it&apos;s  <emphasis>DJ X</emphasis>. \
                 Rock &amp; roll &#8211; now</speak>"
            ),
            "Hey, it's DJ X. Rock & roll \u{2013} now"
        );
        assert_eq!(words("Q&A at 5 & later"), "Q&A at 5 & later");
        assert_eq!(words("<speak></speak>"), "");
        assert_eq!(words("cut <off"), "cut");
    }

    #[test]
    fn the_line_being_spoken_has_the_words_of_its_kind() {
        let mut lines = Lines::default();
        let song = track("spotify:track:a", &[("intro", "Hello"), ("jump", "Fresh")]);
        let next = track("spotify:track:b", &[("outro", "Bye")]);
        assert_eq!(lines.adopt(&playing(song, vec![next])), None);

        let speak = |lines: &mut Lines, uri, kind| lines.speak(Some((uri, kind)));
        assert_eq!(
            speak(&mut lines, "spotify:track:a", "intro").as_deref(),
            Some("Hello")
        );
        assert_eq!(
            speak(&mut lines, "spotify:track:a", "jump").as_deref(),
            Some("Fresh")
        );
        assert_eq!(
            speak(&mut lines, "spotify:track:b", "outro").as_deref(),
            Some("Bye")
        );
        assert_eq!(lines.speak(None), None);
    }

    #[test]
    fn words_that_come_while_it_talks_are_told_once() {
        let mut lines = Lines::default();
        assert_eq!(
            lines.speak(Some(("spotify:track:a", "intro"))).as_deref(),
            Some("")
        );
        let state = playing(track("spotify:track:a", &[("intro", "Hello")]), Vec::new());
        assert_eq!(lines.adopt(&state).as_deref(), Some("Hello"));
        assert_eq!(lines.adopt(&state), None);
    }
}
