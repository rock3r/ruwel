//! The showcase's Image loading page (#645): three images from a fetcher with a set delay, a
//! Load and a Cancel button, and an event log. A cache panel (#627) shows the memory cache's
//! entries, bytes, hits and misses, with a Clear button: a second Load hits the cache, and shows
//! the images in the same frame, through the fast path. Below them, five sources decoded at the
//! size of their tile, with each one's source size and loaded size (#628). The next row loads one
//! image of each local kind through the built-in fetchers (#630): a file, bytes, a `data:` URL and
//! an embedded resource. Another row loads three images with the pixel transformations that a
//! picker selects (#709). Then a list of Markdown image sources and what the source resolver
//! makes of each (#643). The network row loads images from the network (#631), only when its
//! button is pressed or its scene is shown; in tests, stand-ins answer its URLs. The last one (#629) loads
//! an account's image into two slots with one fetch, lists the work in flight, and switches the
//! account. A row before the accounts asks for the browser's cookies, with and without the
//! partition that they need (#637). The loader runs the requests on its workers, writes each result into its slot and
//! wakes the window; the page's `poll` sees the slots' revisions move and runs the view again.
//!
//! Jewel's standalone sample has no image loading page: Jewel's only Coil user is the Markdown
//! preview (`samples/standalone/.../markdown/MarkdownPreview.kt`). The page shows the loader's own
//! states instead, as #625 asks.
use crate::ruwel::button::button_tx;
use crate::ruwel::circular_progress::circular_progress_indicator;
use crate::ruwel::image::{
    ImageSourceResolver,
    Bitmap, ComponentRegistry, DataSource, DefaultImageSourceResolver, EventListener, ExtraKey, FetchResult, Fetcher, FetcherFactory, ImageData, ImageLoader, ImageRequest, ImageSlot,
    ImageSource, ImageState, InFlight, LoadError, MemoryCache, MemoryCacheStats, Options, RealMemoryCache, ResourceFetcherFactory, RuneDecoderFactory, Size, SizeSpec, SourceFetchResult,
    SuccessResult, ErrorResult, Transformation, Vary, WakerRegistration, WebCredentials,
};
use crate::ruwel::{ButtonKind, HasIx, Theme, segmented_control};
use rune::{El, Image, ImageCache, SurfaceFit, Waker, col, el, row, text};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The page's images: a key, a name, a colour and the fetcher's delay.
pub const IMAGES: [(&str, &str, [u8; 3], u64); 3] = [
    ("sc_img_red", "Red", [0xE5, 0x53, 0x53], 600),
    ("sc_img_green", "Green", [0x4C, 0xAF, 0x50], 1200),
    ("sc_img_blue", "Blue", [0x35, 0x74, 0xF0], 1800),
];
/// How many log lines the page shows.
const LOG_LINES: usize = 10;
/// The side of each image in pixels: 64 points at 2x, so it never stretches.
const SIDE: u32 = 128;

/// A square image of `colour`, `side` pixels wide, that fades to white towards its bottom right corner.
pub(super) fn gradient(side: u32, colour: [u8; 3]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let t = (x + y) as f32 / (2 * side) as f32 * 0.6;
            rgba.extend(colour.map(|c| (c as f32 + (255.0 - c as f32) * t).round() as u8));
            rgba.push(255);
        }
    }
    rgba
}

/// The sizing row's sources: a key, a name, and whether the request animates and has a maximum
/// size. Each loads at its tile's size, 64 points at 2x.
pub const SIZES: [(&str, &str, bool, Option<u32>); 5] = [
    ("sc_img_size_png", "Landscape PNG", false, None),
    ("sc_img_size_jpeg", "Rotated JPEG", false, None),
    ("sc_img_size_svg", "2048 px SVG", false, None),
    ("sc_img_size_gif", "Animated GIF", true, None),
    ("sc_img_size_gif_max", "GIF over max", true, Some(64)),
];

/// The encoded bytes of the sizing row's source `index`.
fn size_source(index: usize) -> Vec<u8> {
    let encode = |img: image::DynamicImage, format| {
        let mut out = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut out), format).expect("encode");
        out
    };
    match index {
        0 => encode(image::RgbaImage::from_fn(640, 360, |x, _| image::Rgba([0x35, 0x74, (x * 255 / 640) as u8, 255])).into(), image::ImageFormat::Png),
        1 => {
            // Stored 480 × 320, with EXIF orientation 6: upright, it is 320 × 480.
            let jpeg = encode(image::RgbImage::from_fn(480, 320, |x, _| image::Rgb([0x4C, (x * 255 / 480) as u8, 0x50])).into(), image::ImageFormat::Jpeg);
            let tiff: [u8; 26] = [b'M', b'M', 0, 42, 0, 0, 0, 8, 0, 1, 0x01, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0];
            let mut out = jpeg[..2].to_vec();
            out.extend([0xFF, 0xE1, 0, (2 + 6 + tiff.len()) as u8]);
            out.extend_from_slice(b"Exif\0\0");
            out.extend_from_slice(&tiff);
            out.extend_from_slice(&jpeg[2..]);
            out
        }
        2 => br##"<svg xmlns="http://www.w3.org/2000/svg" width="2048" height="1024" viewBox="0 0 2048 1024"><rect width="2048" height="1024" fill="#E55353"/><circle cx="512" cy="512" r="400" fill="#fff"/></svg>"##.to_vec(),
        _ => {
            let mut out = Vec::new();
            {
                let mut gif = image::codecs::gif::GifEncoder::new(&mut out);
                gif.set_repeat(image::codecs::gif::Repeat::Infinite).expect("repeat");
                for colour in [[0xE5, 0x53, 0x53], [0x4C, 0xAF, 0x50], [0x35, 0x74, 0xF0]] {
                    let frame = image::RgbaImage::from_pixel(96, 96, image::Rgba([colour[0], colour[1], colour[2], 255]));
                    gif.encode_frame(image::Frame::from_parts(frame, 0, 0, image::Delay::from_numer_denom_ms(500, 1))).expect("frame");
                }
            }
            out
        }
    }
}

/// The local data row: a key, a name and a caption for each kind (#630).
pub const LOCAL: [(&str, &str); 4] = [
    ("sc_img_local_file", "File (JPEG)"),
    ("sc_img_local_bytes", "Bytes (PNG)"),
    ("sc_img_local_data", "data: URL (SVG)"),
    ("sc_img_local_resource", "Resource (SVG)"),
];
/// The network row: a key, a name and a URL. The second URL redirects, and the third is missing.
pub const REMOTE: [(&str, &str, &str); 3] = [
    ("sc_img_remote_webp", "WebP", "https://www.gstatic.com/webp/gallery/4.webp"),
    ("sc_img_remote_svg", "SVG, redirected", "https://www.rust-lang.org/static/images/rust-logo-blk.svg"),
    ("sc_img_remote_missing", "Missing", "https://www.gstatic.com/webp/gallery/none.webp"),
];
/// The HTTP cache policies that the network row's switch picks.
#[cfg(not(target_arch = "wasm32"))]
pub const POLICIES: [(&str, &str, crate::ruwel::image::HttpCachePolicy); 2] = [
    ("sc_img_policy_default", "Default", crate::ruwel::image::HttpCachePolicy::Default),
    ("sc_img_policy_cache_control", "Cache-Control", crate::ruwel::image::HttpCachePolicy::CacheControl),
];

/// The showcase's disk cache, in its cache folder. One per process: the store keeps others out.
#[cfg(not(target_arch = "wasm32"))]
fn disk_cache() -> Option<crate::ruwel::image::DiskStore> {
    static STORE: std::sync::OnceLock<Option<crate::ruwel::image::DiskStore>> = std::sync::OnceLock::new();
    STORE.get_or_init(|| crate::ruwel::image::DiskStore::in_app_cache_dir("ruwel-showcase").ok()).clone()
}

/// The accounts: a name, the colour of its image and the key of each of its two views.
pub const ACCOUNTS: [(&str, [u8; 3], [&str; 2]); 2] = [
    ("Ann", [0x95, 0x5A, 0xE0], ["sc_img_ann_1", "sc_img_ann_2"]),
    ("Bob", [0xF2, 0x8C, 0x28], ["sc_img_bob_1", "sc_img_bob_2"]),
];
/// The account image's URL, the same for every account. The server tells them apart by the
/// `Authorization` header.
const ACCOUNT_URL: &str = "demo://account";
/// The account image's delay, in milliseconds.
const ACCOUNT_DELAY: u64 = 1200;
/// The resource the row loads: the showcase's own app icon, embedded in the binary.
const RESOURCE: &str = "ruwel.svg";

/// The local data row's requests, in [`LOCAL`]'s order. The file is the rotated JPEG of the sizing
/// row, written to the temporary folder. On the web there are no files: a path is a URL there (#637).
fn local_requests() -> [ImageData; 4] {
    // `std::env::temp_dir` panics on the web, so the web request names a plain path that the file
    // fetcher declines there.
    #[cfg(target_arch = "wasm32")]
    let file = std::path::PathBuf::from("ruwel-showcase-local-data.jpg");
    #[cfg(not(target_arch = "wasm32"))]
    let file = {
        let file = std::env::temp_dir().join("ruwel-showcase-local-data.jpg");
        let _ = std::fs::write(&file, size_source(1));
        file
    };
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64" viewBox="0 0 64 64"><circle cx="32" cy="32" r="28" fill="#4CAF50"/><path d="M20 33l8 8 16-18" stroke="#fff" stroke-width="6" fill="none"/></svg>"##;
    let data_url = format!("data:image/svg+xml,{}", svg.replace('%', "%25").replace('#', "%23").replace('<', "%3C").replace('>', "%3E").replace('"', "%22"));
    [ImageData::Path(file), size_source(0).into(), data_url.into(), ImageData::Resource(RESOURCE.into())]
}

/// The transformation picker's choices: a key and a name.
pub const TRANSFORMS: [(&str, &str); 4] = [("sc_img_tf_none", "None"), ("sc_img_tf_gray", "Grayscale"), ("sc_img_tf_blur", "Blur"), ("sc_img_tf_both", "Both")];
/// The cookie picker's choices: a key and a name, in [`CREDENTIALS`]'s order.
const COOKIES: [(&str, &str); 3] = [("sc_img_cookies_omit", "Omit"), ("sc_img_cookies_same_origin", "SameOrigin"), ("sc_img_cookies_include", "Include")];
const CREDENTIALS: [WebCredentials; 3] = [WebCredentials::Omit, WebCredentials::SameOrigin, WebCredentials::Include];
/// The cookie row's tiles: a key and a name.
const COOKIE_TILES: [(&str, &str); 2] = [("sc_img_cookies_named", "With a partition"), ("sc_img_cookies_unnamed", "No partition")];

/// The transformed row's tile keys, for the first three sources of the sizing row.
const TRANSFORMED: [&str; 3] = ["sc_img_tf_png", "sc_img_tf_jpeg", "sc_img_tf_svg"];

/// The transformations of the picker's choice `index`.
fn transformations(index: usize) -> Vec<Arc<dyn Transformation>> {
    match index {
        1 => vec![Arc::new(Grayscale)],
        2 => vec![Arc::new(Blur)],
        3 => vec![Arc::new(Grayscale), Arc::new(Blur)],
        _ => Vec::new(),
    }
}

struct Grayscale;
impl Transformation for Grayscale {
    fn cache_key(&self) -> String { "showcase.grayscale".into() }
    fn transform(&self, mut input: Bitmap, _: Size) -> Bitmap {
        for p in input.rgba.as_chunks_mut::<4>().0 {
            let luma = (p[0] as f32 * 0.2126 + p[1] as f32 * 0.7152 + p[2] as f32 * 0.0722).round() as u8;
            p[..3].fill(luma);
        }
        input
    }
}

/// A box blur, across and then down, for the page's opaque images.
struct Blur;
impl Blur {
    const RADIUS: i32 = 6;
}
impl Transformation for Blur {
    fn cache_key(&self) -> String { format!("showcase.blur:{}", Self::RADIUS) }
    fn transform(&self, mut input: Bitmap, _: Size) -> Bitmap {
        let (w, h, r) = (input.width as i32, input.height as i32, Self::RADIUS);
        for (dx, dy) in [(1, 0), (0, 1)] {
            let from = input.rgba.clone();
            for (i, out) in input.rgba.iter_mut().enumerate() {
                let (x, y, c) = (i as i32 / 4 % w, i as i32 / 4 / w, i % 4);
                let at = |k: i32| ((y + k * dy).clamp(0, h - 1) * w + (x + k * dx).clamp(0, w - 1)) as usize * 4 + c;
                *out = ((-r..=r).map(|k| from[at(k)] as i32).sum::<i32>() / (2 * r + 1)) as u8;
            }
        }
        input
    }
}

/// Fetches `size://<index>` as the encoded bytes of that sizing source.
struct SizeFetchers;
struct SizeFetcher(usize);
impl FetcherFactory for SizeFetchers {
    fn create(&self, data: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        let index: usize = url.strip_prefix("size://")?.parse().ok()?;
        (index < SIZES.len()).then(|| Box::new(SizeFetcher(index)) as Box<dyn Fetcher>)
    }
    fn identity(&self) -> Option<String> { Some("showcase.sizes".into()) }
}
impl Fetcher for SizeFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let mime = (self.0 == 2).then(|| "image/svg+xml".to_string());
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(size_source(self.0).into()), mime_type: mime, data_source: DataSource::Memory, vary: Vary::None })))
    }
}

/// Answers the network row's URLs in tests, which stay off the network: a PNG, an SVG and a 404.
#[cfg(test)]
struct RemoteStandIns;
#[cfg(test)]
struct RemoteStandIn(usize);
#[cfg(test)]
impl FetcherFactory for RemoteStandIns {
    fn create(&self, data: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        let index = REMOTE.iter().position(|(_, _, remote)| url.as_str() == *remote)?;
        Some(Box::new(RemoteStandIn(index)))
    }
    fn identity(&self) -> Option<String> { Some("showcase.remote-stand-ins".into()) }
}
#[cfg(test)]
impl Fetcher for RemoteStandIn {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let (source, mime) = match self.0 {
            0 => (size_source(0), None),
            1 => (size_source(2), Some("image/svg+xml".to_string())),
            _ => return Err(LoadError::HttpStatus(404)),
        };
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(source.into()), mime_type: mime, data_source: DataSource::Network, vary: Vary::None })))
    }
}

/// The page's loader runs two requests at once, so the third waits in the queue.
const WORKERS: usize = 2;

/// The event log, shared with the loader's listener. Its waker wakes the window when a line lands.
#[derive(Default)]
struct Log {
    lines: VecDeque<String>,
    /// Every line ever written, so the page can tell that the log moved.
    total: u64,
    started: Option<rune::time::Instant>,
    waker: Option<Waker>,
}

#[derive(Clone, Default)]
struct SharedLog(Arc<Mutex<Log>>);

impl SharedLog {
    fn push(&self, request: &ImageRequest, event: &str) {
        // The log shows the three delayed images only, not the sizing and local data rows.
        if !matches!(&request.data, ImageData::Url(url) if url.starts_with("demo://")) {
            return;
        }
        let waker = {
            let mut log = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let started = *log.started.get_or_insert_with(rune::time::now);
            let ms = rune::time::now().saturating_duration_since(started).as_millis();
            log.lines.push_back(format!("{ms:>6} ms  {:<5}  {event}", name(request)));
            while log.lines.len() > LOG_LINES {
                log.lines.pop_front();
            }
            log.total += 1;
            log.waker.clone()
        };
        if let Some(wake) = waker {
            wake();
        }
    }
}

/// The image's name, from its URL `demo://<name>`.
fn name(request: &ImageRequest) -> String {
    match &request.data {
        ImageData::Url(url) => url.trim_start_matches("demo://").split('/').next().unwrap_or("").to_string(),
        other => format!("{other:?}"),
    }
}

/// A data source as the page writes it.
fn source_name(source: DataSource) -> &'static str {
    match source {
        DataSource::MemoryCache => "memory cache",
        DataSource::Memory => "memory",
        DataSource::Disk => "disk",
        DataSource::Network => "network",
    }
}

/// Each Load is a new request for the same URL: the round is an extra, which is part of the
/// request's equality but not of its memory cache key. So a second Load hits the cache.
const ROUND: ExtraKey<u32> = ExtraKey::new("showcase.round", || 0);

/// Writes the events the page shows. It runs on the loader's workers.
struct LogListener(SharedLog);
impl EventListener for LogListener {
    fn on_start(&self, r: &ImageRequest) { self.0.push(r, "onStart") }
    fn fetch_start(&self, r: &ImageRequest, _: &dyn Fetcher, _: &Options) { self.0.push(r, "fetchStart") }
    fn fetch_end(&self, r: &ImageRequest, _: &dyn Fetcher, _: &Options, _: Option<&FetchResult>) { self.0.push(r, "fetchEnd") }
    fn on_success(&self, r: &ImageRequest, s: &SuccessResult) { self.0.push(r, &format!("onSuccess ({})", source_name(s.data_source))) }
    fn on_error(&self, r: &ImageRequest, e: &ErrorResult) { self.0.push(r, &format!("onError: {}", e.error)) }
    fn on_cancel(&self, r: &ImageRequest) { self.0.push(r, "onCancel") }
}

/// Fetches `demo://<name>` after the image's delay, as a solid image of its colour. It
/// sleeps in short steps and stops early when the request is cancelled.
struct DelayFetchers {
    images: Arc<ImageCache>,
    /// Set by the Loading scene on native: fetches wait until they are cancelled, so the scene holds
    /// still. Never set on the web (see `stage`).
    hold: Arc<AtomicBool>,
}
struct DelayFetcher {
    images: Arc<ImageCache>,
    hold: Arc<AtomicBool>,
    colour: [u8; 3],
    delay: Duration,
    options: Options,
}

impl FetcherFactory for DelayFetchers {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        let wanted = url.strip_prefix("demo://")?.split('/').next()?;
        let (colour, delay) = if data == &ImageData::Url(ACCOUNT_URL.into()) {
            let (_, account) = options.headers().iter().find(|(name, _)| name.eq_ignore_ascii_case("authorization"))?;
            (ACCOUNTS.iter().find(|(name, ..)| name == account)?.1, ACCOUNT_DELAY)
        } else {
            let &(_, _, colour, delay) = IMAGES.iter().find(|(_, n, _, _)| n.eq_ignore_ascii_case(wanted))?;
            (colour, delay)
        };
        Some(Box::new(DelayFetcher { images: self.images.clone(), hold: self.hold.clone(), colour, delay: Duration::from_millis(delay), options: options.clone() }))
    }
    fn identity(&self) -> Option<String> { Some("showcase.delay".into()) }
}

impl Fetcher for DelayFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let step = Duration::from_millis(10);
        let mut waited = Duration::ZERO;
        #[cfg(not(target_arch = "wasm32"))]
        let start = std::time::Instant::now();
        let hold = cfg!(not(target_arch = "wasm32")) && self.hold.load(Ordering::Relaxed);
        while waited < self.delay || hold {
            if self.options.cancel.is_cancelled() {
                return Err(LoadError::Cancelled);
            }
            rune::task::sleep(step);
            // A busy computer ends each sleep late. The web has no clock here, and its sleeps are right enough.
            #[cfg(not(target_arch = "wasm32"))]
            { waited = start.elapsed() }
            #[cfg(target_arch = "wasm32")]
            { waited += step }
        }
        let image = self.images.rgba(SIDE, SIDE, gradient(SIDE, self.colour));
        Ok(Some(FetchResult::Image { image, is_sampled: false, data_source: DataSource::Network }))
    }
}

/// True when `slot` changes no more until its next request: its request ended, and Rune knows the
/// size of its image, which the tiles show. The state alone does not say it: a slot keeps its last
/// image while its next request waits in the queue (#793).
fn ended(slot: &ImageSlot) -> bool {
    slot.request_handle().is_some_and(|h| h.is_disposed())
        && match slot.state() {
            ImageState::Success { image, .. } => image.size().is_some(),
            ImageState::Error { .. } => true,
            _ => false,
        }
}

/// A state of the page for the showcase's scenes.
#[derive(Clone, Copy, Debug)]
pub enum Stage {
    Loading,
    Done,
    /// Loaded twice: the second Load hits the memory cache.
    Cached,
    Cancelled,
    /// Two equal requests share one fetch.
    Merged,
}

/// The page's loader, its three slots and its log. Building it starts no thread: the workers start
/// with the first request.
pub struct ImageLoadingState {
    pub loader: ImageLoader,
    /// The loader's memory cache, for the cache panel.
    pub cache: Arc<RealMemoryCache>,
    pub slots: [ImageSlot; 3],
    /// The sizing row's slots.
    pub size_slots: [ImageSlot; 5],
    /// The local data row's slots, in [`LOCAL`]'s order.
    pub local_slots: [ImageSlot; 4],
    /// The transformed row's slots.
    pub transform_slots: [ImageSlot; 3],
    /// The picker's choice, an index into [`TRANSFORMS`].
    pub transform: usize,
    /// The cookie row's slots: with a partition, and without.
    pub cookie_slots: [ImageSlot; 2],
    /// The cookie picker's choice, an index into [`CREDENTIALS`].
    pub cookies: usize,
    /// The network row's slots, in [`REMOTE`]'s order.
    pub remote_slots: [ImageSlot; 3],
    /// The slots of the account's two views.
    pub account_slots: [ImageSlot; 2],
    /// The index in [`ACCOUNTS`].
    pub account: usize,
    /// The index in [`POLICIES`].
    pub policy: usize,
    /// True once the network row opened the disk cache: the page opens it at its first network
    /// load, not when it is built.
    pub disk: bool,
    /// The window's waker, for Rune's image cache: on the web a decode ends after the worker.
    cache_waker: Arc<Mutex<Option<Waker>>>,
    log: SharedLog,
    round: u32,
    /// What the view last showed: the log's total, each slot's revision, the cache's stats and the
    /// work in flight.
    seen: (u64, [u64; 22], MemoryCacheStats, Vec<InFlight>),
    registration: Option<WakerRegistration>,
    hold: Arc<AtomicBool>,
}

impl Default for ImageLoadingState {
    fn default() -> Self {
        let log = SharedLog::default();
        let hold = Arc::new(AtomicBool::new(false));
        let cache_waker: Arc<Mutex<Option<Waker>>> = Arc::default();
        let wake = cache_waker.clone();
        let images = Arc::new(ImageCache::new(Arc::new(move || {
            if let Some(w) = wake.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                w();
            }
        })));
        let components = ComponentRegistry::new();
        #[cfg(test)]
        let components = components.add_fetcher_factory(RemoteStandIns);
        let components = components
            .add_fetcher_factory(DelayFetchers { images: images.clone(), hold: hold.clone() })
            .add_fetcher_factory(SizeFetchers)
            .add_fetcher_factory(ResourceFetcherFactory::new().add(RESOURCE, &include_bytes!("app-icons/ruwel.svg")[..]))
            .add_decoder_factory(RuneDecoderFactory::new(images));
        let cache = Arc::new(RealMemoryCache::default());
        let loader = ImageLoader::builder()
            .memory_cache(cache.clone())
            .components(components)
            .event_listener(Arc::new(LogListener(log.clone())))
            .max_workers(WORKERS)
            .build();
        ImageLoadingState { loader, cache, slots: Default::default(), size_slots: Default::default(), local_slots: Default::default(), transform_slots: Default::default(), transform: 0, cookie_slots: Default::default(), cookies: 2, remote_slots: Default::default(), account_slots: Default::default(), account: 0, policy: 0, disk: false, cache_waker, log, round: 0, seen: Default::default(), registration: None, hold }
    }
}

impl ImageLoadingState {
    /// Registers the window's waker with the loader, as each window does in its `AppSpec::setup`.
    pub fn register(&mut self, waker: Waker) {
        self.log.0.lock().unwrap_or_else(|e| e.into_inner()).waker = Some(waker.clone());
        *self.cache_waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker.clone());
        self.registration = Some(self.loader.register_waker(waker));
        self.load_sizes();
    }

    /// Loads the sizing row, each source at its tile's size: 64 points at 2x, so 128 px. A slot that
    /// already has its request starts nothing.
    pub fn load_sizes(&self) {
        for (i, (slot, (_, _, animate, max))) in self.size_slots.iter().zip(SIZES).enumerate() {
            let mut request = ImageRequest::new(format!("size://{i}")).size(SizeSpec::Fixed(Size::new(SIDE, SIDE))).animate(animate);
            if let Some(max) = max {
                request = request.max_size(Size::new(max, max));
            }
            self.loader.load_into(slot, request);
        }
        for (slot, data) in self.local_slots.iter().zip(local_requests()) {
            self.loader.load_into(slot, ImageRequest::new(data).size(SizeSpec::Fixed(Size::new(SIDE, SIDE))));
        }
        self.load_transformed();
        self.load_cookies();
    }

    /// Loads the cookie row with the picker's choice. The fetcher is the sizing row's, which sends
    /// nothing: the rule about the partition is the loader's.
    fn load_cookies(&self) {
        let request = ImageRequest::new("size://0").size(SizeSpec::Fixed(Size::new(SIDE, SIDE))).web_credentials(CREDENTIALS[self.cookies]);
        self.loader.load_into(&self.cookie_slots[0], request.clone().partition("account-42"));
        self.loader.load_into(&self.cookie_slots[1], request);
    }

    /// Picks the cookies at `index` of [`CREDENTIALS`].
    pub fn pick_cookies(&mut self, index: usize) {
        self.cookies = index;
        self.load_cookies();
    }

    /// Loads the transformed row with the picker's transformations.
    fn load_transformed(&self) {
        for (i, slot) in self.transform_slots.iter().enumerate() {
            let request = ImageRequest::new(format!("size://{i}")).size(SizeSpec::Fixed(Size::new(SIDE, SIDE)));
            self.loader.load_into(slot, request.transformations(transformations(self.transform)));
        }
    }

    /// Picks the transformations at `index` of [`TRANSFORMS`].
    pub fn pick_transform(&mut self, index: usize) {
        self.transform = index;
        self.load_transformed();
    }

    /// The bare page's scene: waits until the sizing row loaded.
    pub fn show_sizes(&mut self) {
        self.load_sizes();
        self.settle(|s| s.size_slots.iter().chain(&s.local_slots).chain(&s.transform_slots).chain(&s.cookie_slots).all(ended));
        self.poll();
    }

    /// Loads the three images again, each under a new generation of its slot. Images that the
    /// memory cache has show at once.
    pub fn load(&mut self) {
        self.round += 1;
        for (slot, (_, name, _, _)) in self.slots.iter().zip(IMAGES) {
            self.loader.load_into(slot, ImageRequest::new(format!("demo://{}", name.to_lowercase())).extra(&ROUND, self.round));
        }
    }

    /// Loads the network row, each time as a new request, so a loaded image comes from the memory
    /// cache, or from the disk cache once the memory cache is empty. The first load opens the disk
    /// cache.
    pub fn load_remote(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.open_disk();
        self.round += 1;
        for (slot, (_, _, url)) in self.remote_slots.iter().zip(REMOTE) {
            self.loader.load_into(slot, ImageRequest::new(url).size(SizeSpec::Fixed(Size::new(SIDE, SIDE))).extra(&ROUND, self.round));
        }
    }

    /// Loads the account's image into its two views. The requests are equal, so they share a fetch.
    pub fn load_account(&mut self) {
        self.round += 1;
        for slot in &self.account_slots {
            let request = ImageRequest::new(ACCOUNT_URL).header("Authorization", ACCOUNTS[self.account].0).extra(&ROUND, self.round);
            self.loader.load_into(slot, request);
        }
    }

    /// Loads the other account's image into the same views. Its request is in another partition, so
    /// the views clear at once.
    pub fn switch_account(&mut self) {
        self.account = (self.account + 1) % ACCOUNTS.len();
        self.load_account();
    }

    /// Empties the memory cache, so the next Load fetches again.
    pub fn clear_cache(&self) { self.cache.clear() }

    /// Picks the HTTP cache policy at `index` of [`POLICIES`]. It is a setting of the loader, so the
    /// page builds a new one, with the same memory and disk caches.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn pick_policy(&mut self, index: usize) {
        self.policy = index;
        self.rebuild_loader();
    }

    /// Opens the disk cache, once.
    #[cfg(not(target_arch = "wasm32"))]
    fn open_disk(&mut self) {
        if !self.disk {
            self.disk = true;
            self.rebuild_loader();
        }
    }

    /// The network scene: empties the disk cache, loads the network row, empties the memory cache
    /// and loads the row again, from the disk.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn show_network(&mut self) {
        self.open_disk();
        self.clear_disk();
        for _ in 0..2 {
            self.clear_cache();
            self.load_remote();
            self.settle(|s| s.remote_slots.iter().all(ended));
        }
        self.poll();
    }

    /// Builds the loader again with the policy and, once the network row opened it, the disk cache.
    #[cfg(not(target_arch = "wasm32"))]
    fn rebuild_loader(&mut self) {
        let mut builder = self.loader.new_builder().http(crate::ruwel::image::HttpSettings::new().cache_policy(POLICIES[self.policy].2));
        if let Some(store) = disk_cache().filter(|_| self.disk) {
            builder = builder.disk_cache(store);
        }
        self.loader = builder.build();
        let waker = self.log.0.lock().unwrap_or_else(|e| e.into_inner()).waker.clone();
        if let Some(waker) = waker {
            self.registration = Some(self.loader.register_waker(waker));
        }
    }

    /// Fetches the network row into the disk cache, without decoding it or filling the memory
    /// cache (#636). The next load of the row then comes from the disk.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn preload_to_disk(&mut self) {
        self.open_disk();
        for (_, _, url) in REMOTE {
            self.loader.preload_to_disk(ImageRequest::new(url).size(SizeSpec::Fixed(Size::new(SIDE, SIDE))));
        }
    }

    /// Empties the disk cache, so the next network load fetches again once the memory cache is
    /// empty too.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn clear_disk(&self) {
        if let Some(store) = self.loader.disk_cache() {
            let _ = store.clear();
        }
    }

    /// Cancels the requests that have not ended.
    pub fn cancel(&self) {
        for slot in &self.slots {
            slot.cancel();
        }
    }

    pub fn is_loading(&self) -> bool { self.slots.iter().any(|s| matches!(s.state(), ImageState::Loading { .. }) || s.request_handle().is_some_and(|h| !h.is_disposed())) }

    /// The showcase's scenes: `Loading` waits until the first two images load and the third waits
    /// in the queue, and holds them there until they are cancelled; `Done` until all three loaded; `Cancelled` cancels right after Load, and waits
    /// for the cancel events. On the web, where nothing may wait, the scene shows what it has.
    pub fn stage(&mut self, stage: Stage) {
        // Native only. On the web, Rune's tasks run on the browser's thread, so a held fetch would
        // never give it back: the web scene shows the real loading run instead.
        self.hold.store(cfg!(not(target_arch = "wasm32")) && matches!(stage, Stage::Loading | Stage::Merged), Ordering::Relaxed);
        self.show_sizes();
        if !matches!(stage, Stage::Merged) {
            self.load();
        }
        match stage {
            Stage::Merged => {
                self.load_account();
                self.settle(|s| s.loader.in_flight().iter().any(|f| f.requests == 2));
            }
            Stage::Loading => self.settle(|s| s.slots[..2].iter().all(|slot| matches!(slot.state(), ImageState::Loading { .. }))),
            Stage::Done => self.settle(|s| s.slots.iter().all(|slot| matches!(slot.state(), ImageState::Success { .. }))),
            Stage::Cached => {
                // Wait until Rune has the pixels too: the memory cache does not reuse an image
                // whose size it cannot read yet.
                self.settle(|s| s.slots.iter().all(|slot| matches!(slot.state(), ImageState::Success { image, .. } if image.size().is_some())));
                self.load();
                self.settle(|s| s.log_lines().iter().filter(|l| l.ends_with("(memory cache)")).count() == 3);
            }
            Stage::Cancelled => {
                self.cancel();
                self.settle(|s| s.log_lines().iter().filter(|l| l.ends_with("onCancel")).count() == 3);
            }
        }
        self.poll();
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn settle(&self, done: impl Fn(&Self) -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while !done(self) && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!cfg!(test) || done(self), "the scene did not settle in 10 s");
    }

    #[cfg(target_arch = "wasm32")]
    fn settle(&self, _: impl Fn(&Self) -> bool) {}

    pub fn log_lines(&self) -> Vec<String> { self.log.0.lock().unwrap_or_else(|e| e.into_inner()).lines.iter().cloned().collect() }

    /// The poll hook: true when a slot or the log moved since the last poll.
    pub fn poll(&mut self) -> bool {
        let total = self.log.0.lock().unwrap_or_else(|e| e.into_inner()).total;
        let slots: Vec<&ImageSlot> = self.slots.iter().chain(&self.size_slots).chain(&self.local_slots).chain(&self.transform_slots).chain(&self.cookie_slots).chain(&self.remote_slots).chain(&self.account_slots).collect();
        let seen = (total, std::array::from_fn(|i| slots[i].revision()), self.cache.stats(), self.loader.in_flight());
        let moved = self.seen != seen;
        self.seen = seen;
        moved
    }
}

/// The Markdown image sources the page resolves (#643): one of each capability.
const SOURCES: [&str; 6] = ["https://example.com/cat.png", "file:///tmp/cat.png", RESOURCE, "/Users/me/cat.png", "images/cat.png", "../cat.png"];

/// What a source resolves to, as the table shows it.
fn resolved(data: Option<ImageData>) -> String {
    match data {
        Some(ImageData::Url(url)) => format!("URL {url}"),
        Some(ImageData::Path(path)) => format!("path {}", path.display()),
        Some(ImageData::Resource(name)) => format!("resource {name}"),
        Some(_) => "other".into(),
        None => "not resolved".into(),
    }
}

/// The Markdown image sources: each source, and what the default resolver and one with a root of
/// `/docs/guide` make of it, both with the page's resources.
fn sources_table(t: &Theme) -> El {
    let resources = ResourceFetcherFactory::new().add(RESOURCE, &b""[..]);
    let default = DefaultImageSourceResolver::new(DefaultImageSourceResolver::default_capabilities(), false).with_resources(&resources);
    let rooted = DefaultImageSourceResolver::with_root("/docs/guide", false).with_resources(&resources);
    let line = |s: String, colour| text(s).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(colour);
    let mut table = col().key("sc_img_sources").gap(12.0).items_start();
    for source in SOURCES {
        table = table.child(col().gap(2.0).items_start()
            .child(line(source.into(), t.content_color))
            .child(line(format!("Default: {}", resolved(default.resolve(source))), t.global_colors.text.info))
            .child(line(format!("With a root folder: {}", resolved(rooted.resolve(source))), t.global_colors.text.info)));
    }
    table
}

fn caption(t: &Theme, s: impl Into<String>) -> El { text(s.into()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.global_colors.text.info) }

/// One image's tile: the image, a spinner while it loads, or the word for its state.
fn tile(t: &Theme, key: &'static str, name: &'static str, snapshot: Option<&crate::ruwel::image::SlotSnapshot>, queued: bool) -> El {
    let back = if t.is_dark { t.palette.gray(3) } else { t.palette.gray(12) };
    let state = snapshot.map(|s| &s.state);
    let (status, image): (&str, Option<&Image>) = match state {
        None | Some(ImageState::Empty) if queued => ("Queued", None),
        None | Some(ImageState::Empty) => ("Not loaded", None),
        Some(ImageState::Loading { .. }) => ("Loading", None),
        Some(ImageState::Success { image, data_source: DataSource::MemoryCache, .. }) => ("From cache", Some(image)),
        Some(ImageState::Success { image, .. }) => ("Done", Some(image)),
        Some(ImageState::Error { .. }) => ("Failed", None),
        Some(ImageState::Cancelled) => ("Cancelled", None),
    };
    let mut preview = el().key(key).role("img").label(format!("{name}: {status}")).size(64.0, 64.0).radius(4.0).center()
        .border(1.0, t.global_colors.borders.normal);
    preview = match image {
        Some(image) => preview.pixels_fit(image.pixels(), SurfaceFit::Fill),
        None => preview.fill(back),
    };
    if matches!(state, Some(ImageState::Loading { .. })) {
        preview = preview.child(circular_progress_indicator(t));
    }
    col().w(96.0).gap(4.0)
        .child(preview)
        .child(text(name).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
        .child(caption(t, status))
}

/// One sizing tile: the image fitted into 64 points, its source size and its loaded size.
fn size_tile(t: &Theme, key: &'static str, name: &'static str, snapshot: Option<&crate::ruwel::image::SlotSnapshot>) -> El {
    let back = if t.is_dark { t.palette.gray(3) } else { t.palette.gray(12) };
    let mut preview = el().key(key).role("img").size(64.0, 64.0).radius(4.0).center().border(1.0, t.global_colors.borders.normal).fill(back);
    let mut lines = Vec::new();
    match snapshot.map(|s| &s.state) {
        Some(ImageState::Success { image, source_size, is_still_frame, .. }) => {
            preview = preview.pixels_fit(image.pixels(), SurfaceFit::Fit);
            if let Some([w, h]) = source_size {
                lines.push(format!("Source {w} × {h}"));
            }
            if let Some([w, h]) = image.size() {
                lines.push(format!("Loaded {w} × {h}"));
            }
            if *is_still_frame {
                lines.push("First frame".into());
            } else if snapshot.and_then(|s| s.request.as_ref()).is_some_and(|r| r.extras.get(&crate::ruwel::image::ANIMATE)) {
                lines.push("Plays".into());
            }
        }
        Some(ImageState::Error { error, .. }) => lines.push(format!("Failed: {error}")),
        _ => lines.push("Loading".into()),
    }
    let preview = preview.label(format!("{name}: {}", lines.join(", ")));
    let mut tile = col().w(128.0).gap(4.0).child(preview).child(text(name).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color));
    for line in lines {
        tile = tile.child(caption(t, line));
    }
    tile
}

/// One tile of the local data row or the network row: the image, where it came from and its loaded size.
fn local_tile(t: &Theme, key: &'static str, name: &'static str, snapshot: Option<&crate::ruwel::image::SlotSnapshot>) -> El {
    let back = if t.is_dark { t.palette.gray(3) } else { t.palette.gray(12) };
    let mut preview = el().key(key).role("img").size(64.0, 64.0).radius(4.0).center().border(1.0, t.global_colors.borders.normal).fill(back);
    let mut lines = Vec::new();
    match snapshot.map(|s| &s.state) {
        Some(ImageState::Success { image, data_source, .. }) => {
            preview = preview.pixels_fit(image.pixels(), SurfaceFit::Fit);
            lines.push(format!("From {}", source_name(*data_source)));
            if let Some([w, h]) = image.size() {
                lines.push(format!("Loaded {w} × {h}"));
            }
        }
        Some(ImageState::Error { .. }) if cfg!(target_arch = "wasm32") && key == LOCAL[0].0 => lines.push("No files on the web".into()),
        Some(ImageState::Error { error, .. }) => lines.push(format!("Failed: {error}")),
        Some(ImageState::Empty) => lines.push("Not loaded".into()),
        _ => lines.push("Loading".into()),
    }
    let preview = preview.label(format!("{name}: {}", lines.join(", ")));
    let mut tile = col().w(128.0).gap(4.0).child(preview).child(text(name).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color));
    for line in lines {
        tile = tile.child(caption(t, line).wrap());
    }
    tile
}

/// The disk cache's entries and bytes, the policy switch and the clear button. Not on the web, which
/// has no disk cache.
#[cfg(not(target_arch = "wasm32"))]
fn disk_panel<S: HasIx>(s: &S, state: &ImageLoadingState, t: &Theme, get: fn(&mut S) -> &mut ImageLoadingState) -> El {
    let buttons = POLICIES.map(|(key, name, _)| (key, name));
    let picker = segmented_control(s, t, "sc_img_policy", &buttons, state.policy, true, move |s: &mut S, i| get(s).pick_policy(i));
    let (line, any) = match state.loader.disk_cache() {
        Some(store) => (format!("Disk cache: {} entries, {} bytes", store.len(), store.size()), !store.is_empty()),
        None => ("Disk cache: opens at the first load from the network".to_owned(), false),
    };
    col().gap(8.0).items_start()
        .child(caption(t, "HTTP cache policy: Default always uses a stored response, Cache-Control follows the server's headers.").wrap().w(420.0))
        .child(picker)
        .child(text(line).key("sc_img_disk").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
        .child(row().gap(8.0)
            .child(button_tx(s, t, "sc_img_preload_disk", "Preload to disk", ButtonKind::Outlined, true, move |s: &mut S, tx| {
                tx.instant();
                get(s).preload_to_disk();
            }))
            .child(button_tx(s, t, "sc_img_clear_disk", "Clear disk cache", ButtonKind::Outlined, any, move |s: &mut S, tx| {
                tx.instant();
                get(s).clear_disk();
            })))
}

#[cfg(target_arch = "wasm32")]
fn disk_panel<S: HasIx>(_: &S, _: &ImageLoadingState, _: &Theme, _: fn(&mut S) -> &mut ImageLoadingState) -> El { el() }

/// The Image loading page.
pub fn page<S: HasIx>(s: &S, state: &ImageLoadingState, t: &Theme, get: fn(&mut S) -> &mut ImageLoadingState) -> El {
    let snapshots: Vec<_> = state.slots.iter().map(ImageSlot::try_snapshot).collect();
    let mut tiles = row().gap(16.0);
    for (i, (key, name, _, _)) in IMAGES.into_iter().enumerate() {
        let queued = state.slots[i].request_handle().is_some_and(|h| !h.is_disposed());
        tiles = tiles.child(tile(t, key, name, snapshots[i].as_ref(), queued));
    }
    let mut sizes = col().gap(16.0);
    for chunk in state.size_slots.iter().zip(SIZES).collect::<Vec<_>>().chunks(3) {
        let mut line = row().gap(16.0).items_start();
        for (slot, (key, name, _, _)) in chunk {
            line = line.child(size_tile(t, key, name, slot.try_snapshot().as_ref()));
        }
        sizes = sizes.child(line);
    }
    let mut local = col().gap(16.0);
    for chunk in state.local_slots.iter().zip(LOCAL).collect::<Vec<_>>().chunks(3) {
        let mut line = row().gap(16.0).items_start();
        for (slot, (key, name)) in chunk {
            line = line.child(local_tile(t, key, name, slot.try_snapshot().as_ref()));
        }
        local = local.child(line);
    }
    let mut transformed = row().gap(16.0).items_start();
    for (i, slot) in state.transform_slots.iter().enumerate() {
        transformed = transformed.child(size_tile(t, TRANSFORMED[i], SIZES[i].1, slot.try_snapshot().as_ref()));
    }
    let picker = segmented_control(s, t, "sc_img_tf", &TRANSFORMS, state.transform, true, move |s: &mut S, i| get(s).pick_transform(i));
    let cookie_picker = segmented_control(s, t, "sc_img_cookies", &COOKIES, state.cookies, true, move |s: &mut S, i| get(s).pick_cookies(i));
    let mut cookies = row().gap(16.0).items_start();
    for (slot, (key, name)) in state.cookie_slots.iter().zip(COOKIE_TILES) {
        cookies = cookies.child(local_tile(t, key, name, slot.try_snapshot().as_ref()));
    }
    let mut remote = row().gap(16.0).items_start();
    for (slot, (key, name, _)) in state.remote_slots.iter().zip(REMOTE) {
        remote = remote.child(local_tile(t, key, name, slot.try_snapshot().as_ref()));
    }
    let (account, _, keys) = ACCOUNTS[state.account];
    let mut views = row().gap(16.0);
    for (slot, key) in state.account_slots.iter().zip(keys) {
        let queued = slot.request_handle().is_some_and(|h| !h.is_disposed());
        views = views.child(tile(t, key, account, slot.try_snapshot().as_ref(), queued));
    }
    // As many lines as the loader has workers, so the page keeps its height.
    let mut flights = col().key("sc_img_flights").gap(2.0);
    let in_flight = state.loader.in_flight();
    for i in 0..state.loader.max_workers() {
        let line = match in_flight.get(i) {
            Some(flight) => {
                let what = match &flight.data {
                    ImageData::Url(url) if url.starts_with("demo://") => url.as_str(),
                    _ => "other images",
                };
                format!("{what}: {} request{}", flight.requests, if flight.requests == 1 { "" } else { "s" })
            }
            None if i == 0 => "Nothing in flight".into(),
            None => " ".into(),
        };
        flights = flights.child(text(line).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color));
    }
    let web = cfg!(target_arch = "wasm32");
    let network = if web { "Network: off on the web. gstatic.com and rust-lang.org do not let other sites read their images (no CORS headers), so the browser would refuse them." } else { "Network: the button loads a WebP, an SVG behind a redirect, and an image that is missing, from gstatic.com and rust-lang.org." };
    let loading = state.is_loading();
    let buttons = row().gap(8.0)
        .child(button_tx(s, t, "sc_img_load", "Load", ButtonKind::Default, true, move |s: &mut S, tx| {
            tx.instant();
            get(s).load();
        }))
        .child(button_tx(s, t, "sc_img_cancel", "Cancel", ButtonKind::Outlined, loading, move |s: &mut S, tx| {
            tx.instant();
            get(s).cancel();
        }));
    let mut log = col().key("sc_img_log").w(420.0).h(LOG_LINES as f32 * 18.0 + 16.0).padding(8.0).gap(2.0).radius(4.0)
        .border(1.0, t.global_colors.borders.normal);
    let lines = state.log_lines();
    if lines.is_empty() {
        log = log.child(caption(t, "Press Load. The loader's events show here."));
    }
    for line in lines {
        log = log.child(text(line).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color));
    }
    let stats = state.cache.stats();
    let cache = col().gap(8.0).items_start()
        .child(text(format!(
            "Memory cache: {} entries, {} bytes of {} MiB, {} hits, {} misses",
            stats.strong_entries + stats.weak_entries, stats.bytes, stats.max_bytes >> 20, stats.hits, stats.misses
        )).key("sc_img_cache").font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).color(t.content_color))
        .child(button_tx(s, t, "sc_img_clear", "Clear cache", ButtonKind::Outlined, stats.strong_entries + stats.weak_entries > 0, move |s: &mut S, tx| {
            tx.instant();
            get(s).clear_cache();
        }));
    col().gap(16.0).items_start()
        .child(caption(t, format!(
            "The fetcher waits 0.6, 1.2 and 1.8 s. The loader runs {} requests at once, so Blue waits in the queue. Cancel stops what has not ended.",
            state.loader.max_workers())).wrap().w(420.0))
        .child(tiles)
        .child(buttons)
        .child(cache)
        .child(caption(t, "Event log"))
        .child(log)
        .child(caption(t, "Size resolution: each source loads at its tile's size, 128 px at 2x, with Fit and Exact precision. The GIF over max has a maximum size of 64 px.").wrap().w(420.0))
        .child(sizes)
        .child(caption(t, "Local data: a file, bytes, a data: URL and an embedded resource, through the loader's built-in fetchers. None of them uses the network.").wrap().w(420.0))
        .child(local)
        .child(caption(t, "Transformations: the request changes the decoded pixels. Each choice has its own entry in the memory cache.").wrap().w(420.0))
        .child(picker)
        .child(transformed)
        .child(caption(t, "Markdown image sources: what a source in ![alt](source) resolves to. The default resolver takes URIs, the app's resources and absolute paths; one with a root folder, here /docs/guide, also takes relative paths.").wrap().w(420.0))
        .child(sources_table(t))
        .child(caption(t, network).wrap().w(420.0))
        .child(remote)
        .child(button_tx(s, t, "sc_img_remote", "Load from the network", ButtonKind::Outlined, !web, move |s: &mut S, tx| {
            tx.instant();
            get(s).load_remote();
        }))
        .child(disk_panel(s, state, t, get))
        .child(caption(t, "Cookies on the web: a request can ask the browser to send its cookies, to the page's own origin or to every origin. Ruwel cannot see them, so it asks for a partition that names the account. Without one the request fails, on the desktop too. These images are made here, and send no cookies.").wrap().w(420.0))
        .child(cookie_picker)
        .child(cookies)
        .child(caption(t, if web { "Accounts: both views make the same request. Switch account clears them at once, and no account gets another's image." } else { "Accounts: both views make the same request at once, so they share one fetch. Switch account clears them at once, and no account gets another's image." }).wrap().w(420.0))
        .child(views)
        .child(row().gap(8.0)
            .child(button_tx(s, t, "sc_img_account_load", "Load both", ButtonKind::Outlined, true, move |s: &mut S, tx| {
                tx.instant();
                get(s).load_account();
            }))
            .child(button_tx(s, t, "sc_img_account_switch", "Switch account", ButtonKind::Outlined, true, move |s: &mut S, tx| {
                tx.instant();
                get(s).switch_account();
            })))
        .child(caption(t, "In flight"))
        .child(flights)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cookie row shows the rule: with cookies, only the request with a partition loads (#637).
    #[test]
    fn a_request_with_cookies_loads_only_with_a_partition() {
        let mut state = ImageLoadingState::default();
        for (index, unnamed_loads) in [(0, true), (1, false), (2, false)] {
            state.pick_cookies(index);
            state.settle(|s| s.cookie_slots.iter().all(ended));
            let loads = state.cookie_slots.each_ref().map(|slot| matches!(slot.state(), ImageState::Success { .. }));
            assert_eq!(loads, [true, unnamed_loads], "{}", COOKIES[index].1);
        }
    }

    /// The network scene loads its row twice. It is set up only when the second load ended, not
    /// while a slot still shows the first one's image (#793): the page would change its height later.
    #[test]
    fn the_network_scene_waits_for_its_second_load() {
        for _ in 0..50 {
            let mut state = ImageLoadingState::default();
            state.show_network();
            let slots = state.remote_slots.each_ref().map(|slot| slot.state());
            let [ImageState::Success { image: webp, .. }, ImageState::Success { image: svg, .. }, ImageState::Error { .. }] = &slots else { panic!("{slots:?}") };
            assert!(webp.size().is_some() && svg.size().is_some(), "the tiles show the images' sizes");
        }
    }
}
