//! What the Now Playing panel says about the song: who made it, and a few
//! words about its artist. Read only while the panel is open.

use std::time::{Duration, Instant};

use spotium_engine::places::{Address, Place, Reading};

use super::pages::For;
use super::*;

/// A song that is skipped sooner is not read about.
const REST: Duration = Duration::from_millis(600);
/// As many letters of a biography as a panel has room for.
const LETTERS: usize = 300;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Status {
    #[default]
    Wanted,
    Asked,
    Read,
    Failed,
}

/// One of the two pages it comes from.
#[derive(Default)]
pub struct Part {
    /// The song's or the artist's. Empty when there is none.
    pub uri: String,
    status: Status,
    pub place: Option<Place>,
}

impl Part {
    fn of(uri: Option<&str>) -> Self {
        Self {
            uri: uri.unwrap_or_default().to_string(),
            ..Self::default()
        }
    }

    pub fn loading(&self) -> bool {
        !self.uri.is_empty() && matches!(self.status, Status::Wanted | Status::Asked)
    }

    /// The question to ask for it, once.
    fn question(&mut self) -> Option<(Address, String)> {
        let id = uri_id(&self.uri)?.to_string();
        if self.status != Status::Wanted {
            return None;
        }
        self.status = Status::Asked;
        let address = if uri_kind(&self.uri) == Some("track") {
            Address::Credits(id)
        } else {
            Address::About(id)
        };
        Some((address, self.uri.clone()))
    }

    fn forgive(&mut self) {
        if self.status == Status::Failed {
            self.status = Status::Wanted;
        }
    }
}

#[derive(Default)]
pub struct About {
    shown: bool,
    /// When it is asked for: the listener has stopped skipping.
    pub(super) at: Option<Instant>,
    pub credits: Part,
    pub artist: Part,
}

impl State {
    /// The Now Playing panel opens or closes.
    pub fn now_shown(&mut self, on: bool, now: Instant) {
        let opened = on && !self.pages.about.shown;
        self.pages.about.shown = on;
        if !on {
            self.pages.about.at = None;
        } else if opened {
            self.about_follows(now);
            self.about_again();
        }
    }

    /// Keeps it to the song that plays, whatever changed.
    pub(super) fn about_follows(&mut self, now: Instant) {
        if !self.pages.about.shown {
            return;
        }
        let song = self.player.song.as_ref();
        let kind = |uri: &&str, kind| uri_kind(uri) == Some(kind);
        let track = song.map(|song| song.uri.as_str());
        let track = track.filter(|uri| kind(uri, "track"));
        let artist = song.and_then(|song| song.artist_uri.as_deref());
        let artist = artist.filter(|uri| kind(uri, "artist"));
        let about = &mut self.pages.about;
        let mut changed = false;
        for (part, uri) in [(&mut about.credits, track), (&mut about.artist, artist)] {
            if part.uri != uri.unwrap_or_default() {
                *part = Part::of(uri);
                changed = true;
            }
        }
        if changed {
            about.at = Some(now + REST);
            self.dirty.pages.about = true;
        }
    }

    /// Asks now, for what could not be read before too.
    pub(super) fn about_again(&mut self) {
        let about = &mut self.pages.about;
        if about.shown {
            about.credits.forgive();
            about.artist.forgive();
            self.ask_about();
        }
    }

    pub(super) fn ask_about(&mut self) {
        let about = &mut self.pages.about;
        about.at = None;
        let questions = [about.credits.question(), about.artist.question()];
        for (address, uri) in questions.into_iter().flatten() {
            let reading = Reading::Place {
                address,
                choices: Vec::new(),
                from: None,
            };
            self.look_up(reading, For::About { uri });
            self.dirty.pages.about = true;
        }
    }

    pub(super) fn about_arrived(&mut self, uri: &str, result: Result<Place, ApiError>) {
        let about = &mut self.pages.about;
        let mut parts = [&mut about.credits, &mut about.artist].into_iter();
        let Some(part) = parts.find(|part| part.uri == uri) else {
            return;
        };
        part.place = result.ok();
        part.status = match part.place {
            Some(_) => Status::Read,
            None => Status::Failed,
        };
        self.dirty.pages.about = true;
    }
}

/// The start of a biography: its first paragraph, up to the end of a
/// sentence where there is one.
pub fn short(words: &str) -> Option<String> {
    let mut lines = words.lines().map(str::trim);
    let first = lines.find(|line| !line.is_empty())?;
    let Some((end, _)) = first.char_indices().nth(LETTERS) else {
        return Some(first.to_string());
    };
    let cut = &first[..end];
    let sentence = [". ", "! ", "? "].iter();
    let sentence = sentence.filter_map(|end| cut.rfind(end)).max();
    if let Some(at) = sentence.filter(|at| *at > end / 3) {
        return Some(cut[..=at].to_string());
    }
    let word = cut.rfind(' ').unwrap_or(end);
    let cut = cut[..word].trim_end_matches([',', ';', ':', ' ']);
    Some(format!("{cut}…"))
}

#[cfg(test)]
mod tests {
    use spotium_engine::places::Answer;

    use super::super::tests::{commands, opened};
    use super::*;

    fn asked(state: &mut State) -> Vec<(Address, u64)> {
        let commands = commands(state).into_iter();
        commands
            .filter_map(|command| match command {
                Command::Read {
                    reading: Reading::Place { address, .. },
                    generation,
                } => Some((address, generation)),
                _ => None,
            })
            .collect()
    }

    /// A song plays, and it is known who sings it.
    fn plays(state: &mut State, row: &str, artist: &str, now: Instant) {
        state.play_row(row, now);
        let song = state.player.song.as_mut().unwrap();
        song.artist_uri = Some(format!("spotify:artist:{artist}"));
        state.after(now);
    }

    fn answer(state: &mut State, generation: u64, text: Option<&str>, now: Instant) {
        let result = match text {
            Some(text) => Ok(Answer::Place(Box::new(Place {
                text: Some(text.to_string()),
                ..Place::default()
            }))),
            None => Err(ApiError::RateLimited),
        };
        state.event(Event::Read { generation, result }, now);
    }

    #[test]
    fn it_is_read_while_the_panel_is_open_and_skipping_rests() {
        let now = Instant::now();
        let mut state = opened(now);
        plays(&mut state, "r0", "x", now);
        assert!(asked(&mut state).is_empty(), "nobody looks");
        state.now_shown(true, now);
        let credits = |id: &str| Address::Credits(id.to_string());
        let about = |id: &str| Address::About(id.to_string());
        let first = asked(&mut state);
        assert_eq!(first[0].0, credits("a"));
        assert_eq!(first[1].0, about("x"));
        answer(&mut state, first[1].1, Some("They sing."), now);

        // The songs that are skipped are not asked for, nor is an artist
        // who stays.
        plays(&mut state, "r1", "x", now);
        plays(&mut state, "r2", "x", now);
        assert!(asked(&mut state).is_empty());
        assert!(state.deadline().is_some_and(|at| at <= now + REST));
        state.tick(now + REST);
        let next = asked(&mut state);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].0, credits("c"));
        assert!(state.pages.about.artist.place.is_some());

        // The answer for the first song is late.
        answer(&mut state, first[0].1, Some("old"), now);
        assert!(state.pages.about.credits.loading());
        state.now_shown(false, now);
        plays(&mut state, "r3", "y", now);
        state.tick(now + REST * 2);
        assert!(asked(&mut state).is_empty());
    }

    #[test]
    fn what_failed_is_left_out_and_asked_for_when_opened_again() {
        let now = Instant::now();
        let mut state = opened(now);
        plays(&mut state, "r0", "x", now);
        state.now_shown(true, now);
        for (_, generation) in asked(&mut state) {
            answer(&mut state, generation, None, now);
        }
        assert!(!state.pages.about.credits.loading());
        state.after(now);
        state.tick(now + REST);
        assert!(asked(&mut state).is_empty(), "not over and over");
        state.now_shown(false, now);
        state.now_shown(true, now);
        assert_eq!(asked(&mut state).len(), 2);
    }

    #[test]
    fn a_biography_ends_at_a_sentence_or_a_word() {
        assert_eq!(short(" \n"), None);
        assert_eq!(
            short("\nBorn far away.\nMore").as_deref(),
            Some("Born far away.")
        );
        let long = format!("{} end. {}", "é".repeat(150), "word ".repeat(80));
        let cut = short(&long).unwrap();
        assert!(cut.ends_with(" end."), "{cut}");
        let cut = short(&"word, ".repeat(80)).unwrap();
        assert!(cut.ends_with("word…") && cut.chars().count() <= LETTERS + 1);
    }
}
