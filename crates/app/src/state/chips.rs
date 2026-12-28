//! The chips over a page's songs: what Spotify can tune a playlist to, and
//! the tags that narrow Liked Songs.

use spotium_engine::chips::{LikedFilter, RESET, Tuning as Offered, TuningChip};

use super::*;

const FAILED: &str = "There was an issue tuning your playlist";
/// Spotify takes a moment to build a playlist anew. Until its header says so
/// it is read again, this many times, each wait longer by the first.
const REREADS: u32 = 3;
const REREAD: Duration = Duration::from_secs(2);

/// The chips of a page, as they show.
pub struct Chips<'a> {
    pub kind: &'static str,
    /// Ids and words.
    pub items: Vec<(&'a str, &'a str)>,
    pub selected: Option<&'a str>,
    pub pending: Option<&'a str>,
}

pub fn over(page: &Page) -> Option<Chips<'_>> {
    let chips = match page.kind {
        Kind::Playlist => page.tuning.shown(),
        Kind::Liked => page.tags.shown(),
        _ => return None,
    };
    (!chips.items.is_empty()).then_some(chips)
}

/// What Spotify can tune a playlist to, and what it was last asked for. The
/// strings here are signals; only the interface goes by the chips' ids.
#[derive(Debug, Default)]
pub struct Tuning {
    chips: Vec<TuningChip>,
    /// What the playlist is tuned to, as far as Spotify has answered.
    selected: Option<String>,
    wish: Option<Wish>,
    /// The one signal Spotify has not answered for, by number. A newer wish
    /// waits for its answer, so the newest is also the last one sent.
    sent: Option<(u64, Option<String>)>,
    /// How often the header was read and did not know about the last signal,
    /// while that is still worth waiting for.
    behind: Option<u32>,
    /// When the playlist has to be read again.
    pub reread: Option<Instant>,
}

/// What the listener asked for, until Spotify has answered.
#[derive(Debug)]
struct Wish {
    selected: Option<String>,
    /// The chip that was pressed.
    pressed: String,
}

impl Tuning {
    fn id(&self, signal: &str) -> Option<&str> {
        let chip = self.chips.iter().find(|chip| chip.signal == signal)?;
        Some(&chip.id)
    }

    fn showing(&self) -> Option<&String> {
        match &self.wish {
            Some(wish) => wish.selected.as_ref(),
            None => self.selected.as_ref(),
        }
    }

    fn shown(&self) -> Chips<'_> {
        Chips {
            kind: "tuning",
            items: self
                .chips
                .iter()
                .map(|chip| (chip.id.as_str(), chip.label.as_str()))
                .collect(),
            selected: self.showing().and_then(|signal| self.id(signal)),
            pending: self.wish.as_ref().and_then(|wish| self.id(&wish.pressed)),
        }
    }

    /// A chip was pressed: the selected one is taken back, another one takes
    /// its place. False when there is no such chip.
    fn press(&mut self, id: &str) -> bool {
        let Some(chip) = self.chips.iter().find(|chip| chip.id == id) else {
            return false;
        };
        let pressed = chip.signal.clone();
        self.wish = Some(Wish {
            selected: (self.showing() != Some(&pressed)).then(|| pressed.clone()),
            pressed,
        });
        self.behind = None;
        self.reread = None;
        true
    }

    /// The signal to send now, if there is one.
    fn send(&mut self, seq: u64) -> Option<String> {
        let wish = self.wish.as_ref().filter(|_| self.sent.is_none())?;
        self.sent = Some((seq, wish.selected.clone()));
        Some(wish.selected.clone().unwrap_or_else(|| RESET.to_string()))
    }

    /// Spotify answered for a signal. True when that was the last wish and
    /// it failed; what showed before is back then.
    fn answered(&mut self, seq: u64, worked: bool, now: Instant) -> bool {
        let Some((_, selected)) = self.sent.take_if(|(sent, _)| *sent == seq) else {
            return false;
        };
        let last = (self.wish.as_ref()).is_none_or(|wish| wish.selected == selected);
        if worked {
            self.selected = selected;
        }
        if !last {
            return false;
        }
        self.wish = None;
        self.behind = worked.then_some(0);
        // After a failure too: the signal may have come through.
        self.reread = Some(now);
        !worked
    }

    /// What the playlist's header says. `None` when it could not tell.
    pub fn adopt(&mut self, offered: Option<Offered>, now: Instant) {
        let Some(offered) = offered else { return };
        // The header may be from before the signal that is on its way.
        if self.wish.is_some() {
            return;
        }
        if offered.selected != self.selected
            && let Some(behind) = self.behind
            && behind < REREADS
        {
            self.behind = Some(behind + 1);
            self.reread = Some(now + REREAD * (behind + 1));
            // The chip that shows as selected has to stay.
            if !offered.chips.is_empty() {
                self.chips = offered.chips;
            }
            return;
        }
        self.behind = None;
        self.chips = offered.chips;
        self.selected = offered.selected;
    }
}

/// The tags over Liked Songs. One of them narrows the list here; Spotify is
/// not told.
#[derive(Debug, Default)]
pub struct Tags {
    /// Whether they were read at all.
    pub read: bool,
    filters: Vec<LikedFilter>,
    selected: Option<String>,
}

impl Tags {
    fn shown(&self) -> Chips<'_> {
        Chips {
            kind: "filter",
            items: self
                .filters
                .iter()
                .map(|filter| (filter.id.as_str(), filter.label.as_str()))
                .collect(),
            selected: self.selected.as_deref(),
            pending: None,
        }
    }

    /// The songs that have the selected tag; `None` when all of them show.
    pub fn songs(&self) -> Option<&HashSet<String>> {
        let selected = self.selected.as_ref()?;
        let filter = self.filters.iter().find(|filter| filter.id == *selected)?;
        Some(&filter.uris)
    }

    fn press(&mut self, id: &str) {
        self.selected = (self.selected.as_deref() != Some(id)).then(|| id.to_string());
    }

    /// Whether the songs that show may be others now.
    fn adopt(&mut self, filters: Vec<LikedFilter>) -> bool {
        let before = self.songs().cloned();
        self.read = true;
        self.filters = filters;
        if self.songs().is_none() {
            self.selected = None;
        }
        self.songs() != before.as_ref()
    }
}

impl State {
    pub fn chip(&mut self, id: &str) {
        let Some(page) = &mut self.page else { return };
        match page.kind {
            Kind::Playlist => {
                if page.tuning.press(id) {
                    self.dirty.chips = true;
                    let id = page.id.clone();
                    self.send_signal(&id);
                }
            }
            Kind::Liked if page.tags.filters.iter().any(|filter| filter.id == id) => {
                self.dirty.chips = true;
                self.arrange(|page| page.tags.press(id));
            }
            _ => {}
        }
    }

    /// A playlist that is open or was, wherever it is kept.
    fn playlist_by_id(&mut self, id: &str) -> Option<&mut Page> {
        self.page
            .iter_mut()
            .chain(&mut self.recent)
            .find(|page| page.kind == Kind::Playlist && page.id == id)
    }

    /// Only ever for a chip the listener pressed: it changes their playlist.
    fn send_signal(&mut self, id: &str) {
        let seq = self.next_generation();
        if let Some(page) = self.playlist_by_id(id)
            && let Some(signal) = page.tuning.send(seq)
        {
            self.command(Command::TunePlaylist {
                id: id.to_string(),
                signal,
                seq,
            });
        }
    }

    pub(super) fn tuned(&mut self, id: &str, seq: u64, worked: bool, now: Instant) {
        let Some(page) = self.playlist_by_id(id) else {
            return;
        };
        let failed = page.tuning.answered(seq, worked, now);
        // A newer wish may have waited for this.
        self.send_signal(id);
        if failed {
            self.say(FAILED, true);
        }
        let open = self.page.as_mut().filter(|page| page.id == id);
        let Some(page) = open else { return };
        self.dirty.chips = true;
        // One that is not open is read again once it is.
        if page.tuning.reread.is_some_and(|at| now >= at) {
            self.retry_page(now);
        }
    }

    /// Asks for the tags over Liked Songs. Without the engine there is
    /// nobody to ask; they are asked for once it is there.
    pub(super) fn ask_tags(&mut self) {
        if let Some(page) = &self.page
            && page.kind == Kind::Liked
            && self.engine_ready
        {
            self.command(Command::LikedFilters {
                generation: page.generation,
            });
        }
    }

    pub(super) fn tags_arrived(
        &mut self,
        generation: u64,
        result: Result<Vec<LikedFilter>, String>,
    ) {
        let filters = match result {
            Ok(filters) => filters,
            Err(error) => {
                log::info!("the filters of the liked songs could not be read: {error}");
                return;
            }
        };
        let Some((page, open)) = self.page_of(generation) else {
            return;
        };
        let others = page.tags.adopt(filters);
        if others {
            page.arrange();
        }
        if open {
            self.dirty.chips = true;
            if others {
                self.dirty.rows = Rows::All;
                self.load_more();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, engine, opened, songs};
    use super::*;
    use spotium_engine::api::models::SavedTrack;

    const LIST: &str = "spotify:playlist:abc";

    fn signal(id: &str) -> String {
        format!("session_control_display$rows${id}")
    }

    fn offered(ids: &[&str], selected: Option<&str>) -> Offered {
        Offered {
            chips: ids
                .iter()
                .map(|id| TuningChip {
                    id: id.to_string(),
                    label: id.to_uppercase(),
                    signal: signal(id),
                })
                .collect(),
            selected: selected.map(signal),
        }
    }

    fn header(state: &mut State, tuning: Option<Offered>, now: Instant) {
        let generation = state.page.as_ref().unwrap().generation;
        state.event(
            Event::Api(Box::new(ApiResponse::Playlist {
                id: "abc".to_string(),
                generation,
                result: Ok(Playlist {
                    id: "abc".to_string(),
                    header_image: Some("https://example.invalid/wide".to_string()),
                    tuning,
                    ..Playlist::default()
                }),
            })),
            now,
        );
    }

    /// An open playlist with three chips, none selected.
    fn tunable(now: Instant) -> State {
        let mut state = opened(now);
        header(
            &mut state,
            Some(offered(&["chill", "hype", "new"], None)),
            now,
        );
        commands(&mut state);
        state.dirty = Dirty::default();
        state
    }

    fn sent(state: &mut State) -> Vec<(String, u64)> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::TunePlaylist { id, signal, seq } => {
                    assert_eq!(id, "abc");
                    Some((signal, seq))
                }
                _ => None,
            })
            .collect()
    }

    fn answer(state: &mut State, seq: u64, worked: bool, now: Instant) {
        state.event(
            Event::PlaylistTuned {
                id: "abc".to_string(),
                seq,
                result: worked.then_some(()).ok_or_else(|| "HTTP 500".to_string()),
            },
            now,
        );
    }

    /// The selected chip and the one being waited for.
    fn shown(state: &State) -> (Option<&str>, Option<&str>) {
        let chips = over(state.page.as_ref().unwrap()).unwrap();
        (chips.selected, chips.pending)
    }

    fn header_asked(state: &mut State) -> bool {
        commands(state)
            .iter()
            .any(|command| matches!(command, Command::Api(ApiRequest::Playlist { .. })))
    }

    #[test]
    fn a_playlist_shows_what_it_can_be_tuned_to() {
        let now = Instant::now();
        let mut state = opened(now);
        assert!(over(state.page.as_ref().unwrap()).is_none());
        header(
            &mut state,
            Some(offered(&["chill", "hype"], Some("hype"))),
            now,
        );
        assert!(state.dirty.chips);
        // Looking at a playlist sends it nothing.
        assert!(sent(&mut state).is_empty());
        let page = state.page.as_ref().unwrap();
        let chips = over(page).unwrap();
        assert_eq!(chips.kind, "tuning");
        assert_eq!(chips.items, [("chill", "CHILL"), ("hype", "HYPE")]);
        assert_eq!(shown(&state), (Some("hype"), None));
        assert_eq!(
            page.header_image.as_deref(),
            Some("https://example.invalid/wide")
        );
        // An answer that cannot tell takes nothing away, one that can does.
        header(&mut state, None, now);
        assert_eq!(shown(&state), (Some("hype"), None));
        header(&mut state, Some(Offered::default()), now);
        assert!(over(state.page.as_ref().unwrap()).is_none());
    }

    #[test]
    fn a_press_shows_at_once_and_the_playlist_is_read_again() {
        let now = Instant::now();
        let mut state = tunable(now);
        state.chip("chill");
        assert_eq!(shown(&state), (Some("chill"), Some("chill")));
        assert!(state.dirty.chips);
        let requests = sent(&mut state);
        assert_eq!(requests.len(), 1);
        assert_eq!(requests[0].0, signal("chill"));

        // A header from before the press does not undo it.
        header(&mut state, Some(offered(&["chill", "hype"], None)), now);
        assert_eq!(shown(&state), (Some("chill"), Some("chill")));
        commands(&mut state);

        answer(&mut state, requests[0].1, true, now);
        assert_eq!(shown(&state), (Some("chill"), None));
        assert!(state.notice.is_none());
        assert!(header_asked(&mut state));
        header(
            &mut state,
            Some(offered(&["chill", "hype"], Some("chill"))),
            now,
        );
        assert_eq!(shown(&state), (Some("chill"), None));
        assert!(state.page.as_ref().unwrap().tuning.reread.is_none());
        assert!(sent(&mut state).is_empty());
    }

    #[test]
    fn pressing_the_selected_chip_takes_it_back() {
        let now = Instant::now();
        let mut state = opened(now);
        header(&mut state, Some(offered(&["chill"], Some("chill"))), now);
        commands(&mut state);
        state.chip("chill");
        assert_eq!(shown(&state), (None, Some("chill")));
        let requests = sent(&mut state);
        assert_eq!(requests[0].0, "session-control-reset");
        answer(&mut state, requests[0].1, true, now);
        assert_eq!(shown(&state), (None, None));
    }

    #[test]
    fn a_press_that_fails_goes_back_and_says_so() {
        let now = Instant::now();
        let mut state = opened(now);
        header(
            &mut state,
            Some(offered(&["chill", "hype"], Some("hype"))),
            now,
        );
        commands(&mut state);
        state.chip("chill");
        let (_, seq) = sent(&mut state)[0].clone();
        answer(&mut state, seq, false, now);
        assert_eq!(shown(&state), (Some("hype"), None));
        let notice = state.notice.as_ref().unwrap();
        assert_eq!((notice.text.as_str(), notice.error), (FAILED, true));
        // It may have come through, so Spotify is asked, not told again.
        let requests = commands(&mut state);
        assert!(
            requests
                .iter()
                .any(|command| matches!(command, Command::Api(ApiRequest::Playlist { .. })))
        );
        assert!(
            !requests
                .iter()
                .any(|command| matches!(command, Command::TunePlaylist { .. }))
        );
    }

    #[test]
    fn of_quick_presses_the_last_one_wins() {
        let now = Instant::now();
        let mut state = tunable(now);
        state.chip("chill");
        state.chip("hype");
        state.chip("new");
        assert_eq!(shown(&state), (Some("new"), Some("new")));
        let first = sent(&mut state);
        assert_eq!(first.len(), 1);

        // The first one failing is nobody's concern any more.
        answer(&mut state, first[0].1, false, now);
        assert!(state.notice.is_none());
        assert_eq!(shown(&state), (Some("new"), Some("new")));
        let last = sent(&mut state);
        assert_eq!(last.len(), 1);
        assert_eq!(last[0].0, signal("new"));

        // An answer that comes twice says nothing about the newer one.
        answer(&mut state, first[0].1, false, now);
        assert_eq!(shown(&state), (Some("new"), Some("new")));
        answer(&mut state, last[0].1, true, now);
        assert_eq!(shown(&state), (Some("new"), None));
        assert!(sent(&mut state).is_empty());
    }

    #[test]
    fn the_last_press_failing_goes_back_to_the_one_that_worked() {
        let now = Instant::now();
        let mut state = tunable(now);
        state.chip("chill");
        state.chip("hype");
        let (_, first) = sent(&mut state)[0].clone();
        answer(&mut state, first, true, now);
        let (_, last) = sent(&mut state)[0].clone();
        answer(&mut state, last, false, now);
        assert_eq!(shown(&state), (Some("chill"), None));
        assert!(state.notice.is_some());
    }

    #[test]
    fn a_header_that_lags_behind_is_read_again_a_few_times() {
        let now = Instant::now();
        let mut state = tunable(now);
        state.chip("chill");
        let (_, seq) = sent(&mut state)[0].clone();
        answer(&mut state, seq, true, now);
        let mut at = now;
        for wait in 1..=REREADS {
            commands(&mut state);
            header(&mut state, Some(offered(&["chill", "hype"], None)), at);
            assert_eq!(shown(&state), (Some("chill"), None));
            at += REREAD * wait;
            let reread = state.page.as_ref().unwrap().tuning.reread;
            assert_eq!(reread, Some(at));
            state.tick(at);
            assert!(header_asked(&mut state));
        }
        // By now that is how it is.
        header(&mut state, Some(offered(&["chill", "hype"], None)), at);
        assert_eq!(shown(&state), (None, None));
        assert!(state.page.as_ref().unwrap().tuning.reread.is_none());
    }

    #[test]
    fn a_playlist_left_behind_is_read_again_when_it_is_back() {
        let now = Instant::now();
        let mut state = tunable(now);
        state.chip("chill");
        state.chip("hype");
        let (_, first) = sent(&mut state)[0].clone();
        state.open("spotify:album:x", now);
        assert!(over(state.page.as_ref().unwrap()).is_none());
        // The newest press still goes out.
        answer(&mut state, first, true, now);
        let (last, seq) = sent(&mut state)[0].clone();
        assert_eq!(last, signal("hype"));
        answer(&mut state, seq, true, now);
        assert!(!header_asked(&mut state));

        state.dirty = Dirty::default();
        state.go(-1, now);
        assert_eq!(state.nav.uri, LIST);
        assert!(state.dirty.chips);
        assert_eq!(shown(&state), (Some("hype"), None));
        assert!(header_asked(&mut state));
    }

    #[test]
    fn unknown_chips_and_pages_without_any_send_nothing() {
        let now = Instant::now();
        let mut state = tunable(now);
        state.chip("other");
        state.open("spotify:album:x", now);
        state.chip("chill");
        assert!(sent(&mut state).is_empty());
    }

    fn filter(id: &str, names: &[&str]) -> LikedFilter {
        LikedFilter {
            id: id.to_string(),
            label: id.to_uppercase(),
            uris: names
                .iter()
                .map(|name| format!("spotify:track:{name}"))
                .collect(),
        }
    }

    fn asked_tags(state: &mut State) -> Option<u64> {
        commands(state)
            .into_iter()
            .find_map(|command| match command {
                Command::LikedFilters { generation } => Some(generation),
                _ => None,
            })
    }

    /// Liked Songs, open, with the songs a to d.
    fn liked(state: &mut State, now: Instant) -> u64 {
        state.open(LIKED, now);
        let generation = state.page.as_ref().unwrap().generation;
        let songs = songs(&["a", "b", "c", "d"]);
        let page = spotium_engine::api::models::Page {
            total: 4,
            items: songs
                .items
                .into_iter()
                .filter_map(|item| match item.item {
                    Some(spotium_engine::api::models::PlayableItem::Track(track)) => {
                        Some(SavedTrack {
                            track,
                            ..SavedTrack::default()
                        })
                    }
                    _ => None,
                })
                .collect(),
            ..Default::default()
        };
        state.event(
            Event::Api(Box::new(ApiResponse::SavedTracks {
                offset: 0,
                generation,
                account_id: None,
                result: Ok(page),
            })),
            now,
        );
        generation
    }

    #[test]
    fn a_tag_narrows_liked_songs_and_tells_spotify_nothing() {
        let now = Instant::now();
        let mut state = opened(now);
        let generation = liked(&mut state, now);
        assert_eq!(asked_tags(&mut state), Some(generation));
        assert!(over(state.page.as_ref().unwrap()).is_none());
        let filters = vec![filter("chill", &["b", "d"]), filter("rock", &["a"])];
        state.event(
            Event::LikedFilters {
                generation,
                result: Ok(filters),
            },
            now,
        );
        assert_eq!(shown(&state), (None, None));
        commands(&mut state);

        state.dirty = Dirty::default();
        state.chip("chill");
        assert_eq!(shown(&state), (Some("chill"), None));
        assert!(state.dirty.chips && state.dirty.rows == Rows::All);
        let page = state.page.as_ref().unwrap();
        assert_eq!((page.view(), page.total()), (vec![1, 3], 4));
        assert!(!page.in_own_order());
        // The words typed narrow it further.
        state.filter("d");
        assert_eq!(state.page.as_ref().unwrap().view(), [3]);
        state.filter("");

        state.chip("rock");
        assert_eq!(state.page.as_ref().unwrap().view(), [0]);
        state.chip("rock");
        assert_eq!(shown(&state), (None, None));
        assert!(state.page.as_ref().unwrap().in_own_order());
        assert!(
            commands(&mut state)
                .iter()
                .all(|command| matches!(command, Command::Api(ApiRequest::Contains { .. })))
        );
    }

    #[test]
    fn a_tag_no_longer_offered_lets_go_of_the_songs() {
        let now = Instant::now();
        let mut state = opened(now);
        let generation = liked(&mut state, now);
        let arrive = |state: &mut State, result| {
            state.event(Event::LikedFilters { generation, result }, now);
        };
        arrive(&mut state, Ok(vec![filter("chill", &["b"])]));
        state.chip("chill");
        // Not being able to read them changes nothing.
        arrive(&mut state, Err("HTTP 500".to_string()));
        assert_eq!(state.page.as_ref().unwrap().view(), [1]);
        arrive(&mut state, Ok(vec![filter("chill", &["b", "c"])]));
        assert_eq!(state.page.as_ref().unwrap().view(), [1, 2]);
        arrive(&mut state, Ok(Vec::new()));
        assert!(state.page.as_ref().unwrap().in_own_order());
        assert!(over(state.page.as_ref().unwrap()).is_none());
    }

    #[test]
    fn the_tags_wait_for_the_engine() {
        let now = Instant::now();
        let mut state = opened(now);
        state.engine_ready = false;
        let generation = liked(&mut state, now);
        assert_eq!(asked_tags(&mut state), None);
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        assert_eq!(asked_tags(&mut state), Some(generation));
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        assert_eq!(asked_tags(&mut state), None);
    }
}
