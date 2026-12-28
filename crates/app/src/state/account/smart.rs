//! Smart Shuffle: Spotify mixes songs of its own into a playlist. Its list is
//! read when it is turned on, shuffled here, and played as a list of songs.

use rand::seq::SliceRandom;
use spotium_engine::account::Enhanced;
use spotium_engine::made_for_you::DJ_URI;

use crate::state::shuffling::Shuffling;

use super::*;

const NOT_NOW: &str = "Smart Shuffle is not available right now";

struct Mix {
    /// The page it was made from.
    uri: String,
    songs: Vec<Enhanced>,
    /// As it was handed to the player.
    order: Vec<String>,
}

/// Which song a mix begins with.
enum First {
    /// The one that is on, when it plays from there already.
    Current,
    This(String),
    Any,
}

/// How long songs that were read are good for another start.
const FRESH: Duration = Duration::from_secs(600);

struct Read {
    uri: String,
    songs: Vec<Enhanced>,
    at: Instant,
}

#[derive(Default)]
pub(super) struct Smart {
    /// The list to read for each page that was asked about, if there is one.
    offers: HashMap<String, Option<String>>,
    /// The question that is out, and the page it is about.
    pending: Option<(u64, String)>,
    /// What was read last, for a page that does not play it (any more).
    read: Option<Read>,
    mix: Option<Mix>,
}

impl Read {
    fn good_for(&self, uri: &str) -> bool {
        self.uri == uri && self.at.elapsed() < FRESH
    }
}

impl State {
    pub(in crate::state) fn offers_smart(&self, uri: &str) -> bool {
        matches!(self.account.smart.offers.get(uri), Some(Some(_)))
    }

    /// Whether Smart Shuffle is on for a page that plays, or about to be.
    pub(in crate::state) fn is_smart(&self, uri: &str) -> bool {
        let smart = &self.account.smart;
        smart.mix.as_ref().is_some_and(|mix| mix.uri == uri)
            || self.chose_smart(uri)
                && smart
                    .pending
                    .as_ref()
                    .is_some_and(|(_, about)| about == uri)
    }

    pub(in crate::state) fn shuffling_changed(&mut self) {
        self.redraw(Key::Shuffling);
    }

    /// The songs Smart Shuffle put into what plays now.
    pub fn mixed_in(&self) -> impl Iterator<Item = &str> {
        let mix = self.account.smart.mix.iter();
        mix.flat_map(|mix| &mix.songs)
            .filter(|song| song.added)
            .map(|song| song.uri.as_str())
    }

    /// Asks once for each page whether Spotify offers it there.
    pub(in crate::state) fn ask_smart_shuffle(&mut self, uri: &str) {
        let could = uri == LIKED || uri_kind(uri) == Some("playlist") && uri != DJ_URI;
        let ask = Ask::SmartShuffle(uri.to_string());
        if could
            && self.engine_ready
            && !self.account.smart.offers.contains_key(uri)
            && !self.is_asked(&ask)
        {
            self.ask(ask);
        }
    }

    pub(super) fn smart_shuffle_offered(&mut self, uri: String, result: Result<Answer, Problem>) {
        if let Ok(Answer::SmartShuffle(offer)) = result {
            self.account.smart.offers.insert(uri, offer);
            self.dirty.player = true;
            self.shuffling_changed();
        }
    }

    /// Reads the songs for a page, unless they are known or on their way.
    pub(in crate::state) fn read_mix(&mut self, uri: &str) {
        let smart = &self.account.smart;
        let known = smart.read.as_ref().is_some_and(|read| read.good_for(uri));
        let asked = smart
            .pending
            .as_ref()
            .is_some_and(|(_, about)| about == uri);
        if known || asked {
            return;
        }
        if let Some(Some(list)) = smart.offers.get(uri).cloned() {
            let id = self.ask(Ask::Enhanced(list));
            self.account.smart.pending = Some((id, uri.to_string()));
        }
    }

    /// The listener does not want it for this page any more.
    pub(in crate::state) fn forget_mix(&mut self, uri: &str) {
        let pending = &mut self.account.smart.pending;
        pending.take_if(|(_, about)| about == uri);
    }

    fn songs_read(&mut self, uri: &str) -> Option<Vec<Enhanced>> {
        let read = &mut self.account.smart.read;
        Some(read.take_if(|read| read.good_for(uri))?.songs)
    }

    /// Smart Shuffle for the page that plays. The song that is on goes on.
    pub(in crate::state) fn turn_smart(&mut self, uri: &str, now: Instant) {
        match self.songs_read(uri) {
            Some(songs) => self.play_mix(uri.to_string(), songs, First::Current, now),
            None => self.read_mix(uri),
        }
    }

    pub(super) fn mix_arrived(&mut self, id: u64, result: Result<Answer, Problem>, now: Instant) {
        let smart = &mut self.account.smart;
        let Some((_, uri)) = smart.pending.take_if(|pending| pending.0 == id) else {
            return;
        };
        match result {
            Ok(Answer::Enhanced(songs)) if songs.iter().any(|song| song.added) => {
                if self.player.context.as_ref() == Some(&uri) {
                    self.play_mix(uri, songs, First::Current, now);
                } else {
                    let at = now;
                    self.account.smart.read = Some(Read { uri, songs, at });
                }
            }
            result => {
                self.plain_instead(&uri, now);
                self.refused(&result.err().unwrap_or_default(), NOT_NOW);
            }
        }
        self.dirty.player = true;
        self.shuffling_changed();
    }

    /// A page set to Smart Shuffle starts from a song of its own, or from any.
    /// While the mix is still to be read, the page plays shuffled and the mix
    /// takes over when it is there.
    pub(in crate::state) fn play_smart(
        &mut self,
        uri: &str,
        position: Option<usize>,
        now: Instant,
    ) -> bool {
        if self.shuffling_of(uri) != Shuffling::Smart {
            return false;
        }
        let smart = &mut self.account.smart;
        let songs = match smart.mix.take_if(|mix| mix.uri == uri) {
            Some(mix) => mix.songs,
            None => match self.songs_read(uri) {
                Some(songs) => songs,
                None => {
                    self.read_mix(uri);
                    return false;
                }
            },
        };
        let page = self.page.as_ref().filter(|page| page.uri == uri);
        let first = match position.and_then(|at| page?.song(at)) {
            Some(song) => First::This(song.uri.clone()),
            None => First::Any,
        };
        self.play_mix(uri.to_string(), songs, first, now);
        true
    }

    fn play_mix(&mut self, uri: String, songs: Vec<Enhanced>, first: First, now: Instant) {
        // Unknown songs are taken for playable.
        let fits = |state: &Self, uri: &str| {
            let song = state.known_song(uri);
            song.is_none_or(|song| song.playable && !state.is_hidden(&song))
        };
        let from_here = self.player.context.as_ref() == Some(&uri);
        let current = self.player.song.as_ref().filter(|_| from_here);
        let first = match first {
            First::Current => current.map(|song| song.uri.clone()),
            First::This(uri) => Some(uri),
            First::Any => None,
        };
        let goes_on = first.is_some() && first.as_ref() == current.map(|song| &song.uri);
        let mut order: Vec<String> = Vec::with_capacity(songs.len());
        let mut there = HashSet::new();
        for song in &songs {
            if there.insert(&song.uri) && fits(self, &song.uri) {
                order.push(song.uri.clone());
            }
        }
        order.shuffle(&mut rand::rng());
        // One that can be shown at once, and of the listener's own.
        let first = first.or_else(|| {
            let own = |uri: &&String| {
                let added = songs.iter().any(|song| song.added && song.uri == **uri);
                !added && self.known_song(uri).is_some()
            };
            order.iter().find(own).or(order.first()).cloned()
        });
        let Some(first) = first else {
            self.plain_instead(&uri, now);
            self.say(NOT_NOW, true);
            return;
        };
        order.retain(|uri| *uri != first);
        order.insert(0, first.clone());
        order.truncate(LIST);

        // The list is shuffled already, which another device knows nothing of.
        self.player.set_shuffle(!self.away(), now);
        let upcoming: Vec<Song> = order[1..]
            .iter()
            .map_while(|uri| self.known_song(uri))
            .take(UPCOMING)
            .collect();
        let context = Some(uri.clone());
        let mut position_ms = 0;
        if goes_on {
            position_ms = self.player.position_ms(now);
            let added = self.player.queue.iter().map(|queued| queued.song.clone());
            let next = added.chain(upcoming).collect();
            self.player.adopt_queue(next);
            if self.player.playing {
                self.player.resume(now);
            }
        } else {
            let position = self
                .page
                .as_ref()
                .filter(|page| page.uri == uri)
                .and_then(|page| page.positions_of(&first).next());
            match self.known_song(&first) {
                Some(song) => self.player.play(song, context, position, upcoming, now),
                None => self.player.play_unknown(context, now),
            }
        }
        self.account.smart.mix = Some(Mix {
            uri,
            songs,
            order: order.clone(),
        });
        let ours = (!self.away()).then(|| order.clone());
        let load = LoadSpec {
            uris: order,
            play: self.player.playing,
            position_ms,
            shuffle: Some(false),
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        self.load(load, false);
        self.mixed = ours;
        self.started(now);
        self.shuffling_changed();
        self.redraw(Key::Mixed);
    }

    /// Smart Shuffle goes off for what plays, when it was on.
    pub(in crate::state) fn end_mix(&mut self, uri: &str, shuffle: bool, now: Instant) -> bool {
        let Some(songs) = self.drop_mix(uri) else {
            return false;
        };
        self.unmix(uri, &songs, shuffle, now);
        let at = now;
        self.account.smart.read = Some(Read {
            uri: uri.to_string(),
            songs,
            at,
        });
        true
    }

    pub(in crate::state) fn drop_mix(&mut self, uri: &str) -> Option<Vec<Enhanced>> {
        let mix = &mut self.account.smart.mix;
        let mix = mix.take_if(|mix| mix.uri == uri)?;
        self.mixed = None;
        self.redraw(Key::Mixed);
        self.shuffling_changed();
        Some(mix.songs)
    }

    /// Goes on with the page's own songs, from the one that is on.
    fn unmix(&mut self, uri: &str, songs: &[Enhanced], shuffle: bool, now: Instant) {
        self.player.set_shuffle(shuffle, now);
        let Some(song) = &self.player.song else {
            return;
        };
        let mut load = LoadSpec {
            play: self.player.playing,
            position_ms: self.player.position_ms(now),
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        let page = self.page.as_ref().filter(|page| page.uri == uri);
        let there = page.and_then(|page| page.positions_of(&song.uri).next());
        let own = songs.iter().filter(|song| !song.added);
        let listed = own.clone().any(|other| other.uri == song.uri);
        let mut shuffle_after = false;
        if listed && page.is_none_or(|page| page.in_own_order()) {
            load.context_uri = Some(playing::play_address(uri, &self.username));
            load.offset_uri = Some(song.uri.clone());
            let own = own.map(|other| &other.uri);
            let after = own.skip_while(|other| **other != song.uri);
            load.instead = after.take(LIST).cloned().collect();
            load.shuffle = Some(shuffle);
        } else {
            // A song that was mixed in, or an order of the listener's own.
            let others: Vec<&str> = match page {
                Some(page) => {
                    let view = page.view();
                    let rows = view.into_iter().filter_map(|at| page.song(at));
                    let rows = rows.filter(|other| other.playable);
                    rows.map(|other| other.uri.as_str()).collect()
                }
                None => own.map(|other| other.uri.as_str()).collect(),
            };
            let others = others.into_iter().filter(|other| *other != song.uri);
            load.uris = std::iter::once(song.uri.as_str())
                .chain(others)
                .take(LIST)
                .map(str::to_string)
                .collect();
            load.shuffle = Some(false);
            shuffle_after = shuffle;
        }
        self.player.position_in_page = there;
        if self.player.playing {
            self.player.resume(now);
        }
        self.load(load, shuffle_after);
        self.started(now);
    }

    /// Something is about to play. Unless it is the mix, that is over.
    pub(in crate::state) fn mix_ends(&mut self, load: &LoadSpec) {
        let over = |mix: &mut Mix| mix.order != load.uris;
        if let Some(mix) = self.account.smart.mix.take_if(over) {
            let (uri, songs, at) = (mix.uri, mix.songs, Instant::now());
            self.account.smart.read = Some(Read { uri, songs, at });
            self.redraw(Key::Mixed);
        }
        self.shuffling_changed();
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    const LENS: &str = "spotify:playlist:lens";

    /// The list is open, and Spotify offers Smart Shuffle for it.
    fn offered(now: Instant) -> State {
        let mut state = opened(now);
        state.smart_shuffle_offered(
            LIST_URI.to_string(),
            Ok(Answer::SmartShuffle(Some(LENS.to_string()))),
        );
        state
    }

    /// It plays there, shuffled, from its second song.
    fn playing(now: Instant) -> State {
        let mut state = offered(now);
        state.shuffle(true, now);
        let row = state.page.as_ref().unwrap().row_id(1);
        state.play_row(&row, now);
        let mut said = engine(Some("b"), 1);
        said.shuffle = true;
        state.event(Event::Local(Box::new(said)), now);
        loads(&mut state);
        asked(&mut state);
        state
    }

    fn loaded(command: Command) -> Option<LoadSpec> {
        match command {
            Command::Player(PlayerCommand::Load(load)) => Some(load),
            _ => None,
        }
    }

    fn enhanced() -> Answer {
        let songs = ["a", "x", "b", "c", "y", "d"].map(|name| Enhanced {
            uri: format!("spotify:track:{name}"),
            added: matches!(name, "x" | "y"),
        });
        Answer::Enhanced(songs.to_vec())
    }

    fn list_asked(state: &mut State) -> u64 {
        let out = asked(state);
        assert!(matches!(&out[..], [(_, Ask::Enhanced(uri))] if uri == LENS));
        out[0].0
    }

    /// One more press on shuffle, and Spotify's list.
    fn turned_on(state: &mut State, now: Instant) -> LoadSpec {
        state.shuffle_step(None, now);
        assert_eq!(state.shuffling(), Shuffling::Smart);
        let id = list_asked(state);
        answer(state, id, Ok(enhanced()), now);
        assert_eq!(state.shuffling(), Shuffling::Smart);
        loads(state).remove(0)
    }

    #[test]
    fn it_is_asked_about_once_for_each_page() {
        let now = Instant::now();
        let mut state = opened(now);
        assert!(!state.page_shuffle().unwrap().smart);
        state.open("spotify:playlist:other", now);
        let out = asked(&mut state);
        assert!(matches!(&out[..], [(_, Ask::SmartShuffle(_))]));
        answer(&mut state, out[0].0, Ok(Answer::SmartShuffle(None)), now);
        assert!(!state.page_shuffle().unwrap().smart);
        state.open("spotify:album:x", now);
        state.go(-1, now);
        assert!(asked(&mut state).is_empty());
    }

    #[test]
    fn the_third_press_ends_it_and_the_song_that_is_on_goes_on() {
        let now = Instant::now();
        let mut state = playing(now);
        let later = now + Duration::from_secs(20);
        let load = turned_on(&mut state, later);
        assert_eq!(load.uris.len(), 6);
        assert_eq!(load.shuffle, Some(false));
        assert!(load.play);
        assert_eq!(load.uris[0], "spotify:track:b");
        assert!(load.position_ms >= 19_000, "{}", load.position_ms);
        assert_eq!(state.player.context.as_deref(), Some(LIST_URI));
        assert_eq!(
            state.mixed_in().collect::<Vec<_>>(),
            ["spotify:track:x", "spotify:track:y"]
        );
        // What is shown as next is next, as far as it is known.
        for (queued, uri) in state.player.queue.iter().zip(&load.uris[1..]) {
            assert_eq!(queued.song.uri, *uri);
        }
        // Off, still the same song, and nothing is shuffled.
        state.shuffle_step(None, later);
        assert_eq!(state.shuffling(), Shuffling::Off);
        assert_eq!(state.mixed_in().count(), 0);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.context_uri.as_deref(), Some(LIST_URI));
        assert_eq!(load.offset_uri.as_deref(), Some("spotify:track:b"));
        assert_eq!(load.shuffle, Some(false));
        assert!(load.position_ms >= 19_000);
        // And around once more. The songs are known by now.
        state.shuffle_step(None, later);
        assert_eq!(state.shuffling(), Shuffling::On);
        state.shuffle_step(None, later);
        assert_eq!(state.shuffling(), Shuffling::Smart);
        let out = commands(&mut state);
        assert!(
            !out.iter()
                .any(|sent| matches!(sent, Command::Account { .. }))
        );
        let load = out.into_iter().find_map(loaded).unwrap();
        assert_eq!(load.uris.len(), 6);
    }

    #[test]
    fn a_paused_song_stays_paused() {
        let now = Instant::now();
        let mut state = playing(now);
        state.toggle(now);
        assert!(!turned_on(&mut state, now).play);
        assert!(!state.player.playing);
        state.shuffle_step(None, now);
        assert!(!loads(&mut state).remove(0).play);
    }

    #[test]
    fn it_ends_without_its_page_and_from_a_song_that_was_mixed_in() {
        let now = Instant::now();
        let mut state = playing(now);
        turned_on(&mut state, now);
        state.open("spotify:album:x", now);
        state.event(Event::Local(Box::new(engine(Some("x"), 2))), now);
        loads(&mut state);
        state.shuffle_step(None, now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.context_uri, None);
        assert_eq!(
            load.uris,
            ["x", "a", "b", "c", "d"].map(|name| format!("spotify:track:{name}"))
        );
        assert_eq!(state.player.context.as_deref(), Some(LIST_URI));
    }

    #[test]
    fn a_page_set_to_it_starts_with_a_song_of_the_listeners() {
        let now = Instant::now();
        let mut state = offered(now);
        state.play_uri("spotify:album:x", now);
        loads(&mut state);
        asked(&mut state);
        state.shuffle_step(Some(LIST_URI), now);
        assert_eq!(state.page_shuffle().unwrap().mode, Shuffling::On);
        state.shuffle_step(Some(LIST_URI), now);
        assert_eq!(state.page_shuffle().unwrap().mode, Shuffling::Smart);
        assert_eq!(state.shuffling(), Shuffling::Off, "the album's own");
        let id = list_asked(&mut state);
        answer(&mut state, id, Ok(enhanced()), now);
        assert!(loads(&mut state).is_empty(), "nothing starts by itself");
        state.play_page(None, now);
        assert_eq!(state.shuffling(), Shuffling::Smart);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.uris.len(), 6);
        assert!(load.play);
        assert!(!load.uris[0].ends_with('x') && !load.uris[0].ends_with('y'));
    }

    #[test]
    fn a_page_played_before_its_list_is_read_gets_it_after() {
        let now = Instant::now();
        let mut state = offered(now);
        state.play_uri("spotify:album:x", now);
        commands(&mut state);
        state.shuffle_step(Some(LIST_URI), now);
        state.shuffle_step(Some(LIST_URI), now);
        let id = list_asked(&mut state);
        let row = state.page.as_ref().unwrap().row_id(2);
        state.play_row(&row, now);
        assert_eq!(state.shuffling(), Shuffling::Smart);
        let out = commands(&mut state);
        assert!(
            !out.iter().any(|sent| {
                matches!(
                    sent,
                    Command::Account {
                        ask: Ask::Enhanced(_),
                        ..
                    }
                )
            }),
            "asked once"
        );
        assert_eq!(out.into_iter().filter_map(loaded).count(), 1);
        answer(&mut state, id, Ok(enhanced()), now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.uris[0], "spotify:track:c", "it goes on");
        assert_eq!(state.mixed_in().count(), 2);
    }

    #[test]
    fn a_row_pressed_while_it_is_on_starts_the_mix_there() {
        let now = Instant::now();
        let mut state = playing(now);
        turned_on(&mut state, now);
        let row = state.page.as_ref().unwrap().row_id(2);
        state.play_row(&row, now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.uris.len(), 6);
        assert_eq!(load.uris[0], "spotify:track:c");
        assert_eq!(load.position_ms, 0);
        assert_eq!(state.shuffling(), Shuffling::Smart);
    }

    #[test]
    fn something_else_plays_without_it_and_the_page_remembers() {
        let now = Instant::now();
        let mut state = playing(now);
        turned_on(&mut state, now);
        state.play_uri("spotify:album:x", now);
        assert_eq!(state.shuffling(), Shuffling::On);
        assert_eq!(state.mixed_in().count(), 0);
        assert_eq!(state.page_shuffle().unwrap().mode, Shuffling::Smart);
    }

    #[test]
    fn one_that_cannot_be_read_leaves_plain_shuffle_and_says_so() {
        let now = Instant::now();
        let mut state = playing(now);
        state.shuffle_step(None, now);
        let id = list_asked(&mut state);
        answer(&mut state, id, Err(problem()), now);
        assert_eq!(state.shuffling(), Shuffling::On);
        assert!(state.player.shuffle);
        assert!(failed(&state));
        assert!(loads(&mut state).is_empty(), "the music goes on");
    }

    #[test]
    fn rapid_presses_settle_on_the_last_one() {
        let now = Instant::now();
        let mut state = playing(now);
        state.shuffle_step(None, now);
        let dropped = list_asked(&mut state);
        for expected in [Shuffling::Off, Shuffling::On, Shuffling::Smart] {
            state.shuffle_step(None, now);
            assert_eq!(state.shuffling(), expected);
        }
        state.shuffle_step(None, now);
        let late = list_asked(&mut state);
        for id in [dropped, late] {
            answer(&mut state, id, Ok(enhanced()), now);
            assert_eq!(state.shuffling(), Shuffling::Off);
        }
        assert!(loads(&mut state).is_empty());
        assert!(!failed(&state));
    }

    #[test]
    fn a_mix_that_waited_for_the_engine_stays_one() {
        let now = Instant::now();
        let mut state = playing(now);
        state.engine_ready = false;
        state.shuffle_step(None, now);
        let id = list_asked(&mut state);
        answer(&mut state, id, Ok(enhanced()), now);
        assert!(state.pending_load.is_some());
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        assert_eq!(loads(&mut state).len(), 1);
        assert_eq!(state.shuffling(), Shuffling::Smart);
    }
}
