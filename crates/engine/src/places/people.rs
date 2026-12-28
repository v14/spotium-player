//! People: their public side, who they follow, and the listener's own taste.

use serde_json::{Value, json};

use super::item::{Item, Kind, dotted, first_text, items, list, number, tracks};
use super::{ApiError, Place, Section, Source, Style, filled};
use crate::util::format_count;

const TOP: &str = "61b7353d3625780022dbc63d459eb64cd609e7e5e2a820f9160d65030efe2e15";
const TOP_LIMIT: u32 = 50;

pub async fn profile(source: &Source<'_>, name: &str) -> Result<Place, ApiError> {
    let endpoint = format!(
        "/user-profile-view/v3/profile/{}?playlist_limit=200&artist_limit=20",
        urlencoding::encode(name)
    );
    let answer = source.fetch("profile", &endpoint).await?;
    Ok(person(&answer, name))
}

fn person(answer: &Value, name: &str) -> Place {
    let either = |snake: &str, camel: &str| {
        number(answer, &format!("/{snake}")).or_else(|| number(answer, &format!("/{camel}")))
    };
    let followers = either("followers_count", "followersCount");
    let following = either("following_count", "followingCount");
    let playlists = either("total_public_playlists_count", "totalPublicPlaylistsCount");
    let found = |names: [&str; 2], kind: Kind| {
        names
            .iter()
            .map(|name| list(answer, &format!("/{name}")))
            .find(|found| !found.is_empty())
            .unwrap_or_default()
            .iter()
            .filter_map(|entry| entry_of(entry, kind))
            .collect::<Vec<_>>()
    };
    let mut place = Place {
        title: Some(first_text(answer, &["/name"]).unwrap_or_else(|| name.to_string())),
        subtitle: Some("Profile".into()),
        image: first_text(answer, &["/image_url", "/imageUrl"]).and_then(|url| address(&url)),
        ..Place::default()
    };
    place.fact("Public playlists", playlists.map(format_count));
    place.fact("Followers", followers.map(format_count));
    place.fact("Following", following.map(format_count));
    let people = |id: &str, title: &str, count: Option<u64>| {
        (count.unwrap_or(0) > 0).then(|| Item {
            uri: format!("spotify:user:{name}:{id}"),
            kind: Kind::Person,
            title: title.into(),
            subtitle: count.map(format_count),
            ..Item::default()
        })
    };
    place.sections = filled(vec![
        Section::new(
            "playlists",
            "Public playlists",
            Style::Grid,
            found(["public_playlists", "publicPlaylists"], Kind::Playlist),
        ),
        Section::new(
            "artists",
            "Recently played artists",
            Style::Shelf,
            found(
                ["recently_played_artists", "recentlyPlayedArtists"],
                Kind::Artist,
            ),
        ),
        Section::new(
            "people",
            "People",
            Style::List,
            [
                people("followers", "Followers", followers),
                people("following", "Following", following),
            ]
            .into_iter()
            .flatten()
            .collect(),
        ),
    ]);
    place
}

/// A picture's address, which people's come in two spellings of.
fn address(url: &str) -> Option<String> {
    if let Some(id) = url.strip_prefix("spotify:image:") {
        return Some(format!("https://i.scdn.co/image/{id}"));
    }
    super::item::web(Some(url.to_string()))
}

fn entry_of(entry: &Value, kind: Kind) -> Option<Item> {
    let uri = first_text(entry, &["/uri"]).filter(|uri| uri.starts_with("spotify:"))?;
    // Followed are artists and people both.
    let kind = match crate::util::uri_kind(&uri) {
        Some("artist") => Kind::Artist,
        Some("user") if kind != Kind::Playlist => Kind::Person,
        _ => kind,
    };
    let followers = number(entry, "/followers_count")
        .or_else(|| number(entry, "/followersCount"))
        .filter(|count| *count > 0)
        .map(|count| format!("{} followers", format_count(count)));
    let what = match kind {
        Kind::Artist => "Artist",
        Kind::Person => "Profile",
        _ => "Playlist",
    };
    let owner = first_text(entry, &["/owner_name", "/ownerName"]);
    Some(Item {
        uri,
        kind,
        title: first_text(entry, &["/name"])?,
        subtitle: dotted(&[Some(what), owner.as_deref().or(followers.as_deref())]),
        image: first_text(entry, &["/image_url", "/imageUrl"]).and_then(|url| address(&url)),
        ..Item::default()
    })
}

/// The people who follow somebody, or whom they follow.
pub async fn people(source: &Source<'_>, name: &str, which: &str) -> Result<Place, ApiError> {
    let endpoint = format!(
        "/user-profile-view/v3/profile/{}/{which}",
        urlencoding::encode(name)
    );
    let answer = source.fetch("people", &endpoint).await?;
    let found = list(&answer, "/profiles")
        .iter()
        .filter_map(|entry| entry_of(entry, Kind::Person))
        .collect();
    Ok(Place::of(filled(vec![Section::new(
        "people",
        "",
        Style::Grid,
        found,
    )])))
}

/// The listener's own top artists and songs, as Spotify counts them.
pub async fn top(source: &Source<'_>, span: &str) -> Result<Place, ApiError> {
    let (range, term) = match span {
        "half" => ("MEDIUM_TERM", "medium_term"),
        "year" => ("LONG_TERM", "long_term"),
        _ => ("SHORT_TERM", "short_term"),
    };
    let input = json!({
        "offset": 0, "limit": TOP_LIMIT, "sortBy": "AFFINITY", "timeRange": range,
    });
    let answer = source
        .ask(
            "userTopContent",
            TOP,
            json!({
                "includeTopArtists": true, "topArtistsInput": input,
                "includeTopTracks": true, "topTracksInput": input,
            }),
        )
        .await;
    if let Ok(answer) = &answer {
        let place = taste(answer);
        if !place.sections.is_empty() {
            return Ok(place);
        }
    }
    let (artists, songs) = tokio::join!(
        source.web.top_artists(term, TOP_LIMIT),
        source.web.top_tracks(term, TOP_LIMIT, 0),
    );
    if let (Err(error), Err(_)) = (&artists, &songs) {
        return Err(ApiError::Network(error.to_string()));
    }
    let artists = artists
        .map(|page| page.items)
        .unwrap_or_default()
        .into_iter()
        .map(|artist| Item {
            image: crate::api::models::pick_image(&artist.images, 300).map(str::to_string),
            uri: artist.uri,
            kind: Kind::Artist,
            title: artist.name,
            subtitle: Some("Artist".into()),
            ..Item::default()
        })
        .collect();
    let songs = songs.map(|page| page.items).unwrap_or_default();
    Ok(Place::of(top_sections(artists, songs)))
}

fn taste(answer: &Value) -> Place {
    Place::of(top_sections(
        items(list(answer, "/data/me/profile/topArtists/items")),
        tracks(list(answer, "/data/me/profile/topTracks/items")),
    ))
}

fn top_sections(artists: Vec<Item>, songs: Vec<crate::api::models::Track>) -> Vec<Section> {
    filled(vec![
        Section::new("artists", "Top artists", Style::Shelf, artists),
        Section::songs("songs", "Top songs", songs),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_person_shows_what_they_made_public() {
        let place = person(
            &json!({
                "name": "Robin", "image_url": "spotify:image:abc",
                "followers_count": 3, "following_count": 0,
                "public_playlists": [
                    {"uri": "spotify:playlist:a", "name": "Mine", "owner_name": "Robin",
                        "image_url": "https://i.scdn.co/image/p"},
                    {"name": "No address"},
                ],
                "recently_played_artists": [{"uri": "spotify:artist:x", "name": "Joni"}],
            }),
            "robin1",
        );
        assert_eq!(place.title.as_deref(), Some("Robin"));
        assert_eq!(place.image.as_deref(), Some("https://i.scdn.co/image/abc"));
        assert_eq!(place.sections[0].items.len(), 1);
        assert_eq!(place.sections[1].items[0].kind, Kind::Artist);
        let people = &place.sections[2].items;
        assert_eq!(people.len(), 1);
        assert_eq!(people[0].uri, "spotify:user:robin1:followers");
        assert_eq!(
            person(&json!({}), "robin1").title.as_deref(),
            Some("robin1")
        );
    }

    #[test]
    fn whom_somebody_follows_are_artists_and_people() {
        let artist = entry_of(
            &json!({"uri": "spotify:artist:x", "name": "Joni", "followers_count": 1200}),
            Kind::Person,
        )
        .unwrap();
        assert_eq!(artist.kind, Kind::Artist);
        assert_eq!(artist.subtitle.as_deref(), Some("Artist · 1,200 followers"));
    }

    #[test]
    fn top_artists_and_songs_are_read_together() {
        let place = taste(&json!({"data": {"me": {"profile": {
            "topArtists": {"items": [{"data": {"__typename": "Artist",
                "uri": "spotify:artist:x", "profile": {"name": "Joni"}}}]},
            "topTracks": {"items": [{"data": {"__typename": "Track",
                "uri": "spotify:track:a", "name": "River"}}]},
        }}}}));
        assert_eq!(place.sections[0].items.len(), 1);
        assert_eq!(place.sections[1].songs.len(), 1);
        assert!(taste(&json!({"data": {"me": null}})).sections.is_empty());
    }
}
