//! Behaviour tests for the crossfade of `async_image` (#635), Coil's `CrossfadePainter`.
//!
//! Each image is a 20 point square at a place in a 100 point window. The tests read the opacity of
//! the fade's two layers (`<key>.to`, the image, and `<key>.from`, what it fades from) and count
//! what a headless window draws.
use super::dispatch::{Rig, eventually};
use super::*;
use crate::ruwel::AccessibilityValue;
use rune::{Cx, El, Env, Runtime, el, text};

const URL: &str = "https://example.com/a.png";

fn request() -> ImageRequest { ImageRequest::new(URL).size(SizeSpec::Fixed(Size::new(20, 20))).crossfade(true) }

struct Item {
    presentation: ImagePresentation,
    request: ImageRequest,
    top: f32,
}

struct St {
    loader: ImageLoader,
    items: Vec<Item>,
    reduced: bool,
    /// The images draw their states with `content`.
    content: bool,
    /// The images are in a native popup, which can be outside the window.
    popup: bool,
    /// Where the frame drew the first image.
    drawn: rune::Live<[f32; 4]>,
}

fn view(s: &St, cx: &mut Cx<St>) -> El {
    cx.reduced_motion(s.reduced);
    let images = s.items.iter().enumerate().map(|(i, item)| {
        let mut image = async_image(&s.loader, &item.presentation, &item.request).placeholder(text("placeholder"));
        if s.content {
            image = image.content(|state| text(if matches!(state, ImageState::Success { .. }) { "content image" } else { "content waiting" }));
        }
        let image = image.build().w_full().h_full();
        // The container moves; the image inside it changes at once, as `async_image` does.
        let container = el().key(format!("image{i}")).absolute(0.0, 0.0).offset(0.0, item.top).size(20.0, 20.0).child(image);
        if i == 0 { container.drawn_rect_into(&s.drawn) } else { container }
    });
    let window = el().size(100.0, 100.0);
    if s.popup { window.child(el().native_popup("popup").absolute(0.0, 0.0).size(20.0, 20.0).children(images)) } else { window.children(images) }
}

fn window(rig: &Rig, items: Vec<Item>) -> Runtime<St> {
    let mut rt = crate::ruwel::fonts::runtime(St { loader: rig.loader.clone(), items, reduced: false, content: false, popup: false, drawn: rune::Live::new([0.0; 4]) }, view, (100.0, 100.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn waker(rig: &Rig) -> WakerRegistration { rig.loader.register_waker(Arc::new(|| {})) }

fn item(slot: &ImageSlot, reg: &WakerRegistration, top: f32) -> Item { Item { presentation: slot.presentation(reg), request: request(), top } }

/// A request whose placeholder, `thumb`, is in the memory cache, in a window that has shown it.
fn with_cached_placeholder(rig: &Rig, slot: &ImageSlot, reg: &WakerRegistration) -> (Image, Runtime<St>) {
    let thumb = super::image(60);
    rig.cache.set(MemoryCacheKey::new("thumb"), Arc::new(MemoryCacheValue::new(thumb.clone()).sampled(true)));
    let mut rt = window(rig, vec![Item { request: request().placeholder_memory_cache_key(MemoryCacheKey::new("thumb")), ..item(slot, reg, 0.0) }]);
    // The worker reads the placeholder; the view runs again and shows it.
    rig.gate.wait_started(1);
    rt.update(|_, tx| tx.instant());
    rt.frame(0.0);
    (thumb, rt)
}

/// The slot loads; the window runs its view in an instant commit, as the wake does.
///
/// The windows first run their views once more while the fetch waits at the gate. In the first
/// frame a worker can hold the slot's lock, and a presentation that finds it locked shows nothing.
/// An image that loads right after that has no loading state to fade from.
fn load(rig: &Rig, slot: &ImageSlot, windows: &mut [&mut Runtime<St>]) {
    rig.gate.wait_started(1);
    for rt in windows.iter_mut() {
        rt.update(|_, tx| tx.instant());
        rt.frame(0.0);
    }
    rig.gate.release();
    eventually("the image", || matches!(slot.state(), ImageState::Success { .. }));
    for rt in windows.iter_mut() {
        rt.update(|_, tx| tx.instant());
        rt.frame(0.0);
    }
}

/// The opacity of the layer of the fade whose key ends with `layer`, in item `i`.
fn layer(rt: &Runtime<St>, i: usize, layer: &str) -> Option<f32> {
    let prefix = format!("image{i}");
    let e = rt.elements().into_iter().find(|e| e.path.contains(&prefix) && e.key.as_deref().is_some_and(|k| k.ends_with(layer)))?;
    Some((e.opacity * 1000.0).round() / 1000.0)
}

/// Frames every 1/60 s for `ms`.
fn run(rt: &mut Runtime<St>, ms: u32) {
    for _ in 0..ms * 60 / 1000 { rt.frame(1.0 / 60.0); }
}

/// Steps `rt` for `secs` as a window with no input does: a frame only while the last one moved
/// or once the clock reaches the wake it asked for.
fn idle(rt: &mut Runtime<St>, secs: f64) {
    let (mut moving, mut drawn) = (true, 0.0);
    for tick in 1..=(secs * 60.0).round() as usize {
        let clock = tick as f64 / 60.0;
        if !(moving || rt.wake_deadline().is_some_and(|w| w <= clock)) { continue }
        moving = rt.frame(clock - drawn);
        drawn = clock;
    }
}

/// What the window draws: its texts, then `image` for each image.
fn drawn(rt: &Runtime<St>) -> Vec<String> {
    let images = rt.instances.iter().filter(|i| i.kind() == Some(rune::render::Kind::Image)).map(|_| "image".to_owned());
    let texts = rt.elements().into_iter().filter(|e| e.opacity > 0.0).filter_map(|e| e.text);
    texts.chain(images).collect()
}

fn move_to(rt: &mut Runtime<St>, i: usize, top: f32) {
    rt.update(|s, tx| { tx.instant(); s.items[i].top = top; });
}

/// The image fades in over 200 ms as the placeholder fades out, from the frame that draws them.
#[test]
fn an_image_fades_in_over_the_placeholder() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&slot, &reg, 0.0)]);
    assert_eq!(drawn(&rt), ["placeholder"]);
    load(&rig, &slot, &mut [&mut rt]);
    assert_eq!((layer(&rt, 0, ".to"), layer(&rt, 0, ".from")), (Some(0.0), Some(1.0)));
    run(&mut rt, 50);
    assert_eq!((layer(&rt, 0, ".to"), layer(&rt, 0, ".from")), (Some(0.25), Some(0.75)));
    run(&mut rt, 50);
    assert_eq!((layer(&rt, 0, ".to"), layer(&rt, 0, ".from")), (Some(0.5), Some(0.5)));
    assert!(!rt.accessibility_value().to_string().contains(".to\""), "a screen reader gets no image of the fade's own");
    idle(&mut rt, 0.5);
    assert_eq!(drawn(&rt), ["image"], "the placeholder is gone after the fade");
    assert_eq!(layer(&rt, 0, ".from"), None);
}

/// An image that loads off screen fades only when it is drawn.
#[test]
fn an_image_that_loads_off_screen_fades_when_it_is_drawn() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&slot, &reg, 500.0)]);
    load(&rig, &slot, &mut [&mut rt]);
    idle(&mut rt, 0.5);
    assert_eq!(layer(&rt, 0, ".to"), Some(0.0), "it waits");
    move_to(&mut rt, 0, 0.0);
    rt.frame(0.0);
    assert_eq!(layer(&rt, 0, ".to"), Some(0.0));
    run(&mut rt, 100);
    assert_eq!(layer(&rt, 0, ".to"), Some(0.5));
}

/// An image in a native popup that lies below the window fades in there.
#[test]
fn an_image_in_a_popup_outside_the_window_fades_in() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&slot, &reg, 300.0)]);
    rt.update(|s, tx| { tx.instant(); s.popup = true; });
    rt.frame(0.0);
    load(&rig, &slot, &mut [&mut rt]);
    assert_eq!(rt.state.drawn.get()[1], 300.0, "it is below the window");
    run(&mut rt, 100);
    assert_eq!((layer(&rt, 0, ".to"), layer(&rt, 0, ".from")), (Some(0.5), Some(0.5)));
    idle(&mut rt, 0.5);
    assert_eq!(layer(&rt, 0, ".from"), None, "the placeholder is let go");
}

/// A fade goes on while its image is out of the window, and lets go of the placeholder at its end there too.
#[test]
fn a_fade_goes_on_while_the_image_is_out_of_the_window() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let (thumb, mut rt) = with_cached_placeholder(&rig, &slot, &reg);
    rt.update(|s, tx| { tx.instant(); s.items[0].request = s.items[0].request.clone().crossfade_millis(500); });
    load(&rig, &slot, &mut [&mut rt]);
    run(&mut rt, 50);
    assert_eq!(layer(&rt, 0, ".to"), Some(0.1));
    move_to(&mut rt, 0, 500.0);
    run(&mut rt, 50);
    move_to(&mut rt, 0, 0.0);
    run(&mut rt, 50);
    assert_eq!((layer(&rt, 0, ".to"), layer(&rt, 0, ".from")), (Some(0.3), Some(1.0)), "back in the window");
    move_to(&mut rt, 0, 500.0);
    run(&mut rt, 500);
    // The next frame that the window draws, whatever changes in it, tells of the end.
    rt.update(|_, _| ());
    run(&mut rt, 50);
    assert!(!rt.state.items[0].presentation.fading_from(thumb.id()), "the end comes out of the window too");
}

/// An image that is only partly on screen fades from its first draw.
#[test]
fn an_image_partly_on_screen_fades_from_its_first_draw() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&slot, &reg, 95.0)]);
    load(&rig, &slot, &mut [&mut rt]);
    run(&mut rt, 100);
    assert_eq!(layer(&rt, 0, ".to"), Some(0.5));
    idle(&mut rt, 0.5);
    assert_eq!(layer(&rt, 0, ".from"), None, "the placeholder is let go");
}

/// An image that first draws while its container still moves fades from that draw.
#[test]
fn an_image_that_first_draws_while_it_moves_fades_from_that_draw() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&slot, &reg, 300.0)]);
    load(&rig, &slot, &mut [&mut rt]);
    // An animated move: the square glides in over several frames.
    rt.update(|s, _| s.items[0].top = 0.0);
    let mut first = None;
    for frame in 0..60 {
        rt.frame(1.0 / 60.0);
        let rect = rt.state.drawn.get();
        if first.is_none() && rect[1] < 100.0 {
            first = Some(frame);
            assert!(rect[1] > 0.0, "it still moves");
            assert!(layer(&rt, 0, ".to").unwrap() < 0.1, "its fade starts here");
        }
    }
    assert!(first.is_some());
}

/// One slot in two windows: each fades from its own first draw and lets its placeholder go.
#[test]
fn one_slot_in_two_windows_fades_in_each_on_its_own() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = [waker(&rig), waker(&rig)];
    let mut a = window(&rig, vec![item(&slot, &reg[0], 0.0)]);
    let mut b = window(&rig, vec![item(&slot, &reg[1], 500.0)]);
    load(&rig, &slot, &mut [&mut a, &mut b]);
    idle(&mut a, 0.5);
    idle(&mut b, 0.5);
    assert_eq!(drawn(&a), ["image"]);
    assert_eq!(layer(&b, 0, ".to"), Some(0.0), "the other window waits");
    move_to(&mut b, 0, 0.0);
    rt_frames(&mut b);
    assert_eq!(layer(&b, 0, ".to"), Some(0.5));
    idle(&mut b, 0.5);
    assert_eq!(drawn(&b), ["image"]);
}

fn rt_frames(rt: &mut Runtime<St>) {
    rt.frame(0.0);
    run(rt, 100);
}

/// Two presentations of one slot in one window: the second is drawn only after the first has
/// finished, and it fades from its own first draw.
#[test]
fn a_second_presentation_fades_from_its_own_first_draw() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&slot, &reg, 0.0), item(&slot, &reg, 500.0)]);
    load(&rig, &slot, &mut [&mut rt]);
    idle(&mut rt, 0.5);
    assert_eq!((layer(&rt, 0, ".from"), layer(&rt, 1, ".to")), (None, Some(0.0)));
    move_to(&mut rt, 1, 40.0);
    rt_frames(&mut rt);
    assert_eq!(layer(&rt, 1, ".to"), Some(0.5));
}

/// A cached placeholder holds until the fade's last frame, and is gone after it in an idle
/// window, also behind an image that lets it show through.
#[test]
fn a_cached_placeholder_holds_and_then_goes() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let (_, mut rt) = with_cached_placeholder(&rig, &slot, &reg);
    load(&rig, &slot, &mut [&mut rt]);
    run(&mut rt, 150);
    assert_eq!((layer(&rt, 0, ".to"), layer(&rt, 0, ".from")), (Some(0.75), Some(1.0)), "the cached placeholder holds");
    idle(&mut rt, 0.5);
    assert_eq!(layer(&rt, 0, ".from"), None);
    assert_eq!(drawn(&rt), ["image"]);
}

/// A restart that loads before a frame shows it loading still fades from the cached placeholder
/// that the view showed. From a review of #771.
#[test]
fn a_restart_that_loads_before_a_frame_fades_from_the_cached_placeholder() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let (_, mut rt) = with_cached_placeholder(&rig, &slot, &reg);
    assert!(slot.restart());
    rig.gate.release();
    eventually("the image", || matches!(slot.state(), ImageState::Success { .. }));
    rt.update(|_, tx| tx.instant());
    rt.frame(0.0);
    run(&mut rt, 150);
    assert_eq!((layer(&rt, 0, ".to"), layer(&rt, 0, ".from")), (Some(0.75), Some(1.0)), "the cached placeholder holds");
}

/// After the fade the presentation holds nothing of the placeholder.
#[test]
fn the_placeholder_is_let_go_after_the_fade() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let (thumb, mut rt) = with_cached_placeholder(&rig, &slot, &reg);
    load(&rig, &slot, &mut [&mut rt]);
    assert!(rt.state.items[0].presentation.fading_from(thumb.id()));
    idle(&mut rt, 0.5);
    assert!(!rt.state.items[0].presentation.fading_from(thumb.id()));
}

/// A memory cache hit shows at once, as does an image under Reduce Motion.
#[test]
fn a_memory_cache_hit_and_reduce_motion_show_the_image_at_once() {
    let rig = Rig::new(2);
    let first = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&first, &reg, 0.0)]);
    load(&rig, &first, &mut [&mut rt]);
    // Another slot asks for the same image: the memory cache has it.
    let cached = ImageSlot::new();
    rt.update(|s, tx| { tx.instant(); s.items.push(Item { presentation: cached.presentation(&reg), request: request(), top: 40.0 }); });
    rt.frame(0.0);
    eventually("the cached image", || matches!(cached.state(), ImageState::Success { data_source: DataSource::MemoryCache, .. }));
    rt.update(|_, tx| tx.instant());
    rt.frame(0.0);
    assert_eq!(layer(&rt, 1, ".to"), None, "no fade");

    // A load that the window sees start, under Reduce Motion.
    let rig = Rig::new(2);
    let reg = waker(&rig);
    let slot = ImageSlot::new();
    let mut reduced = window(&rig, vec![item(&slot, &reg, 0.0)]);
    reduced.update(|s, _| s.reduced = true);
    reduced.frame(0.0);
    load(&rig, &slot, &mut [&mut reduced]);
    assert_eq!(layer(&reduced, 0, ".to"), None, "no fade under Reduce Motion");
    assert_eq!(drawn(&reduced), ["image"]);
}

/// A new request in another partition during a fade draws nothing of the old user's image.
#[test]
fn an_account_switch_during_a_fade_draws_nothing_of_the_old_image() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![Item { request: request().use_existing_image_as_placeholder(true).partition("ann"), ..item(&slot, &reg, 0.0) }]);
    load(&rig, &slot, &mut [&mut rt]);
    run(&mut rt, 50);
    // Bea signs in while Ann's image fades in. Bea's image waits at the gate, so any image drawn is
    // Ann's.
    rig.gate.state.lock().unwrap().open = false;
    rt.update(|s, tx| { tx.instant(); s.items[0].request = request().use_existing_image_as_placeholder(true).partition("bea").memory_cache_key("bea"); });
    rt.frame(0.0);
    assert_eq!(layer(&rt, 0, ".to"), None, "Ann's fade is gone");
    assert!(rt.instances.iter().all(|i| i.kind() != Some(rune::render::Kind::Image)), "nothing of Ann's image");
    rig.gate.release();
}

/// The same, when an interceptor sets the user's partition: the app's request stays equal, so the
/// app restarts the slot. Until then a locked slot keeps the image, as for any request.
#[test]
fn a_restart_after_an_interceptors_partition_shows_the_placeholder() {
    let mut rig = Rig::new(2);
    let user = Arc::new(Mutex::new("ann"));
    rig.loader = rig.loader.new_builder().interceptor(super::SignedIn(user.clone())).build();
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![Item { request: request().use_existing_image_as_placeholder(true), ..item(&slot, &reg, 0.0) }]);
    load(&rig, &slot, &mut [&mut rt]);
    idle(&mut rt, 0.5);
    let locked = slot.0.shown.lock().unwrap();
    refresh(&mut rt);
    drop(locked);
    assert_eq!(drawn(&rt), ["image"], "the same request");

    rig.gate.state.lock().unwrap().open = false;
    *user.lock().unwrap() = "bea";
    assert!(slot.restart());
    refresh(&mut rt);
    assert_eq!(drawn(&rt), ["placeholder"], "nothing of Ann's image");
    rig.gate.release();
}

/// With `use_existing_image_as_placeholder`, a new request fades from the image shown before.
#[test]
fn a_new_request_fades_from_the_image_shown_before() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![Item { request: request().use_existing_image_as_placeholder(true), ..item(&slot, &reg, 0.0) }]);
    load(&rig, &slot, &mut [&mut rt]);
    idle(&mut rt, 0.5);
    rt.update(|s, tx| { tx.instant(); s.items[0].request = request().use_existing_image_as_placeholder(true).memory_cache_key("second"); });
    rt.frame(0.0);
    assert_eq!(drawn(&rt), ["image"], "the image shown before stands in for the placeholder");
    load(&rig, &slot, &mut [&mut rt]);
    run(&mut rt, 100);
    assert_eq!((layer(&rt, 0, ".to"), layer(&rt, 0, ".from")), (Some(0.5), Some(0.5)));
}

/// A new request fades from the image shown before even when its result is in the slot before
/// the view draws a frame of the loading state, as a worker can finish within one frame on a busy
/// machine. Coil's `onStart` sets `Loading` for each request. Window `b` draws the new request only
/// once window `a` has started it and it has loaded.
#[test]
fn a_new_request_that_loads_before_a_frame_still_fades() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = [waker(&rig), waker(&rig)];
    let first = || Item { request: request().use_existing_image_as_placeholder(true), ..item(&slot, &reg[0], 0.0) };
    let mut a = window(&rig, vec![first()]);
    let mut b = window(&rig, vec![Item { presentation: slot.presentation(&reg[1]), ..first() }]);
    load(&rig, &slot, &mut [&mut a, &mut b]);
    idle(&mut a, 0.5);
    idle(&mut b, 0.5);
    let second = || request().use_existing_image_as_placeholder(true).memory_cache_key("second");
    for rt in [&mut a, &mut b] {
        rt.update(|s, tx| { tx.instant(); s.items[0].request = second(); });
    }
    a.frame(0.0);
    eventually("the second image", || matches!(slot.state(), ImageState::Success { .. }));
    b.frame(0.0);
    run(&mut b, 100);
    assert_eq!((layer(&b, 0, ".to"), layer(&b, 0, ".from")), (Some(0.5), Some(0.5)));
}

/// The same when an interceptor sets the partition: the new image fades in over the placeholder,
/// not over the image shown before.
#[test]
fn an_image_with_an_interceptors_partition_that_loads_before_a_frame_still_fades() {
    let mut rig = Rig::new(2);
    rig.loader = rig.loader.new_builder().interceptor(super::SignedIn(Arc::new(Mutex::new("ann")))).build();
    let slot = ImageSlot::new();
    let reg = [waker(&rig), waker(&rig)];
    let [mut a, mut b] = reg.each_ref().map(|r| window(&rig, vec![item(&slot, r, 0.0)]));
    load(&rig, &slot, &mut [&mut a, &mut b]);
    idle(&mut b, 0.5);
    for rt in [&mut a, &mut b] {
        rt.update(|s, tx| { tx.instant(); s.items[0].request = request().memory_cache_key("second"); });
    }
    a.frame(0.0);
    eventually("the second image", || matches!(slot.state(), ImageState::Success { .. }));
    b.frame(0.0);
    run(&mut b, 100);
    assert_eq!((layer(&b, 0, ".to"), layer(&b, 0, ".from")), (Some(0.5), Some(0.5)));
    assert!(drawn(&b).contains(&"placeholder".to_owned()), "{:?}", drawn(&b));
}

/// The view runs again in an instant commit, as a wake does, and draws a frame.
fn refresh(rt: &mut Runtime<St>) {
    rt.update(|_, tx| tx.instant());
    rt.frame(0.0);
}

/// Fetches an image of its own for each size, at once.
struct BySize;
struct BySizeFetcher(Size);

impl FetcherFactory for BySize {
    fn create(&self, _: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> { Some(Box::new(BySizeFetcher(options.size))) }
    fn identity(&self) -> Option<String> { Some("by-size".into()) }
}

impl Fetcher for BySizeFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let side = match self.0.width { Dimension::Pixels(p) => p as u8, _ => 0 };
        Ok(Some(FetchResult::Image { image: super::image(side), is_sampled: false, data_source: DataSource::Disk }))
    }
}

/// Going back to a size that has loaded shows it at once, with no fade: the view goes from one
/// success to another without a load between them, and Coil fades only from a load. From a review
/// of #731.
#[test]
fn going_back_to_a_size_that_loaded_shows_it_at_once() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let by_size: Arc<dyn FetcherFactory> = Arc::new(BySize);
    // Without the memory cache, so that each size has an image of its own.
    let sized = move |side: u32| request().size(SizeSpec::Fixed(Size::new(side, side))).fetcher_factory(by_size.clone()).memory_cache_policy(CachePolicy::Disabled);
    let mut rt = window(&rig, vec![Item { request: sized(20), ..item(&slot, &reg, 0.0) }]);
    eventually("the large size", || matches!(slot.state(), ImageState::Success { .. }));
    refresh(&mut rt);
    idle(&mut rt, 0.5);
    let resize = |rt: &mut Runtime<St>, side: u32| {
        rt.update(|s, tx| {
            tx.instant();
            s.items[0].request = sized(side);
        });
        rt.frame(0.0);
    };
    resize(&mut rt, 10);
    eventually("the small size", || matches!(slot.state_for(Size::new(10, 10)), Some(ImageState::Success { .. })));
    refresh(&mut rt);
    idle(&mut rt, 0.5);
    resize(&mut rt, 20);
    assert_eq!(layer(&rt, 0, ".to"), None, "no fade");
    assert_eq!(drawn(&rt), ["image"]);
}

/// With `content`, the app draws every state itself, so no fade holds what it would fade from.
/// From a review of #731.
#[test]
fn an_image_drawn_with_content_holds_no_fade() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let (thumb, mut rt) = with_cached_placeholder(&rig, &slot, &reg);
    rt.update(|s, tx| { tx.instant(); s.content = true; });
    rt.frame(0.0);
    load(&rig, &slot, &mut [&mut rt]);
    assert_eq!(drawn(&rt), ["content image"]);
    assert!(!rt.state.items[0].presentation.fading_from(thumb.id()), "the cached placeholder is let go");
}

/// Turning the crossfade off while a fade plays ends it: the image shows whole at once. From a
/// review of #731.
#[test]
fn turning_the_crossfade_off_ends_the_fade() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&slot, &reg, 0.0)]);
    load(&rig, &slot, &mut [&mut rt]);
    run(&mut rt, 50);
    assert_eq!(layer(&rt, 0, ".to"), Some(0.25));
    rt.update(|s, tx| {
        tx.instant();
        s.items[0].request = request().crossfade(false);
    });
    rt.frame(0.0);
    assert_eq!(layer(&rt, 0, ".to"), None);
    assert_eq!(drawn(&rt), ["image"]);
}

/// Each image that loads runs the view in an instant commit. One in any frame of another image's fade, also the first, changes
/// nothing in that fade.
#[test]
fn a_view_that_runs_at_once_does_not_end_a_fade() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig);
    let mut rt = window(&rig, vec![item(&slot, &reg, 0.0)]);
    load(&rig, &slot, &mut [&mut rt]);
    let mut opacities = vec![layer(&rt, 0, ".to")];
    for _ in 0..4 {
        for _ in 0..3 {
            rt.update(|_, tx| tx.instant());
            rt.frame(1.0 / 60.0);
        }
        opacities.push(layer(&rt, 0, ".to"));
    }
    assert_eq!(opacities, [Some(0.0), Some(0.25), Some(0.5), Some(0.75), Some(1.0)]);
}

/// An image that leaves the tree during its fade, as on a page that the user leaves, lets go of what it fades from, and shows
/// at once when it is back. One that leaves before its first draw still fades.
#[test]
fn an_image_that_leaves_during_its_fade_shows_at_once_when_it_is_back() {
    for (first_draw, back) in [(0.0, None), (500.0, Some(0.0))] {
        let rig = Rig::new(2);
        let slot = ImageSlot::new();
        let reg = waker(&rig);
        let (thumb, mut rt) = with_cached_placeholder(&rig, &slot, &reg);
        move_to(&mut rt, 0, first_draw);
        load(&rig, &slot, &mut [&mut rt]);
        run(&mut rt, 50);
        let mut item = rt.state.items.pop().unwrap();
        rt.update(|_, tx| tx.instant());
        run(&mut rt, 50);
        assert_eq!(item.presentation.fading_from(thumb.id()), back.is_some());
        item.top = 0.0;
        rt.update(|s, tx| { tx.instant(); s.items.push(item); });
        rt.frame(0.0);
        assert_eq!(layer(&rt, 0, ".to"), back);
        idle(&mut rt, 0.5);
        assert!(!rt.state.items[0].presentation.fading_from(thumb.id()));
        assert_eq!(drawn(&rt), ["image"]);
    }
}
