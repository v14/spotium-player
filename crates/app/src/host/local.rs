//! The actions of `docs/bridge/local.md`.

use super::*;
use crate::state::account::Wanted;

type Act = fn(&mut State, Value, Instant);

pub(super) const ACTIONS: &[(&str, Act)] = &[
    ("local_refresh", |state, _, now| state.local_refresh(now)),
    ("local_only", |state, arg, _| {
        state.local_only(&string(&arg, "only"));
    }),
    ("local_pick", |state, arg, _| {
        state.local_pick(&strings(&arg, "paths"));
    }),
    ("local_pick_close", |state, _, _| state.local_pick_close()),
    ("local_import", |state, arg, now| {
        state.local_import(&wanted(&arg), now);
    }),
    ("local_stop", |state, arg, now| {
        state.local_stop(&string(&arg, "id"), now);
    }),
    ("local_again", |state, arg, now| {
        state.local_again(&string(&arg, "id"), now);
    }),
    ("local_forget", |state, arg, _| {
        state.local_forget(&string(&arg, "id"));
    }),
    ("local_remove", |state, arg, _| {
        state.local_remove(&string(&arg, "uri"));
    }),
    ("local_share", |state, arg, now| {
        state.local_share(&string(&arg, "uri"), now);
    }),
    ("local_people", |state, arg, _| {
        state.local_people(said(&arg, "uri").as_deref());
    }),
    ("local_take_back", |state, arg, _| {
        state.local_take_back(&string(&arg, "uri"), &string(&arg, "id"));
    }),
];

fn wanted(arg: &Value) -> Vec<Wanted> {
    let Some(Value::List(files)) = arg.field("files") else {
        return Vec::new();
    };
    files
        .iter()
        .map(|file| Wanted {
            id: string(file, "id"),
            title: string(file, "title"),
            description: string(file, "description"),
            explicit: on(file, "explicit"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contract_names_every_action() {
        let contract = include_str!("../../../../docs/bridge/local.md");
        let (_, part) = contract.split_once("\n## Actions\n").unwrap();
        let part = part.split("\n## ").next().unwrap();
        let named: Vec<&str> = part
            .lines()
            .filter(|line| line.starts_with("| `"))
            .map(|row| row.split('|').nth(1).unwrap().trim().trim_matches('`'))
            .collect();
        let actions = ACTIONS.iter().map(|(name, _)| *name);
        let all: Vec<&str> = std::iter::once("local_files").chain(actions).collect();
        assert_eq!(named, all);
    }
}
