//! The image loader in a browser (#637, part 1), with local data only: the network fetcher is not
//! on the web yet. The web build runs it instead of the showcase when the URL's hash is
//! `#image-loader-check` or `#image-loader-frames`. `tests/web/image_loader.mjs` opens it in
//! Chromium and reads what it writes to the console:
//!
//! - `RUWEL-CHECK ok NAME` or `RUWEL-CHECK fail NAME: WHY` for each check, then `RUWEL-CHECK done`;
//! - with `#image-loader-frames`, `RUWEL-FRAMES start KIND T` and `RUWEL-FRAMES end KIND T MS`
//!   around the decode of a 4096 px PNG, APNG and SVG, `T` from `performance.now()`, then
//!   `RUWEL-FRAMES done`. The script times the browser's frames between the two marks.
use rune::{App as RuneApp, AppSpec, Cx, El, Image, ImageCache, SurfaceFit, Waker, el};
use super::{
    ComponentRegistry, ImageData, ImageLoader, ImageRequest, ImageSlot, ImageState, LoadError, ResourceFetcherFactory, RuneDecoderFactory, Scale, Size,
    SizeSpec, WakerRegistration,
};
use std::sync::Arc;

#[wasm_bindgen::prelude::wasm_bindgen(inline_js = "
export function ruwelLog(line) { console.log(line); }
export function ruwelNow() { return performance.now(); }
export function ruwelHash() { return location.hash.slice(1); }
")]
extern "C" {
    #[wasm_bindgen(js_name = ruwelLog)]
    fn log(line: &str);
    #[wasm_bindgen(js_name = ruwelNow)]
    fn now() -> f64;
    #[wasm_bindgen(js_name = ruwelHash)]
    fn hash() -> String;
}

/// The frame check's steps, in order: a 4096 px PNG, APNG and SVG through the loader, then the same
/// bytes straight through Rune's `ImageCache`, to tell the loader's cost from the decode's.
const FRAME_STEPS: [(&str, usize, bool); 6] = [("png", 0, true), ("apng", 1, true), ("svg", 2, true), ("png-rune", 0, false), ("apng-rune", 1, false), ("svg-rune", 2, false)];
/// Frames to wait before the first frame check and between two, so each decode starts on a quiet
/// page.
const QUIET_FRAMES: u32 = 30;

/// One check: a slot, the request, and what its result must be.
struct Check {
    name: &'static str,
    slot: ImageSlot,
    expect: Expect,
    reported: bool,
}

enum Expect {
    /// A loaded image of this size.
    Size([u32; 2]),
    /// An error.
    Error,
    /// A cancel.
    Cancelled,
}

#[derive(Default)]
struct St {
    loader: Option<ImageLoader>,
    registration: Option<WakerRegistration>,
    checks: Vec<Check>,
    done: bool,
    /// The frame check: the next kind, its slot and start time, and frames left to wait.
    frames: Option<Frames>,
    shown: Option<Image>,
    theme: Option<crate::ruwel::Theme>,
}

struct Frames {
    next: usize,
    running: Option<(Running, f64)>,
    quiet: u32,
    sources: Vec<Vec<u8>>,
    images: Arc<ImageCache>,
}

/// A frame step that runs: a slot the loader fills, or an image Rune decodes.
enum Running {
    Slot(ImageSlot),
    Image(Image),
}

fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    let image = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
    let mut out = Vec::new();
    image.write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png).unwrap();
    out
}

/// A `side` px gradient PNG; with `frames`, an APNG of that many frames.
fn gradient(side: u32, frames: u32) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, side, side);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    if frames > 1 {
        encoder.set_animated(frames, 0).unwrap();
    }
    let mut writer = encoder.write_header().unwrap();
    for f in 0..frames {
        let data: Vec<u8> = (0..side * side).flat_map(|i| [(i % side * 255 / side) as u8, (i / side * 255 / side) as u8, (f * 80) as u8, 255]).collect();
        writer.write_image_data(&data).unwrap();
    }
    writer.finish().unwrap();
    out
}

fn svg(side: u32) -> Vec<u8> {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}"><defs><linearGradient id="g"><stop offset="0" stop-color="#e55"/><stop offset="1" stop-color="#55e"/></linearGradient></defs><rect width="{side}" height="{side}" fill="url(#g)"/><circle cx="{c}" cy="{c}" r="{c}" fill="#5e5" opacity="0.5"/></svg>"##, c = side / 2).into_bytes()
}

impl St {
    fn setup(&mut self, waker: Waker) {
        let wake = waker.clone();
        let images = Arc::new(ImageCache::new(Arc::new(move || wake())));
        let components = ComponentRegistry::new()
            .add_fetcher_factory(ResourceFetcherFactory::new().add("icon", png(64, 32, [40, 160, 40])))
            .add_decoder_factory(RuneDecoderFactory::new(images));
        let loader = ImageLoader::builder().components(components).max_workers(1).build();
        self.registration = Some(loader.register_waker(waker.clone()));
        self.theme = Some(crate::ruwel::Theme::light());
        let fit = |w, h| SizeSpec::Fixed(Size::new(w, h));
        let svg_url = format!("data:image/svg+xml;utf8,{}", String::from_utf8(svg(2048)).unwrap().replace('#', "%23"));
        let mut checks = vec![
            // The same sizes as on native (#628): a PNG fitted into 100 px, an SVG rasterized at
            // the target, a resource at its own size.
            ("png_bytes_fit", ImageRequest::new(png(400, 200, [200, 40, 40])).size(fit(100, 100)).scale(Scale::Fit), Expect::Size([100, 50])),
            ("svg_data_url_at_target", ImageRequest::new(svg_url).size(fit(128, 128)), Expect::Size([128, 128])),
            ("resource_original", ImageRequest::new(ImageData::Resource("icon".into())), Expect::Size([64, 32])),
            // On the web a path is not a file: the file fetcher declines, and the request fails.
            ("path_fails_on_the_web", ImageRequest::new(std::path::PathBuf::from("/tmp/ruwel-none.png")), Expect::Error),
            // No network fetcher yet: a URL fails, and does not hang.
            ("url_without_network_fetcher_fails", ImageRequest::new("https://example.com/a.png"), Expect::Error),
        ]
        .into_iter()
        .map(|(name, request, expect)| {
            let slot = ImageSlot::new();
            loader.load_into(&slot, request);
            Check { name, slot, expect, reported: false }
        })
        .collect::<Vec<_>>();
        // A request cancelled while queued (one worker, which the checks above hold).
        let slot = ImageSlot::new();
        loader.load_into(&slot, ImageRequest::new(png(10, 10, [1, 2, 3])));
        slot.cancel();
        checks.push(Check { name: "cancel_while_queued", slot, expect: Expect::Cancelled, reported: false });
        // A newer request for the slot: the older one's result is dropped, even if its decode ran.
        let slot = ImageSlot::new();
        loader.load_into(&slot, ImageRequest::new(png(30, 30, [9, 9, 9])));
        loader.load_into(&slot, ImageRequest::new(png(20, 10, [8, 8, 8])));
        checks.push(Check { name: "newer_request_wins", slot, expect: Expect::Size([20, 10]), reported: false });
        self.checks = checks;
        self.loader = Some(loader);
        if hash() == "image-loader-frames" {
            let sources = vec![gradient(4096, 1), gradient(4096, 2), svg(4096)];
            // A cache of their own for the steps that skip the loader: Rune keys images by their
            // bytes, so the loader's cache would answer them at once.
            let wake = waker.clone();
            let images = Arc::new(ImageCache::new(Arc::new(move || wake())));
            self.frames = Some(Frames { next: 0, running: None, quiet: QUIET_FRAMES, sources, images });
        }
    }

    /// Reports each check whose slot ended, and `done` once all have.
    fn report(&mut self) {
        for check in self.checks.iter_mut().filter(|c| !c.reported) {
            let verdict = match (check.slot.state(), &check.expect) {
                (ImageState::Success { image, .. }, Expect::Size(want)) => match (image.size(), image.error()) {
                    (_, Some(e)) => Some(Err(format!("decode failed: {e}"))),
                    (None, None) => None,
                    (Some(got), None) if got == *want => Some(Ok(())),
                    (Some(got), None) => Some(Err(format!("{got:?}, not {want:?}"))),
                },
                (ImageState::Error { .. }, Expect::Error) | (ImageState::Cancelled, Expect::Cancelled) => Some(Ok(())),
                (ImageState::Empty | ImageState::Loading { .. }, _) => None,
                (ImageState::Error { error }, _) => Some(Err(format!("failed: {}", describe(&error)))),
                (state, _) => Some(Err(format!("ended as {state:?}"))),
            };
            if let Some(verdict) = verdict {
                check.reported = true;
                match verdict {
                    Ok(()) => log(&format!("RUWEL-CHECK ok {}", check.name)),
                    Err(why) => log(&format!("RUWEL-CHECK fail {}: {why}", check.name)),
                }
            }
        }
        if !self.done && self.checks.iter().all(|c| c.reported) {
            self.done = true;
            log("RUWEL-CHECK done");
        }
    }

    /// Runs the frame check one source at a time, after quiet frames, and keeps the window drawing.
    fn frames(&mut self) {
        let (Some(frames), Some(loader)) = (self.frames.as_mut(), self.loader.as_ref()) else { return };
        if let Some((running, start)) = &frames.running {
            let kind = FRAME_STEPS[frames.next].0;
            let ended = match running {
                Running::Slot(slot) => match slot.state() {
                    ImageState::Success { image, .. } => Ok(image),
                    ImageState::Error { error } => Err(describe(&error)),
                    ImageState::Cancelled => Err("cancelled".to_string()),
                    _ => return,
                },
                Running::Image(image) => Ok(image.clone()),
            };
            // A decode that fails fails the check. It is never a timing: its 0x0 result would read
            // as a fast decode.
            let ended = match ended {
                Ok(image) => match image.error() {
                    Some(e) => Err(e.to_string()),
                    None if image.size().is_none() => return,
                    None => Ok(image),
                },
                Err(why) => Err(why),
            };
            match ended {
                Ok(image) => {
                    let [w, h] = image.size().unwrap_or_default();
                    log(&format!("RUWEL-FRAMES end {kind} {:.1} {:.1} {w}x{h}", now(), now() - start));
                    self.shown = Some(image);
                }
                Err(why) => log(&format!("RUWEL-FRAMES fail {kind}: {why}")),
            }
            frames.running = None;
            frames.next += 1;
            frames.quiet = QUIET_FRAMES;
        }
        if frames.next == FRAME_STEPS.len() {
            log("RUWEL-FRAMES done");
            self.frames = None;
            return;
        }
        if frames.quiet > 0 {
            frames.quiet -= 1;
            return;
        }
        let (kind, source, through_loader) = FRAME_STEPS[frames.next];
        let bytes = frames.sources[source].clone();
        log(&format!("RUWEL-FRAMES start {kind} {:.1}", now()));
        let running = if through_loader {
            let slot = ImageSlot::new();
            loader.load_into(&slot, ImageRequest::new(bytes).animate(true));
            Running::Slot(slot)
        } else if kind.starts_with("apng") {
            // Every frame, as the loader decodes an animation that fits.
            Running::Image(frames.images.load(bytes))
        } else {
            // What the loader's decoder calls for a still image and for an SVG, which
            // `ImageCache::svg` would clamp at 1024 px.
            Running::Image(frames.images.load_scaled(bytes, 4096.0, 1.0))
        };
        frames.running = Some((running, now()));
    }
}

fn describe(error: &LoadError) -> String { format!("{error:?}") }

fn view(s: &St, _: &mut Cx<St>) -> El {
    // A spinner keeps the window drawing, so `poll` runs each frame and the frames can be timed.
    let mut root = el().w_full().h_full().child(crate::ruwel::circular_progress::circular_progress_indicator(s.theme.as_ref().expect("set up")));
    if let Some(image) = &s.shown {
        root = root.child(el().size(256.0, 256.0).pixels_fit(image.pixels(), SurfaceFit::Fit));
    }
    root
}

/// Whether the URL asks for these checks.
pub fn wanted() -> bool { hash().starts_with("image-loader-") }

/// Runs the checks in the page.
pub fn run() {
    let spec = AppSpec::<St> {
        setup: Some(|s, waker| s.setup(waker)),
        poll: Some(|s, _, _| {
            s.report();
            s.frames();
            true
        }),
        ..AppSpec::new("web_image_loader", (400.0, 300.0), St::default, view)
    };
    RuneApp::new(spec).run();
}
