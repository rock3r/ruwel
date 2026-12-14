//! The showcase's Images page (#634): what `async_image` does, after Coil's own samples
//! (`samples/shared/.../MainScreen.kt` is a grid too). A grid that loads at its tiles' size, in two
//! pages, with a button that preloads the next one into the memory cache (#636), then
//! a slow image, one that fails until Retry, and one with no data. Last, an image that fades in
//! (#635), with a switch for the crossfade and a button that loads it again.
//!
//! The page's fetcher draws its images, after a delay, so it needs no network.
use super::image_loading::gradient;
use crate::ruwel::button::button_tx;
use crate::ruwel::checkbox::checkbox;
use crate::ruwel::circular_progress::circular_progress_indicator;
use crate::ruwel::image::{
    AsyncImage, CachePolicy, ComponentRegistry, DataSource, FetchResult, Fetcher, FetcherFactory, ImageData, ImageLoader, ImageRequest, ImageSlots, ImageState, LoadError, Options,
    Precision, Scale, Size, SizeSpec, WakerRegistration, async_image,
};
use crate::ruwel::{ButtonKind, HasIx, Icons, Theme};
use rune::{El, ImageCache, Waker, col, el, row, text};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

/// The grid's images, as the keys of their tiles.
const GRID: [&str; 8] = ["sc_images_0", "sc_images_1", "sc_images_2", "sc_images_3", "sc_images_4", "sc_images_5", "sc_images_6", "sc_images_7"];
/// The grid's second page.
const NEXT: [&str; 8] = ["sc_images_8", "sc_images_9", "sc_images_10", "sc_images_11", "sc_images_12", "sc_images_13", "sc_images_14", "sc_images_15"];
const PAGES: [[&str; 8]; 2] = [GRID, NEXT];
const COLOURS: [[u8; 3]; 8] =
    [[0xE5, 0x53, 0x53], [0xE0, 0x8A, 0x3C], [0xC9, 0xA6, 0x2B], [0x4C, 0xAF, 0x50], [0x2A, 0x9D, 0x8F], [0x35, 0x74, 0xF0], [0x7A, 0x5C, 0xD6], [0xC2, 0x55, 0x9D]];
const SLOW: &str = "sc_images_slow";
const FAILING: &str = "sc_images_failing";
const EMPTY: &str = "sc_images_empty";
const FADE: &str = "sc_images_fade";
/// The side of a tile's image, in points.
const TILE: f32 = 96.0;
/// The side of an image in pixels: the tile's at 2x, so it never stretches.
const SIDE: u32 = 192;

/// How the page's fetcher behaves.
#[derive(Default)]
struct Switches {
    /// The Loading scene, on native: a fetch waits until it is cancelled.
    hold: AtomicBool,
    /// The other scenes: a fetch does not wait.
    quick: AtomicBool,
    /// The fetches of the image that fails the first time.
    tries: AtomicUsize,
}

struct Fetchers {
    images: Arc<ImageCache>,
    switches: Arc<Switches>,
}
struct DemoFetcher {
    images: Arc<ImageCache>,
    switches: Arc<Switches>,
    key: String,
    options: Options,
}

impl FetcherFactory for Fetchers {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        let key = url.strip_prefix("images://")?.to_owned();
        Some(Box::new(DemoFetcher { images: self.images.clone(), switches: self.switches.clone(), key, options: options.clone() }))
    }
}

impl Fetcher for DemoFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        // A tile's place in its page: the second page runs its colours backwards.
        let index = GRID.iter().position(|k| *k == self.key).or_else(|| NEXT.iter().position(|k| *k == self.key).map(|i| 7 - i));
        let delay = match index {
            _ if self.switches.quick.load(Ordering::Relaxed) => 0,
            Some(i) => 300 + 150 * i as u64,
            None if self.key == SLOW => 3000,
            None if self.key == FADE => 800,
            None => 500,
        };
        // Rune runs tasks on the browser's own thread on the web: a fetch must not wait for long.
        let hold = cfg!(not(target_arch = "wasm32")) && self.switches.hold.load(Ordering::Relaxed);
        let step = Duration::from_millis(10);
        let mut waited = Duration::ZERO;
        while hold || waited < Duration::from_millis(delay) {
            if self.options.cancel.is_cancelled() {
                return Err(LoadError::Cancelled);
            }
            rune::task::sleep(step);
            waited += step;
        }
        if self.key == FAILING && self.switches.tries.fetch_add(1, Ordering::Relaxed) == 0 {
            return Err(LoadError::Fetch("the first try fails".into()));
        }
        let image = self.images.rgba(SIDE, SIDE, gradient(SIDE, COLOURS[index.unwrap_or(5)]));
        Ok(Some(FetchResult::Image { image, is_sampled: false, data_source: DataSource::Network }))
    }
}

fn request(key: &str) -> ImageRequest {
    let data = if key == EMPTY { ImageData::Null } else { format!("images://{key}").into() };
    let request = ImageRequest::new(data).scale(Scale::Fill).precision(Precision::Inexact);
    // The buttons load their image again: from the fetcher, so that the page shows the load.
    if key == SLOW || key == FAILING || key == FADE { request.memory_cache_policy(CachePolicy::Disabled).size(fixed()) } else { request.size(SizeSpec::FromLayout(Size::ORIGINAL)) }
}

fn fixed() -> SizeSpec { SizeSpec::Fixed(Size::new(SIDE, SIDE)) }

pub struct ImagesState {
    loader: ImageLoader,
    slots: ImageSlots<&'static str>,
    switches: Arc<Switches>,
    seen: u64,
    registration: WakerRegistration,
    /// Whether the last image fades in.
    crossfade: bool,
    /// The grid's page: 0 or 1.
    page: usize,
}

impl Default for ImagesState {
    fn default() -> Self {
        let switches: Arc<Switches> = Arc::default();
        let fetchers = Fetchers { images: Arc::new(ImageCache::new(Arc::new(|| {}))), switches: switches.clone() };
        let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(fetchers)).build();
        let registration = loader.register_waker(Arc::new(|| {}));
        let mut state = ImagesState { loader, slots: ImageSlots::new(), switches, seen: 0, registration, crossfade: true, page: 0 };
        state.make_slots();
        state
    }
}

impl ImagesState {
    /// Registers the window's waker with the loader, as each window does in its `AppSpec::setup`.
    pub fn register(&mut self, waker: Waker) {
        self.slots = ImageSlots::new();
        self.registration = self.loader.register_waker(waker);
        self.make_slots();
        // The showcase sets its scene first.
        if self.switches.quick.load(Ordering::Relaxed) {
            self.stage(self.switches.hold.load(Ordering::Relaxed));
        }
    }

    fn make_slots(&mut self) { self.slots.set(GRID.into_iter().chain(NEXT).chain([SLOW, FAILING, EMPTY, FADE]), &self.registration) }

    /// Shows the grid's other page.
    fn turn_page(&mut self) { self.page = 1 - self.page; }

    /// Loads the other page's images into the memory cache, at the size of the tiles in pixels at
    /// 2x, so that it shows at once. A tile at 1x takes the larger image: its precision is inexact.
    fn preload_next_page(&self) -> Vec<crate::ruwel::image::RequestHandle> {
        PAGES[1 - self.page].into_iter().map(|key| self.loader.preload(request(key).size(fixed()))).collect()
    }

    /// The next-page scene: preloads the second page, waits for it, then turns to it. Its tiles
    /// then come from the memory cache in the first frame.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn show_next_page(&mut self) {
        self.stage(false);
        for handle in self.preload_next_page() {
            handle.wait();
        }
        self.turn_page();
    }

    /// The poll hook: true when a slot moved since the last poll.
    pub fn poll(&mut self) -> bool {
        let revision = self.slots.revision();
        std::mem::replace(&mut self.seen, revision) != revision
    }

    fn image(&self, key: &'static str) -> AsyncImage {
        let request = if key == FADE { request(key).crossfade(self.crossfade) } else { request(key) };
        async_image(&self.loader, self.slots.get(&key).expect("a slot"), &request)
    }

    fn state(&self, key: &'static str) -> ImageState { self.slots.get(&key).expect("a slot").slot().state() }

    fn restart(&self, key: &'static str) {
        self.slots.get(&key).expect("a slot").slot().restart();
    }

    /// The showcase's scenes: every image loads until it is cancelled, or every image has loaded.
    pub fn stage(&mut self, loading: bool) {
        self.switches.hold.store(loading, Ordering::Relaxed);
        self.switches.quick.store(true, Ordering::Relaxed);
        self.switches.tries.store(0, Ordering::Relaxed);
        #[cfg(not(target_arch = "wasm32"))]
        if !loading {
            self.settle();
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn settle(&self) {
        // The grid's own requests then hit the memory cache.
        for key in GRID {
            self.loader.execute(request(key).size(fixed()));
        }
        let others = [SLOW, FAILING, EMPTY, FADE];
        for key in others {
            drop(self.image(key));
        }
        let end = std::time::Instant::now() + Duration::from_secs(10);
        while others.iter().any(|key| matches!(self.state(key), ImageState::Loading { .. })) && std::time::Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn caption(t: &Theme, s: &str) -> El { text(s.to_owned()).font(t.body()).rounded_lines().trim_lines().color(t.global_colors.text.info) }

/// The box that stands in for an image.
fn stand_in(t: &Theme) -> El {
    el().w_full().h_full().center().radius(4.0).fill(if t.is_dark { t.palette.gray(3) } else { t.palette.gray(12) })
}

fn tile(t: &Theme, state: &ImagesState, key: &'static str, name: &str) -> El {
    state
        .image(key)
        .content_description(name)
        .placeholder(stand_in(t).child(circular_progress_indicator(t)))
        .error(stand_in(t).child(caption(t, "Failed")))
        .fallback(stand_in(t).child(caption(t, "No image")))
        .build()
        .key(key)
        .size(TILE, TILE)
        .radius(4.0)
}

/// The Images page.
pub fn page<S: HasIx>(s: &S, state: &ImagesState, t: &Theme, icons: &Icons, scale: f32, get: fn(&mut S) -> &mut ImagesState) -> El {
    let mut grid = col().gap(8.0);
    for keys in PAGES[state.page].chunks(4) {
        grid = grid.child(row().gap(8.0).children(keys.iter().map(|key| tile(t, state, key, "A gradient"))));
    }
    let labelled = |key, name: &'static str| col().w(TILE + 32.0).gap(8.0).items_start().child(tile(t, state, key, name)).child(text(name).font(t.body()).rounded_lines().trim_lines().color(t.content_color));
    let button = |key: &'static str, label: &'static str, image: &'static str| {
        let loads = matches!(state.state(image), ImageState::Loading { .. });
        button_tx(s, t, key, label, ButtonKind::Outlined, !loads, move |s: &mut S, tx| {
            tx.instant();
            get(s).restart(image);
        })
    };
    let pages = row().gap(8.0)
        .child(button_tx(s, t, "sc_images_next_page", "Next page", ButtonKind::Outlined, true, move |s: &mut S, tx| {
            tx.instant();
            get(s).turn_page();
        }))
        .child(button_tx(s, t, "sc_images_preload", "Preload next page", ButtonKind::Outlined, true, move |s: &mut S, tx| {
            tx.instant();
            get(s).preload_next_page();
        }));
    let others = row().gap(8.0).items_start()
        .child(labelled(SLOW, "Slow").child(button("sc_images_again", "Load again", SLOW)))
        .child(labelled(FAILING, "Fails once").child(button("sc_images_retry", "Retry", FAILING)))
        .child(labelled(EMPTY, "No data"));
    let switch = checkbox(s, t, icons, scale, "sc_images_crossfade", "Crossfade", state.crossfade, true, move |s: &mut S| {
        let state = get(s);
        state.crossfade = !state.crossfade;
    });
    let fade = row().gap(8.0).items_start()
        .child(labelled(FADE, "Fades in"))
        .child(col().gap(8.0).items_start().child(switch).child(button("sc_images_fade_again", "Load again", FADE)));
    col().gap(16.0).items_start()
        .child(caption(t, "Each image loads at the size of its tile, in the window's own pixels.").wrap().w(420.0))
        .child(grid)
        .child(caption(t, "Next page shows the other eight images, which load as the first ones did. Preload next page loads them into the memory cache first, so that Next page shows them at once.").wrap().w(420.0))
        .child(pages)
        .child(caption(t, "The slow image takes 3 s. The next one fails the first time, and its Retry button restarts its slot. The last one has no data, so it shows its fallback.").wrap().w(420.0))
        .child(others)
        .child(caption(t, "This image fades in over its placeholder in 200 ms, from the frame that first draws it, as Coil's crossfade. Load it again to see the fade; without the crossfade it shows at once.").wrap().w(420.0))
        .child(fade)
}
