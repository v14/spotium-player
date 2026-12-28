//! Changes to the sidebar: folders, and the order of its rows. Spotify keeps
//! both in one list, the rootlist, where a folder is a pair of marks around
//! the playlists in it.
//!
//! A change is worked out against the list as it is at that moment, and sent
//! as steps by index. The app works the same change out on its own copy, so
//! the result shows at once.

use librespot_core::Session;
use librespot_protocol::playlist4_external::{
    Add, ChangeInfo, Delta, Item, ItemAttributes, ListChanges, Mov, Op, Rem, SelectedListContent,
    op,
};
use protobuf::{Message as _, MessageField};
use reqwest::Method;

use super::{Body, Client, Problem, Result, plain_id};
use crate::player::RootlistEntry;

/// A row is a playlist's URI, or `folder:` and a folder's id.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// A folder on top, with these rows in it.
    New {
        id: String,
        name: String,
        rows: Vec<String>,
    },
    Rename {
        id: String,
        name: String,
    },
    /// What is in it stays where it is.
    Delete {
        id: String,
    },
    Move {
        row: String,
        to: Place,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Before(String),
    /// Last in a folder, by its id.
    Into(String),
    Last,
}

impl Edit {
    /// The sidebar's rows after this change, or `None` when it cannot be
    /// made on them.
    pub fn applied(&self, rows: &[RootlistEntry]) -> Option<Vec<RootlistEntry>> {
        let mut open = Vec::new();
        let marks: Vec<Mark> = rows
            .iter()
            .map(|row| match row {
                RootlistEntry::Playlist(uri) => Mark::Row(uri.clone()),
                RootlistEntry::FolderStart { id, name } => {
                    open.push(id.clone());
                    Mark::Open(id.clone(), name.clone())
                }
                RootlistEntry::FolderEnd => Mark::Close(open.pop().unwrap_or_default()),
            })
            .collect();
        let (after, _) = plan(marks, self)?;
        Some(
            after
                .into_iter()
                .map(|mark| match mark {
                    Mark::Row(uri) => RootlistEntry::Playlist(uri),
                    Mark::Open(id, name) => RootlistEntry::FolderStart { id, name },
                    Mark::Close(_) => RootlistEntry::FolderEnd,
                })
                .collect(),
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Mark {
    Row(String),
    Open(String, String),
    Close(String),
}

impl Mark {
    fn read(uri: &str) -> Self {
        if let Some(id) = uri.strip_prefix("spotify:end-group:") {
            return Self::Close(id.to_string());
        }
        match uri.strip_prefix("spotify:start-group:") {
            Some(rest) => {
                let (id, name) = rest.split_once(':').unwrap_or((rest, ""));
                Self::Open(id.to_string(), name.to_string())
            }
            None => Self::Row(uri.to_string()),
        }
    }

    /// Only for marks that were not read: a name is written encoded.
    fn uri(&self) -> String {
        match self {
            Self::Row(uri) => uri.clone(),
            Self::Open(id, name) => format!(
                "spotify:start-group:{id}:{}",
                urlencoding::encode(name).replace("%20", "+")
            ),
            Self::Close(id) => format!("spotify:end-group:{id}"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    Add {
        at: usize,
        marks: Vec<Mark>,
    },
    Remove {
        at: usize,
    },
    /// Always upwards: whether `to` counts the rows that leave from above it
    /// is then no question.
    Move {
        from: usize,
        len: usize,
        to: usize,
    },
}

fn take(marks: &mut Vec<Mark>, step: &Step) {
    match step {
        Step::Add { at, marks: new } => {
            marks.splice(at..at, new.iter().cloned());
        }
        Step::Remove { at } => {
            marks.remove(*at);
        }
        Step::Move { from, len, to } => marks[*to..from + len].rotate_right(*len),
    }
}

/// Where a row is, and how many entries it spans.
fn span(marks: &[Mark], row: &str) -> Option<(usize, usize)> {
    let Some(folder) = row.strip_prefix("folder:") else {
        let at = marks
            .iter()
            .position(|mark| matches!(mark, Mark::Row(uri) if uri == row))?;
        return Some((at, 1));
    };
    let start = marks
        .iter()
        .position(|mark| matches!(mark, Mark::Open(id, _) if id == folder))?;
    let len = marks[start..]
        .iter()
        .position(|mark| matches!(mark, Mark::Close(id) if id == folder))?;
    Some((start, len + 1))
}

/// The rows after the change, and the steps that lead there.
fn plan(mut marks: Vec<Mark>, edit: &Edit) -> Option<(Vec<Mark>, Vec<Step>)> {
    let mut steps = Vec::new();
    match edit {
        Edit::New { id, name, rows } => {
            if span(&marks, &format!("folder:{id}")).is_some() {
                return None;
            }
            let add = Step::Add {
                at: 0,
                marks: vec![
                    Mark::Open(id.clone(), name.clone()),
                    Mark::Close(id.clone()),
                ],
            };
            take(&mut marks, &add);
            steps.push(add);
            for row in rows {
                let to = Place::Into(id.clone());
                if span(&marks, row).is_some() {
                    shift(&mut marks, &mut steps, row, &to)?;
                }
            }
        }
        Edit::Rename { id, name } => {
            let (at, _) = span(&marks, &format!("folder:{id}"))?;
            for step in [
                Step::Remove { at },
                Step::Add {
                    at,
                    marks: vec![Mark::Open(id.clone(), name.clone())],
                },
            ] {
                take(&mut marks, &step);
                steps.push(step);
            }
        }
        Edit::Delete { id } => {
            let (at, len) = span(&marks, &format!("folder:{id}"))?;
            for step in [Step::Remove { at: at + len - 1 }, Step::Remove { at }] {
                take(&mut marks, &step);
                steps.push(step);
            }
        }
        Edit::Move { row, to } => shift(&mut marks, &mut steps, row, to)?,
    }
    Some((marks, steps))
}

fn shift(marks: &mut Vec<Mark>, steps: &mut Vec<Step>, row: &str, to: &Place) -> Option<()> {
    let (from, len) = span(marks, row)?;
    let to = match to {
        Place::Before(other) => span(marks, other)?.0,
        Place::Into(folder) => {
            let (at, len) = span(marks, &format!("folder:{folder}"))?;
            at + len - 1
        }
        Place::Last => marks.len(),
    };
    if to > from && to < from + len {
        // A folder does not go into itself.
        return None;
    }
    let step = if to < from {
        Step::Move { from, len, to }
    } else if to > from + len {
        Step::Move {
            from: from + len,
            len: to - from - len,
            to: from,
        }
    } else {
        return Some(());
    };
    take(marks, &step);
    steps.push(step);
    Some(())
}

/// Makes one change of the listener's, once. One that finds the list changed
/// by another device meanwhile is refused with HTTP 409.
pub(super) async fn change(session: &Session, client: &Client<'_>, edit: &Edit) -> Result<()> {
    if let Edit::New { id, .. } | Edit::Rename { id, .. } | Edit::Delete { id } = edit {
        plain_id(id)?;
    }
    let (revision, items) = read(session).await?;
    let marks = items.iter().map(|item| Mark::read(item.uri())).collect();
    let (_, steps) =
        plan(marks, edit).ok_or_else(|| Problem::new("the sidebar has changed meanwhile"))?;
    log::debug!(
        "folders: {} rows, the change takes {} steps",
        items.len(),
        steps.len()
    );
    if steps.is_empty() {
        return Ok(());
    }
    let changes = changes(
        revision,
        &client.username,
        jiff::Timestamp::now().as_millisecond(),
        &items,
        &steps,
    );
    send(client, &changes).await
}

async fn send(client: &Client<'_>, changes: &ListChanges) -> Result<()> {
    const PROTOBUF: &str = "application/x-protobuf";
    let endpoint = format!(
        "{}/playlist/v2/user/{}/rootlist/changes",
        client.base,
        urlencoding::encode(&client.username)
    );
    client
        .send(
            "a change of the sidebar",
            Method::POST,
            &endpoint,
            &[(super::ACCEPT_NAME, PROTOBUF)],
            Body::Bytes(PROTOBUF, changes.write_to_bytes()?),
        )
        .await?;
    Ok(())
}

/// The whole list and its revision, without what each playlist is.
async fn read(session: &Session) -> Result<(Vec<u8>, Vec<Item>)> {
    const PAGE: usize = 500;
    let mut revision: Option<Vec<u8>> = None;
    let mut items = Vec::new();
    loop {
        let answer = session
            .spclient()
            .get_rootlist(items.len(), Some(PAGE))
            .await?;
        let mut list = SelectedListContent::parse_from_bytes(&answer)?;
        let page = list.take_revision();
        if page.is_empty() || revision.as_ref().is_some_and(|known| *known != page) {
            return Err(Problem::new("the sidebar's revision could not be read"));
        }
        revision = Some(page);
        let truncated = list.contents.truncated();
        let length = usize::try_from(list.length()).unwrap_or_default();
        let rows = list
            .contents
            .take()
            .map(|contents| contents.items)
            .unwrap_or_default();
        let none = rows.is_empty();
        items.extend(rows);
        if !truncated && items.len() >= length {
            return Ok((revision.unwrap_or_default(), items));
        }
        if none {
            return Err(Problem::new("the sidebar could not be read to its end"));
        }
    }
}

fn changes(
    revision: Vec<u8>,
    user: &str,
    now_ms: i64,
    items: &[Item],
    steps: &[Step],
) -> ListChanges {
    // What each removal removes, for Spotify to check it against.
    let mut uris: Vec<String> = items.iter().map(|item| item.uri().to_string()).collect();
    let ops = steps
        .iter()
        .map(|step| {
            let mut op = Op::new();
            match step {
                Step::Add { at, marks } => {
                    let mut add = Add::new();
                    add.set_from_index(*at as i32);
                    for mark in marks.iter().rev() {
                        uris.insert(*at, mark.uri());
                    }
                    add.items = marks
                        .iter()
                        .map(|mark| {
                            let mut item = Item::new();
                            item.set_uri(mark.uri());
                            let mut attributes = ItemAttributes::new();
                            attributes.set_timestamp(now_ms);
                            item.attributes = MessageField::some(attributes);
                            item
                        })
                        .collect();
                    op.set_kind(op::Kind::ADD);
                    op.add = MessageField::some(add);
                }
                Step::Remove { at } => {
                    let mut item = Item::new();
                    item.set_uri(uris.remove(*at));
                    let mut rem = Rem::new();
                    rem.set_from_index(*at as i32);
                    rem.set_length(1);
                    rem.items.push(item);
                    op.set_kind(op::Kind::REM);
                    op.rem = MessageField::some(rem);
                }
                Step::Move { from, len, to } => {
                    uris[*to..from + len].rotate_right(*len);
                    let mut mov = Mov::new();
                    mov.set_from_index(*from as i32);
                    mov.set_length(*len as i32);
                    mov.set_to_index(*to as i32);
                    op.set_kind(op::Kind::MOV);
                    op.mov = MessageField::some(mov);
                }
            }
            op
        })
        .collect();
    let mut info = ChangeInfo::new();
    info.set_user(user.to_string());
    info.set_timestamp(now_ms);
    let mut delta = Delta::new();
    delta.ops = ops;
    delta.info = MessageField::some(info);
    let mut changes = ListChanges::new();
    changes.set_base_revision(revision);
    changes.deltas.push(delta);
    changes
}

#[cfg(test)]
mod tests {
    use super::super::tests::Server;
    use super::*;

    /// `a` and `z` on their own, `b` and `c` in a folder with another in it.
    const LIST: [&str; 9] = [
        "spotify:playlist:a",
        "spotify:start-group:f1:Late+nights",
        "spotify:playlist:b",
        "spotify:start-group:f2:In%3Aside",
        "spotify:playlist:d",
        "spotify:end-group:f2",
        "spotify:playlist:c",
        "spotify:end-group:f1",
        "spotify:playlist:z",
    ];

    /// The sidebar as text, `(` and `)` around a folder.
    fn drawn(rows: &[RootlistEntry]) -> String {
        rows.iter()
            .map(|row| match row {
                RootlistEntry::Playlist(uri) => uri.replace("spotify:playlist:", ""),
                RootlistEntry::FolderStart { name, .. } => format!("{name}("),
                RootlistEntry::FolderEnd => ")".to_string(),
            })
            .collect()
    }

    fn after(edit: &Edit) -> Option<String> {
        let list: Vec<String> = LIST.iter().map(ToString::to_string).collect();
        let shown = edit.applied(&crate::player::parse_rootlist(&list))?;
        // The steps sent to Spotify lead to the same list.
        let (marks, steps) = plan(LIST.iter().map(|uri| Mark::read(uri)).collect(), edit)?;
        let mut replayed: Vec<Mark> = LIST.iter().map(|uri| Mark::read(uri)).collect();
        for step in &steps {
            if let Step::Move { from, to, .. } = step {
                assert!(to < from, "moves go upwards");
            }
            take(&mut replayed, step);
        }
        assert_eq!(replayed, marks);
        assert_eq!(marks.len(), shown.len());
        Some(drawn(&shown))
    }

    fn shifted(row: &str, to: Place) -> Option<String> {
        after(&Edit::Move {
            row: row.to_string(),
            to,
        })
    }

    #[test]
    fn rows_and_whole_folders_move() {
        let before = |row: &str| Place::Before(row.to_string());
        let into = |id: &str| Place::Into(id.to_string());
        let list = "aLate nights(bIn:side(d)c)z";
        assert_eq!(
            shifted("spotify:playlist:z", before("spotify:playlist:a")).unwrap(),
            "zaLate nights(bIn:side(d)c)"
        );
        assert_eq!(
            shifted("spotify:playlist:a", Place::Last).unwrap(),
            "Late nights(bIn:side(d)c)za"
        );
        assert_eq!(
            shifted("spotify:playlist:a", into("f2")).unwrap(),
            "Late nights(bIn:side(da)c)z"
        );
        assert_eq!(
            shifted("folder:f1", before("spotify:playlist:a")).unwrap(),
            "Late nights(bIn:side(d)c)az"
        );
        assert_eq!(
            shifted("folder:f2", Place::Last).unwrap(),
            "aLate nights(bc)zIn:side(d)"
        );
        // Where it already is.
        assert_eq!(
            shifted("spotify:playlist:z", Place::Last).as_deref(),
            Some(list)
        );
        assert_eq!(shifted("folder:f1", into("f2")), None);
        assert_eq!(shifted("folder:f1", before("spotify:playlist:b")), None);
        assert_eq!(shifted("spotify:playlist:gone", Place::Last), None);
    }

    #[test]
    fn a_folder_is_made_renamed_and_deleted() {
        let new = Edit::New {
            id: "ab12".into(),
            name: "New".into(),
            rows: vec![
                "spotify:playlist:z".into(),
                "spotify:playlist:gone".into(),
                "spotify:playlist:d".into(),
            ],
        };
        assert_eq!(after(&new).unwrap(), "New(zd)aLate nights(bIn:side()c)");
        let rename = Edit::Rename {
            id: "f1".into(),
            name: "Mornings".into(),
        };
        assert_eq!(after(&rename).unwrap(), "aMornings(bIn:side(d)c)z");
        assert_eq!(
            after(&Edit::Delete { id: "f1".into() }).unwrap(),
            "abIn:side(d)cz"
        );
        assert_eq!(after(&Edit::Delete { id: "f9".into() }), None);
    }

    #[tokio::test]
    async fn a_change_goes_out_once_as_steps_against_the_revision() {
        let server = Server::new(&[(409, "")]).await;
        let items: Vec<Item> = LIST
            .iter()
            .map(|uri| {
                let mut item = Item::new();
                item.set_uri(uri.to_string());
                item
            })
            .collect();
        let rename = Edit::Rename {
            id: "f1".into(),
            name: "Rock & roll: 1+1".into(),
        };
        let (_, steps) = plan(LIST.iter().map(|uri| Mark::read(uri)).collect(), &rename).unwrap();
        let changes = changes(b"rev".to_vec(), "robin", 5, &items, &steps);
        let problem = send(&server.client(), &changes).await.unwrap_err();
        assert_eq!(problem.status, Some(409));
        assert_eq!(
            server.lines(),
            ["POST /playlist/v2/user/robin/rootlist/changes"]
        );
        let sent = ListChanges::parse_from_bytes(&server.sent()[0].body).unwrap();
        assert_eq!(sent.base_revision(), b"rev");
        let ops = &sent.deltas[0].ops;
        assert_eq!(ops[0].kind(), op::Kind::REM);
        assert_eq!((ops[0].rem.from_index(), ops[0].rem.length()), (1, 1));
        assert_eq!(ops[0].rem.items[0].uri(), LIST[1]);
        assert_eq!(ops[1].kind(), op::Kind::ADD);
        assert_eq!(ops[1].add.from_index(), 1);
        assert_eq!(
            ops[1].add.items[0].uri(),
            "spotify:start-group:f1:Rock+%26+roll%3A+1%2B1"
        );
        assert_eq!(sent.deltas[0].info.user(), "robin");
    }
}
