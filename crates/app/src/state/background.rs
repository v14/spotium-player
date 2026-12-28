//! The picture behind the window: which one, and how it looks. It belongs to
//! this computer and not to the account, so a sign-out leaves it alone.
//!
//! Its settings are in a small file of their own, read field by field: one
//! that a newer version wrote costs only what this one does not know.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::{Out, State};
use crate::background::{MISSING, Tones, is_copy};

const MAX_ZOOM: f64 = 4.0;
const DIM: f64 = 0.15;
const BLUR: f64 = 0.0;

/// Choices by name, the first of them the default.
macro_rules! names {
    ($(#[$about:meta])* $name:ident { $($(#[$one:meta])* $choice:ident = $word:literal,)+ }) => {
        $(#[$about])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum $name {
            $($(#[$one])* $choice,)+
        }

        impl $name {
            const ALL: &[Self] = &[$(Self::$choice),+];

            pub fn name(self) -> &'static str {
                match self {
                    $(Self::$choice => $word,)+
                }
            }

            fn from_name(name: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|one| one.name() == name)
            }
        }

        impl Default for $name {
            fn default() -> Self {
                Self::ALL[0]
            }
        }
    };
}

names! {
    Kind {
        None = "none",
        Image = "image",
        Playing = "playing",
    }
}

names! {
    Place {
        Window = "window",
        Home = "home",
    }
}

names! {
    Effect {
        None = "none",
        Dither = "dither",
        Ascii = "ascii",
        Halftone = "halftone",
        Scanlines = "scanlines",
    }
}

/// A copy of the listener's picture in the app's own folder.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// Its name in the folder, another one for each picture.
    pub file: String,
    pub width: u32,
    pub height: u32,
    pub tones: Tones,
    /// Why it does not show, in words.
    pub problem: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cover {
    pub url: String,
    pub tones: Tones,
}

/// What has to be read, written or looked at, in this order.
#[derive(Debug, PartialEq)]
pub enum Job {
    Save(String),
    Keep { ticket: u64, path: PathBuf },
    Delete(String),
    Look(String),
    Cover(String),
}

#[derive(Debug)]
pub enum Answer {
    Kept {
        ticket: u64,
        kept: Result<Kept, &'static str>,
    },
    Problem {
        file: String,
        problem: &'static str,
    },
    Cover {
        url: String,
        tones: Tones,
    },
}

#[derive(Default)]
pub struct Change {
    pub kind: Option<String>,
    pub place: Option<String>,
    pub effect: Option<String>,
    pub dim: Option<f64>,
    pub blur: Option<f64>,
}

struct Keeping {
    ticket: u64,
    /// Whether it shows once it is kept: not if something else was chosen.
    shows: bool,
}

pub struct Background {
    pub settings: PathBuf,
    pub folder: PathBuf,
    pub kind: Kind,
    pub place: Place,
    pub effect: Effect,
    pub dim: f64,
    pub blur: f64,
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
    pub picture: Option<Kept>,
    pub cover: Option<Cover>,
    pub error: Option<String>,
    /// The cover asked for last, looked at or not.
    wanted: Option<String>,
    keeping: Option<Keeping>,
    tickets: u64,
}

impl Default for Background {
    fn default() -> Self {
        Self::read("", PathBuf::new(), PathBuf::new())
    }
}

fn part(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn zoom(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(1.0, MAX_ZOOM)
    } else {
        1.0
    }
}

impl Background {
    /// Before the window opens, so the first frame has it.
    pub fn load(settings: PathBuf, folder: PathBuf) -> Self {
        let text = match std::fs::read_to_string(&settings) {
            Ok(text) => text,
            Err(error) => {
                if error.kind() != std::io::ErrorKind::NotFound {
                    log::warn!("the background's settings were not read: {error}");
                }
                String::new()
            }
        };
        let mut background = Self::read(&text, settings, folder);
        if let Some(picture) = &background.picture
            && !background.file_of(picture).is_file()
        {
            background.picture = Some(Kept {
                problem: Some(MISSING.to_string()),
                ..picture.clone()
            });
        }
        background
    }

    fn read(text: &str, settings: PathBuf, folder: PathBuf) -> Self {
        let saved: Value = serde_json::from_str(text).unwrap_or_default();
        let word = |key: &str| saved[key].as_str().unwrap_or_default();
        let number = |key: &str, default: f64| saved[key].as_f64().unwrap_or(default);
        let picture = &saved["picture"];
        let side = |key: &str| {
            let side = picture[key].as_u64().unwrap_or(0);
            u32::try_from(side).unwrap_or(0)
        };
        let tone = |key: &str, default| part(picture[key].as_f64().unwrap_or(default));
        let kept = picture["file"]
            .as_str()
            // Its file is deleted in time, so it may only be one of ours.
            .filter(|file| is_copy(file))
            .map(|file| Kept {
                file: file.to_string(),
                width: side("width"),
                height: side("height"),
                tones: Tones {
                    light: tone("light", 1.0),
                    dark: tone("dark", 0.0),
                },
                problem: None,
            });
        Self {
            settings,
            folder,
            kind: Kind::from_name(word("kind")).unwrap_or_default(),
            place: Place::from_name(word("where")).unwrap_or_default(),
            effect: Effect::from_name(word("effect")).unwrap_or_default(),
            dim: part(number("dim", DIM)),
            blur: part(number("blur", BLUR)),
            x: part(number("x", 0.5)),
            y: part(number("y", 0.5)),
            zoom: zoom(number("zoom", 1.0)),
            picture: kept,
            cover: None,
            error: None,
            wanted: None,
            keeping: None,
            tickets: 0,
        }
    }

    fn encode(&self) -> String {
        let picture = self.picture.as_ref().map(|picture| {
            json!({
                "file": picture.file,
                "width": picture.width,
                "height": picture.height,
                "light": picture.tones.light,
                "dark": picture.tones.dark,
            })
        });
        let all = json!({
            "kind": self.kind.name(),
            "where": self.place.name(),
            "effect": self.effect.name(),
            "dim": self.dim,
            "blur": self.blur,
            "x": self.x,
            "y": self.y,
            "zoom": self.zoom,
            "picture": picture,
        });
        format!("{all:#}\n")
    }

    pub fn file_of(&self, picture: &Kept) -> PathBuf {
        self.folder.join(&picture.file)
    }

    pub fn is_keeping(&self) -> bool {
        self.keeping.is_some()
    }
}

impl State {
    fn background_saved(&mut self) {
        self.dirty.background = true;
        let text = self.background.encode();
        self.out.push(Out::Background(Job::Save(text)));
    }

    pub fn background_set(&mut self, change: Change) {
        let background = &mut self.background;
        if let Some(kind) = change.kind.as_deref().and_then(Kind::from_name) {
            background.kind = kind;
            background.error = None;
            if let Some(keeping) = &mut background.keeping {
                keeping.shows = kind == Kind::Image;
            }
        }
        if let Some(place) = change.place.as_deref().and_then(Place::from_name) {
            background.place = place;
        }
        if let Some(effect) = change.effect.as_deref().and_then(Effect::from_name) {
            background.effect = effect;
        }
        if let Some(dim) = change.dim {
            background.dim = part(dim);
        }
        if let Some(blur) = change.blur {
            background.blur = part(blur);
        }
        self.background_saved();
    }

    pub fn background_place(&mut self, x: f64, y: f64, zoomed: f64) {
        let background = &mut self.background;
        (background.x, background.y) = (part(x), part(y));
        background.zoom = zoom(zoomed);
        self.background_saved();
    }

    pub fn background_keep(&mut self, path: PathBuf) {
        let background = &mut self.background;
        background.tickets += 1;
        let ticket = background.tickets;
        background.keeping = Some(Keeping {
            ticket,
            shows: true,
        });
        background.error = None;
        self.dirty.background = true;
        self.out.push(Out::Background(Job::Keep { ticket, path }));
    }

    pub fn background_remove(&mut self) {
        let background = &mut self.background;
        background.keeping = None;
        background.error = None;
        background.kind = Kind::None;
        let old = background.picture.take();
        // Saved first: a file that names a copy never outlives it.
        self.background_saved();
        self.background_drop(old);
    }

    fn background_drop(&mut self, old: Option<Kept>) {
        if let Some(old) = old {
            self.out.push(Out::Background(Job::Delete(old.file)));
        }
    }

    pub fn background_failed(&mut self, id: &str) {
        let shown = self.background.picture.as_ref();
        if shown.is_some_and(|picture| picture.file == id && picture.problem.is_none()) {
            self.out.push(Out::Background(Job::Look(id.to_string())));
        }
    }

    pub fn background_answer(&mut self, answer: Answer) {
        let background = &mut self.background;
        match answer {
            Answer::Kept { ticket, kept } => {
                if background.keeping.as_ref().map(|keeping| keeping.ticket) != Some(ticket) {
                    // Another was chosen since, or none.
                    self.background_drop(kept.ok());
                    return;
                }
                let keeping = background.keeping.take();
                self.dirty.background = true;
                match kept {
                    Ok(kept) => {
                        if keeping.is_some_and(|keeping| keeping.shows) {
                            background.kind = Kind::Image;
                        }
                        (background.x, background.y, background.zoom) = (0.5, 0.5, 1.0);
                        let old = background.picture.replace(kept);
                        self.background_saved();
                        self.background_drop(old);
                    }
                    Err(error) => background.error = Some(error.to_string()),
                }
            }
            Answer::Problem { file, problem } => {
                if let Some(picture) = &mut background.picture
                    && picture.file == file
                {
                    picture.problem = Some(problem.to_string());
                    self.dirty.background = true;
                }
            }
            Answer::Cover { url, tones } => {
                if background.wanted.as_ref() == Some(&url) {
                    background.cover = Some(Cover { url, tones });
                    self.dirty.background = true;
                }
            }
        }
    }

    /// Has the playing song's cover looked at when it is another one.
    pub fn background_follows(&mut self) {
        let playing = self.background.kind == Kind::Playing;
        let song = self.player.song.as_ref().filter(|_| playing);
        let url = song
            .and_then(|song| song.large_image.as_ref().or(song.image.as_ref()))
            // As the interface's own pictures, which come through the cache.
            .filter(|url| url.starts_with("https://"));
        if self.background.wanted.as_ref() == url {
            return;
        }
        let url = url.cloned();
        self.background.wanted.clone_from(&url);
        match url {
            // The last one stays until this one is known.
            Some(url) => self.out.push(Out::Background(Job::Cover(url))),
            None => {
                self.dirty.background |= self.background.cover.take().is_some();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::background::DAMAGED;
    use crate::page::Song;
    use spotium_engine::settings::{ProxyConfig, Settings};

    fn state() -> State {
        State::new(Settings::default(), ProxyConfig::System)
    }

    fn jobs(state: &mut State) -> Vec<Job> {
        let jobs = std::mem::take(&mut state.out).into_iter();
        jobs.filter_map(|out| match out {
            Out::Background(job) => Some(job),
            _ => None,
        })
        .collect()
    }

    fn kept(file: &str) -> Kept {
        Kept {
            file: file.to_string(),
            width: 1_600,
            height: 900,
            tones: Tones {
                light: 0.9,
                dark: 0.1,
            },
            problem: None,
        }
    }

    fn keep(state: &mut State, file: &str) {
        state.background_keep("/pictures/lake.png".into());
        let ticket = state.background.tickets;
        let kept = Ok(kept(file));
        state.background_answer(Answer::Kept { ticket, kept });
    }

    fn file(state: &State) -> Option<&str> {
        let picture = state.background.picture.as_ref();
        picture.map(|picture| picture.file.as_str())
    }

    fn play(state: &mut State, image: Option<&str>) {
        let song = Song {
            uri: "spotify:track:a".to_string(),
            large_image: image.map(str::to_string),
            ..Song::default()
        };
        let now = Instant::now();
        state.player.play(song, None, None, Vec::new(), now);
        state.background_follows();
    }

    #[test]
    fn a_kept_picture_shows_and_is_saved() {
        let mut state = state();
        state.background_keep("/pictures/lake.png".into());
        assert!(state.background.is_keeping());
        assert_eq!(state.background.kind, Kind::None);
        state.background_answer(Answer::Kept {
            ticket: 1,
            kept: Ok(kept("picture-1.jpg")),
        });
        assert!(!state.background.is_keeping());
        assert_eq!(state.background.kind, Kind::Image);
        assert!(state.dirty.background);
        let saved = state.background.encode();
        assert_eq!(
            jobs(&mut state),
            [
                Job::Keep {
                    ticket: 1,
                    path: "/pictures/lake.png".into()
                },
                Job::Save(saved),
            ]
        );
    }

    #[test]
    fn replacing_deletes_the_old_copy_only_once_the_new_one_is_saved() {
        let mut state = state();
        keep(&mut state, "picture-1.jpg");
        state.background_place(0.2, 0.9, 2.0);
        jobs(&mut state);
        keep(&mut state, "picture-2.jpg");
        assert_eq!(file(&state), Some("picture-2.jpg"));
        assert_eq!((state.background.x, state.background.zoom), (0.5, 1.0));
        let jobs = jobs(&mut state);
        assert!(matches!(&jobs[1], Job::Save(text) if text.contains("picture-2.jpg")));
        assert_eq!(jobs[2], Job::Delete("picture-1.jpg".to_string()));
        assert_eq!(jobs.len(), 3);
    }

    #[test]
    fn a_later_choice_wins_and_the_earlier_copy_is_not_left_behind() {
        let mut state = state();
        state.background_keep("/a.png".into());
        state.background_keep("/b.png".into());
        state.background_answer(Answer::Kept {
            ticket: 1,
            kept: Ok(kept("picture-a.jpg")),
        });
        assert_eq!(file(&state), None);
        assert!(state.background.is_keeping());
        assert!(jobs(&mut state).contains(&Job::Delete("picture-a.jpg".to_string())));
        state.background_answer(Answer::Kept {
            ticket: 2,
            kept: Ok(kept("picture-b.jpg")),
        });
        assert_eq!(file(&state), Some("picture-b.jpg"));
    }

    #[test]
    fn a_picture_that_is_refused_leaves_the_one_before() {
        let mut state = state();
        keep(&mut state, "picture-1.jpg");
        jobs(&mut state);
        state.background_keep("/words.txt".into());
        state.background_answer(Answer::Kept {
            ticket: 2,
            kept: Err("Not a picture."),
        });
        assert_eq!(file(&state), Some("picture-1.jpg"));
        assert_eq!(state.background.error.as_deref(), Some("Not a picture."));
        assert_eq!(jobs(&mut state).len(), 1);
        state.background_keep("/lake.png".into());
        assert_eq!(state.background.error, None);
    }

    #[test]
    fn removing_deletes_the_copy_and_stops_one_on_its_way() {
        let mut state = state();
        keep(&mut state, "picture-1.jpg");
        state.background_keep("/b.png".into());
        jobs(&mut state);
        state.background_remove();
        assert_eq!(state.background.kind, Kind::None);
        assert_eq!(file(&state), None);
        let left = jobs(&mut state);
        assert!(matches!(&left[0], Job::Save(text) if !text.contains("picture-1")));
        assert_eq!(left[1], Job::Delete("picture-1.jpg".to_string()));
        state.background_answer(Answer::Kept {
            ticket: 2,
            kept: Ok(kept("picture-2.jpg")),
        });
        assert_eq!(state.background.kind, Kind::None);
        assert_eq!(jobs(&mut state), [Job::Delete("picture-2.jpg".to_string())]);
    }

    #[test]
    fn something_else_chosen_meanwhile_stays_chosen() {
        let mut state = state();
        state.background_keep("/a.png".into());
        state.background_set(Change {
            kind: Some("playing".to_string()),
            ..Change::default()
        });
        state.background_answer(Answer::Kept {
            ticket: 1,
            kept: Ok(kept("picture-1.jpg")),
        });
        assert_eq!(state.background.kind, Kind::Playing);
        assert_eq!(file(&state), Some("picture-1.jpg"));
    }

    #[test]
    fn everything_reads_back() {
        let mut state = state();
        keep(&mut state, "picture-1.jpg");
        state.background_set(Change {
            place: Some("home".to_string()),
            effect: Some("halftone".to_string()),
            dim: Some(0.6),
            blur: Some(7.0),
            ..Change::default()
        });
        state.background_place(0.25, -1.0, 3.0);
        let text = state.background.encode();
        let read = Background::read(&text, PathBuf::new(), PathBuf::new());
        assert_eq!(read.kind, Kind::Image);
        assert_eq!(read.place, Place::Home);
        assert_eq!(read.effect, Effect::Halftone);
        assert_eq!((read.dim, read.blur), (0.6, 1.0));
        assert_eq!((read.x, read.y, read.zoom), (0.25, 0.0, 3.0));
        assert_eq!(read.picture, Some(kept("picture-1.jpg")));
    }

    #[test]
    fn what_is_not_known_in_the_file_is_the_default() {
        let read = |text: &str| Background::read(text, PathBuf::new(), PathBuf::new());
        let odd = read(
            r#"{ "kind": "video", "where": "home", "effect": 7, "dim": "much",
                "blur": 0.5, "zoom": 90, "new": {}, "picture": { "file": "picture-1.jpg" } }"#,
        );
        assert_eq!(odd.kind, Kind::None);
        assert_eq!(odd.place, Place::Home);
        assert_eq!(odd.effect, Effect::None);
        assert_eq!((odd.dim, odd.blur, odd.zoom), (DIM, 0.5, MAX_ZOOM));
        assert_eq!(odd.picture.unwrap().tones, Tones::default());
        for text in ["", "{", "[1]", "null"] {
            let broken = read(text);
            assert_eq!(broken.kind, Kind::None);
            assert_eq!(broken.dim, DIM);
        }
        // Only a copy of ours is ever deleted.
        let elsewhere = r#"{ "picture": { "file": "../../picture-1.jpg" } }"#;
        assert!(read(elsewhere).picture.is_none());
        assert!(
            read(r#"{ "picture": { "file": "x.jpg" } }"#)
                .picture
                .is_none()
        );
    }

    #[test]
    fn an_unknown_word_changes_nothing() {
        let mut state = state();
        state.background_set(Change {
            kind: Some("playing".to_string()),
            effect: Some("ascii".to_string()),
            ..Change::default()
        });
        state.background_set(Change {
            kind: Some("video".to_string()),
            effect: Some("glitter".to_string()),
            ..Change::default()
        });
        assert_eq!(state.background.kind, Kind::Playing);
        assert_eq!(state.background.effect, Effect::Ascii);
    }

    #[test]
    fn a_copy_that_has_gone_says_so_at_the_start() {
        let name = format!("spotium-gone-{:016x}", rand::random::<u64>());
        let root = std::env::temp_dir().join(name);
        std::fs::create_dir_all(&root).unwrap();
        let settings = root.join("background.json");
        let text = r#"{ "kind": "image", "picture": { "file": "picture-1.jpg" } }"#;
        std::fs::write(&settings, text).unwrap();
        let gone = Background::load(settings.clone(), root.clone());
        let picture = gone.picture.unwrap();
        assert_eq!(picture.problem.as_deref(), Some(MISSING));
        assert_eq!(gone.kind, Kind::Image);
        std::fs::write(root.join("picture-1.jpg"), "x").unwrap();
        let there = Background::load(settings, root.clone());
        assert_eq!(there.picture.unwrap().problem, None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_copy_that_does_not_draw_is_looked_at_once() {
        let mut state = state();
        keep(&mut state, "picture-2.jpg");
        jobs(&mut state);
        state.background_failed("picture-1.jpg");
        assert!(jobs(&mut state).is_empty());
        state.background_failed("picture-2.jpg");
        let look = Job::Look("picture-2.jpg".to_string());
        assert_eq!(jobs(&mut state), [look]);
        state.background_answer(Answer::Problem {
            file: "picture-2.jpg".to_string(),
            problem: DAMAGED,
        });
        state.background_failed("picture-2.jpg");
        assert!(jobs(&mut state).is_empty());
        let picture = state.background.picture.unwrap();
        assert_eq!(picture.problem.as_deref(), Some(DAMAGED));
    }

    #[test]
    fn the_playing_cover_stays_until_the_next_is_known() {
        let mut state = state();
        play(&mut state, Some("https://i/a"));
        assert!(jobs(&mut state).is_empty());
        state.background_set(Change {
            kind: Some("playing".to_string()),
            ..Change::default()
        });
        jobs(&mut state);
        state.background_follows();
        state.background_follows();
        assert_eq!(jobs(&mut state), [Job::Cover("https://i/a".to_string())]);
        let look = |state: &mut State, url: &str| {
            state.background_answer(Answer::Cover {
                url: url.to_string(),
                tones: Tones::default(),
            });
        };
        let shown = |state: &State| {
            let cover = state.background.cover.as_ref();
            cover.map(|cover| cover.url.clone()).unwrap_or_default()
        };
        look(&mut state, "https://i/a");
        play(&mut state, Some("https://i/b"));
        assert_eq!(shown(&state), "https://i/a");
        play(&mut state, Some("https://i/c"));
        // Late: that song was skipped.
        look(&mut state, "https://i/b");
        assert_eq!(shown(&state), "https://i/a");
        look(&mut state, "https://i/c");
        assert_eq!(shown(&state), "https://i/c");
        play(&mut state, None);
        assert_eq!(shown(&state), "");
    }

    #[test]
    fn signing_out_leaves_the_background() {
        let mut state = state();
        keep(&mut state, "picture-1.jpg");
        state.sign_out();
        assert_eq!(state.background.kind, Kind::Image);
        assert_eq!(file(&state), Some("picture-1.jpg"));
        assert!(state.dirty.background);
    }
}
