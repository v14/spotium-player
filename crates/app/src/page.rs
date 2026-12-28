//! The open page: its songs, in what order they show, and which part of it to
//! ask Spotify for next.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use spotium_engine::api::models::{
    Album, ArtistRef, Episode, Image, PlayableItem, Playlist, PlaylistItem, Show, Track, pick_image,
};
use spotium_engine::i18n::Locale;
use spotium_engine::made_for_you::DJ_URI;
use spotium_engine::util::{strip_html, uri_id, uri_kind};

use crate::card::Card;
use crate::state::chips::{Tags, Tuning};

pub const LIKED: &str = "spotify:collection";
/// The songs of the folder on this Mac, and the files in the account.
pub const LOCAL: &str = "spotify:local-files";
/// How many songs Spotify hands out at once.
pub const CHUNK: usize = 50;
/// Songs a page loads by itself. A longer one loads where it is looked at,
/// and whole once it is sorted or filtered.
const LOAD_ALL: usize = 500;
const IN_FLIGHT: usize = 3;
const RETRY: Duration = Duration::from_secs(3);
const RETRIES: u8 = 3;
const ROW_IMAGE: u32 = 96;
const COVER: u32 = 640;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Playlist,
    Liked,
    Album,
    Artist,
    Show,
    Local,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Playlist => "playlist",
            Self::Liked => "liked",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Show => "show",
            Self::Local => "local",
        }
    }
}

/// Somebody a song is by, and where their page is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Artist {
    pub name: String,
    pub uri: Option<String>,
}

/// One song, as the interface shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    pub uri: String,
    pub name: String,
    pub artists: String,
    /// The first of them, where only one is wanted.
    pub first_artist: Option<String>,
    pub artist_uri: Option<String>,
    /// Each of them, when there is more than one.
    pub by: Vec<Artist>,
    pub album: Option<String>,
    pub album_uri: Option<String>,
    pub image: Option<String>,
    pub large_image: Option<String>,
    pub duration_ms: u32,
    pub added_at: Option<String>,
    /// The person who put it in a playlist.
    pub added_by: Option<String>,
    pub disc: u32,
    pub explicit: bool,
    pub playable: bool,
}

/// Whether an address names a file on somebody's disk.
pub fn is_file(uri: &str) -> bool {
    uri.starts_with("spotify:local:")
}

/// Whether an address names one thing to hear.
pub fn is_song(uri: &str) -> bool {
    matches!(uri_kind(uri), Some("track" | "episode")) || is_file(uri)
}

fn artist_uri(artist: &ArtistRef) -> Option<String> {
    artist
        .uri
        .clone()
        .or_else(|| artist.id.as_ref().map(|id| format!("spotify:artist:{id}")))
}

/// Most songs are by one artist, whom the song itself names: those carry no
/// list.
pub fn several(artists: &[ArtistRef]) -> Vec<Artist> {
    if artists.len() < 2 {
        return Vec::new();
    }
    let named = artists.iter().filter(|artist| !artist.name.is_empty());
    named
        .map(|artist| Artist {
            name: artist.name.clone(),
            uri: artist_uri(artist),
        })
        .collect()
}

fn filled(text: &str) -> Option<String> {
    (!text.is_empty()).then(|| text.to_string())
}

impl Song {
    /// Takes over the pages of its album and artists where they are missing.
    /// Whether any was.
    pub fn fill_links(&mut self, other: &Song) -> bool {
        let mut filled = false;
        for (mine, other) in [
            (&mut self.album_uri, &other.album_uri),
            (&mut self.artist_uri, &other.artist_uri),
        ] {
            if mine.is_none() && other.is_some() {
                mine.clone_from(other);
                filled = true;
            }
        }
        let leads = |by: &[Artist]| by.iter().any(|artist| artist.uri.is_some());
        if !leads(&self.by) && leads(&other.by) {
            self.by.clone_from(&other.by);
            filled = true;
        }
        filled
    }

    pub fn from_track(track: &Track) -> Self {
        let album = track.album.as_ref();
        let image = |target| {
            album
                .and_then(|album| pick_image(&album.images, target))
                .map(str::to_string)
        };
        Self {
            uri: track.uri.clone(),
            name: track.name.clone(),
            artists: track.artist_names(),
            first_artist: track.artists.first().map(|artist| artist.name.clone()),
            artist_uri: track.artists.first().and_then(artist_uri),
            by: several(&track.artists),
            album: album.and_then(|album| filled(&album.name)),
            album_uri: album.and_then(|album| filled(&album.uri)),
            image: image(ROW_IMAGE),
            large_image: image(COVER),
            duration_ms: track.duration_ms,
            added_at: None,
            added_by: None,
            disc: track.disc_number.unwrap_or_default(),
            explicit: track.explicit,
            // A file on somebody's disk is in the list, but not ours to play.
            playable: !track.is_local && !is_file(&track.uri) && track.is_playable != Some(false),
        }
    }

    /// An episode a card stands for, as far as that says.
    pub fn from_card(card: &Card) -> Self {
        let by = card.subtitle.as_deref().unwrap_or_default();
        let by = by.split_once(" · ").map_or("", |(_, by)| by);
        Self {
            uri: card.uri.clone(),
            name: card.title.clone(),
            artists: by.to_string(),
            image: card.image.clone(),
            large_image: card.image.clone(),
            duration_ms: card.more.duration_ms.unwrap_or_default() as u32,
            playable: true,
            ..Self::default()
        }
    }

    pub fn from_item(item: &PlayableItem) -> Self {
        match item {
            PlayableItem::Track(track) => Self::from_track(track),
            PlayableItem::Episode(episode) => Self {
                uri: episode.uri.clone(),
                name: episode.name.clone(),
                artists: item.subtitle(),
                image: item.image(ROW_IMAGE).map(str::to_string),
                large_image: item.image(COVER).map(str::to_string),
                duration_ms: item.duration_ms(),
                explicit: episode.explicit,
                playable: true,
                ..Self::default()
            },
        }
    }

    fn from_playlist_item(item: &PlaylistItem) -> Self {
        let mut song = item
            .playable()
            .map(Self::from_item)
            .unwrap_or_else(|| Self {
                name: "Not available".to_string(),
                ..Self::default()
            });
        song.added_at.clone_from(&item.added_at);
        song.added_by = item.added_by.as_ref().and_then(|user| user.id.clone());
        song.playable &= !item.is_local && !song.uri.is_empty();
        song
    }

    fn matches(&self, words: &[String]) -> bool {
        let text = format!(
            "{}\n{}\n{}",
            self.name,
            self.artists,
            self.album.as_deref().unwrap_or_default()
        )
        .to_lowercase();
        words.iter().all(|word| text.contains(word))
    }
}

/// Rows next to each other that go in front of another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: usize,
    pub count: usize,
    pub before: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Custom,
    Title,
    Artist,
    Album,
    Added,
    /// When an episode came out.
    Date,
    Duration,
}

impl Sort {
    pub fn name(self) -> &'static str {
        match self {
            Self::Custom => "custom",
            Self::Title => "title",
            Self::Artist => "artist",
            Self::Album => "album",
            Self::Added => "added",
            Self::Date => "date",
            Self::Duration => "duration",
        }
    }

    pub fn from_name(name: &str) -> Self {
        match name {
            "title" => Self::Title,
            "artist" => Self::Artist,
            "album" => Self::Album,
            "added" => Self::Added,
            "date" => Self::Date,
            "duration" => Self::Duration,
            _ => Self::Custom,
        }
    }
}

/// A row of cards with a title.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelf {
    pub id: String,
    pub title: String,
    pub items: Vec<Card>,
    /// Where all of it is.
    pub more: Option<String>,
}

/// The page as an earlier run left it on disk.
struct Cached {
    snapshot: Option<String>,
    rows: usize,
}

pub struct Page {
    pub uri: String,
    pub id: String,
    pub kind: Kind,
    /// Answers for another generation belong to an earlier read of the page.
    pub generation: u64,
    pub read_at: Instant,

    pub title: String,
    pub description: Option<String>,
    pub owner: Option<String>,
    pub owner_id: Option<String>,
    pub artist_uri: Option<String>,
    pub image: Option<String>,
    pub header_image: Option<String>,
    pub saved: Option<bool>,
    pub error: Option<String>,
    pub year: Option<String>,
    /// Of a playlist, when Spotify said.
    pub public: Option<bool>,
    pub kind_label: Option<String>,

    /// How often each song was played, and an artist's listeners in a month.
    pub plays: HashMap<String, u64>,
    pub listeners: Option<u64>,
    /// An artist's releases, and artists like them.
    pub releases: Vec<Shelf>,
    pub related: Vec<Card>,

    pub filter: String,
    pub sort: Sort,
    pub descending: bool,
    /// What Spotify can tune the playlist to.
    pub tuning: Tuning,
    /// The tags that narrow Liked Songs.
    pub tags: Tags,
    /// Only these songs show.
    pub only: Option<HashSet<String>>,
    /// Of a podcast: only what is not finished shows.
    pub unplayed: bool,
    finished: HashSet<String>,
    /// Every song is wanted, however long it is.
    pub all: bool,
    /// The positions that show, in order; `None` shows all of them in theirs.
    order: Option<Vec<usize>>,

    slots: Vec<Option<Song>>,
    /// The ids of the rows, which stay theirs when the playlist is edited.
    ids: Vec<u64>,
    next_id: u64,
    /// Edits Spotify has not answered for. Its answers about songs could be
    /// from before them or after, so none are asked for meanwhile.
    pub editing: u32,
    before_edits: Option<(Vec<Option<Song>>, Vec<u64>)>,
    /// Whether the number of songs is known at all.
    sized: bool,
    /// Parts Spotify has answered for, in this generation.
    fresh: BTreeSet<usize>,
    in_flight: BTreeSet<usize>,
    /// Parts asked for before an edit: their answers do not know of it.
    overtaken: BTreeSet<usize>,
    /// Known to be behind what Spotify has.
    behind: bool,
    failures: u8,
    pub retry_at: Option<Instant>,
    /// The parts an action waits for.
    needed: BTreeSet<usize>,
    /// The rows on screen, as positions in what shows.
    shown: (usize, usize),

    pub snapshot: Option<String>,
    header_read: bool,
    cached: Option<Cached>,
    /// What to write to disk once the page is whole.
    raw: BTreeMap<usize, Vec<PlaylistItem>>,
}

impl Page {
    /// `None` for an address that is not a page.
    pub fn new(uri: &str, generation: u64, now: Instant) -> Option<Self> {
        let (kind, id) = if uri == LIKED {
            (Kind::Liked, String::new())
        } else if uri == LOCAL {
            (Kind::Local, String::new())
        } else {
            let kind = match uri_kind(uri)? {
                "playlist" => Kind::Playlist,
                "album" => Kind::Album,
                "artist" => Kind::Artist,
                "show" => Kind::Show,
                _ => return None,
            };
            (kind, uri_id(uri)?.to_string())
        };
        Some(Self {
            uri: uri.to_string(),
            id,
            kind,
            generation,
            read_at: now,
            title: match kind {
                Kind::Liked => "Liked Songs".to_string(),
                Kind::Local => "Local Files".to_string(),
                _ if uri == DJ_URI => "DJ".to_string(),
                _ => String::new(),
            },
            description: None,
            owner: None,
            owner_id: None,
            artist_uri: None,
            image: None,
            header_image: None,
            saved: None,
            error: None,
            year: None,
            public: None,
            kind_label: None,
            plays: HashMap::new(),
            listeners: None,
            releases: Vec::new(),
            related: Vec::new(),
            filter: String::new(),
            sort: if kind == Kind::Local {
                Sort::Added
            } else {
                Sort::Custom
            },
            only: None,
            unplayed: false,
            all: false,
            finished: HashSet::new(),
            descending: kind == Kind::Local,
            tuning: Tuning::default(),
            tags: Tags::default(),
            order: None,
            slots: Vec::new(),
            ids: Vec::new(),
            next_id: 0,
            editing: 0,
            before_edits: None,
            // DJ has no songs to wait for.
            sized: uri == DJ_URI,
            fresh: BTreeSet::new(),
            in_flight: BTreeSet::new(),
            overtaken: BTreeSet::new(),
            behind: false,
            failures: 0,
            retry_at: None,
            needed: BTreeSet::new(),
            shown: (0, 20),
            snapshot: None,
            header_read: false,
            cached: None,
            raw: BTreeMap::new(),
        })
    }

    pub fn total(&self) -> usize {
        self.slots.len()
    }

    pub fn song(&self, position: usize) -> Option<&Song> {
        self.slots.get(position)?.as_ref()
    }

    /// Whether this is DJ, which has a header but no songs.
    pub fn is_dj(&self) -> bool {
        self.uri == DJ_URI
    }

    pub fn is_loading(&self) -> bool {
        self.error.is_none() && !self.sized
    }

    pub fn whole(&self) -> bool {
        self.sized && self.slots.iter().all(Option::is_some)
    }

    pub fn duration_ms(&self) -> Option<u64> {
        if self.slots.is_empty() || !self.whole() {
            return None;
        }
        Some(
            self.slots
                .iter()
                .flatten()
                .map(|song| u64::from(song.duration_ms))
                .sum(),
        )
    }

    /// The id of the row at a position. It stays the row's while the page is
    /// sorted, filtered, edited, and read again.
    pub fn row_id(&self, position: usize) -> String {
        format!("r{}", self.ids.get(position).copied().unwrap_or_default())
    }

    pub fn row_position(&self, id: &str) -> Option<usize> {
        let id: u64 = id.strip_prefix('r')?.parse().ok()?;
        self.ids.iter().position(|&row| row == id)
    }

    /// The cards on the page, for what they say about what they show.
    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.releases
            .iter()
            .flat_map(|shelf| &shelf.items)
            .chain(&self.related)
    }

    /// Whether its songs come from more than one disc.
    pub fn has_discs(&self) -> bool {
        self.kind == Kind::Album && self.slots.iter().flatten().any(|song| song.disc > 1)
    }

    /// The people who added its songs.
    pub fn adders(&self) -> impl Iterator<Item = &str> {
        self.slots
            .iter()
            .flatten()
            .filter_map(|song| song.added_by.as_deref())
            .filter(|id| !id.is_empty())
    }

    /// Whether somebody else than its owner added songs.
    pub fn is_shared(&self) -> bool {
        self.kind == Kind::Playlist
            && self.slots.iter().flatten().any(|song| {
                let by = song.added_by.as_deref().unwrap_or_default();
                !by.is_empty() && song.added_by != self.owner_id
            })
    }

    // Edits: they show at once, and `edited` says how Spotify took them.

    /// `changes`: how many of them Spotify is told of, and answers for.
    fn edit(&mut self, changes: u32) {
        if self.editing == 0 {
            self.before_edits = Some((self.slots.clone(), self.ids.clone()));
        }
        self.editing += changes;
        self.overtaken.append(&mut self.in_flight);
        self.raw.clear();
    }

    fn lay_out(&mut self) {
        // Parts are counted by position, and those have moved.
        self.fresh = (0..self.slots.len().div_ceil(CHUNK))
            .filter(|part| {
                let mut songs = self.slots.iter().skip(part * CHUNK).take(CHUNK);
                songs.all(Option::is_some)
            })
            .collect();
        self.arrange();
    }

    /// Takes rows out, as so many changes.
    pub fn remove(&mut self, positions: &BTreeSet<usize>, changes: u32) {
        self.edit(changes);
        let mut stays = (0..).map(|at| !positions.contains(&at));
        self.slots.retain(|_| stays.next() == Some(true));
        let mut stays = (0..).map(|at| !positions.contains(&at));
        self.ids.retain(|_| stays.next() == Some(true));
        self.lay_out();
    }

    /// Moves rows, one change after the other.
    pub fn reorder(&mut self, moves: &[Move]) {
        self.edit(moves.len() as u32);
        for step in moves {
            let (from, before) = (step.from, step.before);
            if from < before {
                self.slots[from..before].rotate_left(step.count);
                self.ids[from..before].rotate_left(step.count);
            } else {
                self.slots[before..from + step.count].rotate_right(step.count);
                self.ids[before..from + step.count].rotate_right(step.count);
            }
        }
        self.lay_out();
    }

    /// Puts songs before a position. One that is not known loads once
    /// Spotify has it there.
    pub fn insert(&mut self, at: usize, songs: Vec<Option<Song>>) {
        self.edit(1);
        let first = self.next_id;
        self.next_id += songs.len() as u64;
        self.ids.splice(at..at, first..self.next_id);
        self.slots.splice(at..at, songs);
        self.sized = true;
        self.lay_out();
    }

    /// Spotify answered for an edit. A refusal brings back what showed before
    /// all that it has not taken yet.
    pub fn edited(&mut self, snapshot: Option<String>, worked: bool) {
        self.editing = self.editing.saturating_sub(1);
        if worked {
            self.snapshot = snapshot;
            if self.editing == 0 {
                self.before_edits = None;
            }
            return;
        }
        self.editing = 0;
        if let Some((slots, ids)) = self.before_edits.take() {
            self.slots = slots;
            self.ids = ids;
            self.lay_out();
        }
    }

    fn new_id(&mut self) {
        self.ids.push(self.next_id);
        self.next_id += 1;
    }

    // Rows that are read because something is to be done with them.

    /// Where these rows are. One that is gone is left out.
    pub fn positions(&self, rows: &[String]) -> Vec<usize> {
        let number = |row: &String| row.strip_prefix('r')?.parse().ok();
        let wanted: HashSet<u64> = rows.iter().filter_map(number).collect();
        let ids = self.ids.iter().enumerate();
        let at: HashMap<u64, usize> = ids
            .filter(|(_, id)| wanted.contains(id))
            .map(|(at, &id)| (id, at))
            .collect();
        let rows = rows.iter().filter_map(number);
        rows.filter_map(|id| at.get(&id).copied()).collect()
    }

    /// Reads the songs at these positions before any others. Whether some
    /// are still missing.
    pub fn need(&mut self, positions: &[usize]) -> bool {
        let missing = positions
            .iter()
            .filter(|&&at| self.song(at).is_none())
            .map(|at| at / CHUNK)
            .filter(|part| !self.fresh.contains(part));
        self.needed = missing.collect();
        !self.needed.is_empty()
    }

    /// Whether Spotify did not answer for its songs, again and again.
    pub fn gave_up(&self) -> bool {
        self.failures >= RETRIES || self.error.is_some()
    }

    /// Somebody wants its songs: worth another go.
    pub fn try_again(&mut self) {
        if self.retry_at.is_none() {
            self.failures = 0;
        }
    }

    /// The needed parts alone, to ask for now.
    pub fn wanted_most(&mut self) -> Vec<usize> {
        if self.failures > 0 || self.editing > 0 {
            return Vec::new();
        }
        let needed = self.needed.iter().copied().collect();
        self.ask(needed)
    }

    /// The positions that show, in order.
    pub fn view(&self) -> Vec<usize> {
        match &self.order {
            Some(order) => order.clone(),
            None => (0..self.slots.len()).collect(),
        }
    }

    /// Whether the row at a position shows.
    pub fn shows(&self, position: usize) -> bool {
        match &self.order {
            Some(order) => order.contains(&position),
            None => position < self.slots.len(),
        }
    }

    /// Whether the page shows in its own order, so that Spotify can play it
    /// as it is.
    pub fn in_own_order(&self) -> bool {
        self.order.is_none()
    }

    /// The positions whose songs are `uri`.
    pub fn positions_of<'a>(&'a self, uri: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.slots
            .iter()
            .enumerate()
            .filter(move |(_, song)| song.as_ref().is_some_and(|song| song.uri == uri))
            .map(|(position, _)| position)
    }

    /// The songs that are here.
    pub fn songs(&self) -> impl Iterator<Item = &Song> {
        self.slots.iter().flatten()
    }

    /// How many of its songs are here.
    pub fn read(&self) -> usize {
        self.slots.iter().flatten().count()
    }

    /// The positions of the songs that are here already, further up.
    pub fn twice(&self) -> Vec<usize> {
        let mut seen = HashSet::new();
        let songs = self.slots.iter().enumerate();
        songs
            .filter_map(|(at, song)| Some((at, &song.as_ref()?.uri)))
            .filter(|(_, uri)| !uri.is_empty() && !seen.insert(*uri))
            .map(|(at, _)| at)
            .collect()
    }

    /// The positions of the songs that can no longer be played.
    pub fn missing(&self) -> Vec<usize> {
        let songs = self.slots.iter().enumerate();
        songs
            .filter(|(_, song)| song.as_ref().is_some_and(|song| !song.playable))
            .map(|(at, _)| at)
            .collect()
    }

    /// Lays the page out by its filter and sorting. Songs that have not
    /// arrived go last, where nobody looks for one by name.
    pub fn arrange(&mut self) {
        let words: Vec<String> = self
            .filter
            .to_lowercase()
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let tagged = self.tags.songs();
        let plain = words.is_empty() && tagged.is_none() && self.only.is_none() && !self.unplayed;
        if plain && self.sort == Sort::Custom && !self.descending {
            self.order = None;
            return;
        }
        let mut loaded: Vec<(usize, &Song)> = self
            .slots
            .iter()
            .enumerate()
            .filter_map(|(position, song)| Some((position, song.as_ref()?)))
            .filter(|(_, song)| song.matches(&words))
            .filter(|(_, song)| tagged.is_none_or(|uris| uris.contains(&song.uri)))
            .filter(|(_, song)| {
                let only = self.only.as_ref();
                only.is_none_or(|uris| uris.contains(&song.uri))
            })
            .filter(|(_, song)| !self.unplayed || !self.finished.contains(&song.uri))
            .collect();
        match self.sort {
            Sort::Custom => {}
            Sort::Title => loaded.sort_by_cached_key(|(_, song)| song.name.to_lowercase()),
            Sort::Artist => loaded.sort_by_cached_key(|(_, song)| song.artists.to_lowercase()),
            Sort::Album => loaded.sort_by_cached_key(|(_, song)| {
                song.album.as_deref().unwrap_or_default().to_lowercase()
            }),
            Sort::Added | Sort::Date => {
                loaded.sort_by_cached_key(|(_, song)| song.added_at.clone())
            }
            Sort::Duration => loaded.sort_by_key(|(_, song)| song.duration_ms),
        }
        if self.descending {
            loaded.reverse();
        }
        let mut order: Vec<usize> = loaded.into_iter().map(|(position, _)| position).collect();
        if words.is_empty() && tagged.is_none() {
            order.extend((0..self.slots.len()).filter(|&at| self.slots[at].is_none()));
        }
        self.order = Some(order);
    }

    pub fn show(&mut self, first: usize, last: usize) {
        self.shown = (first, last.max(first));
        // Somebody is looking at what failed.
        self.try_again();
    }

    /// The positions of the rows on screen and a little around them.
    pub fn positions_in_view(&self) -> Vec<usize> {
        self.positions_around(10)
    }

    fn positions_around(&self, margin: usize) -> Vec<usize> {
        let first = self.shown.0.saturating_sub(margin);
        let count = self.shown.1 + margin - first + 1;
        match &self.order {
            Some(order) => order.iter().copied().skip(first).take(count).collect(),
            None => (first..(first + count).min(self.slots.len())).collect(),
        }
    }

    /// Reads the page again. What shows stays until its answer is in.
    pub fn restart(&mut self, generation: u64, now: Instant) {
        self.generation = generation;
        self.read_at = now;
        self.error = None;
        // Liked Songs has no header, and so nothing that vouches for its rows.
        self.header_read = self.kind == Kind::Liked;
        self.fresh.clear();
        self.in_flight.clear();
        self.overtaken.clear();
        self.behind = false;
        self.raw.clear();
        self.failures = 0;
        self.retry_at = None;
        self.tuning.reread = None;
        self.cached = Some(Cached {
            snapshot: self.snapshot.take(),
            rows: self.slots.iter().take_while(|song| song.is_some()).count(),
        });
    }

    /// Whether opening it again should ask Spotify what changed.
    pub fn is_stale(&self, now: Instant) -> bool {
        self.error.is_some()
            || self.behind
            || self.tuning.reread.is_some()
            || now.duration_since(self.read_at) > Duration::from_secs(120)
    }

    /// Whether a part of it could not be read, or was not yet.
    pub fn lacks_something(&self) -> bool {
        self.error.is_some() || self.title.is_empty() || !self.whole()
    }

    /// The next look at it asks Spotify again.
    pub fn distrust(&mut self) {
        self.behind = true;
    }

    /// Whether the number of its songs is known.
    pub fn is_sized(&self) -> bool {
        self.sized
    }

    fn resize(&mut self, total: usize) -> bool {
        let changed = !self.sized || self.slots.len() != total;
        self.sized = true;
        self.slots.resize(total, None);
        self.ids.truncate(total);
        while self.ids.len() < total {
            self.new_id();
        }
        changed
    }

    /// Fills in what the sidebar knows, so the header is there at once.
    pub fn adopt_listed(&mut self, listed: &Playlist) {
        self.title.clone_from(&listed.name);
        self.image = pick_image(&listed.images, COVER).map(str::to_string);
        self.describe(listed);
    }

    /// What the listener calls it.
    pub fn describe_as(
        &mut self,
        name: Option<&str>,
        description: Option<&str>,
        public: Option<bool>,
    ) {
        if let Some(name) = name {
            self.title = name.to_string();
        }
        if let Some(text) = description {
            self.description = filled(strip_html(text).trim());
        }
        self.public = public.or(self.public);
        let shared = self.kind_label.as_deref() == Some("Collaborative Playlist");
        if let Some(public) = public.filter(|_| !shared) {
            let label = if public { "Public" } else { "Private" };
            self.kind_label = Some(format!("{label} Playlist"));
        }
    }

    fn describe(&mut self, playlist: &Playlist) {
        if let Some(text) = &playlist.description {
            self.description = filled(strip_html(text).trim());
        }
        self.owner = filled(playlist.owner_name());
        self.owner_id.clone_from(&playlist.owner.id);
        self.public = playlist.public.or(self.public);
        self.kind_label = Some(
            match self.public {
                _ if playlist.collaborative => "Collaborative Playlist",
                Some(true) => "Public Playlist",
                Some(false) => "Private Playlist",
                None => "Playlist",
            }
            .to_string(),
        );
    }

    pub fn adopt_images(&mut self, images: &[Image]) {
        if let Some(image) = pick_image(images, COVER) {
            self.image = Some(image.to_string());
        }
    }

    /// Whether all rows have to be drawn again.
    pub fn adopt_playlist(&mut self, playlist: &Playlist) -> bool {
        if !playlist.name.is_empty() {
            self.title.clone_from(&playlist.name);
        }
        self.adopt_images(&playlist.images);
        // Only the session's answer knows about either.
        if playlist.tuning.is_some() {
            self.header_image.clone_from(&playlist.header_image);
        }
        self.describe(playlist);
        self.snapshot.clone_from(&playlist.snapshot_id);
        self.header_read = true;
        self.trust_cache();
        // An empty playlist has no first part to tell its length.
        let total = playlist.track_total() as usize;
        total > 0 && !self.sized && self.resize(total)
    }

    pub fn adopt_album(&mut self, album: &Album) {
        self.title.clone_from(&album.name);
        self.image = pick_image(&album.images, COVER).map(str::to_string);
        self.owner = filled(
            &album
                .artists
                .iter()
                .map(|artist| artist.name.as_str())
                .collect::<Vec<_>>()
                .join(", "),
        );
        self.owner_id = None;
        self.artist_uri = album.artists.first().and_then(artist_uri);
        self.year = album.year().map(str::to_string);
        self.kind_label = Some(album.kind_label(Locale::English).into_owned());
        self.header_read = true;
    }

    pub fn adopt_show(&mut self, show: &Show) {
        self.title.clone_from(&show.name);
        self.image = pick_image(&show.images, COVER).map(str::to_string);
        self.owner = filled(&show.publisher);
        self.description = filled(strip_html(&show.description).trim());
        self.kind_label = Some("Podcast".to_string());
        self.header_read = true;
    }

    /// The songs an earlier run saved. They show at once; the header's
    /// snapshot then says whether they are still right.
    pub fn adopt_cache(
        &mut self,
        snapshot: Option<String>,
        items: &[PlaylistItem],
        total: usize,
    ) -> bool {
        let outdated = self.header_read && self.snapshot != snapshot;
        if outdated || (self.sized && self.slots.len() != total) || items.is_empty() {
            return false;
        }
        self.resize(total);
        for (slot, item) in self.slots.iter_mut().zip(items) {
            if slot.is_none() {
                *slot = Some(Song::from_playlist_item(item));
            }
        }
        self.cached = Some(Cached {
            snapshot,
            rows: items.len(),
        });
        self.trust_cache();
        self.arrange();
        true
    }

    /// The songs already here are the current ones when Spotify names the
    /// same snapshot.
    fn trust_cache(&mut self) {
        let Some(cached) = &self.cached else { return };
        if !self.header_read || self.snapshot.is_none() || cached.snapshot != self.snapshot {
            return;
        }
        let whole = cached.rows >= self.slots.len();
        let parts = if whole {
            self.slots.len().div_ceil(CHUNK)
        } else {
            cached.rows / CHUNK
        };
        self.fresh.extend(0..parts);
    }

    fn fill(&mut self, offset: usize, total: usize, songs: Vec<Song>) -> bool {
        self.in_flight.remove(&(offset / CHUNK));
        self.fresh.insert(offset / CHUNK);
        self.failures = 0;
        self.error = None;
        let resized = self.resize(total);
        for (slot, song) in self.slots.iter_mut().skip(offset).zip(songs) {
            *slot = Some(song);
        }
        let arranged = self.order.is_some();
        if arranged {
            self.arrange();
        }
        resized || arranged
    }

    /// Whether all rows have to be drawn again, not just these.
    pub fn fill_playlist(&mut self, offset: usize, total: usize, items: Vec<PlaylistItem>) -> bool {
        if self.overtaken.remove(&(offset / CHUNK)) {
            return false;
        }
        let songs = items.iter().map(Song::from_playlist_item).collect();
        let all = self.fill(offset, total, songs);
        self.raw.insert(offset / CHUNK, items);
        all
    }

    pub fn fill_songs(&mut self, offset: usize, total: usize, songs: Vec<Song>) -> bool {
        // The newest liked song is first. More of them than before means new
        // ones on top, and the others move down.
        let on_top = self.kind == Kind::Liked && self.sized && offset == 0 && self.fresh.is_empty();
        let new = if on_top {
            total.saturating_sub(self.slots.len())
        } else {
            0
        };
        if new > 0 {
            self.slots.splice(0..0, vec![None; new]);
            let first = self.next_id;
            self.next_id += new as u64;
            self.ids.splice(0..0, first..self.next_id);
        }
        self.fill(offset, total, songs) || new > 0
    }

    /// Songs known from before, until Spotify names them. What it has named
    /// already stays.
    pub fn adopt_known(&mut self, songs: Vec<Option<Song>>) -> bool {
        if songs.is_empty() || (self.sized && self.slots.len() != songs.len()) {
            return false;
        }
        self.resize(songs.len());
        for (slot, song) in self.slots.iter_mut().zip(songs) {
            if slot.is_none() {
                *slot = song;
            }
        }
        self.arrange();
        true
    }

    /// All songs of the page at once. A row that stays keeps its id.
    pub fn adopt_files(&mut self, songs: Vec<Song>) {
        let rows = self.slots.iter().zip(&self.ids);
        let known: HashMap<&str, u64> = rows
            .filter_map(|(song, &id)| Some((song.as_ref()?.uri.as_str(), id)))
            .collect();
        let mut ids = Vec::with_capacity(songs.len());
        for song in &songs {
            ids.push(known.get(song.uri.as_str()).copied().unwrap_or_else(|| {
                self.next_id += 1;
                self.next_id - 1
            }));
        }
        self.ids = ids;
        self.slots = songs.into_iter().map(Some).collect();
        self.sized = true;
        self.error = None;
        self.lay_out();
    }

    /// Songs of a folder that are listed here can be played while they are
    /// in it. The positions that changed.
    pub fn know_files(&mut self, files: &HashMap<String, Song>) -> Vec<usize> {
        if self.kind == Kind::Local {
            return Vec::new();
        }
        let mut changed = Vec::new();
        for (position, slot) in self.slots.iter_mut().enumerate() {
            let Some(song) = slot.as_mut().filter(|song| is_file(&song.uri)) else {
                continue;
            };
            let file = files.get(&song.uri);
            let image = file.and_then(|file| file.image.clone());
            if song.playable != file.is_some() || song.image != image {
                song.playable = file.is_some();
                song.image.clone_from(&image);
                song.large_image = image;
                changed.push(position);
            }
        }
        changed
    }

    /// Songs of an album come without their album.
    pub fn fill_album(&mut self, offset: usize, total: usize, tracks: &[Track]) -> bool {
        let songs = tracks
            .iter()
            .map(|track| Song {
                album: filled(&self.title),
                album_uri: Some(self.uri.clone()),
                image: self.image.clone(),
                large_image: self.image.clone(),
                ..Song::from_track(track)
            })
            .collect();
        self.fill(offset, total, songs)
    }

    pub fn fill_episodes(&mut self, offset: usize, total: usize, episodes: &[Episode]) -> bool {
        let songs = episodes
            .iter()
            .map(|episode| {
                let mut song = Song::from_item(&PlayableItem::Episode(episode.clone()));
                if song.artists.is_empty() {
                    song.artists.clone_from(&self.title);
                }
                song.album = filled(&self.title);
                song.album_uri = Some(self.uri.clone());
                song.image = song.image.or_else(|| self.image.clone());
                song.large_image = song.large_image.or_else(|| self.image.clone());
                song.added_at.clone_from(&episode.release_date);
                song
            })
            .collect();
        self.fill(offset, total, songs)
    }

    /// Whether an episode is finished.
    pub fn finish(&mut self, uri: &str, finished: bool) {
        let changed = if finished {
            self.finished.insert(uri.to_string())
        } else {
            self.finished.remove(uri)
        };
        if changed && self.unplayed {
            self.arrange();
        }
    }

    /// The whole playlist as Spotify sent it, once every part has arrived in
    /// this read. Taken only once.
    pub fn take_for_disk(&mut self) -> Option<(String, Vec<PlaylistItem>)> {
        let parts = self.slots.len().div_ceil(CHUNK);
        if self.kind != Kind::Playlist || parts == 0 || self.raw.len() < parts {
            return None;
        }
        let snapshot = self.snapshot.clone()?;
        let items: Vec<PlaylistItem> = std::mem::take(&mut self.raw)
            .into_values()
            .flatten()
            .collect();
        (items.len() == self.slots.len()).then_some((snapshot, items))
    }

    pub fn failed(&mut self, offset: usize, message: String, now: Instant) {
        if self.overtaken.remove(&(offset / CHUNK)) {
            return;
        }
        self.in_flight.remove(&(offset / CHUNK));
        self.failures += 1;
        if self.failures < RETRIES {
            self.retry_at = Some(now + RETRY);
        } else if !self.sized {
            self.error = Some(message);
        }
    }

    /// The parts to ask for now: what is on screen, then its surroundings,
    /// then the rest. They count as asked for from here on.
    pub fn wanted(&mut self) -> Vec<usize> {
        if self.failures >= RETRIES
            || self.retry_at.is_some()
            || matches!(self.kind, Kind::Artist | Kind::Local)
            || self.editing > 0
        {
            return Vec::new();
        }
        let mut wanted = Vec::new();
        if !self.sized {
            // An album's first songs come with its header.
            if self.kind != Kind::Album {
                wanted.push(0);
            }
        } else {
            let parts = self.slots.len().div_ceil(CHUNK);
            let seen: BTreeSet<usize> = self
                .positions_around(0)
                .into_iter()
                .map(|position| position / CHUNK)
                .collect();
            let around = seen
                .iter()
                .flat_map(|&part| [part + 1, part.saturating_sub(1)]);
            wanted.extend(self.needed.iter().copied());
            wanted.extend(seen.iter().copied());
            wanted.extend(around);
            if self.slots.len() <= LOAD_ALL || self.order.is_some() || self.all {
                wanted.extend(0..parts);
            }
            wanted.retain(|&part| part < parts);
            // Rows from disk show already. The header is about to say whether
            // they are right, so only gaps are worth asking for before it does.
            if self.cached.is_some() && !self.header_read {
                wanted.retain(|&part| {
                    self.slots
                        .iter()
                        .skip(part * CHUNK)
                        .take(CHUNK)
                        .any(Option::is_none)
                });
            }
        }
        self.ask(wanted)
    }

    /// Where the parts start that are neither here nor on their way.
    fn ask(&mut self, wanted: Vec<usize>) -> Vec<usize> {
        let mut asked = Vec::new();
        for part in wanted {
            if self.in_flight.len() >= IN_FLIGHT {
                break;
            }
            if !self.fresh.contains(&part) && self.in_flight.insert(part) {
                asked.push(part * CHUNK);
            }
        }
        asked
    }

    /// The header could not be read: stop waiting for it to vouch for what
    /// came from disk, and ask for the songs themselves.
    pub fn header_failed(&mut self) {
        self.header_read = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(name: &str) -> Track {
        Track {
            uri: format!("spotify:track:{name}"),
            name: name.to_string(),
            duration_ms: 1_000,
            ..Track::default()
        }
    }

    fn items(names: &[&str]) -> Vec<PlaylistItem> {
        names
            .iter()
            .map(|name| PlaylistItem {
                item: Some(PlayableItem::Track(track(name))),
                ..PlaylistItem::default()
            })
            .collect()
    }

    fn many(from: usize, count: usize) -> Vec<PlaylistItem> {
        let names: Vec<String> = (from..from + count).map(|n| format!("song {n}")).collect();
        items(&names.iter().map(String::as_str).collect::<Vec<_>>())
    }

    fn page() -> Page {
        Page::new("spotify:playlist:abc", 1, Instant::now()).unwrap()
    }

    #[test]
    fn an_address_that_is_no_page_opens_nothing() {
        assert!(Page::new("spotify:track:abc", 1, Instant::now()).is_none());
        assert!(Page::new("nonsense", 1, Instant::now()).is_none());
        assert_eq!(
            Page::new(LIKED, 1, Instant::now()).unwrap().kind,
            Kind::Liked
        );
    }

    #[test]
    fn what_is_on_screen_loads_first() {
        let mut page = page();
        assert_eq!(page.wanted(), [0]);
        assert!(page.wanted().is_empty(), "asked for once");
        assert!(page.fill_playlist(0, 2_000, many(0, 50)));
        page.show(1_000, 1_020);
        assert_eq!(page.wanted(), [1_000, 1_050, 950]);
        assert!(!page.fill_playlist(1_000, 2_000, many(1_000, 50)));
        assert!(
            page.wanted().is_empty(),
            "a long page loads where it is seen"
        );
        assert_eq!(page.song(1_000).unwrap().name, "song 1000");
        assert!(page.song(900).is_none());
    }

    #[test]
    fn a_short_page_loads_whole_and_is_kept_on_disk_once() {
        let mut page = page();
        page.adopt_playlist(&Playlist {
            snapshot_id: Some("one".to_string()),
            ..Playlist::default()
        });
        page.wanted();
        page.fill_playlist(0, 120, many(0, 50));
        assert_eq!(page.wanted(), [50, 100]);
        page.fill_playlist(50, 120, many(50, 50));
        assert!(page.take_for_disk().is_none());
        assert_eq!(page.duration_ms(), None);
        page.fill_playlist(100, 120, many(100, 20));
        assert_eq!(page.duration_ms(), Some(120_000));
        let (snapshot, items) = page.take_for_disk().unwrap();
        assert_eq!((snapshot.as_str(), items.len()), ("one", 120));
        assert!(page.take_for_disk().is_none());
    }

    #[test]
    fn rows_from_disk_are_not_asked_for_again_while_they_are_right() {
        let mut page = page();
        assert!(page.adopt_cache(Some("one".to_string()), &many(0, 120), 120));
        assert!(!page.is_loading());
        assert!(page.wanted().is_empty(), "the header decides");
        page.adopt_playlist(&Playlist {
            snapshot_id: Some("one".to_string()),
            ..Playlist::default()
        });
        assert!(page.wanted().is_empty());
    }

    #[test]
    fn rows_from_disk_stay_until_the_changed_ones_arrive() {
        let mut page = page();
        page.adopt_cache(Some("one".to_string()), &many(0, 60), 60);
        page.adopt_playlist(&Playlist {
            snapshot_id: Some("two".to_string()),
            ..Playlist::default()
        });
        assert_eq!(page.song(0).unwrap().name, "song 0");
        assert_eq!(page.wanted(), [0, 50]);
        page.fill_playlist(0, 60, many(500, 50));
        assert_eq!(page.song(0).unwrap().name, "song 500");
        assert_eq!(page.song(55).unwrap().name, "song 55");
    }

    #[test]
    fn a_cache_that_arrives_after_a_newer_header_is_left_alone() {
        let mut page = page();
        page.adopt_playlist(&Playlist {
            snapshot_id: Some("two".to_string()),
            ..Playlist::default()
        });
        assert!(!page.adopt_cache(Some("one".to_string()), &many(0, 60), 60));
        assert!(page.is_loading());
    }

    #[test]
    fn sorting_and_filtering_keep_each_rows_id() {
        let mut page = page();
        page.fill_playlist(0, 4, items(&["b", "C", "a", "ab"]));
        page.sort = Sort::Title;
        page.arrange();
        assert_eq!(page.view(), [2, 3, 0, 1]);
        page.descending = true;
        page.arrange();
        assert_eq!(page.view(), [1, 0, 3, 2]);
        page.filter = " A ".to_string();
        page.arrange();
        assert_eq!(page.view(), [3, 2]);
        assert_eq!(page.row_position("r3"), Some(3));
        assert_eq!(page.row_position("r4"), None);
        page.filter.clear();
        page.sort = Sort::Custom;
        page.descending = false;
        page.arrange();
        assert!(page.in_own_order());
    }

    #[test]
    fn a_filter_loads_a_long_page_whole() {
        let mut page = page();
        page.fill_playlist(0, 1_000, many(0, 50));
        page.fill_playlist(50, 1_000, many(50, 50));
        assert!(page.wanted().is_empty());
        page.filter = "song 9".to_string();
        page.arrange();
        assert_eq!(page.wanted().len(), IN_FLIGHT);
    }

    #[test]
    fn a_page_that_cannot_load_says_so_after_a_few_tries() {
        let mut page = page();
        let now = Instant::now();
        for _ in 0..RETRIES {
            assert!(page.error.is_none());
            page.retry_at = None;
            assert_eq!(page.wanted(), [0]);
            page.failed(0, "No answer".to_string(), now);
        }
        assert_eq!(page.error.as_deref(), Some("No answer"));
        page.restart(2, now);
        assert_eq!(page.wanted(), [0]);
    }

    #[test]
    fn a_local_file_is_listed_but_not_playable() {
        let mut page = page();
        let mut list = items(&["here", "file"]);
        list[1].is_local = true;
        page.fill_playlist(0, 2, list);
        assert!(page.song(0).unwrap().playable);
        assert!(!page.song(1).unwrap().playable);
    }

    fn files(names: &[&str]) -> Vec<Song> {
        let file = |name: &&str| Song {
            uri: format!("spotify:local:::{name}:5"),
            name: name.to_string(),
            image: Some(format!("cover of {name}")),
            playable: true,
            added_at: Some(format!("2026-12-0{}T00:00:00Z", name.len())),
            ..Song::default()
        };
        names.iter().map(file).collect()
    }

    #[test]
    fn local_files_show_the_newest_first_and_keep_their_rows() {
        let mut page = Page::new(LOCAL, 1, Instant::now()).unwrap();
        assert!(page.is_loading());
        assert!(page.wanted().is_empty());
        page.adopt_files(files(&["a", "bb"]));
        assert_eq!(
            (page.title.as_str(), page.view()),
            ("Local Files", vec![1, 0])
        );
        let kept = page.row_id(1);
        page.adopt_files(files(&["ccc", "bb"]));
        assert_eq!(page.row_id(1), kept);
        assert_ne!(page.row_id(0), page.row_id(1));
        page.only = Some(HashSet::from(["spotify:local:::bb:5".to_string()]));
        page.arrange();
        assert_eq!(page.view(), [1]);
    }

    #[test]
    fn a_local_row_plays_while_its_file_is_in_the_folder() {
        let mut page = page();
        page.fill_songs(0, 2, files(&["a", "bb"]));
        let known = files(&["bb"]).into_iter();
        let known = known.map(|song| (song.uri.clone(), song)).collect();
        assert_eq!(page.know_files(&known), [0]);
        assert!(!page.song(0).unwrap().playable && page.song(1).unwrap().playable);
        assert!(page.know_files(&known).is_empty());
        assert_eq!(page.know_files(&HashMap::new()), [1]);
        assert_eq!(page.song(1).unwrap().image, None);
    }

    fn by(names: &[&str]) -> Vec<ArtistRef> {
        names
            .iter()
            .map(|name| ArtistRef {
                id: Some(name.to_lowercase()),
                name: name.to_string(),
                uri: None,
            })
            .collect()
    }

    #[test]
    fn a_song_by_several_artists_names_each_with_their_page() {
        let song = Song::from_track(&Track {
            artists: by(&["One", "Two"]),
            ..track("a")
        });
        assert_eq!(song.artists, "One, Two");
        assert_eq!(song.artist_uri.as_deref(), Some("spotify:artist:one"));
        let artist = |name: &str, uri: &str| Artist {
            name: name.to_string(),
            uri: Some(uri.to_string()),
        };
        assert_eq!(
            song.by,
            [
                artist("One", "spotify:artist:one"),
                artist("Two", "spotify:artist:two")
            ]
        );
        let alone = Song::from_track(&Track {
            artists: by(&["One"]),
            ..track("a")
        });
        assert!(alone.by.is_empty(), "one artist needs no list");

        // The engine may name them without their pages, which come later.
        let mut bare = song.clone();
        bare.by.iter_mut().for_each(|artist| artist.uri = None);
        assert!(bare.fill_links(&song));
        assert_eq!(bare.by, song.by);
        assert!(!bare.fill_links(&song));
    }
}
