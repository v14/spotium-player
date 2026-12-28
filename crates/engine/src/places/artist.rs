//! Everything an artist made, who they are, and where else they turn up.

use serde_json::{Value, json};

use super::item::{first_text, items, list, number, picture, text, web};
use super::{ApiError, Item, Kind, Place, Section, Source, Style, missing};
use crate::session_reads::ARTIST_OVERVIEW_HASH;
use crate::util::{format_count, strip_html};

const DISCOGRAPHY: &str = "5e07d323febb57b4a56a42abbf781490e58764aa45feb6e3dc0591564fc56599";
const ABOUT: &str = "702e29a866e0b4b4fabdf974454512a2c32d93643b1969b7a3a0dd92084f05f6";
const APPEARS_ON: &str = "9a4bb7a20d6720fe52d7b47bc001cfa91940ddf5e7113761460b4a288d18a4c1";
const DISCOVERED_ON: &str = "71c2392e4cecf6b48b9ad1311ae08838cbdabcfd189c6bf0c66c2430b8dcfdb1";
const FEATURING: &str = "20842d6d9d2d28ef945984b68cb927bb33edd00eab84a8da1667def21f1f2c54";
const PLAYLISTS: &str = "54f7e5a5a2af05b7dc98526df376a46c6b15c05440c8dfdc8f6cecb1a807eca7";
const PAGE: usize = 20;
const PICTURE: u32 = 640;

/// The releases of a group, in an order, from one on.
pub async fn discography(
    source: &Source<'_>,
    id: &str,
    group: &str,
    order: &str,
    from: usize,
) -> Result<Place, ApiError> {
    let (operation, name) = match group {
        "albums" => ("queryArtistDiscographyAlbums", "albums"),
        "singles" => ("queryArtistDiscographySingles", "singles"),
        "compilations" => ("queryArtistDiscographyCompilations", "compilations"),
        _ => ("queryArtistDiscographyAll", "all"),
    };
    let order = match order {
        "oldest" => "DATE_ASC",
        "name" => "NAME_ASC",
        _ => "DATE_DESC",
    };
    let answer = source
        .ask(
            operation,
            DISCOGRAPHY,
            json!({
                "uri": format!("spotify:artist:{id}"),
                "offset": from,
                "limit": PAGE,
                "order": order,
            }),
        )
        .await?;
    let section = releases(&answer, name, from).ok_or_else(|| missing("releases"))?;
    Ok(Place::of(vec![section]))
}

fn releases(answer: &Value, group: &str, from: usize) -> Option<Section> {
    let group = answer
        .pointer(&format!("/data/artistUnion/discography/{group}"))
        .filter(|group| group.is_object())?;
    let entries = list(group, "/items");
    // A release that came out several times is one entry with each of them.
    let found = entries
        .iter()
        .filter_map(|entry| list(entry, "/releases/items").first().or(Some(entry)));
    let total = number(group, "/totalCount").unwrap_or(0) as usize;
    let next = from + entries.len();
    Some(Section {
        next: (!entries.is_empty() && next < total).then_some(next),
        ..Section::new("releases", "", Style::Grid, items(found))
    })
}

pub async fn about(source: &Source<'_>, id: &str) -> Result<Place, ApiError> {
    let answer = source
        .ask(
            "queryArtistAboutModal",
            ABOUT,
            json!({"artistUri": format!("spotify:artist:{id}")}),
        )
        .await?;
    let artist = answer
        .pointer("/data/artistUnion")
        .filter(|artist| artist.is_object())
        .ok_or_else(|| missing("such artist"))?;
    Ok(who(artist))
}

fn who(artist: &Value) -> Place {
    let count = |pointer: &str| {
        number(artist, pointer)
            .filter(|count| *count > 0)
            .map(format_count)
    };
    let mut place = Place {
        title: text(artist, "/profile/name"),
        image: picture(artist, "/visuals/avatarImage/sources", PICTURE),
        text: text(artist, "/profile/biography/text").map(|words| plain(&words)),
        links: list(artist, "/profile/externalLinks/items")
            .iter()
            .filter_map(|link| {
                Some(Item {
                    kind: Kind::Link,
                    title: site_name(&text(link, "/name")?),
                    url: Some(web(text(link, "/url"))?),
                    ..Item::default()
                })
            })
            .collect(),
        pictures: list(artist, "/visuals/gallery/items")
            .iter()
            .filter_map(|image| picture(image, "/sources", PICTURE))
            .collect(),
        ..Place::default()
    };
    place.fact("Monthly listeners", count("/stats/monthlyListeners"));
    place.fact("Followers", count("/stats/followers"));
    place.fact(
        "In the world",
        count("/stats/worldRank").map(|rank| format!("#{rank}")),
    );
    for city in list(artist, "/stats/topCities/items") {
        let (Some(name), Some(listeners)) =
            (text(city, "/city"), number(city, "/numberOfListeners"))
        else {
            continue;
        };
        let name = match text(city, "/country") {
            Some(country) => format!("{name}, {country}"),
            None => name,
        };
        place
            .facts
            .push((name, format!("{} listeners", format_count(listeners))));
    }
    place
}

/// Words without the web's markup, keeping their paragraphs.
pub fn plain(words: &str) -> String {
    let broken = words
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("</p>", "\n");
    broken
        .split('\n')
        .map(|line| strip_html(line).trim().to_string())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// `INSTAGRAM` as people write it.
fn site_name(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut letters = lower.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

/// The shelves at the end of an artist's page.
pub async fn more(source: &Source<'_>, uri: &str) -> Vec<Section> {
    let ask = |operation: &'static str, hash: &'static str| {
        source.ask(operation, hash, json!({"uri": uri}))
    };
    let (featuring, playlists, discovered, appears, overview) = tokio::join!(
        ask("queryArtistFeaturing", FEATURING),
        ask("queryArtistPlaylists", PLAYLISTS),
        ask("queryArtistDiscoveredOn", DISCOVERED_ON),
        ask("queryArtistAppearsOn", APPEARS_ON),
        source.ask(
            "queryArtistOverview",
            ARTIST_OVERVIEW_HASH,
            json!({"uri": uri, "locale": "", "includePrerelease": true}),
        ),
    );
    let related = "/data/artistUnion/relatedContent";
    let mut sections = vec![
        shelf(
            &featuring,
            "featuring",
            "Featuring",
            &format!("{related}/featuringV2/items"),
        ),
        shelf(
            &playlists,
            "playlists",
            "Their playlists",
            "/data/artistUnion/profile/playlistsV2/items",
        ),
        shelf(
            &discovered,
            "discovered",
            "Discovered on",
            &format!("{related}/discoveredOnV2/items"),
        ),
        appearances(&appears, &format!("{related}/appearsOn/items")),
    ];
    let concerts = shelf(
        &overview,
        "concerts",
        "Concerts",
        "/data/artistUnion/goods/concerts/items",
    );
    sections.push(Section {
        more: (!concerts.is_empty()).then(|| format!("{uri}:concerts")),
        ..concerts
    });
    sections.push(shop(&overview, "/data/artistUnion/goods/merch/items"));
    sections
}

/// The things at `pointer`, or nothing when they could not be read.
pub fn shelf(answer: &Result<Value, ApiError>, id: &str, title: &str, pointer: &str) -> Section {
    let found = answer
        .as_ref()
        .map(|answer| items(list(answer, pointer)))
        .unwrap_or_default();
    Section::new(id, title, Style::Shelf, found)
}

/// Merchandise, which does not say that it is.
pub fn shop(answer: &Result<Value, ApiError>, pointer: &str) -> Section {
    let found = answer
        .as_ref()
        .map(|answer| {
            list(answer, pointer)
                .iter()
                .filter_map(super::item::merch)
                .collect()
        })
        .unwrap_or_default();
    Section::new("merch", "Merch", Style::Shelf, found)
}

fn appearances(answer: &Result<Value, ApiError>, pointer: &str) -> Section {
    let found = answer
        .as_ref()
        .map(|answer| {
            items(
                list(answer, pointer)
                    .iter()
                    .filter_map(|entry| list(entry, "/releases/items").first().or(Some(entry))),
            )
        })
        .unwrap_or_default();
    Section::new("appears", "Appears on", Style::Shelf, found)
}

/// Used where only the name is wanted.
pub fn name_of(artist: &Value) -> Option<String> {
    first_text(artist, &["/profile/name", "/name"])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(id: &str) -> Value {
        json!({"releases": {"items": [{"uri": format!("spotify:album:{id}"), "name": id,
            "type": "SINGLE", "date": {"year": 2024}}]}})
    }

    #[test]
    fn releases_go_on_until_there_are_no_more() {
        let answer = json!({"data": {"artistUnion": {"discography": {"all": {
            "items": [release("a"), release("b")], "totalCount": 5,
        }}}}});
        let first = releases(&answer, "all", 0).unwrap();
        assert_eq!(first.items.len(), 2);
        assert_eq!(first.items[0].subtitle.as_deref(), Some("Single · 2024"));
        assert_eq!(first.next, Some(2));
        assert_eq!(releases(&answer, "all", 3).unwrap().next, None);
        assert_eq!(releases(&answer, "albums", 0), None);
    }

    #[test]
    fn who_an_artist_is_leaves_out_what_is_not_known() {
        let place = who(&json!({
            "profile": {
                "name": "Joni",
                "biography": {"text": "Born <b>in</b> Alberta.<br>Paints."},
                "externalLinks": {"items": [
                    {"name": "INSTAGRAM", "url": "https://instagram.com/joni"},
                    {"name": "BAD", "url": "javascript:alert(1)"},
                ]},
            },
            "stats": {"monthlyListeners": 1234567, "followers": "42", "worldRank": 0,
                "topCities": {"items": [
                    {"city": "Utrecht", "country": "NL", "numberOfListeners": 1200},
                    {"city": "Nowhere"},
                ]}},
            "visuals": {"gallery": {"items": [
                {"sources": [{"url": "https://i.scdn.co/image/a", "width": 640}]},
                {"sources": []},
            ]}},
        }));
        assert_eq!(place.text.as_deref(), Some("Born in Alberta.\nPaints."));
        assert_eq!(place.links.len(), 1);
        assert_eq!(place.links[0].title, "Instagram");
        assert_eq!(place.pictures, ["https://i.scdn.co/image/a"]);
        let facts: Vec<_> = place
            .facts
            .iter()
            .map(|(label, value)| (label.as_str(), value.as_str()))
            .collect();
        assert_eq!(
            facts,
            [
                ("Monthly listeners", "1,234,567"),
                ("Followers", "42"),
                ("Utrecht, NL", "1,200 listeners"),
            ]
        );
    }

    #[test]
    fn a_shelf_that_failed_is_empty() {
        let failed = Err(ApiError::RateLimited);
        assert!(shelf(&failed, "a", "A", "/x").is_empty());
        assert!(shop(&failed, "/x").is_empty());
    }
}
