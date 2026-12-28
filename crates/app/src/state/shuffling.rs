//! Shuffle and its three states: off, on, and Smart Shuffle where Spotify
//! offers it. Each page keeps its own, which counts from when it plays.

use super::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shuffling {
    #[default]
    Off,
    On,
    Smart,
}

impl Shuffling {
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::On => "on",
            Self::Smart => "smart",
        }
    }

    fn plain(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }

    /// What one press leads to.
    fn next(self, smart: bool) -> Self {
        match self {
            Self::Off => Self::On,
            Self::On if smart => Self::Smart,
            Self::On | Self::Smart => Self::Off,
        }
    }
}

#[derive(Default)]
pub(super) struct Shuffles {
    /// What was chosen for a page or a place, by its address.
    chosen: HashMap<String, Shuffling>,
    /// The place whose songs play. They are a plain list to the player.
    pub(super) place: Option<String>,
}

/// What a page's button shows.
pub struct ShuffleView<'a> {
    pub uri: &'a str,
    pub mode: Shuffling,
    /// Whether Smart Shuffle is one of its states.
    pub smart: bool,
}

impl State {
    fn plays_from(&self, uri: &str) -> bool {
        let place = self.shuffles.place.as_deref();
        place.or(self.player.context.as_deref()) == Some(uri)
    }

    /// How what plays is shuffled.
    pub fn shuffling(&self) -> Shuffling {
        if self.player.is_dj() {
            return Shuffling::Off;
        }
        let context = self.player.context.as_deref();
        if context.is_some_and(|uri| self.is_smart(uri)) {
            Shuffling::Smart
        } else {
            Shuffling::plain(self.player.shuffle)
        }
    }

    /// Whether a press can lead to Smart Shuffle for what plays.
    pub fn can_be_smart(&self) -> bool {
        let context = self.player.context.as_deref();
        !self.player.is_dj() && context.is_some_and(|uri| self.offers_smart(uri))
    }

    pub(super) fn shuffling_of(&self, uri: &str) -> Shuffling {
        if self.plays_from(uri) {
            return self.shuffling();
        }
        match self.shuffles.chosen.get(uri) {
            Some(Shuffling::Smart) if !self.offers_smart(uri) => Shuffling::On,
            Some(mode) => *mode,
            None => Shuffling::plain(self.player.shuffle),
        }
    }

    /// The button of the open page. DJ and shows have none.
    pub fn page_shuffle(&self) -> Option<ShuffleView<'_>> {
        let page = self.page.as_ref()?;
        (!page.is_dj() && page.kind != Kind::Show).then(|| self.shuffle_view(&page.uri))
    }

    pub fn shuffle_view<'a>(&self, uri: &'a str) -> ShuffleView<'a> {
        ShuffleView {
            uri,
            mode: self.shuffling_of(uri),
            smart: self.offers_smart(uri),
        }
    }

    /// One press of a shuffle button: the one of a page, or the player's.
    pub fn shuffle_step(&mut self, uri: Option<&str>, now: Instant) {
        let Some(uri) = uri.filter(|uri| !self.plays_from(uri)) else {
            if !self.player.is_dj() {
                let next = self.shuffling().next(self.can_be_smart());
                self.set_shuffling(next, now);
            }
            return;
        };
        let next = self.shuffling_of(uri).next(self.offers_smart(uri));
        self.shuffles.chosen.insert(uri.to_string(), next);
        if next == Shuffling::Smart {
            // Read already, so that it is there when the page is played.
            self.read_mix(uri);
        } else {
            self.forget_mix(uri);
        }
        self.shuffling_changed();
    }

    /// Plain shuffle on or off, as the system's own controls have it.
    pub fn shuffle(&mut self, on: bool, now: Instant) {
        if self.player.is_dj() || on && self.shuffling() == Shuffling::Smart {
            return;
        }
        self.set_shuffling(Shuffling::plain(on), now);
    }

    fn set_shuffling(&mut self, mode: Shuffling, now: Instant) {
        let context = self.shuffles.place.clone();
        let context = context.or_else(|| self.player.context.clone());
        if let Some(uri) = &context {
            self.shuffles.chosen.insert(uri.clone(), mode);
        }
        let on = mode != Shuffling::Off;
        self.settings.shuffle = on;
        self.dirty.settings = true;
        self.dirty.player = true;
        self.dirty.queue = true;
        self.shuffling_changed();
        if let Some(uri) = &context {
            if mode == Shuffling::Smart {
                self.turn_smart(uri, now);
                return;
            }
            self.forget_mix(uri);
            if self.end_mix(uri, on, now) {
                return;
            }
        }
        self.player.set_shuffle(on, now);
        if !on && self.leave_mixed(now) {
            self.queue_at = Some(now + QUEUE_RESTS);
        } else if self.engine_ready || self.away() || self.options.is_restarting() {
            self.engine(PlayerCommand::Shuffle(on));
            self.queue_at = Some(now + QUEUE_RESTS);
        }
    }

    /// Smart Shuffle could not be had: plain shuffle stands in.
    pub(super) fn plain_instead(&mut self, uri: &str, now: Instant) {
        self.shuffles.chosen.insert(uri.to_string(), Shuffling::On);
        if self.plays_from(uri) && !self.player.shuffle {
            self.set_shuffling(Shuffling::On, now);
        }
        self.dirty.player = true;
        self.shuffling_changed();
    }

    pub(super) fn chose_smart(&self, uri: &str) -> bool {
        self.shuffles.chosen.get(uri) == Some(&Shuffling::Smart)
    }

    /// A page or place is about to play: shuffled or not, as the button that
    /// plays it says, or else as was chosen for it.
    pub(super) fn choose_shuffle(&mut self, uri: &str, shuffle: Option<bool>, now: Instant) {
        let on = match shuffle {
            Some(on) => {
                self.shuffles
                    .chosen
                    .insert(uri.to_string(), Shuffling::plain(on));
                self.forget_mix(uri);
                self.drop_mix(uri);
                on
            }
            None if self.plays_from(uri) => return,
            None => match self.shuffles.chosen.get(uri) {
                Some(mode) => *mode != Shuffling::Off,
                None => return,
            },
        };
        self.shuffling_changed();
        if on != self.player.shuffle {
            self.player.set_shuffle(on, now);
            self.queue_held = None;
            self.settings.shuffle = on;
            self.dirty.settings = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn shuffles(state: &mut State) -> Vec<bool> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Player(PlayerCommand::Shuffle(on)) => Some(on),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn without_smart_shuffle_there_are_two_states() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_row("r0", now);
        commands(&mut state);
        assert_eq!(state.shuffling(), Shuffling::Off);
        state.shuffle_step(None, now);
        assert_eq!(state.shuffling(), Shuffling::On);
        state.shuffle_step(Some(LIST_URI), now);
        assert_eq!(state.shuffling(), Shuffling::Off, "the page's is the same");
        state.shuffle_step(None, now);
        assert_eq!(shuffles(&mut state), [true, false, true]);
    }

    #[test]
    fn a_page_that_does_not_play_keeps_its_own_until_it_does() {
        let now = Instant::now();
        let mut state = opened(now);
        state.play_uri("spotify:album:x", now);
        commands(&mut state);
        state.shuffle_step(Some(LIST_URI), now);
        assert_eq!(state.shuffling_of(LIST_URI), Shuffling::On);
        assert_eq!(state.shuffling(), Shuffling::Off);
        let sent = commands(&mut state);
        let mut sent = sent.iter();
        assert!(!sent.any(|sent| matches!(sent, Command::Player(_))));
        state.play_page(None, now);
        assert_eq!(state.shuffling(), Shuffling::On);
        assert!(state.settings.shuffle);
    }
}
