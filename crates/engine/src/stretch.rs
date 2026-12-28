//! Changes how fast sound plays and keeps its pitch, for podcasts and for
//! bringing two songs to one tempo.
//!
//! This is WSOLA (waveform similarity overlap-add): the output is made of
//! short pieces of the input, further apart or closer together than they
//! were. Each piece is looked for near where it should come from, at the spot
//! that carries on best from the piece before, so waves meet in step.

/// One sample for each ear.
pub type Frame = [f32; 2];

/// Output made per step: 20 ms, half of a piece.
const HOP: usize = 882;
/// How far around its place a piece is looked for: 10 ms, so that the 20 ms
/// around it hold a whole wave of the lowest voice.
const SEARCH: usize = 441;
/// The first look compares every fourth place by every fourth frame.
const COARSE: usize = 4;

pub struct Stretcher {
    speed: f64,
    input: Vec<Frame>,
    mono: Vec<f32>,
    /// Where the last piece goes on in the input.
    natural: usize,
    /// Where the next one belongs by the clock.
    nominal: f64,
}

impl Stretcher {
    pub fn new(speed: f64) -> Self {
        Self {
            speed,
            input: Vec::new(),
            mono: Vec::new(),
            natural: 0,
            nominal: 0.0,
        }
    }

    pub fn set_speed(&mut self, speed: f64) {
        self.speed = speed;
    }

    /// Takes sound in and appends what can be made of it to `out`.
    pub fn process(&mut self, frames: impl IntoIterator<Item = Frame>, out: &mut Vec<Frame>) {
        for frame in frames {
            self.input.push(frame);
            self.mono.push((frame[0] + frame[1]) / 2.0);
        }
        while self.nominal as usize + SEARCH + HOP <= self.input.len()
            && self.natural + HOP <= self.input.len()
        {
            self.step(out);
        }
        let used = self
            .natural
            .min((self.nominal as usize).saturating_sub(SEARCH))
            .min(self.input.len());
        self.input.drain(..used);
        self.mono.drain(..used);
        self.natural -= used;
        self.nominal -= used as f64;
    }

    /// Appends what is left as it is, which carries straight on from the
    /// last piece, and starts over.
    pub fn flush(&mut self, out: &mut Vec<Frame>) {
        out.extend(self.input.drain(..).skip(self.natural));
        *self = Self::new(self.speed);
    }

    fn step(&mut self, out: &mut Vec<Frame>) {
        let place = self.best_place();
        for i in 0..HOP {
            let turn = (i as f32 + 0.5) / HOP as f32;
            let rise = 0.5 - 0.5 * (std::f32::consts::PI * turn).cos();
            let old = self.input[self.natural + i];
            let new = self.input[place + i];
            out.push([
                old[0] + (new[0] - old[0]) * rise,
                old[1] + (new[1] - old[1]) * rise,
            ]);
        }
        self.natural = place + HOP;
        self.nominal += HOP as f64 * self.speed;
    }

    fn best_place(&self) -> usize {
        let middle = self.nominal as usize;
        let first = middle.saturating_sub(SEARCH);
        let last = (middle + SEARCH).min(self.input.len() - HOP);
        // Nothing to look for while the pieces lie as they did.
        if (first..=last).contains(&self.natural) && (self.speed - 1.0).abs() < 1e-9 {
            return self.natural;
        }
        let coarse = self.best_of((first..=last).step_by(COARSE), COARSE, middle);
        self.best_of(
            coarse.saturating_sub(COARSE).max(first)..=(coarse + COARSE).min(last),
            1,
            coarse,
        )
    }

    /// The place most like the natural continuation, looking at every
    /// `every`th frame.
    fn best_of(
        &self,
        places: impl Iterator<Item = usize>,
        every: usize,
        otherwise: usize,
    ) -> usize {
        let wanted = &self.mono[self.natural..self.natural + HOP];
        let mut best = (0.0f32, otherwise);
        for place in places {
            let there = &self.mono[place..place + HOP];
            let (mut alike, mut energy) = (0.0f32, 1e-9f32);
            for (a, b) in wanted.iter().zip(there).step_by(every) {
                alike += a * b;
                energy += b * b;
            }
            let score = alike / energy.sqrt();
            if score > best.0 {
                best = (score, place);
            }
        }
        best.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 44_100.0;

    fn tone(hz: f64, seconds: f64) -> Vec<Frame> {
        (0..(seconds * RATE) as usize)
            .map(|n| {
                let x = (0.5 * (std::f64::consts::TAU * hz * n as f64 / RATE).sin()) as f32;
                [x, -x * 0.5 + x]
            })
            .collect()
    }

    /// In packets of the sizes a decoder makes.
    fn stretched(input: &[Frame], speed: f64) -> Vec<Frame> {
        let mut stretcher = Stretcher::new(speed);
        let mut out = Vec::new();
        for packet in input.chunks(576) {
            stretcher.process(packet.iter().copied(), &mut out);
        }
        stretcher.flush(&mut out);
        out
    }

    fn pitch(frames: &[Frame]) -> f64 {
        let ups: Vec<_> = frames
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0][0] < 0.0 && w[1][0] >= 0.0)
            .map(|(n, _)| n)
            .collect();
        (ups.len() - 1) as f64 * RATE / (ups[ups.len() - 1] - ups[0]) as f64
    }

    fn level(frames: &[Frame]) -> f64 {
        (frames.iter().map(|f| f64::from(f[0]).powi(2)).sum::<f64>() / frames.len() as f64).sqrt()
    }

    #[test]
    fn length_follows_the_speed_and_pitch_and_level_stay() {
        for hz in [110.0, 220.0, 997.0] {
            let input = tone(hz, 4.0);
            for speed in [0.5, 0.8, 1.04, 1.5, 2.0, 3.5] {
                let out = stretched(&input, speed);
                // The last piece, under 0.1 s, plays on as it was.
                let off = (out.len() as f64 - input.len() as f64 / speed) / RATE;
                assert!(off.abs() < 0.1, "{hz} Hz at {speed}: {off} s off");
                let middle = &out[out.len() / 10..out.len() * 9 / 10];
                let ratio = pitch(middle) / hz;
                assert!((ratio - 1.0).abs() < 0.01, "{hz} Hz at {speed}: {ratio}");
                let ratio = level(middle) / level(&input);
                assert!((ratio - 1.0).abs() < 0.05, "{hz} Hz at {speed}: {ratio}");
            }
        }
    }

    #[test]
    fn the_seams_do_not_click() {
        let hz = 220.0;
        let input = tone(hz, 3.0);
        let steepest = 0.5 * std::f64::consts::TAU * hz / RATE;
        for speed in [0.5, 1.3, 2.0, 3.5] {
            let out = stretched(&input, speed);
            let jump = out
                .windows(2)
                .map(|w| f64::from((w[1][0] - w[0][0]).abs()))
                .fold(0.0, f64::max);
            assert!(jump < steepest * 1.5, "{speed}: {jump} against {steepest}");
        }
    }

    #[test]
    fn at_its_own_speed_and_after_a_flush_nothing_changes() {
        let input = tone(330.0, 1.0);
        let out = stretched(&input, 1.0);
        assert_eq!(out.len(), input.len());
        assert!(
            out.iter()
                .zip(&input)
                .all(|(a, b)| (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6)
        );
    }

    #[test]
    fn it_never_holds_much_sound_back() {
        let mut stretcher = Stretcher::new(3.5);
        let mut out = Vec::new();
        for packet in tone(200.0, 20.0).chunks(576) {
            stretcher.process(packet.iter().copied(), &mut out);
            assert!(stretcher.input.len() < 6_000, "{}", stretcher.input.len());
        }
    }
}
