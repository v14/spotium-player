//! What plays next. The engine cannot move a song in its queue: songs the
//! listener added are taken out and added again in the new order.

use std::time::{Duration, Instant};

use super::*;

/// How long Spotify may still answer with the queue from before a change.
const CATCHES_UP: Duration = Duration::from_secs(10);
/// Rows of the playing page compared with Spotify's, besides the added ones.
const COMPARED: usize = 3;
/// Each skip on another device is a request.
const MOST_SKIPS: usize = 10;

impl State {
    /// Whether there is a queue to add to.
    pub(super) fn has_queue(&mut self) -> bool {
        if self.player.song.is_some() && (self.engine_ready || self.away()) {
            return true;
        }
        self.say("Play something first, then add to it", false);
        false
    }

    /// Whether songs can be moved about in the queue: Spotify has no way to
    /// for another device.
    fn owns_queue(&mut self) -> bool {
        if self.away() {
            self.say("The queue can only be changed where the music plays", false);
            return false;
        }
        self.has_queue()
    }

    /// The queue shows a change Spotify may not know of yet.
    pub(super) fn queue_changed(&mut self, now: Instant) {
        self.dirty.queue = true;
        self.queue_seq += 1;
        self.queue_at = Some(now + QUEUE_RESTS);
        self.queue_held = Some(now + CATCHES_UP);
    }

    fn queue_position(&self, id: &str) -> Option<usize> {
        let id: u64 = id.strip_prefix('q')?.parse().ok()?;
        self.player.queue.iter().position(|queued| queued.id == id)
    }

    /// Jumps to a song: those above it leave without being heard.
    pub fn queue_play(&mut self, id: &str, now: Instant) {
        let Some(at) = self.queue_position(id) else {
            return;
        };
        if self.pending_load.is_some() || !self.has_queue() {
            return;
        }
        let uri = self.player.queue[at].song.uri.clone();
        if !self.player.is_dj() && self.leave_repeat_one(Some(&uri), now) {
            self.engine(PlayerCommand::Repeat(self.player.repeat));
        }
        if self.away() {
            self.jump_there(at, now);
            return;
        }
        for above in self.player.queue.drain(..at).collect::<Vec<_>>() {
            self.engine(PlayerCommand::RemoveNextTrack {
                index: 0,
                uri: above.song.uri,
            });
        }
        self.next(now);
        self.queue_seq += 1;
        self.queue_held = Some(now + CATCHES_UP);
    }

    /// Jumps on another device: by the song's name if its page allows that,
    /// and song by song otherwise.
    fn jump_there(&mut self, at: usize, now: Instant) {
        let context = self.player.context.clone();
        let context = context.filter(|_| !self.player.is_dj());
        let named = context.filter(|uri| matches!(uri_kind(uri), Some("playlist" | "album")));
        if let Some(context) = named
            && at > 0
            && !self.player.queue[at].added
        {
            let song = self.player.queue[at].song.clone();
            let after = self.player.queue.iter().skip(at + 1);
            let after = after.map(|queued| queued.song.clone()).collect();
            let load = LoadSpec {
                context_uri: Some(context.clone()),
                offset_uri: Some(song.uri.clone()),
                play: true,
                ..LoadSpec::default()
            };
            self.player.play(song, Some(context), None, after, now);
            self.load(load, false);
            self.follow_row();
            self.started(now);
            return;
        }
        for _ in 0..=at.min(MOST_SKIPS) {
            self.next(now);
        }
    }

    pub fn queue_remove(&mut self, id: &str, now: Instant) {
        let Some(index) = self.queue_position(id) else {
            return;
        };
        if !self.player.queue[index].added || !self.owns_queue() {
            return;
        }
        if let Some(gone) = self.player.queue.remove(index) {
            self.engine(PlayerCommand::RemoveNextTrack {
                index,
                uri: gone.song.uri,
            });
            self.queue_changed(now);
        }
    }

    pub fn queue_clear(&mut self, now: Instant) {
        if !self.player.queue.iter().any(|queued| queued.added) || !self.owns_queue() {
            return;
        }
        self.player.queue.retain(|queued| !queued.added);
        self.engine(PlayerCommand::ClearQueue);
        self.queue_changed(now);
    }

    /// Moves a song before another, or to the end.
    pub fn queue_move(&mut self, id: &str, before: Option<&str>, now: Instant) {
        let Some(from) = self.queue_position(id) else {
            return;
        };
        let to = match before {
            Some(before) => match self.queue_position(before) {
                Some(to) => to,
                None => return,
            },
            None => self.player.queue.len(),
        };
        if to == from || to == from + 1 || !self.owns_queue() {
            return;
        }
        let mut order: Vec<usize> = (0..self.player.queue.len()).collect();
        order.remove(from);
        order.insert(if to > from { to - 1 } else { to }, from);

        // The playing page goes on in its own order, so the end of the new
        // order can stay the page's as far as it still agrees with that. All
        // above it has to be the listener's.
        let mut own = order.len();
        while own > 0
            && !self.player.queue[order[own - 1]].added
            && order.get(own).is_none_or(|&next| order[own - 1] < next)
        {
            own -= 1;
        }
        let mut taken: Vec<usize> = order[..own]
            .iter()
            .copied()
            .filter(|&at| !self.player.queue[at].added)
            .collect();
        taken.sort_unstable_by(|a, b| b.cmp(a));
        for index in taken {
            let uri = self.player.queue[index].song.uri.clone();
            self.engine(PlayerCommand::RemoveNextTrack { index, uri });
        }
        if self.player.queue.iter().any(|queued| queued.added) {
            self.engine(PlayerCommand::ClearQueue);
        }
        let queue: Vec<_> = order
            .iter()
            .map(|&at| self.player.queue[at].clone())
            .collect();
        self.player.queue = queue.into();
        for at in 0..own {
            self.player.queue[at].added = true;
            let uri = self.player.queue[at].song.uri.clone();
            self.engine(PlayerCommand::AddToQueue(uri));
        }
        self.queue_changed(now);
    }

    /// Spotify's answer about what comes next.
    pub(super) fn queue_arrived(&mut self, mut songs: Vec<Song>, now: Instant) {
        if self.away()
            && self.player.repeat == RepeatMode::Off
            && let Some(current) = &self.player.song
        {
            let own = |song: &&Song| {
                let mut queue = self.player.queue.iter();
                queue.any(|queued| queued.added && queued.song.uri == song.uri)
            };
            let queued = songs.iter().take_while(own).count();
            adding::drop_repeats(&mut songs, queued, &current.uri);
        }
        if self.queue_held.is_some_and(|until| now < until) && !self.queue_agrees(&songs) {
            self.queue_at = Some(now + QUEUE_RESTS);
            return;
        }
        self.queue_held = None;
        self.dirty.queue |= self.player.adopt_queue(songs);
    }

    fn queue_agrees(&self, songs: &[Song]) -> bool {
        let queue = &self.player.queue;
        if queue.is_empty() {
            return songs.is_empty();
        }
        let added = queue.iter().take_while(|queued| queued.added).count();
        let compared = queue.len().min(added + COMPARED);
        songs.len() >= compared
            && queue
                .iter()
                .zip(songs)
                .take(compared)
                .all(|(queued, song)| queued.song.uri == song.uri)
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::*;
    use super::*;

    /// "a" plays, "x" and "y" are queued, "b", "c" and "d" follow.
    pub fn playing(now: Instant) -> State {
        let mut state = opened(now);
        state.play_row("r0", now);
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        for name in ["x", "y"] {
            state.player.add_to_queue(Song {
                uri: format!("spotify:track:{name}"),
                name: name.to_string(),
                ..Song::default()
            });
        }
        commands(&mut state);
        assert_eq!(upcoming(&state), ["x*", "y*", "b", "c", "d"]);
        state
    }

    #[test]
    fn the_queue_shows_which_of_its_songs_are_liked() {
        let now = Instant::now();
        let mut state = playing(now);
        let songs = ["m", "n"].map(|name| Song {
            uri: format!("spotify:track:{name}"),
            name: name.to_string(),
            ..Song::default()
        });
        state.queue_arrived(songs.to_vec(), now);
        state.ask_liked();
        let asked = commands(&mut state).into_iter().any(|command| {
            matches!(command, Command::Api(ApiRequest::Contains { uris })
                if uris.contains(&"spotify:track:n".to_string()))
        });
        assert!(asked);
        state.dirty = Dirty::default();
        state.contained("spotify:track:n".to_string(), true);
        assert!(state.dirty.queue);
    }

    pub fn upcoming(state: &State) -> Vec<String> {
        let queue = state.player.queue.iter();
        queue
            .map(|queued| {
                format!(
                    "{}{}",
                    queued.song.name,
                    if queued.added { "*" } else { "" }
                )
            })
            .collect()
    }

    pub fn id(state: &State, name: &str) -> String {
        let mut queue = state.player.queue.iter();
        format!("q{}", queue.find(|q| q.song.name == name).unwrap().id)
    }

    pub fn sent(state: &mut State) -> Vec<String> {
        let short = |uri: &str| uri.replace("spotify:track:", "");
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Player(PlayerCommand::RemoveNextTrack { index, uri }) => {
                    Some(format!("-{index}{}", short(&uri)))
                }
                Command::Player(PlayerCommand::AddToQueue(uri)) => {
                    Some(format!("+{}", short(&uri)))
                }
                Command::Player(PlayerCommand::ClearQueue) => Some("clear".to_string()),
                Command::Player(PlayerCommand::Next) => Some("next".to_string()),
                _ => None,
            })
            .collect()
    }

    fn move_to(state: &mut State, name: &str, before: Option<&str>, now: Instant) {
        let (moved, before) = (id(state, name), before.map(|name| id(state, name)));
        state.queue_move(&moved, before.as_deref(), now);
    }

    #[test]
    fn jumping_drops_the_songs_above() {
        let now = Instant::now();
        let mut state = playing(now);
        let b = id(&state, "b");
        state.queue_play(&b, now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "b");
        assert_eq!(upcoming(&state), ["c", "d"]);
        assert_eq!(sent(&mut state), ["-0x", "-0y", "next"]);
        assert_eq!(state.playing_row(), Some(1));
    }

    #[test]
    fn only_added_songs_are_removed_and_cleared() {
        let now = Instant::now();
        let mut state = playing(now);
        let (y, c) = (id(&state, "y"), id(&state, "c"));
        state.queue_remove(&c, now);
        assert!(sent(&mut state).is_empty());
        state.queue_remove(&y, now);
        assert_eq!(upcoming(&state), ["x*", "b", "c", "d"]);
        assert_eq!(sent(&mut state), ["-1y"]);
        state.queue_clear(now);
        assert_eq!(upcoming(&state), ["b", "c", "d"]);
        assert_eq!(sent(&mut state), ["clear"]);
    }

    #[test]
    fn moving_an_added_song_adds_them_again_in_order() {
        let now = Instant::now();
        let mut state = playing(now);
        move_to(&mut state, "y", Some("x"), now);
        assert_eq!(upcoming(&state), ["y*", "x*", "b", "c", "d"]);
        assert_eq!(sent(&mut state), ["clear", "+y", "+x"]);
        // Dropped where it already is.
        move_to(&mut state, "y", Some("x"), now);
        assert!(sent(&mut state).is_empty());
    }

    #[test]
    fn moving_a_song_of_the_page_takes_what_is_above_along() {
        let now = Instant::now();
        let mut state = playing(now);
        move_to(&mut state, "d", Some("c"), now);
        assert_eq!(upcoming(&state), ["x*", "y*", "b*", "d*", "c"]);
        assert_eq!(
            sent(&mut state),
            ["-4d", "-2b", "clear", "+x", "+y", "+b", "+d"]
        );
        let mut state = playing(now);
        move_to(&mut state, "x", None, now);
        assert_eq!(upcoming(&state), ["y*", "b*", "c*", "d*", "x*"]);
    }

    #[test]
    fn an_older_queue_does_not_undo_a_change() {
        let now = Instant::now();
        let mut state = playing(now);
        let songs = |names: &[&str]| {
            let song = |name: &&str| Song {
                uri: format!("spotify:track:{name}"),
                name: name.to_string(),
                ..Song::default()
            };
            names.iter().map(song).collect::<Vec<_>>()
        };
        state.queue_clear(now);
        state.queue_arrived(songs(&["x", "y", "b", "c", "d"]), now);
        assert_eq!(upcoming(&state), ["b", "c", "d"]);
        assert!(state.queue_at.is_some(), "asked again");
        state.queue_arrived(songs(&["b", "c", "d", "e"]), now);
        assert_eq!(upcoming(&state), ["b", "c", "d", "e"]);
        state.queue_clear(now);
        // Much later, Spotify is right whatever it says.
        state.queue_arrived(songs(&["z"]), now + CATCHES_UP);
        assert_eq!(upcoming(&state), ["z"]);
    }
}
