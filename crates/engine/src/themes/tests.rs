use std::fs;

use super::*;

/// A folder of its own, gone with the test.
struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("spotium-themes-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn put(&self, file: &str, text: &str) -> PathBuf {
        let path = self.0.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn read(&self) -> Folder {
        read(&self.0, &Folder::default())
    }

    fn problem(&self, text: &str) -> String {
        self.put("one.json", text);
        let mut folder = self.read();
        assert!(folder.own.is_empty(), "{folder:?}");
        folder.broken.remove(0).problem
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const PINE: &str = r##"{
    // the needles
    "name": "Pine",
    "dark": { "background": "#101914", "text": "#E6EFE9", "accent": "#5fd", },
}"##;

#[test]
fn a_file_with_a_few_colours_is_a_theme() {
    let place = Place::new("few");
    place.put("pine.json", PINE);
    place.put(".hidden.json", "{");
    place.put("notes.txt", "{");
    let folder = place.read();
    assert_eq!(folder.broken, []);
    let [own] = &folder.own[..] else { panic!() };
    assert_eq!(
        (own.id.as_str(), own.theme.name.as_str()),
        ("own:pine", "Pine")
    );
    let dark = own.theme.dark.as_ref().unwrap();
    assert_eq!(
        (dark.text.as_str(), dark.accent.as_str()),
        ("#e6efe9", "#55ffdd")
    );
    assert_eq!((&dark.card, &own.theme.light), (&None, &None));
}

#[test]
fn a_broken_file_says_why_in_words() {
    let place = Place::new("why");
    let said = place.problem("{\n\"dark\": {},,\n}");
    assert!(said.starts_with("Line 2: "), "{said}");
    assert!(place.problem("{ \"dark\": {").contains("ends too early"));
    assert!(place.problem("[]").contains("start with {"));
    assert!(place.problem("{}").contains("\"dark\" or a \"light\""));
    let colour = |accent: &str| {
        format!(r##"{{"dark":{{"background":"#000","text":"#fff","accent":{accent}}}}}"##)
    };
    assert_eq!(
        place.problem(&colour("\"blue\"")),
        "dark.accent: \"blue\" is not a colour. Write it like \"#1ed760\"."
    );
    assert!(place.problem(&colour("7")).contains("\"7\" is not"));
    assert!(place.problem(&colour("null")).contains("no \"accent\""));
    assert!(place.problem(&" ".repeat(70_000)).contains("64 KB"));
    fs::write(place.0.join("one.json"), [0xff, 0xfe]).unwrap();
    assert!(place.read().broken[0].problem.contains("not a text file"));
}

#[test]
fn a_theme_that_breaks_while_it_is_edited_stays_as_it_was() {
    let place = Place::new("edited");
    place.put("pine.json", PINE);
    let before = place.read();
    place.put("pine.json", "{ \"dark\":");
    let after = read(&place.0, &before);
    assert_eq!(after.own, before.own);
    assert_eq!(after.broken.len(), 1);
    fs::remove_file(place.0.join("pine.json")).unwrap();
    assert_eq!(read(&place.0, &after), Folder::default());
}

#[test]
fn what_is_written_reads_back_and_never_over_another_file() {
    let place = Place::new("write");
    let dir = place.0.join("themes");
    place.put("themes/pine.json", PINE);
    let theme = read(&dir, &Folder::default()).own[0].theme.clone();
    assert_eq!(write(&dir, "Pine", true, &theme).unwrap(), "pine-2");
    assert_eq!(write(&dir, "pine", false, &theme).unwrap(), "pine");
    let folder = read(&dir, &Folder::default());
    assert_eq!(folder.own.len(), 2);
    assert!(folder.own.iter().all(|own| own.theme == theme));
    assert_eq!(folder.stems(), taken(&dir));
}

#[test]
fn another_name_leaves_the_rest_of_the_file_alone() {
    let place = Place::new("rename");
    let path = place.put("pine.json", PINE);
    rename(&place.0, "pine.json", "Fir \"tree\"").unwrap();
    let text = fs::read_to_string(path).unwrap();
    assert_eq!(text, PINE.replace("\"Pine\"", "\"Fir \\\"tree\\\"\""));
    assert_eq!(place.read().own[0].theme.name, "Fir \"tree\"");
    place.put("bad.json", "{");
    assert!(rename(&place.0, "bad.json", "Good").is_err());
}

#[test]
fn file_names_are_plain_and_free() {
    let mut taken = HashSet::new();
    for (name, stem) in [
        ("Night Owl", "night-owl"),
        ("../../etc/passwd", "etc-passwd"),
        ("Été", "été"),
        ("***", "theme"),
        ("night owl!", "night-owl-2"),
    ] {
        let made = stem_for(name, &taken);
        assert_eq!(made, stem);
        taken.insert(made);
    }
}

fn only(mut themes: Vec<Result<Theme, Broken>>) -> Result<Theme, Broken> {
    assert_eq!(themes.len(), 1);
    themes.remove(0)
}

#[test]
fn a_theme_of_vs_code_comes_in_with_its_colours() {
    let place = Place::new("vscode");
    let path = place.put(
        "Harbour-color-theme.json",
        r##"{ "type": "light", // it is dark all the same
            "colors": {
                "editor.background": "#101820", "editor.foreground": "#dddddd",
                "button.background": "#333333", "focusBorder": "#ffffff00",
                "textLink.foreground": "#4aa3ff", "list.hoverBackground": "#ffffff80",
                "sideBar.background": "#0a0f14", "errorForeground": "not a colour",
            }, "tokenColors": [] }"##,
    );
    let theme = only(vscode::read(&path)).unwrap();
    assert_eq!(theme.name, "Harbour");
    assert_eq!(theme.light, None);
    let dark = theme.dark.unwrap();
    assert_eq!(dark.background, "#101820");
    assert_eq!(dark.accent, "#4aa3ff");
    assert_eq!(dark.raised.as_deref(), Some("#888c90"));
    assert_eq!(dark.shell.as_deref(), Some("#0a0f14"));
    assert_eq!(dark.danger, None);

    let without = place.put("b.json", r#"{ "colors": {} }"#);
    let problem = only(vscode::read(&without)).unwrap_err().problem;
    assert!(problem.contains("background"), "{problem}");
    let own = place.put("own.json", PINE);
    assert_eq!(only(vscode::read(&own)).unwrap().name, "Pine");
    let other = place.put("theme.vsix", "PK");
    assert!(only(vscode::read(&other)).is_err());
    assert!(only(vscode::read(&place.0.join("gone.json"))).is_err());
}

#[test]
fn an_extension_brings_every_theme_and_names_those_that_fail() {
    let place = Place::new("extension");
    let secret = place.put(
        "secret.json",
        r##"{ "colors": { "editor.background": "#123456" } }"##,
    );
    place.put(
        "ext/package.json",
        r#"{ "name": "harbour", "displayName": "%name%", "contributes": { "themes": [
            { "label": "%day%", "uiTheme": "vs", "path": "./themes/day.json" },
            { "label": "Night", "path": "themes/night.json" },
            { "label": "Out", "path": "../secret.json" },
            { "label": "Far", "path": "SECRET" },
            { "label": "Linked", "path": "themes/link.json" },
            { "label": "Leans out", "path": "themes/leans.json" },
            { "label": "Round", "path": "themes/round.json" },
            { "label": "Old", "path": "themes/old.tmTheme" },
            { "label": "Gone", "path": "themes/gone.json" },
            { "label": "No path" }, 7
        ] } }"#
            .replace("SECRET", secret.to_str().unwrap())
            .as_str(),
    );
    place.put(
        "ext/package.nls.json",
        r#"{ "name": "Harbour Themes", "day": { "message": "Harbour Day" } }"#,
    );
    place.put(
        "ext/themes/day.json",
        r##"{ "colors": { "editor.background": "#fafafa" } }"##,
    );
    place.put(
        "ext/themes/night.json",
        r##"{ "include": "./day.json", "colors": { "editor.background": "#101010" } }"##,
    );
    place.put(
        "ext/themes/leans.json",
        r#"{ "include": "../../secret.json" }"#,
    );
    place.put("ext/themes/round.json", r#"{ "include": "./round.json" }"#);
    place.put("ext/themes/old.tmTheme", "<plist/>");
    #[cfg(unix)]
    std::os::unix::fs::symlink(&secret, place.0.join("ext/themes/link.json")).unwrap();

    for path in ["ext", "ext/package.json"] {
        let read = vscode::read(&place.0.join(path));
        assert_eq!(read.len(), 11);
        let (came, failed): (Vec<_>, Vec<_>) = read.into_iter().partition(Result::is_ok);
        let names: Vec<_> = came
            .iter()
            .flatten()
            .map(|theme| theme.name.as_str())
            .collect();
        assert_eq!(names, ["Harbour Day", "Night"]);
        let day = came[0].as_ref().unwrap();
        assert_eq!(day.from.as_deref(), Some("Harbour Themes"));
        assert!(day.light.is_some() && day.dark.is_none());
        assert!(came[1].as_ref().unwrap().dark.is_some());
        let failed: Vec<_> = failed.into_iter().filter_map(Result::err).collect();
        let names: Vec<_> = failed.iter().map(|broken| broken.file.as_str()).collect();
        assert_eq!(
            names[..7],
            ["Out", "Far", "Linked", "Leans out", "Round", "Old", "Gone"]
        );
        for broken in failed.iter().take(if cfg!(unix) { 4 } else { 2 }) {
            assert!(broken.problem.contains("outside"), "{broken:?}");
        }
    }
    let problem = only(vscode::read(&place.0.join("ext/themes")))
        .unwrap_err()
        .problem;
    assert!(problem.contains("package.json"), "{problem}");
}
