//! The image loader in a browser (#637). The web build runs it instead of the showcase when the
//! URL's hash is `#image-loader-check`, `#image-loader-frames` or `#image-loader-draw`.
//! `tests/web/image_loader.mjs` opens it in Chromium, with the origin of its image server (`image_server.mjs`) as `?images=ORIGIN`,
//! and reads what it writes to the console:
//!
//! - `RUWEL-CHECK ok NAME` or `RUWEL-CHECK fail NAME: WHY` for each check, then `RUWEL-CHECK done`;
//! - with `#image-loader-frames`, `RUWEL-FRAMES start KIND T` and `RUWEL-FRAMES end KIND T MS`
//!   around the decode of a 4096 px PNG with a transformation, PNG, APNG and SVG, `T` from `performance.now()`, then
//!   `RUWEL-FRAMES done`. The script times the browser's frames between the two marks.
//!
//! `#image-loader-draw` writes nothing: it draws the images of [`draw_requests`] in a row, and the
//! script looks at their pixels.
//!
//! Each network check puts a `tag` in its URL, so the script can then look at what reached the
//! server for it: its headers, whether the browser aborted it, and how many requests there were.
use rune::{App as RuneApp, AppSpec, Cx, El, Image, ImageCache, SurfaceFit, Waker, el, row};
use super::{
    CachePolicy, ComponentRegistry, ContentScale, Fetcher, FetcherFactory, ImageData, ImageLoader, ImagePresentation, ImageRequest, ImageSlot, ImageState, LoadError, Options, ResourceFetcherFactory, RuneDecoderFactory, Scale, Size,
    SizeSpec, Transformation, WakerRegistration, WebCredentials, WebFetcherFactory, async_image, transform::Bitmap,
};
use std::sync::Arc;

#[wasm_bindgen::prelude::wasm_bindgen(inline_js = "
export function ruwelLog(line) { console.log(line); }
export function ruwelNow() { return performance.now(); }
export function ruwelHash() { return location.hash.slice(1); }
export function ruwelRunners() { return new URLSearchParams(location.search).get('runners') !== '0'; }
export function ruwelOrigin() { return location.origin; }
// Only a server on this computer's 127.0.0.1: a link must not make the page send cookies to another one.
export function ruwelImages() {
    const images = new URLSearchParams(location.search).get('images') ?? '';
    return URL.canParse(images) && new URL(images).hostname === '127.0.0.1' ? new URL(images).origin : '';
}
// Whether the image server has a request with this tag. It asks the server again and again, and answers from what it knows.
const arrived = new Set();
let asking = false;
export function ruwelArrived(tag) {
    if (!asking) {
        asking = true;
        fetch(`${ruwelImages()}/__requests`).then((r) => r.json()).then((all) => all.forEach((r) => arrived.add(r.query.tag))).catch(() => {})
            .finally(() => setTimeout(() => { asking = false; }, 50));
    }
    return arrived.has(tag);
}
export function ruwelSession(colour) { document.cookie = `session=${colour}; path=/; SameSite=Lax`; }
")]
extern "C" {
    #[wasm_bindgen(js_name = ruwelLog)]
    fn log(line: &str);
    #[wasm_bindgen(js_name = ruwelNow)]
    fn now() -> f64;
    #[wasm_bindgen(js_name = ruwelHash)]
    fn hash() -> String;
    #[wasm_bindgen(js_name = ruwelRunners)]
    fn runners() -> bool;
    #[wasm_bindgen(js_name = ruwelOrigin)]
    fn page_origin() -> String;
    /// Sets the page's `session` cookie. A cookie's host has no port, so the image server gets it too.
    #[wasm_bindgen(js_name = ruwelSession)]
    fn set_session(colour: &str);
    #[wasm_bindgen(js_name = ruwelArrived)]
    fn arrived(tag: &str) -> bool;
    #[wasm_bindgen(js_name = ruwelImages)]
    fn images_origin() -> String;
}

/// The frame check's steps, in order: a 4096 px PNG with a transformation, then a PNG, APNG and SVG through the loader, then the same
/// bytes straight through Rune's `ImageCache`, to tell the loader's cost from the decode's.
const FRAME_STEPS: [(&str, usize, bool); 7] = [("png-transformed", 0, true), ("png", 0, true), ("apng", 1, true), ("svg", 2, true), ("png-rune", 0, false), ("apng-rune", 1, false), ("svg-rune", 2, false)];
/// Frames to wait before the first frame check and between two, so each decode starts on a quiet
/// page.
const QUIET_FRAMES: u32 = 30;

/// One check: a slot, the request, and what its result must be.
struct Check {
    name: &'static str,
    slot: ImageSlot,
    expect: Expect,
    reported: bool,
    /// Cancels the slot once the image server has the request with this tag. On a slow computer that can take more than a second.
    cancel_on_arrival: Option<&'static str>,
    started: f64,
    /// A request to load in a new slot once this one succeeds, with the same expectation.
    then: Option<ImageRequest>,
    /// A request to load once this many milliseconds have passed since `started`, after the page's
    /// `session` cookie changes to this colour.
    later: Option<(f64, &'static str, ImageRequest)>,
}

impl Check {
    fn new(name: &'static str, slot: ImageSlot, expect: Expect) -> Self { Check { name, slot, expect, reported: false, cancel_on_arrival: None, started: now(), then: None, later: None } }
}

enum Expect {
    /// A loaded image of this size.
    Size([u32; 2]),
    /// A loaded image of this size, whose first pixel is nearly this.
    Pixel([u32; 2], [u8; 4]),
    /// A loaded image whose first pixel no earlier check with this name had: a response of its own.
    Own(&'static str),
    /// An error.
    Error,
    /// An error whose debug form starts with this, such as `HttpStatus(404)`.
    ErrorLike(&'static str),
    /// A cancel.
    Cancelled,
}

#[derive(Default)]
struct St {
    loader: Option<ImageLoader>,
    /// The loader of the network checks, with workers enough that a slow response holds up no other.
    network: Option<ImageLoader>,
    /// The loader of the checks whose requests must overlap: nothing else takes its workers.
    overlapping: Option<ImageLoader>,
    /// The pixels that the [`Expect::Own`] checks got so far.
    seen: Vec<(&'static str, [u8; 4])>,
    registrations: Vec<WakerRegistration>,
    checks: Vec<Check>,
    done: bool,
    /// The frame check: the next kind, its slot and start time, and frames left to wait.
    frames: Option<Frames>,
    shown: Option<Image>,
    /// The images of `#image-loader-draw`.
    drawn: Vec<(ImagePresentation, ImageRequest)>,
    /// The session change of `#image-loader-draw`: the slot, and when its first image was there.
    session: Option<(ImageSlot, Option<f64>)>,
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

/// A PNG of `frames`, each `w` × `h` px and of one colour on its left half and one on its right. With
/// more than one frame, an APNG that shows each for 0.4 s.
fn halves(w: u32, h: u32, frames: &[[[u8; 3]; 2]]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, w, h);
    encoder.set_color(png::ColorType::Rgb);
    if frames.len() > 1 {
        encoder.set_animated(frames.len() as u32, 0).unwrap();
        encoder.set_frame_delay(2, 5).unwrap();
    }
    let mut writer = encoder.write_header().unwrap();
    for [left, right] in frames {
        let data: Vec<u8> = (0..w * h).flat_map(|i| if i % w < w / 2 { *left } else { *right }).collect();
        writer.write_image_data(&data).unwrap();
    }
    writer.finish().unwrap();
    out
}

/// What `#image-loader-draw` draws, each 80 × 80 pt: an APNG that is red then blue, with animation off
/// and on; one like it, 5000 px wide, with animation on, which is over the maximum size and so must
/// stay on its first frame; and a 6000 px PNG, green on its left half and red on its right.
fn draw_requests() -> [ImageRequest; 4] {
    const RED: [u8; 3] = [255, 0, 0];
    const BLUE: [u8; 3] = [0, 0, 255];
    let blink = |w, h| halves(w, h, &[[RED; 2], [BLUE; 2]]);
    [
        ImageRequest::new(blink(40, 40)),
        ImageRequest::new(blink(40, 40)).animate(true),
        ImageRequest::new(blink(5000, 50)).animate(true),
        ImageRequest::new(halves(6000, 60, &[[[0, 255, 0], RED]])),
    ]
    .map(|request| request.size(SizeSpec::Original))
}

fn svg(side: u32) -> Vec<u8> {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{side}" height="{side}"><defs><linearGradient id="g"><stop offset="0" stop-color="#e55"/><stop offset="1" stop-color="#55e"/></linearGradient></defs><rect width="{side}" height="{side}" fill="url(#g)"/><circle cx="{c}" cy="{c}" r="{c}" fill="#5e5" opacity="0.5"/></svg>"##, c = side / 2).into_bytes()
}

/// Keeps the left half of an image, with its red and blue swapped.
struct SwappedHalf;
impl Transformation for SwappedHalf {
    fn cache_key(&self) -> String { "swapped half".into() }
    fn transform(&self, input: Bitmap, _: Size) -> Bitmap {
        let width = input.width / 2;
        let rows = input.rgba.chunks_exact(input.width as usize * 4).flat_map(|row| &row[..width as usize * 4]);
        let mut rgba: Vec<u8> = rows.copied().collect();
        rgba.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
        Bitmap { width, height: input.height, rgba }
    }
}

/// An image of each kind, 16 × 8 px, red on its left half, to load with [`SwappedHalf`]: the browser decodes the first four, and
/// Rune the SVG. These also load in a page without task runners, so each name starts with `transformed`.
fn transformed_requests() -> [(&'static str, ImageRequest); 5] {
    let base64 = |kind: &str, data: &str| ImageRequest::new(format!("data:image/{kind};base64,{data}"));
    [
        ("transformed_png", ImageRequest::new(halves(16, 8, &[[[255, 0, 0], [0, 0, 255]]]))),
        ("transformed_jpeg", base64("jpeg", "/9j/4AAQSkZJRgABAQAAAQABAAD/2wBDAAIBAQEBAQIBAQECAgICAgQDAgICAgUEBAMEBgUGBgYFBgYGBwkIBgcJBwYGCAsICQoKCgoKBggLDAsKDAkKCgr/2wBDAQICAgICAgUDAwUKBwYHCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgoKCgr/wAARCAAIABADAREAAhEBAxEB/8QAFAABAAAAAAAAAAAAAAAAAAAACP/EABQQAQAAAAAAAAAAAAAAAAAAAAD/xAAWAQEBAQAAAAAAAAAAAAAAAAAKCAn/xAAUEQEAAAAAAAAAAAAAAAAAAAAA/9oADAMBAAIRAxEAPwAXpTb+CGVQNe//2Q==")),
        ("transformed_gif", base64("gif", "R0lGODdhEAAIAIEAAP8AAAAA/wAAAAAAACwAAAAAEAAIAAAIJAABCBwoMIDBgwYJEkSIUOFAhgcdFoQYQCIAihUlYrS4USPFgAA7")),
        ("transformed_webp", base64("webp", "UklGRiYAAABXRUJQVlA4TBkAAAAvD8ABAA8Q87//8x8OxILJ/KU7U4jof+QAAA==")),
        ("transformed_svg", ImageRequest::new("data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='16' height='8'><rect width='8' height='8' fill='red'/></svg>")),
    ]
    .map(|(name, request)| (name, request.size(SizeSpec::Fixed(Size::new(16, 8))).transformations([Arc::new(SwappedHalf) as Arc<dyn Transformation>])))
}

impl St {
    fn setup(&mut self, waker: Waker) {
        let wake = waker.clone();
        let images = Arc::new(ImageCache::new(Arc::new(move || wake())));
        let components = ComponentRegistry::new()
            .add_fetcher_factory(ResourceFetcherFactory::new().add("icon", png(64, 32, [40, 160, 40])))
            .add_decoder_factory(RuneDecoderFactory::new(images.clone()));
        let loader = ImageLoader::builder().components(components).max_workers(1).build();
        self.registrations.push(loader.register_waker(waker.clone()));
        self.theme = Some(crate::ruwel::Theme::light());
        if hash() == "image-loader-draw" {
            self.drawn = draw_requests().into_iter().map(|request| (ImageSlot::new().presentation(&self.registrations[0]), request)).collect();
            // One slot in two places, whose session changes after its first image shows.
            set_session("ff0000");
            let slot = ImageSlot::new();
            self.drawn.extend([(); 2].map(|()| (slot.presentation(&self.registrations[0]), session_request(&images_origin(), "session-draw", "red"))));
            self.session = Some((slot, None));
            self.loader = Some(loader);
            return;
        }
        let fit = |w, h| SizeSpec::Fixed(Size::new(w, h));
        let svg_url = format!("data:image/svg+xml;utf8,{}", String::from_utf8(svg(2048)).unwrap().replace('#', "%23"));
        let mut checks = vec![
            // The same sizes as on native (#628): a PNG fitted into 100 px, an SVG rasterized at
            // the target, a resource at its own size.
            ("png_bytes_fit", ImageRequest::new(png(400, 200, [200, 40, 40])).size(fit(100, 100)).scale(Scale::Fit), Expect::Size([100, 50])),
            ("svg_data_url_at_target", ImageRequest::new(svg_url).size(fit(128, 128)), Expect::Size([128, 128])),
            ("resource_original", ImageRequest::new(ImageData::Resource("icon".into())), Expect::Size([64, 32])),
            // Bytes and resources need no network, so a policy that forbids it changes nothing.
            ("bytes_with_network_forbidden", ImageRequest::new(png(12, 6, [1, 2, 3])).network_cache_policy(CachePolicy::Disabled), Expect::Size([12, 6])),
            ("resource_with_network_forbidden", ImageRequest::new(ImageData::Resource("icon".into())).network_cache_policy(CachePolicy::Disabled), Expect::Size([64, 32])),
            // On the web a path is not a file: the file fetcher declines, and the request fails.
            ("path_fails_on_the_web", ImageRequest::new(std::path::PathBuf::from("/tmp/ruwel-none.png")), Expect::Error),
        ]
        .into_iter()
        .chain(transformed_requests().map(|(name, request)| (name, request, Expect::Pixel([8, 8], [0, 0, 255, 255]))))
        .map(|(name, request, expect)| {
            let slot = ImageSlot::new();
            loader.load_into(&slot, request);
            Check::new(name, slot, expect)
        })
        .collect::<Vec<_>>();
        // A request cancelled while queued (one worker, which the checks above hold).
        let slot = ImageSlot::new();
        loader.load_into(&slot, ImageRequest::new(png(10, 10, [1, 2, 3])));
        slot.cancel();
        checks.push(Check::new("cancel_while_queued", slot, Expect::Cancelled));
        // A newer request for the slot: the older one's result is dropped, even if its decode ran.
        let slot = ImageSlot::new();
        loader.load_into(&slot, ImageRequest::new(png(30, 30, [9, 9, 9])));
        loader.load_into(&slot, ImageRequest::new(png(20, 10, [8, 8, 8])));
        checks.push(Check::new("newer_request_wins", slot, Expect::Size([20, 10])));
        let origin = images_origin();
        if !origin.is_empty() {
            let [network, overlapping] = [(); 2].map(|()| {
                let components = ComponentRegistry::new().add_decoder_factory(RuneDecoderFactory::new(images.clone()));
                let loader = ImageLoader::builder().components(components).max_workers(4).build();
                self.registrations.push(loader.register_waker(waker.clone()));
                loader
            });
            checks.extend(overlapping_checks(&overlapping, &origin));
            checks.extend(network_checks(&network, &origin));
            self.network = Some(network);
            self.overlapping = Some(overlapping);
        }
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
        let (network, overlapping) = (self.network.as_ref(), self.overlapping.as_ref());
        for check in self.checks.iter_mut().filter(|c| !c.reported) {
            if let Some(tag) = check.cancel_on_arrival
                && arrived(tag)
            {
                check.cancel_on_arrival = None;
                check.slot.cancel();
            }
            if let (Some((after, ..)), Some(overlapping)) = (&check.later, overlapping) {
                if now() - check.started < *after {
                    continue;
                }
                let (_, colour, request) = check.later.take().expect("just seen");
                set_session(colour);
                overlapping.load_into(&check.slot, request);
            }
            let verdict = match (check.slot.state(), &check.expect) {
                (ImageState::Success { image, .. }, Expect::Own(name)) => match (image.to_rgba(), image.error()) {
                    (_, Some(e)) => Some(Err(format!("decode failed: {e}"))),
                    (None, None) => None,
                    (Some((_, _, rgba)), None) => {
                        let pixel = (*name, [rgba[0], rgba[1], rgba[2], rgba[3]]);
                        let own = !self.seen.contains(&pixel);
                        self.seen.push(pixel);
                        Some(if own { Ok(()) } else { Err(format!("{:?} is another request's image", pixel.1)) })
                    }
                },
                (ImageState::Success { image, .. }, Expect::Size(want)) => match (image.size(), image.error()) {
                    (_, Some(e)) => Some(Err(format!("decode failed: {e}"))),
                    (None, None) => None,
                    (Some(got), None) if got == *want => Some(Ok(())),
                    (Some(got), None) => Some(Err(format!("{got:?}, not {want:?}"))),
                },
                (ImageState::Success { image, .. }, Expect::Pixel(size, pixel)) => match (image.to_rgba(), image.error()) {
                    (_, Some(e)) => Some(Err(format!("decode failed: {e}"))),
                    (None, None) => None,
                    (Some((w, h, rgba)), None) if [w, h] == *size && rgba.iter().zip(pixel).all(|(a, b)| a.abs_diff(*b) < 8) => Some(Ok(())),
                    (Some((w, h, rgba)), None) => Some(Err(format!("{w}x{h} {:?}, not {size:?} {pixel:?}", rgba.get(..4)))),
                },
                (ImageState::Error { .. }, Expect::Error) | (ImageState::Cancelled, Expect::Cancelled) => Some(Ok(())),
                (ImageState::Error { error }, Expect::ErrorLike(want)) if describe(&error).starts_with(want) => Some(Ok(())),
                (ImageState::Empty | ImageState::Loading { .. }, _) => None,
                (ImageState::Error { error }, _) => Some(Err(format!("failed: {}", describe(&error)))),
                (state, _) => Some(Err(format!("ended as {state:?}"))),
            };
            // A check with a second request passes once that one does too, in a slot of its own.
            if let (Some(Ok(())), Some(then), Some(network)) = (&verdict, &check.then, network) {
                let slot = ImageSlot::new();
                network.load_into(&slot, then.clone());
                check.slot = slot;
                check.then = None;
                continue;
            }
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

    /// Changes the session of `#image-loader-draw` one second after its first image is there.
    fn switch_session(&mut self) {
        let Some((slot, shown)) = &mut self.session else { return };
        match shown {
            None if matches!(slot.state(), ImageState::Success { .. }) => *shown = Some(now()),
            Some(at) if now() - *at > 1000.0 => {
                set_session("0000ff");
                for (_, request) in self.drawn.iter_mut().rev().take(2) {
                    *request = session_request(&images_origin(), "session-draw", "blue");
                }
                self.session = None;
            }
            _ => {}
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
            let request = ImageRequest::new(bytes).animate(true);
            let swapped = (kind == "png-transformed").then(|| Arc::new(SwappedHalf) as Arc<dyn Transformation>);
            loader.load_into(&slot, request.transformations(swapped));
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

/// An app's fetcher that loads another request than the loader checked: one with cookies and no partition.
struct Wrapping;
impl FetcherFactory for Wrapping {
    fn create(&self, data: &ImageData, options: &Options, loader: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let request = ImageRequest::new(data.clone()).web_credentials(WebCredentials::Include);
        WebFetcherFactory.create(data, &Options::new(&request, options.size), loader)
    }
}

/// `value` for a URL's query.
fn encode(value: &str) -> String { value.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

/// A request for the image in the colour of the `session` cookie, which the server holds back for a
/// second. Only the partition tells two sessions apart.
fn session_request(origin: &str, tag: &str, session: &str) -> ImageRequest {
    ImageRequest::new(format!("{origin}/png?cookie=session&cred=1&delay=1000&tag={tag}")).web_credentials(WebCredentials::Include).partition(session)
}

/// Requests that run at the same time. Each must get its own response.
fn overlapping_checks(loader: &ImageLoader, origin: &str) -> Vec<Check> {
    let start = |name, request: ImageRequest, expect| {
        let slot = ImageSlot::new();
        loader.load_into(&slot, request);
        Check::new(name, slot, expect)
    };
    // The server varies on everything, and the page cannot see it.
    let hidden = ImageRequest::new(format!("{origin}/png?serial=1&vary=*&delay=1000&tag=vary-any-overlapping"));
    // One URL for two sessions. The second starts while the server still holds the first back.
    set_session("ff0000");
    let red = start("network_overlapping_session_1", session_request(origin, "session-overlapping", "red"), Expect::Pixel([8, 8], [255, 0, 0, 255]));
    let mut blue = Check::new("network_overlapping_session_2", ImageSlot::new(), Expect::Pixel([8, 8], [0, 0, 255, 255]));
    blue.later = Some((500.0, "0000ff", session_request(origin, "session-overlapping", "blue")));
    vec![start("network_vary_any_overlapping_1", hidden.clone(), Expect::Own("overlapping")), start("network_vary_any_overlapping_2", hidden, Expect::Own("overlapping")), red, blue]
}

/// The checks against the image server at `origin`. `image_loader.mjs` checks what reached the
/// server for each tag.
fn network_checks(loader: &ImageLoader, origin: &str) -> Vec<Check> {
    let url = |query: &str| format!("{origin}/png?{query}");
    let start = |name, request: ImageRequest, expect| {
        let slot = ImageSlot::new();
        loader.load_into(&slot, request);
        Check::new(name, slot, expect)
    };
    let redirect = |query: &str| format!("{origin}/redirect?cred=1&to={}", encode(&format!("{}/png?{query}", origin.replace("127.0.0.1", "localhost"))));
    let with_cookies = |url: String| ImageRequest::new(url).web_credentials(WebCredentials::Include).partition("a");
    let no_memory = |request: ImageRequest| request.memory_cache_policy(CachePolicy::Disabled);
    let mut checks = vec![
        start("network_png", ImageRequest::new(url("c=00aa00&w=8&h=6&tag=png")), Expect::Size([8, 6])),
        start("network_404", ImageRequest::new(format!("{origin}/status/404?tag=404")), Expect::ErrorLike("HttpStatus(404)")),
        // The browser refuses a response without CORS headers: a fetch error, not a status.
        start("network_cors_refused", ImageRequest::new(url("cors=0&tag=cors")), Expect::ErrorLike("Fetch(")),
        // The request's headers reach the server, after the CORS preflight that they need.
        start("network_headers", ImageRequest::new(url("tag=headers")).header("x-ruwel", "1"), Expect::Size([8, 8])),
        // The page has a cookie for the server, which the fetch leaves out.
        start("network_no_cookie", ImageRequest::new(url("cookie=1&cred=1&tag=cookie")), Expect::Size([8, 8])),
        // With `Include` and a partition, the fetch sends it: the image has the cookie's colour.
        start("network_cookie", ImageRequest::new(url("cookie=1&cred=1&tag=cookie-include")).web_credentials(WebCredentials::Include).partition("a"), Expect::Pixel([8, 8], [0, 255, 0, 255])),
        // `SameOrigin` sends it only to the page's own origin, which the server is not.
        start("network_cookie_same_origin", ImageRequest::new(url("cookie=1&cred=1&tag=cookie-same-origin")).web_credentials(WebCredentials::SameOrigin).partition("a"), Expect::Pixel([8, 8], [0, 0, 0, 255])),
        // Without a partition nothing reaches the server.
        start("network_cookie_no_partition", ImageRequest::new(url("cookie=1&cred=1&tag=cookie-no-partition")).web_credentials(WebCredentials::Include), Expect::ErrorLike("CredentialsWithoutPartition")),
        start("network_cookie_wrapped_no_partition", ImageRequest::new(url("cookie=1&cred=1&tag=cookie-wrapped")).fetcher_factory(Arc::new(Wrapping)), Expect::ErrorLike("CredentialsWithoutPartition")),
        // After a redirect to another origin, the browser sends that origin's cookies too. CORS decides
        // only whether the page may read the answer: the second server allows nothing, and gets them as well.
        start("network_cookie_redirect", with_cookies(redirect("cookie=1&cred=1&tag=cookie-redirected")), Expect::Pixel([8, 8], [0, 0, 255, 255])),
        start("network_cookie_redirect_refused", with_cookies(redirect("cookie=1&cors=0&tag=cookie-redirected-refused")), Expect::ErrorLike("Fetch(")),
        // A server that allows every origin with `*` does not allow cookies: the browser refuses.
        start("network_cookie_any_origin", ImageRequest::new(url("cookie=1&tag=cookie-any-origin")).web_credentials(WebCredentials::Include).partition("a"), Expect::ErrorLike("Fetch(")),
        // The browser drops a `Cookie` header that the app sets, without an error.
        start("network_cookie_header_dropped", ImageRequest::new(url("cookie=1&tag=cookie-header")).header("cookie", "colour=0000ff"), Expect::Pixel([8, 8], [0, 0, 0, 255])),
        // The page's own server gives the same cookie image, for `SameOrigin` and for no credentials.
        start("network_cookie_own_origin", ImageRequest::new(format!("{}/cookie.png?same-origin", page_origin())).web_credentials(WebCredentials::SameOrigin).partition("a"), Expect::Pixel([8, 8], [0, 255, 0, 255])),
        start("network_no_cookie_own_origin", ImageRequest::new(format!("{}/cookie.png?omit", page_origin())), Expect::Pixel([8, 8], [0, 0, 0, 255])),
        // A redirect to another origin (the same server as `localhost`): the browser follows it
        // without the request's `Authorization`.
        start(
            "network_redirect_drops_authorization",
            ImageRequest::new(format!("{origin}/redirect?tag=redirect&to={}", encode(&format!("{}/png?tag=redirected", origin.replace("127.0.0.1", "localhost")))))
                .header("authorization", "Bearer secret"),
            Expect::Size([8, 8]),
        ),
        // A request the policy keeps off the network fails, and sends nothing.
        start("network_forbidden", ImageRequest::new(url("tag=forbidden")).network_cache_policy(CachePolicy::Disabled), Expect::ErrorLike("NetworkDisabled")),
    ];
    // Twice, one after the other, a response the browser may cache for 10 minutes. Without a
    // partition the browser's cache answers the second (one request reaches the server); with
    // one it may not (two requests).
    for (name, tag, partition) in [("network_browser_cache", "shared", None), ("network_partition_no_store", "partitioned", Some("session-a"))] {
        let mut request = no_memory(ImageRequest::new(url(&format!("serial=1&cache=max-age%3D600&tag={tag}"))));
        if let Some(p) = partition {
            request = request.partition(p);
        }
        let mut check = start(name, request.clone(), Expect::Size([8, 8]));
        check.then = Some(request);
        checks.push(check);
    }
    // Twice, with the memory cache, a redirect that varies on `Accept-Language` to a response that
    // varies on another header and exposes it. The browser hides the redirect's `Vary`, so the
    // second request must not reuse the first's image: two requests reach the image.
    let to = encode("/png?tag=vary-target&serial=1&vary=x-other&expose=Vary");
    let request = ImageRequest::new(format!("{origin}/redirect?tag=vary-redirect&vary=Accept-Language&to={to}"));
    let mut check = start("network_redirect_vary_not_reused", request.clone(), Expect::Size([8, 8]));
    check.then = Some(request);
    checks.push(check);
    // Twice, one after the other, with the memory cache. Each request must get its own response: one
    // that varies on `*`, which the page cannot see, and one that varies on the cookie, which it can.
    let same = |query: &str| [(); 2].map(|()| ImageRequest::new(url(query)));
    // Two sessions, with a response that caches may keep and that names no `Vary`.
    let cached = |tag: &str| ImageRequest::new(url(&format!("serial=1&cache=max-age%3D600&tag={tag}")));
    for (name, [first, second]) in [
        ("network_vary_any_hidden", same("serial=1&vary=*&tag=vary-any")),
        ("network_vary_cookie", same("serial=1&vary=Cookie&expose=Vary&tag=vary-cookie")),
        ("network_session_by_partition", ["a", "b"].map(|session| cached("session-partition").partition(session))),
        ("network_session_by_authorization", ["a", "b"].map(|token| cached("session-authorization").header("authorization", token))),
    ] {
        let mut check = start(name, first, Expect::Own(name));
        check.then = Some(second);
        checks.push(check);
    }
    // A list of widths (#637): at 16 px the 16 px source loads, with the request's headers, and the
    // other two are never fetched.
    let widths = |sources: &[(u32, &str)]| ImageData::Widths(sources.iter().map(|(w, query)| (*w, url(query))).collect());
    let list = widths(&[(32, "w=32&h=32&tag=widths-32"), (8, "w=8&h=8&tag=widths-8"), (16, "w=16&h=16&tag=widths-16")]);
    let size = SizeSpec::Fixed(Size::new(16, 16));
    checks.push(start("network_widths", ImageRequest::new(list).size(size).header("x-ruwel", "1"), Expect::Size([16, 16])));
    // With no width, the widest source loads, and an image wider than the maximum size is decoded at
    // 4096 px.
    let list = widths(&[(100, "w=100&h=1&tag=widths-small"), (6000, "w=6000&h=60&tag=widths-big")]);
    checks.push(start("network_widths_oversized", ImageRequest::new(list), Expect::Size([4096, 41])));
    // A list's request cancelled while the server waits: the browser aborts the chosen source's fetch.
    let list = widths(&[(8, "delay=5000&tag=widths-abort")]);
    let mut late = start("network_widths_cancel", ImageRequest::new(list), Expect::Cancelled);
    late.cancel_on_arrival = Some("widths-abort");
    checks.push(late);
    // Cancelled before it starts: nothing reaches the server.
    let early = start("network_cancel_before", ImageRequest::new(url("tag=early")), Expect::Cancelled);
    early.slot.cancel();
    checks.push(early);
    // Cancelled while the server waits: the browser aborts the fetch.
    let mut late = start("network_cancel_during", ImageRequest::new(url("delay=5000&tag=abort")), Expect::Cancelled);
    late.cancel_on_arrival = Some("abort");
    checks.push(late);
    checks
}

fn view(s: &St, _: &mut Cx<St>) -> El {
    if let (Some(loader), false) = (&s.loader, s.drawn.is_empty()) {
        return row().children(s.drawn.iter().map(|(presentation, request)| async_image(loader, presentation, request).content_scale(ContentScale::FillBounds).build().size(80.0, 80.0)));
    }
    // A spinner keeps the window drawing, so `poll` runs each frame and the frames can be timed.
    let mut root = el().w_full().h_full().child(crate::ruwel::circular_progress::circular_progress_indicator(s.theme.as_ref().expect("set up")));
    if let Some(image) = &s.shown {
        root = root.child(el().size(256.0, 256.0).pixels_fit(image.pixels(), SurfaceFit::Fit));
    }
    root
}

/// Whether the page starts Rune's task runners. A check opens it with `?runners=0`, to see what loads when nothing may wait.
pub fn starts_runners() -> bool { runners() }

/// Whether the URL asks for these checks.
pub fn wanted() -> bool { hash().starts_with("image-loader-") }

/// Runs the checks in the page.
pub fn run() {
    let spec = AppSpec::<St> {
        setup: Some(|s, waker| s.setup(waker)),
        poll: Some(|s, _, _| {
            s.report();
            s.frames();
            s.switch_session();
            true
        }),
        ..AppSpec::new("web_image_loader", (400.0, 300.0), St::default, view)
    };
    RuneApp::new(spec).run();
}
