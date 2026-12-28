//! The network going away and coming back: what could not be read meanwhile
//! is read again by itself.

use super::*;

const OFFLINE: &str = "You're offline. Spotium goes on by itself once the network is back.";

impl State {
    /// Whether this Mac has a network, as far as the engine was told.
    pub(super) fn network_is(&mut self, on: bool, now: Instant) {
        if std::mem::replace(&mut self.online, on) == on {
            return;
        }
        self.dirty.online = true;
        self.offline_words();
        if on {
            self.read_failed_again(now);
        }
    }

    /// Without a network the saved sign-in waits, and the screen says why.
    pub(super) fn offline_words(&mut self) {
        let waits =
            !self.online && matches!(self.session.status, Status::Starting | Status::Connecting);
        let said = self.session.message.as_deref() == Some(OFFLINE);
        if waits && self.session.message.is_none() {
            self.session.message = Some(OFFLINE.to_string());
        } else if !waits && said {
            self.session.message = None;
        } else {
            return;
        }
        self.dirty.session = true;
    }

    fn read_failed_again(&mut self, now: Instant) {
        if self.username.is_empty() {
            return;
        }
        for page in &mut self.recent {
            if page.lacks_something() {
                page.distrust();
            }
        }
        if self.page.as_ref().is_some_and(Page::lacks_something) {
            self.retry_page(now);
        }
        self.pages_ready(now);
        if self.library.failed {
            self.read_library();
        }
        self.lists_again(now);
        self.home_again(now);
        if self.search.error.is_some() {
            self.run_search();
        }
        self.lyrics_again();
        self.friends_again(now);
        self.read_hidden();
        self.first_poll(now);
        if self.player.song.is_some() {
            self.queue_at = Some(now + QUEUE_RESTS);
        }
        // A cover's colour that failed was forgotten, so it is asked again.
        self.page_looks();
    }
}

#[cfg(test)]
mod tests {
    use spotium_engine::places::Reading;

    use super::super::tests::*;
    use super::*;

    fn lost() -> ApiError {
        ApiError::Status {
            status: 503,
            message: "away".to_string(),
        }
    }

    fn network(state: &mut State, on: bool, now: Instant) {
        state.event(Event::NetworkStatus(on), now);
    }

    #[test]
    fn a_start_without_a_network_says_so_and_goes_on_by_itself() {
        let now = Instant::now();
        let mut state = state();
        network(&mut state, false, now);
        state.event(Event::Auth(AuthStatus::Connecting), now);
        assert_eq!(state.session.status, Status::Connecting);
        assert_eq!(state.session.message.as_deref(), Some(OFFLINE));
        assert!(
            !commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::SignOut)),
            "the saved sign-in stays"
        );
        network(&mut state, true, now);
        assert_eq!(state.session.message, None);
        assert_eq!(state.session.status, Status::Connecting);
        state.event(
            Event::Auth(AuthStatus::Connected {
                username: "me".to_string(),
            }),
            now,
        );
        assert_eq!(state.session.status, Status::Ready);
        // Losing it later says nothing there: the library is on screen.
        network(&mut state, false, now);
        assert_eq!(state.session.message, None);
        assert!(state.dirty.online && !state.online);
    }

    #[test]
    fn the_network_going_while_it_connects_is_said_too() {
        let now = Instant::now();
        let mut state = state();
        state.event(Event::Auth(AuthStatus::Connecting), now);
        assert_eq!(state.session.message, None);
        state.dirty = Dirty::default();
        network(&mut state, false, now);
        assert_eq!(state.session.message.as_deref(), Some(OFFLINE));
        assert!(state.dirty.session);
    }

    #[test]
    fn a_page_that_failed_is_read_again_once_the_network_is_back() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(LIST_URI, now);
        network(&mut state, false, now);
        let mut at = now;
        while state.page.as_ref().is_some_and(|page| page.error.is_none()) {
            let generation = state.page.as_ref().unwrap().generation;
            state.event(
                Event::Api(Box::new(ApiResponse::PlaylistItems {
                    id: "abc".to_string(),
                    offset: 0,
                    generation,
                    result: Err(lost()),
                })),
                at,
            );
            at += Duration::from_secs(4);
            state.tick(at);
        }
        commands(&mut state);
        network(&mut state, true, at);
        assert_eq!(state.page.as_ref().unwrap().error, None);
        let asked = commands(&mut state).into_iter().any(|command| {
            matches!(
                command,
                Command::Api(ApiRequest::PlaylistItems { offset: 0, .. })
            )
        });
        assert!(asked, "nobody has to press Try again");
    }

    #[test]
    fn a_page_that_is_all_there_is_not_read_again() {
        let now = Instant::now();
        let mut state = opened(now);
        state.page.as_mut().unwrap().title = "Mine".to_string();
        network(&mut state, false, now);
        network(&mut state, true, now);
        let asked = commands(&mut state)
            .into_iter()
            .any(|command| matches!(command, Command::Api(ApiRequest::PlaylistItems { .. })));
        assert!(!asked);
    }

    #[test]
    fn lists_that_failed_are_read_again() {
        let now = Instant::now();
        let mut state = connected(now);
        let generation = state.library.generation;
        state.event(
            Event::Api(Box::new(ApiResponse::MyPlaylists {
                offset: 0,
                generation,
                result: Err(lost()),
            })),
            now,
        );
        assert!(state.playlists_failed());
        network(&mut state, false, now);
        commands(&mut state);
        network(&mut state, true, now);
        assert!(!state.playlists_failed());
        let asked = commands(&mut state)
            .into_iter()
            .any(|command| matches!(command, Command::Api(ApiRequest::MyPlaylists { .. })));
        assert!(asked);
    }

    #[test]
    fn a_place_that_failed_is_read_again_too() {
        let now = Instant::now();
        let mut state = connected(now);
        network(&mut state, false, now);
        state.open("spotify:whats-new", now);
        let asked = |state: &mut State| {
            let sent = commands(state).into_iter();
            sent.filter_map(|command| match command {
                Command::Read {
                    reading: Reading::Place { .. },
                    generation,
                } => Some(generation),
                _ => None,
            })
            .last()
        };
        let generation = asked(&mut state).unwrap();
        let result = Err(lost());
        state.event(Event::Read { generation, result }, now);
        assert_eq!(asked(&mut state), None);
        network(&mut state, true, now);
        assert!(asked(&mut state).is_some());
        let place = state.pages.places.open.as_ref().unwrap();
        assert!(place.loading && place.error.is_none());
    }
}
