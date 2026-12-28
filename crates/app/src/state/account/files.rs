//! Local files, as `docs/bridge/local.md` has them: the songs in the folder
//! on this Mac, and the files the listener imported to their account.

use std::path::{Path, PathBuf};

use spotium_engine::account::{
    Allowance, Failure, Imported, MOST_DESCRIPTION, MOST_TITLE, Progress, Readiness, Upload,
};
use spotium_engine::local_files::{Draft, Found, is_sound, key};

use super::*;

#[cfg(test)]
mod tests;

/// Files that can be picked at once, as in Spotify's own app.
const MOST_PICKED: usize = 10;
/// The folder is looked through again while its page is open.
const LOOKS_AGAIN: Duration = Duration::from_secs(60);
/// And not more often than this when the window comes and goes.
const LOOKED: Duration = Duration::from_secs(10);
const DRAWS: Duration = Duration::from_millis(300);
/// A link is good for a week. A day less, and it is worth sending.
const GOOD_FOR: Duration = Duration::from_secs(6 * 24 * 60 * 60);
const NOT_YET: &str = "Spotify doesn't offer importing files to this account yet";
pub(in crate::state) const ONLY_HERE: &str = "This file is only on this Mac";

/// What the page shows of the two kinds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Only {
    #[default]
    All,
    Account,
    Mac,
}

impl Only {
    pub fn name(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Account => "account",
            Self::Mac => "mac",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Waiting,
    Sending,
    /// Spotify has it, and works on it since then.
    Processing {
        episode: String,
        since: Instant,
        ask_at: Option<Instant>,
    },
    Failed {
        episode: Option<String>,
        error: String,
        again: bool,
    },
}

/// A file on its way.
struct Import {
    id: u64,
    upload: Upload,
    step: Step,
    drawn: f32,
}

struct Picked {
    /// Those that are still being read.
    reading: HashSet<PathBuf>,
    files: Vec<(u64, Draft)>,
    unfit: usize,
    known: usize,
    many: bool,
}

struct People {
    /// The row that was pressed, and the episode it is.
    uri: String,
    episode: String,
    name: String,
    loading: bool,
    error: Option<&'static str>,
    most: Option<u32>,
    names: Vec<String>,
    leaving: HashSet<String>,
}

#[derive(Default)]
pub(in crate::state) struct Files {
    /// The songs of the folder by their address, as rows, and their files.
    here: HashMap<String, Song>,
    paths: HashMap<String, PathBuf>,
    /// The addresses, the newest first.
    order: Vec<String>,
    skipped: usize,
    /// The folder all this is about.
    folder: Option<String>,
    looking: bool,
    looked_at: Option<Instant>,
    look_at: Option<Instant>,
    /// Songs the player does not know of: it looks through the folder only
    /// when it starts.
    fresh: HashSet<String>,

    allowance: Option<Allowance>,
    refused: Option<&'static str>,
    imported: Vec<Imported>,
    listed: bool,
    /// What is being removed, and until when a list may still have it.
    removed: HashMap<String, Option<Instant>>,
    /// The episode a song of the folder is in the account.
    pairs: HashMap<String, String>,
    /// The addresses of everything in the account.
    accounted: HashSet<String>,
    only: Only,

    importing: Vec<Import>,
    picked: Option<Picked>,
    next: u64,
    draw_at: Option<Instant>,
    links: HashMap<String, (String, Instant)>,
    linking: HashSet<String>,
    people: Option<People>,
}

pub struct ImportView<'a> {
    pub id: u64,
    pub title: &'a str,
    pub status: &'static str,
    pub share: f32,
    pub error: Option<&'a str>,
    pub again: bool,
}

pub struct PickedView<'a> {
    pub reading: bool,
    pub files: &'a [(u64, Draft)],
    pub left_out: Option<String>,
    pub left_ms: u64,
}

pub struct PersonView {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
    pub pending: bool,
}

pub struct PeopleView<'a> {
    pub uri: &'a str,
    pub name: &'a str,
    pub loading: bool,
    pub error: Option<&'a str>,
    pub most: Option<u32>,
    pub items: Vec<PersonView>,
}

pub struct FilesView<'a> {
    pub folder: Option<&'a str>,
    pub reading: bool,
    pub here: bool,
    pub files: usize,
    pub imported: usize,
    pub skipped: usize,
    pub only: Only,
    /// Used and in all, in whole hours.
    pub hours: Option<(u64, u64)>,
    pub refused: Option<&'a str>,
    pub importing: Vec<ImportView<'a>>,
    pub picked: Option<PickedView<'a>>,
    pub people: Option<PeopleView<'a>>,
}

/// What the listener wrote about a file to import.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub id: String,
    pub title: String,
    pub description: String,
    pub explicit: bool,
}

fn date(ms: i64) -> Option<String> {
    let at = jiff::Timestamp::from_millisecond(ms).ok()?;
    (ms > 0).then(|| at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
}

fn some(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_string())
}

fn file_row(file: &spotium_engine::local_files::Song) -> Song {
    Song {
        uri: file.uri.clone(),
        name: file.title.clone(),
        artists: file.artists.clone(),
        first_artist: some(&file.artists),
        album: file.album.clone(),
        image: file.image.clone(),
        large_image: file.image.clone(),
        duration_ms: file.duration_ms,
        added_at: date(file.added_ms),
        playable: true,
        ..Song::default()
    }
}

fn imported_row(file: &Imported) -> Song {
    Song {
        uri: file.uri.clone(),
        name: file.title.clone(),
        artists: file.artists.clone(),
        first_artist: some(&file.artists),
        album: file.album.clone(),
        image: file.image.clone(),
        large_image: file.image.clone(),
        duration_ms: file.duration_ms,
        added_at: date(file.added_ms),
        playable: file.playable,
        ..Song::default()
    }
}

/// The most of `text` that Spotify takes.
fn cut(text: &str, most: usize) -> String {
    text.trim().chars().take(most).collect()
}

/// When to ask next whether a file is ready, as Spotify's own app does.
fn patience(waited: Duration) -> Option<Duration> {
    let minutes = |minutes: u64| Duration::from_secs(minutes * 60);
    Some(match waited {
        waited if waited < Duration::from_secs(90) => Duration::from_secs(10),
        waited if waited < minutes(5) => Duration::from_secs(30),
        waited if waited < minutes(180) => minutes(5),
        _ => return None,
    })
}

/// Why a file was not taken, whether trying again can help, and whether the
/// next one would meet the same.
fn why(problem: &Problem) -> (&'static str, bool, bool) {
    match (problem.reason.as_deref(), problem.status) {
        (Some("quota"), _) => ("There are not enough hours left for it", false, true),
        (Some("capacity"), _) => ("Spotify takes no more files right now", true, true),
        (Some("rate_limit"), _) | (_, Some(429)) => ("Too many at once. Wait a while", true, true),
        (_, Some(401 | 403 | 404 | 451)) => (NOT_YET, false, true),
        (_, Some(400 | 413 | 415 | 422)) => ("Spotify doesn't take this file", false, false),
        _ => ("It could not be sent", true, false),
    }
}

impl Files {
    /// What stays when the listener signs out: the folder is the Mac's.
    pub(in crate::state) fn forgotten(&mut self) -> Self {
        for import in &self.importing {
            import.upload.progress.stop();
        }
        let old = std::mem::take(self);
        Self {
            here: old.here,
            paths: old.paths,
            order: old.order,
            skipped: old.skipped,
            folder: old.folder,
            looking: old.looking,
            looked_at: old.looked_at,
            fresh: old.fresh,
            next: old.next,
            ..Self::default()
        }
    }

    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn account(&self) -> impl Iterator<Item = &Imported> {
        let removed = |file: &&Imported| !self.removed.contains_key(&file.uri);
        self.imported.iter().filter(removed)
    }

    /// Finds out again which songs are both here and in the account.
    fn pair(&mut self) {
        let mut account = HashMap::new();
        self.accounted = self.account().map(|file| file.uri.clone()).collect();
        for file in self.account() {
            if let Some(local) = &file.local {
                account.insert(key(local), file.uri.clone());
            }
        }
        let mine = self.order.iter();
        self.pairs = mine
            .filter_map(|uri| Some((uri.clone(), account.remove(&key(uri))?)))
            .collect();
    }

    /// Every file once, those of the Mac first.
    fn rows(&self) -> Vec<Song> {
        let both: HashMap<&str, &str> = self
            .pairs
            .iter()
            .map(|(local, episode)| (episode.as_str(), local.as_str()))
            .collect();
        let mut covers: HashMap<&str, &Imported> = HashMap::new();
        let mut rest = Vec::new();
        let failed: HashSet<&str> = self
            .importing
            .iter()
            .filter_map(|one| match &one.step {
                Step::Failed { episode, .. } => episode.as_deref(),
                _ => None,
            })
            .collect();
        // A failed one has its line, with what to do about it.
        let account = self.account();
        for file in account.filter(|file| !failed.contains(file.uri.as_str())) {
            match both.get(file.uri.as_str()) {
                Some(local) => {
                    covers.insert(local, file);
                }
                None => rest.push(imported_row(file)),
            }
        }
        let mine = self.order.iter().filter_map(|uri| {
            let mut song = self.here.get(uri)?.clone();
            if song.image.is_none()
                && let Some(file) = covers.get(uri.as_str())
            {
                song.image.clone_from(&file.image);
                song.large_image.clone_from(&file.image);
            }
            Some(song)
        });
        mine.chain(rest).collect()
    }

    /// The addresses of the rows that show, unless all do.
    fn shown(&self) -> Option<HashSet<String>> {
        match self.only {
            Only::All => None,
            Only::Mac => Some(self.order.iter().cloned().collect()),
            Only::Account => {
                let all = self.account().map(|file| file.uri.clone());
                Some(all.chain(self.pairs.keys().cloned()).collect())
            }
        }
    }

    /// The files on their way. One Spotify works on has a row of its own once
    /// it is on the list.
    fn lines(&self) -> impl Iterator<Item = &Import> {
        self.importing.iter().filter(|one| match &one.step {
            Step::Processing { episode, .. } => !self.accounted.contains(episode),
            _ => true,
        })
    }

    fn left_ms(&self) -> u64 {
        let left = self.allowance.map_or(0, |allowance| allowance.left_ms);
        let sent = self
            .importing
            .iter()
            .filter(|one| matches!(one.step, Step::Waiting | Step::Sending))
            .map(|one| one.upload.duration_ms)
            .sum();
        left.saturating_sub(sent)
    }

    fn at(&self, id: &str) -> Option<usize> {
        let id: u64 = id.parse().ok()?;
        self.importing.iter().position(|one| one.id == id)
    }

    fn deadline(&self) -> Option<Instant> {
        let asks = self.importing.iter().filter_map(|one| match &one.step {
            Step::Processing { ask_at, .. } => *ask_at,
            _ => None,
        });
        asks.chain(self.look_at).chain(self.draw_at).min()
    }
}

impl State {
    pub fn files(&self) -> FilesView<'_> {
        let files = &self.account.files;
        let imported = files.account().count();
        let hour = 3_600_000.0;
        FilesView {
            folder: self.settings.local_files_folder.as_deref(),
            reading: self.files_reading(),
            here: !files.order.is_empty() || imported > 0 || !files.importing.is_empty(),
            files: files.order.len(),
            imported,
            skipped: files.skipped,
            only: files.only,
            hours: files.allowance.map(|allowance| {
                let used = allowance.total_ms.saturating_sub(allowance.left_ms);
                let total = (allowance.total_ms as f64 / hour).round().max(1.0);
                ((used as f64 / hour).round() as u64, total as u64)
            }),
            refused: files.refused,
            importing: files.lines().map(Import::view).collect(),
            picked: files.picked.as_ref().map(|picked| PickedView {
                reading: !picked.reading.is_empty(),
                files: &picked.files,
                left_out: picked.left_out(),
                left_ms: files.left_ms(),
            }),
            people: files.people.as_ref().map(|people| PeopleView {
                uri: &people.uri,
                name: &people.name,
                loading: people.loading,
                error: people.error,
                most: people.most,
                items: self.shared_with(people),
            }),
        }
    }

    fn shared_with(&self, people: &People) -> Vec<PersonView> {
        let names = people.names.iter().map(|id| {
            let (name, image) = self.person(id).unwrap_or_else(|| (id.clone(), None));
            PersonView {
                id: id.clone(),
                name,
                image,
                pending: people.leaving.contains(id),
            }
        });
        names.collect()
    }

    fn files_reading(&self) -> bool {
        let files = &self.account.files;
        files.looking && files.folder != self.settings.local_files_folder
            || !files.listed && (self.is_asked(&Ask::Files) || self.is_asked(&Ask::Allowance))
    }

    /// Whether a row is a file on this Mac, and whether it is in the account.
    pub fn file_places(&self, uri: &str) -> (bool, bool) {
        let files = &self.account.files;
        let mac = files.here.contains_key(uri);
        (mac, self.file_episode(uri).is_some())
    }

    /// The episode a file is in the account.
    pub(in crate::state) fn file_episode(&self, uri: &str) -> Option<&str> {
        let files = &self.account.files;
        if is_file(uri) {
            return files.pairs.get(uri).map(String::as_str);
        }
        files.accounted.get(uri).map(String::as_str)
    }

    pub(in crate::state) fn file_song(&self, uri: &str) -> Option<Song> {
        let files = &self.account.files;
        files.here.get(uri).cloned().or_else(|| {
            let mut all = files.account();
            all.find(|file| file.uri == uri).map(imported_row)
        })
    }

    pub(in crate::state) fn file_path(&self, uri: &str) -> Option<&PathBuf> {
        self.account.files.paths.get(uri)
    }

    /// Whether another device plays, which cannot have this file.
    pub(in crate::state) fn is_only_here(&self, uri: &str) -> bool {
        is_file(uri) && self.away() && self.file_episode(uri).is_none()
    }

    /// Says why a song does not play when it is pressed, if it does not.
    pub(in crate::state) fn cannot_play(&mut self, song: &Song) -> bool {
        let text = if self.is_only_here(&song.uri) {
            ONLY_HERE
        } else if song.playable {
            return false;
        } else if self.file_places(&song.uri).1 {
            "Spotify is still working on this file"
        } else if is_file(&song.uri) {
            "This file isn't in your folder of local files"
        } else {
            "Spotify can't play this song here"
        };
        self.say(text, true);
        true
    }

    /// Another device gets the episode for a file on this Mac.
    pub(in crate::state) fn for_another_device(&self, command: &mut PlayerCommand) {
        match command {
            PlayerCommand::Load(load) => {
                // A playlist has the file by its own address, which no
                // request takes. Its row does as well.
                if load.offset_uri.as_deref().is_some_and(is_file) && load.offset_index.is_some() {
                    load.offset_uri = None;
                }
                self.address_elsewhere(&mut load.uris);
            }
            PlayerCommand::AddToQueue(uri) => self.address_elsewhere(std::slice::from_mut(uri)),
            _ => {}
        }
    }

    pub(in crate::state) fn address_elsewhere(&self, uris: &mut [String]) {
        for uri in uris {
            if is_file(uri)
                && let Some(episode) = self.file_episode(uri)
            {
                *uri = episode.to_string();
            }
        }
    }

    /// Whether the player here has to start again before it can find these.
    pub(in crate::state) fn is_fresh<'a>(
        &self,
        uris: impl IntoIterator<Item = &'a String>,
    ) -> bool {
        let fresh = &self.account.files.fresh;
        self.engine_ready
            && !fresh.is_empty()
            && !self.away()
            && uris.into_iter().any(|uri| fresh.contains(uri))
    }

    pub(in crate::state) fn player_looked(&mut self) {
        self.account.files.fresh.clear();
    }

    // The folder

    /// Looks through the folder, unless that is being done.
    pub(in crate::state) fn look_for_files(&mut self, now: Instant) {
        let open = self.page.as_ref().is_some_and(|page| page.uri == LOCAL);
        let files = &mut self.account.files;
        let Some(folder) = &self.settings.local_files_folder else {
            files.look_at = None;
            if files.folder.is_some() || !files.order.is_empty() {
                files.folder = None;
                files.here.clear();
                files.paths.clear();
                files.order.clear();
                files.fresh.clear();
                files.skipped = 0;
                self.files_changed();
            }
            return;
        };
        files.look_at = open.then_some(now + LOOKS_AGAIN);
        if std::mem::replace(&mut files.looking, true) {
            return;
        }
        files.looked_at = Some(now);
        let folder = PathBuf::from(folder);
        self.command(Command::ScanLocalFiles(folder));
        self.redraw(Key::Local);
    }

    /// The folder of an earlier run is read once.
    pub(in crate::state) fn know_folder(&mut self, now: Instant) {
        if self.account.files.looked_at.is_none() {
            self.look_for_files(now);
        }
    }

    pub(in crate::state) fn files_seen(&mut self, now: Instant) {
        let looked = self.account.files.looked_at;
        if looked.is_none_or(|at| now.saturating_duration_since(at) >= LOOKED) {
            self.look_for_files(now);
        }
    }

    pub(in crate::state) fn files_found(&mut self, folder: &Path, found: &Found, now: Instant) {
        let folder = folder.to_string_lossy().into_owned();
        let files = &mut self.account.files;
        if found.whole {
            files.looking = false;
        }
        if self.settings.local_files_folder.as_ref() != Some(&folder) {
            if found.whole {
                self.look_for_files(now);
            }
            return;
        }
        if files.folder.as_ref() == Some(&folder) {
            let new = found.songs.iter().map(|song| &song.uri);
            let new = new.filter(|uri| !files.here.contains_key(*uri));
            files.fresh.extend(new.cloned());
        } else {
            // The player starts again for another folder.
            files.fresh.clear();
        }
        files.folder = Some(folder);
        files.skipped = found.skipped;
        files.order = found.songs.iter().map(|song| song.uri.clone()).collect();
        files.paths = found
            .songs
            .iter()
            .map(|song| (song.uri.clone(), song.path.clone()))
            .collect();
        let songs = found.songs.iter();
        let mut here: HashMap<String, Song> = songs
            .map(|song| (song.uri.clone(), file_row(song)))
            .collect();
        if !found.whole {
            // Its pictures are still being looked for.
            for (uri, song) in &mut here {
                if song.image.is_none()
                    && let Some(known) = files.here.get(uri)
                {
                    song.image.clone_from(&known.image);
                    song.large_image.clone_from(&known.image);
                }
            }
        }
        let same = here == files.here;
        files.here = here;
        files.fresh.retain(|uri| files.here.contains_key(uri));
        if same {
            self.lay_files();
            self.redraw(Key::Local);
        } else {
            self.files_changed();
        }
    }

    /// The files here are others now: their rows are too, on every page.
    fn files_changed(&mut self) {
        self.account.files.pair();
        self.lay_files();
        let here = &self.account.files.here;
        for page in &mut self.recent {
            page.know_files(here);
        }
        if let Some(page) = &mut self.page {
            let changed = page.know_files(here);
            self.dirty.page |= !changed.is_empty();
            self.dirty.rows.add(changed);
        }
        self.redraw(Key::Local);
    }

    /// Rows that just came to a page are played when their file is here.
    pub(in crate::state) fn know_files_on(&mut self, generation: u64) {
        let here = std::mem::take(&mut self.account.files.here);
        if let Some((page, true)) = self
            .page_of(generation)
            .map(|(page, open)| (page.know_files(&here), open))
        {
            self.dirty.rows.add(page);
        }
        self.account.files.here = here;
    }

    /// Puts the files on their page, open or not.
    fn lay_files(&mut self) {
        let reading = self.files_reading();
        let files = &self.account.files;
        let pages = self.page.iter_mut().map(|page| (page, true));
        let pages = pages.chain(self.recent.iter_mut().map(|page| (page, false)));
        for (page, open) in pages.filter(|(page, _)| page.uri == LOCAL) {
            let rows = files.rows();
            if rows.is_empty() && reading {
                return;
            }
            let same = page.whole()
                && page.total() == rows.len()
                && rows
                    .iter()
                    .enumerate()
                    .all(|(at, song)| page.song(at) == Some(song));
            let shown = files.shown();
            if same && page.only == shown {
                continue;
            }
            page.only = shown;
            page.adopt_files(rows);
            if open {
                self.dirty.page = true;
                self.dirty.rows = Rows::All;
                self.dirty.player = true;
            }
        }
    }

    /// The page opens, or is read again.
    pub(in crate::state) fn read_files(&mut self, now: Instant) {
        if self.engine_ready {
            if !self.is_asked(&Ask::Allowance) {
                self.ask(Ask::Allowance);
            }
            if self.account.files.allowance.is_some() {
                self.read_imported();
            }
        }
        self.look_for_files(now);
        self.lay_files();
        self.redraw(Key::Local);
    }

    fn read_imported(&mut self) {
        if !self.is_asked(&Ask::Files) {
            self.ask(Ask::Files);
        }
    }

    pub fn local_refresh(&mut self, now: Instant) {
        self.read_files(now);
    }

    pub fn local_only(&mut self, only: &str) {
        self.account.files.only = match only {
            "account" => Only::Account,
            "mac" => Only::Mac,
            _ => Only::All,
        };
        self.lay_files();
        self.redraw(Key::Local);
    }

    /// Plays all of the files, from the library's entry.
    pub(in crate::state) fn play_files(&mut self, now: Instant) {
        let mut songs = self.account.files.rows();
        songs.sort_by(|a, b| b.added_at.cmp(&a.added_at));
        songs.retain(|song| song.playable && !self.is_only_here(&song.uri));
        if songs.is_empty() {
            return;
        }
        self.leave_repeat_one(None, now);
        self.choose_shuffle(LOCAL, None, now);
        self.play_these(songs, None, now);
        self.player.context = Some(LOCAL.to_string());
    }

    pub(in crate::state) fn files_deadline(&self) -> Option<Instant> {
        self.account.files.deadline()
    }

    pub(in crate::state) fn files_tick(&mut self, now: Instant) {
        if self.account.files.look_at.is_some_and(|at| now >= at) {
            let open = self.page.as_ref().is_some_and(|page| page.uri == LOCAL);
            self.account.files.look_at = None;
            // Nobody looks at it: the window coming back looks again.
            if open && self.friends.is_window_shown() {
                self.look_for_files(now);
            }
        }
        let files = &mut self.account.files;
        if files.draw_at.is_some_and(|at| now >= at) {
            files.draw_at = None;
            let mut moved = false;
            for one in &mut files.importing {
                if one.step == Step::Sending {
                    let share = one.upload.progress.share();
                    moved |= share != one.drawn;
                    one.drawn = share;
                    files.draw_at = Some(now + DRAWS);
                }
            }
            if moved {
                self.redraw(Key::Local);
            }
        }
        let mut due = Vec::new();
        for one in &mut self.account.files.importing {
            if let Step::Processing {
                episode, ask_at, ..
            } = &mut one.step
                && ask_at.is_some_and(|at| now >= at)
            {
                *ask_at = None;
                due.push(episode.clone());
            }
        }
        for episode in due {
            self.ask(Ask::Readiness(episode));
        }
    }

    // The account

    pub(super) fn allowance_read(&mut self, result: Result<Answer, Problem>) {
        let files = &mut self.account.files;
        match result {
            Ok(Answer::Allowance(allowance)) if allowance.total_ms > 0 => {
                files.allowance = Some(allowance);
                files.refused = None;
                if !files.listed {
                    self.read_imported();
                }
            }
            result => {
                let status = result.map_err(|problem| problem.status);
                if status == Err(None) && files.allowance.is_some() {
                    // The line was gone for a moment, that says nothing.
                    return;
                }
                let no = matches!(status, Ok(_) | Err(Some(401 | 403 | 404 | 451)));
                files.allowance = None;
                files.refused = Some(if no {
                    NOT_YET
                } else {
                    "Your imported files can't be read right now"
                });
                self.lay_files();
            }
        }
        self.redraw(Key::Local);
    }

    pub(super) fn imported_read(&mut self, result: Result<Answer, Problem>, now: Instant) {
        self.redraw(Key::Local);
        let Ok(Answer::Files(list)) = result else {
            // What was known stays.
            self.account.files.listed = true;
            self.lay_files();
            return;
        };
        let files = &mut self.account.files;
        files.listed = true;
        files
            .removed
            .retain(|_, until| until.is_none_or(|until| now < until));
        files.imported = list;
        // Those on the list as done need no line of their own any more.
        let done: HashSet<&str> = files
            .imported
            .iter()
            .filter(|file| file.playable)
            .map(|file| file.uri.as_str())
            .collect();
        files.importing.retain(|one| match &one.step {
            Step::Processing { episode, .. } => !done.contains(episode.as_str()),
            _ => true,
        });
        files.pair();
        self.lay_files();
    }

    pub fn local_pick(&mut self, paths: &[String]) {
        let files = &mut self.account.files;
        if files.allowance.is_none() {
            let text = files
                .refused
                .unwrap_or("Importing isn't available right now");
            self.say(text, true);
            return;
        }
        let picked = files.picked.get_or_insert_with(|| Picked {
            reading: HashSet::new(),
            files: Vec::new(),
            unfit: 0,
            known: 0,
            many: false,
        });
        let mut read = Vec::new();
        for path in paths.iter().map(PathBuf::from) {
            let known = picked.reading.contains(&path)
                || picked.files.iter().any(|(_, draft)| draft.path == path);
            if known {
                continue;
            }
            if !is_sound(&path) {
                picked.unfit += 1;
            } else if picked.reading.len() + picked.files.len() >= MOST_PICKED {
                picked.many = true;
            } else {
                picked.reading.insert(path.clone());
                read.push(path);
            }
        }
        if !read.is_empty() {
            self.command(Command::ReadFiles(read));
        }
        self.redraw(Key::Local);
    }

    pub(in crate::state) fn picked_read(&mut self, read: Vec<Result<Draft, PathBuf>>) {
        let files = &mut self.account.files;
        let there = files.account().filter_map(|file| file.local.as_deref());
        let sent = files.importing.iter().map(|one| one.upload.local.as_str());
        let there: HashSet<String> = there.chain(sent).map(key).collect();
        let mut next = files.next;
        let Some(picked) = &mut files.picked else {
            return;
        };
        for file in read {
            let path = file.as_ref().map_or_else(|path| path, |draft| &draft.path);
            // Another choice was made meanwhile.
            if !picked.reading.remove(path) {
                continue;
            }
            match file {
                Err(_) => picked.unfit += 1,
                Ok(draft) if there.contains(&key(&draft.uri)) => picked.known += 1,
                Ok(draft) => {
                    next += 1;
                    picked.files.push((next, draft));
                }
            }
        }
        files.next = next;
        self.redraw(Key::Local);
    }

    pub fn local_pick_close(&mut self) {
        self.account.files.picked = None;
        self.redraw(Key::Local);
    }

    /// Sends the picked files the listener kept, with what they wrote.
    pub fn local_import(&mut self, wanted: &[Wanted], now: Instant) {
        let left = self.account.files.left_ms();
        let Some(picked) = &self.account.files.picked else {
            return;
        };
        let mut uploads = Vec::new();
        for (id, draft) in &picked.files {
            let id = id.to_string();
            let Some(wanted) = wanted.iter().find(|wanted| wanted.id == id) else {
                continue;
            };
            let title = Some(cut(&wanted.title, MOST_TITLE)).filter(|title| !title.is_empty());
            uploads.push(Upload {
                path: draft.path.clone(),
                title: title.unwrap_or_else(|| cut(&draft.title, MOST_TITLE)),
                description: cut(&wanted.description, MOST_DESCRIPTION),
                explicit: wanted.explicit,
                duration_ms: draft.duration_ms,
                local: draft.uri.clone(),
                progress: Progress::default(),
            });
        }
        if uploads.is_empty() {
            return;
        }
        if uploads.iter().map(|one| one.duration_ms).sum::<u64>() > left {
            self.say("There are not enough hours left for these files", true);
            return;
        }
        let files = &mut self.account.files;
        files.picked = None;
        for upload in uploads {
            let id = files.number();
            files.importing.push(Import {
                id,
                upload,
                step: Step::Waiting,
                drawn: 0.0,
            });
        }
        self.send_next(now);
        self.redraw(Key::Local);
    }

    /// One file goes after the other.
    fn send_next(&mut self, now: Instant) {
        let files = &mut self.account.files;
        if files.importing.iter().any(|one| one.step == Step::Sending) {
            return;
        }
        let mut waiting = files.importing.iter_mut();
        if let Some(one) = waiting.find(|one| one.step == Step::Waiting) {
            one.step = Step::Sending;
            let upload = one.upload.clone();
            files.draw_at = Some(now + DRAWS);
            self.ask(Ask::Import(upload));
        }
    }

    pub(super) fn import_answered(
        &mut self,
        upload: &Upload,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let files = &mut self.account.files;
        let mut all = files.importing.iter_mut();
        let one = all.find(|one| one.upload.progress == upload.progress);
        match (one, result) {
            (Some(one), Ok(Answer::Import(episode))) => {
                one.step = Step::Processing {
                    episode,
                    since: now,
                    ask_at: Some(now + Duration::from_secs(10)),
                };
                self.ask(Ask::Allowance);
                self.read_imported();
            }
            (Some(one), result) => {
                let problem = result.err().unwrap_or_default();
                let (words, again, all) = why(&problem);
                let error = problem.said.clone().unwrap_or_else(|| words.to_string());
                let failed = Step::Failed {
                    episode: None,
                    error,
                    again,
                };
                one.step = failed.clone();
                if all {
                    // The next one would only hear the same.
                    for one in &mut files.importing {
                        if one.step == Step::Waiting {
                            one.step = failed.clone();
                        }
                    }
                }
            }
            // It was through before it could be stopped.
            (None, Ok(Answer::Import(episode))) => {
                self.remove_file(episode);
            }
            (None, _) => {}
        }
        self.send_next(now);
        self.redraw(Key::Local);
    }

    pub(super) fn readiness_read(
        &mut self,
        uri: &str,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let files = &mut self.account.files;
        let at = files.importing.iter().position(
            |one| matches!(&one.step, Step::Processing { episode, .. } if episode == uri),
        );
        let Some(at) = at else { return };
        let one = &mut files.importing[at];
        let Step::Processing { since, ask_at, .. } = &mut one.step else {
            return;
        };
        let failure = match result {
            Ok(Answer::Readiness(Readiness::Ready)) => {
                files.importing.remove(at);
                self.ask(Ask::Allowance);
                self.read_imported();
                self.redraw(Key::Local);
                return;
            }
            Ok(Answer::Readiness(Readiness::Failed(failure))) => failure,
            // It is on the list by then, or not known yet.
            _ => {
                match patience(now.saturating_duration_since(*since)) {
                    Some(wait) => *ask_at = Some(now + wait),
                    None => {
                        files.importing.remove(at);
                        self.read_imported();
                        self.redraw(Key::Local);
                    }
                }
                return;
            }
        };
        let (error, again) = match failure {
            Failure::Sound => ("Spotify can't read the sound of this file", false),
            Failure::Content => ("Spotify's rules don't allow this file", false),
            Failure::Other => ("Spotify could not finish this file", true),
        };
        one.step = Step::Failed {
            episode: Some(uri.to_string()),
            error: error.to_string(),
            again,
        };
        self.lay_files();
        self.redraw(Key::Local);
    }

    pub fn local_stop(&mut self, id: &str, now: Instant) {
        let files = &mut self.account.files;
        let Some(at) = files.at(id) else { return };
        if matches!(files.importing[at].step, Step::Waiting | Step::Sending) {
            files.importing.remove(at).upload.progress.stop();
            self.send_next(now);
            self.redraw(Key::Local);
        }
    }

    /// Takes a failed file off the list, and what is left of it out of the
    /// account.
    pub fn local_forget(&mut self, id: &str) {
        let files = &mut self.account.files;
        let Some(at) = files.at(id) else { return };
        if let Step::Failed { episode, .. } = &files.importing[at].step {
            let episode = episode.clone();
            files.importing.remove(at);
            if let Some(episode) = episode {
                self.remove_file(episode);
            }
            self.redraw(Key::Local);
        }
    }

    pub fn local_again(&mut self, id: &str, now: Instant) {
        let files = &mut self.account.files;
        let Some(at) = files.at(id) else { return };
        let one = &mut files.importing[at];
        let Step::Failed {
            episode,
            again: true,
            ..
        } = &one.step
        else {
            return;
        };
        let episode = episode.clone();
        one.step = Step::Waiting;
        one.drawn = 0.0;
        one.upload.progress = Progress::default();
        if let Some(episode) = episode {
            self.remove_file(episode);
        }
        self.send_next(now);
        self.redraw(Key::Local);
    }

    pub fn local_remove(&mut self, uri: &str) {
        if let Some(episode) = self.file_episode(uri).map(str::to_string) {
            self.remove_file(episode);
        }
    }

    /// It is gone at once, and Spotify is told.
    fn remove_file(&mut self, episode: String) {
        let files = &mut self.account.files;
        if files.removed.insert(episode.clone(), None).is_some() {
            return;
        }
        files.pair();
        self.lay_files();
        self.redraw(Key::Local);
        self.ask(Ask::RemoveFile(episode));
    }

    pub(super) fn file_removed(
        &mut self,
        episode: &str,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let files = &mut self.account.files;
        let listed = files.imported.iter().any(|file| file.uri == episode);
        match result {
            Ok(_) => {
                files
                    .removed
                    .insert(episode.to_string(), Some(now + CATCHES_UP));
                files.links.remove(episode);
                self.ask(Ask::Allowance);
                if listed {
                    self.say("Removed from your account", false);
                }
            }
            Err(problem) => {
                files.removed.remove(episode);
                files.pair();
                self.lay_files();
                self.redraw(Key::Local);
                if listed {
                    self.refused(&problem, "The file could not be removed");
                }
            }
        }
    }

    pub fn local_share(&mut self, uri: &str, now: Instant) {
        let Some(episode) = self.file_episode(uri).map(str::to_string) else {
            return;
        };
        let files = &mut self.account.files;
        let known = files.links.get(&episode).filter(|(_, until)| now < *until);
        if let Some((link, _)) = known {
            let link = link.clone();
            self.copy_file_link(link);
        } else if files.linking.insert(episode.clone()) {
            self.ask(Ask::ShareFile(episode));
        }
    }

    fn copy_file_link(&mut self, link: String) {
        self.out.push(Out::Copy(link));
        self.say("Link copied. It works for a week", false);
    }

    pub(super) fn file_shared(
        &mut self,
        episode: String,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let files = &mut self.account.files;
        files.linking.remove(&episode);
        match result {
            Ok(Answer::Link(link)) => {
                files.links.insert(episode, (link.clone(), now + GOOD_FOR));
                self.copy_file_link(link);
            }
            result => self.refused(
                &result.err().unwrap_or_default(),
                "The file could not be shared",
            ),
        }
    }

    pub fn local_people(&mut self, uri: Option<&str>) {
        self.redraw(Key::Local);
        self.account.files.people = None;
        let Some(uri) = uri else { return };
        let Some(episode) = self.file_episode(uri).map(str::to_string) else {
            return;
        };
        let name = self.file_song(uri).map(|song| song.name);
        self.account.files.people = Some(People {
            uri: uri.to_string(),
            episode: episode.clone(),
            name: name.unwrap_or_default(),
            loading: true,
            error: None,
            most: None,
            names: Vec::new(),
            leaving: HashSet::new(),
        });
        if !self.is_asked(&Ask::Members(episode.clone())) {
            self.ask(Ask::Members(episode));
        }
    }

    pub(super) fn members_read(&mut self, episode: &str, result: Result<Answer, Problem>) {
        let me = self.session.user.as_ref().map(|user| user.id.clone());
        let me = me.unwrap_or_else(|| self.username.clone());
        let Some(people) = &mut self.account.files.people else {
            return;
        };
        if people.episode != episode {
            return;
        }
        people.loading = false;
        let mut unknown = Vec::new();
        if let Ok(Answer::Members(members)) = result {
            people.most = members.most;
            people.names = members.names;
            people.names.retain(|name| *name != me);
            unknown.clone_from(&people.names);
        } else {
            people.error = Some("Spotify didn't say who can play this file");
        }
        unknown.retain(|name| !self.people.contains_key(name));
        for name in &unknown {
            self.people.insert(name.clone(), (None, None));
        }
        if !unknown.is_empty() {
            self.command(Command::UserNames(unknown));
        }
        self.redraw(Key::Local);
    }

    pub fn local_take_back(&mut self, uri: &str, person: &str) {
        let Some(people) = &mut self.account.files.people else {
            return;
        };
        if people.uri == uri
            && people.names.iter().any(|name| name == person)
            && people.leaving.insert(person.to_string())
        {
            let file = people.episode.clone();
            self.ask(Ask::TakeBack {
                file,
                person: person.to_string(),
            });
            self.redraw(Key::Local);
        }
    }

    pub(super) fn taken_back(&mut self, file: &str, person: &str, result: Result<Answer, Problem>) {
        self.redraw(Key::Local);
        let people = self.account.files.people.as_mut();
        if let Some(people) = people.filter(|people| people.episode == file) {
            people.leaving.remove(person);
            if result.is_ok() {
                people.names.retain(|name| name != person);
            }
        }
        if let Err(problem) = result {
            self.refused(&problem, "That person can still play the file");
        }
    }
}

impl Import {
    fn view(&self) -> ImportView<'_> {
        let (status, error, again) = match &self.step {
            Step::Waiting => ("waiting", None, false),
            Step::Sending => ("sending", None, false),
            Step::Processing { .. } => ("processing", None, false),
            Step::Failed { error, again, .. } => ("failed", Some(error.as_str()), *again),
        };
        ImportView {
            id: self.id,
            title: &self.upload.title,
            status,
            share: self.drawn,
            error,
            again,
        }
    }
}

impl Picked {
    fn left_out(&self) -> Option<String> {
        let mut said = Vec::new();
        match self.unfit {
            0 => {}
            1 => said.push("1 file can't be imported".to_string()),
            many => said.push(format!("{many} files can't be imported")),
        }
        match self.known {
            0 => {}
            1 => said.push("1 file is in your account already".to_string()),
            many => said.push(format!("{many} files are in your account already")),
        }
        if self.many {
            said.push(format!("Only {MOST_PICKED} files can go at once"));
        }
        (!said.is_empty()).then(|| said.join(". "))
    }
}
