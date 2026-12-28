//! The values of `docs/bridge/account.md`.

use spotium_engine::account::Set;

use super::*;
use crate::state::account::{Key, Said};
use crate::state::shuffling::ShuffleView;
use crate::view::local;

pub fn value(state: &State, key: Key) -> Value {
    let value = match key {
        Key::Account => Some(account(state)),
        Key::Suggested => suggested(state),
        Key::Shuffling => shuffling(state),
        Key::Mixed => Some(uris(state.mixed_in())),
        Key::Sharing => state.sharing().map(|view| {
            record([
                ("uri", text(view.uri)),
                ("pending", view.pending.into()),
                ("link", maybe(view.link)),
            ])
        }),
        Key::Jam => jam(state),
        Key::Blend => blend(state),
        Key::Rating => state.rating().map(|view| {
            let rating = view.rating;
            record([
                ("uri", text(view.uri)),
                ("average", rating.average.map_or(Value::Nil, number)),
                ("total", number(rating.total as f64)),
                ("mine", rating.mine.map_or(Value::Nil, number)),
                ("can_rate", rating.can_rate.into()),
                ("pending", view.pending.into()),
            ])
        }),
        Key::Comments => comments(state),
        Key::Prompted => prompted(state),
        Key::Heard => Some(list(
            state.heard_songs().iter().map(|one| heard(state, one)),
        )),
        Key::Local => Some(local::value(state)),
    };
    value.unwrap_or(Value::Nil)
}

fn heard(state: &State, (song, at): &(Song, i64)) -> Value {
    let id = format!("{at}:{}", song.uri);
    record([
        ("id", text(&id)),
        ("uri", text(&song.uri)),
        ("name", text(&song.name)),
        ("artists", text(&song.artists)),
        ("artist_uri", maybe(song.artist_uri.as_deref())),
        ("by", by(song)),
        ("album_uri", maybe(song.album_uri.as_deref())),
        ("image", maybe(song.image.as_deref())),
        ("explicit", flag(song.explicit)),
        ("duration_ms", number(song.duration_ms)),
        ("liked", state.is_liked(&song.uri).into()),
        ("queued", false.into()),
    ])
}

/// The shuffle buttons of the open page and the open place.
fn shuffling(state: &State) -> Option<Value> {
    let button = |view: ShuffleView| {
        record([
            ("uri", text(view.uri)),
            ("mode", text(view.mode.name())),
            ("smart", view.smart.into()),
        ])
    };
    let place = state.pages.places.open.as_ref();
    let place = place.map(|place| state.shuffle_view(&place.uri));
    let page = state.page_shuffle();
    if page.is_none() && place.is_none() {
        return None;
    }
    Some(record([
        ("page", page.map_or(Value::Nil, button)),
        ("place", place.map_or(Value::Nil, button)),
    ]))
}

fn uris<'a>(uris: impl Iterator<Item = &'a str>) -> Value {
    list(uris.map(text))
}

fn whether(known: Option<bool>) -> Value {
    known.map_or(Value::Nil, Value::from)
}

fn account(state: &State) -> Value {
    let marked = |set| {
        let marked = state.marked_uris(set);
        marked.map_or(Value::Nil, |all| uris(all.iter().map(String::as_str)))
    };
    record([
        ("pins", marked(Set::Pins)),
        ("hidden_artists", marked(Set::HiddenArtists)),
        ("left_out", marked(Set::LeftOut)),
        ("finished", marked(Set::Finished)),
        ("folders", whether(state.can_edit_folders().then_some(true))),
        ("jam", whether(state.can_jam())),
        ("prompted", whether(state.prompted().map(|_| true))),
    ])
}

fn suggested(state: &State) -> Option<Value> {
    let offer = state.suggested()?;
    let songs = offer
        .songs
        .iter()
        .enumerate()
        .map(|(at, song)| song_row(state, &format!("g{at}"), at, song, Extra::default()));
    Some(record([
        ("uri", text(offer.uri)),
        ("loading", offer.loading.into()),
        ("songs", list(songs)),
    ]))
}

fn jam(state: &State) -> Option<Value> {
    let view = state.jam()?;
    let jam = view.jam;
    let people = jam.iter().flat_map(|jam| &jam.people).map(|person| {
        record([
            ("id", text(&person.id)),
            ("name", text(&person.name)),
            ("image", maybe(person.image.as_deref())),
            ("me", person.me.into()),
            ("host", person.host.into()),
        ])
    });
    let qr = view.code.map_or(Value::Nil, |code| {
        let runs = code
            .runs
            .iter()
            .map(|&(x, y, w)| record([("x", number(x)), ("y", number(y)), ("w", number(w))]));
        record([("size", number(code.size)), ("runs", list(runs))])
    });
    Some(record([
        ("host", view.host.into()),
        ("pending", view.pending.into()),
        ("people", list(people)),
        ("link", maybe(view.link.as_deref())),
        ("qr", qr),
        (
            "device",
            maybe(jam.and_then(|jam| jam.device_name.as_deref())),
        ),
        ("here", view.here.into()),
        ("queue_only", whether(jam.and_then(|jam| jam.queue_only))),
        (
            "guest_volume",
            whether(jam.and_then(|jam| jam.guest_volume)),
        ),
        ("can_remove", jam.is_some_and(|jam| jam.can_remove).into()),
    ]))
}

fn blend(state: &State) -> Option<Value> {
    let view = state.blend()?;
    let invitation = view.invitation.map_or(Value::Nil, |invitation| {
        let people = invitation.people.iter().map(|(name, image)| {
            record([("name", text(name)), ("image", maybe(image.as_deref()))])
        });
        record([
            ("title", text(&invitation.title)),
            ("subtitle", maybe(invitation.subtitle.as_deref())),
            ("button", maybe(invitation.button.as_deref())),
            ("people", list(people)),
            ("can_join", invitation.can_join.into()),
            ("uri", maybe(invitation.uri.as_deref())),
        ])
    });
    Some(record([
        ("pending", view.pending.into()),
        ("link", maybe(view.link)),
        ("invitation", invitation),
    ]))
}

fn said(item: &Said, reply: bool) -> Value {
    let comment = item.comment;
    let answers = item.answers.as_ref().map_or(Value::Nil, |answers| {
        list(answers.iter().map(|answer| said(answer, true)))
    });
    record([
        ("id", text(&comment.uri)),
        ("text", text(&comment.text)),
        ("name", text(&comment.author)),
        ("image", maybe(comment.image.as_deref())),
        (
            "at",
            comment.at_ms.map_or(Value::Nil, |ms| number(ms as f64)),
        ),
        ("mine", item.mine.into()),
        ("pending", item.pending.into()),
        ("pinned", comment.pinned.into()),
        ("waiting", comment.waiting.into()),
        ("sensitive", comment.sensitive.into()),
        ("likes", number(comment.likes as f64)),
        ("replies", count((!reply).then_some(comment.replies))),
        ("answers", answers),
    ])
}

fn comments(state: &State) -> Option<Value> {
    let view = state.comments()?;
    Some(record([
        ("uri", text(view.episode)),
        ("loading", view.loading.into()),
        ("total", number(view.total as f64)),
        (
            "items",
            list(view.items.iter().map(|item| said(item, false))),
        ),
        ("more", view.more.into()),
        ("can_comment", view.can_comment.into()),
        ("can_reply", view.can_reply.into()),
        ("sending", view.sending.into()),
    ]))
}

fn prompted(state: &State) -> Option<Value> {
    let view = state.prompted()?;
    let ideas = view
        .ideas
        .iter()
        .map(|idea| record([("id", text(&idea.id)), ("text", text(&idea.text))]));
    let open = view.open.map_or(Value::Nil, |open| {
        record([
            ("uri", text(open.uri)),
            ("prompt", text(&open.prompt.text)),
            ("summary", maybe(open.prompt.summary.as_deref())),
            ("pending", open.pending.into()),
        ])
    });
    Some(record([
        ("ideas", list(ideas)),
        ("making", view.making.into()),
        ("error", maybe(view.error)),
        ("open", open),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::state;

    #[test]
    fn what_is_not_known_is_not_shown() {
        let state = state();
        for key in Key::ALL {
            let value = value(&state, key);
            match key {
                Key::Account => assert!(value.field("pins").is_none()),
                Key::Mixed | Key::Heard => {
                    assert!(matches!(value, Value::List(all) if all.is_empty()))
                }
                Key::Local => assert!(value.field("hours").is_none()),
                _ => assert!(matches!(value, Value::Nil), "{}", key.name()),
            }
        }
    }

    #[test]
    fn only_several_artists_are_listed_one_by_one() {
        use crate::page::Artist;

        let artist = |name: &str, uri: Option<&str>| Artist {
            name: name.to_string(),
            uri: uri.map(str::to_string),
        };
        let mut song = Song {
            by: vec![artist("One", Some("spotify:artist:one"))],
            ..Song::default()
        };
        assert!(matches!(by(&song), Value::Nil));
        song.by.push(artist("Two", None));
        let Value::List(all) = by(&song) else {
            panic!("a list of artists")
        };
        assert_eq!(all.len(), 2);
        let uri = |at: usize| match all[at].field("uri") {
            Some(Value::Str(uri)) => Some(uri.to_string()),
            _ => None,
        };
        assert_eq!(uri(0).as_deref(), Some("spotify:artist:one"));
        assert_eq!(uri(1), None);
    }
}
