//! Behaviour tests for [`MarkdownImages`] (#644), after Jewel's `Coil3ImageRendererExtensionImplTest.kt`.
//! A source is a name that the test opens to let its load end; one that starts with `bad` then fails.
use super::dispatch::eventually;
use super::*;
use crate::ruwel::{HasIx, HasScrolls, Ix, MarkdownDocument, Scrolls, Theme, markdown_with_images};
use rune::{Cx, Env, Image, ImageCache, Runtime, col};
use std::collections::HashSet;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
struct Net(Arc<Mutex<(HashSet<String>, Vec<String>)>>);

impl Net {
    /// Lets the loads of `name` end, those that run and later ones.
    fn open(&self, name: &str) { self.0.lock().unwrap().0.insert(name.into()); }
    fn close(&self, name: &str) { self.0.lock().unwrap().0.remove(name); }
    /// The sources that loads started for, in order.
    fn loads(&self) -> Vec<String> { self.0.lock().unwrap().1.clone() }
}

struct Load(Net, String, CancelToken);

impl FetcherFactory for Net {
    fn create(&self, data: &ImageData, options: &Options, _: &ImageLoader) -> Option<Box<dyn Fetcher>> {
        let ImageData::Url(url) = data else { return None };
        Some(Box::new(Load(self.clone(), url.clone(), options.cancel.clone())))
    }
}

impl Fetcher for Load {
    fn fetch(&mut self) -> Result<Option<FetchResult>, LoadError> {
        self.0.0.lock().unwrap().1.push(self.1.clone());
        while !self.0.0.lock().unwrap().0.contains(&self.1) {
            if self.2.is_cancelled() { return Err(LoadError::Cancelled) }
            std::thread::sleep(Duration::from_millis(1));
        }
        if self.1.starts_with("bad") { return Err(LoadError::Fetch("not found".into())) }
        Ok(Some(FetchResult::Image { image: named(&self.1), is_sampled: false, data_source: DataSource::Network }))
    }
}

/// An image as wide as `name` is long, so that a test can tell whose image it sees.
fn named(name: &str) -> Image { ImageCache::new(Arc::new(|| {})).rgba(name.len() as u32, 1, vec![255; name.len() * 4]) }

struct Urls;
impl ImageSourceResolver for Urls {
    fn resolve(&self, raw: &str) -> Option<ImageData> { (raw != "nowhere").then(|| ImageData::Url(raw.into())) }
}

fn images(net: &Net) -> MarkdownImages {
    let loader = ImageLoader::builder().components(ComponentRegistry::new().add_fetcher_factory(net.clone())).no_memory_cache().build();
    MarkdownImages::new(&loader, Urls)
}

/// What the first `n` images show: the length of the name of a loaded image's source, or a word.
fn shown(images: &MarkdownImages, n: usize) -> Vec<String> {
    (0..n).map(|i| match images.state(i) {
        MarkdownImageState::Loading => "loading".into(),
        MarkdownImageState::Loaded(image) => image.size().unwrap()[0].to_string(),
        MarkdownImageState::Failed => "failed".into(),
    }).collect()
}

fn shows(images: &MarkdownImages, want: &[&str]) {
    eventually(&format!("{want:?}"), || shown(images, want.len()) == want);
}

#[test]
fn an_image_is_loading_until_it_loads_or_fails() {
    let net = Net::default();
    let mut images = images(&net);
    images.set(["cat", "bad", "nowhere"]);
    eventually("the loads", || net.loads().len() == 2);
    assert_eq!(shown(&images, 3), ["loading", "loading", "failed"]);
    net.open("cat");
    net.open("bad");
    shows(&images, &["3", "failed", "failed"]);
}

#[test]
fn a_source_that_is_being_typed_loads_once() {
    let net = Net::default();
    let mut images = images(&net);
    net.open("cat");
    images.set(["cat"]);
    shows(&images, &["3"]);
    let typed = Instant::now();
    images.set(["horse"]);
    std::thread::sleep(Duration::from_millis(50));
    let last = Instant::now();
    images.set(["horses"]);
    eventually("the new load", || net.loads().len() == 2);
    assert!(last.elapsed() >= Duration::from_millis(300), "it waits from the last change: {:?}", typed.elapsed());
    assert_eq!(net.loads(), ["cat", "horses"]);
    assert_eq!(shown(&images, 1), ["3"], "the old image stays while the new one loads");
    net.open("horses");
    shows(&images, &["6"]);
}

#[test]
fn a_source_that_changes_back_loads_nothing() {
    let net = Net::default();
    let mut images = images(&net);
    net.open("cat");
    images.set(["cat"]);
    shows(&images, &["3"]);
    images.set(["horse"]);
    images.set(["cat"]);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(net.loads(), ["cat"]);
    assert_eq!(shown(&images, 1), ["3"]);
}

#[test]
fn a_failure_drops_the_old_image() {
    let net = Net::default();
    let mut images = images(&net);
    net.open("cat");
    net.open("bad");
    images.set(["cat"]);
    shows(&images, &["3"]);
    images.set(["bad"]);
    shows(&images, &["failed"]);
    images.set(["horse"]);
    eventually("the new load", || net.loads().len() == 3);
    assert_eq!(shown(&images, 1), ["loading"], "not the image from before the failure");
}

#[test]
fn a_failed_image_stays_failed_while_it_loads_again() {
    let net = Net::default();
    let mut images = images(&net);
    net.open("cat");
    net.open("bad");
    images.set(["cat", "bad"]);
    shows(&images, &["3", "failed"]);
    net.close("bad");
    images.retry();
    eventually("the second load", || net.loads().len() == 3);
    assert_eq!(net.loads().last().unwrap(), "bad", "the image that loaded does not load again");
    assert_eq!(shown(&images, 2), ["3", "failed"], "no loading indicator");
    net.open("bad");
    shows(&images, &["3", "failed"]);
}

/// Jewel keeps the state by the place in the document, and shows for a moment the image or the failure
/// that was there before (JEWEL-1364).
#[test]
fn an_image_keeps_its_state_where_an_edit_moves_it() {
    let net = Net::default();
    let mut images = images(&net);
    for name in ["cat", "bad", "horse"] { net.open(name) }
    images.set(["cat", "bad", "horse"]);
    shows(&images, &["3", "failed", "5"]);
    images.set(["new", "cat", "bad", "horse"]);
    assert_eq!(shown(&images, 4), ["loading", "3", "failed", "5"], "inserted");
    eventually("the load of the new one", || net.loads().iter().any(|l| l == "new"));
    images.set(["horse", "bad", "new", "cat"]);
    assert_eq!(shown(&images, 4), ["5", "failed", "loading", "3"], "moved");
    images.set(["bad", "cat"]);
    assert_eq!(shown(&images, 2), ["failed", "3"], "removed");
    assert_eq!(net.loads().len(), 4, "a move loads nothing");
}

/// The edited image is the one between the same neighbours, although another came in before it.
#[test]
fn an_edited_image_keeps_its_old_one_next_to_an_insertion() {
    let net = Net::default();
    let mut images = images(&net);
    for name in ["cat", "horse", "elephant"] { net.open(name) }
    images.set(["cat", "horse", "elephant"]);
    shows(&images, &["3", "5", "8"]);
    images.set(["new", "cat", "horses", "elephant"]);
    assert_eq!(shown(&images, 4), ["loading", "3", "5", "8"]);
}

#[test]
fn equal_sources_load_for_each_occurrence() {
    let net = Net::default();
    let mut images = images(&net);
    images.set(["cat", "bad", "cat", "bad"]);
    net.open("cat");
    net.open("bad");
    shows(&images, &["3", "failed", "3", "failed"]);
}

struct Page { ix: Ix, scrolls: Scrolls, doc: MarkdownDocument, images: MarkdownImages }
impl HasIx for Page {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}
impl HasScrolls for Page { fn scrolls(&self) -> &Scrolls { &self.scrolls } }

/// A window at `scale` that shows `source`.
fn window(net: &Net, source: &str, scale: f32) -> Runtime<Page> {
    let mut page = Page { ix: Ix::default(), scrolls: Scrolls::default(), doc: MarkdownDocument::default(), images: images(net) };
    page.show(source);
    let view = |s: &Page, cx: &mut Cx<Page>| {
        let (t, scale) = (Theme::light(), cx.env().scale);
        let bar = t.scrollbar.system_style(cx);
        col().items_start().child(markdown_with_images(s, cx, &t, "doc", &s.doc, 296.0, true, &bar, |_, _| {}, &|image| s.images.content(image, scale)))
    };
    let mut rt = crate::ruwel::fonts::runtime(page, view, (320.0, 400.0), Env::new(false, scale));
    settle(&mut rt);
    rt
}

impl Page {
    fn show(&mut self, source: &str) {
        self.doc = MarkdownDocument::parse(source);
        self.images.set(self.doc.image_sources());
    }
}

fn settle(rt: &mut Runtime<Page>) {
    rt.update(|_, _| {});
    for _ in 0..3 { rt.frame(0.0); }
}

/// The images of the first block, by name, and their sizes in device pixels.
fn drawn(rt: &Runtime<Page>, scale: f32) -> Vec<(String, f32, f32)> {
    rt.elements().iter().filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("doc_0.image_")))
        .map(|e| (e.label.clone().unwrap_or_default(), e.rect[2] * scale, e.rect[3] * scale)).collect()
}

/// The sizes that the text gives are pixels, and so is the size of the image that loads. Until then a
/// side that isn't given has 1 point. Jewel's `computePlaceholder`.
#[test]
fn images_have_jewels_names_and_sizes_as_they_load() {
    let net = Net::default();
    let sizes = "![](horses \"Own\") ![](horses \"Both\"){width=40 height=30} ![](horses \"Wide\"){width=240} ![](horses \"High\"){height=4} ![Alt](horses){width=20}\n\nAfter them";
    for scale in [1.0, 2.0] {
        net.close("horses");
        let mut rt = window(&net, sizes, scale);
        let loading = "Image loading indicator";
        let want = [(loading, scale, scale), ("Both", 40.0, 30.0), ("Wide", 240.0, scale), ("High", scale, 4.0), (loading, 20.0, scale)];
        assert_eq!(drawn(&rt, scale), want.map(|(name, w, h)| (name.to_owned(), w, h)), "loading at {scale}x");
        let rect = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
        let gap = rect("doc_1")[1] - rect("doc_0")[1] - rect("doc_0")[3];
        net.open("horses");
        eventually("the images", || (0..5).all(|n| matches!(rt.state.images.state(n), MarkdownImageState::Loaded(_))));
        settle(&mut rt);
        let want = [("Own", 6.0, 1.0), ("Both", 40.0, 30.0), ("Wide", 240.0, 40.0), ("High", 24.0, 4.0), ("Alt", 20.0, 3.0)];
        assert_eq!(drawn(&rt, scale), want.map(|(name, w, h)| (name.to_owned(), w, h)), "loaded at {scale}x");
        let rect = |key: &str| rt.elements().iter().find(|e| e.key.as_deref() == Some(key)).unwrap().rect;
        assert_eq!(rect("doc_1")[1], rect("doc_0")[1] + rect("doc_0")[3] + gap, "the text after them moves at once");
    }
}

#[test]
fn an_edited_document_draws_each_image_as_itself() {
    let net = Net::default();
    net.open("cat");
    net.open("horses");
    let mut rt = window(&net, "![](cat \"Cat\") ![](horses \"Horses\")", 1.0);
    eventually("the images", || (0..2).all(|n| matches!(rt.state.images.state(n), MarkdownImageState::Loaded(_))));
    rt.state.show("![](new \"New\") ![](horses \"Horses\") ![](cat \"Cat\")");
    settle(&mut rt);
    let want = [("Image loading indicator", 1.0, 1.0), ("Horses", 6.0, 1.0), ("Cat", 3.0, 1.0)];
    assert_eq!(drawn(&rt, 1.0), want.map(|(name, w, h)| (name.to_owned(), w, h)));
    // One that fails is a link.
    net.open("bad");
    rt.state.show("![](bad \"Bad\")");
    eventually("the failure", || matches!(rt.state.images.state(0), MarkdownImageState::Failed));
    settle(&mut rt);
    assert_eq!(drawn(&rt, 1.0).into_iter().map(|image| image.0).collect::<Vec<_>>(), ["\u{1F5BC}\u{A0}bad"]);
}

/// An app's poll hook runs the view when the revision goes up, so each change has to move it, also a
/// change that ends with a new slot or with fewer images.
#[test]
fn the_revision_goes_up_with_each_change() {
    let net = Net::default();
    let mut images = images(&net);
    let mut last = 0;
    let mut up = |images: &MarkdownImages, what: &str| {
        eventually(what, || images.revision() > last);
        std::thread::sleep(Duration::from_millis(20));
        last = images.revision();
    };
    images.set(["cat", "bad"]);
    eventually("the loads", || net.loads().len() == 2);
    up(&images, "loading");
    net.open("cat");
    shows(&images, &["3", "loading"]);
    up(&images, "loaded");
    net.open("bad");
    shows(&images, &["3", "failed"]);
    up(&images, "failed");
    net.open("horse");
    images.set(["horse", "bad"]);
    shows(&images, &["5", "failed"]);
    up(&images, "a new source");
    images.set(["bad"]);
    up(&images, "an image that went");
    assert_eq!(images.revision(), last, "nothing moves it by itself");
}
