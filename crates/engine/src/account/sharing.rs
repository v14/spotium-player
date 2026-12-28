//! Invitations to edit a playlist together.

use reqwest::Method;
use serde_json::json;

use super::{Client, Problem, Result, id_of, plain_id, text};

const WEEK_MS: u64 = 7 * 24 * 60 * 60 * 1000;

/// Makes an invitation. Whoever opens it within the week may edit the
/// playlist.
pub(super) async fn invite(client: &Client<'_>, playlist: &str) -> Result<String> {
    let id = id_of(playlist, "playlist")?;
    let answer = client
        .json(
            "a playlist's invitation",
            Method::POST,
            &format!("/playlist-permission/v1/playlist/{id}/permission-grant"),
            Some(json!({
                "permission": { "permissionLevel": "CONTRIBUTOR" },
                "ttlMs": WEEK_MS,
            })),
        )
        .await?;
    let token = text(&answer, "/token").ok_or_else(|| Problem::new("no invitation came"))?;
    Ok(format!(
        "https://open.spotify.com/playlist/{id}?pt={}",
        urlencoding::encode(&token)
    ))
}

pub(super) async fn accept(client: &Client<'_>, playlist: &str, token: &str) -> Result<()> {
    let id = id_of(playlist, "playlist")?;
    let token = plain_id(token)?;
    client
        .json(
            "joining a playlist",
            Method::POST,
            &format!("/playlist-permission/v1/playlist/{id}/permission-grant/token/{token}/claim"),
            None,
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::Server;
    use super::*;

    #[tokio::test]
    async fn an_invitation_is_made_and_taken() {
        let server = Server::new(&[(200, r#"{"token":"a1b2"}"#), (200, ""), (200, "{}")]).await;
        let client = server.client();
        assert_eq!(
            invite(&client, "spotify:playlist:abc").await.unwrap(),
            "https://open.spotify.com/playlist/abc?pt=a1b2"
        );
        accept(&client, "spotify:playlist:abc", "a1b2")
            .await
            .unwrap();
        assert!(invite(&client, "spotify:playlist:abc").await.is_err());
        let sent = server.sent();
        assert_eq!(
            sent[0].line,
            "POST /playlist-permission/v1/playlist/abc/permission-grant"
        );
        assert_eq!(
            sent[0].json(),
            json!({ "permission": { "permissionLevel": "CONTRIBUTOR" }, "ttlMs": 604_800_000 })
        );
        assert_eq!(
            sent[1].line,
            "POST /playlist-permission/v1/playlist/abc/permission-grant/token/a1b2/claim"
        );
        assert!(
            accept(&client, "spotify:playlist:abc", "a/b")
                .await
                .is_err()
        );
        assert_eq!(server.sent().len(), 3);
    }
}
