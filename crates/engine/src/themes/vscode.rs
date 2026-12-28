//! Colour themes made for VS Code: one file, or every one an extension has.
//! The files are somebody else's, so each is read up to a size, and none
//! outside the folder that was chosen.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};

use super::{Broken, Palette, Rgba, Theme, fields, json, tidy};

const LARGEST: u64 = 2 * 1024 * 1024;
const LARGEST_PACKAGE: u64 = 1024 * 1024;
/// Themes of one extension.
const MOST: usize = 60;
/// How many files a theme may build on, each on the next.
const DEEPEST: usize = 8;

const TOO_LARGE: &str = "It is too large for a theme.";
const OUTSIDE: &str = "It needs a file outside its folder, which is not read.";

type Read = Result<Theme, Broken>;

/// Every theme at `path`: a theme's file, an extension's folder, or its
/// `package.json`.
pub fn read(path: &Path) -> Vec<Read> {
    let shown = name_of(path);
    let broken = |problem: String| {
        let file = shown.clone();
        vec![Err(Broken { file, problem })]
    };
    let Ok(path) = path.canonicalize() else {
        return broken("It is not there.".to_string());
    };
    if path.is_dir() {
        return extension(&path).unwrap_or_else(broken);
    }
    if path.file_name().is_some_and(|name| name == "package.json") {
        let folder = path.parent().unwrap_or(&path);
        return extension(folder).unwrap_or_else(broken);
    }
    let known = path.extension().and_then(|end| end.to_str());
    if !known.is_some_and(|end| matches!(end.to_ascii_lowercase().as_str(), "json" | "jsonc")) {
        return broken("Choose a .json file, or the folder of an extension.".to_string());
    }
    match single(&path) {
        Ok(theme) => vec![Ok(theme)],
        Err(problem) => broken(problem),
    }
}

fn name_of(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().chars().take(super::NAME).collect()
}

/// A file by itself: one of Spotium's own, or one of VS Code's.
fn single(path: &Path) -> Result<Theme, String> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let stem = stem
        .trim_end_matches("-color-theme")
        .replace(['-', '_'], " ");
    let stem = tidy(&stem).unwrap_or_else(|| "Imported".to_string());
    let whole = fields(json(path, LARGEST, TOO_LARGE)?)?;
    if whole.get("dark").is_some_and(Value::is_object)
        || whole.get("light").is_some_and(Value::is_object)
    {
        return Theme::read(&whole, &stem);
    }
    let inside = path.parent().unwrap_or(path);
    let colours = with_includes(whole.clone(), path, inside, 0)?;
    let name = whole.get("name").and_then(Value::as_str).and_then(tidy);
    theme(name.unwrap_or(stem), Some("VS Code".to_string()), &colours)
}

/// The themes `package.json` in `folder`, a real path, lists.
fn extension(folder: &Path) -> Result<Vec<Read>, String> {
    let missing = "It has no package.json, so it is not the folder of an extension.";
    let package = inside(folder, folder, "package.json")
        .map_err(|_| missing.to_string())
        .and_then(|path| json(&path, LARGEST_PACKAGE, "Its package.json is too large."))
        .and_then(fields)?;
    // Names may be only pointers into another file.
    let words = inside(folder, folder, "package.nls.json")
        .and_then(|path| json(&path, LARGEST_PACKAGE, TOO_LARGE))
        .unwrap_or_default();
    let said = |text: &str| {
        let key = text.strip_prefix('%').and_then(|key| key.strip_suffix('%'));
        let Some(key) = key else { return tidy(text) };
        let word = words.get(key);
        // Some keep the word beside a note to whoever translates it.
        let word = word.and_then(|word| word.as_str().or_else(|| word.get("message")?.as_str()));
        word.and_then(tidy)
    };
    let text = |of: &Map<String, Value>, name: &str| of.get(name)?.as_str().and_then(said);
    let from = text(&package, "displayName").or_else(|| text(&package, "name"));
    let themes = package.get("contributes").and_then(|all| all.get("themes"));
    let themes = themes
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    if themes.is_empty() {
        return Err("This extension has no colour themes.".to_string());
    }
    let mut out: Vec<Read> = Vec::new();
    for entry in themes.iter().take(MOST) {
        let path = entry
            .get("path")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let label = entry.as_object().and_then(|entry| text(entry, "label"));
        let name = label.unwrap_or_else(|| name_of(Path::new(path)));
        let read = inside(folder, folder, path).and_then(|path| {
            let end = path.extension().unwrap_or_default().to_ascii_lowercase();
            if end == "tmtheme" {
                return Err("It only colours code, not windows.".to_string());
            }
            let whole = fields(json(&path, LARGEST, TOO_LARGE)?)?;
            let colours = with_includes(whole, &path, folder, 0)?;
            theme(name.clone(), from.clone(), &colours)
        });
        out.push(read.map_err(|problem| Broken {
            file: name,
            problem,
        }));
    }
    if themes.len() > MOST {
        out.push(Err(Broken {
            file: from.unwrap_or_else(|| name_of(folder)),
            problem: format!("It has more than {MOST} themes. The others were left out."),
        }));
    }
    Ok(out)
}

/// The real path of `name` in `from`, as long as that is in `folder`, itself
/// a real path. Links are followed first, so none leads out.
fn inside(folder: &Path, from: &Path, name: &str) -> Result<PathBuf, String> {
    if name.is_empty() {
        return Err("The extension does not say where it is.".to_string());
    }
    let path = from.join(name);
    match path.canonicalize() {
        Ok(real) if real.starts_with(folder) => Ok(real),
        Ok(_) => Err(OUTSIDE.to_string()),
        Err(_) => Err(format!("{} is not there.", name_of(&path))),
    }
}

/// The colours of a theme over those of the one it builds on.
fn with_includes(
    mut whole: Map<String, Value>,
    path: &Path,
    folder: &Path,
    depth: usize,
) -> Result<Map<String, Value>, String> {
    let mut colours = match whole.get("include").and_then(Value::as_str) {
        Some(_) if depth >= DEEPEST => {
            return Err("It builds on too many other files.".to_string());
        }
        Some(name) => {
            let under = inside(folder, path.parent().unwrap_or(folder), name)?;
            let whole = fields(json(&under, LARGEST, TOO_LARGE)?)?;
            with_includes(whole, &under, folder, depth + 1)?
        }
        None => Map::new(),
    };
    if let Some(Value::Object(own)) = whole.remove("colors") {
        colours.extend(own);
    }
    Ok(colours)
}

fn theme(
    name: String,
    from: Option<String>,
    colours: &Map<String, Value>,
) -> Result<Theme, String> {
    let colour = |name: &str| Rgba::read(colours.get(name)?.as_str()?);
    let ground = colour("editor.background")
        .ok_or("It does not say what colour its background is, so there is nothing to go by.")?;
    let light = ground.luminance() > 0.18;
    let under = Rgba([if light { 255.0 } else { 0.0 }; 3], 1.0);
    let ground = ground.over(under);
    // What there is of these, the best first, as it looks on the background.
    let of = |names: &[&str]| {
        let found = names.iter().filter_map(|name| colour(name));
        let found: Vec<Rgba> = found.filter(|colour| colour.1 > 0.0).collect();
        found.into_iter().map(|colour| colour.over(ground))
    };
    let first = |names: &[&str]| of(names).next().map(Rgba::write);
    let accents = &[
        "button.background",
        "focusBorder",
        "textLink.foreground",
        "activityBarBadge.background",
        "badge.background",
        "progressBar.background",
        "editorCursor.foreground",
    ];
    // A grey button says nothing about the theme if its links are blue.
    let accent = of(accents).find(|accent| accent.colourful() >= 48.0);
    let accent = accent.or_else(|| of(accents).next());
    let plain = if light { "#1f1f1f" } else { "#d4d4d4" };
    let palette = Palette {
        background: ground.write(),
        raised: of(&[
            "list.hoverBackground",
            "list.activeSelectionBackground",
            "input.background",
        ])
        .find(|raised| raised.write() != ground.write())
        .map(Rgba::write),
        text: first(&["editor.foreground", "foreground"]).unwrap_or_else(|| plain.to_string()),
        muted: first(&["descriptionForeground"]),
        faint: first(&["disabledForeground", "editorLineNumber.foreground"]),
        accent: accent.map_or_else(|| "#3b82f6".to_string(), Rgba::write),
        danger: first(&["errorForeground", "editorError.foreground"]),
        shell: first(&[
            "sideBar.background",
            "activityBar.background",
            "titleBar.activeBackground",
        ]),
        // The panels are worked out: they lie on the shell, as an editor does.
        card: None,
    };
    let mut theme = Theme {
        name,
        from,
        ..Theme::default()
    };
    if light {
        theme.light = Some(palette);
    } else {
        theme.dark = Some(palette);
    }
    Ok(theme)
}
