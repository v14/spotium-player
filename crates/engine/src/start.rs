//! Starts the song that was asked for, and no other. librespot looks for it
//! in the list as Spotify hands that out, and when it is not there the
//! list's first song plays instead, at the second meant for the other one.
//!
//! Nothing waits for that to be found out. The list is loaded at once, and
//! until librespot names the song it starts, no sound goes out. Another song
//! than the chosen one is never heard or shown: the player then gets the
//! list's songs themselves, with the chosen one in its place. When the list
//! was read before, one that lacks the song is not even tried.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::Result;
use futures_util::future::BoxFuture;
use librespot_core::session::Session;
use librespot_core::{SpotifyId, SpotifyUri};
use librespot_playback::player::PlayerEvent;
use librespot_protocol::context::Context;
use tokio::sync::Notify;
use tokio::time::{Instant, timeout_at};

use crate::lists::{Lists, Reading, Songs};
use crate::made_for_you::DJ_URI;
use crate::origin;
use crate::player::{LoadSpec, PlayerCommand};
use crate::sink::AudioControl;

/// How long a list that is not known, or a start that was corrected, may
/// take before something else is done.
const PATIENCE: Duration = Duration::from_secs(3);

/// How long a list that has the song may take to start. Then its songs are
/// loaded without it.
const SLOW: Duration = Duration::from_secs(6);

/// Another song may be named first: the one chosen right before, which was
/// on its way already. Then the right one follows within this.
const GRACE: Duration = Duration::from_secs(1);

type Sender = Box<dyn Fn(PlayerCommand) -> Result<()> + Send + Sync>;
type Reader = Box<dyn Fn(String) -> BoxFuture<'static, Option<Vec<String>>> + Send + Sync>;

/// Everything that goes to librespot passes here, so that what is pressed
/// before the right song started can be repeated for it.
pub(crate) struct Starts {
    run: Mutex<Run>,
    send: Sender,
    read: Reader,
    lists: Arc<Lists>,
    audio: Arc<AudioControl>,
    /// The check went on, or is over.
    told: Notify,
}

#[derive(Default)]
struct Run {
    /// Which start this is. A newer one makes the older pointless.
    number: u64,
    check: Option<Check>,
    /// The list loaded last and its songs as they were then. librespot does
    /// not read a list again while it plays from it.
    playing: Option<(String, Songs)>,
}

/// A start whose song librespot has not named yet.
struct Check {
    /// What was asked for.
    spec: LoadSpec,
    /// What was pressed since, other than for the queue.
    after: Vec<PlayerCommand>,
    /// The player took a load since it was sent.
    taken: bool,
    /// Another song was named, and since when.
    wrong: Option<Instant>,
    /// Nothing more can be done: whatever comes next is let through.
    any: bool,
}

impl Check {
    fn is_for(&self, uri: &str) -> bool {
        self.any || self.spec.instead.first().is_some_and(|song| song == uri)
    }

    /// The start with everything in it that was pressed since.
    fn into_spec(self) -> LoadSpec {
        let mut spec = self.spec;
        for command in self.after {
            match command {
                PlayerCommand::Toggle => spec.play = !spec.play,
                PlayerCommand::Seek(position_ms) => spec.position_ms = position_ms,
                PlayerCommand::Shuffle(on) => spec.shuffle = Some(on),
                PlayerCommand::Repeat(mode) => spec.repeat = Some(mode),
                PlayerCommand::Next if spec.instead.len() > 1 => {
                    spec.instead.remove(0);
                    spec.offset_uri = spec.instead.first().cloned();
                    spec.offset_index = None;
                    spec.position_ms = 0;
                }
                _ => {}
            }
        }
        spec
    }
}

/// What to do with something the player says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Word {
    Show,
    /// It is about a song nobody chose.
    Drop,
    /// The next word tells: a song may play under another address.
    Hold,
}

impl Starts {
    pub fn new(
        send: impl Fn(PlayerCommand) -> Result<()> + Send + Sync + 'static,
        read: impl Fn(String) -> BoxFuture<'static, Option<Vec<String>>> + Send + Sync + 'static,
        lists: Arc<Lists>,
        audio: Arc<AudioControl>,
    ) -> Arc<Self> {
        Arc::new(Self {
            run: Mutex::default(),
            send: Box::new(send),
            read: Box::new(read),
            lists,
            audio,
            told: Notify::new(),
        })
    }

    fn run(&self) -> MutexGuard<'_, Run> {
        self.run.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether a song was asked for that has not started yet.
    pub fn pending(&self) -> bool {
        self.run().check.is_some()
    }

    /// Whether that song is still being seen to.
    pub fn waiting(&self) -> bool {
        self.run().check.as_ref().is_some_and(|check| !check.any)
    }

    /// The session is closing: nothing more goes to it. A song that has not
    /// started stays known, for `take`.
    pub fn discard(&self) {
        self.run().number += 1;
        self.told.notify_waiters();
    }

    /// The song that was asked for and has not started, for the next
    /// session. No sound goes out until it starts there.
    pub fn take(&self) -> Option<LoadSpec> {
        let mut run = self.run();
        run.number += 1;
        self.told.notify_waiters();
        run.check.take().map(Check::into_spec)
    }

    /// Sends a command, after everything before it.
    pub fn send(&self, command: PlayerCommand) -> Result<()> {
        let mut run = self.run();
        if command == PlayerCommand::Transfer {
            self.over(&mut run);
        } else if let Some(check) = &mut run.check
            && !is_for_the_queue(&command)
        {
            check.after.push(command.clone());
        }
        (self.send)(command)
    }

    /// Reads a list that a song may be chosen in soon.
    pub fn read_ahead(&self, list: &str) {
        if self.lists.known(list).is_none() {
            self.ask(list);
        }
    }

    fn ask(&self, list: &str) -> Option<Reading> {
        // Spotify makes the DJ's set anew each time it is asked, so what
        // is read here is not what librespot gets.
        (list != DJ_URI).then(|| self.lists.read(list, || (self.read)(list.to_string())))
    }

    /// Loads a song, at once. `on` is the list the player plays from now.
    pub fn load(self: &Arc<Self>, mut spec: LoadSpec, on: Option<&str>) -> Result<()> {
        let mut run = self.run();
        run.number += 1;
        // The song before may still be about to start. The sound stays held.
        run.check = None;
        let unsure = self.audio.held();
        self.told.notify_waiters();
        for uri in &mut spec.instead {
            // As librespot will name it.
            if let Ok(song) = SpotifyUri::from_uri(uri) {
                *uri = song.to_uri();
            }
        }
        let pressed = spec.pressed.take();
        self.audio.asked(pressed.filter(|_| spec.play));
        let playing = run.playing.take();
        let checked = !spec.instead.is_empty();
        let list = spec.context_uri.clone().filter(|_| checked);
        let known = list.as_ref().and_then(|list| {
            playing
                .filter(|(of, _)| on == Some(list.as_str()) && of == list)
                .map(|(_, songs)| songs)
                .or_else(|| self.lists.known(list))
        });
        let (sent, how) = match (&list, &known) {
            (Some(_), Some(songs)) => (settle(spec.clone(), Some(songs)), "its list known"),
            (Some(_), None) => {
                let sent = LoadSpec {
                    instead: Vec::new(),
                    ..spec.clone()
                };
                (sent, "its list not known")
            }
            (None, _) => (spec.clone(), "without a list to check"),
        };
        if checked || unsure {
            self.audio.hold(true);
            run.check = Some(Check {
                spec,
                after: Vec::new(),
                taken: false,
                wrong: None,
                any: !checked,
            });
        }
        let in_list = sent.context_uri.is_some();
        if let Err(error) = (self.send)(PlayerCommand::Load(sent)) {
            self.over(&mut run);
            return Err(error);
        }
        if let Some(pressed) = pressed {
            let took = pressed.elapsed().as_secs_f64() * 1_000.0;
            log::debug!("a song was loaded {took:.1} ms after the press, {how}");
        }
        let (starts, number) = (Arc::clone(self), run.number);
        match list {
            Some(list) if in_list => {
                run.playing = known.clone().map(|songs| (list.clone(), songs));
                tokio::spawn(starts.see_to(number, list, known));
            }
            _ if checked => {
                tokio::spawn(async move { starts.give_up(number).await });
            }
            _ => {}
        }
        Ok(())
    }

    /// The song started, or is not wanted any more.
    fn over(&self, run: &mut Run) {
        run.check = None;
        self.audio.hold(false);
        self.told.notify_waiters();
    }

    /// Sees to it that the song that was asked for starts.
    async fn see_to(self: Arc<Self>, number: u64, list: String, known: Option<Songs>) {
        let until = Instant::now() + PATIENCE;
        // It was sent to fit the list then.
        let fits = known.is_some().then_some(true);
        let songs = match known {
            Some(songs) => Some(songs),
            None => match self.ask(&list) {
                Some(reading) => timeout_at(until, reading).await.ok().flatten(),
                None => None,
            },
        };
        let spec = {
            let mut run = self.run();
            if run.number != number {
                return;
            }
            if let Some(songs) = &songs {
                run.playing = Some((list.clone(), Arc::clone(songs)));
            }
            match &run.check {
                Some(check) => check.spec.clone(),
                None => return,
            }
        };
        let songs = songs.as_deref();
        let mut right = fits.or(songs.map(|songs| starts_right(&spec, songs)));
        if right == Some(false) {
            // No need to hear from librespot what it starts.
            let next = settle(spec.clone(), songs);
            right = next.context_uri.is_some().then_some(true);
            if !self.again(number, next) {
                return;
            }
            if right.is_none() {
                self.give_up(number).await;
                return;
            }
        }
        let until = match right {
            Some(_) => Instant::now() + SLOW,
            None => until,
        };
        if self.wrong(number, until).await {
            // librespot's word on what the list holds is newer.
            self.lists.changed(&list);
            if self.again(number, as_songs(spec, songs)) {
                self.give_up(number).await;
            }
        }
    }

    /// Waits until another song is named and stays, or nothing is by
    /// `until`. False when the start is not checked any more.
    async fn wrong(&self, number: u64, until: Instant) -> bool {
        loop {
            let told = self.told.notified();
            let wrong = {
                let run = self.run();
                match &run.check {
                    Some(check) if run.number == number => check.wrong,
                    _ => return false,
                }
            };
            let until = wrong.map_or(until, |since| since + GRACE);
            if Instant::now() >= until {
                return true;
            }
            let _ = timeout_at(until, told).await;
        }
    }

    /// Loads the song in another way, and repeats what was pressed since.
    fn again(&self, number: u64, spec: LoadSpec) -> bool {
        let mut run = self.run();
        if run.number != number {
            return false;
        }
        let Some(check) = &mut run.check else {
            return false;
        };
        check.taken = false;
        check.wrong = None;
        let after = check.after.clone();
        if spec.context_uri.is_none() {
            run.playing = None;
        }
        log::info!("librespot would start another song; loading the chosen one again");
        let commands = std::iter::once(PlayerCommand::Load(spec)).chain(after);
        let sent = commands.into_iter().try_for_each(&self.send);
        if let Err(error) = &sent {
            log::warn!("a song could not be started: {error:#}");
        }
        sent.is_ok()
    }

    /// The start was the last that can be tried.
    async fn give_up(&self, number: u64) {
        tokio::time::sleep(PATIENCE).await;
        let mut run = self.run();
        if run.number == number
            && let Some(check) = &mut run.check
        {
            log::warn!("the chosen song did not start");
            check.any = true;
        }
    }

    /// What the player says while a start is checked. `None` when none is,
    /// or when this does not matter to it.
    fn heard(&self, event: &PlayerEvent) -> Option<Word> {
        let mut run = self.run();
        let check = run.check.as_mut()?;
        if let PlayerEvent::PlayRequestIdChanged { .. } = event {
            check.taken = true;
            check.wrong = None;
            return Some(Word::Show);
        }
        if !check.taken || check.wrong.is_some() {
            return None;
        }
        let (song, sure) = match event {
            PlayerEvent::Loading { track_id, .. }
            | PlayerEvent::Playing { track_id, .. }
            | PlayerEvent::Paused { track_id, .. } => (track_id, true),
            PlayerEvent::TrackChanged { audio_item } => (&audio_item.track_id, false),
            _ => return None,
        };
        if check.is_for(&song.to_uri()) {
            self.over(&mut run);
            return Some(Word::Show);
        }
        if !sure {
            return Some(Word::Hold);
        }
        check.wrong = Some(Instant::now());
        self.audio.wrong_song(true);
        self.told.notify_waiters();
        Some(Word::Drop)
    }
}

/// Whether the player's word is about a song that was chosen. What it says
/// of another one is not for the listener, and neither is its sound.
/// `starts` is `None` between two sessions.
pub(crate) fn judge(
    starts: Option<Arc<Starts>>,
    audio: &AudioControl,
    event: &PlayerEvent,
) -> Word {
    if let PlayerEvent::PlayRequestIdChanged { .. } = event {
        // Another song from here on.
        audio.wrong_song(false);
    }
    if let Some(word) = starts.and_then(|starts| starts.heard(event)) {
        return word;
    }
    let of_a_song = event.get_play_request_id().is_some()
        || matches!(
            event,
            PlayerEvent::TrackChanged { .. } | PlayerEvent::PositionChanged { .. }
        );
    if of_a_song && audio.holds_wrong_song() {
        Word::Drop
    } else {
        Word::Show
    }
}

fn is_for_the_queue(command: &PlayerCommand) -> bool {
    matches!(
        command,
        PlayerCommand::AddToQueue(_)
            | PlayerCommand::ClearQueue
            | PlayerCommand::RemoveNextTrack { .. }
    )
}

/// The songs librespot will have of a list when it starts one of them, or
/// `None` when Spotify did not answer with any.
pub(crate) async fn read(session: Session, list: String) -> Option<Vec<String>> {
    match session.spclient().get_context(&list).await {
        Ok(context) => {
            let (songs, more) = first_page(&context);
            log::info!(
                "{} is {} songs, with {more} more pages",
                origin::kind(&list),
                songs.len()
            );
            Some(songs).filter(|songs| !songs.is_empty())
        }
        Err(error) => {
            log::info!(
                "{} could not be read: {:?}",
                origin::kind(&list),
                error.kind
            );
            None
        }
    }
}

/// librespot starts from the first page that has songs, and reads the others
/// afterwards. How many others there are.
fn first_page(context: &Context) -> (Vec<String>, usize) {
    let page = context.pages.iter().find(|page| !page.tracks.is_empty());
    let songs = page.into_iter().flat_map(|page| &page.tracks);
    let songs = songs.filter_map(|song| {
        let uri = match song.uri.as_deref().filter(|uri| !uri.is_empty()) {
            Some(uri) if uri.contains('?') => return None,
            Some(uri) => SpotifyUri::from_uri(uri).ok()?,
            None => SpotifyUri::Track {
                id: SpotifyId::from_raw(song.gid.as_deref()?).ok()?,
            },
        };
        Some(uri.to_uri())
    });
    (songs.collect(), context.pages.len().saturating_sub(1))
}

/// The same start, sure to be of the song that was asked for. `list` is what
/// the list holds, if that is known.
fn settle(mut spec: LoadSpec, list: Option<&[String]>) -> LoadSpec {
    let Some(song) = spec.instead.first().cloned() else {
        return spec;
    };
    if let Some(list) = list
        && list.contains(&song)
    {
        // A row number is only good while the row still has that song.
        let row = spec.offset_index.and_then(|at| list.get(at as usize));
        if spec.offset_uri.is_none() && row != Some(&song) {
            spec.offset_uri = Some(song);
        }
        spec.instead.clear();
        return spec;
    }
    let mut songs = std::mem::take(&mut spec.instead);
    let mut at = 0;
    if let Some(list) = list {
        // Right before the first song that is to follow it, so the list goes
        // on from there and Previous still goes back in it.
        let follows = songs.iter().enumerate().skip(1).find_map(|(next, uri)| {
            let there = list.iter().position(|other| other == uri)?;
            Some((next, there))
        });
        let (next, there) = follows.unwrap_or((songs.len(), 0));
        songs.truncate(next);
        at = there;
        songs = [&list[..there], &songs, &list[there..]].concat();
    }
    log::info!(
        "the song asked for is not in {} as loaded ({}); playing it from {} songs, at {at}",
        spec.context_uri.as_deref().map_or("a list", origin::kind),
        list.map_or("not known".to_string(), |list| format!(
            "{} songs",
            list.len()
        )),
        songs.len(),
    );
    spec.context_uri = None;
    spec.offset_uri = None;
    spec.offset_index = Some(at as u32);
    spec.uris = songs;
    spec
}

/// Whether librespot starts the right song from the list, by its own rules.
fn starts_right(spec: &LoadSpec, list: &[String]) -> bool {
    let song = spec.instead.first();
    match spec.offset_uri {
        Some(_) => song.is_some_and(|song| list.contains(song)),
        None => list.get(spec.offset_index.unwrap_or(0) as usize) == song,
    }
}

/// The same start without librespot reading the list.
fn as_songs(mut spec: LoadSpec, list: Option<&[String]>) -> LoadSpec {
    let song = spec.instead.first();
    let row = spec.offset_index.map(|at| at as usize);
    let at = list.and_then(|list| {
        let same = |at: &usize| list.get(*at) == song;
        row.filter(same)
            .or_else(|| list.iter().position(|uri| Some(uri) == song))
    });
    let (Some(list), Some(at)) = (list, at) else {
        return settle(spec, list);
    };
    spec.context_uri = None;
    spec.offset_uri = None;
    spec.offset_index = Some(at as u32);
    spec.uris = list.to_vec();
    spec.instead.clear();
    spec
}

#[cfg(test)]
mod tests {
    use librespot_protocol::context_page::ContextPage;
    use librespot_protocol::context_track::ContextTrack;

    use super::*;

    const LIST: &str = "spotify:playlist:abc";

    fn songs(names: &str) -> Vec<String> {
        let names = names.split_whitespace();
        names
            .map(|name| match name.strip_prefix("file:") {
                Some(name) => format!("spotify:local:Some+One:An+Album:{name}%3F+%26+more:127"),
                None => format!("spotify:track:{name:0>22}"),
            })
            .collect()
    }

    /// Asks for the first of `instead` in the list, half a minute in.
    fn asked(instead: &str) -> LoadSpec {
        let instead = songs(instead);
        LoadSpec {
            context_uri: Some(LIST.to_string()),
            offset_uri: instead.first().cloned(),
            position_ms: 30_000,
            play: true,
            instead,
            ..LoadSpec::default()
        }
    }

    /// The song librespot starts, by its own rules.
    fn starts(spec: &LoadSpec, list: &[String]) -> String {
        let songs = match &spec.context_uri {
            Some(_) => list,
            None => &spec.uris,
        };
        let at = match (&spec.offset_uri, spec.offset_index) {
            (Some(uri), _) => songs.iter().position(|song| song == uri).unwrap_or(0),
            (None, at) => at.unwrap_or(0) as usize,
        };
        songs[at].clone()
    }

    #[test]
    fn a_song_of_the_list_starts_in_the_list() {
        let list = songs("a b c");
        let spec = settle(asked("b c"), Some(&list));
        assert_eq!(spec.context_uri.as_deref(), Some(LIST));
        assert_eq!(starts(&spec, &list), songs("b")[0]);
        assert_eq!(spec.position_ms, 30_000);
    }

    #[test]
    fn a_song_the_list_lacks_starts_all_the_same_and_the_list_goes_on() {
        let list = songs("a b c d");
        let spec = settle(asked("x y c d"), Some(&list));
        assert_eq!(starts(&spec, &list), songs("x")[0]);
        assert_eq!(spec.uris, songs("a b x y c d"));
        assert_eq!(spec.position_ms, 30_000);
        assert!(spec.play);

        // Nothing is known of what follows: the whole list does.
        let spec = settle(asked("x"), Some(&list));
        assert_eq!(starts(&spec, &list), songs("x")[0]);
        assert_eq!(spec.uris, songs("x a b c d"));
    }

    #[test]
    fn a_list_that_cannot_be_read_leaves_the_songs_that_are_known() {
        let spec = settle(asked("x b"), None);
        assert_eq!(spec.context_uri, None);
        assert_eq!(spec.offset_index, Some(0));
        assert_eq!(spec.uris, songs("x b"));
    }

    #[test]
    fn a_row_counts_only_while_it_has_the_song() {
        let row = |list: &str| {
            let list = songs(list);
            let spec = LoadSpec {
                offset_uri: None,
                offset_index: Some(2),
                ..asked("a c")
            };
            let spec = settle(spec, Some(&list));
            (starts(&spec, &list), spec.offset_uri)
        };
        let a = songs("a")[0].clone();
        assert_eq!(row("a b a c"), (a.clone(), None), "the second time");
        assert_eq!(row("b a c a"), (a.clone(), Some(a)), "the rows moved");
    }

    #[test]
    fn only_the_first_page_with_songs_counts() {
        let page = |names: &[&str]| ContextPage {
            tracks: names
                .iter()
                .map(|uri| ContextTrack {
                    uri: Some(uri.to_string()),
                    ..ContextTrack::default()
                })
                .collect(),
            ..ContextPage::default()
        };
        const A: &str = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
        const B: &str = "spotify:track:7ouMYWpwJ422jRcDASZB7P";
        let context = Context {
            pages: vec![page(&[]), page(&[A, "nonsense"]), page(&[B])],
            ..Context::default()
        };
        assert_eq!(first_page(&context), (vec![A.to_string()], 2));
    }

    /// librespot, Spotify and the output around the starts.
    struct Rig {
        starts: Arc<Starts>,
        sent: Arc<Mutex<Vec<PlayerCommand>>>,
        reads: Arc<Mutex<usize>>,
        lists: Arc<Lists>,
        audio: Arc<AudioControl>,
        loads: u64,
    }

    /// Reads `list` in a second, and never the one called "never".
    fn rig(list: &str) -> Rig {
        session(list, Arc::default(), AudioControl::new(100))
    }

    /// A session with what the one before it left behind.
    fn session(list: &str, lists: Arc<Lists>, audio: Arc<AudioControl>) -> Rig {
        let sent = Arc::<Mutex<Vec<PlayerCommand>>>::default();
        let reads = Arc::<Mutex<usize>>::default();
        let list = songs(list);
        let (to, count) = (Arc::clone(&sent), Arc::clone(&reads));
        let starts = Starts::new(
            move |command| {
                to.lock().unwrap().push(command);
                Ok(())
            },
            move |uri| {
                *count.lock().unwrap() += 1;
                let list = list.clone();
                Box::pin(async move {
                    let wait = if uri == "never" { 3_600 } else { 1_000 };
                    tokio::time::sleep(Duration::from_millis(wait)).await;
                    Some(list)
                })
            },
            Arc::clone(&lists),
            Arc::clone(&audio),
        );
        Rig {
            starts,
            sent,
            reads,
            lists,
            audio,
            loads: 0,
        }
    }

    fn uri(name: &str) -> SpotifyUri {
        SpotifyUri::from_uri(&songs(name)[0]).unwrap()
    }

    fn in_a_list(uri: &str, instead: &str) -> LoadSpec {
        LoadSpec {
            context_uri: Some(uri.to_string()),
            ..asked(instead)
        }
    }

    impl Rig {
        fn load(&self, spec: LoadSpec) {
            self.starts.load(spec, None).unwrap();
        }

        fn sent(&self) -> Vec<PlayerCommand> {
            std::mem::take(&mut self.sent.lock().unwrap())
        }

        /// The one load that was sent, and nothing else was.
        fn sent_load(&self) -> LoadSpec {
            let mut sent = self.sent();
            assert_eq!(sent.len(), 1, "{sent:?}");
            match sent.remove(0) {
                PlayerCommand::Load(load) => load,
                other => panic!("{other:?}"),
            }
        }

        fn reads(&self) -> usize {
            *self.reads.lock().unwrap()
        }

        fn hears(&self, event: PlayerEvent) -> Word {
            judge(Some(Arc::clone(&self.starts)), &self.audio, &event)
        }

        /// The player takes a load and names its song.
        fn starts(&mut self, name: &str) -> Word {
            self.loads += 1;
            let play_request_id = self.loads;
            self.hears(PlayerEvent::PlayRequestIdChanged { play_request_id });
            self.hears(PlayerEvent::Loading {
                play_request_id,
                track_id: uri(name),
                position_ms: 0,
            })
        }

        fn plays(&self, name: &str) -> Word {
            self.hears(PlayerEvent::Playing {
                play_request_id: self.loads,
                track_id: uri(name),
                position_ms: 0,
            })
        }

        fn silent(&self) -> bool {
            self.audio.waiting_for_track()
        }
    }

    async fn pass(ms: u64) {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_song_of_a_known_list_starts_at_once() {
        let mut rig = rig("a b");
        rig.starts.read_ahead(LIST);
        pass(1_100).await;
        rig.load(asked("b"));
        let load = rig.sent_load();
        assert_eq!(load.context_uri.as_deref(), Some(LIST));
        assert_eq!(starts(&load, &songs("a b")), songs("b")[0]);
        assert_eq!(rig.starts("b"), Word::Show);
        assert!(!rig.silent(), "heard from its first sound on");
        pass(60_000).await;
        assert!(rig.sent().is_empty());
        assert_eq!(rig.reads(), 1, "no word to Spotify for it");
    }

    #[tokio::test(start_paused = true)]
    async fn a_file_of_a_playlist_starts_at_once() {
        // The playlist is known, or it is not.
        for ahead in [true, false] {
            let mut rig = rig("a file:mine b");
            if ahead {
                rig.starts.read_ahead(LIST);
                pass(1_100).await;
            }
            rig.load(asked("file:mine b"));
            let load = rig.sent_load();
            assert_eq!(load.context_uri.as_deref(), Some(LIST));
            assert_eq!(load.offset_uri, Some(songs("file:mine")[0].clone()));
            assert_eq!(rig.starts("file:mine"), Word::Show);
            assert!(!rig.silent(), "heard from its first sound on");
            assert_eq!(rig.plays("file:mine"), Word::Show);
            pass(60_000).await;
            assert!(rig.sent().is_empty(), "and it is not started again");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn files_without_a_playlist_start_at_once() {
        let mut rig = rig("");
        rig.load(LoadSpec {
            uris: songs("file:one file:two"),
            offset_index: Some(1),
            play: true,
            ..LoadSpec::default()
        });
        assert_eq!(rig.sent_load().uris, songs("file:one file:two"));
        assert_eq!(rig.starts("file:two"), Word::Show);
        assert!(!rig.silent());
        pass(60_000).await;
        assert!(rig.sent().is_empty());
        assert_eq!(rig.reads(), 0);
    }

    #[test]
    fn a_page_of_a_playlist_keeps_its_files() {
        let list = songs("file:mine a");
        let tracks = list.iter().map(|uri| ContextTrack {
            uri: Some(uri.clone()),
            ..ContextTrack::default()
        });
        let context = Context {
            pages: vec![ContextPage {
                tracks: tracks.collect(),
                ..ContextPage::default()
            }],
            ..Context::default()
        };
        assert_eq!(first_page(&context).0, list);
    }

    #[tokio::test(start_paused = true)]
    async fn a_known_list_without_the_song_is_not_even_tried() {
        let mut rig = rig("a b");
        rig.starts.read_ahead(LIST);
        pass(1_100).await;
        rig.load(asked("x b"));
        assert_eq!(rig.sent_load().uris, songs("a x b"));
        assert_eq!(rig.starts("x"), Word::Show);
        assert!(!rig.silent());
    }

    #[tokio::test(start_paused = true)]
    async fn a_song_of_an_unknown_list_starts_at_once_too() {
        let mut rig = rig("a b");
        rig.load(asked("b"));
        let load = rig.sent_load();
        assert_eq!(load.context_uri.as_deref(), Some(LIST));
        assert!(rig.silent(), "until librespot names the song");
        assert_eq!(rig.starts("b"), Word::Show);
        assert!(!rig.silent());
        assert_eq!(rig.plays("b"), Word::Show);
        pass(60_000).await;
        assert!(rig.sent().is_empty());
        assert_eq!(rig.reads(), 1, "for the next time");
        rig.load(asked("a"));
        assert_eq!(rig.sent().len(), 1);
        pass(10).await;
        assert_eq!(rig.reads(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_press_joins_the_read_on_its_way() {
        let rig = rig("a b");
        rig.starts.read_ahead(LIST);
        pass(900).await;
        rig.load(asked("x b"));
        assert_eq!(rig.sent().len(), 1, "waits for nothing");
        // Its own read would take a second.
        pass(150).await;
        assert_eq!(rig.sent_load().uris, songs("a x b"));
        assert_eq!(rig.reads(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_list_that_changed_is_read_again() {
        let rig = rig("a b");
        rig.starts.read_ahead(LIST);
        pass(1_100).await;
        rig.starts.read_ahead(LIST);
        pass(10).await;
        assert_eq!(rig.reads(), 1, "it is known");
        rig.lists.changed(LIST);
        rig.load(asked("b"));
        pass(10).await;
        assert_eq!(rig.reads(), 2);
        assert_eq!(rig.sent().len(), 1, "and nothing waits for that");
    }

    #[tokio::test(start_paused = true)]
    async fn the_list_that_plays_is_judged_by_what_librespot_has() {
        let mut rig = rig("a b");
        rig.load(asked("a"));
        rig.starts("a");
        pass(1_100).await;
        rig.sent();
        // librespot goes on with the list as it was.
        rig.lists.changed(LIST);
        rig.starts.load(asked("x b"), Some(LIST)).unwrap();
        assert_eq!(rig.sent_load().uris, songs("a x b"));
        assert_eq!(rig.reads(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn another_song_is_neither_heard_nor_shown() {
        let mut rig = rig("a b");
        rig.load(asked("x b"));
        rig.sent();
        assert_eq!(rig.starts("a"), Word::Drop);
        assert_eq!(rig.plays("a"), Word::Drop);
        assert!(rig.silent());
        let queued = PlayerCommand::AddToQueue("spotify:track:q".to_string());
        for command in [queued, PlayerCommand::Seek(5), PlayerCommand::Toggle] {
            rig.starts.send(command).unwrap();
        }
        rig.sent();
        assert!(rig.starts.waiting());

        pass(1_100).await;
        let sent = rig.sent();
        assert!(matches!(&sent[0], PlayerCommand::Load(load) if load.uris == songs("a x b")));
        // The queue outlives a load. The rest was meant for the right song.
        assert_eq!(sent[1..], [PlayerCommand::Seek(5), PlayerCommand::Toggle]);
        assert_eq!(rig.plays("a"), Word::Drop);
        assert!(rig.silent());
        assert_eq!(rig.starts("x"), Word::Show);
        assert!(!rig.silent());
        assert!(!rig.starts.pending());
        pass(60_000).await;
        assert!(rig.sent().is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_list_that_does_not_come_leaves_the_songs_that_are_known() {
        let mut rig = rig("a b");
        rig.load(in_a_list("never", "x b"));
        rig.sent();
        assert_eq!(rig.starts("a"), Word::Drop);
        pass(3_100).await;
        assert_eq!(rig.sent_load().uris, songs("x b"));
        assert_eq!(rig.starts("x"), Word::Show);
        assert!(!rig.silent());
    }

    #[tokio::test(start_paused = true)]
    async fn a_list_changed_elsewhere_is_corrected_and_forgotten() {
        let mut rig = rig("a b");
        rig.starts.read_ahead(LIST);
        pass(1_100).await;
        rig.load(asked("b"));
        rig.sent();
        assert_eq!(rig.starts("a"), Word::Drop, "b is gone by now");
        pass(1_100).await;
        let load = rig.sent_load();
        assert_eq!((load.uris, load.offset_index), (songs("a b"), Some(1)));
        assert_eq!(rig.starts("b"), Word::Show);
        assert!(!rig.silent());
        assert!(rig.lists.known(LIST).is_none());
    }

    #[tokio::test(start_paused = true)]
    async fn a_song_may_play_under_another_address() {
        let mut rig = rig("a b");
        rig.load(asked("b"));
        rig.hears(PlayerEvent::PlayRequestIdChanged { play_request_id: 1 });
        rig.loads = 1;
        let item = librespot_metadata::audio::item::AudioItem {
            track_id: uri("c"),
            uri: uri("c").to_uri(),
            files: Default::default(),
            name: "Song".into(),
            covers: vec![],
            language: vec![],
            duration_ms: 200_000,
            is_explicit: false,
            availability: Ok(()),
            alternatives: None,
            unique_fields: librespot_metadata::audio::item::UniqueFields::Episode {
                description: String::new(),
                publish_time: librespot_core::date::Date::now_utc(),
                show_name: String::new(),
            },
        };
        let changed = PlayerEvent::TrackChanged {
            audio_item: Box::new(item),
        };
        assert_eq!(rig.hears(changed), Word::Hold);
        assert_eq!(rig.plays("b"), Word::Show);
        assert!(!rig.silent());
    }

    #[tokio::test(start_paused = true)]
    async fn the_last_song_chosen_is_the_one_that_starts() {
        let mut rig = rig("a b");
        rig.load(asked("a"));
        rig.starts.send(PlayerCommand::Seek(1)).unwrap();
        rig.load(asked("b"));
        let sent = rig.sent();
        assert_eq!(sent.len(), 3, "nothing is waited for");
        // The first was on its way already.
        assert_eq!(rig.starts("a"), Word::Drop);
        assert!(rig.silent());
        pass(100).await;
        assert_eq!(rig.starts("b"), Word::Show);
        assert!(!rig.silent());
        pass(60_000).await;
        assert!(rig.sent().is_empty(), "it needed no correction");
    }

    #[tokio::test(start_paused = true)]
    async fn a_song_that_never_starts_is_given_up() {
        let mut rig = rig("a b");
        rig.load(asked("b"));
        rig.sent();
        pass(8_000).await;
        let load = rig.sent_load();
        assert_eq!((load.uris, load.offset_index), (songs("a b"), Some(1)));
        assert!(rig.starts.waiting());
        pass(3_000).await;
        assert!(!rig.starts.waiting());
        assert!(rig.sent().is_empty());
        // Whatever comes now is what there is.
        assert_eq!(rig.starts("a"), Word::Show);
        assert!(!rig.silent());
    }

    #[tokio::test(start_paused = true)]
    async fn a_start_without_a_known_song_is_not_checked() {
        let mut rig = rig("a b");
        rig.load(asked(""));
        assert_eq!(rig.sent().len(), 1);
        assert!(!rig.silent());
        assert!(!rig.starts.pending());
        assert_eq!(rig.starts("a"), Word::Show);
        assert_eq!(rig.reads(), 0);
    }

    /// The connection is lost while librespot is starting another song than
    /// the chosen one. The next session starts the chosen one.
    #[tokio::test(start_paused = true)]
    async fn a_session_lost_in_the_middle_goes_on_with_the_chosen_song() {
        let mut old = rig("a b");
        old.load(asked("x b"));
        old.starts("a");
        old.starts.send(PlayerCommand::Seek(5)).unwrap();
        old.starts.send(PlayerCommand::Toggle).unwrap();
        old.sent();
        old.starts.discard();
        pass(60_000).await;
        assert!(old.sent().is_empty(), "nothing goes to a closed session");
        assert!(old.starts.pending());

        let spec = old.starts.take().unwrap();
        assert_eq!(spec.instead, songs("x b"));
        assert_eq!((spec.position_ms, spec.play), (5, false));
        assert!(old.starts.take().is_none());
        assert!(old.silent(), "the player may still have the other song");
        // Said between the two sessions.
        let between = PlayerEvent::Playing {
            play_request_id: 1,
            track_id: uri("a"),
            position_ms: 0,
        };
        assert_eq!(judge(None, &old.audio, &between), Word::Drop);

        let mut new = session("a b", Arc::clone(&old.lists), Arc::clone(&old.audio));
        assert!(
            !new.starts.waiting(),
            "the old check holds up no pickup here"
        );
        new.load(spec);
        assert_eq!(new.sent_load().position_ms, 5);
        assert!(new.starts.waiting(), "a second pickup would start it again");
        assert_eq!(new.starts("x"), Word::Show);
        assert!(!new.starts.waiting());
        assert!(!new.silent());
    }
}
