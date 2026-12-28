//! Jam: listening together. Spotify calls it a social session.
//!
//! The music of a Jam comes from its host. Spotium joins as somebody in the
//! same room as the host's speaker, because how Spotify's app plays along
//! elsewhere could not be read.

use librespot_core::dealer::protocol::PayloadValue;
use reqwest::Method;
use serde_json::{Value, json};

use super::{Client, Problem, Result, count, image, items, plain_id};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Jam {
    pub id: String,
    /// When Spotify last changed it. An older one is not news.
    pub at_ms: u64,
    /// What an invitation carries.
    pub token: Option<String>,
    pub host: bool,
    pub people: Vec<Person>,
    /// Where the music plays: Spotify's id of it, and its name.
    pub device: Option<String>,
    pub device_name: Option<String>,
    pub queue_only: Option<bool>,
    pub guest_volume: Option<bool>,
    pub can_remove: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Person {
    pub id: String,
    pub name: String,
    pub image: Option<String>,
    pub me: bool,
    pub host: bool,
}

/// An invitation to a Jam, taken from its link.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Join(String);

impl Join {
    pub fn from_link(link: &str) -> Option<Self> {
        let link = link.trim();
        let token = match link.strip_prefix("spotify:socialsession:") {
            Some(token) => token,
            None => {
                let link = reqwest::Url::parse(link).ok()?;
                if link.scheme() != "https" || link.host_str() != Some("open.spotify.com") {
                    return None;
                }
                return link
                    .path()
                    .rsplit_once("/socialsession/")
                    .and_then(|(_, token)| Self::from_token(token));
            }
        };
        Self::from_token(token)
    }

    fn from_token(token: &str) -> Option<Self> {
        plain_id(token.trim_end_matches('/'))
            .ok()
            .map(|token| Self(token.to_string()))
    }
}

/// What happened, of what the listener is told.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Ended,
    Removed,
    Other,
}

/// News of the Jam. `jam` is `None` when the listener is in none any more.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Update {
    pub jam: Option<Jam>,
    pub reason: Reason,
}

const BASE: &str = "/social-connect";

/// The Jam the account is in. Asking starts none.
pub(super) async fn current(client: &Client<'_>) -> Result<Option<Jam>> {
    let path = format!(
        "{BASE}/v2/devices/{}/jam_status",
        urlencoding::encode(&client.device)
    );
    match client.json("the Jam", Method::GET, &path, None).await {
        Ok(answer) => Ok(answer.get("session").and_then(jam)),
        Err(problem) if problem.status == Some(404) => Ok(None),
        Err(problem) => Err(problem),
    }
}

/// Starts one with the listener as its host.
pub(super) async fn start(client: &Client<'_>) -> Result<Jam> {
    let path = format!(
        "{BASE}/v2/sessions/current_or_new?activate=true&local_device_id={}",
        urlencoding::encode(&client.device)
    );
    let answer = client
        .json("starting a Jam", Method::GET, &path, None)
        .await?;
    jam(&answer).ok_or_else(|| Problem::new("no Jam came"))
}

pub(super) async fn join(client: &Client<'_>, join: &Join) -> Result<Jam> {
    let answer = client
        .json(
            "joining a Jam",
            Method::POST,
            &format!("{BASE}/v3/sessions/join"),
            Some(json!({
                "join_token": join.0,
                "join_type": "deeplinking",
                "playback_control": "CONTROL",
                "local_device_id": client.device,
                "join_attempt_id": uuid(),
                "permission_mode": "FULL",
            })),
        )
        .await?;
    jam(&answer).ok_or_else(|| Problem::new("no Jam came"))
}

/// Leaves it, or ends it for everybody. One that is gone already is left.
pub(super) async fn leave(client: &Client<'_>, id: &str, host: bool) -> Result<()> {
    let session = format!("{BASE}/v3/sessions/{}", plain_id(id)?);
    let answer = if host {
        client
            .json("ending the Jam", Method::DELETE, &session, None)
            .await
    } else {
        client
            .json(
                "leaving the Jam",
                Method::POST,
                &format!("{session}/leave"),
                None,
            )
            .await
    };
    match answer {
        Err(problem) if problem.status != Some(404) => Err(problem),
        _ => Ok(()),
    }
}

pub(super) async fn remove(client: &Client<'_>, id: &str, person: &str) -> Result<()> {
    if person.is_empty() || matches!(person, "." | "..") {
        return Err(Problem::new("nobody to remove"));
    }
    let path = format!(
        "{BASE}/v3/sessions/{}/member/{}/kick",
        plain_id(id)?,
        urlencoding::encode(person)
    );
    client
        .json("removing a guest", Method::POST, &path, None)
        .await?;
    Ok(())
}

pub(super) async fn queue_only(client: &Client<'_>, on: bool) -> Result<()> {
    let path = format!(
        "{BASE}/v2/sessions/current/queue_only_mode/{}",
        if on { "enabled" } else { "disabled" }
    );
    client
        .json("what guests may do", Method::PUT, &path, None)
        .await?;
    Ok(())
}

pub(super) async fn guest_volume(client: &Client<'_>, on: bool) -> Result<()> {
    let path = format!(
        "{BASE}/v2/sessions/current/volume_control/{}",
        if on { "ENABLED" } else { "DISABLED" }
    );
    client
        .json("the guests' volume", Method::PUT, &path, None)
        .await?;
    Ok(())
}

/// What Spotify sends while a Jam goes on.
pub(super) fn update(payload: &PayloadValue) -> Option<Update> {
    let body: Value = match payload {
        PayloadValue::Json(json) => serde_json::from_str(json).ok()?,
        PayloadValue::Raw(bytes) => serde_json::from_slice(bytes).ok()?,
        PayloadValue::Empty => return None,
    };
    // It can come wrapped in a list.
    let body = body.get(0).unwrap_or(&body);
    let session = body.get("session");
    let reason = match word(body, "reason", "reason").unwrap_or_default().as_str() {
        "SESSION_DELETED" => Reason::Ended,
        "YOU_WERE_KICKED" => Reason::Removed,
        "YOU_LEFT" => {
            return Some(Update {
                jam: None,
                reason: Reason::Other,
            });
        }
        _ => Reason::Other,
    };
    log::debug!(
        "jam: an update, {} people",
        session.map_or(0, |session| field(
            session,
            "session_members",
            "sessionMembers"
        )
        .and_then(Value::as_array)
        .map_or(0, Vec::len))
    );
    if reason != Reason::Other {
        return Some(Update { jam: None, reason });
    }
    Some(Update {
        jam: jam(session?),
        reason,
    })
}

/// Spotify writes the same names both ways.
fn field<'a>(value: &'a Value, snake: &str, camel: &str) -> Option<&'a Value> {
    value
        .get(snake)
        .or_else(|| value.get(camel))
        .filter(|value| !value.is_null())
}

fn word(value: &Value, snake: &str, camel: &str) -> Option<String> {
    field(value, snake, camel)?
        .as_str()
        .filter(|word| !word.is_empty())
        .map(str::to_string)
}

fn flag(value: &Value, snake: &str, camel: &str) -> Option<bool> {
    field(value, snake, camel)?.as_bool()
}

/// A Jam as Spotify describes it, or `None` for one that does not go on.
fn jam(session: &Value) -> Option<Jam> {
    let id = word(session, "session_id", "sessionId")?;
    if flag(session, "active", "active") != Some(true) {
        return None;
    }
    let owner = word(session, "session_owner_id", "sessionOwnerId");
    let mine = flag(session, "is_session_owner", "isSessionOwner") == Some(true);
    let people = ["/session_members", "/sessionMembers"]
        .into_iter()
        .flat_map(|path| items(session, path))
        .filter_map(|person| {
            let id = word(person, "id", "id")?;
            let me = flag(person, "is_current_user", "isCurrentUser") == Some(true);
            let name = word(person, "display_name", "displayName")
                .or_else(|| word(person, "username", "username"))
                .unwrap_or_default();
            Some(Person {
                host: owner.as_ref() == Some(&id) || (me && mine),
                name,
                image: image(person, "/image_url").or_else(|| image(person, "/imageUrl")),
                me,
                id,
            })
        })
        .collect();
    let can = field(session, "user_capabilities", "userCapabilities");
    let volume = word(
        session,
        "participant_volume_control",
        "participantVolumeControl",
    );
    Some(Jam {
        id,
        at_ms: count(session, "/timestamp"),
        token: word(session, "join_session_token", "joinSessionToken")
            .filter(|token| plain_id(token).is_ok()),
        host: mine,
        people,
        device: word(session, "host_active_device_id", "hostActiveDeviceId"),
        device_name: field(session, "host_device_info", "hostDeviceInfo")
            .and_then(|device| word(device, "device_name", "deviceName")),
        queue_only: flag(session, "queue_only_mode", "queueOnlyMode"),
        guest_volume: match volume.as_deref() {
            Some("ENABLED") => Some(true),
            Some("DISABLED") => Some(false),
            _ => None,
        },
        can_remove: can
            .and_then(|can| flag(can, "remove_participants", "removeParticipants"))
            .unwrap_or(mine),
    })
}

/// One attempt to join is told from the next by this.
fn uuid() -> String {
    let mut bytes: [u8; 16] = rand::random();
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[cfg(test)]
mod tests {
    use super::super::tests::Server;
    use super::*;

    const SESSION: &str = r#"{
        "timestamp":"1700000000000","session_id":"s1","join_session_token":"tok-1",
        "session_owner_id":"kim","is_session_owner":false,"active":true,
        "queue_only_mode":true,"participantVolumeControl":"DISABLED",
        "hostActiveDeviceId":"d9","host_device_info":{"device_name":"Kitchen"},
        "session_members":[
            {"id":"kim","username":"kim","display_name":"Kim","image_url":"https://example.invalid/k"},
            {"id":"robin","username":"robin","display_name":"","is_current_user":true}],
        "user_capabilities":{"remove_participants":false}}"#;

    #[tokio::test]
    async fn a_jam_is_found_started_and_joined() {
        let status = format!(r#"{{"session":{SESSION}}}"#);
        let server =
            Server::new(&[(200, &status), (404, ""), (200, SESSION), (200, SESSION)]).await;
        let client = server.client();
        let found = current(&client).await.unwrap().unwrap();
        assert_eq!(
            found,
            Jam {
                id: "s1".into(),
                at_ms: 1_700_000_000_000,
                token: Some("tok-1".into()),
                host: false,
                people: vec![
                    Person {
                        id: "kim".into(),
                        name: "Kim".into(),
                        image: Some("https://example.invalid/k".into()),
                        me: false,
                        host: true,
                    },
                    Person {
                        id: "robin".into(),
                        name: "robin".into(),
                        image: None,
                        me: true,
                        host: false,
                    },
                ],
                device: Some("d9".into()),
                device_name: Some("Kitchen".into()),
                queue_only: Some(true),
                guest_volume: Some(false),
                can_remove: false,
            }
        );
        assert_eq!(current(&client).await, Ok(None));
        start(&client).await.unwrap();
        let invitation = Join::from_link("https://open.spotify.com/socialsession/tok-1?si=x");
        join(&client, &invitation.unwrap()).await.unwrap();
        assert_eq!(
            server.lines(),
            [
                "GET /social-connect/v2/devices/device/jam_status",
                "GET /social-connect/v2/devices/device/jam_status",
                "GET /social-connect/v2/sessions/current_or_new?activate=true&local_device_id=device",
                "POST /social-connect/v3/sessions/join",
            ]
        );
        let body = server.sent()[3].json();
        assert_eq!(body["join_token"], "tok-1");
        assert_eq!(body["playback_control"], "CONTROL");
        assert_eq!(body["join_attempt_id"].as_str().unwrap().len(), 36);
    }

    #[tokio::test]
    async fn a_jam_is_led_and_left() {
        let server = Server::new(&[
            (200, ""),
            (200, "{}"),
            (200, "{}"),
            (404, ""),
            (200, ""),
            (500, ""),
        ])
        .await;
        let client = server.client();
        remove(&client, "s1", "sam.w").await.unwrap();
        queue_only(&client, true).await.unwrap();
        guest_volume(&client, false).await.unwrap();
        leave(&client, "s1", false).await.unwrap();
        leave(&client, "s1", true).await.unwrap();
        assert!(leave(&client, "s1", true).await.is_err());
        assert!(remove(&client, "s1", "..").await.is_err());
        assert_eq!(
            server.lines(),
            [
                "POST /social-connect/v3/sessions/s1/member/sam.w/kick",
                "PUT /social-connect/v2/sessions/current/queue_only_mode/enabled",
                "PUT /social-connect/v2/sessions/current/volume_control/DISABLED",
                "POST /social-connect/v3/sessions/s1/leave",
                "DELETE /social-connect/v3/sessions/s1",
                "DELETE /social-connect/v3/sessions/s1",
            ]
        );
    }

    #[test]
    fn updates_say_who_is_there_and_when_it_ends() {
        let read = |reason: &str| {
            let body = format!(r#"{{"reason":"{reason}","session":{SESSION}}}"#);
            update(&PayloadValue::Json(body)).unwrap()
        };
        assert_eq!(read("USER_JOINED").jam.unwrap().people.len(), 2);
        assert_eq!(
            read("SESSION_DELETED"),
            Update {
                jam: None,
                reason: Reason::Ended
            }
        );
        assert_eq!(read("YOU_WERE_KICKED").reason, Reason::Removed);
        assert_eq!(read("YOU_LEFT").jam, None);
        assert_eq!(update(&PayloadValue::Empty), None);
        assert_eq!(update(&PayloadValue::Raw(b"no".to_vec())), None);
        // A session is made before the Jam starts.
        let idle = SESSION.replace(r#""active":true"#, r#""active":false"#);
        assert_eq!(jam(&serde_json::from_str(&idle).unwrap()), None);
    }

    #[test]
    fn only_links_to_a_jam_join_one() {
        for good in [
            "https://open.spotify.com/socialsession/aB3_x-9",
            " https://open.spotify.com/intl-de/socialsession/aB3_x-9/?si=1 ",
            "spotify:socialsession:aB3_x-9",
        ] {
            assert_eq!(
                Join::from_link(good),
                Some(Join("aB3_x-9".into())),
                "{good}"
            );
        }
        for bad in [
            "",
            "https://spotify.link/abc",
            "https://example.com/socialsession/abc",
            "http://open.spotify.com/socialsession/abc",
            "https://open.spotify.com/playlist/abc",
            "https://open.spotify.com/socialsession/a%2Fb",
        ] {
            assert_eq!(Join::from_link(bad), None, "{bad}");
        }
    }
}
