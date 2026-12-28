//! Making, changing and deleting playlists. What the listener did shows at
//! once, and is held against lists of Spotify's that do not know of it yet.

use std::time::{Duration, Instant};

use spotium_engine::session_reads::RemovedRow;

use super::*;
use crate::page::Move;

/// How long Spotify's lists may trail a change it has accepted.
const CATCHES_UP: Duration = Duration::from_secs(30);
/// The most songs Spotify takes at once.
const AT_ONCE: usize = 100;

enum Change {
    Add {
        name: String,
        uris: Vec<String>,
        at: Option<u32>,
    },
    Remove(Vec<RemovedRow>),
    Move(Move),
}

struct Edit {
    change: Change,
    /// Whether the page shows it already.
    shown: bool,
}

/// A name, description or visibility of the listener's.
struct Details {
    name: Option<String>,
    description: Option<String>,
    public: Option<bool>,
    before: Playlist,
    unanswered: u32,
    until: Option<Instant>,
}

/// A playlist put in the library or taken out of it.
struct Listed {
    on: bool,
    playlist: Playlist,
    at: usize,
    until: Option<Instant>,
}

struct New {
    name: String,
    uris: Vec<String>,
    public: bool,
    /// Where the listener was: gone from there, the playlist does not open.
    place: String,
}

#[derive(Default)]
pub(super) struct Playlists {
    /// Changes to the songs of each playlist. Each counts its positions after
    /// the one before, so only the first is with Spotify.
    edits: HashMap<String, VecDeque<Edit>>,
    details: HashMap<String, Details>,
    listed: HashMap<String, Listed>,
    /// Only the first is with Spotify: the answer does not say for which.
    new: VecDeque<New>,
}

fn lasts(until: Option<Instant>, now: Instant) -> bool {
    until.is_none_or(|until| now < until)
}

/// The steps that bring rows together in front of what is at `to`. Rows next
/// to each other go in one step.
fn moves(positions: &BTreeSet<usize>, to: usize) -> Vec<Move> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &at in positions {
        match runs.last_mut() {
            Some((from, count)) if *from + *count == at => *count += 1,
            _ => runs.push((at, 1)),
        }
    }
    // A run around the place is one that starts before it and one after.
    let (mut above, mut below) = (Vec::new(), Vec::new());
    for (from, count) in runs {
        let before = to.saturating_sub(from).min(count);
        if before > 0 {
            above.push((from, before));
        }
        if before < count {
            below.push((from + before, count - before));
        }
    }
    let mut steps = Vec::new();
    // The nearest first: the others are still where they were then.
    let mut before = to;
    for (from, count) in above.into_iter().rev() {
        if from + count != before {
            steps.push(Move {
                from,
                count,
                before,
            });
        }
        before -= count;
    }
    let mut before = to;
    for (from, count) in below {
        if from != before {
            steps.push(Move {
                from,
                count,
                before,
            });
        }
        before += count;
    }
    steps
}

impl State {
    fn kept(&self, id: &str) -> Option<&Page> {
        let mut pages = self.page.iter().chain(&self.recent);
        pages.find(|page| page.kind == Kind::Playlist && page.id == id)
    }

    pub(super) fn kept_page(&mut self, id: &str) -> Option<&mut Page> {
        self.page
            .iter_mut()
            .chain(&mut self.recent)
            .find(|page| page.kind == Kind::Playlist && page.id == id)
    }

    fn is_open(&self, id: &str) -> bool {
        let page = self.page.as_ref();
        page.is_some_and(|page| page.kind == Kind::Playlist && page.id == id)
    }

    /// The playlist as the library or its page has it.
    pub(super) fn playlist(&mut self, id: &str) -> Option<Playlist> {
        let listed_one = self.library.playlists.iter().find(|p| p.id == id).cloned();
        listed_one.or_else(|| self.kept_page(id).map(|page| listed(page)))
    }

    // Its songs

    /// Changes the rows of a kept page; the playing row stays the same one.
    fn edit_rows(&mut self, id: &str, edit: impl FnOnce(&mut Page)) {
        let playing = self.player.position_in_page;
        let context = self.player.context.clone();
        let Some(page) = self.kept_page(id) else {
            return;
        };
        let row = playing
            .filter(|_| context.as_ref() == Some(&page.uri))
            .map(|position| page.row_id(position));
        edit(page);
        let place = row.as_ref().map(|row| page.row_position(row));
        if let Some(place) = place {
            self.player.position_in_page = place;
        }
        self.dirty.holding |= self.holding_shown();
        if self.is_open(id) {
            self.dirty.rows = Rows::All;
            self.dirty.page = true;
            self.dirty.player = true;
        }
    }

    fn push_edit(&mut self, id: &str, edit: Edit) {
        let edits = self.playlists.edits.entry(id.to_string()).or_default();
        edits.push_back(edit);
        if edits.len() == 1 {
            self.send_edit(id);
        }
        self.list_changed(&format!("spotify:playlist:{id}"));
    }

    /// Whether a song is on its way to a playlist whose page does not show it.
    pub(super) fn is_coming(&self, id: &str, uri: &str) -> bool {
        let mut edits = self.playlists.edits.get(id).into_iter().flatten();
        edits.any(|edit| {
            let adds = matches!(&edit.change, Change::Add { uris, .. }
                if uris.iter().any(|song| song == uri));
            adds && !edit.shown
        })
    }

    fn send_edit(&mut self, id: &str) {
        let Some(edit) = self.playlists.edits.get(id).and_then(VecDeque::front) else {
            return;
        };
        let playlist_id = id.to_string();
        let command = match &edit.change {
            Change::Add { name, uris, at } => Command::Api(ApiRequest::AddToPlaylist {
                playlist_id,
                playlist_name: name.clone(),
                uris: uris.clone(),
                position: *at,
            }),
            Change::Remove(rows) => Command::RemovePlaylistRows {
                playlist_id,
                rows: rows.clone(),
            },
            Change::Move(step) => Command::Api(ApiRequest::ReorderPlaylist {
                playlist_id,
                range_start: step.from as u32,
                range_length: step.count as u32,
                insert_before: step.before as u32,
                snapshot_id: None,
            }),
        };
        self.command(command);
    }

    /// `before`: a row of the playlist, for one that was read.
    pub fn playlist_add(&mut self, playlists: &[String], uris: &[String], before: Option<&str>) {
        let songs: Vec<String> = uris.iter().filter(|uri| is_song(uri)).cloned().collect();
        if songs.is_empty() {
            if !uris.is_empty() {
                self.say("Only songs and episodes go in a playlist", true);
            }
            return;
        }
        let press = self.adding_begins();
        for uri in playlists {
            let Some(id) = uri_id(uri).filter(|_| uri_kind(uri) == Some("playlist")) else {
                continue;
            };
            let name = self.playlist(id).map(|playlist| playlist.name);
            let name = name.filter(|name| !name.is_empty());
            let name = name.unwrap_or_else(|| "the playlist".to_string());
            self.add_unless_there(id, &name, songs.clone(), before, press);
        }
        self.adding_goes_on(press, None);
    }

    /// `empty`: the playlist is new, so what it holds is known. `before`: the
    /// row they go in front of, instead of last.
    pub(super) fn add_songs(
        &mut self,
        id: &str,
        name: &str,
        uris: &[String],
        empty: bool,
        before: Option<&str>,
    ) {
        let page = self.kept_page(id);
        let mut at = before.and_then(|row| page?.row_position(row));
        self.holds(id, uris, true);
        let me = self.session.user.as_ref().map(|user| user.id.clone());
        let day = jiff::Timestamp::now().strftime("%Y-%m-%dT%H:%M:%SZ");
        let day = day.to_string();
        for uris in uris.chunks(AT_ONCE) {
            let song = |uri| {
                let mut song = self.known_song(uri)?;
                song.added_at = Some(day.clone());
                song.added_by.clone_from(&me);
                Some(song)
            };
            let songs: Vec<Option<Song>> = uris.iter().map(|uri| song(uri)).collect();
            let sized = self
                .kept_page(id)
                .is_some_and(|page| empty || page.is_sized());
            // In the middle, the rows after them have to move.
            let shown = sized && (at.is_some() || songs.iter().all(Option::is_some));
            if shown {
                self.edit_rows(id, |page| page.insert(at.unwrap_or(page.total()), songs));
            }
            let change = Change::Add {
                name: name.to_string(),
                uris: uris.to_vec(),
                at: at.map(|at| at as u32),
            };
            self.push_edit(id, Edit { change, shown });
            at = at.map(|at| at + uris.len());
        }
    }

    /// Takes rows out of a playlist that was read, all at once.
    pub(super) fn remove_rows(&mut self, id: &str, rows: &[String]) {
        let Some(page) = self.kept(id).filter(|page| self.can_edit(page)) else {
            return;
        };
        let positions: BTreeSet<usize> = page.positions(rows).into_iter().collect();
        let mut copies: HashMap<&str, u32> = HashMap::new();
        let mut gone = Vec::new();
        for position in 0..page.total() {
            let Some(song) = page.song(position) else {
                continue;
            };
            let copy = copies.entry(&song.uri).or_default();
            if positions.contains(&position) {
                gone.push(RemovedRow {
                    uri: song.uri.clone(),
                    position: position as u32,
                    copy: *copy,
                });
            }
            *copy += 1;
        }
        if gone.is_empty() {
            return;
        }
        let positions = gone.iter().map(|row| row.position as usize).collect();
        let changes = gone.len().div_ceil(AT_ONCE);
        self.edit_rows(id, |page| page.remove(&positions, changes as u32));
        // From the end, so that the ones further up stay where they are.
        for rows in gone.rchunks(AT_ONCE) {
            let change = Change::Remove(rows.to_vec());
            self.push_edit(
                id,
                Edit {
                    change,
                    shown: true,
                },
            );
        }
    }

    /// Moves rows of the open playlist before another, or to the end. They
    /// keep their order.
    pub fn playlist_move(&mut self, rows: &[String], before: Option<&str>) {
        let Some(page) = self.page.as_ref().filter(|page| self.can_edit(page)) else {
            return;
        };
        let positions: BTreeSet<usize> = page.positions(rows).into_iter().collect();
        let to = before.map_or(Some(page.total()), |row| page.row_position(row));
        let Some(to) = to.filter(|_| !positions.is_empty()) else {
            return;
        };
        if !page.in_own_order() {
            self.say("Show the playlist in its own order to move songs", false);
            return;
        }
        let moves = moves(&positions, to);
        if moves.is_empty() {
            return;
        }
        let id = page.id.clone();
        self.edit_rows(&id, |page| page.reorder(&moves));
        for step in moves {
            self.push_edit(
                &id,
                Edit {
                    change: Change::Move(step),
                    shown: true,
                },
            );
        }
    }

    /// Spotify answered for the change it was sent.
    pub(super) fn playlist_songs_changed(
        &mut self,
        id: &str,
        result: Result<Option<String>, ApiError>,
        now: Instant,
    ) {
        let Some(edits) = self.playlists.edits.get_mut(id) else {
            return;
        };
        let Some(edit) = edits.pop_front() else {
            return;
        };
        let whole = match result {
            Ok(snapshot) => {
                let settled = self
                    .kept_page(id)
                    .is_none_or(|page| edit.shown && page.editing > 0);
                if settled {
                    self.edit_rows(id, |page| page.edited(snapshot, true));
                }
                settled
            }
            Err(error) => {
                // Those after it counted on it.
                let later = self.playlists.edits.remove(id).unwrap_or_default();
                for edit in std::iter::once(edit).chain(later) {
                    if let Change::Add { uris, .. } = &edit.change {
                        self.holds(id, uris, false);
                    }
                }
                self.edit_rows(id, |page| page.edited(None, false));
                self.say(words(&error), true);
                false
            }
        };
        if !whole && let Some(page) = self.kept_page(id) {
            page.distrust();
        }
        if self.playlists.edits.get(id).is_some_and(|e| !e.is_empty()) {
            self.send_edit(id);
            return;
        }
        self.playlists.edits.remove(id);
        self.list_settled(&format!("spotify:playlist:{id}"));
        if self.is_open(id) {
            if self.page.as_ref().is_some_and(|page| page.is_stale(now)) {
                self.refresh_page(now);
            }
            self.load_more();
        }
    }

    // Itself

    pub fn playlist_new(&mut self, name: &str, uris: &[String], public: bool) {
        let name = match name.trim() {
            "" => "New playlist",
            name => name,
        };
        self.playlists.new.push_back(New {
            name: name.to_string(),
            uris: uris.to_vec(),
            public,
            place: self.nav.uri.clone(),
        });
        if self.playlists.new.len() == 1 {
            self.send_new();
        }
    }

    fn send_new(&mut self) {
        if let Some(new) = self.playlists.new.front() {
            let (name, public) = (new.name.clone(), new.public);
            self.api(ApiRequest::CreatePlaylist {
                name,
                public,
                description: String::new(),
            });
        }
    }

    pub(super) fn playlist_created(&mut self, result: Result<Playlist, ApiError>, now: Instant) {
        let Some(new) = self.playlists.new.pop_front() else {
            return;
        };
        self.send_new();
        let playlist = match result {
            Ok(playlist) => playlist,
            Err(error) => {
                self.say(words(&error), true);
                return;
            }
        };
        let (id, uri) = (playlist.id.clone(), playlist.uri.clone());
        self.playlists.listed.insert(
            id.clone(),
            Listed {
                on: true,
                playlist,
                at: 0,
                until: Some(now + CATCHES_UP),
            },
        );
        self.hold_playlists(now);
        self.library_changed();
        if self.nav.uri == new.place {
            self.open(&uri, now);
        }
        let songs: Vec<String> = new.uris.into_iter().filter(|uri| is_song(uri)).collect();
        self.add_songs(&id, &new.name, &songs, true, None);
        if self.engine_ready {
            self.command(Command::Rootlist);
        }
    }

    pub fn playlist_edit(
        &mut self,
        uri: &str,
        name: Option<&str>,
        description: Option<&str>,
        public: Option<bool>,
        now: Instant,
    ) {
        let Some(id) = uri_id(uri).filter(|_| uri_kind(uri) == Some("playlist")) else {
            return;
        };
        let Some(before) = self.playlist(id) else {
            return;
        };
        let name = name.map(str::trim).filter(|name| !name.is_empty());
        let (name, description) = (name.map(str::to_string), description.map(str::to_string));
        if name.is_none() && description.is_none() && public.is_none() {
            return;
        }
        let held = self.playlists.details.entry(id.to_string());
        let held = held.or_insert_with(|| Details {
            name: None,
            description: None,
            public: None,
            before: before.clone(),
            unanswered: 0,
            until: None,
        });
        if held.unanswered == 0 {
            held.before = before;
        }
        held.name = name.clone().or(held.name.take());
        held.description = description.clone().or(held.description.take());
        held.public = public.or(held.public);
        held.unanswered += 1;
        held.until = None;
        self.hold_playlists(now);
        self.library_changed();
        self.api(ApiRequest::UpdatePlaylist {
            id: id.to_string(),
            name,
            description,
            public,
        });
    }

    pub(super) fn playlist_updated(
        &mut self,
        id: &str,
        result: Result<(), ApiError>,
        now: Instant,
    ) {
        let Some(held) = self.playlists.details.get_mut(id) else {
            return;
        };
        match result {
            Ok(()) => {
                held.unanswered = held.unanswered.saturating_sub(1);
                if held.unanswered == 0 {
                    held.until = Some(now + CATCHES_UP);
                }
            }
            Err(error) => {
                if let Some(held) = self.playlists.details.remove(id) {
                    let before = held.before;
                    self.describe_playlist(
                        id,
                        Some(&before.name),
                        Some(before.description.as_deref().unwrap_or_default()),
                        before.public,
                    );
                    self.library_changed();
                }
                self.say(words(&error), true);
            }
        }
    }

    fn describe_playlist(
        &mut self,
        id: &str,
        name: Option<&str>,
        description: Option<&str>,
        public: Option<bool>,
    ) {
        if let Some(playlist) = self.library.playlists.iter_mut().find(|p| p.id == id) {
            if let Some(name) = name {
                playlist.name = name.to_string();
            }
            if let Some(text) = description {
                playlist.description = Some(text.to_string());
            }
            playlist.public = public.or(playlist.public);
        }
        if let Some(page) = self.kept_page(id) {
            page.describe_as(name, description, public);
            self.dirty.page = true;
        }
    }

    pub fn playlist_delete(&mut self, uri: &str, now: Instant) {
        let Some(id) = uri_id(uri).filter(|_| uri_kind(uri) == Some("playlist")) else {
            return;
        };
        self.follow_playlist(id, false, now);
        self.forget_place(uri, now);
    }

    /// Puts a playlist in the library, or takes it out: of one's own, that
    /// deletes it.
    pub(super) fn follow_playlist(&mut self, id: &str, on: bool, now: Instant) {
        let Some(playlist) = self.playlist(id) else {
            return;
        };
        let at = self.library.playlists.iter().position(|p| p.id == id);
        let listed = Listed {
            on,
            playlist,
            at: at.unwrap_or(0),
            until: None,
        };
        self.playlists.listed.insert(id.to_string(), listed);
        self.hold_playlists(now);
        self.library_changed();
        self.api(ApiRequest::FollowPlaylist {
            id: id.to_string(),
            follow: on,
        });
    }

    pub(super) fn playlist_followed(
        &mut self,
        id: &str,
        followed: bool,
        result: Result<(), ApiError>,
        now: Instant,
    ) {
        let error = match result {
            Ok(()) => {
                if let Some(listed) = self.playlists.listed.get_mut(id)
                    && listed.on == followed
                {
                    listed.until = Some(now + CATCHES_UP);
                }
                self.read_library();
                return;
            }
            Err(error) => error,
        };
        self.say(words(&error), true);
        // A later press may be on its way still.
        let latest = self.playlists.listed.get(id);
        if latest.is_some_and(|listed| listed.on == followed)
            && let Some(listed) = self.playlists.listed.remove(id)
        {
            let playlists = &mut self.library.playlists;
            playlists.retain(|playlist| playlist.id != id);
            if !followed {
                let at = listed.at.min(playlists.len());
                playlists.insert(at, listed.playlist);
            }
            self.library_changed();
        }
    }

    /// Lays what the listener did over the playlists Spotify named.
    pub(super) fn hold_playlists(&mut self, now: Instant) {
        let mut held = std::mem::take(&mut self.playlists.listed);
        held.retain(|_, listed| lasts(listed.until, now));
        for (id, listed) in &held {
            let playlists = &mut self.library.playlists;
            if !listed.on {
                playlists.retain(|playlist| playlist.id != *id);
            } else if !playlists.iter().any(|playlist| playlist.id == *id) {
                playlists.insert(0, listed.playlist.clone());
            }
        }
        self.playlists.listed = held;
        let mut details = std::mem::take(&mut self.playlists.details);
        details.retain(|_, details| lasts(details.until, now));
        for (id, held) in &details {
            let (name, text) = (held.name.as_deref(), held.description.as_deref());
            self.describe_playlist(id, name, text, held.public);
        }
        self.playlists.details = details;
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::tests::*;
    use super::*;
    use spotium_engine::api::models::{Page as Found, User};

    /// The four songs of a playlist of the listener's.
    pub fn mine(now: Instant) -> State {
        let mut state = opened(now);
        state.session.user = Some(User {
            id: "me".to_string(),
            ..User::default()
        });
        library(&mut state, &["abc", "other"], now);
        commands(&mut state);
        state
    }

    fn playlist(id: &str) -> Playlist {
        let mut playlist = Playlist {
            id: id.to_string(),
            uri: format!("spotify:playlist:{id}"),
            name: id.to_uppercase(),
            ..Playlist::default()
        };
        playlist.owner.id = Some("me".to_string());
        playlist
    }

    fn library(state: &mut State, ids: &[&str], now: Instant) {
        let answer = ApiResponse::MyPlaylists {
            offset: 0,
            generation: state.library.generation,
            result: Ok(Found {
                items: ids.iter().map(|id| playlist(id)).collect(),
                total: ids.len() as u32,
                ..Found::default()
            }),
        };
        state.event(Event::Api(Box::new(answer)), now);
        if let Some(page) = &mut state.page {
            page.owner_id = Some("me".to_string());
        }
    }

    fn listed_names(state: &State) -> Vec<&str> {
        let playlists = state.library.playlists.iter();
        playlists.map(|playlist| playlist.name.as_str()).collect()
    }

    pub fn rows(state: &State) -> String {
        let page = state.page.as_ref().unwrap();
        let songs = page.view().into_iter().map(|at| page.song(at).unwrap());
        songs.map(|song| song.name.as_str()).collect()
    }

    pub fn answered(state: &mut State, result: Result<(), ()>, now: Instant) {
        let answer = ApiResponse::PlaylistItemsChanged {
            id: "abc".to_string(),
            message: String::new(),
            result: result
                .map(|()| Some("new".to_string()))
                .map_err(|()| ApiError::Network("away".to_string())),
        };
        state.event(Event::Api(Box::new(answer)), now);
    }

    /// Edits as they were sent: rows as position, song and copy.
    pub fn sent(state: &mut State) -> Vec<String> {
        commands(state)
            .into_iter()
            .filter_map(|command| match command {
                Command::RemovePlaylistRows { rows, .. } => {
                    let row = |row: &RemovedRow| {
                        format!("{}{}.{}", row.position, uri_id(&row.uri).unwrap(), row.copy)
                    };
                    let rows: Vec<String> = rows.iter().map(row).collect();
                    Some(format!("-{}", rows.join(",")))
                }
                Command::Api(ApiRequest::ReorderPlaylist {
                    range_start,
                    range_length,
                    insert_before,
                    ..
                }) => {
                    let more = (range_length > 1).then(|| format!("+{range_length}"));
                    let more = more.unwrap_or_default();
                    Some(format!("{range_start}{more}>{insert_before}"))
                }
                Command::Api(ApiRequest::AddToPlaylist {
                    playlist_id, uris, ..
                }) => Some(format!("{playlist_id}+{}", uris.len())),
                Command::Api(ApiRequest::CreatePlaylist { name, public, .. }) => {
                    let public = if public { "public " } else { "" };
                    Some(format!("new {public}{name}"))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn edits_show_at_once_and_go_to_spotify_one_by_one() {
        let now = Instant::now();
        let mut state = mine(now);
        state.play_row("r2", now);
        assert_eq!(state.playing_row(), Some(2));
        state.remove_rows("abc", &["r0".to_string()]);
        state.playlist_move(&["r3".to_string()], Some("r1"));
        state.playlist_add(
            &[LIST_URI.to_string()],
            &["spotify:track:b".to_string()],
            None,
        );
        assert_eq!(rows(&state), "dbc", "it has b already");
        state.duplicate_answer("all");
        assert_eq!(rows(&state), "dbcb");
        assert_eq!(state.playing_row(), Some(2), "still c");
        assert_eq!(sent(&mut state), ["-0a.0"]);
        answered(&mut state, Ok(()), now);
        assert_eq!(sent(&mut state), ["2>0"]);
        answered(&mut state, Ok(()), now);
        assert_eq!(sent(&mut state), ["abc+1"]);
        answered(&mut state, Ok(()), now);
        assert_eq!(rows(&state), "dbcb");
        state.remove_rows("abc", &["r4".to_string()]);
        assert_eq!(sent(&mut state), ["-3b.1"], "the second b");
    }

    #[test]
    fn a_refused_edit_comes_back_with_those_after_it() {
        let now = Instant::now();
        let mut state = mine(now);
        state.remove_rows("abc", &["r0".to_string()]);
        state.remove_rows("abc", &["r1".to_string()]);
        commands(&mut state);
        answered(&mut state, Err(()), now);
        assert_eq!(rows(&state), "abcd");
        assert!(state.notice.as_ref().unwrap().error);
        assert!(sent(&mut state).is_empty());
    }

    #[test]
    fn songs_read_before_an_edit_do_not_undo_it() {
        let now = Instant::now();
        let mut state = mine(now);
        state.retry_page(now);
        let generation = state.page.as_ref().unwrap().generation;
        let mut header = playlist("abc");
        header.snapshot_id = Some("later".to_string());
        let header = ApiResponse::Playlist {
            id: "abc".to_string(),
            generation,
            result: Ok(header),
        };
        state.event(Event::Api(Box::new(header)), now);
        state.remove_rows("abc", &["r0".to_string()]);
        let answer = ApiResponse::PlaylistItems {
            id: "abc".to_string(),
            offset: 0,
            generation,
            result: Ok(songs(&["a", "b", "c", "d"])),
        };
        state.event(Event::Api(Box::new(answer)), now);
        assert_eq!(rows(&state), "bcd");
    }

    #[test]
    fn a_new_playlist_opens_with_its_songs() {
        let now = Instant::now();
        let mut state = mine(now);
        state.playlist_new(" Mix ", &["spotify:track:b".to_string()], true);
        assert_eq!(sent(&mut state), ["new public Mix"]);
        let created = Playlist {
            name: "Mix".to_string(),
            ..playlist("mix")
        };
        let answer = ApiResponse::PlaylistCreated(Ok(created));
        state.event(Event::Api(Box::new(answer)), now);
        assert_eq!(state.nav.uri, "spotify:playlist:mix");
        assert_eq!(state.page.as_ref().unwrap().title, "Mix");
        assert_eq!(rows(&state), "b");
        assert_eq!(sent(&mut state), ["mix+1"]);
        // Spotify's list trails.
        library(&mut state, &["abc", "other"], now);
        assert_eq!(listed_names(&state), ["Mix", "ABC", "OTHER"]);
    }

    #[test]
    fn a_new_name_shows_at_once_and_goes_back_when_refused() {
        let now = Instant::now();
        let mut state = mine(now);
        state.playlist_edit(LIST_URI, Some("Road"), None, Some(true), now);
        assert_eq!(listed_names(&state), ["Road", "OTHER"]);
        assert_eq!(state.page.as_ref().unwrap().title, "Road");
        library(&mut state, &["abc", "other"], now);
        assert_eq!(listed_names(&state), ["Road", "OTHER"]);
        let answer = ApiResponse::PlaylistUpdated {
            id: "abc".to_string(),
            result: Err(ApiError::Network("away".to_string())),
        };
        state.event(Event::Api(Box::new(answer)), now);
        assert_eq!(listed_names(&state), ["ABC", "OTHER"]);
        assert_eq!(state.page.as_ref().unwrap().title, "ABC");
    }

    #[test]
    fn a_deleted_playlist_stays_gone_unless_refused() {
        let now = Instant::now();
        let mut state = mine(now);
        state.playlist_delete(LIST_URI, now);
        assert_eq!(listed_names(&state), ["OTHER"]);
        assert_ne!(state.nav.uri, LIST_URI);
        library(&mut state, &["abc", "other"], now);
        assert_eq!(listed_names(&state), ["OTHER"]);
        let answer = ApiResponse::PlaylistFollowChanged {
            id: "abc".to_string(),
            followed: false,
            result: Err(ApiError::Network("away".to_string())),
        };
        state.event(Event::Api(Box::new(answer)), now);
        assert_eq!(listed_names(&state), ["ABC", "OTHER"]);
    }
}
