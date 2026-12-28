//! What the listener does with their account, as `docs/bridge/account.md`
//! has it. Each press shows at once and goes to Spotify once; when that
//! fails, the old state comes back with a notice.

mod blend;
mod files;
mod folders;
mod jam;
mod marks;
mod podcasts;
mod prompted;
mod sharing;
mod smart;
mod suggested;

use std::time::{Duration, Instant};

use spotium_engine::account::{Answer, Ask, Problem, Push, Set};

use super::*;

pub(in crate::state) use files::ONLY_HERE;
pub use files::{FilesView, ImportView, PeopleView, PickedView, Wanted};
pub use folders::Move;
pub use podcasts::Said;

/// So long an answer that knows nothing of a change counts as late.
const CATCHES_UP: Duration = Duration::from_secs(30);

/// What the interface is given, one shared value each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    Account,
    Suggested,
    Shuffling,
    Mixed,
    Sharing,
    Jam,
    Blend,
    Rating,
    Comments,
    Prompted,
    Heard,
    Local,
}

impl Key {
    pub const ALL: [Self; 12] = [
        Self::Account,
        Self::Suggested,
        Self::Shuffling,
        Self::Mixed,
        Self::Sharing,
        Self::Jam,
        Self::Blend,
        Self::Rating,
        Self::Comments,
        Self::Prompted,
        Self::Heard,
        Self::Local,
    ];
    /// What is about the open page.
    const OF_PAGE: [Self; 5] = [
        Self::Suggested,
        Self::Shuffling,
        Self::Sharing,
        Self::Rating,
        Self::Prompted,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Account => "account",
            Self::Suggested => "suggested",
            Self::Shuffling => "shuffling",
            Self::Mixed => "mixed",
            Self::Sharing => "sharing",
            Self::Jam => "jam",
            Self::Blend => "blend",
            Self::Rating => "rating",
            Self::Comments => "comments",
            Self::Prompted => "prompted",
            Self::Heard => "heard",
            Self::Local => "local",
        }
    }
}

#[derive(Default)]
pub struct Account {
    /// What Spotify was asked and has not answered.
    asked: HashMap<u64, Ask>,
    /// The page that was looked at last, and whether it is the listener's.
    seen: Option<(String, bool)>,
    marks: marks::Marks,
    folders: folders::Folders,
    suggested: suggested::Suggested,
    jam: jam::Listening,
    smart: smart::Smart,
    sharing: sharing::Sharing,
    blend: blend::Blend,
    podcasts: podcasts::Podcasts,
    prompted: prompted::Prompted,
    pub(super) files: files::Files,
}

/// Something that is on or off, whose presses go out one at a time.
#[derive(Clone, Copy, Debug, Default)]
struct Switch {
    on: bool,
    sent: Option<bool>,
    until: Option<Instant>,
}

/// What an answer about a switch leads to.
#[derive(Debug, PartialEq, Eq)]
enum After {
    /// The listener pressed again meanwhile.
    Send(bool),
    Settled,
    Undone,
}

impl Switch {
    /// Whether to tell Spotify now. With a press on its way, this one waits.
    fn press(&mut self, on: bool) -> bool {
        self.on = on;
        if self.sent.is_some() {
            return false;
        }
        self.sent = Some(on);
        true
    }

    fn answered(&mut self, worked: bool, now: Instant) -> After {
        let sent = self.sent.take().unwrap_or(self.on);
        match (worked, sent == self.on) {
            (true, false) => {
                self.sent = Some(self.on);
                After::Send(self.on)
            }
            (false, true) => {
                self.on = !sent;
                self.until = None;
                After::Undone
            }
            // Refused, but by then the listener wanted it so.
            (true, true) | (false, false) => {
                self.until = Some(now + CATCHES_UP);
                After::Settled
            }
        }
    }

    /// What to show, given what Spotify just said.
    fn over(&mut self, read: bool, now: Instant) -> bool {
        if self.sent.is_some() || (self.until.is_some_and(|until| now < until) && read != self.on) {
            return self.on;
        }
        self.until = None;
        self.on = read;
        read
    }

    fn live(&self, now: Instant) -> bool {
        self.sent.is_some() || self.until.is_some_and(|until| now < until)
    }
}

impl State {
    pub(in crate::state) fn redraw(&mut self, key: Key) {
        self.dirty.account.insert(key);
    }

    /// Asks Spotify, once. The number is the answer's.
    fn ask(&mut self, ask: Ask) -> u64 {
        let id = self.next_generation();
        self.account.asked.insert(id, ask.clone());
        self.command(Command::Account { id, ask });
        id
    }

    /// Whether Spotify still owes the answer to this.
    fn is_asked(&self, ask: &Ask) -> bool {
        self.account.asked.values().any(|asked| asked == ask)
    }

    /// Spotify's own words when it wrote some for the listener, else ours.
    fn refused(&mut self, problem: &Problem, words: &str) {
        let text = problem.said.clone().unwrap_or_else(|| words.to_string());
        self.say(text, true);
    }

    /// The engine is there: only its session can ask these.
    pub(super) fn account_ready(&mut self) {
        self.ask(Ask::Listen);
        for set in Set::ALL {
            self.ask(Ask::Marks(set));
        }
        self.ask(Ask::Jam);
        self.ask(Ask::Ideas);
        self.ask(Ask::Allowance);
        self.dirty.account.extend(Key::ALL);
        self.account.seen = None;
        self.page_seen();
        self.context_seen();
    }

    /// Another page is open, or whose it is became known: asks what can be
    /// done there.
    pub(super) fn page_seen(&mut self) {
        let seen = self
            .page
            .as_ref()
            .map(|page| (page.uri.clone(), self.is_mine(page)));
        if !self.engine_ready || self.account.seen == seen {
            return;
        }
        self.account.seen.clone_from(&seen);
        self.dirty.account.extend(Key::OF_PAGE);
        self.account.suggested.page_left();
        let Some((uri, mine)) = seen else { return };
        self.ask_smart_shuffle(&uri);
        self.ask_rating(&uri);
        if mine {
            self.ask_prompt(&uri);
        }
    }

    /// What plays has a shuffle button too, wherever the listener is.
    pub(super) fn context_seen(&mut self) {
        if let Some(uri) = self.player.context.clone() {
            self.ask_smart_shuffle(&uri);
        }
    }

    pub(super) fn account_answered(
        &mut self,
        id: u64,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let Some(ask) = self.account.asked.remove(&id) else {
            return;
        };
        if let Err(problem) = &result {
            log::info!("account: {problem}");
        }
        match ask {
            Ask::Listen => {}
            Ask::Marks(set) => self.marks_arrived(id, set, result, now),
            Ask::Mark { set, uri, .. } => self.marked(set, uri, result, now),
            Ask::Folder(_) => self.folder_changed(result, now),
            Ask::Suggested { playlist, .. } => self.suggested_arrived(id, &playlist, result),
            Ask::Jam => self.jam_read(result, now),
            Ask::JamStart | Ask::JamJoin(_) => self.jam_entered(id, result, now),
            Ask::JamLeave { .. } => self.jam_left(result, now),
            Ask::JamRemove { person, .. } => self.jam_person_removed(&person, result),
            Ask::JamQueueOnly(_) => self.jam_switched(jam::Rule::QueueOnly, result, now),
            Ask::JamGuestVolume(_) => self.jam_switched(jam::Rule::GuestVolume, result, now),
            Ask::SmartShuffle(uri) => self.smart_shuffle_offered(uri, result),
            Ask::Enhanced(_) => self.mix_arrived(id, result, now),
            Ask::Invite(uri) => self.invitation_made(uri, result, now),
            Ask::AcceptInvite { .. } => self.playlist_joined(result, now),
            ask @ (Ask::BlendInvite | Ask::BlendLook(_) | Ask::BlendJoin(_)) => {
                self.blend_answered(ask, result, now);
            }
            Ask::Rating(show) => self.rating_arrived(show, result, now),
            Ask::Rate { show, .. } => self.rated(&show, result, now),
            Ask::Comments { page, .. } => self.comments_arrived(id, page.is_some(), result),
            Ask::Replies(comment) => self.replies_arrived(&comment, result),
            Ask::Comment { .. } => self.comment_sent(id, None, result),
            Ask::Reply { comment, .. } => self.comment_sent(id, Some(comment), result),
            Ask::DeleteComment(uri) | Ask::DeleteReply(uri) => self.comment_deleted(&uri, result),
            Ask::Ideas => self.ideas_arrived(result),
            Ask::Prompt(uri) => self.prompt_arrived(uri, result),
            Ask::MakePlaylist { .. } => self.playlist_made(result, now),
            Ask::EditPrompt { playlist, .. } | Ask::RefreshPrompt(playlist) => {
                self.prompt_answered(&playlist, result, now);
            }
            Ask::Allowance => self.allowance_read(result),
            Ask::Files => self.imported_read(result, now),
            Ask::Import(upload) => self.import_answered(&upload, result, now),
            Ask::Readiness(uri) => self.readiness_read(&uri, result, now),
            Ask::RemoveFile(uri) => self.file_removed(&uri, result, now),
            Ask::ShareFile(uri) => self.file_shared(uri, result, now),
            Ask::Members(uri) => self.members_read(&uri, result),
            Ask::TakeBack { file, person } => self.taken_back(&file, &person, result),
        }
    }

    pub(super) fn account_pushed(&mut self, push: Push, now: Instant) {
        match push {
            Push::Pins => {
                self.ask(Ask::Marks(Set::Pins));
            }
            Push::Jam(update) => self.jam_changed(update, now),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub use super::super::tests::*;

    /// What was asked of Spotify since the last look, with its numbers.
    pub fn asked(state: &mut State) -> Vec<(u64, Ask)> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::Account { id, ask } => Some((id, ask)),
                _ => None,
            })
            .collect()
    }

    pub fn answer(state: &mut State, id: u64, result: Result<Answer, Problem>, now: Instant) {
        state.event(Event::Account { id, result }, now);
    }

    pub fn problem() -> Problem {
        Problem {
            text: "refused".to_string(),
            ..Problem::default()
        }
    }

    pub fn failed(state: &State) -> bool {
        state.notice.as_ref().is_some_and(|notice| notice.error)
    }

    /// [`opened`], with the playlist the listener's own.
    pub fn mine(now: Instant) -> State {
        let mut state = opened(now);
        state.event(
            Event::Api(Box::new(ApiResponse::Me(Ok(User {
                id: "me".to_string(),
                ..User::default()
            })))),
            now,
        );
        state.page.as_mut().unwrap().owner_id = Some("me".to_string());
        state.page_seen();
        commands(&mut state);
        state.dirty = Dirty::default();
        state
    }

    #[test]
    fn an_engine_that_is_there_asks_for_everything_once() {
        let now = Instant::now();
        let mut state = connected(now);
        assert!(asked(&mut state).is_empty());
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        let first = asked(&mut state);
        assert_eq!(
            first.iter().map(|(_, ask)| ask).collect::<Vec<_>>(),
            [
                &Ask::Listen,
                &Ask::Marks(Set::Pins),
                &Ask::Marks(Set::HiddenArtists),
                &Ask::Marks(Set::LeftOut),
                &Ask::Marks(Set::Finished),
                &Ask::Jam,
                &Ask::Ideas,
                &Ask::Allowance,
            ]
        );
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        assert!(asked(&mut state).is_empty());
    }

    #[test]
    fn answers_for_an_account_that_left_are_dropped() {
        let now = Instant::now();
        let mut state = connected(now);
        state.event(Event::Local(Box::new(engine(None, 0))), now);
        let first = asked(&mut state);
        state.sign_out();
        let pins = Answer::Marks(vec!["spotify:album:x".to_string()]);
        answer(&mut state, first[1].0, Ok(pins), now);
        assert_eq!(state.marked_uris(Set::Pins), None);
    }

    #[test]
    fn a_switch_sends_one_press_at_a_time() {
        let now = Instant::now();
        let mut switch = Switch::default();
        assert!(switch.press(true));
        assert!(!switch.press(false));
        assert_eq!(switch.answered(true, now), After::Send(false));
        assert_eq!(switch.answered(true, now), After::Settled);
        // What was read before that does not count, what is read later does.
        assert!(!switch.over(true, now));
        assert!(switch.over(true, now + CATCHES_UP));
        assert!(switch.press(false));
        assert_eq!(switch.answered(false, now), After::Undone);
        assert!(switch.on);
    }
}
