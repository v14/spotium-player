//! Podcasts: saved episodes, an episode's page, its parts and its words,
//! what is like a show, and the charts.

use std::collections::{BTreeSet, HashMap};

use librespot_core::SpotifyUri;
use librespot_protocol::extended_metadata::{BatchedEntityRequest, EntityRequest, ExtensionQuery};
use librespot_protocol::extension_kind::ExtensionKind;
use protobuf::{CodedInputStream, EnumOrUnknown};
use serde_json::{Value, json};

use super::artist::{plain, shelf};
use super::item::{Item, Kind, color, dotted, first_text, list, millis, number, text, web};
use super::{ApiError, Place, Section, Source, Style, filled, missing};
use crate::api::models::{Episode, PlayableItem, pick_image};
use crate::i18n::Locale;
use crate::session_reads;
use crate::util::{format_date, format_episode_ms, uri_id, uri_kind};

const LIKE_THIS: &str = "6c369ff272a666b31fef1629c169925a1bd80f372195396c82304142cacd89e8";
/// The episodes somebody saved for later, as Spotify's apps name the set.
const SAVED: &str = "listenlater";
/// Rows of one metadata request.
const BATCH: usize = 100;
const SAVED_LIMIT: usize = 1000;
const COVER: u32 = 300;
const PICTURE: u32 = 640;

/// The words of an episode.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transcript {
    pub language: Option<String>,
    pub lines: Vec<Line>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    /// Not known when the words are not timed.
    pub ms: Option<u64>,
    pub text: String,
    pub heading: bool,
}

fn id_of<'a>(uri: &'a str, kind: &str) -> Result<&'a str, ApiError> {
    uri_id(uri)
        .filter(|id| {
            uri_kind(uri) == Some(kind) && id.chars().all(|letter| letter.is_ascii_alphanumeric())
        })
        .ok_or_else(|| missing("such address"))
}

pub async fn transcript(source: &Source<'_>, uri: &str) -> Result<Transcript, ApiError> {
    let id = id_of(uri, "episode")?;
    let endpoint = format!(
        "/transcript-read-along/v2/episode/{id}?format=json&maxSentenceLength=100&excludeCC=false"
    );
    let answer = source.fetch("transcript", &endpoint).await?;
    let transcript = words(&answer);
    if transcript.lines.is_empty() {
        return Err(missing("transcript"));
    }
    Ok(transcript)
}

fn words(answer: &Value) -> Transcript {
    let timed = !text(answer, "/timeSyncedStatus").is_some_and(|status| {
        let status = status.to_ascii_uppercase();
        status.contains("UNSYNCED") || status.contains("NOT_SYNCED")
    });
    let mut lines: Vec<Line> = Vec::new();
    for section in list(answer, "/section") {
        // Protobuf's JSON leaves a zero out.
        let ms = timed.then(|| number(section, "/startMs").unwrap_or(0));
        let mut add = |found: Option<String>, heading: bool| {
            if let Some(text) = found {
                lines.push(Line { ms, text, heading });
            }
        };
        add(text(section, "/title/title"), true);
        add(text(section, "/musicClosedCaption/text"), false);
        add(text(section, "/text/sentence/text"), false);
    }
    Transcript {
        language: text(answer, "/language"),
        lines,
    }
}

/// The parts of an episode, as one list.
pub async fn chapters(source: &Source<'_>, uri: &str) -> Result<Place, ApiError> {
    id_of(uri, "episode")?;
    let kind = ExtensionKind::DISPLAY_SEGMENTS;
    let mut request = BatchedEntityRequest::new();
    request.entity_request.push(EntityRequest {
        entity_uri: uri.into(),
        query: vec![ExtensionQuery {
            extension_kind: EnumOrUnknown::new(kind),
            ..Default::default()
        }],
        ..Default::default()
    });
    let response = source
        .session
        .spclient()
        .get_extended_metadata(request)
        .await
        .map_err(|error| {
            log::debug!("chapters failed kind={:?}", error.kind);
            ApiError::Network("Spotify could not answer this.".into())
        })?;
    let mut found = Vec::new();
    for array in &response.extended_metadata {
        if array.extension_kind.enum_value() != Ok(kind) {
            continue;
        }
        for data in &array.extension_data {
            log::debug!(
                "chapters status={} provider={}",
                data.header.status_code,
                array.header.provider_error_status
            );
            if data.entity_uri == uri
                && matches!(data.header.status_code, 0 | 200)
                && let Some(data) = data.extension_data.as_ref()
            {
                found = parts(&data.value).unwrap_or_default();
            }
        }
    }
    Ok(Place::of(filled(vec![Section::new(
        "chapters",
        "Chapters",
        Style::List,
        found,
    )])))
}

/// `DisplaySegmentsExtension` of `display_segments_extension.proto`, which
/// librespot has and does not build: 2 is a segment, whose 4 is where it
/// starts, 3 how long it is, 6 its title, 7 a line below and 8 a picture.
/// A lone part is the whole episode, and says nothing.
fn parts(bytes: &[u8]) -> protobuf::Result<Vec<Item>> {
    let mut found = Vec::new();
    let mut input = CodedInputStream::from_bytes(bytes);
    while let Some(tag) = input.read_raw_tag_or_eof()? {
        match tag {
            0x12 => found.extend(part(&input.read_bytes()?)?),
            _ => protobuf::rt::skip_field_for_tag(tag, &mut input)?,
        }
    }
    found.sort_by_key(|item| item.seek_to);
    Ok(if found.len() > 1 { found } else { Vec::new() })
}

fn part(bytes: &[u8]) -> protobuf::Result<Option<Item>> {
    let (mut starts, mut length) = (0, 0);
    let (mut title, mut subtitle, mut image) = (String::new(), None, None);
    let mut input = CodedInputStream::from_bytes(bytes);
    while let Some(tag) = input.read_raw_tag_or_eof()? {
        match tag {
            0x18 => length = input.read_int32()?,
            0x20 => starts = input.read_int32()?,
            0x32 => title = input.read_string()?,
            0x3a => subtitle = Some(input.read_string()?).filter(|text| !text.is_empty()),
            0x42 => image = web(Some(input.read_string()?)),
            _ => protobuf::rt::skip_field_for_tag(tag, &mut input)?,
        }
    }
    Ok((!title.trim().is_empty()).then(|| Item {
        kind: Kind::Chapter,
        title: title.trim().to_string(),
        subtitle,
        image,
        seek_to: u64::try_from(starts).ok(),
        duration_ms: u64::try_from(length).ok().filter(|length| *length > 0),
        ..Item::default()
    }))
}

/// Episodes by their addresses. One that is gone is left out.
async fn episodes(
    source: &Source<'_>,
    uris: &[String],
) -> Result<HashMap<String, Episode>, ApiError> {
    let mut found = HashMap::new();
    let mut failed = None;
    for batch in uris.chunks(BATCH) {
        let asked: Vec<SpotifyUri> = batch
            .iter()
            .filter_map(|uri| SpotifyUri::from_uri(uri).ok())
            .collect();
        let tolerated: BTreeSet<String> = batch.iter().cloned().collect();
        match session_reads::metadata_tolerating(source.session, asked.iter(), &tolerated).await {
            Ok(details) => found.extend(details.into_iter().filter_map(|(uri, item)| match item {
                PlayableItem::Episode(episode) => Some((uri, episode)),
                PlayableItem::Track(_) => None,
            })),
            Err(_) => failed = Some(ApiError::Network("Spotify could not answer this.".into())),
        }
    }
    log::debug!("episodes asked={} read={}", uris.len(), found.len());
    match failed {
        Some(error) if found.is_empty() => Err(error),
        _ => Ok(found),
    }
}

/// Each saved episode with when it was saved, newest first.
async fn saved_uris(source: &Source<'_>) -> Result<Vec<(String, i64)>, ApiError> {
    let mut saved: Vec<(String, i64)> = Vec::new();
    let mut token = String::new();
    loop {
        let page = source
            .session
            .spclient()
            .get_collection_page(SAVED, &token, 500)
            .await
            .map_err(|error| {
                log::debug!("saved episodes failed kind={:?}", error.kind);
                ApiError::Network("Spotify could not answer this.".into())
            })?;
        saved.extend(
            page.items
                .iter()
                .filter(|item| !item.is_removed && uri_kind(&item.uri) == Some("episode"))
                .map(|item| (item.uri.clone(), item.added_at * 1000)),
        );
        let last = page.next_page_token.is_empty() || page.next_page_token == token;
        if last || saved.len() >= SAVED_LIMIT {
            break;
        }
        token = page.next_page_token;
    }
    saved.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
    saved.truncate(SAVED_LIMIT);
    Ok(saved)
}

pub async fn saved(source: &Source<'_>) -> Result<Place, ApiError> {
    // Only the Web API says how far each was heard, and only of the newest.
    let (session, web) = tokio::join!(
        async {
            let saved = saved_uris(source).await?;
            let uris: Vec<String> = saved.iter().map(|(uri, _)| uri.clone()).collect();
            let details = episodes(source, &uris).await?;
            Ok::<_, ApiError>((saved, details))
        },
        source.web.saved_episodes(0, 50),
    );
    let known: Vec<(Episode, Option<i64>)> = web
        .map(|page| page.items)
        .unwrap_or_default()
        .into_iter()
        .map(|saved| (saved.episode, saved.added_at.as_deref().and_then(millis)))
        .collect();
    let items = match session {
        Ok((saved, mut details)) => saved
            .into_iter()
            .filter_map(|(uri, at)| {
                let mut episode = details.remove(&uri)?;
                episode.resume_point = known
                    .iter()
                    .find(|(known, _)| known.uri == uri)
                    .and_then(|(known, _)| known.resume_point.clone());
                Some(card(&episode, Some(at)))
            })
            .collect(),
        Err(error) if known.is_empty() => return Err(error),
        Err(_) => known
            .iter()
            .map(|(episode, at)| card(episode, *at))
            .collect(),
    };
    Ok(Place::of(filled(vec![Section::new(
        "episodes",
        "",
        Style::List,
        items,
    )])))
}

fn card(episode: &Episode, at: Option<i64>) -> Item {
    let show = episode.show.as_ref().map(|show| show.name.as_str());
    let date = episode
        .release_date
        .as_deref()
        .map(|date| format_date(Locale::English, date));
    Item {
        uri: episode.uri.clone(),
        kind: Kind::Episode,
        title: episode.name.clone(),
        subtitle: dotted(&[Some("Episode"), show]),
        detail: dotted(&[
            date.as_deref(),
            (episode.duration_ms > 0)
                .then(|| format_episode_ms(Locale::English, episode.duration_ms))
                .as_deref(),
        ]),
        image: pick_image(&episode.images, COVER).map(str::to_string),
        at,
        duration_ms: (episode.duration_ms > 0).then_some(episode.duration_ms.into()),
        progress_ms: episode.resume_ms().map(u64::from),
        finished: episode
            .resume_point
            .as_ref()
            .map(|point| point.fully_played),
        ..Item::default()
    }
}

pub async fn episode(source: &Source<'_>, id: &str) -> Result<Place, ApiError> {
    let uri = format!("spotify:episode:{id}");
    id_of(&uri, "episode")?;
    let asked = [uri.clone()];
    let (details, parts) = tokio::join!(episodes(source, &asked), chapters(source, &uri));
    let episode = details?
        .remove(&uri)
        .ok_or_else(|| missing("such episode"))?;
    let mut place = about(&episode);
    if let Ok(parts) = parts {
        place.sections.extend(parts.sections);
    }
    Ok(place)
}

fn about(episode: &Episode) -> Place {
    let show = episode.show.as_ref();
    let mut place = Place {
        title: Some(episode.name.clone()),
        subtitle: show.map(|show| show.name.clone()),
        image: pick_image(&episode.images, PICTURE).map(str::to_string),
        text: Some(plain(&episode.description)).filter(|text| !text.is_empty()),
        ..Place::default()
    };
    let date = episode.release_date.as_deref();
    place.fact(
        "Released",
        date.map(|date| format_date(Locale::English, date)),
    );
    if episode.duration_ms > 0 {
        let length = format_episode_ms(Locale::English, episode.duration_ms);
        place.fact("Length", Some(length));
    }
    place.sections.push(Section::new(
        "episode",
        "",
        Style::List,
        vec![card(episode, None)],
    ));
    if let Some(show) = show {
        place.sections.push(Section::new(
            "show",
            "Podcast",
            Style::Shelf,
            vec![Item {
                uri: show.uri.clone(),
                kind: Kind::Show,
                title: show.name.clone(),
                subtitle: Some("Podcast".into()),
                image: pick_image(&episode.images, COVER).map(str::to_string),
                ..Item::default()
            }],
        ));
    }
    place
}

/// The shelves at the end of a podcast.
pub async fn similar(source: &Source<'_>, uri: &str) -> Vec<Section> {
    let answer = source
        .ask(
            "internalLinkRecommenderShow",
            LIKE_THIS,
            json!({"uri": uri}),
        )
        .await;
    let mut section = shelf(
        &answer,
        "similar",
        "More like this",
        "/data/seoRecommendedPodcast/items",
    );
    section.items.retain(|item| item.uri != uri);
    vec![section]
}

/// The charts of the listener's country, or any chart by its address.
pub async fn charts(source: &Source<'_>, uri: &str) -> Result<Place, ApiError> {
    let country = source.session.country().to_lowercase();
    let start = uri == "spotify:podcastcharts";
    let asked = if start {
        if country.is_empty() {
            "spotify:podcastcharts:regions".to_string()
        } else {
            format!("spotify:podcastcharts:region:{country}")
        }
    } else {
        uri.to_string()
    };
    let endpoint = format!(
        "/podcast-charts-service/v2/charts/hubs?page_uri={}",
        urlencoding::encode(&asked)
    );
    let answer = source.fetch("podcast charts", &endpoint).await?;
    let mut place = chart(&answer);
    if start && !country.is_empty() && !place.sections.is_empty() {
        let links = [
            (
                format!("spotify:podcastcharts:categories:{country}"),
                "Categories",
            ),
            (
                "spotify:podcastcharts:regions".to_string(),
                "Other countries",
            ),
        ];
        let items = links
            .into_iter()
            .map(|(uri, title)| Item {
                uri,
                kind: Kind::Genre,
                title: title.into(),
                ..Item::default()
            })
            .collect();
        place
            .sections
            .push(Section::new("charts", "", Style::Tiles, items));
    }
    if place.sections.is_empty() {
        return Err(missing("charts"));
    }
    Ok(place)
}

/// A page of the old "hubs" kind: a header, and rows that may hold rows.
fn chart(answer: &Value) -> Place {
    let mut items = Vec::new();
    rows(list(answer, "/body"), &mut items);
    let style = if items.iter().all(|item: &Item| item.kind == Kind::Genre) {
        Style::Tiles
    } else {
        Style::List
    };
    Place {
        title: text(answer, "/header/text/title"),
        subtitle: text(answer, "/header/text/subtitle"),
        image: web(text(answer, "/header/images/main/uri")),
        color: color(answer, "/header/custom/color"),
        ..Place::of(filled(vec![Section::new("chart", "", style, items)]))
    }
}

fn rows(found: &[Value], items: &mut Vec<Item>) {
    for row in found {
        rows(list(row, "/children"), items);
        let Some(uri) = first_text(
            row,
            &["/metadata/uri", "/target/uri", "/events/click/data/uri"],
        ) else {
            continue;
        };
        let kind = match uri_kind(&uri) {
            Some("show") => Kind::Show,
            Some("episode") => Kind::Episode,
            Some("podcastcharts") => Kind::Genre,
            _ => continue,
        };
        let Some(title) = text(row, "/text/title") else {
            continue;
        };
        if items.iter().any(|item| item.uri == uri) {
            continue;
        }
        items.push(Item {
            uri,
            kind,
            title,
            subtitle: text(row, "/text/subtitle"),
            image: web(text(row, "/images/main/uri")),
            ..Item::default()
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::models::{ResumePoint, Show};

    #[test]
    fn a_transcript_keeps_headings_and_drops_what_is_empty() {
        let answer = json!({"language": "en", "timeSyncedStatus": "SYLLABLE_SYNCED", "section": [
            {"title": {"title": "Speaker 1"}},
            {"startMs": 1500, "text": {"sentence": {"text": "Hello there."}}},
            {"startMs": "2500", "musicClosedCaption": {"text": "[music]"}},
            {"startMs": 3000, "fallback": {}},
        ]});
        let read = words(&answer);
        assert_eq!(read.language.as_deref(), Some("en"));
        assert_eq!(read.lines.len(), 3);
        assert!(read.lines[0].heading);
        assert_eq!(read.lines[0].ms, Some(0));
        assert_eq!(read.lines[2].ms, Some(2500));
        let mut untimed = answer;
        untimed["timeSyncedStatus"] = json!("NOT_SYNCED");
        assert_eq!(words(&untimed).lines[1].ms, None);
        assert!(words(&json!({})).lines.is_empty());
    }

    fn segment(start: i32, title: &str) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut out = protobuf::CodedOutputStream::vec(&mut bytes);
            out.write_string(1, "spotify:segment:x").unwrap();
            out.write_int32(3, 5000).unwrap();
            out.write_int32(4, start).unwrap();
            out.write_string(6, title).unwrap();
            out.flush().unwrap();
        }
        bytes
    }

    fn extension(segments: &[Vec<u8>]) -> Vec<u8> {
        let mut bytes = Vec::new();
        {
            let mut out = protobuf::CodedOutputStream::vec(&mut bytes);
            out.write_string(1, "spotify:episode:x").unwrap();
            for segment in segments {
                out.write_bytes(2, segment).unwrap();
            }
            out.write_int32(3, 9000).unwrap();
            out.flush().unwrap();
        }
        bytes
    }

    #[test]
    fn chapters_come_in_order_and_need_names() {
        let read = parts(&extension(&[
            segment(4000, "Second"),
            segment(0, "First"),
            segment(8000, ""),
        ]))
        .unwrap();
        assert_eq!(read.len(), 2);
        assert_eq!(read[0].title, "First");
        assert_eq!(read[1].seek_to, Some(4000));
        assert_eq!(read[1].duration_ms, Some(5000));
        assert!(parts(&extension(&[segment(0, "All")])).unwrap().is_empty());
        assert!(parts(&[0x12, 0xff]).is_err());
    }

    #[test]
    fn an_episode_says_how_far_it_was_heard() {
        let episode = Episode {
            uri: "spotify:episode:x".into(),
            name: "One".into(),
            duration_ms: 3_600_000,
            description: "<p>About <b>this</b></p>".into(),
            release_date: Some("2026-03-02".into()),
            resume_point: Some(ResumePoint {
                fully_played: false,
                resume_position_ms: 60_000,
            }),
            show: Some(Show {
                uri: "spotify:show:y".into(),
                name: "A show".into(),
                ..Show::default()
            }),
            ..Episode::default()
        };
        let place = about(&episode);
        assert_eq!(place.text.as_deref(), Some("About this"));
        assert_eq!(place.sections.len(), 2);
        let card = &place.sections[0].items[0];
        assert_eq!(card.progress_ms, Some(60_000));
        assert_eq!(card.finished, Some(false));
        assert_eq!(card.subtitle.as_deref(), Some("Episode · A show"));
    }

    #[test]
    fn a_chart_lists_shows_or_leads_on() {
        let place = chart(&json!({
            "header": {"text": {"title": "Top podcasts"}},
            "body": [
                {"children": [{"metadata": {"uri": "spotify:show:a"}, "text": {"title": "A"},
                    "images": {"main": {"uri": "https://i.scdn.co/image/a"}}}]},
                {"metadata": {"uri": "spotify:show:b"}, "text": {"title": "B"}},
                {"metadata": {"uri": "spotify:track:c"}, "text": {"title": "C"}},
                {"text": {"title": "No address"}},
            ],
        }));
        assert_eq!(place.title.as_deref(), Some("Top podcasts"));
        assert_eq!(place.sections[0].style, Style::List);
        assert_eq!(place.sections[0].items.len(), 2);
        let regions = chart(&json!({"body": [
            {"metadata": {"uri": "spotify:podcastcharts:region:nl"}, "text": {"title": "NL"}},
        ]}));
        assert_eq!(regions.sections[0].style, Style::Tiles);
    }
}
