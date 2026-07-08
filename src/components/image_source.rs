//! Where an [`image`](super::image::image) gets its bytes: a file on disk, or a
//! `'static` byte slice compiled into the binary (`include_bytes!`).

/// The source of an image's encoded bytes.
#[derive(Debug, Clone)]
pub(crate) enum ImageSource {
    /// A path read from disk (decoded + cached by path). Right for image viewers and
    /// any picture chosen at runtime.
    Path(String),
    /// Bytes already in memory, typically `include_bytes!("logo.png")` - the asset is
    /// compiled into the binary, so nothing has to ship alongside it.
    Bytes(&'static [u8]),
}

impl ImageSource {
    /// A stable cache key. Paths key by string; embedded bytes key by their address
    /// and length (a `'static` slice keeps the same address for the whole run), so
    /// the decode is cached without hashing the whole blob.
    pub(crate) fn cache_key(&self) -> String {
        match self {
            ImageSource::Path(path) => path.clone(),
            ImageSource::Bytes(bytes) => format!("\0bytes:{:p}:{}", *bytes, bytes.len()),
        }
    }
}

impl PartialEq for ImageSource {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (ImageSource::Path(a), ImageSource::Path(b)) => a == b,
            // Compare embedded slices by identity (address + length), not content:
            // the same `'static` asset is the same image, and this stays cheap.
            (ImageSource::Bytes(a), ImageSource::Bytes(b)) => {
                std::ptr::eq(a.as_ptr(), b.as_ptr()) && a.len() == b.len()
            }
            _ => false,
        }
    }
}

impl Eq for ImageSource {}
