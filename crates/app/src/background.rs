//! The background's pictures: reading a chosen one, keeping a copy, and
//! telling how light one is. All of it waits for the disk or works for a
//! while, so it runs on a thread of its own.

use std::fs::File;
use std::future::Future;
use std::io::{BufRead, BufReader, Cursor, ErrorKind, Read, Seek};
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::task::{Context, Poll, Wake as Waking, Waker};
use std::thread::Thread;
use std::time::Duration;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader, Limits};
use spotium_engine::images::ArtLoader;

use crate::state::background::{Answer, Background, Job, Kept};
use crate::wake::Wake;

const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_PIXELS: u64 = 100_000_000;
/// What a decoder may take, a picture of the most pixels included.
const MAX_MEMORY: u64 = 512 * 1024 * 1024;
/// A display's worth: more is never seen behind a window.
const MAX_SIDE: u32 = 3_840;
const QUALITY: u8 = 90;
/// A slider being dragged writes the settings once it rests.
const SETTINGS_REST: Duration = Duration::from_millis(400);

pub const MISSING: &str = "Image unavailable. Choose a replacement or remove it.";
pub const DAMAGED: &str = "This image can't be read. Choose a replacement or remove it.";
const NOT_THERE: &str = "That image isn't there any more. Choose another.";
const NOT_ALLOWED: &str = "Spotium isn't allowed to read that image. Choose another.";
const NO_IMAGE: &str =
    "Spotium can't read this file. Choose a PNG, JPEG, GIF, WebP, BMP or TIFF image.";
const BROKEN: &str = "This image is damaged. Choose another.";
const TOO_LARGE: &str = "This image is too large. Choose one under 64 MB and 100 megapixels.";
const NOT_KEPT: &str = "The image couldn't be saved. Check that this Mac has space left.";

/// How light a picture's lightest and darkest parts are, as greys from black
/// (0) to white (1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tones {
    pub light: f64,
    pub dark: f64,
}

impl Default for Tones {
    /// Nothing known: it may be anything.
    fn default() -> Self {
        Self {
            light: 1.0,
            dark: 0.0,
        }
    }
}

/// The very lightest and darkest, but for detail finer than a letter.
pub fn tones(picture: &DynamicImage) -> Tones {
    let small = picture.thumbnail(320, 320).to_rgba8();
    let mut greys: Vec<f64> = small
        .pixels()
        .filter(|pixel| pixel[3] > 127)
        .map(|pixel| {
            let linear = |channel: u8| {
                let value = f64::from(channel) / 255.0;
                if value <= 0.04045 {
                    value / 12.92
                } else {
                    ((value + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * linear(pixel[0]) + 0.7152 * linear(pixel[1]) + 0.0722 * linear(pixel[2])
        })
        .collect();
    if greys.is_empty() {
        return Tones::default();
    }
    greys.sort_unstable_by(f64::total_cmp);
    let grey = |luminance: f64| {
        let value = if luminance <= 0.003_130_8 {
            luminance * 12.92
        } else {
            1.055 * luminance.powf(1.0 / 2.4) - 0.055
        };
        (value.clamp(0.0, 1.0) * 1_000.0).round() / 1_000.0
    };
    Tones {
        light: grey(greys[greys.len() - 1]),
        dark: grey(greys[0]),
    }
}

fn refused(error: &ImageError) -> &'static str {
    match error {
        ImageError::Limits(_) => TOO_LARGE,
        ImageError::Unsupported(_) => NO_IMAGE,
        _ => BROKEN,
    }
}

/// Decodes a picture upright, having looked at its size first.
fn decode(source: impl BufRead + Seek) -> Result<DynamicImage, &'static str> {
    let mut reader = ImageReader::new(source)
        .with_guessed_format()
        .map_err(|_| BROKEN)?;
    if reader.format().is_none() {
        return Err(NO_IMAGE);
    }
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|error| refused(&error))?;
    let (width, height) = decoder.dimensions();
    if u64::from(width) * u64::from(height) > MAX_PIXELS || decoder.total_bytes() > MAX_MEMORY {
        return Err(TOO_LARGE);
    }
    let turn = decoder.orientation().ok();
    let mut picture = DynamicImage::from_decoder(decoder).map_err(|error| refused(&error))?;
    if let Some(turn) = turn {
        picture.apply_orientation(turn);
    }
    Ok(picture)
}

fn read(path: &Path) -> Result<DynamicImage, &'static str> {
    let unread = |error: std::io::Error| match error.kind() {
        ErrorKind::NotFound => NOT_THERE,
        ErrorKind::PermissionDenied => NOT_ALLOWED,
        _ => BROKEN,
    };
    // Looked at before it is opened: opening a pipe would wait for ever.
    let about = std::fs::metadata(path).map_err(unread)?;
    if !about.is_file() {
        return Err(NO_IMAGE);
    }
    if about.len() > MAX_FILE {
        return Err(TOO_LARGE);
    }
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| BufReader::new(file).take(MAX_FILE).read_to_end(&mut bytes))
        .map_err(unread)?;
    decode(Cursor::new(bytes))
}

/// Writes the picture at `path` anew into `folder`, small enough to show.
pub fn keep(path: &Path, folder: &Path) -> Result<Kept, &'static str> {
    let mut picture = read(path)?;
    if picture.width().max(picture.height()) > MAX_SIDE {
        picture = picture.resize(MAX_SIDE, MAX_SIDE, FilterType::Triangle);
    }
    let see_through = picture.color().has_alpha() && {
        let pixels = picture.to_rgba8();
        let any = pixels.pixels().any(|pixel| pixel[3] < 255);
        picture = pixels.into();
        any
    };
    if !see_through {
        picture = picture.into_rgb8().into();
    }
    let mut bytes = Vec::new();
    let (kind, written) = if see_through {
        (
            "png",
            picture.write_with_encoder(PngEncoder::new(&mut bytes)),
        )
    } else {
        let encoder = JpegEncoder::new_with_quality(&mut bytes, QUALITY);
        ("jpg", picture.write_with_encoder(encoder))
    };
    written.map_err(|_| BROKEN)?;
    // A new name each time, so no cache shows the one before.
    let file = format!("picture-{:016x}.{kind}", rand::random::<u64>());
    fastframe_file::write(&folder.join(&file), &bytes).map_err(|error| {
        log::warn!("the background picture could not be kept: {error}");
        NOT_KEPT
    })?;
    Ok(Kept {
        file,
        width: picture.width(),
        height: picture.height(),
        tones: tones(&picture),
        problem: None,
    })
}

/// Why the copy at `path` does not show.
fn problem(path: &Path) -> &'static str {
    match std::fs::metadata(path) {
        Ok(about) if about.is_file() => DAMAGED,
        _ => MISSING,
    }
}

/// Whether a file in the folder is one of these copies, half-written ones
/// included, and nothing the listener put there.
pub fn is_copy(name: &str) -> bool {
    name.trim_start_matches('.').starts_with("picture-") && !name.contains(['/', '\\'])
}

/// Deletes copies nothing points at any more, from a run that was cut short.
fn sweep(folder: &Path, used: Option<&str>) {
    let Ok(files) = std::fs::read_dir(folder) else {
        return;
    };
    for file in files.flatten() {
        let name = file.file_name();
        let name = name.to_string_lossy();
        if is_copy(&name) && used != Some(&*name) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

struct Unpark(Thread);

impl Waking for Unpark {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

/// Waits here for what the engine's own threads work on.
fn wait_for<T>(future: impl Future<Output = T>) -> T {
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::park(),
        }
    }
}

enum Order {
    Job(Job),
    /// Says when all before it is done.
    Done(Sender<()>),
}

/// Reads the picture at an address, waiting for it.
type Fetch = Arc<dyn Fn(&str) -> Option<Arc<[u8]>> + Send + Sync>;

/// The thread, and the way to it and back.
pub struct Desk {
    orders: Sender<Order>,
    answers: Receiver<Answer>,
}

impl Desk {
    pub fn start(background: &Background, art: ArtLoader, wake: Arc<Wake>) -> Self {
        let (orders, taken) = mpsc::channel();
        let (answer, answers) = mpsc::channel();
        let work = Work {
            folder: background.folder.clone(),
            settings: background.settings.clone(),
            answer,
            fetch: Arc::new(move |url| wait_for(art.fetch(url)).ok()),
            wake,
        };
        let used = background.picture.as_ref().map(|kept| kept.file.clone());
        let started = std::thread::Builder::new()
            .name("spotium-background".to_string())
            .spawn(move || {
                sweep(&work.folder, used.as_deref());
                work.run(&taken);
            });
        if let Err(error) = started {
            log::error!("backgrounds cannot be kept: {error}");
        }
        Self { orders, answers }
    }

    pub fn ask(&self, job: Job) {
        let _ = self.orders.send(Order::Job(job));
    }

    pub fn answers(&self) -> Vec<Answer> {
        self.answers.try_iter().collect()
    }

    /// Lets the last settings reach the disk.
    pub fn close(&self) {
        let (done, all) = mpsc::channel();
        let _ = self.orders.send(Order::Done(done));
        let _ = all.recv_timeout(Duration::from_secs(2));
    }
}

struct Work {
    folder: PathBuf,
    settings: PathBuf,
    answer: Sender<Answer>,
    fetch: Fetch,
    wake: Arc<Wake>,
}

impl Work {
    fn run(&self, orders: &Receiver<Order>) {
        let mut unsaved: Option<String> = None;
        loop {
            let order = if unsaved.is_some() {
                orders.recv_timeout(SETTINGS_REST)
            } else {
                orders.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            if let Ok(Order::Job(Job::Save(text))) = order {
                unsaved = Some(text);
                continue;
            }
            // Before anything else, so that no copy is deleted while the
            // file still names it.
            if let Some(text) = unsaved.take()
                && let Err(error) = fastframe_file::write(&self.settings, text.as_bytes())
            {
                log::warn!("the background's settings were not written: {error}");
            }
            match order {
                Ok(Order::Job(job)) => self.job(job),
                Ok(Order::Done(done)) => {
                    let _ = done.send(());
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn job(&self, job: Job) {
        match job {
            Job::Save(_) => {}
            Job::Keep { ticket, path } => {
                let kept = keep(&path, &self.folder);
                self.say(Answer::Kept { ticket, kept });
            }
            Job::Delete(file) => {
                if let Err(error) = std::fs::remove_file(self.folder.join(&file))
                    && error.kind() != ErrorKind::NotFound
                {
                    log::warn!("an old background picture was not deleted: {error}");
                }
            }
            Job::Look(file) => {
                let problem = problem(&self.folder.join(&file));
                self.say(Answer::Problem { file, problem });
            }
            Job::Cover(url) => self.cover(url),
        }
    }

    /// Apart from the rest, which must not wait for the network.
    fn cover(&self, url: String) {
        let (fetch, answer, wake) = (
            Arc::clone(&self.fetch),
            self.answer.clone(),
            Arc::clone(&self.wake),
        );
        let started = std::thread::Builder::new()
            .name("spotium-cover".to_string())
            .spawn(move || {
                let tones = fetch(&url)
                    .and_then(|bytes| decode(Cursor::new(bytes)).ok())
                    .map_or_else(Tones::default, |picture| tones(&picture));
                let _ = answer.send(Answer::Cover { url, tones });
                wake.wake();
            });
        if let Err(error) = started {
            log::warn!("a cover was not looked at: {error}");
        }
    }

    fn say(&self, answer: Answer) {
        let _ = self.answer.send(answer);
        self.wake.wake();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    /// A folder of the test's own, gone with it.
    struct Folder(PathBuf);

    impl Folder {
        fn new() -> Self {
            let name = format!("spotium-background-{:016x}", rand::random::<u64>());
            let folder = std::env::temp_dir().join(name);
            std::fs::create_dir_all(&folder).unwrap();
            Self(folder)
        }

        fn path(&self, name: &str) -> PathBuf {
            self.0.join(name)
        }

        fn copies(&self) -> PathBuf {
            self.path("copies")
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn grey(width: u32, height: u32, value: u8) -> DynamicImage {
        RgbImage::from_pixel(width, height, Rgb([value; 3])).into()
    }

    #[test]
    fn every_kind_of_picture_is_kept_and_needs_its_original_no_more() {
        let folder = Folder::new();
        for name in ["a.png", "a.jpg", "a.gif", "a.webp", "a.bmp", "a.tiff"] {
            let original = folder.path(name);
            grey(60, 40, 200).save(&original).unwrap();
            let kept = keep(&original, &folder.copies()).unwrap();
            std::fs::remove_file(&original).unwrap();
            assert_eq!((kept.width, kept.height), (60, 40), "{name}");
            let copy = read(&folder.copies().join(&kept.file)).unwrap();
            assert_eq!((copy.width(), copy.height()), (60, 40), "{name}");
            assert!((kept.tones.light - 200.0 / 255.0).abs() < 0.02, "{name}");
        }
    }

    #[test]
    fn a_large_picture_is_shrunk_once() {
        let folder = Folder::new();
        let original = folder.path("wide.png");
        grey(5_000, 1_000, 90).save(&original).unwrap();
        let kept = keep(&original, &folder.copies()).unwrap();
        assert_eq!((kept.width, kept.height), (3_840, 768));
        assert!(kept.file.ends_with(".jpg"));
    }

    #[test]
    fn a_see_through_picture_stays_so() {
        let folder = Folder::new();
        let original = folder.path("glass.png");
        let picture = RgbaImage::from_pixel(20, 20, Rgba([255, 0, 0, 90]));
        picture.save(&original).unwrap();
        let kept = keep(&original, &folder.copies()).unwrap();
        assert!(kept.file.ends_with(".png"));
        let copy = read(&folder.copies().join(&kept.file)).unwrap().to_rgba8();
        assert_eq!(copy.get_pixel(3, 3)[3], 90);
    }

    #[test]
    fn a_bad_file_is_refused_in_words_and_leaves_nothing() {
        let folder = Folder::new();
        let refuse = |name: &str| keep(&folder.path(name), &folder.copies()).unwrap_err();
        assert_eq!(refuse("nowhere.png"), NOT_THERE);
        std::fs::write(folder.path("words.png"), "not a picture").unwrap();
        assert_eq!(refuse("words.png"), NO_IMAGE);
        assert_eq!(refuse(""), NO_IMAGE);
        grey(300, 300, 9).save(folder.path("whole.png")).unwrap();
        let bytes = std::fs::read(folder.path("whole.png")).unwrap();
        std::fs::write(folder.path("half.png"), &bytes[..bytes.len() / 2]).unwrap();
        assert_eq!(refuse("half.png"), BROKEN);
        assert!(!folder.copies().exists());
    }

    #[test]
    fn a_picture_too_large_is_refused_before_it_is_decoded() {
        let folder = Folder::new();
        // Sparse, so it takes no room on the disk.
        let heavy = folder.path("heavy.png");
        File::create(&heavy).unwrap().set_len(MAX_FILE + 1).unwrap();
        assert_eq!(keep(&heavy, &folder.copies()).unwrap_err(), TOO_LARGE);
        // A header that promises 20,000 by 20,000 pixels, and nothing after.
        let mut bmp = Vec::new();
        bmp.extend(b"BM");
        bmp.extend([0; 8]);
        bmp.extend(54_u32.to_le_bytes());
        bmp.extend(40_u32.to_le_bytes());
        bmp.extend(20_000_i32.to_le_bytes());
        bmp.extend(20_000_i32.to_le_bytes());
        bmp.extend(1_u16.to_le_bytes());
        bmp.extend(24_u16.to_le_bytes());
        bmp.extend([0; 24]);
        std::fs::write(folder.path("vast.bmp"), bmp).unwrap();
        let vast = keep(&folder.path("vast.bmp"), &folder.copies());
        assert_eq!(vast.unwrap_err(), TOO_LARGE);
    }

    #[test]
    fn tones_are_those_of_large_parts() {
        let mut picture = RgbImage::from_pixel(256, 256, Rgb([0, 0, 0]));
        for (x, _, pixel) in picture.enumerate_pixels_mut() {
            if x > 100 {
                *pixel = Rgb([255, 255, 255]);
            }
        }
        let both = tones(&picture.into());
        assert_eq!((both.light, both.dark), (1.0, 0.0));
        let mut sparkle = RgbImage::from_pixel(3840, 120, Rgb([40, 40, 40]));
        sparkle.put_pixel(9, 9, Rgb([255, 255, 255]));
        assert!(tones(&sparkle.into()).light < 0.2);
    }

    #[test]
    fn a_copy_that_is_gone_and_one_that_is_damaged_are_told_apart() {
        let folder = Folder::new();
        assert_eq!(problem(&folder.path("picture-1.jpg")), MISSING);
        std::fs::write(folder.path("picture-1.jpg"), "?").unwrap();
        assert_eq!(problem(&folder.path("picture-1.jpg")), DAMAGED);
    }

    #[test]
    fn only_copies_nothing_points_at_are_swept() {
        let folder = Folder::new();
        for name in ["picture-1.jpg", "picture-2.png", "holiday.jpg"] {
            std::fs::write(folder.path(name), "x").unwrap();
        }
        sweep(&folder.0, Some("picture-2.png"));
        assert!(!folder.path("picture-1.jpg").exists());
        assert!(folder.path("picture-2.png").exists());
        assert!(folder.path("holiday.jpg").exists());
    }

    #[test]
    fn the_thread_keeps_saves_and_deletes_in_order() {
        let folder = Folder::new();
        let original = folder.path("a.png");
        grey(8, 8, 30).save(&original).unwrap();
        let (orders, taken) = mpsc::channel();
        let (answer, answers) = mpsc::channel();
        let work = Work {
            folder: folder.copies(),
            settings: folder.path("background.json"),
            answer,
            fetch: Arc::new(|_| None),
            wake: Arc::new(Wake::default()),
        };
        let path = original.clone();
        orders
            .send(Order::Job(Job::Keep { ticket: 1, path }))
            .unwrap();
        orders.send(Order::Job(Job::Save("1".to_string()))).unwrap();
        orders.send(Order::Job(Job::Save("2".to_string()))).unwrap();
        drop(orders);
        work.run(&taken);
        let Ok(Answer::Kept { ticket: 1, kept }) = answers.try_recv() else {
            panic!("no picture was kept");
        };
        let copy = folder.copies().join(kept.unwrap().file);
        assert!(copy.is_file());
        assert_eq!(std::fs::read(folder.path("background.json")).unwrap(), b"2");
        work.job(Job::Delete(
            copy.file_name().unwrap().to_string_lossy().into_owned(),
        ));
        assert!(!copy.exists());
        assert!(original.exists());
    }
}
