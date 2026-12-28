//! Where there is no Mac.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::{Inbox, Shown};

pub const SPOTIFY: &str = "";

pub struct Native;

impl Native {
    pub fn start(_inbox: &Arc<Inbox>) -> Self {
        Self
    }

    pub fn show(&mut self, _before: &Shown, _shown: &Shown) {}

    pub fn in_front(&self) -> bool {
        true
    }

    pub fn notify(&self, _title: &str, _body: &str) {}

    pub fn shortcuts(&mut self, _wanted: &BTreeMap<String, String>) -> BTreeMap<String, String> {
        BTreeMap::new()
    }
}

pub fn may_close() -> bool {
    true
}

pub fn look(_inbox: &Inbox) {}

pub fn wear(_dark: Option<bool>) {}

pub fn spotify_links(_on: bool, _inbox: &Inbox) {}
