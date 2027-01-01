//! Async image scale: the harness fixture for the content scales and alignments of
//! [`ruwel::image::async_image`] (#647), the same layout and keys as the Jewel oracle's
//! `AsyncImageScaleFixture.kt`, which shows Coil 3.2.0's `AsyncImage`. The image is
//! `assets/async_image_scale.png`, 160 by 96 px, asymmetric so that a stretch, a crop or a shift
//! shows, loaded at its original size. Three rows show each content scale, centred, in a box wider
//! than the image's shape (72 by 40 pt), one taller (40 by 72 pt) and one larger than the image
//! (96 by 64 pt); a fourth shows Crop and None aligned at the corners, and None centred in a box of
//! 40.5 pt, which the image overflows by an odd number of pixels (79 by 15 at 2x). The fixture waits for the
//! load before its first frame, as the oracle's loader runs its work at once.
//! Scenarios: `scenarios/async_image_scale/`.
use super::Spec;
use rune::{Align, Cx, El, ImageCache, col, el, row};
use ruwel::image::{
    ComponentRegistry, ContentScale, ImageLoader, ImagePresentation, ImageRequest, ImageSlot, ImageState, RuneDecoderFactory, SizeSpec, WakerRegistration, async_image,
};
use ruwel::{HasIx, Ix, Theme};
use serde_json::{Map, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};

const IMAGE: &[u8] = include_bytes!("../../../../assets/async_image_scale.png");
/// The colour of each box, behind the image, as the oracle's.
const BOX: &str = "#C9CCD6";

const SCALES: [(&str, ContentScale); 7] = [
    ("fit", ContentScale::Fit),
    ("crop", ContentScale::Crop),
    ("fill_bounds", ContentScale::FillBounds),
    ("fill_width", ContentScale::FillWidth),
    ("fill_height", ContentScale::FillHeight),
    ("inside", ContentScale::Inside),
    ("none", ContentScale::None),
];
const SHAPES: [(&str, f32, f32); 3] = [("wide", 72.0, 40.0), ("tall", 40.0, 72.0), ("large", 96.0, 64.0)];
/// The fourth row: a key, a content scale, an alignment and the box it shows in.
const ALIGNED: [(&str, ContentScale, (Align, Align), usize); 4] = [
    ("crop_start", ContentScale::Crop, (Align::Start, Align::Start), 0),
    ("crop_end", ContentScale::Crop, (Align::End, Align::End), 0),
    ("none_start", ContentScale::None, (Align::Start, Align::Start), 1),
    ("none_end", ContentScale::None, (Align::End, Align::End), 1),
];

fn request() -> ImageRequest { ImageRequest::new(IMAGE.to_vec()).size(SizeSpec::Original) }

/// One image of the fixture.
struct Cell {
    key: String,
    scale: ContentScale,
    align: (Align, Align),
    size: (f32, f32),
}

fn cells() -> Vec<Cell> {
    let centre = (Align::Center, Align::Center);
    let rows = SHAPES.iter().flat_map(|&(shape, w, h)| {
        SCALES.iter().map(move |&(name, scale)| Cell { key: format!("as_{shape}_{name}"), scale, align: centre, size: (w, h) })
    });
    let aligned = ALIGNED.iter().map(|&(key, scale, align, shape)| Cell { key: format!("as_{key}"), scale, align, size: (SHAPES[shape].1, SHAPES[shape].2) });
    let odd = Cell { key: "as_none_odd".into(), scale: ContentScale::None, align: centre, size: (40.5, 40.5) };
    rows.chain(aligned).chain([odd]).collect()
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
        let loader = ImageLoader::builder().components(ComponentRegistry::new().add_decoder_factory(decoder)).build();
        let registration = loader.register_waker(waker);
        let images: Vec<_> = cells().iter().map(|_| ImageSlot::new().presentation(&registration)).collect();
        for image in &images {
            drop(async_image(&loader, image, &request()));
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
        let loaded = |p: &ImagePresentation| matches!(p.slot().state(), ImageState::Success { .. });
        while !images.iter().all(loaded) && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(5));
        }
        state
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

pub fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = Theme::light();
    let box_colour = rune::color::hex(BOX).expect("valid hex");
    let cells: Vec<El> = cells().into_iter().zip(&s.images).map(|(c, image)| {
        let image = async_image(&s.loader, image, &request()).content_description(c.key.as_str()).content_scale(c.scale).alignment(c.align.0, c.align.1)
            .build().key(c.key.as_str()).size(c.size.0, c.size.1).fill(box_colour);
        el().w(96.0).items_start().child(image)
    }).collect();
    let mut cells = cells.into_iter();
    let rows = [7, 7, 7, 5].map(|n| row().gap(8.0).items_start().children(cells.by_ref().take(n).collect::<Vec<_>>()));
    col().w_full().h_full().fill(t.global_colors.panel_background).child(col().absolute(20.0, 20.0).gap(12.0).children(rows))
}

impl Spec for State {
    const NAME: &'static str = "async_image_scale";
    const SIZE: (f32, f32) = (760.0, 328.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn start_web(&mut self, waker: rune::Waker) { *self = State::new(waker) }
    fn observe(&self, _: &mut Map<String, Value>) {}
}
