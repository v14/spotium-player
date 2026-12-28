//! What is playing, as the listener should see it.
//!
//! A pressed control shows its result at once. The engine and Spotify catch
//! up behind it, and what they still say about the time before the press is
//! not shown.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use spotium_engine::made_for_you::DJ_URI;
use spotium_engine::player::{LocalState, Playback, RepeatMode};

use crate::page::{Song, several};

/// How long a pressed control outranks what the engine says about it.
const HOLD: Duration = Duration::from_secs(3);
/// A chosen song that has not started by now is not going to.
const GIVE_UP: Duration = Duration::from_secs(15);
/// A start faster than this needs no spinner.
const SLOW: Duration = Duration::from_millis(700);
/// The engine's position may differ this much before the bar jumps to it.
const DRIFT_MS: u32 = 400;
/// Previous starts the song over after this much of it, as Spotify does.
const RESTART_AFTER_MS: u32 = 3_000;
const HISTORY: usize = 50;

#[derive(Clone, Debug, PartialEq)]
pub struct Queued {
    /// Unique in the queue, and the song's own while it moves up.
    pub id: u64,
    pub song: Song,
    /// The listener put it there.
    pub added: bool,
}

/// A song the listener chose that the engine has not started yet.
#[derive(Debug)]
struct Chosen {
    uri: String,
    since: Instant,
    /// What the engine had started last when it was chosen.
    before: u64,
    /// Songs chosen and skipped again since. Their late starts are not news.
    passed: Vec<String>,
}

/// The page a song is from and its place there, and whether it is not of it.
type Source = (Option<String>, Option<usize>, bool);

#[derive(Default)]
pub struct Player {
    pub song: Option<Song>,
    /// The page it plays from, and its place there.
    pub context: Option<String>,
    pub position_in_page: Option<usize>,
    /// The song came from the listener's queue and is not of that page.
    pub aside: bool,
    /// The listener's wish, true while a song is still loading.
    pub playing: bool,
    pub waiting: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    /// From 0 to 1.
    pub volume: f64,
    pub queue: VecDeque<Queued>,
    /// What was on before, and the list it came from.
    history: Vec<(u64, Song)>,
    /// Counts the lists chosen: Previous stays within one.
    list: u64,
    /// The list the song shown came from.
    song_list: u64,
    next_id: u64,

    chosen: Option<Chosen>,
    /// A press without a known result, such as Next while shuffling.
    asked_at: Option<Instant>,
    /// Where the song shown is from, while something else was asked for that
    /// may be refused.
    left: Option<Source>,
    engine: LocalState,

    base_ms: u32,
    base_at: Option<Instant>,

    playing_held: Option<Instant>,
    shuffle_held: Option<Instant>,
    repeat_held: Option<Instant>,
    volume_held: Option<Instant>,
    position_held: Option<Instant>,
}

/// What a report from the engine changed.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Changes {
    pub player: bool,
    pub position: bool,
    pub queue: bool,
    /// Another song is on: what comes next has to be asked for.
    pub song: bool,
}

fn held(until: &mut Option<Instant>, now: Instant) -> bool {
    if until.is_some_and(|until| now < until) {
        return true;
    }
    *until = None;
    false
}

/// Whether a pressed control still outranks the engine, which stops doing so
/// once it agrees.
fn outranks(until: &mut Option<Instant>, agrees: bool, now: Instant) -> bool {
    if agrees {
        *until = None;
    }
    held(until, now)
}

impl Player {
    /// As the last run left it, with nothing on yet.
    pub fn new(volume: f64, shuffle: bool, repeat: RepeatMode) -> Self {
        Self {
            volume,
            shuffle,
            repeat,
            ..Self::default()
        }
    }

    pub fn position_ms(&self, now: Instant) -> u32 {
        let past = self.base_at.map_or(0, |at| {
            self.engine.rate.over(now.saturating_duration_since(at))
        });
        let position = self.base_ms.saturating_add(past);
        match &self.song {
            Some(song) if song.duration_ms > 0 => position.min(song.duration_ms),
            _ => position,
        }
    }

    /// How much faster than time the song passes: podcasts can.
    pub fn rate(&self) -> f32 {
        self.engine.rate.0
    }

    /// Whether Spotify's DJ plays: it makes its own order, so shuffling and
    /// repeating rest until something else does.
    pub fn is_dj(&self) -> bool {
        self.context.as_deref() == Some(DJ_URI)
    }

    /// What the DJ is saying, empty while its words are not known.
    pub fn dj(&self) -> Option<&str> {
        self.engine.dj.as_deref().filter(|_| self.settled())
    }

    /// Shuffling as it is now, which is not the listener's wish while the DJ
    /// plays.
    pub fn shuffles(&self) -> bool {
        self.shuffle && !self.is_dj()
    }

    pub fn repeats(&self) -> RepeatMode {
        if self.is_dj() {
            RepeatMode::Off
        } else {
            self.repeat
        }
    }

    /// Whether something was asked for whose song is not known yet.
    pub fn is_asking(&self) -> bool {
        self.asked_at.is_some()
    }

    /// Whether DJ was asked for a song that is not known yet.
    pub fn dj_asked(&self) -> bool {
        self.is_dj() && self.is_asking()
    }

    /// What was asked for reaches the engine only now.
    pub fn asked_again(&mut self, now: Instant) {
        if let Some(chosen) = &mut self.chosen {
            chosen.since = now;
        } else if let Some(asked_at) = &mut self.asked_at {
            *asked_at = now;
        }
    }

    /// The song on is from another page than was thought.
    pub fn comes_from(&mut self, context: Option<String>, now: Instant) {
        self.left = None;
        self.list += 1;
        self.song_list = self.list;
        self.come_from((context, None, self.aside), now);
    }

    fn come_from(&mut self, (context, position, aside): Source, now: Instant) {
        let was_dj = self.is_dj();
        self.context = context;
        self.position_in_page = position;
        self.aside = aside;
        if was_dj && !self.is_dj() {
            // The engine still says what goes for the DJ.
            self.shuffle_held = Some(now + GIVE_UP);
            self.repeat_held = Some(now + GIVE_UP);
        }
    }

    /// The engine starts again: whatever it plays next is new.
    pub fn engine_restarts(&mut self) {
        self.engine.track_sequence = u64::MAX;
    }

    /// Counts the songs the engine has started.
    pub fn track_sequence(&self) -> u64 {
        self.engine.track_sequence
    }

    pub fn running(&self) -> bool {
        self.base_at.is_some()
    }

    fn move_to(&mut self, ms: u32, running: bool, now: Instant) {
        self.base_ms = ms;
        self.base_at = running.then_some(now);
    }

    fn remember_current(&mut self) {
        if let Some(song) = self.song.take() {
            self.history.push((self.song_list, song));
            if self.history.len() > HISTORY {
                self.history.remove(0);
            }
        }
    }

    fn choose(&mut self, song: Song, now: Instant) {
        let mut passed = self
            .chosen
            .take()
            .map(|chosen| {
                let mut passed = chosen.passed;
                passed.push(chosen.uri);
                passed
            })
            .unwrap_or_default();
        passed.retain(|uri| *uri != song.uri);
        self.chosen = Some(Chosen {
            uri: song.uri.clone(),
            since: now,
            before: self.engine.track_sequence,
            passed,
        });
        self.asked_at = None;
        self.song = Some(song);
        self.song_list = self.list;
        self.waiting = false;
        self.playing = true;
        self.playing_held = Some(now + HOLD);
        self.position_held = None;
        self.move_to(0, false, now);
    }

    /// The listener chose a song of a page. `next` is what follows it, as far
    /// as that is known.
    pub fn play(
        &mut self,
        song: Song,
        context: Option<String>,
        position: Option<usize>,
        next: Vec<Song>,
        now: Instant,
    ) {
        self.remember_current();
        self.list += 1;
        self.left = None;
        self.come_from((context, position, false), now);
        self.queue.retain(|queued| queued.added);
        for song in next {
            self.push_queue(song, false);
        }
        self.choose(song, now);
    }

    /// The listener chose something whose first song is Spotify's to say.
    pub fn play_unknown(&mut self, context: Option<String>, now: Instant) {
        self.list += 1;
        let left = (self.context.take(), self.position_in_page, self.aside);
        self.context.clone_from(&left.0);
        self.left.get_or_insert(left);
        self.come_from((context, None, false), now);
        self.queue.retain(|queued| queued.added);
        self.ask(now);
        self.playing = true;
        self.playing_held = Some(now + HOLD);
    }

    fn ask(&mut self, now: Instant) {
        // What is on now is about to go, whatever was chosen before.
        self.chosen = None;
        self.asked_at = Some(now);
    }

    fn push_queue(&mut self, song: Song, added: bool) {
        self.next_id += 1;
        self.queue.push_back(Queued {
            id: self.next_id,
            song,
            added,
        });
    }

    /// Puts songs before all others and answers with their ids.
    pub fn add_next(&mut self, songs: Vec<Song>) -> Vec<u64> {
        let first = self.next_id + 1;
        self.next_id += songs.len() as u64;
        for (at, song) in songs.into_iter().enumerate() {
            let id = first + at as u64;
            let queued = Queued {
                id,
                song,
                added: true,
            };
            self.queue.insert(at, queued);
        }
        (first..=self.next_id).collect()
    }

    /// Puts a song behind the ones added before and answers with its id.
    pub fn add_to_queue(&mut self, song: Song) -> u64 {
        let at = self.queue.iter().take_while(|queued| queued.added).count();
        self.next_id += 1;
        self.queue.insert(
            at,
            Queued {
                id: self.next_id,
                song,
                added: true,
            },
        );
        self.next_id
    }

    pub fn next(&mut self, now: Instant) {
        self.playing = true;
        self.playing_held = Some(now + HOLD);
        match self.queue.pop_front() {
            Some(queued) => {
                self.remember_current();
                self.aside = queued.added;
                self.choose(queued.song, now);
            }
            None => self.ask(now),
        }
    }

    pub fn previous(&mut self, now: Instant) {
        if self.position_ms(now) > RESTART_AFTER_MS {
            self.seek(0, now);
        } else if let Some((_, song)) = self.history.pop_if(|(list, _)| *list == self.list) {
            if let Some(current) = self.song.take() {
                self.next_id += 1;
                self.queue.push_front(Queued {
                    id: self.next_id,
                    song: current,
                    added: false,
                });
            }
            self.aside = false;
            self.choose(song, now);
        } else {
            // The row before this one, which only the engine knows.
            self.ask(now);
        }
    }

    pub fn toggle(&mut self, now: Instant) {
        let position = self.position_ms(now);
        self.playing = !self.playing;
        self.playing_held = Some(now + HOLD);
        self.position_held = None;
        let running = self.playing && self.chosen.is_none();
        self.move_to(position, running, now);
    }

    pub fn seek(&mut self, ms: u32, now: Instant) {
        let running = self.running();
        self.move_to(ms, running, now);
        self.position_held = Some(now + HOLD);
    }

    pub fn set_shuffle(&mut self, on: bool, now: Instant) {
        self.shuffle = on;
        self.shuffle_held = Some(now + HOLD);
        // What comes next is another order now.
        self.queue.retain(|queued| queued.added);
    }

    pub fn set_repeat(&mut self, mode: RepeatMode, now: Instant) {
        self.repeat = mode;
        self.repeat_held = Some(now + HOLD);
    }

    pub fn set_volume(&mut self, volume: f64, now: Instant) {
        self.volume = volume.clamp(0.0, 1.0);
        self.volume_held = Some(now + HOLD);
    }

    /// The upcoming songs as Spotify has them. The rows it agrees with keep
    /// their ids, so nothing on screen moves without a reason.
    pub fn adopt_queue(&mut self, songs: Vec<Song>) -> bool {
        let mut old = std::mem::take(&mut self.queue);
        let before: Vec<u64> = old.iter().map(|queued| queued.id).collect();
        // Songs added by address alone are only known from here on.
        let mut named = false;
        for song in songs {
            match old.iter().position(|queued| queued.song.uri == song.uri) {
                Some(at) => {
                    let mut queued = old.remove(at).unwrap_or_else(|| unreachable!());
                    named |= queued.song.fill_links(&song);
                    if queued.song.name.is_empty() && !song.name.is_empty() {
                        queued.song = song;
                        named = true;
                    }
                    self.queue.push_back(queued);
                }
                None => self.push_queue(song, false),
            }
        }
        named || !self.queue.iter().map(|queued| queued.id).eq(before)
    }

    /// Fills in what the engine does not say about the song that is on.
    pub fn learn(&mut self, song: &Song) -> bool {
        let current = self.song.as_mut();
        current.is_some_and(|current| current.uri == song.uri && current.fill_links(song))
    }

    /// Whether Spotify's queue can be compared with this one at all: not
    /// while the engine is on its way to another song.
    pub fn settled(&self) -> bool {
        self.chosen.is_none() && self.asked_at.is_none()
    }

    fn engine_song(state: &LocalState) -> Option<Song> {
        let track = state.track.as_ref()?;
        Some(Song {
            uri: track.uri.clone(),
            name: track.title.clone(),
            artists: track.artist_names(),
            first_artist: track.artists.first().map(|artist| artist.name.clone()),
            artist_uri: track.artists.first().and_then(|artist| artist.uri.clone()),
            by: several(&track.artists),
            album: (!track.album.is_empty()).then(|| track.album.clone()),
            image: track
                .art_small_url
                .clone()
                .or_else(|| track.art_url.clone()),
            large_image: track.art_url.clone(),
            duration_ms: track.duration_ms,
            playable: true,
            ..Song::default()
        })
    }

    pub fn report(&mut self, state: LocalState, now: Instant) -> Changes {
        let mut changes = Changes::default();
        let shown = (
            self.playing,
            self.waiting,
            self.shuffle,
            self.repeat,
            self.volume,
        );
        let said = self.dj().map(str::to_string);
        let dj = self.is_dj();
        let asked = self.dj_asked();
        if !dj && !outranks(&mut self.shuffle_held, state.shuffle == self.shuffle, now) {
            self.shuffle = state.shuffle;
        }
        if !dj && !outranks(&mut self.repeat_held, state.repeat == self.repeat, now) {
            self.repeat = state.repeat;
        }
        // The engine only knows its volume while a session holds it.
        if state.connected && !held(&mut self.volume_held, now) {
            self.volume = f64::from(state.volume) / f64::from(u16::MAX);
        }

        let started = state.track_sequence != self.engine.track_sequence
            || state.track.as_ref().map(|track| &track.uri)
                != self.engine.track.as_ref().map(|track| &track.uri);
        // An error left over from an earlier song says nothing about this one.
        let failed = state.error.is_some() && state.error != self.engine.error && !state.loading;
        if state.rate != self.engine.rate {
            // What passed until now passed at the old speed.
            let position = self.position_ms(now);
            self.move_to(position, self.running(), now);
            changes.position = true;
        }
        let stopped =
            state.playback == Playback::Stopped && self.engine.playback != Playback::Stopped;
        self.engine = state;
        let song = Self::engine_song(&self.engine);

        if let Some(chosen) = &self.chosen {
            let on = song.as_ref().filter(|song| song.uri == chosen.uri);
            let begun = on.is_some() && self.engine.track_sequence != chosen.before;
            let other = started
                && song.as_ref().is_some_and(|song| {
                    song.uri != chosen.uri && !chosen.passed.contains(&song.uri)
                });
            if begun || other || failed {
                self.chosen = None;
            }
        }
        if started || failed || stopped {
            self.asked_at = None;
        }
        if started {
            self.left = None;
        } else if failed {
            changes.player |= self.back_to_left(now);
        }
        // Nothing follows: a press on its way does not start it again.
        if stopped && self.chosen.is_none() {
            self.playing_held = None;
        }

        if self.chosen.is_none() {
            changes.song = self.adopt_song(song, &mut changes);
            self.adopt_playback(changes.song, now, &mut changes);
        }
        changes.player |= changes.song
            || said.as_deref() != self.dj()
            || asked != self.dj_asked()
            || shown
                != (
                    self.playing,
                    self.waiting,
                    self.shuffle,
                    self.repeat,
                    self.volume,
                );
        changes
    }

    fn adopt_song(&mut self, song: Option<Song>, changes: &mut Changes) -> bool {
        let Some(song) = song else { return false };
        if self
            .song
            .as_ref()
            .is_some_and(|current| current.uri == song.uri)
        {
            // The page knows more about it than the engine; only a picture
            // can be missing.
            if let Some(current) = &mut self.song
                && current.large_image.is_none()
                && song.large_image.is_some()
            {
                current.image = song.image;
                current.large_image = song.large_image;
                changes.player = true;
            }
            return false;
        }
        self.remember_current();
        // The engine moved on by itself: usually to what was shown as next.
        let at = self
            .queue
            .iter()
            .position(|queued| queued.song.uri == song.uri);
        let known = at.and_then(|at| {
            self.queue.drain(..at);
            self.queue.pop_front()
        });
        changes.queue = known.is_some();
        self.aside = known.as_ref().is_some_and(|queued| queued.added);
        self.song = Some(known.map_or(song, |queued| queued.song));
        self.song_list = self.list;
        self.position_held = None;
        true
    }

    fn adopt_playback(&mut self, new_song: bool, now: Instant, changes: &mut Changes) {
        let playing = match self.engine.playback {
            Playback::Playing => Some(true),
            Playback::Paused | Playback::Stopped => Some(false),
            Playback::Loading => None,
        };
        if let Some(playing) = playing
            && !outranks(&mut self.playing_held, playing == self.playing, now)
        {
            self.playing = playing;
        }
        // The song waits while the DJ speaks.
        let running = self.playing
            && self.engine.playback == Playback::Playing
            && !self.engine.loading
            && self.engine.dj.is_none();
        let ms = self.engine.position_now();
        let shown = self.position_ms(now);
        let near = ms.abs_diff(shown) <= DRIFT_MS;
        if !new_song && !near && held(&mut self.position_held, now) {
            // Still where it was before the listener moved it.
            if running != self.running() {
                self.move_to(shown, running, now);
                changes.position = true;
            }
            return;
        }
        if new_song || !near || running != self.running() {
            self.move_to(ms, running, now);
            changes.position = true;
        }
    }

    /// When something shown has to be looked at again without a report.
    pub fn deadline(&self) -> Option<Instant> {
        let since = self
            .chosen
            .as_ref()
            .map(|chosen| chosen.since)
            .or(self.asked_at)?;
        Some(since + if self.waiting { GIVE_UP } else { SLOW })
    }

    /// Whether the player changed.
    pub fn tick(&mut self, now: Instant) -> bool {
        let Some(since) = self
            .chosen
            .as_ref()
            .map(|chosen| chosen.since)
            .or(self.asked_at)
        else {
            return std::mem::take(&mut self.waiting);
        };
        if now >= since + GIVE_UP {
            self.abandon(now);
            return true;
        }
        let waiting = now >= since + SLOW;
        std::mem::replace(&mut self.waiting, waiting) != waiting
    }

    /// What was asked for is not coming: the song shown is from where it was.
    fn back_to_left(&mut self, now: Instant) -> bool {
        let Some(left) = self.left.take() else {
            return false;
        };
        self.come_from(left, now);
        true
    }

    /// What was chosen is not coming: show what the engine really has.
    pub fn abandon(&mut self, now: Instant) {
        // With nothing on, what was asked for may still wait for the engine.
        if self.engine.track.is_some() {
            self.back_to_left(now);
        }
        self.chosen = None;
        self.asked_at = None;
        self.waiting = false;
        self.playing_held = None;
        let mut changes = Changes::default();
        let song = Self::engine_song(&self.engine);
        let new = self.adopt_song(song, &mut changes);
        if self.engine.track.is_none() {
            self.playing = false;
        } else {
            self.adopt_playback(new, now, &mut changes);
        }
    }

    /// A press was refused: everything is as it was reported last.
    pub fn refused(&mut self, now: Instant) {
        self.shuffle_held = None;
        self.repeat_held = None;
        self.volume_held = None;
        self.position_held = None;
        if !self.is_dj() {
            self.shuffle = self.engine.shuffle;
            self.repeat = self.engine.repeat;
        }
        self.volume = f64::from(self.engine.volume) / f64::from(u16::MAX);
        self.abandon(now);
    }

    /// Shows a song from before, paused, that no engine has yet.
    pub fn put_down(
        &mut self,
        song: Song,
        context: Option<String>,
        aside: bool,
        queue: Vec<(Song, bool)>,
        ms: u32,
        now: Instant,
    ) {
        self.song = Some(song);
        self.left = None;
        self.come_from((context, None, aside), now);
        self.queue.clear();
        for (song, added) in queue {
            self.push_queue(song, added);
        }
        self.move_to(ms, false, now);
        self.rest(now);
    }

    /// The song shown and those to follow it, without the listener's queue.
    pub fn song_and_next(&self) -> Vec<String> {
        let after = self.queue.iter().filter(|queued| !queued.added);
        let after = after.map(|queued| &queued.song);
        let songs = self.song.iter().chain(after);
        songs.map(|song| song.uri.clone()).collect()
    }

    /// The song shown is not coming, and waits where it is.
    pub fn rest(&mut self, now: Instant) {
        let position = self.position_ms(now);
        self.chosen = None;
        self.asked_at = None;
        self.waiting = false;
        self.playing = false;
        self.playing_held = None;
        self.move_to(position, false, now);
    }

    /// The song shown goes on from where it is, in an engine that has yet to
    /// load it.
    pub fn resume(&mut self, now: Instant) {
        let Some(song) = &self.song else { return };
        self.chosen = Some(Chosen {
            uri: song.uri.clone(),
            since: now,
            before: self.engine.track_sequence,
            passed: Vec::new(),
        });
        let position = self.position_ms(now);
        self.move_to(position, false, now);
        self.position_held = Some(now + HOLD);
    }

    /// The song that was reported last, whatever is shown.
    pub fn engine_uri(&self) -> Option<&str> {
        self.engine.track.as_ref().map(|track| track.uri.as_str())
    }

    pub fn has_engine_track(&self) -> bool {
        self.engine.track.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use spotium_engine::player::LocalTrack;

    fn song(name: &str) -> Song {
        Song {
            uri: format!("spotify:track:{name}"),
            name: name.to_string(),
            duration_ms: 200_000,
            playable: true,
            ..Song::default()
        }
    }

    fn state(name: &str, sequence: u64) -> LocalState {
        LocalState {
            playback: Playback::Playing,
            track: Some(LocalTrack {
                uri: format!("spotify:track:{name}"),
                title: name.to_string(),
                duration_ms: 200_000,
                ..LocalTrack::default()
            }),
            track_sequence: sequence,
            connected: true,
            volume: u16::MAX,
            ..LocalState::default()
        }
    }

    fn name(player: &Player) -> &str {
        player.song.as_ref().map_or("", |song| &song.name)
    }

    fn upcoming(player: &Player) -> Vec<&str> {
        player
            .queue
            .iter()
            .map(|queued| queued.song.name.as_str())
            .collect()
    }

    /// Playing `a`, with `b`, `c`, and `d` next.
    fn started(now: Instant) -> Player {
        let mut player = Player::default();
        player.play(
            song("a"),
            Some("page".to_string()),
            Some(0),
            vec![song("b"), song("c"), song("d")],
            now,
        );
        player.report(state("a", 1), now);
        player
    }

    #[test]
    fn a_chosen_song_shows_before_it_starts() {
        let now = Instant::now();
        let mut player = Player::default();
        player.play(song("a"), None, None, Vec::new(), now);
        assert_eq!(name(&player), "a");
        assert!(player.playing && !player.running() && !player.settled());
        assert!(player.tick(now + SLOW), "a slow start gets a spinner");
        assert!(player.waiting);
        player.report(state("a", 1), now + SLOW);
        assert!(player.running() && player.settled());
        player.tick(now + SLOW);
        assert!(!player.waiting);
    }

    #[test]
    fn skipping_fast_never_shows_a_song_again() {
        let now = Instant::now();
        let mut player = started(now);
        for shown in ["b", "c", "d"] {
            player.next(now);
            assert_eq!(name(&player), shown);
        }
        // The engine works through what was pressed.
        for (late, sequence) in [("a", 1), ("b", 2), ("c", 3)] {
            let changes = player.report(state(late, sequence), now);
            assert_eq!(name(&player), "d");
            assert!(!changes.song);
        }
        player.report(state("d", 4), now);
        assert!(player.settled() && player.running());
        assert!(player.queue.is_empty());
    }

    #[test]
    fn a_song_nobody_expected_wins() {
        let now = Instant::now();
        let mut player = started(now);
        player.next(now);
        assert!(player.report(state("x", 2), now).song);
        assert_eq!(name(&player), "x");
        assert!(player.settled());
    }

    #[test]
    fn the_same_song_chosen_again_waits_for_its_new_start() {
        let now = Instant::now();
        let mut player = started(now);
        player.play(song("a"), None, None, Vec::new(), now);
        let mut old = state("a", 1);
        old.position_ms = 90_000;
        player.report(old, now);
        assert_eq!(player.position_ms(now), 0);
        assert!(!player.settled());
        player.report(state("a", 2), now);
        assert!(player.settled());
    }

    #[test]
    fn the_queue_moves_up_when_a_song_ends() {
        let now = Instant::now();
        let mut player = started(now);
        let changes = player.report(state("b", 2), now);
        assert!(changes.song && changes.queue);
        assert_eq!(upcoming(&player), ["c", "d"]);
        player.report(state("d", 3), now);
        assert!(player.queue.is_empty());
    }

    #[test]
    fn previous_starts_over_first_and_goes_back_then() {
        let now = Instant::now();
        let mut player = started(now);
        player.report(state("b", 2), now);
        let later = now + Duration::from_secs(10);
        player.previous(later);
        assert_eq!((name(&player), player.position_ms(later)), ("b", 0));
        player.previous(later);
        assert_eq!(name(&player), "a");
        assert_eq!(upcoming(&player), ["b", "c", "d"]);
    }

    #[test]
    fn previous_does_not_name_a_song_of_another_list() {
        let now = Instant::now();
        let mut player = started(now);
        player.play(song("x"), Some("other".to_string()), Some(3), vec![], now);
        player.report(state("x", 2), now);
        player.previous(now);
        assert_eq!(name(&player), "x", "the engine knows the row before");
        assert!(!player.settled());
        player.report(state("w", 3), now);
        assert_eq!(name(&player), "w");
        assert!(player.settled());
    }

    #[test]
    fn a_pause_is_not_undone_by_a_late_report() {
        let now = Instant::now();
        let mut player = started(now);
        player.toggle(now);
        assert!(!player.playing && !player.running());
        player.report(state("a", 1), now);
        assert!(!player.playing, "still about the time before");
        let mut paused = state("a", 1);
        paused.playback = Playback::Paused;
        player.report(paused, now);
        player.report(state("a", 1), now);
        assert!(player.playing, "played again from elsewhere");
    }

    #[test]
    fn a_seek_is_not_undone_by_a_late_report() {
        let now = Instant::now();
        let mut player = started(now);
        player.seek(100_000, now);
        player.report(state("a", 1), now);
        assert_eq!(player.position_ms(now), 100_000);
        let mut moved = state("a", 1);
        moved.position_ms = 100_100;
        assert!(!player.report(moved, now).position, "near enough");
        let later = now + HOLD;
        player.report(state("a", 1), later);
        assert_eq!(player.position_ms(later), 0);
    }

    #[test]
    fn a_song_that_never_starts_gives_way_to_the_real_one() {
        let now = Instant::now();
        let mut player = started(now);
        player.next(now);
        assert!(player.tick(now + GIVE_UP));
        assert_eq!(name(&player), "a");
        assert!(player.settled());
    }

    #[test]
    fn songs_queued_by_hand_come_first_and_outlive_a_new_page() {
        let now = Instant::now();
        let mut player = started(now);
        player.add_to_queue(song("x"));
        player.add_to_queue(song("y"));
        assert_eq!(upcoming(&player), ["x", "y", "b", "c", "d"]);
        player.play(song("z"), None, None, vec![song("w")], now);
        assert_eq!(upcoming(&player), ["x", "y", "w"]);
    }

    #[test]
    fn spotifys_queue_keeps_the_rows_it_agrees_with() {
        let now = Instant::now();
        let mut player = started(now);
        let id = player.queue[1].id;
        assert!(player.adopt_queue(vec![song("c"), song("e")]));
        assert_eq!(upcoming(&player), ["c", "e"]);
        assert_eq!(player.queue[0].id, id);
        assert!(!player.adopt_queue(vec![song("c"), song("e")]));
    }

    #[test]
    fn next_without_a_known_song_waits_for_the_engine() {
        let now = Instant::now();
        let mut player = Player::default();
        player.play(song("a"), None, None, Vec::new(), now);
        player.report(state("a", 1), now);
        player.next(now);
        assert_eq!(name(&player), "a");
        assert!(!player.settled());
        assert!(player.report(state("q", 2), now).song);
        assert!(player.settled());
    }
}
