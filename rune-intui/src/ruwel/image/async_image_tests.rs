//! Behaviour tests for `async_image`, its presentations and its targets (#634).
//!
//! Coil's `AsyncImage` starts one request for each element. Ruwel's [`ImageSlot`] starts one for
//! each size that it shows at. The tests hold requests in a fetcher with a gate, count the fetches,
//! and read what a headless window draws.
use super::dispatch::{Gate, Rig, eventually};
use super::*;
use crate::ruwel::{layout_lint, memo_pure, view_pass};
use rune::{Cx, El, Env, Runtime, col, text};
use std::hash::{Hash, Hasher};

const URL: &str = "https://example.com/a.png";

fn fixed(side: u32) -> ImageRequest { ImageRequest::new(URL).size(SizeSpec::Fixed(Size::new(side, side))) }

fn from_layout() -> ImageRequest { ImageRequest::new(URL).size(SizeSpec::FromLayout(Size::ORIGINAL)) }

fn waker(loader: &ImageLoader) -> WakerRegistration { loader.register_waker(Arc::new(|| {})) }

/// How many requests a slot with presentations has at once.
fn shows(slot: &ImageSlot) -> usize { slot.0.shown.lock().unwrap().slots().len() }

fn fetches(rig: &Rig) -> usize { rig.gate.fetches.load(Ordering::SeqCst) }

/// One image of a window: where it shows, what, and at what size in points.
struct Item {
    presentation: ImagePresentation,
    request: ImageRequest,
    side: f32,
}

struct St {
    loader: ImageLoader,
    items: Vec<Item>,
    /// The images are inside `memo_pure`, which takes the slot's revision as an input, or not.
    memo: Option<bool>,
}

struct Props<'a> {
    loader: &'a ImageLoader,
    item: &'a Item,
    revision: u64,
}

impl Hash for Props<'_> {
    fn hash<H: Hasher>(&self, h: &mut H) { (self.revision, self.item.side.to_bits()).hash(h) }
}

fn draw(p: &Props) -> El {
    async_image(p.loader, &p.item.presentation, &p.item.request)
        .placeholder(text("placeholder"))
        .error(text("error"))
        .fallback(text("fallback"))
        .build()
        .size(p.item.side, p.item.side)
}

fn view(s: &St, _: &mut Cx<St>) -> El {
    view_pass(|| {
        col().items_start().children(s.items.iter().enumerate().map(|(i, item)| {
            // The lint's test leaves the revision out.
            let revision = if s.memo == Some(true) { item.presentation.slot().revision() } else { 0 };
            let props = Props { loader: &s.loader, item, revision };
            if s.memo.is_some() { memo_pure(format!("image{i}"), props, draw) } else { draw(&props) }
        }))
    })
}

fn window(rig: &Rig, scale: f32, items: Vec<Item>) -> Runtime<St> { window_with(rig, scale, items, None) }

fn window_with(rig: &Rig, scale: f32, items: Vec<Item>, memo: Option<bool>) -> Runtime<St> {
    let mut rt = crate::ruwel::fonts::runtime(St { loader: rig.loader.clone(), items, memo }, view, (400.0, 400.0), Env::new(false, scale));
    rt.frame(0.0);
    run(&mut rt);
    rt
}

/// Runs the window's view again, until it is settled.
fn run(rt: &mut Runtime<St>) {
    for _ in 0..3 {
        rt.update(|_, _| {});
        rt.frame(1.0 / 60.0);
    }
}

/// The texts in the window, then `image` for each image that it draws.
fn drawn(rt: &Runtime<St>) -> Vec<String> {
    let images = rt.instances.iter().filter(|i| i.kind() == Some(rune::render::Kind::Image)).map(|_| "image".to_owned());
    rt.elements().into_iter().filter_map(|e| e.text).chain(images).collect()
}

fn loaded(slot: &ImageSlot) { eventually("the image", || matches!(slot.state(), ImageState::Success { .. })) }

#[test]
fn a_load_shows_the_placeholder_and_then_the_image() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: fixed(20), side: 20.0 }]);
    assert_eq!(drawn(&rt), ["placeholder"]);
    assert!(matches!(slot.state(), ImageState::Loading { .. }));
    rig.gate.release();
    loaded(&slot);
    run(&mut rt);
    assert_eq!(drawn(&rt), ["image"]);
    assert_eq!(fetches(&rig), 1);
}

#[test]
fn a_failure_shows_the_error_and_no_data_shows_the_fallback() {
    let rig = Rig::with_gate(Gate::open(), 2);
    let (failing, empty) = (ImageSlot::new(), ImageSlot::new());
    let reg = waker(&rig.loader);
    // The rig's one fetcher takes URLs only.
    let failing_item = Item { presentation: failing.presentation(&reg), request: ImageRequest::new(vec![1u8, 2, 3]), side: 20.0 };
    let empty_item = Item { presentation: empty.presentation(&reg), request: ImageRequest::null(), side: 20.0 };
    let mut rt = window(&rig, 1.0, vec![failing_item, empty_item]);
    eventually("both errors", || [&failing, &empty].iter().all(|s| matches!(s.state(), ImageState::Error { .. })));
    run(&mut rt);
    assert_eq!(drawn(&rt), ["error", "fallback"]);
}

/// Coil's `fallback` painter defaults to its `error` painter.
#[test]
fn no_data_shows_the_error_when_there_is_no_fallback() {
    fn view(s: &St, _: &mut Cx<St>) -> El { async_image(&s.loader, &s.items[0].presentation, &s.items[0].request).error(text("error")).build() }
    let rig = Rig::with_gate(Gate::open(), 2);
    let slot = ImageSlot::new();
    let items = vec![Item { presentation: slot.presentation(&waker(&rig.loader)), request: ImageRequest::null(), side: 0.0 }];
    // The window's registration is gone by now, and its presentations show nothing.
    let mut rt = crate::ruwel::fonts::runtime(St { loader: rig.loader.clone(), items, memo: None }, view, (90.0, 90.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(drawn(&rt).is_empty());

    let reg = waker(&rig.loader);
    rt.update(|s, _| s.items[0].presentation = slot.presentation(&reg));
    rt.frame(0.1);
    eventually("the error", || matches!(slot.state(), ImageState::Error { .. }));
    run(&mut rt);
    assert_eq!(drawn(&rt), ["error"]);
}

#[test]
fn content_draws_every_state() {
    fn view(s: &St, _: &mut Cx<St>) -> El {
        async_image(&s.loader, &s.items[0].presentation, &s.items[0].request)
            .placeholder(text("not this"))
            .content(|state| {
                text(match state {
                    ImageState::Loading { .. } => "loading",
                    ImageState::Success { .. } => "success",
                    _ => "other",
                })
            })
            .build()
    }
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let items = vec![Item { presentation: slot.presentation(&reg), request: fixed(20), side: 0.0 }];
    let mut rt = crate::ruwel::fonts::runtime(St { loader: rig.loader.clone(), items, memo: None }, view, (90.0, 90.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(drawn(&rt), ["loading"]);
    rig.gate.release();
    loaded(&slot);
    run(&mut rt);
    assert_eq!(drawn(&rt), ["success"]);
}

#[test]
fn a_memory_cache_hit_shows_in_the_first_frame() {
    let gate = Gate::open();
    let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(super::dispatch::GateFactory(gate.clone()))).build();
    let request = fixed(20).memory_cache_key("key").precision(Precision::Inexact);
    loader.execute(request.clone());
    let reg = waker(&loader);
    let items = vec![Item { presentation: ImageSlot::new().presentation(&reg), request, side: 20.0 }];
    let mut rt = crate::ruwel::fonts::runtime(St { loader, items, memo: None }, view, (90.0, 90.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert_eq!(drawn(&rt), ["image"]);
    assert_eq!(gate.fetches.load(Ordering::SeqCst), 1);
}

/// An element that takes its size from layout loads at its size in pixels.
#[test]
fn one_slot_at_two_scales_starts_two_requests() {
    let rig = Rig::new(4);
    let slot = ImageSlot::new();
    let reg = [waker(&rig.loader), waker(&rig.loader)];
    let item = |reg| Item { presentation: slot.presentation(reg), request: from_layout(), side: 20.0 };
    let mut windows = [window(&rig, 1.0, vec![item(&reg[0])]), window(&rig, 2.0, vec![item(&reg[1])])];
    rig.gate.wait_started(2);
    assert!(slot.state_for(Size::new(20, 20)).is_some() && slot.state_for(Size::new(40, 40)).is_some());
    for rt in &mut windows {
        run(rt);
        assert_eq!(drawn(rt), ["placeholder"]);
    }
    rig.gate.release();
    for side in [20, 40] {
        eventually("both sizes", || matches!(slot.state_for(Size::new(side, side)), Some(ImageState::Success { .. })));
    }
    for rt in &mut windows {
        run(rt);
        assert_eq!(drawn(rt), ["image"]);
    }
    assert_eq!(fetches(&rig), 2);
    assert_eq!(shows(&slot), 2);
}

#[test]
fn three_sizes_load_once_each_and_a_new_size_lets_only_its_old_one_go() {
    let rig = Rig::new(4);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let item = |side: u32| Item { presentation: slot.presentation(&reg), request: fixed(side), side: 20.0 };
    // Two places at one size share its request.
    let mut rt = window(&rig, 1.0, vec![item(10), item(20), item(30), item(30)]);
    rig.gate.wait_started(3);
    let users = |side| slot.0.shown.lock().unwrap().users(Size::new(side, side));
    assert_eq!([10, 20, 30].map(users), [Some(1), Some(1), Some(2)]);

    rt.update(|s, _| s.items[1].request = fixed(40));
    run(&mut rt);
    rig.gate.wait_started(4);
    assert_eq!([10, 20, 30, 40].map(users), [Some(1), Some(0), Some(2), Some(1)]);

    rt.update(|s, _| drop(s.items.pop()));
    assert_eq!([10, 20, 30, 40].map(users), [Some(1), Some(0), Some(1), Some(1)]);

    // The spare comes back with no new request.
    rt.update(|s, _| s.items[1].request = fixed(20));
    run(&mut rt);
    assert_eq!([10, 20, 30, 40].map(users), [Some(1), Some(1), Some(1), Some(0)]);
    assert_eq!(fetches(&rig), 4);
}

/// Fifty places come and go, each at a new size, with a request that outlives its cancel.
#[test]
fn a_slot_keeps_two_spares_for_each_window() {
    let rig = Rig::new(4);
    rig.gate.state.lock().unwrap().ignore_cancel = true;
    let slot = ImageSlot::new();
    let reg = [waker(&rig.loader), waker(&rig.loader)];
    let live = slot.presentation(&reg[0]);
    live.0.show(&rig.loader, &fixed(1000));
    for side in 1..=50 {
        slot.presentation(&reg[0]).0.show(&rig.loader, &fixed(side));
        assert!(shows(&slot) <= 3, "the live size and two spares");
    }
    slot.presentation(&reg[1]).0.show(&rig.loader, &fixed(2000));
    assert_eq!(shows(&slot), 4, "the other window has spares of its own");
    assert!(slot.state_for(Size::new(1, 1)).is_none() && slot.state_for(Size::new(50, 50)).is_some());

    let gone = slot.revision();
    rig.gate.release();
    eventually("the live size", || matches!(slot.state_for(Size::new(1000, 1000)), Some(ImageState::Success { .. })));
    eventually("the last results", || rig.gate.active.load(Ordering::SeqCst) == 0);
    assert_eq!(shows(&slot), 4);
    assert!(slot.revision() > gone);
}

#[test]
fn a_size_that_is_gone_is_cancelled() {
    let rig = Rig::new(1);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let presentation = slot.presentation(&reg);
    presentation.0.show(&rig.loader, &fixed(1));
    // Until its fetch starts, a worker can hold the target's slot, and the cancel would come when it lets go.
    rig.gate.wait_started(1);
    let first = slot.request_handle().unwrap();
    for side in 2..=3 {
        presentation.0.show(&rig.loader, &fixed(side));
        assert!(!first.is_cancelled(), "a spare goes on loading");
    }
    presentation.0.show(&rig.loader, &fixed(4));
    assert!(first.is_cancelled());

    let last = slot.request_handle().unwrap();
    drop(presentation);
    drop(slot);
    assert!(last.is_cancelled(), "nothing shows the slot");
}

#[test]
fn a_window_that_closes_lets_its_sizes_go() {
    let rig = Rig::new(4);
    let slot = ImageSlot::new();
    let reg = [waker(&rig.loader), waker(&rig.loader)];
    let shown = [slot.presentation(&reg[0]), slot.presentation(&reg[1])];
    shown[0].0.show(&rig.loader, &fixed(1));
    let first = slot.request_handle().unwrap();
    shown[1].0.show(&rig.loader, &fixed(2));
    // Until its fetch starts, a worker can hold the target's slot, and the cancel would come when it lets go.
    rig.gate.wait_started(2);
    let [closing, _open] = reg;
    drop(closing);
    assert!(first.is_cancelled());
    assert!(slot.state_for(Size::new(1, 1)).is_none() && slot.state_for(Size::new(2, 2)).is_some());
    assert!(matches!(shown[0].0.show(&rig.loader, &fixed(1)), ImageState::Empty));
}

/// The window that asked for the newest size closes: the slot reports the size that is left,
/// from a review of #725.
#[test]
fn a_window_that_closes_with_the_newest_size_leaves_the_other_size_reported() {
    let rig = Rig::new(4);
    let slot = ImageSlot::new();
    let reg = [waker(&rig.loader), waker(&rig.loader)];
    let shown = [slot.presentation(&reg[0]), slot.presentation(&reg[1])];
    shown[0].0.show(&rig.loader, &fixed(1));
    shown[1].0.show(&rig.loader, &fixed(2));
    rig.gate.release();
    eventually("both sizes", || [1, 2].iter().all(|&s| matches!(slot.state_for(Size::new(s, s)), Some(ImageState::Success { .. }))));
    let [_open, closing] = reg;
    drop(closing);
    assert!(matches!(slot.state(), ImageState::Success { .. }), "the slot reports the size that is left");
    assert!(slot.request_handle().is_some());
}

/// The last window that shows the slot closes: nothing shows the image, and no request runs, so
/// the slot reports `Empty`, not `Loading`. A window that shows it again loads it again. From a
/// review of #725.
#[test]
fn a_slot_whose_last_window_closes_reports_empty() {
    let rig = Rig::new(4);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let presentation = slot.presentation(&reg);
    presentation.0.show(&rig.loader, &fixed(1));
    rig.gate.release();
    eventually("loaded", || matches!(slot.state(), ImageState::Success { .. }));
    drop(presentation);
    drop(reg);
    assert_eq!(shows(&slot), 0);
    assert!(slot.request_handle().is_none());
    assert!(matches!(slot.state(), ImageState::Empty), "{:?}", slot.state());

    let reg = waker(&rig.loader);
    let presentation = slot.presentation(&reg);
    presentation.0.show(&rig.loader, &fixed(1));
    assert!(slot.request_handle().is_some());
    eventually("loaded again", || matches!(slot.state(), ImageState::Success { .. }));
}

/// Its spares go too, also those of presentations that were dropped before it closed.
#[test]
fn a_window_that_closes_lets_the_spares_of_dropped_presentations_go() {
    let rig = Rig::new(4);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let presentation = slot.presentation(&reg);
    presentation.0.show(&rig.loader, &fixed(1));
    // Until its fetch starts, a worker can hold the target's slot, and the cancel would come when it lets go.
    rig.gate.wait_started(1);
    let spare = slot.request_handle().unwrap();
    drop(presentation);
    assert!(slot.state_for(Size::new(1, 1)).is_some(), "a spare");
    drop(reg);
    assert!(spare.is_cancelled());
    assert_eq!(shows(&slot), 0);
}

/// Two windows show one slot, and both idle. Each runs its memoized view when the slot moves.
#[test]
fn a_memoized_image_shows_its_result_in_two_windows() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = [waker(&rig.loader), waker(&rig.loader)];
    let mut windows = reg.each_ref().map(|r| window_with(&rig, 1.0, vec![Item { presentation: slot.presentation(r), request: from_layout(), side: 20.0 }], Some(true)));
    for rt in &windows {
        assert_eq!(drawn(rt), ["placeholder"]);
    }
    rig.gate.release();
    loaded(&slot);
    for rt in &mut windows {
        run(rt);
        assert_eq!(drawn(rt), ["image"]);
        assert!(stale(rt).is_empty());
    }
    assert_eq!(fetches(&rig), 1, "both windows show it at one size");
}

fn stale(rt: &Runtime<St>) -> Vec<String> {
    layout_lint::lint_runtime(rt, (400.0, 400.0)).into_iter().filter(|v| v.rule == "stale-image").map(|v| v.detail).collect()
}

#[test]
fn the_lint_finds_a_memoized_image_without_its_revision() {
    let rig = Rig::new(2);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let item = Item { presentation: slot.presentation(&reg), request: fixed(20), side: 20.0 };
    let mut rt = window_with(&rig, 1.0, vec![item], Some(false));
    rig.gate.release();
    loaded(&slot);
    run(&mut rt);
    assert_eq!(drawn(&rt), ["placeholder"], "the memo keeps the old element");
    let found = stale(&rt);
    assert!(found.len() == 1 && found[0].contains("async_image_tests.rs"), "{found:?}");
    // An element that is no longer in the tree is not found.
    rt.update(|s, _| s.items.clear());
    run(&mut rt);
    assert!(stale(&rt).is_empty());
}

#[test]
fn a_list_keeps_each_items_image_when_it_is_sorted() {
    let rig = Rig::new(8);
    let reg = waker(&rig.loader);
    let mut slots = ImageSlots::new();
    let url = |name: &str| ImageRequest::new(format!("https://example.com/{name}.png")).size(SizeSpec::Fixed(Size::new(9, 9)));
    let names = ["a", "bb", "ccc"];
    slots.set(names, &reg);
    let show = |slots: &ImageSlots<&'static str>| {
        for name in names {
            if let Some(p) = slots.get(&name) {
                p.0.show(&rig.loader, &url(name));
            }
        }
    };
    show(&slots);
    rig.gate.wait_started(3);
    let handles = names.map(|n| slots.get(&n).unwrap().slot().request_handle().unwrap());
    let before = slots.revision();

    slots.set(["ccc", "a"], &reg);
    show(&slots);
    assert!(slots.revision() > before);
    assert!(slots.get(&"bb").is_none());
    assert_eq!(handles.each_ref().map(RequestHandle::is_cancelled), [false, true, false]);
    rig.gate.release();
    for (name, handle) in [("a", &handles[0]), ("ccc", &handles[2])] {
        handle.wait();
        let ImageState::Success { image: shown, .. } = slots.get(&name).unwrap().slot().state() else { panic!("{name} has no image") };
        assert_eq!(shown.id(), image(format!("https://example.com/{name}.png").len() as u8).id());
    }
    assert_eq!(fetches(&rig), 3);
}

/// Another user's request for the same URL, with the slot locked and then with its load waiting:
/// neither window shows anything of the first user's.
#[test]
fn an_account_switch_shows_nothing_of_the_last_user() {
    let rig = Rig::with_gate(Gate::open(), 4);
    let slot = ImageSlot::new();
    let reg = [waker(&rig.loader), waker(&rig.loader)];
    let of = |user: &str| fixed(20).partition(user);
    let mut windows = reg.each_ref().map(|r| window(&rig, 1.0, vec![Item { presentation: slot.presentation(r), request: of("one"), side: 20.0 }]));
    loaded(&slot);
    for rt in &mut windows {
        run(rt);
        assert_eq!(drawn(rt), ["image"]);
    }

    rig.gate.state.lock().unwrap().open = false;
    let locked = slot.0.shown.lock().unwrap();
    for rt in &mut windows {
        rt.update(|s, _| s.items[0].request = of("two"));
        rt.frame(1.0 / 60.0);
        assert!(drawn(rt).is_empty(), "{:?}", drawn(rt));
    }
    drop(locked);
    for rt in &mut windows {
        run(rt);
        assert_eq!(drawn(rt), ["placeholder"], "the new user's load waits");
    }
    rig.gate.release();
    loaded(&slot);
    for rt in &mut windows {
        run(rt);
        assert_eq!(drawn(rt), ["image"]);
    }
    assert_eq!(fetches(&rig), 2, "one for each user");
}

/// With the slot locked, a window keeps what it showed and asks for one more wake.
#[test]
fn a_locked_slot_keeps_the_image_and_wakes_the_window() {
    let rig = Rig::with_gate(Gate::open(), 2);
    let slot = ImageSlot::new();
    let wakes = Arc::new(AtomicUsize::new(0));
    let counted = wakes.clone();
    let reg = rig.loader.register_waker(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: fixed(20), side: 20.0 }]);
    loaded(&slot);
    run(&mut rt);
    let revision = slot.revision();
    wakes.store(0, Ordering::SeqCst);
    let locked = slot.0.shown.lock().unwrap();
    rt.update(|_, _| {});
    rt.frame(1.0 / 60.0);
    drop(locked);
    assert_eq!(drawn(&rt), ["image"]);
    assert!(wakes.load(Ordering::SeqCst) > 0);
    assert!(slot.revision() > revision, "so a memoized view runs");
}

#[test]
fn restart_loads_again_and_an_old_result_goes_nowhere() {
    let rig = Rig::new(4);
    rig.gate.state.lock().unwrap().ignore_cancel = true;
    let slot = ImageSlot::new();
    assert!(!slot.restart(), "nothing to load");
    let reg = waker(&rig.loader);
    let presentation = slot.presentation(&reg);
    presentation.0.show(&rig.loader, &fixed(20));
    rig.gate.wait_started(1);
    let old = slot.request_handle().unwrap();

    slot.cancel();
    assert!(matches!(slot.state(), ImageState::Cancelled));
    presentation.0.show(&rig.loader, &fixed(20));
    assert!(matches!(slot.state(), ImageState::Cancelled), "an equal request starts nothing");

    let (generation, revision) = (slot.generation(), slot.revision());
    assert!(slot.restart());
    assert!(slot.generation() > generation && slot.revision() > revision);
    assert!(old.is_cancelled());
    rig.gate.wait_started(2);
    assert!(matches!(slot.state(), ImageState::Loading { .. }));

    // The same slot, and another image: the old request's result is late.
    presentation.0.show(&rig.loader, &ImageRequest::new("https://example.com/another.png"));
    rig.gate.wait_started(3);
    rig.gate.release();
    loaded(&slot);
    eventually("the late results", || rig.gate.active.load(Ordering::SeqCst) == 0);
    let ImageState::Success { image: shown, .. } = slot.state() else { panic!("no image") };
    assert_eq!(shown.id(), image("https://example.com/another.png".len() as u8).id());
}

/// Fetches an image 80 by 40 pixels, or 4096 by 4, with no decode.
struct WideFactory;
struct WideFetcher(u32, u32);
impl FetcherFactory for WideFactory {
    fn create(&self, data: &ImageData, _: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        match url.as_str() {
            "wide://" => Some(Box::new(WideFetcher(80, 40))),
            "very-wide://" => Some(Box::new(WideFetcher(4096, 4))),
            _ => None,
        }
    }
}
impl Fetcher for WideFetcher {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let image = ImageCache::new(Arc::new(|| {})).rgba(self.0, self.1, vec![90; (self.0 * self.1 * 4) as usize]);
        Ok(Some(FetchResult::Image { image, is_sampled: false, data_source: DataSource::Memory }))
    }
}

struct Scaled {
    url: &'static str,
    loader: ImageLoader,
    image: ImagePresentation,
    scale: ContentScale,
    align: (rune::Align, rune::Align),
    size: (f32, f32),
}

/// The image's rectangle as Rune draws it, cut to its clip, in points, and the part of the image
/// it shows, in image pixels.
fn scaled(scale: ContentScale, align: (rune::Align, rune::Align), size: (f32, f32)) -> ([f32; 4], [f32; 4]) { scaled_of("wide://", scale, align, size) }

fn scaled_of(url: &'static str, scale: ContentScale, align: (rune::Align, rune::Align), size: (f32, f32)) -> ([f32; 4], [f32; 4]) {
    let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(WideFactory)).build();
    let window = waker(&loader);
    let image = ImageSlot::new().presentation(&window);
    let view = |s: &Scaled, _: &mut Cx<Scaled>| {
        let request = ImageRequest::new(s.url).size(SizeSpec::Original);
        let image = async_image(&s.loader, &s.image, &request).content_scale(s.scale).alignment(s.align.0, s.align.1).build();
        // A side of 0 is not set.
        let image = if s.size.0 > 0.0 { image.w(s.size.0) } else { image };
        col().items_start().child(if s.size.1 > 0.0 { image.h(s.size.1) } else { image })
    };
    let mut rt = crate::ruwel::fonts::runtime(Scaled { url, loader, image, scale, align, size }, view, (200.0, 200.0), Env::new(false, 1.0));
    // The image loads on a worker; the window runs until it draws it, and then lays it out again.
    let image = |rt: &Runtime<Scaled>| rt.instances.iter().any(|i| i.kind() == Some(rune::render::Kind::Image));
    for _ in 0..400 {
        rt.update(|_, _| {});
        rt.frame(1.0 / 60.0);
        if image(&rt) { break }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for _ in 0..4 {
        rt.update(|_, _| {});
        rt.frame(1.0 / 60.0);
    }
    let i = rt.instances.iter().find(|i| i.kind() == Some(rune::render::Kind::Image)).expect("an image");
    let (r, c) = (i.rect, i.clip);
    let (x0, y0) = (r[0].max(c[0]), r[1].max(c[1]));
    let (x1, y1) = ((r[0] + r[2]).min(c[2]), (r[1] + r[3]).min(c[3]));
    // The clip can cut the image too: the part of the image that is left.
    let (kx, ky) = (i.uv[2] / r[2], i.uv[3] / r[3]);
    let shown = [i.uv[0] + (x0 - r[0]) * kx, i.uv[1] + (y0 - r[1]) * ky, (x1 - x0) * kx, (y1 - y0) * ky];
    ([x0, y0, x1 - x0, y1 - y0], shown)
}

fn scaled_rect(scale: ContentScale, align: (rune::Align, rune::Align), size: (f32, f32)) -> [f32; 4] { scaled(scale, align, size).0 }

/// #647: each content scale puts the 80 × 40 image where Compose's does, in an element of 40 × 40
/// and one of 100 × 60, centred.
#[test]
fn each_content_scale_places_the_image_as_compose_does() {
    use rune::Align::Center;
    let c = (Center, Center);
    let cases = [
        (ContentScale::Fit, (40.0, 40.0), [0.0, 10.0, 40.0, 20.0]),
        (ContentScale::Crop, (40.0, 40.0), [0.0, 0.0, 40.0, 40.0]),
        (ContentScale::FillBounds, (40.0, 40.0), [0.0, 0.0, 40.0, 40.0]),
        (ContentScale::FillWidth, (40.0, 40.0), [0.0, 10.0, 40.0, 20.0]),
        (ContentScale::FillHeight, (40.0, 40.0), [0.0, 0.0, 40.0, 40.0]),
        (ContentScale::Inside, (40.0, 40.0), [0.0, 10.0, 40.0, 20.0]),
        (ContentScale::None, (40.0, 40.0), [0.0, 0.0, 40.0, 40.0]),
        (ContentScale::Fit, (100.0, 60.0), [0.0, 5.0, 100.0, 50.0]),
        (ContentScale::Inside, (100.0, 60.0), [10.0, 10.0, 80.0, 40.0]),
        (ContentScale::None, (100.0, 60.0), [10.0, 10.0, 80.0, 40.0]),
        (ContentScale::FillWidth, (100.0, 60.0), [0.0, 5.0, 100.0, 50.0]),
        (ContentScale::FillHeight, (100.0, 60.0), [0.0, 0.0, 100.0, 60.0]),
    ];
    let got: Vec<_> = cases.iter().map(|&(scale, size, _)| (scale, size, scaled_rect(scale, c, size))).collect();
    let want: Vec<_> = cases.iter().map(|&(scale, size, rect)| (scale, size, rect)).collect();
    assert_eq!(want, got);
}

/// #647: the alignment picks the part of a cropped image that shows, and where an image smaller than
/// the element sits, as Compose's `Alignment` does.
#[test]
fn the_alignment_places_a_cropped_or_a_small_image() {
    use rune::Align::{Center, End, Start};
    // Crop in 40 × 40: the image is 80 × 40 at its scale; its first or last half shows.
    assert_eq!([0.0, 0.0, 40.0, 40.0], scaled(ContentScale::Crop, (Start, Start), (40.0, 40.0)).1);
    assert_eq!([40.0, 0.0, 40.0, 40.0], scaled(ContentScale::Crop, (End, Center), (40.0, 40.0)).1);
    // None in 100 × 60: the image sits in a corner.
    assert_eq!([0.0, 0.0, 80.0, 40.0], scaled_rect(ContentScale::None, (Start, Start), (100.0, 60.0)));
    assert_eq!([20.0, 20.0, 80.0, 40.0], scaled_rect(ContentScale::None, (End, End), (100.0, 60.0)));
    // Fit in 40 × 40 leaves room above and below, which the vertical alignment shares.
    assert_eq!([0.0, 20.0, 40.0, 20.0], scaled_rect(ContentScale::Fit, (Center, End), (40.0, 40.0)));
}

/// `FillWidth` and `FillHeight` draw the image in a child that the element cuts. The alignment picks the
/// part that shows, and an element with one side set takes the other from the image's shape.
#[test]
fn a_fit_to_one_axis_follows_the_alignment_and_the_shape_of_the_image() {
    use rune::Align::{Center, End, Start};
    // FillHeight in 40 × 40: the image is 80 × 40, and half of it shows.
    for (h, x) in [(Start, 0.0), (Center, 20.0), (End, 40.0)] {
        assert_eq!(([0.0, 0.0, 40.0, 40.0], [x, 0.0, 40.0, 40.0]), scaled(ContentScale::FillHeight, (h, Center), (40.0, 40.0)), "{h:?}");
    }
    // FillWidth in 80 × 20: the image is 80 × 40.
    for (v, y) in [(Start, 0.0), (Center, 10.0), (End, 20.0)] {
        assert_eq!(([0.0, 0.0, 80.0, 20.0], [0.0, y, 80.0, 20.0]), scaled(ContentScale::FillWidth, (Center, v), (80.0, 20.0)), "{v:?}");
    }
    // A very wide image still has the element's height.
    assert_eq!([0.0, 0.0, 100.0, 180.0], scaled_of("very-wide://", ContentScale::FillHeight, (Center, Center), (100.0, 180.0)).0);
    // Room below or beside the image.
    assert_eq!([0.0, 40.0, 40.0, 20.0], scaled_rect(ContentScale::FillWidth, (Center, End), (40.0, 60.0)));
    assert_eq!([60.0, 0.0, 40.0, 20.0], scaled_rect(ContentScale::FillHeight, (End, Center), (100.0, 20.0)));
    for scale in [ContentScale::Fit, ContentScale::FillWidth, ContentScale::FillHeight] {
        assert_eq!([0.0, 0.0, 40.0, 20.0], scaled_rect(scale, (Center, Center), (40.0, 0.0)), "{scale:?}, a width");
        assert_eq!([0.0, 0.0, 40.0, 20.0], scaled_rect(scale, (Center, Center), (0.0, 20.0)), "{scale:?}, a height");
    }
}

fn resize(rt: &mut Runtime<St>, side: f32) {
    rt.update(|s, _| s.items[0].side = side);
    run(rt);
}

/// #647: Coil's `AsyncImage` resolves its size at the first layout of a request and keeps it, also
/// when the element grows or shrinks, while the load waits or after it (oracle
/// `CoilResizeTest.measureResizes`). The window's scale reaches the element as its size in pixels.
#[test]
fn a_layout_size_is_kept_for_the_request_through_twenty_resizes() {
    let rig = Rig::new(4);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: from_layout(), side: 20.0 }]);
    rig.gate.wait_started(1);
    for side in 21..=30 {
        resize(&mut rt, side as f32);
    }
    rig.gate.release();
    loaded(&slot);
    for side in 31..=40 {
        resize(&mut rt, side as f32);
    }
    assert_eq!(drawn(&rt), ["image"]);
    assert_eq!(fetches(&rig), 1);
    assert_eq!(shows(&slot), 1, "one size, no spares");
    assert!(matches!(slot.state_for(Size::new(20, 20)), Some(ImageState::Success { .. })));
}

/// A request with no data shows its fallback at once, also while every worker is busy, as in Coil
/// (oracle `CoilNullDataTest`): it needs no worker (#770). Its one event is the error.
#[test]
fn no_data_fails_at_once_while_every_worker_is_busy() {
    let rig = Rig::new(2);
    let reg = waker(&rig.loader);
    let item = |slot: &ImageSlot, request| Item { presentation: slot.presentation(&reg), request, side: 20.0 };
    let (a, b, none) = (ImageSlot::new(), ImageSlot::new(), ImageSlot::new());
    let mut rt = window(&rig, 1.0, vec![item(&a, from_layout()), item(&b, ImageRequest::new("https://example.com/other.png"))]);
    rig.gate.wait_started(2);
    // Every worker is busy before the request with no data arrives.
    let events: Arc<Recorder> = Arc::default();
    let late = item(&none, ImageRequest::null().listener(Arc::new(RequestEvents(events.clone()))));
    rt.update(|s, _| s.items.push(late));
    run(&mut rt);
    let state = none.state();
    rig.gate.release();
    assert!(matches!(state, ImageState::Error { error: LoadError::NullData }), "{state:?}");
    none.request_handle().unwrap().wait();
    assert_eq!(events.take(), ["request.onError"]);
}

/// #647: an element of no size waits for one, without a request (oracle `measureZero`).
#[test]
fn an_element_of_no_size_waits_without_a_request() {
    let rig = Rig::new(4);
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: from_layout(), side: 0.0 }]);
    std::thread::sleep(std::time::Duration::from_millis(50));
    assert_eq!((fetches(&rig), shows(&slot)), (0, 0));
    resize(&mut rt, 30.0);
    rig.gate.wait_started(1);
    assert!(slot.state_for(Size::new(30, 30)).is_some());
    rig.gate.release();
}

/// #647: another request loads at the element's size now; an equal one loads nothing (oracle
/// `measureRequestChanges`). `restart` loads again at the size now, too.
#[test]
fn a_new_request_or_a_restart_loads_at_the_size_of_now() {
    let rig = Rig::new(4);
    rig.gate.release();
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: from_layout(), side: 20.0 }]);
    loaded(&slot);
    resize(&mut rt, 40.0);
    rt.update(|s, _| s.items[0].request = from_layout());
    run(&mut rt);
    assert_eq!(fetches(&rig), 1, "an equal request");

    rt.update(|s, _| s.items[0].request = ImageRequest::new("https://example.com/b.png").size(SizeSpec::FromLayout(Size::ORIGINAL)));
    run(&mut rt);
    eventually("the new request", || matches!(slot.state_for(Size::new(40, 40)), Some(ImageState::Success { .. })));
    assert_eq!((fetches(&rig), shows(&slot)), (2, 1));

    // The memory cache holds the whole image, which serves any size, as in Coil: a restart fetches
    // nothing, but it loads at the size of now.
    resize(&mut rt, 50.0);
    assert_eq!(shows(&slot), 1, "a resize loads nothing");
    assert!(slot.restart());
    run(&mut rt);
    eventually("the restart", || matches!(slot.state_for(Size::new(50, 50)), Some(ImageState::Success { .. })));
    assert_eq!(shows(&slot), 1);
    assert!(slot.state_for(Size::new(40, 40)).is_none(), "the old size went");
}

/// #742 review: a request of a fixed size between two sized by layout, with a resize in between:
/// the second loads at the size of now, as in Coil (oracle `aLayoutSizeAfterAFixedOneIsTheSizeOfNow`).
#[test]
fn a_layout_size_after_a_fixed_one_is_the_size_of_now() {
    let rig = Rig::new(4);
    rig.gate.release();
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: from_layout(), side: 20.0 }]);
    loaded(&slot);
    rt.update(|s, _| s.items[0].request = ImageRequest::new("https://example.com/b.png").size(SizeSpec::Fixed(Size::new(7, 7))));
    run(&mut rt);
    eventually("the fixed size", || matches!(slot.state_for(Size::new(7, 7)), Some(ImageState::Success { .. })));
    resize(&mut rt, 40.0);
    rt.update(|s, _| s.items[0].request = from_layout());
    run(&mut rt);
    eventually("the size of now", || matches!(slot.state_for(Size::new(40, 40)), Some(ImageState::Success { .. })));
    assert!(slot.state_for(Size::new(20, 20)).is_none(), "not the size before the fixed one");
}

/// #742 review: a restart that only layout-sized presentations show reports Loading at once and
/// wakes the window, whose next frame loads at the size of now. Coil's restart reports Loading at
/// once too (oracle `aRestartLoadsAtTheSizeOfNow`).
#[test]
fn a_restart_of_layout_sizes_reports_loading_and_wakes_the_window() {
    let rig = Rig::new(4);
    rig.gate.release();
    let slot = ImageSlot::new();
    let wakes = Arc::new(AtomicUsize::new(0));
    let counted = wakes.clone();
    let reg = rig.loader.register_waker(Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
    }));
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: from_layout(), side: 20.0 }]);
    loaded(&slot);
    wakes.store(0, Ordering::SeqCst);
    assert!(slot.restart());
    assert!(matches!(slot.state(), ImageState::Loading { .. }), "{:?}", slot.state());
    assert!(wakes.load(Ordering::SeqCst) > 0, "a frame comes");
    run(&mut rt);
    eventually("the restart", || matches!(slot.state(), ImageState::Success { .. }));
}

/// #742 review: a new request while the element has no size waits for one, as Coil does (oracle
/// `aNewRequestWaitsWhileTheElementHasNoSize`), and does not load at the size it had before.
#[test]
fn a_new_request_while_the_element_has_no_size_waits_for_one() {
    let rig = Rig::new(4);
    rig.gate.release();
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: from_layout(), side: 20.0 }]);
    loaded(&slot);
    resize(&mut rt, 0.0);
    rt.update(|s, _| s.items[0].request = ImageRequest::new("https://example.com/b.png").size(SizeSpec::FromLayout(Size::ORIGINAL)));
    run(&mut rt);
    std::thread::sleep(std::time::Duration::from_millis(30));
    assert_eq!((fetches(&rig), shows(&slot)), (1, 0), "no load at the old 20 by 20");
    resize(&mut rt, 30.0);
    eventually("the new size", || matches!(slot.state_for(Size::new(30, 30)), Some(ImageState::Success { .. })));
    assert_eq!((fetches(&rig), shows(&slot)), (2, 1));
}

/// #742 review: a new request and a resize in the same update keep the size of before, as Coil
/// does (oracle `aRequestAndAResizeTogetherKeepTheOldSize`): the view runs before layout.
#[test]
fn a_new_request_and_a_resize_together_keep_the_old_size() {
    let rig = Rig::new(4);
    rig.gate.release();
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: from_layout(), side: 20.0 }]);
    loaded(&slot);
    rt.update(|s, _| {
        s.items[0].request = ImageRequest::new("https://example.com/b.png").size(SizeSpec::FromLayout(Size::ORIGINAL));
        s.items[0].side = 40.0;
    });
    run(&mut rt);
    eventually("the new request", || matches!(slot.state_for(Size::new(20, 20)), Some(ImageState::Success { .. })));
    assert!(slot.state_for(Size::new(40, 40)).is_none());
}

/// #647: a new window scale is a new size in pixels, which loads nothing (oracle
/// `aDensityChangeLoadsNothing`).
#[test]
fn a_new_window_scale_loads_nothing() {
    let rig = Rig::new(4);
    rig.gate.release();
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    let mut rt = window(&rig, 1.0, vec![Item { presentation: slot.presentation(&reg), request: from_layout(), side: 20.0 }]);
    loaded(&slot);
    rt.set_viewport((400.0, 400.0), 2.0);
    run(&mut rt);
    assert_eq!((fetches(&rig), shows(&slot)), (1, 1));
    assert!(matches!(slot.state_for(Size::new(20, 20)), Some(ImageState::Success { .. })));
}

/// #647: an element with a height and no width of its own, in a row that scrolls, loads at the
/// source's own width (oracle `CoilResizeTest.anUnboundedAxisIsUndefined`): the row that scrolls
/// leaves its width unbounded (`LayoutBound::Unbounded`, #743). Before, it waited for a size forever.
#[test]
fn an_element_laid_out_with_no_width_loads_at_the_source_width() {
    let rig = Rig::new(4);
    rig.gate.release();
    let slot = ImageSlot::new();
    let reg = waker(&rig.loader);
    struct Row {
        loader: ImageLoader,
        presentation: ImagePresentation,
    }
    let state = Row { loader: rig.loader.clone(), presentation: slot.presentation(&reg) };
    let mut rt = crate::ruwel::fonts::runtime(
        state,
        |s: &Row, _: &mut Cx<Row>| {
            let image = async_image(&s.loader, &s.presentation, &from_layout()).build().h(40.0);
            view_pass(|| rune::row().w(200.0).scroll_x().child(rune::row().child(image)))
        },
        (400.0, 400.0),
        Env::new(false, 2.0),
    );
    let undefined_by_80 = Size { width: Dimension::Undefined, height: Dimension::Pixels(80) };
    eventually("the load", || {
        rt.frame(1.0 / 60.0);
        matches!(slot.state_for(undefined_by_80), Some(ImageState::Success { .. }))
    });
    assert_eq!((fetches(&rig), shows(&slot)), (1, 1));
}

/// #743: an axis loads as Coil's `ConstraintsSizeResolver` loads it, from how Compose would bound
/// it (Rune's `El::on_layout_bounds`), whatever width the layout gives it. Measured on Coil 3.3.0
/// in `CoilResizeTest.anUnboundedAxisIsUndefined`: an image straight inside a row that scrolls
/// loads at the source's width, though Rune lays it out as wide as the row; a box fixed at 0 × 40
/// waits for a size. An image with no width of its own in a bounded row, which Rune lays out 0
/// wide, loads at the width left in the row.
#[test]
fn an_axis_loads_as_compose_bounds_it() {
    struct Case {
        loader: ImageLoader,
        presentation: ImagePresentation,
        case: usize,
    }
    let undefined_by_80 = Some(Size { width: Dimension::Undefined, height: Dimension::Pixels(80) });
    // 200 pt less the 50 pt before it, at 2x.
    let left_by_80 = Some(Size::new(300, 80));
    for (case, want) in [(0, undefined_by_80), (1, None), (2, left_by_80)] {
        let rig = Rig::new(4);
        rig.gate.release();
        let slot = ImageSlot::new();
        let reg = waker(&rig.loader);
        let state = Case { loader: rig.loader.clone(), presentation: slot.presentation(&reg), case };
        let mut rt = crate::ruwel::fonts::runtime(
            state,
            |s: &Case, _: &mut Cx<Case>| {
                let image = async_image(&s.loader, &s.presentation, &from_layout()).build().h(40.0);
                view_pass(|| match s.case {
                    0 => rune::row().w(200.0).scroll_x().child(image),
                    1 => rune::el().child(image.w(0.0)),
                    // In a root of its own, which fills the window whatever its width.
                    _ => rune::el().child(rune::row().w(200.0).child(rune::el().w(50.0).h(40.0)).child(image)),
                })
            },
            (400.0, 400.0),
            Env::new(false, 2.0),
        );
        match want {
            Some(size) => {
                eventually("the load", || {
                    rt.frame(1.0 / 60.0);
                    matches!(slot.state_for(size), Some(ImageState::Success { .. }))
                });
                assert_eq!((fetches(&rig), shows(&slot)), (1, 1), "case {case}");
            }
            None => {
                for _ in 0..5 {
                    rt.frame(1.0 / 60.0);
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                assert_eq!((fetches(&rig), shows(&slot)), (0, 0), "case {case} waits for a size");
            }
        }
    }
}
