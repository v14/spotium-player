//! Blends: one playlist of what several people like.

use reqwest::Method;
use serde_json::Value;

use super::{Client, Problem, Result, image, items, plain_id, text};

/// An invitation somebody sent, as Spotify words it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Invitation {
    pub title: String,
    pub subtitle: Option<String>,
    pub button: Option<String>,
    /// Who is in it: the name and the picture.
    pub people: Vec<(String, Option<String>)>,
    pub can_join: bool,
    /// The Blend, for somebody already in it.
    pub uri: Option<String>,
}

/// Makes an invitation, which is good for one person.
pub(super) async fn invite(client: &Client<'_>) -> Result<String> {
    let answer = client
        .json(
            "a Blend's invitation",
            Method::POST,
            "/blend-invitation/v1/generate",
            None,
        )
        .await?;
    text(&answer, "/invite")
        .filter(|link| link.starts_with("https://"))
        .ok_or_else(|| Problem::new("no invitation came"))
}

pub(super) async fn look(client: &Client<'_>, id: &str) -> Result<Invitation> {
    let path = format!("/blend-invitation/v3/view-invitation/{}", plain_id(id)?);
    let answer = client
        .json("a Blend's invitation, looked at", Method::GET, &path, None)
        .await?;
    read(&answer).ok_or_else(|| Problem::new("the invitation came in an unknown form"))
}

pub(super) async fn join(client: &Client<'_>, id: &str) -> Result<String> {
    let path = format!("/blend-invitation/v2/join/{}", plain_id(id)?);
    let answer = client
        .json("joining a Blend", Method::PUT, &path, None)
        .await?;
    text(&answer, "/playlist_uri").ok_or_else(|| Problem::new("the Blend was not named"))
}

fn read(answer: &Value) -> Option<Invitation> {
    let kind = text(answer, "/page_type")?;
    let people = items(answer, "/members")
        .filter_map(|person| {
            let name = text(person, "/name").or_else(|| text(person, "/username"))?;
            Some((name, image(person, "/image_url")))
        })
        .collect();
    Some(Invitation {
        title: text(answer, "/title")?,
        subtitle: text(answer, "/subtitle"),
        button: text(answer, "/button_text"),
        people,
        can_join: kind.starts_with("READY_TO_JOIN"),
        uri: text(answer, "/playlist_uri").filter(|_| kind == "ALREADY_JOINED"),
    })
}

#[cfg(test)]
mod tests {
    use super::super::tests::Server;
    use super::*;

    #[tokio::test]
    async fn a_blend_is_offered_looked_at_and_joined() {
        let server = Server::new(&[
            (200, r#"{"invite":"https://example.invalid/blend/xy"}"#),
            (
                200,
                r#"{"page_type":"READY_TO_JOIN_EMPTY_BLEND","title":"Blend with Kim",
                    "subtitle":"","button_text":"Join",
                    "members":[{"name":"Kim","image_url":"https://example.invalid/k"},
                               {"username":"sam","image_url":""},{}],
                    "playlist_uri":""}"#,
            ),
            (200, r#"{"playlist_uri":"spotify:playlist:blend"}"#),
        ])
        .await;
        let client = server.client();
        assert_eq!(
            invite(&client).await.unwrap(),
            "https://example.invalid/blend/xy"
        );
        assert_eq!(
            look(&client, "xy").await.unwrap(),
            Invitation {
                title: "Blend with Kim".into(),
                subtitle: None,
                button: Some("Join".into()),
                people: vec![
                    ("Kim".into(), Some("https://example.invalid/k".into())),
                    ("sam".into(), None),
                ],
                can_join: true,
                uri: None,
            }
        );
        assert_eq!(join(&client, "xy").await.unwrap(), "spotify:playlist:blend");
        assert_eq!(
            server.lines(),
            [
                "POST /blend-invitation/v1/generate",
                "GET /blend-invitation/v3/view-invitation/xy",
                "PUT /blend-invitation/v2/join/xy",
            ]
        );
    }

    #[test]
    fn only_an_open_invitation_can_be_joined() {
        let page = |kind: &str| {
            read(&serde_json::json!({
                "page_type": kind, "title": "t", "playlist_uri": "spotify:playlist:p",
            }))
            .unwrap()
        };
        for kind in ["PENDING_INVITATION", "MAX_MEMBERS", "DELETED"] {
            assert!(!page(kind).can_join && page(kind).uri.is_none(), "{kind}");
        }
        assert!(page("READY_TO_JOIN_ALREADY_CREATED_BLEND").can_join);
        let joined = page("ALREADY_JOINED");
        assert!(!joined.can_join);
        assert_eq!(joined.uri.as_deref(), Some("spotify:playlist:p"));
    }
}
