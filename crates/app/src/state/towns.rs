//! Picking the town that concerts are looked for near.

use std::time::Duration;

use spotium_engine::places::{Address, Place, Reading};

use super::pages::For;
use super::*;

/// How long typing has to rest.
const REST: Duration = Duration::from_millis(300);

#[derive(Default)]
pub struct Towns {
    pub text: String,
    pub loading: bool,
    /// Their numbers and names.
    pub items: Vec<(String, String)>,
    /// When the typing has rested.
    pub(super) at: Option<Instant>,
}

impl State {
    pub fn towns_search(&mut self, text: &str, now: Instant) {
        let towns = &mut self.pages.towns;
        if towns.text == text {
            return;
        }
        towns.text = text.to_string();
        let asks = !text.trim().is_empty();
        towns.loading = asks;
        towns.at = asks.then(|| now + REST);
        if !asks {
            towns.items.clear();
        }
        self.dirty.pages.towns = true;
    }

    pub(super) fn ask_towns(&mut self) {
        let text = self.pages.towns.text.clone();
        let reading = Reading::Towns {
            text: text.trim().to_string(),
        };
        self.look_up(reading, For::Towns { text });
    }

    pub(super) fn towns_arrived(&mut self, text: &str, result: Result<Place, ApiError>) {
        let towns = &mut self.pages.towns;
        if towns.text != text {
            return;
        }
        towns.loading = false;
        let sections = result.map(|place| place.sections).unwrap_or_default();
        let found = sections.into_iter().flat_map(|section| section.items);
        towns.items = found.map(|item| (item.uri, item.title)).collect();
        self.dirty.pages.towns = true;
    }

    /// Looks for concerts near one of the towns that were found.
    pub fn town_use(&mut self, id: &str, now: Instant) {
        let mut found = self.pages.towns.items.iter();
        let Some(town) = found.find(|(town, _)| town == id).cloned() else {
            return;
        };
        self.pages.towns = Towns::default();
        self.pages.kept.town = Some(town);
        self.dirty.pages.kept = true;
        self.dirty.pages.towns = true;
        if let Some(place) = &mut self.pages.places.open
            && place.address == Address::Concerts
        {
            place.parts.clear();
            self.read_place(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use spotium_engine::places::{Answer, Item, Section, Style};

    use super::super::tests::{commands, connected};
    use super::*;

    fn asked(state: &mut State) -> Vec<(Reading, u64)> {
        let commands = commands(state).into_iter();
        commands
            .filter_map(|command| match command {
                Command::Read {
                    reading,
                    generation,
                } => Some((reading, generation)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_town_is_asked_for_once_typing_rests_and_is_kept() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open("spotify:concerts", now);
        asked(&mut state);
        state.towns_search("Ber", now);
        state.towns_search("Berl", now);
        assert!(asked(&mut state).is_empty());
        state.tick(now + REST);
        let reads = asked(&mut state);
        let [(Reading::Towns { text }, generation)] = reads.as_slice() else {
            panic!("the town was not asked for once");
        };
        assert_eq!(text, "Berl");
        let berlin = Item {
            uri: "2950159".to_string(),
            title: "Berlin".to_string(),
            ..Item::default()
        };
        let place = Place {
            sections: vec![Section::new("towns", "", Style::List, vec![berlin])],
            ..Place::default()
        };
        let event = Event::Read {
            generation: *generation,
            result: Ok(Answer::Place(Box::new(place))),
        };
        state.event(event, now);
        state.town_use("1", now);
        assert!(asked(&mut state).is_empty(), "it was never found");
        state.town_use("2950159", now);
        let reads = asked(&mut state);
        let [(Reading::Place { choices, .. }, _)] = reads.as_slice() else {
            panic!("the concerts were not read again");
        };
        assert!(choices.iter().any(|(_, chosen)| chosen == "2950159"));
        assert!(state.pages.towns.items.is_empty() && state.dirty.pages.kept);
    }
}
