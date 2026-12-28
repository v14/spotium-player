//! Keys of a global shortcut, as `cmd+alt+right`.

use std::fmt;

/// The keys there can be, and what macOS calls them: the place on the
/// keyboard, which is what a global shortcut goes by.
const KEYS: [(&str, u32); 77] = [
    ("a", 0),
    ("s", 1),
    ("d", 2),
    ("f", 3),
    ("h", 4),
    ("g", 5),
    ("z", 6),
    ("x", 7),
    ("c", 8),
    ("v", 9),
    ("b", 11),
    ("q", 12),
    ("w", 13),
    ("e", 14),
    ("r", 15),
    ("y", 16),
    ("t", 17),
    ("1", 18),
    ("2", 19),
    ("3", 20),
    ("4", 21),
    ("6", 22),
    ("5", 23),
    ("=", 24),
    ("9", 25),
    ("7", 26),
    ("-", 27),
    ("8", 28),
    ("0", 29),
    ("]", 30),
    ("o", 31),
    ("u", 32),
    ("[", 33),
    ("i", 34),
    ("p", 35),
    ("return", 36),
    ("l", 37),
    ("j", 38),
    ("'", 39),
    ("k", 40),
    (";", 41),
    ("\\", 42),
    (",", 43),
    ("/", 44),
    ("n", 45),
    ("m", 46),
    (".", 47),
    ("tab", 48),
    ("space", 49),
    ("`", 50),
    ("delete", 51),
    ("escape", 53),
    ("f17", 64),
    ("f18", 79),
    ("f19", 80),
    ("f20", 90),
    ("f5", 96),
    ("f6", 97),
    ("f7", 98),
    ("f3", 99),
    ("f8", 100),
    ("f9", 101),
    ("f11", 103),
    ("f13", 105),
    ("f16", 106),
    ("f14", 107),
    ("f10", 109),
    ("f12", 111),
    ("f15", 113),
    ("f4", 118),
    ("f2", 120),
    ("f1", 122),
    ("left", 123),
    ("right", 124),
    ("down", 125),
    ("up", 126),
    // The key left of 1 on keyboards that have one more.
    ("§", 10),
];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chord {
    pub cmd: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
    key: usize,
}

impl Chord {
    /// macOS's number for the key.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn code(self) -> u32 {
        KEYS[self.key].1
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [
            (self.cmd, "cmd"),
            (self.alt, "alt"),
            (self.ctrl, "ctrl"),
            (self.shift, "shift"),
        ] {
            if on {
                write!(f, "{name}+")?;
            }
        }
        f.write_str(KEYS[self.key].0)
    }
}

/// Reads `cmd+alt+right`, in any order and case, or says why not.
pub fn parse(text: &str) -> Result<Chord, &'static str> {
    let mut chord = Chord::default();
    let mut key = None;
    for part in text.split('+') {
        let part = part.trim().to_ascii_lowercase();
        match part.as_str() {
            "cmd" => chord.cmd = true,
            "alt" => chord.alt = true,
            "ctrl" => chord.ctrl = true,
            "shift" => chord.shift = true,
            name => {
                let at = KEYS.iter().position(|(known, _)| *known == name);
                if at.is_none() || key.is_some() {
                    return Err("That key can't be used");
                }
                key = at;
            }
        }
    }
    chord.key = key.ok_or("Add a key to that")?;
    let name = KEYS[chord.key].0;
    let function = name.len() > 1 && name.starts_with('f') && name[1..].parse::<u8>().is_ok();
    // Anything else would take a key away from typing.
    if !(chord.cmd || chord.alt || chord.ctrl || function) {
        return Err("Add Command, Option or Control to it");
    }
    Ok(chord)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_read_in_any_order() {
        let chord = parse("Shift+cmd+ F8").unwrap();
        assert_eq!(chord.to_string(), "cmd+shift+f8");
        assert_eq!(chord.code(), 100);
        assert_eq!(parse("f8").unwrap().code(), 100);
        assert_eq!(parse("ctrl+a").unwrap().code(), 0);
    }

    #[test]
    fn what_would_get_in_the_way_of_typing_is_refused() {
        for text in ["", "a", "shift+a", "space", "cmd", "cmd+a+b", "cmd+nothing"] {
            assert!(parse(text).is_err(), "{text}");
        }
    }

    #[test]
    fn every_key_is_one_of_its_own() {
        for (at, (name, code)) in KEYS.iter().enumerate() {
            let twice = |other: &(&str, u32)| other.0 == *name || other.1 == *code;
            assert!(!KEYS[at + 1..].iter().any(twice), "{name}");
        }
    }
}
