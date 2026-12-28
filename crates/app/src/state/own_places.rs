//! The places made here, from what is already known: a shelf of Home in full,
//! what was played, the liked songs by one artist, a radio before it plays
//! and the songs of the new releases.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use jiff::civil::Date;
use jiff::tz::TimeZone;
use spotium_engine::api::models::{Album, Page as Found, PlayHistory, SavedTrack, Track};
use spotium_engine::places::{Address, Style};

use super::places::{Open, Part};
use super::*;
use crate::card::{Card, CardKind};

/// Plays shown at first, and with each step further.
const PLAYS: usize = 100;
/// Artists named under a radio.
const NAMED: usize = 3;
/// Liked songs are read again after this long.
const FRESH: Duration = Duration::from_secs(600);

/// The liked songs, as far as they were read for a place.
#[derive(Default)]
pub(super) struct AllLiked {
    /// With the addresses of everybody who made each.
    songs: Vec<(Song, Vec<String>)>,
    generation: u64,
    whole: bool,
    failed: Option<String>,
    read_at: Option<Instant>,
}

impl AllLiked {
    pub(super) fn reads(&self, generation: u64) -> bool {
        generation != 0 && self.generation == generation
    }
}

/// A day as people say it.
fn day(date: Date, today: Date) -> String {
    let ago = date.until(today).map_or(i32::MAX, |span| span.get_days());
    match ago {
        0 => "Today".to_string(),
        1 => "Yesterday".to_string(),
        2..=6 => date.strftime("%A").to_string(),
        _ if date.year() == today.year() => date.strftime("%A, %-d %B").to_string(),
        _ => date.strftime("%-d %B %Y").to_string(),
    }
}

/// What was played, a section for each day.
fn days(plays: &[PlayHistory], shown: usize, zone: &TimeZone, today: Date) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for play in plays.iter().take(shown) {
        let Some(at) = play
            .played_at
            .as_deref()
            .and_then(|at| at.parse::<jiff::Timestamp>().ok())
        else {
            continue;
        };
        let date = at.to_zoned(zone.clone()).date();
        let id = date.to_string();
        let song = Song {
            added_at: play.played_at.clone(),
            ..Song::from_track(&play.track)
        };
        match parts.last_mut().filter(|part| part.id == id) {
            Some(part) => part.songs.push(song),
            None => parts.push(Part::songs(id, Some(day(date, today)), vec![song])),
        }
    }
    if plays.len() > shown
        && let Some(last) = parts.last_mut()
    {
        last.next = Some(shown + PLAYS);
    }
    parts
}

/// Who made the most of these songs, first the one with the most.
fn makers(tracks: &[Track]) -> Vec<Card> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    let mut cards = Vec::new();
    for artist in tracks.iter().flat_map(|track| &track.artists) {
        let Some(uri) = artist.uri.as_deref() else {
            continue;
        };
        let count = counts.entry(uri).or_default();
        *count += 1;
        if *count == 1 && !artist.name.is_empty() {
            cards.push(Card {
                uri: uri.to_string(),
                kind: CardKind::Artist,
                title: artist.name.clone(),
                subtitle: Some("Artist".to_string()),
                ..Card::default()
            });
        }
    }
    cards.sort_by_key(|card| std::cmp::Reverse(counts.get(card.uri.as_str()).copied()));
    cards
}

fn length(tracks: &[Track]) -> String {
    let minutes = tracks
        .iter()
        .map(|track| u64::from(track.duration_ms))
        .sum::<u64>()
        / 60_000;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// Songs as a list, with who is on it.
fn fill_songs(place: &mut Open, tracks: &[Track]) {
    let makers = makers(tracks);
    place.loading = false;
    place.parts.clear();
    place.head.facts.clear();
    if tracks.is_empty() {
        return;
    }
    if !makers.is_empty() {
        let names: Vec<&str> = makers
            .iter()
            .take(NAMED)
            .map(|card| card.title.as_str())
            .collect();
        let more = if makers.len() > NAMED {
            " and more"
        } else {
            ""
        };
        place.head.subtitle = Some(format!("With {}{more}", names.join(", ")));
    }
    place.head.facts = vec![
        ("Songs".to_string(), tracks.len().to_string()),
        ("Length".to_string(), length(tracks)),
    ];
    let songs = tracks.iter().map(Song::from_track).collect();
    place.parts.push(Part::songs("songs", None, songs));
    if !makers.is_empty() {
        place.parts.push(Part::cards(
            "artists",
            Some("On this list"),
            Style::Shelf,
            makers,
        ));
    }
}

impl State {
    /// Reads the open place if it is one of these. False when Spotify's
    /// session has to be asked for it.
    pub(super) fn read_own_place(
        &mut self,
        address: &Address,
        generation: u64,
        now: Instant,
    ) -> bool {
        match address {
            Address::HomeShelf(_) => self.home_shown(now),
            Address::Recents => {
                // What was played on other devices is Home's to read.
                self.home_shown(now);
            }
            Address::LikedBy(_) => self.read_all_liked(now),
            Address::Radio(seed) => self.command(Command::Radio {
                seed: seed.clone(),
                generation,
            }),
            Address::NewSongs => {
                if let Some(place) = &mut self.pages.places.open {
                    place.shown = 0;
                }
                self.home_shown(now);
            }
            _ => return false,
        }
        self.own_place_changed();
        true
    }

    /// What such a place is made from changed.
    pub(super) fn own_place_changed(&mut self) {
        let Some(address) = self
            .pages
            .places
            .open
            .as_ref()
            .map(|place| place.address.clone())
        else {
            return;
        };
        match &address {
            Address::HomeShelf(id) => {
                let shelf = self.home_lists().into_iter().find(|shelf| shelf.id == *id);
                let waits = self.home.is_waiting();
                let Some(place) = &mut self.pages.places.open else {
                    return;
                };
                match shelf.filter(|shelf| !shelf.items.is_empty()) {
                    Some(shelf) => {
                        place.head.title = Some(shelf.title);
                        let grid = Part::cards(id, None, Style::Grid, shelf.items);
                        place.parts = vec![grid];
                        place.loading = false;
                    }
                    None => place.loading = waits,
                }
            }
            Address::Recents => {
                let plays = self.all_plays();
                let zone = TimeZone::system();
                let today = jiff::Timestamp::now().to_zoned(zone.clone()).date();
                let waits = self.home.is_waiting();
                let Some(place) = &mut self.pages.places.open else {
                    return;
                };
                place.shown = place.shown.max(PLAYS);
                place.parts = days(&plays, place.shown, &zone, today);
                place.loading = place.parts.is_empty() && waits;
            }
            Address::LikedBy(id) => self.fill_liked(&format!("spotify:artist:{id}")),
            Address::NewSongs => self.ask_new_songs(),
            _ => return,
        }
        self.open_place_changed();
    }

    /// The radio of the open place. False when the answer is not for one.
    pub(super) fn radio_place_arrived(
        &mut self,
        generation: u64,
        result: &Result<Vec<Track>, String>,
    ) -> bool {
        let Some((place, open)) = self.pages.places.read_as(generation) else {
            return false;
        };
        match result {
            Ok(tracks) => fill_songs(place, tracks),
            Err(error) => {
                log::warn!("a radio could not be read: {error}");
                place.loading = false;
                if place.parts.is_empty() {
                    place.error = Some("Spotify could not make this radio.".to_string());
                }
            }
        }
        if open {
            self.open_place_changed();
        }
        true
    }

    /// The songs of the new releases, once those are known.
    fn ask_new_songs(&mut self) {
        let releases: Option<Vec<Album>> = self.home.releases().map(<[Album]>::to_vec);
        let Some(place) = &mut self.pages.places.open else {
            return;
        };
        if place.shown > 0 {
            return;
        }
        let Some(releases) = releases.filter(|releases| !releases.is_empty()) else {
            place.loading = self.home.waits_for_releases() && place.parts.is_empty();
            return;
        };
        place.loading = place.parts.is_empty();
        // Asked for once in each reading.
        place.shown = 1;
        let generation = place.generation;
        self.api(ApiRequest::NewReleaseTracks {
            albums: releases,
            generation,
        });
    }

    pub(super) fn new_songs_arrived(
        &mut self,
        generation: u64,
        result: Result<Vec<Track>, ApiError>,
    ) {
        let Some((place, open)) = self.pages.places.read_as(generation) else {
            return;
        };
        match result {
            Ok(tracks) => fill_songs(place, &tracks),
            Err(error) => {
                place.loading = false;
                if place.parts.is_empty() {
                    place.error = Some(words(&error));
                }
            }
        }
        if open {
            self.open_place_changed();
        }
    }

    fn read_all_liked(&mut self, now: Instant) {
        let generation = self.next_generation();
        let liked = &mut self.pages.liked;
        let fresh = liked
            .read_at
            .is_some_and(|at| now.duration_since(at) < FRESH);
        if fresh && liked.failed.is_none() {
            return;
        }
        *liked = AllLiked {
            generation,
            read_at: Some(now),
            ..AllLiked::default()
        };
        self.api(ApiRequest::SavedTracks {
            offset: 0,
            generation,
        });
    }

    /// Liked songs were read. They come one page after the other.
    pub(super) fn all_liked_arrived(
        &mut self,
        offset: u32,
        result: Result<Found<SavedTrack>, ApiError>,
    ) {
        let liked = &mut self.pages.liked;
        let generation = liked.generation;
        match result {
            Ok(page) => {
                liked.songs.extend(page.items.iter().map(|saved| {
                    let song = Song {
                        added_at: saved.added_at.clone(),
                        ..Song::from_track(&saved.track)
                    };
                    let artists = saved.track.artists.iter();
                    let artists = artists.filter_map(|artist| artist.uri.clone()).collect();
                    (song, artists)
                }));
                // They are liked as of now, whatever was known before.
                for saved in &page.items {
                    let uri = &saved.track.uri;
                    if !self.liking.contains_key(uri) {
                        self.liked.insert(uri.clone(), true);
                    }
                }
                let next = offset + page.items.len() as u32;
                if page.items.is_empty() || next >= page.total {
                    liked.whole = true;
                } else {
                    self.api(ApiRequest::SavedTracks {
                        offset: next,
                        generation,
                    });
                }
            }
            Err(error) => liked.failed = Some(words(&error)),
        }
        self.liked_place_changed();
    }

    /// The liked songs by an artist are others now.
    pub(super) fn liked_place_changed(&mut self) {
        let place = self.pages.places.open.as_ref();
        if place.is_some_and(|place| matches!(place.address, Address::LikedBy(_))) {
            self.own_place_changed();
        }
    }

    fn fill_liked(&mut self, artist: &str) {
        let liked = &self.pages.liked;
        let songs: Vec<Song> = liked
            .songs
            .iter()
            .filter(|(song, artists)| {
                artists.iter().any(|uri| uri == artist)
                    // Taken out since they were read.
                    && self.liked.get(&song.uri).copied().unwrap_or(true)
            })
            .map(|(song, _)| song.clone())
            .collect();
        let (whole, failed) = (liked.whole, liked.failed.clone());
        let Some(place) = &mut self.pages.places.open else {
            return;
        };
        place.head.facts = if songs.is_empty() {
            Vec::new()
        } else {
            vec![("Songs".to_string(), songs.len().to_string())]
        };
        place.parts = if songs.is_empty() {
            Vec::new()
        } else {
            vec![Part::songs("songs", None, songs)]
        };
        place.loading = !whole && failed.is_none();
        place.error = failed.filter(|_| place.parts.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, connected, loads};
    use super::*;
    use spotium_engine::api::models::ArtistRef;

    fn track(id: &str, artist: &str) -> Track {
        Track {
            uri: format!("spotify:track:{id}"),
            name: id.to_string(),
            duration_ms: 180_000,
            artists: vec![ArtistRef {
                name: artist.to_uppercase(),
                uri: Some(format!("spotify:artist:{artist}")),
                ..ArtistRef::default()
            }],
            ..Track::default()
        }
    }

    fn radio(state: &mut State) -> u64 {
        let asked = commands(state)
            .into_iter()
            .find_map(|command| match command {
                Command::Radio { generation, .. } => Some(generation),
                _ => None,
            });
        asked.expect("a radio was asked for")
    }

    #[test]
    fn a_radio_is_looked_at_before_it_plays() {
        let now = Instant::now();
        let mut state = connected(now);
        state.engine_ready = true;
        state.open("spotify:radio:track:a", now);
        let generation = radio(&mut state);
        let place = state.pages.places.open.as_ref().unwrap();
        assert!(place.loading && !place.is_list());
        let tracks = vec![track("a", "x"), track("b", "y"), track("c", "y")];
        let result = Ok(tracks);
        state.event(
            Event::Radio {
                seed: "spotify:track:a".to_string(),
                generation,
                result,
            },
            now,
        );
        assert!(loads(&mut state).is_empty());
        let place = state.pages.places.open.as_ref().unwrap();
        assert!(place.is_list());
        assert_eq!(place.songs().count(), 3);
        // Who is on it the most comes first.
        assert_eq!(place.cards().next().unwrap().title, "Y");
        state.play_place(Some("spotify:track:b"), None, now);
        let loads = loads(&mut state);
        assert_eq!(loads[0].uris.len(), 3);
        assert_eq!(loads[0].offset_index, Some(1));
        assert_eq!(state.player.song.as_ref().unwrap().name, "b");
        assert_eq!(state.player.queue[0].song.name, "c");
    }

    #[test]
    fn plays_are_sorted_into_days_and_go_on() {
        let at = |time: &str, id: &str| PlayHistory {
            track: track(id, "x"),
            played_at: Some(time.to_string()),
            context: None,
        };
        let plays = [
            at("2026-05-10T10:00:00Z", "a"),
            at("2026-05-10T09:00:00Z", "b"),
            at("2026-05-09T09:00:00Z", "c"),
            at("2026-03-01T09:00:00Z", "d"),
        ];
        let today = Date::constant(2026, 5, 10);
        let parts = days(&plays, 3, &TimeZone::UTC, today);
        let titles: Vec<&str> = parts
            .iter()
            .filter_map(|part| part.title.as_deref())
            .collect();
        assert_eq!(titles, ["Today", "Yesterday"]);
        assert_eq!(parts[0].songs.len(), 2);
        assert_eq!(parts[1].next, Some(3 + PLAYS));
        let parts = days(&plays, 10, &TimeZone::UTC, today);
        assert_eq!(parts[2].title.as_deref(), Some("Sunday, 1 March"));
        assert_eq!(parts[2].next, None);
    }

    #[test]
    fn liked_songs_by_an_artist_come_from_all_pages() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open("spotify:artist:x:liked", now);
        let asked = |state: &mut State| {
            commands(state)
                .into_iter()
                .find_map(|command| match command {
                    Command::Api(ApiRequest::SavedTracks { offset, generation }) => {
                        Some((offset, generation))
                    }
                    _ => None,
                })
        };
        for (id, artist, next) in [("a", "x", Some(1)), ("b", "y", Some(2)), ("c", "x", None)] {
            let generation = state.pages.liked.generation;
            let offset = state.pages.liked.songs.len() as u32;
            commands(&mut state);
            let page = Found {
                items: vec![SavedTrack {
                    added_at: None,
                    track: track(id, artist),
                }],
                total: 3,
                ..Found::default()
            };
            state.event(
                Event::Api(Box::new(ApiResponse::SavedTracks {
                    offset,
                    generation,
                    account_id: None,
                    result: Ok(page),
                })),
                now,
            );
            assert_eq!(asked(&mut state).map(|(offset, _)| offset), next);
        }
        let names = |state: &State| -> Vec<String> {
            let place = state.pages.places.open.as_ref().unwrap();
            assert!(!place.loading);
            place.songs().map(|song| song.name.clone()).collect()
        };
        assert_eq!(names(&state), ["a", "c"]);
        state.like("spotify:track:a", false);
        assert_eq!(names(&state), ["c"]);
    }
}
