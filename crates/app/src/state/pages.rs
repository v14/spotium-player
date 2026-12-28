//! What the screens share that only read: the questions that are out, and
//! the little that is kept of them on disk.

use std::collections::HashMap;
use std::path::PathBuf;

use spotium_engine::kept::Kept;
use spotium_engine::places::{Answer, Place, Reading};

use super::about::About;
use super::episodes::Episodes;
use super::more::Unders;
use super::own_places::AllLiked;
use super::places::{Open, Places};
use super::towns::Towns;
use super::*;

/// What has to be written to the interface again.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub place: bool,
    pub searches: bool,
    pub more: bool,
    pub chapters: bool,
    pub transcript: bool,
    pub spoken: bool,
    pub about: bool,
    pub towns: bool,
    pub check: bool,
    /// What is kept has to be written to disk.
    pub kept: bool,
}

impl Marks {
    pub fn all() -> Self {
        Self {
            place: true,
            searches: true,
            more: true,
            chapters: true,
            transcript: true,
            spoken: true,
            about: true,
            towns: true,
            check: true,
            kept: true,
        }
    }
}

/// Whose question it was.
pub(super) enum For {
    Place,
    /// The rest of one section, of the place that was read last as this.
    Rest {
        place: u64,
        section: String,
    },
    Home {
        filter: String,
    },
    Chapters {
        uri: String,
    },
    /// The words of an episode.
    Words {
        uri: String,
    },
    /// The song that plays, or its artist.
    About {
        uri: String,
    },
    /// The end of a page.
    More {
        uri: String,
    },
    Towns {
        text: String,
    },
    /// When things were last played.
    Played,
}

#[derive(Default)]
pub struct Pages {
    pub places: Places,
    pub under: Unders,
    pub episodes: Episodes,
    pub towns: Towns,
    pub about: About,
    /// The playlist that is looked through for songs to take out.
    pub(super) check: Option<String>,
    /// When something was last played from, further back than the history.
    pub(super) played: HashMap<String, i64>,
    pub kept: Kept,
    /// Where it is kept.
    pub file: PathBuf,
    /// The liked songs, for the ones by an artist.
    pub(super) liked: AllLiked,
    asked: HashMap<u64, For>,
}

impl Pages {
    /// Without what is the account's.
    pub(super) fn forgotten(&mut self) -> Self {
        Self {
            file: std::mem::take(&mut self.file),
            ..Self::default()
        }
    }

    /// The songs that show.
    pub(super) fn songs(&self) -> impl Iterator<Item = &Song> {
        self.places.open.iter().flat_map(Open::songs)
    }
}

impl State {
    /// Asks for something to read. The number is the question's.
    pub(super) fn look_up(&mut self, reading: Reading, whose: For) -> u64 {
        let generation = self.next_generation();
        self.pages.asked.insert(generation, whose);
        self.command(Command::Read {
            reading,
            generation,
        });
        generation
    }

    pub(super) fn read_arrived(&mut self, generation: u64, result: Result<Answer, ApiError>) {
        let Some(whose) = self.pages.asked.remove(&generation) else {
            return;
        };
        if let Ok(Answer::Place(place)) = &result {
            let items = place.sections.iter().flat_map(|section| &section.items);
            for item in items {
                self.learn_card(&Card::item(item));
            }
        }
        let place = |result: Result<Answer, ApiError>| -> Result<Place, ApiError> {
            match result? {
                Answer::Place(place) => Ok(*place),
                _ => Err(ApiError::Decode("That is no page.".to_string())),
            }
        };
        match whose {
            For::Place => self.place_arrived(generation, place(result)),
            For::Rest {
                place: whole,
                section,
            } => self.rest_arrived(whole, &section, place(result)),
            For::Chapters { uri } => self.chapters_arrived(&uri, place(result)),
            For::Words { uri } => {
                let words = result.and_then(|answer| match answer {
                    Answer::Transcript(words) => Ok(words),
                    _ => Err(ApiError::Decode("Those are no words.".to_string())),
                });
                self.words_arrived(&uri, words);
            }
            For::About { uri } => self.about_arrived(&uri, place(result)),
            For::More { uri } => self.more_arrived(&uri, place(result)),
            For::Towns { text } => self.towns_arrived(&text, place(result)),
            For::Played => {
                if let Ok(Answer::Played(played)) = result {
                    self.pages.played = played;
                    self.dirty.library = true;
                    self.dirty.playlists = true;
                }
            }
            For::Home { filter } => self.home_filtered(&filter, place(result)),
        }
    }

    /// Somebody is signed in.
    pub(super) fn pages_belong(&mut self) {
        if self.pages.kept.belongs_to(&self.username) {
            self.dirty.pages.kept = true;
        }
        self.dirty.pages.searches = true;
        self.dirty.pages.towns = true;
        self.look_up(Reading::Played, For::Played);
    }

    /// The session that answers all this is there.
    pub(super) fn pages_ready(&mut self, now: Instant) {
        let failed = self.pages.places.open.as_ref();
        if failed.is_some_and(|place| place.error.is_some()) {
            self.read_place(now);
        }
        self.about_again();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, connected};
    use super::*;

    #[test]
    fn the_library_knows_plays_from_before_the_history() {
        let now = Instant::now();
        let mut state = connected(now);
        let asked = commands(&mut state).into_iter();
        let mut asked = asked.filter_map(|command| match command {
            Command::Read {
                reading: Reading::Played,
                generation,
            } => Some(generation),
            _ => None,
        });
        let generation = asked.next().unwrap();
        assert!(asked.next().is_none());
        state.dirty = Dirty::default();
        let old = "spotify:album:old";
        let played = HashMap::from([(old.to_string(), 5)]);
        let result = Ok(Answer::Played(played));
        state.event(Event::Read { generation, result }, now);
        assert_eq!(state.played(old), Some(5));
        assert!(state.dirty.library && state.dirty.playlists);
        state.home.played.insert(old.to_string(), 9);
        assert_eq!(state.played(old), Some(9), "a newer play counts");
    }
}
