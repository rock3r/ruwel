//! IntelliJ Platform icons, read from the official icons JAR the way Jewel's newer icon path
//! does: a key is a new-UI path such as `expui/general/settings.svg`, and the dark theme uses
//! the `_dark` sibling (`expui/general/settings_dark.svg`). As in Jewel, a missing `_dark` file
//! is an error, not a fall-back to the light one. Size variants (`@20x20`), stroke variants and
//! colour patching are not implemented yet.
use rune::{El, Image, ImageCache, Waker, el};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

mod embedded { include!(concat!(env!("OUT_DIR"), "/icons_gen.rs")); }

/// Jewel's PathImageResourceLocation rule for the dark variant.
pub fn variant_path(path: &str, dark: bool) -> String {
    match (dark, path.strip_suffix(".svg")) { (true, Some(stem)) => format!("{stem}_dark.svg"), _ => path.to_string() }
}

/// Where icon SVG bytes come from.
pub trait IconSource { fn bytes(&self, path: &str) -> Option<Arc<[u8]>>; }

/// The icons listed in `icons.txt`, embedded at build time from the official JAR. Works on web.
pub struct Embedded;
impl IconSource for Embedded {
    fn bytes(&self, path: &str) -> Option<Arc<[u8]>> {
        embedded::EMBEDDED.iter().find(|(p, _)| *p == path).map(|(_, b)| Arc::from(*b))
    }
}

/// Any icon, read on demand from an IntelliJ Platform icons JAR on disk (native only).
#[cfg(not(target_arch = "wasm32"))]
pub struct Jar(std::sync::Mutex<zip::ZipArchive<std::fs::File>>);
#[cfg(not(target_arch = "wasm32"))]
impl Jar {
    pub fn open(path: impl AsRef<std::path::Path>) -> std::io::Result<Jar> {
        let archive = zip::ZipArchive::new(std::fs::File::open(path)?).map_err(std::io::Error::other)?;
        Ok(Jar(std::sync::Mutex::new(archive)))
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl IconSource for Jar {
    fn bytes(&self, path: &str) -> Option<Arc<[u8]>> {
        use std::io::Read;
        let mut archive = self.0.lock().ok()?;
        let mut entry = archive.by_name(path).ok()?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).ok()?;
        Some(Arc::from(bytes))
    }
}

/// Rasterizes icons through Rune's image cache and keeps the handles alive between frames.
pub struct Icons {
    cache: ImageCache,
    sources: Vec<Box<dyn IconSource>>,
    loaded: RefCell<HashMap<(String, u32, u32), Image>>,
}

impl Icons {
    /// Embedded icons first, then (natively) the JAR that setup.sh fetched, if it is there.
    pub fn new(waker: Waker) -> Icons {
        let mut sources: Vec<Box<dyn IconSource>> = vec![Box::new(Embedded)];
        #[cfg(not(target_arch = "wasm32"))]
        if let Ok(jar) = Jar::open(concat!(env!("CARGO_MANIFEST_DIR"), "/../vendor/icons/icons-263.7307.200.jar")) {
            sources.push(Box::new(jar));
        }
        Icons { cache: ImageCache::new(waker), sources, loaded: RefCell::new(HashMap::new()) }
    }

    /// The SVG bytes for `path` in the given theme, or None when the JAR has no such file.
    pub fn bytes(&self, path: &str, dark: bool) -> Option<Arc<[u8]>> {
        let p = variant_path(path, dark);
        self.sources.iter().find_map(|s| s.bytes(&p))
    }

    /// An element `size` points square showing the icon. Empty while it decodes, or if missing.
    pub fn icon(&self, path: &str, dark: bool, size: f32, scale: f32) -> El {
        let key = (variant_path(path, dark), size.to_bits(), scale.to_bits());
        let mut loaded = self.loaded.borrow_mut();
        let image = match loaded.get(&key) {
            Some(i) => Some(i.clone()),
            None => self.bytes(path, dark).map(|b| {
                let i = self.cache.svg(b, size, scale);
                loaded.insert(key, i.clone());
                i
            }),
        };
        match image { Some(i) => el().size(size, size).pixels(i.pixels()), None => el().size(size, size) }
    }
}
