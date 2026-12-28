//! Looking through a playlist for what is in it twice and what can no longer
//! be played. It only finds: taking a row out is an edit like any other.

use super::*;

impl State {
    /// Looks through the open playlist, or stops.
    pub fn check_shown(&mut self, on: bool) {
        let page = self.page.as_mut();
        let page = page.filter(|page| matches!(page.kind, Kind::Playlist | Kind::Liked));
        self.pages.check = page.filter(|_| on).map(|page| {
            page.all = true;
            page.uri.clone()
        });
        self.dirty.pages.check = true;
        if on {
            self.load_more();
        }
    }

    /// The page that is looked through, while it is open.
    pub fn checked(&self) -> Option<&Page> {
        let page = self.page.as_ref().filter(|page| page.all)?;
        (self.pages.check.as_ref() == Some(&page.uri)).then_some(page)
    }

    /// Whether something was looked through, so that its key can be stale.
    pub fn checks(&self) -> bool {
        self.pages.check.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn copies_after_the_first_are_found_and_go_when_taken_out() {
        let mut state = opened(Instant::now());
        assert!(state.checked().is_none());
        state.check_shown(true);
        assert!(state.checked().unwrap().twice().is_empty());
        let page = state.page.as_mut().unwrap();
        let mut gone = page.song(1).unwrap().clone();
        gone.uri = "spotify:track:gone".to_string();
        gone.playable = false;
        let first = page.song(0).unwrap().clone();
        page.insert(4, vec![Some(first), Some(gone)]);
        let page = state.checked().unwrap();
        assert_eq!(page.twice(), [4]);
        assert_eq!(page.missing(), [5]);
        let row = page.row_id(4);
        state.page.as_mut().unwrap().remove(&BTreeSet::from([4]), 1);
        let page = state.checked().unwrap();
        assert!(page.twice().is_empty() && page.row_position(&row).is_none());
        assert_eq!(page.missing(), [4]);
        state.check_shown(false);
        assert!(state.checked().is_none());
    }
}
