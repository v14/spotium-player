//! Which playlists have some songs already, as far as the playlists saved on
//! this Mac tell. Spotify is not asked.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, RandomState};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

/// The songs of a saved playlist, by their hashes, and when it was written.
type Known = (SystemTime, HashSet<u64>);

/// What was read before stays, so that only changed files are read again.
#[derive(Clone, Default)]
pub(crate) struct Holding {
    known: Arc<Mutex<HashMap<PathBuf, Known>>>,
    hasher: RandomState,
}

impl Holding {
    /// The songs out of `uris` that each saved playlist has. It reads files.
    pub(crate) fn of(
        &self,
        playlists: Vec<(String, PathBuf)>,
        uris: &[String],
    ) -> Vec<(String, Vec<String>)> {
        let hashes: Vec<u64> = uris.iter().map(|uri| self.hasher.hash_one(uri)).collect();
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        let mut holding = Vec::new();
        for (id, path) in playlists {
            let Some(written) = crate::backend::playlist_cache_written(&path) else {
                known.remove(&path);
                continue;
            };
            if known.get(&path).is_none_or(|(at, _)| *at != written) {
                let Ok(songs) = crate::backend::cached_playlist_uris(&path) else {
                    known.remove(&path);
                    continue;
                };
                let songs = songs.iter().map(|uri| self.hasher.hash_one(uri)).collect();
                known.insert(path.clone(), (written, songs));
            }
            let Some((_, songs)) = known.get(&path) else {
                continue;
            };
            let there = uris.iter().zip(&hashes);
            let there = there.filter(|(_, hash)| songs.contains(hash));
            let there: Vec<String> = there.map(|(uri, _)| uri.clone()).collect();
            if !there.is_empty() {
                holding.push((id, there));
            }
        }
        holding
    }
}
