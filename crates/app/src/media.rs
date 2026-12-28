//! The system's media controls: the media keys, and Now Playing in Control
//! Centre and on the lock screen.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use fastframe_now_playing::{
    App, Command, Controls, NowPlaying, Playback, Repeat, State as Shown, Track,
};
use spotium_engine::images::ArtLoader;
use spotium_engine::player::RepeatMode;

use crate::page::Song;
use crate::state::State;
use crate::wake::Wake;

pub struct Media {
    controls: NowPlaying,
    art: ArtLoader,
    /// The cover looked for last, and its file once it is on disk.
    cover: Option<(String, PathBuf)>,
}

impl Media {
    /// On the main thread, which macOS sends the keys to.
    pub fn start(art: ArtLoader, wake: Arc<Wake>) -> Self {
        let mut app = App::new("spotium", "Spotium");
        // Nothing here brings a window forward or quits yet.
        app.can_raise = false;
        app.can_quit = false;
        Self {
            controls: NowPlaying::start(app, move || wake.wake()),
            art,
            cover: None,
        }
    }

    pub fn commands(&self) -> Vec<Command> {
        self.controls.commands()
    }

    /// Playback jumped, rather than went on.
    pub fn moved(&self, state: &State, now: Instant) {
        self.controls.seeked(position(state, now));
    }

    pub fn show(&mut self, state: &State, now: Instant) {
        let song = state.player.song.as_ref();
        let art_file = song.and_then(|song| self.cover(song));
        let mut shown = shown(state, now);
        if let Some(track) = &mut shown.track {
            track.art_file = art_file;
        }
        self.controls.update(shown);
    }

    /// The cover's file, which is there once the interface has shown it.
    fn cover(&mut self, song: &Song) -> Option<PathBuf> {
        if let Some((uri, file)) = &self.cover
            && *uri == song.uri
        {
            return Some(file.clone());
        }
        let file = [&song.large_image, &song.image]
            .into_iter()
            .flatten()
            .find_map(|url| self.art.cached_file(url))?;
        self.cover = Some((song.uri.clone(), file.clone()));
        Some(file)
    }
}

fn position(state: &State, now: Instant) -> Duration {
    Duration::from_millis(state.player.position_ms(now).into())
}

fn shown(state: &State, now: Instant) -> Shown {
    let player = &state.player;
    let Some(song) = &player.song else {
        return Shown::default();
    };
    Shown {
        playback: if player.playing {
            Playback::Playing
        } else {
            Playback::Paused
        },
        track: Some(Track {
            id: song.uri.clone(),
            title: song.name.clone(),
            artists: vec![song.artists.clone()],
            album: song.album.clone().unwrap_or_default(),
            duration: (song.duration_ms > 0)
                .then(|| Duration::from_millis(song.duration_ms.into())),
            art_url: song.large_image.clone(),
            url: Some(song.uri.clone()),
            ..Track::default()
        }),
        position: position(state, now),
        volume: Some(player.volume),
        shuffle: Some(player.shuffles()),
        repeat: Some(match player.repeats() {
            RepeatMode::Off => Repeat::Off,
            RepeatMode::Context => Repeat::Playlist,
            RepeatMode::Track => Repeat::Track,
        }),
        controls: Controls {
            play: true,
            pause: true,
            next: true,
            previous: true,
            seek: true,
        },
        ..Shown::default()
    }
}

/// What a key or the system's panel asks for.
pub fn obey(state: &mut State, command: Command, now: Instant) {
    let playing = state.player.playing;
    match command {
        Command::Play if !playing => state.toggle(now),
        Command::Pause | Command::Stop if playing => state.toggle(now),
        Command::PlayPause => state.toggle(now),
        Command::Next => state.next(now),
        Command::Previous => state.previous(now),
        Command::SeekBy(ms) => {
            let to = i64::from(state.player.position_ms(now)).saturating_add(ms);
            state.seek(to.clamp(0, i64::from(u32::MAX)) as u32, now);
        }
        // For a song that has since changed, it is too late.
        Command::SetPosition { track_id, position }
            if state
                .player
                .song
                .as_ref()
                .is_some_and(|song| song.uri == track_id) =>
        {
            let ms = u32::try_from(position.as_millis()).unwrap_or(u32::MAX);
            state.seek(ms, now);
        }
        Command::SetVolume(volume) => state.volume(volume, now),
        Command::SetShuffle(on) => state.shuffle(on, now),
        Command::SetRepeat(mode) => {
            let mode = match mode {
                Repeat::Off => "off",
                Repeat::Playlist => "all",
                Repeat::Track => "one",
            };
            state.repeat(mode, now);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spotium_engine::settings::{ProxyConfig, Settings};

    fn playing(now: Instant) -> State {
        let mut state = State::new(Settings::default(), ProxyConfig::System);
        let song = Song {
            uri: "spotify:track:a".to_string(),
            name: "A".to_string(),
            duration_ms: 200_000,
            ..Song::default()
        };
        state.player.play(song, None, None, Vec::new(), now);
        state
    }

    #[test]
    fn pause_never_starts_a_song_and_play_never_stops_one() {
        let now = Instant::now();
        let mut state = playing(now);
        obey(&mut state, Command::Play, now);
        assert!(state.player.playing);
        obey(&mut state, Command::Pause, now);
        assert!(!state.player.playing);
        obey(&mut state, Command::Pause, now);
        assert!(!state.player.playing);
        assert_eq!(shown(&state, now).playback, Playback::Paused);
    }

    #[test]
    fn a_seek_for_a_song_that_has_changed_is_ignored() {
        let now = Instant::now();
        let mut state = playing(now);
        let seek = |track_id: &str| Command::SetPosition {
            track_id: track_id.to_string(),
            position: Duration::from_secs(60),
        };
        obey(&mut state, seek("spotify:track:b"), now);
        assert_eq!(state.player.position_ms(now), 0);
        obey(&mut state, seek("spotify:track:a"), now);
        assert_eq!(state.player.position_ms(now), 60_000);
    }

    #[test]
    fn nothing_on_shows_nothing() {
        let state = State::new(Settings::default(), ProxyConfig::System);
        assert!(shown(&state, Instant::now()).track.is_none());
    }
}
