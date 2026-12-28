//! Playing through the Spotify app on this Mac: it is started hidden, the
//! music moves to it, and Spotium is its remote control.

use std::time::{Duration, Instant};

use super::*;
use crate::mac::Order;

/// How long the app has to show up among the listener's devices.
const APPEARS: Duration = Duration::from_secs(30);
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// By then a computer under another name is taken for this one, when it is
/// the only one there is.
const BY_ANY_NAME: Duration = Duration::from_secs(12);

#[derive(Debug, Default, PartialEq)]
enum Stage {
    #[default]
    Off,
    Starting {
        since: Instant,
        look_at: Option<Instant>,
        /// What this computer is called, which is what the app calls itself.
        name: String,
    },
    On {
        id: String,
    },
}

#[derive(Debug, Default)]
pub struct SpotifyApp {
    pub installed: bool,
    stage: Stage,
}

impl SpotifyApp {
    pub fn status(&self) -> &'static str {
        match self.stage {
            Stage::Off => "off",
            Stage::Starting { .. } => "starting",
            Stage::On { .. } => "on",
        }
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        let Stage::Starting { since, look_at, .. } = &self.stage else {
            return None;
        };
        let until = *since + APPEARS;
        Some(look_at.map_or(until, |at| at.min(until)))
    }
}

impl State {
    fn spotify_stage(&mut self, stage: Stage) {
        self.spotify_app.stage = stage;
        self.dirty.spotify_app = true;
    }

    pub fn spotify_app(&mut self, on: bool, now: Instant) {
        if on {
            if self.spotify_app.stage != Stage::Off {
                return;
            }
            self.spotify_stage(Stage::Starting {
                since: now,
                look_at: None,
                name: String::new(),
            });
            self.out.push(Out::Mac(Order::OpenSpotify));
            return;
        }
        let stage = std::mem::take(&mut self.spotify_app.stage);
        self.dirty.spotify_app = true;
        if let Stage::On { id } = stage
            && self.away()
            && self.target() == Some(id)
        {
            self.come_back(now);
        }
    }

    pub(super) fn spotify_installed(&mut self, installed: bool) {
        self.spotify_app.installed = installed;
        self.dirty.spotify_app = true;
    }

    /// The app runs, on a computer of this name, or could not be started.
    pub(super) fn spotify_runs(&mut self, result: Result<String, String>, now: Instant) {
        let Stage::Starting { look_at, name, .. } = &mut self.spotify_app.stage else {
            return;
        };
        match result {
            Ok(computer) => {
                *name = computer;
                *look_at = Some(now);
                self.spotify_tick(now);
            }
            Err(problem) => {
                self.spotify_stage(Stage::Off);
                self.say(problem, true);
            }
        }
    }

    pub(super) fn spotify_tick(&mut self, now: Instant) {
        let Stage::Starting { since, look_at, .. } = &mut self.spotify_app.stage else {
            return;
        };
        if now >= *since + APPEARS {
            self.spotify_stage(Stage::Off);
            self.say(
                "The Spotify app did not show up among your devices. Open it and sign in there.",
                true,
            );
        } else if look_at.is_some_and(|at| now >= at) {
            *look_at = Some(now + LOOK_EVERY);
            self.api(ApiRequest::Devices);
        }
    }

    /// The listener's devices were read: the app may be among them now.
    pub(super) fn spotify_devices(&mut self, now: Instant) {
        let Stage::Starting { since, name, .. } = &self.spotify_app.stage else {
            return;
        };
        let own = self.settings.device_name.trim();
        let mut computers: Vec<_> = self.device_rows();
        computers.retain(|row| !row.here && row.kind == "computer" && row.name != own);
        let called = computers.iter().find(|row| row.name == *name);
        let found = match (called, &computers[..]) {
            (Some(row), _) => Some(row),
            (None, [only]) if now >= *since + BY_ANY_NAME => Some(only),
            _ => None,
        };
        let Some(id) = found.map(|row| row.id.clone()) else {
            return;
        };
        self.use_device(&id, now);
        self.spotify_stage(Stage::On { id });
    }

    /// Music that went elsewhere is not the app's any more.
    pub(super) fn spotify_after(&mut self) {
        if let Stage::On { id } = &self.spotify_app.stage
            && !(self.away() && self.target().as_ref() == Some(id))
        {
            self.spotify_stage(Stage::Off);
        }
    }
}

#[cfg(test)]
mod tests {
    use spotium_engine::api::models::Device;

    use super::super::tests::*;
    use super::*;

    fn computer(id: &str, name: &str) -> Device {
        Device {
            id: Some(id.to_string()),
            name: name.to_string(),
            kind: "Computer".to_string(),
            ..Device::default()
        }
    }

    fn asks(state: &mut State) -> usize {
        commands(state)
            .iter()
            .filter(|sent| matches!(sent, Command::Api(ApiRequest::Devices)))
            .count()
    }

    #[test]
    fn the_music_moves_to_the_app_once_it_is_there() {
        let now = Instant::now();
        let mut state = opened(now);
        state.spotify_app(true, now);
        assert_eq!(state.spotify_app.status(), "starting");
        state.spotify_runs(Ok("My Mac".to_string()), now);
        assert_eq!(asks(&mut state), 1);
        state.devices_arrived(Ok(vec![computer("other", "Office")]), now);
        assert_eq!(state.spotify_app.status(), "starting");
        let later = now + LOOK_EVERY;
        state.tick(later);
        assert_eq!(asks(&mut state), 1);
        let both = vec![computer("other", "Office"), computer("mine", "My Mac")];
        state.devices_arrived(Ok(both), later);
        state.after(later);
        assert_eq!(state.spotify_app.status(), "on");
        assert!(state.away());
        assert_eq!(state.other_device(), Some("My Mac"));

        state.spotify_app(false, later);
        state.after(later);
        assert_eq!(state.spotify_app.status(), "off");
        assert!(!state.away());
    }

    #[test]
    fn an_app_that_never_shows_up_is_given_up() {
        let now = Instant::now();
        let mut state = opened(now);
        state.spotify_app(true, now);
        state.spotify_runs(Ok("My Mac".to_string()), now);
        state.tick(now + APPEARS);
        assert_eq!(state.spotify_app.status(), "off");
        assert!(state.notice.is_some());
        assert_eq!(state.spotify_app.deadline(), None);
    }
}
