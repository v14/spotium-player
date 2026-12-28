//! Stopping the music later: after some minutes, or when the song or episode
//! ends. It goes quiet over a few seconds first.

use std::time::{Duration, Instant};

use super::*;

/// How long the music takes to go quiet when the time is up.
const FADE: Duration = Duration::from_secs(5);
/// And at the end of a song, which mostly fades by itself.
const END_FADE: Duration = Duration::from_secs(4);
/// The song is paused this long before its end, so the next one never starts.
const END_BEFORE: Duration = Duration::from_millis(300);
/// A song that changes this close to its end has ended.
const ENDED: Duration = Duration::from_secs(5);
/// The level comes back once the pause has reached the speakers.
const RESTORE: Duration = Duration::from_millis(700);
const LONGEST_MINUTES: f64 = 24.0 * 60.0;

#[derive(Debug, PartialEq)]
enum When {
    At(Instant),
    /// With this song or episode, and when that ends as things are now.
    End {
        uri: String,
        ends: Option<Instant>,
    },
}

#[derive(Debug)]
struct Timer {
    when: When,
    fading: bool,
}

#[derive(Default)]
pub struct Sleep {
    timer: Option<Timer>,
    restore_at: Option<Instant>,
    next: Option<Instant>,
}

impl Sleep {
    pub(super) fn deadline(&self) -> Option<Instant> {
        [self.next, self.restore_at].into_iter().flatten().min()
    }
}

/// What is left until the music stops.
#[derive(Debug, PartialEq)]
pub struct Left {
    pub at_end: bool,
    pub left: Duration,
    /// False while the song it waits for is paused.
    pub counting: bool,
}

impl State {
    /// Stops the music after `minutes`, or with the song that is on. Neither
    /// takes the timer back.
    pub fn sleep(&mut self, minutes: Option<f64>, end: bool, now: Instant) {
        self.wake_level();
        let minutes = minutes.filter(|minutes| minutes.is_finite() && *minutes > 0.0);
        let when = match (minutes, end) {
            (Some(minutes), _) => Some(When::At(
                now + Duration::from_secs_f64(minutes.min(LONGEST_MINUTES) * 60.0),
            )),
            (None, true) => self.player.song.as_ref().map(|song| When::End {
                uri: song.uri.clone(),
                ends: None,
            }),
            (None, false) => None,
        };
        self.sleep.timer = when.map(|when| Timer {
            when,
            fading: false,
        });
        self.dirty.sleep = true;
    }

    /// Whether the music stops with this song, so the next must not start
    /// over its end.
    pub(super) fn sleep_ends_song(&self) -> bool {
        self.sleep
            .timer
            .as_ref()
            .is_some_and(|timer| matches!(timer.when, When::End { .. }))
    }

    pub fn sleep_left(&self, now: Instant) -> Option<Left> {
        match &self.sleep.timer.as_ref()?.when {
            When::At(at) => Some(Left {
                at_end: false,
                left: at.saturating_duration_since(now),
                counting: true,
            }),
            When::End { .. } => Some(Left {
                at_end: true,
                left: self.song_left(now)?,
                counting: self.player.running(),
            }),
        }
    }

    /// How long the song still takes to its end, at the speed it plays.
    fn song_left(&self, now: Instant) -> Option<Duration> {
        let song = self.player.song.as_ref()?;
        if song.duration_ms == 0 {
            return None;
        }
        let left = song
            .duration_ms
            .saturating_sub(self.player.position_ms(now));
        let rate = f64::from(self.player.rate().max(0.1));
        Some(Duration::from_secs_f64(f64::from(left) / 1000.0 / rate))
    }

    /// Back to the full level, whether the music was fading or is quiet.
    fn wake_level(&mut self) {
        let fading = self.sleep.timer.as_ref().is_some_and(|timer| timer.fading);
        if self.sleep.restore_at.take().is_some() || fading {
            self.options.sound.restore();
        }
        if let Some(timer) = &mut self.sleep.timer {
            timer.fading = false;
        }
    }

    fn fade(&mut self, over: Duration) {
        let here = !self.away();
        if let Some(timer) = &mut self.sleep.timer
            && !timer.fading
            && here
            && self.player.running()
        {
            timer.fading = true;
            self.options.sound.fade_out(over);
        }
    }

    fn sleep_now(&mut self, now: Instant) {
        let Some(timer) = self.sleep.timer.take() else {
            return;
        };
        self.sleep.next = None;
        self.dirty.sleep = true;
        if self.player.playing {
            self.toggle(now);
        }
        if timer.fading {
            self.sleep.restore_at = Some(now + RESTORE);
        }
    }

    pub(super) fn sleep_tick(&mut self, now: Instant) {
        if self.sleep.restore_at.is_some_and(|at| now >= at) {
            self.wake_level();
        }
    }

    /// Looks at the timer again after anything changed.
    pub(super) fn sleep_after(&mut self, now: Instant) {
        if self.sleep.restore_at.is_some() && self.player.playing {
            self.wake_level();
        }
        self.sleep.next = None;
        let at = match self.sleep.timer.as_ref().map(|timer| &timer.when) {
            None => return,
            Some(When::At(at)) => *at,
            Some(When::End { .. }) => return self.sleep_at_end(now),
        };
        if now >= at {
            return self.sleep_now(now);
        }
        let fades = at.checked_sub(FADE).unwrap_or(now);
        if now >= fades {
            self.fade(at - now);
            self.sleep.next = Some(at);
        } else {
            self.sleep.next = Some(fades);
        }
    }

    fn sleep_at_end(&mut self, now: Instant) {
        self.dirty.sleep |= self.dirty.player || self.dirty.position;
        let running = self.player.running();
        let left = self.song_left(now).filter(|_| running);
        let song = self.player.song.as_ref().map(|song| song.uri.clone());
        let playing = self.player.playing;
        let Some(Timer {
            when: When::End { uri, ends },
            fading,
        }) = &mut self.sleep.timer
        else {
            return;
        };
        let Some(song) = song else { return };
        if *uri != song {
            if ends.is_some_and(|ends| ends <= now + ENDED) {
                return self.sleep_now(now);
            }
            // The listener went on to another song: that one's end counts.
            *uri = song;
            *ends = None;
            if *fading {
                self.wake_level();
            }
            return self.sleep_at_end(now);
        }
        match left {
            Some(left) => *ends = Some(now + left),
            // Still on its way, or paused by the listener.
            None if playing => {}
            None => *ends = None,
        }
        let fading = *fading;
        let Some(left) = left else { return };
        if left <= END_BEFORE {
            return self.sleep_now(now);
        }
        if left > END_FADE {
            if fading {
                // Moved back while it was going quiet.
                self.wake_level();
            }
            self.sleep.next = Some(now + (left - END_FADE));
        } else {
            self.fade(left - END_BEFORE);
            self.sleep.next = Some(now + (left - END_BEFORE));
        }
    }

    /// Moves within the song by some seconds, or past its end.
    pub fn skip(&mut self, seconds: f64, now: Instant) {
        let Some(song) = &self.player.song else {
            return;
        };
        if !seconds.is_finite() {
            return;
        }
        let duration = f64::from(song.duration_ms);
        let to = f64::from(self.player.position_ms(now)) + seconds * 1000.0;
        if duration > 0.0 && to >= duration {
            self.next(now);
        } else {
            self.seek(to.max(0.0) as u32, now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    /// Song `a` of 100 seconds playing from its start.
    fn playing(now: Instant) -> State {
        let mut state = opened(now);
        state.play_page(Some(false), now);
        state.event(Event::Local(Box::new(engine(Some("a"), 1))), now);
        state.after(now);
        commands(&mut state);
        state
    }

    fn at(state: &mut State, now: Instant) {
        state.tick(now);
        state.after(now);
    }

    fn toggles(state: &mut State) -> usize {
        commands(state)
            .iter()
            .filter(|command| matches!(command, Command::Player(PlayerCommand::Toggle)))
            .count()
    }

    const SECOND: Duration = Duration::from_secs(1);

    #[test]
    fn the_music_stops_after_the_minutes_chosen() {
        let now = Instant::now();
        let mut state = playing(now);
        state.sleep(Some(1.0), false, now);
        state.after(now);
        assert_eq!(state.sleep.next, Some(now + 55 * SECOND));
        at(&mut state, now + 55 * SECOND);
        assert!(state.sleep.timer.as_ref().unwrap().fading);
        assert_eq!(toggles(&mut state), 0);
        at(&mut state, now + 60 * SECOND);
        assert_eq!(toggles(&mut state), 1);
        assert!(!state.player.playing);
        assert!(state.sleep_left(now).is_none());
        // The level is back for the next press on Play.
        assert!(state.sleep.restore_at.is_some());
        at(&mut state, now + 61 * SECOND);
        assert!(state.sleep.restore_at.is_none());
        assert_eq!(state.sleep.deadline(), None);
    }

    #[test]
    fn the_music_stops_with_the_song() {
        let now = Instant::now();
        let mut state = playing(now);
        state.sleep(None, true, now);
        state.after(now);
        assert_eq!(state.sleep.next, Some(now + 96 * SECOND));
        at(&mut state, now + 96 * SECOND);
        let next = state.sleep.next.unwrap();
        assert!(next < now + 100 * SECOND);
        at(&mut state, next);
        assert_eq!(toggles(&mut state), 1);
        assert_eq!(state.player.song.as_ref().unwrap().name, "a");
    }

    #[test]
    fn moving_back_while_it_goes_quiet_brings_the_music_back() {
        let now = Instant::now();
        let mut state = playing(now);
        state.sleep(None, true, now);
        at(&mut state, now + 97 * SECOND);
        assert!(state.sleep.timer.as_ref().unwrap().fading);
        state.seek(10_000, now + 98 * SECOND);
        state.after(now + 98 * SECOND);
        assert!(!state.sleep.timer.as_ref().unwrap().fading);
        assert_eq!(state.sleep.next, Some(now + (98 + 86) * SECOND));
    }

    #[test]
    fn another_song_chosen_is_the_one_that_ends_it() {
        let now = Instant::now();
        let mut state = playing(now);
        state.sleep(None, true, now);
        state.after(now);
        state.next(now + SECOND);
        at(&mut state, now + SECOND);
        assert!(state.player.playing);
        let mut report = engine(Some("b"), 2);
        report.connected = true;
        state.event(Event::Local(Box::new(report)), now + 2 * SECOND);
        state.after(now + 2 * SECOND);
        assert_eq!(state.sleep.next, Some(now + 98 * SECOND));
    }

    #[test]
    fn a_song_that_went_on_by_itself_is_stopped_at_once() {
        let now = Instant::now();
        let mut state = playing(now);
        state.sleep(None, true, now);
        state.after(now);
        state.event(
            Event::Local(Box::new(engine(Some("b"), 2))),
            now + 99 * SECOND,
        );
        state.after(now + 99 * SECOND);
        assert!(!state.player.playing);
    }

    #[test]
    fn a_paused_song_does_not_count_down() {
        let now = Instant::now();
        let mut state = playing(now);
        state.sleep(None, true, now);
        state.toggle(now + SECOND);
        state.after(now + SECOND);
        assert_eq!(state.sleep.deadline(), None);
        let left = state.sleep_left(now + 50 * SECOND).unwrap();
        assert_eq!((left.left, left.counting), (99 * SECOND, false));
    }

    #[test]
    fn skipping_seconds_stays_within_the_song() {
        let now = Instant::now();
        let mut state = playing(now);
        state.skip(-15.0, now);
        assert_eq!(state.player.position_ms(now), 0);
        state.skip(15.0, now);
        assert_eq!(state.player.position_ms(now), 15_000);
        state.skip(90.0, now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "b");
    }
}
