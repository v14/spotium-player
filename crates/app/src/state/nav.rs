//! Going from place to place. A place is a page's address, one of the
//! engine's places, or [`HOME`] and [`SEARCH`], which can be gone back to too.

use std::time::Instant;

use spotium_engine::made_for_you::DJ_URI;
use spotium_engine::places::Address;

use super::*;

pub const HOME: &str = "spotify:home";
pub const SEARCH: &str = "spotify:search";
/// Places remembered each way.
const PLACES: usize = 50;

#[derive(Default)]
pub struct Nav {
    /// Where one is; empty until something is opened.
    pub uri: String,
    back: Vec<String>,
    forward: Vec<String>,
}

impl Nav {
    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }
}

impl State {
    /// Opens a page, or plays what has none: a song or an episode. DJ is both.
    pub fn open(&mut self, uri: &str, now: Instant) {
        let uri = if uri.ends_with(":collection") {
            LIKED
        } else {
            uri
        };
        self.note_search(uri);
        if matches!(uri_kind(uri), Some("track" | "episode")) && !places::is(uri) || is_file(uri) {
            self.play_song(uri, now);
            return;
        }
        if uri_kind(uri) == Some("prerelease") {
            self.upcoming_open(uri);
            return;
        }
        self.show(uri, now);
        if uri == DJ_URI {
            self.play_dj(now);
        }
    }

    /// Goes to a page, and plays nothing.
    pub(super) fn show(&mut self, uri: &str, now: Instant) {
        if self.nav.uri == uri || !self.go_to(uri, now) {
            return;
        }
        let from = std::mem::replace(&mut self.nav.uri, uri.to_string());
        if !from.is_empty() {
            self.nav.back.push(from);
            if self.nav.back.len() > PLACES {
                self.nav.back.remove(0);
            }
        }
        self.nav.forward.clear();
        self.dirty.nav = true;
    }

    /// Back or forward one place.
    pub fn go(&mut self, by: i32, now: Instant) {
        let place = if by < 0 {
            self.nav.back.pop()
        } else {
            self.nav.forward.pop()
        };
        let Some(place) = place else { return };
        self.go_to(&place, now);
        let from = std::mem::replace(&mut self.nav.uri, place);
        if by < 0 {
            self.nav.forward.push(from);
        } else {
            self.nav.back.push(from);
        }
        self.dirty.nav = true;
    }

    /// Forgets a page that is no more, as a place and as a page.
    pub(super) fn forget_place(&mut self, uri: &str, now: Instant) {
        self.nav.back.retain(|place| place != uri);
        self.nav.forward.retain(|place| place != uri);
        self.dirty.nav = true;
        if self.nav.uri == uri {
            let next = self.nav.back.pop().unwrap_or_else(|| HOME.to_string());
            self.go_to(&next, now);
            self.nav.uri = next;
        }
        self.recent.retain(|page| page.uri != uri);
    }

    /// Shows a place, as it was left when it is still kept. False when the
    /// address is none.
    fn go_to(&mut self, uri: &str, now: Instant) -> bool {
        let address = Address::parse(uri);
        let known = self.recent.iter().position(|page| page.uri == uri);
        let next = match known.and_then(|at| self.recent.remove(at)) {
            Some(page) => Some(page),
            None if uri == HOME || uri == SEARCH || address.is_some() => None,
            None => {
                let generation = self.next_generation();
                let Some(mut page) = Page::new(uri, generation, now) else {
                    return false;
                };
                self.sort_as_before(&mut page);
                Some(page)
            }
        };
        if let Some(old) = std::mem::replace(&mut self.page, next) {
            self.recent.push_back(old);
            if self.recent.len() > RECENT {
                self.recent.pop_front();
            }
        }
        self.dirty.page = true;
        self.dirty.rows = Rows::All;
        self.dirty.artist = true;
        self.dirty.chips = true;
        self.dirty.pages.more = true;
        // The playing song's row is this page's to know.
        self.dirty.player = true;
        self.page_seen();
        self.leave_place();
        if let Some(address) = address {
            self.open_place(uri, address, now);
            return true;
        }
        let Some(page) = &self.page else { return true };
        if known.is_none() {
            self.introduce();
            self.read_page(true);
        } else if page.is_stale(now) {
            self.refresh_page(now);
        } else if uri == LOCAL {
            self.read_files(now);
        }
        self.judge_saved();
        self.load_more();
        self.read_page_ahead();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, opened};
    use super::*;

    fn place(state: &State) -> (&str, bool, bool) {
        let nav = &state.nav;
        (&nav.uri, nav.can_go_back(), nav.can_go_forward())
    }

    #[test]
    fn back_and_forward_come_from_memory_with_filter_and_sorting() {
        let now = Instant::now();
        let mut state = opened(now);
        let list = state.nav.uri.clone();
        assert_eq!(place(&state), (list.as_str(), false, false));
        state.filter("b");
        state.sort("title", true);
        state.open("spotify:album:x", now);
        state.open("spotify:artist:y", now);
        commands(&mut state);

        state.go(-1, now);
        assert_eq!(place(&state), ("spotify:album:x", true, true));
        state.go(-1, now);
        assert_eq!(place(&state), (list.as_str(), false, true));
        let page = state.page.as_ref().unwrap();
        assert_eq!((page.filter.as_str(), page.view()), ("b", vec![1]));
        assert!(page.descending && page.sort == Sort::Title);
        // The engine may have forgotten the lists. The pages are not asked for.
        let asked = commands(&mut state);
        assert!(asked.iter().all(|ask| matches!(ask, Command::ReadAhead(_))));

        state.go(1, now);
        assert_eq!(place(&state), ("spotify:album:x", true, true));
        state.open("spotify:album:z", now);
        assert_eq!(place(&state), ("spotify:album:z", true, false));
    }

    #[test]
    fn home_is_a_place_without_a_page() {
        let now = Instant::now();
        let mut state = opened(now);
        state.open(HOME, now);
        assert!(state.page.is_none());
        assert_eq!(place(&state), (HOME, true, false));
        state.go(-1, now);
        assert!(state.page.is_some());
        state.go(1, now);
        assert!(state.page.is_none());
    }

    #[test]
    fn a_page_no_longer_kept_is_read_again() {
        let now = Instant::now();
        let mut state = opened(now);
        for name in 0..=RECENT {
            state.open(&format!("spotify:album:{name}"), now);
        }
        commands(&mut state);
        for _ in 0..=RECENT {
            state.go(-1, now);
        }
        assert_eq!(state.nav.uri, "spotify:playlist:abc");
        assert!(!commands(&mut state).is_empty());
    }

    #[test]
    fn what_is_no_page_changes_nothing() {
        let now = Instant::now();
        let mut state = opened(now);
        state.open("", now);
        state.open("spotify:nothing:x", now);
        assert_eq!(place(&state), ("spotify:playlist:abc", false, false));
    }
}
