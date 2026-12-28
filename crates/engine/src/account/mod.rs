//! What the listener does with their account: pins and other marks, folders,
//! suggested songs, Jam, Smart Shuffle, shared playlists, Blend, podcast
//! ratings and comments, playlists made from words, and imported files.
//!
//! The requests are those of Spotify's own app, on the session Spotium
//! already has. A read may be asked again; whatever changes the account or
//! reaches another person is sent once, for one press, and never again.
//! Only status codes and counts are logged.

mod blend;
mod files;
mod folders;
mod jam;
mod marks;
mod podcasts;
mod prompted;
mod sharing;
mod smart;
mod suggested;

use std::time::Duration;

use librespot_core::Session;
use reqwest::Method;
use reqwest::header::{CONTENT_LENGTH, CONTENT_TYPE};
use serde_json::Value;

use crate::api::models::Track;

pub use blend::Invitation;
pub use files::{
    Allowance, Failure, Imported, MOST_DESCRIPTION, MOST_TITLE, Members, Progress, Readiness,
    Upload,
};
pub use folders::{Edit as FolderEdit, Place};
pub use jam::{Jam, Join, Person, Reason, Update};
pub use marks::Set;
pub use podcasts::{Comment, Comments, Rating, Standing};
pub use prompted::{Every, Idea, Prompt};
pub use smart::Enhanced;

/// One thing to ask of Spotify, or to have it do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Tell of Jam and pin changes made elsewhere, until the session ends.
    /// It has no answer.
    Listen,
    Marks(Set),
    Mark {
        set: Set,
        uri: String,
        on: bool,
    },
    Folder(FolderEdit),
    Suggested {
        playlist: String,
        skip: Vec<String>,
    },
    Jam,
    JamStart,
    JamJoin(Join),
    /// Ends it when the listener is the host.
    JamLeave {
        id: String,
        host: bool,
    },
    JamRemove {
        id: String,
        person: String,
    },
    JamQueueOnly(bool),
    JamGuestVolume(bool),
    /// The playlist Smart Shuffle takes for this one, if it takes any.
    SmartShuffle(String),
    Enhanced(String),
    Invite(String),
    AcceptInvite {
        playlist: String,
        token: String,
    },
    BlendInvite,
    BlendLook(String),
    BlendJoin(String),
    Rating(String),
    Rate {
        show: String,
        stars: u8,
    },
    Comments {
        episode: String,
        page: Option<String>,
    },
    Replies(String),
    Comment {
        episode: String,
        text: String,
    },
    Reply {
        comment: String,
        text: String,
    },
    DeleteComment(String),
    DeleteReply(String),
    Ideas,
    Prompt(String),
    MakePlaylist {
        text: String,
        every: Option<Every>,
    },
    EditPrompt {
        playlist: String,
        text: String,
    },
    RefreshPrompt(String),
    /// How much the account may import, if it may at all.
    Allowance,
    Files,
    /// Sends a file to the account. It answers when all of it was sent.
    Import(Upload),
    Readiness(String),
    RemoveFile(String),
    ShareFile(String),
    Members(String),
    TakeBack {
        file: String,
        person: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// It was done, and Spotify had nothing to add.
    Done,
    Marks(Vec<String>),
    Suggested(Vec<Track>),
    /// Whether the account has Jam, and the one it is in.
    Jam {
        allowed: bool,
        jam: Option<Jam>,
    },
    SmartShuffle(Option<String>),
    Enhanced(Vec<Enhanced>),
    /// An invitation, as a link.
    Link(String),
    Invitation(Invitation),
    /// The playlist it made or joined.
    Playlist(String),
    Rating(Option<Rating>),
    Comments(Comments),
    Ideas(Vec<Idea>),
    Prompt(Option<Prompt>),
    Allowance(Allowance),
    Files(Vec<Imported>),
    /// The episode a file became.
    Import(String),
    Readiness(Readiness),
    Members(Members),
}

/// News Spotify sent without being asked.
#[derive(Clone, Debug, PartialEq)]
pub enum Push {
    Jam(Update),
    /// The pins changed somewhere: they are to be read again.
    Pins,
}

/// Why something did not work.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Problem {
    /// For the log. It never quotes an answer.
    pub text: String,
    /// Words of Spotify's that were written for the listener.
    pub said: Option<String>,
    pub status: Option<u16>,
    /// A word that tells refusals with the same status apart.
    pub reason: Option<String>,
}

impl Problem {
    fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str(&self.text)
    }
}

impl From<librespot_core::Error> for Problem {
    fn from(error: librespot_core::Error) -> Self {
        Self::new(error.to_string())
    }
}

impl From<reqwest::Error> for Problem {
    fn from(error: reqwest::Error) -> Self {
        Self::new(error.without_url().to_string())
    }
}

impl From<protobuf::Error> for Problem {
    fn from(error: protobuf::Error) -> Self {
        Self::new(error.to_string())
    }
}

impl From<anyhow::Error> for Problem {
    fn from(error: anyhow::Error) -> Self {
        Self::new(format!("{error:#}"))
    }
}

type Result<T> = std::result::Result<T, Problem>;

impl Ask {
    /// How long an answer may take.
    pub fn patience(&self) -> Duration {
        Duration::from_secs(match self {
            Self::MakePlaylist { .. } | Self::EditPrompt { .. } => 45,
            Self::Marks(_) | Self::Enhanced(_) | Self::Files => 60,
            Self::Import(_) => 6 * 60 * 60,
            _ => 30,
        })
    }
}

/// Asks Spotify, on the listener's own session. `http` must not repeat a
/// request by itself.
pub(crate) async fn answer(session: &Session, http: &reqwest::Client, ask: Ask) -> Result<Answer> {
    let done = |()| Answer::Done;
    // An import is many requests.
    let patience = ask.patience().min(Duration::from_secs(5 * 60));
    let connect = async || Client::new(session, http, patience).await;
    match ask {
        Ask::Listen => Ok(Answer::Done),
        Ask::Marks(set) => marks::read(session, set).await.map(Answer::Marks),
        Ask::Mark { set, uri, on } => {
            let client = connect().await?;
            marks::write(&client, set, &uri, on).await.map(done)
        }
        Ask::Folder(edit) => {
            let client = connect().await?;
            folders::change(session, &client, &edit).await.map(done)
        }
        Ask::Suggested { playlist, skip } => {
            let client = connect().await?;
            suggested::read(session, &client, &playlist, &skip)
                .await
                .map(Answer::Suggested)
        }
        Ask::Jam => {
            let allowed = session.get_user_attribute("social-session").as_deref() == Some("1");
            let jam = if allowed {
                jam::current(&connect().await?).await?
            } else {
                None
            };
            Ok(Answer::Jam { allowed, jam })
        }
        Ask::JamStart => {
            let client = connect().await?;
            found(jam::start(&client).await?)
        }
        Ask::JamJoin(join) => {
            let client = connect().await?;
            found(jam::join(&client, &join).await?)
        }
        Ask::JamLeave { id, host } => {
            let client = connect().await?;
            jam::leave(&client, &id, host).await.map(done)
        }
        Ask::JamRemove { id, person } => {
            let client = connect().await?;
            jam::remove(&client, &id, &person).await.map(done)
        }
        Ask::JamQueueOnly(on) => {
            let client = connect().await?;
            jam::queue_only(&client, on).await.map(done)
        }
        Ask::JamGuestVolume(on) => {
            let client = connect().await?;
            jam::guest_volume(&client, on).await.map(done)
        }
        Ask::SmartShuffle(uri) => smart::offered(session, &uri)
            .await
            .map(Answer::SmartShuffle),
        Ask::Enhanced(uri) => {
            let client = connect().await?;
            smart::read(session, &client, &uri)
                .await
                .map(Answer::Enhanced)
        }
        Ask::Invite(playlist) => {
            let client = connect().await?;
            sharing::invite(&client, &playlist).await.map(Answer::Link)
        }
        Ask::AcceptInvite { playlist, token } => {
            let client = connect().await?;
            sharing::accept(&client, &playlist, &token).await?;
            Ok(Answer::Playlist(playlist))
        }
        Ask::BlendInvite => {
            let client = connect().await?;
            blend::invite(&client).await.map(Answer::Link)
        }
        Ask::BlendLook(id) => {
            let client = connect().await?;
            blend::look(&client, &id).await.map(Answer::Invitation)
        }
        Ask::BlendJoin(id) => {
            let client = connect().await?;
            blend::join(&client, &id).await.map(Answer::Playlist)
        }
        Ask::Rating(show) => podcasts::rating(session, &show).await.map(Answer::Rating),
        Ask::Rate { show, stars } => {
            let client = connect().await?;
            podcasts::rate(&client, &show, stars).await.map(done)
        }
        Ask::Comments { episode, page } => {
            let client = connect().await?;
            podcasts::comments(&client, &episode, page.as_deref())
                .await
                .map(Answer::Comments)
        }
        Ask::Replies(comment) => {
            let client = connect().await?;
            podcasts::replies(&client, &comment)
                .await
                .map(Answer::Comments)
        }
        Ask::Comment { episode, text } => {
            let client = connect().await?;
            podcasts::write(&client, podcasts::Write::Comment(&episode, &text))
                .await
                .map(done)
        }
        Ask::Reply { comment, text } => {
            let client = connect().await?;
            podcasts::write(&client, podcasts::Write::Reply(&comment, &text))
                .await
                .map(done)
        }
        Ask::DeleteComment(uri) => {
            let client = connect().await?;
            podcasts::write(&client, podcasts::Write::DeleteComment(&uri))
                .await
                .map(done)
        }
        Ask::DeleteReply(uri) => {
            let client = connect().await?;
            podcasts::write(&client, podcasts::Write::DeleteReply(&uri))
                .await
                .map(done)
        }
        Ask::Ideas => {
            let client = connect().await?;
            prompted::ideas(&client).await.map(Answer::Ideas)
        }
        Ask::Prompt(playlist) => {
            let client = connect().await?;
            prompted::prompt(&client, &playlist)
                .await
                .map(Answer::Prompt)
        }
        Ask::MakePlaylist { text, every } => {
            let client = connect().await?;
            prompted::make(&client, &text, every)
                .await
                .map(Answer::Playlist)
        }
        Ask::EditPrompt { playlist, text } => {
            let client = connect().await?;
            prompted::edit(&client, &playlist, &text).await.map(done)
        }
        Ask::RefreshPrompt(playlist) => {
            let client = connect().await?;
            prompted::refresh(&client, &playlist).await.map(done)
        }
        Ask::Allowance => {
            let client = connect().await?;
            files::allowance(&client).await.map(Answer::Allowance)
        }
        Ask::Files => {
            let client = connect().await?;
            files::list(session, &client).await.map(Answer::Files)
        }
        Ask::Import(upload) => {
            let client = connect().await?;
            files::import(&client, &upload).await.map(Answer::Import)
        }
        Ask::Readiness(file) => {
            let client = connect().await?;
            files::readiness(&client, &file)
                .await
                .map(Answer::Readiness)
        }
        Ask::RemoveFile(file) => {
            let client = connect().await?;
            files::remove(&client, &file).await.map(done)
        }
        Ask::ShareFile(file) => {
            let client = connect().await?;
            files::link(&client, &file).await.map(Answer::Link)
        }
        Ask::Members(file) => {
            let client = connect().await?;
            files::members(&client, &file).await.map(Answer::Members)
        }
        Ask::TakeBack { file, person } => {
            let client = connect().await?;
            files::take_back(&client, &file, &person).await.map(done)
        }
    }
}

fn found(jam: Jam) -> Result<Answer> {
    Ok(Answer::Jam {
        allowed: true,
        jam: Some(jam),
    })
}

/// Tells `push` of what Spotify sends, until the session's dealer is gone.
pub(crate) async fn listen(session: &Session, push: impl Fn(Push)) -> Result<()> {
    use futures_util::StreamExt;
    let dealer = session.dealer();
    let mut jams = dealer.add_listen_for("social-connect/v2/session_update")?;
    let mut pins = dealer.add_listen_for("hm://collection/ylpin")?;
    loop {
        tokio::select! {
            message = jams.next() => {
                let Some(message) = message else { break };
                match jam::update(&message.payload) {
                    Some(update) => push(Push::Jam(update)),
                    None => log::debug!("jam: an update could not be read"),
                }
            }
            message = pins.next() => {
                if message.is_none() { break }
                push(Push::Pins);
            }
        }
    }
    Ok(())
}

/// Sends requests with the session's sign-in, each once.
pub(super) struct Client<'a> {
    http: &'a reqwest::Client,
    patience: Duration,
    base: String,
    pathfinder: String,
    bearer: String,
    client_token: String,
    username: String,
    device: String,
}

enum Body {
    Nothing,
    Json(Value),
    Bytes(&'static str, Vec<u8>),
}

impl<'a> Client<'a> {
    async fn new(session: &Session, http: &'a reqwest::Client, patience: Duration) -> Result<Self> {
        Ok(Self {
            http,
            patience,
            base: session.spclient().base_url().await?,
            pathfinder: "https://api-partner.spotify.com/pathfinder/v2/query".to_string(),
            bearer: session.login5().auth_token().await?.access_token,
            client_token: session.spclient().client_token().await?,
            username: session.username(),
            device: session.device_id().to_string(),
        })
    }

    /// `what` names the request in the log, without anything of the
    /// listener's in it.
    async fn send(
        &self,
        what: &str,
        method: Method,
        endpoint: &str,
        headers: &[(&'static str, &'static str)],
        body: Body,
    ) -> Result<Vec<u8>> {
        let method_reads = method == Method::GET;
        let mut request = self
            .http
            .request(method, endpoint)
            .timeout(self.patience)
            .bearer_auth(&self.bearer)
            .header("client-token", &self.client_token);
        for (name, value) in headers {
            request = request.header(*name, *value);
        }
        request = match body {
            Body::Nothing if method_reads => request,
            Body::Nothing => request.header(CONTENT_LENGTH, "0"),
            Body::Json(body) => request
                .header(CONTENT_TYPE, "application/json")
                .body(body.to_string()),
            Body::Bytes(kind, bytes) => request.header(CONTENT_TYPE, kind).body(bytes),
        };
        let response = request.send().await?;
        let status = response.status();
        let answer = response.bytes().await;
        log::debug!(
            "account: {what} was answered with HTTP {}, {} bytes",
            status.as_u16(),
            answer.as_ref().map_or(0, |answer| answer.len())
        );
        if status.is_success() {
            return Ok(answer?.to_vec());
        }
        let answer: Value = answer
            .ok()
            .and_then(|answer| serde_json::from_slice(&answer).ok())
            .unwrap_or_default();
        Err(Problem {
            text: format!("{what}: HTTP {}", status.as_u16()),
            said: prompted::words(&answer),
            status: Some(status.as_u16()),
            reason: files::reason(&answer),
        })
    }

    /// JSON both ways. An empty answer is null.
    async fn json(
        &self,
        what: &str,
        method: Method,
        path: &str,
        body: Option<Value>,
    ) -> Result<Value> {
        let endpoint = format!("{}{path}", self.base);
        let accept = [(ACCEPT_NAME, "application/json")];
        let body = body.map_or(Body::Nothing, Body::Json);
        let answer = self.send(what, method, &endpoint, &accept, body).await?;
        read_json(what, &answer)
    }

    /// One of Spotify's stored queries, by its name and hash.
    async fn query(&self, name: &str, hash: &str, variables: Value) -> Result<Value> {
        let body = serde_json::json!({
            "variables": variables,
            "operationName": name,
            "extensions": { "persistedQuery": { "version": 1, "sha256Hash": hash } },
        });
        let accept = [(ACCEPT_NAME, "application/json")];
        let answer = self
            .send(
                name,
                Method::POST,
                &self.pathfinder,
                &accept,
                Body::Json(body),
            )
            .await?;
        let mut answer = read_json(name, &answer)?;
        match answer.get_mut("data") {
            Some(data) if !data.is_null() => Ok(data.take()),
            _ => Err(Problem::new(format!("{name}: no data in the answer"))),
        }
    }
}

const ACCEPT_NAME: &str = "accept";

fn read_json(what: &str, answer: &[u8]) -> Result<Value> {
    if answer.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(answer).map_err(|_| Problem::new(format!("{what}: not JSON")))
}

/// The text at a path, unless it is empty.
fn text(value: &Value, path: &str) -> Option<String> {
    value
        .pointer(path)
        .and_then(Value::as_str)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn yes(value: &Value, path: &str) -> bool {
    value.pointer(path).and_then(Value::as_bool) == Some(true)
}

fn items<'a>(value: &'a Value, path: &str) -> impl Iterator<Item = &'a Value> {
    value
        .pointer(path)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn count(value: &Value, path: &str) -> u64 {
    match value.pointer(path) {
        // Numbers of 64 bits come as text.
        Some(Value::String(text)) => text.parse().unwrap_or_default(),
        Some(value) => value.as_u64().unwrap_or_default(),
        None => 0,
    }
}

fn image(value: &Value, path: &str) -> Option<String> {
    text(value, path)
        .as_deref()
        .and_then(crate::session_reads::image_url)
}

/// An id that may go into an address: Spotify's are letters and digits.
fn plain_id(id: &str) -> Result<&str> {
    let plain = !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    plain
        .then_some(id)
        .ok_or_else(|| Problem::new("not an id of Spotify's"))
}

/// The id at the end of `spotify:<kind>:<id>`.
fn id_of<'a>(uri: &'a str, kind: &str) -> Result<&'a str> {
    let id = uri
        .strip_prefix("spotify:")
        .and_then(|rest| rest.strip_prefix(kind))
        .and_then(|rest| rest.strip_prefix(':'))
        .ok_or_else(|| Problem::new(format!("not a {kind} of Spotify's")))?;
    plain_id(id)
}

#[cfg(test)]
pub(super) mod tests {
    use std::sync::{Arc, Mutex};

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// What a server on this computer was sent.
    #[derive(Clone, Debug)]
    pub struct Sent {
        /// The method and the address.
        pub line: String,
        pub head: String,
        pub body: Vec<u8>,
    }

    impl Sent {
        pub fn json(&self) -> Value {
            serde_json::from_slice(&self.body).unwrap()
        }
    }

    pub struct Server {
        base: String,
        http: reqwest::Client,
        sent: Arc<Mutex<Vec<Sent>>>,
    }

    impl Server {
        /// Answers each request with the next of `answers`, and any after
        /// them with an error. `BASE` in an answer is the server's address.
        pub async fn new(answers: &[(u16, &str)]) -> Self {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let sent = Arc::new(Mutex::new(Vec::new()));
            let mut answers: std::collections::VecDeque<(u16, String)> = answers
                .iter()
                .map(|(status, body)| (*status, (*body).to_string()))
                .collect();
            let seen = Arc::clone(&sent);
            let location = base.clone();
            tokio::spawn(async move {
                loop {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let request = receive(&mut socket).await;
                    seen.lock().unwrap().push(request);
                    let (status, body) = answers.pop_front().unwrap_or((500, String::new()));
                    let body = body.replace("BASE", &location);
                    let answer = format!(
                        "HTTP/1.1 {status} Test\r\nLocation: {location}/again\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    socket.write_all(answer.as_bytes()).await.unwrap();
                }
            });
            let http =
                crate::http::build_collection_client(&crate::settings::ProxyConfig::Off).unwrap();
            Self { base, http, sent }
        }

        pub fn client(&self) -> Client<'_> {
            Client {
                http: &self.http,
                patience: Duration::from_secs(5),
                base: self.base.clone(),
                pathfinder: format!("{}/pathfinder", self.base),
                bearer: "bearer".to_string(),
                client_token: "client".to_string(),
                username: "robin".to_string(),
                device: "device".to_string(),
            }
        }

        pub fn sent(&self) -> Vec<Sent> {
            self.sent.lock().unwrap().clone()
        }

        /// The method and address of every request, in order.
        pub fn lines(&self) -> Vec<String> {
            self.sent().into_iter().map(|sent| sent.line).collect()
        }
    }

    async fn receive(socket: &mut tokio::net::TcpStream) -> Sent {
        let mut bytes = Vec::new();
        let mut buffer = [0u8; 4096];
        loop {
            let end = bytes.windows(4).position(|four| four == b"\r\n\r\n");
            if let Some(end) = end {
                let head = String::from_utf8_lossy(&bytes[..end]).to_string();
                let length = head
                    .lines()
                    .filter_map(|line| line.split_once(':'))
                    .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                    .map_or(0, |(_, length)| length.trim().parse().unwrap());
                let body = &bytes[end + 4..];
                if body.len() >= length {
                    let line = head.lines().next().unwrap_or_default();
                    return Sent {
                        line: line.trim_end_matches(" HTTP/1.1").to_string(),
                        body: body.to_vec(),
                        head: head.to_lowercase(),
                    };
                }
            }
            let received = socket.read(&mut buffer).await.unwrap();
            assert!(received > 0, "the request ended early");
            bytes.extend_from_slice(&buffer[..received]);
        }
    }

    /// Whether Spotify did something whose answer was lost is not known, so
    /// nothing is sent twice.
    #[tokio::test]
    async fn a_request_is_sent_once_whatever_comes_back() {
        for status in [200, 307, 401, 409, 429, 503] {
            let server = Server::new(&[(status, "{}")]).await;
            let answer = server
                .client()
                .json("a test", Method::POST, "/v1/it", Some(Value::Null))
                .await;
            assert_eq!(answer.is_ok(), status == 200);
            if let Err(problem) = answer {
                assert_eq!(problem.status, Some(status));
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
            let sent = server.sent();
            assert_eq!(sent.len(), 1, "HTTP {status}");
            assert_eq!(sent[0].line, "POST /v1/it");
            assert!(sent[0].head.contains("authorization: bearer bearer"));
            assert!(sent[0].head.contains("client-token: client"));
        }
    }

    #[test]
    fn only_plain_ids_go_into_an_address() {
        assert_eq!(
            id_of("spotify:playlist:37i9dQZF1E8", "playlist"),
            Ok("37i9dQZF1E8")
        );
        for bad in [
            "spotify:playlist:",
            "spotify:playlist:a/../b",
            "spotify:album:abc",
            "abc",
        ] {
            assert!(id_of(bad, "playlist").is_err(), "{bad}");
        }
    }
}
