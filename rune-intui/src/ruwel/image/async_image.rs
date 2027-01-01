//! [`async_image`] (#634): an element that loads an image and shows its state. Coil's
//! `AsyncImage`.
//!
//! - An [`ImageSlot`] holds one request for the app, and a *target* for each size it shows at. Each
//!   target loads into a small slot of its own, so two sizes never replace each other's results.
//! - An [`ImagePresentation`] is one place that shows the slot. It holds the target it shows. The
//!   app keeps it in its state: Rune has no event when an element leaves the tree, so dropping the
//!   presentation is what lets the target go.
//! - A target that no presentation holds is a *spare*. Each window keeps its two newest, so a size
//!   that comes back shows at once. Dropping a target cancels its request.
//! - A presentation sized by layout fixes its size at the first layout of each generation of the
//!   slot, as Coil does: a resize loads nothing; a new request or a restart takes the size of now.
use super::dispatch::WakerRegistration;
use super::loader::ImageLoader;
use super::request::{Dimension, ImageRequest, Partition, Scale, Size, SizeSpec};
use super::result::{DataSource, LoadError};
use super::slot::{ImageSlot, ImageState, SlotInner, SlotSnapshot};
use rune::{Align, AnimExt, Curve, El, Easing, Image, ImageId, LayoutBound, Live, StepPosition, SurfaceFit, Tx, col, el, row};
use std::collections::HashMap;
use std::hash::Hash;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError, Weak};

/// How many spare targets a slot keeps for each window.
const MAX_SPARES: usize = 2;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

fn try_lock<T>(m: &Mutex<T>) -> Option<MutexGuard<'_, T>> {
    match m.try_lock() {
        Ok(guard) => Some(guard),
        Err(TryLockError::Poisoned(e)) => Some(e.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

fn next_id() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// What a slot's presentations show.
#[derive(Default)]
pub(super) struct Shown {
    /// The loader and the request, whose own size counts for nothing.
    request: Option<(ImageLoader, ImageRequest)>,
    pub(super) generation: u64,
    targets: Vec<Target>,
    /// The size that a presentation asked for last, or once its target goes, the last size that
    /// a presentation still holds.
    newest: Option<Size>,
    /// True once the last target went, until a presentation shows a size again: no window shows
    /// the image and no request runs, so the slot reports its own state, `Empty`.
    pub(super) emptied: bool,
    next_spare: u64,
    /// The changes to this record, and the revisions of the targets that are gone.
    revision: u64,
}

/// One size that the slot's image loads at.
struct Target {
    size: Size,
    slot: ImageSlot,
    /// The presentations that hold it, and whether each took its size from layout.
    users: Vec<(u64, bool)>,
    /// For a spare, the window that held it last, and its place among the spares.
    spare: Option<(u64, u64)>,
}

impl Shown {
    pub(super) fn is_used(&self) -> bool { self.request.is_some() }

    pub(super) fn revision(&self) -> u64 { self.revision + self.targets.iter().map(|t| t.slot.revision()).sum::<u64>() }

    fn target(&self, size: Size) -> Option<&Target> { self.targets.iter().find(|t| t.size == size) }

    pub(super) fn slot_for(&self, size: Size) -> Option<ImageSlot> { self.target(size).map(|t| t.slot.clone()) }

    #[cfg(test)]
    pub(super) fn users(&self, size: Size) -> Option<usize> { self.target(size).map(|t| t.users.len()) }

    pub(super) fn newest(&self) -> Option<ImageSlot> { self.newest.and_then(|size| self.slot_for(size)) }

    pub(super) fn slots(&self) -> Vec<ImageSlot> { self.targets.iter().map(|t| t.slot.clone()).collect() }

    /// Makes `request` the slot's request, unless it already is.
    fn begin(&mut self, loader: &ImageLoader, request: &ImageRequest, gone: &mut Vec<ImageSlot>) {
        let request = request.clone().size(SizeSpec::Original);
        if self.request.as_ref().is_some_and(|(_, r)| *r == request) {
            return;
        }
        self.request = Some((loader.clone(), request));
        self.reload(gone);
    }

    /// Loads every target again, in a new slot: a late result of the old one goes nowhere. The old
    /// slots go into `gone`, for the caller to drop after it releases the lock: a drop cancels.
    /// A target that only presentations sized by layout hold goes instead: as Coil does, each
    /// takes the size its element has now, at its next show.
    pub(super) fn reload(&mut self, gone: &mut Vec<ImageSlot>) {
        self.generation += 1;
        self.revision += 1;
        let waits = self.targets.iter().any(|t| !t.users.is_empty() && t.users.iter().all(|(_, layout)| *layout));
        self.remove(|t| t.users.iter().all(|(_, layout)| *layout), gone);
        if waits && let Some((loader, _)) = &self.request {
            // Loading until those presentations show again, which the window's next frame does.
            self.emptied = false;
            loader.wake_windows();
        }
        for i in 0..self.targets.len() {
            let slot = self.load(self.targets[i].size);
            let old = std::mem::replace(&mut self.targets[i].slot, slot);
            self.revision += old.revision();
            gone.push(old);
        }
    }

    /// A slot that loads the request at `size`.
    fn load(&self, size: Size) -> ImageSlot {
        let slot = ImageSlot::new();
        if let Some((loader, request)) = &self.request {
            let size = if size.is_original() { SizeSpec::Original } else { SizeSpec::Fixed(size) };
            loader.load_into(&slot, request.clone().size(size));
        }
        slot
    }

    fn remove(&mut self, which: impl Fn(&Target) -> bool, gone: &mut Vec<ImageSlot>) {
        for target in self.targets.extract_if(.., |t| which(t)) {
            self.revision += 1 + target.slot.revision();
            gone.push(target.slot);
        }
        if self.newest.is_some_and(|size| self.target(size).is_none()) {
            let held = self.targets.iter().rev().find(|t| !t.users.is_empty());
            self.newest = held.or(self.targets.last()).map(|t| t.size);
            self.emptied = self.newest.is_none();
        }
    }

    /// Moves a presentation from the target `old` to `new`. `layout` is true if layout gave it the
    /// size.
    #[allow(clippy::too_many_arguments)]
    fn hold(&mut self, presentation: u64, window: u64, layout: bool, old: Option<Size>, new: Option<Size>, gone: &mut Vec<ImageSlot>) {
        let user = (presentation, layout);
        if old == new && new.is_none_or(|size| self.target(size).is_some_and(|t| t.users.contains(&user))) {
            return;
        }
        self.revision += 1;
        if let Some(target) = old.and_then(|size| self.targets.iter_mut().find(|t| t.size == size)) {
            target.users.retain(|u| u.0 != presentation);
            if target.users.is_empty() {
                self.next_spare += 1;
                target.spare = Some((window, self.next_spare));
            }
        }
        if let Some(size) = new {
            self.newest = Some(size);
            self.emptied = false;
            match self.targets.iter_mut().find(|t| t.size == size) {
                Some(target) => {
                    target.users.retain(|u| u.0 != presentation);
                    target.users.push(user);
                    target.spare = None;
                }
                None => {
                    let slot = self.load(size);
                    self.targets.push(Target { size, slot, users: vec![user], spare: None });
                }
            }
        }
        let mut spares: Vec<u64> = self.targets.iter().filter_map(|t| t.spare).filter(|s| s.0 == window).map(|s| s.1).collect();
        spares.sort_unstable();
        if let Some(oldest_kept) = spares.len().checked_sub(MAX_SPARES).map(|i| spares[i]) {
            self.remove(|t| t.spare.is_some_and(|(w, order)| w == window && order < oldest_kept), gone);
        }
    }
}

/// A window's presentations, which its [`WakerRegistration`] lets go when the window closes, and
/// the slots they show, whose spares of the window go then too, also those of the presentations
/// dropped before.
pub(super) struct Window {
    id: u64,
    presentations: Mutex<Vec<Weak<Presentation>>>,
    slots: Mutex<Vec<Weak<SlotInner>>>,
}

impl Window {
    pub(super) fn new() -> Window { Window { id: next_id(), presentations: Mutex::default(), slots: Mutex::default() } }
}

impl Drop for Window {
    fn drop(&mut self) {
        let presentations = std::mem::take(&mut *lock(&self.presentations));
        for p in presentations.iter().filter_map(Weak::upgrade) {
            p.release();
        }
        let slots = std::mem::take(&mut *lock(&self.slots));
        for slot in slots.iter().filter_map(Weak::upgrade) {
            let mut gone = Vec::new();
            lock(&slot.shown).remove(|t| t.spare.is_some_and(|(w, _)| w == self.id), &mut gone);
        }
    }
}

/// How the image fills the element when their shapes differ: Compose's `ContentScale`, which
/// Coil's `AsyncImage` takes (#647). The image keeps its aspect ratio, except with `FillBounds`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ContentScale {
    /// The whole image, as large as fits. Coil's default.
    #[default]
    Fit,
    /// The image covers the element, and what overflows is cut off.
    Crop,
    /// The image is stretched to the element's shape.
    FillBounds,
    /// The image is as wide as the element; it may overflow or leave room above and below.
    FillWidth,
    /// The image is as tall as the element; it may overflow or leave room at the sides.
    FillHeight,
    /// As `Fit` when the image is larger than the element, else at its own size.
    Inside,
    /// The image at its own size, one image pixel to one screen pixel.
    None,
}

/// `image` in `e`, at `scale`. Layout picks the size, so the first frame is right.
fn draw_scaled(e: El, image: &Image, scale: ContentScale, (h, v): (Align, Align)) -> El {
    let fitted = |e: El, fit| e.pixels_fit(image.pixels(), fit).surface_anchor(h, v);
    // Rune has no fit to one axis. For those, a child fits the image to the element's side, and is very
    // long on the other axis, so that side never limits it. The element cuts off what overflows.
    // It has no pixels of its own then, so it takes the image's shape for a side that the app does not set.
    let (width, height) = image.pixels().size();
    let shape = if width > 0 && height > 0 { width as f32 / height as f32 } else { 1.0 };
    // A longer child than 64 to 1 gives would lose whole pixels in an `f32`. An image of such a shape
    // gives the child its exact size instead, which `El::pixels_fit` takes for a side that is not set.
    let long = |ratio: f32| (ratio <= 64.0).then(|| 4096.0 * ratio.ceil().max(2.0));
    let cut = |e: El, room: El| e.aspect_ratio(shape).clip_rounded(0.0).child(room.absolute(0.0, 0.0).w_full().h_full());
    match scale {
        ContentScale::Fit => fitted(e, SurfaceFit::Fit),
        ContentScale::Crop => fitted(e, SurfaceFit::Fill),
        ContentScale::FillBounds => e.pixels(image.pixels()),
        ContentScale::Inside => fitted(e, SurfaceFit::ScaleDown),
        ContentScale::None => fitted(e, SurfaceFit::Fit).surface_unscaled(true),
        ContentScale::FillWidth => {
            let child = fitted(el(), SurfaceFit::Fit).w_full().a11y_hidden();
            let room = col().child(match long(1.0 / shape) { Some(h) => child.h(h), None => child });
            cut(e, match v {
                Align::Start => room.justify_start(),
                Align::End => room.justify_end(),
                _ => room.justify_center(),
            })
        }
        ContentScale::FillHeight => {
            // The alignment is left and right, also in a right-to-left layout.
            let child = fitted(el(), SurfaceFit::Fit).h_full().a11y_hidden();
            let room = row().dir(rune::Direction::Ltr).child(match long(shape) { Some(w) => child.w(w), None => child });
            cut(e, match h {
                Align::Start => room.justify_start(),
                Align::End => room.justify_end(),
                _ => room.justify_center(),
            })
        }
    }
}

pub(super) struct Presentation {
    id: u64,
    window: u64,
    slot: ImageSlot,
    view: Mutex<View>,
}

/// What a presentation knows without its slot's lock.
#[derive(Default)]
struct View {
    /// The size that layout gave the element, in pixels.
    measured: Option<Size>,
    /// True if the element's size is the request's size.
    from_layout: bool,
    /// The slot's generation that the size from layout was fixed for. As in Coil, the first
    /// layout of a request fixes it: later sizes and scales of the element load nothing.
    fixed: Option<u64>,
    /// The target that the presentation holds.
    target: Option<Size>,
    /// What it showed last, and for which generation of the slot.
    last: Option<(u64, SlotSnapshot)>,
    released: bool,
    /// The partition of what it shows. Nothing of another one's stays.
    partition: Partition,
    /// The last image that it showed, which a new request with
    /// `use_existing_image_as_placeholder` shows while it loads.
    last_image: Option<Image>,
    /// The success it saw last, by the slot's generation and the image: a new one may fade.
    seen: Option<(u64, ImageId)>,
    /// Its crossfade, until the fade ends (#635).
    fade: Option<Fade>,
}

/// One presentation's crossfade to an image, as Coil's `CrossfadePainter`. It starts in the frame
/// that first draws the presentation, and ends when its layer reports its end.
#[derive(Clone)]
pub(super) struct Fade {
    /// Names the fade's layers, so that each fade plays from its start.
    id: u64,
    /// The success it fades to, by the slot's generation and the image.
    to: (u64, ImageId),
    from: FadeFrom,
    millis: u32,
    /// The opacity that the image and what it fades from go to. The first draw sets them.
    opacity: [Live<f32>; 2],
}

/// What a fade starts from: what the presentation showed while the image loaded.
#[derive(Clone)]
enum FadeFrom {
    /// The builder's placeholder. It fades out.
    Placeholder,
    /// The placeholder from the memory cache. It stays until the fade's last frame, as Coil's
    /// `fadeStart = !isPlaceholderCached`.
    Cached(Image),
    /// The image shown before (`use_existing_image_as_placeholder`). It fades out.
    Shown(Image),
}

impl Presentation {
    /// Lets the target go. The presentation shows nothing from now on.
    fn release(&self) {
        let mut view = lock(&self.view);
        view.released = true;
        view.last = None;
        let mut gone = Vec::new();
        let target = view.target.take();
        let layout = view.from_layout;
        lock(&self.slot.0.shown).hold(self.id, self.window, layout, target, None, &mut gone);
    }

    /// Loads `request`, unless the slot has it already, and returns the state to draw.
    pub(super) fn show(&self, loader: &ImageLoader, request: &ImageRequest) -> ImageState {
        let mut view = lock(&self.view);
        if view.released {
            return ImageState::Empty;
        }
        // Nothing of another user's, not even while the slot is locked.
        view.last.take_if(|(_, s)| s.partition != *request.full_partition() && !loads_the_same(s.request.as_ref(), request));
        if view.partition != *request.full_partition() {
            view.partition.clone_from(request.full_partition());
            view.last_image = None;
            view.seen = None;
            view.fade = None;
        }
        // What it showed before, if it showed anything yet, and of which request.
        let before = view.last.as_ref().map(|_| view.state());
        let before_generation = view.last.as_ref().map(|(generation, _)| *generation);
        view.from_layout = matches!(request.size, SizeSpec::FromLayout(_));
        if !view.from_layout {
            // The element measures nothing while its size is not the request's: the next request
            // sized by layout waits for a size of now, not the one from before.
            view.fixed = None;
            view.measured = None;
        }

        let mut gone = Vec::new();
        let Some(mut shown) = try_lock(&self.slot.0.shown) else {
            self.slot.0.changes.fetch_add(1, Ordering::Relaxed);
            loader.wake_windows();
            return if view.last.is_none() { ImageState::Empty } else { view.shown(request) };
        };
        shown.begin(loader, request, &mut gone);
        let size = match view.from_layout {
            false => Some(request.size.resolve()),
            true if view.fixed == Some(shown.generation) => view.target,
            true => {
                view.fixed = view.measured.map(|_| shown.generation);
                view.measured
            }
        };
        shown.hold(self.id, self.window, view.from_layout, view.target, size, &mut gone);
        view.target = size;
        match size.and_then(|size| shown.target(size)) {
            None => view.last = None,
            Some(target) => match target.slot.try_snapshot() {
                Some(snapshot) => view.last = Some((shown.generation, snapshot)),
                None => {
                    view.last.take_if(|(generation, _)| *generation != shown.generation);
                    loader.wake_windows();
                }
            },
        }
        let generation = shown.generation;
        drop(shown);
        let state = view.state();
        // A new request starts loading, as Coil's `onStart` sets `Loading`, even when its result is
        // in the slot before a frame showed the loading state: a worker can finish it within one
        // frame on a busy machine. A view that showed a loading state keeps it, with its cached
        // placeholder.
        let before = match (before_generation, &before) {
            (_, Some(ImageState::Loading { .. })) => before,
            (Some(old), _) if old != generation => Some(ImageState::Loading { placeholder: None }),
            _ => before,
        };
        view.crossfade(before, &state, request);
        view.shown(request)
    }

    /// The presentation's fade, while it plays.
    fn fade(&self) -> Option<Fade> { lock(&self.view).fade.clone() }

    /// The fade `id` has ended: the presentation lets go of what it faded from, and the views
    /// that show the slot run again, memoized ones too.
    fn end_fade(&self, id: u64) {
        if self.drop_fade(id) {
            self.slot.0.changes.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Lets go of the fade `id` and what it faded from, if it still plays. True when it did.
    fn drop_fade(&self, id: u64) -> bool {
        let mut view = lock(&self.view);
        let plays = view.fade.as_ref().is_some_and(|f| f.id == id);
        if plays {
            view.fade = None;
        }
        plays
    }

    /// Layout gave the element no size. A loaded image stays, but a new request waits for a size,
    /// as in Coil.
    fn unmeasure(&self, tx: &mut Tx) {
        lock(&self.view).measured = None;
        tx.live_only();
    }

    /// Layout gave the element `size`.
    fn measure(&self, size: Size, tx: &mut Tx) {
        let mut view = lock(&self.view);
        if view.measured == Some(size) || view.released {
            return tx.live_only();
        }
        view.measured = Some(size);
        if !view.from_layout {
            return tx.live_only();
        }
        // Here, and not in the view: the view of a memoized element does not run.
        let mut gone = Vec::new();
        if let Some(mut shown) = try_lock(&self.slot.0.shown) {
            if view.fixed == Some(shown.generation) {
                return tx.live_only();
            }
            shown.hold(self.id, self.window, true, view.target, Some(size), &mut gone);
            view.target = Some(size);
            view.fixed = Some(shown.generation);
        } else {
            self.slot.0.changes.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Whether `a` and `b` are equal but for their sizes.
fn loads_the_same(a: Option<&ImageRequest>, b: &ImageRequest) -> bool { a.is_some_and(|a| a.clone().size(b.size) == *b) }

impl View {
    /// What it draws: its state, with the image shown before in place of the placeholder for
    /// `use_existing_image_as_placeholder`.
    fn shown(&self, request: &ImageRequest) -> ImageState {
        match (self.state(), &self.last_image) {
            (ImageState::Loading { placeholder: None }, Some(image)) if request.use_existing_image_as_placeholder => {
                ImageState::Loading { placeholder: Some(image.clone()) }
            }
            (state, _) => state,
        }
    }

    /// Starts a fade when the state turns to a new image, as Coil's `maybeNewCrossfadePainter`:
    /// a success that is not from the memory cache, of a request with a crossfade, fades from what
    /// the presentation showed while it loaded. A presentation that showed nothing before does
    /// not fade, as a new `AsyncImage` reads the memory cache. A state that is not a success ends
    /// the fade.
    fn crossfade(&mut self, before: Option<ImageState>, now: &ImageState, request: &ImageRequest) {
        if request.crossfade_millis == 0 {
            // Turned off: a fade that plays ends too.
            self.fade = None;
        }
        let (Some((generation, _)), ImageState::Success { image, data_source, .. }) = (&self.last, now) else {
            self.fade = None;
            return;
        };
        let to = (*generation, image.id());
        if self.seen == Some(to) {
            return;
        }
        self.seen = Some(to);
        // An interceptor set the image's partition: the next request may be another user's, and only
        // its worker finds out. So the image never stands in for a placeholder.
        let is_ours = self.last.as_ref().is_some_and(|(_, s)| s.partition == *request.full_partition());
        let shown_before = std::mem::replace(&mut self.last_image, is_ours.then(|| image.clone()));
        self.fade = None;
        // Rune would shorten the fade under Reduce Motion, and not leave it out.
        if request.crossfade_millis == 0 || *data_source == DataSource::MemoryCache || crate::ruwel::app_view::reduced_motion() {
            return;
        }
        let from = match before {
            None => return,
            Some(ImageState::Loading { placeholder: Some(p) }) => FadeFrom::Cached(p),
            Some(ImageState::Loading { placeholder: None }) => match shown_before {
                Some(shown) if request.use_existing_image_as_placeholder => FadeFrom::Shown(shown),
                _ => FadeFrom::Placeholder,
            },
            // Coil fades only from a load. A view that goes from one success to another, such as
            // to a size that has loaded already, shows the image at once.
            Some(_) => return,
        };
        self.fade = Some(Fade { id: next_id(), to, from, millis: request.crossfade_millis, opacity: [Live::new(0.0), Live::new(1.0)] });
    }

    fn state(&self) -> ImageState {
        match &self.last {
            Some((_, snapshot)) if !matches!(snapshot.state, ImageState::Empty) => snapshot.state.clone(),
            // It waits in the queue, or for its size.
            _ => ImageState::Loading { placeholder: None },
        }
    }
}

/// One place that shows an [`ImageSlot`]. Keep it in the app's state, next to the slot, for as long
/// as the place exists: dropping it lets the image at its size go.
pub struct ImagePresentation(pub(super) Arc<Presentation>);

impl ImagePresentation {
    pub(super) fn new(slot: &ImageSlot, window: &WakerRegistration) -> Self {
        let window = window.window();
        let presentation = Arc::new(Presentation { id: next_id(), window: window.id, slot: slot.clone(), view: Mutex::default() });
        let mut presentations = lock(&window.presentations);
        presentations.retain(|p| p.strong_count() > 0);
        presentations.push(Arc::downgrade(&presentation));
        let mut slots = lock(&window.slots);
        slots.retain(|s| s.strong_count() > 0);
        if !slots.iter().any(|s| std::ptr::eq(s.as_ptr(), Arc::as_ptr(&slot.0))) {
            slots.push(Arc::downgrade(&slot.0));
        }
        ImagePresentation(presentation)
    }

    /// The slot it shows.
    pub fn slot(&self) -> &ImageSlot { &self.0.slot }

    /// Whether its fade still holds the image `id` to fade from.
    #[cfg(test)]
    pub(super) fn fading_from(&self, id: ImageId) -> bool {
        lock(&self.0.view).fade.as_ref().is_some_and(|f| matches!(&f.from, FadeFrom::Cached(p) | FadeFrom::Shown(p) if p.id() == id))
    }
}

impl Drop for ImagePresentation {
    fn drop(&mut self) { self.0.release() }
}

/// The slots of a list, by each item's own identity. An item keeps its image when the list is
/// sorted, which it would not by its row.
pub struct ImageSlots<K> {
    items: HashMap<K, ImagePresentation>,
    /// The revisions of the slots that are gone.
    gone: u64,
}

impl<K> Default for ImageSlots<K> {
    fn default() -> Self { ImageSlots { items: HashMap::new(), gone: 0 } }
}

impl<K: Hash + Eq> ImageSlots<K> {
    pub fn new() -> Self { Self::default() }

    /// Makes a slot for each of `keys` that has none, to show in `window`, and drops the slots of
    /// the items that are gone. A dropped slot cancels its request.
    pub fn set(&mut self, keys: impl IntoIterator<Item = K>, window: &WakerRegistration) {
        let mut old = std::mem::take(&mut self.items);
        for key in keys {
            let item = old.remove(&key);
            self.items.entry(key).or_insert_with(|| item.unwrap_or_else(|| ImageSlot::new().presentation(window)));
        }
        self.gone += old.values().map(|p| 1 + p.slot().revision()).sum::<u64>();
    }

    /// The item's presentation, which also has its slot.
    pub fn get(&self, key: &K) -> Option<&ImagePresentation> { self.items.get(key) }

    /// Goes up with each change to any of the slots.
    pub fn revision(&self) -> u64 { self.gone + self.items.values().map(|p| p.slot().revision()).sum::<u64>() }
}

/// An image that loads `request` and shows it, at a size that the app sets on the element. Coil's
/// `AsyncImage`. [`build`](AsyncImage::build) gives the element.
///
/// With [`SizeSpec::FromLayout`], the image loads at the element's size in pixels; the size inside
/// the spec counts for nothing. [`Scale::Fill`] crops the image to the element, and [`Scale::Fit`]
/// shows all of it.
#[track_caller]
pub fn async_image(loader: &ImageLoader, presentation: &ImagePresentation, request: &ImageRequest) -> AsyncImage {
    let state = presentation.0.show(loader, request);
    #[cfg(debug_assertions)]
    lint::image(&presentation.0.slot);
    AsyncImage {
        content_scale: if request.scale == Scale::Fill { ContentScale::Crop } else { ContentScale::Fit },
        alignment: (Align::Center, Align::Center),
        measures: matches!(request.size, SizeSpec::FromLayout(_)),
        presentation: Arc::downgrade(&presentation.0),
        fade: presentation.0.fade(),
        state,
        description: None,
        placeholder: None,
        error: None,
        fallback: None,
        content: None,
    }
}

type Content = Box<dyn FnOnce(&ImageState) -> El>;

/// Builds [`async_image`]'s element.
#[must_use]
pub struct AsyncImage {
    presentation: Weak<Presentation>,
    fade: Option<Fade>,
    state: ImageState,
    content_scale: ContentScale,
    alignment: (Align, Align),
    measures: bool,
    description: Option<String>,
    placeholder: Option<El>,
    error: Option<El>,
    fallback: Option<El>,
    content: Option<Content>,
}

impl AsyncImage {
    /// How the image fills the element. The default is [`ContentScale::Fit`], or
    /// [`ContentScale::Crop`] for a request with [`Scale::Fill`].
    pub fn content_scale(mut self, scale: ContentScale) -> Self {
        self.content_scale = scale;
        self
    }
    /// Where the image sits in the element when it is smaller or larger than the element:
    /// horizontally and vertically. Compose's `Alignment`; the default is the centre.
    pub fn alignment(mut self, horizontal: Align, vertical: Align) -> Self {
        self.alignment = (horizontal, vertical);
        self
    }
    /// What a screen reader says. Without it, the image is decoration.
    pub fn content_description(mut self, text: impl Into<String>) -> Self {
        self.description = Some(text.into());
        self
    }
    /// Shows while the image loads, unless the request's placeholder key is in the memory cache.
    pub fn placeholder(mut self, e: El) -> Self {
        self.placeholder = Some(e);
        self
    }
    /// Shows when the request fails.
    pub fn error(mut self, e: El) -> Self {
        self.error = Some(e);
        self
    }
    /// Shows when the request has no data. The default is [`error`](Self::error).
    pub fn fallback(mut self, e: El) -> Self {
        self.fallback = Some(e);
        self
    }
    /// Draws every state, in place of the image and of the other builders. Coil's
    /// `SubcomposeAsyncImage`.
    pub fn content(mut self, draw: impl FnOnce(&ImageState) -> El + 'static) -> Self {
        self.content = Some(Box::new(draw));
        self
    }

    /// The element. It uses `on_layout_bounds`, so an app that needs its own puts it on an element
    /// around this one.
    pub fn build(self) -> El {
        let mut e = el().center();
        if let Some(text) = self.description {
            e = e.role("img").label(text);
        }
        if self.measures {
            let presentation = self.presentation.clone();
            e = e.on_layout_bounds_any(move |_, bounds, tx| {
                // Coil loads an axis as Compose's constraints bound it (`ConstraintsSizeResolver`):
                // a fixed one at its size, one sized by its content at the room it has, as in a
                // row after another element, and an unbounded one at the source's size. With a size
                // of 0 it waits.
                let side = |bound: LayoutBound| match bound {
                    LayoutBound::Fixed(points) | LayoutBound::AtMost(points) => Dimension::Pixels((points * tx.scale()).round() as u32),
                    LayoutBound::Unbounded => Dimension::Undefined,
                };
                let size = Size { width: side(bounds.width), height: side(bounds.height) };
                let waits = size.width == Dimension::Pixels(0) || size.height == Dimension::Pixels(0);
                match presentation.upgrade() {
                    Some(p) if !waits => p.measure(size, tx),
                    Some(p) => p.unmeasure(tx),
                    None => tx.live_only(),
                }
            });
        }
        if let Some(draw) = self.content {
            // The app draws every state itself: nothing draws the fade, so it ends now.
            if let (Some(fade), Some(p)) = (&self.fade, self.presentation.upgrade()) {
                p.drop_fade(fade.id);
            }
            return e.child(draw(&self.state));
        }
        let (scale, alignment) = (self.content_scale, self.alignment);
        let draw = move |e: El, image: &Image| draw_scaled(e, image, scale, alignment);
        if let (Some(fade), ImageState::Success { image, .. }) = (&self.fade, &self.state)
            && fade.to.1 == image.id()
        {
            return crossfade(e.instant_changes(), fade, image, &draw, self.placeholder, self.presentation);
        }
        let (image, child) = match &self.state {
            ImageState::Success { image, .. } => (Some(image), None),
            ImageState::Loading { placeholder } => (placeholder.as_ref(), self.placeholder.filter(|_| placeholder.is_none())),
            ImageState::Error { error: LoadError::NullData } => (None, self.fallback.or(self.error)),
            ImageState::Error { .. } => (None, self.error),
            ImageState::Empty | ImageState::Cancelled => (None, None),
        };
        // Coil swaps the placeholder for the image at once.
        let e = image.into_iter().fold(e.instant_changes(), draw);
        child.into_iter().fold(e, El::child)
    }
}

/// The image over what it fades from, each in a layer that fills the element. Both start in the
/// frame that first draws them, as Coil's `CrossfadePainter` starts in its first `onDraw`, and the
/// image's layer tells the presentation when the fade ends.
///
/// Rune builds the shape of an element in the frame that paints it. So the shape of an empty
/// element over the layers tells of their first draw, and sets where their opacities go.
fn crossfade(e: El, fade: &Fade, image: &Image, draw: &dyn Fn(El, &Image) -> El, placeholder: Option<El>, presentation: Weak<Presentation>) -> El {
    let id = fade.id;
    let [to, from] = &fade.opacity;
    let part = |name: &str| el().key(format!("crossfade{id}.{name}")).absolute(0.0, 0.0).w_full().h_full();
    // The element has the image's name. The layers are only how it comes in. The opacities are linear, as Coil's.
    let layer = |name: &str, opacity: &Live<f32>, easing: Easing| {
        part(name).live_opacity(opacity.smooth_with(Curve::tween(fade.millis as f32 / 1000.0, easing).completion(id)))
    };
    let below = match &fade.from {
        FadeFrom::Placeholder => placeholder.map(|p| layer("from", from, Easing::LINEAR).center().child(p)),
        FadeFrom::Cached(p) => Some(draw(layer("from", from, Easing::Steps(1, StepPosition::End)), p).a11y_hidden()),
        FadeFrom::Shown(p) => Some(draw(layer("from", from, Easing::LINEAR), p).a11y_hidden()),
    };
    let end = move || if let Some(p) = presentation.upgrade() { p.end_fade(id) };
    let (left, started) = (end.clone(), to.clone());
    let above = draw(layer("to", to, Easing::LINEAR), image).a11y_hidden()
        .on_anim_complete_any(move |token, _, _| if token == id { end() })
        // Rune reports no end once the layer has left the tree. An image that comes back shows at once, as in Coil.
        .on_unmount_any(move |_| if started.get() > 0.0 { left() });
    let (to, from) = (to.clone(), from.clone());
    let first_draw = part("draw").a11y_hidden().shape_with(move |_, _| {
        to.set(1.0);
        from.set(0.0);
        rune::Shape::new()
    });
    e.children(below.into_iter().chain([above, first_draw]))
}

/// The layout lint's `stale-image` rule: an [`async_image`] inside `memo_pure` must take its slot's
/// revision as an input. Debug builds only.
#[cfg(debug_assertions)]
pub(crate) mod lint {
    use super::super::slot::WeakSlot;
    use super::*;
    use std::cell::RefCell;
    use std::panic::Location;

    type At = &'static Location<'static>;
    /// A `memo_pure`'s id and its call site.
    pub(crate) type MemoId = (String, At);

    /// An image in a memoized subtree, at the revision that its slot had when the subtree was built.
    #[derive(Clone)]
    struct Built {
        slot: WeakSlot,
        revision: u64,
        at: At,
    }

    #[derive(Default)]
    struct State {
        /// The images of each `memo_pure` that is building, innermost last.
        building: Vec<Vec<Built>>,
        built: HashMap<MemoId, Vec<Built>>,
        /// The commit that reused old images, and where those images come from.
        stale: (u64, Vec<At>),
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::default();
    }

    /// An `async_image` starts.
    #[track_caller]
    pub(super) fn image(slot: &ImageSlot) {
        let at = Location::caller();
        STATE.with_borrow_mut(|s| {
            if let Some(images) = s.building.last_mut() {
                images.push(Built { slot: slot.downgrade(), revision: slot.revision(), at });
            }
        });
    }

    /// A `memo_pure` starts to build its subtree.
    pub(crate) fn begin() { STATE.with_borrow_mut(|s| s.building.push(Vec::new())) }

    /// The `memo_pure` `id` has built its subtree.
    pub(crate) fn end(id: &MemoId) {
        STATE.with_borrow_mut(|s| {
            let images = s.building.pop().unwrap_or_default();
            if images.is_empty() {
                s.built.remove(id);
                return;
            }
            // Reusing the outer subtree reuses this one too.
            if let Some(outer) = s.building.last_mut() {
                outer.extend(images.iter().cloned());
            }
            s.built.insert(id.clone(), images);
        });
    }

    /// Rune reuses the subtree of the `memo_pure` `id`.
    pub(crate) fn reuse(id: &MemoId) {
        STATE.with_borrow_mut(|s| {
            let Some(images) = s.built.get(id) else { return };
            if let Some(outer) = s.building.last_mut() {
                outer.extend(images.iter().cloned());
            }
            let old = images.iter().filter(|b| b.slot.upgrade().is_some_and(|slot| slot.revision() != b.revision)).map(|b| b.at);
            let commit = rune::commit_generation();
            if s.stale.0 != commit {
                s.stale = (commit, Vec::new());
            }
            s.stale.1.extend(old);
        });
    }

    /// Where the images come from that the last commit reused at an old revision.
    pub(crate) fn stale() -> Vec<String> {
        STATE.with_borrow(|s| if s.stale.0 == rune::commit_generation() { s.stale.1.iter().map(ToString::to_string).collect() } else { Vec::new() })
    }
}
