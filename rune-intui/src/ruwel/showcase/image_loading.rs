//! The showcase's Image loading page (#645): three images from a fetcher with a set delay, a
//! Load and a Cancel button, and an event log. A cache panel (#627) shows the memory cache's
//! entries, bytes, hits and misses, with a Clear button: a second Load hits the cache, and shows
//! the images in the same frame, through the fast path. Below them, five sources decoded at the
//! size of their tile, with each one's source size and loaded size (#628). The loader runs the requests on its workers,
//! writes each result into its slot and wakes the window; the page's `poll` sees the slots'
//! revisions move and runs the view again.
//!
//! Jewel's standalone sample has no image loading page: Jewel's only Coil user is the Markdown
//! preview (`samples/standalone/.../markdown/MarkdownPreview.kt`). The page shows the loader's own
//! states instead, as #625 asks.
use crate::ruwel::button::button_tx;
use crate::ruwel::circular_progress::circular_progress_indicator;
use crate::ruwel::image::{
    ComponentRegistry, DataSource, EventListener, ExtraKey, FetchResult, Fetcher, FetcherFactory, ImageData, ImageLoader, ImageRequest, ImageSlot,
    ImageSource, ImageState, LoadError, MemoryCache, MemoryCacheStats, Options, RealMemoryCache, RuneDecoderFactory, Size, SizeSpec, SourceFetchResult,
    SuccessResult, ErrorResult, Vary, WakerRegistration,
};
use crate::ruwel::{ButtonKind, HasIx, Theme};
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

/// An image of `colour` that fades to white towards its bottom right corner.
fn gradient(colour: [u8; 3]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((SIDE * SIDE * 4) as usize);
    for y in 0..SIDE {
        for x in 0..SIDE {
            let t = (x + y) as f32 / (2 * SIDE) as f32 * 0.6;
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
        // The log shows the three delayed images only, not the sizing row.
        if matches!(&request.data, ImageData::Url(url) if url.starts_with("size://")) {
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
        let &(_, _, colour, delay) = IMAGES.iter().find(|(_, n, _, _)| n.eq_ignore_ascii_case(wanted))?;
        Some(Box::new(DelayFetcher { images: self.images.clone(), hold: self.hold.clone(), colour, delay: Duration::from_millis(delay), options: options.clone() }))
    }
    fn identity(&self) -> Option<String> { Some("showcase.delay".into()) }
}

impl Fetcher for DelayFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let step = Duration::from_millis(10);
        let mut waited = Duration::ZERO;
        let hold = cfg!(not(target_arch = "wasm32")) && self.hold.load(Ordering::Relaxed);
        while waited < self.delay || hold {
            if self.options.cancel.is_cancelled() {
                return Err(LoadError::Cancelled);
            }
            rune::task::sleep(step);
            waited += step;
        }
        let image = self.images.rgba(SIDE, SIDE, gradient(self.colour));
        Ok(Some(FetchResult::Image { image, is_sampled: false, data_source: DataSource::Network }))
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
    /// The window's waker, for Rune's image cache: on the web a decode ends after the worker.
    cache_waker: Arc<Mutex<Option<Waker>>>,
    log: SharedLog,
    round: u32,
    /// What the view last showed: the log's total, each slot's revision and the cache's stats.
    seen: (u64, [u64; 8], MemoryCacheStats),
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
        let components = ComponentRegistry::new()
            .add_fetcher_factory(DelayFetchers { images: images.clone(), hold: hold.clone() })
            .add_fetcher_factory(SizeFetchers)
            .add_decoder_factory(RuneDecoderFactory::new(images));
        let cache = Arc::new(RealMemoryCache::default());
        let loader = ImageLoader::builder()
            .memory_cache(cache.clone())
            .components(components)
            .event_listener(Arc::new(LogListener(log.clone())))
            .max_workers(WORKERS)
            .build();
        ImageLoadingState { loader, cache, slots: Default::default(), size_slots: Default::default(), cache_waker, log, round: 0, seen: Default::default(), registration: None, hold }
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
    }

    /// The bare page's scene: waits until the sizing row loaded.
    pub fn show_sizes(&mut self) {
        self.load_sizes();
        self.settle(|s| s.size_slots.iter().all(|slot| matches!(slot.state(), ImageState::Success { .. } | ImageState::Error { .. })));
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

    /// Empties the memory cache, so the next Load fetches again.
    pub fn clear_cache(&self) { self.cache.clear() }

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
        self.hold.store(cfg!(not(target_arch = "wasm32")) && matches!(stage, Stage::Loading), Ordering::Relaxed);
        self.show_sizes();
        self.load();
        match stage {
            Stage::Loading => self.settle(|s| s.slots[..2].iter().all(|slot| matches!(slot.state(), ImageState::Loading { .. }))),
            Stage::Done => self.settle(|s| s.slots.iter().all(|slot| matches!(slot.state(), ImageState::Success { .. }))),
            Stage::Cached => {
                self.settle(|s| s.slots.iter().all(|slot| matches!(slot.state(), ImageState::Success { .. })));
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
    }

    #[cfg(target_arch = "wasm32")]
    fn settle(&self, _: impl Fn(&Self) -> bool) {}

    pub fn log_lines(&self) -> Vec<String> { self.log.0.lock().unwrap_or_else(|e| e.into_inner()).lines.iter().cloned().collect() }

    /// The poll hook: true when a slot or the log moved since the last poll.
    pub fn poll(&mut self) -> bool {
        let total = self.log.0.lock().unwrap_or_else(|e| e.into_inner()).total;
        let seen = (total, std::array::from_fn(|i| self.slots.get(i).unwrap_or_else(|| &self.size_slots[i - 3]).revision()), self.cache.stats());
        std::mem::replace(&mut self.seen, seen) != seen
    }
}

fn caption(t: &Theme, s: impl Into<String>) -> El { text(s.into()).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info) }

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
        .child(text(name).font(t.body()).rounded_lines().trim_lines().color(t.content_color))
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
    let mut tile = col().w(128.0).gap(4.0).child(preview).child(text(name).font(t.body()).rounded_lines().trim_lines().color(t.content_color));
    for line in lines {
        tile = tile.child(caption(t, line));
    }
    tile
}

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
        log = log.child(text(line).font(t.body()).rounded_lines().trim_lines().color(t.content_color));
    }
    let stats = state.cache.stats();
    let cache = row().gap(16.0).items_center()
        .child(text(format!(
            "Memory cache: {} entries, {} KiB of {} MiB, {} hits, {} misses",
            stats.strong_entries + stats.weak_entries, stats.bytes / 1024, stats.max_bytes >> 20, stats.hits, stats.misses
        )).key("sc_img_cache").font(t.body()).rounded_lines().trim_lines().color(t.content_color))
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
}
