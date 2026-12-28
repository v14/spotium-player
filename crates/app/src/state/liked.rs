//! Liked Songs from disk at once, then brought up to date.

use spotium_engine::api::models::{Page as Found, SavedTrack};
use spotium_engine::liked::Cache;

use super::*;
use crate::page::CHUNK;

/// Written once the reading has settled.
const RESTS: Duration = Duration::from_secs(5);

/// The songs as Spotify last named them, for the disk.
#[derive(Default)]
pub struct Likes {
    rows: Vec<Option<SavedTrack>>,
    /// The read that is going on and the parts it has answered.
    read: u64,
    parts: BTreeSet<usize>,
    /// Liked by what the disk says; Spotify has not said so yet.
    doubted: HashSet<String>,
    store_at: Option<Instant>,
}

fn song(saved: &SavedTrack) -> Song {
    Song {
        added_at: saved.added_at.clone(),
        ..Song::from_track(&saved.track)
    }
}

impl State {
    /// Shows what is known of Liked Songs while Spotify is asked.
    pub(super) fn known_likes(&mut self, generation: u64) {
        if self.likes.rows.is_empty() {
            self.command(Command::LoadLikedSongsCache { generation });
        } else {
            self.show_likes(generation);
        }
    }

    fn show_likes(&mut self, generation: u64) {
        let songs = self.likes.rows.iter();
        let songs = songs.map(|row| row.as_ref().map(song)).collect();
        if let Some((page, open)) = self.page_of(generation)
            && page.adopt_known(songs)
            && open
        {
            self.dirty.page = true;
            self.dirty.rows = Rows::All;
            self.load_more();
        }
    }

    pub(super) fn likes_from_disk(&mut self, account: &str, generation: u64, cache: Option<Cache>) {
        let Some(cache) = cache.filter(|_| account == self.username) else {
            return;
        };
        let (items, total) = cache.into_songs();
        let likes = &mut self.likes;
        // Spotify may have answered first. What is new since is at the top.
        let new = if likes.rows.is_empty() {
            likes.rows.resize(total, None);
            0
        } else {
            likes.rows.len().saturating_sub(total)
        };
        for (row, saved) in likes.rows.iter_mut().skip(new).zip(items) {
            if row.is_some() {
                continue;
            }
            let uri = &saved.track.uri;
            if !self.liked.contains_key(uri) {
                self.liked.insert(uri.clone(), true);
                likes.doubted.insert(uri.clone());
            }
            *row = Some(saved);
        }
        self.show_likes(generation);
    }

    pub(super) fn likes_arrived(
        &mut self,
        generation: u64,
        offset: usize,
        found: Found<SavedTrack>,
        now: Instant,
    ) {
        if self.page_of(generation).is_none() {
            return;
        }
        let songs: Vec<Song> = found.items.iter().map(song).collect();
        for song in &songs {
            self.likes.doubted.remove(&song.uri);
            if !self.liking.contains_key(&song.uri) {
                self.liked.insert(song.uri.clone(), true);
            }
        }
        let total = found.total as usize;
        let before = self.likes.rows.len();
        if offset == 0 && before > 0 && before != total {
            self.list_changed(LIKED);
        }
        let likes = &mut self.likes;
        if likes.read != generation {
            likes.read = generation;
            likes.parts.clear();
        }
        // The newest is first, so more songs than before are new ones on top.
        if offset == 0 && likes.parts.is_empty() && !likes.rows.is_empty() {
            let new = total.saturating_sub(likes.rows.len());
            likes.rows.splice(0..0, vec![None; new]);
        }
        likes.rows.resize(total, None);
        likes.parts.insert(offset / CHUNK);
        for (row, saved) in likes.rows.iter_mut().skip(offset).zip(found.items) {
            if row.as_ref() != Some(&saved) {
                *row = Some(saved);
                likes.store_at = Some(now + RESTS);
            }
        }
        if likes.parts.len() >= total.div_ceil(CHUNK) {
            // Whatever the disk named beyond these is not known to be liked.
            for uri in std::mem::take(&mut likes.doubted) {
                if !self.liking.contains_key(&uri) {
                    self.liked.remove(&uri);
                    self.liked_asked.remove(&uri);
                }
            }
        }
        self.filled(generation, offset, songs.len(), |open| {
            open.fill_songs(offset, total, songs)
        });
        if self.player.context.as_deref() == Some(LIKED) {
            self.follow_row();
        }
    }

    /// Songs that are not liked any more do not come back from memory.
    pub(super) fn unliked(&mut self, uris: &[String]) {
        let gone: HashSet<&str> = uris.iter().map(String::as_str).collect();
        let stays = |saved: &SavedTrack| !gone.contains(saved.track.uri.as_str());
        let rows = &mut self.likes.rows;
        rows.retain(|row| row.as_ref().is_none_or(stays));
    }

    pub(super) fn likes_deadline(&self) -> Option<Instant> {
        self.likes.store_at
    }

    pub(super) fn likes_tick(&mut self, now: Instant) {
        if self.likes.store_at.is_none_or(|at| now < at) {
            return;
        }
        self.likes.store_at = None;
        let rows = &self.likes.rows;
        // A long list is read where it is looked at: the disk gets it as far
        // as it is known without a gap.
        let known = rows.iter().map_while(Clone::clone).collect();
        let cache = Cache::of(self.username.clone(), known, rows.len());
        self.command(Command::StoreLikedSongsCache(cache));
    }
}

#[cfg(test)]
mod tests {
    use spotium_engine::api::models::Track;

    use super::super::tests::*;
    use super::*;

    fn saved(names: &[&str]) -> Vec<SavedTrack> {
        let saved = |name: &&str| SavedTrack {
            added_at: Some("2026-01-01T00:00:00Z".to_string()),
            track: Track {
                uri: format!("spotify:track:{name}"),
                name: name.to_string(),
                ..Track::default()
            },
        };
        names.iter().map(saved).collect()
    }

    fn generation(state: &State) -> u64 {
        state.page.as_ref().unwrap().generation
    }

    fn from_disk(state: &mut State, account: &str, names: &[&str], now: Instant) {
        let event = Event::LikedSongsCache {
            account_id: account.to_string(),
            generation: generation(state),
            cache: Some(Cache::of(account.to_string(), saved(names), names.len())),
        };
        state.event(event, now);
    }

    fn from_spotify(state: &mut State, names: &[&str], now: Instant) {
        let answer = ApiResponse::SavedTracks {
            account_id: Some("me".to_string()),
            offset: 0,
            generation: generation(state),
            result: Ok(Found {
                items: saved(names),
                total: names.len() as u32,
                ..Found::default()
            }),
        };
        state.event(Event::Api(Box::new(answer)), now);
    }

    fn shown(state: &State) -> Vec<String> {
        let page = state.page.as_ref().unwrap();
        let songs = page.view().into_iter().map(|at| page.song(at));
        let name = |song: Option<&Song>| song.map_or("?".to_string(), |song| song.name.clone());
        songs.map(name).collect()
    }

    #[test]
    fn liked_songs_are_there_before_spotify_answers() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(LIKED, now);
        let sent = commands(&mut state);
        let disk = |command: &Command| matches!(command, Command::LoadLikedSongsCache { .. });
        let asked = |command: &Command| {
            matches!(
                command,
                Command::Api(ApiRequest::SavedTracks { offset: 0, .. })
            )
        };
        assert!(sent.iter().any(disk));
        assert!(sent.iter().any(asked), "Spotify is asked all the same");
        from_disk(&mut state, "me", &["a", "b", "c"], now);
        assert_eq!(shown(&state), ["a", "b", "c"]);
        assert!(state.is_liked("spotify:track:a"));

        // Meanwhile one was added and one taken out on a phone.
        from_spotify(&mut state, &["x", "a", "c"], now);
        assert_eq!(shown(&state), ["x", "a", "c"]);
        assert!(!state.is_liked("spotify:track:b"));
    }

    #[test]
    fn the_disk_never_replaces_what_spotify_said() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(LIKED, now);
        from_spotify(&mut state, &["x", "a"], now);
        from_disk(&mut state, "me", &["a", "b"], now);
        assert_eq!(shown(&state), ["x", "a"]);
        assert!(!state.is_liked("spotify:track:b"));
    }

    #[test]
    fn somebody_elses_songs_stay_away() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(LIKED, now);
        from_disk(&mut state, "other", &["a"], now);
        assert!(shown(&state).is_empty());
    }

    #[test]
    fn new_songs_push_the_known_ones_down() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(LIKED, now);
        let names: Vec<String> = (0..60).map(|n| format!("s{n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        from_disk(&mut state, "me", &names, now);
        let mut first = vec!["new"];
        first.extend(&names[..49]);
        let answer = ApiResponse::SavedTracks {
            account_id: Some("me".to_string()),
            offset: 0,
            generation: generation(&state),
            result: Ok(Found {
                items: saved(&first),
                total: 61,
                ..Found::default()
            }),
        };
        state.event(Event::Api(Box::new(answer)), now);
        let shown = shown(&state);
        assert_eq!(shown[0], "new");
        assert_eq!(shown[1..], names, "each song once, in its place");
    }

    #[test]
    fn what_spotify_said_is_kept_for_the_next_start() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(LIKED, now);
        from_spotify(&mut state, &["a", "b"], now);
        commands(&mut state);
        state.tick(now + RESTS);
        let stored = commands(&mut state)
            .into_iter()
            .find_map(|command| match command {
                Command::StoreLikedSongsCache(cache) => Some(cache),
                _ => None,
            })
            .expect("it is written once");
        assert!(stored.valid_for("me"));
        let (songs, total) = stored.into_songs();
        assert_eq!((songs, total), (saved(&["a", "b"]), 2));
        // The same answer again is no reason to write.
        state.retry_page(now);
        from_spotify(&mut state, &["a", "b"], now);
        assert_eq!(state.likes_deadline(), None);
    }

    #[test]
    fn an_unliked_song_does_not_come_back() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(LIKED, now);
        from_spotify(&mut state, &["a", "b"], now);
        state.open(LIST_URI, now);
        state.like("spotify:track:a", false);
        state.open(LIKED, now);
        assert_eq!(shown(&state), ["b"]);
    }
}
