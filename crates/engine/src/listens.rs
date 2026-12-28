//! Every play made here, for the listener's own statistics.
//!
//! The history keeps the newest plays in memory. This is the whole list, a
//! line for each play at the end of a file, read only when it is asked for.
//! A thread of its own does both, in order, so neither starting nor playing
//! waits for it. It never leaves this computer.

use std::collections::{HashMap, HashSet};
use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};

use crate::api::models::{Album, ArtistRef, Image, PlayHistory, Track, pick_image};
use crate::history::History;
use crate::places::{Item, Kind, Place, Section, Style};

/// Songs, artists and albums at the top.
const TOP: usize = 50;
const COVER: u32 = 300;

/// One play. The short names keep the file small.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Listen {
    /// Seconds since 1970.
    #[serde(rename = "t")]
    at: i64,
    #[serde(rename = "d", default)]
    duration_ms: u32,
    #[serde(rename = "s")]
    song: String,
    #[serde(rename = "n", default)]
    name: String,
    /// Address and name.
    #[serde(rename = "a", default)]
    artists: Vec<(String, String)>,
    /// Address, name and cover.
    #[serde(rename = "l", default, skip_serializing_if = "Option::is_none")]
    album: Option<(String, String, Option<String>)>,
    /// What it was played from.
    #[serde(rename = "c", default, skip_serializing_if = "Option::is_none")]
    context: Option<String>,
}

impl Listen {
    fn of(play: &PlayHistory) -> Option<Self> {
        let at = play.played_at.as_deref()?.parse::<Timestamp>().ok()?;
        let track = &play.track;
        let artist = |artist: &ArtistRef| {
            let uri = artist.uri.clone().unwrap_or_default();
            (uri, artist.name.clone())
        };
        let album = track.album.as_ref().filter(|album| !album.uri.is_empty());
        Some(Self {
            at: at.as_second(),
            duration_ms: track.duration_ms,
            song: track.uri.clone(),
            name: track.name.clone(),
            artists: track.artists.iter().map(artist).collect(),
            album: album.map(|album| {
                let cover = pick_image(&album.images, COVER).map(str::to_string);
                (album.uri.clone(), album.name.clone(), cover)
            }),
            context: play.context.as_ref().map(|context| context.uri.clone()),
        })
    }

    fn track(&self) -> Track {
        let artist = |(uri, name): &(String, String)| ArtistRef {
            uri: (!uri.is_empty()).then(|| uri.clone()),
            name: name.clone(),
            ..ArtistRef::default()
        };
        Track {
            uri: self.song.clone(),
            name: self.name.clone(),
            duration_ms: self.duration_ms,
            artists: self.artists.iter().map(artist).collect(),
            album: self.album.as_ref().map(|(uri, name, cover)| Album {
                uri: uri.clone(),
                name: name.clone(),
                images: cover
                    .iter()
                    .map(|url| Image {
                        url: url.clone(),
                        ..Image::default()
                    })
                    .collect(),
                ..Album::default()
            }),
            ..Track::default()
        }
    }
}

struct Store {
    file: PathBuf,
    /// The plays from before there was a file.
    history: PathBuf,
}

impl Store {
    fn append(&self, listens: &[Listen]) -> std::io::Result<()> {
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut text = String::new();
        for listen in listens {
            text += &serde_json::to_string(listen)?;
            text.push('\n');
        }
        let mut options = OpenOptions::new();
        options.create(true).append(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            // What someone listened to is theirs.
            options.mode(0o600);
        }
        options.open(&self.file)?.write_all(text.as_bytes())
    }

    /// Starts the file with what the history still knows.
    fn begin(&self) {
        if self.file.exists() {
            return;
        }
        let history = History::load(&self.history);
        let plays = history.plays().iter().rev().filter_map(Listen::of);
        if let Err(error) = self.append(&plays.collect::<Vec<_>>()) {
            log::warn!("the list of plays could not be started: {error}");
        }
    }

    fn add(&self, play: &PlayHistory) {
        self.begin();
        let Some(listen) = Listen::of(play) else {
            return;
        };
        if let Err(error) = self.append(&[listen]) {
            log::warn!("a play could not be written down: {error}");
        }
    }

    /// Leaves an empty file, so that the history is not read into it again.
    fn clear(&self) {
        if let Some(folder) = self.file.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        if let Err(error) = std::fs::write(&self.file, "") {
            log::warn!("the list of plays could not be cleared: {error}");
        }
    }

    /// Every play, the oldest first. A line cut short is left out.
    fn all(&self) -> Vec<Listen> {
        self.begin();
        let Ok(file) = std::fs::File::open(&self.file) else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut listens: Vec<Listen> = BufReader::new(file)
            .split(b'\n')
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_slice(&line).ok())
            // The newest play can be in the history as well.
            .filter(|listen: &Listen| seen.insert((listen.at, listen.song.clone())))
            .collect();
        listens.sort_by_key(|listen| listen.at);
        listens
    }
}

type Job = Box<dyn FnOnce(&Store) + Send>;

/// The list, from anywhere. What is asked of it happens in order.
pub struct Listens {
    jobs: mpsc::Sender<Job>,
}

impl Listens {
    pub fn new(file: &Path, history: &Path) -> Self {
        let store = Store {
            file: file.to_path_buf(),
            history: history.to_path_buf(),
        };
        let (jobs, asked) = mpsc::channel::<Job>();
        let spawned = std::thread::Builder::new()
            .name("spotium-listens".to_string())
            .spawn(move || {
                while let Ok(job) = asked.recv() {
                    job(&store);
                }
            });
        if let Err(error) = spawned {
            log::warn!("plays will not be counted: {error}");
        }
        Self { jobs }
    }

    fn ask(&self, job: impl FnOnce(&Store) + Send + 'static) {
        let _ = self.jobs.send(Box::new(job));
    }

    pub fn add(&self, play: PlayHistory) {
        self.ask(move |store| store.add(&play));
    }

    pub fn clear(&self) {
        self.ask(Store::clear);
    }

    /// The statistics of a span: `week`, `month`, `year`, or else all of it.
    pub fn stats(&self, span: String, done: impl FnOnce(Place) + Send + 'static) {
        self.ask(move |store| {
            let zone = TimeZone::system();
            done(stats(&store.all(), &span, Timestamp::now(), &zone));
        });
    }

    /// When each thing was last played from, in milliseconds since 1970.
    pub fn played(&self, done: impl FnOnce(HashMap<String, i64>) + Send + 'static) {
        self.ask(move |store| done(played(&store.all())));
    }
}

fn played(listens: &[Listen]) -> HashMap<String, i64> {
    let mut played = HashMap::new();
    for listen in listens {
        let album = listen.album.as_ref().map(|(uri, ..)| uri);
        let artist = listen.artists.first().map(|(uri, _)| uri);
        let uris = [listen.context.as_ref(), album, artist];
        for uri in uris.into_iter().flatten().filter(|uri| !uri.is_empty()) {
            // They come in order, so the last one stays.
            played.insert(uri.clone(), listen.at * 1000);
        }
    }
    played
}

/// Counts, the most first. Among equals, what was played last.
struct Counts<'a, T> {
    of: HashMap<&'a str, (u64, i64, T)>,
}

impl<'a, T> Counts<'a, T> {
    fn new() -> Self {
        Self { of: HashMap::new() }
    }

    fn add(&mut self, key: &'a str, at: i64, what: T) {
        let entry = self.of.entry(key).or_insert((0, at, what));
        entry.0 += 1;
        entry.1 = entry.1.max(at);
    }

    fn top(self) -> impl Iterator<Item = (&'a str, u64, T)> {
        let mut all: Vec<_> = self.of.into_iter().collect();
        all.sort_by_key(|(key, (count, at, _))| (std::cmp::Reverse((*count, *at)), *key));
        let all = all.into_iter().take(TOP);
        all.map(|(key, (count, _, what))| (key, count, what))
    }
}

fn times(count: u64) -> String {
    match count {
        1 => "1 play".to_string(),
        count => format!("{count} plays"),
    }
}

fn length(ms: u64) -> String {
    let minutes = ms / 60_000;
    match (minutes / 60, minutes % 60) {
        (0, minutes) => format!("{minutes} min"),
        (hours, minutes) => format!("{hours} h {minutes} min"),
    }
}

/// How many days in a row there was music, up to today or yesterday.
fn days_in_a_row(days: &HashSet<Date>, today: Date) -> usize {
    let first = if days.contains(&today) {
        Some(today)
    } else {
        today.yesterday().ok()
    };
    std::iter::successors(first, |day| day.yesterday().ok())
        .take_while(|day| days.contains(day))
        .count()
}

fn stats(listens: &[Listen], span: &str, now: Timestamp, zone: &TimeZone) -> Place {
    let mut place = Place::default();
    if listens.is_empty() {
        return place;
    }
    let days = match span {
        "week" => Some(7),
        "month" => Some(30),
        "year" => Some(365),
        _ => None,
    };
    let since = days.map_or(i64::MIN, |days: i64| now.as_second() - days * 86_400);
    let from = listens.partition_point(|listen| listen.at < since);
    let these = &listens[from..];

    let date = |at: i64| Timestamp::from_second(at).map(|at| at.to_zoned(zone.clone()).date());
    let all_days = listens.iter().filter_map(|listen| date(listen.at).ok());
    let row = days_in_a_row(&all_days.collect(), now.to_zoned(zone.clone()).date());

    let mut songs = Counts::new();
    let mut artists = Counts::new();
    let mut albums = Counts::new();
    for listen in these {
        songs.add(&listen.song, listen.at, listen);
        for (uri, name) in listen.artists.iter().filter(|(uri, _)| !uri.is_empty()) {
            artists.add(uri, listen.at, name);
        }
        if let Some((uri, name, cover)) = &listen.album {
            let by = listen.artists.first().map(|(_, name)| name);
            albums.add(uri, listen.at, (name, cover, by));
        }
    }
    let time = these.iter().map(|listen| u64::from(listen.duration_ms));
    place.text = Some("Counts what you play in Spotium on this computer.".to_string());
    place.facts = vec![
        ("Songs played".to_string(), these.len().to_string()),
        ("Different songs".to_string(), songs.of.len().to_string()),
        ("Time".to_string(), length(time.sum())),
        ("Days in a row".to_string(), row.to_string()),
    ];

    let (mut tracks, mut plays) = (Vec::new(), Vec::new());
    for (_, count, listen) in songs.top() {
        tracks.push(listen.track());
        plays.push(count);
    }
    let artists = artists.top().map(|(uri, count, name)| Item {
        uri: uri.to_string(),
        kind: Kind::Artist,
        title: name.clone(),
        subtitle: Some(times(count)),
        ..Item::default()
    });
    let albums = albums.top().map(|(uri, count, (name, cover, by))| Item {
        uri: uri.to_string(),
        kind: Kind::Album,
        title: name.clone(),
        subtitle: by.cloned(),
        detail: Some(times(count)),
        image: cover.clone(),
        ..Item::default()
    });
    let sections = [
        Section {
            plays,
            ..Section::songs("songs", "Top songs", tracks)
        },
        Section::new("artists", "Top artists", Style::Shelf, artists.collect()),
        Section::new("albums", "Top albums", Style::Shelf, albums.collect()),
    ];
    place.sections = sections
        .into_iter()
        .filter(|section| !section.is_empty())
        .collect();
    place
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::Context;

    const DAY: i64 = 86_400;

    fn play(song: &str, artist: &str, at: i64) -> PlayHistory {
        PlayHistory {
            track: Track {
                uri: format!("spotify:track:{song}"),
                name: song.to_string(),
                duration_ms: 180_000,
                artists: vec![ArtistRef {
                    uri: Some(format!("spotify:artist:{artist}")),
                    name: artist.to_string(),
                    ..ArtistRef::default()
                }],
                album: Some(Album {
                    uri: format!("spotify:album:{artist}"),
                    name: "Album".to_string(),
                    ..Album::default()
                }),
                ..Track::default()
            },
            played_at: Some(Timestamp::from_second(at).unwrap().to_string()),
            context: Some(Context {
                uri: "spotify:playlist:p".to_string(),
                kind: "playlist".to_string(),
            }),
        }
    }

    #[test]
    fn a_span_has_its_own_top() {
        let now = Timestamp::from_second(1_000 * DAY + 3_600).unwrap();
        let today = now.as_second();
        let plays = [
            play("old", "x", today - 400 * DAY),
            play("old", "x", today - 399 * DAY),
            play("old", "x", today - 398 * DAY),
            play("a", "x", today - 2 * DAY),
            play("a", "x", today - DAY),
            play("b", "y", today - DAY),
        ];
        let listens: Vec<Listen> = plays.iter().filter_map(Listen::of).collect();
        let of = |span: &str| stats(&listens, span, now, &TimeZone::UTC);
        let week = of("week");
        assert_eq!(week.facts[0].1, "3");
        assert_eq!(week.facts[2].1, "9 min");
        assert_eq!(week.facts[3].1, "2", "yesterday and the day before");
        assert_eq!(week.sections[0].songs[0].name, "a");
        assert_eq!(week.sections[0].plays, [2, 1]);
        assert_eq!(
            week.sections[1].items[0].subtitle.as_deref(),
            Some("2 plays")
        );
        let all = of("all");
        assert_eq!(all.sections[0].songs[0].name, "old");
        assert_eq!(all.sections[1].items[0].title, "x");
        assert_eq!(stats(&[], "all", now, &TimeZone::UTC), Place::default());
        let played = played(&listens);
        assert_eq!(played["spotify:playlist:p"], (today - DAY) * 1000);
        assert_eq!(played["spotify:artist:x"], (today - DAY) * 1000);
    }

    #[test]
    fn plays_are_added_to_what_the_history_had() {
        let folder = std::env::temp_dir().join(format!("spotium-listens-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        let history = folder.join("history.json");
        let known = vec![play("b", "x", 200), play("a", "x", 100)];
        std::fs::write(&history, serde_json::to_string(&known).unwrap()).unwrap();
        let store = Store {
            file: folder.join("listens.jsonl"),
            history,
        };
        let names = |store: &Store| -> Vec<String> {
            store.all().into_iter().map(|listen| listen.name).collect()
        };
        store.add(&play("b", "x", 200));
        store.add(&play("c", "x", 300));
        assert_eq!(names(&store), ["a", "b", "c"], "each play once");
        let mut file = OpenOptions::new().append(true).open(&store.file).unwrap();
        file.write_all(b"{\"t\": 4, \"s\"").unwrap();
        assert_eq!(names(&store).len(), 3, "without the line cut short");
        store.clear();
        assert!(names(&store).is_empty(), "nor what the history had");
        std::fs::remove_dir_all(folder).unwrap();
    }
}
