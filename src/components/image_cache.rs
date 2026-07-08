//! Decoding and caching of images for the [`image`](super::image::image) widget.
//!
//! Decoding a file is expensive and the UI tree is rebuilt every frame, so decoded
//! images are cached by path (the widget stores only the path). Pixels are kept as
//! `Arc<Decoded>` so a cache hit is a cheap clone.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use super::image_source::ImageSource;

/// A decoded image: RGBA pixels row-major, `width * height * 4` bytes.
pub(crate) struct Decoded {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Decoded {
    /// The pixel at `(x, y)` as `(r, g, b, a)`, or fully transparent if out of range.
    pub fn pixel(&self, x: u32, y: u32) -> (u8, u8, u8, u8) {
        if x >= self.width || y >= self.height {
            return (0, 0, 0, 0);
        }
        let index = ((y * self.width + x) * 4) as usize;
        match self.rgba.get(index..index + 4) {
            Some([red, green, blue, alpha]) => (*red, *green, *blue, *alpha),
            _ => (0, 0, 0, 0),
        }
    }
}

/// Cache of decoded images by path. `None` marks a path that failed to decode, so
/// a broken path is not re-read every frame.
static CACHE: Mutex<Option<HashMap<String, Option<Arc<Decoded>>>>> = Mutex::new(None);

/// Get the decoded image for `source`, decoding and caching it on first use.
/// Returns `None` if the file cannot be read or the bytes cannot be decoded.
pub(crate) fn get(source: &ImageSource) -> Option<Arc<Decoded>> {
    let key = source.cache_key();
    let mut guard = match CACHE.lock() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    };
    let cache = guard.get_or_insert_with(HashMap::new);
    if let Some(entry) = cache.get(&key) {
        return entry.clone();
    }
    let decoded = decode(source).map(Arc::new);
    cache.insert(key, decoded.clone());
    decoded
}

/// Decode an image (from disk or memory) into RGBA pixels.
fn decode(source: &ImageSource) -> Option<Decoded> {
    let image = match source {
        ImageSource::Path(path) => image::open(path).ok()?,
        ImageSource::Bytes(bytes) => image::load_from_memory(bytes).ok()?,
    }
    .into_rgba8();
    let (width, height) = image.dimensions();
    Some(Decoded { width, height, rgba: image.into_raw() })
}

/// Clear the decoded-image cache (called when the engine stops).
pub(crate) fn clear() {
    if let Ok(mut guard) = CACHE.lock() {
        *guard = None;
    }
}
