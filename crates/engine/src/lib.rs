//! Spotium's engine: signing in, Spotify's requests, playback and the caches
//! behind them. It knows nothing about the interface.
//!
//! Derived from Spotifast by Carmine Paolino, under the MIT licence in
//! `licenses/Spotifast-MIT.txt`.

pub mod account;
pub mod account_cache;
pub mod api;
pub mod auth;
pub mod backend;
pub mod beat;
pub mod cast;
pub mod chips;
pub mod credentials;
pub mod crossfade;
pub mod decks;
pub mod device_history;
mod dj;
pub mod eq;
pub mod history;
mod holding;
pub mod http;
pub mod i18n;
pub mod images;
pub mod kept;
pub mod liked;
pub mod limiter;
pub mod link;
pub mod listens;
pub mod lists;
pub mod local_files;
pub mod local_tags;
pub mod look;
pub mod lyrics;
pub mod made_for_you;
pub mod model;
pub mod new_releases;
pub mod opener;
pub mod origin;
pub mod pathfinder;
pub mod paths;
pub mod places;
pub mod player;
pub mod playlist_cover;
pub mod prerelease;
pub mod resample;
pub mod session_reads;
pub mod settings;
pub mod sink;
pub mod sonos;
pub mod sound;
mod start;
pub mod storage;
pub mod stretch;
pub mod themes;
pub mod translations;
pub mod util;
pub mod vis;
pub mod zeroconf;
