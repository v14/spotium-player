//! Between the interface and the state: actions in, shared values out, and
//! the engine's news in between.

mod account;
mod local;
mod options;
mod pages;
mod themes;

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use fastframe_file::{Access, Writer};
use fastframe_power::{Event as PowerEvent, Power};
use spotium_engine::backend::Backend;
use spotium_engine::local_tags::ART_SCHEME;
use zgx_script::{Response, ScriptHost, Shared, Value};

use crate::host::options::{Desk, OptionKeys};
use crate::host::pages::PageKeys;
use crate::host::themes::{Dress, ThemeKeys};
use crate::media::{self, Media};
use crate::network::Line;
use crate::state::account::Key;
use crate::state::background;
use crate::state::many::{Act, Songs};
use crate::state::{Dirty, Out, Rows, State};
use crate::themes::Themes;
use crate::view::{self, RowsOut};
use crate::wake::Wake;

pub use options::Here;

struct Keys {
    session: Shared,
    playlists: Shared,
    page: Shared,
    rows: Shared,
    player: Shared,
    position: Shared,
    queue: Shared,
    notice: Shared,
    library: Shared,
    nav: Shared,
    home: Shared,
    search: Shared,
    artist: Shared,
    lyrics: Shared,
    devices: Shared,
    friends: Shared,
    chips: Shared,
    account: Vec<(Key, Shared)>,
    pages: PageKeys,
    online: Shared,
    duplicate: Shared,
    cover: Shared,
    holding: Shared,
    options: OptionKeys,
    themes: ThemeKeys,
    background: Shared,
}

type Pictures = Arc<Mutex<HashMap<String, Arc<[u8]>>>>;
type Change = Box<dyn FnOnce(&mut State, Instant)>;

pub struct App {
    state: RefCell<State>,
    backend: Rc<RefCell<Backend>>,
    keys: Keys,
    wake: Arc<Wake>,
    media: RefCell<Media>,
    /// Where the background's pictures are read and written.
    background: crate::background::Desk,
    desk: Desk,
    dress: Dress,
    writer: Writer,
    power: Power,
    line: Arc<Line>,
    /// Pictures of this Mac that the interface shows, by their address.
    pictures: Pictures,
    settings_file: PathBuf,
    history_file: PathBuf,
    /// Where the state files are.
    folder: PathBuf,
    stamp: Cell<u64>,
    /// What a shared value's own watchers asked for while it was written.
    waiting: RefCell<VecDeque<Change>>,
    busy: Cell<bool>,
}

fn string(arg: &Value, key: &str) -> String {
    match arg.field(key) {
        Some(Value::Str(text)) => text.to_string(),
        _ => String::new(),
    }
}

/// `None` when it was left out, which is not the same as empty.
fn said(arg: &Value, key: &str) -> Option<String> {
    match arg.field(key) {
        Some(Value::Str(text)) => Some(text.to_string()),
        _ => None,
    }
}

fn strings(arg: &Value, key: &str) -> Vec<String> {
    let Some(Value::List(items)) = arg.field(key) else {
        return Vec::new();
    };
    let text = |item: &Value| match item {
        Value::Str(text) => Some(text.to_string()),
        _ => None,
    };
    items.iter().filter_map(text).collect()
}

/// The songs or the album an action is about: one address, or a list.
fn addresses(arg: &Value) -> Vec<String> {
    let mut uris = strings(arg, "uris");
    if uris.is_empty() {
        uris.extend(said(arg, "uri"));
    }
    uris
}

/// What an action takes: rows of the open page by their ids, or songs.
fn songs(arg: &Value) -> Songs {
    match strings(arg, "ids") {
        rows if rows.is_empty() => Songs::Named(addresses(arg)),
        rows => Songs::Rows(rows),
    }
}

/// Rows of the open page: one, or a list.
fn rows(arg: &Value) -> Vec<String> {
    let mut rows = strings(arg, "ids");
    if rows.is_empty() {
        rows.extend(said(arg, "id"));
    }
    rows
}

fn number(arg: &Value, key: &str) -> f64 {
    arg.field(key).and_then(Value::as_f64).unwrap_or_default()
}

fn on(arg: &Value, key: &str) -> bool {
    arg.field(key).is_some_and(Value::truthy)
}

impl App {
    pub fn new(
        host: &ScriptHost,
        state: State,
        backend: Rc<RefCell<Backend>>,
        wake: Arc<Wake>,
        settings_file: PathBuf,
        history_file: PathBuf,
        here: Here,
    ) -> Rc<Self> {
        let nil = || Value::Nil;
        let none = || Value::List(Vec::new().into());
        let now = Instant::now();
        let keys = Keys {
            session: host.shared("session", view::session(&state)),
            playlists: host.shared("playlists", none()),
            page: host.shared("page", nil()),
            rows: host.shared("rows", none()),
            player: host.shared("player", nil()),
            position: host.shared("position", view::position(&state, 0, now)),
            queue: host.shared("queue", none()),
            notice: host.shared("notice", nil()),
            library: host.shared("library", nil()),
            nav: host.shared("nav", nil()),
            home: host.shared("home", nil()),
            search: host.shared("search", nil()),
            artist: host.shared("artist", nil()),
            lyrics: host.shared("lyrics", nil()),
            devices: host.shared("devices", nil()),
            friends: host.shared("friends", nil()),
            chips: host.shared("chips", nil()),
            account: Key::ALL
                .map(|key| (key, host.shared(key.name(), nil())))
                .into(),
            pages: PageKeys::new(host),
            online: host.shared("online", Value::Bool(state.online)),
            duplicate: host.shared("duplicate", nil()),
            holding: host.shared("holding", nil()),
            cover: host.shared("cover", nil()),
            options: OptionKeys::new(host, &state),
            themes: ThemeKeys::new(host, &state),
            background: host.shared("background", view::background(&state)),
        };
        let art = backend.borrow().art().clone();
        let media = Media::start(art.clone(), Arc::clone(&wake));
        let background = crate::background::Desk::start(&state.background, art, Arc::clone(&wake));
        let power = {
            let wake = Arc::clone(&wake);
            Power::spawn(move || wake.wake())
        };
        let dress = {
            let folder = state.themes.folder.clone();
            let themes = Themes::start(here.dirs.themes_dir(), folder, Arc::clone(&wake));
            Dress::new(here.wear, themes)
        };
        let app = Rc::new(Self {
            state: RefCell::new(state),
            backend,
            keys,
            wake,
            media: RefCell::new(media),
            folder: here.dirs.state.clone(),
            desk: Desk::new(here.dirs, here.tap, here.mac, here.waker),
            dress,
            background,
            writer: Writer::new(),
            power,
            line: Arc::default(),
            pictures: Pictures::default(),
            settings_file,
            history_file,
            stamp: Cell::new(0),
            waiting: RefCell::default(),
            busy: Cell::new(false),
        });
        app.answer(host);
        app
    }

    /// Changes the state and shows and sends what came of it. Anything the
    /// interface asks for while it is told waits until it has been.
    fn change(&self, change: impl FnOnce(&mut State, Instant) + 'static) {
        self.waiting.borrow_mut().push_back(Box::new(change));
        if self.busy.replace(true) {
            return;
        }
        loop {
            // Apart, or the queue would stay borrowed while the change runs.
            let next = self.waiting.borrow_mut().pop_front();
            let Some(change) = next else { break };
            let now = Instant::now();
            change(&mut self.state.borrow_mut(), now);
            self.flush(now);
        }
        self.busy.set(false);
        // Its next deadline may be another one now.
        self.wake.wake();
    }

    fn flush(&self, now: Instant) {
        let mut state = self.state.borrow_mut();
        state.after(now);
        state.background_follows();
        let dirty = std::mem::take(&mut state.dirty);
        let out = std::mem::take(&mut state.out);
        if dirty.history || state.history.needs_save() {
            state.history.save(&self.writer, &self.history_file);
        }
        if dirty.pages.kept
            && let Some(text) = state.pages.kept.encode()
        {
            self.writer.write(&state.pages.file, text, Access::Private);
        }
        if dirty.player || dirty.position || dirty.queue || dirty.nav {
            state.place_moved(now);
        }
        drop(state);
        for out in out {
            match out {
                Out::Command(command) => self.backend.borrow().send(*command),
                Out::Copy(text) => copy(text),
                Out::Browse(url) => pages::browse(url),
                Out::Write(name, text) => self.write(name, text),
                Out::ChooseCover { id, request, path } => {
                    let backend = self.backend.borrow();
                    match path {
                        Some(path) => backend.playlist_cover_from(id, request, path.into()),
                        None => backend.choose_playlist_cover(id, request),
                    }
                }
                Out::Picture(address, picture) => {
                    let mut pictures = self.pictures.lock().unwrap_or_else(PoisonError::into_inner);
                    pictures.insert(address, picture);
                }
                Out::Restart(playing) => self.restart(playing),
                Out::ChooseFolder => self.backend.borrow().choose_local_files_folder(),
                Out::Mac(order) => self.order(order),
                Out::Themes(ask) => self.dress.themes.ask(ask),
                Out::Background(job) => self.background.ask(job),
            }
        }
        if dirty.settings {
            self.save();
        }
        {
            let state = self.state.borrow();
            let mut media = self.media.borrow_mut();
            media.show(&state, now);
            if dirty.position {
                media.moved(&state, now);
            }
            self.desk.show(&state);
            self.dress.show(&state);
        }
        self.show(&dirty, now);
    }

    /// Every value is made before the first is written: a write runs
    /// whatever watches it.
    fn show(&self, dirty: &Dirty, now: Instant) {
        let state = self.state.borrow();
        let session = dirty.session.then(|| view::session(&state));
        let playlists = dirty.playlists.then(|| view::playlists(&state));
        let page = dirty.page.then(|| view::page(&state));
        let rows = (dirty.rows != Rows::Same)
            .then(|| view::rows(&state, &dirty.rows, jiff::Timestamp::now()));
        let player = dirty.player.then(|| view::player(&state));
        let position = dirty.position.then(|| {
            self.stamp.set(self.stamp.get() + 1);
            view::position(&state, self.stamp.get(), now)
        });
        let queue = dirty.queue.then(|| view::queue(&state));
        let notice = dirty.notice.then(|| view::notice(&state));
        let library = dirty.library.then(|| view::library(&state));
        let nav = dirty.nav.then(|| view::nav(&state));
        let home = dirty.home.then(|| view::home(&state));
        let search = dirty.search.then(|| view::search(&state));
        let artist = dirty.artist.then(|| view::artist(&state));
        let lyrics = dirty.lyrics.then(|| view::lyrics(&state));
        let devices = dirty.devices.then(|| view::devices(&state));
        let friends = dirty.friends.then(|| view::friends(&state));
        let chips = dirty.chips.then(|| view::chips(&state));
        let mut account = dirty.account.clone();
        if dirty.player || dirty.page || dirty.pages.place {
            account.insert(Key::Shuffling);
        }
        let account: Vec<(Key, Value)> = account
            .into_iter()
            .map(|key| (key, view::account::value(&state, key)))
            .collect();
        let pages = self.keys.pages.values(&state, dirty);
        let online = dirty.online.then(|| Value::Bool(state.online));
        let duplicate = dirty.duplicate.then(|| view::duplicate(&state));
        let holding = dirty.holding.then(|| view::holding(&state));
        let cover = dirty.cover.then(|| view::cover(&state));
        let options = &self.keys.options;
        let options = options.values(&state, dirty, &self.stamp, now);
        let themes = self.keys.themes.values(&state, dirty);
        let background = dirty.background.then(|| view::background(&state));
        drop(state);

        let keys = &self.keys;
        match rows {
            Some(RowsOut::All(rows)) => {
                keys.rows.set(rows);
            }
            Some(RowsOut::Some(rows)) if !rows.is_empty() => {
                if let Err(error) = keys.rows.upsert("id", rows) {
                    log::error!("the songs could not be shown: {error}");
                }
            }
            _ => {}
        }
        for (key, value) in [
            (&keys.session, session),
            (&keys.playlists, playlists),
            (&keys.page, page),
            (&keys.player, player),
            (&keys.position, position),
            (&keys.queue, queue),
            (&keys.notice, notice),
            (&keys.library, library),
            (&keys.nav, nav),
            (&keys.home, home),
            (&keys.search, search),
            (&keys.artist, artist),
            (&keys.lyrics, lyrics),
            (&keys.devices, devices),
            (&keys.friends, friends),
            (&keys.chips, chips),
            (&keys.online, online),
            (&keys.duplicate, duplicate),
            (&keys.holding, holding),
            (&keys.cover, cover),
            (&keys.background, background),
        ] {
            if let Some(value) = value {
                key.set(value);
            }
        }
        for (key, value) in account {
            if let Some((_, shared)) = keys.account.iter().find(|(known, _)| *known == key) {
                shared.set(value);
            }
        }
        for (key, value) in pages {
            key.set(value);
        }
        for (key, value) in options.into_iter().chain(themes) {
            key.set(value);
        }
    }

    /// Leaves a file of the state folder to the writer.
    fn write(&self, name: &str, text: String) {
        self.writer
            .write(&self.folder.join(name), text, Access::Default);
    }

    /// Encodes the settings here and leaves the disk to the writer.
    fn save(&self) {
        let state = self.state.borrow();
        if state.settings.proxy_password_legacy {
            // The engine has yet to bring the password somewhere safe, and
            // until then the file is the only place it is in.
            return;
        }
        if let Some(text) = state.settings.encode() {
            self.writer
                .write(&self.settings_file, text, Access::Default);
        }
    }

    /// The window is closing: what is still to be written is, now.
    pub fn close(&self) {
        self.keep_all();
    }

    /// Whether the window can be seen.
    pub fn window_shown(&self, on: bool) {
        self.change(move |state, now| state.window_shown(on, now));
    }

    /// The network, and the Mac going to sleep or shutting down.
    fn follow_power(&self) {
        let online = self.power.conditions().online;
        // Elsewhere a network the system does not manage reads as none.
        if cfg!(target_os = "macos") && online != self.line.is_on() {
            self.line.set(online);
            self.backend.borrow().network_status(online);
        }
        for event in self.power.events() {
            if let PowerEvent::Suspending(ack) | PowerEvent::EndingSession(ack) = event {
                self.keep_all();
                ack.done();
            }
        }
    }

    fn keep_all(&self) {
        self.save();
        let mut state = self.state.borrow_mut();
        state.history.save(&self.writer, &self.history_file);
        state.keep_place(Instant::now());
        for out in std::mem::take(&mut state.out) {
            if let Out::Write(name, text) = out {
                self.write(name, text);
            }
        }
        drop(state);
        if !self.dress.themes.flush(Duration::from_secs(2)) {
            log::warn!("a theme was not written in time");
        }
        if !self.writer.flush(Duration::from_secs(2)) {
            log::warn!("the settings were not written in time");
        }
        self.background.close();
    }

    /// Brings the engine's news in, for as long as the window is open.
    pub async fn follow(self: Rc<Self>) {
        loop {
            self.follow_power();
            let events = self.backend.borrow().poll();
            let commands = self.media.borrow().commands();
            let news = self.desk.mac.borrow().news();
            let themes = self.dress.themes.news();
            let pictures = self.background.answers();
            let due = {
                let state = self.state.borrow();
                state.deadline().is_some_and(|at| at <= Instant::now())
            };
            let quiet = events.is_empty()
                && commands.is_empty()
                && news.is_empty()
                && themes.is_empty()
                && pictures.is_empty();
            if !quiet || due {
                self.change(move |state, now| {
                    for event in events {
                        state.event(event, now);
                    }
                    for command in commands {
                        media::obey(state, command, now);
                    }
                    for news in news {
                        state.mac(news, now);
                    }
                    for news in themes {
                        state.themes_news(news, now);
                    }
                    for picture in pictures {
                        state.background_answer(picture);
                    }
                    state.tick(now);
                });
            }
            self.measure();
            // Its cover may have come since.
            self.media
                .borrow_mut()
                .show(&self.state.borrow(), Instant::now());
            let until = self.state.borrow().deadline();
            self.wake.wait(until).await;
        }
    }

    fn answer(self: &Rc<Self>, host: &ScriptHost) {
        let on_action = |name: &str, act: fn(&mut State, Value, Instant)| {
            let app = Rc::downgrade(self);
            host.action(name, move |arg| {
                if let Some(app) = app.upgrade() {
                    app.change(move |state, now| act(state, arg, now));
                }
            });
        };
        on_action("sign_in", |state, arg, _| {
            state.sign_in(&string(&arg, "client_id"));
        });
        on_action("cancel_sign_in", |state, _, _| state.cancel_sign_in());
        on_action("sign_out", |state, _, _| state.sign_out());
        on_action("open", |state, arg, now| {
            state.open(&string(&arg, "uri"), now);
        });
        on_action("retry_page", |state, _, now| state.retry_page(now));
        on_action("refresh_page", |state, _, now| state.refresh(now));
        on_action("rows_shown", |state, arg, _| {
            let (first, last) = (number(&arg, "first"), number(&arg, "last"));
            state.rows_shown(first.max(0.0) as usize, last.max(0.0) as usize);
        });
        on_action("play_row", |state, arg, now| {
            state.play_row(&string(&arg, "id"), now);
        });
        on_action("play_page", |state, arg, now| {
            let shuffle = arg.field("shuffle").map(Value::truthy);
            state.play_page(shuffle, now);
        });
        on_action("toggle", |state, _, now| state.toggle(now));
        on_action("next", |state, _, now| state.next(now));
        on_action("dj_next", |state, _, now| state.dj_next(now));
        on_action("previous", |state, _, now| state.previous(now));
        on_action("seek", |state, arg, now| {
            state.seek(number(&arg, "ms").max(0.0) as u32, now);
        });
        on_action("volume", |state, arg, now| {
            state.volume(number(&arg, "value"), now);
        });
        on_action("shuffle", |state, arg, now| {
            state.shuffle(on(&arg, "on"), now);
        });
        on_action("shuffle_step", |state, arg, now| {
            state.shuffle_step(said(&arg, "uri").as_deref(), now);
        });
        on_action("repeat", |state, arg, now| {
            state.repeat(&string(&arg, "mode"), now);
        });
        on_action("like", |state, arg, now| {
            state.with_songs(songs(&arg), Act::Like(on(&arg, "on")), now);
        });
        on_action("play_songs", |state, arg, now| {
            state.with_songs(songs(&arg), Act::Play, now);
        });
        on_action("save_page", |state, arg, now| {
            state.save_page(&string(&arg, "uri"), on(&arg, "on"), now);
        });
        on_action("queue_add", |state, arg, now| {
            state.with_songs(songs(&arg), Act::Queue { next: false }, now);
        });
        on_action("queue_next", |state, arg, now| {
            state.with_songs(songs(&arg), Act::Queue { next: true }, now);
        });
        on_action("queue_save", |state, arg, now| {
            state.queue_save(&string(&arg, "name"), now);
        });
        on_action("queue_play", |state, arg, now| {
            state.queue_play(&string(&arg, "id"), now);
        });
        on_action("queue_remove", |state, arg, now| {
            state.queue_remove(&string(&arg, "id"), now);
        });
        on_action("queue_clear", |state, _, now| state.queue_clear(now));
        on_action("queue_move", |state, arg, now| {
            state.queue_move(&string(&arg, "id"), said(&arg, "before").as_deref(), now);
        });
        on_action("lyrics_retry", |state, _, _| state.lyrics_again());
        on_action("lyrics_shown", |state, arg, _| {
            state.lyrics_shown(on(&arg, "on"))
        });
        on_action("devices_shown", |state, arg, now| {
            state.devices_shown(on(&arg, "on"), now);
        });
        on_action("friends_shown", |state, arg, now| {
            state.friends_shown(on(&arg, "on"), now);
        });
        on_action("use_device", |state, arg, now| {
            state.use_device(&string(&arg, "id"), now);
        });
        on_action("playlist_new", |state, arg, _| {
            let (name, uris) = (string(&arg, "name"), strings(&arg, "uris"));
            state.playlist_new(&name, &uris, on(&arg, "public"));
        });
        on_action("playlist_edit", |state, arg, now| {
            let (name, about) = (said(&arg, "name"), said(&arg, "description"));
            let public = match arg.field("public") {
                Some(Value::Bool(public)) => Some(*public),
                _ => None,
            };
            let uri = string(&arg, "uri");
            state.playlist_edit(&uri, name.as_deref(), about.as_deref(), public, now);
        });
        on_action("playlist_add", |state, arg, now| {
            let mut playlists = strings(&arg, "playlists");
            if playlists.is_empty() {
                playlists.extend(said(&arg, "uri"));
            }
            let picked = match strings(&arg, "ids") {
                rows if rows.is_empty() => Songs::Named(strings(&arg, "uris")),
                rows => Songs::Rows(rows),
            };
            let before = said(&arg, "before");
            state.with_songs(picked, Act::Add { playlists, before }, now);
        });
        on_action("add_shown", |state, arg, now| match songs(&arg) {
            Songs::Named(uris) if uris.is_empty() => state.hold_nothing(),
            picked => state.with_songs(picked, Act::Hold, now),
        });
        on_action("song_hide", |state, arg, _| {
            state.song_hide(&string(&arg, "uri"), on(&arg, "on"));
        });
        on_action("cover_choose", |state, arg, _| {
            state.cover_choose(&string(&arg, "uri"), said(&arg, "path"));
        });
        on_action("cover_save", |state, _, _| state.cover_save());
        on_action("cover_drop", |state, _, _| state.cover_drop());
        on_action("duplicate_answer", |state, arg, _| {
            state.duplicate_answer(&string(&arg, "add"));
        });
        on_action("playlist_remove", |state, arg, now| {
            state.with_songs(Songs::Rows(rows(&arg)), Act::Remove, now);
        });
        on_action("playlist_move", |state, arg, _| {
            state.playlist_move(&rows(&arg), said(&arg, "before").as_deref());
        });
        on_action("playlist_delete", |state, arg, now| {
            state.playlist_delete(&string(&arg, "uri"), now);
        });
        on_action("go", |state, arg, now| {
            state.go(number(&arg, "by") as i32, now);
        });
        on_action("library_shown", |state, arg, now| {
            state.library_shown(&string(&arg, "kind"), now);
        });
        on_action("home_shown", |state, _, now| state.home_shown(now));
        on_action("search", |state, arg, now| {
            state.search(&string(&arg, "text"), now);
        });
        on_action("play_uri", |state, arg, now| {
            state.play_uri(&string(&arg, "uri"), now);
        });
        on_action("play_song", |state, arg, now| {
            state.play_song(&string(&arg, "uri"), now);
        });
        on_action("radio", |state, arg, _| state.radio(&string(&arg, "uri")));
        on_action("follow", |state, arg, _| {
            state.follow(&string(&arg, "uri"), on(&arg, "on"));
        });
        on_action("chip", |state, arg, _| state.chip(&string(&arg, "id")));
        on_action("filter", |state, arg, _| {
            state.filter(&string(&arg, "text"));
        });
        on_action("sort", |state, arg, _| {
            state.sort(&string(&arg, "by"), on(&arg, "descending"));
        });
        on_action("copy_link", |state, arg, _| {
            state.copy_link(&string(&arg, "uri"));
        });
        for (name, act) in account::ACTIONS
            .iter()
            .chain(options::ACTIONS)
            .chain(themes::ACTIONS)
            .chain(local::ACTIONS)
        {
            on_action(name, *act);
        }

        pages::answer(&on_action);

        on_action("background_set", |state, arg, _| {
            state.background_set(background::Change {
                kind: said(&arg, "kind"),
                place: said(&arg, "where"),
                effect: said(&arg, "effect"),
                dim: arg.field("dim").and_then(Value::as_f64),
                blur: arg.field("blur").and_then(Value::as_f64),
            });
        });
        on_action("background_place", |state, arg, _| {
            let (x, y) = (number(&arg, "x"), number(&arg, "y"));
            state.background_place(x, y, number(&arg, "zoom"));
        });
        on_action("background_keep", |state, arg, _| {
            state.background_keep(string(&arg, "path").into());
        });
        on_action("background_remove", |state, _, _| state.background_remove());
        on_action("background_failed", |state, arg, _| {
            state.background_failed(&string(&arg, "id"));
        });

        // Pictures, from the engine's cache on disk or from Spotify.
        let art = self.backend.borrow().art().clone();
        let (wake, line) = (Arc::clone(&self.wake), Arc::clone(&self.line));
        let pictures = Arc::clone(&self.pictures);
        host.fetcher(move |request| {
            let own = {
                let pictures = pictures.lock().unwrap_or_else(PoisonError::into_inner);
                pictures.get(&request.url).cloned()
            };
            let (art, wake, line) = (art.clone(), Arc::clone(&wake), Arc::clone(&line));
            async move {
                if let Some(picture) = own {
                    return Ok(Response {
                        status: 200,
                        body: picture.to_vec(),
                        ..Response::default()
                    });
                }
                // The picture inside a song on this Mac.
                if request.url.starts_with(ART_SCHEME) {
                    let bytes = art.fetch(&request.url).await?;
                    wake.wake();
                    return Ok(Response {
                        status: 200,
                        body: bytes.to_vec(),
                        ..Response::default()
                    });
                }
                if !request.url.starts_with("https://") {
                    return Err("only pictures from Spotify are loaded".to_string());
                }
                let bytes = line.twice(|| art.fetch(&request.url)).await?;
                wake.wake();
                Ok(Response {
                    status: 200,
                    body: bytes.to_vec(),
                    ..Response::default()
                })
            }
        });
    }
}

/// Puts text on the clipboard, away from the interface's thread.
fn copy(text: String) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let program = if cfg!(target_os = "macos") {
        "/usr/bin/pbcopy"
    } else if cfg!(windows) {
        "clip"
    } else {
        "wl-copy"
    };
    let spawned = std::thread::Builder::new()
        .name("spotium-copy".to_string())
        .spawn(move || {
            let copied = Command::new(program)
                .stdin(Stdio::piped())
                .spawn()
                .and_then(|mut child| {
                    if let Some(mut stdin) = child.stdin.take() {
                        stdin.write_all(text.as_bytes())?;
                    }
                    child.wait()
                });
            if let Err(error) = copied {
                log::warn!("a link could not be copied: {error}");
            }
        });
    if let Err(error) = spawned {
        log::warn!("a link could not be copied: {error}");
    }
}
