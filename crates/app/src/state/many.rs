//! One action on several songs: named by their addresses, or by the rows of
//! the open page, which may have to be read first. And which playlists have
//! some songs already.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use super::*;

/// The songs an action is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Songs {
    Named(Vec<String>),
    /// Rows of the open page.
    Rows(Vec<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Like(bool),
    Play,
    Queue {
        next: bool,
    },
    Add {
        playlists: Vec<String>,
        before: Option<String>,
    },
    Remove,
    /// Says which playlists have them.
    Hold,
}

/// An action whose songs are being read.
struct Waiting {
    page: String,
    rows: Vec<String>,
    act: Act,
}

#[derive(Default)]
pub(super) struct Many {
    waiting: Vec<Waiting>,
    /// The songs whose playlists the interface shows.
    held: Option<Vec<String>>,
    /// What the disk said about those, by playlist.
    on_disk: HashMap<String, HashSet<String>>,
    /// Songs added since the app started, which the disk may not know of.
    added: HashMap<String, HashSet<String>>,
}

/// What has become of the rows of an action.
enum Read {
    Songs(Vec<String>),
    NotYet,
    Never,
}

impl State {
    pub fn with_songs(&mut self, songs: Songs, act: Act, now: Instant) {
        match songs {
            Songs::Named(uris) => self.act(act, None, &uris, now),
            Songs::Rows(rows) => {
                let Some(page) = &mut self.page else { return };
                page.try_again();
                let page = page.uri.clone();
                self.many.waiting.push(Waiting { page, rows, act });
                self.waiting_reads(now);
            }
        }
    }

    /// Does what waited for songs that have arrived, and asks for the others.
    pub(super) fn waiting_reads(&mut self, now: Instant) {
        if self.many.waiting.is_empty() {
            return;
        }
        for wait in std::mem::take(&mut self.many.waiting) {
            match self.rows_read(&wait) {
                Read::Songs(uris) => {
                    let rows = Some((wait.page.as_str(), wait.rows.as_slice()));
                    self.act(wait.act, rows, &uris, now);
                }
                Read::NotYet => self.many.waiting.push(wait),
                Read::Never if wait.act == Act::Hold => {}
                Read::Never => {
                    self.say("The songs could not be read. Nothing was changed", true);
                }
            }
        }
    }

    fn rows_read(&mut self, wait: &Waiting) -> Read {
        let open = self.page.as_ref().is_some_and(|page| page.uri == wait.page);
        let mut pages = self.page.iter_mut().chain(&mut self.recent);
        let Some(page) = pages.find(|page| page.uri == wait.page) else {
            return Read::Never;
        };
        let positions = page.positions(&wait.rows);
        if !page.need(&positions) {
            let songs = positions.iter().filter_map(|&at| page.song(at));
            return Read::Songs(songs.map(|song| song.uri.clone()).collect());
        }
        // Only the open page is asked for again after a failure.
        if page.gave_up() || (!open && page.retry_at.is_some()) {
            return Read::Never;
        }
        let asked = page.wanted_most();
        let (id, kind, generation) = (page.id.clone(), page.kind, page.generation);
        for offset in asked {
            self.read_part(kind, &id, offset as u32, generation);
        }
        Read::NotYet
    }

    fn act(&mut self, act: Act, rows: Option<(&str, &[String])>, uris: &[String], now: Instant) {
        match act {
            Act::Like(on) => self.like_all(uris, on),
            Act::Play => self.play_songs(uris, rows.map(|(page, _)| page), now),
            Act::Queue { next } => self.enqueue(uris, next, now),
            Act::Add { playlists, before } => {
                self.playlist_add(&playlists, uris, before.as_deref());
            }
            Act::Remove => {
                if let Some((page, rows)) = rows
                    && let Some(id) = uri_id(page)
                {
                    self.remove_rows(id, rows);
                }
            }
            Act::Hold => self.hold(uris),
        }
    }

    pub(super) fn like_all(&mut self, uris: &[String], on: bool) {
        let mut seen = HashSet::new();
        let changed: Vec<String> = uris
            .iter()
            .filter(|uri| uri_kind(uri) == Some("track"))
            // A song nobody asked Spotify about may be liked.
            .filter(|uri| self.liked.get(*uri).copied() != Some(on))
            .filter(|uri| seen.insert(uri.as_str()))
            .cloned()
            .collect();
        for uri in &changed {
            self.liking.insert(uri.clone(), !on);
            self.liked.insert(uri.clone(), on);
        }
        self.likes_changed(&changed);
        for uris in changed.chunks(CONTAINS) {
            self.api(ApiRequest::SetSaved {
                uris: uris.to_vec(),
                saved: on,
            });
        }
        if changed.is_empty() {
            return;
        }
        // Liked Songs is another list now, wherever it was read.
        self.list_changed(LIKED);
        self.recent.retain(|page| page.kind != Kind::Liked);
        if !on {
            self.unliked(&changed);
        }
    }

    /// Shows everywhere that these are liked now, or not any more.
    pub(super) fn likes_changed(&mut self, uris: &[String]) {
        if let [uri] = uris {
            self.like_changed(uri);
            return;
        }
        let songs: HashSet<&str> = uris.iter().map(String::as_str).collect();
        let is = |song: &Song| songs.contains(song.uri.as_str());
        if let Some(page) = &self.page {
            let rows = (0..page.total()).filter(|&at| page.song(at).is_some_and(is));
            self.dirty.rows.add(rows);
        }
        self.dirty.player |= self.player.song.as_ref().is_some_and(is);
        self.dirty.search |= self.search.songs.iter().any(is);
        self.dirty.pages.place |= self.pages.songs().any(is);
        self.dirty.queue |= self.player.queue.iter().any(|next| is(&next.song));
        for uri in uris {
            self.suggested_like_changed(uri);
        }
        self.redraw(super::account::Key::Heard);
        self.liked_place_changed();
    }

    /// Plays these songs and nothing else. The ones hidden in the page they
    /// were picked from stay silent.
    fn play_songs(&mut self, uris: &[String], page: Option<&str>, now: Instant) {
        let playable = |uri: &&String| is_song(uri);
        let songs = uris.iter().filter(playable).map(|uri| {
            self.known_song(uri).unwrap_or_else(|| Song {
                uri: uri.clone(),
                playable: true,
                ..Song::default()
            })
        });
        let songs: Vec<Song> = songs
            .filter(|song| {
                song.playable
                    && !self.is_only_here(&song.uri)
                    && !page.is_some_and(|page| self.is_hidden_in(page, &song.uri))
            })
            .collect();
        if songs.is_empty() {
            if !uris.is_empty() {
                self.say("Spotify can't play these songs here", true);
            }
            return;
        }
        self.leave_repeat_one(None, now);
        self.play_these(songs, None, now);
    }

    // Which playlists have them

    /// Nothing to add any more: `holding` goes.
    pub fn hold_nothing(&mut self) {
        self.many.waiting.retain(|wait| wait.act != Act::Hold);
        self.dirty.holding |= self.many.held.take().is_some();
        self.many.on_disk.clear();
    }

    fn hold(&mut self, uris: &[String]) {
        self.many.on_disk.clear();
        self.many.held = Some(uris.to_vec());
        self.dirty.holding = true;
        let ids: Vec<String> = self
            .library
            .playlists
            .iter()
            .filter(|playlist| self.may_edit(&playlist.uri, playlist.owner.id.as_deref()))
            .map(|playlist| playlist.id.clone())
            .collect();
        if !ids.is_empty() && !uris.is_empty() {
            let uris = uris.to_vec();
            self.command(Command::PlaylistsHolding { ids, uris });
        }
    }

    pub(super) fn held_on_disk(&mut self, uris: &[String], found: Vec<(String, Vec<String>)>) {
        if self.many.held.as_deref() == Some(uris) {
            let found = found.into_iter();
            self.many.on_disk = found
                .map(|(id, there)| (id, there.into_iter().collect()))
                .collect();
            self.dirty.holding = true;
        }
    }

    /// A playlist was given songs, or did not get them after all.
    pub(super) fn holds(&mut self, id: &str, uris: &[String], added: bool) {
        let there = self.many.added.entry(id.to_string()).or_default();
        for uri in uris {
            if added {
                there.insert(uri.clone());
            } else {
                there.remove(uri);
            }
        }
        self.dirty.holding |= self.holding_shown();
    }

    pub(super) fn holding_shown(&self) -> bool {
        self.many.held.is_some()
    }

    /// How many of the songs each playlist has, as far as it is known here.
    pub fn holding(&self) -> Option<BTreeMap<String, usize>> {
        let songs: BTreeSet<&String> = self.many.held.as_ref()?.iter().collect();
        let mut holding = BTreeMap::new();
        for id in self.many.on_disk.keys().chain(self.many.added.keys()) {
            let there = [&self.many.on_disk, &self.many.added].map(|known| known.get(id));
            let has = |uri: &&&String| there.iter().flatten().any(|there| there.contains(**uri));
            let count = songs.iter().filter(has).count();
            holding.insert(format!("spotify:playlist:{id}"), count);
        }
        // A page that is here whole knows best.
        let pages = self.page.iter().chain(&self.recent);
        for page in pages.filter(|page| page.kind == Kind::Playlist) {
            let here: HashSet<&String> = page.songs().map(|song| &song.uri).collect();
            let count = songs.iter().filter(|uri| here.contains(*uri)).count();
            let known = holding.entry(page.uri.clone()).or_default();
            *known = if page.whole() {
                count
            } else {
                count.max(*known)
            };
        }
        holding.retain(|_, count| *count > 0);
        Some(holding)
    }
}

#[cfg(test)]
mod tests {
    use super::super::playlists::tests::{answered, mine, rows, sent};
    use super::super::tests::*;
    use super::*;

    fn uris(names: &[&str]) -> Vec<String> {
        let uri = |name: &&str| format!("spotify:track:{name}");
        names.iter().map(uri).collect()
    }

    fn picked(rows: &[&str]) -> Songs {
        Songs::Rows(rows.iter().map(|row| row.to_string()).collect())
    }

    /// The songs that go to Spotify as liked or not, by request.
    fn saved(state: &mut State) -> Vec<(usize, bool)> {
        let commands = commands(state).into_iter();
        let saved = commands.filter_map(|command| match command {
            Command::Api(ApiRequest::SetSaved { uris, saved }) => Some((uris.len(), saved)),
            _ => None,
        });
        saved.collect()
    }

    /// A playlist of 1,200 songs whose first 50 are read.
    fn long(now: Instant) -> State {
        let mut state = mine(now);
        state.open("spotify:playlist:long", now);
        state.page.as_mut().unwrap().owner_id = Some("me".to_string());
        part(&mut state, 0, now);
        commands(&mut state);
        state
    }

    fn part(state: &mut State, offset: u32, now: Instant) {
        let pages = state.page.iter().chain(&state.recent);
        let mut pages = pages.filter(|page| page.id == "long");
        let generation = pages.next().unwrap().generation;
        let names: Vec<String> = (offset..offset + 50).map(|at| format!("s{at}")).collect();
        let mut found = songs(&names.iter().map(String::as_str).collect::<Vec<_>>());
        found.total = 1_200;
        let answer = ApiResponse::PlaylistItems {
            id: "long".to_string(),
            offset,
            generation,
            result: Ok(found),
        };
        state.event(Event::Api(Box::new(answer)), now);
        state.after(now);
    }

    fn asked(state: &mut State) -> Vec<u32> {
        let commands = commands(state).into_iter();
        let parts = commands.filter_map(|command| match command {
            Command::Api(ApiRequest::PlaylistItems { offset, .. }) => Some(offset),
            _ => None,
        });
        parts.collect()
    }

    #[test]
    fn many_songs_are_liked_in_few_requests_and_come_back_together() {
        let now = Instant::now();
        let mut state = mine(now);
        state.dirty = Dirty::default();
        let names: Vec<String> = (0..50).map(|at| format!("s{at}")).collect();
        let mut all = uris(&names.iter().map(String::as_str).collect::<Vec<_>>());
        all.extend(uris(&["a", "a", "b"]));
        state.liked.insert("spotify:track:b".to_string(), true);
        state.with_songs(Songs::Named(all), Act::Like(true), now);
        assert!(state.is_liked("spotify:track:a"));
        assert_eq!(state.dirty.rows, Rows::Some(BTreeSet::from([0])));
        assert_eq!(saved(&mut state), [(40, true), (11, true)]);
        let answer = ApiResponse::SavedChanged {
            uris: uris(&["s40", "a"]),
            saved: true,
            result: Err(ApiError::RateLimited),
        };
        state.event(Event::Api(Box::new(answer)), now);
        assert!(!state.is_liked("spotify:track:a") && !state.is_liked("spotify:track:s40"));
        assert!(state.is_liked("spotify:track:b") && state.is_liked("spotify:track:s1"));
    }

    #[test]
    fn a_song_that_may_be_liked_is_taken_out_all_the_same() {
        let now = Instant::now();
        let mut state = mine(now);
        state.liked.insert("spotify:track:b".to_string(), false);
        state.with_songs(picked(&["r0", "r1"]), Act::Like(false), now);
        assert_eq!(saved(&mut state), [(1, false)]);
    }

    #[test]
    fn rows_that_are_not_read_are_read_first() {
        let now = Instant::now();
        let mut state = long(now);
        state.with_songs(picked(&["r3", "r1000", "r2"]), Act::Like(true), now);
        assert!(!state.is_liked("spotify:track:s3"), "all of them, or none");
        assert_eq!(asked(&mut state), [1_000]);
        // Gone on before they are there.
        state.open(LIST_URI, now);
        commands(&mut state);
        part(&mut state, 1_000, now);
        for name in ["s3", "s1000", "s2"] {
            assert!(state.is_liked(&format!("spotify:track:{name}")));
        }
        assert_eq!(saved(&mut state), [(3, true)]);
    }

    #[test]
    fn rows_that_cannot_be_read_change_nothing() {
        let now = Instant::now();
        let mut state = long(now);
        state.with_songs(picked(&["r1000"]), Act::Remove, now);
        state.open(LIST_URI, now);
        let left = state.recent.iter().find(|page| page.id == "long");
        let generation = left.unwrap().generation;
        commands(&mut state);
        let answer = ApiResponse::PlaylistItems {
            id: "long".to_string(),
            offset: 1_000,
            generation,
            result: Err(ApiError::RateLimited),
        };
        state.event(Event::Api(Box::new(answer)), now);
        state.after(now);
        assert!(state.notice.as_ref().unwrap().error);
        assert!(state.many.waiting.is_empty());
        assert!(sent(&mut state).is_empty());
    }

    #[test]
    fn picked_songs_play_in_their_order_and_alone() {
        let now = Instant::now();
        let mut state = mine(now);
        let songs = Songs::Named(uris(&["d", "x", "a"]));
        state.with_songs(songs, Act::Play, now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "d");
        let load = loads(&mut state).remove(0);
        assert_eq!(load.uris, uris(&["d", "x", "a"]));
        assert_eq!(load.offset_index, Some(0));
    }

    #[test]
    fn rows_leave_together_and_come_back_together() {
        let now = Instant::now();
        let mut state = mine(now);
        state.with_songs(picked(&["r3", "r0", "r9"]), Act::Remove, now);
        assert_eq!(rows(&state), "bc");
        assert_eq!(sent(&mut state), ["-0a.0,3d.0"]);
        answered(&mut state, Err(()), now);
        assert_eq!(rows(&state), "abcd");
        assert!(state.notice.as_ref().unwrap().error);
    }

    #[test]
    fn songs_go_in_front_of_a_row() {
        let now = Instant::now();
        let mut state = mine(now);
        let act = Act::Add {
            playlists: vec![LIST_URI.to_string()],
            before: Some("r1".to_string()),
        };
        state.with_songs(Songs::Named(uris(&["x", "y"])), act, now);
        let page = state.page.as_ref().unwrap();
        assert_eq!(page.total(), 6);
        assert_eq!(page.row_position("r1"), Some(3));
        let at = commands(&mut state).into_iter().find_map(|command| {
            let Command::Api(ApiRequest::AddToPlaylist { position, .. }) = command else {
                return None;
            };
            Some(position)
        });
        assert_eq!(at, Some(Some(1)));
        answered(&mut state, Ok(()), now);
        // Nobody knew their names: they are read where they are now.
        assert_eq!(asked(&mut state), [0]);
    }

    #[test]
    fn several_playlists_make_one_notice() {
        let now = Instant::now();
        let mut state = mine(now);
        let act = Act::Add {
            playlists: vec![LIST_URI.to_string(), "spotify:playlist:other".to_string()],
            before: None,
        };
        state.with_songs(Songs::Named(uris(&["x"])), act.clone(), now);
        assert!(state.notice.is_none(), "the other one is being searched");
        let checked = |state: &mut State, have: &[&str]| {
            let track = |uri: String| {
                spotium_engine::api::models::PlayableItem::Track(
                    spotium_engine::api::models::Track {
                        uri,
                        ..Default::default()
                    },
                )
            };
            let answer = ApiResponse::PlaylistDuplicatesChecked {
                playlist_id: "other".to_string(),
                playlist_name: String::new(),
                items: uris(&["x"]).into_iter().map(track).collect(),
                position: None,
                result: Ok(uris(have)),
            };
            state.event(Event::Api(Box::new(answer)), now);
        };
        checked(&mut state, &[]);
        let notice = |state: &State| state.notice.as_ref().unwrap().text.clone();
        assert_eq!(notice(&state), "Added to 2 playlists");
        // Both have it now, as far as the first knows.
        state.with_songs(Songs::Named(uris(&["x"])), act, now);
        assert_eq!(state.duplicate().unwrap().name, "ABC");
        state.notice = None;
        checked(&mut state, &["x"]);
        assert!(state.notice.is_none());
        state.duplicate_answer("none");
        assert_eq!(state.duplicate().unwrap().name, "OTHER");
        state.duplicate_answer("all");
        assert_eq!(notice(&state), "Added to OTHER");
    }

    #[test]
    fn playlists_say_which_of_the_songs_they_have() {
        let now = Instant::now();
        let mut state = mine(now);
        assert!(state.holding().is_none());
        let wanted = uris(&["a", "x"]);
        state.with_songs(Songs::Named(wanted.clone()), Act::Hold, now);
        let asked = commands(&mut state).into_iter().any(|command| {
            matches!(command, Command::PlaylistsHolding { ids, uris }
                if ids == ["abc", "other"] && uris == wanted)
        });
        assert!(asked);
        let holding = |state: &State| -> Vec<usize> {
            let holding = state.holding().unwrap();
            [LIST_URI, "spotify:playlist:other"]
                .map(|uri| holding.get(uri).copied().unwrap_or_default())
                .to_vec()
        };
        assert_eq!(holding(&state), [1, 0]);
        let found = |uris: Vec<String>| Event::PlaylistsHolding {
            uris,
            holding: vec![
                ("abc".to_string(), wanted.clone()),
                ("other".to_string(), wanted.clone()),
            ],
        };
        state.event(found(uris(&["b"])), now);
        assert_eq!(holding(&state), [1, 0], "about other songs");
        state.event(found(wanted.clone()), now);
        assert_eq!(holding(&state), [1, 2], "the open page knows better");
        state.dirty = Dirty::default();
        state.add_songs("abc", "ABC", &uris(&["x"]), false, None);
        assert!(state.dirty.holding);
        state.hold_nothing();
        assert!(state.holding().is_none());
    }

    #[test]
    fn rows_move_together_wherever_they_were() {
        let now = Instant::now();
        let mut state = mine(now);
        let rows_of = |rows: &[&str]| rows.iter().map(|row| row.to_string()).collect::<Vec<_>>();
        state.playlist_move(&rows_of(&["r0", "r1"]), None);
        assert_eq!(rows(&state), "cdab");
        assert_eq!(sent(&mut state), ["0+2>4"]);
        answered(&mut state, Ok(()), now);
        // c and b go around d, which stays.
        state.playlist_move(&rows_of(&["r2", "r1"]), Some("r0"));
        assert_eq!(rows(&state), "dcba");
        assert_eq!(sent(&mut state), ["0>2"]);
        answered(&mut state, Ok(()), now);
        assert_eq!(sent(&mut state), ["3>2"]);
        answered(&mut state, Ok(()), now);
        // In front of one of them: they gather around it.
        state.playlist_move(&rows_of(&["r3", "r1"]), Some("r1"));
        assert_eq!(rows(&state), "cdba");
        assert_eq!(sent(&mut state), ["0>2"]);
        answered(&mut state, Err(()), now);
        assert_eq!(rows(&state), "dcba");
    }
}
