//! How the interface looks, and the listener's own themes. What a press does
//! shows at once; the files are the worker's, and its news from before the
//! last press is not shown.

use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use spotium_engine::look::DEFAULT_THEME;
use spotium_engine::themes::{self as files, Broken, Folder, Own, Theme, id_of, tidy};

use super::*;
use crate::themes::{Ask, News};

/// Files and folders brought in at once.
const IMPORTS: usize = 50;

#[derive(Debug, Default, Serialize)]
pub struct Import {
    pub busy: bool,
    pub added: Vec<Added>,
    pub failed: Vec<Broken>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Added {
    pub id: String,
    pub name: String,
}

/// The last theme saved. The stamp tells one time from the next.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Saved {
    pub id: String,
    pub stamp: u64,
}

#[derive(Default, Serialize)]
pub struct Themes {
    #[serde(flatten)]
    pub folder: Folder,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub import: Option<Import>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved: Option<Saved>,
    #[serde(skip)]
    pub fonts: Option<Vec<String>>,
    #[serde(skip)]
    fonts_wanted: bool,
    /// Settings are open.
    #[serde(skip)]
    shown: bool,
    /// The worker looks at the folder.
    #[serde(skip)]
    watched: bool,
    /// Asks to write sent so far.
    #[serde(skip)]
    asked: u64,
    #[serde(skip)]
    importing: usize,
}

impl Themes {
    fn own(&mut self, id: &str) -> Option<&mut Own> {
        self.folder.own.iter_mut().find(|own| own.id == id)
    }
}

impl State {
    /// Reads the folder if one of its themes is worn, so that the first
    /// frame wears it. Only from before there is a window.
    pub fn found_themes(&mut self, dir: &Path) {
        if self.wears_own() {
            self.themes.folder = files::read(dir, &Folder::default());
        }
        self.watch_themes();
    }

    fn wears_own(&self) -> bool {
        let look = &self.settings.look;
        [&look.light, &look.dark]
            .into_iter()
            .any(|id| id.starts_with(&id_of("")))
    }

    fn watch_themes(&mut self) {
        let watched = self.themes.shown || self.wears_own();
        if std::mem::replace(&mut self.themes.watched, watched) != watched {
            self.out.push(Out::Themes(Ask::Watch(watched)));
        }
    }

    /// Sends the worker something to write.
    fn write_theme(&mut self, ask: Ask) {
        self.themes.asked += 1;
        self.dirty.themes = true;
        self.out.push(Out::Themes(ask));
    }

    pub fn look(&mut self, changes: &Value, now: Instant) {
        if self.settings.look.change(changes) {
            self.look_changed(now);
        }
    }

    fn look_changed(&mut self, now: Instant) {
        self.dirty.look = true;
        self.save_soon(now);
        self.watch_themes();
    }

    pub fn themes_shown(&mut self, on: bool) {
        self.themes.shown = on;
        self.watch_themes();
    }

    pub fn themes_folder(&mut self) {
        self.out.push(Out::Themes(Ask::Open));
    }

    pub fn fonts_wanted(&mut self) {
        if !std::mem::replace(&mut self.themes.fonts_wanted, true) {
            self.out.push(Out::Themes(Ask::Fonts));
        }
    }

    /// Saves what `asked` describes over the theme with its `id`, or as a new
    /// one, and wears it where it says.
    pub fn theme_save(&mut self, asked: &Value, now: Instant) {
        let text = |name: &str| asked.get(name).and_then(Value::as_str);
        let fields = asked.as_object().cloned().unwrap_or_default();
        let mut theme = match Theme::read(&fields, "My theme") {
            Ok(theme) => theme,
            Err(problem) => return self.say(problem, true),
        };
        let themes = &mut self.themes;
        let known = text("id").and_then(|id| themes.own(id));
        let new = known.is_none();
        let own = if let Some(known) = known {
            theme.from = theme.from.or_else(|| known.theme.from.take());
            known.theme = theme.clone();
            known.clone()
        } else {
            let stem = files::stem_for(&theme.name, &themes.folder.stems());
            let own = Own {
                id: id_of(&stem),
                file: format!("{stem}.json"),
                theme: theme.clone(),
            };
            themes.folder.own.push(own.clone());
            own
        };
        themes.folder.sort();
        themes
            .folder
            .broken
            .retain(|broken| broken.file != own.file);
        let stamp = themes.saved.as_ref().map_or(0, |saved| saved.stamp) + 1;
        themes.saved = Some(Saved {
            id: own.id.clone(),
            stamp,
        });
        if let Some(wear) = text("wear") {
            let look = &mut self.settings.look;
            if theme.light.is_some() && wear != "dark" {
                look.light.clone_from(&own.id);
            }
            if theme.dark.is_some() && wear != "light" {
                look.dark.clone_from(&own.id);
            }
            self.look_changed(now);
        }
        let stem = own.file.trim_end_matches(".json").to_string();
        self.write_theme(Ask::Save {
            stem,
            new,
            theme: Box::new(theme),
            reveal: asked.get("reveal").and_then(Value::as_bool) == Some(true),
        });
    }

    pub fn theme_rename(&mut self, id: &str, name: &str) {
        let Some(name) = tidy(name) else { return };
        let Some(own) = self.themes.own(id) else {
            return;
        };
        if own.theme.name == name {
            return;
        }
        own.theme.name.clone_from(&name);
        let file = own.file.clone();
        self.themes.folder.sort();
        self.write_theme(Ask::Rename { file, name });
    }

    /// Only a theme on the list goes, so an id never leads to another file.
    pub fn theme_remove(&mut self, id: &str, now: Instant) {
        let Some(file) = self.themes.own(id).map(|own| own.file.clone()) else {
            return;
        };
        let folder = &mut self.themes.folder;
        folder.own.retain(|own| own.id != id);
        folder.broken.retain(|broken| broken.file != file);
        if self.settings.look.wears(id) {
            self.settings.look.swap(id, DEFAULT_THEME);
            self.look_changed(now);
        }
        self.write_theme(Ask::Remove { file });
    }

    pub fn theme_import(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        let themes = &mut self.themes;
        if themes.importing == 0 {
            themes.import = Some(Import::default());
        }
        themes.importing += 1;
        if let Some(import) = &mut themes.import {
            import.busy = true;
        }
        let paths = paths.into_iter().take(IMPORTS).map(Into::into).collect();
        self.dirty.themes = true;
        self.out.push(Out::Themes(Ask::Import(paths)));
    }

    pub fn theme_import_seen(&mut self) {
        if self.themes.importing == 0 && self.themes.import.take().is_some() {
            self.dirty.themes = true;
        }
    }

    pub fn themes_news(&mut self, news: News, now: Instant) {
        let themes = &mut self.themes;
        match news {
            News::Folder(folder, written) => {
                if written >= themes.asked && folder != themes.folder {
                    themes.folder = folder;
                    self.dirty.themes = true;
                }
            }
            News::Named { asked, got } => {
                if let Some(own) = themes.own(&asked) {
                    own.file = format!("{}.json", got.trim_start_matches("own:"));
                    own.id.clone_from(&got);
                }
                if let Some(saved) = themes.saved.as_mut().filter(|saved| saved.id == asked) {
                    saved.id.clone_from(&got);
                }
                self.dirty.themes = true;
                if self.settings.look.wears(&asked) {
                    self.settings.look.swap(&asked, &got);
                    self.look_changed(now);
                }
            }
            News::Imported { added, failed } => {
                themes.importing = themes.importing.saturating_sub(1);
                let import = themes.import.get_or_insert_default();
                import.busy = themes.importing > 0;
                let added = added.into_iter().map(|(id, name)| Added { id, name });
                import.added.extend(added);
                import.failed.extend(failed);
                self.dirty.themes = true;
            }
            News::Failed(sorry) => self.say(sorry, true),
            News::Fonts(fonts) => {
                themes.fonts = Some(fonts);
                self.dirty.fonts = true;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::tests::*;
    use super::*;

    fn asks(state: &mut State) -> Vec<Ask> {
        let asks = state.out.drain(..).filter_map(|out| match out {
            Out::Themes(ask) => Some(ask),
            _ => None,
        });
        asks.collect()
    }

    fn pine() -> Value {
        json!({ "name": "Pine", "wear": "both", "dark": {
            "background": "#101914", "text": "#e6efe9", "accent": "#5fd39a",
        } })
    }

    #[test]
    fn a_choice_shows_at_once_and_is_saved_when_it_rests() {
        let now = Instant::now();
        let mut state = state();
        state.look(&json!({ "size": 1.2 }), now);
        assert!(state.dirty.look && !state.dirty.settings);
        state.tick(now + Duration::from_secs(1));
        assert!(state.dirty.settings);
        state.dirty = Dirty::default();
        state.look(&json!({ "size": 1.2 }), now);
        assert_eq!(state.dirty, Dirty::default());
        assert!(asks(&mut state).is_empty());
    }

    #[test]
    fn a_saved_theme_is_worn_where_it_has_colours_and_the_folder_watched() {
        let now = Instant::now();
        let mut state = state();
        state.theme_save(&pine(), now);
        assert_eq!(state.settings.look.dark, "own:pine");
        assert_eq!(state.settings.look.light, DEFAULT_THEME);
        assert_eq!(state.themes.saved.as_ref().unwrap().id, "own:pine");
        let sent = asks(&mut state);
        assert_eq!(sent[0], Ask::Watch(true));
        assert!(matches!(&sent[1], Ask::Save { stem, new: true, .. } if stem == "pine"));

        // The name was taken by a file nobody had read yet.
        let named = News::Named {
            asked: "own:pine".to_string(),
            got: "own:pine-2".to_string(),
        };
        state.themes_news(named, now);
        assert_eq!(state.settings.look.dark, "own:pine-2");
        assert_eq!(state.themes.saved.as_ref().unwrap().id, "own:pine-2");
        assert_eq!(state.themes.folder.own[0].file, "pine-2.json");

        let mut changed = pine();
        changed["id"] = json!("own:pine-2");
        changed["name"] = json!("Fir");
        state.theme_save(&changed, now);
        assert_eq!(state.themes.folder.own.len(), 1);
        assert_eq!(state.themes.saved.as_ref().unwrap().stamp, 2);
        assert!(matches!(&asks(&mut state)[..],
            [Ask::Save { stem, new: false, .. }] if stem == "pine-2"));
    }

    #[test]
    fn a_removed_theme_leaves_the_default_and_does_not_come_back() {
        let now = Instant::now();
        let mut state = state();
        state.theme_save(&pine(), now);
        let folder = state.themes.folder.clone();
        state.theme_remove("own:pine", now);
        assert_eq!(state.settings.look.dark, DEFAULT_THEME);
        // The folder as it was after the save, before the file was gone.
        state.themes_news(News::Folder(folder, 1), now);
        assert!(state.themes.folder.own.is_empty());
        state.themes_news(News::Folder(Folder::default(), 2), now);
        assert!(state.themes.folder.own.is_empty());
        let gone = Ask::Remove {
            file: "pine.json".to_string(),
        };
        assert_eq!(asks(&mut state)[2..], [Ask::Watch(false), gone]);
    }

    #[test]
    fn ids_nobody_knows_do_nothing() {
        let now = Instant::now();
        let mut state = state();
        state.theme_remove("own:../settings", now);
        state.theme_rename("own:../settings", "Mine");
        assert!(asks(&mut state).is_empty());
        state.theme_save(&json!({ "name": "Nothing" }), now);
        assert!(state.notice.as_ref().unwrap().error);
        assert!(asks(&mut state).is_empty());
    }

    #[test]
    fn two_imports_come_to_one_answer() {
        let now = Instant::now();
        let mut state = state();
        state.theme_import(vec!["/a.json".to_string()]);
        state.theme_import(vec!["/b.json".to_string()]);
        let one = || News::Imported {
            added: vec![("own:a".to_string(), "A".to_string())],
            failed: Vec::new(),
        };
        state.themes_news(one(), now);
        state.theme_import_seen();
        assert!(state.themes.import.as_ref().unwrap().busy);
        state.themes_news(one(), now);
        let import = state.themes.import.as_ref().unwrap();
        assert!(!import.busy);
        assert_eq!(import.added.len(), 2);
        state.theme_import_seen();
        assert!(state.themes.import.is_none());
    }

    #[test]
    fn fonts_are_read_once_and_signing_out_keeps_the_look() {
        let now = Instant::now();
        let mut state = opened(now);
        state.fonts_wanted();
        state.fonts_wanted();
        assert_eq!(asks(&mut state), [Ask::Fonts]);
        state.themes_news(News::Fonts(vec!["Menlo".to_string()]), now);
        state.theme_save(&pine(), now);
        state.sign_out();
        assert_eq!(state.settings.look.dark, "own:pine");
        assert_eq!(state.themes.folder.own.len(), 1);
        assert!(state.themes.fonts.is_some());
    }
}
