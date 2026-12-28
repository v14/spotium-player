//! Folders, and the order of the sidebar. A change is made on the rows
//! Spotify gave, shown, and sent; the next one waits for its answer.

use spotium_engine::account::{FolderEdit, Place};

use super::*;

const CHANGED: &str = "Your sidebar changed meanwhile. Try again.";

/// Where a row goes: before another, or else last in a folder, or else last
/// of all.
#[derive(Clone, Debug, Default)]
pub struct Move {
    pub row: String,
    pub before: Option<String>,
    pub into: Option<String>,
}

#[derive(Default)]
pub(super) struct Folders {
    /// The rows as Spotify has them, without what is on its way.
    base: Vec<RootlistEntry>,
    /// Only the first is with Spotify.
    edits: VecDeque<FolderEdit>,
    /// Those it took. Rows read shortly after may not know of them.
    taken: Vec<(FolderEdit, Instant)>,
}

fn plain(id: &str) -> String {
    id.strip_prefix("folder:").unwrap_or(id).to_string()
}

fn name(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string())
}

impl State {
    pub fn can_edit_folders(&self) -> bool {
        self.library.rootlist.is_some()
    }

    pub fn folder_new(&mut self, text: &str, rows: &[String]) {
        let Some(name) = name(text) else { return };
        self.edit_folders(FolderEdit::New {
            id: format!("{:016x}", rand::random::<u64>()),
            name,
            rows: rows.to_vec(),
        });
    }

    pub fn folder_rename(&mut self, id: &str, text: &str) {
        let Some(name) = name(text) else { return };
        let id = plain(id);
        self.edit_folders(FolderEdit::Rename { id, name });
    }

    pub fn folder_delete(&mut self, id: &str) {
        self.edit_folders(FolderEdit::Delete { id: plain(id) });
    }

    pub fn sidebar_move(&mut self, to: Move) {
        let place = match (to.before, to.into) {
            (Some(row), _) => Place::Before(row),
            (None, Some(folder)) => Place::Into(plain(&folder)),
            (None, None) => Place::Last,
        };
        self.edit_folders(FolderEdit::Move {
            row: to.row,
            to: place,
        });
    }

    fn edit_folders(&mut self, edit: FolderEdit) {
        let Some(rootlist) = &mut self.library.rootlist else {
            return;
        };
        let Some(entries) = edit.applied(&rootlist.entries) else {
            self.say(CHANGED, true);
            self.command(Command::Rootlist);
            return;
        };
        if entries == rootlist.entries {
            return;
        }
        rootlist.entries = entries;
        self.account.folders.edits.push_back(edit);
        if self.account.folders.edits.len() == 1 {
            self.send_folder_edit();
        }
        self.dirty.playlists = true;
    }

    fn send_folder_edit(&mut self) {
        if let Some(edit) = self.account.folders.edits.front().cloned() {
            self.ask(Ask::Folder(edit));
        }
    }

    pub(super) fn folder_changed(&mut self, result: Result<Answer, Problem>, now: Instant) {
        let folders = &mut self.account.folders;
        let Some(edit) = folders.edits.pop_front() else {
            return;
        };
        match result {
            Ok(_) => {
                if let Some(rows) = edit.applied(&folders.base) {
                    folders.base = rows;
                }
                folders.taken.push((edit, now + CATCHES_UP));
                self.send_folder_edit();
            }
            Err(problem) => {
                // Those after it were made on its rows.
                folders.edits.clear();
                if let Some(rootlist) = &mut self.library.rootlist {
                    rootlist.entries.clone_from(&folders.base);
                }
                self.dirty.playlists = true;
                self.refused(&problem, "Your folders could not be changed");
                self.command(Command::Rootlist);
            }
        }
    }

    pub(in crate::state) fn rootlist_arrived(&mut self, mut rootlist: Rootlist, now: Instant) {
        let folders = &mut self.account.folders;
        folders.taken.retain(|(_, until)| now < *until);
        for (edit, _) in &folders.taken {
            if let Some(rows) = edit.applied(&rootlist.entries) {
                rootlist.entries = rows;
            }
        }
        folders.base.clone_from(&rootlist.entries);
        for edit in &folders.edits {
            if let Some(rows) = edit.applied(&rootlist.entries) {
                rootlist.entries = rows;
            }
        }
        self.library.rootlist = Some(rootlist);
        self.dirty.playlists = true;
        self.dirty.page = true;
        self.redraw(Key::Account);
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    const A: &str = "spotify:playlist:a";
    const B: &str = "spotify:playlist:b";

    fn arrive(state: &mut State, rows: &[&str], now: Instant) {
        let entries = rows
            .iter()
            .map(|row| match row.split_once('=') {
                Some((id, name)) => RootlistEntry::FolderStart {
                    id: id.to_string(),
                    name: name.to_string(),
                },
                None if *row == ")" => RootlistEntry::FolderEnd,
                None => RootlistEntry::Playlist(row.to_string()),
            })
            .collect();
        let rootlist = Rootlist {
            entries,
            ..Rootlist::default()
        };
        state.event(
            Event::Rootlist {
                result: Ok(rootlist),
            },
            now,
        );
    }

    fn rows(state: &State) -> String {
        let entries = &state.library.rootlist.as_ref().unwrap().entries;
        entries
            .iter()
            .map(|entry| match entry {
                RootlistEntry::Playlist(uri) => uri.rsplit(':').next().unwrap().to_string(),
                RootlistEntry::FolderStart { name, .. } => format!("{name}("),
                RootlistEntry::FolderEnd => ")".to_string(),
            })
            .collect::<Vec<_>>()
            .join(" ")
    }

    fn sent(state: &mut State) -> Vec<(u64, FolderEdit)> {
        asked(state)
            .into_iter()
            .filter_map(|(id, ask)| match ask {
                Ask::Folder(edit) => Some((id, edit)),
                _ => None,
            })
            .collect()
    }

    fn into(row: &str, folder: &str) -> Move {
        Move {
            row: row.to_string(),
            into: Some(folder.to_string()),
            ..Move::default()
        }
    }

    #[test]
    fn folder_changes_show_at_once_and_go_out_one_by_one() {
        let now = Instant::now();
        let mut state = opened(now);
        state.folder_new("Too early", &[]);
        assert!(sent(&mut state).is_empty());
        arrive(&mut state, &[A, B], now);
        state.folder_new(" Work ", &[B.to_string()]);
        assert_eq!(rows(&state), "Work( b ) a");
        let folder = match &state.library.rootlist.as_ref().unwrap().entries[0] {
            RootlistEntry::FolderStart { id, .. } => format!("folder:{id}"),
            _ => panic!("no folder"),
        };
        state.sidebar_move(into(A, &folder));
        state.folder_rename(&folder, "Play");
        assert_eq!(rows(&state), "Play( b a )");
        let first = sent(&mut state);
        assert_eq!(first.len(), 1);
        answer(&mut state, first[0].0, Ok(Answer::Done), now);
        let second = sent(&mut state);
        assert!(matches!(second.as_slice(), [(_, FolderEdit::Move { .. })]));
        // Spotify's answer from before all of it.
        arrive(&mut state, &[A, B], now);
        assert_eq!(rows(&state), "Play( b a )");
        // Refused: that one and the one after it are gone, the first stays.
        answer(&mut state, second[0].0, Err(problem()), now);
        assert_eq!(rows(&state), "Work( b ) a");
        assert!(failed(&state));
        assert!(sent(&mut state).is_empty());
        // Later, Spotify's word is the last one.
        arrive(&mut state, &[A, B], now + CATCHES_UP);
        assert_eq!(rows(&state), "a b");
    }

    #[test]
    fn what_cannot_be_done_says_so_and_reads_the_rows_again() {
        let now = Instant::now();
        let mut state = opened(now);
        arrive(&mut state, &["f=Work", A, ")", B], now);
        commands(&mut state);
        state.folder_delete("folder:gone");
        assert!(failed(&state));
        let out = commands(&mut state);
        assert!(matches!(out.as_slice(), [Command::Rootlist]));
        state.folder_delete("folder:f");
        assert_eq!(rows(&state), "a b");
        state.sidebar_move(Move {
            row: B.to_string(),
            before: Some(A.to_string()),
            into: None,
        });
        assert_eq!(rows(&state), "b a");
        // Where it is already.
        assert_eq!(sent(&mut state).len(), 1);
        state.sidebar_move(Move {
            row: A.to_string(),
            ..Move::default()
        });
        assert_eq!(state.account.folders.edits.len(), 2);
    }
}
