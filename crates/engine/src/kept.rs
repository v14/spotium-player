//! Small things kept on this computer for the account that is signed in: what
//! was opened from a search, the town concerts are looked for near, and the
//! language lyrics are translated into.

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Searches kept, newest first.
const SEARCHES: usize = 30;

/// Episodes whose place is kept, newest first.
const EPISODES: usize = 400;

/// Where an episode was left here.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stopped {
    pub uri: String,
    pub ms: u32,
    #[serde(default)]
    pub finished: bool,
    /// What Spotify said at the time.
    #[serde(default)]
    pub theirs: Option<(u32, bool)>,
}

/// Something that was opened or played from a search.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Found {
    pub uri: String,
    pub title: String,
    #[serde(default)]
    pub subtitle: Option<String>,
    #[serde(default)]
    pub image: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    account: String,
    pub searches: Vec<Found>,
    /// The number and the name of a town.
    pub town: Option<(String, String)>,
    pub lyrics_language: Option<String>,
    pub episodes: Vec<Stopped>,
}

impl Kept {
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn encode(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }

    /// Somebody is signed in. What another account left is forgotten: true
    /// when there was something to forget.
    pub fn belongs_to(&mut self, account: &str) -> bool {
        if self.account == account {
            return false;
        }
        let had = !self.account.is_empty();
        *self = Self {
            account: account.to_string(),
            ..Self::default()
        };
        had
    }

    pub fn stopped(&mut self, stopped: Stopped) {
        self.episodes.retain(|other| other.uri != stopped.uri);
        self.episodes.insert(0, stopped);
        self.episodes.truncate(EPISODES);
    }

    pub fn searched(&mut self, found: Found) {
        self.searches.retain(|other| other.uri != found.uri);
        self.searches.insert(0, found);
        self.searches.truncate(SEARCHES);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_the_accounts_own_and_searches_come_once() {
        let mut kept = Kept::default();
        kept.belongs_to("ana");
        let found = |uri: &str| Found {
            uri: uri.to_string(),
            ..Found::default()
        };
        for uri in ["a", "b", "a"] {
            kept.searched(found(uri));
        }
        assert_eq!(kept.searches, [found("a"), found("b")]);
        let text = kept.encode().unwrap();
        let mut read: Kept = serde_json::from_str(&text).unwrap();
        assert_eq!(read, kept);
        assert!(!read.belongs_to("ana"));
        assert!(read.belongs_to("robin"));
        assert!(read.searches.is_empty());
    }
}
