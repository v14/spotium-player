//! Pins, artists not to play, playlists left out of the listener's taste, and
//! finished episodes: four lists that things are put on and taken off.

use super::*;

/// Songs passed over in a row, before a list of nothing else plays anyway.
const PASSES: u8 = 20;

struct Pressed {
    switch: Switch,
    /// Where it was before it was taken off.
    at: usize,
}

#[derive(Default)]
pub(super) struct Marks {
    lists: HashMap<Set, Vec<String>>,
    /// The number of the question each list answers.
    read: HashMap<Set, u64>,
    pressed: HashMap<(Set, String), Pressed>,
    /// A song the listener pressed, by whomever it is.
    wanted: Option<String>,
    passed: u8,
}

/// Whether a list takes such a thing at all.
fn takes(set: Set, uri: &str) -> bool {
    let kind = uri_kind(uri);
    match set {
        Set::Pins => {
            uri == LIKED
                || uri.starts_with("folder:")
                || matches!(kind, Some("playlist" | "album" | "artist" | "show"))
        }
        Set::HiddenArtists => kind == Some("artist"),
        Set::LeftOut => kind == Some("playlist"),
        Set::Finished => kind == Some("episode"),
    }
}

fn failure(set: Set, on: bool) -> &'static str {
    match (set, on) {
        (Set::Pins, true) => "That could not be pinned",
        (Set::Pins, false) => "The pin could not be removed",
        (Set::HiddenArtists, _) => "That artist's songs could not be changed",
        (Set::LeftOut, _) => "Your taste profile could not be changed",
        (Set::Finished, _) => "The episode could not be marked",
    }
}

/// Where something new goes: a new pin under the others, as Spotify puts it,
/// and on top of every other list.
fn place(set: Set) -> usize {
    match set {
        Set::Pins => usize::MAX,
        _ => 0,
    }
}

/// Puts a thing on a list or takes it off, and says where it was.
fn put(list: &mut Vec<String>, uri: &str, on: bool, at: usize) -> usize {
    let found = list.iter().position(|item| item == uri);
    match (found, on) {
        (Some(found), false) => {
            list.remove(found);
            found
        }
        (None, true) => {
            list.insert(at.min(list.len()), uri.to_string());
            0
        }
        _ => found.unwrap_or_default(),
    }
}

impl State {
    /// A list as it shows, once it was read.
    pub fn marked_uris(&self, set: Set) -> Option<&[String]> {
        self.account.marks.lists.get(&set).map(Vec::as_slice)
    }

    fn is_marked(&self, set: Set, uri: &str) -> bool {
        self.marked_uris(set)
            .is_some_and(|list| list.iter().any(|item| item == uri))
    }

    pub fn mark(&mut self, set: Set, uri: &str, on: bool) {
        let uri = if uri.ends_with(":collection") {
            LIKED
        } else {
            uri
        };
        if !takes(set, uri) || self.is_marked(set, uri) == on {
            return;
        }
        let marks = &mut self.account.marks;
        // What is not known cannot be shown changed.
        let Some(list) = marks.lists.get_mut(&set) else {
            return;
        };
        let at = put(list, uri, on, place(set));
        let pressed = marks
            .pressed
            .entry((set, uri.to_string()))
            .or_insert_with(|| Pressed {
                switch: Switch::default(),
                at,
            });
        if !on {
            pressed.at = at;
        }
        if pressed.switch.press(on) {
            self.ask(Ask::Mark {
                set,
                uri: uri.to_string(),
                on,
            });
        }
        self.redraw(Key::Account);
    }

    pub(super) fn marked(
        &mut self,
        set: Set,
        uri: String,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let marks = &mut self.account.marks;
        let key = (set, uri);
        let Some(pressed) = marks.pressed.get_mut(&key) else {
            return;
        };
        match pressed.switch.answered(result.is_ok(), now) {
            After::Settled => {}
            After::Send(on) => {
                let (set, uri) = key;
                self.ask(Ask::Mark { set, uri, on });
            }
            After::Undone => {
                let (on, at) = (pressed.switch.on, pressed.at);
                marks.pressed.remove(&key);
                if let Some(list) = marks.lists.get_mut(&set) {
                    put(list, &key.1, on, at);
                }
                if let Err(problem) = result {
                    self.refused(&problem, failure(set, !on));
                }
                self.redraw(Key::Account);
            }
        }
    }

    pub(super) fn marks_arrived(
        &mut self,
        id: u64,
        set: Set,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let Ok(Answer::Marks(mut uris)) = result else {
            return;
        };
        let marks = &mut self.account.marks;
        if marks.read.get(&set).is_some_and(|&read| read > id) {
            return;
        }
        marks.read.insert(set, id);
        marks.pressed.retain(|(of, uri), pressed| {
            if *of == set {
                let read = uris.contains(uri);
                let on = pressed.switch.over(read, now);
                if on != read {
                    put(&mut uris, uri, on, place(set));
                }
            }
            pressed.switch.live(now)
        });
        marks.lists.insert(set, uris);
        self.redraw(Key::Account);
    }

    // Artists not to play

    pub(in crate::state) fn is_hidden(&self, song: &Song) -> bool {
        song.artist_uri
            .as_deref()
            .is_some_and(|artist| self.is_marked(Set::HiddenArtists, artist))
    }

    /// The listener pressed this very song.
    pub(in crate::state) fn wants_song(&mut self, uri: &str) {
        self.account.marks.wanted = Some(uri.to_string());
    }

    pub(in crate::state) fn passes_again(&mut self) {
        self.account.marks.passed = 0;
    }

    /// Goes on from a song that came up by itself and is by an artist the
    /// listener does not want to hear.
    pub(in crate::state) fn pass_hidden(&mut self, now: Instant) {
        let Some(song) = &self.player.song else {
            return;
        };
        let wanted = self.account.marks.wanted.take();
        if !self.is_hidden(song) || wanted.as_ref() == Some(&song.uri) {
            self.passes_again();
            return;
        }
        if self.away() || self.account.marks.passed >= PASSES || self.plays_only_hidden() {
            return;
        }
        self.account.marks.passed += 1;
        self.next(now);
    }

    /// The listener chose an album, which plays whole, or something with
    /// nothing but such songs in it.
    fn plays_only_hidden(&self) -> bool {
        let context = self.player.context.as_deref();
        if context.is_some_and(|uri| {
            uri_kind(uri) == Some("album") || self.is_marked(Set::HiddenArtists, uri)
        }) {
            return true;
        }
        self.page
            .iter()
            .chain(&self.recent)
            .find(|page| Some(page.uri.as_str()) == context)
            .is_some_and(|page| {
                let mut songs = (0..page.total()).filter_map(|at| page.song(at)).peekable();
                songs.peek().is_some() && songs.all(|song| self.is_hidden(song))
            })
    }
}

#[cfg(test)]
mod tests {
    use spotium_engine::api::models::ArtistRef;

    use super::super::tests::*;
    use super::*;

    const X: &str = "spotify:album:x";
    const Y: &str = "spotify:playlist:y";
    const LOUD: &str = "spotify:artist:loud";

    fn read(state: &mut State, set: Set, uris: &[&str], now: Instant) {
        let id = state.ask(Ask::Marks(set));
        let uris = uris.iter().map(|uri| uri.to_string()).collect();
        answer(state, id, Ok(Answer::Marks(uris)), now);
        asked(state);
    }

    fn sent(state: &mut State) -> Vec<(u64, String, bool)> {
        asked(state)
            .into_iter()
            .filter_map(|(id, ask)| match ask {
                Ask::Mark { uri, on, .. } => Some((id, uri, on)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_pin_shows_at_once_under_the_others_and_goes_when_refused() {
        let now = Instant::now();
        let mut state = opened(now);
        state.mark(Set::Pins, X, true);
        assert!(sent(&mut state).is_empty(), "the pins are not known yet");
        read(&mut state, Set::Pins, &[Y], now);
        state.dirty = Dirty::default();
        state.mark(Set::Pins, X, true);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [Y, X]);
        assert!(state.dirty.account.contains(&Key::Account));
        let press = sent(&mut state);
        assert_eq!(press.len(), 1);
        answer(&mut state, press[0].0, Err(problem()), now);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [Y]);
        assert!(failed(&state));
        assert!(sent(&mut state).is_empty(), "it is not sent again");
    }

    #[test]
    fn an_unpinned_row_comes_back_where_it_was() {
        let now = Instant::now();
        let mut state = opened(now);
        read(&mut state, Set::Pins, &[X, Y, LIKED], now);
        state.mark(Set::Pins, Y, false);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [X, LIKED]);
        let press = sent(&mut state);
        answer(&mut state, press[0].0, Err(problem()), now);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [X, Y, LIKED]);
    }

    #[test]
    fn four_pins_keep_their_order_through_a_press_and_its_undoing() {
        const HARBOR: &str = "spotify:playlist:harbor";
        const ATTIC: &str = "spotify:playlist:attic";
        const LANTERNS: &str = "spotify:playlist:lanterns";
        let now = Instant::now();
        let mut state = opened(now);
        read(&mut state, Set::Pins, &[LIKED, HARBOR, ATTIC], now);
        state.mark(Set::Pins, LANTERNS, true);
        let all = [LIKED, HARBOR, ATTIC, LANTERNS];
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), all);
        let press = sent(&mut state);
        answer(&mut state, press[0].0, Ok(Answer::Done), now);
        // Unpinned, refused, and back between the same two.
        state.mark(Set::Pins, HARBOR, false);
        let press = sent(&mut state);
        answer(&mut state, press[0].0, Err(problem()), now);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), all);
        // Unpinned and pinned again, it is the newest.
        state.mark(Set::Pins, HARBOR, false);
        state.mark(Set::Pins, HARBOR, true);
        assert_eq!(
            state.marked_uris(Set::Pins).unwrap(),
            [LIKED, ATTIC, LANTERNS, HARBOR]
        );
    }

    #[test]
    fn pins_read_from_before_a_press_do_not_undo_it() {
        let now = Instant::now();
        let mut state = opened(now);
        read(&mut state, Set::Pins, &[], now);
        state.mark(Set::Pins, X, true);
        let press = sent(&mut state);
        read(&mut state, Set::Pins, &[Y], now);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [Y, X]);
        answer(&mut state, press[0].0, Ok(Answer::Done), now);
        read(&mut state, Set::Pins, &[Y], now);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [Y, X]);
        read(&mut state, Set::Pins, &[Y], now + CATCHES_UP);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [Y]);
    }

    #[test]
    fn an_older_answer_never_replaces_a_newer_one() {
        let now = Instant::now();
        let mut state = opened(now);
        let old = state.ask(Ask::Marks(Set::Pins));
        read(&mut state, Set::Pins, &[X], now);
        answer(&mut state, old, Ok(Answer::Marks(vec![])), now);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [X]);
    }

    #[test]
    fn news_of_pins_reads_them_again() {
        let now = Instant::now();
        let mut state = opened(now);
        state.event(Event::AccountPush(Push::Pins), now);
        assert!(matches!(
            asked(&mut state).as_slice(),
            [(_, Ask::Marks(Set::Pins))]
        ));
    }

    #[test]
    fn each_list_takes_only_its_own_kind() {
        let now = Instant::now();
        let mut state = opened(now);
        for set in Set::ALL {
            read(&mut state, set, &[], now);
        }
        state.mark(Set::HiddenArtists, X, true);
        state.mark(Set::LeftOut, X, true);
        state.mark(Set::Finished, X, true);
        state.mark(Set::Pins, "spotify:track:a", true);
        assert!(sent(&mut state).is_empty());
        state.mark(Set::Pins, "spotify:user:me:collection", true);
        state.mark(Set::Finished, "spotify:episode:e", true);
        assert_eq!(sent(&mut state).len(), 2);
        assert_eq!(state.marked_uris(Set::Pins).unwrap(), [LIKED]);
    }

    fn by(artist: &str, song: &str, sequence: u64) -> LocalState {
        let mut state = engine(Some(song), sequence);
        state.track.as_mut().unwrap().artists = vec![ArtistRef {
            name: artist.to_string(),
            uri: Some(format!("spotify:artist:{artist}")),
            ..ArtistRef::default()
        }];
        state
    }

    fn skips(state: &mut State) -> usize {
        commands(state)
            .iter()
            .filter(|command| matches!(command, Command::Player(PlayerCommand::Next)))
            .count()
    }

    #[test]
    fn a_hidden_artists_song_is_passed_over_unless_it_was_pressed() {
        let now = Instant::now();
        let mut state = opened(now);
        read(&mut state, Set::HiddenArtists, &[LOUD], now);
        state.event(Event::Local(Box::new(by("calm", "p", 1))), now);
        assert_eq!(skips(&mut state), 0);
        state.event(Event::Local(Box::new(by("loud", "q", 2))), now);
        assert_eq!(skips(&mut state), 1);
        // Not again for the same song.
        state.event(Event::Local(Box::new(by("loud", "q", 2))), now);
        assert_eq!(skips(&mut state), 0);
        state.play_song("spotify:track:r", now);
        state.event(Event::Local(Box::new(by("loud", "r", 3))), now);
        assert_eq!(skips(&mut state), 0);
    }

    #[test]
    fn a_list_of_nothing_else_does_not_run_through() {
        let now = Instant::now();
        let mut state = opened(now);
        read(&mut state, Set::HiddenArtists, &[LOUD], now);
        for at in 0..40 {
            let song = format!("s{at}");
            state.event(Event::Local(Box::new(by("loud", &song, at + 1))), now);
        }
        assert_eq!(skips(&mut state), usize::from(PASSES));
    }
}
