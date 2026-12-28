//! Smart Shuffle: a playlist with songs that suit it mixed in. Spotify mixes
//! them, when the playlist is read through its "enhance" lens. Nothing is
//! added to the playlist itself.

use librespot_core::Session;
use librespot_protocol::extended_metadata::{
    BatchedEntityRequest, BatchedExtensionResponse, EntityRequest, ExtensionQuery,
};
use librespot_protocol::extension_kind::ExtensionKind;
use librespot_protocol::playlist4_external::{FormatListAttribute, SelectedListContent};
use protobuf::{CodedInputStream, EnumOrUnknown, Message as _};
use reqwest::Method;

use super::{Body, Client, Problem, Result, id_of};

/// A song of the mix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Enhanced {
    pub uri: String,
    /// Spotify put it in.
    pub added: bool,
}

/// The one answer to one question about one thing, as bytes. `None` when
/// Spotify has nothing on it.
pub(super) async fn extension(
    session: &Session,
    uri: &str,
    kind: ExtensionKind,
) -> Result<Option<Vec<u8>>> {
    let mut request = BatchedEntityRequest::new();
    request.entity_request.push(EntityRequest {
        entity_uri: uri.to_string(),
        query: vec![ExtensionQuery {
            extension_kind: EnumOrUnknown::new(kind),
            ..Default::default()
        }],
        ..Default::default()
    });
    let response = session.spclient().get_extended_metadata(request).await?;
    extension_in(&response, uri, kind)
}

fn extension_in(
    response: &BatchedExtensionResponse,
    uri: &str,
    kind: ExtensionKind,
) -> Result<Option<Vec<u8>>> {
    let answer = response
        .extended_metadata
        .iter()
        .filter(|array| array.extension_kind.enum_value() == Ok(kind))
        .flat_map(|array| &array.extension_data)
        .find(|data| data.entity_uri == uri);
    let status = answer.map_or(404, |data| data.header.status_code);
    log::debug!("account: {kind:?} was answered with {status}");
    match status {
        0 | 200 => Ok(answer
            .and_then(|data| data.extension_data.as_ref())
            .map(|any| any.value.clone())),
        404 => Ok(None),
        _ => Err(Problem::new(format!("{kind:?}: {status}"))),
    }
}

/// The playlist to read for the mix, if Spotify offers one.
pub(super) async fn offered(session: &Session, uri: &str) -> Result<Option<String>> {
    // Accounts that turned recommendations off are not offered it.
    if session.get_user_attribute("dsa-mode-enabled").as_deref() == Some("1") {
        return Ok(None);
    }
    let asked = match uri {
        "spotify:collection" => format!("spotify:user:{}:collection", session.username()),
        _ => uri.to_string(),
    };
    let Some(answer) = extension(session, &asked, ExtensionKind::SMART_SHUFFLE).await? else {
        return Ok(None);
    };
    Ok(lens(&answer, uri)?.filter(|lens| id_of(lens, "playlist").is_ok()))
}

/// `bool enabled = 1; string uri = 2`, without the URI for the playlist
/// itself.
fn lens(bytes: &[u8], uri: &str) -> Result<Option<String>> {
    let mut enabled = false;
    let mut named = String::new();
    let mut input = CodedInputStream::from_bytes(bytes);
    while let Some(tag) = input.read_raw_tag_or_eof()? {
        match tag {
            8 => enabled = input.read_bool()?,
            18 => named = input.read_string()?,
            _ => protobuf::rt::skip_field_for_tag(tag, &mut input)?,
        }
    }
    Ok(enabled.then(|| {
        if named.is_empty() {
            uri.to_string()
        } else {
            named
        }
    }))
}

const PAGE: usize = 300;
/// The most rows of one mix.
const MOST: usize = 6000;

/// The mix of one playlist, fresh.
pub(super) async fn read(
    session: &Session,
    client: &Client<'_>,
    playlist: &str,
) -> Result<Vec<Enhanced>> {
    let id = id_of(playlist, "playlist")?;
    // Without it Spotify may go on with the last mix.
    if let Err(error) = crate::chips::tune(session, client.http, id, "reset").await {
        log::debug!("smart shuffle: no new mix: {error:#}");
    }
    pages(client, id).await
}

async fn pages(client: &Client<'_>, id: &str) -> Result<Vec<Enhanced>> {
    let mut songs = Vec::new();
    let mut from = 0;
    loop {
        let endpoint = format!(
            "{}/playlist/v2/playlist/{id}?decorate=revision,length,attributes,owner&from={from}&length={PAGE}",
            client.base
        );
        let answer = client
            .send(
                "the mix of Smart Shuffle",
                Method::GET,
                &endpoint,
                &[("spotify-apply-lenses", "enhance")],
                Body::Nothing,
            )
            .await?;
        let list = SelectedListContent::parse_from_bytes(&answer)?;
        if from == 0 {
            let enhanced = is(
                &list.attributes.format_attributes,
                "enhanced_context",
                "true",
            );
            log::debug!(
                "smart shuffle: {} rows, the lens was applied: {enhanced}",
                list.length()
            );
            if !enhanced {
                return Err(Problem::new("Spotify gave the playlist without a mix"));
            }
        }
        let rows = &list.contents.items;
        songs.extend(
            rows.iter()
                .filter(|row| !row.uri().is_empty())
                .map(|row| Enhanced {
                    uri: row.uri().to_string(),
                    added: is(
                        &row.attributes.format_attributes,
                        "provider",
                        "enhanced_recommendation",
                    ),
                }),
        );
        from += rows.len();
        let length = usize::try_from(list.length()).unwrap_or_default();
        if rows.is_empty() || from >= length.min(MOST) {
            break;
        }
    }
    log::debug!(
        "smart shuffle: {} songs, {} of them added",
        songs.len(),
        songs.iter().filter(|song| song.added).count()
    );
    Ok(songs)
}

fn is(attributes: &[FormatListAttribute], key: &str, value: &str) -> bool {
    attributes
        .iter()
        .any(|attribute| attribute.key() == key && attribute.value() == value)
}

#[cfg(test)]
mod tests {
    use librespot_protocol::entity_extension_data::{
        EntityExtensionData, EntityExtensionDataHeader,
    };
    use librespot_protocol::extended_metadata::EntityExtensionDataArray;
    use librespot_protocol::playlist4_external::Item;
    use protobuf::MessageField;

    use super::*;

    fn attribute(key: &str, value: &str) -> FormatListAttribute {
        let mut attribute = FormatListAttribute::new();
        attribute.set_key(key.to_string());
        attribute.set_value(value.to_string());
        attribute
    }

    #[test]
    fn the_lens_names_a_playlist_or_means_the_one_asked_about() {
        let own = "spotify:playlist:own";
        assert_eq!(lens(&[8, 1], own).unwrap().as_deref(), Some(own));
        let mut other = vec![8, 1, 18, 3];
        other.extend(b"abc");
        assert_eq!(lens(&other, own).unwrap().as_deref(), Some("abc"));
        assert_eq!(lens(&[8, 0], own).unwrap(), None);
        assert_eq!(lens(&[], own).unwrap(), None);
        // A field that is not known yet.
        assert_eq!(lens(&[24, 7, 8, 1], own).unwrap().as_deref(), Some(own));
        assert!(lens(&[18, 9, 1], own).is_err());
    }

    #[test]
    fn an_extension_is_there_missing_or_failed() {
        let kind = ExtensionKind::SMART_SHUFFLE;
        let response = |status: i32| {
            let mut data = EntityExtensionData::new();
            data.entity_uri = "u".to_string();
            data.header = MessageField::some(EntityExtensionDataHeader {
                status_code: status,
                ..Default::default()
            });
            data.extension_data = MessageField::some(protobuf::well_known_types::any::Any {
                value: vec![8, 1],
                ..Default::default()
            });
            let mut array = EntityExtensionDataArray::new();
            array.extension_kind = EnumOrUnknown::new(kind);
            array.extension_data.push(data);
            let mut response = BatchedExtensionResponse::new();
            response.extended_metadata.push(array);
            response
        };
        assert_eq!(
            extension_in(&response(200), "u", kind),
            Ok(Some(vec![8, 1]))
        );
        assert_eq!(extension_in(&response(404), "u", kind), Ok(None));
        assert_eq!(extension_in(&response(200), "other", kind), Ok(None));
        assert!(extension_in(&response(500), "u", kind).is_err());
    }

    /// The test server takes text, so what goes through it stays ASCII.
    fn answer(lens: bool, rows: &[(&str, bool)], length: i32) -> String {
        let mut list = SelectedListContent::new();
        list.set_length(length);
        if lens {
            list.attributes
                .mut_or_insert_default()
                .format_attributes
                .push(attribute("enhanced_context", "true"));
        }
        let contents = list.contents.mut_or_insert_default();
        contents.set_pos(0);
        contents.set_truncated(false);
        for (uri, added) in rows {
            let mut item = Item::new();
            item.set_uri((*uri).to_string());
            if *added {
                item.attributes
                    .mut_or_insert_default()
                    .format_attributes
                    .push(attribute("provider", "enhanced_recommendation"));
            }
            contents.items.push(item);
        }
        String::from_utf8(list.write_to_bytes().unwrap()).unwrap()
    }

    #[tokio::test]
    async fn a_mix_is_read_through_the_lens_page_by_page() {
        let first = answer(true, &[("a", false), ("b", true)], 3);
        let second = answer(true, &[("c", false)], 3);
        let plain = answer(false, &[("a", false)], 1);
        let server =
            super::super::tests::Server::new(&[(200, &first), (200, &second), (200, &plain)]).await;
        let client = server.client();
        let songs = pages(&client, "abc").await.unwrap();
        let songs: Vec<(&str, bool)> = songs
            .iter()
            .map(|song| (song.uri.as_str(), song.added))
            .collect();
        assert_eq!(songs, [("a", false), ("b", true), ("c", false)]);
        assert!(pages(&client, "abc").await.is_err(), "no mix");
        let sent = server.sent();
        assert!(sent[0].head.contains("spotify-apply-lenses: enhance"));
        assert!(sent[0].line.ends_with("&from=0&length=300"));
        assert!(sent[1].line.ends_with("&from=2&length=300"));
    }
}
