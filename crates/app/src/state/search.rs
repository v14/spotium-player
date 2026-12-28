//! Searching: a question goes out once the typing rests, and only the
//! answers to the newest one count.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use spotium_engine::api::models::{Page as Found, SearchResults};

use super::*;
use crate::card::{Card, CardKind, unique};

/// The typing rests this long before Spotify is asked.
const RESTS: Duration = Duration::from_millis(280);

#[derive(Default)]
pub struct Search {
    pub text: String,
    pub loading: bool,
    pub error: Option<String>,
    pub top: Option<Card>,
    pub songs: Vec<Song>,
    pub artists: Vec<Card>,
    pub albums: Vec<Card>,
    pub playlists: Vec<Card>,
    pub shows: Vec<Card>,
    pub episodes: Vec<Card>,
    serial: u64,
    ask_at: Option<Instant>,
    /// What was asked last. The words shown may be ahead of it.
    asked: String,
    /// Spotify answers for playlists apart from the rest.
    split: bool,
    /// Whether something of the current question has arrived. Until then the
    /// results of the one before stay.
    answered: bool,
    /// Where each kind goes on, by its name here.
    rest: BTreeMap<&'static str, u32>,
    /// The kind whose next answers are on their way.
    pub more: Option<&'static str>,
}

/// What the interface calls each kind, and what Spotify does.
pub const KINDS: [(&str, &str); 6] = [
    ("songs", "track"),
    ("artists", "artist"),
    ("albums", "album"),
    ("playlists", "playlist"),
    ("shows", "show"),
    ("episodes", "episode"),
];

impl Search {
    /// Whether there is more of a kind.
    pub fn goes_on(&self, kind: &str) -> bool {
        self.rest.contains_key(kind)
    }

    pub fn has_results(&self) -> bool {
        self.top.is_some() || !self.songs.is_empty()
    }

    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        [
            &self.artists,
            &self.albums,
            &self.playlists,
            &self.shows,
            &self.episodes,
        ]
        .into_iter()
        .flatten()
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        self.ask_at
    }

    fn clear(&mut self) {
        *self = Self {
            text: std::mem::take(&mut self.text),
            serial: self.serial,
            ask_at: self.ask_at,
            asked: std::mem::take(&mut self.asked),
            loading: self.loading,
            split: self.split,
            ..Self::default()
        };
    }

    /// The best match of all: the one whose name is closest to the words.
    fn find_top(&mut self) {
        let wanted = self.asked.to_lowercase();
        let score = |name: &str| {
            let name = name.to_lowercase();
            if name == wanted {
                3
            } else if name.starts_with(&wanted) {
                2
            } else {
                i32::from(name.contains(&wanted))
            }
        };
        let song = self.songs.first().map(song_card);
        let firsts = [
            self.artists.first().cloned(),
            song,
            self.albums.first().cloned(),
            self.playlists.first().cloned(),
            self.shows.first().cloned(),
        ];
        let mut best: Option<(i32, Card)> = None;
        for card in firsts.into_iter().flatten() {
            let score = score(&card.title);
            if best.as_ref().is_none_or(|(before, _)| score > *before) {
                best = Some((score, card));
            }
        }
        self.top = best.map(|(_, card)| card);
    }
}

fn song_card(song: &Song) -> Card {
    Card {
        uri: song.uri.clone(),
        kind: CardKind::Song,
        title: song.name.clone(),
        subtitle: Some(format!("Song · {}", song.artists)),
        image: song.large_image.clone().or_else(|| song.image.clone()),
        ..Card::default()
    }
}

fn cards<T>(found: Option<Found<T>>, card: impl Fn(&T) -> Card) -> Vec<Card> {
    unique(found.iter().flat_map(|found| found.items.iter().map(&card)))
}

impl State {
    pub fn search(&mut self, text: &str, now: Instant) {
        let search = &mut self.search;
        self.dirty.search = true;
        search.text = text.to_string();
        let words = text.trim();
        if words.is_empty() {
            // Whatever is still on its way is for no one.
            search.serial += 1;
            search.loading = false;
            search.asked.clear();
            search.ask_at = None;
            search.clear();
        } else if words == search.asked && search.error.is_none() {
            search.ask_at = None;
        } else {
            search.loading = true;
            search.ask_at = Some(now + RESTS);
        }
    }

    /// The typing has rested.
    pub(super) fn run_search(&mut self) {
        let search = &mut self.search;
        search.ask_at = None;
        search.asked = search.text.trim().to_string();
        search.serial += 1;
        search.loading = true;
        search.split = false;
        search.answered = false;
        search.more = None;
        search.rest.clear();
        let request = ApiRequest::Search {
            query: search.asked.clone(),
            serial: search.serial,
        };
        self.dirty.search = true;
        self.api(request);
    }

    pub(super) fn search_started(&mut self, serial: u64, split: bool) {
        if serial == self.search.serial {
            self.search.split = split;
        }
    }

    /// The first part of an answer takes the place of the older results.
    fn begin_results(&mut self) {
        if !std::mem::replace(&mut self.search.answered, true) {
            self.search.clear();
            self.search.answered = true;
        }
        self.search.error = None;
        self.dirty.search = true;
    }

    pub(super) fn search_arrived(&mut self, serial: u64, result: Result<SearchResults, ApiError>) {
        if serial != self.search.serial {
            return;
        }
        let found = match result {
            Ok(found) => found,
            Err(error) => return self.search_failed(&error),
        };
        self.begin_results();
        let search = &mut self.search;
        for (name, kind) in KINDS {
            if let Some(next) = found.next_offset(kind) {
                search.rest.insert(name, next);
            }
        }
        search.songs = found
            .tracks
            .iter()
            .flat_map(|tracks| tracks.items.iter().map(Song::from_track))
            .collect();
        search.artists = cards(found.artists, Card::artist);
        search.albums = cards(found.albums, Card::album);
        search.shows = cards(found.shows, Card::show);
        search.episodes = cards(found.episodes, |episode| Card::episode(episode, None));
        if found.playlists.is_some() || !search.split {
            search.playlists = cards(found.playlists, Card::playlist);
        }
        search.loading = false;
        search.find_top();
        if let Some(image) = search.top.as_ref().and_then(|top| top.image.clone()) {
            self.ask_color(image);
        }
        self.ask_liked();
    }

    pub(super) fn search_playlists_arrived(
        &mut self,
        serial: u64,
        result: Result<Found<Playlist>, ApiError>,
    ) {
        if serial != self.search.serial {
            return;
        }
        match result {
            Ok(found) => {
                let next = found.next_offset();
                // Songs and artists of the question before stay until theirs
                // are here, or the page would be almost blank for a moment.
                if self.search.answered {
                    self.search.playlists = cards(Some(found), Card::playlist);
                    self.search.find_top();
                } else {
                    self.begin_results();
                    self.search.playlists = cards(Some(found), Card::playlist);
                }
                if let Some(next) = next {
                    self.search.rest.insert("playlists", next);
                }
                self.dirty.search = true;
            }
            Err(error) => log::warn!("playlists could not be searched: {error}"),
        }
    }

    /// The end of the list of one kind comes near.
    pub fn search_more(&mut self, kind: &str) {
        let search = &mut self.search;
        // While the words change, there is nothing to go on with.
        if search.ask_at.is_some() || !search.answered || search.more.is_some() {
            return;
        }
        let Some((name, kind)) = KINDS.iter().find(|(name, _)| *name == kind) else {
            return;
        };
        let Some(offset) = search.rest.get(name).copied() else {
            return;
        };
        search.more = Some(name);
        let request = ApiRequest::SearchMore {
            query: search.asked.clone(),
            kind: (*kind).to_string(),
            offset,
            serial: search.serial,
        };
        self.dirty.search = true;
        self.api(request);
    }

    pub(super) fn search_rest_arrived(
        &mut self,
        kind: &str,
        serial: u64,
        result: Result<SearchResults, ApiError>,
    ) {
        let search = &mut self.search;
        if serial != search.serial {
            return;
        }
        let Some((name, _)) = KINDS.iter().find(|(_, known)| *known == kind) else {
            return;
        };
        search.more = None;
        self.dirty.search = true;
        let found = match result {
            Ok(found) => found,
            Err(error) => {
                log::info!("a search could not go on: {error}");
                return;
            }
        };
        match found.next_offset(kind) {
            Some(next) => search.rest.insert(name, next),
            None => search.rest.remove(name),
        };
        let songs = found.tracks.iter().flat_map(|tracks| &tracks.items);
        for song in songs.map(Song::from_track) {
            if search.songs.iter().all(|known| known.uri != song.uri) {
                search.songs.push(song);
            }
        }
        for (list, more) in [
            (&mut search.artists, cards(found.artists, Card::artist)),
            (&mut search.albums, cards(found.albums, Card::album)),
            (
                &mut search.playlists,
                cards(found.playlists, Card::playlist),
            ),
            (&mut search.shows, cards(found.shows, Card::show)),
            (
                &mut search.episodes,
                cards(found.episodes, |episode| Card::episode(episode, None)),
            ),
        ] {
            if !more.is_empty() {
                *list = unique(std::mem::take(list).into_iter().chain(more));
            }
        }
        self.ask_liked();
    }

    /// Something was opened or played: kept as a recent search when it was
    /// found by one.
    pub(super) fn note_search(&mut self, uri: &str) {
        if self.nav.uri != nav::SEARCH {
            return;
        }
        let search = &self.search;
        let song = search.songs.iter().find(|song| song.uri == uri);
        let found = search
            .cards()
            .find(|card| card.uri == uri)
            .map(Card::to_find)
            .or_else(|| song.map(|song| song_card(song).to_find()))
            .or_else(|| {
                let mut kept = self.pages.kept.searches.iter();
                kept.find(|kept| kept.uri == uri).cloned()
            });
        if let Some(found) = found {
            self.pages.kept.searched(found);
            self.dirty.pages.searches = true;
            self.dirty.pages.kept = true;
        }
    }

    pub fn search_forget(&mut self, uri: &str) {
        self.pages.kept.searches.retain(|kept| kept.uri != uri);
        self.dirty.pages.searches = true;
        self.dirty.pages.kept = true;
    }

    pub fn searches_clear(&mut self) {
        self.pages.kept.searches.clear();
        self.dirty.pages.searches = true;
        self.dirty.pages.kept = true;
    }

    fn search_failed(&mut self, error: &ApiError) {
        let search = &mut self.search;
        search.loading = false;
        search.error = Some(words(error));
        self.dirty.search = true;
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, connected};
    use super::*;
    use spotium_engine::api::models::{Artist, Track};

    fn found(name: &str) -> SearchResults {
        SearchResults {
            tracks: Some(Found {
                items: vec![Track {
                    uri: format!("spotify:track:{name}"),
                    name: format!("{name} song"),
                    ..Track::default()
                }],
                ..Found::default()
            }),
            artists: Some(Found {
                items: vec![Artist {
                    id: name.to_string(),
                    uri: format!("spotify:artist:{name}"),
                    name: name.to_string(),
                    ..Artist::default()
                }],
                ..Found::default()
            }),
            ..SearchResults::default()
        }
    }

    fn answer(state: &mut State, query: &str, serial: u64, now: Instant) {
        let answer = ApiResponse::Search {
            query: query.to_string(),
            serial,
            result: Ok(found(query)),
        };
        state.event(Event::Api(Box::new(answer)), now);
    }

    fn asked(state: &mut State) -> Vec<(String, u64)> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Api(ApiRequest::Search { query, serial }) => Some((query, serial)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn spotify_is_asked_once_the_typing_rests() {
        let now = Instant::now();
        let mut state = connected(now);
        for text in ["a", "ab", "ab "] {
            state.search(text, now);
        }
        state.tick(now);
        assert!(asked(&mut state).is_empty());
        assert_eq!(state.search.text, "ab ");
        assert_eq!(state.deadline(), Some(now + RESTS));
        state.tick(now + RESTS);
        assert_eq!(asked(&mut state), [("ab".to_string(), 1)]);
        state.search("ab", now + RESTS);
        state.tick(now + RESTS * 2);
        assert!(asked(&mut state).is_empty(), "the same words again");
    }

    #[test]
    fn older_answers_never_replace_newer_ones() {
        let now = Instant::now();
        let mut state = connected(now);
        state.search("one", now);
        state.tick(now + RESTS);
        state.search("two", now);
        state.tick(now + RESTS);
        answer(&mut state, "two", 2, now);
        answer(&mut state, "one", 1, now);
        assert_eq!(state.search.artists[0].title, "two");
        assert_eq!(state.search.top.as_ref().unwrap().title, "two");
        assert!(!state.search.loading);

        state.search("three", now);
        assert!(state.search.loading);
        assert_eq!(state.search.artists[0].title, "two", "until there is more");
        state.tick(now + RESTS);
        let (_, late) = asked(&mut state).pop().unwrap();
        state.search("", now);
        assert!(!state.search.has_results() && state.search.artists.is_empty());
        state.tick(now + RESTS);
        assert!(asked(&mut state).is_empty());
        answer(&mut state, "three", late, now);
        assert!(!state.search.has_results());
    }

    #[test]
    fn a_failed_search_says_so_and_the_same_words_try_again() {
        let now = Instant::now();
        let mut state = connected(now);
        state.search("one", now);
        state.tick(now + RESTS);
        let answer = ApiResponse::Search {
            query: "one".to_string(),
            serial: 1,
            result: Err(ApiError::Network("away".to_string())),
        };
        state.event(Event::Api(Box::new(answer)), now);
        assert!(state.search.error.is_some() && !state.search.loading);
        state.search("one", now);
        state.tick(now + RESTS);
        assert!(asked(&mut state).iter().any(|(_, serial)| *serial == 2));
    }

    #[test]
    fn a_kind_goes_on_where_it_stopped() {
        let now = Instant::now();
        let mut state = connected(now);
        state.search("ana", now);
        state.tick(now + RESTS);
        let serial = state.search.serial;
        let page = |name: &str, offset, next: Option<&str>| SearchResults {
            tracks: found(name).tracks.map(|tracks| Found {
                limit: 1,
                offset,
                next: next.map(str::to_string),
                ..tracks
            }),
            ..SearchResults::default()
        };
        state.search_arrived(serial, Ok(page("a", 0, Some("next"))));
        commands(&mut state);
        assert!(state.search.goes_on("songs") && !state.search.goes_on("albums"));
        state.search_more("albums");
        state.search_more("songs");
        state.search_more("songs");
        let asked = commands(&mut state);
        assert!(matches!(
            asked.as_slice(),
            [Command::Api(ApiRequest::SearchMore { kind, offset: 1, .. })] if kind == "track"
        ));
        state.search_rest_arrived("track", serial, Ok(page("b", 1, None)));
        assert_eq!(state.search.songs.len(), 2);
        assert!(!state.search.goes_on("songs") && state.search.more.is_none());
        // Of a question that is no longer asked.
        state.search_rest_arrived("track", serial + 1, Ok(page("c", 2, None)));
        assert_eq!(state.search.songs.len(), 2);
    }

    #[test]
    fn what_a_search_found_is_kept_once_it_is_used() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(nav::SEARCH, now);
        state.search("ana", now);
        state.tick(now + RESTS);
        let serial = state.search.serial;
        state.search_arrived(serial, Ok(found("ana")));
        state.play_song("spotify:track:ana", now);
        state.play_uri("spotify:artist:ana", now);
        state.play_uri("spotify:playlist:elsewhere", now);
        let names = |state: &State| -> Vec<String> {
            let kept = state.pages.kept.searches.iter();
            kept.map(|kept| kept.uri.clone()).collect()
        };
        assert_eq!(names(&state), ["spotify:artist:ana", "spotify:track:ana"]);
        state.search_forget("spotify:artist:ana");
        assert_eq!(names(&state), ["spotify:track:ana"]);
        state.open("spotify:playlist:abc", now);
        state.play_uri("spotify:artist:ana", now);
        assert_eq!(names(&state).len(), 1);
        state.sign_out();
        assert!(names(&state).is_empty() && state.dirty.pages.kept);
    }
}
