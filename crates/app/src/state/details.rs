//! What Spotify's own pages say beside their songs: how often each was
//! played, an artist's releases and the artists like them, and a podcast.

use spotium_engine::api::models::{Album, Artist, Episode, Page as Part, Show};
use spotium_engine::session_reads::PageMetadata;

use super::*;
use crate::card::unique;
use crate::page::Shelf;

/// The shelves of an artist's page, by what Spotify calls them.
const RELEASES: [(&str, &str, &str); 4] = [
    ("album", "albums", "Albums"),
    ("single", "singles", "Singles and EPs"),
    ("compilation", "compilations", "Compilations"),
    ("appears_on", "appears_on", "Appears on"),
];
/// Releases read for one shelf. Spotify may send as few as ten at a time.
const SHELF: u32 = 60;

impl State {
    /// Asks for an artist's shelves.
    pub(super) fn read_artist(&mut self, id: &str, uri: &str) {
        for (groups, ..) in RELEASES {
            self.api(ApiRequest::ArtistAlbums {
                id: id.to_string(),
                groups: groups.to_string(),
                offset: 0,
            });
        }
        self.api(ApiRequest::RelatedArtists { id: id.to_string() });
        self.api(ApiRequest::Contains {
            uris: vec![uri.to_string()],
        });
    }

    pub(super) fn ask_plays(&mut self) {
        if let Some(page) = &self.page
            && matches!(page.kind, Kind::Album | Kind::Artist)
        {
            self.command(Command::PlayCounts {
                uri: page.uri.clone(),
                generation: page.generation,
            });
        }
    }

    pub(super) fn plays_arrived(&mut self, generation: u64, found: PageMetadata) {
        let Some((page, open)) = self.page_of(generation) else {
            return;
        };
        page.listeners = found.play_counts.get(&page.uri).copied();
        page.plays = found.play_counts;
        if open {
            self.dirty.rows = Rows::All;
            self.dirty.artist = true;
        }
    }

    fn page_by_id(&mut self, kind: Kind, id: &str) -> Option<&mut Page> {
        self.page
            .iter_mut()
            .chain(&mut self.recent)
            .find(|page| page.kind == kind && page.id == id)
    }

    pub(super) fn releases_arrived(
        &mut self,
        id: &str,
        groups: &str,
        offset: u32,
        result: Result<Part<Album>, ApiError>,
    ) {
        let found = match result {
            Ok(found) => found,
            Err(error) => {
                log::warn!("an artist's releases could not be read: {error}");
                return;
            }
        };
        let Some(place) = RELEASES.iter().position(|(group, ..)| *group == groups) else {
            return;
        };
        let next = found.next_offset().filter(|next| *next < SHELF);
        // Spotify calls an EP a single; the player's own session knows.
        let singles: Vec<String> = found
            .items
            .iter()
            .filter(|album| album.is_single_release() && album.total_tracks != Some(1))
            .map(|album| Card::album(album).uri)
            .filter(|uri| !self.eps.contains_key(uri))
            .collect();
        let eps = &self.eps;
        let mut cards: Vec<Card> = found
            .items
            .iter()
            .map(Card::release)
            .map(|card| as_ep(card, eps))
            .collect();
        let (_, shelf_id, title) = RELEASES[place];
        let Some(page) = self
            .page
            .iter_mut()
            .chain(&mut self.recent)
            .find(|page| page.kind == Kind::Artist && page.id == id)
        else {
            return;
        };
        if let Some(at) = page.releases.iter().position(|shelf| shelf.id == shelf_id) {
            let old = std::mem::take(&mut page.releases[at].items);
            page.releases[at].items = if offset == 0 {
                // Read again: what is new comes first, the rest stays.
                unique(cards.drain(..).chain(old))
            } else {
                unique(old.into_iter().chain(cards))
            };
        } else if !cards.is_empty() {
            let order =
                |shelf: &Shelf| RELEASES.iter().position(|(_, known, _)| *known == shelf.id);
            page.releases.push(Shelf {
                id: shelf_id.to_string(),
                title: title.to_string(),
                items: unique(cards),
                more: (shelf_id != "appears_on")
                    .then(|| format!("spotify:artist:{id}:discography")),
            });
            page.releases.sort_by_key(order);
        }
        self.dirty.artist = true;
        if !singles.is_empty() {
            for uri in &singles {
                self.eps.insert(uri.clone(), false);
            }
            self.command(Command::AlbumTypes(singles));
        }
        if let Some(offset) = next {
            self.api(ApiRequest::ArtistAlbums {
                id: id.to_string(),
                groups: groups.to_string(),
                offset,
            });
        }
    }

    /// Whether a single is an EP.
    pub(super) fn album_type_arrived(&mut self, uri: String, ep: Result<bool, String>) {
        match ep {
            Ok(true) => {}
            Ok(false) => return,
            Err(_) => {
                self.eps.remove(&uri);
                return;
            }
        }
        self.eps.insert(uri.clone(), true);
        for page in self.page.iter_mut().chain(&mut self.recent) {
            if page.uri == uri {
                page.kind_label = Some("EP".to_string());
                self.dirty.page = true;
            }
            for card in page.releases.iter_mut().flat_map(|shelf| &mut shelf.items) {
                if card.uri == uri {
                    *card = as_ep(std::mem::take(card), &self.eps);
                    self.dirty.artist = true;
                }
            }
        }
    }

    /// An album page is headed "Single" until this knows better.
    pub(super) fn ask_album_type(&mut self, album: &Album) {
        let uri = Card::album(album).uri;
        match self.eps.get(&uri) {
            Some(true) => self.album_type_arrived(uri, Ok(true)),
            Some(false) => {}
            None if album.is_single_release() && album.total_tracks != Some(1) => {
                self.eps.insert(uri.clone(), false);
                self.command(Command::AlbumTypes(vec![uri]));
            }
            None => {}
        }
    }

    pub(super) fn related_arrived(&mut self, id: &str, result: Result<Vec<Artist>, ApiError>) {
        match result {
            Ok(artists) => {
                if let Some(page) = self.page_by_id(Kind::Artist, id) {
                    page.related = unique(artists.iter().map(Card::artist));
                    self.dirty.artist = true;
                }
            }
            Err(error) => log::info!("related artists could not be read: {error}"),
        }
    }

    pub(super) fn show_arrived(&mut self, id: &str, result: Result<Show, ApiError>) {
        let Some(page) = self.page_by_id(Kind::Show, id) else {
            return;
        };
        match result {
            Ok(show) => page.adopt_show(&show),
            Err(error) => page.error = Some(words(&error)),
        }
        self.dirty.page = true;
        // The episodes there already say which podcast they are from.
        self.dirty.rows = Rows::All;
        self.page_looks();
    }

    pub(super) fn episodes_arrived(
        &mut self,
        id: &str,
        offset: u32,
        result: Result<Part<Episode>, ApiError>,
        now: Instant,
    ) {
        let Some(page) = self.page_by_id(Kind::Show, id) else {
            return;
        };
        let generation = page.generation;
        match result {
            Ok(found) => {
                let (offset, total) = (offset as usize, found.total as usize);
                let finished = self.learn_episodes(&found.items);
                self.filled(generation, offset, found.items.len(), |page| {
                    for (uri, finished) in finished {
                        page.finish(&uri, finished);
                    }
                    page.fill_episodes(offset, total, &found.items)
                });
            }
            Err(error) => self.page_failed(generation, offset, &error, now),
        }
    }
}

fn as_ep(mut card: Card, eps: &HashMap<String, bool>) -> Card {
    if eps.get(&card.uri) == Some(&true)
        && let Some(rest) = card
            .subtitle
            .as_deref()
            .and_then(|s| s.strip_prefix("Single"))
    {
        card.subtitle = Some(format!("EP{rest}"));
    }
    card
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, opened};
    use super::*;

    const ARTIST: &str = "spotify:artist:x";

    fn album(id: &str, kind: &str) -> Album {
        Album {
            id: id.to_string(),
            name: id.to_uppercase(),
            album_type: Some(kind.to_string()),
            release_date: Some("2024-02-01".to_string()),
            ..Album::default()
        }
    }

    fn releases(state: &mut State, groups: &str, offset: u32, total: u32, ids: &[&str]) {
        let answer = ApiResponse::ArtistAlbums {
            id: "x".to_string(),
            groups: groups.to_string(),
            offset,
            result: Ok(Part {
                items: ids.iter().map(|id| album(id, groups)).collect(),
                offset,
                next: (offset + (ids.len() as u32) < total).then(|| "more".to_string()),
                limit: ids.len() as u32,
                total,
            }),
        };
        state.event(Event::Api(Box::new(answer)), Instant::now());
    }

    #[test]
    fn an_artists_releases_come_in_shelves() {
        let now = Instant::now();
        let mut state = opened(now);
        state.open(ARTIST, now);
        assert!(commands(&mut state).iter().any(|command| matches!(
            command,
            Command::PlayCounts { uri, .. } if uri == ARTIST
        )));
        releases(&mut state, "single", 0, 1, &["s"]);
        releases(&mut state, "album", 0, 4, &["a", "b"]);
        assert!(commands(&mut state).iter().any(|command| matches!(
            command,
            Command::Api(ApiRequest::ArtistAlbums { offset: 2, .. })
        )));
        releases(&mut state, "album", 2, 4, &["c", "d"]);
        releases(&mut state, "compilation", 0, 0, &[]);
        let shelves = |state: &State| -> Vec<(String, usize)> {
            let shelves = &state.page.as_ref().unwrap().releases;
            shelves
                .iter()
                .map(|shelf| (shelf.id.clone(), shelf.items.len()))
                .collect()
        };
        let expected = [("albums".to_string(), 4), ("singles".to_string(), 1)];
        assert_eq!(shelves(&state), expected);

        let ep = Event::AlbumType {
            uri: "spotify:album:s".to_string(),
            result: Ok(true),
        };
        state.event(ep, now);
        // Read again, nothing goes away meanwhile.
        releases(&mut state, "album", 0, 4, &["new", "a"]);
        releases(&mut state, "single", 0, 1, &["s"]);
        let page = state.page.as_ref().unwrap();
        assert_eq!(page.releases[0].items.len(), 5);
        assert_eq!(page.releases[0].items[0].title, "NEW");
        let single = &page.releases[1].items[0];
        assert_eq!(single.subtitle.as_deref(), Some("EP · 2024"));
    }

    #[test]
    fn following_shows_at_once_and_comes_undone() {
        let now = Instant::now();
        let mut state = opened(now);
        state.open(ARTIST, now);
        state.follow(ARTIST, true);
        let following = |state: &State| state.page.as_ref().unwrap().saved;
        assert_eq!(following(&state), Some(true));
        // Asked before the press.
        let late = ApiResponse::Contains {
            uris: vec![ARTIST.to_string()],
            result: Ok(vec![false]),
        };
        state.event(Event::Api(Box::new(late)), now);
        assert_eq!(following(&state), Some(true));
        let refused = ApiResponse::SavedChanged {
            uris: vec![ARTIST.to_string()],
            saved: true,
            result: Err(ApiError::RateLimited),
        };
        state.event(Event::Api(Box::new(refused)), now);
        assert_eq!(following(&state), Some(false));
        assert!(state.notice.is_some());
    }

    #[test]
    fn plays_and_listeners_come_together() {
        let now = Instant::now();
        let mut state = opened(now);
        state.open(ARTIST, now);
        let generation = state.page.as_ref().unwrap().generation;
        let counts = [
            (ARTIST.to_string(), 1_000),
            ("spotify:track:a".to_string(), 7),
        ];
        let answer = Event::PlayCounts {
            uri: ARTIST.to_string(),
            generation,
            result: Ok(PageMetadata {
                play_counts: counts.into_iter().collect(),
                ..PageMetadata::default()
            }),
        };
        state.event(answer, now);
        let page = state.page.as_ref().unwrap();
        assert_eq!(page.listeners, Some(1_000));
        assert_eq!(page.plays["spotify:track:a"], 7);
    }

    #[test]
    fn a_podcast_has_its_episodes_as_rows() {
        let now = Instant::now();
        let mut state = opened(now);
        state.open("spotify:show:p", now);
        assert!(commands(&mut state).iter().any(|command| matches!(
            command,
            Command::Api(ApiRequest::ShowEpisodes { offset: 0, .. })
        )));
        let show = ApiResponse::Show {
            id: "p".to_string(),
            result: Ok(Show {
                id: "p".to_string(),
                name: "Pod".to_string(),
                ..Show::default()
            }),
        };
        state.event(Event::Api(Box::new(show)), now);
        let episodes = ApiResponse::ShowEpisodes {
            id: "p".to_string(),
            offset: 0,
            result: Ok(Part {
                items: vec![Episode {
                    id: "e".to_string(),
                    uri: "spotify:episode:e".to_string(),
                    name: "E".to_string(),
                    ..Episode::default()
                }],
                total: 1,
                ..Part::default()
            }),
        };
        state.event(Event::Api(Box::new(episodes)), now);
        let page = state.page.as_ref().unwrap();
        assert_eq!(page.title, "Pod");
        assert_eq!(page.song(0).unwrap().artists, "Pod");
    }
}
