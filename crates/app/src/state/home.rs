//! Home: what was played lately, and shelves of what Spotify suggests. It
//! shows as the last run left it, and each shelf is replaced when Spotify
//! has answered for it.

use std::collections::{BTreeSet, HashMap};
use std::time::{Duration, Instant};

use spotium_engine::account_cache::Cache;
use spotium_engine::api::models::{Album, Episode, PlayHistory, Show};
use spotium_engine::backend::RecentsFor;
use spotium_engine::history::merged;
use spotium_engine::model::{HomeSnapshot, TopPeriod};

use spotium_engine::places::{Place, Reading};

use super::account::Key;
use super::library::ListKind;
use super::nav::HOME;
use super::pages::For;
use super::places::whole;
use super::*;
use crate::card::{Card, CardKind, millis, unique};
use crate::page::Shelf;

/// Home this old is read again when it is shown.
const FRESH: Duration = Duration::from_secs(600);
/// Podcasts whose newest episodes are looked for.
const PODCASTS: usize = 8;
const PLAYS: u32 = 50;
const RECENTS: usize = 20;
const SHELF: usize = 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Recent,
    Artists,
    Songs,
    MadeForYou,
    Releases,
    Podcasts,
}

#[derive(Default)]
pub struct Home {
    pub recent: Vec<Card>,
    pub shelves: Vec<Shelf>,
    pub error: Option<String>,
    data: HomeSnapshot,
    waiting: BTreeSet<Part>,
    generation: u64,
    read_at: Option<Instant>,
    /// Whether all of it was there once, in this run or on disk.
    whole: bool,
    episodes_asked: bool,
    /// A part of it could not be read the last time.
    failed: bool,
    /// Playlists played that the library does not have.
    strangers: HashMap<String, Option<Card>>,
    /// When something was last played from.
    pub(super) played: HashMap<String, i64>,
    /// `music` or `podcasts`; empty for everything.
    filter: &'static str,
    /// Spotify's own shelves for a filter, once they were asked for.
    filtered: HashMap<String, Vec<Shelf>>,
}

/// What Home can be narrowed to.
pub const FILTERS: [(&str, &str); 3] =
    [("all", "All"), ("music", "Music"), ("podcasts", "Podcasts")];

/// The shelf of new episodes, the only one that is no music.
const EPISODES: &str = "episodes";

impl Home {
    pub fn is_shown(&self) -> bool {
        self.read_at.is_some() || self.whole
    }

    pub fn is_loading(&self) -> bool {
        !self.whole && !self.waiting.is_empty()
    }

    pub fn filter(&self) -> &'static str {
        if self.filter.is_empty() {
            "all"
        } else {
            self.filter
        }
    }

    /// What was played lately, as far as the filter lets it show.
    pub fn shown_recent(&self) -> Vec<&Card> {
        let podcast = |card: &Card| matches!(card.kind, CardKind::Show | CardKind::Episode);
        let shows = |card: &&Card| match self.filter() {
            "music" => !podcast(card),
            "podcasts" => podcast(card),
            _ => true,
        };
        self.recent.iter().filter(shows).collect()
    }

    /// The shelves the filter lets show, and then Spotify's own for it.
    pub fn shown_shelves(&self) -> Vec<&Shelf> {
        let shows = |shelf: &&Shelf| match self.filter() {
            "music" => shelf.id != EPISODES,
            "podcasts" => shelf.id == EPISODES,
            _ => true,
        };
        let known: Vec<&Shelf> = self.shelves.iter().filter(shows).collect();
        let more = self.filtered.get(self.filter()).into_iter().flatten();
        let more: Vec<&Shelf> = more
            .filter(|shelf| known.iter().all(|known| known.title != shelf.title))
            .collect();
        known.into_iter().chain(more).collect()
    }

    pub(super) fn is_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    pub(super) fn waits_for_releases(&self) -> bool {
        self.waiting.contains(&Part::Releases)
    }

    /// The new releases, unless newer ones are on their way.
    pub(super) fn releases(&self) -> Option<&[Album]> {
        if self.waits_for_releases() {
            return None;
        }
        self.data.new_releases.as_deref()
    }

    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.shelves
            .iter()
            .chain(self.filtered.values().flatten())
            .flat_map(|shelf| &shelf.items)
            .chain(&self.recent)
    }
}

/// The page something was played from, as [`State::open`] knows it.
fn source(play: &PlayHistory) -> Option<String> {
    let uri = play.context.as_ref()?.uri.as_str();
    if uri.ends_with(":collection") {
        return Some(LIKED.to_string());
    }
    // Old playlist addresses name the owner too.
    let uri = match uri.rsplit_once(":playlist:") {
        Some((_, id)) => format!("spotify:playlist:{id}"),
        None => uri.to_string(),
    };
    matches!(
        uri_kind(&uri),
        Some("playlist" | "album" | "artist" | "show")
    )
    .then_some(uri)
}

fn album(play: &PlayHistory) -> Option<&Album> {
    play.track
        .album
        .as_ref()
        .filter(|album| !album.uri.is_empty())
}

impl State {
    pub fn home_shown(&mut self, now: Instant) {
        let fresh = self
            .home
            .read_at
            .is_some_and(|at| now.duration_since(at) < FRESH);
        if self.username.is_empty() || fresh {
            return;
        }
        let generation = self.next_generation();
        let home = &mut self.home;
        home.read_at = Some(now);
        home.generation = generation;
        home.episodes_asked = false;
        home.error = None;
        home.failed = false;
        home.waiting = BTreeSet::from([
            Part::Recent,
            Part::Artists,
            Part::Songs,
            Part::MadeForYou,
            Part::Releases,
            Part::Podcasts,
        ]);
        self.api(ApiRequest::RecentlyPlayed {
            who: RecentsFor::Home,
            generation,
            before: None,
            limit: PLAYS,
        });
        self.api(ApiRequest::MadeForYou {
            generation,
            force: false,
        });
        self.api(ApiRequest::TopArtists { generation });
        self.api(ApiRequest::TopTracks {
            period: TopPeriod::ShortTerm,
            offset: 0,
            full: false,
            generation,
        });
        self.api(ApiRequest::NewReleases { generation });
        self.home.filtered.clear();
        self.ask_filtered();
        self.read_list(ListKind::Shows, now);
        if self.lists.shows.is_read() {
            self.ask_episodes();
        }
        self.home_changed();
    }

    pub(super) fn home_refresh(&mut self, now: Instant) {
        if self.home.waiting.is_empty() {
            self.home.read_at = None;
            self.home_shown(now);
        }
    }

    /// The network is back: Home again, if a part of it is missing.
    pub(super) fn home_again(&mut self, now: Instant) {
        if std::mem::take(&mut self.home.failed) {
            self.home.read_at = None;
            self.home_shown(now);
        }
    }

    /// The podcasts are known now, or cannot be read.
    pub(super) fn ask_episodes(&mut self) {
        if !self.home.waiting.contains(&Part::Podcasts)
            || std::mem::replace(&mut self.home.episodes_asked, true)
        {
            return;
        }
        let shows: Vec<Show> = self.lists.podcasts.iter().take(PODCASTS).cloned().collect();
        if shows.is_empty() {
            self.home.data.podcasts.clear();
            self.home_part(Part::Podcasts, Ok(()));
        } else {
            self.api(ApiRequest::HomeEpisodes {
                shows,
                generation: self.home.generation,
            });
        }
    }

    /// The last run's Home, until Spotify has answered.
    pub(super) fn home_from_disk(&mut self, home: HomeSnapshot) {
        if self.home.whole {
            return;
        }
        let answered = std::mem::replace(&mut self.home.data, home);
        let data = &mut self.home.data;
        // What came in before the disk did is newer.
        fn newer<T>(shown: &mut Option<T>, answered: Option<T>) {
            if answered.is_some() {
                *shown = answered;
            }
        }
        newer(&mut data.recently_played, answered.recently_played);
        newer(&mut data.top_artists, answered.top_artists);
        newer(&mut data.top_tracks, answered.top_tracks);
        newer(&mut data.made_for_you, answered.made_for_you);
        newer(&mut data.top_mixes, answered.top_mixes);
        newer(&mut data.new_releases, answered.new_releases);
        if !answered.podcasts.is_empty() {
            data.podcasts = answered.podcasts;
        }
        self.home_changed();
        self.home.whole = !self.home.shelves.is_empty();
    }

    pub(super) fn home_answer(&mut self, response: ApiResponse) {
        let now = match &response {
            ApiResponse::RecentlyPlayed { generation, .. }
            | ApiResponse::TopArtists { generation, .. }
            | ApiResponse::TopTracks { generation, .. }
            | ApiResponse::MadeForYou { generation, .. }
            | ApiResponse::NewReleases { generation, .. }
            | ApiResponse::HomeEpisodes { generation, .. } => *generation,
            _ => return,
        };
        if now != self.home.generation || now == 0 {
            return;
        }
        let data = &mut self.home.data;
        let (part, result) = match response {
            ApiResponse::RecentlyPlayed { result, .. } => (
                Part::Recent,
                result.map(|page| data.recently_played = Some(page.items)),
            ),
            ApiResponse::TopArtists { result, .. } => (
                Part::Artists,
                result.map(|artists| data.top_artists = Some(artists)),
            ),
            ApiResponse::TopTracks { result, .. } => (
                Part::Songs,
                result.map(|page| data.top_tracks = Some(page.items)),
            ),
            ApiResponse::MadeForYou {
                personalized,
                result,
                top_mixes,
                ..
            } => {
                if let Ok(mixes) = top_mixes {
                    data.top_mixes = Some(mixes);
                }
                let made = result.map(|playlists| {
                    data.made_for_you = Some(playlists);
                    data.made_for_you_personalized = personalized;
                });
                (Part::MadeForYou, made)
            }
            ApiResponse::NewReleases { result, .. } => (
                Part::Releases,
                result.map(|albums| data.new_releases = Some(albums)),
            ),
            ApiResponse::HomeEpisodes { result, .. } => (
                Part::Podcasts,
                result.map(|podcasts| data.podcasts = podcasts),
            ),
            _ => return,
        };
        self.home_part(part, result);
    }

    /// One part has been answered for. One that could not be read stays as it
    /// was, or is left out.
    fn home_part(&mut self, part: Part, result: Result<(), ApiError>) {
        self.home.waiting.remove(&part);
        if let Err(error) = &result {
            log::warn!("a part of Home could not be read: {error}");
            self.home.failed = true;
            self.home.error.get_or_insert_with(|| words(error));
        }
        self.home_changed();
        if !self.home.waiting.is_empty() {
            return;
        }
        let nothing = self.home.shelves.is_empty() && self.home.recent.is_empty();
        if nothing && self.home.error.is_some() {
            // Shown again, it is asked for again.
            self.home.read_at = None;
            return;
        }
        self.home.error = None;
        self.home.whole = true;
        let cache = Cache::new(self.username.clone(), self.home.data.clone());
        self.command(Command::StoreHomeCache(cache));
    }

    /// When something was last played from, in milliseconds since 1970.
    pub fn played(&self, uri: &str) -> Option<i64> {
        let lately = self.home.played.get(uri).copied();
        lately.max(self.pages.played.get(uri).copied())
    }

    /// Something was played: the newest comes first at once.
    pub(super) fn plays_changed(&mut self) {
        self.read_plays();
        self.own_place_changed();
        self.redraw(Key::Heard);
        self.dirty.home |= self.home.is_shown();
        self.dirty.library = true;
        self.dirty.playlists = true;
    }

    /// Everything that was played, here and elsewhere, the newest first.
    pub(super) fn all_plays(&self) -> Vec<PlayHistory> {
        let remote = self.home.data.recently_played.as_deref();
        merged(self.history.plays(), remote.unwrap_or_default())
    }

    /// The last songs that were heard and when, each once in a row.
    pub fn heard_songs(&self) -> Vec<(Song, i64)> {
        let mut songs: Vec<(Song, i64)> = Vec::new();
        for play in self.all_plays() {
            let uri = &play.track.uri;
            if songs.last().is_some_and(|(last, _)| last.uri == *uri) {
                continue;
            }
            let at = millis(play.played_at.as_deref()).unwrap_or_default();
            songs.push((Song::from_track(&play.track), at));
            if songs.len() == PLAYS as usize {
                break;
            }
        }
        songs
    }

    fn read_plays(&mut self) {
        let plays = self.all_plays();
        let mut played: HashMap<String, i64> = HashMap::new();
        let mut cards = Vec::new();
        let mut unknown = Vec::new();
        for play in &plays {
            let album = album(play);
            let from = source(play).or_else(|| album.map(|album| album.uri.clone()));
            let at = millis(play.played_at.as_deref());
            let made = album.iter().flat_map(|album| {
                let artist = album.artists.first().and_then(|artist| artist.uri.clone());
                [Some(album.uri.clone()), artist]
            });
            for uri in from.iter().cloned().chain(made.flatten()) {
                let last = played.entry(uri).or_default();
                *last = at.unwrap_or_default().max(*last);
            }
            let Some(uri) = from else { continue };
            if cards.len() >= RECENTS || cards.iter().any(|card: &Card| card.uri == uri) {
                continue;
            }
            let mut card = self.card_of(&uri);
            if card.title.is_empty()
                && let Some(album) = album.filter(|album| album.uri == uri)
            {
                card = Card::album(album);
            }
            if card.title.is_empty() && uri_kind(&uri) == Some("playlist") {
                match self.home.strangers.get(&uri) {
                    Some(known) => {
                        if let Some(known) = known {
                            card = known.clone();
                        }
                    }
                    None => unknown.push(uri.clone()),
                }
            }
            // Without a name it does not show, but it is counted once.
            card.uri = uri;
            cards.push(card);
        }
        played.retain(|_, at| *at > 0);
        self.home.played = played;
        self.home.recent = unique(cards);
        if !unknown.is_empty() {
            let ids = unknown.iter().filter_map(|uri| uri_id(uri));
            let ids = ids.map(str::to_string).collect();
            for uri in unknown {
                self.home.strangers.insert(uri, None);
            }
            self.command(Command::PlaylistHeaders(ids));
        }
    }

    /// The header of a playlist played from that is not in the library.
    pub(super) fn stranger_arrived(&mut self, playlist: &Playlist) {
        let card = Card::playlist(playlist);
        if let Some(known) = self.home.strangers.get_mut(&card.uri) {
            *known = Some(card);
            self.plays_changed();
        }
    }

    fn home_changed(&mut self) {
        let shelves = self.home_lists().into_iter().map(|mut shelf| {
            if shelf.items.len() > SHELF {
                shelf.items.truncate(SHELF);
                shelf.more = Some(format!("{HOME}:{}", shelf.id));
            }
            shelf
        });
        self.home.shelves = shelves.collect();
        self.plays_changed();
        self.dirty.home = true;
    }

    /// The shelves, with everything that is on them.
    pub(super) fn home_lists(&self) -> Vec<Shelf> {
        let data = &self.home.data;
        let shelf = |id: &str, title: &str, items: Vec<Card>| Shelf {
            id: id.to_string(),
            title: title.to_string(),
            items,
            more: None,
        };
        let playlists = |list: &Option<Vec<Playlist>>| {
            unique(list.iter().flatten().map(|playlist| {
                let mut card = Card::playlist(playlist);
                // On these shelves everything is a playlist: what is in it
                // says more.
                let about = spotium_engine::util::strip_html(
                    playlist.description.as_deref().unwrap_or_default(),
                );
                if !about.trim().is_empty() {
                    card.subtitle = Some(about.trim().to_string());
                }
                card
            }))
        };
        let mut episodes: Vec<(&Show, &Episode)> = data
            .podcasts
            .iter()
            .flat_map(|(show, episodes)| episodes.iter().map(move |episode| (show, episode)))
            .collect();
        episodes.sort_by(|a, b| b.1.release_date.cmp(&a.1.release_date));
        [
            shelf(
                "made_for_you",
                "Made for you",
                playlists(&data.made_for_you),
            ),
            shelf("top_mixes", "Your top mixes", playlists(&data.top_mixes)),
            shelf(
                "new_releases",
                "New releases for you",
                unique(data.new_releases.iter().flatten().map(Card::album)),
            ),
            shelf(
                "top_artists",
                "Your top artists",
                unique(data.top_artists.iter().flatten().map(Card::artist)),
            ),
            shelf(
                "top_songs",
                "Songs on repeat",
                unique(data.top_tracks.iter().flatten().map(Card::song)),
            ),
            shelf(
                EPISODES,
                "New episodes",
                unique(
                    episodes
                        .into_iter()
                        .map(|(show, episode)| Card::episode(episode, Some(show))),
                ),
            ),
        ]
        .into_iter()
        .filter(|shelf| !shelf.items.is_empty())
        .collect()
    }

    /// Narrows Home: what is known at once, and then Spotify's own shelves.
    pub fn home_filter(&mut self, id: &str) {
        let Some((filter, _)) = FILTERS.iter().find(|(known, _)| *known == id) else {
            return;
        };
        self.home.filter = if *filter == "all" { "" } else { filter };
        self.dirty.home = true;
        self.ask_filtered();
    }

    fn ask_filtered(&mut self) {
        let filter = self.home.filter.to_string();
        if filter.is_empty() || self.home.filtered.contains_key(&filter) {
            return;
        }
        self.home.filtered.insert(filter.clone(), Vec::new());
        let reading = Reading::Home {
            filter: filter.clone(),
        };
        self.look_up(reading, For::Home { filter });
    }

    pub(super) fn home_filtered(&mut self, filter: &str, result: Result<Place, ApiError>) {
        let place = match result {
            Ok(place) => place,
            Err(error) => {
                log::info!("Home could not be narrowed by Spotify: {error}");
                // Chosen again, it is asked for again.
                self.home.filtered.remove(filter);
                return;
            }
        };
        let shelves = place.sections.into_iter().map(|section| Shelf {
            id: format!("{filter}:{}", section.id),
            title: section.title.unwrap_or_default(),
            items: whole(section.items.iter().map(Card::item)),
            more: section.more,
        });
        let shelves = shelves.filter(|shelf| !shelf.title.is_empty() && !shelf.items.is_empty());
        self.home
            .filtered
            .insert(filter.to_string(), shelves.collect());
        self.dirty.home = true;
    }

    /// A song of a shelf, for playing it before Spotify says what it is.
    pub(super) fn home_song(&self, uri: &str) -> Option<Song> {
        let data = &self.home.data;
        let track = data
            .top_tracks
            .iter()
            .flatten()
            .find(|track| track.uri == uri);
        if let Some(track) = track {
            return Some(Song::from_track(track));
        }
        self.home
            .cards()
            .find(|card| card.uri == uri && card.kind == CardKind::Episode)
            .map(Song::from_card)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, connected};
    use super::*;
    use spotium_engine::api::models::{Artist, Context, CursorPage, Track};

    fn artists(names: &[&str]) -> Vec<Artist> {
        names
            .iter()
            .map(|name| Artist {
                id: name.to_string(),
                uri: format!("spotify:artist:{name}"),
                name: name.to_string(),
                ..Artist::default()
            })
            .collect()
    }

    fn play(track: &str, context: Option<&str>, at: &str) -> PlayHistory {
        PlayHistory {
            track: Track {
                uri: format!("spotify:track:{track}"),
                album: Some(Album {
                    id: format!("of-{track}"),
                    uri: format!("spotify:album:of-{track}"),
                    name: format!("Album of {track}"),
                    ..Album::default()
                }),
                ..Track::default()
            },
            played_at: Some(at.to_string()),
            context: context.map(|uri| Context {
                uri: uri.to_string(),
                kind: String::new(),
            }),
        }
    }

    fn api(state: &mut State, answer: ApiResponse, now: Instant) {
        state.event(Event::Api(Box::new(answer)), now);
    }

    fn no() -> ApiError {
        ApiError::Network("away".to_string())
    }

    /// Everything Home asks for fails, but the top artists.
    fn answer_rest(state: &mut State, artists: Result<Vec<Artist>, ApiError>, now: Instant) {
        let generation = state.home.generation;
        let answers = [
            ApiResponse::RecentlyPlayed {
                who: RecentsFor::Home,
                generation,
                limit: PLAYS,
                result: Err(no()),
            },
            ApiResponse::TopArtists {
                generation,
                result: artists,
            },
            ApiResponse::TopTracks {
                period: TopPeriod::ShortTerm,
                offset: 0,
                full: false,
                generation,
                result: Err(no()),
            },
            ApiResponse::MadeForYou {
                generation,
                personalized: false,
                result: Err(no()),
                top_mixes: Err(no()),
            },
            ApiResponse::NewReleases {
                generation,
                result: Err(no()),
            },
            ApiResponse::SavedShows {
                offset: 0,
                result: Err(no()),
            },
        ];
        for answer in answers {
            api(state, answer, now);
        }
    }

    #[test]
    fn what_was_heard_is_newest_first_and_once_in_a_row() {
        let now = Instant::now();
        let mut state = connected(now);
        state.home_shown(now);
        state.dirty = Dirty::default();
        let generation = state.home.generation;
        let items = [("c", 5), ("b", 4), ("b", 3), ("a", 2), ("b", 1)]
            .map(|(name, minute)| play(name, None, &format!("2026-05-01T10:0{minute}:00Z")));
        let page = CursorPage {
            items: items.to_vec(),
            ..CursorPage::default()
        };
        let heard = ApiResponse::RecentlyPlayed {
            who: RecentsFor::Home,
            generation,
            limit: PLAYS,
            result: Ok(page),
        };
        api(&mut state, heard, now);
        let heard = state.heard_songs();
        let uris: Vec<&str> = heard.iter().map(|(song, _)| song.uri.as_str()).collect();
        assert_eq!(
            uris,
            ["c", "b", "a", "b"].map(|id| format!("spotify:track:{id}"))
        );
        assert!(state.dirty.account.contains(&Key::Heard));
    }

    #[test]
    fn a_shelf_that_cannot_be_read_is_left_out() {
        let now = Instant::now();
        let mut state = connected(now);
        state.home_shown(now);
        assert!(state.home.is_loading());
        assert_eq!(
            commands(&mut state).len(),
            6 + 2,
            "and the playlists and plays"
        );
        answer_rest(&mut state, Ok(artists(&["x"])), now);
        assert!(!state.home.is_loading());
        let shelves: Vec<&str> = state
            .home
            .shelves
            .iter()
            .map(|shelf| shelf.id.as_str())
            .collect();
        assert_eq!(shelves, ["top_artists"]);
        assert_eq!(state.home.error, None);
        assert!(
            commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::StoreHomeCache(_)))
        );

        state.home_shown(now + Duration::from_secs(60));
        assert!(commands(&mut state).is_empty());
        state.home_shown(now + FRESH);
        assert!(!commands(&mut state).is_empty());
        assert!(!state.home.is_loading(), "what is there stays");
    }

    #[test]
    fn home_says_why_only_when_nothing_could_be_read() {
        let now = Instant::now();
        let mut state = connected(now);
        state.home_shown(now);
        answer_rest(&mut state, Err(no()), now);
        assert!(state.home.error.is_some() && state.home.shelves.is_empty());
        commands(&mut state);
        state.home_shown(now);
        assert!(!commands(&mut state).is_empty(), "it tries again");
    }

    #[test]
    fn the_last_runs_home_shows_until_there_is_a_newer_one() {
        let now = Instant::now();
        let mut state = connected(now);
        state.home_shown(now);
        let generation = state.home.generation;
        let answer = ApiResponse::TopArtists {
            generation,
            result: Ok(artists(&["new"])),
        };
        api(&mut state, answer, now);
        state.home_from_disk(HomeSnapshot {
            top_artists: Some(artists(&["old"])),
            new_releases: Some(vec![Album {
                id: "r".to_string(),
                name: "R".to_string(),
                ..Album::default()
            }]),
            ..HomeSnapshot::default()
        });
        assert!(!state.home.is_loading());
        let titles: Vec<&str> = state.home.cards().map(|card| card.title.as_str()).collect();
        assert_eq!(titles, ["R", "new"]);
    }

    #[test]
    fn what_was_played_lately_comes_once_and_newest_first() {
        let now = Instant::now();
        let mut state = connected(now);
        state.home_shown(now);
        commands(&mut state);
        let plays = vec![
            play("a", Some("spotify:playlist:p"), "2024-05-01T12:00:00Z"),
            play("b", None, "2024-05-01T11:00:00Z"),
            play("c", Some("spotify:playlist:p"), "2024-05-01T10:00:00Z"),
            play(
                "d",
                Some("spotify:user:me:collection"),
                "2024-05-01T09:00:00Z",
            ),
        ];
        let answer = ApiResponse::RecentlyPlayed {
            who: RecentsFor::Home,
            generation: state.home.generation,
            limit: PLAYS,
            result: Ok(CursorPage {
                items: plays,
                ..CursorPage::default()
            }),
        };
        api(&mut state, answer, now);
        let recent = |state: &State| -> Vec<String> {
            let cards = state.home.recent.iter();
            cards.map(|card| card.title.clone()).collect()
        };
        assert_eq!(recent(&state), ["Album of b", "Liked Songs"]);
        let asked: Vec<Vec<String>> = commands(&mut state)
            .into_iter()
            .filter_map(|command| match command {
                Command::PlaylistHeaders(ids) => Some(ids),
                _ => None,
            })
            .collect();
        assert_eq!(asked, [["p"]]);
        let playlist = Playlist {
            id: "p".to_string(),
            uri: "spotify:playlist:p".to_string(),
            name: "P".to_string(),
            ..Playlist::default()
        };
        state.event(Event::PlaylistHeader(Box::new(playlist)), now);
        assert_eq!(recent(&state), ["P", "Album of b", "Liked Songs"]);
        assert!(state.played("spotify:playlist:p") > state.played(LIKED));
    }

    #[test]
    fn a_filter_narrows_at_once_and_spotify_adds_to_it() {
        use spotium_engine::places::{Answer, Item, Section, Style};
        let now = Instant::now();
        let mut state = connected(now);
        state.home.data.top_artists = Some(artists(&["a", "b"]));
        state.home_changed();
        commands(&mut state);
        state.home_filter("podcasts");
        assert!(state.home.shown_shelves().is_empty());
        let asked = commands(&mut state);
        let [Command::Read { generation, .. }] = asked.as_slice() else {
            panic!("Spotify is asked for its own shelves");
        };
        let item = Item {
            uri: "spotify:show:x".to_string(),
            title: "X".to_string(),
            ..Item::default()
        };
        let place = Place {
            sections: vec![Section::new("s", "For you", Style::Shelf, vec![item])],
            ..Place::default()
        };
        state.event(
            Event::Read {
                generation: *generation,
                result: Ok(Answer::Place(Box::new(place))),
            },
            now,
        );
        assert_eq!(state.home.shown_shelves()[0].title, "For you");
        state.home_filter("music");
        assert_eq!(state.home.shown_shelves()[0].id, "top_artists");
        state.home_filter("podcasts");
        // Asked for once.
        assert_eq!(commands(&mut state).len(), 1);
        assert_eq!(state.home.shown_shelves().len(), 1);
    }

    #[test]
    fn a_long_shelf_opens_in_full() {
        let now = Instant::now();
        let mut state = connected(now);
        let names: Vec<String> = (0..SHELF + 5).map(|at| at.to_string()).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        state.home.data.top_artists = Some(artists(&names));
        state.home_changed();
        let shelf = &state.home.shelves[0];
        assert_eq!(shelf.items.len(), SHELF);
        let more = shelf.more.clone().unwrap();
        state.open(&more, now);
        let place = state.pages.places.open.as_ref().unwrap();
        assert_eq!(place.cards().count(), SHELF + 5);
        assert_eq!(place.head.title.as_deref(), Some("Your top artists"));
    }
}
