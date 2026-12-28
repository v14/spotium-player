//! Lists of the account that are plain sets of things: pins, artists not to
//! play, playlists left out of its taste, finished episodes. Spotify keeps
//! each as a set of its collection service, as it does the hidden songs.

use librespot_core::Session;
use librespot_protocol::collection2v2::{CollectionItem, WriteRequest};
use protobuf::Message;
use reqwest::Method;

use super::{Body, Client, Problem, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Set {
    Pins,
    HiddenArtists,
    LeftOut,
    Finished,
}

impl Set {
    pub const ALL: [Self; 4] = [
        Self::Pins,
        Self::HiddenArtists,
        Self::LeftOut,
        Self::Finished,
    ];

    /// Spotify's name for it.
    fn name(self) -> &'static str {
        match self {
            Self::Pins => "ylpin",
            Self::HiddenArtists => "artistban",
            Self::LeftOut => "ignoreinrecs",
            Self::Finished => "markedasfinished",
        }
    }
}

const PAGE: i32 = 500;
/// More pages than any account has: a set that never ends stops here.
const PAGES: usize = 40;
const PROTOBUF: &str = "application/vnd.collection-v2.spotify.proto";

/// Everything in a set, in the order Spotify shows it.
pub(super) async fn read(session: &Session, set: Set) -> Result<Vec<String>> {
    let mut items: Vec<CollectionItem> = Vec::new();
    let mut token = String::new();
    for _ in 0..PAGES {
        let page = session
            .spclient()
            .get_collection_page(set.name(), &token, PAGE)
            .await?;
        items.extend(page.items);
        if page.next_page_token.is_empty() || page.next_page_token == token {
            log::debug!("account: {} has {} items", set.name(), items.len());
            return Ok(kept(set, items, &session.username()));
        }
        token = page.next_page_token;
    }
    Err(Problem::new(format!("{} does not end", set.name())))
}

/// Pins stand in the order they were pinned, a new one last; the other sets
/// are newest first. Equal times go by address, so that every read agrees.
fn kept(set: Set, mut items: Vec<CollectionItem>, user: &str) -> Vec<String> {
    items.retain(|item| !item.is_removed && !item.uri.is_empty());
    for item in &mut items {
        item.uri = ours(&item.uri, user);
    }
    items.sort_by(|a, b| {
        let by_time = match set {
            Set::Pins => a.added_at.cmp(&b.added_at),
            _ => b.added_at.cmp(&a.added_at),
        };
        by_time.then_with(|| a.uri.cmp(&b.uri))
    });
    let mut uris: Vec<String> = Vec::with_capacity(items.len());
    for item in items {
        if !uris.contains(&item.uri) {
            uris.push(item.uri);
        }
    }
    uris
}

/// Puts something into a set or takes it out, only ever for a press.
pub(super) async fn write(client: &Client<'_>, set: Set, uri: &str, on: bool) -> Result<()> {
    let request = WriteRequest {
        username: client.username.clone(),
        set: set.name().to_string(),
        items: vec![CollectionItem {
            uri: theirs(uri, &client.username),
            added_at: if on {
                jiff::Timestamp::now().as_second()
            } else {
                0
            },
            is_removed: !on,
            ..Default::default()
        }],
        ..Default::default()
    };
    client
        .send(
            set.name(),
            Method::POST,
            &format!("{}/collection/v2/write", client.base),
            &[(super::ACCEPT_NAME, PROTOBUF)],
            Body::Bytes(PROTOBUF, request.write_to_bytes()?),
        )
        .await?;
    Ok(())
}

const LIKED: &str = "spotify:collection";
const YOUR_EPISODES: &str = "spotify:collection:your-episodes";

/// Spotify names the account's own places after the account.
fn theirs(uri: &str, user: &str) -> String {
    match uri {
        LIKED => format!("spotify:user:{user}:collection"),
        YOUR_EPISODES => format!("spotify:user:{user}:collection:your-episodes"),
        _ => match uri.strip_prefix("folder:") {
            Some(id) => format!("spotify:user:{user}:folder:{id}"),
            None => uri.to_string(),
        },
    }
}

fn ours(uri: &str, user: &str) -> String {
    let own = uri
        .strip_prefix("spotify:user:")
        .and_then(|rest| rest.strip_prefix(user))
        .and_then(|rest| rest.strip_prefix(':'));
    match own {
        Some("collection") => LIKED.to_string(),
        Some("collection:your-episodes") => YOUR_EPISODES.to_string(),
        Some(own) if own.starts_with("folder:") => own.to_string(),
        _ => uri.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Server;
    use super::*;

    fn item(uri: &str, added_at: i64) -> CollectionItem {
        CollectionItem {
            uri: uri.to_string(),
            added_at,
            ..Default::default()
        }
    }

    #[test]
    fn a_set_reads_newest_first_with_the_accounts_own_places() {
        let gone = CollectionItem {
            is_removed: true,
            ..item("spotify:album:gone", 9)
        };
        let items = vec![
            item("spotify:playlist:old", 1),
            gone,
            item("spotify:user:robin:folder:ab12", 3),
            item("spotify:user:robin:collection", 2),
            item("spotify:collection", 2),
            item("spotify:user:kim:folder:ff", 1),
        ];
        assert_eq!(
            kept(Set::LeftOut, items, "robin"),
            [
                "folder:ab12",
                "spotify:collection",
                "spotify:playlist:old",
                "spotify:user:kim:folder:ff",
            ]
        );
    }

    #[test]
    fn pins_read_in_the_order_they_were_pinned() {
        // Pinned one after the other: Liked Songs, Harbor, Attic, Lanterns.
        let items = vec![
            item("spotify:playlist:lanterns", 400),
            item("spotify:playlist:harbor", 200),
            item("spotify:user:robin:collection", 100),
            item("spotify:playlist:attic", 300),
        ];
        assert_eq!(
            kept(Set::Pins, items, "robin"),
            [
                "spotify:collection",
                "spotify:playlist:harbor",
                "spotify:playlist:attic",
                "spotify:playlist:lanterns",
            ]
        );
    }

    #[test]
    fn pins_of_the_same_second_read_the_same_every_time() {
        let mut items = vec![
            item("spotify:playlist:c", 5),
            item("spotify:playlist:a", 5),
            item("spotify:playlist:first", 1),
            item("spotify:playlist:b", 5),
        ];
        let read = kept(Set::Pins, items.clone(), "robin");
        assert_eq!(
            read,
            [
                "spotify:playlist:first",
                "spotify:playlist:a",
                "spotify:playlist:b",
                "spotify:playlist:c",
            ]
        );
        items.reverse();
        assert_eq!(kept(Set::Pins, items, "robin"), read);
    }

    #[tokio::test]
    async fn a_press_writes_one_item_of_one_set() {
        let server = Server::new(&[(200, ""), (200, "")]).await;
        let client = server.client();
        write(&client, Set::Pins, "folder:ab12", true)
            .await
            .unwrap();
        write(&client, Set::HiddenArtists, "spotify:artist:a", false)
            .await
            .unwrap();
        let sent = server.sent();
        assert_eq!(sent[0].line, "POST /collection/v2/write");
        assert!(sent[0].head.contains(&format!("content-type: {PROTOBUF}")));
        let first = WriteRequest::parse_from_bytes(&sent[0].body).unwrap();
        assert_eq!(
            (first.username.as_str(), first.set.as_str()),
            ("robin", "ylpin")
        );
        assert_eq!(first.items.len(), 1);
        assert_eq!(first.items[0].uri, "spotify:user:robin:folder:ab12");
        assert!(first.items[0].added_at > 0 && !first.items[0].is_removed);
        let second = WriteRequest::parse_from_bytes(&sent[1].body).unwrap();
        assert_eq!(second.set, "artistban");
        assert_eq!(second.items[0].uri, "spotify:artist:a");
        assert!(second.items[0].is_removed && second.items[0].added_at == 0);
    }
}
