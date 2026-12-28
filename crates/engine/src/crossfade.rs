//! Between the decoder and the equalizer: podcast speed, the overlap of two
//! songs, Sing Along and the sleep fade.
//!
//! librespot decodes the next song the moment one ends and writes both to the
//! same sink. To overlap them, this stage keeps the last seconds of a song
//! back: the decoder runs ahead by the length of the crossfade, and a thread
//! of our own hands the sound on. A song starts to play with its first
//! packet, however long the crossfade is, so skipping is as quick as without.
//!
//! With no crossfade, and in an album played in order, nothing is kept back
//! and no thread is in between: packets go straight on, as librespot sent
//! them.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use librespot_metadata::audio::{AudioItem, UniqueFields};
use librespot_playback::audio_backend::{Sink, SinkError, SinkResult};
use librespot_playback::convert::Converter;
use librespot_playback::decoder::AudioPacket;
use librespot_playback::player::PlayerEvent;
use librespot_playback::{NUM_CHANNELS, SAMPLE_RATE};

use crate::decks::{Decks, Join};
use crate::sink::AudioControl;
use crate::sound::{Effects, Sound};
use crate::stretch::{Frame, Stretcher};

/// Sound handed on at a time, 23 ms.
const BLOCK: usize = 1024;

/// Kept back at least while two songs overlap, so the mix does not starve.
const RESERVE: usize = SAMPLE_RATE as usize / 4;

/// How long the first packet of a song waits to hear how it started.
const START_WAIT: Duration = Duration::from_millis(50);

/// How long a seek the player was asked for may take to happen.
const SEEK_WAIT: Duration = Duration::from_secs(2);

/// How often the thread looks up while it holds sound back.
const LOOK_UP: Duration = Duration::from_millis(100);

/// What nothing writes as a loudness, so that a new one shows.
const UNSEEN: u64 = u64::MAX;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn frames(length: Duration) -> usize {
    (length.as_secs_f64() * f64::from(SAMPLE_RATE)) as usize
}

/// How a song started.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Start {
    /// The one before reached its end.
    natural: bool,
    /// Both are neighbours on an album.
    together: bool,
    /// Both are songs, not episodes.
    songs: bool,
    length: Duration,
    at: Instant,
}

/// What of a song decides how the next one follows it.
struct Followed {
    album: Option<(String, Vec<String>)>,
    disc: u32,
    number: u32,
    song: bool,
}

impl Followed {
    fn of(item: &AudioItem) -> Self {
        match &item.unique_fields {
            UniqueFields::Track {
                album,
                album_artists,
                number,
                disc_number,
                ..
            } => Self {
                album: (!album.is_empty()).then(|| (album.clone(), album_artists.clone())),
                disc: *disc_number,
                number: *number,
                song: true,
            },
            UniqueFields::Local {
                album,
                album_artists,
                number,
                disc_number,
                ..
            } => Self {
                album: album
                    .clone()
                    .map(|album| (album, album_artists.iter().cloned().collect())),
                disc: disc_number.unwrap_or_default(),
                number: number.unwrap_or_default(),
                song: true,
            },
            UniqueFields::Episode { .. } => Self {
                album: None,
                disc: 0,
                number: 0,
                song: false,
            },
        }
    }

    fn goes_on_in(&self, next: &Self) -> bool {
        self.album.is_some()
            && self.album == next.album
            && ((self.disc == next.disc && next.number == self.number + 1)
                || (next.disc == self.disc + 1 && next.number == 1))
    }
}

/// What the player's events mean for sound that is kept back.
pub(crate) struct Flow {
    pub(crate) sound: Arc<Sound>,
    /// Goes up when all sound made so far is not wanted any more.
    epoch: AtomicU64,
    /// How much of the current song waits to be heard.
    held_ms: AtomicU32,
    ended: AtomicBool,
    episode: AtomicBool,
    seeking: Mutex<Option<Instant>>,
    starts: Mutex<(Option<Followed>, Option<Start>)>,
    started: Condvar,
}

impl Flow {
    pub(crate) fn new(sound: Arc<Sound>) -> Self {
        Self {
            sound,
            epoch: AtomicU64::new(0),
            held_ms: AtomicU32::new(0),
            ended: AtomicBool::new(false),
            episode: AtomicBool::new(false),
            seeking: Mutex::new(None),
            starts: Mutex::new((None, None)),
            started: Condvar::new(),
        }
    }

    pub(crate) fn observe(&self, event: &PlayerEvent) {
        match event {
            PlayerEvent::EndOfTrack { .. } => self.ended.store(true, SeqCst),
            PlayerEvent::TrackChanged { audio_item } => {
                let next = Followed::of(audio_item);
                let mut starts = lock(&self.starts);
                let start = Start {
                    natural: self.ended.swap(false, SeqCst),
                    together: starts.0.as_ref().is_some_and(|last| last.goes_on_in(&next)),
                    songs: next.song && starts.0.as_ref().is_none_or(|last| last.song),
                    length: Duration::from_millis(u64::from(audio_item.duration_ms)),
                    at: Instant::now(),
                };
                self.episode.store(!next.song, SeqCst);
                *starts = (Some(next), Some(start));
                self.started.notify_all();
            }
            PlayerEvent::Seeked { .. } => {
                self.ended.store(false, SeqCst);
                self.cut();
                *lock(&self.seeking) = None;
            }
            // After its natural end a song may still be heard: `stop` lets it.
            PlayerEvent::Stopped { .. } if !self.ended.load(SeqCst) => self.cut(),
            _ => {}
        }
    }

    /// Throws away what is kept back.
    pub(crate) fn cut(&self) {
        self.epoch.fetch_add(1, SeqCst);
        self.held_ms.store(0, SeqCst);
    }

    /// A seek is on its way. Nothing is kept back until it happened, so that
    /// nothing from its new place can be thrown away with the old.
    pub(crate) fn seek_asked(&self) {
        *lock(&self.seeking) = Some(Instant::now() + SEEK_WAIT);
        self.cut();
    }

    fn seeking(&self) -> bool {
        let mut seeking = lock(&self.seeking);
        if seeking.is_some_and(|until| Instant::now() >= until) {
            *seeking = None;
        }
        seeking.is_some()
    }

    /// How far the decoder is ahead of what is heard.
    pub(crate) fn held_ms(&self) -> u32 {
        self.held_ms.load(SeqCst)
    }

    /// The speed what plays now is played at.
    pub(crate) fn rate(&self) -> f32 {
        if self.episode.load(SeqCst) {
            self.sound.speed()
        } else {
            1.0
        }
    }

    /// How the song started that came after `since`.
    fn take_start(&self, since: Instant) -> Option<Start> {
        let old = |start: &Option<Start>| start.is_none_or(|start| start.at < since);
        let starts = lock(&self.starts);
        self.started
            .wait_timeout_while(starts, START_WAIT, |starts| old(&starts.1))
            .unwrap_or_else(PoisonError::into_inner)
            .0
            .1
            .take()
            .filter(|start| !old(&Some(*start)))
    }
}

/// The way on, for whichever thread hands sound over.
struct Out {
    sink: Box<dyn Sink + Send>,
    effects: Effects,
}

impl Out {
    fn write(&mut self, mut samples: Vec<f64>, converter: &mut Converter) -> SinkResult<()> {
        self.effects.process(&mut samples);
        self.sink.write(AudioPacket::Samples(samples), converter)
    }
}

/// Sound kept back, and who may move it.
#[derive(Default)]
struct Line {
    decks: Decks,
    epoch: u64,
    running: bool,
    /// The thread is handing a block on.
    writing: bool,
    /// The player stopped after the last song's end, which still plays.
    outro: bool,
    closed: bool,
    /// Why the thread could not hand sound on, for the player's next write.
    error: Option<SinkError>,
}

impl Line {
    fn follow(&mut self, flow: &Flow) {
        let epoch = flow.epoch.load(SeqCst);
        if self.epoch != epoch {
            self.epoch = epoch;
            self.decks.clear();
        }
    }

    fn report(&self, flow: &Flow) {
        let held = self.decks.held() as f64 * 1000.0 / f64::from(SAMPLE_RATE);
        let held = (held * f64::from(flow.rate())) as u32;
        // A cut that came meanwhile has already put this to zero.
        if self.epoch == flow.epoch.load(SeqCst) {
            flow.held_ms.store(held, SeqCst);
        }
    }
}

struct Shared {
    control: Arc<AudioControl>,
    line: Mutex<Line>,
    /// The thread waits here for sound, the player for room.
    sound_came: Condvar,
    room_came: Condvar,
    out: Mutex<Out>,
}

impl Shared {
    /// Hands sound on until the player is gone.
    fn run(&self) {
        let flow = self.control.flow();
        let mut converter = Converter::new(None);
        let mut block = Vec::with_capacity(BLOCK * 2);
        let mut line = lock(&self.line);
        while !line.closed {
            line.follow(flow);
            if line.running || line.outro {
                line.decks.pull(BLOCK, &mut block);
            } else {
                block.clear();
            }
            line.report(flow);
            if block.is_empty() {
                if std::mem::take(&mut line.outro) && !line.running {
                    drop(line);
                    let _ = lock(&self.out).sink.stop();
                    line = lock(&self.line);
                    continue;
                }
                line.writing = false;
                self.room_came.notify_all();
                line = if line.decks.is_empty() {
                    self.sound_came
                        .wait(line)
                        .unwrap_or_else(PoisonError::into_inner)
                } else {
                    self.sound_came
                        .wait_timeout(line, LOOK_UP)
                        .unwrap_or_else(PoisonError::into_inner)
                        .0
                };
                continue;
            }
            line.writing = true;
            self.room_came.notify_all();
            drop(line);
            let written = lock(&self.out).write(block.clone(), &mut converter);
            line = lock(&self.line);
            if let Err(error) = written {
                line.running = false;
                line.outro = false;
                line.error = Some(error);
            }
        }
    }
}

/// The sink librespot writes to.
pub(crate) struct Stage {
    shared: Arc<Shared>,
    thread: bool,
    /// Where librespot leaves a song's loudness when it starts it, on this
    /// thread and before the first packet: how a new song is noticed.
    seen: Arc<AtomicU64>,
    /// Where the visualisers read it.
    loudness: Arc<AtomicU64>,
    /// A song started and none of its sound has been let through.
    started: bool,
    /// When the last packet had been taken care of.
    last: Instant,
    epoch: u64,
    stretch: Option<Stretcher>,
    /// The most of this song that is kept back, so a short one is not all
    /// overlap.
    longest: usize,
}

impl Stage {
    pub(crate) fn new(
        sink: Box<dyn Sink + Send>,
        control: Arc<AudioControl>,
        seen: Arc<AtomicU64>,
        loudness: Arc<AtomicU64>,
    ) -> Self {
        seen.store(UNSEEN, SeqCst);
        let effects = Effects::new(Arc::clone(&control.flow().sound));
        Self {
            shared: Arc::new(Shared {
                control,
                line: Mutex::default(),
                sound_came: Condvar::new(),
                room_came: Condvar::new(),
                out: Mutex::new(Out { sink, effects }),
            }),
            thread: false,
            seen,
            loudness,
            started: false,
            last: Instant::now(),
            epoch: 0,
            stretch: None,
            longest: usize::MAX,
        }
    }

    /// How much to keep back now.
    fn ahead(&self) -> usize {
        let flow = self.shared.control.flow();
        let sound = &flow.sound;
        if !sound.overlap() || flow.episode.load(SeqCst) || flow.seeking() {
            return 0;
        }
        frames(sound.crossfade()).min(self.longest)
    }

    /// Changes the speed of an episode.
    fn at_speed(&mut self, samples: Vec<f64>) -> Vec<f64> {
        let speed = f64::from(self.shared.control.flow().rate());
        if speed == 1.0 && self.stretch.is_none() {
            return samples;
        }
        let mut out = Vec::with_capacity(samples.len() / 2 + BLOCK);
        let stretch = self.stretch.get_or_insert_with(|| Stretcher::new(speed));
        stretch.set_speed(speed);
        stretch.process(unpacked(&samples), &mut out);
        if speed == 1.0 {
            stretch.flush(&mut out);
            self.stretch = None;
        }
        packed(&out)
    }

    /// The end of an episode that the stretcher still has.
    fn rest(&mut self) -> Vec<Frame> {
        let mut out = Vec::new();
        if let Some(mut stretch) = self.stretch.take() {
            stretch.flush(&mut out);
        }
        out
    }

    fn start_thread(&mut self) {
        if self.thread {
            return;
        }
        let shared = Arc::clone(&self.shared);
        match std::thread::Builder::new()
            .name("crossfade".into())
            .spawn(move || shared.run())
        {
            Ok(_) => self.thread = true,
            Err(error) => log::warn!("no thread for the crossfade: {error}"),
        }
    }
}

fn unpacked(samples: &[f64]) -> impl Iterator<Item = Frame> {
    samples
        .as_chunks::<2>()
        .0
        .iter()
        .map(|frame| [frame[0] as f32, frame[1] as f32])
}

fn packed(frames: &[Frame]) -> Vec<f64> {
    frames.iter().flatten().map(|x| f64::from(*x)).collect()
}

impl Sink for Stage {
    fn start(&mut self) -> SinkResult<()> {
        {
            let mut line = lock(&self.shared.line);
            line.running = true;
            line.outro = false;
            line.error = None;
        }
        let mut out = lock(&self.shared.out);
        out.effects.restart();
        let started = out.sink.start();
        drop(out);
        self.shared.sound_came.notify_all();
        started
    }

    /// Keeps what is kept back for the next `start`. After the last song's
    /// natural end it plays out instead.
    fn stop(&mut self) -> SinkResult<()> {
        let flow = self.shared.control.flow();
        {
            let mut line = lock(&self.shared.line);
            line.follow(flow);
            line.running = false;
            // The block on its way belongs before the pause.
            let patience = Instant::now() + LOOK_UP * 5;
            while line.writing && Instant::now() < patience {
                line = self
                    .shared
                    .room_came
                    .wait_timeout(line, LOOK_UP)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
            if flow.ended.load(SeqCst) && !line.decks.is_empty() {
                line.outro = true;
                self.shared.sound_came.notify_all();
                return Ok(());
            }
        }
        lock(&self.shared.out).sink.stop()
    }

    fn write(&mut self, packet: AudioPacket, converter: &mut Converter) -> SinkResult<()> {
        let written = match packet {
            AudioPacket::Samples(samples) => self.take(samples, converter),
            raw => lock(&self.shared.out).sink.write(raw, converter),
        };
        self.last = Instant::now();
        written
    }
}

impl Stage {
    fn take(&mut self, samples: Vec<f64>, converter: &mut Converter) -> SinkResult<()> {
        let shared = Arc::clone(&self.shared);
        let flow = shared.control.flow();
        let loudness = self.seen.swap(UNSEEN, SeqCst);
        if loudness != UNSEEN {
            self.loudness.store(loudness, SeqCst);
            self.started = true;
        }
        if shared.control.waiting_for_track() {
            // Nobody will hear this. The output keeps the decoder in time.
            self.stretch = None;
            return lock(&shared.out)
                .sink
                .write(AudioPacket::Samples(samples), converter);
        }
        let epoch = flow.epoch.load(SeqCst);
        if std::mem::replace(&mut self.epoch, epoch) != epoch {
            self.stretch = None;
        }

        let mut join = None;
        let mut rest = Vec::new();
        if std::mem::take(&mut self.started) {
            rest = self.rest();
            let sound = &flow.sound;
            let start = (!sound.crossfade().is_zero())
                .then(|| flow.take_start(self.last))
                .flatten();
            let half = start
                .filter(|start| !start.length.is_zero())
                .map_or(usize::MAX, |start| frames(start.length) / 2);
            // A third, so that a song's two overlaps leave some of it alone.
            self.longest = half / 3 * 2;
            join = Some(match start {
                Some(start) if !start.natural => Join::Cut,
                Some(start) if start.together || !start.songs => Join::Gapless,
                _ if sound.crossfade().is_zero() => Join::Gapless,
                _ => Join::Fade {
                    longest: half.min(frames(sound.crossfade())),
                    mix: sound.mix(),
                },
            });
        }

        let length = Duration::from_secs_f64(
            (samples.len() / NUM_CHANNELS as usize) as f64 / f64::from(SAMPLE_RATE),
        );
        let samples = self.at_speed(samples);
        let ahead = self.ahead();
        let mut line = lock(&shared.line);
        line.follow(flow);
        if let Some(error) = line.error.take() {
            return Err(error);
        }
        if ahead == 0 && line.decks.is_empty() && !line.writing {
            drop(line);
            // A fast episode's position runs ahead by more than the time the
            // output's queue takes.
            let queue = crate::sink::QUEUE_AHEAD.as_millis() as f32;
            let held = (queue * (flow.rate() - 1.0)).max(0.0) as u32;
            flow.held_ms.store(held, SeqCst);
            let mut out = lock(&shared.out);
            if !rest.is_empty() {
                out.write(packed(&rest), converter)?;
            }
            if samples.is_empty() {
                return Ok(());
            }
            return out.write(samples, converter);
        }
        line.running = true;
        if !rest.is_empty() {
            line.decks.push(rest);
        }
        if let Some(join) = join {
            line.decks.next_song(join);
        }
        line.decks.push(unpacked(&samples));
        line.report(flow);
        drop(line);
        self.start_thread();
        shared.sound_came.notify_all();

        // The decoder runs ahead as far as it should, then in time. It never
        // waits long at once: librespot hears no pause or seek meanwhile. So
        // sound that is too much goes away at half speed.
        let _busy = shared.control.busy();
        let until = Instant::now() + length * 2;
        let mut line = lock(&shared.line);
        loop {
            line.follow(flow);
            let room = if line.decks.overlapping() {
                ahead.max(RESERVE).max(line.decks.listens_for())
            } else {
                ahead
            };
            let now = Instant::now();
            let full = line.decks.waiting() > room || (room == 0 && line.writing);
            if !full || now >= until || shared.control.waiting_for_track() {
                return line.error.take().map_or(Ok(()), Err);
            }
            line = shared
                .room_came
                .wait_timeout(line, until - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        lock(&self.shared.line).closed = true;
        self.shared.sound_came.notify_all();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use librespot_core::SpotifyUri;

    /// How much faster than sound the pretend output plays.
    const HURRY: f64 = 20.0;
    const PACKET: usize = 512;

    #[derive(Default)]
    struct Heard {
        samples: Vec<f64>,
        stops: usize,
        threads: Vec<std::thread::ThreadId>,
    }

    struct Speaker(Arc<Mutex<Heard>>);

    impl Sink for Speaker {
        fn stop(&mut self) -> SinkResult<()> {
            lock(&self.0).stops += 1;
            Ok(())
        }

        fn write(&mut self, packet: AudioPacket, _: &mut Converter) -> SinkResult<()> {
            let samples = packet.samples().unwrap();
            let seconds = samples.len() as f64 / 2.0 / f64::from(SAMPLE_RATE);
            {
                let mut heard = lock(&self.0);
                heard.samples.extend(samples.iter().step_by(2));
                let thread = std::thread::current().id();
                if !heard.threads.contains(&thread) {
                    heard.threads.push(thread);
                }
            }
            std::thread::sleep(Duration::from_secs_f64(seconds / HURRY));
            Ok(())
        }
    }

    struct Player {
        stage: Stage,
        control: Arc<AudioControl>,
        sound: Arc<Sound>,
        seen: Arc<AtomicU64>,
        heard: Arc<Mutex<Heard>>,
        converter: Converter,
    }

    impl Player {
        fn new(crossfade: f32) -> Self {
            let sound = Sound::new();
            sound.set_crossfade(crossfade);
            let control = AudioControl::with_sound(100, Arc::clone(&sound));
            let seen = Arc::new(AtomicU64::new(0));
            let heard = Arc::new(Mutex::new(Heard::default()));
            let mut stage = Stage::new(
                Box::new(Speaker(Arc::clone(&heard))),
                Arc::clone(&control),
                Arc::clone(&seen),
                Arc::new(AtomicU64::new(0)),
            );
            stage.start().unwrap();
            Self {
                stage,
                control,
                sound,
                seen,
                heard,
                converter: Converter::new(None),
            }
        }

        /// A song starts, as librespot says it.
        fn starts(&self, album: &str, number: u32, seconds: f64) {
            self.begins(
                seconds,
                UniqueFields::Track {
                    artists: librespot_metadata::artist::ArtistsWithRole(vec![]),
                    album: album.into(),
                    album_artists: vec![],
                    popularity: 0,
                    number,
                    disc_number: 1,
                },
            );
        }

        fn begins(&self, seconds: f64, unique_fields: UniqueFields) {
            let track_id = SpotifyUri::from_uri("spotify:track:14XWXWv5FoCbFzLksawpEe").unwrap();
            let audio_item = Box::new(AudioItem {
                uri: track_id.to_uri(),
                track_id,
                files: Default::default(),
                name: "Song".into(),
                covers: vec![],
                language: vec![],
                duration_ms: (seconds * 1000.0) as u32,
                is_explicit: false,
                availability: Ok(()),
                alternatives: None,
                unique_fields,
            });
            self.control
                .handle_player_event(&PlayerEvent::TrackChanged { audio_item });
            self.seen.store(1.0f64.to_bits(), SeqCst);
        }

        fn ends(&self) {
            self.control.handle_player_event(&PlayerEvent::EndOfTrack {
                play_request_id: 1,
                track_id: SpotifyUri::from_uri("spotify:track:14XWXWv5FoCbFzLksawpEe").unwrap(),
            });
        }

        fn plays(&mut self, level: f64, seconds: f64) {
            for _ in 0..(seconds * f64::from(SAMPLE_RATE)) as usize / PACKET {
                self.stage
                    .write(
                        AudioPacket::Samples(vec![level; PACKET * 2]),
                        &mut self.converter,
                    )
                    .unwrap();
            }
        }

        /// The queue is over: everything that is left, and the seconds of it.
        fn stops(mut self) -> (Vec<f64>, usize) {
            self.ends();
            self.stage.stop().unwrap();
            let until = Instant::now() + Duration::from_secs(5);
            while lock(&self.heard).stops == 0 && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(5));
            }
            let mut heard = lock(&self.heard);
            assert_eq!(heard.stops, 1);
            (std::mem::take(&mut heard.samples), heard.threads.len())
        }
    }

    fn seconds(samples: usize) -> f64 {
        samples as f64 / f64::from(SAMPLE_RATE)
    }

    #[test]
    fn without_a_crossfade_packets_go_straight_through() {
        let mut player = Player::new(0.0);
        player.starts("A", 1, 1.0);
        player.plays(0.5, 1.0);
        player.ends();
        player.starts("B", 1, 1.0);
        player.plays(0.25, 1.0);
        assert!(!player.stage.thread, "no thread for nothing");
        assert_eq!(player.control.flow().held_ms(), 0);
        let (heard, threads) = player.stops();
        assert_eq!(threads, 1);
        let half = heard.len() / 2;
        assert!(heard[..half].iter().all(|x| *x == 0.5));
        assert!(heard[half..].iter().all(|x| *x == 0.25));
    }

    #[test]
    fn a_song_that_ends_overlaps_the_next_by_the_crossfade() {
        let mut player = Player::new(1.0);
        player.starts("A", 1, 60.0);
        player.plays(0.5, 4.0);
        let held = player.control.flow().held_ms();
        assert!((900..=1_100).contains(&held), "{held} ms kept back");
        player.ends();
        player.starts("B", 1, 60.0);
        player.plays(0.5, 4.0);
        let (heard, _) = player.stops();
        let length = seconds(heard.len());
        assert!((length - 7.0).abs() < 0.1, "{length} s");
        assert!(heard.iter().any(|x| *x > 0.69), "both are heard");
        let jump = heard
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f64::max);
        assert!(jump < 0.001, "no click: {jump}");
    }

    #[test]
    fn an_album_in_order_stays_whole() {
        let mut player = Player::new(1.0);
        player.starts("A", 1, 60.0);
        player.plays(0.5, 3.0);
        player.ends();
        player.starts("A", 2, 60.0);
        player.plays(0.5, 3.0);
        let packets = 2 * (3 * SAMPLE_RATE as usize / PACKET) * PACKET;
        let (heard, _) = player.stops();
        assert_eq!(heard.len(), packets);
        assert!(heard.iter().all(|x| *x == 0.5));
    }

    #[test]
    fn told_ahead_nothing_is_kept_back_and_the_thread_steps_aside() {
        let mut player = Player::new(1.0);
        player.starts("A", 1, 60.0);
        player.plays(0.5, 2.0);
        player.sound.set_overlap(false);
        player.plays(0.5, 4.0);
        assert_eq!(player.control.flow().held_ms(), 0);
        assert!(lock(&player.stage.shared.line).decks.is_empty());
        let packets =
            ((2 * SAMPLE_RATE as usize / PACKET) + (4 * SAMPLE_RATE as usize / PACKET)) * PACKET;
        let (heard, _) = player.stops();
        assert_eq!(heard.len(), packets, "and nothing is lost");
    }

    #[test]
    fn a_skip_throws_away_what_was_kept_back() {
        let mut player = Player::new(2.0);
        player.starts("A", 1, 60.0);
        player.plays(0.5, 4.0);
        player.control.interrupt();
        assert_eq!(player.control.flow().held_ms(), 0);
        let before = lock(&player.heard).samples.len();
        player.starts("B", 1, 60.0);
        player.plays(0.25, 1.0);
        let (heard, _) = player.stops();
        let old = heard[before..].iter().filter(|x| **x == 0.5).count();
        assert!(old <= BLOCK * 2, "{old} frames of the skipped song");
        let new = heard.iter().filter(|x| **x == 0.25).count();
        assert_eq!(
            new,
            SAMPLE_RATE as usize / PACKET * PACKET,
            "from its first"
        );
    }

    #[test]
    fn a_seek_leaves_the_fade_and_plays_from_the_new_place() {
        let mut player = Player::new(2.0);
        player.starts("A", 1, 60.0);
        player.plays(0.5, 4.0);
        player.ends();
        player.starts("B", 1, 60.0);
        player.plays(0.25, 0.5);
        player.control.flow().seek_asked();
        player.control.handle_player_event(&PlayerEvent::Seeked {
            play_request_id: 1,
            track_id: SpotifyUri::from_uri("spotify:track:14XWXWv5FoCbFzLksawpEe").unwrap(),
            position_ms: 30_000,
        });
        let before = lock(&player.heard).samples.len();
        player.plays(0.125, 1.0);
        let (heard, _) = player.stops();
        let old = heard[before..].iter().filter(|x| **x != 0.125).count();
        assert!(old <= BLOCK * 2, "{old}");
    }

    #[test]
    fn a_pause_in_the_middle_loses_nothing() {
        let mut player = Player::new(1.0);
        player.starts("A", 1, 60.0);
        player.plays(0.5, 3.0);
        player.ends();
        player.starts("B", 1, 60.0);
        player.plays(0.5, 0.5);
        player.stage.stop().unwrap();
        let paused = lock(&player.heard).samples.len();
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!(lock(&player.heard).samples.len(), paused, "silence");
        assert_eq!(std::mem::take(&mut lock(&player.heard).stops), 1);
        player.stage.start().unwrap();
        player.plays(0.5, 2.5);
        let (heard, _) = player.stops();
        let length = seconds(heard.len());
        assert!((length - 5.0).abs() < 0.1, "{length}");
    }

    #[test]
    fn a_song_chosen_elsewhere_replaces_this_one_quickly() {
        let mut player = Player::new(2.0);
        player.starts("A", 1, 60.0);
        player.plays(0.5, 4.0);
        // No end came before it.
        player.starts("B", 1, 60.0);
        let before = lock(&player.heard).samples.len();
        player.plays(0.0, 1.0);
        let (heard, _) = player.stops();
        let old = heard[before..].iter().filter(|x| **x > 0.0).count();
        assert!(seconds(old) < 0.12, "{old}");
    }

    #[test]
    fn an_episode_plays_at_its_speed_and_a_song_does_not() {
        let mut player = Player::new(0.0);
        player.sound.set_speed(2.0);
        player.starts("A", 1, 60.0);
        player.plays(0.5, 1.0);
        assert_eq!(player.control.flow().rate(), 1.0);
        player.ends();
        player.begins(
            60.0,
            UniqueFields::Episode {
                description: String::new(),
                publish_time: librespot_core::date::Date::now_utc(),
                show_name: "Show".into(),
            },
        );
        player.plays(0.5, 4.0);
        assert_eq!(player.control.flow().rate(), 2.0);
        let (heard, _) = player.stops();
        let length = seconds(heard.len());
        assert!((length - 3.0).abs() < 0.12, "{length} s");
    }
}
