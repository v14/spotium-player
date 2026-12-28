//! A new cover for a playlist: chosen, looked at, and sent when the listener
//! says so.

use spotium_engine::api::models::Image;
use spotium_engine::playlist_cover::Cover;

use super::*;

/// Spotify takes a moment to hand out a new cover.
const ASK: Duration = Duration::from_secs(5);
const ASKS: u8 = 3;

/// A cover that was chosen and is not sent yet.
#[derive(Default)]
pub struct Draft {
    pub uri: String,
    id: String,
    cover: Option<(String, Cover)>,
    /// The file window that is open.
    choosing: Option<u64>,
    sending: Option<u64>,
    pub error: Option<String>,
}

impl Draft {
    pub fn status(&self) -> &'static str {
        if self.sending.is_some() {
            "sending"
        } else if self.choosing.is_some() {
            "choosing"
        } else {
            "ready"
        }
    }

    pub fn image(&self) -> Option<&str> {
        self.cover.as_ref().map(|(address, _)| address.as_str())
    }
}

/// A cover Spotify took. Until it hands that one out, the listener sees it
/// from here.
struct Sent {
    id: String,
    request: u64,
    address: String,
    cover: Cover,
    /// The pictures known to be older ones.
    before: Vec<String>,
    checking: bool,
    asks: u8,
    ask_at: Option<Instant>,
}

#[derive(Default)]
pub struct Covers {
    draft: Option<Draft>,
    sent: Vec<Sent>,
}

/// Where the interface finds a picture that is only on this Mac.
fn address(request: u64) -> String {
    format!("https://cover.spotium.invalid/{request}")
}

fn cover_words(error: &ApiError) -> String {
    match error.status() {
        Some(401) => "Your sign-in has expired. Sign in again, then send the cover again.".into(),
        Some(403) => {
            "Spotify refused this cover. Sign out and in again to allow it to be changed.".into()
        }
        Some(413) => "The picture is too large for Spotify. Choose a smaller one.".into(),
        _ => format!("The cover could not be changed. {}", words(error)),
    }
}

impl State {
    pub fn cover(&self) -> Option<&Draft> {
        self.covers.draft.as_ref()
    }

    /// The cover of the listener's own that shows in place of Spotify's.
    pub fn cover_over(&self, uri: &str) -> Option<&str> {
        let draft = self.covers.draft.as_ref();
        if let Some(draft) = draft.filter(|draft| draft.sending.is_some() && draft.uri == uri) {
            return draft.image();
        }
        let id = uri.strip_prefix("spotify:playlist:")?;
        let sent = self.covers.sent.iter().find(|sent| sent.id == id)?;
        Some(&sent.address)
    }

    fn cover_changed(&mut self) {
        self.dirty.cover = true;
        self.dirty.page = true;
        self.dirty.playlists = true;
        self.dirty.library = true;
        self.dirty.home = true;
        self.dirty.search = true;
    }

    /// Lets the listener pick a picture; with `path` it is picked already.
    pub fn cover_choose(&mut self, uri: &str, path: Option<String>) {
        let Some(id) = uri.strip_prefix("spotify:playlist:").map(str::to_string) else {
            return;
        };
        let owner = self.playlist(&id).and_then(|playlist| playlist.owner.id);
        if !self.is_me(owner.as_deref()) {
            return;
        }
        let draft = self.covers.draft.take().unwrap_or_default();
        // One file window at a time, and nothing new while one is on its way.
        if draft.sending.is_some() || (draft.choosing.is_some() && path.is_none()) {
            self.covers.draft = Some(draft);
            return;
        }
        let request = self.next_generation();
        self.covers.draft = Some(Draft {
            uri: uri.to_string(),
            choosing: Some(request),
            cover: draft.cover.filter(|_| draft.uri == uri),
            id: id.clone(),
            ..Draft::default()
        });
        self.dirty.cover = true;
        self.out.push(Out::ChooseCover { id, request, path });
    }

    pub(super) fn cover_chosen(&mut self, request: u64, result: Result<Option<Cover>, String>) {
        let draft = self.covers.draft.as_mut();
        let Some(draft) = draft.filter(|draft| draft.choosing == Some(request)) else {
            return;
        };
        draft.choosing = None;
        self.dirty.cover = true;
        match result {
            Ok(Some(cover)) => {
                let address = address(request);
                let picture = cover.jpeg.clone();
                draft.cover = Some((address.clone(), cover));
                self.out.push(Out::Picture(address, picture));
            }
            Ok(None) if draft.cover.is_none() => self.covers.draft = None,
            Ok(None) => {}
            Err(why) => draft.error = Some(why),
        }
    }

    pub fn cover_drop(&mut self) {
        let draft = self.covers.draft.as_ref();
        if draft.is_some_and(|draft| draft.sending.is_none()) {
            self.covers.draft = None;
            self.dirty.cover = true;
        }
    }

    /// Sends the chosen cover, once.
    pub fn cover_save(&mut self) {
        let Some(draft) = &mut self.covers.draft else {
            return;
        };
        let Some((_, cover)) = &draft.cover else {
            return;
        };
        if draft.sending.is_some() || draft.choosing.is_some() {
            return;
        }
        let (id, cover) = (draft.id.clone(), cover.clone());
        draft.error = None;
        let request = self.next_generation();
        if let Some(draft) = &mut self.covers.draft {
            draft.sending = Some(request);
        }
        let mut previous_urls: Vec<String> = Vec::new();
        let listed = self.library.playlists.iter().find(|p| p.id == id);
        let images = listed.into_iter().flat_map(|playlist| &playlist.images);
        previous_urls.extend(images.map(|image| image.url.clone()));
        previous_urls.extend(self.kept_page(&id).and_then(|page| page.image.clone()));
        // One sent just before this one is an older one too.
        let sent = self.covers.sent.iter().filter(|sent| sent.id == id);
        previous_urls.extend(sent.flat_map(|sent| sent.before.clone()));
        self.cover_changed();
        self.api(ApiRequest::UploadPlaylistCover {
            id,
            request,
            previous_urls,
            cover,
        });
    }

    pub(super) fn cover_sent(
        &mut self,
        request: u64,
        before: Vec<String>,
        result: Result<(), ApiError>,
        now: Instant,
    ) {
        let draft = self.covers.draft.as_mut();
        let Some(draft) = draft.filter(|draft| draft.sending == Some(request)) else {
            return;
        };
        draft.sending = None;
        match result {
            Ok(()) => {
                let draft = self.covers.draft.take().unwrap_or_default();
                if let Some((address, cover)) = draft.cover {
                    self.covers.sent.retain(|sent| sent.id != draft.id);
                    self.covers.sent.push(Sent {
                        id: draft.id,
                        request,
                        address,
                        cover,
                        before,
                        checking: false,
                        asks: ASKS,
                        ask_at: Some(now + ASK),
                    });
                }
                self.say("Playlist cover updated", false);
            }
            Err(error) => {
                let why = cover_words(&error);
                draft.error = Some(why.clone());
                self.say(why, true);
            }
        }
        self.cover_changed();
    }

    /// Spotify named the pictures of a playlist. New ones are looked at
    /// before they replace the listener's own.
    pub(super) fn cover_seen(&mut self, id: &str, images: &[Image]) {
        let Some(sent) = self.covers.sent.iter_mut().find(|sent| sent.id == id) else {
            return;
        };
        let old = |image: &Image| sent.before.contains(&image.url);
        if sent.checking || images.is_empty() || images.iter().any(old) {
            return;
        }
        sent.checking = true;
        let check = Command::CheckPlaylistCover {
            id: id.to_string(),
            request: sent.request,
            cover: sent.cover.clone(),
            images: images.to_vec(),
        };
        self.command(check);
    }

    pub(super) fn cover_checked(
        &mut self,
        id: &str,
        request: u64,
        images: Vec<Image>,
        result: Result<bool, String>,
        now: Instant,
    ) {
        let same = |sent: &Sent| sent.id == id && sent.request == request;
        let Some(at) = self.covers.sent.iter().position(same) else {
            return;
        };
        let sent = &mut self.covers.sent[at];
        sent.checking = false;
        if result != Ok(true) {
            if result == Ok(false) {
                sent.before
                    .extend(images.into_iter().map(|image| image.url));
            }
            if sent.asks > 0 {
                sent.ask_at = Some(now + ASK);
            }
            return;
        }
        self.covers.sent.remove(at);
        if let Some(page) = self.kept_page(id) {
            page.adopt_images(&images);
        }
        for playlist in &mut self.library.playlists {
            if playlist.id == id {
                playlist.images.clone_from(&images);
            }
        }
        self.cover_changed();
        self.page_looks();
    }

    pub(super) fn cover_deadline(&self) -> Option<Instant> {
        self.covers.sent.iter().filter_map(|sent| sent.ask_at).min()
    }

    pub(super) fn cover_tick(&mut self, now: Instant) {
        let mut ask = Vec::new();
        for sent in &mut self.covers.sent {
            if sent.ask_at.is_some_and(|at| now >= at) {
                sent.asks -= 1;
                sent.ask_at = (sent.asks > 0).then_some(now + ASK);
                ask.push(sent.id.clone());
            }
        }
        for id in ask {
            // No page is waiting for this one.
            self.api(ApiRequest::Playlist { id, generation: 0 });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::state::playlists::tests::mine;
    use crate::state::tests::*;

    fn picture() -> Cover {
        let jpeg: Arc<[u8]> = vec![1, 2, 3].into();
        Cover {
            jpeg,
            encoded: "AQID".into(),
            uri: "bytes://cover".to_string(),
        }
    }

    fn images(names: &[&str]) -> Vec<Image> {
        let image = |name: &&str| Image {
            url: format!("https://i.scdn.co/image/{name}"),
            ..Image::default()
        };
        names.iter().map(image).collect()
    }

    /// The listener chose a picture for the open playlist.
    fn chosen(now: Instant) -> State {
        let mut state = mine(now);
        state.page.as_mut().unwrap().adopt_images(&images(&["old"]));
        state.cover_choose(LIST_URI, None);
        let out = std::mem::take(&mut state.out);
        let [Out::ChooseCover { request, .. }] = out[..] else {
            panic!("the file window opens once");
        };
        assert_eq!(state.cover().unwrap().status(), "choosing");
        let event = Event::PlaylistCoverChosen {
            id: "abc".to_string(),
            request,
            result: Ok(Some(picture())),
        };
        state.event(event, now);
        assert!(matches!(&state.out[..], [Out::Picture(..)]));
        state.out.clear();
        state
    }

    fn uploads(state: &mut State) -> Vec<u64> {
        let commands = commands(state).into_iter();
        let uploads = commands.filter_map(|command| match command {
            Command::Api(ApiRequest::UploadPlaylistCover { request, .. }) => Some(request),
            _ => None,
        });
        uploads.collect()
    }

    fn uploaded(state: &mut State, request: u64, result: Result<(), ApiError>, now: Instant) {
        let answer = ApiResponse::PlaylistCoverUploaded {
            id: "abc".to_string(),
            request,
            previous_urls: vec!["https://i.scdn.co/image/old".to_string()],
            cover: picture(),
            result,
        };
        state.event(Event::Api(Box::new(answer)), now);
    }

    #[test]
    fn a_chosen_cover_waits_for_the_listener() {
        let now = Instant::now();
        let mut state = chosen(now);
        assert_eq!(state.cover().unwrap().status(), "ready");
        assert!(state.cover().unwrap().image().is_some());
        assert_eq!(state.cover_over(LIST_URI), None);
        assert!(uploads(&mut state).is_empty(), "nothing goes out by itself");
        state.cover_save();
        state.cover_save();
        assert_eq!(uploads(&mut state).len(), 1, "it goes out once");
        assert_eq!(state.cover().unwrap().status(), "sending");
        assert!(state.cover_over(LIST_URI).is_some(), "it shows at once");
    }

    #[test]
    fn a_closed_file_window_changes_nothing() {
        let now = Instant::now();
        let mut state = mine(now);
        state.cover_choose(LIST_URI, Some("/tmp/a.png".to_string()));
        let request = state.covers.draft.as_ref().unwrap().choosing.unwrap();
        state.cover_chosen(request, Ok(None));
        assert!(state.cover().is_none());
        state.cover_choose("spotify:playlist:theirs", None);
        assert!(state.cover().is_none(), "only the listener's own");
    }

    #[test]
    fn a_refused_cover_gives_the_old_one_back() {
        let now = Instant::now();
        let mut state = chosen(now);
        state.cover_save();
        let request = uploads(&mut state)[0];
        let refused = ApiError::Status {
            status: 413,
            message: String::new(),
        };
        uploaded(&mut state, request, Err(refused), now);
        assert_eq!(state.cover_over(LIST_URI), None);
        let draft = state.cover().unwrap();
        assert_eq!(draft.status(), "ready", "the listener can press again");
        assert!(draft.error.as_ref().unwrap().contains("too large"));
        assert!(state.notice.as_ref().unwrap().error);
        assert!(uploads(&mut state).is_empty(), "not by itself");
    }

    #[test]
    fn the_new_cover_stays_until_spotify_has_it() {
        let now = Instant::now();
        let mut state = chosen(now);
        state.cover_save();
        let request = uploads(&mut state)[0];
        uploaded(&mut state, request, Ok(()), now);
        assert!(state.cover().is_none());
        assert!(state.cover_over(LIST_URI).is_some());

        // Spotify is asked a little later, and still has the old one.
        assert_eq!(state.cover_deadline(), Some(now + ASK));
        let now = now + ASK;
        state.tick(now);
        let asked = |command: &Command| matches!(command, Command::Api(ApiRequest::Playlist { id, .. }) if id == "abc");
        assert!(commands(&mut state).iter().any(asked));
        let playlist = |name: &str| ApiResponse::Playlist {
            id: "abc".to_string(),
            generation: 0,
            result: Ok(Playlist {
                id: "abc".to_string(),
                images: images(&[name]),
                ..Playlist::default()
            }),
        };
        state.event(Event::Api(Box::new(playlist("old"))), now);
        let check = |command: &Command| matches!(command, Command::CheckPlaylistCover { .. });
        assert!(!commands(&mut state).iter().any(check));
        assert!(state.cover_over(LIST_URI).is_some());

        // Then it has another, which is compared with what was sent.
        state.event(Event::Api(Box::new(playlist("new"))), now);
        assert!(commands(&mut state).iter().any(check));
        let checked = Event::PlaylistCoverChecked {
            id: "abc".to_string(),
            request,
            images: images(&["new"]),
            result: Ok(true),
        };
        state.event(checked, now);
        assert_eq!(state.cover_over(LIST_URI), None);
        let image = state.page.as_ref().unwrap().image.clone();
        assert_eq!(image.as_deref(), Some("https://i.scdn.co/image/new"));
        assert_eq!(state.cover_deadline(), None);
    }
}
