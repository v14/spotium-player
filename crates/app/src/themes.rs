//! The worker that has the themes folder: it reads it while somebody looks,
//! writes what the listener makes, and brings in themes made for VS Code.
//! The interface's thread never touches the disk for them.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use spotium_engine::opener;
use spotium_engine::themes::{self, Broken, Folder, Stamps, Theme, id_of, vscode};

use crate::wake::Wake;

/// Between two looks at the folder.
const LOOKS: Duration = Duration::from_secs(1);

#[derive(Debug, PartialEq)]
pub enum Ask {
    /// Whether changes to the folder are of interest.
    Watch(bool),
    /// Writes `theme` to the file called `stem`; a new one may come to
    /// another name.
    Save {
        stem: String,
        new: bool,
        theme: Box<Theme>,
        reveal: bool,
    },
    Rename {
        file: String,
        name: String,
    },
    Remove {
        file: String,
    },
    Import(Vec<PathBuf>),
    /// Shows the folder in Finder.
    Open,
    Fonts,
}

#[derive(Debug, PartialEq)]
pub enum News {
    /// What is in the folder once so many of the asks to write were done.
    Folder(Folder, u64),
    /// A new theme was to be `asked` and is `got`.
    Named {
        asked: String,
        got: String,
    },
    Imported {
        added: Vec<(String, String)>,
        failed: Vec<Broken>,
    },
    Failed(&'static str),
    Fonts(Vec<String>),
}

enum Order {
    Ask(Ask),
    /// Answers once everything asked before is done.
    Flush(Sender<()>),
}

#[derive(Clone)]
struct Post {
    news: Arc<Mutex<Vec<News>>>,
    wake: Arc<Wake>,
}

impl Post {
    fn send(&self, news: News) {
        let mut waiting = self.news.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.push(news);
        drop(waiting);
        self.wake.wake();
    }
}

pub struct Themes {
    orders: Sender<Order>,
    post: Post,
}

impl Themes {
    /// Starts the worker, which has read `folder` from `dir` already.
    pub fn start(dir: PathBuf, folder: Folder, wake: Arc<Wake>) -> Self {
        let (orders, asked) = channel();
        let post = Post {
            news: Arc::default(),
            wake,
        };
        let mut worker = Worker {
            stamps: None,
            dir,
            folder,
            written: 0,
            post: post.clone(),
        };
        let started = std::thread::Builder::new()
            .name("spotium-themes".to_string())
            .spawn(move || worker.run(&asked));
        if let Err(error) = started {
            log::error!("the themes folder is not read: {error}");
        }
        Self { orders, post }
    }

    pub fn ask(&self, ask: Ask) {
        // Without a worker nothing is written, which the log says already.
        let _ = self.orders.send(Order::Ask(ask));
    }

    pub fn news(&self) -> Vec<News> {
        let mut news = self
            .post
            .news
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::take(&mut *news)
    }

    /// Waits until everything asked is on disk. Whether it is.
    pub fn flush(&self, limit: Duration) -> bool {
        let (done, wait) = channel();
        self.orders.send(Order::Flush(done)).is_ok() && wait.recv_timeout(limit).is_ok()
    }
}

struct Worker {
    dir: PathBuf,
    folder: Folder,
    /// What the files looked like when they were read, while it watches.
    stamps: Option<Stamps>,
    /// How many of the asks to write were done.
    written: u64,
    post: Post,
}

impl Worker {
    fn run(&mut self, orders: &Receiver<Order>) {
        loop {
            let order = if self.stamps.is_some() {
                match orders.recv_timeout(LOOKS) {
                    Err(RecvTimeoutError::Timeout) => {
                        self.look();
                        continue;
                    }
                    order => order.ok(),
                }
            } else {
                orders.recv().ok()
            };
            match order {
                Some(Order::Ask(ask)) => self.obey(ask),
                Some(Order::Flush(done)) => {
                    let _ = done.send(());
                }
                None => return,
            }
        }
    }

    /// Reads the folder again if a file in it changed.
    fn look(&mut self) {
        let stamps = themes::stamps(&self.dir);
        if self.stamps.as_ref() != Some(&stamps) {
            self.stamps = Some(stamps);
            self.read();
        }
    }

    fn read(&mut self) {
        self.folder = themes::read(&self.dir, &self.folder);
        self.post
            .send(News::Folder(self.folder.clone(), self.written));
    }

    /// Tells what the folder has after an ask to write, done or not: the
    /// interface shows it as done already.
    fn wrote(&mut self, result: io::Result<()>, sorry: &'static str) {
        self.written += 1;
        if let Err(error) = result {
            log::warn!("a theme: {error}");
            self.post.send(News::Failed(sorry));
        }
        if self.stamps.is_some() {
            self.stamps = Some(themes::stamps(&self.dir));
        }
        self.read();
    }

    fn obey(&mut self, ask: Ask) {
        match ask {
            Ask::Watch(false) => self.stamps = None,
            Ask::Watch(true) => {
                self.stamps = None;
                self.look();
            }
            Ask::Save {
                stem,
                new,
                theme,
                reveal,
            } => {
                let written = themes::write(&self.dir, &stem, new, &theme);
                if let Ok(got) = &written {
                    if *got != stem {
                        self.post.send(News::Named {
                            asked: id_of(&stem),
                            got: id_of(got),
                        });
                    }
                    if reveal {
                        show(&self.dir.join(format!("{got}.json")), &self.dir);
                    }
                }
                self.wrote(written.map(drop), "The theme could not be saved.");
            }
            Ask::Rename { file, name } => {
                let renamed = themes::rename(&self.dir, &file, &name);
                self.wrote(renamed, "The theme could not be renamed.");
            }
            Ask::Remove { file } => {
                let removed = match std::fs::remove_file(self.dir.join(file)) {
                    Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
                    _ => Ok(()),
                };
                self.wrote(removed, "The theme could not be removed.");
            }
            Ask::Import(paths) => self.import(&paths),
            Ask::Open => {
                let opened =
                    std::fs::create_dir_all(&self.dir).and_then(|()| opener::open(&self.dir));
                if let Err(error) = opened {
                    log::warn!("the themes folder: {error}");
                    self.post
                        .send(News::Failed("The themes folder could not be opened."));
                }
            }
            Ask::Fonts => self.fonts(),
        }
    }

    fn import(&mut self, paths: &[PathBuf]) {
        self.folder = themes::read(&self.dir, &self.folder);
        let (mut added, mut failed) = (Vec::new(), Vec::new());
        for read in paths.iter().flat_map(|path| vscode::read(path)) {
            let theme = match read {
                Ok(theme) => theme,
                Err(broken) => {
                    failed.push(broken);
                    continue;
                }
            };
            // The same one again is not a second one.
            let known = self.folder.own.iter().find(|own| own.theme == theme);
            if let Some(known) = known {
                added.push((known.id.clone(), theme.name));
                continue;
            }
            match themes::write(&self.dir, &theme.name, true, &theme) {
                Ok(stem) => added.push((id_of(&stem), theme.name)),
                Err(error) => {
                    log::warn!("a theme: {error}");
                    failed.push(Broken {
                        file: theme.name,
                        problem: "It could not be saved in the themes folder.".to_string(),
                    });
                }
            }
        }
        if self.stamps.is_some() {
            self.stamps = Some(themes::stamps(&self.dir));
        }
        self.read();
        self.post.send(News::Imported { added, failed });
    }

    /// Takes a moment on a Mac with many fonts, so nothing waits for it.
    fn fonts(&self) {
        let post = self.post.clone();
        let started = std::thread::Builder::new()
            .name("spotium-fonts".to_string())
            .spawn(move || post.send(News::Fonts(fonts())));
        if let Err(error) = started {
            log::warn!("the fonts are not read: {error}");
        }
    }
}

/// The families installed on this Mac, in order.
fn fonts() -> Vec<String> {
    let mut known = fontdb::Database::new();
    known.load_system_fonts();
    let mut families: Vec<String> = known
        .faces()
        .filter_map(|face| face.families.first())
        .map(|(family, _)| family.trim().to_string())
        // The system keeps its own under names with a dot.
        .filter(|family| !family.is_empty() && !family.starts_with('.') && family != "LastResort")
        .collect();
    families.sort_by_cached_key(|family| (family.to_lowercase(), family.clone()));
    families.dedup();
    families
}

/// Shows a file where it is, as near as the system can.
fn show(file: &Path, folder: &Path) {
    let shown = if cfg!(target_os = "macos") {
        let mut open = std::process::Command::new("/usr/bin/open");
        open.arg("-R").arg(file).status().map(drop)
    } else {
        opener::open(folder)
    };
    if let Err(error) = shown {
        log::warn!("the theme's file could not be shown: {error}");
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use super::*;

    struct Place(PathBuf);

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn place(name: &str) -> Place {
        let name = format!("spotium-worker-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Place(dir)
    }

    fn start(place: &Place) -> Themes {
        let dir = place.0.join("themes");
        Themes::start(dir, Folder::default(), Arc::default())
    }

    fn pine() -> Theme {
        let fields = serde_json::json!({ "name": "Pine", "dark": {
            "background": "#101914", "text": "#e6efe9", "accent": "#5fd39a",
        } });
        Theme::read(fields.as_object().unwrap(), "").unwrap()
    }

    fn save(stem: &str, new: bool) -> Ask {
        Ask::Save {
            stem: stem.to_string(),
            new,
            theme: Box::new(pine()),
            reveal: false,
        }
    }

    fn done(themes: &Themes) -> Vec<News> {
        assert!(themes.flush(Duration::from_secs(20)));
        themes.news()
    }

    #[test]
    fn what_is_asked_is_done_and_told_in_order() {
        let place = place("asks");
        let themes = start(&place);
        themes.ask(save("pine", true));
        themes.ask(save("pine", true));
        let news = done(&themes);
        let [
            News::Folder(first, 1),
            News::Named { asked, got },
            News::Folder(second, 2),
        ] = &news[..]
        else {
            panic!("{news:?}");
        };
        assert_eq!((first.own.len(), second.own.len()), (1, 2));
        assert_eq!((asked.as_str(), got.as_str()), ("own:pine", "own:pine-2"));

        themes.ask(Ask::Rename {
            file: "pine-2.json".to_string(),
            name: "Fir".to_string(),
        });
        themes.ask(Ask::Remove {
            file: "pine.json".to_string(),
        });
        let news = done(&themes);
        let Some(News::Folder(folder, 4)) = news.last() else {
            panic!("{news:?}");
        };
        assert_eq!(folder.own.len(), 1);
        assert_eq!(folder.own[0].theme.name, "Fir");

        themes.ask(Ask::Rename {
            file: "gone.json".to_string(),
            name: "Fir".to_string(),
        });
        assert!(matches!(
            done(&themes)[..],
            [News::Failed(_), News::Folder(_, 5)]
        ));
    }

    #[test]
    fn a_file_changed_by_hand_shows_while_it_watches() {
        let place = place("watch");
        let themes = start(&place);
        themes.ask(Ask::Watch(true));
        assert!(matches!(done(&themes)[..], [News::Folder(_, 0)]));
        let dir = place.0.join("themes");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("pine.json"), pine().encode()).unwrap();
        let until = Instant::now() + Duration::from_secs(20);
        let news = loop {
            let news = themes.news();
            if !news.is_empty() {
                break news;
            }
            assert!(Instant::now() < until, "nothing was told");
            std::thread::sleep(Duration::from_millis(20));
        };
        assert!(matches!(&news[0], News::Folder(folder, 0) if folder.own.len() == 1));
    }

    #[test]
    fn themes_brought_in_twice_are_there_once() {
        let place = place("import");
        let themes = start(&place);
        let good = place.0.join("Dusk-color-theme.json");
        std::fs::write(&good, r##"{"colors":{"editor.background":"#20182a"}}"##).unwrap();
        let bad = place.0.join("bad.json");
        std::fs::write(&bad, "{").unwrap();
        for _ in 0..2 {
            themes.ask(Ask::Import(vec![good.clone(), bad.clone()]));
            let news = done(&themes);
            let [News::Folder(folder, 0), News::Imported { added, failed }] = &news[..] else {
                panic!("{news:?}");
            };
            assert_eq!(folder.own.len(), 1);
            assert_eq!(added[..], [("own:dusk".to_string(), "Dusk".to_string())]);
            assert_eq!(failed[0].file, "bad.json");
        }
    }
}
