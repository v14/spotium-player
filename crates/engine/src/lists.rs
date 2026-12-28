//! The songs of the lists the listener has open or plays from, read before
//! they are needed. A song chosen in one of them then starts without a word
//! to Spotify first. What is kept outlives the player's session.

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared};
use tokio::time::Instant;

use crate::made_for_you::DJ_URI;

/// How many lists are kept, and how many songs in all of them.
const LISTS: usize = 8;
const SONGS: usize = 50_000;

/// A list may have been changed elsewhere since it was read.
const FRESH: Duration = Duration::from_secs(600);

/// A read that takes longer than this is given up.
const READ: Duration = Duration::from_secs(10);

/// The addresses of a list's songs, in its order.
pub(crate) type Songs = Arc<[String]>;

/// A read that is on its way. Everyone who asks meanwhile gets this one.
pub(crate) type Reading = Shared<BoxFuture<'static, Option<Songs>>>;

#[derive(Default)]
pub struct Lists {
    kept: Mutex<Kept>,
}

#[derive(Default)]
struct Kept {
    /// The one used last is at the end.
    lists: VecDeque<List>,
    reading: HashMap<String, (u64, Reading)>,
    /// Counts the reads, so that one that was dropped keeps nothing.
    reads: u64,
}

struct List {
    uri: String,
    songs: Songs,
    read_at: Instant,
}

impl Kept {
    fn drop_list(&mut self, uri: &str) {
        self.lists.retain(|list| list.uri != uri);
    }

    fn keep(&mut self, uri: String, songs: Songs) {
        self.drop_list(&uri);
        // Spotify makes the DJ's set anew each time it is asked.
        if songs.len() > SONGS || uri == DJ_URI {
            return;
        }
        self.lists.push_back(List {
            uri,
            songs,
            read_at: Instant::now(),
        });
        let size = |lists: &VecDeque<List>| lists.iter().map(|list| list.songs.len()).sum();
        let mut songs: usize = size(&self.lists);
        while self.lists.len() > LISTS || songs > SONGS {
            songs -= self
                .lists
                .pop_front()
                .map_or(songs, |list| list.songs.len());
        }
    }
}

impl Lists {
    fn kept(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The list as it was read last, while that is not long ago.
    pub(crate) fn known(&self, uri: &str) -> Option<Songs> {
        let mut kept = self.kept();
        let at = kept.lists.iter().position(|list| list.uri == uri)?;
        let list = kept.lists.remove(at)?;
        if list.read_at.elapsed() >= FRESH {
            return None;
        }
        let songs = Arc::clone(&list.songs);
        kept.lists.push_back(list);
        Some(songs)
    }

    /// Reads a list, unless that is being done already. It goes on when
    /// nobody waits for it.
    pub(crate) fn read(
        self: &Arc<Self>,
        uri: &str,
        read: impl FnOnce() -> BoxFuture<'static, Option<Vec<String>>>,
    ) -> Reading {
        let mut kept = self.kept();
        if let Some((_, reading)) = kept.reading.get(uri) {
            return reading.clone();
        }
        kept.reads += 1;
        let number = kept.reads;
        let (lists, key, read) = (Arc::clone(self), uri.to_string(), read());
        let reading = async move {
            let songs = tokio::time::timeout(READ, read).await.ok().flatten();
            let songs: Option<Songs> = songs.map(Songs::from);
            let mut kept = lists.kept();
            // Changed while it was read: this may be how it was before.
            if kept.reading.get(&key).is_some_and(|(of, _)| *of == number) {
                kept.reading.remove(&key);
                if let Some(songs) = &songs {
                    kept.keep(key, Arc::clone(songs));
                }
            }
            songs
        };
        let reading = reading.boxed().shared();
        kept.reading
            .insert(uri.to_string(), (number, reading.clone()));
        drop(kept);
        tokio::spawn(reading.clone());
        reading
    }

    /// The list is another one now.
    pub fn changed(&self, uri: &str) {
        let mut kept = self.kept();
        kept.drop_list(uri);
        kept.reading.remove(uri);
    }

    /// The session that was asked is gone, and its answers with it.
    pub fn session_gone(&self) {
        self.kept().reading.clear();
    }

    /// Somebody else is signing in.
    pub fn clear(&self) {
        let mut kept = self.kept();
        kept.lists.clear();
        kept.reading.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn songs(count: usize) -> Vec<String> {
        (0..count).map(|at| format!("spotify:track:{at}")).collect()
    }

    /// Reads `count` songs in a second.
    fn read(lists: &Arc<Lists>, uri: &str, count: usize) -> Reading {
        lists.read(uri, || {
            async move {
                tokio::time::sleep(Duration::from_secs(1)).await;
                Some(songs(count))
            }
            .boxed()
        })
    }

    #[tokio::test(start_paused = true)]
    async fn a_list_asked_for_twice_is_read_once() {
        let lists = Arc::<Lists>::default();
        let reads = Arc::<AtomicUsize>::default();
        let ask = || {
            let reads = Arc::clone(&reads);
            lists.read("a", || {
                async move {
                    reads.fetch_add(1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    Some(songs(2))
                }
                .boxed()
            })
        };
        let first = ask();
        tokio::time::sleep(Duration::from_millis(700)).await;
        let asked = Instant::now();
        assert_eq!(ask().await.as_deref(), Some(&songs(2)[..]));
        assert_eq!(asked.elapsed().as_millis() / 100, 3, "joined it on its way");
        assert!(first.await.is_some());
        assert_eq!(reads.load(Ordering::SeqCst), 1);
        assert!(lists.known("a").is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn a_list_that_changed_is_not_known_any_more() {
        let lists = Arc::<Lists>::default();
        read(&lists, "a", 2).await;
        lists.changed("a");
        assert!(lists.known("a").is_none());

        // Changed while it was read: the answer may be from before.
        let reading = read(&lists, "a", 2);
        lists.changed("a");
        assert!(reading.await.is_some());
        assert!(lists.known("a").is_none());

        read(&lists, "a", 2).await;
        tokio::time::sleep(FRESH - Duration::from_secs(1)).await;
        assert!(lists.known("a").is_some());
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(lists.known("a").is_none(), "read too long ago");
    }

    #[tokio::test(start_paused = true)]
    async fn only_the_last_lists_are_kept_and_no_huge_ones() {
        let lists = Arc::<Lists>::default();
        for at in 0..LISTS {
            read(&lists, &at.to_string(), 1).await;
        }
        assert!(lists.known("0").is_some(), "used again");
        read(&lists, "more", 1).await;
        assert!(lists.known("0").is_some());
        assert!(lists.known("1").is_none(), "the one not used for longest");

        read(&lists, "big", SONGS).await;
        assert!(lists.known("big").is_some());
        assert_eq!(lists.kept().lists.len(), 1);
        read(&lists, "too big", SONGS + 1).await;
        assert!(lists.known("too big").is_none());
        assert!(lists.known("big").is_some());
    }

    #[tokio::test(start_paused = true)]
    async fn a_read_that_hangs_ends_and_can_be_tried_again() {
        let lists = Arc::<Lists>::default();
        let hung = lists.read("a", || futures_util::future::pending().boxed());
        assert_eq!(hung.await, None);
        assert!(read(&lists, "a", 1).await.is_some());
    }
}
