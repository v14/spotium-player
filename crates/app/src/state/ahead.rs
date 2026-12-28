//! Tells the engine which lists a song may be chosen in soon, so that it has
//! read them by then, and which ones changed since.

use spotium_engine::made_for_you::DJ_URI;

use super::playing::play_address;
use super::*;

/// Whether the engine starts a chosen song inside this list. An artist's
/// songs are played as songs, and the DJ's set is another one every time.
fn starts_inside(uri: &str) -> bool {
    uri == LIKED || uri != DJ_URI && matches!(uri_kind(uri), Some("playlist" | "album" | "show"))
}

impl State {
    /// The open page's list.
    pub(super) fn read_page_ahead(&mut self) {
        if let Some(page) = &self.page {
            let uri = page.uri.clone();
            self.read_ahead(&uri);
        }
    }

    /// The list the song from the last run goes on in.
    pub(super) fn read_context_ahead(&mut self) {
        let open = self.page.as_ref().map(|page| &page.uri);
        if let Some(uri) = self.player.context.clone()
            && open != Some(&uri)
        {
            self.read_ahead(&uri);
        }
    }

    fn read_ahead(&mut self, uri: &str) {
        // Liked Songs has the account's name in its address.
        if starts_inside(uri) && !self.username.is_empty() {
            let list = play_address(uri, &self.username);
            self.command(Command::ReadAhead(list));
        }
    }

    /// A list has other songs than before.
    pub(super) fn list_changed(&mut self, uri: &str) {
        let list = play_address(uri, &self.username);
        self.command(Command::ListChanged(list));
    }

    /// The same, once no other change of it is on its way.
    pub(super) fn list_settled(&mut self, uri: &str) {
        self.list_changed(uri);
        if self.page.as_ref().is_some_and(|page| page.uri == uri) {
            self.read_ahead(uri);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::nav::HOME;
    use super::super::tests::{LIST_URI, commands, connected, opened, state};
    use super::*;

    const LIKES: &str = "spotify:user:me:collection";

    /// What the engine was told of lists: "+" to read one, "-" it changed.
    fn told(state: &mut State) -> Vec<String> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::ReadAhead(list) => Some(format!("+{list}")),
                Command::ListChanged(list) => Some(format!("-{list}")),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_opened_list_is_read_ahead_and_nothing_else_is() {
        let now = Instant::now();
        let mut state = connected(now);
        told(&mut state);
        for (page, read) in [
            (LIST_URI, Some(LIST_URI)),
            ("spotify:album:x", Some("spotify:album:x")),
            (LIKED, Some(LIKES)),
            ("spotify:artist:y", None),
            (DJ_URI, None),
            (HOME, None),
            // Out of memory: it may have been read too long ago.
            (LIST_URI, Some(LIST_URI)),
        ] {
            state.open(page, now);
            let read: Vec<String> = read.iter().map(|list| format!("+{list}")).collect();
            assert_eq!(told(&mut state), read, "{page}");
        }
    }

    #[test]
    fn a_page_opened_before_the_sign_in_is_read_ahead_after_it() {
        let now = Instant::now();
        let mut state = state();
        state.open(LIKED, now);
        assert!(told(&mut state).is_empty(), "whose, is not known yet");
        state.event(
            Event::Auth(AuthStatus::Connected {
                username: "me".to_string(),
            }),
            now,
        );
        assert_eq!(told(&mut state), [format!("+{LIKES}")]);
    }

    #[test]
    fn the_list_from_the_last_run_is_read_once_signed_in() {
        let now = Instant::now();
        let mut state = state();
        state.player.context = Some(LIKED.to_string());
        state.event(
            Event::Auth(AuthStatus::Connected {
                username: "me".to_string(),
            }),
            now,
        );
        assert_eq!(told(&mut state), [format!("+{LIKES}")]);
    }

    #[test]
    fn a_like_changes_liked_songs_when_sent_and_when_done() {
        let now = Instant::now();
        let mut state = opened(now);
        let song = "spotify:track:a".to_string();
        told(&mut state);
        state.like_all(std::slice::from_ref(&song), true);
        assert_eq!(told(&mut state), [format!("-{LIKES}")]);
        state.event(
            Event::Api(Box::new(ApiResponse::SavedChanged {
                uris: vec![song],
                saved: true,
                result: Ok(()),
            })),
            now,
        );
        assert_eq!(told(&mut state), [format!("-{LIKES}")]);
    }

    #[test]
    fn an_edit_changes_its_playlist_and_reads_it_again_once_done() {
        let now = Instant::now();
        let mut state = opened(now);
        told(&mut state);
        let song = "spotify:track:e".to_string();
        state.playlist_add(&[LIST_URI.to_string()], &[song], None);
        assert_eq!(told(&mut state), [format!("-{LIST_URI}")]);
        state.playlist_songs_changed("abc", Ok(Some("s2".to_string())), now);
        assert_eq!(
            told(&mut state),
            [format!("-{LIST_URI}"), format!("+{LIST_URI}")]
        );
    }

    #[test]
    fn a_playlist_with_a_new_snapshot_was_changed_elsewhere() {
        let now = Instant::now();
        let mut state = opened(now);
        let generation = state.page.as_ref().unwrap().generation;
        told(&mut state);
        let mut read = |snapshot: &str| {
            state.event(
                Event::Api(Box::new(ApiResponse::Playlist {
                    id: "abc".to_string(),
                    generation,
                    result: Ok(Playlist {
                        snapshot_id: Some(snapshot.to_string()),
                        ..Playlist::default()
                    }),
                })),
                now,
            );
            told(&mut state)
        };
        assert!(read("s1").is_empty(), "the first is no change");
        assert!(read("s1").is_empty());
        assert_eq!(read("s2"), [format!("-{LIST_URI}"), format!("+{LIST_URI}")]);
    }
}
