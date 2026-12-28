//! Adding to the queue: after this song or after the ones added before, a
//! song or an album in its order, and the queue kept as a playlist.

use std::time::{Duration, Instant};

use spotium_engine::api::models::{Page as Part, Track};

use super::*;

/// The same press again this soon is a double click.
const DOUBLE_CLICK: Duration = Duration::from_millis(1_500);

/// An album that is read before it goes in the queue.
struct Album {
    request: u64,
    uri: String,
    next: bool,
    /// The device it was meant for.
    target: Option<String>,
    songs: Vec<Song>,
}

#[derive(Default)]
pub(super) struct Adding {
    last: Option<(Vec<String>, bool, Instant)>,
    saved: Option<Instant>,
    albums: Vec<Album>,
    requests: u64,
    /// The rows of additions another device's queue has yet to take.
    sent: HashMap<u64, Vec<u64>>,
}

impl State {
    /// `next`: right after this song, not after the ones added before.
    pub fn enqueue(&mut self, uris: &[String], next: bool, now: Instant) {
        let playable = |uri: &&String| is_song(uri);
        let album = uris.first().filter(|uri| uri_kind(uri) == Some("album"));
        let album = album.filter(|_| uris.len() == 1).cloned();
        let uris: Vec<String> = uris.iter().filter(playable).cloned().collect();
        if (uris.is_empty() && album.is_none()) || !self.has_queue() {
            return;
        }
        let pressed = album.clone().map_or_else(|| uris.clone(), |uri| vec![uri]);
        if let Some((last, was_next, at)) = &self.adding.last
            && *last == pressed
            && *was_next == next
            && now.saturating_duration_since(*at) < DOUBLE_CLICK
        {
            return;
        }
        self.adding.last = Some((pressed, next, now));
        match album {
            Some(uri) => self.enqueue_album(uri, next, now),
            None => {
                let songs = uris.into_iter().map(|uri| {
                    self.known_song(&uri).unwrap_or(Song {
                        uri,
                        playable: true,
                        ..Song::default()
                    })
                });
                let songs = songs.collect();
                self.enqueue_songs(songs, None, next, now);
            }
        }
    }

    fn enqueue_album(&mut self, uri: String, next: bool, now: Instant) {
        let here = self.page.iter().chain(&self.recent);
        if let Some(page) = here
            .into_iter()
            .find(|page| page.uri == uri && page.whole())
        {
            let songs = (0..page.total()).filter_map(|at| page.song(at).cloned());
            let (songs, name) = (songs.collect(), page.title.clone());
            self.enqueue_songs(songs, Some(name), next, now);
            return;
        }
        let Some(id) = uri_id(&uri).map(str::to_string) else {
            return;
        };
        self.adding.requests += 1;
        let request = self.adding.requests;
        self.adding.albums.push(Album {
            request,
            uri,
            next,
            target: self.queue_target(),
            songs: Vec::new(),
        });
        self.api(ApiRequest::AlbumQueueTracks {
            id,
            offset: 0,
            request,
        });
    }

    fn queue_target(&self) -> Option<String> {
        self.away().then(|| self.target().unwrap_or_default())
    }

    pub(super) fn album_to_queue(
        &mut self,
        request: u64,
        offset: u32,
        result: Result<Part<Track>, ApiError>,
        now: Instant,
    ) {
        let mut albums = self.adding.albums.iter();
        let Some(at) = albums.position(|album| album.request == request) else {
            return;
        };
        let card = self.card_of(&self.adding.albums[at].uri);
        let part = match result {
            Ok(part) => part,
            Err(error) => {
                self.adding.albums.remove(at);
                self.say(words(&error), true);
                return;
            }
        };
        let album = &mut self.adding.albums[at];
        album.songs.extend(part.items.iter().map(|track| {
            let mut song = Song::from_track(track);
            song.album_uri.get_or_insert_with(|| album.uri.clone());
            if song.album.is_none() && !card.title.is_empty() {
                song.album = Some(card.title.clone());
            }
            song.image = song.image.or_else(|| card.image.clone());
            song.large_image = song.large_image.or_else(|| card.image.clone());
            song
        }));
        let read = offset + part.items.len() as u32;
        if !part.items.is_empty() && read < part.total {
            let id = uri_id(&album.uri).unwrap_or_default().to_string();
            self.api(ApiRequest::AlbumQueueTracks {
                id,
                offset: read,
                request,
            });
            return;
        }
        let album = self.adding.albums.remove(at);
        if album.target != self.queue_target() {
            self.say("The album was not added: the music moved elsewhere", true);
            return;
        }
        let name = Some(card.title).filter(|title| !title.is_empty());
        let name = name.unwrap_or_else(|| "The album".to_string());
        self.enqueue_songs(album.songs, Some(name), album.next, now);
    }

    fn enqueue_songs(
        &mut self,
        mut songs: Vec<Song>,
        album: Option<String>,
        next: bool,
        now: Instant,
    ) {
        songs.retain(|song| song.playable);
        if songs.is_empty() {
            self.say("Spotify can't play this song here", true);
            return;
        }
        if !self.has_queue() {
            return;
        }
        songs.retain(|song| !self.is_only_here(&song.uri));
        if songs.is_empty() {
            self.say(account::ONLY_HERE, true);
            return;
        }
        let queue = self.player.queue.iter();
        let earlier: Vec<String> = queue
            .filter(|queued| queued.added)
            .map(|queued| queued.song.uri.clone())
            .collect();
        // Another device only takes songs behind the ones it has.
        let behind = next && self.away() && !earlier.is_empty();
        let what = match (album, songs.as_slice()) {
            (Some(album), _) => album,
            (None, [song]) if song.name.is_empty() => "The song".to_string(),
            (None, [song]) => song.name.clone(),
            (None, songs) => format!("{} songs", songs.len()),
        };
        let many = what.ends_with(" songs") && songs.len() > 1;
        self.say(
            match (next, behind) {
                (_, true) if many => format!("{what} play after the ones you added"),
                (_, true) => format!("{what} plays after the ones you added"),
                (true, _) if many => format!("{what} play next"),
                (true, _) => format!("{what} plays next"),
                (false, _) => format!("{what} added to the queue"),
            },
            false,
        );
        let mut uris: Vec<String> = songs.iter().map(|song| song.uri.clone()).collect();
        let fresh = self.is_fresh(&uris);
        let ids = if next && !behind {
            self.player.add_next(songs)
        } else {
            let add = |song| self.player.add_to_queue(song);
            songs.into_iter().map(add).collect()
        };
        if fresh {
            // The player gets the queue once it knows the file.
            self.restart(now);
        } else if self.away() {
            self.address_elsewhere(&mut uris);
            self.adding.requests += 1;
            let request = self.adding.requests;
            self.adding.sent.insert(request, ids);
            self.plays_here();
            let device_id = self.target();
            self.api(ApiRequest::AddManyToQueue {
                request,
                uris,
                device_id,
            });
        } else {
            // The engine puts songs last only: the earlier ones go in again.
            let again = if next { earlier } else { Vec::new() };
            if !again.is_empty() {
                self.engine(PlayerCommand::ClearQueue);
            }
            for uri in uris.into_iter().chain(again) {
                self.engine(PlayerCommand::AddToQueue(uri));
            }
        }
        self.queue_changed(now);
    }

    /// Spotify took the first `added` songs. The others leave the queue
    /// again: sending them twice could queue them twice.
    pub(super) fn queue_answered(
        &mut self,
        request: u64,
        added: usize,
        result: Result<(), ApiError>,
        now: Instant,
    ) {
        let Some(ids) = self.adding.sent.remove(&request) else {
            return;
        };
        let Err(error) = result else { return };
        let gone = ids.get(added..).unwrap_or_default();
        self.player
            .queue
            .retain(|queued| !gone.contains(&queued.id));
        self.say(format!("Not added to the queue. {}", words(&error)), true);
        self.dirty.queue = true;
        self.queue_held = None;
        self.queue_at = Some(now + QUEUE_RESTS);
    }

    /// The song that plays and all that follows, as a playlist.
    pub fn queue_save(&mut self, name: &str, now: Instant) {
        let again = self.adding.saved.is_some_and(|at| now < at + DOUBLE_CLICK);
        if again {
            return;
        }
        let queue = self.player.queue.iter().map(|queued| &queued.song);
        let mut seen = HashSet::new();
        let uris: Vec<String> = self
            .player
            .song
            .iter()
            .chain(queue)
            .map(|song| song.uri.clone())
            .filter(|uri| is_song(uri))
            .filter(|uri| seen.insert(uri.clone()))
            .collect();
        if uris.is_empty() {
            self.say("There is nothing in the queue to save", false);
            return;
        }
        self.adding.saved = Some(now);
        let day = || jiff::Zoned::now().strftime("Queue %Y-%m-%d").to_string();
        let name = Some(name.trim()).filter(|name| !name.is_empty());
        let name = name.map_or_else(day, str::to_string);
        self.playlist_new(&name, &uris, false);
    }
}

/// Without repeat, Spotify fills the queue of another device with the same
/// songs again. `queued` of them at the front are the listener's.
pub(super) fn drop_repeats(songs: &mut Vec<Song>, queued: usize, current: &str) {
    let rest = songs.iter().skip(queued).map(|song| song.uri.as_str());
    let order: Vec<&str> = std::iter::once(current).chain(rest).collect();
    let again =
        (1..order.len().saturating_sub(1)).find(|&at| order[at..] == order[..order.len() - at]);
    if let Some(at) = again {
        songs.truncate(queued + at - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::super::devices::tests::away;
    use super::super::queue::tests::{id, playing, sent, upcoming};
    use super::super::tests::*;
    use super::*;

    fn uri(name: &str) -> String {
        format!("spotify:track:{name}")
    }

    fn said(state: &State) -> &str {
        &state.notice.as_ref().unwrap().text
    }

    fn offline() -> ApiError {
        ApiError::Network("no answer".to_string())
    }

    fn queued(state: &mut State) -> Vec<(u64, Vec<String>)> {
        let sent = commands(state).into_iter();
        sent.filter_map(|command| match command {
            Command::Api(ApiRequest::AddManyToQueue { request, uris, .. }) => Some((request, uris)),
            _ => None,
        })
        .collect()
    }

    #[test]
    fn an_added_song_goes_last_and_a_next_one_first() {
        let now = Instant::now();
        let mut state = playing(now);
        state.enqueue(&[uri("d")], false, now);
        assert_eq!(upcoming(&state), ["x*", "y*", "d*", "b", "c", "d"]);
        assert_eq!(said(&state), "d added to the queue");
        assert_eq!(sent(&mut state), ["+d"]);
        state.enqueue(&[uri("c")], true, now);
        assert_eq!(upcoming(&state)[..4], ["c*", "x*", "y*", "d*"]);
        assert_eq!(said(&state), "c plays next");
        assert_eq!(sent(&mut state), ["clear", "+c", "+x", "+y", "+d"]);
    }

    #[test]
    fn a_double_click_adds_once() {
        let now = Instant::now();
        let mut state = playing(now);
        state.enqueue(&[uri("d")], false, now);
        state.enqueue(&[uri("d")], false, now + Duration::from_millis(300));
        assert_eq!(sent(&mut state), ["+d"]);
        // Later it is meant.
        state.enqueue(&[uri("d")], false, now + Duration::from_secs(2));
        assert_eq!(sent(&mut state), ["+d"]);
    }

    #[test]
    fn an_album_is_added_in_its_order() {
        let now = Instant::now();
        let mut state = playing(now);
        state.enqueue(&["spotify:album:one".to_string()], true, now);
        let track = |name: &str| Track {
            uri: uri(name),
            name: name.to_string(),
            ..Track::default()
        };
        let part = |names: &[&str]| Part {
            items: names.iter().map(|name| track(name)).collect(),
            total: 3,
            limit: 2,
            offset: 0,
            next: None,
        };
        state.album_to_queue(1, 0, Ok(part(&["1", "2"])), now);
        assert_eq!(upcoming(&state)[0], "x*", "only once it is whole");
        state.album_to_queue(1, 2, Ok(part(&["3"])), now);
        assert_eq!(upcoming(&state)[..5], ["1*", "2*", "3*", "x*", "y*"]);
        assert_eq!(sent(&mut state), ["clear", "+1", "+2", "+3", "+x", "+y"]);
    }

    #[test]
    fn what_another_device_refuses_leaves_the_queue_again() {
        let now = Instant::now();
        let mut state = away(now);
        state.player.queue.clear();
        state.enqueue(&[uri("1"), uri("2"), uri("3")], false, now);
        assert_eq!(state.player.queue.len(), 3);
        let sent = queued(&mut state);
        assert_eq!(sent.len(), 1);
        state.queue_answered(sent[0].0, 1, Err(offline()), now);
        assert_eq!(state.player.queue.len(), 1);
        assert_eq!(state.player.queue[0].song.uri, uri("1"));
        assert!(state.notice.as_ref().unwrap().error);
        assert!(queued(&mut state).is_empty(), "nothing is sent again");
    }

    #[test]
    fn play_next_elsewhere_says_what_comes_before_it() {
        let now = Instant::now();
        let mut state = away(now);
        state.player.queue.clear();
        state.enqueue(&[uri("1")], false, now);
        state.enqueue(&[uri("2"), uri("3")], true, now);
        let queue = state.player.queue.iter();
        let order: Vec<&str> = queue.map(|queued| queued.song.uri.as_str()).collect();
        assert_eq!(order, [uri("1"), uri("2"), uri("3")]);
        assert_eq!(said(&state), "2 songs play after the ones you added");
    }

    #[test]
    fn spotifys_filler_is_left_out() {
        let songs = |names: &str| -> Vec<Song> {
            let song = |name: char| Song {
                uri: name.to_string(),
                ..Song::default()
            };
            names.chars().map(song).collect()
        };
        let rest = |names: &str, queued: usize| -> String {
            let mut songs = songs(names);
            drop_repeats(&mut songs, queued, "a");
            songs.into_iter().map(|song| song.uri).collect()
        };
        assert_eq!(rest("bcabcabc", 0), "bc");
        assert_eq!(rest("aaaa", 0), "", "one song by itself");
        assert_eq!(rest("xbcabca", 1), "xbc");
        assert_eq!(rest("bcd", 0), "bcd");
        assert_eq!(rest("bcbd", 0), "bcbd", "a list may have a song twice");
    }

    #[test]
    fn repeat_one_ends_with_another_song() {
        let now = Instant::now();
        let mut state = playing(now);
        state.repeat("one", now);
        state.play_row("r0", now);
        assert_eq!(state.player.repeat, RepeatMode::Track, "the same song");
        state.next(now);
        assert_eq!(state.player.repeat, RepeatMode::Track, "not picked");
        let mut state = playing(now);
        state.repeat("one", now);
        commands(&mut state);
        state.play_row("r2", now);
        assert_eq!(state.player.repeat, RepeatMode::Context);
        let mut sent = commands(&mut state).into_iter();
        assert!(sent.any(|command| matches!(
            command,
            Command::Player(PlayerCommand::Load(load)) if load.repeat == Some(RepeatMode::Context)
        )));

        let mut state = playing(now);
        state.repeat("one", now);
        let c = id(&state, "c");
        state.queue_play(&c, now);
        assert_eq!(state.settings.repeat, "context");
    }

    #[test]
    fn the_queue_becomes_a_playlist_with_each_song_once() {
        let now = Instant::now();
        let mut state = playing(now);
        state.player.add_to_queue(Song {
            uri: uri("b"),
            ..Song::default()
        });
        state.queue_save("", now);
        state.queue_save("", now);
        let made: Vec<String> = commands(&mut state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Api(ApiRequest::CreatePlaylist { name, public, .. }) => {
                    assert!(!public);
                    Some(name)
                }
                _ => None,
            })
            .collect();
        assert_eq!(made.len(), 1);
        assert!(made[0].starts_with("Queue 20"));
        let list = Playlist {
            id: "new".to_string(),
            uri: "spotify:playlist:new".to_string(),
            ..Playlist::default()
        };
        state.playlist_created(Ok(list), now);
        let added = commands(&mut state).into_iter().find_map(|c| match c {
            Command::Api(ApiRequest::AddToPlaylist { uris, .. }) => Some(uris),
            _ => None,
        });
        let all = ["a", "x", "y", "b", "c", "d"].map(uri);
        assert_eq!(added.unwrap(), all);
    }
}
