//! The words of the playing song, read only while they are looked at.

use spotium_engine::backend::LyricsRequest;
use spotium_engine::lyrics::{Lyrics as Words, Query};

use spotium_engine::translations::{Translation, same_language};

use super::*;

#[derive(Default)]
pub struct Lyrics {
    shown: bool,
    /// The song they are for.
    pub uri: String,
    pub loading: bool,
    /// `None` when there are none, or none could be found.
    pub words: Option<Words>,
    /// The words in other languages, a line for each line.
    pub translations: Vec<Translation>,
    /// They could not be looked for, which is not the same as none.
    pub failed: bool,
}

impl State {
    pub fn lyrics_shown(&mut self, on: bool) {
        let opened = on && !self.lyrics.shown;
        self.lyrics.shown = on;
        if opened && self.lyrics.words.is_none() && !self.lyrics.loading {
            // Closed and opened again, a search that failed gets another go.
            self.lyrics.uri.clear();
        }
        self.read_lyrics();
    }

    /// The search that failed, once more: the listener asks, or the network
    /// is back.
    pub fn lyrics_again(&mut self) {
        if std::mem::take(&mut self.lyrics.failed) {
            self.lyrics.uri.clear();
            self.read_lyrics();
        }
    }

    pub(super) fn read_lyrics(&mut self) {
        if !self.lyrics.shown {
            return;
        }
        let Some(song) = &self.player.song else {
            return;
        };
        if song.uri == self.lyrics.uri || song.name.is_empty() {
            return;
        }
        let request = LyricsRequest {
            uri: song.uri.clone(),
            query: Query {
                artist: song.first_artist.as_ref().unwrap_or(&song.artists).clone(),
                title: song.name.clone(),
                album: song.album.clone().unwrap_or_default(),
                duration_ms: song.duration_ms,
            },
            local_file: self.file_path(&song.uri).cloned(),
        };
        // An episode has no lyrics to look for.
        let sung = uri_kind(&song.uri) == Some("track") || request.local_file.is_some();
        self.lyrics.uri = song.uri.clone();
        self.lyrics.words = None;
        self.lyrics.translations.clear();
        self.lyrics.failed = false;
        self.lyrics.loading = sung;
        self.dirty.lyrics = true;
        if sung {
            self.command(Command::Lyrics(Box::new(request)));
        }
    }

    pub(super) fn lyrics_arrived(&mut self, uri: &str, result: Result<Option<Words>, String>) {
        if uri != self.lyrics.uri {
            return;
        }
        self.lyrics.loading = false;
        self.lyrics.failed = result.is_err();
        self.lyrics.words = result
            .inspect_err(|error| log::warn!("the lyrics could not be read: {error}"))
            .ok()
            .flatten()
            .filter(|words| !words.lines.is_empty());
        self.dirty.lyrics = true;
    }

    pub(super) fn translations_arrived(&mut self, uri: &str, found: Vec<Translation>) {
        let words = self.lyrics.words.as_ref();
        let lines = words.map_or(0, |words| words.lines.len());
        if uri != self.lyrics.uri || found.iter().any(|one| one.lines.len() != lines) {
            return;
        }
        self.lyrics.translations = found;
        self.dirty.lyrics = true;
    }

    /// The translation that shows under the words, when this song has it.
    pub fn translation(&self) -> Option<&Translation> {
        let wanted = self.pages.kept.lyrics_language.as_deref()?;
        let mut found = self.lyrics.translations.iter();
        found.find(|one| same_language(&one.language, wanted))
    }

    /// Translates these words and those of the next songs. None turns it off.
    pub fn lyrics_language(&mut self, id: Option<String>) {
        if self.pages.kept.lyrics_language == id {
            return;
        }
        self.pages.kept.lyrics_language = id;
        self.dirty.pages.kept = true;
        self.dirty.lyrics = true;
    }
}

#[cfg(test)]
mod tests {
    use spotium_engine::lyrics::Line;

    use super::super::tests::*;
    use super::*;

    fn asked(state: &mut State) -> Vec<String> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Lyrics(request) => Some(request.query.title),
                _ => None,
            })
            .collect()
    }

    fn found(state: &mut State, name: &str) {
        let words = Words {
            lines: vec![Line {
                at_ms: Some(1),
                text: name.to_string(),
            }],
            synced: true,
            ..Words::default()
        };
        let event = Event::Lyrics {
            uri: format!("spotify:track:{name}"),
            result: Ok(Some(words)),
        };
        state.event(event, Instant::now());
    }

    #[test]
    fn they_follow_the_song_while_they_are_shown() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r0", now);
        assert!(asked(&mut state).is_empty());
        state.lyrics_shown(true);
        state.lyrics_shown(true);
        assert_eq!(asked(&mut state), ["a"]);
        assert!(state.lyrics.loading);
        state.next(now);
        assert_eq!(asked(&mut state), ["b"]);
        found(&mut state, "a");
        assert!(state.lyrics.loading, "those of the song before are late");
        found(&mut state, "b");
        assert_eq!(state.lyrics.words.as_ref().unwrap().lines[0].text, "b");
        state.lyrics_shown(false);
        state.next(now);
        assert!(asked(&mut state).is_empty());
        state.lyrics_shown(true);
        assert_eq!(asked(&mut state), ["c"]);
    }

    #[test]
    fn a_language_stays_for_the_next_songs() {
        let now = Instant::now();
        let mut state = opened(now);
        let translated = |state: &mut State, name: &str, lines: &[&str]| {
            let found = vec![Translation {
                language: "pt-BR".to_string(),
                lines: lines.iter().map(|line| line.to_string()).collect(),
            }];
            let uri = format!("spotify:track:{name}");
            state.event(Event::Translations { uri, found }, now);
        };
        state.play_row("r0", now);
        state.lyrics_shown(true);
        found(&mut state, "a");
        translated(&mut state, "a", &["um"]);
        assert!(state.translation().is_none(), "only when it is asked for");
        state.lyrics_language(Some("pt".to_string()));
        assert_eq!(state.translation().unwrap().lines, ["um"]);
        state.next(now);
        assert!(state.translation().is_none());
        found(&mut state, "b");
        translated(&mut state, "a", &["um"]);
        translated(&mut state, "b", &["um", "dois"]);
        assert!(state.translation().is_none(), "of other words");
        translated(&mut state, "b", &["dois"]);
        assert_eq!(state.translation().unwrap().lines, ["dois"]);
        state.lyrics_language(None);
        assert!(state.translation().is_none());
    }

    #[test]
    fn a_failed_search_is_tried_again_when_opened_again() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r0", now);
        state.lyrics_shown(true);
        let event = Event::Lyrics {
            uri: "spotify:track:a".to_string(),
            result: Err("away".to_string()),
        };
        state.event(event, now);
        assert!(!state.lyrics.loading && state.lyrics.words.is_none());
        state.lyrics_shown(true);
        assert_eq!(asked(&mut state).len(), 1, "only the first");
        state.lyrics_shown(false);
        state.lyrics_shown(true);
        assert_eq!(asked(&mut state).len(), 1);
        state.lyrics_again();
        assert!(asked(&mut state).is_empty(), "that one is on its way");
    }

    #[test]
    fn a_failed_search_is_not_the_same_as_none() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r0", now);
        state.lyrics_shown(true);
        asked(&mut state);
        let status = |state: &State| match crate::view::lyrics(state).field("status") {
            Some(zgx_script::Value::Str(status)) => status.to_string(),
            _ => panic!("no status"),
        };
        let answer = |state: &mut State, result| {
            let uri = "spotify:track:a".to_string();
            state.event(Event::Lyrics { uri, result }, now);
        };
        answer(&mut state, Err("away".to_string()));
        assert_eq!(status(&state), "failed");
        state.lyrics_again();
        assert_eq!(status(&state), "loading");
        assert_eq!(asked(&mut state), ["a"]);
        answer(&mut state, Ok(None));
        assert_eq!(status(&state), "none");
        state.lyrics_again();
        assert!(asked(&mut state).is_empty(), "there are none");
    }
}
