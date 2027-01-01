//! Images that load in a Markdown document (#644), as the Jewel oracle's `MarkdownLoadingFixture.kt`
//! has them: each button shows a document whose images load, fail, change or move. A source is
//! `fixture://<colour>/<width>x<height>/<ms>`: an image of that colour with a dark quarter, which its load gives after that
//! time. One that starts with `fixture://bad` fails. The fixture is timed, and starts without images.
//!
//! The debounce and the loads run on other threads. So the clock's hook waits for each one that is due
//! before the frame is drawn, and a load ends on the fixture's clock. A changed source waits for that clock too, after its
//! debounce: a slow test would else see the image change between two drawings of one state.
use super::Spec;
use rune::{Cx, El, Image, ImageCache, col, row};
use ruwel::image::{ComponentRegistry, DataSource, DefaultImageSourceResolver, FetchResult, Fetcher, FetcherFactory, ImageData, ImageLoader, LoadError, MarkdownImageState, MarkdownImages, Options};
use ruwel::{ButtonKind, HasIx, HasScrolls, Ix, MarkdownDocument, MarkdownImage, Scrolls, Theme, button, markdown_with_images, track_window_activation};
use serde_json::{Map, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// An image of a document: its title, its source, and the size that the text gives it.
type Shot = (&'static str, &'static str, Option<(u32, u32)>);

const BLUE: Shot = ("Blue", "fixture://3574F0/64x40/64", None);
const BROKEN: Shot = ("Broken", "fixture://bad/64", None);
const RED: Shot = ("Red", "fixture://E55765/40x30/64", None);
const NEW: Shot = ("New", "fixture://59A869/48x24/320", None);

/// How long the Typed button's document shows before the Last one's takes its place, in ms.
const TYPING: f64 = 96.0;

/// The buttons' names and the documents they show.
const DOCUMENTS: [(&str, &[Shot]); 10] = [
    ("Slow", &[("Slow", "fixture://3574F0/64x40/480", None), ("Reserved", "fixture://E55765/80x40/480", Some((80, 40)))]),
    ("First", &[("Edited", "fixture://59A869/48x24/64", None)]),
    ("Typed", &[("Edited", "fixture://E55765/80x30/64", None)]),
    ("Last", &[("Edited", "fixture://F2B044/96x48/320", None)]),
    ("Broken", &[("Edited", "fixture://bad/64", None)]),
    ("List", &[BLUE, BROKEN, RED]),
    ("Insert", &[NEW, BLUE, BROKEN, RED]),
    ("Sort", &[RED, BROKEN, NEW, BLUE]),
    ("Same", &[("One", "fixture://3574F0/20x20/same/64", None), ("Two", "fixture://3574F0/20x20/same/64", Some((40, 60))), ("Three", "fixture://bad/same/64", None), ("Four", "fixture://bad/same/64", None)]),
    ("Wide", &[("Wide", "fixture://3574F0/1200x60/64", None), BROKEN]),
];

fn source(shots: &[Shot]) -> String {
    let image = |&(title, url, size): &Shot| {
        let size = size.map_or(String::new(), |(w, h)| format!("{{width={w} height={h}}}"));
        format!("![]({url} \"{title}\"){size}")
    };
    format!("Images: {}", shots.iter().map(image).collect::<Vec<_>>().join(" "))
}

/// The fixture's clock, in ms, and the loads that started, with the time of each.
#[derive(Default)]
struct Net {
    clock: f64, started: Vec<(String, f64)>,
    /// When the document changed.
    changed: f64,
}

/// Jewel's `SOURCE_DEBOUNCE`, in ms.
const DEBOUNCE: f64 = 300.0;

#[derive(Clone, Default)]
struct Fetchers(Arc<Mutex<Net>>);
struct Load { net: Fetchers, url: String, options: Options }

impl Fetchers {
    fn lock(&self) -> MutexGuard<'_, Net> { self.0.lock().unwrap_or_else(|e| e.into_inner()) }
    fn count(&self, url: &str) -> usize { self.lock().started.iter().filter(|(u, _)| u == url).count() }
    /// When the first load of `url` ends, if it started.
    fn due(&self, url: &str) -> Option<f64> { self.lock().started.iter().find(|(u, _)| u == url).map(|(_, at)| at + takes(url)) }
}

fn takes(url: &str) -> f64 { url.rsplit('/').next().and_then(|ms| ms.parse().ok()).expect("a source ends with its time") }

impl FetcherFactory for Fetchers {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        Some(Box::new(Load { net: self.clone(), url: url.clone(), options: options.clone() }))
    }
}

impl Fetcher for Load {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        let at = {
            let mut net = self.net.lock();
            // A second image with the same source can ask late, on its own thread. It still ends with the first one.
            let first = net.started.iter().find(|(url, _)| *url == self.url && url.contains("/same/")).map(|(_, at)| *at);
            let at = first.unwrap_or(net.clock);
            net.started.push((self.url.clone(), at));
            at + takes(&self.url)
        };
        while self.net.lock().clock < at {
            if self.options.cancel.is_cancelled() { return Err(LoadError::Cancelled) }
            std::thread::sleep(Duration::from_millis(1));
        }
        let parts: Vec<&str> = self.url.split('/').collect();
        if parts[2] == "bad" { return Err(LoadError::Fetch("the fixture's failing load".into())) }
        Ok(Some(FetchResult::Image { image: picture(parts[2], parts[3]), is_sampled: false, data_source: DataSource::Network }))
    }
}

fn picture(colour: &str, size: &str) -> Image {
    let colour = u32::from_str_radix(colour, 16).expect("a colour").to_be_bytes();
    let (w, h) = size.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).expect("a size");
    // Its top left quarter is dark, so that an image that is stretched or cut shows.
    let dark = |i: u32| i % w < w / 2 && i / w < h / 2;
    let pixels: Vec<u8> = (0..w * h).flat_map(|i| if dark(i) { [0x27, 0x28, 0x2E, 255] } else { [colour[1], colour[2], colour[3], 255] }).collect();
    let image = ImageCache::new(Arc::new(|| {})).rgba(w, h, pixels);
    // Rune prepares a picture of more than 64x64 pixels on another thread. Until then it draws nothing, so the image would change
    // between two drawings of one state.
    image.wait().expect("the picture");
    image
}

pub struct State {
    pub ix: Ix, scrolls: Scrolls,
    net: Fetchers, images: MarkdownImages,
    shots: &'static [Shot], document: MarkdownDocument,
    /// The document that comes next, and when.
    next: Option<(f64, &'static [Shot])>,
    /// Whether the images are neither loaded nor failed, as an extension can say.
    dropped: bool,
    dark: bool,
    /// What the images showed when the last tick or press ended.
    drawn: Vec<String>,
}

impl Default for State {
    fn default() -> Self {
        let net = Fetchers::default();
        let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(net.clone())).build();
        let mut images = MarkdownImages::new(&loader, DefaultImageSourceResolver::default());
        // It ends with the fixture, whose clock stops.
        let clock = Arc::downgrade(&net.0);
        images.hold_changes(move || {
            while clock.upgrade().is_some_and(|net| { let net = Fetchers(net); let net = net.lock(); net.clock < net.changed + DEBOUNCE }) {
                std::thread::sleep(Duration::from_millis(1));
            }
        });
        State { ix: Ix::default(), scrolls: Scrolls::default(), net, images, shots: &[], document: MarkdownDocument::parse("No images."), next: None, dropped: false, dark: false, drawn: Vec::new() }
    }
}
impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for State { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

fn wait(what: &str, done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl State {
    fn show(&mut self, shots: &'static [Shot]) {
        (self.shots, self.document) = (shots, MarkdownDocument::parse(&source(shots)));
        {
            let mut net = self.net.lock();
            net.changed = net.clock;
        }
        self.images.set(self.document.image_sources());
        for (n, (_, url, _)) in shots.iter().enumerate() {
            // A changed source loads later, when the clock has moved.
            if matches!(self.images.state(n), MarkdownImageState::Loading) && !self.images.is_held(n) { wait(url, || self.net.count(url) > 0) }
        }
        self.drawn = self.states();
    }

    fn retry(&mut self) {
        let failed: Vec<(&str, usize)> = self.shots.iter().enumerate().filter(|(n, _)| self.is(*n, "failed")).map(|(_, (_, url, _))| (*url, self.net.count(url))).collect();
        self.images.retry();
        for (url, before) in failed { wait(url, || self.net.count(url) > before) }
    }

    /// What image `n` shows: its size in pixels, or a word.
    fn state(&self, n: usize) -> String {
        let (title, url, size) = self.shots[n];
        if self.dropped { return "none".into() }
        match self.images.state(n) {
            MarkdownImageState::Loading => "loading".into(),
            MarkdownImageState::Failed => "failed".into(),
            MarkdownImageState::Loaded(_) => {
                let image = MarkdownImage { number: n, url, alt: "", title: Some(title), width: size.map(|s| s.0), height: size.map(|s| s.1) };
                // The next source can fail since the line above, on its own thread.
                self.images.content(image, 1.0).map_or("failed".into(), |content| format!("{}x{}", content.size.0, content.size.1))
            }
        }
    }

    fn states(&self) -> Vec<String> { (0..self.shots.len()).map(|n| self.state(n)).collect() }

    fn is(&self, n: usize, state: &str) -> bool { self.state(n) == state }

    /// What image `n` shows once its source has loaded.
    fn last(&self, n: usize) -> String {
        let (_, url, size) = self.shots[n];
        let parts: Vec<&str> = url.split('/').collect();
        if parts[2] == "bad" { "failed".into() } else { size.map_or(parts[3].into(), |(w, h)| format!("{w}x{h}")) }
    }

    /// The images that don't show their source yet, by number.
    fn pending(&self) -> Vec<usize> { if self.dropped { Vec::new() } else { (0..self.shots.len()).filter(|&n| !self.is(n, &self.last(n))).collect() } }
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let (t, scale) = (if s.dark { Theme::dark() } else { Theme::light() }, cx.env().scale);
    let show = DOCUMENTS.iter().map(|&(name, shots)| button(s, &t, format!("ml_{}", name.to_lowercase()), name, ButtonKind::Outlined, true, move |s: &mut State| {
        s.show(shots);
        s.next = (name == "Typed").then(|| (s.net.lock().changed + TYPING, DOCUMENTS[3].1));
    }));
    let retry = button(s, &t, "ml_retry", "Retry", ButtonKind::Outlined, true, State::retry);
    let drop = button(s, &t, "ml_drop", "Drop", ButtonKind::Outlined, true, |s: &mut State| s.dropped = true);
    let dark = button(s, &t, "ml_dark", "Dark", ButtonKind::Outlined, true, |s: &mut State| s.dark = true);
    let mut buttons: Vec<El> = show.chain([retry, drop, dark]).collect();
    let mut second = buttons.split_off(6);
    let third = second.split_off(6);
    let images = |image: MarkdownImage| if s.dropped { None } else { s.images.content(image, scale) };
    let bar = t.scrollbar.system_style(cx);
    track_window_activation::<State>(col().w_full().h_full()).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true)
        .fill(t.global_colors.panel_background).padding(12.0).gap(12.0).items_start()
        .child(row().gap(8.0).children(buttons)).child(row().gap(8.0).children(second)).child(row().gap(8.0).children(third))
        .child(markdown_with_images(s, cx, &t, "ml_doc", &s.document, 496.0, true, &bar, |_, _| {}, &images))
}

impl Spec for State {
    const NAME: &'static str = "markdown_loading";
    const SIZE: (f32, f32) = (520.0, 200.0);
    const SCENES: &'static [(&'static str, fn(&mut Self))] = &[("normal", |_| {})];
    const TIMED: bool = true;
    fn view(s: &Self, cx: &mut Cx<Self>) -> El { view(s, cx) }
    fn tick(&mut self, clock_ms: f64) -> bool {
        self.net.lock().clock = clock_ms;
        if let Some((_, shots)) = self.next.take_if(|next| next.0 <= clock_ms) {
            self.show(shots);
            return true;
        }
        for n in self.pending() {
            let (_, url, _) = self.shots[n];
            let settled = clock_ms >= self.net.lock().changed + DEBOUNCE;
            if self.net.due(url).is_none() && settled { wait(url, || self.net.count(url) > 0) }
            if self.net.due(url).is_some_and(|at| at <= clock_ms) { wait(url, || self.is(n, &self.last(n))) }
        }
        // Not what they showed when this tick began: a load can end on its thread as soon as the clock moves.
        let now = self.states();
        let changed = now != self.drawn;
        self.drawn = now;
        changed
    }
    fn next_tick_ms(&self) -> Option<f64> { (self.next.is_some() || !self.pending().is_empty()).then(|| self.net.lock().clock + 16.0) }
    fn observe(&self, into: &mut Map<String, Value>) {
        let states: Map<String, Value> = self.shots.iter().enumerate().map(|(n, (title, ..))| (title.to_string(), self.state(n).into())).collect();
        into.insert("images".into(), states.into());
        // Jewel loads equal sources once for each image, and Ruwel once for all of them.
        let mut loads: Vec<String> = self.net.lock().started.iter().map(|(url, _)| url.clone()).filter(|url| !url.contains("/same/")).collect();
        loads.sort();
        into.insert("loads".into(), loads.into());
    }
}

/// The debounce ends in real time, and a slow test can take longer than that for one step.
#[test]
fn a_changed_source_waits_for_the_fixtures_clock() {
    let mut s = State::default();
    s.show(DOCUMENTS[4].1);
    s.tick(64.0);
    assert_eq!(s.state(0), "failed");
    s.show(DOCUMENTS[3].1);
    std::thread::sleep(Duration::from_millis(500));
    assert_eq!((s.state(0).as_str(), s.net.lock().started.len()), ("failed", 1), "the clock has not moved");
    s.tick(368.0);
    assert_eq!(s.state(0), "loading");
    s.tick(688.0);
    assert_eq!(s.state(0), "96x48");
}

#[test]
fn a_source_can_change_while_the_image_loads() {
    let mut s = State::default();
    s.show(DOCUMENTS[1].1);
    s.tick(32.0);
    assert_eq!(s.state(0), "loading");
    s.show(DOCUMENTS[3].1);
    assert_eq!(s.net.lock().started.len(), 1, "the new source waits");
    s.tick(332.0);
    s.tick(652.0);
    assert_eq!(s.state(0), "96x48");
}

/// The load runs on its own thread, so it can end before the tick that moved the clock looks at the images.
#[test]
fn a_load_that_ends_early_in_a_tick_is_drawn() {
    let mut s = State::default();
    s.show(DOCUMENTS[8].1);
    assert!(!s.tick(48.0), "nothing has loaded");
    s.net.lock().clock = 64.0;
    wait("the images", || s.pending().is_empty());
    assert!(s.tick(64.0), "the images are new");
    assert!(!s.tick(80.0), "nothing changed");
}

#[test]
fn a_loaded_picture_can_be_drawn_at_once() {
    for _ in 0..20 { assert!(picture("3574F0", "1200x60").is_ready()) }
}
