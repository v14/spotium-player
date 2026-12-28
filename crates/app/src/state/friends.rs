//! What friends listen to. Only the player's session can read it.

use std::time::{Duration, Instant};

use spotium_engine::session_reads::FriendActivity;

use super::*;

/// Spotify pushes nothing about friends: while somebody looks, they are read
/// often enough to be nearly live.
const WATCHED: Duration = Duration::from_secs(15);
const EVERY: Duration = Duration::from_secs(180);
/// After signing in, the rest comes first.
const FIRST: Duration = Duration::from_secs(3);

pub struct Friends {
    /// `None` until they were read.
    pub list: Option<Vec<FriendActivity>>,
    generation: u64,
    at: Option<Instant>,
    read_at: Option<Instant>,
    /// Whether the list can be seen, and the window it is in.
    shown: bool,
    window: bool,
}

impl Default for Friends {
    fn default() -> Self {
        Self {
            list: None,
            generation: 0,
            at: None,
            read_at: None,
            shown: false,
            window: true,
        }
    }
}

impl Friends {
    pub(super) fn is_window_shown(&self) -> bool {
        self.window
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        self.at
    }

    /// What outlasts an account: what is on screen.
    pub(super) fn forgotten(&self) -> Self {
        Self {
            shown: self.shown,
            window: self.window,
            ..Self::default()
        }
    }

    fn every(&self) -> Duration {
        if self.shown && self.window {
            WATCHED
        } else {
            EVERY
        }
    }
}

impl State {
    /// The session is there: friends can be read from now on.
    pub(super) fn follow_friends(&mut self, now: Instant) {
        if self.friends.at.is_none() {
            self.friends.at = Some(now + FIRST);
        }
    }

    pub fn friends_shown(&mut self, on: bool, now: Instant) {
        self.friends.shown = on;
        self.pace_friends(now);
    }

    /// Whether the window can be seen at all.
    pub fn window_shown(&mut self, on: bool, now: Instant) {
        self.friends.window = on;
        if on {
            self.files_seen(now);
        }
        self.pace_friends(now);
    }

    fn pace_friends(&mut self, now: Instant) {
        let friends = &mut self.friends;
        if friends.at.is_some()
            && let Some(read_at) = friends.read_at
        {
            friends.at = Some((read_at + friends.every()).max(now));
        }
    }

    /// The network is back, and what is shown is from before it went.
    pub(super) fn friends_again(&mut self, now: Instant) {
        if self.friends.at.is_some() {
            self.friends.at = Some(now);
        }
    }

    pub(super) fn friends_tick(&mut self, now: Instant) {
        if self.friends.at.is_none_or(|at| now < at) {
            return;
        }
        if !self.engine_ready {
            self.friends.at = None;
            return;
        }
        self.friends.read_at = Some(now);
        self.friends.at = Some(now + self.friends.every());
        self.friends.generation = self.next_generation();
        self.command(Command::FriendActivity(self.friends.generation));
    }

    pub(super) fn friends_arrived(
        &mut self,
        generation: u64,
        result: Result<Vec<FriendActivity>, String>,
    ) {
        if generation != self.friends.generation {
            return;
        }
        match result {
            Ok(list) => {
                self.dirty.friends |= self.friends.list.as_ref() != Some(&list);
                self.friends.list = Some(list);
            }
            Err(error) => log::info!("what friends play could not be read: {error}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn asked(state: &mut State) -> Option<u64> {
        commands(state)
            .into_iter()
            .find_map(|command| match command {
                Command::FriendActivity(generation) => Some(generation),
                _ => None,
            })
    }

    #[test]
    fn friends_stay_while_a_later_read_fails() {
        let now = Instant::now();
        let mut state = opened(now);
        state.tick(now + FIRST);
        let generation = asked(&mut state).unwrap();
        let friend = FriendActivity {
            user_uri: "spotify:user:ana".to_string(),
            user_name: "Ana".to_string(),
            image_url: None,
            timestamp_ms: 1,
            playing: true,
            track_uri: "spotify:track:a".to_string(),
            track_name: "a".to_string(),
            artist_uri: None,
            artist_name: "Artist".to_string(),
            album_uri: None,
            cover_url: None,
            context_uri: None,
            context_name: None,
        };
        let answer = |result| Event::FriendActivity { generation, result };
        state.event(answer(Ok(vec![friend])), now);
        assert!(state.dirty.friends);
        state.tick(now + FIRST + EVERY);
        let generation = asked(&mut state).unwrap();
        state.event(
            Event::FriendActivity {
                generation,
                result: Err("no".to_string()),
            },
            now,
        );
        assert_eq!(state.friends.list.as_ref().map(Vec::len), Some(1));
        state.sign_out();
        assert!(state.friends.list.is_none());
    }

    #[test]
    fn friends_are_nearly_live_while_somebody_looks() {
        let start = Instant::now();
        let mut state = opened(start);
        let read = start + FIRST;
        state.tick(read);
        assert!(asked(&mut state).is_some());
        let at = |state: &mut State, seconds: u64| {
            state.tick(read + Duration::from_secs(seconds));
            asked(state).is_some()
        };
        assert!(!at(&mut state, 20), "nobody looks");
        // Opened, what is there is too old already.
        state.friends_shown(true, read + Duration::from_secs(20));
        assert!(at(&mut state, 20));
        assert!(!at(&mut state, 34));
        assert!(at(&mut state, 35));
        // Behind other windows, or closed to the menu bar.
        state.window_shown(false, read + Duration::from_secs(36));
        assert!(!at(&mut state, 60));
        state.window_shown(true, read + Duration::from_secs(61));
        assert!(at(&mut state, 61));
        state.friends_shown(false, read + Duration::from_secs(62));
        assert!(!at(&mut state, 200));
        assert!(at(&mut state, 61 + 180));
    }

    #[test]
    fn without_the_engine_nobody_is_asked_for() {
        let now = Instant::now();
        let mut state = connected(now);
        state.tick(now + EVERY);
        assert!(asked(&mut state).is_none());
    }
}
