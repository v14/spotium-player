//! What the biggest libraries cost, in a release build:
//! `cargo test --release -p spotium cost -- --ignored --nocapture`.
//! All of this happens on the interface's thread.

use std::time::{Duration, Instant};

use spotium_engine::api::models::{Image, Playlist};

use super::tests::connected;
use super::*;
use crate::page::{Artist, Song};

const SONGS: usize = 10_000;
const PLAYLISTS: usize = 1_000;

/// The middle one of several runs.
fn measured(what: &str, mut act: impl FnMut()) -> Duration {
    let mut took: Vec<Duration> = (0..15)
        .map(|_| {
            let from = Instant::now();
            act();
            from.elapsed()
        })
        .collect();
    took.sort();
    let middle = took[took.len() / 2];
    println!("{what}: {:.2} ms", middle.as_secs_f64() * 1000.0);
    middle
}

fn liked(now: Instant) -> State {
    let mut state = connected(now);
    state.open(crate::page::LIKED, now);
    let songs = (0..SONGS)
        .map(|at| {
            // Far from sorted, with names as long as names are, and every
            // third song by two artists.
            let mixed = at * 7919 % SONGS;
            let artist = |name: String| Artist {
                name,
                uri: Some(format!("spotify:artist:{at:022}")),
            };
            let by = if at % 3 == 0 {
                vec![
                    artist(format!("Somebody {}", mixed % 700)),
                    artist("Somebody Else".to_string()),
                ]
            } else {
                Vec::new()
            };
            Song {
                uri: format!("spotify:track:{at:022}"),
                name: format!("A Song With a Name {mixed}"),
                artists: format!("Somebody {}, Somebody Else", mixed % 700),
                album: Some(format!("An Album {}", mixed % 2_000)),
                image: Some(format!("https://i.scdn.co/image/{at:040}")),
                added_at: Some(format!("2024-01-01T00:00:{mixed:05}Z")),
                duration_ms: 200_000 + mixed as u32,
                playable: true,
                by,
                ..Song::default()
            }
        })
        .collect();
    let page = state.page.as_mut().unwrap();
    page.fill_songs(0, SONGS, songs);
    state
}

#[test]
#[ignore = "measures"]
fn the_cost_of_ten_thousand_liked_songs() {
    let now = Instant::now();
    let mut state = liked(now);
    let page = state.page.as_mut().unwrap();
    for (name, sort) in [
        ("title", Sort::Title),
        ("artist", Sort::Artist),
        ("album", Sort::Album),
        ("added", Sort::Added),
        ("duration", Sort::Duration),
    ] {
        page.sort = sort;
        measured(&format!("sort by {name}"), || page.arrange());
    }
    page.sort = Sort::Title;
    page.filter = "name 12".to_string();
    measured("filter and sort", || page.arrange());
    page.filter.clear();
    page.arrange();
    let stamp = jiff::Timestamp::now();
    measured("write every row", || {
        drop(crate::view::rows(&state, &Rows::All, stamp));
    });
    measured("write fifty rows", || {
        let some = Rows::Some((0..50).map(|at| at * 199).collect());
        drop(crate::view::rows(&state, &some, stamp));
    });
    measured("find the playing row", || {
        drop(crate::view::player(&state));
    });
}

#[test]
#[ignore = "measures"]
fn the_cost_of_a_thousand_playlists() {
    let now = Instant::now();
    let mut state = connected(now);
    state.library.playlists = (0..PLAYLISTS)
        .map(|at| Playlist {
            id: format!("{at:022}"),
            uri: format!("spotify:playlist:{at:022}"),
            name: format!("A Playlist {at}"),
            images: vec![Image {
                url: format!("https://i.scdn.co/image/{at:040}"),
                ..Image::default()
            }],
            ..Playlist::default()
        })
        .collect();
    state.library.read = true;
    measured("the sidebar", || drop(crate::view::playlists(&state)));
    measured("the library", || drop(crate::view::library(&state)));
    measured("the playlists that hold songs", || {
        drop(crate::view::holding(&state));
    });
}
