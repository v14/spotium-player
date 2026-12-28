//! What the song that plays is from, as the player itself has it. The
//! interface knows what it asked for, but Spotify's own app can start
//! something on this device too, and a press can come true after it was
//! given up. The player's word settles both.

use librespot_playback::player::PlayerEvent;
use librespot_protocol::player::PlayerState;

use crate::made_for_you::DJ_URI;
use crate::util::uri_kind;

/// Pairs the song the player plays with the playback state that names it:
/// they come apart, in either order.
#[derive(Default)]
pub(crate) struct Origin {
    /// The song that plays, by the address it was asked for with.
    playing: Option<String>,
    /// The last song of the playback state, and its context.
    said: Option<(String, String)>,
}

impl Origin {
    /// Follows the player. Whether another song starts, whose context is not
    /// known until it plays.
    pub fn observe(&mut self, event: &PlayerEvent) -> bool {
        match event {
            PlayerEvent::TrackChanged { .. } => {
                self.playing = None;
                true
            }
            PlayerEvent::Playing { track_id, .. } | PlayerEvent::Paused { track_id, .. } => {
                self.playing = Some(track_id.to_uri());
                false
            }
            PlayerEvent::Stopped { .. } => {
                self.playing = None;
                false
            }
            _ => false,
        }
    }

    pub fn adopt(&mut self, state: &PlayerState) {
        self.said = state
            .track
            .as_ref()
            .map(|track| (track.uri.clone(), state.context_uri.clone()));
    }

    /// The context of the song that plays, once both agree on the song.
    pub fn context(&self) -> Option<&str> {
        let (song, context) = self.said.as_ref()?;
        (self.playing.as_ref() == Some(song) && !context.is_empty()).then_some(context)
    }
}

/// A context for the log, by its kind alone.
pub fn kind(context: &str) -> &'static str {
    if context == DJ_URI {
        return "DJ";
    }
    if context.ends_with(":collection") {
        return "Liked Songs";
    }
    match uri_kind(context) {
        Some("playlist") => "a playlist",
        Some("album") => "an album",
        Some("artist") => "an artist",
        Some("show") => "a show",
        Some("station") => "a station",
        Some("web-api") => "a list of songs",
        _ => "something else",
    }
}

/// How much of DJ's set is there: its songs after this one, and how many of
/// all of them come with a line for the voice.
pub(crate) fn set_size(state: &PlayerState) -> (usize, usize) {
    let songs = state.track.as_ref().into_iter().chain(&state.next_tracks);
    let spoken = songs
        .filter(|song| {
            song.metadata
                .keys()
                .any(|key| key.starts_with("narration."))
        })
        .count();
    (state.next_tracks.len(), spoken)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use librespot_core::SpotifyUri;
    use librespot_protocol::player::ProvidedTrack;

    use super::*;

    const LIKED: &str = "spotify:user:someone:collection";
    const A: &str = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
    const B: &str = "spotify:track:7ouMYWpwJ422jRcDASZB7P";

    /// A song of DJ's set as Spotify hands it over: it names the place it was
    /// picked from, not DJ.
    fn picked(uri: &str) -> ProvidedTrack {
        ProvidedTrack {
            uri: uri.to_owned(),
            metadata: HashMap::from([
                ("context_uri".to_owned(), LIKED.to_owned()),
                ("entity_uri".to_owned(), LIKED.to_owned()),
                ("narration.intro.ssml".to_owned(), "Hello".to_owned()),
            ]),
            ..ProvidedTrack::default()
        }
    }

    fn state(uri: &str, context: &str) -> PlayerState {
        PlayerState {
            context_uri: context.to_owned(),
            track: Some(picked(uri)).into(),
            next_tracks: vec![picked(B), ProvidedTrack::default()],
            ..PlayerState::default()
        }
    }

    fn plays(uri: &str) -> PlayerEvent {
        PlayerEvent::Playing {
            play_request_id: 1,
            track_id: SpotifyUri::from_uri(uri).unwrap(),
            position_ms: 0,
        }
    }

    #[test]
    fn a_song_of_djs_set_is_from_dj_whatever_it_says_itself() {
        let mut origin = Origin::default();
        origin.adopt(&state(A, DJ_URI));
        assert_eq!(origin.context(), None, "nothing plays yet");
        origin.observe(&plays(A));
        assert_eq!(origin.context(), Some(DJ_URI));
        assert_eq!(set_size(&state(A, DJ_URI)), (2, 2));
    }

    #[test]
    fn a_state_about_another_song_says_nothing_about_this_one() {
        let mut origin = Origin::default();
        origin.adopt(&state(A, LIKED));
        origin.observe(&plays(B));
        assert_eq!(origin.context(), None);
        origin.adopt(&state(B, DJ_URI));
        assert_eq!(origin.context(), Some(DJ_URI));
        // No context at all is not one.
        origin.adopt(&state(B, ""));
        assert_eq!(origin.context(), None);
    }

    #[test]
    fn a_stopped_player_plays_from_nowhere() {
        let mut origin = Origin::default();
        origin.adopt(&state(A, DJ_URI));
        origin.observe(&plays(A));
        origin.observe(&PlayerEvent::Stopped {
            play_request_id: 1,
            track_id: SpotifyUri::from_uri(A).unwrap(),
        });
        assert_eq!(origin.context(), None);
    }

    #[test]
    fn the_log_names_a_kind_and_never_an_address() {
        assert_eq!(kind(DJ_URI), "DJ");
        assert_eq!(kind(LIKED), "Liked Songs");
        assert_eq!(kind("spotify:playlist:x"), "a playlist");
        assert_eq!(kind("spotify:web-api"), "a list of songs");
        assert_eq!(kind("-"), "something else");
    }
}
