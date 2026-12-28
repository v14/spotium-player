//! Songs the listener hid in the playlists Spotify makes for them.

use std::collections::HashSet;

use super::*;

/// A press Spotify has not answered for.
struct Press {
    playlist: String,
    song: String,
    /// What Spotify has as far as it is known, and what the last press said.
    before: bool,
    wanted: bool,
}

#[derive(Default)]
pub struct Hidden {
    songs: HashMap<String, HashSet<String>>,
    pressed: Vec<Press>,
    /// The answer that counts; older ones came too late.
    generation: u64,
    reading: bool,
    read: bool,
}

impl State {
    /// Whether songs can be hidden in the page: Spotify only takes that for
    /// the playlists it makes itself, and only from the player.
    pub fn can_hide(&self, page: &Page) -> bool {
        self.engine_ready
            && page.kind == Kind::Playlist
            && page.owner_id.as_deref() == Some("spotify")
    }

    pub fn is_hidden_in(&self, playlist: &str, song: &str) -> bool {
        let songs = self.hidden.songs.get(playlist);
        songs.is_some_and(|songs| songs.contains(song))
    }

    /// Whether any song of the page is hidden in it.
    pub(super) fn hides_some(&self, page: &Page) -> bool {
        let songs = self.hidden.songs.get(&page.uri);
        songs.is_some_and(|songs| {
            songs
                .iter()
                .any(|uri| page.positions_of(uri).next().is_some())
        })
    }

    /// Whether the song plays when its page does.
    pub(super) fn plays_in(&self, page: &Page, song: &Song) -> bool {
        song.playable && !self.is_only_here(&song.uri) && !self.is_hidden_in(&page.uri, &song.uri)
    }

    /// Asks which songs are hidden, unless that is known.
    pub(super) fn read_hidden(&mut self) {
        if !self.engine_ready || self.hidden.read || self.hidden.reading {
            return;
        }
        let generation = self.next_generation();
        self.hidden.generation = generation;
        self.hidden.reading = true;
        self.api(ApiRequest::HiddenSongs { generation });
    }

    pub(super) fn hidden_arrived(
        &mut self,
        generation: u64,
        result: Result<Vec<(String, String)>, ApiError>,
    ) {
        if generation != self.hidden.generation {
            return;
        }
        self.hidden.reading = false;
        let found = match result {
            Ok(found) => found,
            Err(error) => {
                log::warn!("the hidden songs could not be read: {error}");
                return;
            }
        };
        self.hidden.read = true;
        self.hidden.songs.clear();
        for (playlist, song) in found {
            self.hidden.songs.entry(playlist).or_default().insert(song);
        }
        // The answer may be from before a press.
        for press in std::mem::take(&mut self.hidden.pressed) {
            self.mark_hidden(&press.playlist, &press.song, press.wanted);
            self.hidden.pressed.push(press);
        }
        self.dirty.rows = Rows::All;
    }

    fn mark_hidden(&mut self, playlist: &str, song: &str, on: bool) {
        let songs = self.hidden.songs.entry(playlist.to_string()).or_default();
        if on {
            songs.insert(song.to_string());
        } else {
            songs.remove(song);
        }
        if let Some(page) = self.page.as_ref().filter(|page| page.uri == playlist) {
            self.dirty.rows.add(page.positions_of(song));
        }
    }

    /// Hides a song of the open page, or shows it again.
    pub fn song_hide(&mut self, song: &str, on: bool) {
        let Some(page) = &self.page else { return };
        let here = page.positions_of(song).next().is_some();
        if !here || !self.can_hide(page) || self.is_hidden_in(&page.uri, song) == on {
            return;
        }
        let playlist = page.uri.clone();
        self.mark_hidden(&playlist, song, on);
        let same = |press: &&mut Press| press.playlist == playlist && press.song == song;
        // One at a time for a song: the last press goes out once Spotify has
        // answered for the one before.
        if let Some(press) = self.hidden.pressed.iter_mut().find(same) {
            press.wanted = on;
            return;
        }
        self.hidden.pressed.push(Press {
            playlist: playlist.clone(),
            song: song.to_string(),
            before: !on,
            wanted: on,
        });
        self.send_hidden(playlist, song.to_string(), on);
    }

    fn send_hidden(&mut self, playlist_uri: String, track_uri: String, hidden: bool) {
        self.api(ApiRequest::SetHiddenInPlaylist {
            playlist_uri,
            track_uri,
            hidden,
        });
    }

    pub(super) fn hidden_answered(
        &mut self,
        playlist: String,
        song: String,
        on: bool,
        result: Result<(), ApiError>,
    ) {
        let same = |press: &Press| press.playlist == playlist && press.song == song;
        let Some(at) = self.hidden.pressed.iter().position(same) else {
            return;
        };
        let mut press = self.hidden.pressed.remove(at);
        match result {
            Ok(()) => press.before = on,
            Err(error) if press.wanted == on => {
                self.mark_hidden(&playlist, &song, press.before);
                let what = if on { "hidden" } else { "shown again" };
                let why = words(&error);
                self.say(format!("The song could not be {what}. {why}"), true);
                return;
            }
            Err(_) => {}
        }
        if press.wanted != press.before {
            let wanted = press.wanted;
            self.hidden.pressed.push(press);
            self.send_hidden(playlist, song, wanted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn uri(name: &str) -> String {
        format!("spotify:track:{name}")
    }

    /// A playlist by Spotify with the songs a, b, c and d.
    fn mix(now: Instant) -> State {
        let mut state = opened(now);
        state.page.as_mut().unwrap().owner_id = Some("spotify".to_string());
        state
    }

    fn sent(state: &mut State) -> Vec<(String, bool)> {
        let commands = commands(state).into_iter();
        let hides = commands.filter_map(|command| match command {
            Command::Api(ApiRequest::SetHiddenInPlaylist {
                track_uri, hidden, ..
            }) => Some((track_uri, hidden)),
            _ => None,
        });
        hides.collect()
    }

    fn answered(state: &mut State, name: &str, hidden: bool, ok: bool) {
        let result = if ok {
            Ok(())
        } else {
            Err(ApiError::Status {
                status: 500,
                message: String::new(),
            })
        };
        let answer = ApiResponse::HiddenInPlaylistSet {
            playlist_uri: LIST_URI.to_string(),
            track_uri: uri(name),
            hidden,
            result,
        };
        state.event(Event::Api(Box::new(answer)), Instant::now());
    }

    fn hidden(state: &State, name: &str) -> bool {
        state.is_hidden_in(LIST_URI, &uri(name))
    }

    #[test]
    fn a_song_is_hidden_at_once_and_comes_back_when_spotify_refuses() {
        let mut state = mix(Instant::now());
        state.song_hide(&uri("b"), true);
        assert!(hidden(&state, "b"));
        assert_eq!(state.dirty.rows, Rows::Some([1].into()));
        assert_eq!(sent(&mut state), [(uri("b"), true)]);
        answered(&mut state, "b", true, false);
        assert!(!hidden(&state, "b"));
        assert!(state.notice.as_ref().unwrap().error);
        assert!(
            sent(&mut state).is_empty(),
            "it is not sent again by itself"
        );
    }

    #[test]
    fn the_last_press_counts() {
        let mut state = mix(Instant::now());
        state.song_hide(&uri("b"), true);
        state.song_hide(&uri("b"), false);
        assert!(!hidden(&state, "b"));
        assert_eq!(sent(&mut state), [(uri("b"), true)], "one at a time");
        answered(&mut state, "b", true, true);
        assert!(!hidden(&state, "b"));
        assert_eq!(sent(&mut state), [(uri("b"), false)]);
        answered(&mut state, "b", false, true);
        assert!(sent(&mut state).is_empty());
        assert!(!hidden(&state, "b"));
    }

    #[test]
    fn only_playlists_by_spotify_hide_songs() {
        let mut state = opened(Instant::now());
        state.song_hide(&uri("b"), true);
        assert!(!hidden(&state, "b"));
        assert!(sent(&mut state).is_empty());
    }

    #[test]
    fn an_older_answer_does_not_undo_a_press() {
        let now = Instant::now();
        let mut state = connected(now);
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        let asked = commands(&mut state)
            .into_iter()
            .find_map(|command| match command {
                Command::Api(ApiRequest::HiddenSongs { generation }) => Some(generation),
                _ => None,
            });
        let generation = asked.expect("asked once the player is there");
        state.page = mix(now).page;
        state.song_hide(&uri("b"), true);
        let answer = ApiResponse::HiddenSongs {
            generation,
            result: Ok(vec![(LIST_URI.to_string(), uri("d"))]),
        };
        state.event(Event::Api(Box::new(answer)), now);
        assert!(hidden(&state, "b"));
        assert!(hidden(&state, "d"));
        assert_eq!(state.dirty.rows, Rows::All);
    }

    #[test]
    fn a_hidden_song_is_not_played() {
        let now = Instant::now();
        let mut state = mix(now);
        state.settings.shuffle = false;
        state.player.set_shuffle(false, now);
        state.song_hide(&uri("a"), true);
        state.song_hide(&uri("c"), true);
        commands(&mut state);
        state.play_page(None, now);
        let load = commands(&mut state)
            .into_iter()
            .find_map(|command| match command {
                Command::Player(PlayerCommand::Load(load)) => Some(load),
                _ => None,
            })
            .expect("it plays");
        assert_eq!(load.context_uri, None, "Spotify would play them");
        assert_eq!(load.uris, [uri("b"), uri("d")]);
        assert_eq!(load.offset_index, Some(0));
        assert_eq!(state.player.song.as_ref().unwrap().uri, uri("b"));

        let row = state.page.as_ref().unwrap().row_id(2);
        state.play_row(&row, now);
        assert_eq!(state.player.song.as_ref().unwrap().uri, uri("b"));
        assert!(state.notice.as_ref().unwrap().error);
    }
}
