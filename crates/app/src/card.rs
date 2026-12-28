//! A thing to open or play, as a shelf, the library or a search shows it.

use std::collections::HashSet;

use spotium_engine::api::models::{
    Album, Artist, Episode, Image, Playlist, Show, Track, pick_image,
};
use spotium_engine::i18n::Locale;
use spotium_engine::kept::Found;
use spotium_engine::places;

use crate::page::{LIKED, LOCAL};

const IMAGE: u32 = 300;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CardKind {
    #[default]
    Playlist,
    Album,
    Artist,
    Show,
    Episode,
    Song,
    Liked,
    Genre,
    Person,
    Concert,
    Venue,
    /// A page on the web.
    Link,
    Credit,
    Chapter,
    Town,
    Local,
}

impl CardKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Playlist => "playlist",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::Show => "show",
            Self::Episode => "episode",
            Self::Song => "song",
            Self::Liked => "liked",
            Self::Genre => "genre",
            Self::Person => "person",
            Self::Concert => "concert",
            Self::Venue => "venue",
            Self::Link => "link",
            Self::Credit => "credit",
            Self::Chapter => "chapter",
            Self::Town => "town",
            Self::Local => "local",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub uri: String,
    pub kind: CardKind,
    pub title: String,
    pub subtitle: Option<String>,
    pub image: Option<String>,
    /// When it was put in the library, in milliseconds since 1970.
    pub added: Option<i64>,
    pub more: More,
}

/// What only some cards have.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct More {
    /// `#rrggbb`, of a tile.
    pub color: Option<String>,
    /// A page on the web.
    pub url: Option<String>,
    /// A second line.
    pub detail: Option<String>,
    /// Milliseconds since 1970.
    pub at: Option<i64>,
    pub duration_ms: Option<u64>,
    /// Where the listener stopped in an episode.
    pub progress_ms: Option<u64>,
    pub finished: Option<bool>,
    /// Where a chapter starts.
    pub seek_to: Option<u64>,
    pub fresh: bool,
}

fn image(images: &[Image]) -> Option<String> {
    pick_image(images, IMAGE).map(str::to_string)
}

/// The words that are there, with a dot between them.
fn dotted(words: &[&str]) -> Option<String> {
    let words: Vec<&str> = words
        .iter()
        .copied()
        .filter(|word| !word.is_empty())
        .collect();
    (!words.is_empty()).then(|| words.join(" · "))
}

/// The address, for lists Spotify sends without one.
fn address(uri: &str, kind: &str, id: &str) -> String {
    if uri.is_empty() && !id.is_empty() {
        format!("spotify:{kind}:{id}")
    } else {
        uri.to_string()
    }
}

/// Milliseconds since 1970 of one of Spotify's times.
pub fn millis(time: Option<&str>) -> Option<i64> {
    let time: jiff::Timestamp = time?.parse().ok()?;
    Some(time.as_millisecond())
}

impl Card {
    pub fn playlist(playlist: &Playlist) -> Self {
        Self {
            uri: address(&playlist.uri, "playlist", &playlist.id),
            kind: CardKind::Playlist,
            title: playlist.name.clone(),
            subtitle: dotted(&["Playlist", playlist.owner_name()]),
            image: image(&playlist.images),
            ..Self::default()
        }
    }

    fn of_album(album: &Album, subtitle: Option<String>) -> Self {
        Self {
            uri: address(&album.uri, "album", &album.id),
            kind: CardKind::Album,
            title: album.name.clone(),
            subtitle,
            image: image(&album.images),
            ..Self::default()
        }
    }

    /// An album among other things: who made it.
    pub fn album(album: &Album) -> Self {
        let kind = album.kind_label(Locale::English);
        let artists: Vec<&str> = album
            .artists
            .iter()
            .map(|artist| artist.name.as_str())
            .collect();
        Self::of_album(album, dotted(&[&kind, &artists.join(", ")]))
    }

    /// An album on its artist's page: when it came out.
    pub fn release(album: &Album) -> Self {
        let kind = album.kind_label(Locale::English);
        Self::of_album(album, dotted(&[&kind, album.year().unwrap_or_default()]))
    }

    pub fn artist(artist: &Artist) -> Self {
        Self {
            uri: address(&artist.uri, "artist", &artist.id),
            kind: CardKind::Artist,
            title: artist.name.clone(),
            subtitle: dotted(&["Artist"]),
            image: image(&artist.images),
            ..Self::default()
        }
    }

    pub fn show(show: &Show) -> Self {
        Self {
            uri: address(&show.uri, "show", &show.id),
            kind: CardKind::Show,
            title: show.name.clone(),
            subtitle: dotted(&["Podcast", show.publisher.as_str()]),
            image: image(&show.images),
            ..Self::default()
        }
    }

    pub fn episode(episode: &Episode, show: Option<&Show>) -> Self {
        let show = show.or(episode.show.as_ref());
        Self {
            uri: address(&episode.uri, "episode", &episode.id),
            kind: CardKind::Episode,
            title: episode.name.clone(),
            subtitle: dotted(&["Episode", show.map_or("", |show| show.name.as_str())]),
            image: image(&episode.images).or_else(|| show.and_then(|show| image(&show.images))),
            more: More {
                duration_ms: (episode.duration_ms > 0).then_some(episode.duration_ms.into()),
                progress_ms: episode.resume_ms().map(u64::from),
                finished: episode.resume_point.as_ref().map(|at| at.fully_played),
                ..More::default()
            },
            ..Self::default()
        }
    }

    pub fn song(track: &Track) -> Self {
        Self {
            uri: track.uri.clone(),
            kind: CardKind::Song,
            title: track.name.clone(),
            subtitle: dotted(&["Song", &track.artist_names()]),
            image: track.image(IMAGE).map(str::to_string),
            ..Self::default()
        }
    }

    pub fn liked() -> Self {
        Self {
            uri: LIKED.to_string(),
            kind: CardKind::Liked,
            title: "Liked Songs".to_string(),
            subtitle: dotted(&["Playlist"]),
            ..Self::default()
        }
    }

    pub fn local_files() -> Self {
        Self {
            uri: LOCAL.to_string(),
            kind: CardKind::Local,
            title: "Local Files".to_string(),
            subtitle: dotted(&["Playlist"]),
            ..Self::default()
        }
    }

    pub fn added(mut self, time: Option<&str>) -> Self {
        self.added = millis(time);
        self
    }

    pub fn round(&self) -> bool {
        matches!(self.kind, CardKind::Artist | CardKind::Person)
    }

    /// Of a page that Spotify made: everything on it has a name, but not all
    /// of it an address.
    pub fn item(item: &places::Item) -> Self {
        use places::Kind;
        Self {
            uri: item.uri.clone(),
            kind: match item.kind {
                Kind::Playlist => CardKind::Playlist,
                Kind::Album => CardKind::Album,
                Kind::Artist => CardKind::Artist,
                Kind::Show => CardKind::Show,
                Kind::Episode => CardKind::Episode,
                Kind::Song => CardKind::Song,
                Kind::Genre => CardKind::Genre,
                Kind::Person => CardKind::Person,
                Kind::Concert => CardKind::Concert,
                Kind::Venue => CardKind::Venue,
                Kind::Link => CardKind::Link,
                Kind::Credit => CardKind::Credit,
                Kind::Chapter => CardKind::Chapter,
                Kind::Town => CardKind::Town,
            },
            title: item.title.clone(),
            subtitle: item.subtitle.clone(),
            image: item.image.clone(),
            added: None,
            more: More {
                color: item.color.clone(),
                url: item.url.clone(),
                detail: item.detail.clone(),
                at: item.at,
                duration_ms: item.duration_ms,
                progress_ms: item.progress_ms,
                finished: item.finished,
                seek_to: item.seek_to,
                fresh: item.fresh,
            },
        }
    }

    /// Of something that was found and kept.
    pub fn found(found: &Found) -> Option<Self> {
        let kind = match found.uri.split(':').nth(1)? {
            "playlist" => CardKind::Playlist,
            "album" => CardKind::Album,
            "artist" => CardKind::Artist,
            "show" => CardKind::Show,
            "episode" => CardKind::Episode,
            "track" => CardKind::Song,
            _ => return None,
        };
        Some(Self {
            uri: found.uri.clone(),
            kind,
            title: found.title.clone(),
            subtitle: found.subtitle.clone(),
            image: found.image.clone(),
            ..Self::default()
        })
    }

    /// To be kept.
    pub fn to_find(&self) -> Found {
        Found {
            uri: self.uri.clone(),
            title: self.title.clone(),
            subtitle: self.subtitle.clone(),
            image: self.image.clone(),
        }
    }

    /// Whether there is enough of it to show and to open.
    fn whole(&self) -> bool {
        !self.title.is_empty() && self.uri.starts_with("spotify:")
    }
}

/// The cards worth showing, each once: its address is its id in the list.
pub fn unique(cards: impl IntoIterator<Item = Card>) -> Vec<Card> {
    let mut seen = HashSet::new();
    cards
        .into_iter()
        .filter(|card| card.whole() && seen.insert(card.uri.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use spotium_engine::api::models::ArtistRef;

    #[test]
    fn a_card_says_what_it_is_and_from_whom() {
        let album = Album {
            id: "x".to_string(),
            uri: "spotify:album:x".to_string(),
            name: "X".to_string(),
            album_type: Some("single".to_string()),
            release_date: Some("2024-05-01".to_string()),
            artists: vec![ArtistRef {
                name: "Robin".to_string(),
                ..ArtistRef::default()
            }],
            ..Album::default()
        };
        assert_eq!(
            Card::album(&album).subtitle.as_deref(),
            Some("Single · Robin")
        );
        assert_eq!(
            Card::release(&album).subtitle.as_deref(),
            Some("Single · 2024")
        );
        assert!(Card::artist(&Artist::default()).round());
    }

    #[test]
    fn a_list_shows_each_thing_once_and_nothing_blank() {
        let card = |uri: &str, title: &str| Card {
            uri: uri.to_string(),
            title: title.to_string(),
            ..Card::default()
        };
        let cards = unique([
            card("spotify:album:a", "A"),
            card("spotify:album:a", "A"),
            card("spotify:album:b", ""),
            card("", "C"),
            Card::liked(),
        ]);
        let uris: Vec<&str> = cards.iter().map(|card| card.uri.as_str()).collect();
        assert_eq!(uris, ["spotify:album:a", LIKED]);
    }

    #[test]
    fn times_are_milliseconds() {
        assert_eq!(millis(Some("1970-01-01T00:00:01Z")), Some(1000));
        assert_eq!(millis(Some("yesterday")), None);
    }
}
