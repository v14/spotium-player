//! Songs that would suit a playlist.

use librespot_core::{Session, SpotifyUri};
use reqwest::Method;
use serde_json::{Value, json};

use super::{Client, Result, id_of, items, text};
use crate::api::models::Track;

const SONGS: u32 = 10;

/// Songs for a playlist, none of those in `skip`, which are songs' URIs.
pub(super) async fn read(
    session: &Session,
    client: &Client<'_>,
    playlist: &str,
    skip: &[String],
) -> Result<Vec<Track>> {
    let uris = asked(client, playlist, skip).await?;
    let songs = crate::session_reads::songs(session, &uris).await?;
    log::debug!(
        "suggested songs: {} named, {} with details",
        uris.len(),
        songs.len()
    );
    Ok(songs)
}

async fn asked(client: &Client<'_>, playlist: &str, skip: &[String]) -> Result<Vec<SpotifyUri>> {
    id_of(playlist, "playlist")?;
    let skip: Vec<&str> = skip
        .iter()
        .filter_map(|uri| id_of(uri, "track").ok())
        .collect();
    let answer = client
        .json(
            "suggested songs",
            Method::POST,
            "/playlistextender/extendp/",
            Some(json!({
                "playlistURI": playlist,
                "trackSkipIDs": skip,
                "numResults": SONGS,
            })),
        )
        .await?;
    Ok(named(&answer))
}

fn named(answer: &Value) -> Vec<SpotifyUri> {
    let mut uris: Vec<SpotifyUri> = Vec::new();
    for song in items(answer, "/recommendedTracks") {
        let Some(id) = text(song, "/id") else {
            continue;
        };
        let uri = if id.starts_with("spotify:") {
            id
        } else {
            format!("spotify:track:{id}")
        };
        if let Ok(uri @ SpotifyUri::Track { .. }) = SpotifyUri::from_uri(&uri)
            && !uris.contains(&uri)
        {
            uris.push(uri);
        }
    }
    uris
}

#[cfg(test)]
mod tests {
    use super::super::tests::Server;
    use super::*;

    #[tokio::test]
    async fn songs_are_asked_for_by_playlist_without_those_known() {
        let server = Server::new(&[(
            200,
            r#"{"recommendedTracks":[
                {"id":"4uLU6hMCjMI75M1A2tKUQC","name":"x"},
                {"id":"spotify:track:4uLU6hMCjMI75M1A2tKUQC"},
                {"id":"not an id"},{}]}"#,
        )])
        .await;
        let skip = [
            "spotify:track:0VjIjW4GlUZAMYd2vXMi3b".to_string(),
            "spotify:local:a:b:c:1".to_string(),
        ];
        let songs = asked(&server.client(), "spotify:playlist:abc", &skip)
            .await
            .unwrap();
        assert_eq!(songs.len(), 1);
        assert_eq!(songs[0].to_uri(), "spotify:track:4uLU6hMCjMI75M1A2tKUQC");
        let sent = server.sent();
        assert_eq!(sent[0].line, "POST /playlistextender/extendp/");
        assert_eq!(
            sent[0].json(),
            json!({
                "playlistURI": "spotify:playlist:abc",
                "trackSkipIDs": ["0VjIjW4GlUZAMYd2vXMi3b"],
                "numResults": 10,
            })
        );
    }
}
