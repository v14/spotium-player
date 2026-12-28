//! Browse, its genres and their shelves, Home by filter, and What's New.

use serde_json::{Value, json};

use super::item::{color, first_text, items, list, number, picture, text};
use super::{ApiError, Item, Kind, Place, Section, Source, Style, filled, missing};
use crate::new_releases;

const BROWSE_ALL: &str = "dbd8b55e09a58afc52eab438bc228ba28fd72ac2f2148c6c26354980e4579001";
const BROWSE_PAGE: &str = "f5c4e6d668f5716464a231c1cc8b22c1cbf6ad68b09929fd7de813a30581298b";
const BROWSE_SECTION: &str = "b13c1cccbfcb6947753c2613411b3566485c21fd5f36d80a80bb64be61ba2d51";
const HOME: &str = "5fb7da7a03ee2776c0670856609cb85a189a3cecc36cc160b91cde79063b9cf1";
const INTEGRATION: &str = "INTEGRATION_DESKTOP";
/// Shelves a genre is asked for at once, as Spotify's app does, and how often.
const SHELVES: usize = 10;
const SHELF_PAGES: usize = 4;
const SECTION: usize = 20;
/// Wide enough for a header.
const HEADER: u32 = 1000;

pub async fn all(source: &Source<'_>) -> Result<Place, ApiError> {
    let answer = source
        .ask(
            "browseAll",
            BROWSE_ALL,
            json!({
                "pagePagination": {"offset": 0, "limit": 10},
                "sectionPagination": {"offset": 0, "limit": 99},
                "browseEndUserIntegration": INTEGRATION,
            }),
        )
        .await?;
    let sections = sections(list(&answer, "/data/browseStart/sections/items"));
    if sections.is_empty() {
        return Err(missing("genres"));
    }
    Ok(Place::of(sections))
}

pub async fn genre(source: &Source<'_>, uri: &str) -> Result<Place, ApiError> {
    let mut place = Place::default();
    let mut offset = 0;
    for page in 0..SHELF_PAGES {
        let read = source
            .ask(
                "browsePage",
                BROWSE_PAGE,
                json!({
                    "pagePagination": {"offset": offset, "limit": SHELVES},
                    "sectionPagination": {"offset": 0, "limit": SHELVES},
                    "uri": uri,
                    "browseEndUserIntegration": INTEGRATION,
                    "includeEpisodeContentRatingsV2": false,
                }),
            )
            .await;
        let answer = match read {
            Ok(answer) => answer,
            // The first shelves are worth showing without the later ones.
            Err(_) if page > 0 => break,
            Err(error) => return Err(error),
        };
        let browse = answer
            .pointer("/data/browse")
            .ok_or_else(|| missing("such page"))?;
        if page == 0 {
            header(browse, &mut place);
        }
        for section in sections(list(browse, "/sections/items")) {
            if !place.sections.iter().any(|known| known.id == section.id) {
                place.sections.push(section);
            }
        }
        match number(browse, "/sections/pagingInfo/nextOffset") {
            Some(next) if next as usize > offset => offset = next as usize,
            _ => break,
        }
    }
    if place.sections.is_empty() {
        return Err(missing("such page"));
    }
    Ok(place)
}

fn header(browse: &Value, place: &mut Place) {
    place.title = first_text(
        browse,
        &[
            "/header/title/transformedLabel",
            "/data/cardRepresentation/title/transformedLabel",
        ],
    );
    place.subtitle = text(browse, "/header/subtitle/transformedLabel");
    place.color = color(browse, "/header/color/hex");
    place.image = picture(browse, "/header/backgroundImage/sources", HEADER);
}

/// The shelves of an answer that have something on them.
fn sections(found: &[Value]) -> Vec<Section> {
    let sections = found.iter().enumerate().map(|(at, section)| {
        let uri = text(section, "/uri").unwrap_or_else(|| format!("section-{at}"));
        let title = first_text(
            section,
            &[
                "/data/title/transformedLabel",
                "/data/title/translatedBaseText",
                "/data/title/text",
            ],
        )
        .unwrap_or_default();
        let items = items(list(section, "/sectionItems/items"));
        let total = number(section, "/sectionItems/totalCount").unwrap_or(0) as usize;
        let style = style(&items);
        let more = first_text(section, &["/targetLocation", "/targetLocation/uri"])
            .filter(|uri| super::is_place(uri))
            .or_else(|| {
                (total > items.len() && uri.starts_with("spotify:section:")).then(|| uri.clone())
            });
        Section {
            more,
            ..Section::new(uri, &title, style, items)
        }
    });
    filled(sections.collect())
}

fn style(items: &[Item]) -> Style {
    if items.iter().all(|item| item.kind == Kind::Genre) {
        Style::Tiles
    } else {
        Style::Shelf
    }
}

pub async fn section(source: &Source<'_>, uri: &str, from: usize) -> Result<Place, ApiError> {
    let answer = source
        .ask(
            "browseSection",
            BROWSE_SECTION,
            json!({
                "pagination": {"offset": from, "limit": SECTION},
                "uri": uri,
                "browseEndUserIntegration": INTEGRATION,
                "includeEpisodeContentRatingsV2": false,
            }),
        )
        .await?;
    whole_section(&answer, uri, from).ok_or_else(|| missing("such shelf"))
}

fn whole_section(answer: &Value, uri: &str, from: usize) -> Option<Place> {
    let section = answer
        .pointer("/data/browseSection")
        .filter(|section| section.is_object())?;
    let items = items(list(section, "/sectionItems/items"));
    let style = match style(&items) {
        Style::Tiles => Style::Tiles,
        _ => Style::Grid,
    };
    let next = number(section, "/sectionItems/pagingInfo/nextOffset")
        .map(|next| next as usize)
        .filter(|next| *next > from);
    Some(Place {
        title: text(section, "/data/title/transformedLabel"),
        subtitle: text(section, "/data/subtitle/transformedLabel"),
        sections: vec![Section {
            next,
            ..Section::new(uri, "", style, items)
        }],
        ..Place::default()
    })
}

/// Home as Spotify makes it for music or for podcasts. The filters have ids
/// of Spotify's own, which come with every answer.
pub async fn home(source: &Source<'_>, filter: &str) -> Result<Place, ApiError> {
    let whole = ask_home(source, "").await?;
    let facet = facet(&whole, filter).ok_or_else(|| missing("such filter"))?;
    let answer = ask_home(source, &facet).await?;
    let sections = sections(list(&answer, "/data/home/sectionContainer/sections/items"));
    if sections.is_empty() {
        return Err(missing("shelves"));
    }
    Ok(Place::of(sections))
}

async fn ask_home(source: &Source<'_>, facet: &str) -> Result<Value, ApiError> {
    let timezone = jiff::tz::TimeZone::system();
    source
        .ask(
            "home",
            HOME,
            json!({
                "includeHomeChapterVideoCards": false,
                "homeEndUserIntegration": INTEGRATION,
                "timeZone": timezone.iana_name().unwrap_or("UTC"),
                "sp_t": source.home_token.as_deref().unwrap_or_default(),
                "facet": facet,
                "sectionItemsLimit": SHELVES,
                "includeEpisodeContentRatingsV2": false,
            }),
        )
        .await
}

fn facet(home: &Value, filter: &str) -> Option<String> {
    list(home, "/data/home/homeChips")
        .iter()
        .filter_map(|chip| text(chip, "/id"))
        .find(|id| {
            id.to_ascii_lowercase()
                .starts_with(filter.trim_end_matches('s'))
        })
}

/// What came out from whom the listener follows. Reading it leaves the bell
/// in Spotify's own apps as it was.
pub async fn whats_new(source: &Source<'_>, kind: &str) -> Result<Place, ApiError> {
    let kind = match kind {
        "music" => "ALBUM",
        "podcasts" => "EPISODE",
        _ => "",
    };
    let answer = source
        .ask(
            new_releases::QUERY,
            new_releases::QUERY_HASH,
            new_releases::variables(kind),
        )
        .await?;
    let feed = answer
        .pointer("/data/whatsNewFeedItems/items")
        .and_then(Value::as_array)
        .ok_or_else(|| missing("new releases"))?;
    Ok(Place::of(filled(vec![Section::new(
        "new",
        "",
        Style::List,
        news(feed),
    )])))
}

fn news(feed: &[Value]) -> Vec<Item> {
    let mut found: Vec<Item> = feed
        .iter()
        .filter_map(|entry| {
            let item = super::item::item(entry.get("content")?)?;
            Some(Item {
                fresh: text(entry, "/state/state").is_some_and(|state| state == "NEW"),
                at: item
                    .at
                    .or_else(|| super::item::millis(&text(entry, "/state/timestamp/isoString")?)),
                ..item
            })
        })
        .collect();
    found.sort_by_key(|item| std::cmp::Reverse(item.at));
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tile(id: &str, title: &str) -> Value {
        json!({"uri": format!("spotify:page:{id}"), "content": {
            "__typename": "BrowseSectionContainerWrapper",
            "data": {"__typename": "BrowseSectionContainer", "data": {"cardRepresentation": {
                "title": {"transformedLabel": title}, "backgroundColor": {"hex": "#112233"},
            }}},
        }})
    }

    fn playlist(id: &str) -> Value {
        json!({"uri": format!("spotify:playlist:{id}"), "content": {
            "__typename": "PlaylistResponseWrapper",
            "data": {"__typename": "Playlist", "uri": format!("spotify:playlist:{id}"), "name": id},
        }})
    }

    #[test]
    fn shelves_know_what_they_hold_and_where_the_rest_is() {
        let found = sections(&[
            json!({"uri": "spotify:section:a", "data": {"title": {"transformedLabel": "Genres"}},
                "sectionItems": {"items": [tile("p", "Pop")], "totalCount": 1}}),
            json!({"uri": "spotify:section:b", "data": {"title": {"transformedLabel": "Charts"}},
                "sectionItems": {"items": [playlist("top"), {"content": null}], "totalCount": 40}}),
            json!({"uri": "spotify:section:c", "sectionItems": {"items": []}}),
        ]);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].style, Style::Tiles);
        assert_eq!(found[0].more, None);
        assert_eq!(found[1].style, Style::Shelf);
        assert_eq!(found[1].title.as_deref(), Some("Charts"));
        assert_eq!(found[1].more.as_deref(), Some("spotify:section:b"));
    }

    #[test]
    fn a_whole_shelf_goes_on_where_it_stopped() {
        let answer = json!({"data": {"browseSection": {
            "data": {"title": {"transformedLabel": "Charts"}},
            "sectionItems": {"items": [playlist("a")], "pagingInfo": {"nextOffset": 20}},
        }}});
        let place = whole_section(&answer, "spotify:section:b", 0).unwrap();
        assert_eq!(place.title.as_deref(), Some("Charts"));
        assert_eq!(place.sections[0].next, Some(20));
        assert_eq!(
            whole_section(&answer, "spotify:section:b", 20)
                .unwrap()
                .sections[0]
                .next,
            None
        );
        assert_eq!(whole_section(&json!({"data": {}}), "x", 0), None);
    }

    #[test]
    fn a_home_filter_is_found_by_the_start_of_its_id() {
        let home = json!({"data": {"home": {"homeChips": [
            {"id": "wrapped-chip"}, {"id": "music-chip"}, {"id": "podcast-chip"},
        ]}}});
        assert_eq!(facet(&home, "music").as_deref(), Some("music-chip"));
        assert_eq!(facet(&home, "podcasts").as_deref(), Some("podcast-chip"));
        assert_eq!(facet(&json!({}), "music"), None);
    }

    #[test]
    fn news_is_newest_first_and_says_what_was_not_seen() {
        let album = |id: &str, date: &str, state: &str| {
            json!({"state": {"state": state}, "content": {"__typename": "AlbumResponseWrapper",
                "data": {"__typename": "Album", "uri": format!("spotify:album:{id}"), "name": id,
                    "date": {"isoString": date}}}})
        };
        let found = news(&[
            album("old", "2026-01-01T00:00:00Z", "SEEN"),
            json!({"content": {"__typename": "EventResponseWrapper", "data": {}}}),
            album("new", "2026-02-01T00:00:00Z", "NEW"),
        ]);
        let titles: Vec<_> = found.iter().map(|item| item.title.as_str()).collect();
        assert_eq!(titles, ["new", "old"]);
        assert!(found[0].fresh && !found[1].fresh);
    }
}
