//! Playlists Spotify makes from the listener's words.

use reqwest::Method;
use serde_json::{Value, json};

use super::{Client, Problem, Result, id_of, items, text};

/// Words to start from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Idea {
    pub id: String,
    pub text: String,
}

/// How often such a playlist is made anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Every {
    Day,
    Week,
}

/// The words a playlist was made from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prompt {
    pub text: String,
    pub summary: Option<String>,
    pub owner: Option<String>,
}

async fn ask(client: &Client<'_>, method: &str, body: Value) -> Result<Value> {
    let path = format!(
        "/spotbot-api2/spotify.spotbot.v2.promptable_playlist.PromptablePlaylistApi/{method}"
    );
    client.json(method, Method::POST, &path, Some(body)).await
}

/// What an error says to the listener.
pub(super) fn words(answer: &Value) -> Option<String> {
    items(answer, "/details").find_map(|detail| text(detail, "/displayText"))
}

pub(super) async fn ideas(client: &Client<'_>) -> Result<Vec<Idea>> {
    let answer = ask(client, "GetPromptablePlaylistSuggestions", json!({})).await?;
    Ok(items(&answer, "/suggestion")
        .filter_map(|idea| {
            let text = text(idea, "/displayText")?;
            Some(Idea {
                id: super::text(idea, "/suggestionId").unwrap_or_else(|| text.clone()),
                text,
            })
        })
        .collect())
}

/// Makes one, and answers its URI.
pub(super) async fn make(client: &Client<'_>, text: &str, every: Option<Every>) -> Result<String> {
    let mut body = json!({ "username": client.username, "queryText": text });
    match every {
        // Without a day it is a Monday.
        Some(Every::Week) => body["refreshMetadata"] = json!({ "cadence": "WEEKLY" }),
        Some(Every::Day) => body["refreshMetadata"] = json!({ "cadence": "DAILY" }),
        None => {}
    }
    let answer = ask(client, "CreatePromptablePlaylist", body).await?;
    if super::yes(&answer, "/violatingTrustAndSafety") {
        return Err(Problem {
            said: Some("Spotify makes no playlist from those words".to_string()),
            ..Problem::new("the words were refused")
        });
    }
    super::text(&answer, "/spotbotUri")
        .filter(|uri| id_of(uri, "playlist").is_ok())
        .ok_or_else(|| Problem::new("the new playlist was not named"))
}

/// What a playlist was made from, or `None` when it was not made this way.
pub(super) async fn prompt(client: &Client<'_>, playlist: &str) -> Result<Option<Prompt>> {
    let body = json!({ "spotbotUri": playlist });
    let answer = match ask(client, "GetPromptablePlaylistMetadata", body).await {
        Ok(answer) => answer,
        Err(problem) if matches!(problem.status, Some(400 | 403 | 404)) => return Ok(None),
        Err(problem) => return Err(problem),
    };
    let Some(about) = answer.get("playlistMetadata") else {
        return Ok(None);
    };
    Ok(text(about, "/prompt").map(|prompt| Prompt {
        text: prompt,
        summary: text(about, "/promptSummary"),
        owner: text(about, "/ownerUsername"),
    }))
}

pub(super) async fn edit(client: &Client<'_>, playlist: &str, text: &str) -> Result<()> {
    let body = json!({ "spotbotUri": playlist, "attributesToUpdate": [{ "prompt": text }] });
    ask(client, "EditPromptablePlaylist", body).await?;
    Ok(())
}

pub(super) async fn refresh(client: &Client<'_>, playlist: &str) -> Result<()> {
    let body = json!({ "spotbotUri": playlist });
    ask(client, "RefreshPromptablePlaylist", body).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::tests::Server;
    use super::*;

    #[tokio::test]
    async fn a_playlist_is_made_from_words() {
        let server = Server::new(&[
            (
                200,
                r#"{"suggestion":[{"displayText":"Rainy walk","suggestionId":"i1"},{}]}"#,
            ),
            (200, r#"{"spotbotUri":"spotify:playlist:new"}"#),
            (200, r#"{"violatingTrustAndSafety":true}"#),
            (
                429,
                r#"{"details":[{"promptablePlaylistErrorType":"RATE_LIMIT_EXCEEDED_ERROR",
                    "displayText":"That is enough for today."}]}"#,
            ),
        ])
        .await;
        let client = server.client();
        assert_eq!(
            ideas(&client).await.unwrap(),
            [Idea {
                id: "i1".into(),
                text: "Rainy walk".into()
            }]
        );
        assert_eq!(
            make(&client, "soft rain", Some(Every::Week)).await.unwrap(),
            "spotify:playlist:new"
        );
        assert!(make(&client, "bad", None).await.unwrap_err().said.is_some());
        let limit = make(&client, "more", None).await.unwrap_err();
        assert_eq!(limit.said.as_deref(), Some("That is enough for today."));
        assert_eq!(limit.status, Some(429));
        let sent = server.sent();
        assert_eq!(
            sent[1].line,
            "POST /spotbot-api2/spotify.spotbot.v2.promptable_playlist.PromptablePlaylistApi/CreatePromptablePlaylist"
        );
        assert_eq!(
            sent[1].json(),
            json!({
                "username": "robin",
                "queryText": "soft rain",
                "refreshMetadata": { "cadence": "WEEKLY" },
            })
        );
        assert_eq!(
            sent[3].json(),
            json!({ "username": "robin", "queryText": "more" })
        );
    }

    #[tokio::test]
    async fn its_words_are_read_changed_and_used_again() {
        let server = Server::new(&[
            (
                200,
                r#"{"playlistMetadata":{"prompt":"soft rain","promptSummary":"","ownerUsername":"robin"}}"#,
            ),
            (404, ""),
            (200, "{}"),
            (200, "{}"),
        ])
        .await;
        let client = server.client();
        let uri = "spotify:playlist:new";
        assert_eq!(
            prompt(&client, uri).await.unwrap(),
            Some(Prompt {
                text: "soft rain".into(),
                summary: None,
                owner: Some("robin".into()),
            })
        );
        assert_eq!(prompt(&client, uri).await.unwrap(), None);
        edit(&client, uri, "hard rain").await.unwrap();
        refresh(&client, uri).await.unwrap();
        assert_eq!(
            server.sent()[2].json(),
            json!({ "spotbotUri": uri, "attributesToUpdate": [{ "prompt": "hard rain" }] })
        );
    }
}
