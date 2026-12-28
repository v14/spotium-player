//! The listener's settings: what a press on one does at once, and what has
//! to wait for the player to start again.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use spotium_engine::eq::{self, SharedEq};
use spotium_engine::paths::AppDirs;
use spotium_engine::player::{EngineConfig, Playback};
use spotium_engine::settings::{OwnPreset, ProxyMode};
use spotium_engine::sound::{self, Sound};
use spotium_engine::storage::{AudioCleared, ClearAudioError};
use spotium_engine::vis::AudioTap;

use super::*;
use crate::keys;
use crate::mac::{News, Order};

/// The settings go to disk once they have rested this long.
const SAVE_RESTS: Duration = Duration::from_millis(400);
/// Several changes in a row start the player again once.
const RESTART_RESTS: Duration = Duration::from_millis(600);
/// How long the player that started again has to load the song.
const LOADS: Duration = Duration::from_secs(15);
const CACHE_SIZES: [u64; 6] = [512, 1024, 2048, 4096, 8192, 16384];
/// Of the listener's own presets.
const NAME: usize = 40;

/// The global shortcuts there can be.
pub const SHORTCUTS: [(&str, &str); 7] = [
    ("toggle", "Play or pause"),
    ("next", "Next"),
    ("previous", "Previous"),
    ("volume_up", "Volume up"),
    ("volume_down", "Volume down"),
    ("like", "Like this song"),
    ("show", "Show Spotium"),
];

/// A value as the interface sent it.
#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    On(bool),
    Number(f64),
    Text(String),
}

/// What the equalizer was asked for; `None` leaves that as it is.
#[derive(Clone, Debug, Default)]
pub struct Equalizer {
    pub on: Option<bool>,
    pub preamp: Option<f64>,
    /// Counted from 1.
    pub band: Option<usize>,
    pub db: Option<f64>,
    pub preset: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ProxyForm {
    pub mode: String,
    pub host: String,
    pub port: String,
    pub username: String,
    /// `None` keeps the saved one.
    pub password: Option<String>,
}

pub struct OutputDevice {
    pub id: String,
    pub name: String,
}

#[derive(Default)]
struct ProxyChange {
    request: u64,
    /// The settings as they are once the backend has taken the change.
    asked: Option<Box<Settings>>,
}

/// What the settings page shows besides the settings themselves.
pub struct Options {
    /// What the sound follows while it plays.
    pub sound: Arc<Sound>,
    pub eq: SharedEq,
    pub shown: bool,
    pub outputs: Option<Vec<OutputDevice>>,
    pub cache_used: Option<u64>,
    /// The songs kept were cleared, so what was counted is old.
    pub cache_changed: bool,
    pub clearing: bool,
    pub start_with_mac: bool,
    pub spotify_links: bool,
    /// Why a shortcut does not work.
    pub problems: BTreeMap<String, String>,
    pub proxy_problem: Option<String>,
    pub visualiser: bool,
    /// The small bars beside what plays show.
    pub beat: bool,
    pub mini: bool,
    proxy: ProxyChange,
    save_at: Option<Instant>,
    restart_at: Option<Instant>,
    /// Starts again when no music is in the way.
    restart_quietly: bool,
    /// The player is starting again, and whether the old one is gone.
    restarting: Option<bool>,
    /// Songs added by hand are to follow what the new one plays.
    queue_waits: bool,
    /// Until then what a player without a song says is not shown: the one
    /// that starts again has yet to load it.
    quiet: Option<Instant>,
}

impl Options {
    pub fn new(settings: &Settings) -> Self {
        let sound = Sound::new();
        settings.shape(&sound);
        let shared = eq::shared();
        let options = Self {
            sound,
            eq: shared,
            shown: false,
            outputs: None,
            cache_used: None,
            cache_changed: false,
            clearing: false,
            start_with_mac: false,
            spotify_links: false,
            problems: BTreeMap::new(),
            proxy_problem: None,
            visualiser: false,
            beat: false,
            mini: false,
            proxy: ProxyChange::default(),
            save_at: None,
            restart_at: None,
            restart_quietly: false,
            restarting: None,
            queue_waits: false,
            quiet: None,
        };
        options.equalize(settings);
        options
    }

    fn equalize(&self, settings: &Settings) {
        *self.eq.lock().unwrap_or_else(|e| e.into_inner()) = settings.eq();
    }

    /// What stays when the listener signs out.
    pub(super) fn kept(&mut self) -> Self {
        let mut kept = Self::new(&Settings::default());
        std::mem::swap(&mut kept, self);
        Self {
            restart_at: None,
            restart_quietly: false,
            restarting: None,
            queue_waits: false,
            quiet: None,
            ..kept
        }
    }

    pub(super) fn is_restarting(&self) -> bool {
        self.restarting.is_some()
    }

    pub fn proxy_applying(&self) -> bool {
        self.proxy.asked.is_some()
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        [self.save_at, self.restart_at].into_iter().flatten().min()
    }
}

/// The preset these bands are, the listener's own first.
pub fn preset(settings: &Settings) -> Option<&str> {
    let near = |a: f32, b: f32| (a - b).abs() < 0.05;
    let same = |bands: &[f32; 10]| {
        let mut pairs = bands.iter().zip(&settings.eq_bands_db);
        pairs.all(|(a, b)| near(*a, *b))
    };
    let own = settings
        .eq_presets
        .iter()
        .find(|(_, own)| same(&own.bands_db) && near(own.preamp_db, settings.eq_preamp_db))
        .map(|(name, _)| name.as_str());
    own.or_else(|| {
        eq::PRESETS
            .iter()
            .find(|preset| same(&preset.bands_db))
            .map(|preset| preset.name)
    })
}

fn quality(name: &str) -> Option<u16> {
    match name {
        "low" => Some(96),
        "normal" => Some(160),
        "high" => Some(320),
        _ => None,
    }
}

pub fn quality_name(kbps: u16) -> &'static str {
    match kbps {
        0..=127 => "low",
        128..=239 => "normal",
        _ => "high",
    }
}

/// What a change of a setting asks for besides saving it.
#[derive(PartialEq)]
enum Then {
    Nothing,
    Restart,
    RestartQuietly,
}

impl State {
    pub fn settings_shown(&mut self, on: bool) {
        self.options.shown = on;
        if on {
            self.command(Command::ListOutputDevices);
            self.out.push(Out::Mac(Order::Look));
            self.dirty.options = true;
        }
    }

    pub(super) fn save_soon(&mut self, now: Instant) {
        self.options.save_at = Some(now + SAVE_RESTS);
        self.dirty.options = true;
    }

    fn restart_soon(&mut self, now: Instant) {
        self.options.restart_at = Some(now + RESTART_RESTS);
    }

    /// One of the plain settings.
    pub fn set(&mut self, name: &str, given: Given, now: Instant) {
        use Given::{Number, On, Text};
        let settings = &mut self.settings;
        let then = match (name, given) {
            ("quality", Text(text)) => {
                let Some(kbps) = quality(&text) else { return };
                settings.bitrate = kbps;
                Then::Restart
            }
            ("normalise", On(on)) => {
                settings.normalisation = on;
                Then::Restart
            }
            ("crossfade", Number(seconds)) if seconds.is_finite() => {
                settings.crossfade = (seconds as f32).clamp(0.0, sound::CROSSFADE_MAX);
                Then::Nothing
            }
            ("mix", On(on)) => {
                settings.mix = on;
                Then::Nothing
            }
            ("mono", On(on)) => {
                settings.mono = on;
                Then::Nothing
            }
            ("balance", Number(balance)) if balance.is_finite() => {
                settings.balance = (balance as f32).clamp(-1.0, 1.0);
                Then::Nothing
            }
            ("sing_along", On(on)) => {
                self.options.sound.set_sing_along(on);
                self.dirty.options = true;
                return;
            }
            ("speed", Number(speed)) if speed.is_finite() => {
                settings.speed = sound::clamp_speed(speed as f32);
                Then::Nothing
            }
            ("output", Text(id)) => {
                settings.audio_device = (!id.is_empty()).then_some(id);
                Then::Restart
            }
            ("autoplay", On(on)) => {
                settings.autoplay = on;
                Then::RestartQuietly
            }
            ("fewer_repeats", On(on)) => {
                settings.fewer_repeats = on;
                Then::Nothing
            }
            ("cache", On(on)) => {
                settings.audio_cache = on;
                Then::Restart
            }
            ("cache_limit_mb", Number(mb)) => {
                let Some(mb) = CACHE_SIZES.into_iter().find(|size| *size == mb as u64) else {
                    return;
                };
                settings.audio_cache_mb = mb;
                Then::Restart
            }
            ("menu_bar", On(on)) => {
                settings.menu_bar = on;
                Then::Nothing
            }
            ("notify", On(on)) => {
                settings.notify = on;
                Then::Nothing
            }
            ("start_with_mac", On(on)) => {
                self.options.start_with_mac = on;
                self.out.push(Out::Mac(Order::StartWithMac(on)));
                self.dirty.options = true;
                return;
            }
            ("spotify_links", On(on)) => {
                self.options.spotify_links = on;
                self.out.push(Out::Mac(Order::SpotifyLinks(on)));
                self.dirty.options = true;
                return;
            }
            (name, _) => {
                log::warn!("no such setting, or not such a value: {name}");
                return;
            }
        };
        self.settings.shape(&self.options.sound);
        self.options.equalize(&self.settings);
        self.save_soon(now);
        match then {
            Then::Nothing => {}
            Then::Restart => self.restart_soon(now),
            Then::RestartQuietly => self.options.restart_quietly = true,
        }
    }

    pub fn equalizer(&mut self, asked: Equalizer, now: Instant) {
        let settings = &mut self.settings;
        if let Some(name) = &asked.preset {
            if let Some(own) = settings.eq_presets.get(name) {
                settings.eq_bands_db = own.bands_db;
                settings.eq_preamp_db = own.preamp_db;
            } else if let Some(preset) = eq::PRESETS.iter().find(|preset| preset.name == name) {
                settings.eq_bands_db = preset.bands_db;
            }
        }
        if let Some(on) = asked.on {
            settings.eq_on = on;
        }
        let db = |db: f64| (db as f32).clamp(-eq::RANGE_DB, eq::RANGE_DB);
        if let Some(preamp) = asked.preamp.filter(|preamp| preamp.is_finite()) {
            settings.eq_preamp_db = db(preamp).min(0.0);
        }
        if let (Some(band), Some(value)) = (asked.band, asked.db.filter(|db| db.is_finite()))
            && let Some(band) = band
                .checked_sub(1)
                .and_then(|band| settings.eq_bands_db.get_mut(band))
        {
            *band = db(value);
        }
        self.options.equalize(&self.settings);
        self.save_soon(now);
    }

    pub fn equalizer_save(&mut self, name: &str, now: Instant) {
        let name: String = name.trim().chars().take(NAME).collect();
        if name.is_empty() {
            return;
        }
        let taken = |preset: &eq::Preset| preset.name.eq_ignore_ascii_case(&name);
        if eq::PRESETS.iter().any(taken) {
            self.say(
                format!("{name} is a built-in preset. Pick another name."),
                true,
            );
            return;
        }
        let own = OwnPreset {
            preamp_db: self.settings.eq_preamp_db,
            bands_db: self.settings.eq_bands_db,
        };
        self.settings.eq_presets.insert(name, own);
        self.save_soon(now);
    }

    pub fn equalizer_delete(&mut self, name: &str, now: Instant) {
        if self.settings.eq_presets.remove(name).is_some() {
            self.save_soon(now);
        }
    }

    pub fn local_files(&mut self, on: bool, now: Instant) {
        if on {
            self.out.push(Out::ChooseFolder);
        } else {
            self.folder_chosen(None, now);
        }
    }

    fn folder_chosen(&mut self, folder: Option<PathBuf>, now: Instant) {
        let folder = folder.map(|folder| folder.to_string_lossy().into_owned());
        if self.settings.local_files_folder != folder {
            self.settings.local_files_folder = folder;
            self.save_soon(now);
            self.restart_soon(now);
            self.look_for_files(now);
        }
    }

    pub fn cache_clear(&mut self) {
        if !self.options.clearing {
            self.options.clearing = true;
            self.dirty.options = true;
            self.command(Command::ClearAudioCache);
        }
    }

    fn cache_cleared(&mut self, result: Result<AudioCleared, ClearAudioError>) {
        self.options.clearing = false;
        self.options.cache_changed = true;
        self.dirty.options = true;
        let problem = match result {
            Ok(cleared) => {
                log::debug!("cleared {} bytes of songs", cleared.bytes);
                return;
            }
            Err(ClearAudioError::Reconnecting) => {
                "The player is connecting. Try again in a moment.".to_string()
            }
            Err(ClearAudioError::FolderIsLink) => {
                "The folder songs are kept in is a link, so it was left alone.".to_string()
            }
            Err(ClearAudioError::Failed(error)) => format!("The songs were not cleared: {error}"),
        };
        self.say(problem, true);
    }

    /// What the disk said the songs kept take.
    pub fn cache_used(&mut self, bytes: Option<u64>) {
        if self.options.cache_used != bytes {
            self.options.cache_used = bytes;
            self.dirty.options = true;
        }
    }

    // The proxy

    pub fn set_proxy(&mut self, form: ProxyForm) {
        let mut next = self.settings.clone();
        next.proxy_mode = match form.mode.as_str() {
            "off" => ProxyMode::Off,
            "system" => ProxyMode::System,
            "http" => ProxyMode::Http,
            "socks" => ProxyMode::Socks,
            _ => return,
        };
        if matches!(next.proxy_mode, ProxyMode::Http | ProxyMode::Socks) {
            // A saved password is for the proxy it was typed for.
            let elsewhere = next.proxy_host != form.host.trim();
            next.proxy_host = form.host.trim().to_string();
            next.proxy_port = form.port.trim().to_string();
            next.proxy_username = form.username.trim().to_string();
            match form.password {
                Some(password) => next.proxy_password = password,
                None if elsewhere => next.proxy_password.clear(),
                None => {}
            }
        }
        self.dirty.options = true;
        let config = match next.proxy_config() {
            Ok(config) => config,
            Err(problem) => {
                self.options.proxy_problem = Some(problem);
                return;
            }
        };
        self.options.proxy_problem = None;
        self.options.proxy.request += 1;
        self.options.proxy.asked = Some(Box::new(next));
        self.command(Command::ApplyProxy {
            request: self.options.proxy.request,
            config,
        });
    }

    fn proxy_applied(&mut self, request: u64, config: ProxyConfig, result: Result<bool, String>) {
        if request != self.options.proxy.request {
            return;
        }
        let Some(asked) = self.options.proxy.asked.take() else {
            return;
        };
        self.dirty.options = true;
        match result {
            Ok(_) => {
                self.proxy = config;
                asked.proxy_preferences().apply_to(&mut self.settings);
                self.settings.proxy_password = asked.proxy_password;
                self.dirty.settings = true;
            }
            Err(error) => {
                self.options.proxy_problem = Some(format!(
                    "{error}. The connection from before is still in use."
                ));
            }
        }
    }

    // Shortcuts

    pub fn shortcut(&mut self, id: &str, wanted: Option<&str>, now: Instant) {
        if !SHORTCUTS.iter().any(|(known, _)| *known == id) {
            return;
        }
        self.options.problems.remove(id);
        match wanted.filter(|keys| !keys.trim().is_empty()) {
            None => {
                self.settings.shortcuts.remove(id);
            }
            Some(wanted) => {
                let chord = match keys::parse(wanted) {
                    Ok(chord) => chord.to_string(),
                    Err(problem) => {
                        self.options
                            .problems
                            .insert(id.to_string(), problem.to_string());
                        self.dirty.options = true;
                        return;
                    }
                };
                // The same keys cannot do two things: the last wins.
                self.settings.shortcuts.retain(|_, keys| *keys != chord);
                self.settings.shortcuts.insert(id.to_string(), chord);
            }
        }
        self.out
            .push(Out::Mac(Order::Shortcuts(self.settings.shortcuts.clone())));
        self.save_soon(now);
    }

    /// A global shortcut, or the menu bar and the Dock, by the shortcut's id.
    pub fn pressed(&mut self, id: &str, now: Instant) {
        const STEP: f64 = 0.0625;
        match id {
            "toggle" => self.toggle(now),
            "next" => self.next(now),
            "previous" => self.previous(now),
            "volume_up" => self.volume((self.player.volume + STEP).min(1.0), now),
            "volume_down" => self.volume((self.player.volume - STEP).max(0.0), now),
            "like" => {
                if let Some(uri) = self.player.song.as_ref().map(|song| song.uri.clone()) {
                    self.like(&uri, !self.is_liked(&uri));
                }
            }
            "show" => self.out.push(Out::Mac(Order::Show)),
            _ => {}
        }
    }

    pub fn mini(&mut self, on: Option<bool>) {
        self.options.mini = on.unwrap_or(!self.options.mini);
        self.dirty.mini = true;
    }

    /// Whether music comes out of this computer, or is about to.
    pub fn sounds_here(&self) -> bool {
        let local = &self.local;
        !self.away()
            && local.error.is_none()
            && (local.loading || matches!(local.playback, Playback::Playing | Playback::Loading))
    }

    /// The player as the settings are now.
    pub fn engine_config(&self, dirs: &AppDirs, tap: Arc<AudioTap>) -> EngineConfig {
        let options = &self.options;
        let (eq, sound) = (Arc::clone(&options.eq), Arc::clone(&options.sound));
        self.settings
            .engine_config(dirs, self.proxy.clone(), tap, eq, sound)
    }

    pub fn visualiser_shown(&mut self, on: bool) {
        self.options.visualiser = on;
    }

    pub fn beat_shown(&mut self, on: bool) {
        self.options.beat = on;
    }

    /// What the Mac itself says about its side of the settings.
    pub fn mac(&mut self, news: News, now: Instant) {
        match news {
            News::StartsWithMac(on) => {
                self.options.start_with_mac = on;
                self.dirty.options = true;
            }
            News::SpotifyLinks(on) => {
                self.options.spotify_links = on;
                self.dirty.options = true;
            }
            News::Problems(problems) => {
                self.options.problems = problems;
                self.dirty.options = true;
            }
            News::Refused(problem) => self.say(problem, true),
            News::SpotifyInstalled(installed) => self.spotify_installed(installed),
            News::SpotifyRuns(result) => self.spotify_runs(result, now),
            News::Pressed(id) => self.pressed(id, now),
            News::Mini => self.mini(None),
            News::Link(url) => self.open_link(&url, now),
        }
    }

    // What the backend answers

    /// Whether the event was one about the settings.
    pub(super) fn option_event(&mut self, event: Event, now: Instant) {
        match event {
            Event::OutputDevices(Ok(devices)) => {
                let devices = devices.into_iter().map(|device| OutputDevice {
                    id: device.id.as_str().to_string(),
                    name: device.name,
                });
                self.options.outputs = Some(devices.collect());
                self.dirty.options = true;
            }
            Event::OutputDevices(Err(error)) => {
                log::warn!("the output devices could not be read: {error}");
            }
            Event::AudioDeviceFound { name, id } => {
                if self.settings.audio_device.as_ref() == Some(&name) {
                    self.settings.audio_device = Some(id);
                    self.save_soon(now);
                }
            }
            Event::AudioCacheCleared(result) => self.cache_cleared(result),
            Event::LocalFilesFolderChosen(Some(folder)) => self.folder_chosen(Some(folder), now),
            Event::ProxyRestored { config, password } => {
                if self.options.proxy.request == 0 {
                    self.proxy = config;
                    if let Some(password) = password {
                        self.settings.restore_proxy_password(&password);
                    }
                    self.dirty.options = true;
                }
            }
            Event::ProxyApplied {
                request,
                config,
                result,
            } => self.proxy_applied(request, config, result),
            Event::ProxyPasswordStored => {
                self.settings.proxy_password_legacy = false;
                self.dirty.settings = true;
            }
            Event::ProxyStorageFailed(error) => {
                self.options.proxy_problem = Some(error.proxy_message().to_string());
                self.dirty.options = true;
            }
            Event::Prerelease {
                uri,
                generation,
                result,
            } => self.upcoming_read(&uri, generation, result.map(|read| *read), now),
            Event::PrereleaseSaved {
                saved,
                generation,
                result,
                ..
            } => self.pre_saved(saved, generation, result),
            _ => {}
        }
    }

    // Starting the player again

    /// The song that is on, where it is and what it plays from.
    pub(super) fn playing_now(&self, now: Instant) -> Option<LoadSpec> {
        if let Some(load) = self.dj_again(now) {
            return Some(load);
        }
        let song = self.player.song.as_ref()?;
        let context = self.player.context.as_deref();
        let context = context.filter(|_| !self.player.aside).filter(|uri| {
            *uri == LIKED || matches!(uri_kind(uri), Some("playlist" | "album" | "show"))
        });
        let mut load = LoadSpec {
            position_ms: self.player.position_ms(now),
            play: self.player.playing,
            shuffle: Some(self.player.shuffle),
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        if let Some(order) = &self.mixed
            && let Some(at) = order.iter().position(|uri| *uri == song.uri)
        {
            load.shuffle = Some(false);
            load.uris.clone_from(order);
            load.offset_index = Some(at as u32);
            return Some(load);
        }
        match context.filter(|_| !self.plain_list) {
            Some(uri) => {
                load.context_uri = Some(playing::play_address(uri, &self.username));
                load.offset_uri = Some(song.uri.clone());
                load.instead = self.player.song_and_next();
            }
            None => {
                // The songs after it are all there is to go by.
                load.shuffle = Some(false);
                load.uris = self.player.song_and_next();
            }
        }
        Some(load)
    }

    pub(super) fn restart(&mut self, now: Instant) {
        self.player_looked();
        self.options.restart_at = None;
        self.options.restart_quietly = false;
        let playing = if self.away() || self.is_left() || self.pending_load.is_some() {
            None
        } else {
            self.playing_now(now)
        };
        if let Some(load) = &playing {
            self.origin_goes_on(load);
        }
        self.options.queue_waits = playing.is_some();
        if self.engine_ready {
            self.options.restarting = Some(false);
            if playing.is_some() {
                self.options.quiet = Some(now + LOADS);
                self.player.engine_restarts();
            }
            if playing.is_some() && self.player.playing {
                self.player.resume(now);
                self.dirty.position = true;
            }
        }
        self.out.push(Out::Restart(playing.map(Box::new)));
    }

    /// Whether a press has to wait for the player to be there again. It is
    /// kept as what is to play then.
    pub(super) fn holds_for_restart(&mut self, command: &PlayerCommand, now: Instant) -> bool {
        if self.options.restarting.is_none()
            || !matches!(
                command,
                PlayerCommand::Toggle
                    | PlayerCommand::Next
                    | PlayerCommand::Previous
                    | PlayerCommand::Seek(_)
                    | PlayerCommand::Shuffle(_)
                    | PlayerCommand::Repeat(_)
            )
        {
            return false;
        }
        self.pending_load = self.playing_now(now).map(|load| (load, false));
        if *command == PlayerCommand::Toggle && self.player.playing {
            self.player.resume(now);
        }
        true
    }

    /// Whether the player the engine reports is the one that was started
    /// again, so what waits can be sent to it.
    pub(super) fn restarted(&mut self, connected: bool) -> bool {
        match (&mut self.options.restarting, connected) {
            (None, _) => connected,
            (Some(gone), false) => {
                *gone = true;
                false
            }
            (Some(true), true) => {
                self.options.restarting = None;
                true
            }
            (Some(false), true) => false,
        }
    }

    /// The new player gets the songs added by hand, once it has the rest.
    pub(super) fn queue_again(&mut self) {
        if std::mem::take(&mut self.options.queue_waits) {
            self.send_added();
        }
    }

    /// Whether what the engine says is still the old player's, or the new
    /// one's from before it has the song.
    pub(super) fn still_restarting(&mut self, now: Instant) -> bool {
        let local = &self.local;
        if self.options.restarting == Some(false) && local.connected {
            return true;
        }
        let Some(until) = self.options.quiet else {
            return false;
        };
        let nothing_yet = !local.connected || local.track.is_none();
        let wanted = !local.connected || self.player.song.is_some();
        let waits = now < until && local.error.is_none() && nothing_yet && wanted;
        if !waits {
            self.options.quiet = None;
        }
        waits
    }

    pub(super) fn restart_failed(&mut self, now: Instant) {
        self.options.restarting = None;
        self.options.queue_waits = false;
        if self.options.quiet.take().is_some() && !self.away() {
            self.reported(self.local.clone(), now);
        }
    }

    pub(super) fn options_tick(&mut self, now: Instant) {
        let due = |at: &mut Option<Instant>| at.take_if(|at| now >= *at).is_some();
        if due(&mut self.options.save_at) {
            self.dirty.settings = true;
        }
        let quietly = self.options.restart_quietly && !self.player.playing;
        if due(&mut self.options.restart_at) || quietly {
            self.restart(now);
        }
    }

    /// What follows from any change: how the next song may come in.
    pub fn after(&mut self, now: Instant) {
        let overlap = self.may_overlap();
        self.options.sound.set_overlap(overlap);
        self.sleep_after(now);
        self.spotify_after();
        self.held_link(now);
        self.waiting_reads(now);
        self.about_follows(now);
    }

    /// Whether the next song may start over the end of this one.
    fn may_overlap(&self) -> bool {
        let (Some(song), Some(next)) = (&self.player.song, self.player.queue.front()) else {
            return false;
        };
        let episode = |song: &Song| uri_kind(&song.uri) == Some("episode");
        let neighbours = !self.player.shuffle
            && song.album.is_some()
            && song.album == next.song.album
            && (song.album_uri == next.song.album_uri
                || song.album_uri.is_none()
                || next.song.album_uri.is_none());
        // DJ speaks between the songs.
        !neighbours
            && !self.player.is_dj()
            && !episode(song)
            && !episode(&next.song)
            && self.player.repeat != RepeatMode::Track
            && !self.sleep_ends_song()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn on(state: &mut State, name: &str, on: bool, now: Instant) {
        state.set(name, Given::On(on), now);
    }

    fn restarts(state: &mut State) -> Vec<Option<Box<LoadSpec>>> {
        state
            .out
            .drain(..)
            .filter_map(|out| match out {
                Out::Restart(playing) => Some(playing),
                _ => None,
            })
            .collect()
    }

    fn playing(now: Instant) -> State {
        let mut state = opened(now);
        state.play_page(Some(false), now);
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        commands(&mut state);
        state
    }

    #[test]
    fn a_dragged_slider_is_heard_at_once_and_saved_when_it_rests() {
        let now = Instant::now();
        let mut state = state();
        state.set("crossfade", Given::Number(3.0), now);
        state.set(
            "crossfade",
            Given::Number(40.0),
            now + Duration::from_millis(200),
        );
        assert_eq!(state.options.sound.crossfade(), Duration::from_secs(12));
        state.tick(now + Duration::from_millis(500));
        assert!(!state.dirty.settings);
        state.tick(now + Duration::from_millis(600));
        assert!(state.dirty.settings);
        assert!(restarts(&mut state).is_empty());
    }

    #[test]
    fn what_makes_no_sense_changes_nothing() {
        let now = Instant::now();
        let mut state = state();
        let before = state.settings.clone();
        state.set("crossfade", Given::On(true), now);
        state.set("crossfade", Given::Number(f64::NAN), now);
        state.set("quality", Given::Text("best".into()), now);
        state.set("cache_limit_mb", Given::Number(3.0), now);
        state.set("colour", Given::On(true), now);
        assert_eq!(state.settings, before);
        assert!(state.options.deadline().is_none());
    }

    #[test]
    fn changes_in_a_row_start_the_player_once_where_the_song_is() {
        let now = Instant::now();
        let mut state = playing(now);
        let later = now + Duration::from_secs(10);
        state.set("quality", Given::Text("low".into()), later);
        on(
            &mut state,
            "normalise",
            true,
            later + Duration::from_millis(300),
        );
        state.tick(later + Duration::from_millis(700));
        assert!(restarts(&mut state).is_empty());
        state.tick(later + Duration::from_millis(900));
        let playing = restarts(&mut state).pop().unwrap().unwrap();
        assert_eq!(playing.context_uri.as_deref(), Some(LIST_URI));
        assert_eq!(playing.offset_uri.as_deref(), Some("spotify:track:a"));
        assert!(playing.play && playing.position_ms > 9_000);
        assert_eq!(state.settings.bitrate, 96);
    }

    #[test]
    fn a_press_while_the_player_starts_again_is_kept() {
        let now = Instant::now();
        let mut state = playing(now);
        on(&mut state, "normalise", true, now);
        let later = now + Duration::from_secs(1);
        state.tick(later);
        restarts(&mut state);
        // The old one still talks; then it is gone.
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), later);
        state.next(later);
        assert!(loads(&mut state).is_empty());
        state.event(Event::Local(Box::default()), later);
        assert!(state.player.playing);
        state.event(Event::Local(Box::new(engine(None, 0))), later);
        let load = loads(&mut state).pop().unwrap();
        assert_eq!(load.offset_uri.as_deref(), Some("spotify:track:b"));
        assert!(load.play);
        state.event(Event::Local(Box::new(engine(Some("b"), 1))), later);
        assert!(state.player.running());
        state.next(later);
        assert!(matches!(
            commands(&mut state)[0],
            Command::Player(PlayerCommand::Next)
        ));
    }

    #[test]
    fn songs_added_by_hand_outlive_the_player() {
        let now = Instant::now();
        let mut state = super::super::queue::tests::playing(now);
        commands(&mut state);
        on(&mut state, "normalise", true, now);
        let later = now + Duration::from_secs(1);
        state.tick(later);
        assert!(restarts(&mut state).pop().unwrap().is_some());
        state.event(Event::Local(Box::default()), later);
        assert!(commands(&mut state).is_empty());
        for _ in 0..2 {
            state.event(Event::Local(Box::new(engine(Some("a"), 1))), later);
        }
        let sent = commands(&mut state).into_iter();
        let added =
            sent.filter(|command| matches!(command, Command::Player(PlayerCommand::AddToQueue(_))));
        assert_eq!(added.count(), 2);
    }

    #[test]
    fn similar_songs_wait_for_a_pause_to_change() {
        let now = Instant::now();
        let mut state = playing(now);
        on(&mut state, "autoplay", false, now);
        state.tick(now + Duration::from_secs(5));
        assert!(restarts(&mut state).is_empty());
        state.toggle(now + Duration::from_secs(5));
        state.tick(now + Duration::from_secs(5));
        assert_eq!(restarts(&mut state).len(), 1);
    }

    #[test]
    fn presets_of_ones_own() {
        let now = Instant::now();
        let mut state = state();
        let band = |band, db| Equalizer {
            band: Some(band),
            db: Some(db),
            ..Equalizer::default()
        };
        state.equalizer(band(1, 40.0), now);
        state.equalizer(band(11, 5.0), now);
        state.equalizer(band(0, 5.0), now);
        assert_eq!(state.settings.eq_bands_db[0], eq::RANGE_DB);
        assert_eq!(state.settings.eq_bands_db[1..], [0.0; 9]);
        assert_eq!(state.options.eq.lock().unwrap().bands_db[0], eq::RANGE_DB);

        state.equalizer_save(eq::PRESETS[0].name, now);
        assert!(state.notice.is_some() && state.settings.eq_presets.is_empty());
        state.equalizer_save("  Kitchen ", now);
        assert_eq!(preset(&state.settings), Some("Kitchen"));
        let ask = |name: &str| Equalizer {
            preset: Some(name.to_string()),
            ..Equalizer::default()
        };
        let built_in = eq::PRESETS
            .iter()
            .find(|preset| preset.bands_db != [0.0; 10])
            .unwrap();
        state.equalizer(ask(built_in.name), now);
        assert_eq!(state.settings.eq_bands_db, built_in.bands_db);
        state.equalizer(ask("Kitchen"), now);
        assert_eq!(state.settings.eq_bands_db[0], eq::RANGE_DB);

        let text = state.settings.encode().unwrap();
        assert!(text.contains("Kitchen"));
        state.equalizer_delete("Kitchen", now);
        assert_eq!(preset(&state.settings), None);
    }

    #[test]
    fn a_proxy_counts_once_it_was_taken() {
        let now = Instant::now();
        let mut state = state();
        let form = |host: &str, password: Option<&str>| ProxyForm {
            mode: "http".into(),
            host: host.into(),
            port: "8080".into(),
            username: "me".into(),
            password: password.map(str::to_string),
        };
        state.set_proxy(form("", None));
        assert!(state.options.proxy_problem.is_some());
        assert!(commands(&mut state).is_empty());

        state.set_proxy(form("one.example", Some("secret")));
        state.set_proxy(form("two.example", Some("secret")));
        let asked: Vec<(u64, ProxyConfig)> = commands(&mut state)
            .into_iter()
            .filter_map(|command| match command {
                Command::ApplyProxy { request, config } => Some((request, config)),
                _ => None,
            })
            .collect();
        let answer = |(request, config): &(u64, ProxyConfig), result| Event::ProxyApplied {
            request: *request,
            config: config.clone(),
            result,
        };
        state.event(answer(&asked[0], Ok(true)), now);
        assert!(state.options.proxy_applying());
        assert_eq!(state.settings.proxy_host, "");
        state.event(answer(&asked[1], Ok(true)), now);
        assert_eq!(state.settings.proxy_host, "two.example");
        assert!(state.dirty.settings);

        state.set_proxy(form("three.example", None));
        commands(&mut state);
        let failed = Event::ProxyApplied {
            request: 3,
            config: ProxyConfig::Off,
            result: Err("no answer".into()),
        };
        state.event(failed, now);
        assert_eq!(state.settings.proxy_host, "two.example");
        assert_eq!(state.settings.proxy_password, "secret");
        assert!(state.options.proxy_problem.is_some());
    }

    #[test]
    fn the_same_keys_do_one_thing() {
        let now = Instant::now();
        let mut state = state();
        state.shortcut("next", Some("alt+cmd+Right"), now);
        assert_eq!(state.settings.shortcuts["next"], "cmd+alt+right");
        state.shortcut("like", Some("cmd+alt+right"), now);
        assert!(!state.settings.shortcuts.contains_key("next"));
        state.shortcut("like", Some("l"), now);
        assert!(state.options.problems.contains_key("like"));
        assert_eq!(state.settings.shortcuts["like"], "cmd+alt+right");
        state.shortcut("like", None, now);
        assert!(state.settings.shortcuts.is_empty() && state.options.problems.is_empty());
    }

    #[test]
    fn an_album_in_order_stays_gapless() {
        let now = Instant::now();
        let mut state = playing(now);
        state.after(now);
        assert!(state.options.sound.overlap());
        let album = |state: &mut State| {
            state.player.song.as_mut().unwrap().album = Some("One".into());
            state.player.queue[0].song.album = Some("One".into());
        };
        album(&mut state);
        state.after(now);
        assert!(!state.options.sound.overlap());
        state.player.shuffle = true;
        state.after(now);
        assert!(state.options.sound.overlap());
        state.player.queue.clear();
        state.after(now);
        assert!(!state.options.sound.overlap());
    }
}
