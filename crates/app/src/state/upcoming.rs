//! An album that is not out yet, shown as a sheet over the page, and saving
//! it for the day it is.

use spotium_engine::prerelease::Prerelease;

use super::*;

pub struct Upcoming {
    /// The address of the countdown, which is not the album's.
    pub uri: String,
    generation: u64,
    pub album: Option<Box<Prerelease>>,
    pub problem: Option<String>,
}

impl State {
    /// Reads the album behind a countdown's address.
    pub(super) fn upcoming_open(&mut self, uri: &str) {
        let open = self.upcoming.as_ref();
        if open.is_some_and(|open| open.uri == uri && open.problem.is_none()) {
            return;
        }
        let generation = self.next_generation();
        self.upcoming = Some(Upcoming {
            uri: uri.to_string(),
            generation,
            album: None,
            problem: None,
        });
        self.dirty.upcoming = true;
        self.command(Command::Prerelease {
            uri: uri.to_string(),
            generation,
        });
    }

    pub fn upcoming_close(&mut self) {
        self.upcoming = None;
        self.dirty.upcoming = true;
    }

    pub(super) fn upcoming_read(
        &mut self,
        uri: &str,
        generation: u64,
        result: Result<Prerelease, String>,
        now: Instant,
    ) {
        let Some(open) = &mut self.upcoming else {
            return;
        };
        if open.uri != uri || open.generation != generation {
            return;
        }
        self.dirty.upcoming = true;
        let album = match result {
            Ok(album) => album,
            Err(problem) => {
                open.problem = Some(problem);
                return;
            }
        };
        let today = jiff::Timestamp::now().as_second();
        if album.release_unix.is_some_and(|at| at <= today) && !album.album.uri.is_empty() {
            // It is out: the album has a page now.
            self.upcoming = None;
            self.open(&album.album.uri, now);
            return;
        }
        open.album = Some(Box::new(album));
    }

    /// Saves the album for the day it comes out, or takes that back.
    pub fn pre_save(&mut self, uri: &str, on: bool) {
        let generation = self.next_generation();
        let Some(open) = &mut self.upcoming else {
            return;
        };
        let Some(album) = open.album.as_mut().filter(|_| open.uri == uri) else {
            return;
        };
        if album.saving || album.saved.is_none() || album.saved == Some(on) {
            return;
        }
        album.saved = Some(on);
        album.saving = true;
        open.generation = generation;
        let uri = album.album.uri.clone();
        self.dirty.upcoming = true;
        self.command(Command::SetPrereleaseSaved {
            uri,
            saved: on,
            generation,
        });
    }

    pub(super) fn pre_saved(&mut self, saved: bool, generation: u64, result: Result<(), String>) {
        let Some(open) = &mut self.upcoming else {
            return;
        };
        let Some(album) = open
            .album
            .as_mut()
            .filter(|_| open.generation == generation)
        else {
            return;
        };
        album.saving = false;
        self.dirty.upcoming = true;
        if let Err(problem) = result {
            album.saved = Some(!saved);
            self.say(problem, true);
        }
    }
}

#[cfg(test)]
mod tests {
    use spotium_engine::api::models::Album;

    use super::super::tests::*;
    use super::*;

    const URI: &str = "spotify:prerelease:0123456789abcdefghijAB";

    fn album(release: i64) -> Prerelease {
        Prerelease {
            uri: URI.to_string(),
            album: Album {
                uri: "spotify:album:0123456789abcdefghijAB".to_string(),
                name: "Soon".to_string(),
                ..Album::default()
            },
            release_unix: Some(release),
            read_unix: Some(0),
            tracks: Vec::new(),
            saved: Some(false),
            saving: false,
            save_error: None,
            color: None,
            artist_image: None,
        }
    }

    /// With the sheet open and `answer` read.
    fn open(answer: Prerelease, now: Instant) -> State {
        let mut state = opened(now);
        state.open(URI, now);
        let sent = commands(&mut state);
        let Some(Command::Prerelease { uri, generation }) = sent.into_iter().next() else {
            panic!("the album is not asked for");
        };
        let result = Ok(Box::new(answer));
        state.event(
            Event::Prerelease {
                uri,
                generation,
                result,
            },
            now,
        );
        state
    }

    #[test]
    fn an_album_to_come_is_a_sheet_and_no_place() {
        let now = Instant::now();
        let mut state = open(album(i64::MAX), now);
        assert_eq!(state.nav.uri, LIST_URI);
        assert!(state.upcoming.as_ref().unwrap().album.is_some());
        state.upcoming_close();
        assert!(state.upcoming.is_none());
    }

    #[test]
    fn an_album_that_is_out_opens_its_page() {
        let now = Instant::now();
        let state = open(album(1), now);
        assert!(state.upcoming.is_none());
        assert_eq!(state.nav.uri, "spotify:album:0123456789abcdefghijAB");
    }

    #[test]
    fn saving_shows_at_once_goes_out_once_and_comes_back_if_refused() {
        let now = Instant::now();
        let mut state = open(album(i64::MAX), now);
        let saved = |state: &State| {
            let open = state.upcoming.as_ref().unwrap();
            open.album.as_ref().unwrap().saved
        };
        state.pre_save(URI, true);
        state.pre_save(URI, true);
        assert_eq!(saved(&state), Some(true));
        let sent = commands(&mut state);
        let [
            Command::SetPrereleaseSaved {
                uri,
                saved: true,
                generation,
            },
        ] = &sent[..]
        else {
            panic!("not one request");
        };
        state.event(
            Event::PrereleaseSaved {
                uri: uri.clone(),
                saved: true,
                generation: *generation,
                result: Err("no".to_string()),
            },
            now,
        );
        assert_eq!(saved(&state), Some(false));
        assert!(state.notice.is_some());
        assert!(commands(&mut state).is_empty());
    }
}
