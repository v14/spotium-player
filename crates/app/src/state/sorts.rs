//! How the listener last sorted each page.

use serde::{Deserialize, Serialize};

use super::*;

/// The name of the file in the state folder.
pub const SORTS_FILE: &str = "sorts.json";
/// Pages remembered; the one sorted longest ago goes first.
const MOST: usize = 500;

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub(super) struct Sorts {
    account: String,
    /// A page, the column it is sorted by, and whether from the end.
    pages: Vec<(String, String, bool)>,
}

impl State {
    /// The file of the last run. One that cannot be read counts as none.
    pub fn found_sorts(&mut self, text: &str) {
        self.sorts = serde_json::from_str(text)
            .ok()
            .flatten()
            .unwrap_or_default();
    }

    /// Those of another account are not this one's.
    pub(super) fn sorts_of_account(&mut self) {
        if self.sorts.account != self.username {
            self.sorts = Sorts {
                account: self.username.clone(),
                pages: Vec::new(),
            };
        }
    }

    pub(super) fn sort_as_before(&self, page: &mut Page) {
        let mut pages = self.sorts.pages.iter();
        if let Some((_, by, descending)) = pages.find(|(uri, ..)| *uri == page.uri) {
            page.sort = Sort::from_name(by);
            page.descending = *descending;
        }
    }

    /// Writes down how the open page is sorted.
    pub(super) fn keep_sort(&mut self) {
        let Some(page) = &self.page else { return };
        let pages = &mut self.sorts.pages;
        pages.retain(|(uri, ..)| *uri != page.uri);
        if page.sort != Sort::Custom || page.descending {
            let by = page.sort.name().to_string();
            pages.push((page.uri.clone(), by, page.descending));
            let extra = pages.len().saturating_sub(MOST);
            pages.drain(..extra);
        }
        match serde_json::to_string(&self.sorts) {
            Ok(text) => self.out.push(Out::Write(SORTS_FILE, text)),
            Err(error) => log::warn!("the sorting could not be written down: {error}"),
        }
    }

    pub(super) fn forget_sorts(&mut self) {
        self.sorts = Sorts::default();
        self.out.push(Out::Write(SORTS_FILE, "null".to_string()));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::super::tests::*;
    use super::*;

    fn written(state: &mut State) -> Option<String> {
        let out = std::mem::take(&mut state.out).into_iter();
        out.filter_map(|out| match out {
            Out::Write(SORTS_FILE, text) => Some(text),
            _ => None,
        })
        .last()
    }

    fn reopened(text: &str, username: &str) -> (Sort, bool) {
        let now = Instant::now();
        let mut state = state();
        state.found_sorts(text);
        let username = username.to_string();
        state.event(Event::Auth(AuthStatus::Connected { username }), now);
        state.open("spotify:album:other", now);
        assert_eq!(state.page.as_ref().unwrap().sort, Sort::Custom);
        state.open(LIST_URI, now);
        let page = state.page.as_ref().unwrap();
        (page.sort, page.descending)
    }

    #[test]
    fn a_playlist_opens_sorted_as_it_was_left() {
        let mut state = opened(Instant::now());
        state.sort("artist", true);
        let text = written(&mut state).unwrap();
        assert_eq!(reopened(&text, "me"), (Sort::Artist, true));
        assert_eq!(reopened(&text, "somebody"), (Sort::Custom, false));
        assert_eq!(reopened("{", "me"), (Sort::Custom, false));
        state.sort("custom", false);
        let text = written(&mut state).unwrap();
        assert_eq!(reopened(&text, "me"), (Sort::Custom, false));
    }
}
