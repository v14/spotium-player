//! Songs Spotify does not give out: why, and a new connection when that
//! happens too often.

use std::time::{Duration, Instant};

use spotium_engine::player::AUDIO_KEY_REFUSED;

use super::*;

/// This many refusals within that time are the connection's fault.
const TOO_MANY: usize = 3;
const WITHIN: Duration = Duration::from_secs(20);
/// Not sooner after the last time, or a real outage would loop.
const AGAIN: Duration = Duration::from_secs(60);
/// What the engine says before the address of a song it could not get.
const NOT_AVAILABLE: &str = "This item isn't available: ";

#[derive(Default)]
pub(super) struct Trouble {
    refused: Vec<Instant>,
    reconnected: Option<Instant>,
}

impl State {
    /// Says what the engine could not do, once, unless the music is on
    /// another device.
    pub(super) fn trouble(&mut self, before: Option<&str>, now: Instant) {
        let Some(error) = self.local.error.clone() else {
            return;
        };
        if self.away() || before == Some(error.as_str()) {
            return;
        }
        let refused = error.strip_prefix(NOT_AVAILABLE);
        let text = if let Some(uri) = refused {
            match self.name_of(uri) {
                Some(name) => format!("Spotify isn't offering {name} right now"),
                None => "Spotify isn't offering this song right now".to_string(),
            }
        } else if error == AUDIO_KEY_REFUSED {
            "Spotify won't let this computer play this song right now. Try again later, or play \
             it on another device"
                .to_string()
        } else {
            error.clone()
        };
        if refused.is_none() || !self.refused_again(now) {
            self.say(text, true);
            return;
        }
        self.say(
            "Spotify stopped sending songs. Connecting to it again",
            true,
        );
        self.command(Command::Reconnect);
    }

    /// Counts a refusal. Whether it is time for a new connection.
    fn refused_again(&mut self, now: Instant) -> bool {
        let trouble = &mut self.trouble;
        trouble
            .refused
            .retain(|&at| now.saturating_duration_since(at) < WITHIN);
        trouble.refused.push(now);
        let lately = trouble
            .reconnected
            .is_some_and(|at| now.saturating_duration_since(at) < AGAIN);
        if trouble.refused.len() < TOO_MANY || lately {
            return false;
        }
        trouble.refused.clear();
        trouble.reconnected = Some(now);
        true
    }

    fn name_of(&self, uri: &str) -> Option<String> {
        let queue = self.player.queue.iter().map(|queued| &queued.song);
        let pages = self.page.iter().chain(&self.recent);
        let songs = pages.flat_map(|page| (0..page.total()).filter_map(|at| page.song(at)));
        self.player
            .song
            .iter()
            .chain(queue)
            .chain(songs)
            .find(|song| song.uri == uri && !song.name.is_empty())
            .map(|song| song.name.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use spotium_engine::player::Playback;

    fn refusal(state: &mut State, uri: &str, now: Instant) -> bool {
        let mut local = engine(Some("a"), 1);
        local.error = Some(format!("{NOT_AVAILABLE}spotify:track:{uri}"));
        state.event(Event::Local(Box::new(local)), now);
        let sent = commands(state);
        sent.iter()
            .any(|command| matches!(command, Command::Reconnect))
    }

    fn said(state: &State) -> &str {
        let notice = state.notice.as_ref().unwrap();
        assert!(notice.error);
        &notice.text
    }

    #[test]
    fn a_song_that_cannot_play_is_named_once() {
        let now = Instant::now();
        let mut state = opened(now);
        assert!(!refusal(&mut state, "b", now));
        assert_eq!(said(&state), "Spotify isn't offering b right now");
        let id = state.notice.as_ref().unwrap().id;
        refusal(&mut state, "b", now);
        assert_eq!(state.notice.as_ref().unwrap().id, id, "not news");

        let mut local = engine(Some("a"), 1);
        local.error = Some(AUDIO_KEY_REFUSED.to_string());
        state.event(Event::Local(Box::new(local)), now);
        assert!(said(&state).contains("another device"));
    }

    #[test]
    fn three_refusals_in_a_row_connect_again_but_not_over_and_over() {
        let now = Instant::now();
        let mut state = opened(now);
        let after = |seconds| now + Duration::from_secs(seconds);
        assert!(!refusal(&mut state, "a", now));
        assert!(!refusal(&mut state, "b", after(12)));
        assert!(!refusal(&mut state, "c", after(24)), "the first is old");
        assert!(refusal(&mut state, "d", after(25)));
        let more = ["a", "b", "c", "d", "a", "b"];
        for (at, uri) in more.into_iter().enumerate() {
            assert!(!refusal(&mut state, uri, after(26 + at as u64)));
        }
        assert!(!refusal(&mut state, "c", after(90)));
        assert!(!refusal(&mut state, "d", after(91)));
        assert!(refusal(&mut state, "a", after(92)));
    }

    /// The engine after its queue ended.
    fn ended(state: &mut State, now: Instant) {
        let mut local = engine(Some("d"), 1);
        local.playback = Playback::Stopped;
        state.event(Event::Local(Box::new(local)), now);
        commands(state);
    }

    fn at_the_end(now: Instant) -> State {
        let mut state = opened(now);
        state.play_row("r3", now);
        state.event(Event::Local(Box::new(engine(Some("d"), 1))), now);
        commands(&mut state);
        state
    }

    #[test]
    fn play_plays_again_after_the_end() {
        let now = Instant::now();
        let mut state = at_the_end(now);
        ended(&mut state, now);
        assert!(!state.player.playing);
        state.toggle(now);
        let sent = loads(&mut state);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].offset_uri.as_deref(), Some("spotify:track:d"));
        assert!(sent[0].play && state.player.playing);
        assert!(!state.player.running(), "the clock waits for the sound");
        // It is on its way: another press is not another load.
        state.toggle(now);
        state.toggle(now);
        assert!(loads(&mut state).is_empty());
    }

    #[test]
    fn next_at_the_end_does_not_wait_for_a_song() {
        let now = Instant::now();
        let mut state = at_the_end(now);
        state.next(now);
        ended(&mut state, now);
        assert!(!state.player.playing);
        assert!(state.player.settled());
        state.next(now);
        assert!(commands(&mut state).is_empty());
        assert!(!state.player.playing);
    }
}
