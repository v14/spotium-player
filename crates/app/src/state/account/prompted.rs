//! Playlists Spotify makes from the listener's words.

use spotium_engine::account::{Every, Idea, Prompt};

use super::*;

const LONGEST: usize = 2_000;

#[derive(Default)]
pub(super) struct Prompted {
    /// Only there once Spotify offers any: then the account has it at all.
    ideas: Option<Vec<Idea>>,
    /// Where the listener was when they asked for a playlist.
    making: Option<String>,
    error: Option<String>,
    /// The words of each playlist that was asked about.
    prompts: HashMap<String, Option<Prompt>>,
    /// Being made anew, with the words from before.
    pending: HashMap<String, Prompt>,
}

pub struct PromptedView<'a> {
    pub ideas: &'a [Idea],
    pub making: bool,
    pub error: Option<&'a str>,
    pub open: Option<OpenPrompt<'a>>,
}

pub struct OpenPrompt<'a> {
    pub uri: &'a str,
    pub prompt: &'a Prompt,
    pub pending: bool,
}

impl State {
    pub fn prompted(&self) -> Option<PromptedView<'_>> {
        let prompted = &self.account.prompted;
        let open = self.own_playlist().and_then(|page| {
            Some(OpenPrompt {
                uri: &page.uri,
                prompt: prompted.prompts.get(&page.uri)?.as_ref()?,
                pending: prompted.pending.contains_key(&page.uri),
            })
        });
        Some(PromptedView {
            ideas: prompted.ideas.as_ref()?,
            making: prompted.making.is_some(),
            error: prompted.error.as_deref(),
            open,
        })
    }

    pub fn prompted_shown(&mut self) {
        if self.engine_ready && !self.is_asked(&Ask::Ideas) {
            self.ask(Ask::Ideas);
        }
        if self.account.prompted.error.take().is_some() {
            self.redraw(Key::Prompted);
        }
    }

    pub(super) fn ideas_arrived(&mut self, result: Result<Answer, Problem>) {
        let Ok(Answer::Ideas(ideas)) = result else {
            return;
        };
        let first = self.account.prompted.ideas.replace(ideas).is_none();
        self.redraw(Key::Account);
        self.redraw(Key::Prompted);
        if first && let Some(uri) = self.own_playlist().map(|page| page.uri.clone()) {
            self.ask_prompt(&uri);
        }
    }

    pub(super) fn ask_prompt(&mut self, uri: &str) {
        let prompted = &self.account.prompted;
        let asked = Ask::Prompt(uri.to_string());
        if prompted.ideas.is_some()
            && uri_kind(uri) == Some("playlist")
            && !prompted.prompts.contains_key(uri)
            && !self.is_asked(&asked)
        {
            self.ask(asked);
        }
    }

    pub(super) fn prompt_arrived(&mut self, uri: String, result: Result<Answer, Problem>) {
        let Ok(Answer::Prompt(prompt)) = result else {
            return;
        };
        // New words are on their way there.
        if self.account.prompted.pending.contains_key(&uri) {
            return;
        }
        let prompt = prompt.filter(|prompt| {
            let owner = prompt.owner.as_deref();
            owner.is_none_or(|owner| owner == self.username || self.is_me(Some(owner)))
        });
        self.account.prompted.prompts.insert(uri, prompt);
        self.redraw(Key::Prompted);
    }

    fn prompt_words(&mut self, text: &str) -> Option<String> {
        let text = text.trim();
        if text.chars().count() > LONGEST {
            self.account.prompted.error = Some(format!("Use at most {LONGEST} characters"));
            self.redraw(Key::Prompted);
            return None;
        }
        (!text.is_empty()).then(|| text.to_string())
    }

    pub fn prompted_make(&mut self, text: &str, every: Option<&str>) {
        let prompted = &self.account.prompted;
        if prompted.ideas.is_none() || prompted.making.is_some() {
            return;
        }
        let Some(text) = self.prompt_words(text) else {
            return;
        };
        let every = match every {
            Some("day") => Some(Every::Day),
            Some("week") => Some(Every::Week),
            _ => None,
        };
        self.account.prompted.making = Some(self.nav.uri.clone());
        self.account.prompted.error = None;
        self.ask(Ask::MakePlaylist { text, every });
        self.redraw(Key::Prompted);
    }

    pub(super) fn playlist_made(&mut self, result: Result<Answer, Problem>, now: Instant) {
        let place = self.account.prompted.making.take();
        self.redraw(Key::Prompted);
        match result {
            Ok(Answer::Playlist(uri)) => {
                // Whoever went somewhere else stays there.
                if place.as_ref() == Some(&self.nav.uri) {
                    self.joined(&uri, now);
                } else {
                    self.say("Your playlist is ready", false);
                    self.library_read_again();
                }
            }
            result => {
                let problem = result.err().unwrap_or_default();
                let words = problem.said.clone();
                self.account.prompted.error =
                    Some(words.unwrap_or_else(|| "The playlist could not be made".to_string()));
            }
        }
    }

    /// The open playlist and its words, unless it is being made anew.
    fn open_prompt(&self) -> Option<(String, Prompt)> {
        let open = self.prompted()?.open?;
        (!open.pending).then(|| (open.uri.to_string(), open.prompt.clone()))
    }

    pub fn prompted_edit(&mut self, text: &str) {
        let Some((uri, before)) = self.open_prompt() else {
            return;
        };
        let Some(text) = self.prompt_words(text) else {
            return;
        };
        if text == before.text {
            return;
        }
        let prompted = &mut self.account.prompted;
        prompted.error = None;
        let new = Prompt {
            text: text.clone(),
            summary: None,
            owner: before.owner.clone(),
        };
        prompted.prompts.insert(uri.clone(), Some(new));
        prompted.pending.insert(uri.clone(), before);
        self.ask(Ask::EditPrompt {
            playlist: uri,
            text,
        });
        self.redraw(Key::Prompted);
    }

    pub fn prompted_refresh(&mut self) {
        if let Some((uri, before)) = self.open_prompt() {
            self.account.prompted.pending.insert(uri.clone(), before);
            self.ask(Ask::RefreshPrompt(uri));
            self.redraw(Key::Prompted);
        }
    }

    pub(super) fn prompt_answered(
        &mut self,
        uri: &str,
        result: Result<Answer, Problem>,
        now: Instant,
    ) {
        let Some(before) = self.account.prompted.pending.remove(uri) else {
            return;
        };
        self.redraw(Key::Prompted);
        match result {
            Ok(_) => {
                if self.page.as_ref().is_some_and(|page| page.uri == uri) {
                    self.retry_page(now);
                } else {
                    self.recent.retain(|page| page.uri != uri);
                }
                self.ask(Ask::Prompt(uri.to_string()));
            }
            Err(problem) => {
                let prompts = &mut self.account.prompted.prompts;
                prompts.insert(uri.to_string(), Some(before));
                self.refused(&problem, "The playlist could not be changed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    fn words(text: &str) -> Prompt {
        Prompt {
            text: text.to_string(),
            summary: Some("Calm songs".to_string()),
            owner: Some("me".to_string()),
        }
    }

    /// The listener's own playlist, made from words.
    fn made(now: Instant) -> State {
        let mut state = mine(now);
        // It was asked when the engine came.
        state.prompted_shown();
        assert!(asked(&mut state).is_empty());
        let id = state.ask(Ask::Ideas);
        asked(&mut state);
        answer(&mut state, id, Ok(Answer::Ideas(vec![])), now);
        let (id, ask) = asked(&mut state).remove(0);
        assert_eq!(ask, Ask::Prompt(LIST_URI.to_string()));
        answer(&mut state, id, Ok(Answer::Prompt(Some(words("calm")))), now);
        state
    }

    fn open(state: &State) -> (String, bool) {
        let open = state.prompted().unwrap().open.unwrap();
        (open.prompt.text.clone(), open.pending)
    }

    #[test]
    fn it_is_offered_once_spotify_has_ideas() {
        let now = Instant::now();
        let mut state = mine(now);
        assert!(state.prompted().is_none());
        state.prompted_make("calm", None);
        assert!(asked(&mut state).is_empty());
        state = made(now);
        assert_eq!(open(&state), ("calm".to_string(), false));
    }

    #[test]
    fn a_playlist_is_made_once_and_opens() {
        let now = Instant::now();
        let mut state = made(now);
        state.prompted_make(" rainy days ", Some("week"));
        state.prompted_make("rainy days", None);
        let out = asked(&mut state);
        assert_eq!(out.len(), 1);
        let ask = Ask::MakePlaylist {
            text: "rainy days".to_string(),
            every: Some(Every::Week),
        };
        assert_eq!(out[0].1, ask);
        let refusal = Problem {
            said: Some("Try other words".to_string()),
            ..problem()
        };
        answer(&mut state, out[0].0, Err(refusal), now);
        let shown = state.prompted().unwrap();
        assert_eq!(
            (shown.error, shown.making),
            (Some("Try other words"), false)
        );
        state.prompted_make("sunny days", None);
        let id = asked(&mut state)[0].0;
        let uri = "spotify:playlist:sunny".to_string();
        answer(&mut state, id, Ok(Answer::Playlist(uri.clone())), now);
        assert_eq!(state.nav.uri, uri);
    }

    #[test]
    fn a_playlist_that_is_ready_later_does_not_pull_the_listener_along() {
        let now = Instant::now();
        let mut state = made(now);
        state.prompted_make("rainy days", None);
        let id = asked(&mut state)[0].0;
        state.open(nav::HOME, now);
        let uri = "spotify:playlist:rainy".to_string();
        answer(&mut state, id, Ok(Answer::Playlist(uri)), now);
        assert_eq!(state.nav.uri, nav::HOME);
        assert!(!failed(&state) && state.notice.is_some());
    }

    #[test]
    fn new_words_show_at_once_and_go_back_when_refused() {
        let now = Instant::now();
        let mut state = made(now);
        state.prompted_edit("loud");
        assert_eq!(open(&state), ("loud".to_string(), true));
        state.prompted_refresh();
        let out = asked(&mut state);
        assert_eq!(out.len(), 1);
        answer(&mut state, out[0].0, Err(problem()), now);
        assert_eq!(open(&state), ("calm".to_string(), false));
        assert!(failed(&state));
        state.prompted_edit("loud");
        let id = asked(&mut state)[0].0;
        let generation = state.page.as_ref().unwrap().generation;
        answer(&mut state, id, Ok(Answer::Done), now);
        assert_eq!(open(&state), ("loud".to_string(), false));
        assert_ne!(state.page.as_ref().unwrap().generation, generation);
    }
}
