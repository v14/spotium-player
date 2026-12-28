//! Playing something without its page: a card, a song of a search, a radio.
//! And what comes of playing: the list goes on when it ends, and songs heard
//! are written down.

use std::time::{Duration, Instant};

use spotium_engine::api::models::{Album, ArtistRef, Context, Image, PlayHistory, Track};
use spotium_engine::history::counts_after;
use spotium_engine::made_for_you::DJ_URI;
use spotium_engine::player::Playback;

use super::*;

/// A song that stops this close to its end was played to it.
const END_MS: u32 = 3_000;

/// How long the song that is on has been heard.
#[derive(Default)]
pub(super) struct Heard {
    uri: String,
    sequence: u64,
    time: Duration,
    since: Option<Instant>,
    counted: bool,
}

/// What Spotify calls a page when it is played.
pub(super) fn play_address(uri: &str, username: &str) -> String {
    if uri == LIKED {
        format!("spotify:user:{username}:collection")
    } else {
        uri.to_string()
    }
}

impl State {
    /// What is known about a song from wherever it shows.
    pub(super) fn known_song(&self, uri: &str) -> Option<Song> {
        let on_page = self
            .page
            .iter()
            .chain(&self.recent)
            .find_map(|page| page.positions_of(uri).next().and_then(|at| page.song(at)));
        on_page
            .or_else(|| self.search.songs.iter().find(|song| song.uri == uri))
            .or_else(|| self.suggested_songs().find(|song| song.uri == uri))
            .or_else(|| {
                let queue = self.player.queue.iter().map(|queued| &queued.song);
                queue.chain(&self.player.song).find(|song| song.uri == uri)
            })
            .cloned()
            .or_else(|| self.home_song(uri))
            .or_else(|| {
                let card = self.search.episodes.iter().find(|card| card.uri == uri)?;
                Some(Song::from_card(card))
            })
            .or_else(|| self.placed_song(uri))
            .or_else(|| self.file_song(uri))
    }

    /// Repeating one song ends when the listener picks another, and becomes
    /// repeating all, as in Spotify. Whether it did.
    pub(super) fn leave_repeat_one(&mut self, uri: Option<&str>, now: Instant) -> bool {
        let current = self.player.song.as_ref().map(|song| song.uri.as_str());
        if self.player.repeat != RepeatMode::Track || (uri.is_some() && uri == current) {
            return false;
        }
        self.player.set_repeat(RepeatMode::Context, now);
        self.settings.repeat = RepeatMode::Context.api_name().to_string();
        self.dirty.settings = true;
        self.dirty.player = true;
        true
    }

    pub fn play_song(&mut self, uri: &str, now: Instant) {
        if !is_song(uri) {
            return;
        }
        let known = self.known_song(uri);
        if known.as_ref().is_some_and(|song| self.cannot_play(song)) {
            return;
        }
        self.leave_repeat_one(Some(uri), now);
        self.wants_song(uri);
        self.note_search(uri);
        let start = self.start_of(uri);
        match known {
            Some(song) => {
                self.player.play(song, None, None, Vec::new(), now);
                if start > 0 {
                    self.player.seek(start, now);
                }
            }
            None => self.player.play_unknown(None, now),
        }
        self.play_list(vec![uri.to_string()], start, now);
    }

    /// Plays songs that are no page of Spotify's. The player shows the first
    /// already.
    fn play_list(&mut self, uris: Vec<String>, position_ms: u32, now: Instant) {
        let load = LoadSpec {
            uris,
            position_ms,
            play: true,
            shuffle: Some(false),
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        self.load(load, self.player.shuffle);
        self.started(now);
    }

    /// Plays songs one after the other, from the one at `at` or from wherever
    /// it starts.
    pub(super) fn play_these(&mut self, songs: Vec<Song>, at: Option<usize>, now: Instant) {
        if songs.is_empty() {
            return;
        }
        let shuffle = self.player.shuffle;
        let first = if shuffle {
            rand::random_range(0..songs.len())
        } else {
            0
        };
        let at = at.unwrap_or(first).min(songs.len() - 1);
        let from = if songs.len() <= LIST { 0 } else { at };
        let uris = songs.iter().skip(from).take(LIST);
        // The player has to find the chosen one before it shuffles.
        let load = LoadSpec {
            uris: uris.map(|song| song.uri.clone()).collect(),
            offset_index: Some((at - from) as u32),
            play: true,
            shuffle: Some(false),
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        let mut songs = songs.into_iter().skip(at);
        let Some(first) = songs.next() else { return };
        let upcoming = if shuffle {
            Vec::new()
        } else {
            songs.take(UPCOMING).collect()
        };
        self.player.play(first, None, None, upcoming, now);
        self.load(load, shuffle);
        self.started(now);
    }

    /// Something else was chosen to play.
    pub(super) fn started(&mut self, now: Instant) {
        self.song_changed(now);
        self.dirty.queue = true;
        self.dirty.position = true;
    }

    /// Plays a card without opening it.
    pub fn play_uri(&mut self, uri: &str, now: Instant) {
        let uri = if uri.ends_with(":collection") {
            LIKED
        } else {
            uri
        };
        if self.page.as_ref().is_some_and(|page| page.uri == uri) {
            self.play_page(None, now);
            return;
        }
        self.note_search(uri);
        if uri == DJ_URI {
            self.play_dj(now);
            return;
        }
        match uri_kind(uri) {
            _ if is_song(uri) => return self.play_song(uri, now),
            _ if uri == LOCAL => return self.play_files(now),
            Some("playlist" | "album" | "artist" | "show") => {}
            _ if uri == LIKED => {}
            _ => return,
        }
        self.leave_repeat_one(None, now);
        self.choose_shuffle(uri, None, now);
        if self.play_smart(uri, None, now) {
            return;
        }
        self.player.play_unknown(Some(uri.to_string()), now);
        let load = LoadSpec {
            context_uri: Some(play_address(uri, &self.username)),
            play: true,
            shuffle: Some(self.player.shuffle),
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        self.load(load, false);
        self.started(now);
    }

    /// Plays a station for a song, album, artist or playlist.
    pub fn radio(&mut self, uri: &str) {
        if !matches!(
            uri_kind(uri),
            Some("track" | "album" | "artist" | "playlist")
        ) || uri == DJ_URI
        {
            return;
        }
        let generation = self.next_generation();
        self.radio = Some(generation);
        self.say("Starting the radio", false);
        self.command(Command::Radio {
            seed: uri.to_string(),
            generation,
        });
    }

    pub(super) fn radio_arrived(
        &mut self,
        generation: u64,
        result: Result<Vec<Track>, String>,
        now: Instant,
    ) {
        if self.radio_place_arrived(generation, &result) {
            return;
        }
        // Something else was chosen meanwhile.
        if self.radio != Some(generation) {
            return;
        }
        self.radio = None;
        let mut songs: Vec<Song> = match result {
            Ok(tracks) => tracks
                .iter()
                .map(Song::from_track)
                .filter(|song| song.playable)
                .collect(),
            Err(error) => {
                log::warn!("a radio could not be read: {error}");
                Vec::new()
            }
        };
        if songs.is_empty() {
            self.say("Spotify has no radio for this right now", true);
            return;
        }
        let uris = songs.iter().map(|song| song.uri.clone()).collect();
        let first = songs.remove(0);
        songs.truncate(UPCOMING);
        if self.player.shuffle {
            songs.clear();
        }
        self.leave_repeat_one(Some(&first.uri), now);
        self.player.play(first, None, None, songs, now);
        self.play_list(uris, 0, now);
    }

    /// A list that is no page of Spotify's just ended: Spotify's own player
    /// goes on with songs like it, and so does this one.
    pub(super) fn play_on(&mut self, before: &LocalState, after: &LocalState) {
        if self.away()
            || !self.plain_list
            || !self.settings.autoplay
            || !after.connected
            || after.playback != Playback::Stopped
            || before.playback != Playback::Playing
        {
            return;
        }
        let Some(track) = &before.track else { return };
        // Spotify knows nothing like a file.
        if self.file_places(&track.uri) != (false, false) {
            return;
        }
        // The next song would have come in over the end.
        let end_ms = END_MS + self.options.sound.crossfade().as_millis() as u32;
        if track.duration_ms == 0 || before.position_now() + end_ms < track.duration_ms {
            return;
        }
        self.plain_list = false;
        self.engine(PlayerCommand::Load(LoadSpec {
            context_uri: Some(track.uri.clone()),
            play: true,
            autoplay: true,
            ..LoadSpec::default()
        }));
    }

    /// Counts how long the song has been on, and writes it down once that is
    /// long enough.
    pub(super) fn listen(&mut self, now: Instant) {
        // What another device plays is that one's to count.
        if self.away() {
            self.heard = Heard::default();
            return;
        }
        let sequence = self.player.track_sequence();
        let song = self.player.song.as_ref();
        let uri = song.map_or("", |song| song.uri.as_str());
        if self.heard.uri != uri || self.heard.sequence != sequence {
            self.heard = Heard {
                uri: uri.to_string(),
                sequence,
                ..Heard::default()
            };
        }
        if let Some(since) = self.heard.since {
            self.heard.time += now.saturating_duration_since(since);
        }
        self.heard.since = self.player.running().then_some(now);
        let Some(song) = song else { return };
        if self.heard.counted || self.heard.time < counts_after(song.duration_ms) {
            return;
        }
        self.heard.counted = true;
        let track = track_of(song);
        let context = self.player.context.as_deref().map(|uri| Context {
            uri: play_address(uri, &self.username),
            kind: uri_kind(uri).unwrap_or("collection").to_string(),
        });
        let at = jiff::Timestamp::now();
        self.command(Command::Listened(Box::new(PlayHistory {
            track: track.clone(),
            played_at: Some(at.to_string()),
            context: context.clone(),
        })));
        self.history.record_from(track, context, at);
        self.dirty.history = true;
        self.plays_changed();
    }

    /// When the song has been heard for long enough.
    pub(super) fn heard_at(&self) -> Option<Instant> {
        let song = self.player.song.as_ref()?;
        let left = counts_after(song.duration_ms).saturating_sub(self.heard.time);
        let since = self.heard.since?;
        (!self.heard.counted).then(|| since + left)
    }
}

/// A song as Spotify's own list of what was played has it.
fn track_of(song: &Song) -> Track {
    let images = [&song.image, &song.large_image]
        .into_iter()
        .flatten()
        .map(|url| Image {
            url: url.clone(),
            ..Image::default()
        })
        .collect();
    let album = song.album_uri.as_ref().map(|uri| Album {
        id: uri_id(uri).unwrap_or_default().to_string(),
        uri: uri.clone(),
        name: song.album.clone().unwrap_or_default(),
        images,
        ..Album::default()
    });
    let artist = |name: &str, uri: &Option<String>| ArtistRef {
        id: uri.as_deref().and_then(uri_id).map(str::to_string),
        name: name.to_string(),
        uri: uri.clone(),
    };
    let artists = if song.by.is_empty() {
        vec![artist(&song.artists, &song.artist_uri)]
    } else {
        let by = song.by.iter();
        by.map(|by| artist(&by.name, &by.uri)).collect()
    };
    Track {
        id: uri_id(&song.uri).map(str::to_string),
        uri: song.uri.clone(),
        name: song.name.clone(),
        duration_ms: song.duration_ms,
        explicit: song.explicit,
        artists,
        album,
        ..Track::default()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, engine, loads, opened};
    use super::*;

    const OTHER: &str = "spotify:playlist:other";

    #[test]
    fn a_card_plays_without_its_page() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_uri(OTHER, now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.context_uri.as_deref(), Some(OTHER));
        assert_eq!(state.player.context.as_deref(), Some(OTHER));
        assert!(state.player.playing);
        assert_ne!(state.nav.uri, OTHER);
        state.play_uri("spotify:collection", now);
        let load = loads(&mut state).remove(0);
        assert_eq!(
            load.context_uri.as_deref(),
            Some("spotify:user:me:collection")
        );
        state.play_uri("spotify:nonsense", now);
        assert!(loads(&mut state).is_empty());
    }

    #[test]
    fn a_known_song_shows_at_once() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_song("spotify:track:b", now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "b");
        assert_eq!(state.playing_row(), None, "it does not play from the page");
        assert_eq!(loads(&mut state)[0].uris, ["spotify:track:b"]);
    }

    #[test]
    fn a_song_on_its_own_goes_on_with_others_like_it() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_song("spotify:track:b", now);
        let mut on = engine(Some("b"), 1);
        on.position_ms = 98_000;
        state.event(Event::Local(Box::new(on.clone())), now);
        loads(&mut state);
        let mut over = on;
        over.playback = Playback::Stopped;
        state.event(Event::Local(Box::new(over)), now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.context_uri.as_deref(), Some("spotify:track:b"));
        assert!(load.autoplay);
    }

    #[test]
    fn a_radio_plays_unless_something_else_was_chosen() {
        let now = Instant::now();
        let mut state = opened(now);
        let answer = |state: &State| Event::Radio {
            seed: String::new(),
            generation: state.radio.unwrap_or_default(),
            result: Ok(["x", "y"]
                .map(|name| Track {
                    uri: format!("spotify:track:{name}"),
                    ..Track::default()
                })
                .to_vec()),
        };
        state.radio("spotify:track:a");
        let late = answer(&state);
        state.play_song("spotify:track:b", now);
        loads(&mut state);
        state.event(late, now);
        assert!(loads(&mut state).is_empty());

        state.radio("spotify:track:a");
        let answer = answer(&state);
        state.event(answer, now);
        assert_eq!(
            loads(&mut state)[0].uris,
            ["spotify:track:x", "spotify:track:y"]
        );
        assert_eq!(state.player.queue.len(), 1);

        state.radio("spotify:track:a");
        let failed = Event::Radio {
            seed: String::new(),
            generation: state.radio.unwrap(),
            result: Err("no".to_string()),
        };
        state.event(failed, now);
        assert!(state.notice.as_ref().unwrap().error);
    }

    #[test]
    fn a_heard_song_keeps_its_artists_apart() {
        let artist = |name: &str| ArtistRef {
            id: Some(name.to_string()),
            name: name.to_string(),
            uri: Some(format!("spotify:artist:{name}")),
        };
        let track = Track {
            artists: vec![artist("one"), artist("two")],
            ..Track::default()
        };
        let again = super::track_of(&Song::from_track(&track));
        assert_eq!(again.artists, track.artists);
    }

    #[test]
    fn a_song_heard_for_long_enough_is_written_down_once() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r1", now);
        state.event(Event::Local(Box::new(engine(Some("b"), 1))), now);
        commands(&mut state);
        let due = now + Duration::from_secs(30);
        state.tick(due - Duration::from_secs(1));
        assert!(state.history.plays().is_empty());
        assert_eq!(state.heard_at(), Some(due));
        state.tick(due);
        state.tick(due + Duration::from_secs(60));
        assert_eq!(state.history.plays().len(), 1);
        let context = state.history.plays()[0].context.as_ref().unwrap();
        assert_eq!(context.uri, "spotify:playlist:abc");
        assert!(state.played("spotify:playlist:abc").is_some());
        assert!(state.dirty.history);
    }
}
