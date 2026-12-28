//! How the interface looks, as the listener chose it. Kept in the settings
//! file; what each choice means is the interface's.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The theme worn from the start, and wherever a chosen one was removed.
pub const DEFAULT_THEME: &str = "spotium";

/// The longest name of a theme or a font.
const LONGEST: usize = 200;

/// Read field by field: one that makes no sense keeps its default, and does
/// not take the rest of the settings with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct Look {
    /// "system", "light" or "dark".
    pub follow: String,
    /// The id of the theme worn while it is light, and while it is dark.
    pub light: String,
    pub dark: String,
    /// "theme", or one of the interface's presets.
    pub accent: String,
    pub accent_everywhere: bool,
    pub glass: bool,
    pub reduce_motion: bool,
    /// Colour from the album cover.
    pub tint: bool,
    /// Of the whole interface.
    pub size: f64,
    pub compact: bool,
    /// A font family, empty for the interface's own.
    pub font: String,
    /// Of body text, in points.
    pub text_size: f64,
    pub lyrics_font: String,
    pub lyrics_size: f64,
    /// In points, 0 for all there is.
    pub lyrics_width: f64,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            follow: "system".to_string(),
            light: DEFAULT_THEME.to_string(),
            dark: DEFAULT_THEME.to_string(),
            accent: "theme".to_string(),
            accent_everywhere: false,
            glass: true,
            reduce_motion: false,
            tint: true,
            size: 1.0,
            compact: false,
            font: String::new(),
            text_size: 13.0,
            lyrics_font: String::new(),
            lyrics_size: 32.0,
            lyrics_width: 0.0,
        }
    }
}

impl From<Value> for Look {
    fn from(kept: Value) -> Self {
        let mut look = Self::default();
        look.change(&kept);
        look
    }
}

impl Look {
    /// Takes over the fields `changes` has and leaves the others. Whether
    /// anything is another now.
    pub fn change(&mut self, changes: &Value) -> bool {
        let before = self.clone();
        let text = |name: &str, into: &mut String| {
            if let Some(text) = changes.get(name).and_then(Value::as_str) {
                *into = text.trim().chars().take(LONGEST).collect();
            }
        };
        let switch = |name: &str, into: &mut bool| {
            if let Some(on) = changes.get(name).and_then(Value::as_bool) {
                *into = on;
            }
        };
        let number = |name: &str, low: f64, high: f64, into: &mut f64| {
            if let Some(number) = changes.get(name).and_then(Value::as_f64) {
                *into = number.clamp(low, high);
            }
        };
        text("follow", &mut self.follow);
        if !matches!(self.follow.as_str(), "system" | "light" | "dark") {
            self.follow.clone_from(&before.follow);
        }
        for (name, into, was) in [
            ("light", &mut self.light, &before.light),
            ("dark", &mut self.dark, &before.dark),
            ("accent", &mut self.accent, &before.accent),
        ] {
            text(name, into);
            if into.is_empty() {
                into.clone_from(was);
            }
        }
        switch("accent_everywhere", &mut self.accent_everywhere);
        switch("glass", &mut self.glass);
        switch("reduce_motion", &mut self.reduce_motion);
        switch("tint", &mut self.tint);
        number("size", 0.8, 1.5, &mut self.size);
        switch("compact", &mut self.compact);
        text("font", &mut self.font);
        number("text_size", 11.0, 18.0, &mut self.text_size);
        text("lyrics_font", &mut self.lyrics_font);
        number("lyrics_size", 20.0, 48.0, &mut self.lyrics_size);
        number("lyrics_width", 0.0, 1200.0, &mut self.lyrics_width);
        if self.lyrics_width > 0.0 {
            self.lyrics_width = self.lyrics_width.max(480.0);
        }
        *self != before
    }

    /// Whether a theme is worn, by day or by night.
    pub fn wears(&self, id: &str) -> bool {
        self.light == id || self.dark == id
    }

    /// Wears `to` wherever `from` was.
    pub fn swap(&mut self, from: &str, to: &str) {
        for worn in [&mut self.light, &mut self.dark] {
            if worn == from {
                *worn = to.to_string();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::settings::Settings;

    #[test]
    fn a_choice_is_kept_and_the_others_stay() {
        let mut look = Look::default();
        assert!(look.change(&json!({ "dark": "night-owl", "size": 1.25 })));
        assert!(!look.change(&json!({ "dark": "night-owl" })));
        assert_eq!(look.light, DEFAULT_THEME);
        let settings = Settings {
            look: look.clone(),
            ..Settings::default()
        };
        let text = settings.encode().unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.look, look);
    }

    #[test]
    fn what_makes_no_sense_is_brought_into_range_or_left_out() {
        let look = Look::from(json!({
            "follow": "sideways", "dark": 7, "light": " ", "glass": "no",
            "size": 9, "text_size": 1, "lyrics_width": 100, "tint": false,
            "from_a_later_version": true,
        }));
        let expected = Look {
            size: 1.5,
            text_size: 11.0,
            lyrics_width: 480.0,
            tint: false,
            ..Look::default()
        };
        assert_eq!(look, expected);
    }

    #[test]
    fn a_broken_look_does_not_take_the_other_settings_with_it() {
        let settings: Settings =
            serde_json::from_str(r#"{ "look": 5, "device_name": "Kitchen" }"#).unwrap();
        assert_eq!(settings.look, Look::default());
        assert_eq!(settings.device_name, "Kitchen");
    }
}
