//! Invitations to edit a playlist: making one, and taking one.

use super::*;

/// An invitation is good for a week. A day less, and it is worth sending.
const GOOD_FOR: Duration = Duration::from_secs(6 * 24 * 60 * 60);

#[derive(Default)]
pub(super) struct Sharing {
    links: HashMap<String, (String, Instant)>,
    asked: HashSet<String>,
    joining: bool,
}

pub struct SharingView<'a> {
    pub uri: &'a str,
    pub pending: bool,
    pub link: Option<&'a str>,
}

/// The playlist a link leads to, and what lets the listener edit it.
fn invitation(link: &str) -> Option<(String, Option<String>)> {
    let path = link.trim().strip_prefix("https://open.spotify.com/")?;
    let (path, query) = path.split_once('?').unwrap_or((path, ""));
    let (_, id) = path.rsplit_once("playlist/")?;
    let plain = |text: &str| {
        !text.is_empty()
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    };
    let id = id.trim_end_matches('/');
    let token = query
        .split('#')
        .next()?
        .split('&')
        .find_map(|part| part.strip_prefix("pt="))
        .filter(|token| plain(token));
    plain(id).then(|| (format!("spotify:playlist:{id}"), token.map(str::to_string)))
}

impl State {
    pub fn sharing(&self) -> Option<SharingView<'_>> {
        let uri = &self.own_playlist()?.uri;
        let sharing = &self.account.sharing;
        Some(SharingView {
            uri,
            pending: sharing.asked.contains(uri),
            link: sharing.links.get(uri).map(|(link, _)| link.as_str()),
        })
    }

    pub fn playlist_invite(&mut self, now: Instant) {
        let Some(uri) = self.own_playlist().map(|page| page.uri.clone()) else {
            return;
        };
        let sharing = &mut self.account.sharing;
        let known = sharing.links.get(&uri).filter(|(_, until)| now < *until);
        if let Some((link, _)) = known {
            let link = link.clone();
            self.copy_invitation(link);
        } else if sharing.asked.insert(uri.clone()) {
            self.ask(Ask::Invite(uri));
            self.redraw(Key::Sharing);
        }
    }

    pub(super) fn copy_invitation(&mut self, link: String) {
        self.out.push(Out::Copy(link));
        self.say("Invitation copied", false);
    }

    pub(super) fn invitation_made(
        &mut self,
        uri: String,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        self.account.sharing.asked.remove(&uri);
        self.redraw(Key::Sharing);
        match result {
            Ok(Answer::Link(link)) => {
                let until = now + GOOD_FOR;
                let links = &mut self.account.sharing.links;
                links.insert(uri, (link.clone(), until));
                self.copy_invitation(link);
            }
            result => self.refused(
                &result.err().unwrap_or_default(),
                "The invitation could not be made",
            ),
        }
    }

    pub fn playlist_join(&mut self, link: &str, now: Instant) {
        match invitation(link) {
            Some((playlist, Some(token))) => {
                if !std::mem::replace(&mut self.account.sharing.joining, true) {
                    self.ask(Ask::AcceptInvite { playlist, token });
                }
            }
            Some((playlist, None)) => self.open(&playlist, now),
            None => self.say("That is not an invitation to a playlist", true),
        }
    }

    pub(super) fn playlist_joined(&mut self, result: Result<Answer, Problem>, now: Instant) {
        self.account.sharing.joining = false;
        match result {
            Ok(Answer::Playlist(uri)) => {
                self.say("You can add songs to this playlist now", false);
                self.joined(&uri, now);
            }
            result => self.refused(
                &result.err().unwrap_or_default(),
                "The invitation could not be accepted. It may be too old",
            ),
        }
    }

    /// A playlist is the listener's too now.
    pub(super) fn joined(&mut self, uri: &str, now: Instant) {
        self.open(uri, now);
        self.library_read_again();
    }

    pub(super) fn library_read_again(&mut self) {
        self.read_library();
        self.command(Command::Rootlist);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn copied(state: &State) -> Vec<&str> {
        let out = state.out.iter().filter_map(|out| match out {
            Out::Copy(text) => Some(text.as_str()),
            _ => None,
        });
        out.collect()
    }

    #[test]
    fn an_invitation_is_read_from_its_link() {
        let read = |link| invitation(link).map(|(uri, token)| (uri, token.unwrap_or_default()));
        let both = |uri: &str, token: &str| Some((uri.to_string(), token.to_string()));
        assert_eq!(
            read("https://open.spotify.com/playlist/abc?si=1&pt=0f3"),
            both("spotify:playlist:abc", "0f3")
        );
        assert_eq!(
            read(" https://open.spotify.com/intl-de/playlist/abc "),
            both("spotify:playlist:abc", "")
        );
        assert_eq!(read("https://open.spotify.com/album/abc?pt=1"), None);
        assert_eq!(read("https://example.com/playlist/abc?pt=1"), None);
        assert_eq!(read("https://open.spotify.com/playlist/a%2Fb"), None);
    }

    #[test]
    fn an_invitation_is_made_once_and_copied_as_often_as_pressed() {
        let now = Instant::now();
        let mut state = opened(now);
        assert!(state.sharing().is_none());
        state = mine(now);
        state.playlist_invite(now);
        state.playlist_invite(now);
        assert!(state.sharing().unwrap().pending);
        let out = asked(&mut state);
        assert_eq!(out.len(), 1);
        let link = "https://open.spotify.com/playlist/abc?pt=1";
        answer(&mut state, out[0].0, Ok(Answer::Link(link.into())), now);
        assert_eq!(copied(&state), [link]);
        assert_eq!(state.sharing().unwrap().link, Some(link));
        assert!(asked(&mut state).is_empty());
        state.playlist_invite(now);
        assert_eq!(copied(&state), [link]);
        assert!(asked(&mut state).is_empty());
        state.playlist_invite(now + GOOD_FOR);
        assert_eq!(asked(&mut state).len(), 1);
    }

    #[test]
    fn an_accepted_invitation_opens_the_playlist() {
        let now = Instant::now();
        let mut state = opened(now);
        let link = "https://open.spotify.com/playlist/other?pt=1";
        state.playlist_join(link, now);
        let id = asked(&mut state)[0].0;
        assert_eq!(state.nav.uri, LIST_URI);
        let uri = "spotify:playlist:other".to_string();
        answer(&mut state, id, Ok(Answer::Playlist(uri.clone())), now);
        assert_eq!(state.nav.uri, uri);
        let out = commands(&mut state);
        assert!(
            out.iter()
                .any(|command| matches!(command, Command::Rootlist))
        );
        state.playlist_join(link, now);
        let id = asked(&mut state)[0].0;
        answer(&mut state, id, Err(problem()), now);
        assert!(failed(&state));
    }
}
