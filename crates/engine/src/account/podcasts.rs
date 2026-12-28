//! What listeners say about podcasts: the stars of a show, and the comments
//! of an episode. The words sent are always the listener's own.

use librespot_core::Session;
use librespot_protocol::extension_kind::ExtensionKind;
use protobuf::CodedInputStream;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Client, Problem, Result, count, id_of, image, items, text, yes};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rating {
    /// 0 to 5, unless there are too few to say.
    pub average: Option<f64>,
    pub total: u64,
    /// The listener's own, 1 to 5.
    pub mine: Option<u8>,
    pub can_rate: bool,
}

/// What the listener may do under an episode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Standing {
    #[default]
    Open,
    /// They commented already: only replies are open.
    NoMore,
    Closed,
    /// The episode shows no comments.
    Hidden,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comments {
    pub total: u64,
    pub items: Vec<Comment>,
    /// Reads the page after this one.
    pub next: Option<String>,
    pub standing: Standing,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comment {
    pub uri: String,
    pub text: String,
    pub author: String,
    /// The show, or a user.
    pub author_uri: String,
    pub image: Option<String>,
    pub at_ms: Option<i64>,
    pub pinned: bool,
    /// Only its author sees it until the show takes it.
    pub waiting: bool,
    pub sensitive: bool,
    pub likes: u64,
    pub replies: u64,
}

pub(super) async fn rating(session: &Session, show: &str) -> Result<Option<Rating>> {
    match super::smart::extension(session, show, ExtensionKind::PODCAST_RATING).await? {
        Some(answer) => Ok(Some(rating_in(&answer)?)),
        None => Ok(None),
    }
}

/// `AverageRating average = 1; Rating mine = 2; bool can_rate = 3`.
fn rating_in(bytes: &[u8]) -> protobuf::Result<Rating> {
    let mut rating = Rating::default();
    let mut show_average = false;
    let mut input = CodedInputStream::from_bytes(bytes);
    while let Some(tag) = input.read_raw_tag_or_eof()? {
        match tag {
            10 => {
                let average = input.read_bytes()?;
                let mut average = CodedInputStream::from_bytes(&average);
                while let Some(tag) = average.read_raw_tag_or_eof()? {
                    match tag {
                        9 => rating.average = Some(average.read_double()?),
                        16 => {
                            rating.total = u64::try_from(average.read_int64()?).unwrap_or_default();
                        }
                        24 => show_average = average.read_bool()?,
                        _ => protobuf::rt::skip_field_for_tag(tag, &mut average)?,
                    }
                }
            }
            18 => {
                let mine = input.read_bytes()?;
                let mut mine = CodedInputStream::from_bytes(&mine);
                while let Some(tag) = mine.read_raw_tag_or_eof()? {
                    if tag == 24 {
                        rating.mine = u8::try_from(mine.read_int32()?)
                            .ok()
                            .filter(|stars| (1..=5).contains(stars));
                    } else {
                        protobuf::rt::skip_field_for_tag(tag, &mut mine)?;
                    }
                }
            }
            24 => rating.can_rate = input.read_bool()?,
            _ => protobuf::rt::skip_field_for_tag(tag, &mut input)?,
        }
    }
    rating.average = rating
        .average
        .filter(|average| show_average && average.is_finite());
    Ok(rating)
}

pub(super) async fn rate(client: &Client<'_>, show: &str, stars: u8) -> Result<()> {
    if !(1..=5).contains(&stars) {
        return Err(Problem::new("a rating is 1 to 5 stars"));
    }
    let path = format!("/ratings/v1/rating/show/{}", id_of(show, "show")?);
    client
        .json(
            "rating a show",
            Method::POST,
            &path,
            Some(json!({ "rating": stars })),
        )
        .await?;
    Ok(())
}

pub(super) async fn comments(
    client: &Client<'_>,
    episode: &str,
    page: Option<&str>,
) -> Result<Comments> {
    let answer = client
        .query(
            "getCommentsForEntity",
            "5075cb710c32d369eb5b67f6abdfd11a48d58214795064181a7da830b5fc84b6",
            json!({ "uri": episode, "token": page }),
        )
        .await?;
    page_in(&answer, "/comments/0", "CommentPage", "/commentString")
}

pub(super) async fn replies(client: &Client<'_>, comment: &str) -> Result<Comments> {
    let answer = client
        .query(
            "getReplies",
            "4c45f55fdfd691e08ad983d5c914baf5581824a81b2da1cdb8a9dad747c012bf",
            json!({ "commentUri": comment, "pageToken": null }),
        )
        .await?;
    page_in(
        &answer,
        "/commentReplies/0",
        "CommentReplyPage",
        "/replyString",
    )
}

fn page_in(answer: &Value, path: &str, kind: &str, words: &str) -> Result<Comments> {
    let page = answer
        .pointer(path)
        .filter(|page| page.get("__typename").and_then(Value::as_str) == Some(kind))
        .ok_or_else(|| Problem::new(format!("no {kind} in the answer")))?;
    let items: Vec<Comment> = items(page, "/items")
        .filter_map(|item| comment(item, words))
        .collect();
    let standing = match text(page, "/eligibilityStatus").as_deref() {
        Some("ELIGIBILITY_STATUS_HIDDEN") => Standing::Hidden,
        Some("ELIGIBILITY_STATUS_NEW_USER_ACCOUNT") => Standing::Closed,
        Some("ELIGIBILITY_STATUS_DISABLED" | "ELIGIBILITY_STATUS_ALREADY_COMMENTED") => {
            Standing::NoMore
        }
        _ => Standing::Open,
    };
    log::debug!("comments: {} read, {standing:?}", items.len());
    Ok(Comments {
        total: count(page, "/totalCount"),
        items,
        next: text(page, "/nextPageToken"),
        standing,
    })
}

fn comment(item: &Value, words: &str) -> Option<Comment> {
    let author = item.pointer("/author/data").unwrap_or(&Value::Null);
    let picture = ["/coverArt/sources", "/avatar/sources"]
        .into_iter()
        .flat_map(|path| items(author, path))
        .find_map(|source| image(source, "/url"));
    Some(Comment {
        uri: text(item, "/uri")?,
        text: text(item, words)?,
        author: text(author, "/name").unwrap_or_default(),
        author_uri: text(author, "/uri").unwrap_or_default(),
        image: picture,
        at_ms: text(item, "/createDate/isoString")
            .and_then(|date| date.parse::<jiff::Timestamp>().ok())
            .map(jiff::Timestamp::as_millisecond),
        pinned: yes(item, "/isPinned"),
        waiting: yes(item, "/isPendingReview"),
        sensitive: yes(item, "/isSensitive"),
        likes: count(item, "/reactionsMetadata/numberOfReactions"),
        replies: count(item, "/numberOfRepliesWithThreads"),
    })
}

/// Something of the listener's to post or to take back.
pub(super) enum Write<'a> {
    /// An episode, and the words.
    Comment(&'a str, &'a str),
    /// A comment, and the words.
    Reply(&'a str, &'a str),
    DeleteComment(&'a str),
    DeleteReply(&'a str),
}

pub(super) async fn write(client: &Client<'_>, write: Write<'_>) -> Result<()> {
    let (name, hash, variables, field, success) = match write {
        Write::Comment(episode, text) => (
            "addComment",
            "504a54dcb144fc345869c93887152f53450bd41298b6edb57d9e3b1c5aae92e6",
            json!({ "entityUri": episode, "text": text }),
            "createComment",
            "SuccessCreateComment",
        ),
        Write::Reply(comment, text) => (
            "addCommentReply",
            "d4046f61457dad19e9315f8829a92e6d162592729d08ed0f9fe70f4c04cd09ae",
            json!({ "commentUri": comment, "text": text }),
            "createCommentReply",
            "SuccessCreateCommentReply",
        ),
        Write::DeleteComment(uri) => (
            "deleteComment",
            "9ecb2804fc1c8f85f8112ffc962b038a31a1c63d59bcf8b5fb23cb2765b8b6d9",
            json!({ "commentUri": uri }),
            "deleteComment",
            "SuccessDeleteComment",
        ),
        Write::DeleteReply(uri) => (
            "deleteCommentReply",
            "5cef2a525100a08976bf6079771d5b88b1ec8b0fe5eee402185a7449e53d494c",
            json!({ "replyUri": uri }),
            "deleteCommentReply",
            "SuccessDeleteCommentReply",
        ),
    };
    let answer = client.query(name, hash, variables).await?;
    let kind = answer
        .get(field)
        .and_then(|answer| answer.get("__typename"))
        .and_then(Value::as_str);
    if kind == Some(success) {
        Ok(())
    } else {
        Err(Problem::new(format!("{name} was not taken")))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::Server;
    use super::*;

    #[test]
    fn a_shows_stars_are_read() {
        let mut average = vec![9];
        average.extend(4.5f64.to_le_bytes());
        average.extend([16, 200, 1, 24, 1]);
        let mut bytes = vec![10, average.len() as u8];
        bytes.extend(&average);
        bytes.extend([18, 5, 10, 1, b'u', 24, 4, 24, 1]);
        assert_eq!(
            rating_in(&bytes).unwrap(),
            Rating {
                average: Some(4.5),
                total: 200,
                mine: Some(4),
                can_rate: true,
            }
        );
        // Spotify gives no average for a show few have rated.
        average.truncate(12);
        let mut bytes = vec![10, average.len() as u8];
        bytes.extend(&average);
        let few = rating_in(&bytes).unwrap();
        assert_eq!((few.average, few.total, few.can_rate), (None, 200, false));
    }

    #[tokio::test]
    async fn stars_go_out_as_a_number() {
        let server = Server::new(&[(200, "{}")]).await;
        let client = server.client();
        rate(&client, "spotify:show:abc", 5).await.unwrap();
        assert!(rate(&client, "spotify:show:abc", 0).await.is_err());
        assert!(rate(&client, "spotify:episode:abc", 3).await.is_err());
        assert_eq!(server.lines(), ["POST /ratings/v1/rating/show/abc"]);
        assert_eq!(server.sent()[0].json(), json!({ "rating": 5 }));
    }

    const PAGE: &str = r#"{"data":{"comments":[{"__typename":"CommentPage","totalCount":12,
        "eligibilityStatus":"ELIGIBILITY_STATUS_ALREADY_COMMENTED","nextPageToken":"n2","items":[
        {"uri":"spotify:comment:1","commentString":"Lovely",
         "createDate":{"isoString":"2026-01-02T03:04:05Z"},
         "author":{"__typename":"UserResponseWrapper","data":{"uri":"spotify:user:kim","name":"Kim",
            "avatar":{"sources":[{"url":"https://example.invalid/k"}]}}},
         "isPinned":true,"isPendingReview":null,"numberOfRepliesWithThreads":2,
         "reactionsMetadata":{"numberOfReactions":3},"replies":[]},
        {"uri":"spotify:comment:2"}]}]}}"#;

    #[tokio::test]
    async fn comments_and_replies_are_read() {
        let replies_page = PAGE
            .replace("\"comments\"", "\"commentReplies\"")
            .replace("CommentPage", "CommentReplyPage")
            .replace("commentString", "replyString");
        let server = Server::new(&[
            (200, PAGE),
            (200, &replies_page),
            (200, r#"{"data":null,"errors":[{"message":"x"}]}"#),
        ])
        .await;
        let client = server.client();
        let page = comments(&client, "spotify:episode:e", Some("n1"))
            .await
            .unwrap();
        assert_eq!((page.total, page.standing), (12, Standing::NoMore));
        assert_eq!(page.next.as_deref(), Some("n2"));
        assert_eq!(
            page.items,
            [Comment {
                uri: "spotify:comment:1".into(),
                text: "Lovely".into(),
                author: "Kim".into(),
                author_uri: "spotify:user:kim".into(),
                image: Some("https://example.invalid/k".into()),
                at_ms: Some(1_767_323_045_000),
                pinned: true,
                waiting: false,
                sensitive: false,
                likes: 3,
                replies: 2,
            }]
        );
        let answers = replies(&client, "spotify:comment:1").await.unwrap();
        assert_eq!(answers.items[0].text, "Lovely");
        assert!(replies(&client, "spotify:comment:1").await.is_err());
        let sent = server.sent()[0].json();
        assert_eq!(sent["operationName"], "getCommentsForEntity");
        assert_eq!(
            sent["variables"],
            json!({ "uri": "spotify:episode:e", "token": "n1" })
        );
        assert_eq!(sent["extensions"]["persistedQuery"]["version"], 1);
    }

    #[tokio::test]
    async fn the_listeners_words_go_out_as_they_are_and_once() {
        let server = Server::new(&[
            (
                200,
                r#"{"data":{"createComment":{"__typename":"SuccessCreateComment"}}}"#,
            ),
            (
                200,
                r#"{"data":{"createCommentReply":{"__typename":"CommentError"}}}"#,
            ),
            (
                200,
                r#"{"data":{"deleteComment":{"__typename":"SuccessDeleteComment"}}}"#,
            ),
        ])
        .await;
        let client = server.client();
        write(&client, Write::Comment("spotify:episode:e", "So \"good\""))
            .await
            .unwrap();
        assert!(
            write(&client, Write::Reply("spotify:comment:1", "Yes"))
                .await
                .is_err()
        );
        write(&client, Write::DeleteComment("spotify:comment:1"))
            .await
            .unwrap();
        let sent = server.sent();
        assert_eq!(sent.len(), 3);
        assert_eq!(
            sent[0].json()["variables"],
            json!({ "entityUri": "spotify:episode:e", "text": "So \"good\"" })
        );
    }
}
