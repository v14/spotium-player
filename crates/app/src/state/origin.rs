//! What the song on is from, when the engine knows better: Spotify's own app
//! started something on this computer, or a press came true after it was
//! given up. Without this the song would be shown as from what was on before.

use std::time::{Duration, Instant};

use spotium_engine::made_for_you::DJ_URI;
use spotium_engine::origin;
use spotium_engine::player::Playback;

use super::*;

/// For this long after a start the engine may still name what was on before.
const LATE: Duration = Duration::from_secs(3);

#[derive(Default)]
pub(super) struct Origin {
    /// The address that was loaded last, and the page it is shown as.
    named: Option<(String, Option<String>)>,
    /// What played before the last load, which says nothing about the new
    /// one. The time is set once the new song is on.
    doubted: Option<(String, Option<Instant>)>,
    /// The address and name of the song in DJ's set that was to go on from
    /// its middle.
    goes_on: Option<(String, String)>,
}

impl Origin {
    pub fn deadline(&self) -> Option<Instant> {
        self.doubted.as_ref()?.1
    }
}

/// The page of an address the engine plays from. `None` when it has none.
fn page_of(context: &str) -> Option<String> {
    if context.ends_with(":collection") {
        return Some(LIKED.to_string());
    }
    let page = matches!(
        uri_kind(context),
        Some("playlist" | "album" | "artist" | "show")
    );
    page.then(|| context.to_string())
}

impl State {
    /// Something is about to be loaded, and the player shows it already.
    pub(super) fn origin_asked(&mut self, load: &LoadSpec) {
        let context = self.player.context.clone();
        self.origin.named = load.context_uri.clone().map(|address| (address, context));
        let before = self.local.context.clone().filter(|_| !self.away());
        self.origin.doubted = before.map(|context| (context, None));
        self.origin_goes_on(load);
        if load.context_uri.as_deref() == Some(DJ_URI) {
            log::debug!(
                "DJ is asked for: from the middle of a song {}, player ready {}, elsewhere {}",
                load.position_ms > 0,
                self.engine_ready,
                self.away()
            );
        }
    }

    /// Notes the song of DJ's set a load goes on with.
    pub(super) fn origin_goes_on(&mut self, load: &LoadSpec) {
        let middle = load.context_uri.as_deref() == Some(DJ_URI) && load.position_ms > 0;
        let song = self.player.song.as_ref().filter(|_| middle);
        self.origin.goes_on = song.map(|song| (song.uri.clone(), song.name.clone()));
    }

    /// The engine says what the song on is from.
    pub(super) fn origin_reported(&mut self, said: Option<&str>, now: Instant) {
        let Some(said) = said else { return };
        if !self.player.settled() || self.player.song.is_none() {
            return;
        }
        if let Some((before, until)) = &mut self.origin.doubted {
            if before == said && now < *until.get_or_insert(now + LATE) {
                return;
            }
            self.origin.doubted = None;
        }
        if uri_kind(said) == Some("web-api") {
            // Its page did not have the song, so the player got the songs
            // themselves. Nothing follows them on its own.
            self.plain_list = true;
        }
        let named = self.origin.named.as_ref();
        let page = match named.filter(|(address, _)| address == said) {
            Some((_, page)) => page.clone(),
            None => match page_of(said) {
                Some(page) => Some(page),
                // A list of songs has no page, but it is never DJ's.
                None if self.player.is_dj() && uri_kind(said) == Some("web-api") => None,
                None => return,
            },
        };
        if page == self.player.context {
            return;
        }
        log::debug!(
            "shown as from {}, but plays from {}",
            self.player
                .context
                .as_deref()
                .map_or("nothing", origin::kind),
            origin::kind(said)
        );
        self.plain_list = page.is_none();
        self.mixed = None;
        self.player.comes_from(page, now);
        if self.player.is_dj() {
            // Its own order is not what the listener wants after it.
            self.player.shuffle = self.settings.shuffle;
            self.player.repeat = RepeatMode::from_api(&self.settings.repeat);
        }
        self.follow_row();
        self.queue_at = Some(now + QUEUE_RESTS);
        self.dirty.player = true;
        self.dirty.queue = true;
    }

    /// Spotify had dropped the set DJ was to go on with, and another song is
    /// on at the old one's second: it starts from its beginning.
    pub(super) fn origin_starts_over(&mut self, now: Instant) {
        if self.origin.goes_on.is_none() || self.away() || !self.player.settled() {
            return;
        }
        let Some(track) = &self.local.track else {
            return;
        };
        if !matches!(self.local.playback, Playback::Playing | Playback::Paused) {
            return;
        }
        let Some((uri, name)) = self.origin.goes_on.take() else {
            return;
        };
        // Spotify can swap a song for the same one at another address.
        if track.uri == uri || track.title == name {
            return;
        }
        log::debug!("DJ goes on with a new set");
        self.seek(0, now);
    }

    pub(super) fn origin_tick(&mut self, now: Instant) {
        if self.origin.deadline().is_none_or(|at| now < at) {
            return;
        }
        self.origin.doubted = None;
        if !self.away() && !self.is_left() {
            let said = self.local.context.clone();
            self.origin_reported(said.as_deref(), now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    const LIKED_THERE: &str = "spotify:user:me:collection";

    fn plays(state: &mut State, song: &str, sequence: u64, from: Option<&str>, now: Instant) {
        let mut on = engine(Some(song), sequence);
        on.context = from.map(str::to_string);
        state.event(Event::Local(Box::new(on)), now);
    }

    /// Liked Songs on, as after pressing its play button.
    fn liked(now: Instant) -> State {
        let mut state = opened(now);
        state.play_uri(LIKED, now);
        plays(&mut state, "old", 1, Some(LIKED_THERE), now);
        commands(&mut state);
        assert_eq!(state.player.context.as_deref(), Some(LIKED));
        state
    }

    #[test]
    fn dj_started_from_spotifys_own_app_is_dj_here() {
        let now = Instant::now();
        let mut state = liked(now);
        // The song is known a moment before what it plays from.
        plays(&mut state, "picked", 2, None, now);
        state.dirty = Dirty::default();
        plays(&mut state, "picked", 2, Some(DJ_URI), now);
        assert!(state.player.is_dj() && state.dirty.player);
        let load = state.playing_now(now).unwrap();
        assert_eq!(load.context_uri.as_deref(), Some(DJ_URI));
        state.dj_next(now);
        let jump = |one: &Command| matches!(one, Command::Player(PlayerCommand::DjJump));
        assert!(commands(&mut state).iter().any(jump));
    }

    #[test]
    fn djs_order_is_not_the_listeners_wish() {
        let now = Instant::now();
        let mut state = liked(now);
        state.shuffle(true, now);
        let later = now + LATE + LATE;
        plays(&mut state, "picked", 2, None, later);
        plays(&mut state, "picked", 2, Some(DJ_URI), later);
        assert!(!state.player.shuffles());
        state.play_uri(LIST_URI, later);
        assert!(state.player.shuffles());
    }

    #[test]
    fn dj_that_starts_after_it_was_given_up_is_dj() {
        let now = Instant::now();
        let mut state = liked(now);
        state.play_uri(DJ_URI, now);
        let late = now + Duration::from_secs(16);
        state.tick(late);
        assert_eq!(state.player.context.as_deref(), Some(LIKED));
        assert!(state.notice.is_some(), "and that is said");
        plays(&mut state, "picked", 2, Some(DJ_URI), late);
        assert!(state.player.is_dj());
    }

    #[test]
    fn dj_that_starts_after_an_error_is_dj() {
        let now = Instant::now();
        let mut state = liked(now);
        state.play_uri(DJ_URI, now);
        let mut failed = engine(Some("old"), 1);
        failed.context = Some(LIKED_THERE.to_string());
        failed.error = Some("a song could not be loaded".to_string());
        state.event(Event::Local(Box::new(failed)), now);
        assert_eq!(state.player.context.as_deref(), Some(LIKED));
        plays(&mut state, "picked", 2, Some(DJ_URI), now);
        assert!(state.player.is_dj());
    }

    #[test]
    fn a_song_in_both_places_does_not_flicker() {
        let now = Instant::now();
        let mut state = liked(now);
        state.play_uri(DJ_URI, now);
        // DJ picked the song that was on. The engine is a moment behind.
        plays(&mut state, "old", 2, Some(LIKED_THERE), now);
        assert!(state.player.is_dj());
        plays(&mut state, "old", 2, Some(DJ_URI), now);
        assert!(state.player.is_dj());
        // Now it is news.
        plays(&mut state, "old", 3, Some(LIKED_THERE), now);
        assert_eq!(state.player.context.as_deref(), Some(LIKED));
    }

    #[test]
    fn what_the_engine_keeps_saying_is_believed_in_the_end() {
        let now = Instant::now();
        let mut state = liked(now);
        state.play_uri(DJ_URI, now);
        plays(&mut state, "other", 2, Some(LIKED_THERE), now);
        assert!(state.player.is_dj());
        assert_eq!(state.origin.deadline(), Some(now + LATE));
        state.tick(now + LATE);
        assert_eq!(state.player.context.as_deref(), Some(LIKED));
        assert_eq!(state.origin.deadline(), None);
    }

    #[test]
    fn our_own_lists_keep_their_page() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r1", now);
        plays(&mut state, "b", 1, Some(LIST_URI), now);
        assert_eq!(state.player.context.as_deref(), Some(LIST_URI));
        assert_eq!(state.player.position_in_page, Some(1));
        // A page played song by song, and a station after its end.
        for other in ["spotify:web-api", "spotify:station:track:b"] {
            plays(&mut state, "b", 1, Some(other), now);
            assert_eq!(state.player.context.as_deref(), Some(LIST_URI));
        }
        // A song played alone has no page.
        state.play_song("spotify:track:c", now);
        plays(&mut state, "c", 2, Some("spotify:web-api"), now);
        assert_eq!(state.player.context, None);
    }

    #[test]
    fn a_page_that_lacked_the_song_is_a_plain_list_from_then_on() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r1", now);
        plays(&mut state, "b", 1, Some(LIST_URI), now);
        assert!(!state.plain_list);
        // The player got the songs themselves: Spotify adds none at the end,
        // and a restart must not ask for the page again.
        plays(&mut state, "b", 1, Some("spotify:web-api"), now);
        assert!(state.plain_list);
        let load = state.playing_now(now).unwrap();
        assert_eq!(load.context_uri, None);
        assert_eq!(load.uris[0], "spotify:track:b");
    }

    #[test]
    fn a_list_of_songs_is_not_djs() {
        let now = Instant::now();
        let mut state = liked(now);
        plays(&mut state, "picked", 2, Some(DJ_URI), now);
        plays(&mut state, "sent", 3, Some("spotify:web-api"), now);
        assert_eq!(state.player.context, None);
    }

    #[test]
    fn dj_is_written_down_and_goes_on_as_dj() {
        let now = Instant::now();
        let mut state = liked(now);
        plays(&mut state, "picked", 2, Some(DJ_URI), now);
        state.out.clear();
        state.keep_place(now);
        let text = state.out.iter().find_map(|out| match out {
            Out::Write(_, text) => Some(text.clone()),
            _ => None,
        });
        assert!(text.unwrap().contains(DJ_URI));
    }

    /// DJ put down in the middle of "x", as after a restart, and played.
    fn goes_on(now: Instant) -> State {
        let mut state = opened(now);
        let song = Song {
            uri: "spotify:track:x".to_string(),
            name: "x".to_string(),
            duration_ms: 100_000,
            ..Song::default()
        };
        let dj = Some(DJ_URI.to_string());
        state
            .player
            .put_down(song, dj, false, Vec::new(), 40_000, now);
        state.left_here();
        state.toggle(now);
        let sent = loads(&mut state);
        assert_eq!(sent[0].position_ms, 40_000);
        state
    }

    fn seeks(state: &mut State) -> usize {
        let start = |one: &Command| matches!(one, Command::Player(PlayerCommand::Seek(0)));
        commands(state).iter().filter(|one| start(one)).count()
    }

    #[test]
    fn a_new_set_starts_at_the_beginning_of_its_song() {
        let now = Instant::now();
        let mut state = goes_on(now);
        let mut on = engine(Some("fresh"), 1);
        on.context = Some(DJ_URI.to_string());
        on.position_ms = 40_000;
        state.event(Event::Local(Box::new(on.clone())), now);
        assert_eq!(seeks(&mut state), 1);
        assert_eq!(state.player.position_ms(now), 0);
        assert!(state.player.is_dj());
        state.event(Event::Local(Box::new(on)), now);
        assert_eq!(seeks(&mut state), 0, "once");
    }

    #[test]
    fn a_set_that_is_still_there_goes_on_at_its_second() {
        let now = Instant::now();
        let mut state = goes_on(now);
        plays(&mut state, "x", 1, Some(DJ_URI), now);
        assert_eq!(seeks(&mut state), 0);
        plays(&mut state, "y", 2, Some(DJ_URI), now);
        assert_eq!(seeks(&mut state), 0, "the next song is no new set");
    }
}
