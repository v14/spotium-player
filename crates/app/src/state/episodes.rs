//! Episodes: where the listener stopped in each, their chapters and their
//! words.
//!
//! Spotify does not learn where this player stops, so that is kept on this
//! computer. What was heard on another device shows as a change in what
//! Spotify says, and then that is right.

use std::time::{Duration, Instant};

use spotium_engine::api::models::Episode;
use spotium_engine::kept::Stopped;
use spotium_engine::places::{Place, Reading, Transcript};

use super::pages::For;
use super::*;
use crate::card::CardKind;

/// How often it is noted where the playing episode is.
const EVERY: Duration = Duration::from_secs(5);
/// How often that is written to disk while it plays on.
const WRITTEN: Duration = Duration::from_secs(60);
/// An episode with no more than this left is finished.
const END_MS: u32 = 30_000;

/// Where the listener stopped, and whether that was the end.
pub type Progress = (u32, bool);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    #[default]
    Loading,
    Ready,
    None,
}

#[derive(Clone, Default)]
pub struct Words {
    pub uri: String,
    pub status: Status,
    pub read: Transcript,
}

#[derive(Default)]
pub struct Episodes {
    /// As Spotify has it.
    theirs: HashMap<String, Progress>,
    note_at: Option<Instant>,
    written_at: Option<Instant>,
    /// Where the next start of an episode is to be, chosen by the listener.
    from: Option<(String, u32)>,
    /// The playing episode, and what it is divided into.
    pub chapters: Option<(String, Vec<Card>)>,
    /// The words an episode's page shows.
    pub words: Option<Words>,
    /// Those the player shows, of whatever plays.
    pub spoken: Option<Words>,
}

fn is_episode(uri: &str) -> bool {
    uri_kind(uri) == Some("episode")
}

impl State {
    pub fn progress(&self, uri: &str) -> Option<Progress> {
        if !is_episode(uri) {
            return None;
        }
        let kept = self.pages.kept.episodes.iter();
        let here = kept.into_iter().find(|stopped| stopped.uri == uri);
        here.map(|stopped| (stopped.ms, stopped.finished))
            .or_else(|| self.pages.episodes.theirs.get(uri).copied())
    }

    /// What Spotify says about an episode.
    pub(super) fn learn_progress(&mut self, uri: &str, theirs: Progress) {
        self.pages.episodes.theirs.insert(uri.to_string(), theirs);
        let kept = &mut self.pages.kept.episodes;
        let Some(at) = kept.iter().position(|stopped| stopped.uri == uri) else {
            return;
        };
        match kept[at].theirs {
            None => kept[at].theirs = Some(theirs),
            Some(known) if known == theirs => return,
            // It went on somewhere else since.
            Some(_) => {
                kept.remove(at);
            }
        }
        self.dirty.pages.kept = true;
    }

    /// The same for the episodes of a podcast. Which of them are finished.
    pub(super) fn learn_episodes(&mut self, episodes: &[Episode]) -> Vec<(String, bool)> {
        let mut finished = Vec::new();
        for episode in episodes {
            let card = Card::episode(episode, None);
            self.learn_card(&card);
            let progress = self.progress(&card.uri);
            finished.push((card.uri, progress.is_some_and(|(_, finished)| finished)));
        }
        finished
    }

    pub(super) fn learn_card(&mut self, card: &Card) {
        if card.kind != CardKind::Episode || card.more.finished.is_none() {
            return;
        }
        let ms = card.more.progress_ms.unwrap_or_default() as u32;
        self.learn_progress(&card.uri, (ms, card.more.finished == Some(true)));
    }

    /// Where a song that is about to start does so.
    pub(super) fn start_of(&mut self, uri: &str) -> u32 {
        let chosen = self.pages.episodes.from.take();
        if let Some((_, ms)) = chosen.filter(|(known, _)| known == uri) {
            return ms;
        }
        match self.progress(uri) {
            Some((ms, false)) => ms,
            _ => 0,
        }
    }

    /// Plays an episode from there, or from where it was left.
    pub fn play_episode(&mut self, uri: &str, ms: Option<u32>, now: Instant) {
        if !is_episode(uri) {
            return;
        }
        if self
            .player
            .song
            .as_ref()
            .is_some_and(|song| song.uri == uri)
        {
            if let Some(ms) = ms {
                self.seek(ms, now);
            }
            if !self.player.playing {
                self.toggle(now);
            }
            return;
        }
        self.pages.episodes.from = ms.map(|ms| (uri.to_string(), ms));
        let page = self.page.as_ref();
        let row = page
            .filter(|page| page.kind == Kind::Show)
            .and_then(|page| page.positions_of(uri).find(|&at| page.shows(at)));
        match row {
            Some(_) => self.play_from(row, now),
            None => self.play_song(uri, now),
        }
    }

    /// Whether where it is now is worth noting: it plays here, for real.
    fn notable(&self) -> Option<&Song> {
        let song = self.player.song.as_ref()?;
        let plays = is_episode(&song.uri) && !self.away() && self.player.settled();
        (plays && song.duration_ms > 0).then_some(song)
    }

    pub(super) fn note_at(&self) -> Option<Instant> {
        let at = self.pages.episodes.note_at?;
        (self.player.running() && self.notable().is_some()).then_some(at)
    }

    /// Notes where the playing episode is. Before `now` is due only when it
    /// has just stopped.
    pub(super) fn note_progress(&mut self, now: Instant) {
        let running = self.player.running();
        let due = self.pages.episodes.note_at;
        if running && due.is_some_and(|at| now < at) {
            return;
        }
        let Some(song) = self.notable() else {
            return;
        };
        let (uri, length) = (song.uri.clone(), song.duration_ms);
        let ms = self.player.position_ms(now);
        if !running && due.is_none() {
            return;
        }
        self.pages.episodes.note_at = running.then_some(now + EVERY);
        // It has only just begun: that would forget where it was.
        if due.is_none() || ms == 0 {
            return;
        }
        let finished = ms.saturating_add(END_MS) >= length;
        let before = self.progress(&uri);
        let theirs = self.pages.episodes.theirs.get(&uri).copied();
        self.pages.kept.stopped(Stopped {
            uri: uri.clone(),
            ms: if finished { 0 } else { ms },
            finished,
            theirs,
        });
        let written = self.pages.episodes.written_at;
        if !running || written.is_none_or(|at| now.duration_since(at) >= WRITTEN) {
            self.pages.episodes.written_at = Some(now);
            self.dirty.pages.kept = true;
        }
        self.progress_shows(&uri, before.is_some_and(|(_, was)| was) != finished);
    }

    /// Draws again what shows the progress of an episode.
    fn progress_shows(&mut self, uri: &str, turned: bool) {
        let finished = self.progress(uri).is_some_and(|(_, finished)| finished);
        if turned {
            let pages = self.page.iter_mut().chain(&mut self.recent);
            for page in pages.filter(|page| page.kind == Kind::Show) {
                page.finish(uri, finished);
            }
        }
        if let Some(page) = &self.page
            && page.kind == Kind::Show
        {
            if turned && page.unplayed {
                self.dirty.rows = Rows::All;
            } else {
                self.dirty.rows.add(page.positions_of(uri));
            }
        }
        let open = self.pages.places.open.as_ref();
        if open.is_some_and(|place| place.cards().any(|card| card.uri == uri)) {
            self.dirty.pages.place = true;
        }
    }

    /// Only the episodes of the open podcast that are not finished.
    pub fn unplayed(&mut self, on: bool) {
        if self
            .page
            .as_ref()
            .is_none_or(|page| page.kind != Kind::Show)
        {
            return;
        }
        self.arrange(|page| page.unplayed = on);
    }

    /// Another song is on.
    pub(super) fn episode_changed(&mut self) {
        let uri = self.player.song.as_ref().map(|song| song.uri.clone());
        let uri = uri.filter(|uri| is_episode(uri));
        let episodes = &mut self.pages.episodes;
        let known = episodes.chapters.as_ref().map(|(known, _)| known);
        if known != uri.as_ref() {
            episodes.note_at = None;
            episodes.chapters = uri.clone().map(|uri| (uri, Vec::new()));
            self.dirty.pages.chapters = true;
            if let Some(uri) = uri.clone() {
                self.look_up(
                    Reading::Chapters { uri: uri.clone() },
                    For::Chapters { uri },
                );
            }
        }
        if self.pages.episodes.spoken.is_some() {
            self.read_words(uri, true);
        }
    }

    pub(super) fn chapters_arrived(&mut self, uri: &str, result: Result<Place, ApiError>) {
        let Some((known, chapters)) = &mut self.pages.episodes.chapters else {
            return;
        };
        if known != uri {
            return;
        }
        let Ok(read) = result else { return };
        let items = read.sections.iter().flat_map(|section| &section.items);
        *chapters = items
            .filter(|item| item.seek_to.is_some())
            .map(Card::item)
            .collect();
        self.dirty.pages.chapters = true;
    }

    /// The words of an episode, on its page, or of the one that plays, in the
    /// player. Both can show at once.
    pub fn transcript_shown(&mut self, uri: Option<String>, on: bool) {
        let playing = uri.is_none();
        if on {
            let song = self.player.song.as_ref().map(|song| song.uri.clone());
            let uri = uri.or(song).filter(|uri| is_episode(uri));
            self.read_words(uri, playing);
        } else if playing {
            self.pages.episodes.spoken = None;
            self.dirty.pages.spoken = true;
        } else {
            // Another page may have opened before this one closed.
            let words = &mut self.pages.episodes.words;
            if words.as_ref().map(|words| &words.uri) == uri.as_ref() {
                *words = None;
                self.dirty.pages.transcript = true;
            }
        }
    }

    fn read_words(&mut self, uri: Option<String>, playing: bool) {
        let episodes = &mut self.pages.episodes;
        let (words, other, dirty) = if playing {
            (
                &mut episodes.spoken,
                &episodes.words,
                &mut self.dirty.pages.spoken,
            )
        } else {
            (
                &mut episodes.words,
                &episodes.spoken,
                &mut self.dirty.pages.transcript,
            )
        };
        let Some(uri) = uri else {
            *words = Some(Words {
                status: Status::None,
                ..Words::default()
            });
            *dirty = true;
            return;
        };
        let known = |words: &&Words| words.uri == uri && words.status != Status::None;
        if words.as_ref().filter(known).is_some() {
            return;
        }
        *dirty = true;
        // The other place has them, or has asked.
        if let Some(theirs) = other.as_ref().filter(known) {
            *words = Some(theirs.clone());
            return;
        }
        *words = Some(Words {
            uri: uri.clone(),
            ..Words::default()
        });
        self.look_up(Reading::Transcript { uri: uri.clone() }, For::Words { uri });
    }

    pub(super) fn words_arrived(&mut self, uri: &str, result: Result<Transcript, ApiError>) {
        let read = result.unwrap_or_default();
        let status = if read.lines.is_empty() {
            Status::None
        } else {
            Status::Ready
        };
        let episodes = &mut self.pages.episodes;
        let marks = &mut self.dirty.pages;
        for (words, dirty) in [
            (&mut episodes.words, &mut marks.transcript),
            (&mut episodes.spoken, &mut marks.spoken),
        ] {
            if let Some(words) = words.as_mut().filter(|words| words.uri == uri) {
                words.read = read.clone();
                words.status = status;
                *dirty = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{commands, connected, loads};
    use super::*;
    use spotium_engine::api::models::{Page as Part, ResumePoint};
    use spotium_engine::places::{Answer, Line};
    use spotium_engine::player::{LocalTrack, Playback};

    const URI: &str = "spotify:episode:b";

    fn episode(id: &str, ms: u32, finished: bool) -> Episode {
        Episode {
            id: id.to_string(),
            uri: format!("spotify:episode:{id}"),
            name: id.to_string(),
            duration_ms: 1_000_000,
            resume_point: Some(ResumePoint {
                fully_played: finished,
                resume_position_ms: ms,
            }),
            ..Episode::default()
        }
    }

    /// The engine plays an episode.
    fn plays(ms: u32) -> Event {
        Event::Local(Box::new(LocalState {
            connected: true,
            playback: Playback::Playing,
            position_ms: ms,
            track: Some(LocalTrack {
                uri: URI.to_string(),
                title: "b".to_string(),
                duration_ms: 1_000_000,
                ..LocalTrack::default()
            }),
            track_sequence: 1,
            ..LocalState::default()
        }))
    }

    /// A podcast with an episode that was heard, one begun and one new.
    fn podcast(now: Instant) -> State {
        let mut state = connected(now);
        state.engine_ready = true;
        state.open("spotify:show:x", now);
        let found = Part {
            items: vec![
                episode("a", 0, true),
                episode("b", 60_000, false),
                episode("c", 0, false),
            ],
            total: 3,
            ..Part::default()
        };
        state.episodes_arrived("x", 0, Ok(found), now);
        commands(&mut state);
        state
    }

    #[test]
    fn an_episode_goes_on_where_it_was_left() {
        let now = Instant::now();
        let mut state = podcast(now);
        assert_eq!(state.progress(URI), Some((60_000, false)));
        state.play_episode(URI, None, now);
        assert_eq!(state.player.position_ms(now), 60_000);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.position_ms, 60_000);
        assert_eq!(load.context_uri.as_deref(), Some("spotify:show:x"));
        // A finished one starts over, and a chosen moment outranks it all.
        state.play_episode("spotify:episode:a", None, now);
        assert_eq!(loads(&mut state).remove(0).position_ms, 0);
        state.play_episode(URI, Some(5_000), now);
        assert_eq!(loads(&mut state).remove(0).position_ms, 5_000);
        state.play_episode(URI, Some(7_000), now);
        assert!(loads(&mut state).is_empty());
        assert_eq!(state.player.position_ms(now), 7_000);
    }

    #[test]
    fn where_it_stops_is_kept_until_it_went_on_elsewhere() {
        let now = Instant::now();
        let mut state = podcast(now);
        state.play_episode(URI, Some(100_000), now);
        state.event(plays(100_000), now);
        commands(&mut state);
        let later = now + Duration::from_secs(20);
        state.tick(later);
        let (ms, finished) = state.progress(URI).unwrap();
        assert!((119_000..=121_000).contains(&ms) && !finished, "{ms}");
        assert!(state.dirty.pages.kept);
        // Spotify still says what it said before.
        state.learn_progress(URI, (60_000, false));
        assert_eq!(state.progress(URI).unwrap().0, ms);
        state.learn_progress(URI, (500_000, false));
        assert_eq!(state.progress(URI), Some((500_000, false)));
    }

    #[test]
    fn finished_episodes_leave_the_unplayed_ones() {
        let now = Instant::now();
        let mut state = podcast(now);
        state.unplayed(true);
        let shown = |state: &State| state.page.as_ref().unwrap().view();
        assert_eq!(shown(&state), [1, 2]);
        state.play_episode(URI, Some(980_000), now);
        state.event(plays(980_000), now);
        state.tick(now + Duration::from_secs(6));
        assert_eq!(state.progress(URI), Some((0, true)));
        assert_eq!(shown(&state), [2]);
        state.unplayed(false);
        assert_eq!(shown(&state), [0, 1, 2]);
    }

    #[test]
    fn words_and_chapters_follow_the_episode() {
        let now = Instant::now();
        let mut state = podcast(now);
        state.transcript_shown(None, true);
        assert_eq!(
            state.pages.episodes.spoken.as_ref().unwrap().status,
            Status::None
        );
        state.play_episode(URI, None, now);
        let mut generation = 0;
        let mut chapters = 0;
        for command in commands(&mut state) {
            if let Command::Read {
                reading,
                generation: number,
            } = command
            {
                match reading {
                    Reading::Transcript { uri } if uri == URI => generation = number,
                    Reading::Chapters { uri } if uri == URI => chapters = number,
                    _ => {}
                }
            }
        }
        assert!(chapters > 0);
        let read = Transcript {
            lines: vec![Line {
                text: "Hello".to_string(),
                ..Line::default()
            }],
            ..Transcript::default()
        };
        let result = Ok(Answer::Transcript(read));
        state.event(Event::Read { generation, result }, now);
        let words = state.pages.episodes.spoken.as_ref().unwrap();
        assert_eq!((words.status, words.read.lines.len()), (Status::Ready, 1));
        assert!(state.pages.episodes.words.is_none());

        // Its page has them at once, and closes without the player's.
        state.transcript_shown(Some(URI.to_string()), true);
        let words = state.pages.episodes.words.as_ref().unwrap();
        assert_eq!(words.status, Status::Ready);
        let asks = |command: &Command| {
            let words = |reading: &Reading| matches!(reading, Reading::Transcript { .. });
            matches!(command, Command::Read { reading, .. } if words(reading))
        };
        assert!(!commands(&mut state).iter().any(asks));
        // Another page, whatever plays.
        let other = "spotify:episode:c".to_string();
        state.transcript_shown(Some(other.clone()), true);
        assert!(commands(&mut state).iter().any(asks));
        state.transcript_shown(Some(URI.to_string()), false);
        let words = state.pages.episodes.words.as_ref().unwrap();
        assert_eq!(words.uri, other, "the page before closes late");
        state.transcript_shown(Some(other), false);
        assert!(state.pages.episodes.words.is_none());
        assert_eq!(state.pages.episodes.spoken.as_ref().unwrap().uri, URI);
        state.transcript_shown(None, false);
        assert!(state.pages.episodes.spoken.is_none());
    }
}
