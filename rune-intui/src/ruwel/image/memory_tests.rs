//! Behaviour tests for the memory cache, its keys and partitions (#627).
//!
//! The size rules port every case of Coil 3.2.0's `MemoryCacheServiceTest`
//! (`coil-core/src/androidUnitTest/kotlin/coil3/memory/MemoryCacheServiceTest.kt`) that applies to
//! Ruwel. One case does not: `allowHardware=false`, because Ruwel has no hardware bitmaps. The other tests
//! cover the cache's levels and the isolation rules of #625's "Request identity and isolation".
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::super::*;
use super::{Recorder, RequestEvents, image, load};
use rune::{Image, ImageCache};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// A `width` × `height` image.
fn sized(width: u32, height: u32) -> Image {
    let cache = ImageCache::new(Arc::new(|| {}));
    let image = cache.rgba(width, height, vec![128; (width * height * 4) as usize]);
    image.wait().expect("decodes");
    image
}

/// Coil's test helper: a request, a cached image of `cached`'s size, sampled or not, and the
/// target `size`, with the plain key `"key"`.
fn valid(request: &ImageRequest, cached: &Image, is_sampled: bool, size: Size) -> bool {
    let value = MemoryCacheValue::new(cached.clone()).sampled(is_sampled);
    is_valid(request, &MemoryCacheKey::new("key"), &value, size, request.scale)
}

fn req(precision: Precision, scale: Scale) -> ImageRequest { ImageRequest::new("key").precision(precision).scale(scale) }

/// `isCacheValueValid - fill`.
#[test]
fn coil_is_cache_value_valid_fill() {
    let request = req(Precision::Inexact, Scale::Fill);
    let cached = sized(100, 100);
    assert!(!valid(&request, &cached, true, Size::new(200, 200)));
    assert!(!valid(&request, &cached, true, Size::new(150, 50)));
    assert!(valid(&request, &cached, true, Size::new(100, 100)));
    assert!(valid(&request, &cached, true, Size::new(50, 100)));
    assert!(valid(&request, &cached, true, Size::new(50, 50)));
    assert!(valid(&request, &sized(400, 200), true, Size::new(400, 200)));
}

/// `isCacheValueValid - fit`.
#[test]
fn coil_is_cache_value_valid_fit() {
    let request = req(Precision::Inexact, Scale::Fit);
    let cached = sized(100, 100);
    assert!(!valid(&request, &cached, true, Size::new(200, 200)));
    assert!(valid(&request, &cached, true, Size::new(150, 50)));
    assert!(valid(&request, &cached, true, Size::new(100, 100)));
    assert!(valid(&request, &cached, true, Size::new(50, 100)));
    assert!(valid(&request, &cached, true, Size::new(50, 50)));
    assert!(!valid(&request, &sized(200, 400), true, Size::new(400, 800)));
}

/// `isCacheValueValid - small not sampled cached drawable is valid`.
#[test]
fn coil_small_not_sampled_value_is_valid() {
    assert!(valid(&req(Precision::Inexact, Scale::Fill), &sized(100, 100), false, Size::new(200, 200)));
}

/// `isCacheValueValid - exact precision`.
#[test]
fn coil_is_cache_value_valid_exact_precision() {
    let c = sized(100, 100);
    assert!(!valid(&req(Precision::Exact, Scale::Fill), &c, true, Size::new(50, 50)));
    assert!(!valid(&req(Precision::Exact, Scale::Fit), &c, true, Size::new(50, 50)));
    assert!(valid(&req(Precision::Exact, Scale::Fill), &c, true, Size::new(100, 50)));
    assert!(!valid(&req(Precision::Exact, Scale::Fit), &c, true, Size::new(100, 50)));
    assert!(valid(&req(Precision::Exact, Scale::Fill), &c, true, Size::new(100, 100)));
    assert!(valid(&req(Precision::Exact, Scale::Fit), &c, true, Size::new(100, 100)));
    assert!(valid(&req(Precision::Exact, Scale::Fill), &sized(400, 200), true, Size::new(400, 200)));
    assert!(!valid(&req(Precision::Exact, Scale::Fit), &sized(200, 400), true, Size::new(400, 800)));
}

/// `isCacheValueValid - one pixel off`, with the regression test for coil-kt/coil#817.
#[test]
fn coil_is_cache_value_valid_one_pixel_off() {
    assert!(valid(&req(Precision::Exact, Scale::Fit), &sized(244, 600), true, Size::new(245, 600)));
    assert!(valid(&req(Precision::Inexact, Scale::Fit), &sized(244, 600), true, Size::new(245, 600)));
    assert!(!valid(&req(Precision::Exact, Scale::Fit), &sized(243, 595), true, Size::new(245, 600)));
    assert!(!valid(&req(Precision::Inexact, Scale::Fit), &sized(243, 595), true, Size::new(245, 600)));
    assert!(valid(&req(Precision::Inexact, Scale::Fit), &sized(175, 117), true, Size::new(176, 176)));
}

/// `isCacheValueValid - transformation that reduces size of output bitmap`. A key with a size,
/// which a request with transformations has, is valid only for exactly that size.
#[test]
fn coil_a_key_with_a_size_matches_only_that_size() {
    let key = MemoryCacheKey::new("key").with_extra(EXTRA_SIZE, size_text(Size::new(1000, 500)));
    let value = MemoryCacheValue::new(sized(200, 200)).sampled(true);
    let check = |precision, size| is_valid(&ImageRequest::new("key").precision(precision), &key, &value, size, Scale::Fit);
    assert!(!check(Precision::Inexact, Size::new(650, 400)));
    assert!(check(Precision::Exact, Size::new(1000, 500)));
    assert!(!check(Precision::Inexact, Size::new(1500, 1000)));
    assert!(!check(Precision::Exact, Size::new(800, 500)));
}

/// `isCacheValueValid - maxBitmapSize is respected`.
#[test]
fn coil_max_size_is_respected() {
    let request = ImageRequest::new("key").precision(Precision::Inexact).max_size(Size::new(100, 150));
    assert!(valid(&request, &sized(200, 200), true, Size::new(400, 400)));
    assert!(!valid(&ImageRequest::new("key").precision(Precision::Inexact), &sized(200, 200), true, Size::new(400, 400)));
    // Ruwel: the maximum limits only a defined side, as the decoder does. A 50 × undefined fill
    // decodes to 50 × 50, so a 100 × 100 value does not answer it; Coil's check would accept it.
    let fill = ImageRequest::new("key").scale(Scale::Fill).max_size(Size::new(100, 100));
    let half = Size { width: Dimension::Pixels(50), height: Dimension::Undefined };
    assert!(!valid(&fill, &sized(100, 100), true, half));
    assert!(valid(&fill, &sized(50, 50), true, half));
    // Ruwel: a full-size value answers an original-size request only within its maximum, as a
    // fresh decode limits the source by it.
    let limited = ImageRequest::new("key").max_size(Size::new(50, 50));
    assert!(!valid(&limited, &sized(100, 100), false, Size::ORIGINAL));
    assert!(valid(&limited, &sized(40, 40), false, Size::ORIGINAL));
}

/// `isCacheValueValid - Size_ORIGINAL`.
#[test]
fn coil_is_cache_value_valid_original_size() {
    let request = ImageRequest::new("key");
    assert!(!valid(&request, &sized(200, 400), true, Size::ORIGINAL));
    assert!(valid(&request, &sized(200, 400), false, Size::ORIGINAL));
}

/// `isCacheValueValid - Dimension_Original`.
#[test]
fn coil_is_cache_value_valid_undefined_dimension() {
    let request = ImageRequest::new("key").precision(Precision::Inexact);
    let c = sized(400, 200);
    let w = |px| Size { width: Dimension::Pixels(px), height: Dimension::Undefined };
    let h = |px| Size { width: Dimension::Undefined, height: Dimension::Pixels(px) };
    assert!(valid(&request, &c, true, w(400)));
    assert!(valid(&request, &c, true, h(200)));
    assert!(!valid(&request, &c, true, w(450)));
    assert!(!valid(&request, &c, true, h(250)));
    assert!(valid(&request, &c, false, w(450)));
    assert!(valid(&request, &c, false, h(250)));
}

/// A raster decoded at its full source size is valid for any larger exact request: Rune never
/// decodes more pixels than the source has. A vector is not, because it rasterizes again.
#[test]
fn a_full_size_raster_is_valid_for_a_larger_exact_request_and_an_svg_is_not() {
    let request = ImageRequest::new("key").size(SizeSpec::Fixed(Size::new(256, 256)));
    let key = MemoryCacheKey::new("key");
    let raster = MemoryCacheValue::new(sized(64, 64));
    assert!(is_valid(&request, &key, &raster, Size::new(256, 256), Scale::Fit));
    assert!(!is_valid(&request, &key, &raster.clone().sampled(true), Size::new(256, 256), Scale::Fit), "a sampled raster can decode larger");
    let svg = MemoryCacheValue { is_vector: true, ..MemoryCacheValue::new(sized(32, 32)) };
    assert!(!is_valid(&request, &key, &svg, Size::new(256, 256), Scale::Fit), "a 32 px SVG is not valid for 256 px");
    assert!(is_valid(&request, &key, &svg, Size::new(32, 32), Scale::Fit));
    // Ruwel's SVG decoder limits its output by `max_size`, so the check does too: a 100 px SVG
    // does not answer a 100 px request with a 50 px maximum, and the 50 px decode does.
    let limited = ImageRequest::new("key").size(SizeSpec::Fixed(Size::new(100, 100))).max_size(Size::new(50, 50));
    let svg_at = |px| MemoryCacheValue { is_vector: true, ..MemoryCacheValue::new(sized(px, px)) };
    assert!(!is_valid(&limited, &key, &svg_at(100), Size::new(100, 100), Scale::Fit), "over the maximum");
    assert!(is_valid(&limited, &key, &svg_at(50), Size::new(100, 100), Scale::Fit), "what a fresh decode gives");
}

/// The key: Coil's `newCacheKey` cases, plus the partition, the animation setting and a request's
/// own factory identities.
#[test]
fn keys_hold_extras_partition_animation_and_factory_identities() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let red = || Arc::new(rig.red.clone());
    // `newCacheKey - null key`: data that no keyer keys has no key.
    #[derive(Debug, PartialEq)]
    struct Mine;
    let s = loader.execute(ImageRequest::new(ImageData::Custom(Arc::new(Mine))).fetcher_factory(red())).into_success();
    assert_eq!(s.memory_cache_key, None);
    // `newCacheKey - simple key`.
    let s = loader.execute(ImageRequest::new("u").fetcher_factory(red())).into_success();
    assert_eq!(s.memory_cache_key.unwrap().key, "u");
    // `newCacheKey - params only`, with Ruwel's partition, animation setting and factory identity.
    let s = loader.execute(ImageRequest::new("u").memory_cache_key_extra("k1", "v1").partition("p").animate(true).fetcher_factory(red())).into_success();
    let key = s.memory_cache_key.expect("stored");
    assert_eq!((key.key.as_str(), key.partition.app()), ("u", Some("p")));
    let extras: Vec<_> = key.extras.iter().map(|(k, v)| format!("{k}={v}")).collect();
    assert_eq!(extras, ["k1=v1", "ruwel#animated=true", "ruwel#fetcher=red"]);
}

/// Strong-level eviction by bytes, and Coil's `remove`, `clear` and `trimToSize`.
#[test]
fn the_strong_level_evicts_by_bytes_and_supports_remove_clear_and_trim() {
    // A 10 × 10 image holds (100 + 25) × 4 = 500 bytes: Rune decodes the first two mip levels up front; the cache holds two.
    let cache = RealMemoryCache::new(1000);
    let key = |n: &str| MemoryCacheKey::new(n);
    for n in ["a", "b", "c"] {
        cache.set(key(n), Arc::new(MemoryCacheValue::new(sized(10, 10))));
    }
    assert_eq!(cache.size(), 1000);
    assert_eq!(value_bytes(&MemoryCacheValue::new(sized(10, 10))), Some(500));
    // `a` was least recently used. Nothing holds it, so the weak level lost it too.
    assert!(cache.get(&key("a")).is_none());
    assert!(cache.is_strong(&key("b")) && cache.is_strong(&key("c")));

    // Reading `b` makes `c` the least recently used.
    let held_b = cache.get(&key("b")).unwrap();
    cache.set(key("d"), Arc::new(MemoryCacheValue::new(sized(10, 10))));
    assert!(!cache.is_strong(&key("c")) && cache.is_strong(&key("b")));

    // trim: evicted values move to the weak level, where a holder keeps them.
    cache.trim_to_size(0);
    assert_eq!(cache.size(), 0);
    assert!(cache.get(&key("b")).is_some(), "held: found in the weak level");
    assert!(cache.get(&key("d")).is_none(), "not held: gone");

    // remove takes a key out of both levels.
    assert!(cache.remove(&key("b")));
    assert!(cache.get(&key("b")).is_none());
    assert!(!cache.remove(&key("b")));

    // clear empties both levels, even for values that are still held.
    cache.set(key("e"), Arc::new(MemoryCacheValue::new(sized(10, 10))));
    let held_e = cache.get(&key("e")).unwrap();
    cache.trim_to_size(0);
    cache.clear();
    assert!(cache.get(&key("e")).is_none() && cache.keys().is_empty());
    drop((held_b, held_e));

    // A value larger than the cache goes to the weak level only, as in Coil.
    let big = Arc::new(MemoryCacheValue::new(sized(20, 20)));
    cache.set(key("big"), big.clone());
    assert!(!cache.is_strong(&key("big")) && cache.get(&key("big")).is_some());
    let stats = cache.stats();
    assert_eq!((stats.strong_entries, stats.weak_entries, stats.bytes), (0, 1, 0));
}

/// An image that still decodes counts once its size is known, and one that fails to decode
/// leaves the cache.
#[test]
fn decoding_images_count_once_decoded_and_failed_ones_leave() {
    let images = ImageCache::new(Arc::new(|| {}));
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, 10, 10);
        encoder.set_color(png::ColorType::Rgba);
        encoder.write_header().unwrap().write_image_data(&[200; 400]).unwrap();
    }
    let cache = RealMemoryCache::new(1 << 20);
    let good = images.load(png);
    let bad = images.load(b"not an image".as_slice());
    cache.set(MemoryCacheKey::new("good"), Arc::new(MemoryCacheValue::new(good.clone())));
    cache.set(MemoryCacheKey::new("bad"), Arc::new(MemoryCacheValue::new(bad.clone())));
    good.wait().expect("decodes");
    assert!(bad.wait().is_err());
    assert_eq!(cache.size(), 500);
    assert!(cache.get(&MemoryCacheKey::new("bad")).is_none());
    assert!(cache.get(&MemoryCacheKey::new("good")).is_some());
    assert_eq!(cache.keys(), [MemoryCacheKey::new("good")]);
}

/// The fast path's lookup also drops a value whose image failed to decode, so it never answers
/// with it.
#[test]
fn the_fast_path_lookup_drops_failed_images() {
    let images = ImageCache::new(Arc::new(|| {}));
    let cache = RealMemoryCache::new(1 << 20);
    let bad = images.load(b"not an image".as_slice());
    cache.set(MemoryCacheKey::new("bad"), Arc::new(MemoryCacheValue::new(bad.clone())));
    assert!(bad.wait().is_err());
    assert!(matches!(cache.try_get(&MemoryCacheKey::new("bad")), TryGet::Miss));
}

/// A held value in the weak level whose image failed to decode is not found, through either
/// lookup.
#[test]
fn a_failed_image_in_the_weak_level_is_not_found() {
    let images = ImageCache::new(Arc::new(|| {}));
    let cache = RealMemoryCache::new(1 << 20);
    for (n, key) in ["a", "b"].into_iter().enumerate() {
        let bad = images.load(format!("not an image {n}").into_bytes());
        // An animated value goes to the weak level at once; the test holds it there.
        let held = Arc::new(MemoryCacheValue { is_animated: true, ..MemoryCacheValue::new(bad.clone()) });
        cache.set(MemoryCacheKey::new(key), held.clone());
        assert!(bad.wait().is_err());
        let found = if key == "a" { cache.get(&MemoryCacheKey::new(key)).is_some() } else { matches!(cache.try_get(&MemoryCacheKey::new(key)), TryGet::Hit(_)) };
        assert!(!found, "{key}");
        drop(held);
    }
}

/// An image that decodes larger than the whole cache goes to the weak level, and does not evict
/// the values that fit.
#[test]
fn a_pending_image_that_decodes_too_large_goes_to_the_weak_level() {
    let images = ImageCache::new(Arc::new(|| {}));
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(40, 40, image::Rgba([1, 2, 3, 255])).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
    // 40 × 40 with its first two mips is 8000 bytes, over the 2000-byte limit; each 10 × 10 value is 500.
    let cache = RealMemoryCache::new(2000);
    for n in ["a", "b"] {
        cache.set(MemoryCacheKey::new(n), Arc::new(MemoryCacheValue::new(sized(10, 10))));
    }
    let big_image = images.load(png);
    let big = Arc::new(MemoryCacheValue::new(big_image.clone()));
    cache.set(MemoryCacheKey::new("big"), big.clone());
    big_image.wait().expect("decodes");
    assert_eq!(cache.size(), 1000, "the values that fit stay");
    assert!(cache.is_strong(&MemoryCacheKey::new("a")) && cache.is_strong(&MemoryCacheKey::new("b")));
    assert!(!cache.is_strong(&MemoryCacheKey::new("big")) && cache.get(&MemoryCacheKey::new("big")).is_some());
    drop(big);
    assert!(cache.get(&MemoryCacheKey::new("big")).is_none());
}

/// A value that leaves the strong level is found while a slot holds it, and not found when only
/// a drawing element holds its pixels.
#[test]
fn the_weak_level_finds_a_value_while_a_slot_holds_it() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let slot = ImageSlot::new();
    let request = ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(rig.red.clone()));
    load(&loader, &slot, request.clone());
    let ImageState::Success { image, .. } = slot.state() else { panic!("expected success") };
    let key = loader.execute(request.clone()).into_success().memory_cache_key.unwrap();
    rig.cache.trim_to_size(0);
    assert!(!rig.cache.is_strong(&key));
    assert!(rig.cache.get(&key).is_some(), "the slot holds it");

    // A Rune element that draws the image holds its pixels. That does not keep the value.
    let drawn = image.pixels().clone();
    drop(image);
    drop(slot);
    assert!(released(&rig.cache, &key), "only a drawing element holds it");
    drop(drawn);
}

/// True once `cache` no longer finds `key`, within five seconds. The handle reports a request
/// ended when its events ran (`dispatch::delivered`), and its worker drops its own copy of the
/// result only after that: a test that drops every other holder can still see that copy for a
/// moment. Nightly run 48911388050 on Linux did; this Mac, 1 run in 400 under load.
fn released(cache: &RealMemoryCache, key: &MemoryCacheKey) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while cache.get(key).is_some() {
        if std::time::Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    true
}

/// Two requests for one URL with different fetcher factories, red and blue, one after the other
/// with a warm cache: each gets its own colour.
#[test]
fn requests_with_different_factories_get_their_own_images() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let url = "https://example.com/a.png";
    for _ in 0..2 {
        let red = loader.execute(ImageRequest::new(url).fetcher_factory(Arc::new(rig.red.clone()))).into_success();
        let blue = loader.execute(ImageRequest::new(url).fetcher_factory(Arc::new(rig.blue.clone()))).into_success();
        assert_eq!(red.image.id(), rig.red.image.id());
        assert_eq!(blue.image.id(), rig.blue.image.id());
    }
    assert_eq!((rig.red.fetches(), rig.blue.fetches()), (1, 1), "the second round hits the cache for each");
}

/// A request with its own factory and no declared identity neither reads nor writes the cache.
#[test]
fn an_undeclared_own_factory_does_not_use_the_cache() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let anon = Colour::new(30, None);
    for _ in 0..2 {
        let r = loader.execute(ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(anon.clone()))).into_success();
        assert_eq!((r.data_source, r.memory_cache_key.as_ref()), (DataSource::Network, None));
    }
    assert_eq!(anon.fetches(), 2);
    assert!(rig.cache.keys().is_empty());
}

/// Fetches fixed encoded bytes, which Rune's decoder decodes.
#[derive(Clone)]
struct Encoded(Arc<[u8]>, &'static str);
struct EncodedFetcher(Arc<[u8]>);
impl FetcherFactory for Encoded {
    fn create(&self, _: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { Some(Box::new(EncodedFetcher(self.0.clone()))) }
    fn identity(&self) -> Option<String> { Some(self.1.into()) }
}
impl Fetcher for EncodedFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(self.0.clone()), mime_type: None, data_source: DataSource::Network, vary: Vary::None })))
    }
}

/// A fetcher's own decoded image.
struct OwnImage(Image);
struct OwnImageFetcher(Image);
impl FetcherFactory for OwnImage {
    fn create(&self, _: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { Some(Box::new(OwnImageFetcher(self.0.clone()))) }
    fn identity(&self) -> Option<String> { Some("own-image".into()) }
}
impl Fetcher for OwnImageFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> { Ok(Some(FetchResult::Image { image: self.0.clone(), is_sampled: false, data_source: DataSource::Memory })) }
}

/// A GIF of 32 × 32 pixels with `frames` frames, and a PNG of 32 × 32 pixels.
fn gif(frames: usize) -> Arc<[u8]> {
    let mut out = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut out);
        encoder.set_repeat(image::codecs::gif::Repeat::Infinite).unwrap();
        for i in 0..frames {
            let buffer = image::RgbaImage::from_pixel(32, 32, image::Rgba([(i * 90) as u8, 80, 200, 255]));
            encoder.encode_frame(image::Frame::from_parts(buffer, 0, 0, image::Delay::from_numer_denom_ms(100, 1))).unwrap();
        }
    }
    out.into()
}
fn png() -> Arc<[u8]> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(32, 32, image::Rgba([10, 200, 10, 255])).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out.into()
}

/// Only an image that plays an animation stays out of the strong level, as Coil keeps no
/// animation in memory: a hit would resume it where a window last drew it (#641). A still image,
/// or an animation decoded as its first frame, is kept strongly even with `animate(true)`. A still
/// result never answers an animated request.
#[test]
fn only_images_that_play_are_kept_out_of_the_strong_level() {
    let cache = Arc::new(RealMemoryCache::default());
    let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
    let loader = ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(decoder)).memory_cache(cache.clone()).build();
    let load = |name: &str, factory: Arc<dyn FetcherFactory>, animate: bool, max: Option<Size>| {
        let mut request = ImageRequest::new(format!("https://example.com/{name}")).fetcher_factory(factory).animate(animate);
        if let Some(max) = max {
            request = request.max_size(max);
        }
        loader.execute(request).into_success()
    };

    // A still PNG with animation on: kept strongly.
    let still = load("a.png", Arc::new(Encoded(png(), "png")), true, None);
    assert!(cache.is_strong(still.memory_cache_key.as_ref().unwrap()), "a still image with animate(true)");

    // An animated GIF that plays: weak only, while the result holds it.
    let plays = load("a.gif", Arc::new(Encoded(gif(3), "gif")), true, None);
    assert!(!plays.is_still_frame);
    let key = plays.memory_cache_key.clone().unwrap();
    assert!(!cache.is_strong(&key) && cache.get(&key).is_some(), "a played animation");
    drop(plays);
    assert!(cache.get(&key).is_none());

    // The same GIF over its maximum size loads as a still first frame: kept strongly.
    let first = load("b.gif", Arc::new(Encoded(gif(3), "gif")), true, Some(Size::new(16, 16)));
    assert!(first.is_still_frame);
    assert!(cache.is_strong(first.memory_cache_key.as_ref().unwrap()), "an animation's first frame");
    // A hit reports the source as the fresh load did. (A fixed size: like Coil, an original-size
    // request never takes a sampled value.)
    let sized_first = || {
        let request = ImageRequest::new("https://example.com/d.gif").fetcher_factory(Arc::new(Encoded(gif(3), "gif")));
        loader.execute(request.animate(true).max_size(Size::new(16, 16)).size(SizeSpec::Fixed(Size::new(16, 16)))).into_success()
    };
    let fresh = sized_first();
    let again = sized_first();
    assert_eq!((fresh.data_source, again.data_source), (DataSource::Network, DataSource::MemoryCache));
    assert!(fresh.is_still_frame && fresh.source_size.is_some());
    assert_eq!((again.source_size, again.is_still_frame), (fresh.source_size, true));
    // A cached first frame does not answer an animated request that a fresh decode plays.
    let gif_request = |max: Size| {
        let request = ImageRequest::new("https://example.com/e.gif").fetcher_factory(Arc::new(Encoded(gif(3), "gif")));
        loader.execute(request.animate(true).scale(Scale::Fill).max_size(max)).into_success()
    };
    let narrow = gif_request(Size::new(16, 32));
    assert!(narrow.is_still_frame && !narrow.is_sampled, "a full-resolution first frame");
    let wide = gif_request(Size::new(64, 64));
    assert_eq!(wide.data_source, DataSource::Network);
    assert!(!wide.is_still_frame, "plays");
    // The reverse: while the playing animation is held, a request whose limit gives a still
    // frame decodes again.
    let request = ImageRequest::new("https://example.com/e.gif").fetcher_factory(Arc::new(Encoded(gif(3), "gif")));
    let limited = loader.execute(request.animate(true).scale(Scale::Fill).size(SizeSpec::Fixed(Size::new(32, 32))).max_size(Size::new(16, 32))).into_success();
    assert_eq!(limited.data_source, DataSource::Network);
    assert!(limited.is_still_frame);
    drop(wide);

    // A still result does not answer an animated request for the same URL.
    let still_gif = load("c.gif", Arc::new(Encoded(gif(3), "gif")), false, None);
    assert!(still_gif.is_still_frame && cache.is_strong(still_gif.memory_cache_key.as_ref().unwrap()));
    assert_eq!(load("c.gif", Arc::new(Encoded(gif(3), "gif")), true, None).data_source, DataSource::Network);

    // A fetcher's own image cannot say whether it plays: with animation on, it is weak only.
    let own = load("own", Arc::new(OwnImage(image(5))), true, None);
    assert!(!cache.is_strong(own.memory_cache_key.as_ref().unwrap()));
    let own_still = load("own", Arc::new(OwnImage(image(5))), false, None);
    assert!(cache.is_strong(own_still.memory_cache_key.as_ref().unwrap()));
}

/// A POST, or a request with a body, is not cached unless it gives its own key.
#[test]
fn a_post_is_not_cached() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let base = || ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(rig.red.clone()));
    for request in [base().method("post"), base().body(vec![1u8])] {
        for _ in 0..2 {
            assert_eq!(loader.execute(request.clone()).into_success().data_source, DataSource::Network);
        }
    }
    assert!(rig.cache.keys().is_empty());
    let own = base().method("POST").memory_cache_key("mine");
    loader.execute(own.clone());
    assert_eq!(loader.execute(own).into_success().data_source, DataSource::MemoryCache);
}

/// A `Vary` response is reused only for equal header hashes, and the cache keeps hashes, not
/// values. A response that varies on `Cookie` or on `*` is not reused.
#[test]
fn vary_responses_are_reused_only_for_equal_header_hashes() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let varying = |vary: &str| Colour { vary: Vary::parse(vary), ..rig.red.clone() };
    let request = |f: &Colour, lang: &str| ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(f.clone())).header("Accept-Language", lang);

    let f = varying("Accept-Language");
    let first = loader.execute(request(&f, "en")).into_success();
    assert_eq!(first.data_source, DataSource::Network);
    assert_eq!(loader.execute(request(&f, "en")).into_success().data_source, DataSource::MemoryCache);
    assert_eq!(loader.execute(request(&f, "it")).into_success().data_source, DataSource::Network);
    let value = rig.cache.get(&first.memory_cache_key.unwrap()).unwrap();
    let hashes = format!("{:?}", value.vary);
    assert!(hashes.contains("accept-language") && !hashes.contains("\"it\"") && !hashes.contains("\"en\""), "{hashes}");

    for vary in ["Cookie", "Accept, cookie", "*", "direct:COOKIE"] {
        rig.cache.clear();
        // A fetcher can also build the names itself, in any case.
        let f = match vary.strip_prefix("direct:") {
            Some(name) => Colour { vary: Vary::Headers(vec![name.into()]), ..rig.red.clone() },
            None => varying(vary),
        };
        let r = |f: &Colour| request(f, "en").header("Cookie", "id=1");
        loader.execute(r(&f));
        assert_eq!(loader.execute(r(&f)).into_success().data_source, DataSource::Network, "Vary: {vary}");
        assert!(rig.cache.keys().is_empty(), "Vary: {vary}");
    }
}

/// Two requests for one URL with different `Authorization` headers, one after the other, get
/// different partitions and never share an entry. The partition holds a hash, never the value.
#[test]
fn different_authorization_headers_never_share_an_entry() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let request = |token: &str| ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(rig.red.clone())).header("Authorization", token);
    let alice = loader.execute(request("Bearer alice-secret")).into_success();
    let bob = loader.execute(request("Bearer bob-secret")).into_success();
    assert_eq!((alice.data_source, bob.data_source), (DataSource::Network, DataSource::Network));
    assert_eq!(loader.execute(request("Bearer alice-secret")).into_success().data_source, DataSource::MemoryCache);
    let (pa, pb) = (alice.request.full_partition().clone(), bob.request.full_partition().clone());
    assert_ne!(pa, pb);
    assert!(!format!("{pa:?}").contains("alice") && !format!("{:?}", rig.cache.keys()).contains("secret"));
    // No header, no partition: a third user without credentials gets neither entry.
    assert_eq!(loader.execute(ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(rig.red.clone()))).into_success().data_source, DataSource::Network);
}

/// The partition from private headers: case does not matter, the app can mark more headers, and
/// an app partition combines with it.
#[test]
fn private_headers_derive_the_partition() {
    let a = ImageRequest::new("u").header("authorization", "t");
    let b = ImageRequest::new("u").header("AUTHORIZATION", "t");
    assert_eq!(a.full_partition(), b.full_partition());
    assert!(!a.full_partition().is_shared() && a.full_partition().app().is_none());
    assert!(ImageRequest::new("u").header("X-Tenant", "1").full_partition().is_shared());
    let tenant = |v: &str| ImageRequest::new("u").private_header("x-tenant").header("X-Tenant", v).full_partition().clone();
    assert!(!tenant("1").is_shared() && tenant("1") != tenant("2"));
    // A repeated private header: the order of its values decides the effective one, so it counts.
    let twice = |a: &str, b: &str| ImageRequest::new("u").header("Authorization", a).header("Authorization", b).full_partition().clone();
    assert_ne!(twice("alice", "bob"), twice("bob", "alice"));
    // Each value is a part of its own, whatever text it has.
    let of = |headers: &[(&str, &str)]| headers.iter().fold(ImageRequest::new("u"), |r, (n, v)| r.header(*n, *v)).full_partition().clone();
    assert_ne!(of(&[("authorization", "a"), ("authorization", ""), ("authorization", "cookie"), ("authorization", "b")]), of(&[("authorization", "a"), ("cookie", "b")]));
    assert_eq!(ImageRequest::new("u").header("Cookie", "c").header("Authorization", "t").full_partition(), ImageRequest::new("u").header("Authorization", "t").header("Cookie", "c").full_partition());
    let both = ImageRequest::new("u").partition("session-1").header("Cookie", "c").full_partition().clone();
    assert!(both.app() == Some("session-1") && both != "session-1".into());
    assert_eq!(*ImageRequest::new("u").partition("session-1").full_partition(), "session-1".into());
}

/// A request that sends the browser's cookies needs the app's partition (#637): Ruwel cannot see the
/// cookies. Without one it fetches nothing, whether a view, a preload or `execute` makes it. The
/// partition from a private header is not enough, as the cookies can change without it.
#[test]
fn credentials_need_a_partition_from_the_app() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let request = |credentials| ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(rig.red.clone())).web_credentials(credentials);
    for credentials in [WebCredentials::SameOrigin, WebCredentials::Include] {
        for request in [request(credentials), request(credentials).header("Authorization", "t"), request(credentials).partition("")] {
            let ImageResult::Error(error) = loader.execute(request.clone()) else { panic!("{request:?} loaded") };
            assert_eq!(error.error, LoadError::CredentialsWithoutPartition);
            loader.preload(request.clone()).wait();
            let slot = ImageSlot::new();
            load(&loader, &slot, request);
            assert!(matches!(slot.state(), ImageState::Error { error: LoadError::CredentialsWithoutPartition }), "{:?}", slot.state());
        }
        assert_eq!(rig.red.fetches(), 0);
    }
    loader.execute(request(WebCredentials::Include).partition("alice")).into_success();
    assert_eq!(rig.red.fetches(), 1);
    // Nor does such a request show what the cache holds for it, on the fast path or as a placeholder.
    let unnamed = request(WebCredentials::Include).memory_cache_key("a");
    for key in ["a", "thumb"] {
        rig.cache.set(MemoryCacheKey::new(key).in_partition(unnamed.full_partition().clone()), Arc::new(MemoryCacheValue::new(image(9))));
    }
    let slot = ImageSlot::new();
    load(&loader, &slot, unnamed.clone());
    assert!(matches!(slot.state(), ImageState::Error { error: LoadError::CredentialsWithoutPartition }), "{:?}", slot.state());
    struct Look(ImageSlot, Arc<Mutex<Option<ImageState>>>);
    impl Interceptor for Look {
        fn intercept(&self, chain: Chain<'_>) -> ImageResult {
            *self.1.lock().unwrap() = Some(self.0.state());
            chain.proceed()
        }
    }
    let (slot, seen) = (ImageSlot::new(), Arc::new(Mutex::default()));
    let loader = rig.loader(ImageLoader::builder().interceptor(Look(slot.clone(), seen.clone())));
    load(&loader, &slot, unnamed.placeholder_memory_cache_key(MemoryCacheKey::new("thumb")));
    let seen = seen.lock().unwrap().take();
    assert!(matches!(seen, Some(ImageState::Loading { placeholder: None })), "{seen:?}");
}

/// An image that loaded with the browser's cookies answers only a request that sends them in the
/// same way, for the same session, also under a memory cache key of the app's own (#637).
#[test]
fn an_image_loaded_with_cookies_stays_in_its_session() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let source = |credentials, session: &str| {
        let request = ImageRequest::new("https://example.com/a.png").memory_cache_key("avatar").fetcher_factory(Arc::new(rig.red.clone()));
        loader.execute(request.partition(session).web_credentials(credentials)).into_success().data_source
    };
    for (credentials, session) in [(WebCredentials::Include, "alice"), (WebCredentials::Include, "bob"), (WebCredentials::SameOrigin, "alice"), (WebCredentials::Omit, "alice")] {
        assert_eq!(source(credentials, session), DataSource::Network, "{credentials:?} {session}");
    }
    assert_eq!(source(WebCredentials::Include, "alice"), DataSource::MemoryCache);
}

/// The parts of a partition never stand in for each other: an app's partition that reads like
/// another request's parts is still only a name (#637).
#[test]
fn a_partitions_parts_are_never_mistaken_for_each_other() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let request = || ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(rig.red.clone()));
    loader.execute(request().partition("alice").web_credentials(WebCredentials::Include)).into_success();
    let named = loader.execute(request().partition("alice+web-credentials:include")).into_success();
    assert_eq!(named.data_source, DataSource::Network);
}

/// A placeholder key is read in the request's partition, so another user's image never shows.
#[test]
fn a_placeholder_is_read_in_the_requests_partition() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    rig.cache.set(MemoryCacheKey::new("thumb"), Arc::new(MemoryCacheValue::new(image(9))));
    let request = ImageRequest::new("https://example.com/a.png").fetcher_factory(Arc::new(rig.red.clone())).placeholder_memory_cache_key(MemoryCacheKey::new("thumb"));
    assert!(loader.execute(request.clone()).into_success().is_placeholder_cached);
    rig.cache.clear();
    rig.cache.set(MemoryCacheKey::new("thumb"), Arc::new(MemoryCacheValue::new(image(9))));
    assert!(!loader.execute(request.partition("bob")).into_success().is_placeholder_cached);
}

/// The fast path: a URL with a fixed size and a warm cache shows in the slot when `load_into`
/// returns, and its events, fired later on a worker, are those of a queued hit.
#[test]
fn the_fast_path_shows_a_hit_at_once_with_the_queued_hits_events() {
    let rig = Rig::new();
    let events = Arc::new(Recorder::default());
    let loader = rig.loader(ImageLoader::builder().event_listener(events.clone()));
    let request = || {
        ImageRequest::new("https://example.com/a.png")
            .size(SizeSpec::Fixed(Size::new(64, 64)))
            .fetcher_factory(Arc::new(rig.red.clone()))
            .listener(Arc::new(RequestEvents(events.clone())))
    };
    loader.execute(request());
    events.take();
    loader.execute(request());
    let queued = events.take();

    let slot = ImageSlot::new();
    let start = loader.load_into(&slot, request());
    let LoadStart::Started { memory_cache_hit: true, handle, .. } = start else { panic!("expected the fast path: {start:?}") };
    let ImageState::Success { image, data_source, .. } = slot.state() else { panic!("expected the hit in the slot at once") };
    assert_eq!((image.id(), data_source), (rig.red.image.id(), DataSource::MemoryCache));
    handle.wait();
    assert!(handle.is_disposed());
    assert_eq!(events.take(), queued);
    assert_eq!(rig.red.fetches(), 1);
}

/// A view after a preload of the same request is a memory cache hit, on the fast path, and the
/// image is fetched once (#636).
#[test]
fn a_view_after_a_preload_is_a_memory_cache_hit() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let request = || ImageRequest::new("https://example.com/a.png").size(SizeSpec::Fixed(Size::new(64, 64))).fetcher_factory(Arc::new(rig.red.clone()));
    let preload = loader.preload(request());
    preload.wait();
    let slot = ImageSlot::new();
    let start = loader.load_into(&slot, request());
    assert!(matches!(start, LoadStart::Started { memory_cache_hit: true, .. }), "{start:?}");
    let ImageState::Success { image, data_source, .. } = slot.state() else { panic!("expected the hit in the slot at once") };
    assert_eq!((image.id(), data_source), (rig.red.image.id(), DataSource::MemoryCache));
    // A queued request hits too.
    let result = loader.execute(request()).into_success();
    assert_eq!(result.data_source, DataSource::MemoryCache);
    assert_eq!(rig.red.fetches(), 1);
}

/// The HTTP method, headers and body reach the fetcher through its options.
#[test]
fn http_settings_reach_the_fetcher() {
    struct Seen(Arc<Mutex<Option<Options>>>);
    impl FetcherFactory for Seen {
        fn create(&self, _: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
            *self.0.lock().unwrap() = Some(options.clone());
            None
        }
    }
    let seen = Arc::new(Mutex::new(None));
    let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(Seen(seen.clone()))).build();
    loader.execute(ImageRequest::new("https://example.com/a").method("post").header("Authorization", "t").header("Accept", "image/*").body(vec![7u8]));
    let options = seen.lock().unwrap().clone().expect("the factory saw the request");
    assert_eq!(options.method(), "POST");
    assert_eq!(options.headers(), [("authorization".to_string(), "t".to_string()), ("accept".to_string(), "image/*".to_string())]);
    assert_eq!(options.body().map(|b| &b[..]), Some(&[7u8][..]));
}

/// Null data never takes the fast path, even with a warm explicit key: it fails as `execute` does.
#[test]
fn null_data_never_takes_the_fast_path() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    loader.execute(ImageRequest::new("https://example.com/a.png").memory_cache_key("k").fetcher_factory(Arc::new(rig.red.clone())));
    let slot = ImageSlot::new();
    let start = load(&loader, &slot, ImageRequest::null().memory_cache_key("k"));
    assert!(matches!(start, LoadStart::Started { memory_cache_hit: false, .. }), "{start:?}");
    assert!(matches!(slot.state(), ImageState::Error { error: LoadError::NullData }));
}

/// A pass-through interceptor and an identity mapper.
struct PassThrough;
impl Interceptor for PassThrough {
    fn intercept(&self, chain: Chain<'_>) -> ImageResult { chain.proceed() }
}
struct NoMap;
impl Mapper for NoMap {
    fn map(&self, _: &ImageData, _: &Options) -> Option<ImageData> { None }
}

/// The fast path is not taken for a file with its modification time in the key, for bytes, with
/// private headers, with an interceptor, with a mapper, or while the cache's lock is held. Each
/// request still hits the warm cache on the queue, where it can. A missing file's time cannot be
/// read, so it has no key and is never cached (#630).
#[test]
fn the_fast_path_is_not_taken_where_it_would_run_user_code_or_wait() {
    let rig = Rig::new();
    let url = "https://example.com/a.png";
    let fixed = |r: ImageRequest| r.size(SizeSpec::Fixed(Size::new(64, 64))).fetcher_factory(Arc::new(rig.red.clone()));
    let not_fast = |loader: &ImageLoader, request: ImageRequest, cached: bool, why: &str| {
        loader.execute(request.clone());
        let slot = ImageSlot::new();
        let start = load(loader, &slot, request);
        assert!(matches!(start, LoadStart::Started { memory_cache_hit: false, .. }), "{why}: {start:?}");
        let ImageState::Success { data_source, .. } = slot.state() else { panic!("{why}") };
        assert_eq!(data_source == DataSource::MemoryCache, cached, "{why}");
    };
    let plain = rig.loader(ImageLoader::builder());
    not_fast(&plain, fixed(ImageRequest::new(PathBuf::from("/no/such/a.png")).add_last_modified_to_file_cache_key(true)), false, "a file with its time");
    not_fast(&plain, fixed(ImageRequest::new(vec![1u8, 2, 3])), true, "bytes");
    not_fast(&plain, fixed(ImageRequest::new(url).header("Authorization", "t")), true, "private headers");
    not_fast(&rig.loader(ImageLoader::builder().interceptor(PassThrough)), fixed(ImageRequest::new(url)), true, "an interceptor");
    let mapped = rig.loader_with(ImageLoader::builder(), ComponentRegistry::new().add_mapper(NoMap));
    not_fast(&mapped, fixed(ImageRequest::new(url)), true, "a mapper");

    // The lock is held: the view does not wait, and the queue answers once the lock is free.
    plain.execute(fixed(ImageRequest::new(url)));
    let slot = ImageSlot::new();
    let guard = rig.cache.hold_lock_for_test();
    let start = plain.load_into(&slot, fixed(ImageRequest::new(url)));
    drop(guard);
    assert!(matches!(start, LoadStart::Started { memory_cache_hit: false, .. }), "the lock is held: {start:?}");
    start.handle().unwrap().wait();
    assert!(matches!(slot.state(), ImageState::Success { data_source: DataSource::MemoryCache, .. }));

    // The same request on the plain loader takes the fast path.
    assert!(matches!(plain.load_into(&ImageSlot::new(), fixed(ImageRequest::new(url))), LoadStart::Started { memory_cache_hit: true, .. }));
}

/// A first decode reports where the data came from; a hit reports the memory cache.
#[test]
fn data_sources_tell_a_first_decode_from_a_hit() {
    let rig = Rig::new();
    let loader = rig.loader(ImageLoader::builder());
    let mem = Colour { source: DataSource::Memory, ..Colour::new(40, Some("mem")) };
    let request = ImageRequest::new("res").fetcher_factory(Arc::new(mem));
    assert_eq!(loader.execute(request.clone()).into_success().data_source, DataSource::Memory);
    assert_eq!(loader.execute(request).into_success().data_source, DataSource::MemoryCache);
}

/// A loader has Ruwel's memory cache by default, and `no_memory_cache` turns it off.
#[test]
fn a_loader_has_a_64_mib_memory_cache_by_default() {
    let loader = ImageLoader::builder().build();
    assert_eq!(loader.memory_cache().unwrap().max_size(), 64 << 20);
    assert!(ImageLoader::builder().no_memory_cache().build().memory_cache().is_none());
    assert_eq!(ImageLoader::builder().memory_cache_bytes(1 << 20).build().memory_cache().unwrap().max_size(), 1 << 20);
}

// --- The rig ---

/// A fetcher factory that returns one image as bytes, with a declared identity, a `Vary` header
/// and a data source, and counts its fetches. Its decoder hands back the image.
#[derive(Clone)]
struct Colour {
    image: Image,
    id: Option<&'static str>,
    vary: Vary,
    source: DataSource,
    count: Arc<AtomicUsize>,
}
impl Colour {
    fn new(colour: u8, id: Option<&'static str>) -> Colour {
        let image = image(colour);
        image.wait().expect("decodes");
        Colour { image, id, vary: Vary::None, source: DataSource::Network, count: Arc::default() }
    }
    fn fetches(&self) -> usize { self.count.load(Ordering::SeqCst) }
}
struct ColourFetcher(Colour);
impl FetcherFactory for Colour {
    fn create(&self, _: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { Some(Box::new(ColourFetcher(self.clone()))) }
    fn identity(&self) -> Option<String> { self.id.map(String::from) }
}
impl Fetcher for ColourFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        self.0.count.fetch_add(1, Ordering::SeqCst);
        // The bytes carry the image's index in the rig's table, for the decoder.
        let index = {
            let mut images = IMAGES.lock().unwrap();
            images.push(self.0.image.clone());
            images.len() - 1
        };
        let bytes: Arc<[u8]> = (index as u32).to_le_bytes().to_vec().into();
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(bytes), mime_type: None, data_source: self.0.source, vary: self.0.vary.clone() })))
    }
}

/// The images the fetchers handed out, by index.
static IMAGES: Mutex<Vec<Image>> = Mutex::new(Vec::new());

struct TableDecoders;
struct TableDecoder(usize);
impl DecoderFactory for TableDecoders {
    fn create(&self, result: &SourceFetchResult, _: &Options, _: &ImageLoader) -> Option<Box<dyn Decoder>> {
        let ImageSource::Bytes(bytes) = &result.source;
        let index = u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
        Some(Box::new(TableDecoder(index)))
    }
}
impl Decoder for TableDecoder {
    fn decode(&mut self) -> Result<Option<DecodeResult>, LoadError> {
        let image = IMAGES.lock().unwrap()[self.0].clone();
        Ok(Some(DecodeResult { image, is_sampled: false, source_size: None, is_still_frame: false, is_animated: false, source: None, is_transformed: false }))
    }
}

/// Two colour factories, red and blue, and the loader's memory cache.
struct Rig {
    red: Colour,
    blue: Colour,
    cache: Arc<RealMemoryCache>,
}
impl Rig {
    fn new() -> Rig { Rig { red: Colour::new(200, Some("red")), blue: Colour::new(20, Some("blue")), cache: Arc::default() } }
    /// `builder` with the rig's decoder and cache.
    fn loader(&self, builder: ImageLoaderBuilder) -> ImageLoader { self.loader_with(builder, ComponentRegistry::new()) }
    /// `builder` with `components`, the rig's decoder and cache.
    fn loader_with(&self, builder: ImageLoaderBuilder, components: ComponentRegistry) -> ImageLoader {
        builder.components(components.add_decoder_factory(TableDecoders)).memory_cache(self.cache.clone()).build()
    }
}

trait IntoSuccess {
    fn into_success(self) -> SuccessResult;
}
impl IntoSuccess for ImageResult {
    fn into_success(self) -> SuccessResult {
        match self {
            ImageResult::Success(s) => s,
            ImageResult::Error(e) => panic!("expected success: {:?}", e.error),
        }
    }
}

/// One row of the request table: a name, and the fields the decoder reads.
struct Row {
    name: &'static str,
    size: SizeSpec,
    scale: Scale,
    precision: Precision,
    max: Option<Size>,
}

/// The request table for the cache-warmth test. Each row is loaded with and without animation.
fn rows() -> Vec<Row> {
    let fixed = |w, h| SizeSpec::Fixed(Size::new(w, h));
    let width_only = |w| SizeSpec::Fixed(Size { width: Dimension::Pixels(w), height: Dimension::Undefined });
    let height_only = |h| SizeSpec::Fixed(Size { width: Dimension::Undefined, height: Dimension::Pixels(h) });
    let row = |name, size, scale, precision, max| Row { name, size, scale, precision, max };
    use Precision::{Exact, Inexact};
    use Scale::{Fill, Fit};
    vec![
        row("original", SizeSpec::Original, Fit, Exact, None),
        row("original, inexact", SizeSpec::Original, Fit, Inexact, None),
        row("original, max 16x16", SizeSpec::Original, Fit, Exact, Some(Size::new(16, 16))),
        row("original, fill, max 16x40", SizeSpec::Original, Fill, Exact, Some(Size::new(16, 40))),
        row("original, inexact, max 64x8", SizeSpec::Original, Fit, Inexact, Some(Size::new(64, 8))),
        row("20x20 fit", fixed(20, 20), Fit, Exact, None),
        row("20x20 fill", fixed(20, 20), Fill, Exact, None),
        row("20x20 fill, max 16x40", fixed(20, 20), Fill, Exact, Some(Size::new(16, 40))),
        row("80x80 fit", fixed(80, 80), Fit, Exact, None),
        row("80x80 fit, inexact", fixed(80, 80), Fit, Inexact, None),
        row("80x80 fit, max 48x48", fixed(80, 80), Fit, Exact, Some(Size::new(48, 48))),
        row("10x10 fit, inexact", fixed(10, 10), Fit, Inexact, None),
        row("width 30, fill", width_only(30), Fill, Exact, None),
        row("width 30, fill, max 100x10", width_only(30), Fill, Exact, Some(Size::new(100, 10))),
        row("height 30, fit, max 16x16", height_only(30), Fit, Exact, Some(Size::new(16, 16))),
    ]
}

fn encoded_png(w: u32, h: u32) -> Arc<[u8]> {
    let mut out = Vec::new();
    image::RgbaImage::from_pixel(w, h, image::Rgba([10, 200, 10, 255])).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out.into()
}

/// An ICNS container with one PNG representation: a format the loader's header reader does not
/// know, which Rune decodes (#688).
fn encoded_icns(w: u32, h: u32) -> Arc<[u8]> {
    let png = encoded_png(w, h);
    let entry_len = 8 + png.len() as u32;
    let mut out = b"icns".to_vec();
    out.extend_from_slice(&(8 + entry_len).to_be_bytes());
    out.extend_from_slice(b"ic10");
    out.extend_from_slice(&entry_len.to_be_bytes());
    out.extend_from_slice(&png);
    out.into()
}

fn encoded_gif(w: u32, h: u32) -> Arc<[u8]> {
    let mut out = Vec::new();
    {
        let mut encoder = image::codecs::gif::GifEncoder::new(&mut out);
        encoder.set_repeat(image::codecs::gif::Repeat::Infinite).unwrap();
        for i in 0..3u8 {
            let buffer = image::RgbaImage::from_pixel(w, h, image::Rgba([i * 90, 80, 200, 255]));
            encoder.encode_frame(image::Frame::from_parts(buffer, 0, 0, image::Delay::from_numer_denom_ms(100, 1))).unwrap();
        }
    }
    out.into()
}

fn encoded_svg(w: u32, h: u32) -> Arc<[u8]> {
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><rect width="{w}" height="{h}" fill="red"/></svg>"#).into_bytes().into()
}

/// What a result gives, for comparing a load from a warm cache with a fresh load.
#[derive(Debug, PartialEq)]
struct Given {
    size: [u32; 2],
    plays: bool,
    still_frame: bool,
}

/// Cache warmth never changes what a request gives. For every source (a still raster, an
/// animated GIF, an SVG) and every ordered pair of rows (A, B), with animation off and on: load
/// A, keep its result, then load B. B, from the cache or not, must give what a fresh load of B
/// gives: the same playback, and the same size (within one pixel), or for an inexact request
/// an image at least as large. Every row also answers itself from the cache.
#[test]
fn cache_warmth_never_changes_what_a_request_gives() {
    let images = Arc::new(ImageCache::new(Arc::new(|| {})));
    let loader_with = |cache: Arc<RealMemoryCache>| {
        let decoder = RuneDecoderFactory::new(images.clone());
        ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(decoder)).memory_cache(cache).build()
    };
    let sources: [(&str, Arc<[u8]>); 4] = [("png 40x20", encoded_png(40, 20)), ("gif 40x20", encoded_gif(40, 20)), ("svg 40x20", encoded_svg(40, 20)), ("icns 40x20", encoded_icns(40, 20))];
    let rows = rows();
    let mut failures = Vec::new();
    let mut hits = 0;
    let mut pairs = 0;
    for (source_name, bytes) in &sources {
        let request = |row: &Row, animate: bool| {
            let mut request = ImageRequest::new("https://example.com/source")
                .fetcher_factory(Arc::new(Encoded(bytes.clone(), "table")))
                .size(row.size)
                .scale(row.scale)
                .precision(row.precision)
                .animate(animate);
            if let Some(max) = row.max {
                request = request.max_size(max);
            }
            request
        };
        let given = |result: &SuccessResult| Given {
            size: result.image.size().expect("decoded"),
            plays: result.cache_hold.as_ref().expect("cached").is_animated,
            still_frame: result.is_still_frame,
        };
        for animate in [false, true] {
            let fresh: Vec<Given> = rows.iter().map(|row| given(&loader_with(Arc::new(RealMemoryCache::default())).execute(request(row, animate)).into_success())).collect();
            for (a, row_a) in rows.iter().enumerate() {
                for (b, row_b) in rows.iter().enumerate() {
                    pairs += 1;
                    let loader = loader_with(Arc::new(RealMemoryCache::default()));
                    let first = loader.execute(request(row_a, animate)).into_success();
                    let second = loader.execute(request(row_b, animate)).into_success();
                    let hit = second.data_source == DataSource::MemoryCache;
                    hits += usize::from(hit);
                    let (got, want) = (given(&second), &fresh[b]);
                    let size_ok = match row_b.precision {
                        Precision::Exact => got.size[0].abs_diff(want.size[0]) <= 1 && got.size[1].abs_diff(want.size[1]) <= 1,
                        Precision::Inexact => got.size[0] + 1 >= want.size[0] && got.size[1] + 1 >= want.size[1],
                    };
                    let case = format!("{source_name}, animate {animate}: \"{}\" then \"{}\"", row_a.name, row_b.name);
                    if !size_ok || got.plays != want.plays || got.still_frame != want.still_frame {
                        failures.push(format!("{case} (hit: {hit}): gave {got:?}, a fresh load gives {want:?}"));
                    }
                    if a == b && !hit {
                        failures.push(format!("{case}: the same request missed the cache"));
                    }
                    drop(first);
                }
            }
        }
    }
    assert!(failures.is_empty(), "{} of {pairs} pairs:\n  {}", failures.len(), failures.join("\n  "));
    assert!(hits > rows.len() * 6, "the cache still answers: {hits} hits in {pairs} pairs");
}

/// A loader with Rune's decoder over `cache`.
fn decoding_loader(cache: Arc<RealMemoryCache>) -> ImageLoader {
    let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
    ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(decoder)).memory_cache(cache).build()
}

/// A request for the GIF `name` with `frames` frames, with animation on.
fn animated_request(name: &str, frames: usize) -> ImageRequest {
    ImageRequest::new(format!("https://example.com/{name}")).fetcher_factory(Arc::new(Encoded(gif(frames), "gif"))).animate(true)
}

/// The bytes of an animation that plays are known, every mip of every frame (#641), but it stays
/// in the weak level, while a result holds it.
#[test]
fn an_animation_that_plays_counts_every_frame_but_stays_weak() {
    let cache = Arc::new(RealMemoryCache::default());
    let loader = decoding_loader(cache.clone());
    let plays = loader.execute(animated_request("a.gif", 3)).into_success();
    assert!(!plays.is_still_frame);
    // Three frames of 32 × 32. Rune keeps only the base level of an animation frame.
    assert_eq!(crate::ruwel::image::memory::image_bytes(&plays.image), Some(3 * 32 * 32 * 4));
    let key = plays.memory_cache_key.clone().unwrap();
    assert!(!cache.is_strong(&key) && cache.get(&key).is_some());
    assert_eq!(cache.size(), 0);
    drop(plays);
    assert!(cache.get(&key).is_none());
}

/// With animations loaded, the cache stays under its limit: they count nothing in it.
#[test]
fn the_cache_stays_under_its_limit_with_animations() {
    let cache = Arc::new(RealMemoryCache::new(10_000));
    let loader = decoding_loader(cache.clone());
    let held: Vec<_> = (0..6).map(|i| loader.execute(animated_request(&format!("{i}.gif"), 5)).into_success()).collect();
    assert!(cache.size() <= cache.max_size());
    assert!(held.iter().all(|r| cache.get(r.memory_cache_key.as_ref().unwrap()).is_some()), "held, found in the weak level");
}

/// A warm cache with a full-size animation does not answer a smaller thumbnail of it that a cold
/// load gives as a still first frame: the thumbnail stays still when the GIF's second frame is
/// due, as a cold one does.
#[test]
fn a_cached_animation_does_not_answer_a_thumbnail_that_loads_still() {
    let thumbnail = || animated_request("t.gif", 3).size(SizeSpec::Fixed(Size::new(16, 16)));
    let cold = decoding_loader(Arc::new(RealMemoryCache::default())).execute(thumbnail()).into_success();
    assert!(cold.is_still_frame);

    let cache = Arc::new(RealMemoryCache::default());
    let loader = decoding_loader(cache.clone());
    let full = loader.execute(animated_request("t.gif", 3)).into_success();
    assert!(!full.is_still_frame);
    let full_key = full.memory_cache_key.clone().unwrap();
    assert!(cache.get(&full_key).is_some(), "the full animation is cached while it is held");
    let warm = loader.execute(thumbnail()).into_success();
    assert_eq!(warm.data_source, DataSource::Network, "the cached animation does not answer it");
    assert_eq!((warm.is_still_frame, warm.image.size()), (cold.is_still_frame, cold.image.size()));
    // A still frame holds one image: it has no second frame to show.
    assert_eq!(crate::ruwel::image::memory::image_bytes(&warm.image), crate::ruwel::image::memory::image_bytes(&cold.image));
    assert_eq!(crate::ruwel::image::memory::image_bytes(&warm.image), Some(16 * 16 * 4));
}

/// A window that draws one image while it has one.
struct Shows {
    image: Option<Image>,
}

fn shows_view(s: &Shows, _: &mut rune::Cx<Shows>) -> rune::El {
    let e = rune::el().size(32.0, 32.0);
    match &s.image {
        Some(image) => e.pixels_fit(image.pixels(), rune::SurfaceFit::Fill),
        None => e,
    }
}

/// Frames every 1/60 s for `secs`, from `clock`; returns the clock after them.
fn frames(rt: &mut rune::Runtime<Shows>, clock: f64, secs: f64) -> f64 {
    let n = (secs * 60.0).round() as usize;
    for _ in 0..n {
        rt.frame(1.0 / 60.0);
    }
    clock + n as f64 / 60.0
}

/// How long the first frame that a window draws of `image` stays: an animation that starts plays
/// its frame 0, which ends 100 ms on.
fn first_frame_lasts(rt: &mut rune::Runtime<Shows>, clock: f64, image: Image) -> Option<f64> {
    rt.update(|s, tx| {
        tx.instant();
        s.image = Some(image);
    });
    rt.frame(1.0 / 60.0);
    let shown = clock + 1.0 / 60.0;
    rt.wake_deadline().map(|at| ((at - shown) * 1000.0).round())
}

/// An animation that a window drew, stopped drawing and loads again plays from its first frame, as
/// a cold load does. Kept strongly, it came back from the cache and resumed where the window last
/// drew it: its first frame lasted 33 ms, not 100. So it stays weak, and loads again (#641).
#[test]
fn an_animation_loaded_again_plays_from_its_first_frame() {
    let cache = Arc::new(RealMemoryCache::default());
    let loader = decoding_loader(cache.clone());
    let cold = loader.execute(animated_request("w.gif", 3)).into_success();
    assert!(!cold.is_still_frame);
    let mut rt = crate::ruwel::fonts::runtime(Shows { image: None }, shows_view, (64.0, 64.0), rune::Env::new(false, 1.0));
    rt.frame(0.0);
    let lasts = first_frame_lasts(&mut rt, 0.0, cold.image.clone());
    assert_eq!(lasts, Some(100.0), "a cold load plays from frame 0");
    drop(cold);
    let clock = frames(&mut rt, 1.0 / 60.0, 0.25);
    rt.update(|s, tx| {
        tx.instant();
        s.image = None;
    });
    let clock = frames(&mut rt, clock, 0.2);

    let again = loader.execute(animated_request("w.gif", 3)).into_success();
    assert_eq!(again.data_source, DataSource::Network, "not kept");
    assert_eq!(first_frame_lasts(&mut rt, clock, again.image.clone()), Some(100.0), "it plays from frame 0 again");
}

/// A `side` × `side` PNG of noise from `seed`, which compresses little and so decodes slowly.
fn noise_png(side: u32, seed: u32) -> Arc<[u8]> {
    let mut x = seed.wrapping_mul(2_654_435_761).max(1);
    let image = image::RgbaImage::from_fn(side, side, |_, _| {
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        image::Rgba([x as u8, (x >> 8) as u8, (x >> 16) as u8, 255])
    });
    let mut out = Vec::new();
    image.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out.into()
}

/// A request cancelled while Rune decodes its image lets the image go at once, so its worker is
/// free for the next request, and Rune skips the decode if it has not started (#638). Before, the
/// worker waited for the decode, which queued behind every image Rune was decoding.
#[test]
fn a_request_cancelled_while_rune_decodes_frees_its_worker() {
    let big = noise_png(800, 7);
    // Rune wakes a cache from the decoder that made the image. This one holds its decoder there until `open` is dropped, so with one image for
    // each decoder (Rune has one for each core, and at most four) no decoder is free.
    let (open, closed) = std::sync::mpsc::channel::<()>();
    let (held, gave_up) = (Arc::new(AtomicUsize::new(0)), Arc::new(std::sync::atomic::AtomicBool::new(false)));
    let busy_cache = ImageCache::new(Arc::new({
        let (held, gave_up, closed) = (held.clone(), gave_up.clone(), Mutex::new(closed));
        move || {
            held.fetch_add(1, Ordering::SeqCst);
            let waited = closed.lock().unwrap().recv_timeout(std::time::Duration::from_secs(10));
            if waited == Err(std::sync::mpsc::RecvTimeoutError::Timeout) {
                gave_up.store(true, Ordering::SeqCst);
            }
        }
    }));
    let decoders = std::thread::available_parallelism().map_or(1, |n| n.get()).min(4);
    let busy: Vec<Image> = (0..decoders).map(|i| busy_cache.load(noise_png(64, 100 + i as u32))).collect();
    super::dispatch::eventually("each decoder is held", || held.load(Ordering::SeqCst) == decoders);
    let events: Arc<Recorder> = Arc::default();
    // The decoder's cache counts the decodes that end: Rune wakes it after each.
    let decoded = Arc::new(AtomicUsize::new(0));
    let cache = Arc::new(ImageCache::new(Arc::new({
        let decoded = decoded.clone();
        move || {
            decoded.fetch_add(1, Ordering::SeqCst);
        }
    })));
    let decoder = RuneDecoderFactory::new(cache.clone());
    let loader = ImageLoader::builder().max_workers(1).components(ComponentRegistry::new().add_decoder_factory(decoder)).event_listener(events.clone()).build();
    let slot = ImageSlot::new();
    let start = loader.load_into(&slot, ImageRequest::new("https://example.com/big.png").fetcher_factory(Arc::new(Encoded(big, "big"))));
    let handle = start.handle().expect("it runs");
    super::dispatch::eventually("the decode starts", || events.take().iter().any(|e| e.starts_with("decodeStart")));
    handle.cancel();
    assert!(matches!(slot.state(), ImageState::Cancelled));
    // The only worker takes the next request, whose fetcher gives its own image: no decode.
    let next = loader.execute(ImageRequest::new("https://example.com/next").fetcher_factory(Arc::new(OwnImage(image(5)))));
    assert!(matches!(next, ImageResult::Success(_)));
    assert!(!gave_up.load(Ordering::SeqCst), "the worker waited for the cancelled decode");
    drop(open);
    // Rune skipped `big`: once the decoders are free, a small image queued after it is the only
    // decode that ends in its cache. The wait after it gives a decode of `big`, had it run, time
    // to end too.
    for image in &busy {
        image.wait().unwrap();
    }
    let after = cache.load(noise_png(16, 8));
    after.wait().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(500));
    assert_eq!(decoded.load(Ordering::SeqCst), 1, "Rune skipped the cancelled decode");
}

/// Gives its bytes after `delay`, as a slow disk or network would.
struct Slow(Arc<[u8]>, std::time::Duration);
impl FetcherFactory for Slow {
    fn create(&self, _: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { Some(Box::new(SlowFetcher(self.0.clone(), self.1))) }
}
struct SlowFetcher(Arc<[u8]>, std::time::Duration);
impl Fetcher for SlowFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        std::thread::sleep(self.1);
        Ok(Some(FetchResult::Source(SourceFetchResult { source: ImageSource::Bytes(self.0.clone()), mime_type: None, data_source: DataSource::Disk, vary: Vary::None })))
    }
}

/// The measurement of #638 in Ruwel: a list of 500 thumbnails scrolled from top to bottom,
/// 10 rows on screen, one row further each millisecond. Each row loads a 1024 × 1024 PNG from a
/// fetcher that takes 5 ms; a row that scrolls off cancels its request. It prints the time from
/// the end of the scroll to the last of the 10 rows left on screen, 20 times. Run it with
/// `cargo test --release --lib skip_dropped -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, run on demand"]
fn skip_dropped_decodes_measure() {
    use std::time::{Duration, Instant};
    let png = noise_png(1024, 3);
    let mut times = Vec::new();
    for round in 0..20u32 {
        let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(Arc::new(|| {}))));
        let loader = ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(decoder)).build();
        // Each row's bytes differ (after the PNG's end), so Rune decodes each.
        let row = |i: u32| -> Arc<[u8]> { [&png[..], &round.to_le_bytes(), &i.to_le_bytes()].concat().into() };
        let rows: Vec<Arc<[u8]>> = (0..500).map(row).collect();
        let request = |i: usize| ImageRequest::new(format!("https://example.com/{round}/{i}.png")).fetcher_factory(Arc::new(Slow(rows[i].clone(), Duration::from_millis(5))));
        let mut shown: std::collections::VecDeque<(ImageSlot, RequestHandle)> = std::collections::VecDeque::new();
        for i in 0..500 {
            let slot = ImageSlot::new();
            let handle = loader.load_into(&slot, request(i)).handle().expect("it runs").clone();
            shown.push_back((slot, handle));
            if shown.len() > 10 {
                shown.pop_front().unwrap().1.cancel();
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        let t = Instant::now();
        for (_, handle) in &shown {
            handle.wait();
        }
        times.push(t.elapsed());
        assert!(shown.iter().all(|(slot, _)| matches!(slot.state(), ImageState::Success { .. })));
    }
    times.sort();
    let ms: Vec<f64> = times.iter().map(|d| d.as_secs_f64() * 1000.0).collect();
    eprintln!("MEASURE last 10 rows: median {:.0} ms, min {:.0}, max {:.0}", ms[ms.len() / 2], ms[0], ms[ms.len() - 1]);
}

/// The CPU time a worker spends while it waits for a long decode, for #638's review: the process's
/// CPU time over the wait, less that of Rune's decoder, which runs alone. Run it with
/// `cargo test --release --lib wait_cpu -- --ignored --nocapture`.
#[test]
#[cfg(unix)]
#[ignore = "a measurement, run on demand"]
fn wait_cpu_measure() {
    /// The process's user and system CPU time, from `getrusage`. Both platforms Ruwel measures on
    /// (macOS and Linux, 64-bit) start `struct rusage` with two `timeval`s of a 64-bit second count
    /// and a microsecond count in the low 32 bits of the next 8 bytes.
    fn cpu() -> std::time::Duration {
        unsafe extern "C" {
            fn getrusage(who: i32, usage: *mut [u64; 18]) -> i32;
        }
        let mut usage = [0u64; 18];
        // SAFETY: the buffer is larger than `struct rusage`; 0 is RUSAGE_SELF.
        assert_eq!(unsafe { getrusage(0, &mut usage) }, 0);
        let t = |sec: u64, usec: u64| std::time::Duration::new(sec, (usec as u32) * 1000);
        t(usage[0], usage[1]) + t(usage[2], usage[3])
    }
    // Large images keep Rune's decoders busy for about a second; the measured image queues
    // behind them. The CPU the decodes take is the same in both runs, so the difference between
    // them is what the worker's wait costs.
    let large = noise_png(4096, 11);
    let small = noise_png(64, 12);
    for (name, through_loader) in [("worker waiting", true), ("blocking wait", false), ("worker waiting", true), ("blocking wait", false)] {
        let cache = Arc::new(ImageCache::new(Arc::new(|| {})));
        let fresh = |tag: &str| -> Arc<[u8]> { [&large[..], tag.as_bytes(), &rand_tag().to_le_bytes()].concat().into() };
        let (c, t) = (cpu(), std::time::Instant::now());
        let busy: Vec<Image> = (0..28).map(|i| cache.load(fresh(&format!("busy{i}")))).collect();
        let bytes: Arc<[u8]> = [&small[..], &rand_tag().to_le_bytes()].concat().into();
        if through_loader {
            let loader = ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(RuneDecoderFactory::new(cache.clone()))).build();
            let result = loader.execute(ImageRequest::new("https://example.com/small.png").fetcher_factory(Arc::new(Encoded(bytes, "small"))));
            assert!(matches!(result, ImageResult::Success(_)));
        } else {
            cache.load(bytes).wait().unwrap();
        }
        let waited = t.elapsed();
        for image in &busy {
            image.wait().unwrap();
        }
        eprintln!("MEASURE {name}: waited {:.0} ms, CPU for all decodes {:.1} ms", waited.as_secs_f64() * 1000.0, (cpu() - c).as_secs_f64() * 1000.0);
    }
    fn rand_tag() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 }
}
