//! What the listener can change about the sound while it plays. The interface
//! sets it, the audio path reads it, and nothing has to start again.

use std::f64::consts::FRAC_1_SQRT_2;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::time::Duration;

use librespot_playback::SAMPLE_RATE;

/// The speeds a podcast plays at.
pub const SPEEDS: std::ops::RangeInclusive<f32> = 0.5..=3.5;

/// The longest crossfade, in seconds.
pub const CROSSFADE_MAX: f32 = 12.0;

/// How long the sound takes to come back after a sleep fade.
const RESTORE: Duration = Duration::from_millis(50);

/// How long Sing Along takes to come and go.
const SING_FADE: Duration = Duration::from_millis(80);

/// Shared by the interface and the player's threads.
pub struct Sound {
    crossfade_ms: AtomicU32,
    mix: AtomicBool,
    /// Whether the next song may overlap this one: not when both belong
    /// together on an album, when this one repeats, or when a timer ends it.
    overlap: AtomicBool,
    sing_along: AtomicBool,
    speed: AtomicU32,
    /// Length of the fade to silence, zero for none.
    fade_ms: AtomicU32,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            crossfade_ms: AtomicU32::new(0),
            mix: AtomicBool::new(false),
            overlap: AtomicBool::new(true),
            sing_along: AtomicBool::new(false),
            speed: AtomicU32::new(1.0f32.to_bits()),
            fade_ms: AtomicU32::new(0),
        }
    }
}

impl std::fmt::Debug for Sound {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sound")
            .field("crossfade", &self.crossfade())
            .field("speed", &self.speed())
            .finish_non_exhaustive()
    }
}

impl Sound {
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn set_crossfade(&self, seconds: f32) {
        let seconds = if seconds.is_finite() { seconds } else { 0.0 };
        let ms = (seconds.clamp(0.0, CROSSFADE_MAX) * 1000.0) as u32;
        self.crossfade_ms.store(ms, Relaxed);
    }

    pub fn crossfade(&self) -> Duration {
        Duration::from_millis(u64::from(self.crossfade_ms.load(Relaxed)))
    }

    pub fn set_mix(&self, on: bool) {
        self.mix.store(on, Relaxed);
    }

    pub fn mix(&self) -> bool {
        self.mix.load(Relaxed)
    }

    pub fn set_overlap(&self, on: bool) {
        self.overlap.store(on, Relaxed);
    }

    pub fn overlap(&self) -> bool {
        self.overlap.load(Relaxed)
    }

    pub fn set_sing_along(&self, on: bool) {
        self.sing_along.store(on, Relaxed);
    }

    pub fn sing_along(&self) -> bool {
        self.sing_along.load(Relaxed)
    }

    pub fn set_speed(&self, speed: f32) {
        self.speed.store(clamp_speed(speed).to_bits(), Relaxed);
    }

    pub fn speed(&self) -> f32 {
        f32::from_bits(self.speed.load(Relaxed))
    }

    /// Fades to silence and stays there until [`restore`](Self::restore).
    pub fn fade_out(&self, length: Duration) {
        self.fade_ms
            .store((length.as_millis() as u32).max(1), Relaxed);
    }

    pub fn restore(&self) {
        self.fade_ms.store(0, Relaxed);
    }
}

pub fn clamp_speed(speed: f32) -> f32 {
    if speed.is_finite() {
        speed.clamp(*SPEEDS.start(), *SPEEDS.end())
    } else {
        1.0
    }
}

/// What is done to the sound last, just before the equalizer: Sing Along and
/// the sleep fade. Allocates nothing.
pub struct Effects {
    sound: Arc<Sound>,
    /// 1 is all of the sound. Squared when it is applied, which the ear takes
    /// for an even fade.
    level: f64,
    /// How much of Sing Along there is, 0 to 1.
    sing: f64,
    centre: Centre,
}

impl Effects {
    pub fn new(sound: Arc<Sound>) -> Self {
        Self {
            sound,
            level: 1.0,
            sing: 0.0,
            centre: Centre::default(),
        }
    }

    /// The sound starts again from silence, so nothing has to fade back in.
    pub fn restart(&mut self) {
        if self.sound.fade_ms.load(Relaxed) == 0 {
            self.level = 1.0;
        }
    }

    pub fn process(&mut self, samples: &mut [f64]) {
        let fade = self.sound.fade_ms.load(Relaxed);
        let sing = if self.sound.sing_along() { 1.0 } else { 0.0 };
        if fade == 0 && self.level >= 1.0 && sing == 0.0 && self.sing == 0.0 {
            return;
        }
        let step = if fade == 0 {
            1.0 / frames(RESTORE)
        } else {
            -1.0 / frames(Duration::from_millis(u64::from(fade)))
        };
        let sing_step = 1.0 / frames(SING_FADE);
        if self.sing == 0.0 {
            self.centre = Centre::default();
        }
        for frame in samples.as_chunks_mut::<2>().0 {
            self.sing = if self.sing < sing {
                (self.sing + sing_step).min(sing)
            } else {
                (self.sing - sing_step).max(sing)
            };
            if self.sing > 0.0 {
                self.centre.lower(frame, self.sing);
            }
            self.level = (self.level + step).clamp(0.0, 1.0);
            let gain = self.level * self.level;
            frame[0] *= gain;
            frame[1] *= gain;
        }
    }
}

fn frames(length: Duration) -> f64 {
    (length.as_secs_f64() * f64::from(SAMPLE_RATE)).max(1.0)
}

/// Below this the centre is bass and drums, which stay.
const VOICE_LOW_HZ: f64 = 120.0;
/// Above this it is air and cymbals, which mostly stay.
const VOICE_HIGH_HZ: f64 = 12_000.0;
/// How much of the centre between them goes.
const VOICE_DEPTH: f64 = 0.92;

/// Lowers what is the same in both channels between the bass and the air:
/// where a lead voice usually is. Whatever else was mixed to the middle goes
/// with it, and a voice with a wide echo leaves the echo behind, so this is
/// an approximation and no separation of the song's parts.
#[derive(Default)]
struct Centre {
    low: [f64; 4],
    high: f64,
}

impl Centre {
    fn lower(&mut self, frame: &mut [f64; 2], amount: f64) {
        let mid = (frame[0] + frame[1]) / 2.0;
        let low = self.bass(mid);
        // One pole is enough up here.
        let turn = 1.0 - (-std::f64::consts::TAU * VOICE_HIGH_HZ / f64::from(SAMPLE_RATE)).exp();
        self.high += turn * (mid - self.high);
        let air = mid - self.high;
        let gone = (mid - low - air) * VOICE_DEPTH * amount;
        frame[0] -= gone;
        frame[1] -= gone;
    }

    /// A second order Butterworth low-pass.
    fn bass(&mut self, x: f64) -> f64 {
        let w = std::f64::consts::TAU * VOICE_LOW_HZ / f64::from(SAMPLE_RATE);
        let (sin, cos) = w.sin_cos();
        let alpha = sin * FRAC_1_SQRT_2;
        let a0 = 1.0 + alpha;
        let b1 = (1.0 - cos) / a0;
        let [x1, x2, y1, y2] = self.low;
        let y = b1 * 0.5 * (x + 2.0 * x1 + x2) + (2.0 * cos * y1 - (1.0 - alpha) * y2) / a0;
        self.low = [x, x1, y, y1];
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, left: f64, right: f64, seconds: f64) -> Vec<f64> {
        (0..(seconds * f64::from(SAMPLE_RATE)) as usize)
            .flat_map(|n| {
                let x = (std::f64::consts::TAU * hz * n as f64 / f64::from(SAMPLE_RATE)).sin();
                [x * left, x * right]
            })
            .collect()
    }

    fn rms(samples: &[f64]) -> f64 {
        (samples.iter().map(|x| x * x).sum::<f64>() / samples.len() as f64).sqrt()
    }

    #[test]
    fn untouched_sound_passes_bit_for_bit() {
        let mut effects = Effects::new(Sound::new());
        let before = tone(440.0, 0.5, 0.3, 0.1);
        let mut after = before.clone();
        effects.process(&mut after);
        assert_eq!(before, after);
    }

    #[test]
    fn the_sleep_fade_falls_evenly_to_silence_and_comes_back() {
        let sound = Sound::new();
        let mut effects = Effects::new(Arc::clone(&sound));
        sound.fade_out(Duration::from_secs(1));
        let mut samples = vec![1.0; SAMPLE_RATE as usize * 2 + 200];
        effects.process(&mut samples);
        assert!(
            samples
                .windows(4)
                .all(|w| w[2] <= w[0] && w[0] - w[2] < 1e-3)
        );
        assert_eq!(samples.last(), Some(&0.0));
        sound.restore();
        let mut samples = vec![1.0; SAMPLE_RATE as usize];
        effects.process(&mut samples);
        assert!(samples[0] < 0.01, "no jump back to full level");
        assert_eq!(samples.last(), Some(&1.0));
    }

    #[test]
    fn sing_along_lowers_a_centred_voice_and_keeps_the_rest() {
        let sound = Sound::new();
        sound.set_sing_along(true);
        let through = |mut samples: Vec<f64>| {
            let before = rms(&samples);
            Effects::new(Arc::clone(&sound)).process(&mut samples);
            let settled = samples.len() / 2;
            rms(&samples[settled..]) / before
        };
        for hz in [300.0, 1000.0, 3000.0] {
            let left = through(tone(hz, 0.5, 0.5, 1.0));
            assert!(left < 0.32, "a voice at {hz} Hz keeps {left}");
        }
        assert!(through(tone(50.0, 0.5, 0.5, 1.0)) > 0.9, "bass stays");
        let side = through(tone(1000.0, 0.5, -0.5, 1.0));
        assert!((side - 1.0).abs() < 1e-6, "the sides are not touched");
    }

    #[test]
    fn nonsense_from_a_settings_file_is_put_right() {
        let sound = Sound::new();
        sound.set_speed(f32::NAN);
        assert_eq!(sound.speed(), 1.0);
        sound.set_speed(9.0);
        assert_eq!(sound.speed(), 3.5);
        sound.set_crossfade(99.0);
        assert_eq!(sound.crossfade(), Duration::from_secs(12));
        sound.set_crossfade(f32::NAN);
        assert_eq!(sound.crossfade(), Duration::ZERO);
    }
}
