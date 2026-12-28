//! What the interface is given about the settings, the sleep timer, albums to
//! come and the rest of `docs/bridge/sound.md`.

use std::time::Instant;

use spotium_engine::api::models::pick_image;
use spotium_engine::eq;
use spotium_engine::settings::ProxyMode;
use zgx_script::Value;

use crate::bars::STEPS;
use crate::state::State;
use crate::state::options::{self, SHORTCUTS};
use crate::view::{list, maybe, number, record, text};

pub fn settings(state: &State) -> Value {
    let settings = &state.settings;
    let options = &state.options;
    let shortcuts = SHORTCUTS.iter().map(|(id, label)| {
        record([
            ("id", text(id)),
            ("label", text(label)),
            (
                "keys",
                maybe(settings.shortcuts.get(*id).map(String::as_str)),
            ),
            (
                "problem",
                maybe(options.problems.get(*id).map(String::as_str)),
            ),
        ])
    });
    let outputs = options.outputs.as_ref().map(|outputs| {
        list(
            outputs
                .iter()
                .map(|output| record([("id", text(&output.id)), ("name", text(&output.name))])),
        )
    });
    let used = options.cache_used.map(|bytes| number(bytes as f64));
    record([
        ("quality", text(options::quality_name(settings.bitrate))),
        ("normalise", settings.normalisation.into()),
        ("crossfade", number(settings.crossfade)),
        ("mix", settings.mix.into()),
        ("mono", settings.mono.into()),
        ("balance", number(settings.balance)),
        ("sing_along", options.sound.sing_along().into()),
        ("speed", number(settings.speed)),
        ("equalizer", equalizer(state)),
        (
            "output",
            text(settings.audio_device.as_deref().unwrap_or("")),
        ),
        ("outputs", outputs.unwrap_or(Value::Nil)),
        ("autoplay", settings.autoplay.into()),
        ("fewer_repeats", settings.fewer_repeats.into()),
        ("cache", settings.audio_cache.into()),
        ("cache_limit_mb", number(settings.audio_cache_mb as f64)),
        ("cache_used", used.unwrap_or(Value::Nil)),
        ("cache_clearing", options.clearing.into()),
        ("local_files", maybe(settings.local_files_folder.as_deref())),
        ("start_with_mac", options.start_with_mac.into()),
        ("menu_bar", settings.menu_bar.into()),
        ("notify", settings.notify.into()),
        ("spotify_links", options.spotify_links.into()),
        ("shortcuts", list(shortcuts)),
        ("proxy", proxy(state)),
    ])
}

fn equalizer(state: &State) -> Value {
    let settings = &state.settings;
    let bands = eq::BANDS
        .iter()
        .zip(&settings.eq_bands_db)
        .map(|(hz, db)| record([("hz", number(*hz)), ("db", number(*db))]));
    let own = || settings.eq_presets.keys().map(|name| text(name));
    let built_in = eq::PRESETS.iter().map(|preset| text(preset.name));
    record([
        ("on", settings.eq_on.into()),
        ("preamp", number(settings.eq_preamp_db)),
        ("bands", list(bands)),
        ("preset", maybe(options::preset(settings))),
        ("presets", list(own().chain(built_in))),
        ("own", list(own())),
    ])
}

fn proxy(state: &State) -> Value {
    let settings = &state.settings;
    record([
        (
            "mode",
            text(match settings.proxy_mode {
                ProxyMode::Off => "off",
                ProxyMode::System => "system",
                ProxyMode::Http => "http",
                ProxyMode::Socks => "socks",
            }),
        ),
        ("host", text(&settings.proxy_host)),
        ("port", text(&settings.proxy_port)),
        ("username", text(&settings.proxy_username)),
        ("has_password", (!settings.proxy_password.is_empty()).into()),
        ("applying", state.options.proxy_applying().into()),
        ("problem", maybe(state.options.proxy_problem.as_deref())),
    ])
}

pub fn sleep(state: &State, stamp: u64, now: Instant) -> Value {
    let Some(left) = state.sleep_left(now) else {
        return Value::Nil;
    };
    record([
        ("mode", text(if left.at_end { "end" } else { "time" })),
        ("left_ms", number(left.left.as_millis() as f64)),
        ("counting", left.counting.into()),
        ("stamp", number(stamp as f64)),
    ])
}

pub fn spotify_app(state: &State) -> Value {
    let status = state.spotify_app.status();
    record([
        ("installed", state.spotify_app.installed.into()),
        ("on", (status != "off").into()),
        ("status", text(status)),
    ])
}

pub fn upcoming(state: &State) -> Value {
    let Some(open) = &state.upcoming else {
        return Value::Nil;
    };
    let loading = open.album.is_none() && open.problem.is_none();
    let Some(read) = &open.album else {
        return record([
            ("uri", text(&open.uri)),
            ("loading", loading.into()),
            ("problem", maybe(open.problem.as_deref())),
            ("songs", Value::List(Vec::new().into())),
        ]);
    };
    let artists = |artists: &[spotium_engine::api::models::ArtistRef]| {
        let names: Vec<&str> = artists.iter().map(|artist| artist.name.as_str()).collect();
        names.join(", ")
    };
    let songs = read.tracks.iter().map(|track| match track {
        Some(track) => record([
            ("name", maybe(Some(&track.name))),
            ("artists", maybe(Some(&artists(&track.artists)))),
        ]),
        None => record([]),
    });
    let album = &read.album;
    let artist = album
        .artists
        .iter()
        .find_map(|artist| artist.uri.as_deref());
    let release = read.release_unix.map(|at| number(at as f64));
    record([
        ("uri", text(&open.uri)),
        ("loading", false.into()),
        ("name", maybe(Some(&album.name))),
        ("artists", maybe(Some(&artists(&album.artists)))),
        ("artist_uri", maybe(artist)),
        ("image", maybe(pick_image(&album.images, 640))),
        ("release", release.unwrap_or(Value::Nil)),
        ("songs", list(songs)),
        ("saved", read.saved.map_or(Value::Nil, Value::from)),
    ])
}

/// The small bars beside what plays, from 0 to 1.
pub fn beat(steps: [u8; 3]) -> Value {
    list(
        steps
            .iter()
            .map(|step| number(f64::from(*step) / f64::from(STEPS))),
    )
}

/// The visualiser's bars, from 0 to 1.
pub fn bars(bars: &[f32], peaks: &[f32]) -> Value {
    // Finer than a screen shows, and short to write.
    let row = |heights: &[f32]| {
        list(
            heights
                .iter()
                .map(|height| number((height * 500.0).round() / 500.0)),
        )
    };
    record([("bars", row(bars)), ("peaks", row(peaks))])
}
