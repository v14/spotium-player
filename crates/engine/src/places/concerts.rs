//! Concerts near a town, of an artist and at a venue. Tickets are sold on
//! the web: a concert only names the addresses.

use serde_json::{Value, json};

use super::item::{
    Item, Kind, dotted, first_text, items, list, number, picture, text, wall_clock, web,
};
use super::{ApiError, Place, Section, Source, Style, filled, missing};

const FEED: &str = "9cae2dbee3f47904c60bab45256260b3ddb9844d5ef25038c17112619d14ce9a";
const CONCERT: &str = "9b582a69061f6648858515c2aa6d4a2273ac49b74eb5dbc612bc1299a9f2f13e";
const VENUE: &str = "6c55ebc91fc13a25d7df590c4a9031dd1dcdc25716192d7f848a8270f49d2c13";
const OF_ARTIST: &str = "ef53c43b865496b9890b7167eab1dc614a8949ef9451b3c41184ea888de8bd2b";
const TOWNS: &str = "43ededefcba8b3f519fd0c2d6c025dfeec9f742cf47d04a3c3711d95b27deda3";
const TOWN_OF_ACCOUNT: &str = "079939378ca79b67c6d047be9152ea940d21f10bbfa2f5d4cf4d8320d87774c2";
const VENUE_PAGE: usize = 20;
const PICTURE: u32 = 1000;

/// Towns whose name starts with `words`. An item's address is the town's id.
pub async fn towns(source: &Source<'_>, words: &str) -> Result<Place, ApiError> {
    let answer = source
        .ask("searchConcertLocations", TOWNS, json!({"query": words}))
        .await?;
    let found = list(&answer, "/data/concertLocations/items")
        .iter()
        .filter_map(town)
        .collect();
    Ok(Place::of(vec![Section::new(
        "towns",
        "",
        Style::List,
        found,
    )]))
}

fn town(data: &Value) -> Option<Item> {
    let id =
        text(data, "/geonameId").or_else(|| number(data, "/geonameId").map(|id| id.to_string()))?;
    let name = text(data, "/name");
    Some(Item {
        uri: id,
        kind: Kind::Town,
        title: text(data, "/fullName").or_else(|| dotted(&[name.as_deref()]))?,
        ..Item::default()
    })
}

/// Concerts around a town, or around the one the account has.
pub async fn near(source: &Source<'_>, id: &str, radius: &str) -> Result<Place, ApiError> {
    let known = if id.is_empty() {
        source
            .ask("userLocation", TOWN_OF_ACCOUNT, json!({}))
            .await
            .ok()
            .and_then(|answer| town(answer.pointer("/data/me/profile/location")?))
    } else {
        None
    };
    let id = known.as_ref().map_or(id, |town| town.uri.as_str());
    if id.is_empty() {
        // Without a town there is nothing to look around; the app asks for one.
        return Ok(Place::default());
    }
    let answer = source
        .ask(
            "concertFeed",
            FEED,
            json!({
                "geoHash": null,
                "geonameId": id,
                "dateRange": null,
                "conceptUris": [],
                "radiusInKm": radius.parse::<u32>().unwrap_or(50),
                "paginationKey": null,
            }),
        )
        .await?;
    let mut place = Place::of(feed(&answer));
    place.subtitle = known.map(|town| town.title);
    Ok(place)
}

fn feed(answer: &Value) -> Vec<Section> {
    let mut sections = Vec::new();
    for group in list(answer, "/data/liveEventsFeed/sections") {
        let inner = list(group, "/sections");
        let groups = if inner.is_empty() {
            std::slice::from_ref(group)
        } else {
            inner
        };
        for group in groups {
            let title = first_text(
                group,
                &["/title/transformedLabel", "/title", "/key", "/name"],
            )
            .unwrap_or_default();
            sections.push(Section::new(
                format!("concerts-{}", sections.len()),
                &title,
                Style::List,
                items(list(group, "/concerts")),
            ));
        }
    }
    filled(sections)
}

pub async fn of_artist(source: &Source<'_>, id: &str) -> Result<Place, ApiError> {
    let answer = source
        .ask(
            "ArtistConcerts",
            OF_ARTIST,
            json!({
                "artistUri": format!("spotify:artist:{id}"),
                "geoHash": null,
                "includeNearby": true,
            }),
        )
        .await?;
    Ok(Place::of(artist_dates(&answer)))
}

fn artist_dates(answer: &Value) -> Vec<Section> {
    let near = items(list(answer, "/data/nearby/concerts/items"));
    let mut all = items(list(answer, "/data/concerts/concerts/items"));
    all.retain(|item| !near.iter().any(|near| near.uri == item.uri));
    let rest = if near.is_empty() { "" } else { "Elsewhere" };
    filled(vec![
        Section::new("near", "Near you", Style::List, near),
        Section::new("all", rest, Style::List, all),
    ])
}

pub async fn concert(source: &Source<'_>, uri: &str) -> Result<Place, ApiError> {
    let answer = source
        .ask(
            "concert",
            CONCERT,
            json!({"uri": uri, "authenticated": true}),
        )
        .await?;
    answer
        .pointer("/data/concert")
        .and_then(evening)
        .ok_or_else(|| missing("such concert"))
}

fn evening(data: &Value) -> Option<Place> {
    let card = super::item::item(data)?;
    let mut place = Place {
        title: Some(card.title),
        subtitle: card.detail,
        image: picture(data, "/headerImage/data/sources", PICTURE).or(card.image),
        links: list(data, "/offers/items")
            .iter()
            .filter_map(tickets)
            .collect(),
        ..Place::default()
    };
    place.fact(
        "Doors open",
        text(data, "/doorsOpenTimeIsoString").and_then(|time| wall_clock(&time)),
    );
    place.fact(
        "Where",
        dotted(&[
            first_text(data, &["/venue/data/name", "/location/name"]).as_deref(),
            text(data, "/location/city").as_deref(),
        ]),
    );
    place.fact("Age", text(data, "/ageRestriction").map(|age| said(&age)));
    let status = text(data, "/status").filter(|status| {
        ["CANCELLED", "CANCELED", "POSTPONED", "RESCHEDULED"].contains(&status.as_str())
    });
    place.fact("Status", status.map(|status| said(&status)));
    let venue = text(data, "/venue/data/uri")
        .filter(|uri| super::is_place(uri))
        .zip(text(data, "/venue/data/name"))
        .map(|(uri, name)| Item {
            uri,
            kind: Kind::Venue,
            title: name,
            subtitle: dotted(&[Some("Venue"), text(data, "/location/city").as_deref()]),
            ..Item::default()
        });
    place.sections = filled(vec![
        Section::new(
            "artists",
            "Line-up",
            Style::Shelf,
            items(list(data, "/artists/items")),
        ),
        Section::new("venue", "Venue", Style::List, venue.into_iter().collect()),
        Section::new(
            "related",
            "More concerts",
            Style::List,
            items(list(data, "/relatedConcerts/items")),
        ),
    ]);
    Some(place)
}

/// Somebody who sells tickets, on their own site.
fn tickets(offer: &Value) -> Option<Item> {
    let sale = match text(offer, "/saleType").as_deref() {
        Some("PRESALE") => Some("Presale"),
        Some("RESALE") => Some("Resale"),
        _ => None,
    };
    let left = match text(offer, "/availability").as_deref() {
        Some("SOLD_OUT") => Some("Sold out"),
        Some("NOT_ON_SALE") => Some("Not on sale yet"),
        _ => None,
    };
    let price = text(offer, "/minPrice").map(|price| format!("From {price}"));
    let code = text(offer, "/accessCode").map(|code| format!("Code {code}"));
    Some(Item {
        kind: Kind::Link,
        url: Some(web(text(offer, "/url"))?),
        title: text(offer, "/providerName").unwrap_or_else(|| "Tickets".into()),
        subtitle: dotted(&[sale, left, price.as_deref(), code.as_deref()]),
        ..Item::default()
    })
}

/// `ALL_AGES` in words.
fn said(name: &str) -> String {
    let words = name.replace('_', " ").to_lowercase();
    let mut letters = words.chars();
    letters
        .next()
        .map(|first| first.to_uppercase().chain(letters).collect())
        .unwrap_or_default()
}

pub async fn venue(source: &Source<'_>, uri: &str, from: usize) -> Result<Place, ApiError> {
    let answer = source
        .ask(
            "venue",
            VENUE,
            json!({"uri": uri, "offset": from, "limit": VENUE_PAGE}),
        )
        .await?;
    answer
        .pointer("/data/venue")
        .and_then(|venue| hall(venue, from))
        .ok_or_else(|| missing("such venue"))
}

fn hall(data: &Value, from: usize) -> Option<Place> {
    let entries = list(data, "/concerts/items");
    let next = number(data, "/concerts/pagingInfo/nextOffset")
        .map(|next| next as usize)
        .filter(|next| *next > from && !entries.is_empty());
    let concerts = Section {
        next,
        ..Section::new("concerts", "Concerts", Style::List, items(entries))
    };
    let city = text(data, "/address/city");
    Some(Place {
        title: Some(text(data, "/name")?),
        subtitle: dotted(&[city.as_deref(), text(data, "/address/country").as_deref()]),
        ..Place::of(vec![concerts])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(id: &str) -> Value {
        json!({"__typename": "ConcertV2", "uri": format!("spotify:concert:{id}"), "title": id,
            "startDateIsoString": "2026-07-05T20:00:00+02:00",
            "location": {"name": "The Hall", "city": "Utrecht"}})
    }

    #[test]
    fn the_feed_comes_in_either_shape() {
        let answer = json!({"data": {"liveEventsFeed": {"sections": [
            {"title": "For you", "concerts": [at("a")]},
            {"paginationKey": "x", "sections": [
                {"key": "July 2026", "concerts": [at("b"), {"data": at("c")}]},
                {"key": "August 2026", "concerts": []},
            ]},
        ]}}});
        let read = feed(&answer);
        assert_eq!(read.len(), 2);
        assert_eq!(read[1].title.as_deref(), Some("July 2026"));
        assert_eq!(read[1].items.len(), 2);
        assert_eq!(
            read[0].items[0].detail.as_deref(),
            Some("Sun 5 Jul 2026, 20:00")
        );
    }

    #[test]
    fn a_concert_near_is_not_named_twice() {
        let read = artist_dates(&json!({"data": {
            "nearby": {"concerts": {"items": [{"data": at("a")}]}},
            "concerts": {"concerts": {"items": [{"data": at("a")}, {"data": at("b")}]}},
        }}));
        assert_eq!(read[0].items.len(), 1);
        assert_eq!(read[1].items[0].title, "b");
        assert_eq!(read[1].title.as_deref(), Some("Elsewhere"));
    }

    #[test]
    fn tickets_are_addresses_on_the_web() {
        let mut data = at("a");
        data["ageRestriction"] = json!("ALL_AGES");
        data["status"] = json!("SCHEDULED");
        data["venue"] = json!({"data": {"uri": "spotify:venue:v", "name": "The Hall"}});
        data["offers"] = json!({"items": [
            {"url": "https://tickets.example/a", "providerName": "Shop", "saleType": "PRESALE",
                "minPrice": "€ 20"},
            {"url": "http://plain.example", "providerName": "Plain"},
        ]});
        let place = evening(&data).unwrap();
        assert_eq!(place.links.len(), 1);
        assert_eq!(
            place.links[0].subtitle.as_deref(),
            Some("Presale · From € 20")
        );
        assert!(place.facts.contains(&("Age".into(), "All ages".into())));
        assert!(!place.facts.iter().any(|(label, _)| label == "Status"));
        assert_eq!(place.sections[0].items[0].uri, "spotify:venue:v");
        assert_eq!(evening(&json!({"__typename": "NotFound"})), None);
    }

    #[test]
    fn a_venue_goes_on() {
        let data = json!({"name": "The Hall", "address": {"city": "Utrecht", "country": "NL"},
            "concerts": {"items": [{"data": at("a")}], "pagingInfo": {"nextOffset": 20}}});
        let place = hall(&data, 0).unwrap();
        assert_eq!(place.subtitle.as_deref(), Some("Utrecht · NL"));
        assert_eq!(place.sections[0].next, Some(20));
        assert_eq!(hall(&data, 20).unwrap().sections[0].next, None);
    }

    #[test]
    fn a_town_is_known_by_its_number() {
        let read = town(&json!({"geonameId": 2745912, "fullName": "Utrecht, NL"})).unwrap();
        assert_eq!(
            (read.uri.as_str(), read.title.as_str()),
            ("2745912", "Utrecht, NL")
        );
        assert_eq!(town(&json!({"name": "Nowhere"})), None);
    }
}
