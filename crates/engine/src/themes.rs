//! The listener's own themes: small files in a folder beside the settings,
//! `docs/bridge/themes.md` says what is in them. Whatever a file has, it
//! comes to a theme or to a reason in plain words.

mod jsonc;
pub mod vscode;

use std::collections::HashSet;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::Serialize;
use serde_json::{Map, Value};

/// A theme is a handful of colours; nothing in the folder needs more.
const LARGEST: u64 = 64 * 1024;
const MOST: usize = 200;
/// The longest name shown, and the longest a file gets from one.
const NAME: usize = 60;
const STEM: usize = 40;

/// Colours as `#rrggbb`. What is `None` the interface works out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Palette {
    pub background: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raised: Option<String>,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub muted: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faint: Option<String>,
    pub accent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub danger: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shell: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Theme {
    pub name: String,
    /// Where an imported one came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<Palette>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<Palette>,
}

/// A theme and the file it is in.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Own {
    pub id: String,
    pub file: String,
    #[serde(flatten)]
    pub theme: Theme,
}

/// A file that is no theme, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Broken {
    pub file: String,
    pub problem: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Folder {
    pub own: Vec<Own>,
    pub broken: Vec<Broken>,
}

/// The id of the theme in `<stem>.json`.
pub fn id_of(stem: &str) -> String {
    format!("own:{stem}")
}

impl Palette {
    /// The palette under `part` of a file.
    fn read(part: &str, value: &Value) -> Result<Self, String> {
        let Value::Object(fields) = value else {
            return Err(format!("\"{part}\" has to be a list of colours in {{ }}."));
        };
        let colour = |name: &str| -> Result<Option<String>, String> {
            let Some(value) = fields.get(name).filter(|value| !value.is_null()) else {
                return Ok(None);
            };
            let read = value.as_str().and_then(Rgba::read);
            read.map(|colour| Some(colour.write())).ok_or_else(|| {
                let shown = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_string);
                let shown: String = shown.chars().take(NAME).collect();
                format!("{part}.{name}: \"{shown}\" is not a colour. Write it like \"#1ed760\".")
            })
        };
        let needed = |name: &str| {
            colour(name)?.ok_or_else(|| {
                format!("\"{part}\" has no \"{name}\". It needs background, text and accent.")
            })
        };
        Ok(Self {
            background: needed("background")?,
            raised: colour("raised")?,
            text: needed("text")?,
            muted: colour("muted")?,
            faint: colour("faint")?,
            accent: needed("accent")?,
            danger: colour("danger")?,
            shell: colour("shell")?,
            card: colour("card")?,
        })
    }
}

impl Theme {
    /// The theme `fields` describe, called `unnamed` if they do not say.
    pub fn read(fields: &Map<String, Value>, unnamed: &str) -> Result<Self, String> {
        let part = |name: &str| {
            let value = fields.get(name).filter(|value| !value.is_null());
            value.map(|value| Palette::read(name, value)).transpose()
        };
        let text = |name: &str| fields.get(name).and_then(Value::as_str).and_then(tidy);
        let theme = Self {
            name: text("name").unwrap_or_else(|| unnamed.to_string()),
            from: text("from"),
            dark: part("dark")?,
            light: part("light")?,
        };
        if theme.dark.is_none() && theme.light.is_none() {
            return Err("It needs a \"dark\" or a \"light\" part.".to_string());
        }
        Ok(theme)
    }

    /// As its file holds it.
    pub fn encode(&self) -> String {
        let text = serde_json::to_string_pretty(self);
        text.expect("a theme is only texts") + "\n"
    }
}

/// A name on one line and not too long, or none.
pub fn tidy(name: &str) -> Option<String> {
    let line: String = name
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let line: String = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = line.chars().take(NAME).collect();
    let short = short.trim_end();
    (!short.is_empty()).then(|| short.to_string())
}

/// A file's name without `.json` for a theme called `name`, one that is not
/// in `taken` (which is in small letters: so are the Mac's files alike).
pub fn stem_for(name: &str, taken: &HashSet<String>) -> String {
    let mut stem = String::new();
    for c in name.to_lowercase().chars().take(STEM) {
        if c.is_alphanumeric() {
            stem.push(c);
        } else if !stem.is_empty() && !stem.ends_with('-') {
            stem.push('-');
        }
    }
    let stem = match stem.trim_end_matches('-') {
        "" => "theme",
        stem => stem,
    };
    let numbered = (2..).map(|n| format!("{stem}-{n}"));
    std::iter::once(stem.to_string())
        .chain(numbered)
        .find(|stem| !taken.contains(stem))
        .expect("numbers do not end")
}

/// Reads a file that may have comments and commas too many. `larger` is what
/// to say of one that is over `limit`.
fn json(path: &Path, limit: u64, larger: &str) -> Result<Value, String> {
    let unreadable = |error: io::Error| match error.kind() {
        io::ErrorKind::NotFound => "It is not there.".to_string(),
        io::ErrorKind::PermissionDenied => "Spotium may not read it.".to_string(),
        io::ErrorKind::InvalidData => "It is not a text file.".to_string(),
        _ => "It could not be read.".to_string(),
    };
    // A pipe would keep whoever opens it waiting.
    if !path.metadata().map_err(unreadable)?.is_file() {
        return Err("It is not a file.".to_string());
    }
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path).map_err(unreadable)?;
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(unreadable)?;
    if bytes.len() as u64 > limit {
        return Err(larger.to_string());
    }
    let text = String::from_utf8(bytes).map_err(|_| "It is not a text file.".to_string())?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    serde_json::from_str(&jsonc::plain(text)).map_err(|error| {
        if error.is_eof() {
            return "It ends too early: a bracket or a quote is not closed.".to_string();
        }
        let whole = error.to_string();
        let what = whole.split(" at line ").next().unwrap_or(&whole);
        format!("Line {}: {what}.", error.line())
    })
}

fn fields(value: Value) -> Result<Map<String, Value>, String> {
    match value {
        Value::Object(fields) => Ok(fields),
        _ => Err("It has to start with { and end with }.".to_string()),
    }
}

/// The theme in one of the folder's files.
fn read_file(path: &Path, stem: &str) -> Result<Theme, String> {
    let value = json(
        path,
        LARGEST,
        "It is larger than 64 KB, too large for a theme.",
    )?;
    Theme::read(&fields(value)?, &tidy(stem).unwrap_or_default())
}

/// The folder's files that may be themes, by name.
fn files(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let path = entry.path();
            let theme = !name.starts_with('.') && name.ends_with(".json") && path.is_file();
            theme.then_some((name, path))
        })
        .collect();
    files.sort();
    files
}

/// What the folder's files looked like, to tell later whether one changed.
pub type Stamps = Vec<(String, Option<SystemTime>, u64)>;

pub fn stamps(dir: &Path) -> Stamps {
    files(dir)
        .into_iter()
        .map(|(name, path)| match path.metadata() {
            Ok(about) => (name, about.modified().ok(), about.len()),
            Err(_) => (name, None, 0),
        })
        .collect()
}

/// Every theme in the folder. One that `before` had and that is broken now,
/// as it is while somebody types, stays as it was.
pub fn read(dir: &Path, before: &Folder) -> Folder {
    let mut folder = Folder::default();
    let files = files(dir);
    let too_many = files.len() > MOST;
    for (file, path) in files.into_iter().take(MOST) {
        let stem = file.strip_suffix(".json").unwrap_or(&file);
        match read_file(&path, stem) {
            Ok(theme) => folder.own.push(Own {
                id: id_of(stem),
                file,
                theme,
            }),
            Err(problem) => {
                let was = before.own.iter().find(|own| own.file == file);
                folder.own.extend(was.cloned());
                folder.broken.push(Broken { file, problem });
            }
        }
    }
    if too_many {
        folder.broken.push(Broken {
            file: "themes".to_string(),
            problem: format!("There are more than {MOST} files. The others are not read."),
        });
    }
    folder.sort();
    folder
}

impl Folder {
    pub fn sort(&mut self) {
        self.own
            .sort_by_cached_key(|own| (own.theme.name.to_lowercase(), own.file.clone()));
    }

    /// The files there are without `.json`, in small letters.
    pub fn stems(&self) -> HashSet<String> {
        let own = self.own.iter().map(|own| &own.file);
        own.chain(self.broken.iter().map(|broken| &broken.file))
            .map(|file| file.strip_suffix(".json").unwrap_or(file).to_lowercase())
            .collect()
    }
}

/// Every file name in the folder without `.json`, in small letters.
fn taken(dir: &Path) -> HashSet<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?.to_lowercase();
            name.strip_suffix(".json").map(str::to_string)
        })
        .collect()
}

/// Writes a theme over the file called `stem`, or as a new one. A new one
/// gets another name if there is such a file. Returns the name it has.
pub fn write(dir: &Path, stem: &str, new: bool, theme: &Theme) -> io::Result<String> {
    std::fs::create_dir_all(dir)?;
    let stem = if new {
        let taken = taken(dir);
        if taken.len() >= MOST {
            return Err(io::Error::other("there are too many themes"));
        }
        stem_for(stem, &taken)
    } else {
        stem.to_string()
    };
    let path = dir.join(format!("{stem}.json"));
    fastframe_file::write(&path, theme.encode())?;
    Ok(stem)
}

/// Gives the theme in `file` another name and leaves the rest of the file,
/// its comments too, as the listener wrote it.
pub fn rename(dir: &Path, file: &str, name: &str) -> io::Result<()> {
    let path = dir.join(file);
    let text = std::fs::read_to_string(&path)?;
    let stem = file.strip_suffix(".json").unwrap_or(file);
    let renamed = jsonc::with_name(&text, name).ok_or(io::ErrorKind::InvalidData)?;
    // Never a file that was a theme and is none any more.
    let still = serde_json::from_str::<Value>(&jsonc::plain(&renamed));
    let still = still.map(|value| fields(value).and_then(|fields| Theme::read(&fields, stem)));
    match still {
        Ok(Ok(_)) => fastframe_file::write(&path, renamed),
        _ => Err(io::ErrorKind::InvalidData.into()),
    }
}

/// A colour with how much of it there is.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgba([f64; 3], f64);

impl Rgba {
    /// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
    fn read(text: &str) -> Option<Self> {
        let digits = text.trim().strip_prefix('#')?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let wide: String = match digits.len() {
            3 | 4 => digits.chars().flat_map(|c| [c, c]).collect(),
            6 | 8 => digits.to_string(),
            _ => return None,
        };
        let part = |at: usize| u8::from_str_radix(&wide[at..at + 2], 16).ok();
        let alpha = if wide.len() == 8 { part(6)? } else { 255 };
        let of = |at| part(at).map(f64::from);
        Some(Self([of(0)?, of(2)?, of(4)?], f64::from(alpha) / 255.0))
    }

    fn write(self) -> String {
        let [r, g, b] = self.0.map(|part| part.round() as u8);
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// Laid over an opaque colour.
    fn over(self, under: Self) -> Self {
        let mut out = under.0;
        for (into, part) in out.iter_mut().zip(self.0) {
            *into += (part - *into) * self.1;
        }
        Self(out, 1.0)
    }

    fn luminance(self) -> f64 {
        let [r, g, b] = self.0.map(|part| {
            let part = part / 255.0;
            if part <= 0.04045 {
                part / 12.92
            } else {
                ((part + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// How far it is from grey, 0 to 255.
    fn colourful(self) -> f64 {
        let [r, g, b] = self.0;
        r.max(g).max(b) - r.min(g).min(b)
    }
}

#[cfg(test)]
mod tests;
