//! The stars of a show and the comments under an episode. What is posted is
//! what the listener wrote, on their press, once.

use spotium_engine::account::{Comment, Comments, Rating, Standing};

use super::*;

/// The longest comment Spotify takes.
const LONGEST: usize = 500;
/// A comment that Spotify has not numbered yet.
const LOCAL: &str = "local:";

struct Stars {
    rating: Rating,
    sent: Option<u8>,
    /// What to go back to when that is refused.
    before: Option<u8>,
    until: Option<Instant>,
}

#[derive(Default)]
struct Talk {
    episode: String,
    asked: Option<u64>,
    read: bool,
    comments: Comments,
    answers: HashMap<String, Vec<Comment>>,
    sending: Option<Sending>,
    deleted: HashMap<String, Deleted>,
    written: u64,
}

struct Sending {
    id: u64,
    comment: String,
}

struct Deleted {
    comment: Comment,
    under: Option<String>,
    at: usize,
}

#[derive(Default)]
pub(super) struct Podcasts {
    /// What each show that was asked about has.
    ratings: HashMap<String, Option<Stars>>,
    talk: Option<Talk>,
}

pub struct RatingView<'a> {
    pub uri: &'a str,
    pub rating: &'a Rating,
    pub pending: bool,
}

pub struct TalkView<'a> {
    pub episode: &'a str,
    pub loading: bool,
    pub total: u64,
    pub items: Vec<Said<'a>>,
    pub more: bool,
    pub can_comment: bool,
    pub can_reply: bool,
    pub sending: bool,
}

pub struct Said<'a> {
    pub comment: &'a Comment,
    pub mine: bool,
    /// On its way to Spotify.
    pub pending: bool,
    pub answers: Option<Vec<Said<'a>>>,
}

impl Talk {
    fn list(&mut self, under: Option<&str>) -> Option<&mut Vec<Comment>> {
        match under {
            Some(comment) => self.answers.get_mut(comment),
            None => Some(&mut self.comments.items),
        }
    }

    fn comment(&mut self, id: &str) -> Option<&mut Comment> {
        self.comments.items.iter_mut().find(|item| item.uri == id)
    }

    /// Where a comment is: under which one, and its place there.
    fn place(&self, id: &str) -> Option<(Option<String>, usize)> {
        let at = |list: &[Comment]| list.iter().position(|item| item.uri == id);
        if let Some(at) = at(&self.comments.items) {
            return Some((None, at));
        }
        self.answers
            .iter()
            .find_map(|(under, list)| Some((Some(under.clone()), at(list)?)))
    }

    /// Counts a comment or a reply in, or out.
    fn count(&mut self, under: Option<&str>, more: bool) {
        let total = match under {
            Some(id) => match self.comment(id) {
                Some(comment) => &mut comment.replies,
                None => return,
            },
            None => &mut self.comments.total,
        };
        *total = if more {
            *total + 1
        } else {
            total.saturating_sub(1)
        };
    }

    /// A fresh list, less what the listener took away, and with what they
    /// just wrote when it is not in there yet.
    fn merged(&self, mut fresh: Vec<Comment>, shown: &[Comment]) -> Vec<Comment> {
        fresh.retain(|item| !self.deleted.contains_key(&item.uri));
        let own = shown.iter().filter(|item| {
            item.uri.starts_with(LOCAL) && !fresh.iter().any(|read| read.text == item.text)
        });
        let mut all: Vec<Comment> = own.cloned().collect();
        all.append(&mut fresh);
        all
    }
}

impl State {
    // Stars

    fn open_show(&self) -> Option<&str> {
        let page = self.page.as_ref()?;
        (page.kind == Kind::Show).then_some(page.uri.as_str())
    }

    pub fn rating(&self) -> Option<RatingView<'_>> {
        let uri = self.open_show()?;
        let stars = self.account.podcasts.ratings.get(uri)?.as_ref()?;
        Some(RatingView {
            uri,
            rating: &stars.rating,
            pending: stars.sent.is_some(),
        })
    }

    pub(super) fn ask_rating(&mut self, uri: &str) {
        let ask = Ask::Rating(uri.to_string());
        let known = self.account.podcasts.ratings.contains_key(uri);
        if uri_kind(uri) == Some("show") && !known && !self.is_asked(&ask) {
            self.ask(ask);
        }
    }

    pub(super) fn rating_arrived(
        &mut self,
        show: String,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let Ok(Answer::Rating(read)) = result else {
            return;
        };
        let ratings = &mut self.account.podcasts.ratings;
        let known = ratings.remove(&show).flatten();
        let stars = match (known, read) {
            (Some(mut known), Some(mut read)) => {
                if known.sent.is_some() || known.until.is_some_and(|until| now < until) {
                    read.mine = known.rating.mine;
                }
                known.rating = read;
                Some(known)
            }
            (known, None) => known.filter(|known| known.sent.is_some()),
            (None, Some(rating)) => Some(Stars {
                rating,
                sent: None,
                before: None,
                until: None,
            }),
        };
        ratings.insert(show, stars);
        self.redraw(Key::Rating);
    }

    pub fn rate(&mut self, stars: f64) {
        let Some(show) = self.open_show().map(str::to_string) else {
            return;
        };
        let Some(Some(known)) = self.account.podcasts.ratings.get_mut(&show) else {
            return;
        };
        let mine = stars as u8;
        if !(1..=5).contains(&mine) || !known.rating.can_rate || known.rating.mine == Some(mine) {
            return;
        }
        let before = known.rating.mine.replace(mine);
        if known.sent.is_none() {
            known.before = before;
            known.sent = Some(mine);
            self.ask(Ask::Rate { show, stars: mine });
        }
        self.redraw(Key::Rating);
    }

    pub(super) fn rated(&mut self, show: &str, result: Result<Answer, Problem>, now: Instant) {
        let Some(Some(known)) = self.account.podcasts.ratings.get_mut(show) else {
            return;
        };
        let Some(sent) = known.sent.take() else {
            return;
        };
        self.dirty.account.insert(Key::Rating);
        if result.is_ok() {
            known.before = Some(sent);
        }
        let show = show.to_string();
        if let Some(mine) = known.rating.mine.filter(|&mine| mine != sent) {
            // Pressed while that was on its way.
            known.sent = Some(mine);
            self.ask(Ask::Rate { show, stars: mine });
            return;
        }
        match result {
            Ok(_) => {
                known.until = Some(now + CATCHES_UP);
                self.ask(Ask::Rating(show));
            }
            Err(problem) => {
                known.rating.mine = known.before;
                self.refused(&problem, "Your rating could not be saved");
            }
        }
    }

    // Comments

    pub fn comments(&self) -> Option<TalkView<'_>> {
        let talk = self.account.podcasts.talk.as_ref()?;
        if (!talk.read && talk.asked.is_none()) || talk.comments.standing == Standing::Hidden {
            return None;
        }
        let said = |comment, answers| {
            let comment: &Comment = comment;
            let author = Some(comment.author_uri.as_str());
            let author = author.filter(|uri| uri_kind(uri) == Some("user"));
            Said {
                comment,
                mine: self.is_me(author.and_then(uri_id)),
                pending: comment.uri.starts_with(LOCAL),
                answers,
            }
        };
        let items = talk.comments.items.iter().map(|comment| {
            let answers = talk.answers.get(&comment.uri);
            let answers = answers.map(|list| list.iter().map(|reply| said(reply, None)).collect());
            said(comment, answers)
        });
        let sending = talk.sending.is_some();
        let standing = talk.comments.standing;
        Some(TalkView {
            episode: &talk.episode,
            loading: talk.asked.is_some(),
            total: talk.comments.total,
            items: items.collect(),
            more: talk.comments.next.is_some(),
            can_comment: talk.read && !sending && standing == Standing::Open,
            can_reply: talk.read
                && !sending
                && matches!(standing, Standing::Open | Standing::NoMore),
            sending,
        })
    }

    pub fn comments_shown(&mut self, episode: Option<&str>) {
        let talk = &mut self.account.podcasts.talk;
        let episode = episode.filter(|uri| uri_kind(uri) == Some("episode"));
        if let (Some(talk), Some(episode)) = (&*talk, episode)
            && talk.episode == episode
            && (talk.read || talk.asked.is_some())
        {
            return;
        }
        *talk = episode.map(|episode| Talk {
            episode: episode.to_string(),
            ..Talk::default()
        });
        self.read_comments(None);
        self.redraw(Key::Comments);
    }

    /// The first page of them, or another.
    fn read_comments(&mut self, page: Option<String>) {
        let Some(talk) = &self.account.podcasts.talk else {
            return;
        };
        let episode = talk.episode.clone();
        let id = self.ask(Ask::Comments { episode, page });
        if let Some(talk) = &mut self.account.podcasts.talk {
            talk.asked = Some(id);
        }
        self.redraw(Key::Comments);
    }

    pub fn comments_more(&mut self) {
        if let Some(talk) = &self.account.podcasts.talk
            && talk.asked.is_none()
            && let Some(next) = talk.comments.next.clone()
        {
            self.read_comments(Some(next));
        }
    }

    pub(super) fn comments_arrived(
        &mut self,
        id: u64,
        more: bool,
        result: Result<Answer, Problem>,
    ) {
        let Some(talk) = &mut self.account.podcasts.talk else {
            return;
        };
        if talk.asked.take_if(|asked| *asked == id).is_none() {
            return;
        }
        self.dirty.account.insert(Key::Comments);
        let Ok(Answer::Comments(mut read)) = result else {
            // The first ones: nothing shows.
            if talk.read {
                self.say("The comments could not be read", true);
            }
            return;
        };
        let shown = std::mem::take(&mut talk.comments);
        let known = |list: &[Comment], uri: &str| list.iter().any(|item| item.uri == uri);
        if more {
            read.items.retain(|item| {
                !known(&shown.items, &item.uri) && !talk.deleted.contains_key(&item.uri)
            });
            let fresh = std::mem::take(&mut read.items);
            read.items = shown.items;
            read.items.extend(fresh);
        } else {
            let fresh = std::mem::take(&mut read.items);
            // More than one page was read: the rest stays where it was.
            let rest = shown.items.len() > fresh.len() + 1;
            read.items = talk.merged(fresh, &shown.items);
            if rest {
                for item in shown.items {
                    if !item.uri.starts_with(LOCAL) && !known(&read.items, &item.uri) {
                        read.items.push(item);
                    }
                }
                read.next = shown.next;
            }
        }
        talk.comments = read;
        talk.read = true;
    }

    pub fn comment_replies(&mut self, id: &str) {
        let asked = Ask::Replies(id.to_string());
        let Some(talk) = &mut self.account.podcasts.talk else {
            return;
        };
        if talk.comment(id).is_some() && !id.starts_with(LOCAL) && !self.is_asked(&asked) {
            self.ask(asked);
        }
    }

    pub(super) fn replies_arrived(&mut self, under: &str, result: Result<Answer, Problem>) {
        let Some(talk) = &mut self.account.podcasts.talk else {
            return;
        };
        if talk.comment(under).is_none() {
            return;
        }
        match result {
            Ok(Answer::Comments(read)) => {
                let shown = talk.answers.remove(under).unwrap_or_default();
                let list = talk.merged(read.items, &shown);
                talk.answers.insert(under.to_string(), list);
            }
            _ => self.say("The replies could not be read", true),
        }
        self.redraw(Key::Comments);
    }

    pub fn comment_add(&mut self, text: &str, to: Option<&str>) {
        let text = text.trim();
        let Some(view) = self.comments() else { return };
        let may = match to {
            Some(_) => view.can_reply,
            None => view.can_comment,
        };
        if !may || text.is_empty() {
            return;
        }
        if text.chars().count() > LONGEST {
            self.say(format!("A comment has at most {LONGEST} characters"), true);
            return;
        }
        let mut comment = Comment {
            text: text.to_string(),
            at_ms: Some(jiff::Timestamp::now().as_millisecond()),
            ..Comment::default()
        };
        if let Some(user) = &self.session.user {
            comment.author = user.display_name.clone().unwrap_or_default();
            comment.author_uri = format!("spotify:user:{}", user.id);
            comment.image = pick_image(&user.images, 64).map(str::to_string);
        }
        let Some(talk) = &mut self.account.podcasts.talk else {
            return;
        };
        let ask = match to {
            Some(to) if to.starts_with(LOCAL) || talk.comment(to).is_none() => return,
            Some(to) => {
                talk.answers.entry(to.to_string()).or_default();
                Ask::Reply {
                    comment: to.to_string(),
                    text: text.to_string(),
                }
            }
            None => {
                // One each.
                talk.comments.standing = Standing::NoMore;
                Ask::Comment {
                    episode: talk.episode.clone(),
                    text: text.to_string(),
                }
            }
        };
        talk.written += 1;
        comment.uri = format!("{LOCAL}{}", talk.written);
        let local = comment.uri.clone();
        if let Some(list) = talk.list(to) {
            list.insert(0, comment);
        }
        talk.count(to, true);
        let id = self.ask(ask);
        if let Some(talk) = &mut self.account.podcasts.talk {
            talk.sending = Some(Sending { id, comment: local });
        }
        self.redraw(Key::Comments);
    }

    pub(super) fn comment_sent(
        &mut self,
        id: u64,
        to: Option<String>,
        result: Result<Answer, Problem>,
    ) {
        let talk = self.account.podcasts.talk.as_mut();
        let sent = talk.and_then(|talk| {
            let sent = talk.sending.take_if(|sending| sending.id == id)?;
            Some((talk, sent))
        });
        let failed = "Your comment could not be posted";
        let Some((talk, sent)) = sent else {
            // The comments were closed since. What was lost is still told.
            if let Err(problem) = result {
                self.refused(&problem, failed);
            }
            return;
        };
        self.dirty.account.insert(Key::Comments);
        match (result, to) {
            (Ok(_), Some(to)) => {
                self.ask(Ask::Replies(to));
            }
            (Ok(_), None) => self.read_comments(None),
            (Err(problem), to) => {
                if let Some(list) = talk.list(to.as_deref()) {
                    list.retain(|item| item.uri != sent.comment);
                }
                talk.count(to.as_deref(), false);
                if to.is_none() {
                    talk.comments.standing = Standing::Open;
                }
                self.refused(&problem, failed);
            }
        }
    }

    pub fn comment_delete(&mut self, id: &str) {
        let own = self.comments().is_some_and(|view| {
            let mut said = view
                .items
                .iter()
                .flat_map(|item| std::iter::once(item).chain(item.answers.iter().flatten()));
            said.any(|said| said.comment.uri == id && said.mine && !said.pending)
        });
        let Some(talk) = self.account.podcasts.talk.as_mut().filter(|_| own) else {
            return;
        };
        let Some((under, at)) = talk.place(id) else {
            return;
        };
        let Some(list) = talk.list(under.as_deref()) else {
            return;
        };
        let comment = list.remove(at);
        talk.count(under.as_deref(), false);
        let ask = match under {
            Some(_) => Ask::DeleteReply(id.to_string()),
            None => Ask::DeleteComment(id.to_string()),
        };
        let deleted = Deleted { comment, under, at };
        talk.deleted.insert(id.to_string(), deleted);
        self.ask(ask);
        self.redraw(Key::Comments);
    }

    pub(super) fn comment_deleted(&mut self, id: &str, result: Result<Answer, Problem>) {
        let talk = self.account.podcasts.talk.as_mut();
        let known = talk.as_ref().and_then(|talk| talk.deleted.get(id));
        let under = known.and_then(|deleted| deleted.under.clone());
        let known = known.is_some();
        match result {
            // They may write another now.
            Ok(_) if known && under.is_none() => self.read_comments(None),
            Ok(_) => {}
            Err(problem) => {
                if let Some(talk) = talk
                    && let Some(deleted) = talk.deleted.remove(id)
                {
                    if let Some(list) = talk.list(under.as_deref()) {
                        list.insert(deleted.at.min(list.len()), deleted.comment);
                    }
                    talk.count(under.as_deref(), true);
                }
                self.refused(&problem, "Your comment could not be deleted");
                self.redraw(Key::Comments);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    const SHOW: &str = "spotify:show:s";
    const EPISODE: &str = "spotify:episode:e";

    fn show(now: Instant) -> (State, u64) {
        let mut state = mine(now);
        state.open(SHOW, now);
        let id = asked(&mut state).remove(0).0;
        (state, id)
    }

    fn stars(mine: Option<u8>) -> Result<Answer, Problem> {
        Ok(Answer::Rating(Some(Rating {
            average: Some(4.5),
            total: 10,
            mine,
            can_rate: true,
        })))
    }

    fn rated(state: &State) -> Option<u8> {
        state.rating().unwrap().rating.mine
    }

    #[test]
    fn stars_show_at_once_and_go_back_when_refused() {
        let now = Instant::now();
        let (mut state, id) = show(now);
        state.rate(4.0);
        assert!(asked(&mut state).is_empty(), "not read yet");
        answer(&mut state, id, stars(Some(2)), now);
        state.rate(9.0);
        state.rate(4.0);
        assert_eq!(rated(&state), Some(4));
        let out = asked(&mut state);
        assert_eq!(out.len(), 1);
        answer(&mut state, out[0].0, Err(problem()), now);
        assert_eq!(rated(&state), Some(2));
        assert!(failed(&state) && asked(&mut state).is_empty());
    }

    #[test]
    fn stars_pressed_again_go_out_after_the_first() {
        let now = Instant::now();
        let (mut state, id) = show(now);
        answer(&mut state, id, stars(None), now);
        state.rate(4.0);
        state.rate(5.0);
        let out = asked(&mut state);
        assert_eq!(out.len(), 1);
        answer(&mut state, out[0].0, Ok(Answer::Done), now);
        let out = asked(&mut state);
        assert!(matches!(out[0].1, Ask::Rate { stars: 5, .. }));
        answer(&mut state, out[0].0, Ok(Answer::Done), now);
        // The average is read again, and may not know of the stars yet.
        let out = asked(&mut state);
        assert!(matches!(out[0].1, Ask::Rating(_)));
        answer(&mut state, out[0].0, stars(Some(4)), now);
        assert_eq!(rated(&state), Some(5));
    }

    fn comment(id: &str, author: &str) -> Comment {
        Comment {
            uri: id.to_string(),
            text: format!("words of {id}"),
            author_uri: format!("spotify:user:{author}"),
            ..Comment::default()
        }
    }

    fn page(items: Vec<Comment>, next: Option<&str>) -> Result<Answer, Problem> {
        Ok(Answer::Comments(Comments {
            total: 5,
            items,
            next: next.map(str::to_string),
            standing: Standing::Open,
        }))
    }

    /// Two comments, the first the listener's own, and more to read.
    fn talking(now: Instant) -> State {
        let mut state = mine(now);
        state.comments_shown(Some(EPISODE));
        assert!(state.comments().unwrap().loading);
        let id = asked(&mut state)[0].0;
        let items = vec![comment("c1", "me"), comment("c2", "you")];
        answer(&mut state, id, page(items, Some("more")), now);
        state
    }

    fn ids(state: &State) -> Vec<&str> {
        let view = state.comments().unwrap();
        view.items
            .iter()
            .map(|said| said.comment.uri.as_str())
            .collect()
    }

    #[test]
    fn comments_are_read_page_by_page() {
        let now = Instant::now();
        let mut state = talking(now);
        let view = state.comments().unwrap();
        assert!(view.items[0].mine && !view.items[1].mine);
        assert!(view.more && view.can_comment);
        state.comments_more();
        state.comments_more();
        let out = asked(&mut state);
        assert_eq!(out.len(), 1);
        let items = vec![comment("c2", "you"), comment("c3", "you")];
        answer(&mut state, out[0].0, page(items, None), now);
        assert_eq!(ids(&state), ["c1", "c2", "c3"]);
        state.comments_shown(None);
        assert!(state.comments().is_none());
    }

    #[test]
    fn comments_that_cannot_be_read_do_not_show() {
        let now = Instant::now();
        let mut state = mine(now);
        state.comments_shown(Some(EPISODE));
        let id = asked(&mut state)[0].0;
        answer(&mut state, id, Err(problem()), now);
        assert!(state.comments().is_none());
        assert!(!failed(&state));
    }

    #[test]
    fn a_comment_shows_at_once_and_is_posted_once() {
        let now = Instant::now();
        let mut state = talking(now);
        state.comment_add(&"x".repeat(LONGEST + 1), None);
        state.comment_add("  ", None);
        assert!(asked(&mut state).is_empty());
        state.comment_add(" Well said ", None);
        state.comment_add("Well said", None);
        let view = state.comments().unwrap();
        assert!(view.items[0].pending && view.sending && !view.can_comment);
        assert_eq!(
            (view.items[0].comment.text.as_str(), view.total),
            ("Well said", 6)
        );
        let out = asked(&mut state);
        assert_eq!(out.len(), 1);
        answer(&mut state, out[0].0, Ok(Answer::Done), now);
        // Spotify's list does not have it yet.
        let read = asked(&mut state);
        answer(
            &mut state,
            read[0].0,
            page(vec![comment("c1", "me")], None),
            now,
        );
        assert_eq!(ids(&state)[..2], ["local:1", "c1"]);
        // Now it does.
        state.read_comments(None);
        let id = asked(&mut state)[0].0;
        let mut own = comment("c9", "me");
        own.text = "Well said".to_string();
        answer(
            &mut state,
            id,
            page(vec![own, comment("c1", "me")], None),
            now,
        );
        assert_eq!(ids(&state)[..2], ["c9", "c1"]);
    }

    #[test]
    fn a_reply_that_is_refused_goes_away_with_a_notice() {
        let now = Instant::now();
        let mut state = talking(now);
        state.comment_add("So true", Some("c2"));
        let answers = |state: &State| {
            let view = state.comments().unwrap();
            let answers = view.items[1].answers.as_ref().unwrap().len();
            (answers, view.items[1].comment.replies)
        };
        assert_eq!(answers(&state), (1, 1));
        let out = asked(&mut state);
        assert!(matches!(&out[0].1, Ask::Reply { comment, .. } if comment == "c2"));
        answer(&mut state, out[0].0, Err(problem()), now);
        assert_eq!(answers(&state), (0, 0));
        assert!(failed(&state) && asked(&mut state).is_empty());
    }

    #[test]
    fn only_the_listeners_own_words_are_deleted() {
        let now = Instant::now();
        let mut state = talking(now);
        state.comment_delete("c2");
        assert!(asked(&mut state).is_empty());
        state.comment_delete("c1");
        assert_eq!(ids(&state), ["c2"]);
        let id = asked(&mut state)[0].0;
        answer(&mut state, id, Err(problem()), now);
        assert_eq!(ids(&state), ["c1", "c2"]);
        state.comment_delete("c1");
        let id = asked(&mut state)[0].0;
        answer(&mut state, id, Ok(Answer::Done), now);
        let id = asked(&mut state)[0].0;
        let late = vec![comment("c1", "me"), comment("c2", "you")];
        answer(&mut state, id, page(late, None), now);
        assert_eq!(ids(&state), ["c2"]);
    }
}
