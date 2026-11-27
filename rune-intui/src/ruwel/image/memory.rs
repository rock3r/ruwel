//! The memory cache seam: [`MemoryCache`], its key and its value. #627 adds Ruwel's cache, a strong
//! LRU by bytes with a weak second level. Until then a loader has no memory cache unless the app
//! gives it one.
use rune::Image;
use std::collections::BTreeMap;

/// A memory cache key: the base key, its extras and the request's partition. Coil's
/// `MemoryCache.Key`, plus the partition, which Coil does not have: keys in different partitions
/// are different keys, so one user's cached image never answers another user's request.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MemoryCacheKey {
    pub key: String,
    pub extras: BTreeMap<String, String>,
    /// The request's partition. The loader always sets it from the request, also for a request's
    /// own memory cache key.
    pub partition: Option<String>,
}

impl MemoryCacheKey {
    /// A key with no extras and no partition.
    pub fn new(key: impl Into<String>) -> Self { MemoryCacheKey { key: key.into(), extras: BTreeMap::new(), partition: None } }

    /// This key in `partition`.
    pub fn in_partition(mut self, partition: impl Into<String>) -> Self {
        self.partition = Some(partition.into());
        self
    }
}

/// A cached image. Coil's `MemoryCache.Value`.
#[derive(Clone, Debug)]
pub struct MemoryCacheValue {
    pub image: Image,
    /// True when the image is smaller than the source.
    pub is_sampled: bool,
    pub disk_cache_key: Option<String>,
}

/// A memory cache of decoded images. The loader reads it inside the engine, after mapping and
/// keying, so interceptors see its hits. Coil's `MemoryCache`.
///
/// Methods take `&self`: a cache locks inside, and must never wait long, because #645 reads it from
/// views.
pub trait MemoryCache: Send + Sync {
    fn get(&self, key: &MemoryCacheKey) -> Option<MemoryCacheValue>;
    fn set(&self, key: MemoryCacheKey, value: MemoryCacheValue);
}
