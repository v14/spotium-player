//! Where the listener stopped: the song at its second, what follows it, and
//! the open page. The next start shows it paused and plays nothing by itself.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::*;

/// The name of the file in the state folder.
pub const RESUME_FILE: &str = "resume.json";
/// Written this long after a change, so that quick skips are one write.
const RESTS: Duration = Duration::from_secs(2);
/// While a song plays, its second is written this often.
const PLAYING: Duration = Duration::from_secs(15);

/// The file. What it lacks is as if it had not been there.
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Place {
    account: String,
    page: String,
    song: Option<Song>,
    context: Option<String>,
    /// The song was queued by hand and is not of that page.
    aside: bool,
    position_ms: u32,
    /// Each song that follows, and whether the listener put it there.
    queue: Vec<(Song, bool)>,
}

#[derive(Default)]
pub(super) struct Resume {
    /// From the file, until it is known who signed in.
    found: Option<Place>,
    at: Option<Instant>,
    written: String,
    /// The engine got the added songs with the song that was picked up.
    pub(super) handed: bool,
    /// Play was pressed before it was known what plays.
    pressed: bool,
}

impl Resume {
    pub fn deadline(&self) -> Option<Instant> {
        self.at
    }
}

impl State {
    /// The file of the last run. One that cannot be read counts as none.
    pub fn found_place(&mut self, text: &str) {
        self.resume.found = serde_json::from_str(text).ok().flatten();
        self.resume.written = text.to_string();
    }

    /// Goes on where the account that just signed in stopped.
    pub(super) fn go_on(&mut self, now: Instant) {
        let pressed = std::mem::take(&mut self.resume.pressed);
        let Some(place) = self.resume.found.take() else {
            return;
        };
        if place.account != self.username {
            return;
        }
        if self.nav.uri.is_empty() && !place.page.is_empty() {
            let place = place.page.clone();
            if !is_song(&place) {
                self.show(&place, now);
            }
        }
        // What was pressed or plays by now is newer.
        let busy = self.player.song.is_some()
            || !self.player.settled()
            || self.pending_load.is_some()
            || self.away()
            || self.local.is_active();
        let Some(song) = place
            .song
            .filter(|song| !busy && (uri_id(&song.uri).is_some() || is_file(&song.uri)))
        else {
            return;
        };
        self.player.put_down(
            song,
            place.context,
            place.aside,
            place.queue,
            place.position_ms,
            now,
        );
        self.left_here();
        self.follow_row();
        self.song_changed(now);
        // Spotify's queue is not this one before it plays.
        self.queue_at = None;
        self.dirty.queue = true;
        self.dirty.position = true;
        if pressed {
            self.toggle(now);
        }
    }

    /// Play, or the key for it, before there is a song: the last one it is,
    /// as soon as that is known.
    pub(super) fn play_once_known(&mut self) {
        if self.resume.found.is_some() {
            self.resume.pressed = !self.resume.pressed;
        }
    }

    /// Something the file holds changed.
    pub fn place_moved(&mut self, now: Instant) {
        let rests = now + RESTS;
        self.resume.at = Some(self.resume.at.map_or(rests, |at| at.min(rests)));
    }

    pub(super) fn resume_tick(&mut self, now: Instant) {
        if self.resume.at.is_some_and(|at| now >= at) {
            self.keep_place(now);
            self.resume.at = self.player.running().then_some(now + PLAYING);
        }
    }

    /// Writes down where the listener is, when that is news.
    pub fn keep_place(&mut self, now: Instant) {
        self.resume.at = None;
        // Until the account is known the file may still be needed.
        if self.username.is_empty() {
            return;
        }
        let queue = self.player.queue.iter();
        let place = Place {
            account: self.username.clone(),
            page: self.nav.uri.clone(),
            song: self.player.song.clone(),
            context: self.player.context.clone(),
            aside: self.player.aside,
            position_ms: self.player.position_ms(now),
            queue: queue
                .map(|queued| (queued.song.clone(), queued.added))
                .collect(),
        };
        match serde_json::to_string(&place) {
            Ok(text) => self.write_place(text),
            Err(error) => log::warn!("the last song could not be written down: {error}"),
        }
    }

    pub(super) fn forget_kept(&mut self) {
        self.write_place("null".to_string());
        self.forget_sorts();
    }

    fn write_place(&mut self, text: String) {
        if text != self.resume.written {
            self.resume.written.clone_from(&text);
            self.out.push(Out::Write(RESUME_FILE, text));
        }
    }

    /// After a load of a song that was left: the engine knows nothing of the
    /// songs added before.
    pub(super) fn hand_over_queue(&mut self) {
        if self.away() || !self.is_left() || std::mem::replace(&mut self.resume.handed, true) {
            return;
        }
        self.send_added();
    }

    pub(super) fn send_added(&mut self) {
        let queue = self.player.queue.iter().filter(|queued| queued.added);
        let added: Vec<String> = queue.map(|queued| queued.song.uri.clone()).collect();
        for uri in added {
            self.command(Command::Player(PlayerCommand::AddToQueue(uri)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::queue::tests::{playing, upcoming};
    use super::super::tests::*;
    use super::*;

    fn written(state: &mut State, name: &str) -> Option<String> {
        let out = std::mem::take(&mut state.out).into_iter();
        out.filter_map(|out| match out {
            Out::Write(file, text) if file == name => Some(text),
            _ => None,
        })
        .last()
    }

    /// The file after "a" played for half a minute.
    fn left(now: Instant) -> String {
        let mut state = playing(now);
        let later = now + Duration::from_secs(30);
        state.keep_place(later);
        written(&mut state, RESUME_FILE).unwrap()
    }

    fn started(text: &str, now: Instant) -> State {
        let mut state = state();
        state.found_place(text);
        sign_in(&mut state, now);
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        state
    }

    fn sign_in(state: &mut State, now: Instant) {
        let status = AuthStatus::Connected {
            username: "me".to_string(),
        };
        state.event(Event::Auth(status), now);
    }

    fn player_commands(state: &mut State) -> Vec<PlayerCommand> {
        let sent = commands(state).into_iter();
        sent.filter_map(|command| match command {
            Command::Player(command) => Some(command),
            _ => None,
        })
        .collect()
    }

    #[test]
    fn the_next_start_shows_the_last_song_paused_at_its_second() {
        let now = Instant::now();
        let mut state = started(&left(now), now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "a");
        assert_eq!(state.player.position_ms(now), 30_000);
        assert!(!state.player.playing);
        assert_eq!(upcoming(&state), ["x*", "y*", "b", "c", "d"]);
        assert_eq!(state.nav.uri, LIST_URI);
        assert!(player_commands(&mut state).is_empty(), "no sound by itself");
        // The engine's news of having nothing does not take it away.
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        assert_eq!(state.player.position_ms(now), 30_000);

        state.toggle(now);
        let sent = player_commands(&mut state);
        let PlayerCommand::Load(load) = &sent[0] else {
            panic!("not loaded: {sent:?}")
        };
        assert_eq!(load.context_uri.as_deref(), Some(LIST_URI));
        assert_eq!(load.offset_uri.as_deref(), Some("spotify:track:a"));
        assert_eq!((load.position_ms, load.play), (30_000, true));
        // Should the list lack the song, it plays all the same.
        let songs = ["a", "b", "c", "d"].map(|name| format!("spotify:track:{name}"));
        assert_eq!(load.instead, songs);
        let add = |name: &str| PlayerCommand::AddToQueue(format!("spotify:track:{name}"));
        assert_eq!(sent[1..], [add("x"), add("y")]);
    }

    #[test]
    fn a_media_key_goes_on_with_the_last_song() {
        use fastframe_now_playing::Command as Key;

        let now = Instant::now();
        for key in [Key::Play, Key::PlayPause] {
            let mut state = started(&left(now), now);
            commands(&mut state);
            crate::media::obey(&mut state, key, now);
            assert!(state.player.playing);
            let sent = player_commands(&mut state);
            assert!(matches!(&sent[0], PlayerCommand::Load(load) if load.play));
        }
        // Pressed before Spotium knows whose Mac this is, it waits for that.
        let mut state = state();
        state.found_place(&left(now));
        crate::media::obey(&mut state, Key::Play, now);
        assert!(player_commands(&mut state).is_empty());
        sign_in(&mut state, now);
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        let sent = player_commands(&mut state);
        let loads = sent.iter().filter(|c| matches!(c, PlayerCommand::Load(_)));
        assert_eq!(loads.count(), 1);
    }

    #[test]
    fn next_goes_on_with_the_song_after_it() {
        let now = Instant::now();
        let mut state = started(&left(now), now);
        commands(&mut state);
        state.next(now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "x");
        let sent = player_commands(&mut state);
        let PlayerCommand::Load(load) = &sent[0] else {
            panic!("not loaded: {sent:?}")
        };
        // It is not of the playlist, whose songs still follow.
        let uris: Vec<&str> = load.uris.iter().filter_map(|uri| uri_id(uri)).collect();
        assert_eq!((uris.join(" ").as_str(), load.position_ms), ("x b c d", 0));
        assert_eq!(sent.len(), 2, "only y is still to be added: {sent:?}");
    }

    #[test]
    fn songs_queued_before_it_plays_are_added_once() {
        let now = Instant::now();
        let mut state = started(&left(now), now);
        commands(&mut state);
        state.enqueue(&["spotify:track:z".to_string()], false, now);
        assert!(player_commands(&mut state).is_empty());
        state.toggle(now);
        assert_eq!(player_commands(&mut state).len(), 4);
    }

    #[test]
    fn another_account_and_a_broken_file_start_afresh() {
        let now = Instant::now();
        let text = left(now);
        let mut state = state();
        state.found_place(&text);
        let status = AuthStatus::Connected {
            username: "somebody".to_string(),
        };
        state.event(Event::Auth(status), now);
        assert!(state.player.song.is_none() && state.nav.uri.is_empty());
        for broken in ["", "null", "[]", "{\"song\": 3}", &text[..text.len() / 2]] {
            let state = started(broken, now);
            assert!(state.player.song.is_none() && state.notice.is_none());
        }
    }

    #[test]
    fn signing_out_forgets_it() {
        let now = Instant::now();
        let mut state = playing(now);
        state.keep_place(now);
        state.sign_out();
        let text = written(&mut state, RESUME_FILE).unwrap();
        assert!(started(&text, now).player.song.is_none());
    }

    #[test]
    fn it_is_written_once_things_rest_and_now_and_then_while_playing() {
        let now = Instant::now();
        let mut state = playing(now);
        state.place_moved(now);
        state.place_moved(now + Duration::from_secs(1));
        state.tick(now + RESTS);
        assert!(written(&mut state, RESUME_FILE).is_some());
        state.tick(now + Duration::from_secs(3));
        assert!(written(&mut state, RESUME_FILE).is_none());
        state.tick(now + RESTS + PLAYING);
        assert!(written(&mut state, RESUME_FILE).is_some());
    }
}
