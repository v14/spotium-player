//! Playing on another device. What it plays is read from Spotify now and
//! then and shown by the same player, and what is pressed goes to it instead
//! of to this computer's engine.

use std::time::{Duration, Instant};

use spotium_engine::api::client::PlayRequest;
use spotium_engine::api::models::{ArtistRef, Context, Device, PlayableItem, PlaybackState};
use spotium_engine::backend::RemoteAction;
use spotium_engine::player::{LocalTrack, Playback};
use spotium_engine::zeroconf::{Receiver, merge_discovered};

use super::*;

/// After signing in, what plays elsewhere can wait for the library.
const FIRST_POLL: Duration = Duration::from_millis(700);
/// Spotify's own servers need a moment to know of a change.
const SETTLES: Duration = Duration::from_millis(1_200);
/// An answer that does not know of a press yet is asked for again.
const AGAIN: Duration = Duration::from_millis(1_500);
const SPACING: Duration = Duration::from_secs(1);
const WHILE_PLAYING: Duration = Duration::from_secs(15);
const WHILE_PAUSED: Duration = Duration::from_secs(30);
/// Without the engine nothing says that another device started to play.
const WITHOUT_ENGINE: Duration = Duration::from_secs(60);
const AFTER_ERROR: Duration = Duration::from_secs(60);
/// How long a chosen device has to take over.
const TAKES_OVER: Duration = Duration::from_secs(10);
const LIST_EVERY: Duration = Duration::from_secs(15);
const SEARCH_EVERY: Duration = Duration::from_secs(30);
/// How long a speaker has to show up in Spotify's list once it was asked in.
const JOINS: Duration = Duration::from_secs(30);
const JOIN_LOOK: Duration = Duration::from_secs(2);
/// An answer is on its way this long at most, so a smaller difference is not
/// worth moving the bar for.
const LAG_MS: u32 = 2_500;
/// The most songs the Web API plays as a list.
const MOST_URIS: usize = 500;

/// Starts elsewhere are counted from here, so none is taken for one of the
/// engine's.
const OTHERS: u64 = 1 << 32;

/// This computer, before the engine has told its id.
const HERE: &str = "here";

pub struct DeviceRow {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub active: bool,
    pub here: bool,
    /// From 0 to 1.
    pub volume: Option<f64>,
}

struct Remote {
    device: Device,
    state: LocalState,
    context: Option<String>,
}

/// The device the listener chose, until Spotify says it took over.
struct Wish {
    id: String,
    name: String,
    here: bool,
    until: Instant,
}

/// A speaker asked to join Spotify Connect, played on once it has.
struct Joining {
    id: Option<String>,
    name: String,
    until: Instant,
}

#[derive(Default)]
pub(super) struct Devices {
    shown: bool,
    list: Vec<Device>,
    receivers: Vec<Receiver>,
    list_at: Option<Instant>,
    search_at: Option<Instant>,
    /// This computer's id among them.
    local_id: Option<String>,

    seq: u64,
    poll_at: Option<Instant>,
    polled: Option<Instant>,
    /// What another device did when Spotify was asked last.
    remote: Option<Remote>,
    /// Another device has the music.
    there: bool,
    wish: Option<Wish>,
    joining: Option<Joining>,
    /// The other device has been told to start a song.
    starting: bool,
    volume_request: u64,
    /// The song shown is one another device left. What this computer had
    /// before that is old.
    left: bool,
    /// Come back here once the engine is there.
    come_back: bool,
}

impl Devices {
    fn poll_by(&mut self, at: Instant) {
        self.poll_at = Some(self.poll_at.map_or(at, |known| known.min(at)));
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        [
            self.poll_at,
            self.list_at,
            self.search_at,
            self.wish.as_ref().map(|wish| wish.until),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Another account, or none.
    pub(super) fn forgotten(&self) -> Self {
        Self {
            shown: self.shown,
            seq: self.seq + 1,
            ..Self::default()
        }
    }
}

fn kind(device: &Device) -> &'static str {
    match device.kind.to_ascii_lowercase().as_str() {
        "computer" => "computer",
        "smartphone" | "tablet" => "phone",
        "speaker" | "avr" | "audiodongle" | "audio_dongle" => "speaker",
        "tv" | "stb" | "gameconsole" | "game_console" => "tv",
        kind if kind.starts_with("cast") => "cast",
        _ => "other",
    }
}

fn volume_of(device: &Device) -> Option<f64> {
    device
        .volume_percent
        .filter(|_| device.supports_volume != Some(false))
        .map(|percent| f64::from(percent.min(100)) / 100.0)
}

fn receiver_id(receiver: &Receiver) -> String {
    receiver
        .device_id
        .clone()
        .unwrap_or_else(|| format!("lan:{}", receiver.name))
}

fn track_of(item: &PlayableItem) -> LocalTrack {
    let (artists, album) = match item {
        PlayableItem::Track(track) => (
            track.artists.clone(),
            track.album.as_ref().map(|album| album.name.clone()),
        ),
        PlayableItem::Episode(_) => (
            vec![ArtistRef {
                name: item.subtitle(),
                ..ArtistRef::default()
            }],
            None,
        ),
    };
    LocalTrack {
        uri: item.uri().to_string(),
        title: item.name().to_string(),
        artists,
        album: album.unwrap_or_default(),
        art_url: item.image(640).map(str::to_string),
        art_small_url: item.image(64).map(str::to_string),
        duration_ms: item.duration_ms(),
        is_episode: !item.is_track(),
    }
}

/// The page a device says it plays from, by the address it has here.
fn page_of(context: &Context) -> Option<String> {
    if context.uri.ends_with(":collection") {
        return Some(LIKED.to_string());
    }
    Some(context.uri.clone()).filter(|uri| !uri.is_empty())
}

fn play_request(load: LoadSpec) -> PlayRequest {
    let request = match load.context_uri {
        Some(uri) => {
            let request = PlayRequest::context(uri);
            match (load.offset_uri, load.offset_index) {
                (Some(uri), _) => request.starting_at_uri(uri),
                (None, Some(index)) => request.starting_at_index(index),
                (None, None) => request,
            }
        }
        None => {
            let index = load.offset_index.unwrap_or(0) as usize;
            let from = index.min(load.uris.len().saturating_sub(MOST_URIS));
            let uris = load.uris.into_iter().skip(from).take(MOST_URIS).collect();
            PlayRequest::tracks(uris).starting_at_index((index - from) as u32)
        }
    };
    PlayRequest {
        position_ms: load.position_ms,
        ..request
    }
}

fn starts(before: &LocalState, after: &LocalState) -> bool {
    let on = |state: &LocalState| {
        state.track.is_some() && matches!(state.playback, Playback::Playing | Playback::Loading)
    };
    on(after) && !on(before)
}

impl State {
    /// Whether another device has the music, or is about to.
    pub(super) fn away(&self) -> bool {
        match &self.devices.wish {
            Some(wish) => !wish.here,
            None => self.devices.there,
        }
    }

    /// Where a press goes. A device without an id is the one that plays.
    pub(super) fn target(&self) -> Option<String> {
        match &self.devices.wish {
            Some(wish) => Some(wish.id.clone()),
            None => self.devices.remote.as_ref()?.device.id.clone(),
        }
    }

    /// The device that plays, when it is not this one.
    pub fn other_device(&self) -> Option<&str> {
        if !self.away() {
            return None;
        }
        match &self.devices.wish {
            Some(wish) => Some(&wish.name),
            None => self
                .devices
                .remote
                .as_ref()
                .map(|remote| remote.device.name.as_str()),
        }
    }

    pub fn device_rows(&self) -> Vec<DeviceRow> {
        let away = self.away();
        let local = self.devices.local_id.as_deref();
        let is_local = |device: &Device| local.is_some() && device.id.as_deref() == local;
        let own = self.settings.device_name.trim();
        let volume = if away {
            f64::from(self.settings.volume) / f64::from(u16::MAX)
        } else {
            self.player.volume
        };
        let mut rows = vec![DeviceRow {
            id: local.unwrap_or(HERE).to_string(),
            name: if own.is_empty() { "This computer" } else { own }.to_string(),
            kind: "computer",
            active: !away,
            here: true,
            volume: Some(volume),
        }];
        let target = if away { self.target() } else { None };
        let playing = self
            .devices
            .remote
            .as_ref()
            .map(|remote| &remote.device)
            .filter(|device| {
                !self
                    .devices
                    .list
                    .iter()
                    .any(|listed| listed.id == device.id)
            });
        for device in self.devices.list.iter().chain(playing) {
            let Some(id) = device.id.as_ref().filter(|_| !is_local(device)) else {
                continue;
            };
            let active = target.as_ref() == Some(id);
            let volume = volume_of(device);
            rows.push(DeviceRow {
                id: id.clone(),
                name: device.name.clone(),
                kind: kind(device),
                active,
                here: false,
                volume: volume.map(|volume| if active { self.player.volume } else { volume }),
            });
        }
        for receiver in &self.devices.receivers {
            let id = receiver_id(receiver);
            let listed = |row: &DeviceRow| {
                row.id == id || (receiver.device_id.is_none() && row.name == receiver.name)
            };
            if rows.iter().any(listed) {
                continue;
            }
            rows.push(DeviceRow {
                id,
                name: receiver.name.clone(),
                kind: if receiver.cast { "cast" } else { "speaker" },
                active: false,
                here: false,
                volume: None,
            });
        }
        rows
    }

    pub fn devices_shown(&mut self, on: bool, now: Instant) {
        if on == self.devices.shown {
            return;
        }
        self.devices.shown = on;
        self.devices.list_at = on.then_some(now);
        self.devices.search_at = on.then_some(now);
        self.dirty.devices = true;
        self.devices_tick(now);
    }

    pub fn use_device(&mut self, id: &str, now: Instant) {
        let Some(row) = self.device_rows().into_iter().find(|row| row.id == id) else {
            return;
        };
        if row.active {
            return;
        }
        self.devices.joining = None;
        self.devices.come_back = false;
        if row.here {
            self.come_back(now);
            return;
        }
        let receiver = self
            .devices
            .receivers
            .iter()
            .find(|receiver| receiver_id(receiver) == id)
            .cloned();
        let listed = |device: &Device| device.id.as_deref() == Some(id);
        let known = self.devices.list.iter().any(listed)
            || self
                .devices
                .remote
                .as_ref()
                .is_some_and(|remote| listed(&remote.device));
        if let (false, Some(receiver)) = (known, receiver) {
            self.say(format!("Connecting to {}", receiver.name), false);
            self.devices.joining = Some(Joining {
                id: receiver.device_id.clone(),
                name: receiver.name.clone(),
                until: now + JOINS,
            });
            self.command(Command::ActivateReceiver(Box::new(receiver)));
            return;
        }
        self.wish(row.id.clone(), row.name, false, now);
        if let Some(volume) = row.volume {
            self.player.set_volume(volume, now);
        }
        match self.pending_load.take() {
            // Pressed before this computer could play: it plays there.
            Some((load, shuffle)) => self.load(load, shuffle),
            None => self.api(ApiRequest::Transfer {
                device_id: row.id,
                play: self.player.playing,
            }),
        }
    }

    pub(super) fn come_back(&mut self, now: Instant) {
        if !self.engine_ready {
            self.devices.come_back = true;
            self.need_engine();
            return;
        }
        let id = self.devices.local_id.clone().unwrap_or_default();
        self.wish(id, "This computer".to_string(), true, now);
        self.player
            .set_volume(f64::from(self.settings.volume) / f64::from(u16::MAX), now);
        self.engine(PlayerCommand::Transfer);
        self.devices.poll_at = Some(now + AGAIN);
    }

    fn wish(&mut self, id: String, name: String, here: bool, now: Instant) {
        self.devices.wish = Some(Wish {
            id,
            name,
            here,
            until: now + TAKES_OVER,
        });
        self.devices.seq += 1;
        self.volume_rests = None;
        self.place_changed(now);
    }

    fn place_changed(&mut self, now: Instant) {
        self.dirty.devices = true;
        self.dirty.player = true;
        self.dirty.position = true;
        self.queue_at = Some(now + QUEUE_RESTS);
        self.listen(now);
    }

    /// Sends a press to the device that has the music.
    pub(super) fn remote(&mut self, command: PlayerCommand) {
        // An answer on its way knows nothing of this.
        self.devices.seq += 1;
        let device_id = self.target();
        let before = self.devices.remote.as_ref().map(|remote| &remote.state);
        let was_shuffled = before.map(|state| state.shuffle);
        let was_repeating = before.map(|state| state.repeat);
        let mut sends = Vec::new();
        let mut play = None;
        let (mut position_ms, mut percent) = (0, 0);
        let mut on = false;
        let mut repeat = String::new();
        match command {
            PlayerCommand::Toggle => sends.push(if self.player.playing {
                RemoteAction::Play
            } else {
                RemoteAction::Pause
            }),
            PlayerCommand::Next => {
                self.devices.starting = true;
                sends.push(RemoteAction::Next);
            }
            PlayerCommand::Previous => {
                self.devices.starting = true;
                sends.push(RemoteAction::Previous);
            }
            PlayerCommand::Seek(ms) => {
                position_ms = ms;
                sends.push(RemoteAction::Seek);
            }
            PlayerCommand::Volume(volume) => {
                self.devices.volume_request += 1;
                percent = (f64::from(volume) * 100.0 / f64::from(u16::MAX)).round() as u8;
                sends.push(RemoteAction::Volume {
                    request: self.devices.volume_request,
                });
            }
            PlayerCommand::Shuffle(shuffle) => {
                on = shuffle;
                sends.push(RemoteAction::Shuffle);
            }
            PlayerCommand::Repeat(mode) => {
                repeat = mode.api_name().to_string();
                sends.push(RemoteAction::Repeat);
            }
            PlayerCommand::Load(load) => {
                self.devices.starting = true;
                if let Some(mode) = load.repeat
                    && was_repeating != Some(mode)
                {
                    repeat = mode.api_name().to_string();
                    sends.push(RemoteAction::Repeat);
                }
                let shuffle = load.shuffle;
                let request = play_request(load);
                if shuffle == Some(true) {
                    self.api(ApiRequest::ShufflePlay {
                        device_id: device_id.clone(),
                        play: request,
                    });
                } else {
                    if shuffle == Some(false) && was_shuffled != Some(false) {
                        sends.push(RemoteAction::Shuffle);
                    }
                    play = Some(request);
                    sends.push(RemoteAction::Play);
                }
            }
            PlayerCommand::AddToQueue(uri) => {
                self.api(ApiRequest::AddToQueue {
                    uri,
                    device_id,
                    label: String::new(),
                });
                return;
            }
            // Not in the middle of a drag, and what the Web API cannot do is
            // refused before it gets here.
            PlayerCommand::VolumePreview(_)
            | PlayerCommand::RemoveNextTrack { .. }
            | PlayerCommand::ClearQueue
            | PlayerCommand::DjJump
            | PlayerCommand::Transfer => return,
        }
        for action in sends {
            self.api(ApiRequest::Remote {
                action,
                device_id: device_id.clone(),
                play: play.clone().filter(|_| action == RemoteAction::Play),
                position_ms,
                percent,
                flag: on,
                repeat: repeat.clone(),
            });
        }
    }

    pub(super) fn remote_answered(
        &mut self,
        action: RemoteAction,
        result: Result<(), ApiError>,
        now: Instant,
    ) {
        self.devices.poll_by(now + SETTLES);
        let Err(error) = result else { return };
        if let RemoteAction::Volume { request } = action
            && request != self.devices.volume_request
        {
            return;
        }
        // Spotify refuses to pause what is paused, and the like.
        let already = matches!(
            &error,
            ApiError::Status { status: 403, message }
                if message.to_ascii_lowercase().contains("restriction")
        ) && matches!(action, RemoteAction::Play | RemoteAction::Pause);
        if already {
            return;
        }
        self.say(words(&error), true);
        self.devices.starting = false;
        self.player.refused(now);
        self.follow_row();
        self.song_changed(now);
        self.dirty.position = true;
        self.dirty.devices = true;
    }

    pub(super) fn transferred(&mut self, id: &str, result: Result<(), ApiError>, now: Instant) {
        self.devices.poll_by(now + SETTLES);
        if self.devices.shown {
            self.devices.list_at = Some(now + SETTLES);
        }
        let Err(error) = result else { return };
        if self.devices.wish.as_ref().is_some_and(|wish| wish.id == id) {
            self.say(words(&error), true);
            self.give_up_wish(now);
        }
    }

    /// The chosen device did not take over: back to the one that has it.
    fn give_up_wish(&mut self, now: Instant) {
        self.devices.wish = None;
        self.place_changed(now);
        if self.devices.there {
            self.show_remote(now);
        } else if !self.devices.left {
            self.reported(self.local.clone(), now);
        }
    }

    /// What this computer's engine reports, when that is what is shown.
    /// Whether it is.
    pub(super) fn is_shown(&mut self, before: &LocalState, now: Instant) -> bool {
        let local = &self.local;
        let took_over = match &self.devices.wish {
            Some(wish) => wish.here && local.is_active(),
            None => self.devices.there && starts(before, local),
        };
        if took_over {
            self.devices.wish = None;
            self.devices.there = false;
            self.devices.remote = None;
            self.devices.left = false;
            self.place_changed(now);
            return true;
        }
        if self.devices.wish.is_some() || self.devices.there {
            return false;
        }
        if self.devices.left && local.is_active() {
            self.devices.left = false;
        }
        // It could not be picked up: it waits where it was.
        if self.devices.left && local.error.is_some() && local.error != before.error {
            self.player.rest(now);
            self.resume.handed = false;
            self.dirty.player = true;
            self.dirty.position = true;
        }
        !self.devices.left
    }

    /// This computer is told to play something.
    pub(super) fn plays_here(&mut self) {
        // An answer on its way knows nothing of this.
        self.devices.seq += 1;
    }

    pub(super) fn engine_is(&mut self, ready: bool, now: Instant) {
        let changed = ready != self.engine_ready;
        self.engine_ready = ready;
        if !changed {
            return;
        }
        self.dirty.devices = true;
        // Whether songs can be hidden in it.
        self.dirty.page = true;
        if ready {
            self.follow_friends(now);
            self.account_ready();
            self.read_hidden();
        }
        if ready && self.page.as_ref().is_some_and(|page| !page.tags.read) {
            self.ask_tags();
        }
        if ready && std::mem::take(&mut self.devices.come_back) && self.away() {
            self.come_back(now);
        }
        if !ready && !self.username.is_empty() {
            self.devices.poll_by(now + WITHOUT_ENGINE);
        }
    }

    /// Whether Spotify's number of a device is this computer's.
    pub(super) fn is_here(&self, device: &str) -> bool {
        self.devices.local_id.as_deref() == Some(device)
    }

    pub(super) fn local_id_is(&mut self, id: &str, now: Instant) {
        self.devices.local_id = Some(id.to_string());
        self.dirty.devices = true;
        // What Spotify still knew of this computer from the last time looked
        // like another device until now.
        let own = |remote: &Remote| remote.device.id.as_deref() == Some(id);
        if self.devices.wish.is_none() && self.devices.remote.as_ref().is_some_and(own) {
            self.leave(now);
        }
    }

    pub(super) fn first_poll(&mut self, now: Instant) {
        self.devices.poll_by(now + FIRST_POLL);
    }

    pub(super) fn remote_changed(&mut self, now: Instant) {
        let spaced = self.devices.polled.map_or(now, |last| last + SPACING);
        self.devices.poll_by(spaced.max(now));
    }

    pub(super) fn remote_volume(&mut self, id: &str, volume: u16, now: Instant) {
        if let Some(remote) = &mut self.devices.remote
            && remote.device.id.as_deref() == Some(id)
        {
            remote.state.volume = volume;
            if self.devices.there && self.devices.wish.is_none() {
                self.show_remote(now);
            }
            self.dirty.devices = true;
        }
    }

    pub(super) fn playback_arrived(
        &mut self,
        seq: u64,
        result: Result<Option<PlaybackState>, ApiError>,
        now: Instant,
    ) {
        if seq != self.devices.seq {
            self.devices.poll_by(now + SETTLES);
            return;
        }
        let state = match result {
            Ok(state) => state.unwrap_or_default(),
            Err(error) => {
                log::info!("what plays elsewhere could not be read: {error}");
                self.devices.poll_by(now + AFTER_ERROR);
                return;
            }
        };
        let id = state.device.as_ref().and_then(|device| device.id.clone());
        let elsewhere = state.device.is_some() && (id.is_none() || id != self.devices.local_id);
        if let Some(wish) = &self.devices.wish {
            // Of this computer the engine says so itself, once it has the
            // song. Without one there was nothing to bring here.
            let done = if wish.here {
                !elsewhere && !self.devices.there
            } else {
                id.as_ref() == Some(&wish.id)
            };
            if !done {
                self.devices.poll_by(now + AGAIN);
                return;
            }
            if wish.here {
                self.devices.wish = None;
                return;
            }
            self.devices.wish = None;
            self.devices.there = true;
            self.place_changed(now);
        } else if !self.devices.there {
            // Something was just pressed here, or plays here: that is newer.
            let busy = !self.player.settled() || self.pending_load.is_some();
            let playing = self.engine_ready
                && self.local.is_active()
                && self.local.playback != Playback::Paused;
            if elsewhere && (busy || playing) {
                self.devices.poll_by(now + 3 * AGAIN);
                return;
            }
        }
        let device = match state.device {
            Some(device)
                if elsewhere
                    && (state.is_playing || state.item.is_some() || self.devices.there) =>
            {
                device
            }
            _ => {
                if self.devices.there {
                    self.leave(now);
                }
                if !self.engine_ready {
                    self.devices.poll_by(now + WITHOUT_ENGINE);
                }
                return;
            }
        };
        let track = state.item.as_ref().map(track_of);
        let uri = track.as_ref().map(|track| track.uri.clone());
        let same = uri.is_some() && uri.as_deref() == self.player.engine_uri();
        // A song that was asked to start over is another start, but the old
        // one still on is none.
        let chosen = self.player.song.as_ref().map(|song| song.uri.as_str());
        let begun = self.devices.starting && uri.is_some() && uri.as_deref() == chosen;
        self.devices.starting &= !begun;
        let sequence = self.player.track_sequence().max(OTHERS) + u64::from(!same || begun);

        let mut position_ms = state.progress_ms.unwrap_or(0);
        let shown = self.player.position_ms(now);
        if same && !begun && state.is_playing && self.player.running() {
            position_ms = if position_ms.abs_diff(shown) < LAG_MS {
                shown
            } else {
                position_ms
            };
        }
        let volume = volume_of(&device).unwrap_or(self.player.volume);
        let arrived = !self.devices.there;
        self.devices.there = true;
        self.devices.left = false;
        self.devices.remote = Some(Remote {
            device,
            context: state.context.as_ref().and_then(page_of),
            state: LocalState {
                playback: match (&track, state.is_playing) {
                    (None, _) => Playback::Stopped,
                    (_, true) => Playback::Playing,
                    (_, false) => Playback::Paused,
                },
                track,
                position_ms,
                position_at: state.is_playing.then_some(now),
                volume: (volume * f64::from(u16::MAX)).round() as u16,
                shuffle: state.shuffle_state,
                repeat: RepeatMode::from_api(&state.repeat_state),
                connected: true,
                track_sequence: sequence,
                ..LocalState::default()
            },
        });
        if arrived {
            self.place_changed(now);
        }
        self.dirty.devices = true;
        self.show_remote(now);
        self.poll_later(now);
    }

    /// When a look at the other device is worth another request.
    fn poll_later(&mut self, now: Instant) {
        let Some(remote) = &self.devices.remote else {
            return;
        };
        let state = &remote.state;
        let agrees = self.player.settled()
            && self.player.playing == (state.playback == Playback::Playing)
            && (self.player.is_dj()
                || self.player.shuffle == state.shuffle && self.player.repeat == state.repeat);
        let wait = if !agrees {
            AGAIN
        } else if state.playback == Playback::Playing {
            let duration = state.track.as_ref().map_or(0, |track| track.duration_ms);
            let left = Duration::from_millis(duration.saturating_sub(state.position_ms).into());
            WHILE_PLAYING.min(left + SPACING)
        } else {
            WHILE_PAUSED
        };
        self.devices.poll_at = Some(now + wait);
    }

    fn show_remote(&mut self, now: Instant) {
        let Some(remote) = &self.devices.remote else {
            return;
        };
        let (state, context) = (remote.state.clone(), remote.context.clone());
        let old = self.player.song.as_ref().map(|song| song.uri.clone());
        self.reported(state, now);
        if !self.player.settled() || self.player.song.is_none() {
            return;
        }
        let song = self.player.song.as_ref().map(|song| song.uri.clone());
        let known = context.is_some() && self.player.context != context;
        // Songs played as a list have no page to name. Shown from one here,
        // they still are its songs.
        let lost = context.is_none() && song != old && self.player.position_in_page.is_none();
        if known || lost {
            self.player.context = context;
            self.player.position_in_page = None;
            self.follow_row();
            self.dirty.player = true;
        }
    }

    /// Nothing plays elsewhere any more. The song stays, paused, unless this
    /// computer has one.
    fn leave(&mut self, now: Instant) {
        self.devices.there = false;
        let remote = self.devices.remote.take();
        self.place_changed(now);
        if self.local.is_active() {
            self.reported(self.local.clone(), now);
        } else if let Some(remote) = remote {
            self.left_here();
            let state = LocalState {
                playback: Playback::Paused,
                position_ms: self.player.position_ms(now),
                position_at: None,
                volume: self.settings.volume,
                ..remote.state
            };
            self.reported(state, now);
        }
    }

    /// Another device has the music but rests: what is pressed now can start
    /// here. Whether it can.
    pub(super) fn take_from_paused(&mut self, now: Instant) -> bool {
        let rests = |remote: &Remote| remote.state.playback != Playback::Playing;
        if self.devices.wish.is_some() || !self.devices.remote.as_ref().is_some_and(rests) {
            return false;
        }
        self.leave(now);
        self.plays_here();
        true
    }

    /// The song shown is nobody's: this computer's engine has yet to get it.
    pub(super) fn left_here(&mut self) {
        self.devices.left = true;
        self.resume.handed = false;
    }

    pub(super) fn is_left(&self) -> bool {
        self.devices.left
    }

    /// The engine has nothing on: the queue ended, or its song was refused.
    /// It ignores every press but a load. Asked before a press shows, which
    /// makes it look as if a song were on its way.
    pub(super) fn is_idle(&self) -> bool {
        let nothing = matches!(self.local.playback, Playback::Stopped | Playback::Loading);
        nothing
            && !self.local.loading
            && !self.away()
            && self.pending_load.is_none()
            && self.player.settled()
    }

    /// Plays the shown song here when this computer's engine does not have
    /// it: from where another device or the last run left it, or again once
    /// the engine has gone idle. Whether that was needed.
    pub(super) fn pick_up(&mut self, idle: bool, now: Instant) -> bool {
        if self.away() || !(self.devices.left || idle) || !self.player.playing {
            return false;
        }
        if let Some(load) = self.dj_again(now) {
            self.player.resume(now);
            self.load(load, false);
            return true;
        }
        let Some(song) = &self.player.song else {
            return false;
        };
        let context = self
            .player
            .context
            .as_deref()
            .filter(|_| !self.player.aside);
        let context = context.filter(|uri| {
            *uri == LIKED || matches!(uri_kind(uri), Some("playlist" | "album" | "show"))
        });
        let mut load = LoadSpec {
            position_ms: self.player.position_ms(now),
            play: true,
            shuffle: Some(self.player.shuffle),
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        match context {
            Some(uri) => {
                load.context_uri = Some(playing::play_address(uri, &self.username));
                load.offset_uri = Some(song.uri.clone());
                load.instead = self.player.song_and_next();
            }
            None => load.uris = self.player.song_and_next(),
        }
        log::debug!(
            "picking up the song left on, from {}, {} known to follow",
            context.map_or("no page", spotium_engine::origin::kind),
            self.player.queue.len()
        );
        self.player.resume(now);
        self.load(load, false);
        true
    }

    pub(super) fn devices_arrived(&mut self, result: Result<Vec<Device>, ApiError>, now: Instant) {
        match result {
            Ok(list) => {
                self.devices.list = list;
                self.dirty.devices = true;
                self.spotify_devices(now);
            }
            Err(error) => {
                if self.devices.shown && self.devices.list.is_empty() {
                    self.say(words(&error), true);
                }
                if self.devices.list_at.is_some() {
                    self.devices.list_at = Some(now + AFTER_ERROR);
                }
                return;
            }
        }
        let Some(joining) = &self.devices.joining else {
            return;
        };
        let found = self
            .devices
            .list
            .iter()
            .find(|device| match &joining.id {
                Some(id) => device.id.as_ref() == Some(id),
                None => device.name == joining.name,
            })
            .and_then(|device| device.id.clone());
        if let Some(id) = found {
            self.use_device(&id, now);
        } else if now >= joining.until {
            let name = joining.name.clone();
            self.devices.joining = None;
            self.say(format!("{name} did not answer"), true);
        } else {
            self.devices.list_at = Some(now + JOIN_LOOK);
        }
    }

    pub(super) fn receivers_found(&mut self, receivers: Vec<Receiver>, whole: bool) {
        if whole {
            self.devices.receivers = receivers;
        } else {
            merge_discovered(&mut self.devices.receivers, receivers);
        }
        self.dirty.devices = true;
    }

    pub(super) fn receiver_joined(&mut self, name: &str, result: Result<(), String>, now: Instant) {
        let Some(joining) = &mut self.devices.joining else {
            return;
        };
        if joining.name != name {
            return;
        }
        match result {
            Ok(()) => {
                joining.until = now + JOINS;
                self.devices.list_at = Some(now + JOIN_LOOK);
            }
            Err(error) => {
                self.devices.joining = None;
                log::warn!("a speaker could not be connected: {error}");
                self.say(format!("Could not connect to {name}"), true);
            }
        }
    }

    pub(super) fn devices_tick(&mut self, now: Instant) {
        let due = |at: &mut Option<Instant>| at.take_if(|at| now >= *at).is_some();
        if let Some(wish) = self.devices.wish.take_if(|wish| now >= wish.until) {
            self.say(format!("{} did not answer", wish.name), true);
            self.give_up_wish(now);
            self.devices.poll_at = Some(now);
        }
        if due(&mut self.devices.poll_at) {
            self.devices.seq += 1;
            self.devices.polled = Some(now);
            self.api(ApiRequest::PlaybackState {
                seq: self.devices.seq,
            });
        }
        if due(&mut self.devices.list_at) {
            self.devices.list_at = self.devices.shown.then_some(now + LIST_EVERY);
            self.api(ApiRequest::Devices);
        }
        if due(&mut self.devices.search_at) {
            self.devices.search_at = self.devices.shown.then_some(now + SEARCH_EVERY);
            self.command(Command::DiscoverReceivers);
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::*;
    use super::*;
    use spotium_engine::api::models::Track;
    use spotium_engine::made_for_you::DJ_URI;

    fn phone() -> Device {
        Device {
            id: Some("phone".to_string()),
            name: "Phone".to_string(),
            kind: "Smartphone".to_string(),
            volume_percent: Some(50),
            supports_volume: Some(true),
            is_active: true,
            ..Device::default()
        }
    }

    fn on_phone(song: &str, playing: bool, ms: u32) -> PlaybackState {
        PlaybackState {
            device: Some(phone()),
            is_playing: playing,
            progress_ms: Some(ms),
            repeat_state: "off".to_string(),
            item: Some(PlayableItem::Track(Track {
                uri: format!("spotify:track:{song}"),
                name: song.to_string(),
                duration_ms: 100_000,
                ..Track::default()
            })),
            ..PlaybackState::default()
        }
    }

    fn poll(state: &mut State, answer: Option<PlaybackState>, now: Instant) {
        let seq = state.devices.seq;
        state.event(
            Event::Api(Box::new(ApiResponse::PlaybackState {
                seq,
                result: Ok(answer),
            })),
            now,
        );
    }

    fn ready(now: Instant) -> State {
        let mut state = opened(now);
        state.event(
            Event::Playback(LocalPlayback::Ready {
                device_id: "mac".to_string(),
            }),
            now,
        );
        commands(&mut state);
        state
    }

    pub fn away(now: Instant) -> State {
        let mut state = ready(now);
        poll(&mut state, Some(on_phone("a", true, 30_000)), now);
        commands(&mut state);
        state
    }

    fn sent(state: &mut State) -> Vec<(RemoteAction, Option<String>)> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Api(ApiRequest::Remote {
                    action, device_id, ..
                }) => Some((action, device_id)),
                Command::Player(_) => panic!("the engine was told of another device's music"),
                _ => None,
            })
            .collect()
    }

    fn name(state: &State) -> &str {
        state.player.song.as_ref().map_or("", |song| &song.name)
    }

    #[test]
    fn another_devices_music_shows_and_obeys() {
        let now = Instant::now();
        let mut state = away(now);
        assert_eq!(name(&state), "a");
        assert_eq!(state.other_device(), Some("Phone"));
        assert!(state.player.playing && state.player.running());
        assert!((state.player.volume - 0.5).abs() < 0.01);
        assert!(state.player.position_ms(now) >= 30_000);

        let to = Some("phone".to_string());
        state.toggle(now);
        assert!(!state.player.playing);
        assert_eq!(sent(&mut state), [(RemoteAction::Pause, to.clone())]);
        state.next(now);
        assert_eq!(sent(&mut state), [(RemoteAction::Next, to)]);
        // This computer's own volume is another one.
        let own = state.settings.volume;
        state.volume(0.2, now);
        assert_eq!(state.settings.volume, own);
        state.tick(now + VOLUME_RESTS);
        assert!(matches!(
            sent(&mut state)[..],
            [(RemoteAction::Volume { .. }, _)]
        ));
    }

    #[test]
    fn dj_starts_here_when_the_other_device_only_rests() {
        let now = Instant::now();
        let mut state = away(now);
        poll(&mut state, Some(on_phone("a", false, 30_000)), now);
        commands(&mut state);
        state.play_uri(DJ_URI, now);
        assert!(!state.away() && state.player.is_dj() && state.notice.is_none());
        let sent = loads(&mut state);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].context_uri.as_deref(), Some(DJ_URI));
        // What was on its way about the phone changes nothing.
        poll(&mut state, Some(on_phone("a", false, 30_000)), now);
        assert!(!state.away() && state.player.is_dj());
        let mut on = engine(Some("x"), 1);
        on.context = Some(DJ_URI.to_string());
        state.event(Event::Local(Box::new(on)), now);
        assert!(state.player.is_dj() && name(&state) == "x");
    }

    #[test]
    fn the_song_here_knows_its_page_after_another_device_was_shown() {
        let now = Instant::now();
        let mut state = ready(now);
        state.play_uri(DJ_URI, now);
        let mut on = engine(Some("x"), 1);
        on.context = Some(DJ_URI.to_string());
        on.playback = Playback::Paused;
        state.event(Event::Local(Box::new(on)), now);
        // Paused here, the listener plays Liked Songs on the phone.
        let mut there = on_phone("a", true, 0);
        there.context = Some(Context {
            uri: "spotify:user:me:collection".to_string(),
            kind: "collection".to_string(),
        });
        let later = now + Duration::from_secs(5);
        poll(&mut state, Some(there), later);
        assert_eq!(state.player.context.as_deref(), Some(LIKED));
        poll(&mut state, None, later);
        assert!(state.player.is_dj() && name(&state) == "x");
    }

    #[test]
    fn a_song_chosen_there_is_not_undone_by_an_old_answer() {
        let now = Instant::now();
        let mut state = away(now);
        let old = state.devices.seq;
        state.play_row("r2", now);
        assert_eq!(name(&state), "c");
        assert!(
            sent(&mut state)
                .iter()
                .any(|(action, _)| *action == RemoteAction::Play)
        );
        state.event(
            Event::Api(Box::new(ApiResponse::PlaybackState {
                seq: old,
                result: Ok(Some(on_phone("a", true, 31_000))),
            })),
            now,
        );
        // Asked later, but Spotify still tells the old song.
        poll(&mut state, Some(on_phone("a", true, 32_000)), now);
        assert_eq!(name(&state), "c");
        assert!(!state.player.settled());
        assert_eq!(state.devices.poll_at, Some(now + AGAIN));
        poll(&mut state, Some(on_phone("c", true, 500)), now + AGAIN);
        assert_eq!(name(&state), "c");
        assert!(state.player.settled() && state.player.running());
        assert_eq!(state.playing_row(), Some(2));
    }

    #[test]
    fn a_refused_press_is_undone() {
        let now = Instant::now();
        let mut state = away(now);
        state.play_row("r2", now);
        state.remote_answered(
            RemoteAction::Play,
            Err(ApiError::Status {
                status: 404,
                message: "Device not found".to_string(),
            }),
            now,
        );
        assert_eq!(name(&state), "a");
        assert!(state.player.settled());
        assert!(state.notice.as_ref().is_some_and(|notice| notice.error));
    }

    #[test]
    fn music_moves_to_the_chosen_device_at_once() {
        let now = Instant::now();
        let mut state = ready(now);
        state.play_row("r0", now);
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        state.event(
            Event::Api(Box::new(ApiResponse::Devices(Ok(vec![phone()])))),
            now,
        );
        commands(&mut state);
        state.use_device("phone", now);
        assert_eq!(state.other_device(), Some("Phone"));
        assert!(commands(&mut state).iter().any(|command| matches!(
            command,
            Command::Api(ApiRequest::Transfer { device_id, play: true }) if device_id == "phone"
        )));
        // The engine lets go, and Spotify is late to say who has it.
        state.event(Event::Local(Box::new(engine(None, 1))), now);
        poll(&mut state, None, now);
        assert_eq!(state.other_device(), Some("Phone"));
        assert!(name(&state) == "a" && state.player.playing);
        poll(&mut state, Some(on_phone("a", true, 2_000)), now);
        assert!(state.devices.wish.is_none() && state.devices.there);
        assert!(
            state
                .device_rows()
                .iter()
                .any(|row| row.active && !row.here)
        );
    }

    #[test]
    fn music_comes_back_once_the_engine_has_it() {
        let now = Instant::now();
        let mut state = away(now);
        let here = state.device_rows()[0].id.clone();
        assert_eq!(here, "mac");
        state.use_device(&here, now);
        assert_eq!(state.other_device(), None);
        assert!(
            commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::Player(PlayerCommand::Transfer)))
        );
        poll(&mut state, Some(on_phone("a", true, 31_000)), now);
        assert!(state.other_device().is_none() && name(&state) == "a");
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        assert!(state.devices.wish.is_none() && !state.devices.there);
        state.toggle(now);
        assert!(
            commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::Player(PlayerCommand::Toggle)))
        );
    }

    #[test]
    fn a_device_that_does_not_answer_gives_the_music_back() {
        let now = Instant::now();
        let mut state = ready(now);
        state.play_row("r0", now);
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        state.event(
            Event::Api(Box::new(ApiResponse::Devices(Ok(vec![phone()])))),
            now,
        );
        state.use_device("phone", now);
        state.tick(now + TAKES_OVER);
        assert_eq!(state.other_device(), None);
        assert!(state.notice.as_ref().is_some_and(|notice| notice.error));
    }

    #[test]
    fn what_another_device_left_goes_on_here() {
        let now = Instant::now();
        let mut state = away(now);
        poll(&mut state, None, now);
        assert_eq!(state.other_device(), None);
        assert!(name(&state) == "a" && !state.player.playing);
        // The engine's last word is older than that.
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        assert_eq!(name(&state), "a");
        commands(&mut state);
        state.toggle(now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.uris, ["spotify:track:a"]);
        assert!(load.position_ms >= 30_000);
    }

    #[test]
    fn this_computer_is_not_another_device() {
        let now = Instant::now();
        let mut state = opened(now);
        poll(&mut state, Some(on_phone("a", false, 30_000)), now);
        assert!(state.other_device().is_some());
        state.local_id_is("phone", now);
        assert_eq!(state.other_device(), None);
        assert_eq!(state.device_rows().len(), 1);
        assert!(name(&state) == "a" && !state.player.playing);
    }

    #[test]
    fn music_playing_here_is_not_taken_for_anothers() {
        let now = Instant::now();
        let mut state = ready(now);
        state.play_row("r0", now);
        poll(&mut state, Some(on_phone("d", true, 0)), now);
        assert!(name(&state) == "a" && state.other_device().is_none());
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        poll(&mut state, Some(on_phone("d", true, 0)), now);
        assert!(name(&state) == "a" && state.other_device().is_none());
    }

    #[test]
    fn the_list_is_read_only_while_shown() {
        let now = Instant::now();
        let mut state = ready(now);
        state.devices.poll_at = None;
        let asked = |state: &mut State| {
            commands(state)
                .iter()
                .filter(|command| matches!(command, Command::Api(ApiRequest::Devices)))
                .count()
        };
        state.devices_shown(true, now);
        assert_eq!(asked(&mut state), 1);
        state.tick(now + LIST_EVERY);
        assert_eq!(asked(&mut state), 1);
        state.devices_shown(false, now);
        state.tick(now + 4 * LIST_EVERY);
        assert_eq!(asked(&mut state), 0);
    }

    #[test]
    fn a_speaker_joins_and_then_plays() {
        let now = Instant::now();
        let mut state = ready(now);
        let speaker = Receiver {
            name: "Kitchen".to_string(),
            device_id: None,
            address: std::net::Ipv4Addr::LOCALHOST.into(),
            port: 1,
            path: "/".to_string(),
            cast: false,
        };
        state.event(Event::Receivers(vec![speaker]), now);
        let row = state.device_rows().pop().unwrap();
        assert_eq!((row.name.as_str(), row.kind), ("Kitchen", "speaker"));
        state.use_device(&row.id, now);
        assert!(
            commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::ActivateReceiver(_)))
        );
        state.event(
            Event::ReceiverActivated {
                name: "Kitchen".to_string(),
                result: Ok(()),
            },
            now,
        );
        state.event(
            Event::Api(Box::new(ApiResponse::Devices(Ok(vec![Device {
                id: Some("k".to_string()),
                name: "Kitchen".to_string(),
                kind: "Speaker".to_string(),
                ..Device::default()
            }])))),
            now,
        );
        assert_eq!(state.other_device(), Some("Kitchen"));
        assert_eq!(state.device_rows().len(), 2);
    }
}
