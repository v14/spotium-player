//! Spotify's DJ: a list that makes itself while it plays, with a voice
//! between the songs. It has no songs to show or to choose from, and its own
//! order, so shuffling and repeating rest while it plays.

use std::time::Instant;

use spotium_engine::made_for_you::DJ_URI;

use super::*;

impl State {
    /// Plays DJ, or goes on with it.
    pub(super) fn play_dj(&mut self, now: Instant) {
        if self.player.is_dj() {
            if self.player.playing {
                return;
            }
            if self.player.song.is_some() {
                self.toggle(now);
                return;
            }
        }
        self.start_dj(now);
    }

    fn start_dj(&mut self, now: Instant) {
        if !self.dj_can_start(now) {
            return;
        }
        self.player.play_unknown(Some(DJ_URI.to_string()), now);
        let load = LoadSpec {
            context_uri: Some(DJ_URI.to_string()),
            play: true,
            ..LoadSpec::default()
        };
        self.load(load, false);
        self.started(now);
    }

    /// Only this computer can start DJ. A device that rests is no obstacle.
    fn dj_can_start(&mut self, now: Instant) -> bool {
        if !self.away() || self.take_from_paused(now) {
            return true;
        }
        let name = self.other_device().unwrap_or("another device");
        self.say(
            format!("Your music is on {name}. DJ can only start on this computer"),
            false,
        );
        log::debug!("DJ was not started: another device plays");
        false
    }

    /// Nothing came of it in time, and the engine had nothing to say either.
    pub(super) fn dj_gave_up(&mut self) {
        // Then the player itself is what it waits for.
        if self.pending_load.is_some() {
            return;
        }
        log::debug!("DJ did not start in time");
        self.say("DJ did not answer. Try again", true);
    }

    /// Another mood, artist or time, which Spotify picks.
    pub fn dj_next(&mut self, now: Instant) {
        if !self.player.is_dj() {
            return;
        }
        if !self.dj_can_start(now) {
            return;
        }
        // The one asked for just now is still on its way.
        if self.player.is_asking() || self.pending_load.is_some() {
            return;
        }
        if self.is_left() || self.is_idle() || !self.player.playing || self.options.is_restarting()
        {
            self.start_dj(now);
            return;
        }
        self.player.play_unknown(Some(DJ_URI.to_string()), now);
        self.engine(PlayerCommand::DjJump);
        self.started(now);
    }

    /// DJ with the song that is on, for a player that does not have it yet.
    pub(super) fn dj_again(&self, now: Instant) -> Option<LoadSpec> {
        let song = self.player.song.as_ref().filter(|_| self.player.is_dj())?;
        let mut load = LoadSpec {
            context_uri: Some(DJ_URI.to_string()),
            offset_uri: Some(song.uri.clone()),
            position_ms: self.player.position_ms(now),
            play: self.player.playing,
            ..LoadSpec::default()
        };
        if self.player.aside {
            // The listener's own song is not in DJ's list. The next one is.
            let mut queue = self.player.queue.iter();
            let next = queue.find(|queued| !queued.added);
            load.offset_uri = next.map(|queued| queued.song.uri.clone());
            load.position_ms = 0;
        }
        keep_order(&mut load);
        Some(load)
    }

    /// What a player shows with nothing on while DJ picks its first song.
    pub fn dj_coming(&self) -> Option<Song> {
        if self.player.song.is_some() || !self.player.dj_asked() {
            return None;
        }
        let card = self.home.cards().find(|card| card.uri == DJ_URI);
        let image = card.and_then(|card| card.image.clone());
        Some(Song {
            uri: DJ_URI.to_string(),
            name: "DJ".to_string(),
            large_image: image.clone(),
            image,
            ..Song::default()
        })
    }

    /// What is known of DJ's page: Spotify has a card for it, but no songs.
    pub(super) fn introduce_dj(&mut self) {
        let Some(card) = self.home.cards().find(|card| card.uri == DJ_URI).cloned() else {
            return;
        };
        let Some(page) = self.page.as_mut().filter(|page| page.is_dj()) else {
            return;
        };
        if page.image.is_none() {
            page.image = card.image;
        }
        if page.description.is_none() {
            page.description = card.subtitle;
        }
    }
}

/// DJ is never shuffled or repeated.
pub(super) fn keep_order(load: &mut LoadSpec) -> bool {
    let dj = load.context_uri.as_deref() == Some(DJ_URI);
    if dj {
        load.shuffle = Some(false);
        load.repeat = Some(RepeatMode::Off);
    }
    dj
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::super::tests::*;
    use super::*;

    fn dj(state: &mut State, now: Instant) {
        state.play_uri(DJ_URI, now);
        state.event(Event::Local(Box::new(engine(Some("x"), 1))), now);
        commands(state);
    }

    fn talks(state: &mut State, words: Option<&str>, now: Instant) {
        let mut on = engine(Some("x"), 1);
        on.dj = words.map(str::to_string);
        state.event(Event::Local(Box::new(on)), now);
    }

    fn jumps(state: &mut State) -> usize {
        let jump = |command: &Command| matches!(command, Command::Player(PlayerCommand::DjJump));
        commands(state).iter().filter(|one| jump(one)).count()
    }

    #[test]
    fn opening_dj_shows_what_is_known_of_it_and_plays() {
        let now = Instant::now();
        let mut state = opened(now);
        state.settings.repeat = "track".to_string();
        state.player.repeat = RepeatMode::Track;
        state.player.shuffle = true;
        state.open(DJ_URI, now);
        let page = state.page.as_ref().unwrap();
        assert!(page.is_dj() && !page.is_loading() && page.error.is_none());
        assert_eq!((page.title.as_str(), page.total()), ("DJ", 0));
        let sent = commands(&mut state);
        let songs = |command: &&Command| {
            matches!(
                command,
                Command::LoadPlaylistCache { .. }
                    | Command::Api(ApiRequest::PlaylistItems { .. })
                    | Command::Player(PlayerCommand::Shuffle(_))
            )
        };
        assert_eq!(sent.iter().filter(songs).count(), 0);
        let loads: Vec<_> = sent
            .into_iter()
            .filter_map(|command| match command {
                Command::Player(PlayerCommand::Load(load)) => Some(load),
                _ => None,
            })
            .collect();
        assert_eq!(loads.len(), 1);
        assert_eq!(loads[0].context_uri.as_deref(), Some(DJ_URI));
        assert_eq!(loads[0].shuffle, Some(false));
        assert_eq!(loads[0].repeat, Some(RepeatMode::Off));
        assert!(!state.player.shuffles() && state.player.repeats() == RepeatMode::Off);

        // The listener's wishes are for what plays after it.
        state.event(Event::Local(Box::new(engine(Some("x"), 1))), now);
        commands(&mut state);
        state.shuffle(false, now);
        state.repeat("off", now);
        assert!(commands(&mut state).is_empty());
        state.play_uri("spotify:playlist:other", now);
        assert!(state.player.shuffles());
        state.event(Event::Local(Box::new(engine(Some("x"), 1))), now);
        assert!(state.player.shuffles(), "DJ's own order is not a wish");
    }

    #[test]
    fn dj_that_plays_is_left_alone_and_paused_goes_on() {
        let now = Instant::now();
        let mut state = opened(now);
        dj(&mut state, now);
        state.open(DJ_URI, now);
        assert!(loads(&mut state).is_empty());
        state.toggle(now);
        commands(&mut state);
        state.play_page(Some(true), now);
        assert!(state.player.playing);
        let sent = commands(&mut state);
        let toggle = |one: &Command| matches!(one, Command::Player(PlayerCommand::Toggle));
        assert!(sent.iter().any(toggle));
        assert!(!state.player.shuffle, "the page's button says nothing here");
    }

    #[test]
    fn the_song_stands_still_while_the_voice_speaks() {
        let now = Instant::now();
        let mut state = opened(now);
        dj(&mut state, now);
        talks(&mut state, Some(""), now);
        assert_eq!(state.player.dj(), Some(""));
        assert!(state.player.playing && !state.player.running());
        state.dirty = Dirty::default();
        talks(&mut state, Some("Up next"), now);
        assert!(state.dirty.player);
        assert_eq!(state.player.dj(), Some("Up next"));
        let at = state.player.position_ms(now + Duration::from_secs(3));
        assert_eq!(at, state.player.position_ms(now));
        talks(&mut state, None, now);
        assert!(state.player.dj().is_none() && state.player.running());
    }

    #[test]
    fn letting_dj_pick_jumps_once() {
        let now = Instant::now();
        let mut state = opened(now);
        state.dj_next(now);
        assert_eq!(jumps(&mut state), 0, "only while it plays");
        dj(&mut state, now);
        state.dj_next(now);
        state.dj_next(now);
        assert_eq!(jumps(&mut state), 1);
        state.event(Event::Local(Box::new(engine(Some("y"), 2))), now);
        state.dj_next(now);
        assert_eq!(jumps(&mut state), 1);
        state.event(Event::Local(Box::new(engine(Some("z"), 3))), now);
        state.toggle(now);
        let mut paused = engine(Some("z"), 3);
        paused.playback = spotium_engine::player::Playback::Paused;
        state.event(Event::Local(Box::new(paused)), now);
        commands(&mut state);
        state.dj_next(now);
        assert_eq!(loads(&mut state).len(), 1, "paused, it starts anew");
    }

    fn song(id: &str) -> crate::page::Song {
        crate::page::Song {
            uri: format!("spotify:track:{id}"),
            name: id.to_string(),
            ..crate::page::Song::default()
        }
    }

    #[test]
    fn a_song_of_the_listener_keeps_the_session() {
        let now = Instant::now();
        let mut state = opened(now);
        dj(&mut state, now);
        let load = state.dj_again(now).unwrap();
        assert_eq!(load.offset_uri.as_deref(), Some("spotify:track:x"));
        state.player.adopt_queue(vec![song("y")]);
        state.player.add_next(vec![song("mine")]);
        state.next(now);
        let on = engine(Some("mine"), 2);
        state.event(Event::Local(Box::new(on)), now);
        assert!(state.player.aside);
        let load = state.playing_now(now).unwrap();
        assert_eq!(load.context_uri.as_deref(), Some(DJ_URI));
        assert_eq!(load.offset_uri.as_deref(), Some("spotify:track:y"));
        assert!(load.uris.is_empty());
    }

    #[test]
    fn dj_that_is_refused_leaves_the_song_where_it_was() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r0", now);
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        state.play_uri(DJ_URI, now);
        assert!(state.player.is_dj());
        let mut refused = engine(Some("a"), 1);
        refused.error = Some("DJ is not offered here".to_string());
        state.event(Event::Local(Box::new(refused)), now);
        assert_eq!(state.player.context.as_deref(), Some(LIST_URI));
    }

    #[test]
    fn a_pressed_card_shows_dj_before_it_has_a_song() {
        let now = Instant::now();
        let mut state = opened(now);
        assert!(state.dj_coming().is_none());
        state.play_uri(DJ_URI, now);
        assert_eq!(state.dj_coming().unwrap().uri, DJ_URI);
        assert!(state.player.dj_asked() && state.player.playing);
        state.dirty = Dirty::default();
        state.event(Event::Local(Box::new(engine(Some("x"), 1))), now);
        assert!(state.dj_coming().is_none() && !state.player.dj_asked());
        assert!(state.dirty.player);
        // Another mood is asked for over the song that is on.
        state.dj_next(now);
        assert!(state.player.dj_asked() && state.dj_coming().is_none());
    }

    #[test]
    fn dj_that_does_not_answer_says_so() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_uri(DJ_URI, now);
        state.tick(now + Duration::from_secs(14));
        assert!(state.notice.is_none() && state.player.waiting);
        state.tick(now + Duration::from_secs(15));
        assert!(state.notice.as_ref().unwrap().error);
        assert!(!state.player.playing);
        // It can be pressed again at once.
        commands(&mut state);
        state.play_uri(DJ_URI, now + Duration::from_secs(16));
        assert_eq!(loads(&mut state).len(), 1);
    }

    #[test]
    fn dj_has_its_time_from_when_the_player_is_there() {
        let now = Instant::now();
        let mut state = opened(now);
        state.event(Event::Local(Box::default()), now);
        state.play_uri(DJ_URI, now);
        assert!(loads(&mut state).is_empty());
        let there = now + Duration::from_secs(14);
        state.event(Event::Local(Box::new(engine(None, 0))), there);
        assert_eq!(loads(&mut state).len(), 1);
        state.tick(there + Duration::from_secs(14));
        assert!(state.player.dj_asked() && state.notice.is_none());
    }

    #[test]
    fn another_device_is_not_told_to_start_it() {
        let now = Instant::now();
        let mut state = super::super::devices::tests::away(now);
        commands(&mut state);
        state.play_uri(DJ_URI, now);
        assert!(!state.player.is_dj() && state.notice.is_some());
        assert!(commands(&mut state).is_empty());
    }
}
