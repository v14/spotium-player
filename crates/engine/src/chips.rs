//! The chips Spotify shows over a list of songs. Over a playlist it can tune
//! they are signals: sending one has Spotify build the playlist anew. Over
//! Liked Songs they are tags, which narrow what shows and change nothing.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use anyhow::Context as _;
use librespot_core::{Session, spotify_id::SpotifyId};
use librespot_protocol::extended_metadata::{
    BatchedEntityRequest, BatchedExtensionResponse, EntityRequest, ExtensionQuery,
};
use librespot_protocol::extension_kind::ExtensionKind;
use librespot_protocol::playlist4_external::{ListSignals, SelectedListContent};
use librespot_protocol::signal_model::Signal;
use protobuf::{CodedInputStream, EnumOrUnknown, Message as _};
use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderValue};

use crate::session_reads::{self, Failure};

/// Signals with this name are chips. A playlist can offer others, which
/// Spotify's own app does not show either.
const CONTROL: &str = "session_control_display";
/// Where a chip's words are, by its id.
const DISPLAY_NAME: &str = "session_control_display.displayName.";
/// Which signal the playlist was built by.
const SELECTED: &str = "session_control.selected_signals";
/// The signal that takes the selected one back.
pub const RESET: &str = "session-control-reset";

/// What a playlist can be tuned to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tuning {
    pub chips: Vec<TuningChip>,
    /// The signal of the selected chip.
    pub selected: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TuningChip {
    pub id: String,
    pub label: String,
    /// What is sent to Spotify for it.
    pub signal: String,
}

/// A tag over Liked Songs, and the liked songs that have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LikedFilter {
    pub id: String,
    pub label: String,
    pub uris: HashSet<String>,
}

fn attribute<'a>(list: &'a SelectedListContent, key: &str) -> Option<&'a str> {
    list.attributes
        .format_attributes
        .iter()
        .find(|attribute| attribute.key() == key)
        .map(|attribute| attribute.value())
        .filter(|value| !value.is_empty())
}

/// The wide picture some of Spotify's playlists have for their header.
pub(crate) fn header_image(list: &SelectedListContent) -> Option<String> {
    ["header_image_url_desktop", "image_url"]
        .into_iter()
        .filter_map(|key| attribute(list, key))
        .find_map(session_reads::image_url)
}

/// The chips a playlist comes with, or `None` when they could not be read.
/// Its header may leave the signals out while its attributes name them, so
/// one more read asks for them with a row.
pub(crate) async fn tuning(
    session: &Session,
    id: &str,
    header: &SelectedListContent,
) -> Option<Tuning> {
    let named = header
        .attributes
        .format_attributes
        .iter()
        .any(|attribute| attribute.key().starts_with(CONTROL));
    let mut found = tuning_in(header, &header.contents.available_signals);
    if named && header.contents.available_signals.is_empty() {
        // The page waits for its header, and should not for this.
        let read = session_reads::content(session, id, 0, 1);
        match tokio::time::timeout(Duration::from_secs(5), read).await {
            Ok(Ok((list, _))) => {
                log::debug!(
                    "tuning: the header had no signals, a read with a row had {}",
                    list.contents.available_signals.len()
                );
                found = tuning_in(header, &list.contents.available_signals);
            }
            _ => {
                log::debug!("tuning: the signals could not be read");
                return None;
            }
        }
    }
    if named || !header.contents.available_signals.is_empty() {
        log::debug!(
            "tuning: {} signals, {} chips, selected: {}",
            header.contents.available_signals.len(),
            found.chips.len(),
            found.selected.is_some()
        );
    }
    Some(found)
}

fn tuning_in(header: &SelectedListContent, signals: &[Signal]) -> Tuning {
    let chips: Vec<TuningChip> = signals
        .iter()
        .filter(|signal| signal.identifier.starts_with(CONTROL))
        .filter_map(|signal| {
            let id = signal.identifier.rsplit('$').next()?;
            (!id.is_empty()).then(|| TuningChip {
                id: id.to_string(),
                label: attribute(header, &format!("{DISPLAY_NAME}{id}"))
                    .unwrap_or(id)
                    .to_string(),
                signal: signal.identifier.clone(),
            })
        })
        .collect();
    let selected = attribute(header, SELECTED)
        .filter(|selected| chips.iter().any(|chip| chip.signal == *selected))
        .map(str::to_string);
    Tuning { chips, selected }
}

/// Has Spotify build a playlist anew by one signal, only ever because the
/// listener pressed its chip. The signal is sent once, whatever comes back.
pub(crate) async fn tune(
    session: &Session,
    http: &reqwest::Client,
    id: &str,
    signal: &str,
) -> anyhow::Result<()> {
    let (list, _) = session_reads::content(session, id, 0, 0)
        .await
        .map_err(|failure| match failure {
            Failure::Definitive(error) => anyhow::anyhow!("{error}"),
            Failure::Retry(error) => error,
        })
        .context("the playlist's revision could not be read")?;
    let (path, body) = signal_request(id, list.revision(), signal)?;
    let endpoint = format!("{}{path}", session.spclient().base_url().await?);
    let login = session.login5().auth_token().await?;
    let client_token = session.spclient().client_token().await?;
    send_signal(http, &endpoint, &login.access_token, &client_token, body).await
}

fn signal_request(id: &str, revision: &[u8], signal: &str) -> anyhow::Result<(String, Vec<u8>)> {
    let id = SpotifyId::from_base62(id)?.to_base62();
    let mut signals = ListSignals::new();
    if !revision.is_empty() {
        signals.set_base_revision(revision.to_vec());
    }
    signals.emitted_signals.push(Signal {
        identifier: signal.to_string(),
        ..Default::default()
    });
    Ok((
        format!("/playlist/v2/playlist/{id}/signals"),
        signals.write_to_bytes()?,
    ))
}

async fn send_signal(
    http: &reqwest::Client,
    endpoint: &str,
    bearer: &str,
    client_token: &str,
    body: Vec<u8>,
) -> anyhow::Result<()> {
    const PROTOBUF: HeaderValue = HeaderValue::from_static("application/x-protobuf");
    let response = http
        .post(endpoint)
        .bearer_auth(bearer)
        .header("client-token", client_token)
        .header(CONTENT_TYPE, PROTOBUF)
        .header(ACCEPT, PROTOBUF)
        .body(body)
        .send()
        .await
        .map_err(reqwest::Error::without_url)?;
    let status = response.status();
    let answer = response.bytes().await.unwrap_or_default();
    let revision = SelectedListContent::parse_from_bytes(&answer)
        .is_ok_and(|list| !list.revision().is_empty());
    log::debug!(
        "tuning: the signal was answered with HTTP {}, {} bytes, a revision among them: {revision}",
        status.as_u16(),
        answer.len()
    );
    anyhow::ensure!(status.is_success(), "HTTP {}", status.as_u16());
    Ok(())
}

/// The collection set with the liked songs. Saved albums are in it too.
const LIKED: &str = "collection";
/// A tag is worth a chip from this many liked songs on.
const ENOUGH: usize = 15;
const MOST_FILTERS: usize = 15;
/// Songs whose tags are asked for at once.
const BATCH: usize = 300;

/// The tags of songs, by URI, so that opening Liked Songs again asks only
/// for new ones. Bounded: it starts over rather than grow without end.
static TAGS: std::sync::Mutex<Option<HashMap<String, Vec<String>>>> = std::sync::Mutex::new(None);
const TAGS_LIMIT: usize = 20_000;

/// The chips over Liked Songs, each with its songs. Everything here is read;
/// nothing on the account changes.
pub(crate) async fn liked_filters(
    session: &Session,
    http: &reqwest::Client,
) -> anyhow::Result<Vec<LikedFilter>> {
    let endpoint = format!(
        "{}/content-filter/v1/liked-songs?subjective=true",
        session.spclient().base_url().await?
    );
    let login = session.login5().auth_token().await?;
    let client_token = session.spclient().client_token().await?;
    let response = http
        .get(endpoint)
        .bearer_auth(&login.access_token)
        .header("client-token", &client_token)
        .header(ACCEPT, HeaderValue::from_static("application/json"))
        .send()
        .await
        .map_err(reqwest::Error::without_url)?;
    let status = response.status();
    let body = response
        .bytes()
        .await
        .map_err(reqwest::Error::without_url)?;
    log::debug!(
        "liked filters: answered with HTTP {}, {} bytes",
        status.as_u16(),
        body.len()
    );
    anyhow::ensure!(status.is_success(), "HTTP {}", status.as_u16());
    // What the parser says can quote the answer.
    let body = serde_json::from_slice(&body)
        .map_err(|_| anyhow::anyhow!("the filters came in an unknown form"))?;
    let offered = filters_in(&body);
    log::debug!("liked filters: {} offered", offered.len());
    if offered.is_empty() {
        return Ok(Vec::new());
    }
    let songs = liked_songs(session).await?;
    let tags = song_tags(session, &songs).await?;
    let filters = matched(offered, &tags);
    log::debug!(
        "liked filters: {} songs, {} with tags, {} filters with enough of them",
        songs.len(),
        tags.values().filter(|tags| !tags.is_empty()).count(),
        filters.len()
    );
    Ok(filters)
}

/// The names of the filters and the tag each asks for. One that asks for
/// something else than a tag is left out.
fn filters_in(body: &serde_json::Value) -> Vec<(String, String)> {
    let text = |filter: &serde_json::Value, keys: [&str; 2]| {
        keys.iter()
            .find_map(|key| filter.get(key)?.as_str())
            .map(|text| text.trim().to_string())
            .filter(|text| !text.is_empty())
    };
    body.get("contentFilters")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|filter| {
            let query = text(filter, ["query", "filter"])?;
            let tag = query.strip_prefix("tags contains ")?.trim();
            Some((text(filter, ["title", "name"])?, tag.to_string()))
        })
        .filter(|(_, tag)| !tag.is_empty())
        .collect()
}

async fn liked_songs(session: &Session) -> anyhow::Result<Vec<String>> {
    let mut songs = Vec::new();
    let mut token = String::new();
    // Spotify pages the set; a page that repeats its token would loop.
    for _ in 0..60 {
        let page = session
            .spclient()
            .get_collection_page(LIKED, &token, 500)
            .await?;
        songs.extend(
            page.items
                .into_iter()
                .filter(|item| !item.is_removed && item.uri.starts_with("spotify:track:"))
                .map(|item| item.uri),
        );
        if page.next_page_token.is_empty() || page.next_page_token == token {
            return Ok(songs);
        }
        token = page.next_page_token;
    }
    anyhow::bail!("Spotify kept paging the liked songs")
}

async fn song_tags(
    session: &Session,
    songs: &[String],
) -> anyhow::Result<HashMap<String, Vec<String>>> {
    let mut tags: HashMap<String, Vec<String>> = {
        let known = TAGS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        songs
            .iter()
            .filter_map(|uri| Some((uri.clone(), known.as_ref()?.get(uri)?.clone())))
            .collect()
    };
    let missing: Vec<&String> = songs
        .iter()
        .filter(|uri| !tags.contains_key(*uri))
        .collect();
    for batch in missing.chunks(BATCH) {
        let response = session
            .spclient()
            .get_extended_metadata(tags_request(batch))
            .await?;
        let read = tags_in(&response);
        log::debug!(
            "liked filters: asked for the tags of {} songs, {} answered",
            batch.len(),
            read.len()
        );
        let mut known = TAGS.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let known = known.get_or_insert_with(HashMap::new);
        if known.len() + read.len() > TAGS_LIMIT {
            known.clear();
        }
        known.extend(read.iter().map(|(uri, tags)| (uri.clone(), tags.clone())));
        tags.extend(read);
    }
    Ok(tags)
}

fn tags_request(uris: &[&String]) -> BatchedEntityRequest {
    let mut request = BatchedEntityRequest::new();
    for uri in uris {
        request.entity_request.push(EntityRequest {
            entity_uri: (*uri).clone(),
            query: vec![ExtensionQuery {
                extension_kind: EnumOrUnknown::new(ExtensionKind::TRACK_DESCRIPTOR),
                ..Default::default()
            }],
            ..Default::default()
        });
    }
    request
}

/// The tags of the songs Spotify answered for. A song without any is there
/// with none; one whose lookup failed is not there.
fn tags_in(response: &BatchedExtensionResponse) -> HashMap<String, Vec<String>> {
    response
        .extended_metadata
        .iter()
        .filter(|array| array.extension_kind.enum_value() == Ok(ExtensionKind::TRACK_DESCRIPTOR))
        .flat_map(|array| &array.extension_data)
        .filter_map(|data| {
            let tags = match data.header.status_code {
                404 => Vec::new(),
                0 | 200 => match data.extension_data.as_ref() {
                    Some(any) => descriptors(&any.value).ok()?,
                    None => Vec::new(),
                },
                _ => return None,
            };
            Some((data.entity_uri.clone(), tags))
        })
        .collect()
}

/// The words of an `ExtensionDescriptorData`, which librespot has no type
/// for: `repeated ExtensionDescriptor descriptors = 1`, each with its
/// `string text = 1`.
fn descriptors(bytes: &[u8]) -> protobuf::Result<Vec<String>> {
    const FIRST: u32 = 10;
    let mut found = Vec::new();
    let mut input = CodedInputStream::from_bytes(bytes);
    while let Some(tag) = input.read_raw_tag_or_eof()? {
        if tag != FIRST {
            protobuf::rt::skip_field_for_tag(tag, &mut input)?;
            continue;
        }
        let descriptor = input.read_bytes()?;
        let mut descriptor = CodedInputStream::from_bytes(&descriptor);
        while let Some(tag) = descriptor.read_raw_tag_or_eof()? {
            if tag == FIRST {
                found.push(descriptor.read_string()?.to_lowercase());
            } else {
                protobuf::rt::skip_field_for_tag(tag, &mut descriptor)?;
            }
        }
    }
    Ok(found)
}

fn matched(
    offered: Vec<(String, String)>,
    tags: &HashMap<String, Vec<String>>,
) -> Vec<LikedFilter> {
    let mut seen = HashSet::new();
    offered
        .into_iter()
        .filter(|(_, tag)| seen.insert(tag.clone()))
        .map(|(label, id)| {
            let tag = id.to_lowercase();
            LikedFilter {
                uris: tags
                    .iter()
                    .filter(|(_, tags)| tags.contains(&tag))
                    .map(|(uri, _)| uri.clone())
                    .collect(),
                id,
                label,
            }
        })
        .filter(|filter| filter.uris.len() >= ENOUGH)
        .take(MOST_FILTERS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use librespot_protocol::entity_extension_data::{
        EntityExtensionData, EntityExtensionDataHeader,
    };
    use librespot_protocol::extended_metadata::EntityExtensionDataArray;
    use librespot_protocol::playlist4_external::FormatListAttribute;

    const ID: &str = "37i9dQZF1E8UXBoz02kGID";
    const CHILL: &str = "session_control_display$rows$chill";
    const VIDEO: &str = "session_control_display$rows$video_first_with_icon";

    fn list(signals: &[&str], attributes: &[(&str, &str)]) -> SelectedListContent {
        let mut list = SelectedListContent::new();
        for signal in signals {
            list.contents
                .mut_or_insert_default()
                .available_signals
                .push(Signal {
                    identifier: signal.to_string(),
                    ..Default::default()
                });
        }
        for (key, value) in attributes {
            let mut attribute = FormatListAttribute::new();
            attribute.set_key(key.to_string());
            attribute.set_value(value.to_string());
            list.attributes
                .mut_or_insert_default()
                .format_attributes
                .push(attribute);
        }
        list
    }

    fn read(list: &SelectedListContent) -> Tuning {
        tuning_in(list, &list.contents.available_signals)
    }

    #[test]
    fn a_playlist_offers_its_controls_as_chips() {
        let list = list(
            &["another_signal$x", CHILL, VIDEO],
            &[
                ("session_control_display.displayName.chill", "Chill"),
                ("session_control.selected_signals", CHILL),
            ],
        );
        let tuning = read(&list);
        assert_eq!(tuning.selected.as_deref(), Some(CHILL));
        assert_eq!(
            tuning.chips,
            [
                TuningChip {
                    id: "chill".into(),
                    label: "Chill".into(),
                    signal: CHILL.into(),
                },
                // Without words of its own it goes by its id.
                TuningChip {
                    id: "video_first_with_icon".into(),
                    label: "video_first_with_icon".into(),
                    signal: VIDEO.into(),
                },
            ]
        );
    }

    #[test]
    fn a_plain_playlist_has_no_chips_and_none_selected() {
        assert_eq!(read(&list(&[], &[])), Tuning::default());
        // Selected, but not among those offered.
        let odd = list(&[CHILL], &[("session_control.selected_signals", VIDEO)]);
        assert_eq!(read(&odd).selected, None);
        let empty = list(&[CHILL], &[("session_control.selected_signals", "")]);
        assert_eq!(read(&empty).selected, None);
    }

    #[test]
    fn the_wide_picture_made_for_the_desktop_goes_first() {
        let wide = ("header_image_url_desktop", "https://example.invalid/wide");
        let other = ("image_url", "spotify:image:ab12");
        assert_eq!(
            header_image(&list(&[], &[other, wide])).as_deref(),
            Some("https://example.invalid/wide")
        );
        assert_eq!(
            header_image(&list(&[], &[other])).as_deref(),
            Some("https://i.scdn.co/image/ab12")
        );
        let unusable = ("header_image_url_desktop", "file:///etc/hosts");
        assert_eq!(header_image(&list(&[], &[unusable])), None);
        assert_eq!(header_image(&list(&[], &[])), None);
    }

    #[test]
    fn a_tap_becomes_one_signal_on_the_playlists_revision() {
        let (path, body) = signal_request(ID, b"revision", CHILL).unwrap();
        assert_eq!(path, format!("/playlist/v2/playlist/{ID}/signals"));
        let sent = ListSignals::parse_from_bytes(&body).unwrap();
        assert_eq!(sent.base_revision(), b"revision");
        assert_eq!(
            sent.emitted_signals,
            [Signal {
                identifier: CHILL.into(),
                ..Default::default()
            }]
        );
        assert!(signal_request("../me", b"", CHILL).is_err());
    }

    /// Whether Spotify took a signal whose answer was lost is not known, so
    /// it is never sent again.
    #[tokio::test]
    async fn a_signal_is_sent_once_whatever_comes_back() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        for status in [Some(200), None, Some(409), Some(503), Some(307)] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let endpoint = format!("http://{address}/signals");
            let location = endpoint.clone();
            let server = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut bytes = Vec::new();
                let mut buffer = [0u8; 4096];
                while !bytes.ends_with(b"signal") {
                    let received = socket.read(&mut buffer).await.unwrap();
                    assert!(received > 0);
                    bytes.extend_from_slice(&buffer[..received]);
                }
                let request = String::from_utf8_lossy(&bytes).to_lowercase();
                assert!(request.starts_with("post /signals "));
                assert!(request.contains("content-type: application/x-protobuf\r\n"));
                if let Some(status) = status {
                    let response = format!(
                        "HTTP/1.1 {status} Test\r\nRetry-After: 0\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    );
                    socket.write_all(response.as_bytes()).await.unwrap();
                }
                drop(socket);
                assert!(
                    tokio::time::timeout(Duration::from_millis(250), listener.accept())
                        .await
                        .is_err(),
                    "one tap must send exactly one signal"
                );
            });
            let http =
                crate::http::build_collection_client(&crate::settings::ProxyConfig::Off).unwrap();
            let result = tokio::time::timeout(
                Duration::from_secs(2),
                send_signal(&http, &endpoint, "dummy", "dummy", b"signal".to_vec()),
            )
            .await
            .expect("a signal must return without retrying");
            assert_eq!(result.is_ok(), status == Some(200));
            server.await.unwrap();
        }
    }

    #[test]
    fn only_filters_by_tag_are_read() {
        let body = serde_json::json!({"contentFilters": [
            {"title": "Chill", "query": "tags contains chill"},
            {"name": "Indie rock", "filter": "tags contains indie rock"},
            {"title": "Long", "query": "duration > 5"},
            {"title": "Nothing", "query": "tags contains "},
            {"query": "tags contains nameless"},
        ]});
        assert_eq!(
            filters_in(&body),
            [
                ("Chill".to_string(), "chill".to_string()),
                ("Indie rock".to_string(), "indie rock".to_string()),
            ]
        );
        assert!(filters_in(&serde_json::json!({})).is_empty());
        assert!(filters_in(&serde_json::json!([1])).is_empty());
    }

    /// `ExtensionDescriptorData` as Spotify writes it, weights included.
    fn descriptor_data(words: &[&str]) -> Vec<u8> {
        let mut data = Vec::new();
        for word in words {
            let mut descriptor = Vec::new();
            let mut writer = protobuf::CodedOutputStream::vec(&mut descriptor);
            writer.write_string(1, word).unwrap();
            writer.write_float(2, 0.5).unwrap();
            writer.write_enum(3, 1).unwrap();
            writer.flush().unwrap();
            drop(writer);
            let mut writer = protobuf::CodedOutputStream::vec(&mut data);
            writer.write_bytes(1, &descriptor).unwrap();
            writer.flush().unwrap();
            drop(writer);
        }
        data
    }

    #[test]
    fn the_tags_of_songs_are_asked_for_and_read() {
        let uris = ["spotify:track:a".to_string(), "spotify:track:b".to_string()];
        let request = tags_request(&uris.iter().collect::<Vec<_>>());
        assert_eq!(request.entity_request.len(), 2);
        assert_eq!(request.entity_request[1].entity_uri, "spotify:track:b");
        assert_eq!(
            request.entity_request[1].query[0]
                .extension_kind
                .enum_value(),
            Ok(ExtensionKind::TRACK_DESCRIPTOR)
        );

        let mut array = EntityExtensionDataArray::new();
        array.extension_kind = EnumOrUnknown::new(ExtensionKind::TRACK_DESCRIPTOR);
        for (uri, status, data) in [
            ("a", 200, Some(descriptor_data(&["Chill", "indie rock"]))),
            ("b", 404, None),
            ("c", 500, None),
            ("d", 200, Some(vec![10, 200])),
        ] {
            let data = EntityExtensionData {
                entity_uri: format!("spotify:track:{uri}"),
                header: Some(EntityExtensionDataHeader {
                    status_code: status,
                    ..Default::default()
                })
                .into(),
                extension_data: data
                    .map(|value| protobuf::well_known_types::any::Any {
                        value,
                        ..Default::default()
                    })
                    .into(),
                ..Default::default()
            };
            array.extension_data.push(data);
        }
        let mut response = BatchedExtensionResponse::new();
        response.extended_metadata.push(array);
        assert_eq!(
            tags_in(&response),
            HashMap::from([
                (
                    "spotify:track:a".to_string(),
                    vec!["chill".to_string(), "indie rock".to_string()]
                ),
                ("spotify:track:b".to_string(), Vec::new()),
            ])
        );
    }

    #[test]
    fn a_filter_needs_fifteen_songs_and_fifteen_filters_are_the_most() {
        let tags: HashMap<String, Vec<String>> = (0..ENOUGH)
            .map(|song| {
                let mut tags: Vec<String> = (0..20).map(|tag| format!("tag {tag}")).collect();
                if song > 0 {
                    tags.push("rare".to_string());
                }
                (format!("spotify:track:{song}"), tags)
            })
            .collect();
        let offer = |tag: String| (tag.to_uppercase(), tag);
        let mut offered = vec![
            offer("rare".to_string()),
            ("Again".to_string(), "Tag 0".to_string()),
            ("Again".to_string(), "Tag 0".to_string()),
        ];
        offered.extend((1..20).map(|tag| offer(format!("tag {tag}"))));
        let filters = matched(offered, &tags);
        assert_eq!(filters.len(), MOST_FILTERS);
        assert_eq!(
            (filters[0].id.as_str(), filters[0].label.as_str()),
            ("Tag 0", "Again")
        );
        assert_eq!(filters[0].uris.len(), ENOUGH);
        assert_eq!(filters[1].id, "tag 1");
    }
}
