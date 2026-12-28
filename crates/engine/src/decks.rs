//! Decoded sound that has not gone to the output yet, one deck a song, and
//! the overlap between two of them. No threads and no clock in here.

use std::collections::VecDeque;

use crate::beat;
use crate::stretch::{Frame, Stretcher};

const RATE: usize = 44_100;
/// Both sides of the join when a song is replaced rather than over.
const CUT: usize = RATE / 20;
/// An overlap shorter than this is no overlap.
const SHORTEST: usize = RATE / 5;
/// How much of a song the beat is looked for in.
const LISTEN: usize = RATE * 6;
/// How long the new song may take to have that much ready.
const LISTEN_WAIT: usize = RATE * 3 / 2;
/// An overlap on the beat keeps at least this much.
const SHORTEST_MIX: usize = RATE * 2;

/// How a song follows the one before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// Straight on, as an album was made.
    Gapless,
    /// Over its end, for at most `longest` frames. `mix` lines up the beat.
    Fade { longest: usize, mix: bool },
    /// The song before was not over: out of the way quickly.
    Cut,
}

/// A change of level that starts after `wait` and takes `length`.
#[derive(Clone, Copy)]
struct Ramp {
    wait: usize,
    done: usize,
    length: usize,
}

impl Ramp {
    fn new(length: usize) -> Self {
        Self {
            wait: 0,
            done: 0,
            length,
        }
    }

    fn over(&self) -> bool {
        self.done >= self.length
    }

    /// From 0 to 1.
    fn next(&mut self) -> f32 {
        if self.wait > 0 {
            self.wait -= 1;
            return 0.0;
        }
        if self.over() {
            return 1.0;
        }
        self.done += 1;
        (self.done as f32 - 0.5) / self.length as f32
    }
}

struct Deck {
    frames: VecDeque<Frame>,
    /// Coming in, and going out. Sine and cosine, so that two different
    /// songs together are as loud as one.
    rise: Ramp,
    fall: Option<Ramp>,
    /// Bends the tempo of a song that ends, through `ready`.
    stretch: Option<Stretcher>,
    ready: VecDeque<Frame>,
}

impl Deck {
    fn new(rise: Ramp) -> Self {
        Self {
            frames: VecDeque::new(),
            rise,
            fall: None,
            stretch: None,
            ready: VecDeque::new(),
        }
    }

    fn next(&mut self) -> Option<Frame> {
        if self.ready.is_empty()
            && let Some(stretch) = &mut self.stretch
        {
            let mut out = Vec::new();
            while out.is_empty() && !self.frames.is_empty() {
                let some = self.frames.len().min(1024);
                stretch.process(self.frames.drain(..some), &mut out);
            }
            if out.is_empty() {
                stretch.flush(&mut out);
            }
            self.ready.extend(out);
        }
        let frame = self.ready.pop_front().or_else(|| {
            self.stretch
                .is_none()
                .then(|| self.frames.pop_front())
                .flatten()
        })?;
        let quarter = std::f32::consts::FRAC_PI_2;
        let mut gain = if self.rise.over() {
            1.0
        } else {
            (self.rise.next() * quarter).sin()
        };
        if let Some(fall) = &mut self.fall {
            gain *= (fall.next() * quarter).cos();
        }
        Some([frame[0] * gain, frame[1] * gain])
    }

    fn gone(&self) -> bool {
        self.fall.is_some_and(|fall| fall.over())
            || (self.frames.is_empty() && self.ready.is_empty())
    }
}

#[derive(Default)]
pub struct Decks {
    /// The song that plays last, after those that are on their way out.
    decks: VecDeque<Deck>,
    /// Frames until the newest song is heard: the end of the one before in
    /// the same deck, or the wait for its beat.
    ahead: usize,
    /// The newest song waits to be laid on the beat, for these frames more
    /// at most, and overlaps for at most the second number.
    listening: Option<(usize, usize)>,
}

impl Decks {
    pub fn is_empty(&self) -> bool {
        self.decks.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Sound of the newest song that waits, in frames.
    pub fn held(&self) -> usize {
        let Some(newest) = self.decks.back() else {
            return 0;
        };
        if self.overlapping() || self.listening.is_some() {
            newest.frames.len()
        } else {
            newest.frames.len().saturating_sub(self.ahead)
        }
    }

    /// All sound that waits in the newest deck.
    pub fn waiting(&self) -> usize {
        self.decks.back().map_or(0, |deck| deck.frames.len())
    }

    /// Two songs are heard at once, or about to be.
    pub fn overlapping(&self) -> bool {
        self.decks.len() > 1
    }

    /// How much the newest song needs ready for its beat to be found.
    pub fn listens_for(&self) -> usize {
        self.listening.map_or(0, |_| LISTEN)
    }

    pub fn push(&mut self, frames: impl IntoIterator<Item = Frame>) {
        if self.decks.is_empty() {
            self.decks.push_back(Deck::new(Ramp::new(0)));
        }
        if let Some(newest) = self.decks.back_mut() {
            newest.frames.extend(frames);
        }
    }

    /// What is pushed from now on is another song.
    pub fn next_song(&mut self, join: Join) {
        // A third song never waits for two others.
        if self.listening.take().is_some() {
            self.lay_over(usize::MAX, None);
        }
        let Some(ends) = self.decks.back_mut() else {
            return;
        };
        let left = ends.frames.len();
        match join {
            Join::Cut => {
                ends.frames.truncate(CUT);
                let cut = ends.frames.len();
                ends.fall = Some(Ramp::new(cut));
                self.ahead = 0;
                self.decks.push_back(Deck::new(Ramp::new(CUT)));
            }
            Join::Fade { longest, mix } if left.min(longest) >= SHORTEST => {
                self.ahead = 0;
                self.decks.push_back(Deck::new(Ramp::new(0)));
                if mix && left.min(longest) >= SHORTEST_MIX + LISTEN_WAIT {
                    self.listening = Some((LISTEN_WAIT, longest));
                } else {
                    self.lay_over(longest, None);
                }
            }
            Join::Gapless | Join::Fade { .. } => self.ahead = left,
        }
    }

    /// Starts the newest song over the end of the one before.
    fn lay_over(&mut self, longest: usize, on: Option<beat::Match>) {
        let newest = self.decks.len() - 1;
        if newest == 0 {
            return;
        }
        let ends = &mut self.decks[newest - 1];
        let mut left = ends.frames.len();
        let mut wait = 0;
        if let Some(on) = on {
            if (on.speed - 1.0).abs() > 0.001 {
                ends.stretch = Some(Stretcher::new(on.speed));
                left = (left as f64 / on.speed) as usize;
            }
            wait = on.delay as usize;
        }
        let length = left.saturating_sub(wait).min(longest).max(1);
        let ramp = Ramp {
            wait,
            ..Ramp::new(length)
        };
        ends.fall = Some(ramp);
        self.ahead = wait;
        self.decks[newest].rise = Ramp::new(length);
    }

    /// Lays the newest song on the beat once enough of it is there, or
    /// without one when that takes too long.
    fn listen(&mut self) {
        let Some((patience, longest)) = self.listening else {
            return;
        };
        let newest = self.decks.len() - 1;
        let ready = self.decks[newest].frames.len() >= LISTEN;
        if !ready && patience > 0 {
            return;
        }
        self.listening = None;
        let ends = &self.decks[newest - 1].frames;
        let on = ready
            .then(|| {
                let ends = beat::find(ends.iter().take(LISTEN))?;
                let starts = beat::find(self.decks[newest].frames.iter().take(LISTEN))?;
                beat::line_up(ends, starts)
            })
            .flatten()
            .filter(|on| on.delay as usize + SHORTEST_MIX <= ends.len());
        log::debug!("the next song starts on the beat: {}", on.is_some());
        self.lay_over(longest, on);
    }

    /// Mixes the next frames, at most `most`, into `out`, which holds as many
    /// as there were.
    pub fn pull(&mut self, most: usize, out: &mut Vec<f64>) {
        out.clear();
        self.listen();
        let Some(newest) = self.decks.back() else {
            return;
        };
        let mut count = if self.listening.is_some() {
            self.decks[self.decks.len() - 2].frames.len()
        } else if self.overlapping() {
            newest.frames.len() + self.ahead
        } else {
            newest.frames.len()
        }
        .min(most);
        if let Some((patience, _)) = &mut self.listening {
            count = count.min(*patience);
            *patience -= count;
        }
        out.resize(count * 2, 0.0);
        let last = self.decks.len() - 1;
        for (index, deck) in self.decks.iter_mut().enumerate() {
            let from = if index < last {
                0
            } else if self.listening.is_some() {
                break;
            } else if last > 0 {
                self.ahead.min(count)
            } else {
                0
            };
            for sample in out[from * 2..].as_chunks_mut::<2>().0 {
                let Some(frame) = deck.next() else { break };
                sample[0] += f64::from(frame[0]);
                sample[1] += f64::from(frame[1]);
            }
        }
        if self.listening.is_none() {
            self.ahead = self.ahead.saturating_sub(count);
        }
        while self.decks.len() > 1 && self.decks[0].gone() && self.listening.is_none() {
            self.decks.pop_front();
        }
        // Nothing left to do: the next sound may go straight to the output.
        if let [only] = self.decks.make_contiguous()
            && only.gone()
            && only.rise.over()
        {
            self.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beat::tests::drums;

    fn level(value: f32, seconds: f64) -> Vec<Frame> {
        vec![[value; 2]; (seconds * RATE as f64) as usize]
    }

    fn drain(decks: &mut Decks) -> Vec<f64> {
        let (mut all, mut some) = (Vec::new(), Vec::new());
        loop {
            decks.pull(1024, &mut some);
            if some.is_empty() {
                return all.chunks(2).map(|frame: &[f64]| frame[0]).collect();
            }
            all.extend_from_slice(&some);
        }
    }

    fn fade(seconds: f64) -> Join {
        Join::Fade {
            longest: (seconds * RATE as f64) as usize,
            mix: false,
        }
    }

    #[test]
    fn a_crossfade_is_as_long_as_the_overlap_and_never_jumps() {
        let mut decks = Decks::default();
        decks.push(level(0.5, 4.0));
        decks.next_song(fade(12.0));
        decks.push(level(0.5, 10.0));
        let out = drain(&mut decks);
        assert_eq!(out.len(), RATE * 10, "four seconds are shared");
        assert!((out[0] - 0.5).abs() < 0.01);
        assert!((out[RATE * 9] - 0.5).abs() < 1e-6);
        let half = out[RATE * 2];
        assert!(
            (half - 0.5 * 2f64.sqrt()).abs() < 0.01,
            "equal power: {half}"
        );
        let jump = out
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(jump < 0.001, "{jump}");
        assert!(decks.is_empty());
    }

    #[test]
    fn songs_that_belong_together_lose_and_gain_nothing() {
        let mut decks = Decks::default();
        let ramp = |from: usize, n: usize| (from..from + n).map(|x| [x as f32; 2]);
        decks.push(ramp(0, 5_000));
        decks.next_song(Join::Gapless);
        decks.push(ramp(5_000, 5_000));
        assert_eq!(decks.held(), 5_000);
        let out = drain(&mut decks);
        assert_eq!(out.len(), 10_000);
        assert!(out.iter().enumerate().all(|(n, x)| *x == n as f64));
    }

    #[test]
    fn a_replaced_song_is_out_of_the_way_at_once() {
        let mut decks = Decks::default();
        decks.push(level(0.5, 10.0));
        decks.next_song(Join::Cut);
        decks.push(level(0.0, 1.0));
        let out = drain(&mut decks);
        assert_eq!(out.len(), RATE);
        assert!(out[CUT..].iter().all(|x| *x == 0.0));
    }

    #[test]
    fn a_short_song_is_not_all_overlap() {
        let mut decks = Decks::default();
        decks.push(level(0.5, 12.0));
        decks.next_song(fade(2.0));
        decks.push(level(0.0, 4.0));
        let out = drain(&mut decks);
        assert_eq!(out.len(), RATE * 4);
        assert!(out[RATE * 2..].iter().all(|x| x.abs() < 1e-6));
    }

    #[test]
    fn the_end_plays_on_while_the_next_song_loads() {
        let mut decks = Decks::default();
        decks.push(level(0.5, 3.0));
        let mut out = Vec::new();
        for _ in 0..RATE / 1000 {
            decks.pull(1000, &mut out);
            assert!(out.iter().all(|x| *x == 0.5));
        }
        // A second is gone, so two are left to share.
        decks.next_song(fade(12.0));
        decks.push(level(0.5, 5.0));
        let left = drain(&mut decks).len();
        assert_eq!(left, RATE * 5);
    }

    #[test]
    fn the_new_song_counts_from_where_it_is_heard() {
        let mut decks = Decks::default();
        decks.push(level(0.5, 3.0));
        assert_eq!(decks.held(), RATE * 3);
        decks.next_song(fade(12.0));
        assert_eq!(decks.held(), 0);
        decks.push(level(0.5, 2.0));
        let mut out = Vec::new();
        decks.pull(RATE, &mut out);
        assert_eq!(decks.held(), RATE);
    }

    /// Where the hits of `out` are, from its loud onsets.
    fn beat_of(out: &[f64]) -> beat::Beat {
        let frames: Vec<Frame> = out.iter().map(|x| [*x as f32; 2]).collect();
        beat::find(frames.iter()).expect("a beat")
    }

    #[test]
    fn a_mix_brings_both_songs_to_one_beat() {
        let mut decks = Decks::default();
        decks.push(drums(120.0, 0.13, 12.0));
        decks.next_song(Join::Fade {
            longest: RATE * 12,
            mix: true,
        });
        let next = drums(124.0, 0.31, 30.0);
        for packet in next.chunks(576) {
            decks.push(packet.iter().copied());
        }
        let out = drain(&mut decks);
        // Through the overlap and after it the beat is the new song's.
        let during = beat_of(&out[RATE..RATE * 9]);
        let after = beat_of(&out[RATE * 14..RATE * 22]);
        let bpm = |beat: beat::Beat| 60.0 * RATE as f64 / beat.period;
        assert!((bpm(during) - 124.0).abs() < 1.5, "{}", bpm(during));
        let apart = (after.first + (RATE * 13) as f64 - during.first).rem_euclid(after.period);
        let apart = apart.min(after.period - apart) / RATE as f64;
        assert!(apart < 0.04, "{apart} s apart");
    }

    #[test]
    fn a_mix_without_a_beat_is_a_plain_crossfade() {
        let mut decks = Decks::default();
        decks.push(level(0.5, 8.0));
        decks.next_song(Join::Fade {
            longest: RATE * 8,
            mix: true,
        });
        decks.push(level(0.5, 20.0));
        let out = drain(&mut decks);
        assert_eq!(out.len(), RATE * 20);
    }

    #[test]
    fn a_mix_does_not_wait_for_a_song_that_arrives_slowly() {
        let mut decks = Decks::default();
        decks.push(level(0.5, 8.0));
        decks.next_song(Join::Fade {
            longest: RATE * 8,
            mix: true,
        });
        decks.push(level(0.5, 1.0));
        let mut out = Vec::new();
        for _ in 0..70 {
            decks.pull(1024, &mut out);
        }
        assert!(decks.listening.is_none(), "it started without a beat");
        assert!(decks.held() < RATE);
    }
}
