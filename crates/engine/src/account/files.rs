//! Files the listener imports to their account. Spotify's Mac app calls it
//! "library user customization". Such a file becomes an episode only its
//! owner, and the people it is shared with, can play. They are listed in one
//! playlist that is the same for every account.
//!
//! The requests were read out of that app. An import is some requests in a
//! row, each sent once; when one fails, the row is taken off the list again.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use librespot_core::{Session, SpotifyUri};
use librespot_protocol::playlist_permission::GetMemberPermissionsResponse;
use librespot_protocol::playlist4_external::{Item, ListSignals, SelectedListContent};
use librespot_protocol::signal_model::Signal;
use protobuf::{CodedInputStream, CodedOutputStream, Message as _};
use reqwest::Method;
use reqwest::header::CONTENT_TYPE;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt as _, AsyncSeekExt as _};

use super::{ACCEPT_NAME, Body, Client, Problem, Result, count, id_of, items, text};
use crate::api::models::PlayableItem;

/// The playlist with the imported files, the same for everybody.
const LIST: &str = "37i9dQZEVXhds8kU6ckEgw";
const API: &str = "/library-user-customization/api/v1";
const PERMISSION: &str = "/playlist-permission/v1/episode";
const PROTOBUF: &str = "application/x-protobuf";
const PART: u64 = 5 * 1024 * 1024;
const MOST_COVER: usize = 10 * 1024 * 1024;
/// One part, on a slow line.
const PART_PATIENCE: Duration = Duration::from_secs(10 * 60);
/// A link works for a week, as from Spotify's own app.
const LINK_MS: u64 = 7 * 24 * 60 * 60 * 1000;
pub const MOST_TITLE: usize = 200;
pub const MOST_DESCRIPTION: usize = 4000;

/// What the account may import, in milliseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Allowance {
    pub total_ms: u64,
    pub left_ms: u64,
}

/// A file of the account.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    /// The episode it is.
    pub uri: String,
    /// The `spotify:local:` address the file has on a computer.
    pub local: Option<String>,
    pub title: String,
    pub artists: String,
    pub album: Option<String>,
    pub image: Option<String>,
    pub duration_ms: u32,
    pub added_ms: i64,
    /// Spotify is done with it.
    pub playable: bool,
}

/// A file to import.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Upload {
    pub path: PathBuf,
    pub title: String,
    pub description: String,
    pub explicit: bool,
    pub duration_ms: u64,
    pub local: String,
    pub progress: Progress,
}

/// How far a file has got, and whether to stop, seen from both sides.
#[derive(Clone, Debug, Default)]
pub struct Progress(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    thousandths: AtomicU32,
    stopped: AtomicBool,
}

impl PartialEq for Progress {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for Progress {}

impl Progress {
    /// From 0 to 1.
    pub fn share(&self) -> f32 {
        self.0.thousandths.load(Ordering::Relaxed) as f32 / 1000.0
    }

    pub fn stop(&self) {
        self.0.stopped.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.0.stopped.load(Ordering::Relaxed)
    }

    pub fn set(&self, done: u64, all: u64) {
        let share = (done.min(all) * 1000).checked_div(all).unwrap_or(1000);
        self.0.thousandths.store(share as u32, Ordering::Relaxed);
    }

    async fn stopped(&self) {
        while !self.is_stopped() {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

/// How Spotify is getting on with a file it was sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Readiness {
    Ready,
    /// It is on the list, but not done.
    Listed,
    Working,
    Failed(Failure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The sound could not be read.
    Sound,
    /// It is something Spotify does not allow.
    Content,
    Other,
}

/// The people a file is shared with, by their user names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Members {
    pub names: Vec<String>,
    /// How many there can be, if Spotify says so.
    pub most: Option<u32>,
}

/// Why a file was refused, in one of the words Spotify has for it.
pub(super) fn reason(answer: &Value) -> Option<String> {
    if text(answer, "/message").as_deref() == Some("Duration quota exceeded") {
        return Some("quota".to_string());
    }
    text(answer, "/reason")
        .filter(|reason| matches!(reason.as_str(), "capacity" | "rate_limit" | "quota"))
}

pub(super) async fn allowance(client: &Client<'_>) -> Result<Allowance> {
    let answer = client
        .json(
            "the hours for files",
            Method::GET,
            &format!("{API}/quota"),
            None,
        )
        .await?;
    let total_ms = count(&answer, "/quota_duration_ms");
    let left = answer
        .get("remaining_duration_ms")
        .map(|_| count(&answer, "/remaining_duration_ms"));
    match left {
        Some(left_ms) if total_ms > 0 && left_ms <= total_ms => Ok(Allowance { total_ms, left_ms }),
        _ => Err(Problem::new("the hours for files make no sense")),
    }
}

/// The files in the account, as they are listed there.
pub(super) async fn list(session: &Session, client: &Client<'_>) -> Result<Vec<Imported>> {
    let mut files: Vec<Imported> = rows(client).await?.iter().filter_map(row).collect();
    let uris: Vec<SpotifyUri> = files
        .iter()
        .filter_map(|file| SpotifyUri::from_uri(&file.uri).ok())
        .collect();
    // A file that is not done may have nothing to tell yet.
    let tolerated: BTreeSet<String> = files.iter().map(|file| file.uri.clone()).collect();
    for some in uris.chunks(200) {
        let details = crate::session_reads::metadata_tolerating(session, some.iter(), &tolerated)
            .await
            .unwrap_or_else(|_| {
                log::debug!("account: {} files came without details", some.len());
                Default::default()
            });
        for file in &mut files {
            if let Some(PlayableItem::Episode(episode)) = details.get(&file.uri) {
                describe(file, episode);
            }
        }
    }
    files.retain(|file| !file.title.is_empty());
    Ok(files)
}

fn describe(file: &mut Imported, episode: &crate::api::models::Episode) {
    if !episode.name.is_empty() {
        file.title.clone_from(&episode.name);
    }
    if episode.duration_ms > 0 {
        file.duration_ms = episode.duration_ms;
        file.playable = true;
    }
    if let Some(image) = crate::api::models::pick_image(&episode.images, 300) {
        file.image = Some(image.to_string());
    }
}

async fn rows(client: &Client<'_>) -> Result<Vec<Item>> {
    const PAGE: usize = 300;
    const MOST: usize = 10_000;
    let mut rows = Vec::new();
    loop {
        let endpoint = format!(
            "{}/playlist/v2/playlist/{LIST}?decorate=revision,length,attributes&from={}&length={PAGE}",
            client.base,
            rows.len()
        );
        let answer = client
            .send(
                "the list of files",
                Method::GET,
                &endpoint,
                &[(ACCEPT_NAME, PROTOBUF)],
                Body::Nothing,
            )
            .await?;
        let mut list = SelectedListContent::parse_from_bytes(&answer)?;
        let page = list.contents.take().map(|list| list.items);
        let page = page.unwrap_or_default();
        let none = page.is_empty();
        rows.extend(page);
        let length = usize::try_from(list.length()).unwrap_or_default();
        if none || rows.len() >= length.min(MOST) {
            return Ok(rows);
        }
    }
}

fn row(item: &Item) -> Option<Imported> {
    let attribute = |key: &str| {
        let mut all = item.attributes.format_attributes.iter();
        all.find(|attribute| attribute.key() == key)
            .map(|attribute| attribute.value().to_string())
    };
    let own = |start: &str| {
        item.uri()
            .starts_with(start)
            .then(|| item.uri().to_string())
    };
    let uri = own("spotify:episode:").or_else(|| attribute("episode_uri"))?;
    id_of(&uri, "episode").ok()?;
    let local = own("spotify:local:")
        .or_else(|| attribute("local_file_uri"))
        .filter(|uri| uri.starts_with("spotify:local:"));
    let mut file = Imported {
        uri,
        added_ms: item.attributes.timestamp(),
        ..Imported::default()
    };
    if let Some(track) = local.as_deref().and_then(crate::local_files::track) {
        file.artists = track.artist_names();
        file.duration_ms = track.duration_ms;
        file.album = track.album.map(|album| album.name);
        file.title = track.name;
    }
    file.local = local;
    Some(file)
}

/// Sends a file. The answer is the episode it becomes.
pub(super) async fn import(client: &Client<'_>, upload: &Upload) -> Result<String> {
    let stopped = || Problem::new("the import was stopped");
    let unreadable = |_| Problem::new("the file could not be read");
    let mut file = tokio::fs::File::open(&upload.path)
        .await
        .map_err(unreadable)?;
    let size = file.metadata().await.map_err(unreadable)?.len();
    if size == 0 || upload.duration_ms == 0 || upload.title.trim().is_empty() {
        return Err(Problem::new("the file has no sound or no title"));
    }
    if upload.progress.is_stopped() {
        return Err(stopped());
    }
    let token = match cover(upload.path.clone()).await {
        Some((kind, bytes)) => image(client, kind, bytes).await.unwrap_or_else(|problem| {
            log::debug!("account: a file goes without its cover: {problem}");
            String::new()
        }),
        None => String::new(),
    };
    if upload.progress.is_stopped() {
        return Err(stopped());
    }
    let parts = size.div_ceil(PART);
    let (uri, addresses) = create(client, upload, &token, parts).await?;
    let sent = async {
        let data = message(&[(1, &uri), (2, &upload.local)])?;
        signal(client, "add-temp-library-user-customization-item", data).await?;
        for (index, address) in addresses.iter().enumerate() {
            let from = index as u64 * PART;
            let length = PART.min(size - from);
            let mut part = vec![0; length as usize];
            file.seek(std::io::SeekFrom::Start(from))
                .await
                .map_err(unreadable)?;
            file.read_exact(&mut part).await.map_err(unreadable)?;
            put(client, address, part).await?;
            upload.progress.set(from + length, size);
        }
        Ok(())
    };
    let sent = tokio::select! {
        biased;
        () = upload.progress.stopped() => Err(stopped()),
        sent = sent => sent,
    };
    if let Err(problem) = sent {
        // What was begun does not stay on the list.
        let data = message(&[(1, &uri)])?;
        let _ = signal(client, "delete-temp-library-user-customization-item", data).await;
        return Err(problem);
    }
    Ok(uri)
}

/// The picture in the file, when it is one Spotify takes.
async fn cover(path: PathBuf) -> Option<(&'static str, Vec<u8>)> {
    let picture = tokio::task::spawn_blocking(move || crate::local_tags::picture(&path))
        .await
        .ok()??;
    let kind = if picture.starts_with(b"\xff\xd8\xff") {
        "image/jpeg"
    } else if picture.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else {
        return None;
    };
    (picture.len() <= MOST_COVER).then_some((kind, picture))
}

async fn image(client: &Client<'_>, kind: &'static str, bytes: Vec<u8>) -> Result<String> {
    let answer = client
        .send(
            "a file's cover",
            Method::POST,
            &format!("{}{API}/images", client.base),
            &[(ACCEPT_NAME, PROTOBUF)],
            Body::Bytes(kind, bytes),
        )
        .await?;
    let mut token = String::new();
    let mut input = CodedInputStream::from_bytes(&answer);
    while let Some(tag) = input.read_raw_tag_or_eof()? {
        match tag {
            10 => token = input.read_string()?,
            _ => protobuf::rt::skip_field_for_tag(tag, &mut input)?,
        }
    }
    Ok(token)
}

/// Announces a file. The answer is its episode, and where its parts go.
async fn create(
    client: &Client<'_>,
    upload: &Upload,
    image: &str,
    parts: u64,
) -> Result<(String, Vec<String>)> {
    let short = |text: &str, most: usize| text.trim().chars().take(most).collect::<String>();
    let body = json!({
        "title": short(&upload.title, MOST_TITLE),
        "summary": short(&upload.description, MOST_DESCRIPTION),
        "isExplicit": upload.explicit,
        "language": "en",
        // Sound, not video.
        "mediaType": 1,
        "chunkCount": parts,
        "imageToken": image,
        "durationMs": upload.duration_ms.to_string(),
    });
    let answer = client
        .json(
            "a new file",
            Method::POST,
            &format!("{API}/episodes"),
            Some(body),
        )
        .await?;
    let uri = text(&answer, "/episode_uri").unwrap_or_default();
    id_of(&uri, "episode")?;
    let mut addresses: Vec<(u64, String)> = items(&answer, "/multipart_upload_urls")
        .filter_map(|part| Some((count(part, "/part_number"), text(part, "/signed_url")?)))
        .filter(|(_, address)| address.starts_with("https://") || cfg!(test))
        .collect();
    addresses.sort();
    addresses.dedup_by_key(|(number, _)| *number);
    if addresses.len() as u64 != parts {
        return Err(Problem::new("a new file: not a place for every part"));
    }
    let addresses = addresses.into_iter().map(|(_, address)| address).collect();
    Ok((uri, addresses))
}

/// A part goes to a store of files, which must not see the sign-in.
async fn put(client: &Client<'_>, address: &str, part: Vec<u8>) -> Result<()> {
    let response = client
        .http
        .put(address)
        .timeout(PART_PATIENCE)
        .header(CONTENT_TYPE, "application/octet-stream")
        .body(part)
        .send()
        .await?;
    let status = response.status();
    log::debug!(
        "account: a file's part was answered with HTTP {}",
        status.as_u16()
    );
    if status.is_success() {
        return Ok(());
    }
    Err(Problem {
        text: format!("a file's part: HTTP {}", status.as_u16()),
        status: Some(status.as_u16()),
        ..Problem::default()
    })
}

/// A protobuf of texts, by their field numbers.
fn message(fields: &[(u32, &str)]) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut output = CodedOutputStream::vec(&mut bytes);
    for (number, text) in fields {
        output.write_string(*number, text)?;
    }
    output.flush()?;
    drop(output);
    Ok(bytes)
}

/// Changes a row of the list, which takes no ordinary changes.
async fn signal(client: &Client<'_>, name: &str, data: Vec<u8>) -> Result<()> {
    let mut signals = ListSignals::new();
    let mut signal = Signal::new();
    signal.identifier = name.to_string();
    signal.data = data;
    signals.emitted_signals.push(signal);
    client
        .send(
            "a change of the files",
            Method::POST,
            &format!("{}/playlist/v2/playlist/{LIST}/signals", client.base),
            &[(ACCEPT_NAME, PROTOBUF)],
            Body::Bytes(PROTOBUF, signals.write_to_bytes()?),
        )
        .await?;
    Ok(())
}

pub(super) async fn readiness(client: &Client<'_>, uri: &str) -> Result<Readiness> {
    let id = id_of(uri, "episode")?;
    let path = format!("{API}/episodes/{id}/readiness");
    let answer = client
        .json("whether a file is ready", Method::GET, &path, None)
        .await?;
    // Both come as a number or as its name.
    let is = |path: &str, number: u64, name: &str| match answer.pointer(path) {
        Some(Value::String(text)) => {
            text.ends_with(name) && !text.ends_with(&format!("NOT_{name}"))
        }
        Some(value) => value.as_u64() == Some(number),
        None => false,
    };
    Ok(if is("/readiness", 1, "READY") {
        Readiness::Ready
    } else if is("/readiness", 4, "PUBLISHED") {
        Readiness::Listed
    } else if is("/readiness", 3, "FAILED") {
        Readiness::Failed(if is("/failure_reason", 1, "TRANSCODE_ERROR") {
            Failure::Sound
        } else if is("/failure_reason", 2, "CONTENT_REMOVAL") {
            Failure::Content
        } else {
            Failure::Other
        })
    } else {
        Readiness::Working
    })
}

/// Deletes a file from the account.
pub(super) async fn remove(client: &Client<'_>, uri: &str) -> Result<()> {
    id_of(uri, "episode")?;
    let data = message(&[(1, uri)])?;
    match signal(client, "delete-library-user-customization-item", data).await {
        // It is gone already.
        Err(problem) if problem.status == Some(404) => Ok(()),
        done => done,
    }
}

/// A link with which others can play a file.
pub(super) async fn link(client: &Client<'_>, uri: &str) -> Result<String> {
    let id = id_of(uri, "episode")?;
    let body = json!({ "permission": { "permissionLevel": "VIEWER" }, "ttlMs": LINK_MS });
    let path = format!("{PERMISSION}/{id}/permission-grant");
    let answer = client
        .json("a link to a file", Method::POST, &path, Some(body))
        .await?;
    let token = text(&answer, "/token")
        .ok_or_else(|| Problem::new("a link to a file: no token in the answer"))?;
    Ok(format!(
        "https://open.spotify.com/episode/{id}?pt={}",
        urlencoding::encode(&token)
    ))
}

/// Who a file is shared with, without the listener.
pub(super) async fn members(client: &Client<'_>, uri: &str) -> Result<Members> {
    let id = id_of(uri, "episode")?;
    let answer = client
        .send(
            "who a file is shared with",
            Method::GET,
            &format!("{}{PERMISSION}/{id}/permission/members", client.base),
            &[(ACCEPT_NAME, PROTOBUF)],
            Body::Nothing,
        )
        .await?;
    let answer = GetMemberPermissionsResponse::parse_from_bytes(&answer)?;
    let mut names: Vec<String> = answer
        .member_permissions
        .into_keys()
        .filter(|name| *name != client.username)
        .collect();
    names.sort();
    let path = format!("{PERMISSION}/{id}/permission/member-limit");
    let limit = client
        .json(
            "how many a file can be shared with",
            Method::GET,
            &path,
            None,
        )
        .await;
    let most = limit.map_or(0, |limit| count(&limit, "/maxMemberLimit"));
    Ok(Members {
        names,
        most: u32::try_from(most).ok().filter(|most| *most > 0),
    })
}

/// Someone can no longer play a file.
pub(super) async fn take_back(client: &Client<'_>, uri: &str, person: &str) -> Result<()> {
    let id = id_of(uri, "episode")?;
    if person.is_empty() || matches!(person, "." | "..") {
        return Err(Problem::new("not a person of Spotify's"));
    }
    let endpoint = format!(
        "{}{PERMISSION}/{id}/permission/member/user/{}",
        client.base,
        urlencoding::encode(person)
    );
    client
        .send(
            "taking back a file",
            Method::DELETE,
            &endpoint,
            &[(ACCEPT_NAME, PROTOBUF)],
            Body::Nothing,
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use librespot_protocol::playlist4_external::{FormatListAttribute, ItemAttributes};
    use protobuf::MessageField;

    use super::super::tests::{Sent, Server};
    use super::*;
    use crate::local_files::tests::{Folder, text as frame};
    use crate::local_tags::tests::{apic, mp3_with};

    const EPISODE: &str = "spotify:episode:4rOoJ6Egrf8K2IrywzwOMk";
    const LOCAL: &str = "spotify:local:Mara+%26+Finn:Attic+Tapes:Paper+Boats:61";

    fn item(uri: &str, attributes: &[(&str, &str)]) -> Item {
        let mut item = Item::new();
        item.set_uri(uri.to_string());
        let mut about = ItemAttributes::new();
        about.set_timestamp(1_760_000_000_000);
        for (key, value) in attributes {
            let mut attribute = FormatListAttribute::new();
            attribute.set_key((*key).to_string());
            attribute.set_value((*value).to_string());
            about.format_attributes.push(attribute);
        }
        item.attributes = MessageField::some(about);
        item
    }

    #[test]
    fn a_row_names_the_episode_and_the_file() {
        for item in [
            item(EPISODE, &[("local_file_uri", LOCAL)]),
            item(LOCAL, &[("episode_uri", EPISODE)]),
        ] {
            let file = row(&item).unwrap();
            assert_eq!(file.uri, EPISODE);
            assert_eq!(file.local.as_deref(), Some(LOCAL));
            assert_eq!(file.title, "Paper Boats");
            assert_eq!(file.artists, "Mara & Finn");
            assert_eq!(file.album.as_deref(), Some("Attic Tapes"));
            assert_eq!((file.duration_ms, file.playable), (61_000, false));
        }
        assert_eq!(row(&item(EPISODE, &[])).unwrap().local, None);
        // A row that is no episode has nothing to play.
        assert_eq!(row(&item(LOCAL, &[])), None);
        assert_eq!(row(&item(LOCAL, &[("episode_uri", "no/thing")])), None);
    }

    #[test]
    fn an_episode_says_more_than_the_file() {
        let mut file = row(&item(EPISODE, &[("local_file_uri", LOCAL)])).unwrap();
        describe(&mut file, &crate::api::models::Episode::default());
        assert_eq!((file.title.as_str(), file.playable), ("Paper Boats", false));
        let episode = crate::api::models::Episode {
            name: "Boats, at last".into(),
            duration_ms: 61_400,
            ..Default::default()
        };
        describe(&mut file, &episode);
        assert_eq!(file.title, "Boats, at last");
        assert_eq!((file.duration_ms, file.playable), (61_400, true));
    }

    #[tokio::test]
    async fn the_hours_are_numbers_or_text() {
        for good in [
            r#"{"quota_duration_ms":36000000,"remaining_duration_ms":9000000}"#,
            r#"{"quota_duration_ms":"36000000","remaining_duration_ms":"9000000"}"#,
        ] {
            let server = Server::new(&[(200, good)]).await;
            let hours = allowance(&server.client()).await.unwrap();
            assert_eq!((hours.total_ms, hours.left_ms), (36_000_000, 9_000_000));
            let line = "GET /library-user-customization/api/v1/quota";
            assert_eq!(server.lines(), [line]);
        }
        for bad in [
            "{}",
            r#"{"quota_duration_ms":0,"remaining_duration_ms":0}"#,
            r#"{"quota_duration_ms":5,"remaining_duration_ms":6}"#,
            r#"{"quota_duration_ms":5}"#,
        ] {
            let server = Server::new(&[(200, bad)]).await;
            assert!(allowance(&server.client()).await.is_err(), "{bad}");
        }
    }

    fn signalled(sent: &Sent) -> (String, Vec<u8>) {
        let list = ListSignals::parse_from_bytes(&sent.body).unwrap();
        let [signal] = list.emitted_signals.as_slice() else {
            panic!("one signal at a time");
        };
        (signal.identifier.clone(), signal.data.clone())
    }

    fn upload(folder: &Folder, size: usize) -> Upload {
        let mut bytes = mp3_with(&[frame(b"TIT2", "Boats"), apic(3, b"\xff\xd8\xffcover")]);
        bytes.resize(size, 7);
        Upload {
            path: folder.put("boats.mp3", &bytes),
            title: " Paper Boats ".into(),
            description: "From the attic".into(),
            explicit: true,
            duration_ms: 61_400,
            local: LOCAL.into(),
            progress: Progress::default(),
        }
    }

    const NEW: &str = r#"{"episode_uri":"spotify:episode:4rOoJ6Egrf8K2IrywzwOMk",
        "multipart_upload_urls":[
            {"part_number":2,"signed_url":"BASE/part/two?key=b"},
            {"part_number":1,"signed_url":"BASE/part/one?key=a"}]}"#;

    #[tokio::test]
    async fn a_file_goes_up_in_parts_without_the_sign_in() {
        let folder = Folder::new("import");
        let upload = upload(&folder, PART as usize + 10);
        let server = Server::new(&[
            (200, "\n\u{5}cover"),
            (200, NEW),
            (200, ""),
            (200, ""),
            (200, ""),
        ])
        .await;
        let uri = import(&server.client(), &upload).await.unwrap();
        assert_eq!(uri, EPISODE);
        assert_eq!(upload.progress.share(), 1.0);
        let signals = "POST /playlist/v2/playlist/37i9dQZEVXhds8kU6ckEgw/signals";
        assert_eq!(
            server.lines(),
            [
                "POST /library-user-customization/api/v1/images",
                "POST /library-user-customization/api/v1/episodes",
                signals,
                "PUT /part/one?key=a",
                "PUT /part/two?key=b",
            ]
        );
        let sent = server.sent();
        assert!(sent[0].head.contains("content-type: image/jpeg"));
        assert_eq!(sent[0].body, b"\xff\xd8\xffcover");
        assert_eq!(
            sent[1].json(),
            json!({
                "title": "Paper Boats", "summary": "From the attic", "isExplicit": true,
                "language": "en", "mediaType": 1, "chunkCount": 2, "imageToken": "cover",
                "durationMs": "61400",
            })
        );
        let (name, data) = signalled(&sent[2]);
        assert_eq!(name, "add-temp-library-user-customization-item");
        assert_eq!(data, message(&[(1, EPISODE), (2, LOCAL)]).unwrap());
        assert_eq!(
            (sent[3].body.len(), sent[4].body.len()),
            (PART as usize, 10)
        );
        for part in &sent[3..] {
            assert!(!part.head.contains("bearer") && !part.head.contains("client-token"));
        }
    }

    #[tokio::test]
    async fn an_import_that_fails_leaves_no_row() {
        let folder = Folder::new("import-fails");
        let upload = upload(&folder, PART as usize + 10);
        // Without its cover it goes all the same.
        let answers = [(500, ""), (200, NEW), (200, ""), (403, ""), (200, "")];
        let server = Server::new(&answers).await;
        let problem = import(&server.client(), &upload).await.unwrap_err();
        assert_eq!(problem.status, Some(403));
        let sent = server.sent();
        assert_eq!(sent.len(), 5, "nothing is sent again");
        let (name, data) = signalled(&sent[4]);
        assert_eq!(name, "delete-temp-library-user-customization-item");
        assert_eq!(data, message(&[(1, EPISODE)]).unwrap());
    }

    #[tokio::test]
    async fn nothing_is_sent_for_a_file_that_was_stopped_or_is_gone() {
        let folder = Folder::new("import-stopped");
        let server = Server::new(&[]).await;
        let mut upload = upload(&folder, 2000);
        upload.progress.stop();
        assert!(import(&server.client(), &upload).await.is_err());
        upload.progress = Progress::default();
        upload.path = folder.0.join("gone.mp3");
        assert!(import(&server.client(), &upload).await.is_err());
        assert!(server.lines().is_empty());
    }

    #[tokio::test]
    async fn too_few_places_are_no_new_file() {
        let folder = Folder::new("import-places");
        let mut upload = upload(&folder, 3 * PART as usize);
        upload.duration_ms = 1;
        let server = Server::new(&[(200, ""), (200, NEW)]).await;
        assert!(import(&server.client(), &upload).await.is_err());
        assert_eq!(server.lines().len(), 2);
    }

    #[tokio::test]
    async fn a_refusal_says_whether_the_hours_are_used_up() {
        let folder = Folder::new("import-refused");
        let upload = upload(&folder, 2000);
        for (answer, reason) in [
            (r#"{"reason":"quota"}"#, Some("quota")),
            (r#"{"message":"Duration quota exceeded"}"#, Some("quota")),
            (r#"{"reason":"capacity"}"#, Some("capacity")),
            (r#"{"reason":"something of theirs"}"#, None),
            ("", None),
        ] {
            let server = Server::new(&[(200, ""), (429, answer)]).await;
            let problem = import(&server.client(), &upload).await.unwrap_err();
            assert_eq!(problem.status, Some(429));
            assert_eq!(problem.reason.as_deref(), reason);
            assert_eq!(server.lines().len(), 2);
        }
    }

    #[tokio::test]
    async fn a_file_is_ready_or_says_why_not() {
        for (answer, expected) in [
            (r#"{"readiness":1}"#, Readiness::Ready),
            (r#"{"readiness":"READY"}"#, Readiness::Ready),
            (r#"{"readiness":"NOT_READY"}"#, Readiness::Working),
            (r#"{"readiness":0}"#, Readiness::Working),
            (r#"{"readiness":4}"#, Readiness::Listed),
            (
                r#"{"readiness":3,"failure_reason":1}"#,
                Readiness::Failed(Failure::Sound),
            ),
            (
                r#"{"readiness":"FAILED","failure_reason":"CONTENT_REMOVAL"}"#,
                Readiness::Failed(Failure::Content),
            ),
            (r#"{"readiness":3}"#, Readiness::Failed(Failure::Other)),
        ] {
            let server = Server::new(&[(200, answer)]).await;
            let found = readiness(&server.client(), EPISODE).await.unwrap();
            assert_eq!(found, expected, "{answer}");
            assert_eq!(
                server.lines(),
                [
                    "GET /library-user-customization/api/v1/episodes/4rOoJ6Egrf8K2IrywzwOMk/readiness"
                ]
            );
        }
    }

    #[tokio::test]
    async fn a_file_that_is_gone_counts_as_removed() {
        for (status, done) in [(200, true), (404, true), (403, false)] {
            let server = Server::new(&[(status, "")]).await;
            assert_eq!(remove(&server.client(), EPISODE).await.is_ok(), done);
            let (name, data) = signalled(&server.sent()[0]);
            assert_eq!(name, "delete-library-user-customization-item");
            assert_eq!(data, message(&[(1, EPISODE)]).unwrap());
        }
    }

    #[tokio::test]
    async fn a_file_is_shared_by_a_link_and_taken_back() {
        let server = Server::new(&[(200, r#"{"token":"a+b"}"#), (200, "")]).await;
        let link = link(&server.client(), EPISODE).await.unwrap();
        assert_eq!(
            link,
            "https://open.spotify.com/episode/4rOoJ6Egrf8K2IrywzwOMk?pt=a%2Bb"
        );
        let person = "mara & finn";
        take_back(&server.client(), EPISODE, person).await.unwrap();
        let base = "/playlist-permission/v1/episode/4rOoJ6Egrf8K2IrywzwOMk";
        assert_eq!(
            server.lines(),
            [
                format!("POST {base}/permission-grant"),
                format!("DELETE {base}/permission/member/user/mara%20%26%20finn"),
            ]
        );
        assert_eq!(
            server.sent()[0].json(),
            json!({"permission":{"permissionLevel":"VIEWER"},"ttlMs":604_800_000})
        );
        assert!(take_back(&server.client(), EPISODE, "..").await.is_err());
    }

    #[tokio::test]
    async fn the_listener_is_not_among_the_people() {
        let mut answer = GetMemberPermissionsResponse::new();
        for name in ["robin", "mara", "finn"] {
            let level = Default::default();
            answer.member_permissions.insert(name.into(), level);
        }
        let bytes = String::from_utf8(answer.write_to_bytes().unwrap()).unwrap();
        let limit = r#"{"maxMemberLimit":10,"memberCount":2}"#;
        let server = Server::new(&[(200, &bytes), (200, limit)]).await;
        let found = members(&server.client(), EPISODE).await.unwrap();
        assert_eq!(found.names, ["finn", "mara"]);
        assert_eq!(found.most, Some(10));
        let server = Server::new(&[(200, &bytes), (404, "")]).await;
        let found = members(&server.client(), EPISODE).await.unwrap();
        assert_eq!((found.names.len(), found.most), (2, None));
    }
}
