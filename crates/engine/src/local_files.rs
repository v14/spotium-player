//! The songs in the local files folder, as a page lists them, and what a
//! file says about itself before it is imported to the account.
//!
//! Everything here waits for the disk, so it runs off the UI thread.

use std::collections::HashMap;
use std::fs::{File, Metadata};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use librespot_core::SpotifyUri;
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, StandardTagKey};
use symphonia::core::probe::Hint;

use crate::api::models::{PlayableItem, Track};
use crate::local_tags;

/// Files that hold sound. Not all of them can be played or imported.
pub const KINDS: &[&str] = &[
    "mp3", "m4a", "mp4", "m4p", "flac", "wav", "aif", "aiff", "ogg", "oga", "opus", "aac", "wma",
];

/// A song in the folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Song {
    /// The `spotify:local:` address it plays for.
    pub uri: String,
    pub path: PathBuf,
    pub title: String,
    pub artists: String,
    pub album: Option<String>,
    pub duration_ms: u32,
    /// The address of the picture in it.
    pub image: Option<String>,
    /// When it came to be, in milliseconds since 1970.
    pub added_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The newest first.
    pub songs: Vec<Song>,
    /// Files with sound that cannot be played.
    pub skipped: usize,
    /// The files were looked into for their pictures.
    pub whole: bool,
}

/// What a file says about itself, to be imported.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    pub path: PathBuf,
    /// Its own title, or its name without the ending.
    pub title: String,
    pub artists: String,
    pub album: Option<String>,
    pub duration_ms: u64,
    pub image: Option<String>,
    /// The address it has as a local file.
    pub uri: String,
}

/// Whether the file at a path has a picture, as long as it stays the same.
type Pictures = HashMap<PathBuf, (u64, Option<SystemTime>, bool)>;

static PICTURES: LazyLock<Mutex<Pictures>> = LazyLock::new(Default::default);

fn stamp(about: Option<&Metadata>) -> (u64, Option<SystemTime>) {
    about.map_or((0, None), |about| (about.len(), about.modified().ok()))
}

/// Whether a file has a picture, if that was looked up already.
fn known_picture(path: &Path, about: Option<&Metadata>) -> Option<bool> {
    let pictures = PICTURES.lock().unwrap_or_else(PoisonError::into_inner);
    let (len, modified, has) = pictures.get(path)?;
    ((*len, *modified) == stamp(about)).then_some(*has)
}

fn look_for_picture(path: &Path, about: Option<&Metadata>) -> bool {
    let has = local_tags::picture(path).is_some_and(|picture| !picture.is_empty());
    let (len, modified) = stamp(about);
    let mut pictures = PICTURES.lock().unwrap_or_else(PoisonError::into_inner);
    pictures.insert(path.to_path_buf(), (len, modified, has));
    has
}

fn file_title(path: &Path) -> String {
    let name = path.file_stem().or(path.file_name());
    name.map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What a `spotify:local:` address says about its file.
pub fn track(uri: &str) -> Option<Track> {
    let id = SpotifyUri::from_uri(uri).ok()?;
    match crate::session_reads::local_track(&id, uri.to_string())? {
        PlayableItem::Track(track) => Some(track),
        PlayableItem::Episode(_) => None,
    }
}

/// The same for the same file, however its address was written: other apps
/// write some letters another way.
pub fn key(uri: &str) -> String {
    let plain = uri.replace('+', " ");
    percent_decode_str(&plain)
        .decode_utf8_lossy()
        .to_lowercase()
}

fn song(uri: &SpotifyUri, path: &Path, look: bool, whole: &mut bool) -> Option<Song> {
    let track = track(&uri.to_uri())?;
    let about = std::fs::metadata(path).ok();
    let picture = match known_picture(path, about.as_ref()) {
        Some(has) => has,
        None if look => look_for_picture(path, about.as_ref()),
        None => {
            *whole = false;
            false
        }
    };
    let added = about.and_then(|about| about.created().or_else(|_| about.modified()).ok());
    Some(Song {
        title: match track.name.trim() {
            "" => file_title(path),
            _ => track.name.clone(),
        },
        artists: track.artist_names(),
        album: track.album.map(|album| album.name),
        uri: track.uri,
        path: path.to_path_buf(),
        duration_ms: track.duration_ms,
        image: picture.then(|| local_tags::art_url(path)),
        added_ms: added
            .and_then(|at| at.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |since| since.as_millis() as i64),
    })
}

/// The songs in `folder` and the folders in it, found exactly as the player
/// finds them. Without `look`, the files are not opened for their pictures,
/// and `whole` says whether any was left out for that.
pub fn scan(folder: &Path, look: bool) -> Found {
    let lookup = librespot_playback::local_file::create_local_file_lookup(&[folder.to_path_buf()]);
    let mut whole = true;
    let mut songs: Vec<Song> = lookup
        .iter()
        .filter_map(|(uri, path)| song(uri, path, look, &mut whole))
        .collect();
    songs.sort_by(|a, b| {
        let newest = b.added_ms.cmp(&a.added_ms);
        newest.then_with(|| a.path.cmp(&b.path))
    });
    let sounds = sounds_in(folder);
    Found {
        skipped: sounds.saturating_sub(songs.len()),
        songs,
        whole,
    }
}

fn sounds_in(folder: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    let mut found = 0;
    for entry in entries.flatten() {
        // A link to a folder is not followed: it could lead back here.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            found += sounds_in(&entry.path());
        } else if is_sound(&entry.path()) {
            found += 1;
        }
    }
    found
}

/// Whether a file holds sound, by its name. The Mac's hidden files do not.
pub fn is_sound(path: &Path) -> bool {
    let hidden = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'));
    let ending = path.extension().and_then(|ending| ending.to_str());
    !hidden && ending.is_some_and(|ending| KINDS.contains(&ending.to_lowercase().as_str()))
}

/// Reads a file that is to be imported. `None` when its sound or its length
/// cannot be made out.
pub fn draft(path: &Path) -> Option<Draft> {
    let file = File::open(path).ok()?;
    let source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ending) = path.extension().and_then(|ending| ending.to_str()) {
        hint.with_extension(ending);
    }
    let mut probed = symphonia::default::get_probe()
        .format(
            &hint,
            source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;
    let mut draft = Draft {
        path: path.to_path_buf(),
        ..Draft::default()
    };
    if let Some(mut tags) = probed.metadata.get()
        && let Some(tags) = tags.skip_to_latest()
    {
        draft.take(tags);
    }
    if let Some(tags) = probed.format.metadata().skip_to_latest() {
        draft.take(tags);
    }
    let sound = &probed.format.default_track()?.codec_params;
    let time = sound.time_base?.calc_time(sound.n_frames?);
    draft.duration_ms = time.seconds * 1000 + (time.frac * 1000.0) as u64;
    if draft.duration_ms == 0 {
        return None;
    }
    if draft.title.is_empty() {
        draft.title = file_title(path);
    }
    draft.uri = address(&draft);
    let about = std::fs::metadata(path).ok();
    let picture = known_picture(path, about.as_ref())
        .unwrap_or_else(|| look_for_picture(path, about.as_ref()));
    draft.image = picture.then(|| local_tags::art_url(path));
    Some(draft)
}

impl Draft {
    fn take(&mut self, tags: &MetadataRevision) {
        for tag in tags.tags() {
            let value = tag.value.to_string().trim().to_string();
            if value.is_empty() {
                continue;
            }
            match tag.std_key {
                Some(StandardTagKey::TrackTitle) => self.title = value,
                Some(StandardTagKey::Artist) => self.artists = value,
                Some(StandardTagKey::Album) => self.album = Some(value),
                _ => {}
            }
        }
    }
}

/// The `spotify:local:` address of a file, as the player makes it.
fn address(draft: &Draft) -> String {
    const PLAIN: &AsciiSet = &NON_ALPHANUMERIC
        .remove(b'*')
        .remove(b'-')
        .remove(b'.')
        .remove(b'_');
    let part = |text: &str| {
        utf8_percent_encode(text, PLAIN)
            .to_string()
            .replace("%20", "+")
    };
    format!(
        "spotify:local:{}:{}:{}:{}",
        part(&draft.artists),
        part(draft.album.as_deref().unwrap_or_default()),
        part(&draft.title),
        draft.duration_ms / 1000
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::local_tags::tests::{apic, id3_frame, mp3_with};

    pub(crate) fn text(id: &[u8; 4], text: &str) -> Vec<u8> {
        let mut body = vec![3];
        body.extend(text.as_bytes());
        id3_frame(id, &body)
    }

    pub(crate) struct Folder(pub PathBuf);

    impl Folder {
        pub fn new(name: &str) -> Self {
            let name = format!("spotium-files-{name}-{}", std::process::id());
            let dir = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        pub fn put(&self, name: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            path
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// An mp3 of five seconds: the player needs some frames for its length.
    fn sound(tags: &[Vec<u8>]) -> Vec<u8> {
        // A file without tags has no place for them either.
        let mut file = match tags {
            [] => Vec::new(),
            tags => mp3_with(tags),
        };
        for _ in 0..200 {
            let mut frame = vec![0xff, 0xfb, 0x90, 0x64];
            frame.resize(417, 0);
            file.extend(frame);
        }
        file
    }

    fn tagged(title: &str) -> Vec<u8> {
        sound(&[
            text(b"TIT2", title),
            text(b"TPE1", "Mara & Finn"),
            text(b"TALB", "Attic: Tapes"),
            apic(3, b"cover"),
        ])
    }

    #[test]
    fn a_folder_is_listed_with_what_the_files_say() {
        let folder = Folder::new("scan");
        folder.put("Paper Boats.mp3", &tagged("Paper Boats"));
        folder.put("deeper/plain.mp3", &sound(&[text(b"TPE1", "Finn")]));
        folder.put("deeper/no sound.m4a", b"nothing");
        folder.put("._Paper Boats.mp3", b"a Mac's own");
        folder.put("words.txt", b"words");

        let quick = scan(&folder.0, false);
        assert_eq!(
            (quick.songs.len(), quick.skipped, quick.whole),
            (2, 1, false)
        );
        assert!(quick.songs.iter().all(|song| song.image.is_none()));

        let found = scan(&folder.0, true);
        assert!(found.whole);
        let of = |title: &str| found.songs.iter().find(|song| song.title == title);
        let boats = of("Paper Boats").unwrap();
        assert_eq!(boats.artists, "Mara & Finn");
        assert_eq!(boats.album.as_deref(), Some("Attic: Tapes"));
        assert!(boats.uri.starts_with("spotify:local:Mara+%26+Finn:"));
        assert!(boats.added_ms > 0);
        let picture = boats.image.as_deref().and_then(local_tags::art_path);
        assert_eq!(picture.as_deref(), Some(boats.path.as_path()));
        // Without a title it goes by the name of the file.
        assert_eq!(of("plain").unwrap().image, None);

        // What was looked at once is known from then on.
        assert_eq!(scan(&folder.0, false), found);
    }

    #[test]
    fn a_folder_that_is_gone_is_empty() {
        assert_eq!(
            scan(Path::new("/nowhere/at/all"), true),
            Found {
                whole: true,
                ..Found::default()
            }
        );
    }

    #[test]
    fn a_file_to_import_says_what_it_is() {
        let folder = Folder::new("draft");
        let bare = folder.put("Field recording.mp3", &sound(&[]));
        let boats = draft(&folder.put("a.mp3", &tagged("Paper Boats"))).unwrap();
        assert_eq!(boats.title, "Paper Boats");
        assert_eq!(boats.artists, "Mara & Finn");
        assert!((5_000..5_700).contains(&boats.duration_ms));
        assert_eq!(
            boats.uri,
            "spotify:local:Mara+%26+Finn:Attic%3A+Tapes:Paper+Boats:5"
        );
        assert!(boats.image.is_some());
        let bare = draft(&bare).unwrap();
        assert_eq!((bare.title.as_str(), bare.image), ("Field recording", None));
        assert_eq!(draft(&folder.put("b.mp3", b"no sound")), None);
        assert_eq!(draft(Path::new("/nowhere.mp3")), None);
    }

    /// The player and an import have to agree, or a song would show twice.
    #[test]
    fn the_address_is_the_players() {
        let folder = Folder::new("address");
        let path = folder.put("one.mp3", &tagged("Ünder * the_stairs-1.0 ~ (live)"));
        let found = scan(&folder.0, false);
        assert_eq!(draft(&path).unwrap().uri, found.songs[0].uri);
    }

    #[test]
    fn an_address_is_the_same_however_it_was_written() {
        let ours = "spotify:local:Mara+Field:Caf%C3%A9:It%27s+Late:62";
        let theirs = "spotify:local:Mara%20Field:Caf%c3%a9:It's+Late:62";
        assert_eq!(key(ours), key(theirs));
        assert_ne!(
            key(ours),
            key("spotify:local:Mara+Field:Caf%C3%A9:Its+Late:62")
        );
    }
}
