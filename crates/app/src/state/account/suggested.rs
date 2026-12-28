//! Songs that would suit a playlist of the listener's, under its own.

use super::*;

#[derive(Default)]
pub(super) struct Suggested {
    /// The playlist they are for.
    uri: String,
    songs: Vec<Song>,
    /// All that were offered, so that others come next.
    offered: Vec<String>,
    asked: Option<u64>,
    /// The listener asked for others.
    pressed: bool,
}

impl Suggested {
    /// Nothing came for that playlist: the next visit may ask again.
    pub fn page_left(&mut self) {
        if self.songs.is_empty() && self.asked.is_none() {
            *self = Self::default();
        }
    }
}

pub struct Offer<'a> {
    pub uri: &'a str,
    pub loading: bool,
    pub songs: &'a [Song],
}

impl State {
    /// The open page, when it is a playlist of the listener's own.
    pub(super) fn own_playlist(&self) -> Option<&Page> {
        self.page
            .as_ref()
            .filter(|page| page.kind == Kind::Playlist && self.is_mine(page))
    }

    pub fn suggested(&self) -> Option<Offer<'_>> {
        let offer = &self.account.suggested;
        let page = self.own_playlist()?;
        let there = !offer.songs.is_empty() || offer.asked.is_some();
        (page.uri == offer.uri && there).then_some(Offer {
            uri: &offer.uri,
            loading: offer.asked.is_some(),
            songs: &offer.songs,
        })
    }

    pub(in crate::state) fn suggested_songs(&self) -> impl Iterator<Item = &Song> {
        self.account.suggested.songs.iter()
    }

    pub(in crate::state) fn suggested_like_changed(&mut self, uri: &str) {
        if self.suggested_songs().any(|song| song.uri == uri) {
            self.redraw(Key::Suggested);
        }
    }

    pub fn suggested_shown(&mut self) {
        let Some(uri) = self.own_playlist().map(|page| page.uri.clone()) else {
            return;
        };
        if self.engine_ready && self.account.suggested.uri != uri {
            self.account.suggested = Suggested {
                uri,
                ..Suggested::default()
            };
            self.ask_suggested();
        }
    }

    pub fn suggested_refresh(&mut self) {
        if self.suggested().is_some_and(|offer| !offer.loading) {
            self.account.suggested.pressed = true;
            self.ask_suggested();
        }
    }

    fn ask_suggested(&mut self) {
        let offer = &self.account.suggested;
        let ask = Ask::Suggested {
            playlist: offer.uri.clone(),
            skip: offer.offered.clone(),
        };
        self.account.suggested.asked = Some(self.ask(ask));
        self.redraw(Key::Suggested);
    }

    pub(super) fn suggested_arrived(
        &mut self,
        id: u64,
        playlist: &str,
        result: Result<Answer, Problem>,
    ) {
        if self.account.suggested.asked != Some(id) {
            return;
        }
        let page = self
            .page
            .iter()
            .chain(&self.recent)
            .find(|page| page.uri == playlist);
        let offer = &mut self.account.suggested;
        offer.asked = None;
        let pressed = std::mem::take(&mut offer.pressed);
        let mut songs = Vec::new();
        if let Ok(Answer::Suggested(tracks)) = &result {
            for song in tracks.iter().map(Song::from_track) {
                let there = page.is_some_and(|page| page.positions_of(&song.uri).next().is_some());
                if song.playable && !there && !offer.offered.contains(&song.uri) {
                    offer.offered.push(song.uri.clone());
                    songs.push(song);
                }
            }
        }
        // The old ones stay when no others came.
        if !songs.is_empty() {
            offer.songs = songs;
            self.ask_liked();
        } else if pressed {
            let problem = result.err().unwrap_or_default();
            self.refused(&problem, "Spotify has no other songs right now");
        }
        self.redraw(Key::Suggested);
    }

    pub fn suggested_add(&mut self, uri: &str) {
        let Some(offer) = self.suggested() else {
            return;
        };
        let Some(at) = offer.songs.iter().position(|song| song.uri == uri) else {
            return;
        };
        let playlist = offer.uri.to_string();
        self.playlist_add(&[playlist], &[uri.to_string()], None);
        let offer = &mut self.account.suggested;
        offer.songs.remove(at);
        if offer.songs.is_empty() && offer.asked.is_none() {
            self.ask_suggested();
        }
        self.redraw(Key::Suggested);
    }
}

#[cfg(test)]
mod tests {
    use spotium_engine::api::models::Track;

    use super::super::tests::*;
    use super::*;

    fn tracks(names: &[&str]) -> Answer {
        Answer::Suggested(
            names
                .iter()
                .map(|name| Track {
                    uri: format!("spotify:track:{name}"),
                    name: name.to_string(),
                    ..Track::default()
                })
                .collect(),
        )
    }

    fn names(state: &State) -> Vec<&str> {
        let offer = state.suggested().unwrap();
        offer.songs.iter().map(|song| song.name.as_str()).collect()
    }

    fn sent(state: &mut State) -> (u64, Vec<String>) {
        match asked(state).remove(0) {
            (id, Ask::Suggested { skip, .. }) => (id, skip),
            (_, ask) => panic!("asked {ask:?}"),
        }
    }

    #[test]
    fn songs_are_offered_under_the_listeners_own_playlist() {
        let now = Instant::now();
        let mut state = opened(now);
        state.suggested_shown();
        assert!(asked(&mut state).is_empty(), "somebody else's");
        let mut state = mine(now);
        assert!(state.suggested().is_none());
        state.suggested_shown();
        state.suggested_shown();
        let (id, _) = sent(&mut state);
        assert!(state.suggested().unwrap().loading);
        // `a` is in the playlist already.
        answer(&mut state, id, Ok(tracks(&["a", "x", "y"])), now);
        assert_eq!(names(&state), ["x", "y"]);
        state.suggested_refresh();
        let (id, skip) = sent(&mut state);
        assert_eq!(skip, ["spotify:track:x", "spotify:track:y"]);
        assert_eq!(names(&state), ["x", "y"], "until others are here");
        answer(&mut state, id, Err(problem()), now);
        assert_eq!(names(&state), ["x", "y"]);
        assert!(failed(&state));
    }

    #[test]
    fn a_song_taken_goes_from_the_offer_into_the_playlist() {
        let now = Instant::now();
        let mut state = mine(now);
        state.suggested_shown();
        let (id, _) = sent(&mut state);
        answer(&mut state, id, Ok(tracks(&["x"])), now);
        commands(&mut state);
        state.suggested_add("spotify:track:x");
        let page = state.page.as_ref().unwrap();
        assert_eq!(page.song(4).unwrap().name, "x");
        let out = commands(&mut state);
        assert!(matches!(
            &out[0],
            Command::Api(ApiRequest::AddToPlaylist { uris, .. }) if uris == &["spotify:track:x"]
        ));
        assert!(matches!(&out[1], Command::ListChanged(_)));
        assert!(matches!(
            &out[2],
            Command::Account {
                ask: Ask::Suggested { .. },
                ..
            }
        ));
    }

    #[test]
    fn nothing_shows_when_nothing_came_and_a_later_visit_asks_again() {
        let now = Instant::now();
        let mut state = mine(now);
        state.suggested_shown();
        let (id, _) = sent(&mut state);
        answer(&mut state, id, Err(problem()), now);
        assert!(state.suggested().is_none());
        assert!(!failed(&state));
        state.suggested_shown();
        assert!(asked(&mut state).is_empty());
        state.open(nav::HOME, now);
        state.go(-1, now);
        commands(&mut state);
        state.suggested_shown();
        sent(&mut state);
    }
}
