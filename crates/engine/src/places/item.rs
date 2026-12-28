//! One thing of a query's answer, whichever query it came in. All of them
//! describe an album or a person the same way, some wrapped once or twice.

use serde_json::Value;

use crate::api::models::{Album, ArtistRef, Image, Track, pick_image};
use crate::util::uri_id;

const COVER: u32 = 300;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Kind {
    #[default]
    Playlist,
    Album,
    Artist,
    Show,
    Episode,
    Song,
    /// A coloured tile of Browse.
    Genre,
    Person,
    Concert,
    Venue,
    /// A page on the web.
    Link,
    /// Somebody in a song's credits.
    Credit,
    /// A part of an episode.
    Chapter,
    /// A town to look for concerts near. Its address is its number.
    Town,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item {
    /// Empty for what has no page of its own.
    pub uri: String,
    pub kind: Kind,
    pub title: String,
    pub subtitle: Option<String>,
    pub detail: Option<String>,
    pub image: Option<String>,
    /// `#rrggbb`.
    pub color: Option<String>,
    pub url: Option<String>,
    /// Milliseconds since 1970: when a concert starts, or something came out.
    pub at: Option<i64>,
    pub duration_ms: Option<u64>,
    pub progress_ms: Option<u64>,
    pub finished: Option<bool>,
    pub seek_to: Option<u64>,
    pub fresh: bool,
}

/// The text at `pointer`, unless it is empty.
pub fn text(value: &Value, pointer: &str) -> Option<String> {
    let text = value.pointer(pointer)?.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_string())
}

/// The first of `pointers` with text.
pub fn first_text(value: &Value, pointers: &[&str]) -> Option<String> {
    pointers.iter().find_map(|pointer| text(value, pointer))
}

/// A number, which Spotify sends as one or as its digits.
pub fn number(value: &Value, pointer: &str) -> Option<u64> {
    let number = value.pointer(pointer)?;
    number
        .as_u64()
        .or_else(|| number.as_f64().map(|number| number.max(0.0) as u64))
        .or_else(|| number.as_str()?.parse().ok())
}

pub fn list<'a>(value: &'a Value, pointer: &str) -> &'a [Value] {
    value
        .pointer(pointer)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// A web address the browser or the image loader may be given.
pub fn web(address: Option<String>) -> Option<String> {
    address.filter(|address| address.starts_with("https://"))
}

fn images(value: &Value, pointer: &str) -> Vec<Image> {
    list(value, pointer)
        .iter()
        .filter_map(|source| {
            let side = |names: [&str; 2]| {
                names
                    .iter()
                    .find_map(|name| source.get(name)?.as_u64())
                    .and_then(|side| u32::try_from(side).ok())
            };
            Some(Image {
                url: web(text(source, "/url"))?,
                width: side(["width", "maxWidth"]),
                height: side(["height", "maxHeight"]),
            })
        })
        .collect()
}

/// The picture of the sources at `pointer` that suits `size` best.
pub fn picture(value: &Value, pointer: &str, size: u32) -> Option<String> {
    pick_image(&images(value, pointer), size).map(str::to_string)
}

/// `#rrggbb` of one of Spotify's colours.
pub fn color(value: &Value, pointer: &str) -> Option<String> {
    let color = text(value, pointer)?;
    let digits = color.trim_start_matches('#').get(..6)?;
    digits
        .bytes()
        .all(|digit| digit.is_ascii_hexdigit())
        .then(|| format!("#{}", digits.to_ascii_lowercase()))
}

/// The words that are there, with a dot between them.
pub fn dotted(words: &[Option<&str>]) -> Option<String> {
    let words: Vec<&str> = words
        .iter()
        .flatten()
        .copied()
        .filter(|word| !word.is_empty())
        .collect();
    (!words.is_empty()).then(|| words.join(" · "))
}

/// Milliseconds since 1970 of a time or a day, as Spotify writes either.
pub fn millis(time: &str) -> Option<i64> {
    if let Ok(time) = time.parse::<jiff::Timestamp>() {
        return Some(time.as_millisecond());
    }
    let day: jiff::civil::DateTime = time.parse().ok()?;
    let day = day.to_zoned(jiff::tz::TimeZone::UTC).ok()?;
    Some(day.timestamp().as_millisecond())
}

/// `Fri 5 Jul 2026, 20:00`, as the clock on the wall there reads.
pub fn wall_clock(time: &str) -> Option<String> {
    let civil = time
        .trim_end_matches('Z')
        .parse::<jiff::civil::DateTime>()
        .ok()?;
    let format = if civil.time() == jiff::civil::Time::midnight() {
        "%a %-d %b %Y"
    } else {
        "%a %-d %b %Y, %H:%M"
    };
    Some(civil.strftime(format).to_string())
}

/// What a wrapper holds, and the address the wrapper gives it.
fn unwrapped(value: &Value) -> (&Value, Option<&str>) {
    let mut value = value;
    let mut uri = None;
    for _ in 0..6 {
        let bare = value
            .get("__typename")
            .and_then(Value::as_str)
            .is_some_and(|kind| !kind.ends_with("Wrapper") && !kind.ends_with("Item"));
        if bare {
            break;
        }
        uri = value.get("uri").and_then(Value::as_str).or(uri);
        let inner = ["content", "itemV2", "item", "data", "entity"]
            .iter()
            .find_map(|name| value.get(name).filter(|inner| inner.is_object()));
        match inner {
            Some(inner) => value = inner,
            None => break,
        }
    }
    (value, uri)
}

fn names(value: &Value, pointer: &str) -> String {
    let names: Vec<String> = list(value, pointer)
        .iter()
        .filter_map(|artist| first_text(artist, &["/profile/name", "/name"]))
        .collect();
    names.join(", ")
}

/// "Album", "Single", "EP" or "Compilation".
fn album_kind(data: &Value) -> &'static str {
    let kind = first_text(data, &["/type", "/albumType"]).unwrap_or_default();
    match kind.to_ascii_uppercase().as_str() {
        "SINGLE" => "Single",
        "EP" => "EP",
        "COMPILATION" => "Compilation",
        _ => "Album",
    }
}

fn year(data: &Value) -> Option<String> {
    number(data, "/date/year")
        .map(|year| year.to_string())
        .or_else(|| text(data, "/date/isoString").and_then(|date| Some(date.get(..4)?.to_string())))
}

/// A thing to open or play. `None` for what Spotium has no page for, such as
/// an audiobook.
pub fn item(value: &Value) -> Option<Item> {
    let (data, outer) = unwrapped(value);
    let uri = data
        .get("uri")
        .and_then(Value::as_str)
        .or(outer)
        .unwrap_or_default()
        .to_string();
    let typename = data
        .get("__typename")
        .and_then(Value::as_str)
        .unwrap_or_else(|| typename_of(&uri));
    let found = match typename {
        "Album" | "PreRelease" => {
            let artists = names(data, "/artists/items");
            let date = first_text(data, &["/date/isoString", "/date/startDateIsoString"]);
            Item {
                kind: Kind::Album,
                title: text(data, "/name")?,
                subtitle: if artists.is_empty() {
                    dotted(&[Some(album_kind(data)), year(data).as_deref()])
                } else {
                    dotted(&[Some(album_kind(data)), Some(&artists)])
                },
                image: picture(data, "/coverArt/sources", COVER),
                at: date.and_then(|date| millis(&date)),
                ..Item::default()
            }
        }
        "Artist" => Item {
            kind: Kind::Artist,
            title: first_text(data, &["/profile/name", "/name"])?,
            subtitle: Some("Artist".into()),
            image: picture(data, "/visuals/avatarImage/sources", COVER),
            ..Item::default()
        },
        "Playlist" => Item {
            kind: Kind::Playlist,
            title: text(data, "/name")?,
            subtitle: dotted(&[
                Some("Playlist"),
                first_text(data, &["/ownerV2/data/name", "/owner/name"]).as_deref(),
            ]),
            image: picture(data, "/images/items/0/sources", COVER),
            ..Item::default()
        },
        "Podcast" => Item {
            kind: Kind::Show,
            title: text(data, "/name")?,
            subtitle: dotted(&[Some("Podcast"), text(data, "/publisher/name").as_deref()]),
            image: picture(data, "/coverArt/sources", COVER),
            ..Item::default()
        },
        "Episode" => Item {
            kind: Kind::Episode,
            title: text(data, "/name")?,
            subtitle: dotted(&[
                Some("Episode"),
                text(data, "/podcastV2/data/name").as_deref(),
            ]),
            image: picture(data, "/coverArt/sources", COVER)
                .or_else(|| picture(data, "/podcastV2/data/coverArt/sources", COVER)),
            at: text(data, "/releaseDate/isoString").and_then(|date| millis(&date)),
            duration_ms: number(data, "/duration/totalMilliseconds"),
            progress_ms: number(data, "/playedState/playPositionMilliseconds")
                .filter(|progress| *progress > 0),
            finished: text(data, "/playedState/state").map(|state| state == "COMPLETED"),
            ..Item::default()
        },
        "Track" => {
            let track = track(data)?;
            Item {
                kind: Kind::Song,
                title: track.name.clone(),
                subtitle: dotted(&[Some("Song"), Some(&track.artist_names())]),
                image: track.image(COVER).map(str::to_string),
                duration_ms: Some(track.duration_ms.into()),
                ..Item::default()
            }
        }
        "User" => Item {
            kind: Kind::Person,
            title: first_text(data, &["/displayName", "/name", "/username"])?,
            subtitle: Some("Profile".into()),
            image: picture(data, "/avatar/sources", COVER),
            ..Item::default()
        },
        "BrowseSectionContainer" => {
            // The card opens the page it stands for, which only its wrapper names.
            let card = data.pointer("/data/cardRepresentation")?;
            return Some(Item {
                uri: outer
                    .map(str::to_string)
                    .filter(|uri| !uri.is_empty())
                    .or((!uri.is_empty()).then_some(uri))?,
                kind: Kind::Genre,
                title: text(card, "/title/transformedLabel")?,
                image: picture(card, "/artwork/sources", COVER),
                color: color(card, "/backgroundColor/hex"),
                ..Item::default()
            });
        }
        "BrowseClientFeature" => {
            // A tile for a part of Spotify's app. Those that are places here too.
            let uri = text(data, "/featureUri").filter(|uri| super::is_place(uri))?;
            return Some(Item {
                uri,
                kind: Kind::Genre,
                title: text(data, "/title/transformedLabel")?,
                image: picture(data, "/artwork/sources", COVER)
                    .or_else(|| picture(data, "/iconOverlay/sources", COVER)),
                color: color(data, "/backgroundColor/hex"),
                ..Item::default()
            });
        }
        "ConcertV2" | "Concert" => return concert(data),
        "Venue" | "VenueV2" => Item {
            kind: Kind::Venue,
            title: text(data, "/name")?,
            subtitle: dotted(&[
                Some("Venue"),
                first_text(data, &["/address/city", "/location/city"]).as_deref(),
            ]),
            ..Item::default()
        },
        "Merch" => return merch(data),
        _ => return None,
    };
    (uri.starts_with("spotify:")).then_some(Item { uri, ..found })
}

/// Answers that name no type still have the address.
fn typename_of(uri: &str) -> &'static str {
    match crate::util::uri_kind(uri) {
        Some("album") => "Album",
        Some("artist") => "Artist",
        Some("playlist") => "Playlist",
        Some("show") => "Podcast",
        Some("episode") => "Episode",
        Some("track") => "Track",
        Some("user") => "User",
        Some("concert") => "ConcertV2",
        Some("venue") => "Venue",
        _ => "",
    }
}

fn concert(data: &Value) -> Option<Item> {
    let starts = first_text(data, &["/startDateIsoString", "/date/isoString"]);
    let artists = list(data, "/artists/items")
        .iter()
        .filter_map(|artist| first_text(artist, &["/data/profile/name", "/profile/name"]))
        .collect::<Vec<_>>()
        .join(", ");
    let title = text(data, "/title").or_else(|| (!artists.is_empty()).then_some(artists))?;
    Some(Item {
        uri: text(data, "/uri").filter(|uri| uri.starts_with("spotify:concert:"))?,
        kind: Kind::Concert,
        title,
        subtitle: dotted(&[
            first_text(data, &["/venue/data/name", "/location/name", "/venue/name"]).as_deref(),
            first_text(data, &["/location/city", "/venue/data/address/city"]).as_deref(),
        ]),
        detail: starts.as_deref().and_then(wall_clock),
        image: list(data, "/artists/items")
            .iter()
            .find_map(|artist| {
                picture(artist, "/data/visuals/avatarImage/sources", COVER)
                    .or_else(|| picture(artist, "/visuals/avatarImage/sources", COVER))
            })
            .or_else(|| picture(data, "/headerImage/data/sources", COVER)),
        at: starts.as_deref().and_then(millis),
        ..Item::default()
    })
}

/// Something in an artist's shop, which is on the web.
pub fn merch(data: &Value) -> Option<Item> {
    Some(Item {
        kind: Kind::Link,
        title: first_text(data, &["/nameV2", "/name"])?,
        subtitle: text(data, "/description"),
        detail: text(data, "/price"),
        image: picture(data, "/image/sources", COVER),
        url: Some(web(text(data, "/url"))?),
        ..Item::default()
    })
}

/// Each thing once: its address is its id in a list.
pub fn items<'a>(values: impl IntoIterator<Item = &'a Value>) -> Vec<Item> {
    let mut found: Vec<Item> = Vec::new();
    for item in values.into_iter().filter_map(item) {
        let known = found
            .iter()
            .any(|known| known.uri == item.uri && known.url == item.url);
        if !known {
            found.push(item);
        }
    }
    found
}

/// A song, whole enough to be a row and to play.
pub fn track(value: &Value) -> Option<Track> {
    let (data, _) = unwrapped(value);
    let uri = text(data, "/uri").filter(|uri| uri.starts_with("spotify:track:"))?;
    let artists = [
        "/artists/items",
        "/firstArtist/items",
        "/otherArtists/items",
    ]
    .iter()
    .flat_map(|pointer| list(data, pointer))
    .filter_map(|artist| {
        let uri = text(artist, "/uri");
        Some(ArtistRef {
            id: uri.as_deref().and_then(uri_id).map(str::to_string),
            name: first_text(artist, &["/profile/name", "/name"])?,
            uri,
        })
    })
    .collect();
    let album = data
        .get("albumOfTrack")
        .filter(|album| album.is_object())
        .map(|album| {
            let uri = text(album, "/uri").unwrap_or_default();
            Album {
                id: uri_id(&uri).unwrap_or_default().to_string(),
                name: text(album, "/name").unwrap_or_default(),
                images: images(album, "/coverArt/sources"),
                release_date: text(album, "/date/isoString")
                    .map(|date| date.get(..10).unwrap_or(&date).to_string()),
                uri,
                ..Album::default()
            }
        });
    let duration = number(data, "/duration/totalMilliseconds")
        .or_else(|| number(data, "/trackDuration/totalMilliseconds"))
        .unwrap_or_default();
    Some(Track {
        id: uri_id(&uri).map(str::to_string),
        name: text(data, "/name")?,
        duration_ms: u32::try_from(duration).unwrap_or(u32::MAX),
        explicit: text(data, "/contentRating/label").is_some_and(|label| label == "EXPLICIT"),
        artists,
        album,
        is_playable: data
            .pointer("/playability/playable")
            .and_then(Value::as_bool),
        uri,
        ..Track::default()
    })
}

pub fn tracks<'a>(values: impl IntoIterator<Item = &'a Value>) -> Vec<Track> {
    values.into_iter().filter_map(track).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cover() -> Value {
        json!({"sources": [
            {"url": "https://i.scdn.co/image/small", "width": 64, "height": 64},
            {"url": "https://i.scdn.co/image/right", "width": 300, "height": 300},
            {"url": "http://elsewhere/large", "width": 640, "height": 640},
        ]})
    }

    #[test]
    fn one_reader_for_every_wrapping_of_an_album() {
        let bare = json!({
            "__typename": "Album", "uri": "spotify:album:a", "name": "Blue",
            "artists": {"items": [{"uri": "spotify:artist:x", "profile": {"name": "Joni"}}]},
            "coverArt": cover(), "date": {"isoString": "2024-03-01T00:00:00Z"}, "type": "EP",
        });
        let wrapped = json!({"__typename": "AlbumResponseWrapper", "data": bare});
        let section = json!({"uri": "spotify:album:a", "content": wrapped});
        let first = item(&bare).unwrap();
        assert_eq!(first.kind, Kind::Album);
        assert_eq!(first.subtitle.as_deref(), Some("EP · Joni"));
        assert_eq!(
            first.image.as_deref(),
            Some("https://i.scdn.co/image/right")
        );
        assert_eq!(first.at, Some(1_709_251_200_000));
        assert_eq!(item(&wrapped).as_ref(), Some(&first));
        assert_eq!(item(&section), Some(first));
    }

    #[test]
    fn a_genre_tile_opens_the_page_its_wrapper_names() {
        let tile = json!({
            "uri": "spotify:page:abc",
            "content": {"__typename": "BrowseSectionContainerWrapper", "data": {
                "__typename": "BrowseSectionContainer",
                "data": {"cardRepresentation": {
                    "title": {"transformedLabel": "Pop"},
                    "backgroundColor": {"hex": "#8D67AB"},
                    "artwork": cover(),
                }},
            }},
        });
        let tile = item(&tile).unwrap();
        assert_eq!(tile.uri, "spotify:page:abc");
        assert_eq!(tile.kind, Kind::Genre);
        assert_eq!(tile.color.as_deref(), Some("#8d67ab"));
    }

    #[test]
    fn what_has_no_page_here_is_left_out() {
        for typename in ["Audiobook", "NotFound", "GenericError", "Chapter"] {
            let thing = json!({"__typename": typename, "uri": "spotify:show:a", "name": "x"});
            assert_eq!(item(&thing), None);
        }
        let feature = |uri: &str| {
            json!({"__typename": "BrowseClientFeature", "featureUri": uri,
                "title": {"transformedLabel": "Live"}})
        };
        assert!(item(&feature("spotify:concerts")).is_some());
        assert_eq!(item(&feature("spotify:app:unknown")), None);
        assert_eq!(item(&Value::Null), None);
    }

    #[test]
    fn a_song_is_whole_enough_for_a_row() {
        let song = track(&json!({"data": {
            "__typename": "Track", "uri": "spotify:track:a", "name": "River",
            "artists": {"items": [{"uri": "spotify:artist:x", "profile": {"name": "Joni"}}]},
            "albumOfTrack": {"uri": "spotify:album:b", "name": "Blue", "coverArt": cover()},
            "duration": {"totalMilliseconds": 240000},
            "contentRating": {"label": "EXPLICIT"},
            "playability": {"playable": false},
        }}))
        .unwrap();
        assert_eq!(song.artist_names(), "Joni");
        assert_eq!(song.artists[0].id.as_deref(), Some("x"));
        assert_eq!(song.duration_ms, 240_000);
        assert!(song.explicit);
        assert_eq!(song.is_playable, Some(false));
        assert_eq!(song.album.unwrap().id, "b");
    }

    #[test]
    fn a_concert_says_when_by_the_clock_there() {
        let concert = item(&json!({"data": {
            "__typename": "ConcertV2", "uri": "spotify:concert:a", "title": "Joni live",
            "startDateIsoString": "2026-07-03T20:00+02:00",
            "location": {"name": "Paradiso", "city": "Amsterdam"},
        }}))
        .unwrap();
        assert_eq!(concert.detail.as_deref(), Some("Fri 3 Jul 2026, 20:00"));
        assert_eq!(concert.subtitle.as_deref(), Some("Paradiso · Amsterdam"));
        assert_eq!(concert.at, millis("2026-07-03T18:00:00Z"));
    }

    #[test]
    fn a_shop_link_is_only_a_safe_one() {
        let shop = |url: &str| json!({"__typename": "Merch", "nameV2": "Shirt", "url": url});
        assert!(item(&shop("https://shop.example/shirt")).is_some());
        assert_eq!(item(&shop("http://shop.example/shirt")), None);
        assert_eq!(item(&shop("file:///etc/passwd")), None);
    }
}
