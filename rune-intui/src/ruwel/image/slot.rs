//! [`ImageSlot`]: where a request's result lands, in place of Coil's `Target`.
//!
//! A slot is a shared handle to a small locked record: the current request, its partition, its
//! generation, its state, a revision number and the last good image. An equal request starts
//! nothing. A different request gets a new generation, and a result for an older generation is
//! dropped. The loader's workers write the record and wake every window (#645).
//!
//! A slot loads its request in one of two ways: into this record, through
//! [`ImageLoader::load_into`](super::ImageLoader::load_into), or at each size that its
//! presentations show, through [`async_image`](fn@super::async_image).
//!
//! The slot keeps the handle of its current request. A new request for another generation cancels
//! the old one, as Coil cancels a target's old request. Dropping the last clone of a slot cancels
//! its request too: Rune has no event when an element leaves the tree, so the app's state, which
//! owns the slot, is where a request's life ends.
use super::async_image::{ImagePresentation, Shown};
use super::dispatch::{RequestHandle, WakerRegistration};
use super::memory::MemoryCacheValue;
use super::request::{ImageRequest, Partition, Size};
use super::result::{DataSource, ImageResult, LoadError};
use rune::Image;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError, Weak};

/// What a slot shows. Coil's `AsyncImagePainter.State`.
#[derive(Clone, Debug, Default)]
pub enum ImageState {
    /// No request has started.
    #[default]
    Empty,
    /// The request runs. `placeholder` is the image from the request's placeholder memory cache
    /// key, if the cache had it.
    Loading { placeholder: Option<Image> },
    /// The request loaded. `source_size` and `is_still_frame` are the result's (#628).
    Success { image: Image, data_source: DataSource, source_size: Option<[u32; 2]>, is_still_frame: bool },
    /// The request failed.
    Error { error: LoadError },
    /// The request was cancelled. Coil leaves its target as it was; Ruwel reports the cancel, so a
    /// view stops its loading indicator (#645).
    Cancelled,
}

/// A copy of a slot's record.
#[derive(Clone, Debug, Default)]
pub struct SlotSnapshot {
    /// The current request, if any.
    pub request: Option<ImageRequest>,
    /// The partition of what the record shows: the current request's, and once an image loaded, the
    /// one that the last interceptor gave it.
    pub partition: Partition,
    /// Goes up by 1 for each request that is not equal to the one before.
    pub generation: u64,
    /// Goes up by 1 for each change to the record. A memoized view takes it as an input.
    pub revision: u64,
    pub state: ImageState,
    /// The newest image that loaded in the current partition. A request in another partition
    /// clears it at once.
    pub last_good: Option<Image>,
    /// The memory cache's value for the last good image. While the slot holds it, the cache's weak
    /// level still finds the image after the strong level evicts it (#627).
    pub(super) cache_hold: Option<Arc<MemoryCacheValue>>,
}

#[derive(Default)]
pub(super) struct SlotInner {
    pub(super) record: Mutex<SlotSnapshot>,
    /// The current request's handle.
    active: Mutex<Option<RequestHandle>>,
    /// What its presentations show.
    pub(super) shown: Mutex<Shown>,
    /// Changes that found `shown` locked.
    pub(super) changes: AtomicU64,
}

impl Drop for SlotInner {
    fn drop(&mut self) {
        if let Some(handle) = self.active.get_mut().unwrap_or_else(|e| e.into_inner()).take() {
            handle.cancel();
        }
    }
}

/// Where a request's result lands. Clones share the record. See the module docs.
#[derive(Clone, Default)]
pub struct ImageSlot(pub(super) Arc<SlotInner>);

/// A slot that a queued job holds without keeping it alive.
#[derive(Clone)]
pub(super) struct WeakSlot(Weak<SlotInner>);

impl WeakSlot {
    pub(super) fn upgrade(&self) -> Option<ImageSlot> { self.0.upgrade().map(ImageSlot) }
}

impl ImageSlot {
    pub fn new() -> Self { Self::default() }

    fn lock(&self) -> MutexGuard<'_, SlotSnapshot> { self.0.record.lock().unwrap_or_else(|e| e.into_inner()) }

    pub(super) fn downgrade(&self) -> WeakSlot { WeakSlot(Arc::downgrade(&self.0)) }

    /// [`begin`](Self::begin), then `start` the request for the new generation and keep its
    /// handle, all under the slot's handle lock. So two threads that load into one slot at once
    /// cannot install their handles in the other order: the newest generation's handle always
    /// wins. The old handle is cancelled after the lock is released.
    ///
    /// An equal request starts again only when the slot's current request was cancelled and
    /// `retry` is true (the loader has not shut down). The handle says whether the current
    /// generation was cancelled; the state cannot, because it stays `Cancelled` while a retry
    /// waits in the queue.
    pub(super) fn begin_with(&self, request: &ImageRequest, retry: bool, start: impl FnOnce(u64) -> RequestHandle) -> Option<(u64, RequestHandle)> {
        let mut active = self.0.active.lock().unwrap_or_else(|e| e.into_inner());
        let again = retry && active.as_ref().is_some_and(RequestHandle::is_cancelled);
        let generation = self.begin_inner(request, again)?;
        let handle = start(generation);
        let old = active.replace(handle.clone());
        drop(active);
        if let Some(old) = old {
            old.cancel();
        }
        Some((generation, handle))
    }

    /// The current request's handle, if a loader runs one for this slot.
    pub fn request_handle(&self) -> Option<RequestHandle> {
        let newest = self.shown().newest();
        newest.as_ref().unwrap_or(self).0.active.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Cancels the current request. The state becomes `Cancelled` at once, unless the request
    /// already ended.
    pub fn cancel(&self) {
        let slots = self.shown().slots();
        for slot in std::iter::once(self).chain(&slots) {
            let handle = slot.0.active.lock().unwrap_or_else(|e| e.into_inner()).clone();
            if let Some(handle) = handle {
                handle.cancel();
            }
        }
    }

    /// A place that shows the slot, in the window that `window` registers.
    pub fn presentation(&self, window: &WakerRegistration) -> ImagePresentation { ImagePresentation::new(self, window) }

    /// Loads the request that an [`async_image`](fn@super::async_image) shows again, such as for a
    /// retry button. Returns false, and does nothing, if there is none.
    pub fn restart(&self) -> bool {
        let mut gone = Vec::new();
        let mut shown = self.shown();
        let used = shown.is_used();
        if used {
            shown.reload(&mut gone);
        }
        used
    }

    /// The state of the image at `size`, in pixels, if a presentation shows it or did lately.
    pub fn state_for(&self, size: Size) -> Option<ImageState> {
        let slot = self.shown().slot_for(size)?;
        Some(slot.state())
    }

    fn shown(&self) -> MutexGuard<'_, Shown> { self.0.shown.lock().unwrap_or_else(|e| e.into_inner()) }

    /// A copy of the record, which only `load_into` writes.
    pub fn snapshot(&self) -> SlotSnapshot { self.lock().clone() }

    /// A copy of the record, or `None` if another thread holds the lock. A view uses it, so that it
    /// never waits.
    pub fn try_snapshot(&self) -> Option<SlotSnapshot> {
        match self.0.record.try_lock() {
            Ok(record) => Some(record.clone()),
            Err(TryLockError::Poisoned(e)) => Some(e.into_inner().clone()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    /// The state, at the size that a presentation asked for last.
    pub fn state(&self) -> ImageState {
        let shown = self.shown();
        let slot = match shown.newest() {
            Some(slot) => slot,
            // Before a presentation asks for a size, the image is about to load.
            None if shown.is_used() && !shown.emptied => return ImageState::Loading { placeholder: None },
            None => self.clone(),
        };
        drop(shown);
        let state = slot.lock().state.clone();
        match state {
            // It waits in the queue.
            ImageState::Empty if !Arc::ptr_eq(&slot.0, &self.0) => ImageState::Loading { placeholder: None },
            state => state,
        }
    }
    pub fn generation(&self) -> u64 { self.lock().generation + self.shown().generation }
    /// Goes up with each change to what the slot shows. A memoized view takes it as an input.
    pub fn revision(&self) -> u64 { self.lock().revision + self.shown().revision() + self.0.changes.load(Ordering::Relaxed) }

    /// Records `request` as the slot's request. Returns `None` when the slot already has an equal
    /// request: nothing starts. Otherwise returns the new generation. A request in another
    /// partition clears the last good image at once. `load_into` also starts an equal request
    /// again after a cancel (see `begin_with`).
    ///
    /// An image whose partition an interceptor set is also cleared: nobody knows yet which
    /// partition the interceptor gives this request.
    pub fn begin(&self, request: &ImageRequest) -> Option<u64> { self.begin_inner(request, false) }

    /// [`begin`](Self::begin); with `again`, an equal request also gets a new generation.
    fn begin_inner(&self, request: &ImageRequest, again: bool) -> Option<u64> {
        let mut record = self.lock();
        if !again && record.request.as_ref() == Some(request) {
            return None;
        }
        if record.partition != *request.full_partition() {
            record.last_good = None;
            record.cache_hold = None;
            record.state = ImageState::Empty;
        }
        record.generation += 1;
        record.revision += 1;
        record.request = Some(request.clone());
        record.partition = request.full_partition().clone();
        Some(record.generation)
    }

    /// The request of `generation` started. Coil's `Target.onStart`. Returns false, and changes
    /// nothing, for an older generation.
    pub fn start(&self, generation: u64, placeholder: Option<Image>) -> bool {
        let mut record = self.lock();
        if record.generation != generation {
            return false;
        }
        record.state = ImageState::Loading { placeholder };
        record.revision += 1;
        true
    }

    /// The request of `generation` ended with `result`. Coil's `Target.onSuccess` and
    /// `Target.onError`. Returns false, and drops the result, for an older generation.
    pub fn finish(&self, generation: u64, result: &ImageResult) -> bool {
        let mut record = self.lock();
        if record.generation != generation {
            return false;
        }
        record.state = match result {
            ImageResult::Success(s) => {
                record.last_good = Some(s.image.clone());
                record.cache_hold = s.cache_hold.clone();
                record.partition.clone_from(s.request.full_partition());
                ImageState::Success { image: s.image.clone(), data_source: s.data_source, source_size: s.source_size, is_still_frame: s.is_still_frame }
            }
            ImageResult::Error(e) => ImageState::Error { error: e.error.clone() },
        };
        record.revision += 1;
        true
    }

    /// The request of `generation` was cancelled. Returns false, and changes nothing, for an older
    /// generation.
    pub(super) fn cancelled(&self, generation: u64) -> bool {
        let mut record = self.lock();
        if record.generation != generation {
            return false;
        }
        record.state = ImageState::Cancelled;
        record.revision += 1;
        true
    }
}
