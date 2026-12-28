//! Listening together: starting a Jam, joining one, who is in it, and what
//! its guests may do. Spotify tells what happens there as it happens.

use qrcodegen::{QrCode, QrCodeEcc};
use spotium_engine::account::{Jam, Join, Person, Reason, Update};

use super::*;

const LINK: &str = "https://open.spotify.com/socialsession/";

/// What a host decides for the guests.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rule {
    QueueOnly,
    GuestVolume,
}

impl Rule {
    fn ask(self, on: bool) -> Ask {
        match self {
            Self::QueueOnly => Ask::JamQueueOnly(on),
            Self::GuestVolume => Ask::JamGuestVolume(on),
        }
    }
}

/// The invitation as a QR code.
#[derive(Debug, PartialEq, Eq)]
pub struct Code {
    pub size: i32,
    /// Dark modules in a row: where they begin, and how many.
    pub runs: Vec<(i32, i32, i32)>,
}

impl Code {
    fn new(link: &str) -> Option<Self> {
        let code = QrCode::encode_text(link, QrCodeEcc::Medium).ok()?;
        let size = code.size();
        let mut runs: Vec<(i32, i32, i32)> = Vec::new();
        for y in 0..size {
            for x in (0..size).filter(|&x| code.get_module(x, y)) {
                match runs.last_mut() {
                    Some((from, row, wide)) if *row == y && *from + *wide == x => *wide += 1,
                    _ => runs.push((x, y, 1)),
                }
            }
        }
        Some(Self { size, runs })
    }
}

#[derive(Default)]
pub(super) struct Listening {
    allowed: Option<bool>,
    jam: Option<Jam>,
    code: Option<Code>,
    /// On the way into one, as its host or not.
    entering: Option<(u64, bool)>,
    leaving: Option<Jam>,
    /// The one that was left: late news of it is no news.
    left: Option<String>,
    removed: HashSet<String>,
    queue_only: Switch,
    guest_volume: Switch,
}

impl Listening {
    fn rule(&mut self, rule: Rule) -> (&mut Switch, Option<&mut Option<bool>>) {
        let jam = self.jam.as_mut();
        match rule {
            Rule::QueueOnly => (&mut self.queue_only, jam.map(|jam| &mut jam.queue_only)),
            Rule::GuestVolume => (&mut self.guest_volume, jam.map(|jam| &mut jam.guest_volume)),
        }
    }

    fn clear(&mut self) {
        self.jam = None;
        self.code = None;
        self.removed.clear();
        self.queue_only = Switch::default();
        self.guest_volume = Switch::default();
    }
}

pub struct JamView<'a> {
    pub host: bool,
    pub pending: bool,
    /// None while on the way into it.
    pub jam: Option<&'a Jam>,
    pub link: Option<String>,
    pub code: Option<&'a Code>,
    pub here: bool,
}

fn link(jam: &Jam) -> Option<String> {
    jam.token.as_ref().map(|token| format!("{LINK}{token}"))
}

impl State {
    pub fn can_jam(&self) -> Option<bool> {
        self.account.jam.allowed
    }

    pub fn jam(&self) -> Option<JamView<'_>> {
        let listening = &self.account.jam;
        let Some(jam) = &listening.jam else {
            let (_, host) = listening.entering?;
            return Some(JamView {
                host,
                pending: true,
                jam: None,
                link: None,
                code: None,
                here: host && !self.away(),
            });
        };
        Some(JamView {
            host: jam.host,
            pending: false,
            jam: Some(jam),
            link: link(jam),
            code: listening.code.as_ref(),
            here: match &jam.device {
                Some(device) => self.is_here(device),
                None => jam.host && !self.away(),
            },
        })
    }

    pub fn jam_start(&mut self) {
        self.enter_jam(Ask::JamStart, true);
    }

    pub fn jam_join(&mut self, link: &str) {
        match Join::from_link(link) {
            Some(join) => self.enter_jam(Ask::JamJoin(join), false),
            None => self.say("That is not an invitation to a Jam", true),
        }
    }

    fn enter_jam(&mut self, ask: Ask, host: bool) {
        let listening = &self.account.jam;
        if listening.allowed != Some(true) || listening.entering.is_some() {
            return;
        }
        if listening.jam.is_some() {
            self.say("Leave your Jam first", true);
            return;
        }
        self.account.jam.entering = Some((self.ask(ask), host));
        self.redraw(Key::Jam);
    }

    pub(super) fn jam_entered(&mut self, id: u64, result: Result<Answer, Problem>, now: Instant) {
        let Some((_, host)) = self
            .account
            .jam
            .entering
            .take_if(|entering| entering.0 == id)
        else {
            return;
        };
        match result {
            Ok(Answer::Jam { jam: Some(jam), .. }) => {
                // The listener is back in one they had left.
                self.account.jam.left = None;
                self.adopt_jam(jam, now);
            }
            result => {
                let words = if host {
                    "The Jam could not be started"
                } else {
                    "The Jam could not be joined"
                };
                self.refused(&result.err().unwrap_or_default(), words);
            }
        }
        self.redraw(Key::Jam);
    }

    pub(super) fn jam_read(&mut self, result: Result<Answer, Problem>, now: Instant) {
        let Ok(Answer::Jam { allowed, jam }) = result else {
            return;
        };
        self.account.jam.allowed = Some(allowed);
        self.redraw(Key::Account);
        if self.account.jam.entering.is_some() || self.account.jam.leaving.is_some() {
            return;
        }
        match jam {
            Some(jam) => self.adopt_jam(jam, now),
            None => {
                self.account.jam.clear();
                self.redraw(Key::Jam);
            }
        }
    }

    fn adopt_jam(&mut self, mut jam: Jam, now: Instant) {
        let listening = &mut self.account.jam;
        if listening.left.as_ref() == Some(&jam.id) {
            return;
        }
        let known = listening.jam.as_ref().filter(|known| known.id == jam.id);
        if known.is_some_and(|known| known.at_ms > jam.at_ms) {
            return;
        }
        if known.is_none() {
            listening.clear();
        }
        let gone = &mut listening.removed;
        gone.retain(|id| jam.people.iter().any(|person| person.id == *id));
        jam.people.retain(|person| !gone.contains(&person.id));
        let switches = [
            (&mut listening.queue_only, &mut jam.queue_only),
            (&mut listening.guest_volume, &mut jam.guest_volume),
        ];
        for (switch, read) in switches {
            *read = read.map(|read| switch.over(read, now));
        }
        let invitation = link(&jam);
        if listening.code.is_none() || listening.jam.as_ref().and_then(link) != invitation {
            listening.code = invitation.as_deref().and_then(Code::new);
        }
        listening.jam = Some(jam);
        self.redraw(Key::Jam);
    }

    pub(super) fn jam_changed(&mut self, update: Update, now: Instant) {
        if let Some(jam) = update.jam {
            self.adopt_jam(jam, now);
            return;
        }
        if self.account.jam.jam.is_none() {
            return;
        }
        self.account.jam.clear();
        self.redraw(Key::Jam);
        match update.reason {
            Reason::Ended => self.say("The Jam has ended", false),
            Reason::Removed => self.say("You were removed from the Jam", false),
            Reason::Other => {}
        }
    }

    pub fn jam_leave(&mut self) {
        let Some(jam) = self.account.jam.jam.clone() else {
            return;
        };
        self.account.jam.clear();
        self.account.jam.left = Some(jam.id.clone());
        self.ask(Ask::JamLeave {
            id: jam.id.clone(),
            host: jam.host,
        });
        self.account.jam.leaving = Some(jam);
        self.redraw(Key::Jam);
    }

    pub(super) fn jam_left(&mut self, result: Result<Answer, Problem>, now: Instant) {
        let Some(jam) = self.account.jam.leaving.take() else {
            return;
        };
        let Err(problem) = result else { return };
        self.account.jam.left = None;
        self.refused(&problem, "The Jam could not be left");
        // Another one may have begun since.
        if self.account.jam.jam.is_none() && self.account.jam.entering.is_none() {
            self.adopt_jam(jam, now);
        }
    }

    pub fn jam_remove(&mut self, person: &str) {
        let listening = &mut self.account.jam;
        let Some(jam) = listening.jam.as_mut().filter(|jam| jam.can_remove) else {
            return;
        };
        let may_go = |guest: &Person| guest.id == person && !guest.me && !guest.host;
        let Some(at) = jam.people.iter().position(may_go) else {
            return;
        };
        jam.people.remove(at);
        let id = jam.id.clone();
        listening.removed.insert(person.to_string());
        self.ask(Ask::JamRemove {
            id,
            person: person.to_string(),
        });
        self.redraw(Key::Jam);
    }

    pub(super) fn jam_person_removed(&mut self, person: &str, result: Result<Answer, Problem>) {
        if let Err(problem) = result
            && self.account.jam.removed.remove(person)
        {
            self.refused(&problem, "They could not be removed");
            self.ask(Ask::Jam);
        }
    }

    pub fn jam_queue_only(&mut self, on: bool) {
        self.jam_rule(Rule::QueueOnly, on);
    }

    pub fn jam_guest_volume(&mut self, on: bool) {
        self.jam_rule(Rule::GuestVolume, on);
    }

    fn jam_rule(&mut self, rule: Rule, on: bool) {
        let listening = &mut self.account.jam;
        if !listening.jam.as_ref().is_some_and(|jam| jam.host) {
            return;
        }
        let (switch, shown) = listening.rule(rule);
        let Some(Some(shown)) = shown.map(Option::as_mut) else {
            return;
        };
        if *shown == on {
            return;
        }
        *shown = on;
        if switch.press(on) {
            self.ask(rule.ask(on));
        }
        self.redraw(Key::Jam);
    }

    pub(super) fn jam_switched(
        &mut self,
        rule: Rule,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let (switch, shown) = self.account.jam.rule(rule);
        // The Jam it was for is over.
        if switch.sent.is_none() {
            return;
        }
        match switch.answered(result.is_ok(), now) {
            After::Settled => {}
            After::Send(on) => {
                self.ask(rule.ask(on));
            }
            After::Undone => {
                if let Some(shown) = shown {
                    *shown = Some(switch.on);
                }
                if let Err(problem) = result {
                    self.refused(&problem, "The Jam could not be changed");
                }
                self.redraw(Key::Jam);
            }
        }
    }

    pub fn jam_copy(&mut self) {
        if let Some(link) = self.account.jam.jam.as_ref().and_then(link) {
            self.out.push(Out::Copy(link));
            self.say("Link copied", false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn jam(host: bool, people: &[&str], at_ms: u64) -> Jam {
        Jam {
            id: "jam".to_string(),
            at_ms,
            token: Some("abc123".to_string()),
            host,
            people: people
                .iter()
                .map(|id| Person {
                    id: id.to_string(),
                    me: *id == "me",
                    host: (*id == "me") == host,
                    ..Person::default()
                })
                .collect(),
            queue_only: Some(false),
            guest_volume: Some(false),
            can_remove: host,
            ..Jam::default()
        }
    }

    fn found(jam: Option<Jam>) -> Result<Answer, Problem> {
        Ok(Answer::Jam { allowed: true, jam })
    }

    fn allowed(now: Instant) -> State {
        let mut state = opened(now);
        let id = state.ask(Ask::Jam);
        answer(&mut state, id, found(None), now);
        asked(&mut state);
        state
    }

    fn hosting(now: Instant) -> State {
        let mut state = allowed(now);
        state.jam_start();
        let id = asked(&mut state)[0].0;
        answer(
            &mut state,
            id,
            found(Some(jam(true, &["me", "you"], 5))),
            now,
        );
        state
    }

    fn news(state: &mut State, jam: Option<Jam>, reason: Reason, now: Instant) {
        let update = Update { jam, reason };
        state.event(Event::AccountPush(Push::Jam(update)), now);
    }

    fn people(state: &State) -> usize {
        state.jam().unwrap().jam.unwrap().people.len()
    }

    #[test]
    fn a_jam_starts_at_once_and_is_filled_in() {
        let now = Instant::now();
        let mut state = opened(now);
        state.jam_start();
        assert!(asked(&mut state).is_empty(), "not known to be allowed");
        let mut state = allowed(now);
        state.jam_start();
        assert!(state.jam().unwrap().pending);
        state.jam_start();
        let out = asked(&mut state);
        assert_eq!(out.len(), 1);
        answer(
            &mut state,
            out[0].0,
            found(Some(jam(true, &["me"], 5))),
            now,
        );
        let shown = state.jam().unwrap();
        assert!(!shown.pending && shown.here);
        assert_eq!(
            shown.link.as_deref(),
            Some("https://open.spotify.com/socialsession/abc123")
        );
        let code = shown.code.unwrap();
        // The corner every QR code has: 7 dark, a gap, more.
        assert_eq!(code.runs[0], (0, 0, 7));
        assert!(code.runs.iter().all(|(x, _, wide)| x + wide <= code.size));
    }

    #[test]
    fn a_jam_that_does_not_begin_goes_away_again() {
        let now = Instant::now();
        let mut state = allowed(now);
        state.jam_join("https://example.com/socialsession/abc");
        assert!(asked(&mut state).is_empty());
        state.jam_join("https://open.spotify.com/socialsession/abc?si=1");
        let id = asked(&mut state)[0].0;
        assert!(!state.jam().unwrap().host);
        answer(&mut state, id, Err(problem()), now);
        assert!(state.jam().is_none());
        assert!(failed(&state));
        assert!(asked(&mut state).is_empty(), "it is not sent again");
    }

    #[test]
    fn older_news_is_none_and_an_end_is_told() {
        let now = Instant::now();
        let mut state = hosting(now);
        news(&mut state, Some(jam(true, &["me"], 4)), Reason::Other, now);
        assert_eq!(people(&state), 2);
        let more = jam(true, &["me", "you", "they"], 6);
        news(&mut state, Some(more), Reason::Other, now);
        assert_eq!(people(&state), 3);
        news(&mut state, None, Reason::Ended, now);
        assert!(state.jam().is_none());
        assert_eq!(state.notice.as_ref().unwrap().text, "The Jam has ended");
    }

    #[test]
    fn leaving_hides_it_at_once_and_a_refusal_brings_it_back() {
        let now = Instant::now();
        let mut state = hosting(now);
        state.jam_leave();
        assert!(state.jam().is_none());
        news(&mut state, Some(jam(true, &["me"], 9)), Reason::Other, now);
        assert!(state.jam().is_none(), "late news");
        let out = asked(&mut state);
        assert!(matches!(out[0].1, Ask::JamLeave { host: true, .. }));
        answer(&mut state, out[0].0, Err(problem()), now);
        assert_eq!(people(&state), 2);
        state.jam_leave();
        let id = asked(&mut state)[0].0;
        answer(&mut state, id, Ok(Answer::Done), now);
        let told = state.notice.as_ref().unwrap().id;
        news(&mut state, None, Reason::Ended, now);
        assert_eq!(state.notice.as_ref().unwrap().id, told);
    }

    #[test]
    fn a_guest_goes_at_once_and_stays_gone_until_refused() {
        let now = Instant::now();
        let mut state = hosting(now);
        state.jam_remove("me");
        assert!(asked(&mut state).is_empty());
        state.jam_remove("you");
        assert_eq!(people(&state), 1);
        let late = jam(true, &["me", "you"], 6);
        news(&mut state, Some(late.clone()), Reason::Other, now);
        assert_eq!(people(&state), 1);
        let id = asked(&mut state)[0].0;
        answer(&mut state, id, Err(problem()), now);
        let read = asked(&mut state);
        assert!(matches!(read[0].1, Ask::Jam));
        answer(&mut state, read[0].0, found(Some(late)), now);
        assert_eq!(people(&state), 2);
    }

    #[test]
    fn the_hosts_rules_change_at_once() {
        let now = Instant::now();
        let rule = |state: &State| state.jam().unwrap().jam.unwrap().queue_only;
        let mut state = hosting(now);
        state.jam_queue_only(true);
        assert_eq!(rule(&state), Some(true));
        news(&mut state, Some(jam(true, &["me"], 6)), Reason::Other, now);
        assert_eq!(rule(&state), Some(true));
        let out = asked(&mut state);
        assert!(matches!(out.as_slice(), [(_, Ask::JamQueueOnly(true))]));
        answer(&mut state, out[0].0, Err(problem()), now);
        assert_eq!(rule(&state), Some(false));
        assert!(failed(&state));
    }

    #[test]
    fn a_guest_has_no_rules_to_change() {
        let now = Instant::now();
        let mut state = allowed(now);
        news(&mut state, Some(jam(false, &["me"], 1)), Reason::Other, now);
        assert!(!state.jam().unwrap().here);
        state.jam_queue_only(true);
        state.jam_remove("you");
        assert!(asked(&mut state).is_empty());
    }
}
