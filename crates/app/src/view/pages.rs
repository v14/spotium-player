//! The values of `docs/bridge/pages.md`.

use spotium_engine::places::{Place, Style};

use super::*;
use crate::card::millis;
use crate::state::about::short;
use crate::state::episodes::{Progress, Status, Words};
use crate::state::places::{Choice, Open, Part};

/// Unique in its list, for a card that has no address too.
pub(super) fn card_id(card: &Card) -> String {
    let more = &card.more;
    if !card.uri.is_empty() {
        return card.uri.clone();
    }
    match (&more.url, more.seek_to) {
        (Some(url), _) => url.clone(),
        (None, Some(ms)) => format!("{ms}:{}", card.title),
        (None, None) => format!(
            "{}:{}",
            card.title,
            card.subtitle.as_deref().unwrap_or_default()
        ),
    }
}

pub(super) fn option(id: &str, label: &str) -> Value {
    record([("id", text(id)), ("label", text(label))])
}

/// Where an episode was left, and whether it is finished.
pub(super) fn stopped(progress: Option<Progress>) -> (Value, Value) {
    let Some((ms, finished)) = progress else {
        return (Value::Nil, Value::Nil);
    };
    let ms = (ms > 0 && !finished).then_some(u64::from(ms));
    (count(ms), finished.into())
}

pub(super) fn progress(state: &State, card: &Card) -> (Value, Value) {
    let more = &card.more;
    let read = || {
        let finished = more.finished?;
        Some((more.progress_ms.unwrap_or_default() as u32, finished))
    };
    stopped(state.progress(&card.uri).or_else(read))
}

fn choice(place: &Open, choice: &Choice) -> Value {
    let options = choice.options.iter().map(|(id, label)| option(id, label));
    record([
        ("id", text(choice.id)),
        ("label", maybe(choice.label)),
        ("options", list(options)),
        ("selected", text(place.chosen(choice))),
    ])
}

fn section(state: &State, part: &Part) -> Value {
    let rows = part.songs.iter().enumerate().map(|(at, song)| {
        let id = format!("{}:{at}", part.id);
        let more = Extra {
            at: millis(song.added_at.as_deref()),
            plays: part.plays.get(at).copied(),
            ..Extra::default()
        };
        song_row(state, &id, at, song, more)
    });
    record([
        ("id", text(&part.id)),
        ("title", maybe(part.title.as_deref())),
        (
            "style",
            text(match part.style {
                Style::Shelf => "shelf",
                Style::Grid => "grid",
                Style::Tiles => "tiles",
                Style::List => "list",
                Style::Songs => "songs",
            }),
        ),
        ("items", cards(state, &part.items)),
        (
            "rows",
            if part.style == Style::Songs {
                list(rows)
            } else {
                Value::Nil
            },
        ),
        ("more", maybe(part.more.as_deref())),
        ("rest", part.next.is_some().into()),
        ("loading", part.loading.into()),
    ])
}

pub(super) fn sections(state: &State, parts: &[Part]) -> Value {
    list(parts.iter().map(|part| section(state, part)))
}

pub fn place(state: &State) -> Value {
    let Some(place) = &state.pages.places.open else {
        return Value::Nil;
    };
    let head = &place.head;
    let color = head.color.as_deref();
    let facts = head
        .facts
        .iter()
        .map(|(label, value)| record([("label", text(label)), ("value", text(value))]));
    let links = head.links.iter().filter_map(|link| {
        let url = link.url.as_deref()?;
        Some(record([
            ("title", text(&link.title)),
            ("subtitle", maybe(link.subtitle.as_deref())),
            ("url", text(url)),
        ]))
    });
    let playable = place.is_list();
    record([
        ("uri", text(&place.uri)),
        ("kind", text(place.address.kind())),
        ("title", text(head.title.as_deref().unwrap_or_default())),
        ("subtitle", maybe(head.subtitle.as_deref())),
        ("image", maybe(head.image.as_deref())),
        ("round", place.is_round().into()),
        (
            "color",
            maybe(color.or_else(|| state.color(head.image.as_deref()))),
        ),
        ("text", maybe(head.text.as_deref())),
        ("facts", list(facts)),
        ("links", list(links)),
        (
            "pictures",
            list(head.pictures.iter().map(|picture| text(picture))),
        ),
        (
            "choices",
            list(place.choices().iter().map(|known| choice(place, known))),
        ),
        ("sections", sections(state, &place.parts)),
        ("loading", place.loading.into()),
        ("error", maybe(place.error.as_deref())),
        ("empty", maybe(place.empty())),
        ("playable", playable.into()),
        ("saveable", playable.into()),
    ])
}

/// The end of the open page.
pub fn more(state: &State) -> Value {
    let page = state.page.as_ref();
    let Some(under) = page.and_then(|page| state.pages.under.of(&page.uri)) else {
        return Value::Nil;
    };
    record([
        ("uri", text(&under.uri)),
        ("sections", sections(state, &under.parts)),
        ("loading", under.loading.into()),
    ])
}

pub fn chapters(state: &State) -> Value {
    let Some((uri, chapters)) = &state.pages.episodes.chapters else {
        return Value::Nil;
    };
    if chapters.is_empty() {
        return Value::Nil;
    }
    let items = chapters.iter().map(|chapter| {
        record([
            ("ms", count(chapter.more.seek_to)),
            ("title", text(&chapter.title)),
            ("image", maybe(chapter.image.as_deref())),
        ])
    });
    record([("uri", text(uri)), ("items", list(items))])
}

pub fn transcript(state: &State) -> Value {
    words(state.pages.episodes.words.as_ref())
}

pub fn spoken(state: &State) -> Value {
    words(state.pages.episodes.spoken.as_ref())
}

/// The song that plays, for the Now Playing panel.
pub fn about(state: &State) -> Value {
    let about = &state.pages.about;
    if about.credits.uri.is_empty() && about.artist.uri.is_empty() {
        return Value::Nil;
    }
    let fact = |place: &Place, label: &str| {
        let mut facts = place.facts.iter();
        let found = facts.find(|(known, _)| known == label);
        maybe(found.map(|(_, value)| value.as_str()))
    };
    let artist = about.artist.place.as_ref().map(|place| {
        record([
            ("uri", text(&about.artist.uri)),
            ("name", maybe(place.title.as_deref())),
            ("image", maybe(place.image.as_deref())),
            (
                "text",
                maybe(place.text.as_deref().and_then(short).as_deref()),
            ),
            ("listeners", fact(place, "Monthly listeners")),
        ])
    });
    let credits = about.credits.place.as_ref();
    let sections = credits.iter().flat_map(|place| &place.sections);
    let sections = sections.map(|section| {
        let people = section.items.iter().map(|person| {
            record([
                ("name", text(&person.title)),
                ("roles", maybe(person.subtitle.as_deref())),
                (
                    "uri",
                    maybe(Some(person.uri.as_str()).filter(|uri| !uri.is_empty())),
                ),
            ])
        });
        record([
            ("title", maybe(section.title.as_deref())),
            ("people", list(people)),
        ])
    });
    record([
        ("uri", text(&about.credits.uri)),
        (
            "loading",
            (about.credits.loading() || about.artist.loading()).into(),
        ),
        ("artist", artist.unwrap_or(Value::Nil)),
        ("credits", list(sections)),
        (
            "source",
            credits.map_or(Value::Nil, |place| fact(place, "Source")),
        ),
    ])
}

fn words(words: Option<&Words>) -> Value {
    let Some(words) = words else {
        return Value::Nil;
    };
    let lines = words.read.lines.iter().map(|line| {
        record([
            ("ms", count(line.ms)),
            ("text", text(&line.text)),
            ("heading", line.heading.into()),
        ])
    });
    record([
        ("uri", text(&words.uri)),
        (
            "status",
            text(match words.status {
                Status::Loading => "loading",
                Status::Ready => "ready",
                Status::None => "none",
            }),
        ),
        ("language", maybe(words.read.language.as_deref())),
        ("lines", list(lines)),
    ])
}

pub fn searches(state: &State) -> Value {
    let kept = &state.pages.kept.searches;
    let found: Vec<Card> = kept.iter().filter_map(Card::found).collect();
    cards(state, &found)
}

/// The towns that match, for picking where concerts are looked for.
pub fn towns(state: &State) -> Value {
    let towns = &state.pages.towns;
    let town = state.pages.kept.town.as_ref();
    let items = towns
        .items
        .iter()
        .map(|(id, name)| record([("id", text(id)), ("name", text(name))]));
    record([
        ("text", text(&towns.text)),
        ("loading", towns.loading.into()),
        ("selected", maybe(town.map(|(_, name)| name.as_str()))),
        ("items", list(items)),
    ])
}

/// What is in the open playlist twice, and what can no longer be played.
pub fn check(state: &State) -> Value {
    let Some(page) = state.checked() else {
        return Value::Nil;
    };
    let now = jiff::Timestamp::now();
    let rows = |found: Vec<usize>| list(found.into_iter().map(|at| row(state, page, at, now)));
    record([
        ("uri", text(&page.uri)),
        ("loading", (page.error.is_none() && !page.whole()).into()),
        ("read", number(page.read() as f64)),
        ("total", number(page.total() as f64)),
        ("twice", rows(page.twice())),
        ("missing", rows(page.missing())),
    ])
}
