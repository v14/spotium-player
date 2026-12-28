//! Asking before a playlist gets a song it already has.

use std::collections::VecDeque;

use spotium_engine::api::models::{PlayableItem, Track};

use super::*;

/// What was meant to go in a playlist.
struct Wish {
    id: String,
    name: String,
    uris: Vec<String>,
    /// The row they go in front of, instead of last.
    before: Option<String>,
    press: u64,
}

/// One press that adds to some playlists, which makes one notice.
#[derive(Default)]
struct Press {
    /// Playlists nobody knows yet whether they have the songs.
    unknown: usize,
    added: Vec<String>,
}

pub struct Question {
    pub uri: String,
    pub name: String,
    pub total: usize,
    /// The addresses of the songs that are in it already, and their names as
    /// far as they are known.
    pub have: Vec<String>,
    pub songs: Vec<String>,
    wish: Wish,
}

#[derive(Default)]
pub struct Duplicates {
    /// Being looked for by Spotify.
    checking: Vec<Wish>,
    questions: VecDeque<Question>,
    presses: HashMap<u64, Press>,
    last_press: u64,
}

impl State {
    /// The question on screen.
    pub fn duplicate(&self) -> Option<&Question> {
        self.duplicates.questions.front()
    }

    /// A press that may add to several playlists. It goes on once for itself.
    pub(super) fn adding_begins(&mut self) -> u64 {
        self.duplicates.last_press += 1;
        let press = self.duplicates.last_press;
        let begun = Press {
            unknown: 1,
            ..Press::default()
        };
        self.duplicates.presses.insert(press, begun);
        press
    }

    /// The songs went in a playlist, or something is asked about it first.
    /// The last one says where they are.
    pub(super) fn adding_goes_on(&mut self, press: u64, added: Option<String>) {
        let Some(begun) = self.duplicates.presses.get_mut(&press) else {
            return;
        };
        begun.unknown = begun.unknown.saturating_sub(1);
        begun.added.extend(added);
        if begun.unknown > 0 {
            return;
        }
        let begun = self.duplicates.presses.remove(&press).unwrap_or_default();
        match begun.added.as_slice() {
            [] => {}
            [name] => self.say(format!("Added to {name}"), false),
            names => self.say(format!("Added to {} playlists", names.len()), false),
        }
    }

    /// Adds the songs, or asks first when one of them is there already.
    pub(super) fn add_unless_there(
        &mut self,
        id: &str,
        name: &str,
        uris: Vec<String>,
        before: Option<&str>,
        press: u64,
    ) {
        let wish = Wish {
            id: id.to_string(),
            name: name.to_string(),
            uris,
            before: before.map(str::to_string),
            press,
        };
        // Pressed twice, it is still one wish.
        let same = |other: &Wish| other.id == wish.id && other.uris == wish.uris;
        let asked = self.duplicates.questions.iter().map(|asked| &asked.wish);
        if self.duplicates.checking.iter().chain(asked).any(same) {
            return;
        }
        if let Some(begun) = self.duplicates.presses.get_mut(&press) {
            begun.unknown += 1;
        }
        if let Some(page) = self.kept_page(id).filter(|page| page.whole()) {
            let uris = wish.uris.iter();
            let have = uris.filter(|uri| page.positions_of(uri).next().is_some());
            let have = have.cloned().collect();
            self.add_or_ask(wish, have);
            return;
        }
        let song = |uri: &String| {
            PlayableItem::Track(Track {
                uri: uri.clone(),
                ..Track::default()
            })
        };
        self.api(ApiRequest::CheckPlaylistDuplicates {
            playlist_id: wish.id.clone(),
            playlist_name: wish.name.clone(),
            items: wish.uris.iter().map(song).collect(),
            position: None,
        });
        self.duplicates.checking.push(wish);
    }

    pub(super) fn duplicates_checked(
        &mut self,
        id: &str,
        items: &[PlayableItem],
        result: Result<Vec<String>, ApiError>,
    ) {
        let asked = |wish: &Wish| {
            let uris = wish.uris.iter().map(String::as_str);
            wish.id == id && uris.eq(items.iter().map(PlayableItem::uri))
        };
        let Some(at) = self.duplicates.checking.iter().position(asked) else {
            return;
        };
        let wish = self.duplicates.checking.remove(at);
        // Not knowing is no reason to keep the listener from adding.
        let have = result.unwrap_or_else(|error| {
            log::warn!("a playlist could not be searched for songs it has: {error}");
            Vec::new()
        });
        self.add_or_ask(wish, have);
    }

    fn add_or_ask(&mut self, wish: Wish, mut have: Vec<String>) {
        // Neither the page nor Spotify may know of what was just added.
        let uris = wish.uris.iter();
        let coming = uris.filter(|uri| !have.contains(uri) && self.is_coming(&wish.id, uri));
        let coming: Vec<String> = coming.cloned().collect();
        have.extend(coming);
        if have.is_empty() {
            self.add_wish(&wish, &wish.uris);
            self.adding_goes_on(wish.press, Some(wish.name));
            return;
        }
        self.adding_goes_on(wish.press, None);
        let names = have.iter().filter_map(|uri| self.known_song(uri));
        let songs = names.map(|song| song.name).filter(|name| !name.is_empty());
        self.duplicates.questions.push_back(Question {
            uri: format!("spotify:playlist:{}", wish.id),
            name: wish.name.clone(),
            total: wish.uris.len(),
            songs: songs.collect(),
            have,
            wish,
        });
        self.dirty.duplicate = true;
    }

    /// `all`, `new` or `none`.
    pub fn duplicate_answer(&mut self, add: &str) {
        let Some(question) = self.duplicates.questions.pop_front() else {
            return;
        };
        self.dirty.duplicate = true;
        let wish = &question.wish;
        let uris: Vec<String> = match add {
            "all" => wish.uris.clone(),
            "new" => {
                let new = wish.uris.iter().filter(|uri| !question.have.contains(uri));
                new.cloned().collect()
            }
            _ => Vec::new(),
        };
        if !uris.is_empty() {
            self.add_wish(wish, &uris);
            self.say(format!("Added to {}", wish.name), false);
        }
    }

    fn add_wish(&mut self, wish: &Wish, uris: &[String]) {
        self.add_songs(&wish.id, &wish.name, uris, false, wish.before.as_deref());
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn uris(names: &[&str]) -> Vec<String> {
        let uri = |name: &&str| format!("spotify:track:{name}");
        names.iter().map(uri).collect()
    }

    fn add(state: &mut State, playlist: &str, songs: &[String]) {
        state.playlist_add(&[playlist.to_string()], songs, None);
    }

    /// What was sent to playlists: the songs added, and the looks for them.
    fn sent(state: &mut State) -> (Vec<Vec<String>>, usize) {
        let (mut added, mut checks) = (Vec::new(), 0);
        for command in commands(state) {
            match command {
                Command::Api(ApiRequest::AddToPlaylist { uris, .. }) => added.push(uris),
                Command::Api(ApiRequest::CheckPlaylistDuplicates { .. }) => checks += 1,
                _ => {}
            }
        }
        (added, checks)
    }

    fn checked(state: &mut State, id: &str, names: &[&str], have: Result<Vec<String>, ApiError>) {
        let item = |uri: String| {
            PlayableItem::Track(Track {
                uri,
                ..Track::default()
            })
        };
        let answer = ApiResponse::PlaylistDuplicatesChecked {
            playlist_id: id.to_string(),
            playlist_name: String::new(),
            items: uris(names).into_iter().map(item).collect(),
            position: None,
            result: have,
        };
        state.event(Event::Api(Box::new(answer)), Instant::now());
    }

    #[test]
    fn a_song_the_playlist_has_is_added_only_after_a_yes() {
        let mut state = opened(Instant::now());
        add(&mut state, LIST_URI, &uris(&["b", "x"]));
        assert_eq!(sent(&mut state), (vec![], 0));
        let question = state.duplicate().unwrap();
        assert_eq!((question.have.len(), question.total), (1, 2));
        assert_eq!(question.songs, ["b"]);
        assert!(state.dirty.duplicate && state.notice.is_none());

        state.duplicate_answer("none");
        assert!(state.duplicate().is_none());
        assert_eq!(sent(&mut state), (vec![], 0));

        add(&mut state, LIST_URI, &uris(&["b", "x"]));
        state.duplicate_answer("new");
        assert_eq!(sent(&mut state).0, [uris(&["x"])]);
        assert!(state.notice.is_some());
    }

    #[test]
    fn a_song_added_anyway_is_there_twice() {
        let mut state = opened(Instant::now());
        add(&mut state, LIST_URI, &uris(&["b"]));
        state.duplicate_answer("all");
        assert_eq!(sent(&mut state).0, [uris(&["b"])]);
        let page = state.page.as_ref().unwrap();
        assert_eq!(page.positions_of("spotify:track:b").count(), 2);
    }

    #[test]
    fn spotify_looks_through_a_playlist_that_was_not_read() {
        let mut state = opened(Instant::now());
        let other = "spotify:playlist:other";
        add(&mut state, other, &uris(&["a"]));
        add(&mut state, other, &uris(&["a"]));
        assert_eq!(sent(&mut state), (vec![], 1), "a double click is one press");
        checked(&mut state, "other", &["a"], Ok(uris(&["a"])));
        assert_eq!(state.duplicate().unwrap().songs, ["a"]);
        // Another one asked meanwhile waits for its turn.
        add(&mut state, other, &uris(&["b"]));
        checked(&mut state, "other", &["b"], Ok(uris(&["b"])));
        assert_eq!(state.duplicate().unwrap().songs, ["a"]);
        state.duplicate_answer("none");
        assert_eq!(state.duplicate().unwrap().songs, ["b"]);
        state.duplicate_answer("none");
        sent(&mut state);

        // None there, or no answer: it goes in.
        add(&mut state, other, &uris(&["c"]));
        checked(&mut state, "other", &["c"], Ok(Vec::new()));
        assert_eq!(sent(&mut state).0, [uris(&["c"])]);
        add(&mut state, other, &uris(&["d"]));
        state.sign_out();
        checked(&mut state, "other", &["d"], Err(ApiError::RateLimited));
        assert!(sent(&mut state).0.is_empty(), "not for the next account");
    }

    #[test]
    fn a_look_that_fails_does_not_keep_the_song_out() {
        let mut state = opened(Instant::now());
        add(&mut state, "spotify:playlist:other", &uris(&["d"]));
        checked(&mut state, "other", &["d"], Err(ApiError::RateLimited));
        assert_eq!(sent(&mut state).0, [uris(&["d"])]);
    }
}
