//! Everything the interface shows, and what a press or an answer from
//! Spotify does to it. Nothing here waits or draws: it takes actions and
//! events, changes at once, and leaves commands for the engine in `out`.

use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use spotium_engine::api::ApiError;
use spotium_engine::api::models::{Playlist, SavedAlbum, SavedShow, User, pick_image};
use spotium_engine::auth::looks_like_client_id;
use spotium_engine::backend::{
    ApiRequest, ApiResponse, AuthStatus, Command, Event, LocalPlayback, PlaylistCacheRows,
    SignInProblem,
};
use spotium_engine::history::History;
use spotium_engine::player::{
    LoadSpec, LocalState, PlayerCommand, RepeatMode, Rootlist, RootlistEntry,
};
use spotium_engine::settings::{ProxyConfig, Settings};
use spotium_engine::util::{open_spotify_url, uri_id, uri_kind};

pub mod about;
pub mod account;
mod adding;
mod ahead;
pub mod background;
mod check;
pub mod chips;
#[cfg(test)]
mod cost;
pub mod cover;
mod details;
mod devices;
mod dj;
pub mod duplicates;
pub mod episodes;
pub mod friends;
mod hidden;
pub mod home;
pub mod library;
mod liked;
mod links;
pub mod lyrics;
pub mod many;
mod mixed;
pub mod more;
pub mod nav;
mod online;
pub mod options;
mod origin;
mod own_places;
pub mod pages;
pub mod places;
mod playing;
mod playlists;
mod queue;
pub mod resume;
pub mod search;
pub mod shuffling;
pub mod sleep;
pub mod sorts;
pub mod spotify_app;
pub mod themes;
pub mod towns;
mod trouble;
pub mod upcoming;

use crate::card::Card;
use crate::page::{Kind, LIKED, LOCAL, Page, Song, Sort, is_file, is_song};
use crate::player::Player;
use library::{ListKind, Part};

/// Pages kept as they were, so going back is instant.
const RECENT: usize = 12;
/// Songs Spotify is asked about at once, whether they are liked.
const CONTAINS: usize = 40;
/// Songs handed to the player when a page plays in the listener's own order.
const LIST: usize = 1_000;
/// Songs shown as coming next before Spotify's queue is known.
const UPCOMING: usize = 50;
/// The volume counts as set once it has rested this long.
const VOLUME_RESTS: Duration = Duration::from_millis(400);
/// Spotify's queue is asked for once songs stop changing.
const QUEUE_RESTS: Duration = Duration::from_millis(1_500);
/// How long a saved playback grant has to show itself after a sign-in,
/// before the browser opens for a new one.
const GRANT_SHOWS: Duration = Duration::from_millis(600);
/// Asked to play this long after the browser opened, its page is gone.
const PAGE_LEFT: Duration = Duration::from_secs(20);
/// What the engine takes to call the old page off.
const PAGE_AGAIN: Duration = Duration::from_millis(500);

const APPROVE: &str = "Approve Spotium in your browser, then come back.";
const APPROVE_PLAYBACK: &str =
    "One more: approve playing music on this computer in the page that just opened.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Starting,
    SignedOut,
    SigningIn,
    Connecting,
    Ready,
    Failed,
}

impl Status {
    pub fn name(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::SignedOut => "signed_out",
            Self::SigningIn => "signing_in",
            Self::Connecting => "connecting",
            Self::Ready => "ready",
            Self::Failed => "failed",
        }
    }
}

#[derive(Default)]
pub struct Session {
    pub status: Status,
    pub message: Option<String>,
    pub problem: Option<&'static str>,
    pub user: Option<User>,
}

pub struct SidebarItem {
    pub id: String,
    pub uri: String,
    pub name: String,
    pub image: Option<String>,
    pub owner: Option<String>,
    /// The listener's own, not only one they may add songs to.
    pub mine: bool,
    pub can_edit: bool,
    pub depth: usize,
    pub folder: bool,
    /// When it came into the library, in milliseconds since 1970.
    pub added: Option<i64>,
}

pub struct Notice {
    pub id: u64,
    pub text: String,
    pub error: bool,
}

/// What has to be written to the interface again.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Dirty {
    pub session: bool,
    pub playlists: bool,
    pub page: bool,
    pub rows: Rows,
    pub player: bool,
    pub position: bool,
    pub queue: bool,
    pub notice: bool,
    pub settings: bool,
    pub nav: bool,
    pub library: bool,
    pub home: bool,
    pub search: bool,
    pub artist: bool,
    pub lyrics: bool,
    pub devices: bool,
    pub friends: bool,
    pub chips: bool,
    pub account: BTreeSet<account::Key>,
    pub pages: pages::Marks,
    /// What the settings page shows, which is more than what is saved.
    pub options: bool,
    pub sleep: bool,
    pub mini: bool,
    pub spotify_app: bool,
    pub upcoming: bool,
    pub look: bool,
    pub themes: bool,
    pub fonts: bool,
    pub background: bool,
    /// The list of what was played has to be written to disk.
    pub history: bool,
    pub online: bool,
    pub duplicate: bool,
    pub cover: bool,
    pub holding: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub enum Rows {
    #[default]
    Same,
    Some(BTreeSet<usize>),
    All,
}

impl Rows {
    fn add(&mut self, positions: impl IntoIterator<Item = usize>) {
        match self {
            Self::All => {}
            Self::Some(set) => set.extend(positions),
            Self::Same => {
                let set: BTreeSet<usize> = positions.into_iter().collect();
                if !set.is_empty() {
                    *self = Self::Some(set);
                }
            }
        }
    }
}

pub enum Out {
    Command(Box<Command>),
    Copy(String),
    /// A page on the web, for the browser.
    Browse(String),
    /// A file of the state folder, by its name.
    Write(&'static str, String),
    /// Lets the listener choose a playlist's cover, or reads the one at `path`.
    ChooseCover {
        id: String,
        request: u64,
        path: Option<String>,
    },
    /// A picture of this Mac and the address the interface asks for it by.
    Picture(String, Arc<[u8]>),
    /// The player starts again with the settings as they are, and with this.
    Restart(Option<Box<LoadSpec>>),
    /// Ask for the folder with local songs.
    ChooseFolder,
    Mac(crate::mac::Order),
    Themes(crate::themes::Ask),
    Background(background::Job),
}

#[derive(Default)]
struct Library {
    playlists: Vec<Playlist>,
    /// The list being read, until it is whole.
    incoming: Vec<Playlist>,
    generation: u64,
    rootlist: Option<Rootlist>,
    /// The last read did not make it.
    failed: bool,
    /// Playlists whose header was asked for, once each.
    named: HashSet<String>,
    /// Whether the list was read to its end, so an empty one is empty.
    read: bool,
}

pub struct State {
    pub session: Session,
    pub settings: Settings,
    pub page: Option<Page>,
    pub player: Player,
    pub notice: Option<Notice>,
    pub dirty: Dirty,
    pub out: Vec<Out>,
    pub nav: nav::Nav,
    pub lists: library::Lists,
    pub home: home::Home,
    pub search: search::Search,
    pub lyrics: lyrics::Lyrics,
    pub friends: friends::Friends,
    account: account::Account,
    pub options: options::Options,
    pub sleep: sleep::Sleep,
    pub spotify_app: spotify_app::SpotifyApp,
    pub upcoming: Option<upcoming::Upcoming>,
    pub themes: themes::Themes,
    /// A link from before the listener was signed in.
    held_link: Option<String>,
    /// The songs in our own shuffled order, while the player plays that.
    mixed: Option<Vec<String>>,
    shuffles: shuffling::Shuffles,
    devices: devices::Devices,
    pub pages: pages::Pages,
    pub background: background::Background,
    pub history: History,
    saving: HashMap<String, library::Saving>,
    /// Whether singles are EPs, as far as that was asked.
    eps: HashMap<String, bool>,
    /// The radio being waited for.
    radio: Option<u64>,
    /// What plays is a list of songs that is no page of Spotify's.
    plain_list: bool,
    heard: playing::Heard,
    proxy: ProxyConfig,
    recent: VecDeque<Page>,
    library: Library,
    playlists: playlists::Playlists,
    adding: adding::Adding,
    duplicates: duplicates::Duplicates,
    covers: cover::Covers,
    hidden: hidden::Hidden,
    likes: liked::Likes,
    many: many::Many,
    resume: resume::Resume,
    sorts: sorts::Sorts,
    trouble: trouble::Trouble,
    origin: origin::Origin,
    /// Whether this Mac has a network.
    pub online: bool,
    generation: u64,

    /// Whether each song is liked, as far as Spotify was asked.
    liked: HashMap<String, bool>,
    liked_asked: HashSet<String>,
    /// Likes Spotify has not answered for yet, and what they were before.
    liking: HashMap<String, bool>,

    colors: HashMap<String, Option<String>>,
    /// Names and pictures of the people who own playlists.
    people: HashMap<String, (Option<String>, Option<String>)>,

    username: String,
    engine_ready: bool,
    /// What the engine reported last.
    local: LocalState,
    playback: Option<LocalPlayback>,
    /// A play press from before the engine was there.
    pending_load: Option<(LoadSpec, bool)>,
    /// A sign-in by hand in this run, which goes on to ask for playback.
    signing_in: bool,
    authorize_at: Option<Instant>,
    /// Since when the browser asks for the right to play.
    authorizing_since: Option<Instant>,
    volume_rests: Option<Instant>,
    queue_at: Option<Instant>,
    /// Until then an answer that knows nothing of a change is late.
    queue_held: Option<Instant>,
    queue_seq: u64,
    sign_in_request: u64,
}

fn words(error: &ApiError) -> String {
    error.to_string()
}

impl State {
    pub fn new(settings: Settings, proxy: ProxyConfig) -> Self {
        let player = Player::new(
            f64::from(settings.volume) / f64::from(u16::MAX),
            settings.shuffle,
            RepeatMode::from_api(&settings.repeat),
        );
        let options = options::Options::new(&settings);
        Self {
            session: Session::default(),
            options,
            sleep: sleep::Sleep::default(),
            spotify_app: spotify_app::SpotifyApp::default(),
            upcoming: None,
            themes: themes::Themes::default(),
            held_link: None,
            mixed: None,
            shuffles: shuffling::Shuffles::default(),
            settings,
            page: None,
            player,
            notice: None,
            dirty: Dirty {
                session: true,
                ..Dirty::default()
            },
            out: Vec::new(),
            nav: nav::Nav::default(),
            lists: library::Lists::default(),
            home: home::Home::default(),
            search: search::Search::default(),
            lyrics: lyrics::Lyrics::default(),
            friends: friends::Friends::default(),
            account: account::Account::default(),
            devices: devices::Devices::default(),
            pages: pages::Pages::default(),
            background: background::Background::default(),
            history: History::default(),
            saving: HashMap::new(),
            eps: HashMap::new(),
            radio: None,
            plain_list: false,
            heard: playing::Heard::default(),
            proxy,
            recent: VecDeque::new(),
            library: Library::default(),
            playlists: playlists::Playlists::default(),
            adding: adding::Adding::default(),
            duplicates: duplicates::Duplicates::default(),
            covers: cover::Covers::default(),
            hidden: hidden::Hidden::default(),
            likes: liked::Likes::default(),
            many: many::Many::default(),
            resume: resume::Resume::default(),
            sorts: sorts::Sorts::default(),
            trouble: trouble::Trouble::default(),
            origin: origin::Origin::default(),
            online: true,
            generation: 0,
            liked: HashMap::new(),
            liked_asked: HashSet::new(),
            liking: HashMap::new(),
            colors: HashMap::new(),
            people: HashMap::new(),
            username: String::new(),
            engine_ready: false,
            local: LocalState::default(),
            playback: None,
            pending_load: None,
            signing_in: false,
            authorize_at: None,
            authorizing_since: None,
            volume_rests: None,
            queue_at: None,
            queue_held: None,
            queue_seq: 0,
            sign_in_request: 0,
        }
    }

    fn command(&mut self, command: Command) {
        self.out.push(Out::Command(Box::new(command)));
    }

    fn api(&mut self, request: ApiRequest) {
        self.command(Command::Api(request));
    }

    /// Tells whichever device has the music.
    fn engine(&mut self, command: PlayerCommand) {
        if self.away() && command != PlayerCommand::Transfer {
            let mut command = command;
            self.for_another_device(&mut command);
            self.remote(command);
            return;
        }
        if self.holds_for_restart(&command, Instant::now()) {
            return;
        }
        if matches!(command, PlayerCommand::Load(_)) {
            self.plays_here();
        }
        // The engine gets the queue with the song, once that is played.
        if self.is_left()
            && !self.resume.handed
            && matches!(
                command,
                PlayerCommand::AddToQueue(_)
                    | PlayerCommand::ClearQueue
                    | PlayerCommand::RemoveNextTrack { .. }
            )
        {
            return;
        }
        self.command(Command::Player(command));
    }

    fn say(&mut self, text: impl Into<String>, error: bool) {
        let id = self.notice.as_ref().map_or(1, |notice| notice.id + 1);
        self.notice = Some(Notice {
            id,
            text: text.into(),
            error,
        });
        self.dirty.notice = true;
    }

    fn next_generation(&mut self) -> u64 {
        self.generation += 1;
        self.generation
    }

    // Signing in

    pub fn sign_in(&mut self, client_id: &str) {
        let client_id = client_id.trim();
        self.dirty.session = true;
        if !looks_like_client_id(client_id) {
            self.refuse(SignInProblem::MalformedClientId);
            return;
        }
        self.settings.web_client_id = Some(client_id.to_string());
        self.dirty.settings = true;
        self.signing_in = true;
        self.sign_in_request += 1;
        self.session.status = Status::SigningIn;
        self.session.message = Some(APPROVE.to_string());
        self.session.problem = None;
        self.command(Command::SignIn {
            request: self.sign_in_request,
            config: self.proxy.clone(),
            client_id: Some(client_id.to_string()),
        });
    }

    pub fn cancel_sign_in(&mut self) {
        self.command(Command::CancelSignIn);
        self.signing_in = false;
        self.authorize_at = None;
        // The engine says nothing more about a page that was called off, and
        // the next song has to be able to ask for it again.
        if self.playback == Some(LocalPlayback::Authorizing) {
            self.playback = None;
            self.drop_pending();
        }
        // Cancelled at the second page, the library is already there.
        self.session.status = if self.username.is_empty() {
            Status::SignedOut
        } else {
            Status::Ready
        };
        self.session.message = None;
        self.dirty.session = true;
    }

    pub fn sign_out(&mut self) {
        self.command(Command::SignOut);
        self.settings.playback_authorized = false;
        self.dirty.settings = true;
        self.forget_account();
        self.session = Session {
            status: Status::SignedOut,
            ..Session::default()
        };
    }

    fn forget_account(&mut self) {
        self.forget_kept();
        let settings = std::mem::take(&mut self.settings);
        // The timer goes with the music, and so does its fade.
        self.sleep(None, false, Instant::now());
        let options = self.options.kept();
        let installed = self.spotify_app.installed;
        let files = self.account.files.forgotten();
        let kept = Self {
            generation: self.generation,
            queue_seq: self.queue_seq,
            sign_in_request: self.sign_in_request,
            out: std::mem::take(&mut self.out),
            notice: self.notice.take(),
            history: std::mem::take(&mut self.history),
            devices: self.devices.forgotten(),
            pages: self.pages.forgotten(),
            friends: self.friends.forgotten(),
            online: self.online,
            themes: std::mem::take(&mut self.themes),
            background: std::mem::take(&mut self.background),
            ..Self::new(settings, self.proxy.clone())
        };
        *self = kept;
        self.options = options;
        self.spotify_app.installed = installed;
        self.account.files = files;
        // What was played is the account's, not the computer's.
        self.history.clear();
        self.command(Command::ForgetListens);
        self.dirty = Dirty {
            session: true,
            playlists: true,
            page: true,
            rows: Rows::All,
            player: true,
            position: true,
            queue: true,
            notice: false,
            settings: true,
            nav: true,
            library: true,
            home: true,
            search: true,
            artist: true,
            lyrics: true,
            devices: true,
            friends: true,
            chips: true,
            account: account::Key::ALL.into(),
            pages: pages::Marks::all(),
            options: true,
            sleep: true,
            mini: false,
            spotify_app: true,
            upcoming: true,
            look: false,
            themes: false,
            fonts: false,
            background: true,
            history: true,
            online: true,
            duplicate: true,
            cover: true,
            holding: true,
        };
    }

    fn refuse(&mut self, problem: SignInProblem) {
        let (name, message) = match problem {
            SignInProblem::MalformedClientId => (
                "client_id",
                "That is not a Client ID. It has 32 characters, 0 to 9 and a to f.",
            ),
            SignInProblem::UnknownClient => (
                "client_id",
                "Spotify does not know this Client ID. Copy it again from your app's page.",
            ),
            SignInProblem::AccountNotAllowed => (
                "account",
                "This account may not use that Spotify app. Sign in with the account that made \
                 it, or add yours under User Management.",
            ),
            SignInProblem::SharedRetired | SignInProblem::Expired => {
                ("expired", "Your sign-in ran out. Sign in again.")
            }
        };
        if !self.username.is_empty() {
            self.forget_account();
        }
        self.signing_in = false;
        self.session.status = Status::SignedOut;
        self.session.problem = Some(name);
        self.session.message = Some(message.to_string());
        self.dirty.session = true;
    }

    fn auth(&mut self, status: AuthStatus, now: Instant) {
        self.dirty.session = true;
        self.session.problem = None;
        self.session.message = None;
        self.session.status = match status {
            AuthStatus::Starting => Status::Starting,
            AuthStatus::SignedOut => {
                if !self.username.is_empty() {
                    self.forget_account();
                }
                Status::SignedOut
            }
            AuthStatus::WaitingForBrowser { .. } => {
                self.session.message = Some(APPROVE.to_string());
                Status::SigningIn
            }
            AuthStatus::Connecting => Status::Connecting,
            AuthStatus::Connected { username } => {
                if self.username != username {
                    if !self.username.is_empty() {
                        let signing_in = self.signing_in;
                        self.forget_account();
                        self.signing_in = signing_in;
                    }
                    self.username = username;
                    self.read_library();
                    self.pages_belong();
                    self.sorts_of_account();
                    self.read_page_ahead();
                    self.go_on(now);
                    self.read_context_ahead();
                }
                self.first_poll(now);
                if self.signing_in {
                    self.authorize_at = Some(now + GRANT_SHOWS);
                    Status::Connecting
                } else {
                    Status::Ready
                }
            }
            AuthStatus::Failed(message) => {
                self.signing_in = false;
                self.session.message = Some(message);
                Status::Failed
            }
            AuthStatus::Refused(problem) => {
                self.refuse(problem);
                return;
            }
        };
        self.offline_words();
    }

    fn authorize_playback(&mut self) {
        self.authorize_at = None;
        self.command(Command::AuthorizePlayback);
    }

    /// The second half of a sign-in is over, however it went: the library is
    /// there either way.
    fn enter(&mut self) {
        self.authorize_at = None;
        if std::mem::take(&mut self.signing_in) {
            self.session.status = Status::Ready;
            self.session.message = None;
            self.dirty.session = true;
        }
    }

    fn playback(&mut self, playback: LocalPlayback, now: Instant) {
        match &playback {
            LocalPlayback::Authorizing => {
                self.authorize_at = None;
                self.authorizing_since = Some(now);
                if self.signing_in {
                    self.session.status = Status::SigningIn;
                    self.session.message = Some(APPROVE_PLAYBACK.to_string());
                    self.dirty.session = true;
                } else {
                    self.say("Approve playing music in your browser", false);
                }
            }
            LocalPlayback::Connecting | LocalPlayback::WaitingForNetwork => self.enter(),
            LocalPlayback::Ready { device_id } => {
                self.local_id_is(device_id, now);
                self.enter();
                if !self.settings.playback_authorized {
                    self.settings.playback_authorized = true;
                    self.dirty.settings = true;
                }
                self.command(Command::Rootlist);
                self.know_folder(now);
                self.pages_ready(now);
                // Only the player's session knows these.
                if self.page.as_ref().is_some_and(|page| page.plays.is_empty()) {
                    self.ask_plays();
                }
            }
            LocalPlayback::Unavailable => {
                if self.playback == Some(LocalPlayback::Authorizing) {
                    self.enter();
                    self.drop_pending();
                }
                self.engine_is(false, now);
                self.restart_failed(now);
            }
            LocalPlayback::Failed(message) => {
                let message = message.clone();
                self.enter();
                self.engine_is(false, now);
                self.drop_pending();
                self.restart_failed(now);
                self.say(message, true);
            }
        }
        self.playback = Some(playback);
    }

    /// Whether what is to play waits for a player that has never been there,
    /// so there is nothing to skip in yet.
    fn waits_for_engine(&self) -> bool {
        self.pending_load.is_some() && !self.options.is_restarting()
    }

    fn drop_pending(&mut self) {
        if self.pending_load.take().is_some() {
            self.player.abandon(Instant::now());
            if self.is_left() {
                self.player.rest(Instant::now());
            } else if !self.player.has_engine_track() {
                self.player.song = None;
            }
            self.dirty.player = true;
            self.dirty.position = true;
        }
    }

    // The library

    fn read_library(&mut self) {
        let generation = self.next_generation();
        self.library.generation = generation;
        self.library.incoming.clear();
        if std::mem::take(&mut self.library.failed) {
            self.dirty.library = true;
        }
        self.api(ApiRequest::MyPlaylists {
            offset: 0,
            generation,
        });
    }

    fn library_changed(&mut self) {
        self.dirty.playlists = true;
        self.dirty.library = true;
        self.saved_marks_changed();
        let blank: Vec<String> = self
            .library
            .playlists
            .iter()
            .filter(|playlist| playlist.name.is_empty() && !playlist.id.is_empty())
            .map(|playlist| playlist.id.clone())
            .filter(|id| self.library.named.insert(id.clone()))
            .collect();
        if !blank.is_empty() {
            self.command(Command::PlaylistHeaders(blank));
        }
        self.judge_saved();
    }

    fn judge_saved(&mut self) {
        if let Some(page) = &mut self.page
            && page.kind == Kind::Playlist
            && !self.library.playlists.is_empty()
        {
            let saved = Some(
                self.library
                    .playlists
                    .iter()
                    .any(|playlist| playlist.id == page.id),
            );
            if page.saved != saved {
                page.saved = saved;
                self.dirty.page = true;
            }
        }
    }

    /// The sidebar's rows, in the order and the folders Spotify has them in.
    pub fn sidebar(&self) -> Vec<SidebarItem> {
        let item = |playlist: &Playlist, depth| SidebarItem {
            id: playlist.uri.clone(),
            uri: playlist.uri.clone(),
            name: playlist.name.clone(),
            image: pick_image(&playlist.images, 96).map(str::to_string),
            owner: Some(playlist.owner_name().to_string()).filter(|name| !name.is_empty()),
            mine: self.is_me(playlist.owner.id.as_deref()),
            can_edit: self.may_edit(&playlist.uri, playlist.owner.id.as_deref()),
            depth,
            folder: false,
            added: (self.library.rootlist.as_ref())
                .and_then(|rootlist| rootlist.added.get(&playlist.uri).copied()),
        };
        let shown = |playlist: &&Playlist| !playlist.name.is_empty();
        let Some(rootlist) = &self.library.rootlist else {
            return self
                .library
                .playlists
                .iter()
                .filter(shown)
                .map(|playlist| item(playlist, 0))
                .collect();
        };
        let mut left: HashMap<&str, &Playlist> = self
            .library
            .playlists
            .iter()
            .filter(shown)
            .map(|playlist| (playlist.id.as_str(), playlist))
            .collect();
        let mut rows = Vec::new();
        let mut depth = 0;
        for entry in &rootlist.entries {
            match entry {
                RootlistEntry::Playlist(uri) => {
                    if let Some(playlist) = uri_id(uri).and_then(|id| left.remove(id)) {
                        rows.push(item(playlist, depth));
                    }
                }
                RootlistEntry::FolderStart { id, name } => {
                    rows.push(SidebarItem {
                        id: format!("folder:{id}"),
                        uri: String::new(),
                        name: name.clone(),
                        image: None,
                        owner: None,
                        mine: false,
                        can_edit: false,
                        depth,
                        folder: true,
                        added: None,
                    });
                    depth += 1;
                }
                RootlistEntry::FolderEnd => depth = depth.saturating_sub(1),
            }
        }
        // Newer than the tree: on top, where Spotify puts a new playlist.
        let mut new: Vec<SidebarItem> = self
            .library
            .playlists
            .iter()
            .filter(|playlist| left.contains_key(playlist.id.as_str()))
            .map(|playlist| item(playlist, 0))
            .collect();
        new.append(&mut rows);
        new
    }

    // Pages

    /// What is known about a new page before Spotify answers.
    fn introduce(&mut self) {
        self.introduce_dj();
        let Some(page) = &mut self.page else { return };
        match page.kind {
            Kind::Playlist => {
                if let Some(listed) = self
                    .library
                    .playlists
                    .iter()
                    .find(|playlist| playlist.id == page.id)
                {
                    page.adopt_listed(listed);
                }
            }
            Kind::Liked => {
                page.owner = self
                    .session
                    .user
                    .as_ref()
                    .map(|user| user.name().to_string());
                page.owner_id = self.session.user.as_ref().map(|user| user.id.clone());
            }
            Kind::Local => {}
            Kind::Album | Kind::Artist | Kind::Show => {
                let uri = page.uri.clone();
                let card = self.card_of(&uri);
                let saved = self.in_library(&uri);
                if let Some(page) = &mut self.page {
                    page.title = card.title;
                    page.image = card.image;
                    page.saved = saved;
                }
            }
        }
        self.page_looks();
    }

    fn read_page(&mut self, from_disk: bool) {
        let Some(page) = &self.page else { return };
        // DJ has no songs an earlier run could have saved.
        let from_disk = from_disk && !page.is_dj();
        let (id, uri, kind, generation) = (
            page.id.clone(),
            page.uri.clone(),
            page.kind,
            page.generation,
        );
        match kind {
            Kind::Playlist => {
                self.api(ApiRequest::Playlist {
                    id: id.clone(),
                    generation,
                });
                if from_disk {
                    self.command(Command::LoadPlaylistCache { id, generation });
                }
            }
            Kind::Album => {
                self.api(ApiRequest::Album { id });
                self.api(ApiRequest::Contains { uris: vec![uri] });
            }
            Kind::Artist => {
                self.api(ApiRequest::Artist { id: id.clone() });
                self.api(ApiRequest::ArtistTopTracks {
                    id: id.clone(),
                    generation,
                });
                self.read_artist(&id, &uri);
            }
            Kind::Show => {
                self.api(ApiRequest::Show { id });
                self.api(ApiRequest::Contains { uris: vec![uri] });
            }
            Kind::Liked => {
                if from_disk {
                    self.known_likes(generation);
                }
                self.ask_tags();
            }
            Kind::Local => self.read_files(Instant::now()),
        }
        self.ask_plays();
    }

    fn refresh_page(&mut self, now: Instant) {
        let generation = self.next_generation();
        if let Some(page) = &mut self.page {
            page.restart(generation, now);
            self.dirty.page = true;
        }
        self.read_page(false);
    }

    pub fn retry_page(&mut self, now: Instant) {
        self.refresh_page(now);
        self.load_more();
    }

    /// Asks for the parts of the open page that are wanted now.
    fn load_more(&mut self) {
        let Some(page) = &mut self.page else { return };
        let (id, kind, generation) = (page.id.clone(), page.kind, page.generation);
        for offset in page.wanted() {
            self.read_part(kind, &id, offset as u32, generation);
        }
        self.ask_liked();
    }

    fn read_part(&mut self, kind: Kind, id: &str, offset: u32, generation: u64) {
        let id = id.to_string();
        self.api(match kind {
            Kind::Playlist => ApiRequest::PlaylistItems {
                id,
                offset,
                generation,
            },
            Kind::Liked => ApiRequest::SavedTracks { offset, generation },
            Kind::Album => ApiRequest::AlbumTracks {
                id,
                offset,
                generation,
            },
            Kind::Show => ApiRequest::ShowEpisodes { id, offset },
            Kind::Artist | Kind::Local => return,
        });
    }

    /// Asks which of the songs on screen are liked.
    fn ask_liked(&mut self) {
        let playing = self.player.song.as_ref().map(|song| song.uri.clone());
        let seen = self.page.iter().flat_map(|page| {
            page.positions_in_view()
                .into_iter()
                .filter_map(|position| Some(page.song(position)?.uri.clone()))
        });
        let queue = self.player.queue.iter().take(CONTAINS);
        let queue = queue.map(|next| next.song.uri.clone());
        let found = self.search.songs.iter().map(|song| song.uri.clone());
        let suggested = self.suggested_songs().map(|song| song.uri.clone());
        let place = self.pages.songs().map(|song| song.uri.clone());
        let unknown: Vec<String> = playing
            .into_iter()
            .chain(seen)
            .chain(queue)
            .chain(found)
            .chain(suggested)
            .chain(place)
            .filter(|uri| uri_kind(uri) == Some("track"))
            .filter(|uri| !self.liked.contains_key(uri))
            .collect();
        let mut uris: Vec<String> = Vec::new();
        for uri in unknown {
            if self.liked_asked.insert(uri.clone()) {
                uris.push(uri);
            }
        }
        for uris in uris.chunks(CONTAINS) {
            self.api(ApiRequest::Contains {
                uris: uris.to_vec(),
            });
        }
    }

    /// Asks for the colour of the page's cover and the picture of its owner.
    fn page_looks(&mut self) {
        let Some(page) = &self.page else { return };
        let mut people: BTreeSet<String> = page.owner_id.iter().cloned().collect();
        if page.is_shared() {
            people.extend(page.adders().map(str::to_string));
        }
        if let Some(image) = page.image.clone() {
            self.ask_color(image);
        }
        let me = self.session.user.as_ref().map(|user| user.id.as_str());
        people.retain(|id| Some(id.as_str()) != me && !self.people.contains_key(id));
        if !people.is_empty() {
            for id in &people {
                self.people.insert(id.clone(), (None, None));
            }
            self.command(Command::UserNames(people.into_iter().collect()));
        }
    }

    fn ask_color(&mut self, url: String) {
        if !self.colors.contains_key(&url) {
            self.colors.insert(url.clone(), None);
            self.command(Command::Accent { url });
        }
    }

    pub fn color(&self, url: Option<&str>) -> Option<&str> {
        self.colors.get(url?)?.as_deref()
    }

    /// The name and picture of the open page's owner.
    pub fn owner(&self) -> (Option<String>, Option<String>) {
        let Some(page) = &self.page else {
            return (None, None);
        };
        match page.owner_id.as_deref().and_then(|id| self.person(id)) {
            Some((name, image)) => (Some(name), image),
            None => (page.owner.clone(), None),
        }
    }

    /// The name and picture of somebody, once Spotify has said.
    pub fn person(&self, id: &str) -> Option<(String, Option<String>)> {
        if let Some(user) = &self.session.user
            && id == user.id
        {
            let image = pick_image(&user.images, 96);
            return Some((user.name().to_string(), image.map(str::to_string)));
        }
        let (name, image) = self.people.get(id)?;
        Some((name.clone()?, image.clone()))
    }

    /// Whether the listener may change a playlist's songs.
    pub fn can_edit(&self, page: &Page) -> bool {
        page.kind == Kind::Playlist && self.may_edit(&page.uri, page.owner_id.as_deref())
    }

    /// Whether the open page is a playlist of the listener's own.
    pub fn is_mine(&self, page: &Page) -> bool {
        page.kind == Kind::Playlist && self.is_me(page.owner_id.as_deref())
    }

    fn may_edit(&self, uri: &str, owner: Option<&str>) -> bool {
        let shared = self
            .library
            .rootlist
            .as_ref()
            .is_some_and(|rootlist| rootlist.editable.contains(uri));
        shared || self.is_me(owner)
    }

    fn is_me(&self, id: Option<&str>) -> bool {
        let me = self.session.user.as_ref().map(|user| user.id.as_str());
        me.is_some() && id == me
    }

    pub fn is_liked(&self, uri: &str) -> bool {
        self.liked.get(uri).copied().unwrap_or(false)
    }

    pub fn rows_shown(&mut self, first: usize, last: usize) {
        if let Some(page) = &mut self.page {
            page.show(first, last);
        }
        self.load_more();
    }

    pub fn filter(&mut self, text: &str) {
        self.arrange(|page| page.filter = text.to_string());
    }

    pub fn sort(&mut self, by: &str, descending: bool) {
        self.arrange(|page| {
            page.sort = Sort::from_name(by);
            page.descending = descending;
        });
        self.keep_sort();
    }

    fn arrange(&mut self, change: impl FnOnce(&mut Page)) {
        let Some(page) = &mut self.page else { return };
        change(page);
        page.arrange();
        page.show(0, 20);
        self.dirty.page = true;
        self.dirty.rows = Rows::All;
        self.load_more();
    }

    /// The page an answer belongs to, and whether it is the open one.
    fn page_of(&mut self, generation: u64) -> Option<(&mut Page, bool)> {
        if let Some(page) = &mut self.page
            && page.generation == generation
        {
            return Some((page, true));
        }
        self.recent
            .iter_mut()
            .find(|page| page.generation == generation)
            .map(|page| (page, false))
    }

    /// Songs arrived for a page: `fill` puts them there and says whether all
    /// of its rows have to be drawn again.
    fn filled(
        &mut self,
        generation: u64,
        offset: usize,
        count: usize,
        fill: impl FnOnce(&mut Page) -> bool,
    ) {
        let Some((page, open)) = self.page_of(generation) else {
            return;
        };
        let all = fill(page);
        let store = page
            .take_for_disk()
            .map(|(snapshot, items)| (page.id.clone(), snapshot, items));
        if let Some((id, snapshot, items)) = store {
            let total = items.len() as u32;
            self.command(Command::StorePlaylistCache {
                id,
                generation,
                snapshot,
                rows: PlaylistCacheRows::Replace(items),
                total,
                next_offset: None,
            });
        }
        self.know_files_on(generation);
        if open {
            if all {
                self.dirty.rows = Rows::All;
            } else {
                self.dirty.rows.add(offset..offset + count);
            }
            self.dirty.page = true;
            self.page_looks();
            self.load_more();
            self.more_wanted(Instant::now());
        }
    }

    fn page_failed(&mut self, generation: u64, offset: u32, error: &ApiError, now: Instant) {
        if let Some((page, open)) = self.page_of(generation) {
            page.failed(offset as usize, words(error), now);
            if open {
                self.dirty.page = true;
            }
        }
    }

    // Playing

    /// The playing song's place in the open page, if it plays from there.
    pub fn playing_row(&self) -> Option<usize> {
        let page = self.page.as_ref()?;
        if self.player.context.as_deref() != Some(page.uri.as_str()) {
            return None;
        }
        self.player.position_in_page
    }

    /// The engine moved to another song of the page it plays from: the next
    /// row with that song, or any.
    fn follow_row(&mut self) {
        let Some(uri) = self.player.song.as_ref().map(|song| song.uri.clone()) else {
            return;
        };
        let context = self.player.context.as_deref();
        let page = self
            .page
            .iter()
            .chain(&self.recent)
            .find(|page| Some(page.uri.as_str()) == context);
        let from = self.player.position_in_page;
        self.player.position_in_page = page.and_then(|page| {
            if let Some(from) = from
                && page.song(from).is_some_and(|song| song.uri == uri)
            {
                return Some(from);
            }
            let after = from.map_or(0, |from| from + 1);
            let places: Vec<usize> = page.positions_of(&uri).collect();
            places
                .iter()
                .copied()
                .find(|&at| at >= after)
                .or(places.first().copied())
        });
    }

    pub fn play_row(&mut self, id: &str, now: Instant) {
        let Some(page) = &self.page else { return };
        let Some(position) = page.row_position(id) else {
            return;
        };
        if let Some(uri) = page.song(position).map(|song| song.uri.clone()) {
            self.wants_song(&uri);
        }
        self.play_from(Some(position), now);
    }

    pub fn play_page(&mut self, shuffle: Option<bool>, now: Instant) {
        if self.page.as_ref().is_some_and(Page::is_dj) {
            self.play_dj(now);
            return;
        }
        let Some(uri) = self.page.as_ref().map(|page| page.uri.clone()) else {
            return;
        };
        self.choose_shuffle(&uri, shuffle, now);
        let Some(page) = &self.page else { return };
        let playable: Vec<usize> = page
            .view()
            .into_iter()
            .filter(|&at| page.song(at).is_some_and(|song| self.plays_in(page, song)))
            .collect();
        let wanted: Vec<usize> = playable
            .iter()
            .copied()
            .filter(|&at| page.song(at).is_some_and(|song| !self.is_hidden(song)))
            .collect();
        let playable = if wanted.is_empty() { playable } else { wanted };
        let first = self.first_of(&playable);
        self.play_from(first, now);
    }

    /// Plays the open page from a position, or from wherever Spotify starts
    /// it while its songs are not here yet.
    fn play_from(&mut self, position: Option<usize>, now: Instant) {
        let Some(uri) = self.page.as_ref().map(|page| page.uri.clone()) else {
            return;
        };
        self.choose_shuffle(&uri, None, now);
        if self.play_smart(&uri, position, now) {
            return;
        }
        let song = position.and_then(|at| self.page.as_ref()?.song(at).cloned());
        if song.as_ref().is_some_and(|song| self.cannot_play(song)) {
            return;
        }
        let Some(page) = &self.page else { return };
        if song
            .as_ref()
            .is_some_and(|song| self.is_hidden_in(&page.uri, &song.uri))
        {
            self.say("This song is hidden in this playlist", true);
            return;
        }
        if song.is_none() && page.whole() {
            return;
        }
        self.leave_repeat_one(song.as_ref().map(|song| song.uri.as_str()), now);
        if let Some(position) = position
            && let Some(order) = self.mixed_from(position)
        {
            self.play_mixed(position, order, now);
            return;
        }
        let Some(page) = &self.page else { return };
        let shuffle = self.player.shuffle;
        let view = page.view();
        let at = position.and_then(|position| view.iter().position(|&row| row == position));
        let after = at.map_or(0, |at| at + 1);
        // Shuffled, only Spotify knows what comes next.
        let upcoming: Vec<Song> = if shuffle || song.is_none() {
            Vec::new()
        } else {
            view.iter()
                .skip(after)
                .filter_map(|&row| page.song(row))
                .filter(|song| self.plays_in(page, song))
                .take(UPCOMING)
                .cloned()
                .collect()
        };
        // Spotify would play the hidden songs too.
        let own_order = page.in_own_order()
            && !matches!(page.kind, Kind::Artist | Kind::Local)
            && (song.is_none() || !self.hides_some(page));
        let mut load = LoadSpec {
            play: true,
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        let mut shuffle_after = false;
        if own_order {
            load.context_uri = Some(playing::play_address(&page.uri, &self.username));
            load.shuffle = Some(shuffle);
            if let (Some(song), Some(position)) = (&song, position) {
                // By its address, which survives an edit elsewhere, unless the
                // page has the song more than once.
                if page.positions_of(&song.uri).nth(1).is_none() {
                    load.offset_uri = Some(song.uri.clone());
                }
                load.offset_index = Some(position as u32);
                // Spotify's list can lack a song this page shows. Shuffled,
                // the songs before it follow as well.
                let before = if shuffle { at.unwrap_or(0) } else { 0 };
                let others = view.iter().skip(after).chain(view.iter().take(before));
                let others = others
                    .filter_map(|&row| page.song(row))
                    .filter(|song| self.plays_in(page, song));
                load.instead = std::iter::once(song)
                    .chain(others)
                    .take(LIST)
                    .map(|song| song.uri.clone())
                    .collect();
            }
        } else {
            // Spotify does not know this order, so the player gets the songs.
            // It has to find the chosen one before they are shuffled.
            let start = at.unwrap_or(0);
            let from = if view.len() <= LIST { 0 } else { start };
            let list: Vec<&Song> = view
                .iter()
                .skip(from)
                .filter_map(|&row| page.song(row))
                .filter(|song| self.plays_in(page, song))
                .take(LIST)
                .collect();
            let index = view
                .iter()
                .take(start)
                .skip(from)
                .filter(|&&row| page.song(row).is_some_and(|song| self.plays_in(page, song)))
                .count();
            load.uris = list.iter().map(|song| song.uri.clone()).collect();
            load.offset_index = Some(index as u32);
            load.shuffle = Some(false);
            shuffle_after = shuffle;
        }
        let context = Some(page.uri.clone());
        match song {
            Some(song) => {
                load.position_ms = self.start_of(&song.uri);
                self.player.play(song, context, position, upcoming, now);
                if load.position_ms > 0 {
                    self.player.seek(load.position_ms, now);
                }
            }
            None => self.player.play_unknown(context, now),
        }
        self.load(load, shuffle_after);
        self.started(now);
    }

    fn load(&mut self, mut load: LoadSpec, shuffle_after: bool) {
        let shuffle_after = !dj::keep_order(&mut load) && shuffle_after;
        self.radio = None;
        self.queue_held = None;
        self.plain_list = load.context_uri.is_none();
        self.mix_ends(&load);
        self.passes_again();
        self.mixed = None;
        self.origin_asked(&load);
        self.shuffles.place = None;
        if self.is_fresh(load.uris.iter().chain(&load.instead)) {
            self.pending_load = Some((load, shuffle_after));
            self.restart(Instant::now());
            return;
        }
        if (self.engine_ready && !self.options.is_restarting()) || self.away() {
            self.engine(PlayerCommand::Load(load));
            self.hand_over_queue();
            if shuffle_after {
                self.engine(PlayerCommand::Shuffle(true));
            }
            return;
        }
        self.pending_load = Some((load, shuffle_after));
        self.need_engine();
    }

    /// Asks for the right to play here, unless that is on its way.
    fn need_engine(&mut self) {
        if matches!(
            self.playback,
            None | Some(LocalPlayback::Unavailable | LocalPlayback::Failed(_))
        ) {
            self.authorize_playback();
        } else if self.playback == Some(LocalPlayback::Authorizing)
            && self
                .authorizing_since
                .is_some_and(|since| since.elapsed() >= PAGE_LEFT)
        {
            // The page was closed, most likely. It opens again once the
            // engine has let go of the old one.
            self.command(Command::CancelSignIn);
            self.playback = None;
            self.authorize_at = Some(Instant::now() + PAGE_AGAIN);
        }
    }

    fn song_changed(&mut self, now: Instant) {
        self.dirty.player = true;
        self.queue_at = Some(now + QUEUE_RESTS);
        self.read_lyrics();
        self.episode_changed();
        if let Some(image) = self
            .player
            .song
            .as_ref()
            .and_then(|song| song.large_image.clone())
        {
            self.ask_color(image);
        }
        self.ask_liked();
        self.context_seen();
    }

    fn local(&mut self, state: LocalState, now: Instant) {
        let connected = state.connected;
        self.play_on(&self.local.clone(), &state);
        let before = std::mem::replace(&mut self.local, state);
        if !self.still_restarting(now) && self.is_shown(&before, now) {
            self.reported(self.local.clone(), now);
        }
        if !self.options.is_restarting() {
            self.trouble(before.error.as_deref(), now);
        }
        self.engine_is(connected, now);
        if self.restarted(connected) {
            if let Some((load, shuffle)) = self.pending_load.take() {
                let mixed = self.mixed.take();
                let place = self.shuffles.place.take();
                self.load(load, shuffle);
                self.mixed = mixed;
                // Its time starts only now that the player has it.
                self.player.asked_again(now);
                self.shuffles.place = place;
            }
            self.queue_again();
        }
    }

    /// What the device that has the music says about it.
    fn reported(&mut self, mut state: LocalState, now: Instant) {
        // To the player our own shuffled order is a plain list.
        state.shuffle |= self.mixed.is_some() && !self.away();
        let from = state.context.take();
        let changes = self.player.report(state, now);
        self.listen(now);
        self.dirty.player |= changes.player;
        self.dirty.position |= changes.position;
        self.dirty.queue |= changes.queue;
        if changes.song {
            self.follow_row();
            self.song_changed(now);
            self.pass_hidden(now);
        }
        self.origin_reported(from.as_deref(), now);
        self.origin_starts_over(now);
        self.note_progress(now);
    }

    pub fn toggle(&mut self, now: Instant) {
        if self.player.song.is_none() {
            self.play_once_known();
            return;
        }
        let idle = self.is_idle();
        self.player.toggle(now);
        self.listen(now);
        // Pressed again before the engine was there: it plays, or it doesn't.
        if let Some((load, _)) = &mut self.pending_load {
            load.play = self.player.playing;
        } else if !self.pick_up(idle, now) {
            self.engine(PlayerCommand::Toggle);
        }
        self.dirty.player = true;
        self.dirty.position = true;
    }

    pub fn next(&mut self, now: Instant) {
        if self.player.song.is_none() || self.waits_for_engine() {
            return;
        }
        let before = self.player.song.as_ref().map(|song| song.uri.clone());
        let idle = self.is_idle();
        if idle && !self.is_left() && self.player.queue.is_empty() {
            return;
        }
        self.player.next(now);
        if !self.pick_up(idle, now) {
            self.engine(PlayerCommand::Next);
        }
        self.skipped(now);
        if self.player.song.as_ref().map(|song| &song.uri) != before.as_ref() {
            self.pass_hidden(now);
        }
    }

    pub fn previous(&mut self, now: Instant) {
        if self.player.song.is_none() || self.waits_for_engine() {
            return;
        }
        let idle = self.is_idle();
        self.player.previous(now);
        if !self.pick_up(idle, now) {
            self.engine(PlayerCommand::Previous);
        }
        // Backwards, the row before is the one meant.
        self.player.position_in_page = self
            .player
            .position_in_page
            .map(|position| position.saturating_sub(1));
        self.skipped(now);
    }

    fn skipped(&mut self, now: Instant) {
        self.follow_row();
        self.song_changed(now);
        self.dirty.queue = true;
        self.dirty.position = true;
    }

    pub fn seek(&mut self, ms: u32, now: Instant) {
        if self.player.song.is_none() {
            return;
        }
        self.player.seek(ms, now);
        self.engine(PlayerCommand::Seek(ms));
        self.dirty.position = true;
    }

    pub fn volume(&mut self, value: f64, now: Instant) {
        if !value.is_finite() {
            return;
        }
        self.player.set_volume(value, now);
        self.dirty.player = true;
        if self.away() {
            self.dirty.devices = true;
        } else {
            self.settings.volume = self.engine_volume();
            if self.engine_ready {
                self.engine(PlayerCommand::VolumePreview(self.settings.volume));
            }
        }
        self.volume_rests = Some(now + VOLUME_RESTS);
    }

    fn engine_volume(&self) -> u16 {
        (self.player.volume * f64::from(u16::MAX)).round() as u16
    }

    pub fn repeat(&mut self, mode: &str, now: Instant) {
        if self.player.is_dj() {
            return;
        }
        let mode = match mode {
            "all" => RepeatMode::Context,
            "one" => RepeatMode::Track,
            _ => RepeatMode::Off,
        };
        self.player.set_repeat(mode, now);
        self.settings.repeat = mode.api_name().to_string();
        self.dirty.settings = true;
        self.dirty.player = true;
        if self.engine_ready || self.away() || self.options.is_restarting() {
            self.engine(PlayerCommand::Repeat(mode));
        }
    }

    // Liking and saving

    /// Every place that shows whether a song is liked.
    fn like_changed(&mut self, uri: &str) {
        if let Some(page) = &self.page {
            self.dirty.rows.add(page.positions_of(uri));
        }
        if self
            .player
            .song
            .as_ref()
            .is_some_and(|song| song.uri == uri)
        {
            self.dirty.player = true;
        }
        self.dirty.search |= self.search.songs.iter().any(|song| song.uri == uri);
        self.suggested_like_changed(uri);
        self.redraw(account::Key::Heard);
        self.dirty.pages.place |= self.pages.songs().any(|song| song.uri == uri);
        self.dirty.queue |= self.player.queue.iter().any(|next| next.song.uri == uri);
        self.liked_place_changed();
    }

    pub fn like(&mut self, uri: &str, on: bool) {
        self.like_all(&[uri.to_string()], on);
    }

    pub fn save_page(&mut self, uri: &str, on: bool, now: Instant) {
        let Some(page) = &mut self.page else { return };
        if page.uri != uri || matches!(page.kind, Kind::Liked | Kind::Local) {
            return;
        }
        let id = page.id.clone();
        if page.kind != Kind::Playlist {
            self.save(uri, on);
            return;
        }
        page.saved = Some(on);
        self.dirty.page = true;
        self.follow_playlist(&id, on, now);
    }

    fn save_failed(&mut self, uris: &[String], saved: bool) {
        let mut back = Vec::new();
        for uri in uris {
            if let Some(before) = self.liking.remove(uri) {
                self.liked.insert(uri.clone(), before);
                back.push(uri.clone());
            } else {
                self.save_settled(uri, saved, false);
            }
        }
        if !back.is_empty() {
            self.likes_changed(&back);
        }
        // Some of several may not have been known before.
        if back.len() > 1 {
            self.api(ApiRequest::Contains { uris: back });
        }
    }

    pub fn copy_link(&mut self, uri: &str) {
        let link = if uri == LIKED {
            Some("https://open.spotify.com/collection/tracks".to_string())
        } else {
            open_spotify_url(uri)
        };
        if let Some(link) = link {
            self.out.push(Out::Copy(link));
            self.say("Link copied", false);
        }
    }

    // What the engine and Spotify answer

    pub fn event(&mut self, event: Event, now: Instant) {
        match event {
            Event::Auth(status) => self.auth(status, now),
            Event::Playback(playback) => self.playback(playback, now),
            Event::Local(state) => self.local(*state, now),
            Event::Api(response) => self.answer(*response, now),
            Event::Accent { url, palette } => match palette {
                Ok(palette) => {
                    let color = palette
                        .first()
                        .map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"));
                    self.colors.insert(url, color);
                    self.dirty.pages.place = true;
                    self.dirty.page = true;
                    self.dirty.player = true;
                }
                // Worth asking again when it is next shown.
                Err(_) => {
                    self.colors.remove(&url);
                }
            },
            Event::Read { generation, result } => self.read_arrived(generation, result),
            Event::LocalFiles { folder, found } => self.files_found(&folder, &found, now),
            Event::FilesRead(read) => self.picked_read(read),
            Event::NetworkStatus(on) => self.network_is(on, now),
            Event::Error(message) => self.say(message, true),
            Event::Rootlist {
                result: Ok(rootlist),
            } => self.rootlist_arrived(rootlist, now),
            Event::Account { id, result } => self.account_answered(id, result, now),
            Event::AccountPush(push) => self.account_pushed(push, now),
            Event::Rootlist { result: Err(error) } => {
                log::warn!("the playlist folders could not be read: {error}");
            }
            Event::PlaylistCache {
                generation,
                cache: Some(cache),
                ..
            } => {
                if let Some((page, open)) = self.page_of(generation) {
                    let all =
                        page.adopt_cache(Some(cache.snapshot), &cache.items, cache.total as usize);
                    if open && all {
                        self.dirty.page = true;
                        self.dirty.rows = Rows::All;
                        self.load_more();
                    }
                    self.know_files_on(generation);
                }
            }
            Event::PlaylistHeader(header) => {
                for playlist in &mut self.library.playlists {
                    if playlist.id == header.id {
                        playlist.fill_blank_from(&header);
                        self.dirty.playlists = true;
                        self.dirty.library = true;
                    }
                }
                self.stranger_arrived(&header);
            }
            Event::PlayCounts {
                generation, result, ..
            } => match result {
                Ok(found) => self.plays_arrived(generation, found),
                Err(error) => log::info!("play counts could not be read: {error}"),
            },
            Event::PlaylistTuned { id, seq, result } => self.tuned(&id, seq, result.is_ok(), now),
            Event::LikedFilters { generation, result } => self.tags_arrived(generation, result),
            Event::AlbumType { uri, result } => self.album_type_arrived(uri, result),
            Event::PlaylistsHolding { uris, holding } => self.held_on_disk(&uris, holding),
            Event::Lyrics { uri, result } => self.lyrics_arrived(&uri, result),
            Event::Translations { uri, found } => self.translations_arrived(&uri, found),
            Event::Radio {
                generation, result, ..
            } => self.radio_arrived(generation, result, now),
            Event::RemoteChanged => self.remote_changed(now),
            Event::RemoteVolume { device_id, volume } => {
                self.remote_volume(&device_id, volume, now);
            }
            Event::Receivers(receivers) => self.receivers_found(receivers, true),
            Event::ReceiversProgress(updates) => {
                if let Some(receivers) = updates.take() {
                    self.receivers_found(receivers, false);
                }
            }
            Event::ReceiverActivated { name, result } => {
                self.receiver_joined(&name, result, now);
            }
            Event::FriendActivity { generation, result } => {
                self.friends_arrived(generation, result);
            }
            Event::UserName { id, name, image } => {
                self.people.insert(id, (name, image));
                self.redraw(account::Key::Local);
                self.dirty.page = true;
                if self.page.as_ref().is_some_and(Page::is_shared) {
                    self.dirty.rows = Rows::All;
                }
            }
            Event::UserNameFailed { id } => {
                self.people.remove(&id);
            }
            Event::LikedSongsCache {
                account_id,
                generation,
                cache,
            } => self.likes_from_disk(&account_id, generation, cache),
            Event::PlaylistCoverChosen {
                request, result, ..
            } => self.cover_chosen(request, result),
            Event::PlaylistCoverChecked {
                id,
                request,
                images,
                result,
            } => self.cover_checked(&id, request, images, result, now),
            Event::AccountCaches {
                generation,
                playlists,
                home,
                ..
            } => {
                if generation != self.library.generation {
                    return;
                }
                // Only until the real list is there.
                if let Some(playlists) = playlists
                    && self.library.playlists.is_empty()
                {
                    self.library.playlists = playlists;
                    self.library_changed();
                }
                if let Some(home) = home {
                    self.home_from_disk(home);
                }
            }
            event => self.option_event(event, now),
        }
        self.page_seen();
    }

    fn answer(&mut self, response: ApiResponse, now: Instant) {
        match response {
            ApiResponse::Me(Ok(user)) => {
                self.session.user = Some(user);
                self.dirty.session = true;
                self.dirty.page = true;
                // Which ones are the listener's own is known from here on.
                self.dirty.playlists = true;
                self.command(Command::LoadAccountCaches {
                    generation: self.library.generation,
                });
            }
            ApiResponse::MyPlaylists {
                generation, result, ..
            } => {
                if generation == self.library.generation {
                    self.playlists_arrived(generation, result, now);
                }
            }
            ApiResponse::Playlist {
                id,
                generation,
                result,
            } => {
                if let Ok(playlist) = &result {
                    self.cover_seen(&id, &playlist.images);
                }
                let Some((page, open)) = self.page_of(generation) else {
                    return;
                };
                let before = page.snapshot.clone();
                let uri = page.uri.clone();
                let all = match result {
                    Ok(playlist) => {
                        if !page.is_dj() {
                            page.tuning.adopt(playlist.tuning.clone(), now);
                        }
                        page.adopt_playlist(&playlist)
                    }
                    Err(error) => {
                        log::warn!("a playlist's header could not be read: {error}");
                        page.header_failed();
                        false
                    }
                };
                let changed = before.is_some() && before != page.snapshot;
                if changed {
                    self.list_settled(&uri);
                }
                self.hold_playlists(now);
                if open {
                    self.dirty.page = true;
                    self.dirty.chips = true;
                    if all {
                        self.dirty.rows = Rows::All;
                    }
                    self.page_looks();
                    self.load_more();
                }
            }
            ApiResponse::HiddenSongs { generation, result } => {
                self.hidden_arrived(generation, result);
            }
            ApiResponse::HiddenInPlaylistSet {
                playlist_uri,
                track_uri,
                hidden,
                result,
            } => self.hidden_answered(playlist_uri, track_uri, hidden, result),
            ApiResponse::PlaylistCoverUploaded {
                request,
                previous_urls,
                result,
                ..
            } => self.cover_sent(request, previous_urls, result, now),
            ApiResponse::PlaylistDuplicatesChecked {
                playlist_id,
                items,
                result,
                ..
            } => self.duplicates_checked(&playlist_id, &items, result),
            ApiResponse::PlaylistItems {
                offset,
                generation,
                result,
                ..
            } => match result {
                Ok(page) => {
                    let (offset, total) = (offset as usize, page.total as usize);
                    self.filled(generation, offset, page.items.len(), |open| {
                        open.fill_playlist(offset, total, page.items)
                    });
                }
                Err(error) => self.page_failed(generation, offset, &error, now),
            },
            ApiResponse::SavedTracks {
                offset,
                generation,
                result,
                ..
            } if self.pages.liked.reads(generation) => {
                self.all_liked_arrived(offset, result);
            }
            ApiResponse::NewReleaseTracks { generation, result } => {
                self.new_songs_arrived(generation, result);
            }
            ApiResponse::SavedTracks {
                offset,
                generation,
                result,
                ..
            } => match result {
                Ok(found) => self.likes_arrived(generation, offset as usize, found, now),
                Err(error) => self.page_failed(generation, offset, &error, now),
            },
            ApiResponse::Album { id, result } => {
                let Some(page) = self
                    .page
                    .iter_mut()
                    .chain(&mut self.recent)
                    .find(|page| page.kind == Kind::Album && page.id == id)
                else {
                    return;
                };
                let generation = page.generation;
                match result {
                    Ok(album) => {
                        page.adopt_album(&album);
                        self.ask_album_type(&album);
                        let tracks = album.tracks.unwrap_or_default();
                        let total = tracks.total.max(tracks.items.len() as u32) as usize;
                        self.filled(generation, 0, tracks.items.len(), |open| {
                            open.fill_album(0, total, &tracks.items)
                        });
                    }
                    Err(error) => {
                        page.error = Some(words(&error));
                        self.dirty.page = true;
                    }
                }
            }
            ApiResponse::AlbumTracks {
                offset,
                generation,
                result,
                ..
            } => match result {
                Ok(page) => {
                    let (offset, total) = (offset as usize, page.total as usize);
                    self.filled(generation, offset, page.items.len(), |open| {
                        open.fill_album(offset, total, &page.items)
                    });
                }
                Err(error) => self.page_failed(generation, offset, &error, now),
            },
            ApiResponse::Artist {
                id,
                result: Ok(artist),
            } => {
                if let Some(page) = self
                    .page
                    .iter_mut()
                    .chain(&mut self.recent)
                    .find(|page| page.kind == Kind::Artist && page.id == id)
                {
                    page.title = artist.name;
                    page.image = pick_image(&artist.images, 640).map(str::to_string);
                    self.dirty.page = true;
                    self.page_looks();
                }
            }
            ApiResponse::ArtistTopTracks {
                generation, result, ..
            } => match result {
                Ok(tracks) => self.filled(generation, 0, tracks.len(), |open| {
                    let songs: Vec<Song> = tracks.iter().map(Song::from_track).collect();
                    open.fill_songs(0, songs.len(), songs)
                }),
                Err(error) => {
                    if let Some((page, _)) = self.page_of(generation) {
                        page.error = Some(words(&error));
                        self.dirty.page = true;
                    }
                }
            },
            ApiResponse::Contains { uris, result } => match result {
                Ok(liked) => {
                    for (uri, liked) in uris.into_iter().zip(liked) {
                        self.contained(uri, liked);
                    }
                }
                Err(_) => {
                    for uri in &uris {
                        self.liked_asked.remove(uri);
                    }
                }
            },
            ApiResponse::SavedChanged {
                uris,
                saved,
                result,
            } => match result {
                Ok(()) => {
                    for uri in &uris {
                        // A later press may be on its way still.
                        if self.is_liked(uri) == saved {
                            self.liking.remove(uri);
                        }
                        self.save_settled(uri, saved, true);
                    }
                    self.list_changed(LIKED);
                }
                Err(error) => {
                    self.save_failed(&uris, saved);
                    self.say(words(&error), true);
                }
            },
            ApiResponse::PlaylistFollowChanged {
                id,
                followed,
                result,
            } => self.playlist_followed(&id, followed, result, now),
            ApiResponse::PlaylistItemsChanged { id, result, .. } => {
                self.playlist_songs_changed(&id, result, now);
            }
            ApiResponse::PlaylistCreated(result) => self.playlist_created(result, now),
            ApiResponse::PlaylistUpdated { id, result } => {
                self.playlist_updated(&id, result, now);
            }
            ApiResponse::Queue {
                seq,
                result: Ok(queue),
            } => {
                let current = queue.currently_playing.as_ref();
                if let Some(song) = current.map(Song::from_item) {
                    self.dirty.player |= self.player.learn(&song);
                }
                let current = current.map(|item| item.uri());
                let shown = self.player.song.as_ref().map(|song| song.uri.as_str());
                // An answer about another song is late.
                if seq == self.queue_seq
                    && self.player.settled()
                    && !self.is_left()
                    && current == shown
                {
                    let songs = queue.queue.iter().map(Song::from_item).collect();
                    self.queue_arrived(songs, now);
                    self.ask_liked();
                }
            }
            ApiResponse::QueueAdded {
                result: Err(error), ..
            } => {
                self.say(words(&error), true);
                self.queue_held = None;
                self.queue_at = Some(now + QUEUE_RESTS);
            }
            ApiResponse::QueueBatchAdded {
                request,
                added,
                result,
            } => self.queue_answered(request, added, result, now),
            ApiResponse::AlbumQueueTracks {
                offset,
                request,
                result,
            } => self.album_to_queue(request, offset, result, now),
            ApiResponse::Devices(result) => self.devices_arrived(result, now),
            ApiResponse::PlaybackState { seq, result } => self.playback_arrived(seq, result, now),
            ApiResponse::Remote { action, result } => self.remote_answered(action, result, now),
            ApiResponse::Transferred { device_id, result } => {
                self.transferred(&device_id, result, now);
            }
            ApiResponse::SavedAlbums { offset, result } => {
                self.list_part(
                    ListKind::Albums,
                    Part::Offset(offset),
                    result,
                    now,
                    |page| {
                        let next = page.next_offset().map(Part::Offset);
                        let cards = page.items.iter();
                        let card = |saved: &SavedAlbum| {
                            Card::album(&saved.album).added(saved.added_at.as_deref())
                        };
                        (cards.map(card).collect(), next)
                    },
                );
            }
            ApiResponse::FollowedArtists { after, result } => {
                self.list_part(ListKind::Artists, Part::After(after), result, now, |page| {
                    let after = page.cursors.and_then(|cursors| cursors.after);
                    let next = after.map(|after| Part::After(Some(after)));
                    (page.items.iter().map(Card::artist).collect(), next)
                });
            }
            ApiResponse::SavedShows { offset, result } => {
                if self.awaits(ListKind::Shows, &Part::Offset(offset))
                    && let Ok(page) = &result
                {
                    let shows = page.items.iter().map(|saved| saved.show.clone());
                    self.lists.podcasts.extend(shows);
                }
                self.list_part(ListKind::Shows, Part::Offset(offset), result, now, |page| {
                    let next = page.next_offset().map(Part::Offset);
                    let cards = page.items.iter();
                    let card = |saved: &SavedShow| {
                        Card::show(&saved.show).added(saved.added_at.as_deref())
                    };
                    (cards.map(card).collect(), next)
                });
            }
            ApiResponse::ArtistAlbums {
                id,
                groups,
                offset,
                result,
            } => self.releases_arrived(&id, &groups, offset, result),
            ApiResponse::RelatedArtists { id, result } => self.related_arrived(&id, result),
            ApiResponse::Show { id, result } => self.show_arrived(&id, result),
            ApiResponse::ShowEpisodes { id, offset, result } => {
                self.episodes_arrived(&id, offset, result, now);
            }
            ApiResponse::SearchStarted { serial, split, .. } => self.search_started(serial, split),
            ApiResponse::Search { serial, result, .. } => self.search_arrived(serial, result),
            ApiResponse::SearchPlaylists { serial, result, .. } => {
                self.search_playlists_arrived(serial, result);
            }
            ApiResponse::SearchMore {
                kind,
                serial,
                result,
                ..
            } => self.search_rest_arrived(&kind, serial, result),
            response => self.home_answer(response),
        }
    }

    fn contained(&mut self, uri: String, saved: bool) {
        if uri_kind(&uri) == Some("track") {
            if !self.liking.contains_key(&uri)
                && self.liked.insert(uri.clone(), saved) != Some(saved)
            {
                self.like_changed(&uri);
            }
        } else if !self.saving.contains_key(&uri) {
            for page in self.page.iter_mut().chain(&mut self.recent) {
                if page.uri == uri && page.saved != Some(saved) {
                    page.saved = Some(saved);
                    self.dirty.page = true;
                    self.dirty.artist = true;
                }
            }
        }
    }

    fn playlists_arrived(
        &mut self,
        generation: u64,
        result: Result<spotium_engine::api::models::Page<Playlist>, ApiError>,
        now: Instant,
    ) {
        let page = match result {
            Ok(page) => page,
            Err(error) => {
                self.library.failed = true;
                self.dirty.library = true;
                self.say(words(&error), true);
                return;
            }
        };
        for playlist in &page.items {
            self.cover_seen(&playlist.id, &playlist.images);
        }
        let next = page.next_offset();
        self.library.incoming.extend(page.items);
        if let Some(offset) = next {
            self.api(ApiRequest::MyPlaylists { offset, generation });
            // The first read shows as it arrives; a later one replaces the
            // list only once it is whole.
            if !self.library.playlists.is_empty() {
                return;
            }
        }
        let list = if next.is_some() {
            self.library.incoming.clone()
        } else {
            std::mem::take(&mut self.library.incoming)
        };
        let known: HashMap<String, Playlist> = std::mem::take(&mut self.library.playlists)
            .into_iter()
            .filter(|playlist| !playlist.name.is_empty())
            .map(|playlist| (playlist.id.clone(), playlist))
            .collect();
        self.library.playlists = list;
        for playlist in &mut self.library.playlists {
            if let Some(known) = known.get(&playlist.id) {
                playlist.fill_blank_from(known);
            }
        }
        self.hold_playlists(now);
        if next.is_none() {
            self.library.read = true;
            let account = self.username.clone();
            let playlists = self.library.playlists.clone();
            self.command(Command::StoreLibraryCache(
                spotium_engine::account_cache::Cache::new(account, playlists),
            ));
            if self.engine_ready {
                self.command(Command::Rootlist);
            }
        }
        self.library_changed();
    }

    // Time

    /// When [`Self::tick`] has something to do next.
    pub fn deadline(&self) -> Option<Instant> {
        [
            self.player.deadline(),
            self.page.as_ref().and_then(|page| page.retry_at),
            self.page.as_ref().and_then(|page| page.tuning.reread),
            self.authorize_at,
            self.volume_rests,
            self.queue_at,
            self.search.deadline(),
            self.heard_at(),
            self.note_at(),
            self.pages.towns.at,
            self.pages.about.at,
            self.devices.deadline(),
            self.friends.deadline(),
            self.resume.deadline(),
            self.cover_deadline(),
            self.likes_deadline(),
            self.options.deadline(),
            self.sleep.deadline(),
            self.origin.deadline(),
            self.spotify_app.deadline(),
            self.files_deadline(),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    pub fn tick(&mut self, now: Instant) {
        let due = |at: &mut Option<Instant>| {
            let due = at.is_some_and(|at| now >= at);
            if due {
                *at = None;
            }
            due
        };
        let dj_asked = self.player.dj_asked();
        if self.player.tick(now) {
            self.dirty.player = true;
            self.dirty.position = true;
        }
        self.origin_tick(now);
        if dj_asked && !self.player.is_asking() {
            self.dj_gave_up();
        }
        if let Some(page) = &mut self.page
            && due(&mut page.retry_at)
        {
            self.load_more();
        }
        if let Some(page) = &mut self.page
            && due(&mut page.tuning.reread)
        {
            self.retry_page(now);
        }
        if self.search.deadline().is_some_and(|at| now >= at) {
            self.run_search();
        }
        if self.heard_at().is_some_and(|at| now >= at) {
            self.listen(now);
        }
        if self.note_at().is_some_and(|at| now >= at) {
            self.note_progress(now);
        }
        if due(&mut self.pages.towns.at) {
            self.ask_towns();
        }
        if due(&mut self.pages.about.at) {
            self.ask_about();
        }
        self.cover_tick(now);
        self.likes_tick(now);
        if due(&mut self.authorize_at) {
            self.authorize_playback();
        }
        if due(&mut self.volume_rests) {
            if self.away() {
                self.engine(PlayerCommand::Volume(self.engine_volume()));
            } else {
                self.dirty.settings = true;
                if self.engine_ready {
                    self.engine(PlayerCommand::Volume(self.settings.volume));
                }
            }
        }
        self.devices_tick(now);
        self.friends_tick(now);
        self.resume_tick(now);
        self.options_tick(now);
        self.sleep_tick(now);
        self.spotify_tick(now);
        self.files_tick(now);
        if due(&mut self.queue_at) {
            if self.player.settled() {
                self.queue_seq += 1;
                self.api(ApiRequest::Queue {
                    seq: self.queue_seq,
                });
            } else {
                self.queue_at = Some(now + QUEUE_RESTS);
            }
        }
    }
}

/// The sidebar's entry for a page just saved, until the library is read again.
fn listed(page: &Page) -> Playlist {
    let mut playlist = Playlist {
        id: page.id.clone(),
        uri: page.uri.clone(),
        name: page.title.clone(),
        ..Playlist::default()
    };
    playlist.owner.id.clone_from(&page.owner_id);
    playlist.owner.display_name.clone_from(&page.owner);
    if let Some(url) = &page.image {
        playlist.images = vec![spotium_engine::api::models::Image {
            url: url.clone(),
            ..Default::default()
        }];
    }
    playlist
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use spotium_engine::api::models::{Page as Answer, PlayableItem, PlaylistItem, Track};
    use spotium_engine::player::{LocalTrack, Playback};

    const ID: &str = "0123456789abcdef0123456789abcdef";
    pub(crate) const LIST_URI: &str = "spotify:playlist:abc";

    pub fn state() -> State {
        State::new(Settings::default(), ProxyConfig::System)
    }

    pub fn commands(state: &mut State) -> Vec<Command> {
        state
            .out
            .drain(..)
            .filter_map(|out| match out {
                Out::Command(command) => Some(*command),
                _ => None,
            })
            .collect()
    }

    pub fn connected(now: Instant) -> State {
        let mut state = state();
        state.event(
            Event::Auth(AuthStatus::Connected {
                username: "me".to_string(),
            }),
            now,
        );
        state
    }

    pub fn songs(names: &[&str]) -> Answer<PlaylistItem> {
        Answer {
            total: names.len() as u32,
            items: names
                .iter()
                .map(|name| PlaylistItem {
                    item: Some(PlayableItem::Track(Track {
                        uri: format!("spotify:track:{name}"),
                        name: name.to_string(),
                        duration_ms: 100_000,
                        ..Track::default()
                    })),
                    ..PlaylistItem::default()
                })
                .collect(),
            ..Answer::default()
        }
    }

    /// A playlist of four songs, open, with the engine there.
    pub fn opened(now: Instant) -> State {
        let mut state = connected(now);
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        state.open(LIST_URI, now);
        let generation = state.page.as_ref().unwrap().generation;
        state.event(
            Event::Api(Box::new(ApiResponse::PlaylistItems {
                id: "abc".to_string(),
                offset: 0,
                generation,
                result: Ok(songs(&["a", "b", "c", "d"])),
            })),
            now,
        );
        commands(&mut state);
        state.dirty = Dirty::default();
        state
    }

    pub fn engine(song: Option<&str>, sequence: u64) -> LocalState {
        LocalState {
            connected: true,
            playback: if song.is_some() {
                Playback::Playing
            } else {
                Playback::Stopped
            },
            track: song.map(|name| LocalTrack {
                uri: format!("spotify:track:{name}"),
                title: name.to_string(),
                duration_ms: 100_000,
                ..LocalTrack::default()
            }),
            track_sequence: sequence,
            ..LocalState::default()
        }
    }

    pub fn loads(state: &mut State) -> Vec<LoadSpec> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Player(PlayerCommand::Load(load)) => Some(load),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_row_says_what_to_play_should_the_list_lack_it() {
        let now = Instant::now();
        let songs = |names: &[&str]| -> Vec<String> {
            let names = names.iter();
            names.map(|name| format!("spotify:track:{name}")).collect()
        };
        let mut state = opened(now);
        state.play_from(Some(2), now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.context_uri.as_deref(), Some(LIST_URI));
        assert_eq!(load.instead, songs(&["c", "d"]));

        // Shuffled, the songs above it are to come as well.
        state.player.set_shuffle(true, now);
        state.play_from(Some(2), now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.instead, songs(&["c", "d", "a", "b"]));
    }

    #[test]
    fn signing_in_goes_through_both_pages() {
        let now = Instant::now();
        let mut state = state();
        state.sign_in("not one");
        assert_eq!(state.session.status, Status::SignedOut);
        assert_eq!(state.session.problem, Some("client_id"));
        assert!(commands(&mut state).is_empty());

        state.sign_in(&format!(" {ID} "));
        assert_eq!(state.session.status, Status::SigningIn);
        assert_eq!(state.settings.web_client_id.as_deref(), Some(ID));
        assert!(matches!(
            commands(&mut state).as_slice(),
            [Command::SignIn { .. }]
        ));
        state.event(
            Event::Auth(AuthStatus::Connected {
                username: "me".to_string(),
            }),
            now,
        );
        assert_eq!(state.session.status, Status::Connecting);
        commands(&mut state);
        // No saved grant shows up: the browser opens for one.
        assert_eq!(state.deadline(), Some(now + GRANT_SHOWS));
        state.tick(now + GRANT_SHOWS);
        assert!(matches!(
            commands(&mut state).as_slice(),
            [Command::AuthorizePlayback]
        ));
        state.event(Event::Playback(LocalPlayback::Authorizing), now);
        assert_eq!(state.session.status, Status::SigningIn);
        state.event(Event::Playback(LocalPlayback::Connecting), now);
        assert_eq!(state.session.status, Status::Ready);
        state.event(
            Event::Playback(LocalPlayback::Ready {
                device_id: "x".to_string(),
            }),
            now,
        );
        assert!(state.settings.playback_authorized);
    }

    #[test]
    fn a_cancelled_page_can_be_asked_for_again() {
        let now = Instant::now();
        let mut state = opened(now);
        state.engine_ready = false;
        state.signing_in = true;
        state.event(Event::Playback(LocalPlayback::Authorizing), now);
        state.cancel_sign_in();
        assert_eq!(state.session.status, Status::Ready);
        commands(&mut state);
        state.play_song("spotify:track:a", now);
        assert!(
            commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::AuthorizePlayback))
        );
    }

    #[test]
    fn a_page_left_open_too_long_opens_again() {
        let now = Instant::now();
        let mut state = opened(now);
        state.engine_ready = false;
        state.event(Event::Playback(LocalPlayback::Authorizing), now);
        state.play_song("spotify:track:a", now);
        assert!(commands(&mut state).is_empty(), "it is still open");
        state.authorizing_since = now.checked_sub(PAGE_LEFT);
        state.play_song("spotify:track:b", now);
        assert!(matches!(
            commands(&mut state).as_slice(),
            [Command::CancelSignIn]
        ));
        state.tick(Instant::now() + PAGE_AGAIN);
        assert!(
            commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::AuthorizePlayback))
        );
        assert!(state.pending_load.is_some(), "and the song still waits");
    }

    #[test]
    fn a_sign_in_that_ran_out_leaves_nothing_of_the_account() {
        let now = Instant::now();
        let mut state = opened(now);
        state.event(
            Event::Auth(AuthStatus::Refused(SignInProblem::Expired)),
            now,
        );
        assert!(state.page.is_none() && state.username.is_empty());
        assert_eq!(state.session.problem, Some("expired"));
        state.cancel_sign_in();
        assert_eq!(state.session.status, Status::SignedOut);
    }

    #[test]
    fn another_account_starts_clean() {
        let now = Instant::now();
        let mut state = opened(now);
        state.signing_in = true;
        let other = AuthStatus::Connected {
            username: "other".to_string(),
        };
        state.event(Event::Auth(other), now);
        assert!(state.page.is_none());
        assert_eq!(state.username, "other");
        assert!(state.signing_in, "the second page is still to come");
    }

    #[test]
    fn a_saved_sign_in_opens_the_app_and_no_browser() {
        let now = Instant::now();
        let mut state = connected(now);
        assert_eq!(state.session.status, Status::Ready);
        state.tick(now + Duration::from_secs(5));
        assert!(
            !commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::AuthorizePlayback))
        );
    }

    #[test]
    fn a_song_plays_from_its_place_in_the_page() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r1", now);
        assert!(state.player.playing);
        assert_eq!(state.player.song.as_ref().unwrap().name, "b");
        assert_eq!(state.playing_row(), Some(1));
        assert_eq!(state.player.queue.len(), 2);
        let loads = loads(&mut state);
        assert_eq!(loads.len(), 1);
        assert_eq!(loads[0].context_uri.as_deref(), Some(LIST_URI));
        assert_eq!(loads[0].offset_uri.as_deref(), Some("spotify:track:b"));
        assert_eq!(loads[0].shuffle, Some(false));
        assert!(loads[0].play);

        state.event(Event::Local(Box::new(engine(Some("b"), 1))), now);
        state.event(Event::Local(Box::new(engine(Some("c"), 2))), now);
        assert_eq!(state.playing_row(), Some(2), "the row follows the song");
    }

    #[test]
    fn a_sorted_page_plays_in_the_order_it_shows() {
        let now = Instant::now();
        let mut state = opened(now);
        state.sort("title", true);
        state.shuffle(true, now);
        commands(&mut state);
        state.play_row("r1", now);
        let sent = commands(&mut state);
        let Some(Command::Player(PlayerCommand::Load(load))) = sent
            .iter()
            .find(|command| matches!(command, Command::Player(PlayerCommand::Load(_))))
        else {
            panic!("nothing was played");
        };
        assert_eq!(load.context_uri, None);
        assert_eq!(
            load.uris,
            ["d", "c", "b", "a"].map(|name| format!("spotify:track:{name}"))
        );
        assert_eq!(load.offset_index, Some(2));
        assert_eq!(load.shuffle, Some(false), "or it would not find the song");
        assert!(
            sent.iter()
                .any(|command| matches!(command, Command::Player(PlayerCommand::Shuffle(true))))
        );
    }

    #[test]
    fn a_song_that_is_twice_in_a_page_plays_from_the_row_pressed() {
        let now = Instant::now();
        let mut state = opened(now);
        let generation = state.page.as_ref().unwrap().generation;
        state.filled(generation, 0, 3, |page| {
            page.fill_playlist(0, 3, songs(&["a", "b", "a"]).items)
        });
        state.play_row("r2", now);
        let load = loads(&mut state).remove(0);
        assert_eq!((load.offset_uri, load.offset_index), (None, Some(2)));
    }

    #[test]
    fn a_press_before_the_engine_is_there_plays_once_it_is() {
        let now = Instant::now();
        let mut state = opened(now);
        state.engine_ready = false;
        state.play_row("r0", now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "a");
        assert!(matches!(
            commands(&mut state)
                .iter()
                .find(|command| !matches!(command, Command::Api(_))),
            Some(Command::AuthorizePlayback)
        ));
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        assert_eq!(loads(&mut state).len(), 1);
    }

    #[test]
    fn skipping_shows_each_song_at_once() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r0", now);
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        for (name, row) in [("b", 1), ("c", 2), ("d", 3)] {
            state.next(now);
            assert_eq!(state.player.song.as_ref().unwrap().name, name);
            assert_eq!(state.playing_row(), Some(row));
        }
        state.event(Event::Local(Box::new(engine(Some("b"), 2))), now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "d");
        assert_eq!(state.playing_row(), Some(3));
    }

    #[test]
    fn a_like_shows_at_once_and_goes_back_if_it_fails() {
        let now = Instant::now();
        let mut state = opened(now);
        state.like("spotify:track:c", true);
        assert!(state.is_liked("spotify:track:c"));
        assert_eq!(state.dirty.rows, Rows::Some(BTreeSet::from([2])));
        // An answer from before the press changes nothing.
        state.contained("spotify:track:c".to_string(), false);
        assert!(state.is_liked("spotify:track:c"));
        state.event(
            Event::Api(Box::new(ApiResponse::SavedChanged {
                uris: vec!["spotify:track:c".to_string()],
                saved: true,
                result: Err(ApiError::RateLimited),
            })),
            now,
        );
        assert!(!state.is_liked("spotify:track:c"));
        assert!(state.notice.as_ref().unwrap().error);
    }

    #[test]
    fn going_back_shows_the_page_as_it_was_without_asking_again() {
        let now = Instant::now();
        let mut state = opened(now);
        state.open(LIKED, now);
        assert!(state.page.as_ref().unwrap().is_loading());
        commands(&mut state);
        state.open(LIST_URI, now);
        assert!(!state.page.as_ref().unwrap().is_loading());
        assert_eq!(state.dirty.rows, Rows::All);
        assert!(
            !commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::Api(ApiRequest::PlaylistItems { .. })))
        );
    }

    #[test]
    fn an_answer_for_a_page_left_behind_is_kept_for_it() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open(LIST_URI, now);
        let generation = state.page.as_ref().unwrap().generation;
        state.open(LIKED, now);
        state.dirty = Dirty::default();
        state.event(
            Event::Api(Box::new(ApiResponse::PlaylistItems {
                id: "abc".to_string(),
                offset: 0,
                generation,
                result: Ok(songs(&["a"])),
            })),
            now,
        );
        assert_eq!(state.dirty, Dirty::default(), "nothing on screen changed");
        state.open(LIST_URI, now);
        assert_eq!(state.page.as_ref().unwrap().total(), 1);
    }

    #[test]
    fn the_sidebar_follows_spotifys_folders() {
        let now = Instant::now();
        let mut state = connected(now);
        state.library.playlists = ["one", "two", "new"]
            .iter()
            .map(|id| Playlist {
                id: id.to_string(),
                uri: format!("spotify:playlist:{id}"),
                name: id.to_uppercase(),
                ..Playlist::default()
            })
            .collect();
        state.event(
            Event::Rootlist {
                result: Ok(Rootlist {
                    entries: vec![
                        RootlistEntry::Playlist("spotify:playlist:two".to_string()),
                        RootlistEntry::FolderStart {
                            id: "f".to_string(),
                            name: "Folder".to_string(),
                        },
                        RootlistEntry::Playlist("spotify:playlist:one".to_string()),
                        RootlistEntry::Playlist("spotify:playlist:gone".to_string()),
                        RootlistEntry::FolderEnd,
                    ],
                    ..Rootlist::default()
                }),
            },
            now,
        );
        let rows: Vec<(String, usize)> = state
            .sidebar()
            .into_iter()
            .map(|row| (row.name, row.depth))
            .collect();
        assert_eq!(
            rows,
            [("NEW", 0), ("TWO", 0), ("Folder", 0), ("ONE", 1)]
                .map(|(name, depth)| (name.to_string(), depth))
        );
    }

    #[test]
    fn a_shared_playlist_takes_songs_but_is_not_the_listeners_own() {
        let now = Instant::now();
        let mut state = connected(now);
        let user = User {
            id: "me".to_string(),
            ..User::default()
        };
        state.dirty.playlists = false;
        let answer = ApiResponse::Me(Ok(user.clone()));
        state.event(Event::Api(Box::new(answer)), now);
        assert!(state.dirty.playlists);
        state.library.playlists = [
            ("own", user.id.as_str()),
            ("shared", "ana"),
            ("theirs", "ana"),
        ]
        .iter()
        .map(|(id, owner)| {
            let mut playlist = Playlist {
                id: id.to_string(),
                uri: format!("spotify:playlist:{id}"),
                name: id.to_string(),
                ..Playlist::default()
            };
            playlist.owner.id = Some(owner.to_string());
            playlist
        })
        .collect();
        let rootlist = Rootlist {
            editable: ["spotify:playlist:shared".to_string()].into(),
            ..Rootlist::default()
        };
        state.event(
            Event::Rootlist {
                result: Ok(rootlist),
            },
            now,
        );
        let mut rows: Vec<(String, bool, bool)> = state
            .sidebar()
            .into_iter()
            .map(|row| (row.name, row.mine, row.can_edit))
            .collect();
        rows.sort();
        assert_eq!(
            rows,
            [
                ("own", true, true),
                ("shared", false, true),
                ("theirs", false, false)
            ]
            .map(|(name, mine, edit)| (name.to_string(), mine, edit))
        );
    }

    #[test]
    fn the_volume_is_told_to_spotify_once_it_rests() {
        let now = Instant::now();
        let mut state = opened(now);
        state.volume(0.2, now);
        state.volume(0.5, now);
        state.tick(now);
        assert!(
            commands(&mut state)
                .iter()
                .all(|command| matches!(command, Command::Player(PlayerCommand::VolumePreview(_))))
        );
        state.tick(now + VOLUME_RESTS);
        assert!(matches!(
            commands(&mut state).as_slice(),
            [Command::Player(PlayerCommand::Volume(32768))]
        ));
        assert!(state.dirty.settings);
    }

    #[test]
    fn signing_out_leaves_nothing_of_the_account() {
        let now = Instant::now();
        let mut state = opened(now);
        state.settings.web_client_id = Some(ID.to_string());
        state.play_row("r0", now);
        state.sign_out();
        assert_eq!(state.session.status, Status::SignedOut);
        assert!(state.page.is_none() && state.player.song.is_none());
        assert!(state.sidebar().is_empty());
        assert_eq!(state.settings.web_client_id.as_deref(), Some(ID));
        assert!(
            commands(&mut state)
                .iter()
                .any(|command| matches!(command, Command::SignOut))
        );
    }
}
