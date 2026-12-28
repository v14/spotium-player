//! Finds the beat of a few seconds of music, to lay two songs over each other
//! in time.

use crate::stretch::Frame;

const RATE: f64 = 44_100.0;
/// Frames in a point of the envelope, about 6 ms.
const POINT: usize = 256;
/// The tempi looked for, in beats a minute.
const TEMPI: (f64, f64) = (70.0, 180.0);
/// How alike the music must be to itself a beat later for the beat to count.
const CLEAR: f32 = 0.25;

/// How much the loudness must jump about, or there is nothing to follow.
const LIVELY: f32 = 0.01;
/// Twice the tempo that fits nearly as well is the beat, not every other one.
const AS_WELL: f32 = 0.7;

/// A steady beat, in frames.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub period: f64,
    /// Where the first one is.
    pub first: f64,
}

/// The beat of `frames`, or none that is clear enough to trust.
pub fn find<'a>(frames: impl Iterator<Item = &'a Frame>) -> Option<Beat> {
    let onsets = onsets(frames);
    let point_rate = RATE / POINT as f64;
    let shortest = (point_rate * 60.0 / TEMPI.1) as usize;
    let longest = (point_rate * 60.0 / TEMPI.0) as usize;
    // Four beats of the slowest tempo, or it cannot be told from chance.
    if onsets.len() < longest * 4 + 8 {
        return None;
    }
    let whole = alike(&onsets, 0);
    if whole < LIVELY {
        return None;
    }
    // A beat comes back after one, two and four of itself.
    let score = |lag: usize| {
        [1, 2, 4]
            .map(|n| near(&onsets, lag * n, n))
            .iter()
            .sum::<f32>()
            / (3.0 * whole)
    };
    let (mut lag, best) = (shortest..=longest)
        .map(|lag| (lag, score(lag)))
        .max_by(|a, b| a.1.total_cmp(&b.1))?;
    if best < CLEAR {
        return None;
    }
    let half = lag.div_ceil(2);
    if half >= shortest && score(half) >= best * AS_WELL {
        lag = half;
    }
    // Four beats on, the same error of a point is a quarter as much.
    let four = ((lag * 4 - 4)..=(lag * 4 + 4))
        .filter(|lag| lag + 1 < onsets.len())
        .max_by(|a, b| alike(&onsets, *a).total_cmp(&alike(&onsets, *b)))?;
    let period = peak(&onsets, four) / 4.0;
    let steps = (period * 4.0) as usize;
    let first = (0..steps)
        .map(|step| step as f64 / 4.0)
        .max_by(|a, b| on_beats(&onsets, *a, period).total_cmp(&on_beats(&onsets, *b, period)))?;
    Some(Beat {
        period: period * POINT as f64,
        first: first * POINT as f64,
    })
}

/// How much louder each point is than the one before, less the average.
fn onsets<'a>(frames: impl Iterator<Item = &'a Frame>) -> Vec<f32> {
    let mut points = Vec::new();
    let (mut energy, mut count, mut before) = (0.0f32, 0, None::<f32>);
    for frame in frames {
        let mono = frame[0] + frame[1];
        energy += mono * mono;
        count += 1;
        if count == POINT {
            let level = (1e-4 + energy / POINT as f32).ln();
            points.push(before.map_or(0.0, |before| (level - before).max(0.0)));
            before = Some(level);
            (energy, count) = (0.0, 0);
        }
    }
    let average = points.iter().sum::<f32>() / points.len().max(1) as f32;
    for point in &mut points {
        *point -= average;
    }
    points
}

/// How alike the envelope is to itself `lag` points later, per point.
fn alike(onsets: &[f32], lag: usize) -> f32 {
    let Some(later) = onsets.get(lag..).filter(|later| !later.is_empty()) else {
        return 0.0;
    };
    onsets.iter().zip(later).map(|(a, b)| a * b).sum::<f32>() / later.len() as f32
}

/// The same, forgiving some points either way.
fn near(onsets: &[f32], lag: usize, off: usize) -> f32 {
    (lag - off..=lag + off)
        .map(|lag| alike(onsets, lag))
        .fold(0.0, f32::max)
}

/// The top of the hill around `lag`, between the points.
fn peak(onsets: &[f32], lag: usize) -> f64 {
    let (a, b, c) = (
        f64::from(alike(onsets, lag - 1)),
        f64::from(alike(onsets, lag)),
        f64::from(alike(onsets, lag + 1)),
    );
    let bend = a - 2.0 * b + c;
    let off = if bend < 0.0 {
        (a - c) / (2.0 * bend)
    } else {
        0.0
    };
    lag as f64 + off.clamp(-0.5, 0.5)
}

fn on_beats(onsets: &[f32], first: f64, period: f64) -> f32 {
    let mut at = first;
    let mut sum = 0.0;
    while let Some(value) = onsets.get(at.round() as usize) {
        sum += value;
        at += period;
    }
    sum
}

/// How two beats come together.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Match {
    /// The speed the song that ends plays on at.
    pub speed: f64,
    /// Frames until the new one starts.
    pub delay: f64,
}

/// The most a song's tempo is bent before it sounds wrong.
const BEND: f64 = 0.06;

/// Lays the beat of the song that starts over the one that ends. `None` when
/// their tempi are too far apart, half and double time included.
pub fn line_up(ends: Beat, starts: Beat) -> Option<Match> {
    let speed = [0.5, 1.0, 2.0]
        .into_iter()
        .map(|times| ends.period / (starts.period * times))
        .find(|speed| (speed - 1.0).abs() <= BEND)?;
    // The grid both share: the closer beat of the two.
    let grid = (ends.period / speed).min(starts.period);
    let delay = (ends.first / speed - starts.first).rem_euclid(grid);
    Some(Match { speed, delay })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Drum hits at `bpm` from `first` seconds on, over a quiet chord.
    pub(crate) fn drums(bpm: f64, first: f64, seconds: f64) -> Vec<Frame> {
        let period = 60.0 / bpm;
        (0..(seconds * RATE) as usize)
            .map(|n| {
                let t = n as f64 / RATE;
                let since = (t - first).rem_euclid(period);
                let hit = if t >= first {
                    (-since * 30.0).exp()
                } else {
                    0.0
                };
                let x = 0.6 * hit * (std::f64::consts::TAU * 90.0 * since).sin()
                    + 0.05 * (std::f64::consts::TAU * 330.0 * t).sin();
                [x as f32, x as f32]
            })
            .collect()
    }

    #[test]
    fn a_steady_beat_is_found_with_its_tempo_and_place() {
        for bpm in [84.0, 100.0, 124.0, 128.0, 150.0, 174.0] {
            let music = drums(bpm, 0.21, 8.0);
            let beat = find(music.iter()).unwrap_or_else(|| panic!("no beat at {bpm}"));
            let found = 60.0 * RATE / beat.period;
            assert!((found / bpm - 1.0).abs() < 0.01, "{bpm}: {found}");
            let off = (beat.first / RATE - 0.21).rem_euclid(60.0 / bpm);
            let off = off.min(60.0 / bpm - off);
            assert!(off < 0.02, "{bpm}: {off} s off");
        }
    }

    #[test]
    fn music_without_a_beat_has_none() {
        let hum: Vec<Frame> = (0..RATE as usize * 8)
            .map(|n| {
                let x = (n as f32 * 0.03).sin() * 0.3;
                [x, x]
            })
            .collect();
        assert_eq!(find(hum.iter()), None);
        assert_eq!(find([[0.0f32; 2]; 400_000].iter()), None);
        assert_eq!(find(drums(120.0, 0.0, 1.0).iter()), None, "too short");
    }

    #[test]
    fn beats_line_up_with_half_and_double_time_and_only_when_close() {
        let beat = |bpm: f64, first: f64| Beat {
            period: 60.0 * RATE / bpm,
            first: first * RATE,
        };
        let close = line_up(beat(120.0, 0.1), beat(123.0, 0.3)).unwrap();
        assert!((close.speed - 123.0 / 120.0).abs() < 1e-9);
        let double = line_up(beat(75.0, 0.1), beat(150.0, 0.0)).unwrap();
        assert!((double.speed - 1.0).abs() < 1e-9);
        assert!((double.delay / RATE - 0.1).abs() < 1e-6);
        assert!(line_up(beat(100.0, 0.0), beat(130.0, 0.0)).is_none());
    }
}
