//! The places that are a header and sections: Browse, a discography, a
//! person, a concert. They are read whole, and going back finds them as they
//! were.

use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use spotium_engine::places::{Address, Place, Reading, Section, Style, is_place};

use super::pages::For;
use super::*;
use crate::card::Card;

/// A place this old is read again when it is shown.
const FRESH: Duration = Duration::from_secs(600);
/// Places kept as they were.
const KEPT: usize = 12;

pub struct Choice {
    pub id: &'static str,
    pub label: Option<&'static str>,
    pub options: &'static [(&'static str, &'static str)],
    usual: &'static str,
}

const WHATS_NEW: &[Choice] = &[Choice {
    id: "kind",
    label: None,
    options: &[("all", "All"), ("music", "Music"), ("podcasts", "Podcasts")],
    usual: "all",
}];
const TOP: &[Choice] = &[Choice {
    id: "span",
    label: None,
    options: &[
        ("month", "Last 4 weeks"),
        ("half", "Last 6 months"),
        ("year", "Last 12 months"),
    ],
    usual: "month",
}];
const STATS: &[Choice] = &[Choice {
    id: "span",
    label: None,
    options: &[
        ("week", "Last 7 days"),
        ("month", "Last 30 days"),
        ("year", "Last 365 days"),
        ("all", "All time"),
    ],
    usual: "month",
}];
const DISCOGRAPHY: &[Choice] = &[
    Choice {
        id: "group",
        label: None,
        options: &[
            ("all", "All"),
            ("albums", "Albums"),
            ("singles", "Singles and EPs"),
            ("compilations", "Compilations"),
        ],
        usual: "all",
    },
    Choice {
        id: "order",
        label: Some("Sort by"),
        options: &[
            ("newest", "Newest first"),
            ("oldest", "Oldest first"),
            ("name", "Name"),
        ],
        usual: "newest",
    },
];
const CONCERTS: &[Choice] = &[Choice {
    id: "radius",
    label: Some("Within"),
    options: &[
        ("10", "10 km"),
        ("25", "25 km"),
        ("50", "50 km"),
        ("100", "100 km"),
        ("250", "250 km"),
    ],
    usual: "50",
}];

fn choices(address: &Address) -> &'static [Choice] {
    match address {
        Address::WhatsNew => WHATS_NEW,
        Address::Top => TOP,
        Address::Stats => STATS,
        Address::Discography(_) => DISCOGRAPHY,
        Address::Concerts => CONCERTS,
        _ => &[],
    }
}

/// A section, as it is shown.
#[derive(Default)]
pub struct Part {
    pub id: String,
    pub title: Option<String>,
    pub style: Style,
    pub items: Vec<Card>,
    pub songs: Vec<Song>,
    /// How often the listener played each of them, where that is known.
    pub plays: Vec<u64>,
    pub more: Option<String>,
    /// Where the rest starts.
    pub next: Option<usize>,
    pub loading: bool,
}

impl From<Section> for Part {
    fn from(section: Section) -> Self {
        Self {
            id: section.id,
            title: section.title,
            style: section.style,
            items: whole(section.items.iter().map(Card::item)),
            songs: section.songs.iter().map(Song::from_track).collect(),
            plays: section.plays,
            more: section.more,
            next: section.next,
            loading: false,
        }
    }
}

impl Part {
    pub fn songs(id: impl Into<String>, title: Option<String>, songs: Vec<Song>) -> Self {
        Self {
            id: id.into(),
            title,
            style: Style::Songs,
            songs,
            ..Self::default()
        }
    }

    pub fn cards(id: &str, title: Option<&str>, style: Style, items: Vec<Card>) -> Self {
        Self {
            id: id.to_string(),
            title: title.map(str::to_string),
            style,
            items,
            ..Self::default()
        }
    }

    fn is_empty(&self) -> bool {
        self.items.is_empty() && self.songs.is_empty()
    }

    /// Goes on where it stopped.
    fn append(&mut self, rest: Part) {
        let items = std::mem::take(&mut self.items);
        self.items = whole(items.into_iter().chain(rest.items));
        self.songs.extend(rest.songs);
        self.plays.extend(rest.plays);
        self.next = rest.next;
    }
}

/// The cards with a name, and each address once.
pub(super) fn whole(cards: impl IntoIterator<Item = Card>) -> Vec<Card> {
    let mut seen = HashSet::new();
    cards
        .into_iter()
        .filter(|card| {
            !card.title.is_empty() && (card.uri.is_empty() || seen.insert(card.uri.clone()))
        })
        .collect()
}

pub(super) fn parts(sections: Vec<Section>) -> Vec<Part> {
    let parts = sections.into_iter().map(Part::from);
    parts.filter(|part| !part.is_empty()).collect()
}

pub struct Open {
    pub uri: String,
    pub address: Address,
    /// The header. Its sections are in `parts`.
    pub head: Place,
    pub parts: Vec<Part>,
    pub loading: bool,
    pub error: Option<String>,
    chosen: Vec<(String, String)>,
    pub(super) generation: u64,
    read_at: Option<Instant>,
    /// Of a place made here: how much of it shows.
    pub(super) shown: usize,
}

impl Open {
    fn new(uri: &str, address: Address) -> Self {
        Self {
            uri: uri.to_string(),
            head: Place {
                title: title(&address).map(str::to_string),
                ..Place::default()
            },
            address,
            parts: Vec::new(),
            loading: true,
            error: None,
            chosen: Vec::new(),
            generation: 0,
            read_at: None,
            shown: 0,
        }
    }

    pub fn choices(&self) -> &'static [Choice] {
        choices(&self.address)
    }

    pub fn chosen(&self, choice: &Choice) -> &str {
        self.chosen
            .iter()
            .find(|(id, _)| id == choice.id)
            .map_or(choice.usual, |(_, option)| option)
    }

    pub fn is_round(&self) -> bool {
        matches!(
            self.address,
            Address::Profile(_)
                | Address::About(_)
                | Address::ArtistConcerts(_)
                | Address::Discography(_)
                | Address::LikedBy(_)
        )
    }

    pub fn songs(&self) -> impl Iterator<Item = &Song> {
        self.parts.iter().flat_map(|part| &part.songs)
    }

    /// Whether its songs are one list, to play or to keep.
    pub fn is_list(&self) -> bool {
        matches!(
            self.address,
            Address::Radio(_) | Address::NewSongs | Address::LikedBy(_) | Address::Top
        ) && self.songs().any(|song| song.playable)
    }

    /// The words for a place with nothing in it.
    pub fn empty(&self) -> Option<&'static str> {
        if self.loading || self.error.is_some() || !self.parts.is_empty() {
            return None;
        }
        if self.head.text.is_some() || !self.head.facts.is_empty() {
            return None;
        }
        Some(match &self.address {
            Address::WhatsNew => "Nothing new from the artists and podcasts you follow",
            Address::Recents => "What you play shows up here",
            Address::Stats => "Play some music in Spotium, and its story shows up here",
            Address::Top => "Spotify has not seen enough of your listening yet",
            Address::SavedEpisodes => "Episodes you save show up here",
            Address::Discography(_) => "No releases of this kind",
            Address::LikedBy(_) => "You have not liked any of their songs yet",
            Address::ArtistConcerts(_) => "No concerts announced",
            Address::Concerts => "No concerts near here. Try another town or go further",
            Address::Followers(_) => "No followers yet",
            Address::Following(_) => "Not following anybody yet",
            Address::Radio(_) => "Spotify has no radio for this right now",
            Address::NewSongs => "No new songs from the artists you follow",
            _ => "There is nothing here",
        })
    }

    pub fn cards(&self) -> impl Iterator<Item = &Card> {
        self.parts.iter().flat_map(|part| &part.items)
    }
}

/// What a place is called before it is read.
fn title(address: &Address) -> Option<&'static str> {
    Some(match address {
        Address::Browse => "Browse all",
        Address::PodcastCharts(_) => "Podcast charts",
        Address::WhatsNew => "What's New",
        Address::Recents => "Recently played",
        Address::Top => "Your top artists and songs",
        Address::Stats => "Your listening",
        Address::SavedEpisodes => "Your Episodes",
        Address::Concerts => "Concerts near you",
        Address::NewSongs => "New songs",
        Address::Credits(_) => "Credits",
        Address::Followers(_) => "Followers",
        Address::Following(_) => "Following",
        _ => return None,
    })
}

#[derive(Default)]
pub struct Places {
    pub open: Option<Open>,
    recent: VecDeque<Open>,
}

impl Places {
    /// The place that was read as this, and whether it is the open one.
    pub(super) fn read_as(&mut self, generation: u64) -> Option<(&mut Open, bool)> {
        if let Some(open) = &mut self.open
            && open.generation == generation
        {
            return Some((open, true));
        }
        let mut recent = self.recent.iter_mut();
        let place = recent.find(|place| place.generation == generation)?;
        Some((place, false))
    }

    pub(super) fn all(&self) -> impl Iterator<Item = &Open> {
        self.open.iter().chain(&self.recent)
    }
}

impl State {
    /// The open place goes to where going back finds it.
    pub(super) fn leave_place(&mut self) {
        let places = &mut self.pages.places;
        let Some(old) = places.open.take() else {
            return;
        };
        places.recent.push_back(old);
        if places.recent.len() > KEPT {
            places.recent.pop_front();
        }
        self.dirty.pages.place = true;
    }

    pub(super) fn open_place(&mut self, uri: &str, address: Address, now: Instant) {
        let recent = &mut self.pages.places.recent;
        let known = recent.iter().position(|place| place.uri == uri);
        let place = known
            .and_then(|at| recent.remove(at))
            .unwrap_or_else(|| Open::new(uri, address));
        let fresh = place.error.is_none()
            && place
                .read_at
                .is_some_and(|at| now.duration_since(at) < FRESH);
        self.pages.places.open = Some(place);
        self.dirty.pages.place = true;
        self.introduce_place();
        if fresh {
            self.own_place_changed();
            self.ask_liked();
        } else {
            self.read_place(now);
        }
    }

    /// Its name and cover, as far as they are known from elsewhere.
    fn introduce_place(&mut self) {
        let Some(place) = &self.pages.places.open else {
            return;
        };
        let (uri, address) = (place.uri.clone(), place.address.clone());
        let of = |kind: &str, id: &str| format!("spotify:{kind}:{id}");
        let (about, by) = match &address {
            Address::Discography(id)
            | Address::About(id)
            | Address::LikedBy(id)
            | Address::ArtistConcerts(id) => (of("artist", id), false),
            Address::Song(id) => (of("track", id), true),
            Address::Credits(id) => (of("track", id), false),
            Address::Episode(id) => (of("episode", id), true),
            Address::Radio(seed) => (seed.clone(), false),
            _ => (uri, true),
        };
        let mut card = self.card_of(&about);
        if card.title.is_empty()
            && let Some(song) = self.known_song(&about)
        {
            card.title = song.name;
            card.subtitle = Some(song.artists);
            card.image = song.large_image.or(song.image);
        }
        if card.title.is_empty() {
            let places = self.pages.places.all();
            let known = places
                .flat_map(Open::cards)
                .chain(self.pages.under.cards())
                .find(|card| card.uri == about)
                .cloned();
            card = known.unwrap_or(card);
        }
        let person = match &address {
            Address::Profile(name) => self.person(name),
            _ => None,
        };
        if card.title.is_empty()
            && let Some((name, image)) = person
        {
            card.title = name;
            card.image = image;
        }
        let Some(place) = &mut self.pages.places.open else {
            return;
        };
        let head = &mut place.head;
        head.image = head.image.take().or(card.image);
        head.color = head.color.take().or(card.more.color);
        if card.title.is_empty() {
            return;
        }
        let named = matches!(address, Address::Credits(_));
        if named {
            head.subtitle.get_or_insert(card.title);
        } else {
            head.title.get_or_insert(match address {
                Address::Radio(_) => format!("{} Radio", card.title),
                _ => card.title,
            });
            if by && head.subtitle.is_none() {
                head.subtitle = card.subtitle;
            }
        }
    }

    /// Reads the open place, all of it.
    pub(super) fn read_place(&mut self, now: Instant) {
        let generation = self.next_generation();
        let choices = self.asked_choices();
        let Some(place) = &mut self.pages.places.open else {
            return;
        };
        place.read_at = Some(now);
        place.error = None;
        place.loading = place.parts.is_empty();
        place.generation = generation;
        let address = place.address.clone();
        self.dirty.pages.place = true;
        if self.read_own_place(&address, generation, now) {
            return;
        }
        let reading = Reading::Place {
            address,
            choices,
            from: None,
        };
        let generation = self.look_up(reading, For::Place);
        if let Some(place) = &mut self.pages.places.open {
            place.generation = generation;
        }
    }

    /// What was chosen, and the town, which is kept for every visit.
    fn asked_choices(&self) -> Vec<(String, String)> {
        let Some(place) = &self.pages.places.open else {
            return Vec::new();
        };
        let mut choices = place.chosen.clone();
        if place.address == Address::Concerts
            && let Some((town, _)) = &self.pages.kept.town
        {
            choices.push(("town".to_string(), town.clone()));
        }
        choices
    }

    /// Reads the open page again, whatever it is.
    pub fn refresh(&mut self, now: Instant) {
        match &self.pages.places.open {
            // It is on its way.
            Some(place) if place.loading => {}
            Some(_) => self.read_place(now),
            None if self.nav.uri == nav::HOME => self.home_refresh(now),
            None => self.retry_page(now),
        }
    }

    pub fn retry_place(&mut self, now: Instant) {
        let place = self.pages.places.open.as_ref();
        if place.is_some_and(|place| place.error.is_some()) {
            self.read_place(now);
        }
    }

    /// Another option of a choice: it shows as chosen at once.
    pub fn choose(&mut self, id: &str, option: &str, now: Instant) {
        let Some(place) = &mut self.pages.places.open else {
            return;
        };
        let known = place.choices().iter().find(|choice| choice.id == id);
        let Some(choice) = known.filter(|choice| {
            let mut options = choice.options.iter();
            options.any(|(known, _)| *known == option) && place.chosen(choice) != option
        }) else {
            return;
        };
        place.chosen.retain(|(known, _)| known != choice.id);
        place
            .chosen
            .push((choice.id.to_string(), option.to_string()));
        place.parts.clear();
        place.shown = 0;
        self.read_place(now);
    }

    /// The end of a section comes near.
    pub fn place_more(&mut self, id: &str) {
        let choices = self.asked_choices();
        let Some(place) = &mut self.pages.places.open else {
            return;
        };
        let generation = place.generation;
        let Some(part) = place.parts.iter_mut().find(|part| part.id == id) else {
            return;
        };
        let Some(from) = part.next.filter(|_| !part.loading) else {
            return;
        };
        if matches!(place.address, Address::Recents) {
            place.shown = from;
            self.own_place_changed();
            return;
        }
        part.loading = true;
        let reading = Reading::Place {
            address: place.address.clone(),
            choices,
            from: Some(from),
        };
        self.dirty.pages.place = true;
        self.look_up(
            reading,
            For::Rest {
                place: generation,
                section: id.to_string(),
            },
        );
    }

    pub(super) fn place_arrived(&mut self, generation: u64, result: Result<Place, ApiError>) {
        let Some((place, open)) = self.pages.places.read_as(generation) else {
            return;
        };
        place.loading = false;
        match result {
            Ok(mut read) => {
                place.parts = parts(std::mem::take(&mut read.sections));
                let known = std::mem::take(&mut place.head);
                place.head = Place {
                    title: read.title.or(known.title),
                    subtitle: read.subtitle.or(known.subtitle),
                    image: read.image.or(known.image),
                    color: read.color.or(known.color),
                    ..read
                };
            }
            // What was read before is better than nothing.
            Err(error) if place.parts.is_empty() => place.error = Some(words(&error)),
            Err(_) => {}
        }
        if open {
            self.open_place_changed();
        }
    }

    pub(super) fn rest_arrived(
        &mut self,
        generation: u64,
        section: &str,
        result: Result<Place, ApiError>,
    ) {
        let Some((place, open)) = self.pages.places.read_as(generation) else {
            return;
        };
        let Some(part) = place.parts.iter_mut().find(|part| part.id == section) else {
            return;
        };
        part.loading = false;
        if let Ok(read) = result {
            let mut rest = parts(read.sections);
            let at = rest.iter().position(|part| part.id == section);
            match at.or_else(|| (!rest.is_empty()).then_some(0)) {
                Some(at) => part.append(rest.swap_remove(at)),
                None => part.next = None,
            }
        }
        if open {
            self.open_place_changed();
        }
    }

    /// The open place shows something else.
    pub(super) fn open_place_changed(&mut self) {
        self.dirty.pages.place = true;
        let place = self.pages.places.open.as_ref();
        let cover = place
            .filter(|place| place.head.color.is_none())
            .and_then(|place| place.head.image.clone());
        if let Some(cover) = cover {
            self.ask_color(cover);
        }
        self.ask_liked();
    }

    /// Plays the songs of the open place one after the other.
    pub fn play_place(&mut self, uri: Option<&str>, shuffle: Option<bool>, now: Instant) {
        let Some(place) = &self.pages.places.open else {
            return;
        };
        let songs: Vec<Song> = place
            .songs()
            .filter(|song| song.playable)
            .cloned()
            .collect();
        let at = uri.map(|uri| songs.iter().position(|song| song.uri == uri));
        if at == Some(None) {
            self.say("Spotify can't play this song here", true);
            return;
        }
        let address = place.uri.clone();
        self.choose_shuffle(&address, shuffle, now);
        self.play_these(songs, at.flatten(), now);
        self.shuffles.place = Some(address);
        self.shuffling_changed();
    }

    /// Keeps the songs of the open place as a playlist.
    pub fn save_place(&mut self) {
        let Some(place) = self
            .pages
            .places
            .open
            .as_ref()
            .filter(|open| open.is_list())
        else {
            return;
        };
        let title = place.head.title.clone().unwrap_or_default();
        let name = match &place.address {
            Address::NewSongs => {
                let today = jiff::Zoned::now().date();
                format!("New songs, {}", today.strftime("%-d %B %Y"))
            }
            Address::LikedBy(_) => format!("Liked songs by {title}"),
            _ => title,
        };
        let mut seen = HashSet::new();
        let uris: Vec<String> = place
            .songs()
            .filter(|song| seen.insert(song.uri.clone()))
            .map(|song| song.uri.clone())
            .collect();
        self.playlist_new(&name, &uris, false);
    }

    /// The card or the song of a place, wherever it shows.
    pub(super) fn placed_song(&self, uri: &str) -> Option<Song> {
        let mut places = self.pages.places.all();
        places.find_map(|place| {
            place
                .songs()
                .find(|song| song.uri == uri)
                .cloned()
                .or_else(|| {
                    let card = place.cards().find(|card| card.uri == uri)?;
                    Some(Song::from_card(card))
                })
        })
    }
}

/// Whether an address is a place rather than a page or a song.
pub(super) fn is(uri: &str) -> bool {
    is_place(uri)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, connected, opened};
    use super::*;
    use spotium_engine::places::{Answer, Item, Kind};

    fn asked(state: &mut State) -> Vec<(Reading, u64)> {
        let reads = commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Read {
                    reading: Reading::Played,
                    ..
                } => None,
                Command::Read {
                    reading,
                    generation,
                } => Some((reading, generation)),
                _ => None,
            });
        reads.collect()
    }

    fn section(id: &str, names: &[&str], next: Option<usize>) -> Section {
        let items = names.iter().map(|name| Item {
            uri: format!("spotify:album:{name}"),
            kind: Kind::Album,
            title: name.to_string(),
            ..Item::default()
        });
        Section {
            next,
            ..Section::new(id, "Title", Style::Grid, items.collect())
        }
    }

    fn answer(state: &mut State, generation: u64, sections: Vec<Section>, now: Instant) {
        let place = Place {
            title: Some("Read".to_string()),
            sections,
            ..Place::default()
        };
        let result = Ok(Answer::Place(Box::new(place)));
        state.event(Event::Read { generation, result }, now);
    }

    fn open(state: &State) -> &Open {
        state.pages.places.open.as_ref().unwrap()
    }

    fn titles(state: &State) -> Vec<&str> {
        open(state)
            .cards()
            .map(|card| card.title.as_str())
            .collect()
    }

    #[test]
    fn a_place_is_read_once_and_back_finds_it() {
        let now = Instant::now();
        let mut state = opened(now);
        state.open("spotify:browse", now);
        assert!(state.page.is_none() && open(&state).loading);
        assert_eq!(open(&state).head.title.as_deref(), Some("Browse all"));
        let (_, generation) = asked(&mut state).remove(0);
        // Gone on before it is there: the answer is for the place all the same.
        state.open("spotify:page:x", now);
        answer(
            &mut state,
            generation,
            vec![section("a", &["x", "y"], None)],
            now,
        );
        assert!(open(&state).loading);
        state.go(-1, now);
        assert_eq!(titles(&state), ["x", "y"]);
        asked(&mut state);
        state.go(-1, now);
        assert!(state.pages.places.open.is_none() && state.page.is_some());
        state.go(1, now);
        assert!(asked(&mut state).is_empty());
        state.go(-1, now);
        state.go(1, now + FRESH);
        assert_eq!(asked(&mut state).len(), 1);
        assert!(!open(&state).loading);
    }

    #[test]
    fn a_choice_shows_at_once_and_an_older_answer_is_dropped() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open("spotify:artist:x:discography", now);
        let (_, old) = asked(&mut state).remove(0);
        state.choose("group", "singles", now);
        state.choose("group", "nothing", now);
        let choice = &open(&state).choices()[0];
        assert_eq!(open(&state).chosen(choice), "singles");
        let (reading, new) = asked(&mut state).remove(0);
        let Reading::Place { choices, .. } = reading else {
            panic!("a place is read");
        };
        assert_eq!(choices, [("group".to_string(), "singles".to_string())]);
        answer(
            &mut state,
            old,
            vec![section("releases", &["old"], None)],
            now,
        );
        assert!(open(&state).loading);
        answer(
            &mut state,
            new,
            vec![section("releases", &["new"], Some(1))],
            now,
        );
        assert_eq!(titles(&state), ["new"]);

        state.place_more("releases");
        state.place_more("releases");
        let mut rest = asked(&mut state);
        assert_eq!(rest.len(), 1);
        let (_, generation) = rest.remove(0);
        let more = section("releases", &["new", "more"], None);
        answer(&mut state, generation, vec![more], now);
        assert_eq!(titles(&state), ["new", "more"]);
        state.place_more("releases");
        assert!(asked(&mut state).is_empty());
    }

    #[test]
    fn a_refresh_reads_whatever_is_open_once_more() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open("spotify:whats-new", now);
        let (_, generation) = asked(&mut state).remove(0);
        // Still on its way: nothing to add.
        state.refresh(now);
        assert!(asked(&mut state).is_empty());
        answer(
            &mut state,
            generation,
            vec![section("a", &["x"], None)],
            now,
        );
        state.refresh(now);
        assert_eq!(titles(&state), ["x"]);
        assert_eq!(asked(&mut state).len(), 1);

        state.open(super::super::tests::LIST_URI, now);
        let before = state.page.as_ref().unwrap().generation;
        commands(&mut state);
        state.refresh(now);
        assert!(!commands(&mut state).is_empty());
        assert!(state.page.as_ref().unwrap().generation >= before);
    }

    #[test]
    fn what_could_not_be_read_is_asked_again_by_hand() {
        let now = Instant::now();
        let mut state = connected(now);
        state.open("spotify:whats-new", now);
        let (_, generation) = asked(&mut state).remove(0);
        let result = Err(ApiError::Network("no".to_string()));
        state.event(Event::Read { generation, result }, now);
        assert!(open(&state).error.is_some() && !open(&state).loading);
        state.retry_place(now);
        assert!(open(&state).error.is_none() && open(&state).loading);
        let (_, generation) = asked(&mut state).remove(0);
        answer(&mut state, generation, Vec::new(), now);
        assert!(open(&state).empty().is_some());
    }
}
