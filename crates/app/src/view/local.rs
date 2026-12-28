//! The value of `docs/bridge/local.md`.

use super::*;
use crate::state::account::{FilesView, ImportView, PeopleView, PickedView};

pub fn value(state: &State) -> Value {
    let view: FilesView = state.files();
    record([
        ("folder", maybe(view.folder)),
        ("reading", view.reading.into()),
        ("here", view.here.into()),
        ("files", number(view.files as f64)),
        ("imported", number(view.imported as f64)),
        ("skipped", number(view.skipped as f64)),
        ("only", text(view.only.name())),
        (
            "hours",
            view.hours.map_or(Value::Nil, |(used, total)| {
                record([
                    ("used", number(used as f64)),
                    ("total", number(total as f64)),
                ])
            }),
        ),
        ("refused", maybe(view.refused)),
        ("importing", list(view.importing.iter().map(import))),
        ("picked", view.picked.as_ref().map_or(Value::Nil, picked)),
        ("people", view.people.as_ref().map_or(Value::Nil, people)),
    ])
}

fn import(import: &ImportView) -> Value {
    record([
        ("id", text(&import.id.to_string())),
        ("title", text(import.title)),
        ("status", text(import.status)),
        ("share", number(import.share)),
        ("error", maybe(import.error)),
        ("again", flag(import.again)),
    ])
}

fn picked(picked: &PickedView) -> Value {
    let files = picked.files.iter().map(|(id, file)| {
        record([
            ("id", text(&id.to_string())),
            ("title", text(&file.title)),
            (
                "artists",
                maybe(Some(file.artists.as_str()).filter(|artists| !artists.is_empty())),
            ),
            ("image", maybe(file.image.as_deref())),
            ("duration_ms", number(file.duration_ms as f64)),
        ])
    });
    record([
        ("reading", picked.reading.into()),
        ("files", list(files)),
        ("left_out", maybe(picked.left_out.as_deref())),
        ("left_ms", number(picked.left_ms as f64)),
    ])
}

fn people(people: &PeopleView) -> Value {
    let items = people.items.iter().map(|person| {
        record([
            ("id", text(&person.id)),
            ("name", text(&person.name)),
            ("image", maybe(person.image.as_deref())),
            ("pending", person.pending.into()),
        ])
    });
    record([
        ("uri", text(people.uri)),
        ("name", text(people.name)),
        ("loading", people.loading.into()),
        ("error", maybe(people.error)),
        ("most", people.most.map_or(Value::Nil, number)),
        ("items", list(items)),
    ])
}
