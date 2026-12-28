//! The keys and the actions of `docs/bridge/pages.md`.

use std::time::Instant;

use zgx_script::{ScriptHost, Shared, Value};

use super::{on, said, string};
use crate::state::{Dirty, Rows, State};
use crate::view::pages as view;

pub(super) struct PageKeys {
    place: Shared,
    searches: Shared,
    more: Shared,
    chapters: Shared,
    transcript: Shared,
    spoken: Shared,
    about: Shared,
    towns: Shared,
    check: Shared,
}

impl PageKeys {
    pub fn new(host: &ScriptHost) -> Self {
        Self {
            place: host.shared("place", Value::Nil),
            searches: host.shared("searches", Value::List(Vec::new().into())),
            more: host.shared("more", Value::Nil),
            chapters: host.shared("chapters", Value::Nil),
            transcript: host.shared("transcript", Value::Nil),
            spoken: host.shared("spoken", Value::Nil),
            about: host.shared("about", Value::Nil),
            towns: host.shared("towns", Value::Nil),
            check: host.shared("check", Value::Nil),
        }
    }

    /// What has to be written, made while the state is there to read.
    pub fn values(&self, state: &State, dirty: &Dirty) -> Vec<(&Shared, Value)> {
        let marks = &dirty.pages;
        let mut values = Vec::new();
        let mut write = |key, marked: bool, make: fn(&State) -> Value| {
            if marked {
                values.push((key, make(state)));
            }
        };
        write(&self.place, marks.place, view::place);
        write(&self.searches, marks.searches, view::searches);
        write(&self.more, marks.more, view::more);
        write(&self.chapters, marks.chapters, view::chapters);
        write(&self.transcript, marks.transcript, view::transcript);
        write(&self.spoken, marks.spoken, view::spoken);
        write(&self.about, marks.about, view::about);
        write(&self.towns, marks.towns, view::towns);
        // What is found follows the playlist while it is read and edited.
        let changed = dirty.page || !matches!(dirty.rows, Rows::Same);
        let check = marks.check || (state.checks() && changed);
        write(&self.check, check, view::check);
        values
    }
}

type Act = fn(&mut State, Value, Instant);

pub(super) fn answer(on_action: &dyn Fn(&str, Act)) {
    on_action("place_retry", |state, _, now| state.retry_place(now));
    on_action("place_choose", |state, arg, now| {
        state.choose(&string(&arg, "id"), &string(&arg, "option"), now);
    });
    on_action("place_more", |state, arg, _| {
        state.place_more(&string(&arg, "id"));
    });
    on_action("place_play", |state, arg, now| {
        let shuffle = arg.field("shuffle").map(Value::truthy);
        state.play_place(said(&arg, "uri").as_deref(), shuffle, now);
    });
    on_action("more_shown", |state, _, now| state.more_shown(now));
    on_action("episode_play", |state, arg, now| {
        let ms = arg.field("ms").and_then(Value::as_f64);
        state.play_episode(&string(&arg, "uri"), ms.map(|ms| ms as u32), now);
    });
    on_action("unplayed", |state, arg, _| state.unplayed(on(&arg, "on")));
    on_action("transcript_shown", |state, arg, _| {
        state.transcript_shown(said(&arg, "uri"), on(&arg, "on"));
    });
    on_action("now_shown", |state, arg, now| {
        state.now_shown(on(&arg, "on"), now);
    });
    on_action("lyrics_language", |state, arg, _| {
        state.lyrics_language(said(&arg, "id"));
    });
    on_action("towns_search", |state, arg, now| {
        state.towns_search(&string(&arg, "text"), now);
    });
    on_action("town_use", |state, arg, now| {
        state.town_use(&string(&arg, "id"), now);
    });
    on_action("check_shown", |state, arg, _| {
        state.check_shown(on(&arg, "on"));
    });
    on_action("place_save", |state, _, _| state.save_place());
    on_action("open_link", |state, arg, now| {
        state.open_link(&string(&arg, "url"), now);
    });
    on_action("home_filter", |state, arg, _| {
        state.home_filter(&string(&arg, "id"));
    });
    on_action("search_more", |state, arg, _| {
        state.search_more(&string(&arg, "kind"));
    });
    on_action("search_forget", |state, arg, _| {
        state.search_forget(&string(&arg, "uri"));
    });
    on_action("searches_clear", |state, _, _| state.searches_clear());
}

/// Opens a page in the browser, away from the interface's thread.
pub(super) fn browse(url: String) {
    let spawned = std::thread::Builder::new()
        .name("spotium-browse".to_string())
        .spawn(move || {
            if let Err(error) = spotium_engine::opener::open(&url) {
                log::warn!("the browser could not be opened: {error}");
            }
        });
    if let Err(error) = spawned {
        log::warn!("the browser could not be opened: {error}");
    }
}
