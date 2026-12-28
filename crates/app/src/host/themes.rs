//! The keys and actions of `docs/bridge/themes.md`, the worker that has the
//! files, and the window, which the Mac draws light or dark around it.

use serde::Serialize;
use zgx::theme::Appearance;

use super::*;
use crate::themes::Themes;

type Act = fn(&mut State, Value, Instant);
/// `None` is as the Mac is.
pub type Wear = Box<dyn Fn(Option<Appearance>)>;

fn value(of: &impl Serialize) -> Value {
    let text = serde_json::to_string(of).ok();
    let value = text.and_then(|text| Value::from_json(&text));
    value.unwrap_or(Value::Nil)
}

fn json(arg: &Value) -> serde_json::Value {
    serde_json::from_str(&arg.to_json()).unwrap_or_default()
}

pub(super) struct ThemeKeys {
    look: Shared,
    themes: Shared,
    fonts: Shared,
}

impl ThemeKeys {
    pub(super) fn new(host: &ScriptHost, state: &State) -> Self {
        host.shared("version", Value::Str(env!("CARGO_PKG_VERSION").into()));
        Self {
            look: host.shared("look", value(&state.settings.look)),
            themes: host.shared("themes", value(&state.themes)),
            fonts: host.shared("fonts", Value::Nil),
        }
    }

    pub(super) fn values(&self, state: &State, dirty: &Dirty) -> Vec<(Shared, Value)> {
        let mut values = Vec::new();
        // A theme before it is worn, so there is no frame without it.
        if dirty.themes {
            values.push((self.themes.clone(), value(&state.themes)));
        }
        if dirty.look {
            values.push((self.look.clone(), value(&state.settings.look)));
        }
        if dirty.fonts {
            values.push((self.fonts.clone(), value(&state.themes.fonts)));
        }
        values
    }
}

pub(super) struct Dress {
    pub(super) themes: Themes,
    wear: Wear,
    /// What `wear` was told last.
    worn: Cell<Option<Appearance>>,
}

impl Dress {
    pub(super) fn new(wear: Wear, themes: Themes) -> Self {
        Self {
            themes,
            wear,
            worn: Cell::new(None),
        }
    }

    /// After a change of the state.
    pub(super) fn show(&self, state: &State) {
        let wanted = match state.settings.look.follow.as_str() {
            "light" => Some(Appearance::Light),
            "dark" => Some(Appearance::Dark),
            _ => None,
        };
        if self.worn.replace(wanted) != wanted {
            (self.wear)(wanted);
        }
    }
}

pub(super) const ACTIONS: &[(&str, Act)] = &[
    ("look", |state, arg, now| state.look(&json(&arg), now)),
    ("themes_shown", |state, arg, _| {
        state.themes_shown(on(&arg, "on"));
    }),
    ("themes_folder", |state, _, _| state.themes_folder()),
    ("theme_save", |state, arg, now| {
        state.theme_save(&json(&arg), now);
    }),
    ("theme_rename", |state, arg, _| {
        state.theme_rename(&string(&arg, "id"), &string(&arg, "name"));
    }),
    ("theme_remove", |state, arg, now| {
        state.theme_remove(&string(&arg, "id"), now);
    }),
    ("theme_import", |state, arg, _| {
        state.theme_import(strings(&arg, "paths"));
    }),
    ("theme_import_seen", |state, _, _| state.theme_import_seen()),
    ("fonts_wanted", |state, _, _| state.fonts_wanted()),
];
