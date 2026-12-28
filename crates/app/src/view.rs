//! What the interface is given: the values behind the keys of
//! `docs/bridge.md`, made from the state.

pub mod account;
mod background;
mod local;
pub mod pages;

use std::time::Instant;

pub use background::background;
use spotium_engine::api::models::pick_image;
use spotium_engine::i18n::Locale;
use spotium_engine::player::RepeatMode;
use spotium_engine::translations::language_name;
use spotium_engine::util::{format_relative_date, greeting, uri_kind};
use zgx_script::Value;

use crate::card::Card;
use crate::page::{Kind, Page, Shelf, Song};
use crate::player::Queued;
use crate::state::home::FILTERS;
use crate::state::search::KINDS;
use crate::state::{Rows, State};

pub(crate) fn text(text: &str) -> Value {
    text.into()
}

pub(crate) fn maybe(text: Option<&str>) -> Value {
    text.filter(|text| !text.is_empty())
        .map_or(Value::Nil, Value::from)
}

pub(crate) fn number(number: impl Into<f64>) -> Value {
    Value::Num(number.into())
}

pub(crate) fn list(items: impl Iterator<Item = Value>) -> Value {
    Value::List(items.collect())
}

/// Without its missing fields: absent and `nil` are the same to a script.
pub(crate) fn record(fields: impl IntoIterator<Item = (&'static str, Value)>) -> Value {
    Value::record(
        fields
            .into_iter()
            .filter(|(_, value)| !matches!(value, Value::Nil)),
    )
}

/// Each of a song's artists, when there is more than one to tell apart.
pub(crate) fn by(song: &Song) -> Value {
    if song.by.len() < 2 {
        return Value::Nil;
    }
    list(song.by.iter().map(|artist| {
        record([
            ("name", text(&artist.name)),
            ("uri", maybe(artist.uri.as_deref())),
        ])
    }))
}

pub fn session(state: &State) -> Value {
    let session = &state.session;
    let user = session.user.as_ref();
    record([
        ("status", text(session.status.name())),
        ("name", maybe(user.map(|user| user.name()))),
        (
            "image",
            maybe(user.and_then(|user| pick_image(&user.images, 96))),
        ),
        ("message", maybe(session.message.as_deref())),
        ("client_id", maybe(state.settings.web_client_id.as_deref())),
        ("problem", maybe(session.problem)),
    ])
}

pub fn playlists(state: &State) -> Value {
    list(state.sidebar().into_iter().map(|row| {
        record([
            ("id", text(&row.id)),
            ("uri", text(&row.uri)),
            ("name", text(&row.name)),
            (
                "image",
                maybe(state.cover_over(&row.uri).or(row.image.as_deref())),
            ),
            ("owner", maybe(row.owner.as_deref())),
            ("mine", row.mine.into()),
            ("can_edit", row.can_edit.into()),
            ("depth", number(row.depth as f64)),
            ("folder", row.folder.into()),
            ("added", time(row.added)),
            ("played", time(state.played(&row.uri))),
        ])
    }))
}

pub fn page(state: &State) -> Value {
    let Some(page) = &state.page else {
        return Value::Nil;
    };
    let (owner, owner_image) = state.owner();
    record([
        ("uri", text(&page.uri)),
        ("kind", text(page.kind.name())),
        ("title", text(&page.title)),
        ("description", maybe(page.description.as_deref())),
        ("owner", maybe(owner.as_deref())),
        ("owner_image", maybe(owner_image.as_deref())),
        (
            "image",
            maybe(state.cover_over(&page.uri).or(page.image.as_deref())),
        ),
        ("header_image", maybe(page.header_image.as_deref())),
        ("color", maybe(state.color(page.image.as_deref()))),
        ("total", number(page.total() as f64)),
        (
            "duration_ms",
            page.duration_ms()
                .map_or(Value::Nil, |ms| number(ms as f64)),
        ),
        ("loading", page.is_loading().into()),
        ("error", maybe(page.error.as_deref())),
        ("saved", page.saved.map_or(Value::Nil, Value::from)),
        ("filter", text(&page.filter)),
        ("sort", text(page.sort.name())),
        ("descending", page.descending.into()),
        ("unplayed", page.unplayed.into()),
        ("can_edit", state.can_edit(page).into()),
        ("can_hide", state.can_hide(page).into()),
        ("mine", state.is_mine(page).into()),
        ("public", page.public.map_or(Value::Nil, Value::from)),
        ("artist_uri", maybe(page.artist_uri.as_deref())),
        ("year", maybe(page.year.as_deref())),
        ("kind_label", maybe(page.kind_label.as_deref())),
        ("is_dj", flag(page.is_dj())),
    ])
}

/// True, or nothing at all.
fn flag(on: bool) -> Value {
    if on { true.into() } else { Value::Nil }
}

/// The chips over the songs, or nil when the page has none.
pub fn chips(state: &State) -> Value {
    let Some(chips) = state.page.as_ref().and_then(crate::state::chips::over) else {
        return Value::Nil;
    };
    record([
        ("kind", text(chips.kind)),
        (
            "items",
            list(chips.items.into_iter().map(|(id, label)| {
                record([
                    ("id", text(id)),
                    ("label", text(label)),
                    (
                        "icon",
                        maybe((id == "video_first_with_icon").then_some("video")),
                    ),
                ])
            })),
        ),
        ("selected", maybe(chips.selected)),
        ("pending", maybe(chips.pending)),
    ])
}

/// A moment, in milliseconds since 1970.
fn time(ms: Option<i64>) -> Value {
    ms.map_or(Value::Nil, |ms| number(ms as f64))
}

fn row(state: &State, page: &Page, position: usize, now: jiff::Timestamp) -> Value {
    let id = page.row_id(position);
    let Some(song) = page.song(position) else {
        return record([
            ("id", text(&id)),
            ("position", number(position as f64)),
            ("loaded", false.into()),
        ]);
    };
    // An album's rows are all from it, and none was added by anyone.
    let added = song
        .added_at
        .as_deref()
        .filter(|_| {
            matches!(
                page.kind,
                Kind::Playlist | Kind::Liked | Kind::Show | Kind::Local
            )
        })
        .map(|added| format_relative_date(Locale::English, added, now));
    let more = Extra {
        added,
        plays: page.plays.get(&song.uri).copied(),
        disc: page.has_discs().then_some(song.disc),
        added_by: song
            .added_by
            .as_deref()
            .filter(|_| page.is_shared())
            .and_then(|id| state.person(id)),
        hidden: state.is_hidden_in(&page.uri, &song.uri),
        ..Extra::default()
    };
    song_row(state, &id, position, song, more)
}

#[derive(Default)]
struct Extra {
    added: Option<String>,
    plays: Option<u64>,
    disc: Option<u32>,
    added_by: Option<(String, Option<String>)>,
    /// When it was played, in a list of plays.
    at: Option<i64>,
    hidden: bool,
}

fn song_row(state: &State, id: &str, position: usize, song: &Song, more: Extra) -> Value {
    let (progress_ms, finished) = pages::stopped(state.progress(&song.uri));
    let (mac, account) = state.file_places(&song.uri);
    record([
        ("id", text(id)),
        ("position", number(position as f64)),
        ("loaded", true.into()),
        ("uri", text(&song.uri)),
        ("name", text(&song.name)),
        ("artists", text(&song.artists)),
        ("artist_uri", maybe(song.artist_uri.as_deref())),
        ("by", by(song)),
        ("album", maybe(song.album.as_deref())),
        ("album_uri", maybe(song.album_uri.as_deref())),
        ("image", maybe(song.image.as_deref())),
        ("duration_ms", number(song.duration_ms)),
        ("added", maybe(more.added.as_deref())),
        ("explicit", song.explicit.into()),
        ("playable", song.playable.into()),
        ("liked", state.is_liked(&song.uri).into()),
        ("plays", count(more.plays)),
        ("disc", more.disc.map_or(Value::Nil, number)),
        ("at", time(more.at)),
        ("progress_ms", progress_ms),
        ("finished", finished),
        ("hidden", flag(more.hidden)),
        ("mac", flag(mac)),
        ("account", flag(account)),
        (
            "added_by",
            more.added_by.map_or(Value::Nil, |(name, image)| {
                record([("name", text(&name)), ("image", maybe(image.as_deref()))])
            }),
        ),
    ])
}

fn count(count: Option<u64>) -> Value {
    count.map_or(Value::Nil, |count| number(count as f64))
}

/// The question before a playlist gets a song it already has.
pub fn duplicate(state: &State) -> Value {
    state.duplicate().map_or(Value::Nil, |question| {
        record([
            ("uri", text(&question.uri)),
            ("name", text(&question.name)),
            ("have", number(question.have.len() as f64)),
            ("total", number(question.total as f64)),
            ("songs", list(question.songs.iter().map(|name| text(name)))),
        ])
    })
}

/// Which playlists have the songs that are about to be added.
pub fn holding(state: &State) -> Value {
    state.holding().map_or(Value::Nil, |holding| {
        let counts = holding.into_iter();
        Value::record(counts.map(|(uri, count)| (uri, number(count as f64))))
    })
}

/// The new cover of a playlist before it is sent.
pub fn cover(state: &State) -> Value {
    state.cover().map_or(Value::Nil, |draft| {
        record([
            ("uri", text(&draft.uri)),
            ("status", text(draft.status())),
            ("image", maybe(draft.image())),
            ("error", maybe(draft.error.as_deref())),
        ])
    })
}

/// The rows to write again.
pub enum RowsOut {
    All(Value),
    Some(Vec<Value>),
}

pub fn rows(state: &State, which: &Rows, now: jiff::Timestamp) -> RowsOut {
    let Some(page) = &state.page else {
        return RowsOut::All(list(std::iter::empty()));
    };
    match which {
        Rows::Same => RowsOut::Some(Vec::new()),
        Rows::All => RowsOut::All(list(
            page.view()
                .into_iter()
                .map(|position| row(state, page, position, now)),
        )),
        // A row the filter hides has no place in the list to be written to.
        Rows::Some(positions) => RowsOut::Some(
            positions
                .iter()
                .copied()
                .filter(|&position| page.shows(position))
                .map(|position| row(state, page, position, now))
                .collect(),
        ),
    }
}

pub fn player(state: &State) -> Value {
    let player = &state.player;
    let coming = state.dj_coming();
    let Some(song) = player.song.as_ref().or(coming.as_ref()) else {
        return Value::Nil;
    };
    let row = state
        .playing_row()
        .and_then(|at| Some(state.page.as_ref()?.row_id(at)));
    record([
        ("uri", text(&song.uri)),
        ("row", maybe(row.as_deref())),
        ("context", maybe(player.context.as_deref())),
        ("name", text(&song.name)),
        ("artists", text(&song.artists)),
        ("artist_uri", maybe(song.artist_uri.as_deref())),
        ("by", by(song)),
        ("album", maybe(song.album.as_deref())),
        ("album_uri", maybe(song.album_uri.as_deref())),
        ("image", maybe(song.image.as_deref())),
        ("large_image", maybe(song.large_image.as_deref())),
        ("color", maybe(state.color(song.large_image.as_deref()))),
        ("duration_ms", number(song.duration_ms)),
        ("playing", player.playing.into()),
        ("episode", (uri_kind(&song.uri) == Some("episode")).into()),
        ("explicit", flag(song.explicit)),
        ("waiting", player.waiting.into()),
        ("shuffling", text(state.shuffling().name())),
        ("smart", state.can_be_smart().into()),
        (
            "repeat",
            text(match player.repeats() {
                RepeatMode::Off => "off",
                RepeatMode::Context => "all",
                RepeatMode::Track => "one",
            }),
        ),
        ("liked", state.is_liked(&song.uri).into()),
        ("volume", number(player.volume)),
        ("device", maybe(state.other_device())),
        ("is_dj", flag(player.is_dj())),
        ("dj_asked", flag(player.dj_asked())),
        // Empty while it speaks and its words are not known.
        ("dj", player.dj().map_or(Value::Nil, text)),
    ])
}

pub fn position(state: &State, stamp: u64, now: Instant) -> Value {
    record([
        ("ms", number(state.player.position_ms(now))),
        ("stamp", number(stamp as f64)),
        ("running", state.player.running().into()),
        ("rate", number(state.player.rate())),
    ])
}

fn next_song(state: &State, next: &Queued) -> Value {
    let song = &next.song;
    record([
        ("id", text(&format!("q{}", next.id))),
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
        ("queued", next.added.into()),
    ])
}

pub fn queue(state: &State) -> Value {
    list(state.player.queue.iter().map(|next| next_song(state, next)))
}

pub fn notice(state: &State) -> Value {
    let Some(notice) = &state.notice else {
        return Value::Nil;
    };
    record([
        ("id", text(&notice.id.to_string())),
        ("text", text(&notice.text)),
        ("tone", text(if notice.error { "error" } else { "info" })),
    ])
}

fn card(state: &State, card: &Card) -> Value {
    let (progress_ms, finished) = pages::progress(state, card);
    record([
        ("id", text(&pages::card_id(card))),
        ("uri", maybe(Some(&card.uri))),
        ("kind", text(card.kind.name())),
        ("title", text(&card.title)),
        ("subtitle", maybe(card.subtitle.as_deref())),
        (
            "image",
            maybe(state.cover_over(&card.uri).or(card.image.as_deref())),
        ),
        ("round", card.round().into()),
        (
            "saved",
            state.in_library(&card.uri).map_or(Value::Nil, Value::from),
        ),
        ("added", time(card.added)),
        ("played", time(state.played(&card.uri))),
        ("color", maybe(card.more.color.as_deref())),
        ("url", maybe(card.more.url.as_deref())),
        ("detail", maybe(card.more.detail.as_deref())),
        ("at", time(card.more.at)),
        ("duration_ms", count(card.more.duration_ms)),
        ("progress_ms", progress_ms),
        ("finished", finished),
        ("seek_to", count(card.more.seek_to)),
        (
            "fresh",
            if card.more.fresh {
                true.into()
            } else {
                Value::Nil
            },
        ),
    ])
}

fn cards<'a>(state: &State, cards: impl IntoIterator<Item = &'a Card>) -> Value {
    list(cards.into_iter().map(|item| card(state, item)))
}

fn shelves<'a>(state: &State, shelves: impl IntoIterator<Item = &'a Shelf>) -> Value {
    list(shelves.into_iter().map(|shelf| {
        record([
            ("id", text(&shelf.id)),
            ("title", text(&shelf.title)),
            ("items", cards(state, &shelf.items)),
            ("more", maybe(shelf.more.as_deref())),
        ])
    }))
}

pub fn library(state: &State) -> Value {
    let known = |list: Option<&[Card]>| list.map_or(Value::Nil, |list| cards(state, list));
    let lists = &state.lists;
    let failed: Vec<(&'static str, Value)> = [
        ("playlists", state.playlists_failed()),
        ("albums", lists.albums.failed),
        ("artists", lists.artists.failed),
        ("shows", lists.shows.failed),
    ]
    .into_iter()
    .filter(|(_, failed)| *failed)
    .map(|(name, _)| (name, true.into()))
    .collect();
    record([
        ("playlists", known(state.playlist_cards().as_deref())),
        ("albums", known(lists.albums.cards.as_deref())),
        ("artists", known(lists.artists.cards.as_deref())),
        ("shows", known(lists.shows.cards.as_deref())),
        (
            "failed",
            if failed.is_empty() {
                Value::Nil
            } else {
                record(failed)
            },
        ),
    ])
}

pub fn nav(state: &State) -> Value {
    record([
        ("back", state.nav.can_go_back().into()),
        ("forward", state.nav.can_go_forward().into()),
        ("uri", text(&state.nav.uri)),
    ])
}

pub fn home(state: &State) -> Value {
    let home = &state.home;
    if !home.is_shown() {
        return Value::Nil;
    }
    record([
        ("greeting", text(&greeting(Locale::English))),
        ("recent", cards(state, home.shown_recent())),
        ("shelves", shelves(state, home.shown_shelves())),
        ("filter", text(home.filter())),
        (
            "filters",
            list(FILTERS.iter().map(|(id, label)| pages::option(id, label))),
        ),
        ("loading", home.is_loading().into()),
        (
            "error",
            maybe(home.error.as_deref().filter(|_| {
                !home.is_loading() && home.shelves.is_empty() && home.recent.is_empty()
            })),
        ),
    ])
}

pub fn search(state: &State) -> Value {
    let search = &state.search;
    if search.text.trim().is_empty() {
        return Value::Nil;
    }
    let songs = search.songs.iter().enumerate().map(|(at, song)| {
        let id = format!("s{at}");
        song_row(state, &id, at, song, Extra::default())
    });
    record([
        ("text", text(&search.text)),
        ("loading", search.loading.into()),
        ("error", maybe(search.error.as_deref())),
        (
            "top",
            search
                .top
                .as_ref()
                .map_or(Value::Nil, |top| card(state, top)),
        ),
        ("songs", list(songs)),
        ("artists", cards(state, &search.artists)),
        ("albums", cards(state, &search.albums)),
        ("playlists", cards(state, &search.playlists)),
        ("shows", cards(state, &search.shows)),
        ("episodes", cards(state, &search.episodes)),
        (
            "rest",
            record(KINDS.map(|(name, _)| (name, search.goes_on(name).into()))),
        ),
        ("more", maybe(search.more)),
    ])
}

pub fn artist(state: &State) -> Value {
    let Some(page) = state.page.as_ref().filter(|page| page.kind == Kind::Artist) else {
        return Value::Nil;
    };
    record([
        ("uri", text(&page.uri)),
        ("following", page.saved.map_or(Value::Nil, Value::from)),
        ("listeners", count(page.listeners)),
        ("releases", shelves(state, &page.releases)),
        ("related", cards(state, &page.related)),
    ])
}

pub fn lyrics(state: &State) -> Value {
    let lyrics = &state.lyrics;
    if lyrics.uri.is_empty() {
        return Value::Nil;
    }
    let words = lyrics.words.as_ref();
    let translation = state.translation();
    let lines = words.iter().flat_map(|words| &words.lines);
    let lines = lines.enumerate().map(|(at, line)| {
        let translated = translation.and_then(|other| other.lines.get(at));
        record([
            ("ms", count(line.at_ms.map(u64::from))),
            ("text", text(&line.text)),
            (
                "translation",
                translated
                    .filter(|other| !other.is_empty())
                    .map_or(Value::Nil, |other| text(other)),
            ),
        ])
    });
    let languages = lyrics.translations.iter().map(|other| {
        record([
            ("id", text(&other.language)),
            ("label", text(&language_name(&other.language))),
        ])
    });
    record([
        ("uri", text(&lyrics.uri)),
        (
            "status",
            text(match words {
                _ if lyrics.loading => "loading",
                Some(_) => "ready",
                None if lyrics.failed => "failed",
                None => "none",
            }),
        ),
        ("synced", words.is_some_and(|words| words.synced).into()),
        ("lines", list(lines)),
        ("languages", list(languages)),
        (
            "language",
            translation.map_or(Value::Nil, |other| text(&other.language)),
        ),
    ])
}

pub fn devices(state: &State) -> Value {
    list(state.device_rows().iter().map(|device| {
        record([
            ("id", text(&device.id)),
            ("name", text(&device.name)),
            ("kind", text(device.kind)),
            ("active", device.active.into()),
            ("here", device.here.into()),
            ("volume", device.volume.map_or(Value::Nil, number)),
        ])
    }))
}

pub fn friends(state: &State) -> Value {
    let Some(friends) = &state.friends.list else {
        return Value::Nil;
    };
    list(friends.iter().map(|friend| {
        record([
            ("id", text(&friend.user_uri)),
            ("name", text(&friend.user_name)),
            ("image", maybe(friend.image_url.as_deref())),
            ("song", text(&friend.track_name)),
            ("artists", text(&friend.artist_name)),
            ("uri", text(&friend.track_uri)),
            ("playing", friend.playing.into()),
            ("context", maybe(friend.context_uri.as_deref())),
            ("context_name", maybe(friend.context_name.as_deref())),
            ("at", number(friend.timestamp_ms as f64)),
        ])
    }))
}
