//! Blend: a playlist made of two people's taste. An invitation is good for
//! one person, so each press makes a new one.

use spotium_engine::account::Invitation;

use super::*;

#[derive(Default)]
pub(super) struct Blend {
    /// Making, reading or joining.
    asked: Option<u64>,
    link: Option<String>,
    looked: Option<(String, Invitation)>,
}

pub struct BlendView<'a> {
    pub pending: bool,
    pub link: Option<&'a str>,
    pub invitation: Option<&'a Invitation>,
}

/// The number of the Blend in a link.
fn blend_id(link: &str) -> Option<String> {
    let path = link.trim().strip_prefix("https://open.spotify.com/")?;
    let path = path.split(['?', '#']).next()?.trim_end_matches('/');
    let parts = path.split('/').skip_while(|part| *part != "blend").skip(1);
    let id = parts.last()?;
    let plain = id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'));
    (plain && !id.is_empty()).then(|| id.to_string())
}

impl State {
    pub fn blend(&self) -> Option<BlendView<'_>> {
        let blend = &self.account.blend;
        self.engine_ready.then_some(BlendView {
            pending: blend.asked.is_some(),
            link: blend.link.as_deref(),
            invitation: blend.looked.as_ref().map(|(_, invitation)| invitation),
        })
    }

    fn ask_blend(&mut self, ask: Ask) {
        if self.account.blend.asked.is_none() {
            self.account.blend.asked = Some(self.ask(ask));
            self.redraw(Key::Blend);
        }
    }

    pub fn blend_invite(&mut self) {
        self.ask_blend(Ask::BlendInvite);
    }

    /// The link that was made last, once more.
    pub fn blend_copy(&mut self) {
        if let Some(link) = self.account.blend.link.clone() {
            self.copy_invitation(link);
        }
    }

    pub fn blend_look(&mut self, link: &str) {
        if link.trim().is_empty() {
            let blend = &mut self.account.blend;
            blend.looked = None;
            // One that is being read is not wanted any more. A link that is
            // being made, or a Blend being joined, still is.
            if let Some(id) = blend.asked
                && matches!(self.account.asked.get(&id), Some(Ask::BlendLook(_)))
            {
                self.account.asked.remove(&id);
                self.account.blend.asked = None;
            }
            self.redraw(Key::Blend);
            return;
        }
        match blend_id(link) {
            Some(id) => self.ask_blend(Ask::BlendLook(id)),
            None => self.say("That is not an invitation to a Blend", true),
        }
    }

    pub fn blend_join(&mut self) {
        if let Some((id, invitation)) = &self.account.blend.looked
            && invitation.can_join
        {
            self.ask_blend(Ask::BlendJoin(id.clone()));
        }
    }

    pub(super) fn blend_answered(
        &mut self,
        ask: Ask,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        self.account.blend.asked = None;
        self.redraw(Key::Blend);
        match (ask, result) {
            (_, Ok(Answer::Link(link))) => {
                self.account.blend.link = Some(link.clone());
                self.copy_invitation(link);
            }
            (Ask::BlendLook(id), Ok(Answer::Invitation(invitation))) => {
                self.account.blend.looked = Some((id, invitation));
            }
            (_, Ok(Answer::Playlist(uri))) => {
                self.account.blend.looked = None;
                self.joined(&uri, now);
            }
            (ask, result) => {
                let words = match ask {
                    Ask::BlendInvite => "The invitation could not be made",
                    Ask::BlendLook(_) => "The invitation could not be read. It may be used already",
                    _ => "The Blend could not be joined",
                };
                self.refused(&result.err().unwrap_or_default(), words);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    const LINK: &str = "https://open.spotify.com/blend/invitation/ab-1?si=2";

    #[test]
    fn a_blends_number_is_in_its_link() {
        assert_eq!(blend_id(LINK).as_deref(), Some("ab-1"));
        let taste = "https://open.spotify.com/intl-de/blend/taste-match/ab/";
        assert_eq!(blend_id(taste).as_deref(), Some("ab"));
        assert_eq!(blend_id("https://open.spotify.com/blend/"), None);
        assert_eq!(blend_id("https://open.spotify.com/playlist/ab"), None);
        assert_eq!(blend_id("https://example.com/blend/ab"), None);
    }

    #[test]
    fn each_press_makes_an_invitation_and_copies_it() {
        let now = Instant::now();
        let mut state = opened(now);
        for link in ["one", "two"] {
            state.blend_invite();
            state.blend_invite();
            let out = asked(&mut state);
            assert_eq!(out.len(), 1);
            answer(&mut state, out[0].0, Ok(Answer::Link(link.into())), now);
            assert!(matches!(&state.out[0], Out::Copy(text) if text == link));
            assert_eq!(state.blend().unwrap().link, Some(link));
        }
        state.out.clear();
        state.blend_copy();
        assert!(matches!(&state.out[..], [Out::Copy(text)] if text == "two"));
    }

    #[test]
    fn an_invitation_is_looked_at_before_it_is_joined() {
        let now = Instant::now();
        let mut state = opened(now);
        state.blend_join();
        assert!(asked(&mut state).is_empty());
        state.blend_look(LINK);
        let id = asked(&mut state)[0].0;
        let invitation = Invitation {
            can_join: true,
            ..Invitation::default()
        };
        answer(&mut state, id, Ok(Answer::Invitation(invitation)), now);
        assert!(state.blend().unwrap().invitation.is_some());
        state.blend_join();
        let (id, ask) = asked(&mut state).remove(0);
        assert_eq!(ask, Ask::BlendJoin("ab-1".to_string()));
        answer(&mut state, id, Err(problem()), now);
        assert!(failed(&state) && state.blend().unwrap().invitation.is_some());
        state.blend_join();
        let id = asked(&mut state)[0].0;
        let uri = "spotify:playlist:blend".to_string();
        answer(&mut state, id, Ok(Answer::Playlist(uri.clone())), now);
        assert_eq!(state.nav.uri, uri);
        assert!(state.blend().unwrap().invitation.is_none());
    }

    #[test]
    fn a_closed_invitation_does_not_come_back() {
        let now = Instant::now();
        let mut state = opened(now);
        state.blend_look(LINK);
        let id = asked(&mut state)[0].0;
        state.blend_look("");
        assert!(!state.blend().unwrap().pending);
        answer(
            &mut state,
            id,
            Ok(Answer::Invitation(Invitation::default())),
            now,
        );
        assert!(state.blend().unwrap().invitation.is_none());
    }
}
