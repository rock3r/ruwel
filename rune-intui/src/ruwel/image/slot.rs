//! [`ImageSlot`]: where a request's result lands, in place of Coil's `Target`.
//!
//! A slot is a shared handle to a small locked record: the current request, its partition, its
//! generation, its state, a revision number and the last good image. An equal request starts
//! nothing. A different request gets a new generation, and a result for an older generation is
//! dropped. #645 delivers results from workers and wakes windows; #634 adds presentations.
use super::request::ImageRequest;
use super::result::{DataSource, ImageResult, LoadError};
use rune::Image;
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

/// What a slot shows. Coil's `AsyncImagePainter.State`.
#[derive(Clone, Debug, Default)]
pub enum ImageState {
    /// No request has started.
    #[default]
    Empty,
    /// The request runs. `placeholder` is the image from the request's placeholder memory cache
    /// key, if the cache had it.
    Loading { placeholder: Option<Image> },
    /// The request loaded.
    Success { image: Image, data_source: DataSource },
    /// The request failed.
    Error { error: LoadError },
}

/// A copy of a slot's record.
#[derive(Clone, Debug, Default)]
pub struct SlotSnapshot {
    /// The current request, if any.
    pub request: Option<ImageRequest>,
    /// The current request's partition.
    pub partition: Option<String>,
    /// Goes up by 1 for each request that is not equal to the one before.
    pub generation: u64,
    /// Goes up by 1 for each change to the record. A memoized view takes it as an input.
    pub revision: u64,
    pub state: ImageState,
    /// The newest image that loaded in the current partition. A request in another partition
    /// clears it at once.
    pub last_good: Option<Image>,
}

/// Where a request's result lands. Clones share the record. See the module docs.
#[derive(Clone, Default)]
pub struct ImageSlot(pub(super) Arc<Mutex<SlotSnapshot>>);

impl ImageSlot {
    pub fn new() -> Self { Self::default() }

    fn lock(&self) -> MutexGuard<'_, SlotSnapshot> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }

    /// A copy of the record.
    pub fn snapshot(&self) -> SlotSnapshot { self.lock().clone() }

    /// A copy of the record, or `None` if another thread holds the lock. A view uses it, so that it
    /// never waits.
    pub fn try_snapshot(&self) -> Option<SlotSnapshot> {
        match self.0.try_lock() {
            Ok(record) => Some(record.clone()),
            Err(TryLockError::Poisoned(e)) => Some(e.into_inner().clone()),
            Err(TryLockError::WouldBlock) => None,
        }
    }

    pub fn state(&self) -> ImageState { self.lock().state.clone() }
    pub fn generation(&self) -> u64 { self.lock().generation }
    pub fn revision(&self) -> u64 { self.lock().revision }

    /// Records `request` as the slot's request. Returns `None` when the slot already has an equal
    /// request: nothing starts. Otherwise returns the new generation. A request in another
    /// partition clears the last good image at once.
    pub fn begin(&self, request: &ImageRequest) -> Option<u64> {
        let mut record = self.lock();
        if record.request.as_ref() == Some(request) {
            return None;
        }
        if record.partition != request.partition {
            record.last_good = None;
            record.state = ImageState::Empty;
        }
        record.generation += 1;
        record.revision += 1;
        record.request = Some(request.clone());
        record.partition = request.partition.clone();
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
                ImageState::Success { image: s.image.clone(), data_source: s.data_source }
            }
            ImageResult::Error(e) => ImageState::Error { error: e.error.clone() },
        };
        record.revision += 1;
        true
    }
}
