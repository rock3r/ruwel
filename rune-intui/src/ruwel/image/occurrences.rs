//! [`MarkdownImages`] (#644): the images of a Markdown document, loading as Jewel's
//! `Coil3ImageRendererExtensionImpl` loads them.
//!
//! - An image loads at once when it comes into the document. When its source changes, the new one
//!   loads after 300 ms without another change, so a source that is being typed loads once.
//! - The old image stays until the new one has loaded. After a failure it is gone.
//! - Each occurrence keeps its own state, wherever an edit moves it. Jewel's state goes by the
//!   place in the document (JEWEL-1364), so an edit can show another image's for a moment.
use super::dispatch::WakerRegistration;
use super::loader::{ImageLoader, ImageLoaderBuilder};
use super::request::{ImageData, ImageRequest, SizeSpec};
use super::slot::{ImageSlot, ImageState};
use super::source::ImageSourceResolver;
use crate::ruwel::carry_over::carry_over;
use crate::ruwel::theme::CircularProgressStyle;
use crate::ruwel::{MarkdownImage, MarkdownImageContent, circular_progress};
use rune::{Color, Image, Latest, SurfaceFit, Waker, el};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// How long a changed source waits for another change before it loads. Jewel's `SOURCE_DEBOUNCE`.
const SOURCE_DEBOUNCE: Duration = Duration::from_millis(300);

/// The accessible name of a loading indicator.
const LOADING_NAME: &str = "Image loading indicator";

/// What an image of a document shows. Jewel's `ImageRenderResult`.
#[derive(Clone, Debug)]
pub enum MarkdownImageState {
    /// It has no image yet: a loading indicator.
    Loading,
    /// The newest image that loaded.
    Loaded(Image),
    /// The load failed, or nothing resolves the source.
    Failed,
}

/// The images of one document. Keep it in the app's state, next to the document, and give it the
/// document's sources with [`set`](Self::set) each time the document changes. See the module docs.
pub struct MarkdownImages {
    loader: ImageLoader,
    resolver: Arc<dyn ImageSourceResolver>,
    items: Vec<Occurrence>,
    window: Option<WakerRegistration>,
    /// The revisions of the images that are gone.
    gone: u64,
    hold: Option<Hold>,
}

/// Runs on a thread of its own, after the debounce of a changed source and before its load.
type Hold = Arc<dyn Fn() + Send + Sync>;

/// One image of the document.
struct Occurrence { source: String, load: Arc<Load>, settle: Latest<()> }

/// The load of an occurrence, which its debounce shares.
struct Load { loader: ImageLoader, state: Mutex<LoadState> }

struct LoadState {
    /// The document's source now. The slot has the last one that settled.
    wanted: ImageData,
    data: ImageData,
    slot: ImageSlot,
    /// What shows while the slot loads.
    before: MarkdownImageState,
    /// The revisions of the slots before this one.
    gone: u64,
}

impl LoadState {
    fn shown(&self) -> MarkdownImageState {
        match self.slot.state() {
            ImageState::Success { image, .. } => MarkdownImageState::Loaded(image),
            ImageState::Error { .. } | ImageState::Cancelled => MarkdownImageState::Failed,
            ImageState::Empty | ImageState::Loading { .. } => self.before.clone(),
        }
    }

    fn revision(&self) -> u64 { self.gone + self.slot.revision() }

    /// A new slot for `data`, which shows `before` while it loads, and the old one. Dropping that
    /// cancels its request.
    fn replace(&mut self, data: ImageData, before: MarkdownImageState) -> (ImageSlot, ImageSlot) {
        (self.data, self.before) = (data, before);
        self.gone = self.revision() + 1;
        let old = std::mem::take(&mut self.slot);
        (self.slot.clone(), old)
    }
}

impl Load {
    fn new(loader: &ImageLoader, data: ImageData) -> Arc<Load> {
        let slot = ImageSlot::new();
        let state = LoadState { wanted: data.clone(), data: data.clone(), slot: slot.clone(), before: MarkdownImageState::Loading, gone: 0 };
        let load = Load { loader: loader.clone(), state: Mutex::new(state) };
        load.start(&slot, data);
        Arc::new(load)
    }

    fn lock(&self) -> MutexGuard<'_, LoadState> { self.state.lock().unwrap_or_else(|e| e.into_inner()) }

    /// At the image's own size, whatever room it gets. Without the lock: it wakes the windows.
    fn start(&self, slot: &ImageSlot, data: ImageData) { self.loader.load_into(slot, ImageRequest::new(data).size(SizeSpec::Original)); }

    /// Loads the source that the document has now, unless it is the one loaded already.
    fn settle(&self) {
        let mut state = self.lock();
        if state.wanted == state.data { return }
        let before = match state.shown() {
            MarkdownImageState::Loaded(image) => MarkdownImageState::Loaded(image),
            _ => MarkdownImageState::Loading,
        };
        let data = state.wanted.clone();
        let (slot, old) = state.replace(data.clone(), before);
        drop(state);
        drop(old);
        self.start(&slot, data);
    }

    fn retry(&self) {
        let mut state = self.lock();
        if !matches!(state.slot.state(), ImageState::Error { .. }) { return }
        let data = state.data.clone();
        let (slot, old) = state.replace(data.clone(), MarkdownImageState::Failed);
        drop(state);
        drop(old);
        self.start(&slot, data);
    }
}

impl MarkdownImages {
    /// A loader for an app that has none, to which it adds its [components](ImageLoaderBuilder::components),
    /// as Jewel's `withDefaultLoader`: a memory cache of 20 MiB, and a [`DiskStore`](super::DiskStore) in
    /// the cache folder of `app_id`. While another process has the store open, there is no disk cache, and
    /// on the web the browser's own caches the responses. Make one loader and share it.
    pub fn default_loader(app_id: &str) -> ImageLoaderBuilder {
        let builder = ImageLoader::builder().memory_cache_bytes(20 << 20);
        #[cfg(not(target_arch = "wasm32"))]
        if let Ok(store) = super::DiskStore::in_app_cache_dir(app_id) { return builder.disk_cache(store) }
        #[cfg(target_arch = "wasm32")]
        let _ = app_id;
        builder
    }

    /// Images that `loader` loads, with their sources resolved by `resolver`.
    pub fn new(loader: &ImageLoader, resolver: impl ImageSourceResolver + 'static) -> Self {
        MarkdownImages { loader: loader.clone(), resolver: Arc::new(resolver), items: Vec::new(), window: None, gone: 0, hold: None }
    }

    /// The window that shows the images, which `waker` wakes as they load: the one that
    /// `AppSpec::setup` gives.
    pub fn set_waker(&mut self, waker: Waker) { self.window = Some(self.loader.register_waker(waker)) }

    /// For a test with a clock of its own: `hold` returns when a changed source may load. The debounce takes real
    /// time, so without it the image changes at any moment of a slow test.
    #[doc(hidden)]
    pub fn hold_changes(&mut self, hold: impl Fn() + Send + Sync + 'static) { self.hold = Some(Arc::new(hold)) }

    /// For the same tests: whether image `n` has a changed source that doesn't load yet.
    #[doc(hidden)]
    pub fn is_held(&self, n: usize) -> bool { self.items.get(n).is_some_and(|item| { let state = item.load.lock(); state.wanted != state.data }) }

    /// Goes up when what an image shows changes. An app with a poll hook compares it with the last one
    /// there, to know that its view has to run.
    pub fn revision(&self) -> u64 { self.gone + self.items.iter().map(|item| item.load.lock().revision()).sum::<u64>() }

    /// The document's images now, by their sources in the order of the text.
    ///
    /// An image whose source was there before keeps its state. Another one is an edit of the image
    /// between the same neighbours, if that is gone, and else a new image.
    pub fn set<'a>(&mut self, sources: impl IntoIterator<Item = &'a str>) {
        let sources: Vec<&str> = sources.into_iter().collect();
        if sources.iter().eq(self.items.iter().map(|item| &item.source)) { return }
        let from = carry_over(&self.items.iter().map(|item| item.source.as_str()).collect::<Vec<_>>(), &sources);
        let mut old: Vec<Option<Occurrence>> = std::mem::take(&mut self.items).into_iter().map(Some).collect();
        self.items = sources.iter().zip(from).map(|(&source, from)| match from.and_then(|i| old[i].take()) {
            Some(item) if item.source == source => item,
            Some(item) => self.edit(item, source),
            None => Occurrence { source: source.to_owned(), load: Load::new(&self.loader, self.resolve(source)), settle: Latest::default().debounce(SOURCE_DEBOUNCE) },
        }).collect();
        self.gone += old.iter().flatten().map(|item| 1 + item.load.lock().revision()).sum::<u64>();
    }

    fn resolve(&self, source: &str) -> ImageData { self.resolver.resolve(source).unwrap_or(ImageData::Null) }

    fn edit(&self, item: Occurrence, source: &str) -> Occurrence {
        item.load.lock().wanted = self.resolve(source);
        let hold = self.hold.clone();
        item.settle.request_opt(item.load.clone(), move |load| {
            if let Some(hold) = &hold { hold() }
            load.settle();
            None
        });
        Occurrence { source: source.to_owned(), ..item }
    }

    /// Loads the images that failed again. They show as failed until they load.
    pub fn retry(&self) { for item in &self.items { item.load.retry() } }

    /// What image `n` of the document shows, from 0.
    pub fn state(&self, n: usize) -> MarkdownImageState { self.items.get(n).map_or(MarkdownImageState::Loading, |item| item.load.lock().shown()) }

    /// What `image` draws in a window at `scale`, for [`markdown_with_images`](crate::ruwel::markdown_with_images):
    /// the image, a loading indicator until there is one, or a failure, which a link stands for.
    ///
    /// The sizes are Jewel's (`computePlaceholder`). One that the text gives is in pixels, as the image's
    /// own. Of a side that isn't given, the loaded image's proportions tell the length, in whole pixels.
    pub fn content(&self, image: MarkdownImage, scale: f32) -> Option<MarkdownImageContent> {
        let points = |px: u32| px as f32 / scale;
        match self.state(image.number) {
            MarkdownImageState::Failed => Some(MarkdownImageContent::failed()),
            MarkdownImageState::Loading => {
                let (w, h) = (image.width.map_or(1.0, points), image.height.map_or(1.0, points));
                // Jewel's `DefaultLoadingIndicatorStyle`: Compose's `Color.Gray` in every theme.
                let style = CircularProgressStyle { frame_time: 125, color: Color::srgb(0x888888) };
                let content = el().center().child(circular_progress::spinner(&style, w.min(h).min(16.0)));
                let named = image.title.is_some() && (image.width.is_some() || image.height.is_some());
                Some(MarkdownImageContent { name: (!named).then(|| LOADING_NAME.to_owned()), ..MarkdownImageContent::new((w, h), content) })
            }
            MarkdownImageState::Loaded(loaded) => {
                let [w, h] = loaded.size()?;
                let other = |side: u32, from: u32, to: u32| (side as f32 / from as f32 * to as f32) as u32;
                let (size, content) = match (image.width, image.height) {
                    (Some(width), Some(height)) => ((width, height), el().pixels(loaded.pixels())),
                    (width, height) => {
                        let size = match (width, height) {
                            (Some(width), _) => (width, other(width, w, h)),
                            (_, Some(height)) => (other(height, h, w), height),
                            _ => (w, h),
                        };
                        (size, el().pixels_fit(loaded.pixels(), SurfaceFit::Fit))
                    }
                };
                Some(MarkdownImageContent::new((points(size.0), points(size.1)), content))
            }
        }
    }
}
