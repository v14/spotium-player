//! The actions of `docs/bridge/account.md`.

use spotium_engine::account::Set;

use super::*;
use crate::state::account::Move;

type Act = fn(&mut State, Value, Instant);

fn mark(state: &mut State, arg: &Value, set: Set) {
    state.mark(set, &string(arg, "uri"), on(arg, "on"));
}

pub(super) const ACTIONS: &[(&str, Act)] = &[
    ("pin", |state, arg, _| mark(state, &arg, Set::Pins)),
    ("hide_artist", |state, arg, _| {
        mark(state, &arg, Set::HiddenArtists);
    }),
    ("leave_out", |state, arg, _| mark(state, &arg, Set::LeftOut)),
    ("finish", |state, arg, _| mark(state, &arg, Set::Finished)),
    ("folder_new", |state, arg, _| {
        state.folder_new(&string(&arg, "name"), &strings(&arg, "ids"));
    }),
    ("folder_rename", |state, arg, _| {
        state.folder_rename(&string(&arg, "id"), &string(&arg, "name"));
    }),
    ("folder_delete", |state, arg, _| {
        state.folder_delete(&string(&arg, "id"));
    }),
    ("sidebar_move", |state, arg, _| {
        state.sidebar_move(Move {
            row: string(&arg, "id"),
            before: said(&arg, "before"),
            into: said(&arg, "into"),
        });
    }),
    ("suggested_shown", |state, _, _| state.suggested_shown()),
    ("suggested_refresh", |state, _, _| state.suggested_refresh()),
    ("suggested_add", |state, arg, _| {
        state.suggested_add(&string(&arg, "uri"));
    }),
    ("playlist_invite", |state, _, now| {
        state.playlist_invite(now)
    }),
    ("playlist_join", |state, arg, now| {
        state.playlist_join(&string(&arg, "link"), now);
    }),
    ("jam_start", |state, _, _| state.jam_start()),
    ("jam_join", |state, arg, _| {
        state.jam_join(&string(&arg, "link"));
    }),
    ("jam_leave", |state, _, _| state.jam_leave()),
    ("jam_remove", |state, arg, _| {
        state.jam_remove(&string(&arg, "id"));
    }),
    ("jam_queue_only", |state, arg, _| {
        state.jam_queue_only(on(&arg, "on"));
    }),
    ("jam_guest_volume", |state, arg, _| {
        state.jam_guest_volume(on(&arg, "on"));
    }),
    ("jam_copy", |state, _, _| state.jam_copy()),
    ("blend_invite", |state, _, _| state.blend_invite()),
    ("blend_copy", |state, _, _| state.blend_copy()),
    ("blend_look", |state, arg, _| {
        state.blend_look(&string(&arg, "link"));
    }),
    ("blend_join", |state, _, _| state.blend_join()),
    ("rate", |state, arg, _| state.rate(number(&arg, "stars"))),
    ("comments_shown", |state, arg, _| {
        state.comments_shown(said(&arg, "uri").as_deref());
    }),
    ("comments_more", |state, _, _| state.comments_more()),
    ("comment_replies", |state, arg, _| {
        state.comment_replies(&string(&arg, "id"));
    }),
    ("comment_add", |state, arg, _| {
        state.comment_add(&string(&arg, "text"), said(&arg, "to").as_deref());
    }),
    ("comment_delete", |state, arg, _| {
        state.comment_delete(&string(&arg, "id"));
    }),
    ("prompted_shown", |state, _, _| state.prompted_shown()),
    ("prompted_make", |state, arg, _| {
        state.prompted_make(&string(&arg, "text"), said(&arg, "every").as_deref());
    }),
    ("prompted_edit", |state, arg, _| {
        state.prompted_edit(&string(&arg, "text"));
    }),
    ("prompted_refresh", |state, _, _| state.prompted_refresh()),
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The names in the first column of the contract's table under a heading.
    fn named(heading: &str) -> Vec<&'static str> {
        let contract = include_str!("../../../../docs/bridge/account.md");
        let (_, part) = contract.split_once(heading).unwrap();
        let part = part.split("\n## ").next().unwrap();
        let rows = part.lines().filter(|line| line.starts_with("| `"));
        rows.flat_map(|row| row.split('|').nth(1).unwrap().split(','))
            .map(|name| name.trim().trim_matches('`'))
            .collect()
    }

    #[test]
    fn the_contract_names_every_key_and_action() {
        let keys = Key::ALL.map(Key::name);
        assert_eq!(named("\n## Shared state\n"), keys);
        let actions: Vec<&str> = ACTIONS.iter().map(|(name, _)| *name).collect();
        assert_eq!(named("\n## Actions\n"), actions);
    }
}
