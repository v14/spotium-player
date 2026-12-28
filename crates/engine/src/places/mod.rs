//! The pages that are a header and shelves: Browse, a discography, a person,
//! a concert. Each is read with the listener's own session, and only read.
//!
//! Most of these requests are Spotify's own and were never promised to
//! anybody. A part that cannot be read is left out; a page fails only when
//! nothing of it came.

mod artist;
mod browse;
mod concerts;
mod item;
mod people;
mod podcast;
mod song;

use std::collections::HashMap;

use librespot_core::Session;
use serde_json::Value;

use crate::api::models::Track;
use crate::api::{ApiClient, ApiError};
use crate::pathfinder;

pub use item::{Item, Kind};
pub use podcast::{Line, Transcript};

/// Where a place is. `spotify:track:<id>` plays, so a song's page has an
/// address of its own.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Address {
    Browse,
    Genre(String),
    Section(String),
    /// A shelf of Home, in full.
    HomeShelf(String),
    PodcastCharts(String),
    WhatsNew,
    Recents,
    Top,
    Stats,
    SavedEpisodes,
    /// The rest hold an id.
    Discography(String),
    About(String),
    LikedBy(String),
    ArtistConcerts(String),
    Song(String),
    Credits(String),
    Episode(String),
    Profile(String),
    Followers(String),
    Following(String),
    Concerts,
    Concert(String),
    Venue(String),
    /// A radio's songs, by the address of what it is made from.
    Radio(String),
    /// Every song of the new releases.
    NewSongs,
}

impl Address {
    pub fn parse(uri: &str) -> Option<Self> {
        let parts: Vec<&str> = uri.split(':').collect();
        if parts.iter().any(|part| part.is_empty()) {
            return None;
        }
        let whole = || uri.to_string();
        Some(match parts.as_slice() {
            ["spotify", "browse"] => Self::Browse,
            ["spotify", "page", _] => Self::Genre(whole()),
            ["spotify", "section", _] => Self::Section(whole()),
            ["spotify", "home", shelf] => Self::HomeShelf((*shelf).to_string()),
            ["spotify", "podcastcharts", ..] => Self::PodcastCharts(whole()),
            ["spotify", "whats-new"] => Self::WhatsNew,
            ["spotify", "recents"] => Self::Recents,
            ["spotify", "top"] => Self::Top,
            ["spotify", "stats"] => Self::Stats,
            ["spotify", "episodes"] => Self::SavedEpisodes,
            ["spotify", "artist", id, "discography"] => Self::Discography((*id).to_string()),
            ["spotify", "artist", id, "about"] => Self::About((*id).to_string()),
            ["spotify", "artist", id, "liked"] => Self::LikedBy((*id).to_string()),
            ["spotify", "artist", id, "concerts"] => Self::ArtistConcerts((*id).to_string()),
            ["spotify", "track", id, "page"] => Self::Song((*id).to_string()),
            ["spotify", "track", id, "credits"] => Self::Credits((*id).to_string()),
            ["spotify", "episode", id, "page"] => Self::Episode((*id).to_string()),
            ["spotify", "user", name] => Self::Profile((*name).to_string()),
            ["spotify", "user", name, "followers"] => Self::Followers((*name).to_string()),
            ["spotify", "user", name, "following"] => Self::Following((*name).to_string()),
            ["spotify", "concerts"] => Self::Concerts,
            ["spotify", "concert", _] => Self::Concert(whole()),
            ["spotify", "venue", _] => Self::Venue(whole()),
            [
                "spotify",
                "radio",
                kind @ ("track" | "artist" | "album" | "playlist"),
                id,
            ] => Self::Radio(format!("spotify:{kind}:{id}")),
            ["spotify", "new-songs"] => Self::NewSongs,
            _ => return None,
        })
    }

    /// The kind of place, as the interface knows it.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Browse => "browse",
            Self::Genre(_) => "genre",
            Self::Section(_) | Self::HomeShelf(_) => "section",
            Self::PodcastCharts(_) => "charts",
            Self::WhatsNew => "whats_new",
            Self::Recents => "recents",
            Self::Top => "top",
            Self::Stats => "stats",
            Self::SavedEpisodes => "episodes",
            Self::Discography(_) => "discography",
            Self::About(_) => "about",
            Self::LikedBy(_) => "liked_songs",
            Self::ArtistConcerts(_) | Self::Concerts => "concerts",
            Self::Song(_) => "song",
            Self::Credits(_) => "credits",
            Self::Episode(_) => "episode",
            Self::Profile(_) => "profile",
            Self::Followers(_) | Self::Following(_) => "people",
            Self::Concert(_) => "concert",
            Self::Venue(_) => "venue",
            Self::Radio(_) => "radio",
            Self::NewSongs => "new_songs",
        }
    }
}

/// Whether an address is one of these.
pub fn is_place(uri: &str) -> bool {
    Address::parse(uri).is_some()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Style {
    #[default]
    Shelf,
    Grid,
    Tiles,
    List,
    Songs,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Section {
    /// Unique in its place.
    pub id: String,
    pub title: Option<String>,
    pub style: Style,
    pub items: Vec<Item>,
    /// Instead of `items`, for [`Style::Songs`].
    pub songs: Vec<Track>,
    /// How often the listener played each of the songs, where that is known.
    pub plays: Vec<u64>,
    /// Where all of it is.
    pub more: Option<String>,
    /// Where the rest of it starts, when there is more.
    pub next: Option<usize>,
}

impl Section {
    pub fn new(id: impl Into<String>, title: &str, style: Style, items: Vec<Item>) -> Self {
        Self {
            id: id.into(),
            title: (!title.is_empty()).then(|| title.to_string()),
            style,
            items,
            ..Self::default()
        }
    }

    pub fn songs(id: impl Into<String>, title: &str, songs: Vec<Track>) -> Self {
        Self {
            songs,
            ..Self::new(id, title, Style::Songs, Vec::new())
        }
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.songs.is_empty()
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub title: Option<String>,
    pub subtitle: Option<String>,
    pub image: Option<String>,
    pub color: Option<String>,
    pub text: Option<String>,
    pub facts: Vec<(String, String)>,
    pub links: Vec<Item>,
    pub pictures: Vec<String>,
    pub sections: Vec<Section>,
}

impl Place {
    fn of(sections: Vec<Section>) -> Self {
        Self {
            sections,
            ..Self::default()
        }
    }

    fn fact(&mut self, label: &str, value: Option<String>) {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            self.facts.push((label.to_string(), value));
        }
    }
}

/// Something to read.
#[derive(Clone, Debug, PartialEq)]
pub enum Reading {
    Place {
        address: Address,
        /// What is chosen, by the id of the choice.
        choices: Vec<(String, String)>,
        /// The rest of one section, from here on.
        from: Option<usize>,
    },
    /// What comes under the songs of an album, an artist or a podcast.
    More {
        uri: String,
        /// Of an album: its artist, and one of its songs.
        artist: Option<String>,
        song: Option<String>,
    },
    /// Home's own shelves for a filter: `music` or `podcasts`.
    Home {
        filter: String,
    },
    /// Towns by the start of their name.
    Towns {
        text: String,
    },
    Transcript {
        uri: String,
    },
    /// The parts of an episode.
    Chapters {
        uri: String,
    },
    /// When each thing was last played from here. See [`crate::listens`].
    Played,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Place(Box<Place>),
    Transcript(Transcript),
    /// By address, in milliseconds since 1970.
    Played(HashMap<String, i64>),
}

/// The value chosen for `id`, or `usual`.
pub(crate) fn chosen<'a>(choices: &'a [(String, String)], id: &str, usual: &'a str) -> &'a str {
    choices
        .iter()
        .find(|(choice, _)| choice == id)
        .map_or(usual, |(_, option)| option.as_str())
}

/// Where everything is asked.
pub struct Source<'a> {
    pub session: &'a Session,
    pub web: &'a ApiClient,
    /// Which Web API sign-in Home is for. Only [`Reading::Home`] needs it.
    pub home_token: Option<String>,
}

impl Source<'_> {
    async fn ask(&self, operation: &str, hash: &str, variables: Value) -> Result<Value, ApiError> {
        pathfinder::query(self.session, self.web, operation, hash, variables).await
    }

    /// Asks one of the session's own addresses for JSON.
    async fn fetch(&self, what: &str, endpoint: &str) -> Result<Value, ApiError> {
        let answer = self
            .session
            .spclient()
            .request_as_json(&http::Method::GET, endpoint, None, None)
            .await;
        match answer {
            Ok(bytes) => {
                log::debug!("Spotify read what={what} bytes={}", bytes.len());
                serde_json::from_slice(&bytes)
                    .map_err(|_| ApiError::Decode("Spotify answered with something else.".into()))
            }
            Err(error) => {
                log::debug!("Spotify read what={what} failed kind={:?}", error.kind);
                Err(ApiError::Network("Spotify could not answer this.".into()))
            }
        }
    }

    pub async fn read(&self, reading: &Reading) -> Result<Answer, ApiError> {
        let place = match reading {
            Reading::Place {
                address,
                choices,
                from,
            } => self.place(address, choices, *from).await?,
            Reading::More { uri, artist, song } => {
                Place::of(self.more(uri, artist.as_deref(), song.as_deref()).await)
            }
            Reading::Home { filter } => browse::home(self, filter).await?,
            Reading::Towns { text } => concerts::towns(self, text).await?,
            Reading::Transcript { uri } => {
                return podcast::transcript(self, uri).await.map(Answer::Transcript);
            }
            Reading::Chapters { uri } => podcast::chapters(self, uri).await?,
            // This computer's own, which Spotify is not asked for.
            Reading::Played => return Ok(Answer::Played(HashMap::new())),
        };
        log::debug!(
            "read a place sections={} items={}",
            place.sections.len(),
            place
                .sections
                .iter()
                .map(|section| section.items.len() + section.songs.len())
                .sum::<usize>()
        );
        Ok(Answer::Place(Box::new(place)))
    }

    async fn place(
        &self,
        address: &Address,
        choices: &[(String, String)],
        from: Option<usize>,
    ) -> Result<Place, ApiError> {
        match address {
            Address::Browse => browse::all(self).await,
            Address::Genre(uri) => browse::genre(self, uri).await,
            Address::Section(uri) => browse::section(self, uri, from.unwrap_or(0)).await,
            Address::PodcastCharts(uri) => podcast::charts(self, uri).await,
            Address::WhatsNew => browse::whats_new(self, chosen(choices, "kind", "all")).await,
            Address::Top => people::top(self, chosen(choices, "span", "month")).await,
            Address::SavedEpisodes => podcast::saved(self).await,
            Address::Discography(id) => {
                artist::discography(
                    self,
                    id,
                    chosen(choices, "group", "all"),
                    chosen(choices, "order", "newest"),
                    from.unwrap_or(0),
                )
                .await
            }
            Address::About(id) => artist::about(self, id).await,
            Address::ArtistConcerts(id) => concerts::of_artist(self, id).await,
            Address::Song(id) => song::page(self, id).await,
            Address::Credits(id) => song::credits(self, id).await,
            Address::Episode(id) => podcast::episode(self, id).await,
            Address::Profile(name) => people::profile(self, name).await,
            Address::Followers(name) => people::people(self, name, "followers").await,
            Address::Following(name) => people::people(self, name, "following").await,
            Address::Concerts => {
                concerts::near(
                    self,
                    chosen(choices, "town", ""),
                    chosen(choices, "radius", "50"),
                )
                .await
            }
            Address::Concert(uri) => concerts::concert(self, uri).await,
            Address::Venue(uri) => concerts::venue(self, uri, from.unwrap_or(0)).await,
            // These are made of what the app already has.
            Address::HomeShelf(_)
            | Address::Recents
            | Address::Stats
            | Address::LikedBy(_)
            | Address::Radio(_)
            | Address::NewSongs => Err(ApiError::Decode("Nothing to ask Spotify for.".into())),
        }
    }

    async fn more(&self, uri: &str, artist: Option<&str>, song: Option<&str>) -> Vec<Section> {
        let sections = match crate::util::uri_kind(uri) {
            Some("artist") => artist::more(self, uri).await,
            Some("album") => song::beside_album(self, uri, artist, song).await,
            Some("show") => podcast::similar(self, uri).await,
            _ => Vec::new(),
        };
        filled(sections)
    }
}

/// Only the sections with something in them.
fn filled(sections: Vec<Section>) -> Vec<Section> {
    sections
        .into_iter()
        .filter(|section| !section.is_empty())
        .collect()
}

/// The answer had none of what was asked for.
fn missing(what: &str) -> ApiError {
    ApiError::Decode(format!("Spotify has no {what} to show."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_is_known_by_its_address() {
        assert_eq!(Address::parse("spotify:browse"), Some(Address::Browse));
        assert_eq!(
            Address::parse("spotify:artist:x:about"),
            Some(Address::About("x".into()))
        );
        assert_eq!(
            Address::parse("spotify:page:abc"),
            Some(Address::Genre("spotify:page:abc".into()))
        );
        // What plays, what has a page of songs, and what is nothing at all.
        for uri in [
            "spotify:track:x",
            "spotify:artist:x",
            "spotify:playlist:x",
            "spotify:home",
            "spotify:artist::about",
            "spotify:user:",
            "https://open.spotify.com/concert/x",
            "",
        ] {
            assert_eq!(Address::parse(uri), None, "{uri}");
        }
    }

    #[test]
    fn a_choice_falls_back_to_the_usual_one() {
        let choices = vec![("order".to_string(), "oldest".to_string())];
        assert_eq!(chosen(&choices, "order", "newest"), "oldest");
        assert_eq!(chosen(&choices, "group", "all"), "all");
    }
}
