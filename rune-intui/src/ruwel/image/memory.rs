//! The memory cache (#627): [`MemoryCache`], its key and its value, and Ruwel's own cache,
//! [`RealMemoryCache`]. Mirrors Coil 3.2.0's `MemoryCache`, `RealMemoryCache`,
//! `RealStrongMemoryCache`, `RealWeakMemoryCache` and the size rules of `MemoryCacheService`.
//!
//! [`RealMemoryCache`] has two levels, as Coil's has:
//! - a strong LRU of values, limited by bytes ([`DEFAULT_MEMORY_CACHE_BYTES`] by default);
//! - a weak level. A value that leaves the LRU stays reachable while a Ruwel result, such as a
//!   [`SuccessResult`](super::SuccessResult) or an [`ImageSlot`](super::ImageSlot), still holds it.
//!   A value that only a Rune element still draws is not found: the element holds Rune's pixels,
//!   not the value, and Rune keeps that link private.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::request::{ImageRequest, Partition, Precision, Scale, Size};
use lru::LruCache;
use rune::Image;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError, Weak};

/// The memory cache's default limit: 64 MiB. Coil 3.2.0 takes a share of the memory it assumes
/// on the JVM; Rust has no heap limit to take a share of (#625, "Differences").
pub const DEFAULT_MEMORY_CACHE_BYTES: u64 = 64 << 20;

/// A key extra that the loader adds for a request with animation on, so that a still result never
/// answers an animated request, and the other way round.
pub const EXTRA_ANIMATED: &str = "ruwel#animated";
/// A key extra with the declared identity of a request's own fetcher factory.
pub const EXTRA_FETCHER: &str = "ruwel#fetcher";
/// A key extra with the declared identity of a request's own decoder factory.
pub const EXTRA_DECODER: &str = "ruwel#decoder";
/// A key extra with the target size. Coil's `coil#size`: a key that has it is valid only for that
/// exact size. The loader adds it for a request with transformations, as Coil does.
pub const EXTRA_SIZE: &str = "ruwel#size";

/// A memory cache key: the base key, its extras and the request's partition. Coil's
/// `MemoryCache.Key`, plus the partition, which Coil does not have: keys in different partitions
/// are different keys, so one user's cached image never answers another user's request.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MemoryCacheKey {
    pub key: String,
    pub extras: BTreeMap<String, String>,
    /// The request's partition. The loader always sets it from the request, also for a request's
    /// own memory cache key and for its placeholder key.
    pub partition: Partition,
}

/// The key is often a URL, so it comes without the parts that can be a secret.
impl std::fmt::Debug for MemoryCacheKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryCacheKey").field("key", &super::request::without_secrets(&self.key)).field("extras", &self.extras).field("partition", &self.partition).finish()
    }
}

impl MemoryCacheKey {
    /// A key with no extras and no partition.
    pub fn new(key: impl Into<String>) -> Self { MemoryCacheKey { key: key.into(), extras: BTreeMap::new(), partition: Partition::default() } }

    /// This key in `partition`: the app's own, or a request's [`full_partition`](super::ImageRequest::full_partition).
    pub fn in_partition(mut self, partition: impl Into<Partition>) -> Self {
        self.partition = partition.into();
        self
    }

    /// This key with the extra `name` = `value`.
    pub fn with_extra(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.extras.insert(name.into(), value.into());
        self
    }
}

/// The SHA-256 hash of `value`, in hex. The caches keep hashes of private and varied header
/// values, never the values.
pub(super) fn sha256_hex(value: &[u8]) -> String {
    Sha256::digest(value).iter().map(|b| format!("{b:02x}")).collect()
}

/// The request headers that a response varies on, with a hash of the value each had. A cached
/// value with them answers only a request whose values have equal hashes (#625, "Request identity
/// and isolation").
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct VaryHashes(pub BTreeMap<String, Option<String>>);

/// The hash of the last value of `name` in `headers`, as [`ImageRequest::header_value`] reads it.
fn header_hash(headers: &[(String, String)], name: &str) -> Option<String> {
    headers.iter().rev().find(|(n, _)| n.eq_ignore_ascii_case(name)).map(|(_, v)| sha256_hex(v.as_bytes()))
}

impl VaryHashes {
    /// The hashes of `request`'s values for `names`. A header that the request does not have hashes
    /// to `None`.
    pub fn of(request: &ImageRequest, names: &[String]) -> VaryHashes { VaryHashes::of_headers(request.headers(), names) }
    /// The hashes of the values in `headers` for `names`.
    pub fn of_headers(headers: &[(String, String)], names: &[String]) -> VaryHashes {
        VaryHashes(names.iter().map(|n| (n.to_ascii_lowercase(), header_hash(headers, n))).collect())
    }
    /// True when `request` has equal hashes for every varied header.
    pub fn matches(&self, request: &ImageRequest) -> bool { self.matches_headers(request.headers()) }
    /// True when `headers` have equal hashes for every varied header.
    pub fn matches_headers(&self, headers: &[(String, String)]) -> bool { self.0.iter().all(|(name, hash)| header_hash(headers, name) == *hash) }
    pub fn is_empty(&self) -> bool { self.0.is_empty() }
}

/// A cached image. Coil's `MemoryCache.Value`. The cache shares it as an
/// `Arc<MemoryCacheValue>`: whoever holds that `Arc` keeps the value in the weak level.
#[derive(Clone, Debug)]
pub struct MemoryCacheValue {
    pub image: Image,
    /// True when the image is smaller than the source.
    pub is_sampled: bool,
    pub disk_cache_key: Option<String>,
    /// True for a vector source, such as an SVG. A vector rasterizes again at a larger size, so a
    /// full-size vector is not valid for a larger exact request, as a full-size raster is.
    pub is_vector: bool,
    /// True when the image plays an animation: the decoder says so, or a fetcher's own image came
    /// for a request with [`ImageRequest::animate`] on. The strong level does not keep it: a hit
    /// would resume the animation where a window last drew it (#641).
    pub is_animated: bool,
    /// The varied request headers' hashes, if the response had a `Vary` header.
    pub vary: VaryHashes,
    /// The source's size, if the decoder knew it. A hit reports it as a fresh load does.
    pub source_size: Option<[u32; 2]>,
    /// True when the image is the still first frame of an animated source.
    pub is_still_frame: bool,
    /// The source the decoder planned from, if it read one. [`is_valid`] plans a fresh decode
    /// from it.
    pub source: Option<super::sizing::SourceInfo>,
}

impl MemoryCacheValue {
    /// A still raster value that was not sampled.
    pub fn new(image: Image) -> Self {
        MemoryCacheValue { image, is_sampled: false, disk_cache_key: None, is_vector: false, is_animated: false, vary: VaryHashes::default(), source_size: None, is_still_frame: false, source: None }
    }
    pub fn sampled(mut self, is_sampled: bool) -> Self {
        self.is_sampled = is_sampled;
        self
    }
}

/// What a lookup that must not wait found.
#[derive(Clone, Debug)]
pub enum TryGet {
    Hit(Arc<MemoryCacheValue>),
    Miss,
    /// Another thread holds the cache's lock.
    Busy,
}

/// A memory cache of decoded images. The loader reads it inside the engine, after mapping and
/// keying, so interceptors see its hits. Coil's `MemoryCache`.
///
/// Methods take `&self`: a cache locks inside, and must never hold its lock long, because a view
/// can read it through [`try_get`](Self::try_get).
pub trait MemoryCache: Send + Sync {
    fn get(&self, key: &MemoryCacheKey) -> Option<Arc<MemoryCacheValue>>;
    fn set(&self, key: MemoryCacheKey, value: Arc<MemoryCacheValue>);
    /// Removes `key` from both levels. True if it was there. Coil's `remove`.
    fn remove(&self, key: &MemoryCacheKey) -> bool;
    /// Removes every entry from both levels. Coil's `clear`.
    fn clear(&self);
    /// Evicts the least recently used values from the strong level until it holds at most
    /// `bytes`. Evicted values move to the weak level. Coil's `trimToSize`.
    fn trim_to_size(&self, bytes: u64);
    /// The bytes in the strong level. Coil's `size`.
    fn size(&self) -> u64;
    /// The strong level's limit in bytes. Coil's `maxSize`.
    fn max_size(&self) -> u64;
    /// The keys in both levels. Coil's `keys`.
    fn keys(&self) -> Vec<MemoryCacheKey>;
    /// [`get`](Self::get), but without waiting for the lock: a view calls it on the fast path. The
    /// default says `Busy`, so a cache without its own `try_get` never takes the fast path.
    fn try_get(&self, _key: &MemoryCacheKey) -> TryGet { TryGet::Busy }
}

/// The bytes a value counts for: the decoded pixels Rune holds for its image, every mip of every
/// frame of an animation (Rune's `Image::decoded_bytes`, #641). It does not count other memory,
/// such as GPU textures. `None` while the image still decodes, or when it failed.
pub fn value_bytes(value: &MemoryCacheValue) -> Option<u64> { image_bytes(&value.image) }

/// [`value_bytes`] for an image: `Image::decoded_bytes`, or `None` while it decodes or after it
/// failed.
pub(crate) fn image_bytes(image: &rune::Image) -> Option<u64> {
    (image.is_ready() && image.error().is_none()).then(|| image.decoded_bytes() as u64)
}

struct Strong {
    value: Arc<MemoryCacheValue>,
    /// `None` until the image decodes. It counts as 0 bytes until then.
    bytes: Option<u64>,
}

struct Levels {
    strong: LruCache<MemoryCacheKey, Strong>,
    weak: HashMap<MemoryCacheKey, Weak<MemoryCacheValue>>,
    bytes: u64,
    max: u64,
    /// Strong values whose image still decodes, so their bytes are not counted yet.
    pending: usize,
    /// Sets since the weak level last dropped its dead entries.
    sets_since_prune: u32,
}

/// The weak level drops its dead entries after this many sets, as Coil's `RealWeakMemoryCache`
/// cleans up every 10 operations.
const PRUNE_EVERY: u32 = 10;

impl Levels {
    /// Counts the values that finished decoding, drops the ones that failed, and evicts to the
    /// limit. The scan runs only while a value is pending.
    fn settle(&mut self) {
        if self.pending > 0 {
            self.count_decoded();
        }
        let max = self.max;
        self.trim(max);
    }

    /// Counts the pending values whose images finished decoding, and drops the failed ones.
    /// A value that turns out larger than the whole limit moves to the weak level, as `set` does
    /// for one whose size is known.
    fn count_decoded(&mut self) {
        let (mut failed, mut oversized) = (Vec::new(), Vec::new());
        for (key, entry) in self.strong.iter_mut() {
            if entry.bytes.is_none() {
                if entry.value.image.error().is_some() {
                    failed.push(key.clone());
                } else if let Some(bytes) = value_bytes(&entry.value) {
                    if bytes > self.max {
                        oversized.push(key.clone());
                    } else {
                        entry.bytes = Some(bytes);
                        self.bytes += bytes;
                        self.pending -= 1;
                    }
                }
            }
        }
        for key in failed {
            self.strong.pop(&key);
            self.pending -= 1;
        }
        for key in oversized {
            if let Some(entry) = self.strong.pop(&key) {
                self.pending -= 1;
                self.weak.insert(key, Arc::downgrade(&entry.value));
            }
        }
    }

    /// Takes `entry`'s bytes, or its pending mark, off the totals.
    fn forget(&mut self, entry: &Strong) {
        match entry.bytes {
            Some(bytes) => self.bytes -= bytes,
            None => self.pending -= 1,
        }
    }

    fn trim(&mut self, max: u64) {
        while self.bytes > max {
            let Some((key, entry)) = self.strong.pop_lru() else { break };
            self.evicted(key, entry);
        }
    }

    /// A value left the strong level: it goes to the weak level (Coil's `entryRemoved`).
    fn evicted(&mut self, key: MemoryCacheKey, entry: Strong) {
        self.forget(&entry);
        self.weak.insert(key, Arc::downgrade(&entry.value));
    }

    fn get(&mut self, key: &MemoryCacheKey) -> Option<Arc<MemoryCacheValue>> {
        if let Some(entry) = self.strong.get(key) {
            return Some(entry.value.clone());
        }
        // A weak value is never counted, so `settle` does not see it: drop it here if its image
        // failed to decode.
        let found = self.weak.get(key).and_then(Weak::upgrade).filter(|v| v.image.error().is_none());
        if found.is_none() {
            self.weak.remove(key);
        }
        found
    }

    fn set(&mut self, key: MemoryCacheKey, value: Arc<MemoryCacheValue>) {
        if let Some(old) = self.strong.pop(&key) {
            self.forget(&old);
        }
        self.weak.remove(&key);
        let bytes = value_bytes(&value);
        // Coil keeps a value that is larger than the whole cache in the weak level only
        // (`RealStrongMemoryCache.set`). Ruwel does the same for an animation that plays, which
        // Coil keeps nowhere: a hit would resume it where a window last drew it, as Rune keeps
        // each animation's start while anything holds its pixels (#641).
        if value.is_animated || bytes.is_some_and(|b| b > self.max) {
            self.weak.insert(key, Arc::downgrade(&value));
        } else {
            match bytes {
                Some(b) => self.bytes += b,
                None => self.pending += 1,
            }
            self.strong.put(key, Strong { value, bytes });
        }
        self.sets_since_prune += 1;
        if self.sets_since_prune >= PRUNE_EVERY {
            self.sets_since_prune = 0;
            self.weak.retain(|_, w| w.strong_count() > 0);
        }
        self.settle();
    }
}

/// Ruwel's memory cache: a strong LRU limited by bytes, with a weak second level. See the module
/// docs. Coil's `RealMemoryCache`.
pub struct RealMemoryCache {
    levels: Mutex<Levels>,
    hits: AtomicU64,
    misses: AtomicU64,
}

impl Default for RealMemoryCache {
    fn default() -> Self { RealMemoryCache::new(DEFAULT_MEMORY_CACHE_BYTES) }
}

/// What a cache holds now, for a page or a log.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MemoryCacheStats {
    /// Values in the strong level.
    pub strong_entries: usize,
    /// Values in the weak level that something still holds.
    pub weak_entries: usize,
    /// Bytes in the strong level.
    pub bytes: u64,
    pub max_bytes: u64,
    /// Lookups that found a value, and lookups that did not.
    pub hits: u64,
    pub misses: u64,
}

impl RealMemoryCache {
    /// A cache whose strong level holds at most `max_bytes`.
    pub fn new(max_bytes: u64) -> Self {
        RealMemoryCache {
            levels: Mutex::new(Levels { strong: LruCache::unbounded(), weak: HashMap::new(), bytes: 0, max: max_bytes, pending: 0, sets_since_prune: 0 }),
            hits: AtomicU64::new(0),
            misses: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Levels> { self.levels.lock().unwrap_or_else(|e| e.into_inner()) }

    fn count(&self, found: &Option<Arc<MemoryCacheValue>>) {
        let counter = if found.is_some() { &self.hits } else { &self.misses };
        counter.fetch_add(1, Ordering::Relaxed);
    }

    /// The cache's entries, bytes, hits and misses.
    pub fn stats(&self) -> MemoryCacheStats {
        let mut levels = self.lock();
        levels.settle();
        let weak_entries = levels.weak.values().filter(|w| w.strong_count() > 0).count();
        MemoryCacheStats {
            strong_entries: levels.strong.len(),
            weak_entries,
            bytes: levels.bytes,
            max_bytes: levels.max,
            hits: self.hits.load(Ordering::Relaxed),
            misses: self.misses.load(Ordering::Relaxed),
        }
    }

    /// True when `key` is in the strong level.
    pub fn is_strong(&self, key: &MemoryCacheKey) -> bool { self.lock().strong.contains(key) }

    /// Holds the cache's lock until the guard drops, so that a test can see the fast path give up.
    #[cfg(test)]
    pub(super) fn hold_lock_for_test(&self) -> impl Drop + '_ { self.lock() }
}

impl MemoryCache for RealMemoryCache {
    fn get(&self, key: &MemoryCacheKey) -> Option<Arc<MemoryCacheValue>> {
        let found = {
            let mut levels = self.lock();
            levels.settle();
            levels.get(key)
        };
        self.count(&found);
        found
    }
    fn set(&self, key: MemoryCacheKey, value: Arc<MemoryCacheValue>) { self.lock().set(key, value) }
    fn remove(&self, key: &MemoryCacheKey) -> bool {
        let mut levels = self.lock();
        // Both levels, without a short circuit, as Coil's `RealMemoryCache.remove`.
        let strong = levels.strong.pop(key);
        if let Some(entry) = &strong {
            levels.forget(entry);
        }
        let weak = levels.weak.remove(key).is_some_and(|w| w.strong_count() > 0);
        strong.is_some() || weak
    }
    fn clear(&self) {
        let mut levels = self.lock();
        levels.strong.clear();
        levels.weak.clear();
        levels.bytes = 0;
        levels.pending = 0;
    }
    fn trim_to_size(&self, bytes: u64) {
        let mut levels = self.lock();
        levels.settle();
        levels.trim(bytes);
    }
    fn size(&self) -> u64 {
        let mut levels = self.lock();
        levels.settle();
        levels.bytes
    }
    fn max_size(&self) -> u64 { self.lock().max }
    fn keys(&self) -> Vec<MemoryCacheKey> {
        let levels = self.lock();
        let mut keys: Vec<_> = levels.strong.iter().map(|(k, _)| k.clone()).collect();
        keys.extend(levels.weak.iter().filter(|(k, w)| w.strong_count() > 0 && !levels.strong.contains(*k)).map(|(k, _)| k.clone()));
        keys
    }
    fn try_get(&self, key: &MemoryCacheKey) -> TryGet {
        let mut levels = match self.levels.try_lock() {
            Ok(levels) => levels,
            Err(TryLockError::Poisoned(e)) => e.into_inner(),
            Err(TryLockError::WouldBlock) => return TryGet::Busy,
        };
        // As `get`: count the values that finished decoding and drop the failed ones first. The
        // scan runs only while a value is pending.
        levels.settle();
        let found = levels.get(key);
        drop(levels);
        // Only a hit counts here: a miss goes on to the queue, whose `get` counts it.
        if found.is_some() {
            self.hits.fetch_add(1, Ordering::Relaxed);
        }
        match found {
            Some(value) => TryGet::Hit(value),
            None => TryGet::Miss,
        }
    }
}

/// True when `value` can answer `request` at `size`: a hit must give what a fresh load would give.
///
/// When the decoder reported its source ([`MemoryCacheValue::source`]), the check plans a fresh
/// decode with the decoder's own rule (`sizing::plan`), from every request field the decoder
/// reads: size, scale, precision, [`max_size`](ImageRequest::max_size) and
/// [`animate`](ImageRequest::animate). The value answers only when the fresh decode would play
/// it the same way (a playing animation, a still first frame or a still image) and give the same
/// size: within one pixel for an exact request, or no larger than the value for an inexact one,
/// as Coil's `Precision.INEXACT` accepts a larger image.
///
/// A value with no source, such as a fetcher's own image or a custom decoder's, falls back to
/// Coil's `MemoryCacheService.isCacheValueValidForSize` (`MemoryCacheService.kt:78-165`), with
/// Ruwel's additions:
/// - a raster decoded at its full source size is valid for any larger exact request, because Rune
///   never decodes more pixels than the source has (#625, "Differences"). A vector is not;
/// - a full-size value answers an original-size request only when it fits `max_size`;
/// - `max_size` limits only a defined side, as the decoder does.
///
/// In both cases a value with varied headers answers only a request with equal hashes, and a key
/// with a size answers only that size (`MemoryCacheService.kt:87-101`).
pub fn is_valid(request: &ImageRequest, key: &MemoryCacheKey, value: &MemoryCacheValue, size: Size, scale: Scale) -> bool {
    if !value.vary.matches(request) {
        return false;
    }
    let key_size = key.extras.get(EXTRA_SIZE);
    if key_size.is_some_and(|k| *k != size_text(size)) {
        return false;
    }
    // A transformed image's key holds everything that decides a fresh decode (`transform.rs`), and
    // its size can differ from the decode's.
    if let Some(source) = value.source.as_ref().filter(|_| request.transformations.is_empty()) {
        return answers_as_a_fresh_decode(request, value, source, size, scale);
    }
    if key_size.is_some() {
        return true;
    }
    let max = request.extras.get(&super::sizing::MAX_SIZE);
    // Decoded at full size (`MemoryCacheService.kt:104-106`). Ruwel: only when the full size fits
    // `max_size`, because a fresh original-size decode limits the source's size by it
    // (`compute_dst_size`). Coil checks its maximum only after this shortcut. An inexact request
    // goes on to Coil's rule, which accepts a larger image.
    let fits_max = || {
        let Some([w, h]) = value.image.size().or(value.source_size) else {
            return max.width == super::Dimension::Undefined && max.height == super::Dimension::Undefined;
        };
        let fits = |side: u32, m: super::Dimension| match m {
            super::Dimension::Pixels(m) => side <= m,
            super::Dimension::Undefined => true,
        };
        fits(w, max.width) && fits(h, max.height)
    };
    if !value.is_sampled && (size.is_original() || request.precision == Precision::Inexact) && fits_max() {
        return true;
    }
    if size.is_original() {
        return false;
    }
    let Some([src_w, src_h]) = value.image.size() else { return false };
    let (src_w, src_h) = (src_w as i64, src_h as i64);
    let px = |d: super::Dimension| match d {
        super::Dimension::Pixels(p) => p as i64,
        super::Dimension::Undefined => i64::from(i32::MAX),
    };
    // The maximum limits only a defined side, as the decoder's `compute_dst_size` does. Coil
    // 3.2.0's cache check also clamps an undefined side, which can accept a value of another size
    // than a fresh decode gives (recorded in docs/image-loading.md).
    let limit = |d: super::Dimension, m: super::Dimension| match d {
        super::Dimension::Pixels(_) => px(d).min(px(m)),
        super::Dimension::Undefined => px(d),
    };
    let (dst_w, dst_h) = (limit(size.width, max.width), limit(size.height, max.height));
    let both = dst_w != i64::from(i32::MAX) && dst_h != i64::from(i32::MAX);
    let width_percent = dst_w as f64 / src_w as f64;
    let height_percent = dst_h as f64 / src_h as f64;
    let (multiplier, difference) = match if both { scale } else { Scale::Fit } {
        Scale::Fill if width_percent > height_percent => (width_percent, (dst_w - src_w).abs()),
        Scale::Fill => (height_percent, (dst_h - src_h).abs()),
        Scale::Fit if width_percent < height_percent => (width_percent, (dst_w - src_w).abs()),
        Scale::Fit => (height_percent, (dst_h - src_h).abs()),
    };
    // One pixel of tolerance, for rounding when downsampling (`MemoryCacheService.kt:135-138`).
    if difference <= 1 {
        return true;
    }
    match request.precision {
        // Ruwel: a full-size raster is the most any decode can give.
        Precision::Exact => multiplier == 1.0 || (multiplier > 1.0 && !value.is_sampled && !value.is_vector),
        Precision::Inexact => multiplier <= 1.0,
    }
}

/// True when a fresh decode of `source` for `request` would give `value`: the same playback, and
/// the same size (within one pixel), or for an inexact request no larger than `value`.
fn answers_as_a_fresh_decode(request: &ImageRequest, value: &MemoryCacheValue, source: &super::sizing::SourceInfo, size: Size, scale: Scale) -> bool {
    let max = request.extras.get(&super::sizing::MAX_SIZE);
    let animate = request.extras.get(&super::sizing::ANIMATE);
    let fresh = super::sizing::plan(source, size, scale, request.precision, max, animate);
    if fresh.full_load != value.is_animated || fresh.still_frame != value.is_still_frame {
        return false;
    }
    let Some([width, height]) = value.image.size() else { return false };
    let (fresh_w, fresh_h) = fresh.loaded;
    match request.precision {
        Precision::Exact => width.abs_diff(fresh_w) <= 1 && height.abs_diff(fresh_h) <= 1,
        Precision::Inexact => width + 1 >= fresh_w && height + 1 >= fresh_h,
    }
}

/// A size as text, for [`EXTRA_SIZE`]: `"64x32"`, with `"-"` for an undefined side.
pub fn size_text(size: Size) -> String {
    let side = |d: super::Dimension| match d {
        super::Dimension::Pixels(p) => p.to_string(),
        super::Dimension::Undefined => "-".into(),
    };
    format!("{}x{}", side(size.width), side(size.height))
}
