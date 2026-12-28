//! What comes under the songs of an album, an artist or a podcast, read once
//! the end of the page comes near.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use spotium_engine::places::{Place, Reading};

use super::pages::For;
use super::places::{Part, parts};
use super::*;

/// Shown again after this long, it is read again.
const FRESH: Duration = Duration::from_secs(600);
/// Pages whose end is kept.
const KEPT: usize = 12;

pub struct Under {
    pub uri: String,
    pub parts: Vec<Part>,
    pub loading: bool,
    read_at: Instant,
}

#[derive(Default)]
pub struct Unders {
    known: VecDeque<Under>,
    /// The page whose end came near before its songs were there.
    wanted: Option<String>,
}

impl Unders {
    pub fn of(&self, uri: &str) -> Option<&Under> {
        self.known.iter().find(|under| under.uri == uri)
    }

    pub(super) fn cards(&self) -> impl Iterator<Item = &Card> {
        let parts = self.known.iter().flat_map(|under| &under.parts);
        parts.flat_map(|part| &part.items)
    }
}

impl State {
    /// The end of the open page comes near.
    pub fn more_shown(&mut self, now: Instant) {
        let Some(page) = &self.page else { return };
        if !matches!(page.kind, Kind::Album | Kind::Artist | Kind::Show) {
            return;
        }
        let uri = page.uri.clone();
        let known = self.pages.under.of(&uri);
        if known.is_some_and(|under| under.loading || now.duration_since(under.read_at) < FRESH) {
            return;
        }
        // An album's songs lead to the albums like it.
        let song = page.song(0).map(|song| song.uri.clone());
        if page.kind == Kind::Album && song.is_none() {
            self.pages.under.wanted = page.is_loading().then_some(uri);
            return;
        }
        let artist = page.artist_uri.clone();
        let album = page.kind == Kind::Album;
        let known = &mut self.pages.under.known;
        let old = known.iter().position(|under| under.uri == uri);
        let old = old.and_then(|at| known.remove(at));
        if known.len() >= KEPT {
            known.pop_front();
        }
        known.push_back(Under {
            uri: uri.clone(),
            parts: old.map(|under| under.parts).unwrap_or_default(),
            loading: true,
            read_at: now,
        });
        self.pages.under.wanted = None;
        self.dirty.pages.more = true;
        let reading = Reading::More {
            uri: uri.clone(),
            artist: artist.filter(|_| album),
            song: song.filter(|_| album),
        };
        self.look_up(reading, For::More { uri });
    }

    /// Songs arrived: they may be what the end of the page waited for.
    pub(super) fn more_wanted(&mut self, now: Instant) {
        let wanted = self.pages.under.wanted.as_deref();
        let open = self.page.as_ref().map(|page| page.uri.as_str());
        if wanted.is_some() && wanted == open {
            self.more_shown(now);
        }
    }

    pub(super) fn more_arrived(&mut self, uri: &str, result: Result<Place, ApiError>) {
        let known = &mut self.pages.under.known;
        let Some(at) = known.iter().position(|under| under.uri == uri) else {
            return;
        };
        known[at].loading = false;
        match result {
            Ok(read) => known[at].parts = parts(read.sections),
            // Asked again the next time it shows.
            Err(_) if known[at].parts.is_empty() => {
                known.remove(at);
            }
            Err(_) => {}
        }
        self.dirty.pages.more = true;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, connected};
    use super::*;
    use spotium_engine::places::{Answer, Item, Section, Style};

    fn reads(state: &mut State) -> Vec<(Reading, u64)> {
        let reads = commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Read {
                    reading: Reading::Played,
                    ..
                } => None,
                Command::Read {
                    reading,
                    generation,
                } => Some((reading, generation)),
                _ => None,
            });
        reads.collect()
    }

    #[test]
    fn the_end_of_a_page_is_read_once() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open("spotify:artist:x", now);
        assert!(reads(&mut state).is_empty());
        state.more_shown(now);
        state.more_shown(now);
        let mut asked = reads(&mut state);
        assert_eq!(asked.len(), 1);
        let (reading, generation) = asked.remove(0);
        assert!(matches!(&reading, Reading::More { uri, .. } if uri == "spotify:artist:x"));
        let item = Item {
            uri: "spotify:playlist:y".to_string(),
            title: "Y".to_string(),
            ..Item::default()
        };
        let place = Place {
            sections: vec![
                Section::new("empty", "Nothing", Style::Shelf, Vec::new()),
                Section::new("theirs", "Their playlists", Style::Shelf, vec![item]),
            ],
            ..Place::default()
        };
        let result = Ok(Answer::Place(Box::new(place)));
        state.event(Event::Read { generation, result }, now);
        let under = state.pages.under.of("spotify:artist:x").unwrap();
        assert!(!under.loading && under.parts.len() == 1);
        state.more_shown(now);
        assert!(reads(&mut state).is_empty());
    }

    #[test]
    fn an_album_waits_for_a_song_and_a_failure_is_asked_again() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open("spotify:album:x", now);
        state.more_shown(now);
        assert!(reads(&mut state).is_empty());
        let page = state.page.as_mut().unwrap();
        let song = Song {
            uri: "spotify:track:a".to_string(),
            ..Song::default()
        };
        page.fill_songs(0, 1, vec![song]);
        state.more_wanted(now);
        let (reading, generation) = reads(&mut state).remove(0);
        assert!(matches!(&reading, Reading::More { song: Some(song), .. } if song.ends_with('a')));
        let result = Err(ApiError::Network("no".to_string()));
        state.event(Event::Read { generation, result }, now);
        assert!(state.pages.under.of("spotify:album:x").is_none());
        state.more_shown(now);
        assert_eq!(reads(&mut state).len(), 1);
    }
}
