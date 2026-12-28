//! Album art: fetched once and kept on disk. A local file's cover is read
//! from the file itself (see [`crate::local_tags`]).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use sha1::{Digest, Sha1};

use crate::http::Http;

const MAX_ART_BYTES: usize = 8 * 1024 * 1024;

struct Inner {
    /// How many times each artwork has been discarded. A cache write started
    /// before a discard sees the count move and leaves the disk alone, so it
    /// cannot put the discarded bytes back.
    discards: Mutex<HashMap<String, u64>>,
    http: Http,
    runtime: tokio::runtime::Handle,
    cache_dir: PathBuf,
}

#[derive(Clone)]
pub struct ArtLoader {
    inner: Arc<Inner>,
}

impl ArtLoader {
    pub fn new(http: impl Into<Http>, runtime: tokio::runtime::Handle, cache_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&cache_dir);
        Self {
            inner: Arc::new(Inner {
                discards: Mutex::new(HashMap::new()),
                http: http.into(),
                runtime,
                cache_dir,
            }),
        }
    }

    /// Bytes for `url`, from disk or the network. Works from any executor:
    /// the request itself runs on the backend's runtime.
    pub async fn fetch(&self, url: &str) -> Result<Arc<[u8]>, String> {
        let (inner, url) = (Arc::clone(&self.inner), url.to_string());
        self.inner
            .runtime
            .spawn(async move { inner.fetch(&url).await })
            .await
            .unwrap_or_else(|error| Err(error.to_string()))
    }

    /// The file `url`'s artwork is cached in, once it is there. The cache is
    /// written atomically, so a file that is here at all is complete.
    pub fn cached_file(&self, url: &str) -> Option<PathBuf> {
        let path = self.inner.cache_path(url);
        std::fs::metadata(&path)
            .is_ok_and(|meta| meta.is_file() && meta.len() > 0)
            .then_some(path)
    }

    /// Forgets `url`'s artwork, so the next request downloads it again: for
    /// bytes that turned out not to decode.
    pub fn discard(&self, url: &str) {
        let mut discards = self
            .inner
            .discards
            .lock()
            .unwrap_or_else(|p| p.into_inner());
        *discards.entry(url.to_string()).or_default() += 1;
        let _ = std::fs::remove_file(self.inner.cache_path(url));
    }

    /// The colours of `url`'s cover, as [`art_palette`] reads them. Bytes
    /// that do not decode are discarded first, so the next read downloads
    /// the cover again rather than reading the same bytes.
    pub async fn palette(&self, url: &str) -> Result<Vec<[u8; 3]>, String> {
        let bytes = self.fetch(url).await?;
        let (art, url) = (self.clone(), url.to_string());
        self.inner
            .runtime
            .spawn_blocking(move || {
                let palette = art_palette(&bytes);
                if palette.is_err() {
                    art.discard(&url);
                }
                palette
            })
            .await
            .unwrap_or_else(|error| Err(error.to_string()))
    }

    pub fn clear_disk_cache(&self) -> std::io::Result<u64> {
        let mut removed = 0;
        for entry in std::fs::read_dir(&self.inner.cache_dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                removed += entry.metadata().map(|m| m.len()).unwrap_or(0);
                let _ = std::fs::remove_file(entry.path());
            }
        }
        Ok(removed)
    }
}

impl Inner {
    fn cache_path(&self, url: &str) -> PathBuf {
        let digest = Sha1::digest(url.as_bytes());
        let mut name = String::with_capacity(40);
        for byte in digest {
            use std::fmt::Write;
            let _ = write!(name, "{byte:02x}");
        }
        self.cache_dir.join(name)
    }

    async fn fetch(self: &Arc<Self>, url: &str) -> Result<Arc<[u8]>, String> {
        let path = self.cache_path(url);
        if let Some(file) = crate::local_tags::art_path(url) {
            return self.read_local(file, path).await;
        }
        let cached = tokio::task::spawn_blocking({
            let path = path.clone();
            move || std::fs::read(path).ok()
        })
        .await
        .ok()
        .flatten();
        let bytes: Arc<[u8]> = match cached {
            Some(bytes) if !bytes.is_empty() => Arc::from(bytes),
            _ => {
                // Read before asking: a discard while the request is out may
                // be of the same bad bytes this response brings.
                let discarded = self.discarded(url);
                let mut response = self
                    .http
                    .client()?
                    .get(url)
                    .send()
                    .await
                    .map_err(|error| error.to_string())?;
                if !response.status().is_success() {
                    return Err(format!("artwork request failed: {}", response.status()));
                }
                // Refuse oversized artwork as it arrives, not once it is all
                // in memory.
                if response
                    .content_length()
                    .is_some_and(|length| length > MAX_ART_BYTES as u64)
                {
                    return Err("artwork is too large".to_string());
                }
                let mut bytes = Vec::new();
                while let Some(chunk) = response.chunk().await.map_err(|error| error.to_string())? {
                    if bytes.len() + chunk.len() > MAX_ART_BYTES {
                        return Err("artwork is too large".to_string());
                    }
                    bytes.extend_from_slice(&chunk);
                }
                // The loader and file worker share one immutable payload.
                let bytes: Arc<[u8]> = Arc::from(bytes.as_ref());
                let inner = Arc::clone(self);
                let url = url.to_string();
                let payload = Arc::clone(&bytes);
                self.runtime
                    .spawn_blocking(move || inner.write_cache(&url, &payload, discarded));
                bytes
            }
        };
        Ok(bytes)
    }

    /// The cover embedded in the local file `file`, read afresh each time
    /// so a changed cover shows, and copied to the disk cache at `cache`
    /// for the desktop media controls, which want a picture file.
    async fn read_local(&self, file: PathBuf, cache: PathBuf) -> Result<Arc<[u8]>, String> {
        let picture = tokio::task::spawn_blocking(move || crate::local_tags::picture(&file))
            .await
            .ok()
            .flatten()
            .filter(|bytes| !bytes.is_empty() && bytes.len() <= MAX_ART_BYTES);
        let Some(picture) = picture else {
            return Err("the local file holds no cover".to_string());
        };
        let bytes: Arc<[u8]> = Arc::from(picture);
        let payload = Arc::clone(&bytes);
        self.runtime.spawn_blocking(move || {
            let temporary = cache.with_extension("part");
            if std::fs::write(&temporary, &payload).is_ok() {
                let _ = std::fs::rename(&temporary, &cache);
            }
        });
        Ok(bytes)
    }

    /// How many times `url`'s artwork has been discarded so far.
    fn discarded(&self, url: &str) -> u64 {
        self.discards
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .get(url)
            .copied()
            .unwrap_or(0)
    }

    /// Writes downloaded artwork to the disk cache, a temporary file of its
    /// own renamed into place, unless it was discarded after `discarded` was
    /// read: then the bytes were found not to decode and must not come back.
    fn write_cache(&self, url: &str, payload: &[u8], discarded: u64) {
        if let Some(temporary) = self.stage_cache(url, payload) {
            self.publish_cache(url, &temporary, discarded);
        }
    }

    /// Writes `payload` to a temporary file beside `url`'s cache file, one
    /// no other write shares, so a write found stale never removes or
    /// replaces another's bytes.
    fn stage_cache(&self, url: &str, payload: &[u8]) -> Option<PathBuf> {
        static WRITES: AtomicU64 = AtomicU64::new(0);
        let write = WRITES.fetch_add(1, Ordering::Relaxed);
        let temporary = self
            .cache_path(url)
            .with_extension(format!("{}-{write}.part", std::process::id()));
        if std::fs::write(&temporary, payload).is_ok() {
            Some(temporary)
        } else {
            let _ = std::fs::remove_file(&temporary);
            None
        }
    }

    /// Renames `temporary` into place as `url`'s cache file unless the
    /// artwork was discarded after `discarded` was read. A stale write, or
    /// one that cannot replace the cache file, removes its own file.
    fn publish_cache(&self, url: &str, temporary: &Path, discarded: u64) {
        let discards = self.discards.lock().unwrap_or_else(|p| p.into_inner());
        if discards.get(url).copied().unwrap_or(0) != discarded
            || std::fs::rename(temporary, self.cache_path(url)).is_err()
        {
            let _ = std::fs::remove_file(temporary);
        }
    }
}

/// The most colours [`art_palette`] reads from one cover.
const PALETTE_COLOURS: usize = 4;
/// The share of a cover a colour must hold, by the weight that favours vivid
/// mid-tones, to join its palette, so a few stray pixels colour nothing.
const PALETTE_SHARE: f32 = 0.06;
/// How far round the colour wheel two palette colours must be apart, as a
/// fraction of a turn.
const PALETTE_HUE_GAP: f32 = 1.0 / 12.0;

/// The colours that represent an album cover, at most four,
/// for the player bar's visualizer to sweep across. The first is the cover's
/// accent, suitable for tinting a dark or light surface: the most common
/// saturated hue, with its lightness pulled into a range that still reads as
/// a background. The rest are the cover's other hues, the most common first,
/// each far enough round the colour wheel from the ones before to tell apart;
/// its greys count as one colour. Empty for a cover with no colour to
/// give; an error when the bytes do not decode, so the cover can be
/// downloaded again.
pub fn art_palette(bytes: &[u8]) -> Result<Vec<[u8; 3]>, String> {
    let decoded =
        decode(bytes).map_err(|error| format!("the cover's bytes do not decode: {error}"))?;
    let Some(buckets) = art_buckets(&decoded) else {
        return Ok(Vec::new());
    };
    let total = buckets.iter().map(|(weight, _)| weight).sum::<u64>() as f32;
    // Each bucket joins the first group whose colour it cannot be told from,
    // so a hue spread over many nearby buckets is weighed as one.
    let mut groups: Vec<(u64, [u8; 3])> = Vec::new();
    for (weight, colour) in buckets {
        match groups
            .iter_mut()
            .find(|(_, group)| !distinct_colours(*group, colour))
        {
            Some(group) => group.0 += weight,
            None => groups.push((weight, colour)),
        }
    }
    // The accent leads whatever its group weighs: it is the colour the
    // interface is tinted with, and the visualizer's bass when it is a hue.
    groups[1..].sort_by_key(|(weight, _)| std::cmp::Reverse(*weight));
    let accent = groups[0].1;
    Ok(std::iter::once(accent)
        .chain(
            groups[1..]
                .iter()
                .filter(|(weight, _)| *weight as f32 >= total * PALETTE_SHARE)
                .map(|(_, colour)| *colour),
        )
        .take(PALETTE_COLOURS)
        .collect())
}

/// Whether `rgb` shows a hue rather than a grey: saturated enough, and light
/// enough that its hue shows.
pub fn has_hue([r, g, b]: [u8; 3]) -> bool {
    let (max, min) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
    max >= 48.0 && (max - min) / max >= 0.2
}

/// Whether a palette can tell two colours apart: two hues far enough round
/// the colour wheel, or a hue and a grey. Two greys are one colour, as the
/// visualizer would draw them.
fn distinct_colours(a: [u8; 3], b: [u8; 3]) -> bool {
    match (has_hue(a), has_hue(b)) {
        (true, true) => {
            let turn = (hue(a) - hue(b)).abs();
            turn.min(1.0 - turn) >= PALETTE_HUE_GAP
        }
        (false, false) => false,
        _ => true,
    }
}

/// `rgb`'s place on the colour wheel, as a fraction of a turn from red.
fn hue(rgb: [u8; 3]) -> f32 {
    let [r, g, b] = rgb.map(|channel| {
        // Undo the sRGB curve first: hues are compared as light mixes.
        let value = f32::from(channel) / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let range = max - min;
    if range <= 0.0 {
        return 0.0;
    }
    let sixth = if max == r {
        (g - b) / range
    } else if max == g {
        (b - r) / range + 2.0
    } else {
        (r - g) / range + 4.0
    };
    (sixth / 6.0).rem_euclid(1.0)
}

/// A cover's colours, heaviest first: its pixels in buckets of nearby
/// colours, each weighed toward vivid mid-tones so black borders and white
/// text lose, with the bucket's average colour.
fn art_buckets(decoded: &image::DynamicImage) -> Option<Vec<(u64, [u8; 3])>> {
    let small = decoded.thumbnail(48, 48).to_rgb8();
    let mut buckets: HashMap<(u8, u8, u8), (u64, [u64; 3])> = HashMap::new();
    for pixel in small.pixels() {
        let [r, g, b] = pixel.0;
        let (max, min) = (r.max(g).max(b) as f32, r.min(g).min(b) as f32);
        let saturation = if max == 0.0 { 0.0 } else { (max - min) / max };
        let lightness = (max + min) / 510.0;
        // Weight toward vivid mid-tones so black borders and white text lose.
        let weight = (1.0 + saturation * 6.0) * (1.0 - (lightness - 0.5).abs() * 1.4).max(0.05);
        let weight = (weight * 100.0) as u64;
        let key = (r >> 4, g >> 4, b >> 4);
        let bucket = buckets.entry(key).or_insert((0, [0, 0, 0]));
        bucket.0 += weight;
        bucket.1[0] += r as u64 * weight;
        bucket.1[1] += g as u64 * weight;
        bucket.1[2] += b as u64 * weight;
    }
    let mut buckets: Vec<_> = buckets
        .into_iter()
        .filter(|(_, (weight, _))| *weight > 0)
        .collect();
    // The key settles ties, so a cover always gives the same colours.
    buckets.sort_by(|(a_key, (a, _)), (b_key, (b, _))| b.cmp(a).then(a_key.cmp(b_key)));
    let buckets: Vec<_> = buckets
        .into_iter()
        .map(|(_, (weight, sum))| (weight, sum.map(|channel| (channel / weight) as u8)))
        .collect();
    (!buckets.is_empty()).then_some(buckets)
}

/// Decodes artwork, within the same bounds as every other decode here.
fn decode(bytes: &[u8]) -> Result<image::DynamicImage, String> {
    if bytes.len() > MAX_ART_BYTES {
        return Err("artwork is too large".to_string());
    }
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(colours: &[[u8; 3]]) -> Vec<u8> {
        let stripe = 16;
        let picture = image::RgbImage::from_fn(stripe * colours.len() as u32, 48, |x, _| {
            image::Rgb(colours[(x / stripe) as usize])
        });
        let mut bytes = std::io::Cursor::new(Vec::new());
        picture
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn a_hue_is_its_place_on_the_colour_wheel() {
        assert_eq!(hue([255, 0, 0]), 0.0);
        assert!((hue([0, 255, 0]) - 1.0 / 3.0).abs() < 1e-6);
        assert!((hue([0, 0, 255]) - 2.0 / 3.0).abs() < 1e-6);
        assert_eq!(hue([90, 90, 90]), 0.0);
    }

    #[test]
    fn a_palette_keeps_hues_that_differ_and_greys_give_no_error() {
        let palette = art_palette(&png(&[[220, 30, 40], [30, 60, 220]])).unwrap();
        assert_eq!(palette.len(), 2);
        assert!(palette.iter().all(|colour| has_hue(*colour)));
        assert!(art_palette(&png(&[[128, 128, 128]])).is_ok());
        assert!(art_palette(b"not a picture").is_err());
    }

    #[test]
    fn artwork_comes_from_disk_without_a_request_until_it_is_discarded() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .unwrap();
        let dir = std::env::temp_dir().join(format!("spotium-art-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let art = ArtLoader::new(
            Http::unavailable("offline".into()),
            runtime.handle().clone(),
            dir.clone(),
        );
        let url = "https://example.invalid/cover";
        assert!(runtime.block_on(art.fetch(url)).is_err());
        assert!(art.cached_file(url).is_none());
        art.inner.write_cache(url, b"cover", 0);
        assert_eq!(&*runtime.block_on(art.fetch(url)).unwrap(), b"cover");
        assert!(art.cached_file(url).is_some());
        art.discard(url);
        assert!(runtime.block_on(art.fetch(url)).is_err());
        // A download that began before the discard brings back the same bad
        // bytes, so it is not kept.
        art.inner.write_cache(url, b"cover", 0);
        assert!(art.cached_file(url).is_none());
        let _ = std::fs::remove_dir_all(dir);
    }
}
