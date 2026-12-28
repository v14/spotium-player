//! Shuffling so that songs heard lately come late: an order of our own,
//! which the player gets as a plain list.

use std::collections::HashSet;

use rand::seq::{IndexedRandom, SliceRandom};

use super::*;

/// The fewest songs an order is worth making for.
const FEW: usize = 3;

/// The songs `lately` names, up to half of them all, are the last ones.
fn mix(mut songs: Vec<Song>, lately: &[&str], rng: &mut impl rand::Rng) -> Vec<Song> {
    let here: HashSet<&str> = songs.iter().map(|song| song.uri.as_str()).collect();
    let mut seen = HashSet::new();
    let late: HashSet<String> = lately
        .iter()
        .filter(|uri| here.contains(**uri) && seen.insert(**uri))
        .take(songs.len() / 2)
        .map(|uri| uri.to_string())
        .collect();
    songs.shuffle(rng);
    let (last, mut first): (Vec<Song>, Vec<Song>) =
        songs.into_iter().partition(|song| late.contains(&song.uri));
    first.extend(last);
    first
}

impl State {
    /// What was heard lately, the newest first.
    fn lately(&self) -> Vec<&str> {
        let plays = self.history.plays().iter();
        plays.map(|play| play.track.uri.as_str()).collect()
    }

    /// Where a page starts when no song of it was chosen.
    pub(super) fn first_of(&self, playable: &[usize]) -> Option<usize> {
        if !self.player.shuffle {
            return playable.first().copied();
        }
        let mut rng = rand::rng();
        if self.settings.fewer_repeats
            && let Some(page) = &self.page
        {
            let songs = |at: &usize| page.song(*at);
            let all: HashSet<&str> = playable
                .iter()
                .filter_map(songs)
                .map(|song| song.uri.as_str())
                .collect();
            let mut late = self.lately();
            late.retain(|uri| all.contains(uri));
            let mut seen = HashSet::new();
            late.retain(|uri| seen.insert(*uri));
            late.truncate(all.len() / 2);
            let fresh: Vec<usize> = playable
                .iter()
                .copied()
                .filter(|at| songs(at).is_some_and(|song| !late.contains(&song.uri.as_str())))
                .collect();
            if let Some(at) = fresh.choose(&mut rng) {
                return Some(*at);
            }
        }
        playable.choose(&mut rng).copied()
    }

    /// The open page from `position` in an order of our own, when the
    /// listener wants fewer repeats and the page is one that can be given to
    /// the player as a list.
    pub(super) fn mixed_from(&self, position: usize) -> Option<Vec<Song>> {
        let page = self.page.as_ref()?;
        let known = page.uri == LIKED || matches!(uri_kind(&page.uri), Some("playlist" | "album"));
        if !self.settings.fewer_repeats
            || !self.player.shuffle
            || self.away()
            || !page.whole()
            || !known
        {
            return None;
        }
        let chosen = page.song(position)?.clone();
        let rest: Vec<Song> = page
            .view()
            .into_iter()
            .filter(|at| *at != position)
            .filter_map(|at| page.song(at))
            .filter(|song| self.plays_in(page, song) && !self.is_hidden(song))
            .cloned()
            .collect();
        if rest.len() + 1 < FEW || rest.len() >= LIST {
            return None;
        }
        let mut order = vec![chosen];
        order.extend(mix(rest, &self.lately(), &mut rand::rng()));
        Some(order)
    }

    pub(super) fn play_mixed(&mut self, position: usize, order: Vec<Song>, now: Instant) {
        let context = self.page.as_ref().map(|page| page.uri.clone());
        let uris: Vec<String> = order.iter().map(|song| song.uri.clone()).collect();
        let mut order = order.into_iter();
        let Some(first) = order.next() else { return };
        let upcoming = order.take(UPCOMING).collect();
        self.player
            .play(first, context, Some(position), upcoming, now);
        let load = LoadSpec {
            uris: uris.clone(),
            offset_index: Some(0),
            play: true,
            shuffle: Some(false),
            repeat: Some(self.player.repeat),
            ..LoadSpec::default()
        };
        self.load(load, false);
        self.mixed = Some(uris);
        self.started(now);
    }

    /// Shuffling ends: the page plays on in its own order.
    pub(super) fn leave_mixed(&mut self, now: Instant) -> bool {
        if self.mixed.take().is_none() || self.away() {
            return false;
        }
        self.plain_list = false;
        let Some(load) = self.playing_now(now) else {
            return false;
        };
        if self.player.playing {
            self.player.resume(now);
        }
        self.load(load, false);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn named(count: usize) -> Vec<Song> {
        (0..count)
            .map(|at| Song {
                uri: format!("spotify:track:{at}"),
                ..Song::default()
            })
            .collect()
    }

    #[test]
    fn songs_heard_lately_come_last_and_none_is_lost() {
        let lately = ["spotify:track:3", "spotify:track:3", "spotify:track:7"];
        let order = mix(named(10), &lately, &mut rand::rng());
        let uris: HashSet<&str> = order.iter().map(|song| song.uri.as_str()).collect();
        assert_eq!(uris.len(), 10);
        let last: HashSet<&str> = order[8..].iter().map(|song| song.uri.as_str()).collect();
        assert_eq!(last, HashSet::from(["spotify:track:3", "spotify:track:7"]));
    }

    #[test]
    fn at_most_half_of_the_songs_are_put_off() {
        let all: Vec<String> = (0..10).map(|at| format!("spotify:track:{at}")).collect();
        let lately: Vec<&str> = all.iter().map(String::as_str).collect();
        let order = mix(named(10), &lately, &mut rand::rng());
        // The five heard longest ago come first.
        let first: HashSet<&str> = order[..5].iter().map(|song| song.uri.as_str()).collect();
        assert_eq!(first, lately[5..].iter().copied().collect());
    }

    #[test]
    fn a_shuffled_page_goes_to_the_player_in_our_order() {
        let now = Instant::now();
        let mut state = opened(now);
        state.settings.fewer_repeats = true;
        state.play_page(Some(true), now);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.uris.len(), 4);
        assert_eq!((load.context_uri, load.shuffle), (None, Some(false)));
        assert_eq!(state.player.queue.len(), 3);
        assert_eq!(state.player.queue[0].song.uri, load.uris[1]);
        // The engine knows of no shuffle, but the listener's is on.
        let name = load.uris[0].rsplit(':').next().unwrap().to_string();
        let later = now + Duration::from_secs(10);
        state.event(Event::Local(Box::new(engine(Some(&name), 1))), later);
        assert!(state.player.shuffle);

        // Off again: the page goes on from this song in its own order.
        state.shuffle(false, later);
        let load = loads(&mut state).remove(0);
        assert_eq!(load.context_uri.as_deref(), Some(LIST_URI));
        assert_eq!(load.shuffle, Some(false));
        assert_eq!(load.offset_uri, state.player.song.map(|song| song.uri));
    }
}
