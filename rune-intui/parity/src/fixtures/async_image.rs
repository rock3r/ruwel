//! Async image: the harness fixture for [`ruwel::image::async_image`] (#634), the same layout and
//! keys as the Jewel oracle's `AsyncImageFixture.kt`, which shows Coil 3.2.0's `AsyncImage`. Four
//! images of 48 by 48 pt, each a state of the load: an image decoded from bytes, a load that never
//! ends (its placeholder), a load that fails (its error) and no data (its fallback). Each stand-in
//! is a plain colour. The fixture waits for the loads that end before its first frame, as the
//! oracle's loader runs its work at once. The image is `assets/async_image.png`, 96 by 96 px.
//! Scenarios: `scenarios/async_image/`.
use super::Spec;
use rune::{Cx, El, ImageCache, col, el, row};
use ruwel::image::{
    ComponentRegistry, FetchResult, Fetcher, FetcherFactory, ImageData, ImageLoader, ImagePresentation, ImageRequest, ImageSlot, ImageState, LoadError, Options, RuneDecoderFactory,
    Size, SizeSpec, WakerRegistration, async_image,
};
use ruwel::{HasIx, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

const IMAGE: &[u8] = include_bytes!("../../../../assets/async_image.png");
/// The colours of the placeholder, the error and the fallback, as the oracle's.
const PLACEHOLDER: &str = "#DFE1E5";
const ERROR: &str = "#E55765";
const FALLBACK: &str = "#A8ADBD";
const KEYS: [&str; 4] = ["ai_success", "ai_loading", "ai_error", "ai_fallback"];

/// `fixture://pending` never ends, and `fixture://broken` fails.
struct Fetchers;
struct Pending(Options);
struct Broken;
impl FetcherFactory for Fetchers {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        match data {
            ImageData::Url(url) if url == "fixture://pending" => Some(Box::new(Pending(options.clone()))),
            ImageData::Url(url) if url == "fixture://broken" => Some(Box::new(Broken)),
            _ => None,
        }
    }
}
impl Fetcher for Pending {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        while !self.0.cancel.is_cancelled() {
            rune::task::sleep(Duration::from_millis(5));
        }
        Err(LoadError::Cancelled)
    }
}
impl Fetcher for Broken {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> { Err(LoadError::Fetch("the fixture's failing load".into())) }
}

fn request(key: &str) -> ImageRequest {
    let data = match key {
        "ai_success" => ImageData::Bytes(IMAGE.into()),
        "ai_loading" => "fixture://pending".into(),
        "ai_error" => "fixture://broken".into(),
        _ => ImageData::Null,
    };
    ImageRequest::new(data).size(SizeSpec::Fixed(Size::new(96, 96)))
}

pub struct State {
    pub ix: Ix,
    loader: ImageLoader,
    images: Vec<ImagePresentation>,
    _registration: WakerRegistration,
}
impl State {
    fn new(waker: rune::Waker) -> Self {
        let decoder = RuneDecoderFactory::new(Arc::new(ImageCache::new(waker.clone())));
        let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(Fetchers).add_decoder_factory(decoder)).build();
        let registration = loader.register_waker(waker);
        let images: Vec<_> = KEYS.iter().map(|_| ImageSlot::new().presentation(&registration)).collect();
        // The loads that end, before the first frame.
        for (key, image) in KEYS.iter().zip(&images) {
            drop(async_image(&loader, image, &request(key)));
        }
        State { ix: Ix::default(), loader, images, _registration: registration }
    }
}
impl Default for State {
    fn default() -> Self {
        let state = State::new(Arc::new(|| {}));
        if cfg!(target_arch = "wasm32") {
            return state;
        }
        let images = &state.images;
        let end = Instant::now() + Duration::from_secs(10);
        let ended = |i: usize| !matches!(images[i].slot().state(), ImageState::Loading { .. });
        while ![0, 2, 3].into_iter().all(ended) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        state
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

fn stand_in(colour: &str) -> El { el().w_full().h_full().fill(rune::color::hex(colour).expect("valid hex")) }

pub fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = Theme::light();
    let images = KEYS.iter().zip(&s.images).map(|(key, image)| {
        async_image(&s.loader, image, &request(key)).content_description(*key)
            .placeholder(stand_in(PLACEHOLDER)).error(stand_in(ERROR)).fallback(stand_in(FALLBACK))
            .build().key(*key).size(48.0, 48.0)
    });
    col().w_full().h_full().fill(t.global_colors.panel_background).child(row().absolute(20.0, 20.0).gap(16.0).children(images))
}

impl Spec for State {
    const NAME: &'static str = "async_image";
    const SIZE: (f32, f32) = (280.0, 88.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn start_web(&mut self, waker: rune::Waker) { *self = State::new(waker) }
    fn observe(&self, _: &mut Map<String, Value>) {}
}
