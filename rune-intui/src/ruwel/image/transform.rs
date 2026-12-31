//! [`Transformation`]: changes a decoded image's pixels (#709). Mirrors Coil 3.2.0's
//! `coil3.transform.Transformation`.
//!
//! The [`RuneDecoder`](super::RuneDecoder) runs a request's transformations inside Rune's decode,
//! through `ImageCache::load_transformed` (`rune-image-loader.patch`): on the sRGB pixels, after
//! EXIF orientation, ICC conversion and scaling, and before the mips.
//!
//! Coil is Copyright 2025 Coil Contributors, under the Apache License 2.0.
use super::memory::{EXTRA_SIZE, size_text};
use super::request::{ImageRequest, Size};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// A key extra with one transformation's cache key. The transformation's place in the request's
/// list follows the name, from 0.
const EXTRA_TRANSFORMATION: &str = "ruwel#transformation_";
/// A key extra with the scale, the precision and the maximum size of a request with
/// transformations. The cache cannot plan a fresh decode of a transformed image from its pixel
/// size, so the key holds everything that decides it.
const EXTRA_DECODE: &str = "ruwel#decode";

/// An image's pixels. `rgba` is straight-alpha sRGB, 8 bits a channel, 4 bytes a pixel, with the
/// top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Bitmap {
    /// True when the sides are from 1 to 8192 pixels, Rune's limit, and `rgba` has their length.
    fn is_valid(&self) -> bool {
        let side = 1..=super::sizing::RUNE_MAX_SIDE;
        side.contains(&self.width) && side.contains(&self.height) && self.rgba.len() == self.width as usize * self.height as usize * 4
    }
}

/// Changes a decoded image's pixels, such as a blur or a crop. Coil's `Transformation`.
///
/// It runs on a decoder thread. On the web it runs on the browser's main thread, so it must be
/// short. A result fails the request when a side is 0 or over 8192 pixels, or when `rgba` does not
/// hold `width * height * 4` bytes. So does a panic, on native.
pub trait Transformation: Send + Sync {
    /// A key that names this transformation and all its parameters. Two transformations with the
    /// same key must do the same. A view can read it, so it must be cheap.
    fn cache_key(&self) -> String;
    /// `input`, transformed. `size` is the request's resolved size.
    fn transform(&self, input: Bitmap, size: Size) -> Bitmap;
}

impl fmt::Debug for dyn Transformation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str(&self.cache_key()) }
}

/// Two transformations are equal when their cache keys are.
impl PartialEq for dyn Transformation {
    fn eq(&self, other: &Self) -> bool { self.cache_key() == other.cache_key() }
}

/// Runs `transformations` on `input`, in order. A result that Rune cannot show stops the run, so
/// that the next transformation never gets it; Rune then fails the image.
pub(super) fn run(transformations: &[Arc<dyn Transformation>], input: Bitmap, size: Size) -> Bitmap {
    transformations.iter().fold(input, |bitmap, t| if bitmap.is_valid() { t.transform(bitmap, size) } else { bitmap })
}

/// A name for what `transformations` do at `size`, for Rune's image cache. The length before each
/// key keeps two lists from having the same name.
pub(super) fn rune_key(transformations: &[Arc<dyn Transformation>], size: Size) -> String {
    let mut name = size_text(size);
    for key in transformations.iter().map(|t| t.cache_key()) {
        name.push_str(&format!(",{}:{key}", key.len()));
    }
    name
}

/// Adds what a request with transformations needs in its memory cache key.
pub(super) fn add_key_extras(extras: &mut BTreeMap<String, String>, request: &ImageRequest, size: Size) {
    if request.transformations.is_empty() {
        return;
    }
    for (i, t) in request.transformations.iter().enumerate() {
        extras.insert(format!("{EXTRA_TRANSFORMATION}{i}"), t.cache_key());
    }
    extras.insert(EXTRA_SIZE.into(), size_text(size));
    let max = request.extras.get(&super::sizing::MAX_SIZE);
    extras.insert(EXTRA_DECODE.into(), format!("{:?},{:?},{}", request.scale, request.precision, size_text(max)));
}
