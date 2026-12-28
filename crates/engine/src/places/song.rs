//! A song's own page, who made it, and what goes with an album.

use serde_json::{Value, json};

use super::artist::{shelf, shop};
use super::item::{Item, Kind, first_text, items, list, number, text, track, tracks, web};
use super::{ApiError, Place, Section, Source, Style, filled, missing};
use crate::i18n::Locale;
use crate::util::{format_count, format_date};

const TRACK: &str = "a8ef9e9f02b836feb0da3003c31dbb30decc6f4b473ef89ca88c882386d668de";
const LIKE_THIS: &str = "c77098ee9d6ee8ad3eb844938722db60570d040b49f41f5ec6e7be9160a7c86b";
const CREDITS: &str = "f135fb9be58a72d041ab5d214d817021a272405d883860468e2627afb01a3ca9";
const SIMILAR_ALBUMS: &str = "1d1f93a737498adca2c892c73af87fc0b052afe4e1a33c989540c32413dfae17";
const MORE_BY: &str = "24c137a56995c042eef9d23b14539a6d9b9b154aff12ce77230f652c9e4d6b64";
const ALBUM_MERCH: &str = "3ef44ed6f17be67299538fe77faffab4075aeaf9e1085f10fc835592266711b5";
const POPULAR: &str = "/data/artistUnion/discography/popularReleasesAlbums/items";
const PICTURE: u32 = 640;

pub async fn page(source: &Source<'_>, id: &str) -> Result<Place, ApiError> {
    let uri = format!("spotify:track:{id}");
    let (answer, like_this) = tokio::join!(
        source.ask("getTrack", TRACK, json!({"uri": uri})),
        source.ask(
            "internalLinkRecommenderTrack",
            LIKE_THIS,
            json!({"uri": uri})
        ),
    );
    let answer = answer?;
    let data = answer
        .pointer("/data/trackUnion")
        .ok_or_else(|| missing("such song"))?;
    let mut place = about_song(data).ok_or_else(|| missing("such song"))?;
    let artist = first_text(data, &["/firstArtist/items/0/uri", "/artists/items/0/uri"]);
    if let Ok(like_this) = &like_this {
        let songs = tracks(list(like_this, "/data/seoRecommendedTrack/items"));
        place
            .sections
            .push(Section::songs("like_this", "Recommended", songs));
    }
    if let Some(artist) = artist {
        place.sections.push(more_by(source, &artist, None).await);
    }
    place.sections = filled(place.sections);
    Ok(place)
}

fn about_song(data: &Value) -> Option<Place> {
    let song = track(data)?;
    let mut place = Place {
        title: Some(song.name.clone()),
        subtitle: Some(song.artist_names()),
        image: song.image(PICTURE).map(str::to_string),
        ..Place::default()
    };
    if let Some(album) = &song.album {
        place.fact("Album", Some(album.name.clone()));
        let date = album.release_date.as_deref();
        place.fact(
            "Released",
            date.map(|date| format_date(Locale::English, date)),
        );
    }
    place.fact(
        "Plays",
        number(data, "/playcount")
            .filter(|plays| *plays > 0)
            .map(format_count),
    );
    let mut artists: Vec<Value> = Vec::new();
    for pointer in [
        "/firstArtist/items",
        "/otherArtists/items",
        "/artists/items",
    ] {
        artists.extend(list(data, pointer).iter().cloned());
    }
    place.sections.push(Section::songs("song", "", vec![song]));
    place.sections.push(Section::new(
        "artists",
        "Artists",
        Style::Shelf,
        items(&artists),
    ));
    Some(place)
}

/// The popular releases of an artist, without the one that is open.
async fn more_by(source: &Source<'_>, artist: &str, but: Option<&str>) -> Section {
    let answer = source
        .ask(
            "queryMoreByArtist",
            MORE_BY,
            json!({"uri": artist, "locale": ""}),
        )
        .await;
    let name = answer
        .as_ref()
        .ok()
        .and_then(|answer| super::artist::name_of(answer.pointer("/data/artistUnion")?));
    let title = name.map_or("More by this artist".to_string(), |name| {
        format!("More by {name}")
    });
    let mut section = shelf(&answer, "more_by", &title, POPULAR);
    section.items.retain(|item| Some(item.uri.as_str()) != but);
    section.more = (!section.is_empty()).then(|| format!("{artist}:discography"));
    section
}

/// The shelves at the end of an album.
pub async fn beside_album(
    source: &Source<'_>,
    uri: &str,
    artist: Option<&str>,
    song: Option<&str>,
) -> Vec<Section> {
    let more_by = async {
        match artist {
            Some(artist) => more_by(source, artist, Some(uri)).await,
            None => Section::default(),
        }
    };
    let similar = async {
        let Some(song) = song else {
            return Section::default();
        };
        let answer = source
            .ask(
                "similarAlbumsBasedOnThisTrack",
                SIMILAR_ALBUMS,
                json!({"uri": song, "limit": 50, "albumsOnly": true}),
            )
            .await;
        let mut section = shelf(
            &answer,
            "similar",
            "You might also like",
            "/data/seoRecommendedTrackAlbum/items",
        );
        section.items.retain(|item| item.uri != uri);
        section
    };
    let merch = source.ask("queryAlbumMerch", ALBUM_MERCH, json!({"uri": uri}));
    let (more_by, similar, merch) = tokio::join!(more_by, similar, merch);
    vec![
        more_by,
        similar,
        shop(&merch, "/data/albumUnion/merch/items"),
    ]
}

pub async fn credits(source: &Source<'_>, id: &str) -> Result<Place, ApiError> {
    let answer = source
        .ask(
            "queryTrackCreditsGroupedModal",
            CREDITS,
            json!({
                "trackUri": format!("spotify:track:{id}"),
                "contributorsLimit": 100,
                "contributorsOffset": 0,
            }),
        )
        .await?;
    answer
        .pointer("/data/trackUnion")
        .and_then(credited)
        .ok_or_else(|| missing("credits"))
}

/// Who did what, under Spotify's own headings, each person once under each.
fn credited(data: &Value) -> Option<Place> {
    let mut sections: Vec<Section> = Vec::new();
    for person in list(data, "/creditsTrait/contributors/items") {
        let Some(name) = text(person, "/name") else {
            continue;
        };
        let group = text(person, "/roleGroup/name").unwrap_or_else(|| "Other".into());
        let role = text(person, "/role");
        let section = match sections.iter().position(|section| section.id == group) {
            Some(at) => &mut sections[at],
            None => {
                sections.push(Section::new(group.clone(), &group, Style::List, Vec::new()));
                sections.last_mut()?
            }
        };
        if let Some(known) = section.items.iter_mut().find(|item| item.title == name) {
            let roles = known.subtitle.get_or_insert_default();
            if let Some(role) = role.filter(|role| !roles.split(", ").any(|known| known == role)) {
                if !roles.is_empty() {
                    roles.push_str(", ");
                }
                roles.push_str(&role);
            }
            continue;
        }
        section.items.push(Item {
            uri: first_text(person, &["/uri", "/reference/uri"])
                .filter(|uri| uri.starts_with("spotify:artist:"))
                .unwrap_or_default(),
            kind: Kind::Credit,
            title: name,
            subtitle: role,
            url: web(first_text(person, &["/url", "/reference/url"])),
            ..Item::default()
        });
    }
    if sections.is_empty() {
        return None;
    }
    let mut place = Place {
        title: text(data, "/name"),
        sections,
        ..Place::default()
    };
    let sources: Vec<String> = list(data, "/creditsTrait/sources/items")
        .iter()
        .filter_map(|source| text(source, "/name"))
        .collect();
    place.fact("Source", Some(sources.join(", ")));
    Some(place)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credits_name_each_person_once_under_a_heading() {
        let person = |name: &str, role: &str, group: Option<&str>| {
            json!({"name": name, "role": role, "roleGroup": group.map(|name| json!({"name": name})),
                "uri": (name == "Joni").then_some("spotify:artist:x")})
        };
        let place = credited(&json!({"name": "River", "creditsTrait": {
            "contributors": {"items": [
                person("Joni", "Vocals", Some("Performers")),
                person("Joni", "Piano", Some("Performers")),
                person("Joni", "Piano", Some("Performers")),
                person("Joni", "Writer", Some("Writers")),
                person("Henry", "Engineer", None),
                {"role": "Nobody"},
            ]},
            "sources": {"items": [{"name": "A Label"}]},
        }}))
        .unwrap();
        let titles: Vec<_> = place
            .sections
            .iter()
            .map(|section| section.title.as_deref().unwrap())
            .collect();
        assert_eq!(titles, ["Performers", "Writers", "Other"]);
        let joni = &place.sections[0].items[0];
        assert_eq!(joni.subtitle.as_deref(), Some("Vocals, Piano"));
        assert_eq!(joni.uri, "spotify:artist:x");
        assert_eq!(place.sections[2].items[0].uri, "");
        assert_eq!(place.facts, [("Source".into(), "A Label".into())]);
        assert_eq!(credited(&json!({"name": "River"})), None);
    }

    #[test]
    fn a_songs_page_starts_with_the_song() {
        let place = about_song(&json!({
            "__typename": "Track", "uri": "spotify:track:a", "name": "River",
            "firstArtist": {"items": [{"uri": "spotify:artist:x", "profile": {"name": "Joni"}}]},
            "otherArtists": {"items": []},
            "albumOfTrack": {"uri": "spotify:album:b", "name": "Blue",
                "date": {"isoString": "1971-06-22T00:00:00Z"}},
            "duration": {"totalMilliseconds": 240000}, "playcount": "1500",
        }))
        .unwrap();
        assert_eq!(place.subtitle.as_deref(), Some("Joni"));
        assert_eq!(place.sections[0].songs.len(), 1);
        assert_eq!(place.sections[1].items[0].title, "Joni");
        assert!(place.facts.contains(&("Plays".into(), "1,500".into())));
        assert_eq!(about_song(&json!({"__typename": "NotFound"})), None);
    }
}
