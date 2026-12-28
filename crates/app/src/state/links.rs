//! Links from outside: Spotify's own, and `spotium://` ones, which Apple's
//! Shortcuts can open to control the music.

use std::time::Instant;

use spotium_engine::link;

use super::*;
use crate::mac::Order;

/// What `%41` and `+` stand for.
fn decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| text.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                at += 2;
            }
            None if bytes[at] == b'+' => out.push(b' '),
            None => out.push(bytes[at]),
        }
        at += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The word of a link of our own, and what is asked with it.
fn own_link(url: &str) -> Option<(String, HashMap<String, String>)> {
    let (scheme, rest) = url.split_once(':')?;
    if !scheme.eq_ignore_ascii_case("spotium") {
        return None;
    }
    let (word, query) = rest.split_once('?').unwrap_or((rest, ""));
    let query = query
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .map(|(name, value)| (name.to_ascii_lowercase(), decoded(value)))
        .collect();
    let word = word.trim_matches('/').to_ascii_lowercase();
    Some((word, query))
}

impl State {
    /// Opens a link. One from before the listener is signed in waits, and
    /// only the last.
    pub fn open_link(&mut self, url: &str, now: Instant) {
        let ours = own_link(url).is_some()
            || link::parse(url).is_some()
            || link::search_query(url).is_some();
        if !ours && url.starts_with("https://") {
            // A page on the web, in the listener's browser.
            self.out.push(Out::Browse(url.to_string()));
            return;
        }
        self.held_link = Some(url.to_string());
        self.held_link(now);
    }

    pub(super) fn held_link(&mut self, now: Instant) {
        if self.session.status != Status::Ready {
            return;
        }
        let Some(url) = self.held_link.take() else {
            return;
        };
        match own_link(&url) {
            Some((word, query)) => self.obey_link(&word, &query, now),
            None => self.open_text(&url, now),
        }
    }

    /// Opens what a Spotify link names, in front of the listener.
    fn open_text(&mut self, text: &str, now: Instant) {
        if let Some(query) = link::search_query(text) {
            self.open(nav::SEARCH, now);
            self.search(&query, now);
        } else if let Some(uri) = link::parse(text) {
            self.open(&uri, now);
        } else {
            self.say("Spotium can't open this link", true);
        }
        self.out.push(Out::Mac(Order::Show));
    }

    fn obey_link(&mut self, word: &str, query: &HashMap<String, String>, now: Instant) {
        let number = |name: &str| query.get(name).and_then(|text| text.trim().parse().ok());
        match word {
            "play" => match query.get("uri") {
                Some(text) => match link::parse(text) {
                    Some(uri) if uri_kind(&uri) == Some("prerelease") => self.open_text(text, now),
                    Some(uri) => self.play_uri(&uri, now),
                    None => self.say("Spotium can't play this link", true),
                },
                None if !self.player.playing => self.toggle(now),
                None => {}
            },
            "pause" if self.player.playing => self.toggle(now),
            "pause" => {}
            "toggle" => self.toggle(now),
            "next" => self.next(now),
            "previous" => self.previous(now),
            "open" => {
                if let Some(text) = query.get("uri") {
                    self.open_text(text, now);
                } else {
                    self.out.push(Out::Mac(Order::Show));
                }
            }
            "skip" => {
                if let Some(seconds) = number("seconds") {
                    self.skip(seconds, now);
                }
            }
            "volume" => {
                if let Some(percent) = number("percent") {
                    self.volume(percent / 100.0, now);
                }
            }
            "sleep" => {
                let end = query.get("end").is_some_and(|end| end != "0");
                self.sleep(number("minutes"), end, now);
            }
            "" => self.out.push(Out::Mac(Order::Show)),
            _ => log::warn!("a link of our own that asks for nothing known"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;

    #[test]
    fn a_page_on_the_web_opens_in_the_browser_only_when_it_is_safe() {
        let now = Instant::now();
        let mut state = opened(now);
        state.out.clear();
        state.open_link("http://example.com", now);
        state.open_link("file:///etc/passwd", now);
        assert!(!state.out.iter().any(|out| matches!(out, Out::Browse(_))));
        state.open_link("https://example.com", now);
        assert!(matches!(state.out.last(), Some(Out::Browse(url)) if url == "https://example.com"));
    }

    #[test]
    fn own_links_say_a_word_and_what_goes_with_it() {
        let (word, query) = own_link("spotium://play?uri=spotify%3Atrack%3Aabc&x=a+b").unwrap();
        assert_eq!(word, "play");
        assert_eq!(query["uri"], "spotify:track:abc");
        assert_eq!(query["x"], "a b");
        assert_eq!(own_link("SPOTIUM:next").unwrap().0, "next");
        assert_eq!(own_link("spotium://sleep/?end=1").unwrap().0, "sleep");
        assert!(own_link("spotify:track:abc").is_none());
        assert_eq!(decoded("100%"), "100%");
    }

    #[test]
    fn a_link_from_before_signing_in_waits() {
        let now = Instant::now();
        let mut state = state();
        state.open_link("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M", now);
        assert!(state.nav.uri.is_empty());
        state.session.status = Status::Ready;
        state.after(now);
        assert_eq!(state.nav.uri, "spotify:playlist:37i9dQZF1DXcBWIGoYBM5M");
        assert!(
            state
                .out
                .iter()
                .any(|out| matches!(out, Out::Mac(Order::Show)))
        );
    }

    #[test]
    fn links_control_the_music_without_showing_the_window() {
        let now = Instant::now();
        let mut state = opened(now);
        state.session.status = Status::Ready;
        state.play_page(Some(false), now);
        commands(&mut state);
        state.open_link("spotium://pause", now);
        assert!(!state.player.playing);
        state.open_link("spotium://pause", now);
        assert!(!state.player.playing);
        state.open_link("spotium://play", now);
        assert!(state.player.playing);
        state.open_link("spotium://next", now);
        assert_eq!(state.player.song.as_ref().unwrap().name, "b");
        state.open_link("spotium://volume?percent=30", now);
        assert!((state.player.volume - 0.3).abs() < 0.001);
        state.open_link("spotium://sleep?minutes=10", now);
        assert!(state.sleep_left(now).is_some());
        state.open_link("spotium://sleep", now);
        assert!(state.sleep_left(now).is_none());
        assert!(!state.out.iter().any(|out| matches!(out, Out::Mac(_))));
    }
}
