//! The visualiser's bars for the interface: the engine's many, made few.

use std::time::Instant;

pub const BARS: usize = 24;

/// Each bar is the highest of those it stands for.
pub fn fewer(levels: &[f32]) -> [f32; BARS] {
    std::array::from_fn(|bar| {
        let from = bar * levels.len() / BARS;
        let to = (bar + 1) * levels.len() / BARS;
        let group = levels.get(from..to).unwrap_or_default();
        group.iter().copied().fold(0.0, f32::max).clamp(0.0, 1.0)
    })
}

/// How finely the small bars move: as a small icon can show, so that nothing
/// is drawn for less.
pub const STEPS: u8 = 24;

/// Which of the bars make the low, the middle and the high one.
const PARTS: [std::ops::Range<usize>; 3] = [0..7, 7..15, 15..BARS];
/// How fast the range a bar moves in closes in on the sound, in heights a
/// second.
const CLOSES: f32 = 0.2;
/// The least range, so that a quiet hiss does not fill the bar.
const LEAST: f32 = 0.18;
/// How long a bar takes for most of its way, up and down, in seconds.
const RISE: f32 = 0.035;
const FALL: f32 = 0.11;

/// The three small bars beside what plays. Each moves between the quietest
/// and the loudest its part of the sound was lately, so that a loud song does
/// not hold them all at the top, nor a quiet one at the bottom.
#[derive(Default)]
pub struct Beat {
    low: [f32; 3],
    high: [f32; 3],
    levels: [f32; 3],
    last: Option<Instant>,
}

impl Beat {
    /// Moves them towards `bars`, and gives how high each stands, up to
    /// [`STEPS`].
    pub fn step(&mut self, bars: &[f32; BARS], now: Instant) -> [u8; 3] {
        let elapsed = self.last.map_or(0.05, |last| {
            now.saturating_duration_since(last).as_secs_f32().min(0.25)
        });
        self.last = Some(now);
        for (at, part) in PARTS.into_iter().enumerate() {
            let group = &bars[part];
            let loud = group.iter().sum::<f32>() / group.len() as f32;
            let high = (self.high[at] - CLOSES * elapsed).max(loud);
            // Never close under the top: a held note stands high.
            let low = (self.low[at] + CLOSES * elapsed).min(loud).min(high * 0.6);
            (self.high[at], self.low[at]) = (high, low);
            let to = ((loud - low) / (high - low).max(LEAST)).clamp(0.0, 1.0);
            let level = &mut self.levels[at];
            let time = if to > *level { RISE } else { FALL };
            *level += (to - *level) * (1.0 - (-elapsed / time).exp());
            if to == 0.0 && *level < 0.02 {
                *level = 0.0;
            }
        }
        self.levels
            .map(|level| (level * f32::from(STEPS)).round() as u8)
    }

    /// Whether all three have come to rest.
    pub fn settled(&self) -> bool {
        self.levels.iter().all(|level| *level == 0.0)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    /// The heights a sound makes, twenty a second.
    fn heights(sound: impl Fn(usize) -> [f32; BARS], times: usize) -> Vec<[u8; 3]> {
        let (mut beat, start) = (Beat::default(), Instant::now());
        (0..times)
            .map(|at| beat.step(&sound(at), start + Duration::from_millis(50) * at as u32))
            .collect()
    }

    fn most(heights: &[[u8; 3]], bar: usize) -> (u8, u8) {
        let of = heights.iter().map(|each| each[bar]);
        (of.clone().min().unwrap(), of.max().unwrap())
    }

    /// A drum twice a second, over a sound that goes on.
    fn drum(at: usize, under: f32, over: f32) -> [f32; BARS] {
        let mut bars = [under; BARS];
        if at % 10 < 2 {
            bars[..7].fill(over);
        }
        bars
    }

    #[test]
    fn a_drum_moves_the_low_bar_whether_the_song_is_loud_or_quiet() {
        for (under, over) in [(0.7, 1.0), (0.1, 0.4)] {
            let heights = heights(|at| drum(at, under, over), 100);
            let (least, top) = most(&heights[40..], 0);
            assert!(top >= 18, "{top}");
            assert!(top - least >= 12, "{least} to {top}");
            // The high notes go on as they were, and so does their bar.
            let (least, top) = most(&heights[40..], 2);
            assert!(top - least <= 1, "{least} to {top}");
        }
    }

    #[test]
    fn a_held_note_stands_and_a_hiss_does_not_fill_the_bar() {
        assert!(heights(|_| [0.8; BARS], 200)[199][1] >= 20);
        assert!(heights(|_| [0.05; BARS], 200)[199][1] <= 4);
    }

    #[test]
    fn silence_brings_the_small_bars_to_rest() {
        let (mut beat, start) = (Beat::default(), Instant::now());
        assert!(beat.settled());
        beat.step(&[0.9; BARS], start);
        assert!(!beat.settled());
        for at in 1..20 {
            beat.step(&[0.0; BARS], start + Duration::from_millis(50) * at);
        }
        assert!(beat.settled());
        assert_eq!(
            beat.step(&[0.0; BARS], start + Duration::from_secs(2)),
            [0; 3]
        );
    }

    #[test]
    fn every_level_is_in_one_bar() {
        for at in 0..75 {
            let mut levels = [0.0; 75];
            levels[at] = 0.5;
            let bars = fewer(&levels);
            assert_eq!(bars.iter().filter(|bar| **bar == 0.5).count(), 1, "{at}");
        }
    }

    #[test]
    fn low_notes_come_first_and_nothing_is_over_one() {
        let mut levels = [0.0; 75];
        levels[0] = 1.5;
        levels[74] = 0.25;
        let bars = fewer(&levels);
        assert_eq!((bars[0], bars[BARS - 1]), (1.0, 0.25));
    }
}
