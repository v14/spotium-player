//! `background`, as `docs/bridge/background.md` has it.

use zgx_script::Value;

use super::{maybe, number, record, text};
use crate::state::State;

pub fn background(state: &State) -> Value {
    let background = &state.background;
    let tones = |tones: crate::background::Tones| {
        [("light", number(tones.light)), ("dark", number(tones.dark))]
    };
    let picture = background.picture.as_ref().map(|picture| {
        let src = background.file_of(picture);
        let shown = picture.problem.is_none();
        let mut fields = vec![
            ("id", text(&picture.file)),
            ("src", maybe(src.to_str().filter(|_| shown))),
            ("width", number(picture.width)),
            ("height", number(picture.height)),
            ("problem", maybe(picture.problem.as_deref())),
        ];
        fields.extend(tones(picture.tones));
        record(fields)
    });
    let cover = background.cover.as_ref().map(|cover| {
        let mut fields = vec![("src", text(&cover.url))];
        fields.extend(tones(cover.tones));
        record(fields)
    });
    record([
        ("kind", text(background.kind.name())),
        ("where", text(background.place.name())),
        ("effect", text(background.effect.name())),
        ("dim", number(background.dim)),
        ("blur", number(background.blur)),
        ("x", number(background.x)),
        ("y", number(background.y)),
        ("zoom", number(background.zoom)),
        ("picture", picture.unwrap_or(Value::Nil)),
        ("cover", cover.unwrap_or(Value::Nil)),
        ("keeping", background.is_keeping().into()),
        ("error", maybe(background.error.as_deref())),
    ])
}
