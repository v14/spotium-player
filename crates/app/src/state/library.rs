//! The albums, artists and podcasts in the library. Each list is read when
//! it is first looked at, a part at a time, and again once it is old.

use std::time::{Duration, Instant};

use spotium_engine::api::models::Show;

use super::*;
use crate::card::{Card, CardKind, unique};

/// A list this old is read again when it is shown.
const FRESH: Duration = Duration::from_secs(300);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListKind {
    Albums,
    Artists,
    Shows,
}

impl ListKind {
    fn from_name(name: &str) -> Option<Self> {
        match name {
            "albums" => Some(Self::Albums),
            "artists" => Some(Self::Artists),
            "shows" => Some(Self::Shows),
            _ => None,
        }
    }

    fn of(uri: &str) -> Option<Self> {
        match uri_kind(uri)? {
            "album" => Some(Self::Albums),
            "artist" => Some(Self::Artists),
            "show" => Some(Self::Shows),
            _ => None,
        }
    }
}

/// Where the next part of a list starts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Offset(u32),
    After(Option<String>),
}

#[derive(Default)]
pub struct List {
    /// `None` until something of it has been read.
    pub cards: Option<Vec<Card>>,
    incoming: Vec<Card>,
    /// The part Spotify was asked for.
    asked: Option<Part>,
    read_at: Option<Instant>,
    /// The last read did not make it.
    pub failed: bool,
}

#[derive(Default)]
pub struct Lists {
    pub albums: List,
    pub artists: List,
    pub shows: List,
    /// The podcasts themselves, for their newest episodes on Home.
    pub(super) podcasts: Vec<Show>,
}

impl Lists {
    pub fn get(&self, kind: ListKind) -> &List {
        match kind {
            ListKind::Albums => &self.albums,
            ListKind::Artists => &self.artists,
            ListKind::Shows => &self.shows,
        }
    }

    fn get_mut(&mut self, kind: ListKind) -> &mut List {
        match kind {
            ListKind::Albums => &mut self.albums,
            ListKind::Artists => &mut self.artists,
            ListKind::Shows => &mut self.shows,
        }
    }
}

/// Something put in the library or taken out, until Spotify has answered.
pub(super) struct Saving {
    on: bool,
    card: Card,
    /// Its place in the list before it was taken out.
    at: usize,
}

impl List {
    pub(super) fn is_read(&self) -> bool {
        self.read_at.is_some()
    }
}

impl State {
    pub fn library_shown(&mut self, kind: &str, now: Instant) {
        let Some(kind) = ListKind::from_name(kind) else {
            // The playlists are read by themselves; only a read that failed
            // is worth another.
            if kind == "playlists" && self.library.failed {
                self.read_library();
            }
            return;
        };
        self.read_list(kind, now);
    }

    pub fn playlists_failed(&self) -> bool {
        self.library.failed
    }

    pub(super) fn read_list(&mut self, kind: ListKind, now: Instant) {
        if self.username.is_empty() {
            return;
        }
        let list = self.lists.get_mut(kind);
        let fresh = list
            .read_at
            .is_some_and(|at| now.duration_since(at) < FRESH);
        if fresh || list.asked.is_some() {
            return;
        }
        list.incoming.clear();
        if std::mem::take(&mut list.failed) {
            self.dirty.library = true;
        }
        if kind == ListKind::Shows {
            self.lists.podcasts.clear();
        }
        self.ask_part(
            kind,
            match kind {
                ListKind::Artists => Part::After(None),
                _ => Part::Offset(0),
            },
        );
    }

    /// The network is back: the lists it kept from being read.
    pub(super) fn lists_again(&mut self, now: Instant) {
        for kind in [ListKind::Albums, ListKind::Artists, ListKind::Shows] {
            if self.lists.get(kind).failed {
                self.read_list(kind, now);
            }
        }
    }

    fn ask_part(&mut self, kind: ListKind, part: Part) {
        self.lists.get_mut(kind).asked = Some(part.clone());
        self.api(match (kind, part) {
            (ListKind::Albums, Part::Offset(offset)) => ApiRequest::SavedAlbums { offset },
            (ListKind::Shows, Part::Offset(offset)) => ApiRequest::SavedShows { offset },
            (_, Part::After(after)) => ApiRequest::FollowedArtists { after },
            (ListKind::Artists, Part::Offset(_)) => ApiRequest::FollowedArtists { after: None },
        });
    }

    /// Whether an answer is the one waited for.
    pub(super) fn awaits(&self, kind: ListKind, part: &Part) -> bool {
        self.lists.get(kind).asked.as_ref() == Some(part)
    }

    /// A part of a list was read, or could not be.
    pub(super) fn list_part<T>(
        &mut self,
        kind: ListKind,
        part: Part,
        result: Result<T, ApiError>,
        now: Instant,
        cards: impl FnOnce(T) -> (Vec<Card>, Option<Part>),
    ) {
        if !self.awaits(kind, &part) {
            return;
        }
        match result {
            Ok(page) => {
                let (cards, next) = cards(page);
                self.list_arrived(kind, cards, next, now);
            }
            Err(error) => self.list_failed(kind, &error),
        }
    }

    fn list_arrived(&mut self, kind: ListKind, cards: Vec<Card>, next: Option<Part>, now: Instant) {
        // What was saved or removed while the list was being read.
        let own: Vec<Card> = self
            .saving
            .values()
            .filter(|saving| saving.on && ListKind::of(&saving.card.uri) == Some(kind))
            .map(|saving| saving.card.clone())
            .collect();
        let list = self.lists.get_mut(kind);
        list.asked = None;
        list.incoming.extend(cards);
        let whole = next.is_none();
        if whole {
            list.read_at = Some(now);
        }
        // The first read shows as it arrives; a later one replaces the list
        // only once it is whole.
        let shown = list.cards.as_ref().map_or(0, Vec::len);
        if whole || list.incoming.len() > shown {
            let incoming = if whole {
                std::mem::take(&mut list.incoming)
            } else {
                list.incoming.clone()
            };
            let cards = own
                .into_iter()
                .chain(incoming)
                .filter(|card| self.saving.get(&card.uri).is_none_or(|saving| saving.on));
            list.cards = Some(unique(cards));
            self.dirty.library = true;
        }
        if let Some(next) = next {
            self.ask_part(kind, next);
        } else {
            self.saved_marks_changed();
            if kind == ListKind::Shows {
                self.ask_episodes();
            }
        }
    }

    fn list_failed(&mut self, kind: ListKind, error: &ApiError) {
        let list = self.lists.get_mut(kind);
        list.asked = None;
        // Shown again, it is asked for again.
        list.read_at = None;
        list.failed = true;
        list.incoming.clear();
        self.dirty.library = true;
        if self.lists.get(kind).cards.is_none() {
            self.say(words(error), true);
        }
        if kind == ListKind::Shows {
            self.ask_episodes();
        }
    }

    /// Whether something is in the library, as far as its list was read.
    pub fn in_library(&self, uri: &str) -> Option<bool> {
        if let Some(saving) = self.saving.get(uri) {
            return Some(saving.on);
        }
        if uri_kind(uri) == Some("playlist") {
            let playlists = &self.library.playlists;
            return (!playlists.is_empty())
                .then(|| playlists.iter().any(|playlist| playlist.uri == uri));
        }
        if uri_kind(uri) == Some("track") {
            return self.liked.get(uri).copied();
        }
        let list = self.lists.get(ListKind::of(uri)?);
        let there = list.cards.as_ref()?.iter().any(|card| card.uri == uri);
        // A list still being read says nothing about what is not in it.
        (there || (list.read_at.is_some())).then_some(there)
    }

    /// Puts an album, artist or podcast in the library, or takes it out.
    pub(super) fn save(&mut self, uri: &str, on: bool) {
        let Some(kind) = ListKind::of(uri) else {
            return;
        };
        let card = self.card_of(uri);
        let list = self.lists.get_mut(kind);
        let mut at = 0;
        if let Some(cards) = &mut list.cards {
            at = cards.iter().position(|card| card.uri == uri).unwrap_or(0);
            cards.retain(|card| card.uri != uri);
            if on && !card.title.is_empty() {
                cards.insert(0, card.clone());
            }
        }
        // Taken out and put back before Spotify answered: the first place counts.
        if let Some(earlier) = self.saving.get(uri) {
            at = earlier.at;
        }
        self.saving.insert(uri.to_string(), Saving { on, card, at });
        self.show_saved(uri, on);
        self.api(ApiRequest::SetSaved {
            uris: vec![uri.to_string()],
            saved: on,
        });
    }

    pub fn follow(&mut self, uri: &str, on: bool) {
        if uri_kind(uri) == Some("artist") {
            self.save(uri, on);
        }
    }

    /// Spotify answered for something saved or removed.
    pub(super) fn save_settled(&mut self, uri: &str, saved: bool, worked: bool) {
        // A later press may be on its way still.
        if self.saving.get(uri).is_none_or(|saving| saving.on != saved) {
            return;
        }
        let Some(saving) = self.saving.remove(uri) else {
            return;
        };
        if worked {
            return;
        }
        if let Some(kind) = ListKind::of(uri)
            && let Some(cards) = &mut self.lists.get_mut(kind).cards
        {
            cards.retain(|card| card.uri != uri);
            if !saved && !saving.card.title.is_empty() {
                cards.insert(saving.at.min(cards.len()), saving.card);
            }
        }
        self.show_saved(uri, !saved);
    }

    fn show_saved(&mut self, uri: &str, on: bool) {
        for page in self.page.iter_mut().chain(&mut self.recent) {
            if page.uri == uri {
                page.saved = Some(on);
            }
        }
        self.dirty.page = true;
        self.dirty.artist = true;
        self.dirty.library = true;
        self.saved_marks_changed();
    }

    /// Cards say whether they are in the library, wherever they show.
    pub(super) fn saved_marks_changed(&mut self) {
        self.dirty.home |= self.home.is_shown();
        self.dirty.search |= self.search.has_results();
        self.dirty.pages.place = true;
    }

    /// What is known about something from wherever it was seen.
    pub(super) fn card_of(&self, uri: &str) -> Card {
        let page = self
            .page
            .iter()
            .chain(&self.recent)
            .find(|page| page.uri == uri && !page.title.is_empty());
        if let Some(page) = page {
            let (kind, subtitle) = match page.kind {
                Kind::Playlist => (CardKind::Playlist, page.owner.clone()),
                Kind::Liked => (CardKind::Liked, None),
                Kind::Album => (CardKind::Album, page.owner.clone()),
                Kind::Artist => (CardKind::Artist, None),
                Kind::Show => (CardKind::Show, page.owner.clone()),
                Kind::Local => return Card::local_files(),
            };
            let label = match kind {
                CardKind::Album => page.kind_label.as_deref().unwrap_or("Album"),
                CardKind::Artist => "Artist",
                CardKind::Show => "Podcast",
                _ => "Playlist",
            };
            return Card {
                uri: uri.to_string(),
                kind,
                title: page.title.clone(),
                subtitle: Some(match subtitle {
                    Some(owner) => format!("{label} · {owner}"),
                    None => label.to_string(),
                }),
                image: page.image.clone(),
                ..Card::default()
            };
        }
        if uri == LIKED {
            return Card::liked();
        }
        if uri == LOCAL {
            return Card::local_files();
        }
        if let Some(playlist) = self
            .library
            .playlists
            .iter()
            .find(|playlist| playlist.uri == uri)
        {
            return Card::playlist(playlist);
        }
        let lists = [&self.lists.albums, &self.lists.artists, &self.lists.shows];
        lists
            .into_iter()
            .filter_map(|list| list.cards.as_ref())
            .flatten()
            .chain(self.search.cards())
            .chain(self.home.cards())
            .chain(self.recent.iter().chain(&self.page).flat_map(Page::cards))
            .find(|card| card.uri == uri)
            .cloned()
            .unwrap_or_default()
    }

    /// The playlists as cards, folders left aside.
    pub fn playlist_cards(&self) -> Option<Vec<Card>> {
        let playlists = &self.library.playlists;
        (self.library.read || !playlists.is_empty())
            .then(|| unique(playlists.iter().map(Card::playlist)))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, connected};
    use super::*;
    use spotium_engine::api::models::{Album, Artist, CursorPage, Cursors, Page, SavedAlbum};

    fn album(name: &str) -> SavedAlbum {
        SavedAlbum {
            added_at: Some("2024-01-01T00:00:00Z".to_string()),
            album: Album {
                id: name.to_string(),
                uri: format!("spotify:album:{name}"),
                name: name.to_string(),
                ..Album::default()
            },
        }
    }

    fn albums(state: &mut State, offset: u32, total: u32, names: &[&str], now: Instant) {
        let next = (offset as usize + names.len() < total as usize).then(|| "more".to_string());
        let answer = ApiResponse::SavedAlbums {
            offset,
            result: Ok(Page {
                items: names.iter().map(|name| album(name)).collect(),
                total,
                offset,
                limit: names.len() as u32,
                next,
            }),
        };
        state.event(Event::Api(Box::new(answer)), now);
    }

    fn shown(state: &State) -> Vec<&str> {
        let cards = state.lists.albums.cards.iter().flatten();
        cards.map(|card| card.title.as_str()).collect()
    }

    #[test]
    fn a_list_is_read_when_it_is_shown_and_one_part_at_a_time() {
        let now = Instant::now();
        let mut state = connected(now);
        commands(&mut state);
        assert!(state.lists.albums.cards.is_none());
        state.library_shown("albums", now);
        state.library_shown("albums", now);
        assert_eq!(commands(&mut state).len(), 1);
        albums(&mut state, 0, 3, &["a", "b"], now);
        assert_eq!(shown(&state), ["a", "b"]);
        assert!(matches!(
            commands(&mut state).as_slice(),
            [Command::Api(ApiRequest::SavedAlbums { offset: 2 })]
        ));
        albums(&mut state, 2, 3, &["c"], now);
        assert_eq!(shown(&state), ["a", "b", "c"]);

        state.library_shown("albums", now + Duration::from_secs(10));
        assert!(commands(&mut state).is_empty());
        state.library_shown("albums", now + FRESH);
        assert_eq!(commands(&mut state).len(), 1);
    }

    #[test]
    fn a_list_that_could_not_be_read_says_so_and_is_tried_again() {
        let now = Instant::now();
        let mut state = connected(now);
        state.library_shown("albums", now);
        let refused = ApiResponse::SavedAlbums {
            offset: 0,
            result: Err(ApiError::Network("away".to_string())),
        };
        state.event(Event::Api(Box::new(refused)), now);
        assert!(state.lists.albums.failed);
        commands(&mut state);
        state.library_shown("albums", now);
        assert!(!state.lists.albums.failed);
        assert_eq!(commands(&mut state).len(), 1);
    }

    #[test]
    fn removing_shows_at_once_outlives_an_older_list_and_comes_back_if_refused() {
        let now = Instant::now();
        let mut state = connected(now);
        state.library_shown("albums", now);
        albums(&mut state, 0, 3, &["a", "b", "c"], now);
        state.open("spotify:album:b", now);
        state.save_page("spotify:album:b", false, now);
        assert_eq!(shown(&state), ["a", "c"]);
        assert_eq!(state.in_library("spotify:album:b"), Some(false));

        state.library_shown("albums", now + FRESH);
        albums(&mut state, 0, 3, &["a", "b", "c"], now + FRESH);
        assert_eq!(shown(&state), ["a", "c"]);

        let answer = ApiResponse::SavedChanged {
            uris: vec!["spotify:album:b".to_string()],
            saved: false,
            result: Err(ApiError::Network("away".to_string())),
        };
        state.event(Event::Api(Box::new(answer)), now);
        assert_eq!(shown(&state), ["a", "b", "c"]);
        assert_eq!(state.page.as_ref().unwrap().saved, Some(true));
        assert!(state.notice.as_ref().unwrap().error);
    }

    #[test]
    fn artists_are_followed_by_cursor() {
        let now = Instant::now();
        let mut state = connected(now);
        state.library_shown("artists", now);
        let answer = |after: Option<&str>, name: &str, next: Option<&str>| {
            Event::Api(Box::new(ApiResponse::FollowedArtists {
                after: after.map(str::to_string),
                result: Ok(CursorPage {
                    items: vec![Artist {
                        id: name.to_string(),
                        uri: format!("spotify:artist:{name}"),
                        name: name.to_string(),
                        ..Artist::default()
                    }],
                    next: next.map(str::to_string),
                    cursors: next.map(|next| Cursors {
                        after: Some(next.to_string()),
                        ..Cursors::default()
                    }),
                    ..CursorPage::default()
                }),
            }))
        };
        state.event(answer(None, "x", Some("x")), now);
        state.event(answer(Some("x"), "y", None), now);
        assert_eq!(state.lists.artists.cards.as_ref().unwrap().len(), 2);
        assert_eq!(state.in_library("spotify:artist:y"), Some(true));
        state.follow("spotify:artist:z", true);
        assert_eq!(state.in_library("spotify:artist:z"), Some(true));
    }
}
