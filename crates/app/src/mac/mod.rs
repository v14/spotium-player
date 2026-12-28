//! What the Mac does for Spotium besides its window: the menu bar item, the
//! Dock's menu, global shortcuts, notifications, staying awake, links, and
//! the Spotify app. Elsewhere all of it does nothing.

#[cfg_attr(target_os = "macos", path = "native.rs")]
#[cfg_attr(not(target_os = "macos"), path = "none.rs")]
mod native;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, mpsc};

use fastframe_autostart::{Autostart, Start};
use spotium_engine::util::uri_kind;
use zgx::theme::Appearance;
use zgx_desktop::WindowHandle;

use crate::state::State;
use crate::wake::Wake;

/// What the state asks of the Mac.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Say how things are: they can be changed in System Settings too.
    Look,
    StartWithMac(bool),
    SpotifyLinks(bool),
    /// Every global shortcut there is to be, by what it does.
    Shortcuts(BTreeMap<String, String>),
    /// Bring the window to the front.
    Show,
    /// Have the Spotify app run, hidden.
    OpenSpotify,
}

/// What the Mac says.
#[derive(Clone, Debug, PartialEq)]
pub enum News {
    StartsWithMac(bool),
    SpotifyLinks(bool),
    /// The shortcuts that do not work, and why.
    Problems(BTreeMap<String, String>),
    /// Something the listener asked for did not work.
    Refused(String),
    SpotifyInstalled(bool),
    /// The Spotify app runs, on a computer of this name.
    SpotifyRuns(Result<String, String>),
    /// One of [`crate::state::options::SHORTCUTS`], or the same from a menu.
    Pressed(&'static str),
    Mini,
    Link(String),
}

/// News from any thread, until the interface's task takes it.
pub struct Inbox {
    news: Mutex<Vec<News>>,
    wake: Arc<Wake>,
}

impl Inbox {
    pub fn new(wake: Arc<Wake>) -> Arc<Self> {
        Arc::new(Self {
            news: Mutex::default(),
            wake,
        })
    }

    pub fn send(&self, news: News) {
        let mut waiting = self.news.lock().unwrap_or_else(|e| e.into_inner());
        waiting.push(news);
        drop(waiting);
        self.wake.wake();
    }

    pub fn take(&self) -> Vec<News> {
        std::mem::take(&mut *self.news.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

/// What the menus show, and whether the Mac has to stay awake.
#[derive(Clone, Debug, Default, PartialEq)]
struct Shown {
    bar: bool,
    song: Option<String>,
    playing: bool,
    awake: bool,
}

fn shown(state: &State) -> Shown {
    let song = state.player.song.as_ref();
    Shown {
        bar: state.settings.menu_bar,
        song: song.map(|song| match song.artists.as_str() {
            "" => song.name.clone(),
            artists => format!("{} · {artists}", song.name),
        }),
        playing: state.player.playing,
        awake: state.sounds_here(),
    }
}

/// The song that started, once for each.
#[derive(Default)]
struct Announcer {
    uri: Option<String>,
}

impl Announcer {
    /// What to say, if that is wanted now.
    fn started(&mut self, state: &State) -> Option<(String, String)> {
        let song = state
            .player
            .song
            .as_ref()
            .filter(|_| state.player.playing)?;
        if self.uri.as_ref() == Some(&song.uri) {
            return None;
        }
        self.uri = Some(song.uri.clone());
        if !state.settings.notify {
            return None;
        }
        let album = song.album.as_deref().filter(|album| !album.is_empty());
        let body = match (album, uri_kind(&song.uri)) {
            (Some(album), Some("track")) => format!("{} · {album}", song.artists),
            _ => song.artists.clone(),
        };
        Some((song.name.clone(), body))
    }
}

type Job = Box<dyn FnOnce(&Inbox) + Send>;

pub struct Mac {
    inbox: Arc<Inbox>,
    window: WindowHandle,
    native: native::Native,
    /// What may wait for the disk or another program, one after the other.
    jobs: mpsc::Sender<Job>,
    shown: Shown,
    announcer: Announcer,
}

impl Mac {
    /// On the main thread, once the app runs.
    pub fn start(window: WindowHandle, inbox: Arc<Inbox>) -> Self {
        let (jobs, waiting) = mpsc::channel::<Job>();
        let worker = Arc::clone(&inbox);
        let spawned = std::thread::Builder::new()
            .name("spotium-mac".to_string())
            .spawn(move || {
                for job in waiting {
                    job(&worker);
                }
            });
        if let Err(error) = spawned {
            log::warn!("nothing can be asked of the Mac: {error}");
        }
        Self {
            native: native::Native::start(&inbox),
            inbox,
            window,
            jobs,
            shown: Shown::default(),
            announcer: Announcer::default(),
        }
    }

    pub fn news(&self) -> Vec<News> {
        self.inbox.take()
    }

    pub fn show(&mut self, state: &State) {
        let shown = shown(state);
        if shown != self.shown {
            self.native.show(&self.shown, &shown);
            self.shown = shown;
        }
        if let Some((title, body)) = self.announcer.started(state)
            && !self.native.in_front()
        {
            self.native.notify(&title, &body);
        }
    }

    pub fn order(&mut self, order: Order) {
        match order {
            Order::Show => {
                self.window.set_visible(true);
                self.window.set_minimized(false);
                self.window.request_focus();
            }
            Order::Shortcuts(wanted) => {
                let problems = self.native.shortcuts(&wanted);
                self.inbox.send(News::Problems(problems));
            }
            Order::Look => self.later(look),
            Order::StartWithMac(on) => self.later(move |inbox| start_with_mac(on, inbox)),
            Order::SpotifyLinks(on) => self.later(move |inbox| native::spotify_links(on, inbox)),
            Order::OpenSpotify => self.later(|inbox| {
                inbox.send(News::SpotifyRuns(open_spotify()));
            }),
        }
    }

    fn later(&self, job: impl FnOnce(&Inbox) + Send + 'static) {
        // Without the thread there is nobody to ask, which was logged.
        let _ = self.jobs.send(Box::new(job));
    }
}

/// Whether the window may close, or only hides: the music goes on until
/// Spotium is quit.
pub fn may_close() -> bool {
    native::may_close()
}

/// Light or dark for every window there is, or as the Mac is. Menus are
/// windows of their own, and the system's blur behind them does not go by the
/// window they opened from.
pub fn wear(appearance: Option<Appearance>) {
    native::wear(appearance.map(|appearance| appearance == Appearance::Dark));
}

fn autostart() -> Autostart {
    Autostart::new("spotium", "Spotium")
}

fn look(inbox: &Inbox) {
    let starts = autostart().state().start().is_some();
    inbox.send(News::StartsWithMac(starts));
    native::look(inbox);
}

fn start_with_mac(on: bool, inbox: &Inbox) {
    use fastframe_autostart::State::{NeedsApproval, On};
    let set = autostart().set(on.then_some(Start::Window));
    match &set {
        Ok(NeedsApproval(_)) => inbox.send(News::Refused(
            "Allow Spotium in System Settings, General, Login Items".to_string(),
        )),
        Ok(_) => {}
        Err(error) => {
            log::warn!("starting with the Mac could not be changed: {error}");
            inbox.send(News::Refused(
                "That works once Spotium is in the Applications folder".to_string(),
            ));
        }
    }
    let starts = match set {
        Ok(state) => matches!(state, On(_) | NeedsApproval(_)),
        Err(_) => autostart().state().start().is_some(),
    };
    inbox.send(News::StartsWithMac(starts));
}

/// Starts the Spotify app hidden and behind, unless it runs, and says what
/// this computer is called, which is what the app calls itself.
fn open_spotify() -> Result<String, String> {
    use std::process::Command;
    if !cfg!(target_os = "macos") {
        return Err("The Spotify app can only be used on a Mac".to_string());
    }
    let runs = Command::new("/usr/bin/pgrep")
        .args(["-x", "Spotify"])
        .output()
        .is_ok_and(|found| found.status.success());
    if !runs {
        let opened = Command::new("/usr/bin/open")
            .args(["-g", "-j", "-b", native::SPOTIFY])
            .output();
        if !opened.is_ok_and(|opened| opened.status.success()) {
            return Err("The Spotify app could not be started".to_string());
        }
    }
    let name = Command::new("/usr/sbin/scutil")
        .args(["--get", "ComputerName"])
        .output();
    let name = name.map(|name| String::from_utf8_lossy(&name.stdout).trim().to_string());
    Ok(name.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use spotium_engine::settings::{ProxyConfig, Settings};

    use super::*;
    use crate::page::Song;

    fn play(state: &mut State, uri: &str) {
        let song = Song {
            uri: uri.to_string(),
            name: "Song".to_string(),
            artists: "Somebody".to_string(),
            album: Some("Album".to_string()),
            duration_ms: 200_000,
            ..Song::default()
        };
        state
            .player
            .play(song, None, None, Vec::new(), Instant::now());
    }

    #[test]
    fn each_song_is_announced_once_and_only_when_wanted() {
        let mut state = State::new(Settings::default(), ProxyConfig::System);
        let mut announcer = Announcer::default();
        play(&mut state, "spotify:track:a");
        assert_eq!(announcer.started(&state), None, "off until chosen");
        state.settings.notify = true;
        assert_eq!(announcer.started(&state), None, "this one has started");
        play(&mut state, "spotify:track:b");
        assert_eq!(
            announcer.started(&state),
            Some(("Song".to_string(), "Somebody · Album".to_string()))
        );
        assert_eq!(announcer.started(&state), None);
    }

    #[test]
    fn the_menus_follow_the_song_and_a_silent_mac_may_sleep() {
        let mut state = State::new(Settings::default(), ProxyConfig::System);
        assert_eq!(shown(&state).song, None);
        play(&mut state, "spotify:track:a");
        let shown = shown(&state);
        assert_eq!(shown.song.as_deref(), Some("Song · Somebody"));
        assert!(shown.playing);
        assert!(!shown.awake, "the player has not said it plays");
    }

    #[test]
    fn news_waits_until_it_is_taken() {
        let inbox = Inbox::new(Arc::default());
        inbox.send(News::Mini);
        inbox.send(News::Pressed("next"));
        assert_eq!(inbox.take(), [News::Mini, News::Pressed("next")]);
        assert!(inbox.take().is_empty());
    }
}
