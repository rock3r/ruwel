//! IntelliJ Platform icons, read from the official icons JAR. An icon is named by its new-UI path,
//! such as `expui/general/settings.svg`, or by a typed key from [`AllIconsKeys`]. An app adds its
//! own icons with [`Icons::with_app_sources`], and its own formats and layers through
//! `icons::extend`. Which file a request reads follows IntelliJ's own resolution
//! (`ImageDescriptor.kt` in `platform/util/ui`, at the revision of the pinned icons JAR): the
//! `_dark` sibling in the dark theme, `@2x` files on HiDPI displays, size variants such as
//! `settings@20x20.svg` when a size is asked for explicitly, and the light file when a dark one
//! is missing. [`Icons::icon_patched`] rewrites an SVG's attributes first ([`SvgPatcher`]), and
//! [`Icons::icon_themed`] applies a theme's icon data ([`IconHints`]). A stroked icon (`stroke`
//! in [`IconLayout`]) reads its `_stroke` variant and is drawn as an outline (`icons::stroke`). docs/ICONS_ARCHITECTURE.md describes how the pieces fit together.
//!
//! Jewel's standalone renderer resolves only `_dark` and stroke files, and fails when a `_dark`
//! file is missing, so it is not the reference for this part.
use rune::{El, Image, ImageCache, Waker, el};
use std::{cell::RefCell, collections::{HashMap, HashSet}, rc::Rc, sync::Arc};

mod embedded { include!("../../embedded/icons.rs"); }
pub mod analytic;
pub mod animation;
pub mod deferred;
pub mod extend;
pub mod keys;
pub mod layers;
pub mod layout;
pub mod paint;
pub mod patch;
pub mod sources;
pub mod stroke;
pub mod theme_data;
pub use animation::{AnimationFrame, FADE_REFRESH_MS};
pub use deferred::DeferredIcon;
pub use extend::{Custom, CustomLayer, DrawMode, IconLoader, LayerCanvas};
pub use keys::{AllIconsKeys, IconKey};
pub use sources::Bundle;
#[cfg(not(target_arch = "wasm32"))]
pub use sources::Folder;
pub use layers::{Composed, Direction, Drawn, IconLayer, Ink, Shape};
pub use layout::{Horizontal, IconAlign, IconLayout, IconScale, IconUnit, Placed, SizeVariantPolicy, Vertical};
pub use paint::{BlendMode, Tint};
pub use patch::SvgPatcher;
pub use theme_data::{IconHints, ThemeIconData};

/// Where icon bytes come from.
pub trait IconSource { fn bytes(&self, path: &str) -> Option<Arc<[u8]>>; }

/// The icons listed in `icons.txt` and their variant files, from the official JAR, and those listed in
/// `jewel-icons.txt` (`embedded/icons`). Works on web.
pub struct Embedded;
impl IconSource for Embedded {
    fn bytes(&self, path: &str) -> Option<Arc<[u8]>> {
        embedded::EMBEDDED.iter().find(|(p, _)| *p == path).map(|(_, b)| Arc::from(*b))
    }
}

/// Any icon, read on demand from an IntelliJ Platform icons JAR on disk (native only).
#[cfg(not(target_arch = "wasm32"))]
pub struct Jar(std::sync::Mutex<zip::ZipArchive<std::fs::File>>);
#[cfg(not(target_arch = "wasm32"))]
impl Jar {
    pub fn open(path: impl AsRef<std::path::Path>) -> std::io::Result<Jar> {
        let archive = zip::ZipArchive::new(std::fs::File::open(path)?).map_err(std::io::Error::other)?;
        Ok(Jar(std::sync::Mutex::new(archive)))
    }
}
#[cfg(not(target_arch = "wasm32"))]
impl IconSource for Jar {
    fn bytes(&self, path: &str) -> Option<Arc<[u8]>> {
        use std::io::Read;
        let mut archive = self.0.lock().ok()?;
        let mut entry = archive.by_name(path).ok()?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).ok()?;
        Some(Arc::from(bytes))
    }
}

/// The JAR that setup.sh fetches.
#[cfg(not(target_arch = "wasm32"))]
pub const JAR_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../vendor/icons/icons-263.7307.200.jar");

/// The JAR to read icons from at run time: `RUWEL_ICONS_JAR` when it is set and not empty, else
/// [`JAR_PATH`]. hot.sh sets it, because Rune's hot reload builds a copy of this crate whose
/// `CARGO_MANIFEST_DIR` has no `../vendor` beside it.
#[cfg(not(target_arch = "wasm32"))]
pub fn jar_path() -> std::path::PathBuf { jar_path_from(std::env::var_os("RUWEL_ICONS_JAR")) }

#[cfg(not(target_arch = "wasm32"))]
fn jar_path_from(var: Option<std::ffi::OsString>) -> std::path::PathBuf {
    var.filter(|v| !v.is_empty()).map_or_else(|| JAR_PATH.into(), Into::into)
}

/// Which size variant (`settings@20x20.svg`) a request tries before the icon's own files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Variant {
    Never,
    /// The one made for the size the icon is drawn at (`icon_sized`).
    ForSize,
    /// The one of this width and height, if the file has that size (a layered icon).
    Exact(u32, u32),
}

impl Variant {
    fn for_size(sized: bool) -> Variant { if sized { Variant::ForSize } else { Variant::Never } }
}

/// The files to try for an icon, most preferred first, as in IntelliJ's
/// `createImageDescriptorTransformListWithSizeSpecialization` and `createImageDescriptorList`.
/// `scale` is device pixels per point; any scale other than 1 prefers `@2x` files. `sized` is the
/// size, in points, of the size variant to try first (`@20x20`); it applies to SVG files only.
pub fn candidates(path: &str, dark: bool, scale: f32, sized: Option<(u32, u32)>) -> Vec<String> {
    candidates_with(path, dark, scale, sized, false)
}

/// The files to try for a stroked icon: its size variant when one was asked for, then its
/// hand-drawn stroke variant (`run_stroke.svg`), then the light files, as `createImageDescriptorList`
/// does with `isStroke`. A stroked icon reads light artwork in every theme.
pub fn stroke_candidates(path: &str, scale: f32, sized: Option<(u32, u32)>) -> Vec<String> {
    candidates_with(path, false, scale, sized, true)
}

fn candidates_with(path: &str, dark: bool, scale: f32, sized: Option<(u32, u32)>, stroke: bool) -> Vec<String> {
    let Some((stem, ext)) = path.rsplit_once('.') else { return vec![path.to_string()] };
    let svg = ext == "svg";
    let retina = scale != 1.0;
    let mut suffixes: Vec<String> = Vec::new();
    if let (true, Some((w, h))) = (svg, sized) {
        if dark { suffixes.push(format!("@{w}x{h}_dark")); }
        suffixes.push(format!("@{w}x{h}"));
    }
    if stroke { suffixes.push(stroke::SUFFIX.to_string()); }
    let variant = |dark: bool| -> &'static [&'static str] {
        match (dark, retina) {
            (true, true) => &["@2x_dark", "_dark@2x", "_dark"],
            (true, false) => &["_dark", "_dark@2x", "@2x_dark"],
            (false, true) => &["@2x", ""],
            (false, false) => &["", "@2x"],
        }
    };
    suffixes.extend(variant(dark).iter().map(|s| s.to_string()));
    // Without a dark file, IntelliJ falls back to the light one.
    if dark { suffixes.extend(variant(false).iter().map(|s| s.to_string())); }
    let mut out: Vec<String> = Vec::new();
    for s in suffixes {
        let p = format!("{stem}{s}.{ext}");
        if !out.contains(&p) { out.push(p); }
    }
    out
}

/// The `width` and `height` of an SVG's root element, in points.
pub fn svg_size(bytes: &[u8]) -> Option<(f32, f32)> {
    let s = std::str::from_utf8(bytes).ok()?;
    let start = s.find("<svg")?;
    let tag = &s[start..start + s[start..].find('>')?];
    let attr = |name: &str| {
        let prefix = format!("{name}=\"");
        tag.split_whitespace().find_map(|t| t.strip_prefix(prefix.as_str()))
            .and_then(|v| v.split('"').next())
            .and_then(|v| v.trim_end_matches("px").parse::<f32>().ok())
    };
    Some((attr("width")?, attr("height")?))
}

/// An icon of [`fixed_icon`]: the SVG's address, the size in device pixels and the colour.
type FixedKey = (usize, u32, [u8; 4]);

thread_local! {
    static FIXED: RefCell<HashMap<FixedKey, Option<rune::Pixels>>> = RefCell::default();
}

/// An SVG of Ruwel's own, `size` points square with every pixel in `tint`, for a component that has no [`Icons`]. It is
/// drawn at once, and kept for the next time.
pub(super) fn fixed_icon(svg: &'static [u8], size: f32, scale: f32, tint: rune::Color) -> El {
    let (px, tint) = ((size * scale).ceil().clamp(1.0, 1024.0) as u32, Tint::color(tint, BlendMode::SrcIn));
    let pixels = FIXED.with_borrow_mut(|icons| icons.entry((svg.as_ptr() as usize, px, tint.color)).or_insert_with(|| {
        let (w, h, mut rgba) = analytic::svg_rgba(svg, px).or_else(|| svg_rgba(svg, px))?;
        paint::paint(&mut rgba, Some(tint), 1.0);
        Some(rune::Pixels::from_rgba(w, h, rgba))
    }).clone());
    let icon = el().size(size, size);
    match pixels { Some(pixels) => icon.role("icon").pixels(&pixels), None => icon }
}

/// An SVG scaled to fit `px` square, as straight-alpha sRGB RGBA8: the same rasterization as Rune's
/// `ImageCache::svg`.
fn svg_rgba(bytes: &[u8], px: u32) -> Option<(u32, u32, Vec<u8>)> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).ok()?;
    let size = tree.size();
    let k = px as f32 / size.width().max(size.height());
    let (w, h) = (((size.width() * k).round() as u32).clamp(1, px), ((size.height() * k).round() as u32).clamp(1, px));
    let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(k, k), &mut pixmap.as_mut());
    Some((w, h, pixmap.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect()))
}

/// A PNG decoded to straight-alpha sRGB RGBA8.
fn png_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = png::Decoder::new(bytes);
    d.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = d.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.as_chunks::<2>().0.iter().flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        _ => return None,
    };
    Some((info.width, info.height, rgba))
}

/// The file an icon request resolved to, and its bytes.
#[derive(Clone, Debug)]
pub struct Resolved { pub path: String, pub bytes: Arc<[u8]> }

type Key = (String, bool, Variant, u32, u32, Option<SvgPatcher>, Option<IconHints>, Option<[u8; 4]>);
/// A laid-out request: path, theme and display scale bits.
type SizeKey = (String, bool, u32);
type FittingKey = (String, bool, bool, u32, (u32, u32));
/// A painted raster: path, theme, size in device pixels, display scale bits, size variant, tint,
/// alpha bits and stroke.
type PaintKey = (String, bool, u32, u32, Variant, Option<Tint>, u32, Option<[u8; 4]>);
/// A raster with the disabled appearance: path, the theme's icon hints (which may read another file
/// and recolour it), size in device pixels, display scale bits and the theme's
/// `DisabledAppearanceValues` (brightness, contrast, alpha).
type DisabledKey = (String, IconHints, u32, u32, [i32; 3]);
/// A raster made with Skia's analytic anti-aliasing: path, the theme's icon hints, size in device
/// pixels and display scale bits.
type AnalyticKey = (String, IconHints, u32, u32);

/// Rasterizes icons through Rune's image cache. Each request (path, theme, size, scale, whether a
/// size variant was asked for, and the patcher) is resolved and rasterized once, then reused; a
/// change of theme, size, scale or patcher is a new request.
///
/// A clone is cheap and draws from the same cache, for content that is built after the view has run, such as a
/// [`super::dialog::dialog_view`]'s.
#[derive(Clone)]
pub struct Icons {
    shared: Rc<Shared>,
    loaders: Vec<Rc<dyn IconLoader>>,
    blocking: bool,
}

/// What the clones of an [`Icons`] have in common.
struct Shared {
    cache: ImageCache,
    sources: Vec<Box<dyn IconSource>>,
    loaded: RefCell<HashMap<Key, Option<Image>>>,
    /// The intrinsic size, in points, of each laid-out request (path, theme, scale), so a redraw
    /// does not read the file again.
    sizes: RefCell<HashMap<SizeKey, (f32, f32)>>,
    /// The size variant each request with [`SizeVariantPolicy::Fitting`] reads, by path, theme,
    /// whether it is stroked, scale and the largest size it may read, so a redraw does not look for
    /// the files again.
    fitting: RefCell<HashMap<FittingKey, Option<(u32, u32)>>>,
    /// Painted rasters: path, theme, size in device pixels, display scale bits (which picks the
    /// file, such as `@2x`), size variant, tint, alpha bits and stroke.
    painted: RefCell<HashMap<PaintKey, Option<Image>>>,
    /// Icons drawn with Jewel's disabled appearance.
    disabled: RefCell<HashMap<DisabledKey, Option<Image>>>,
    /// Icons rasterized with Skia's analytic anti-aliasing (`icons::analytic`).
    analytic: RefCell<HashMap<AnalyticKey, Option<Image>>>,
    /// Icons with shape layers, painted whole on the CPU: the laid-out icon (as text), theme and
    /// display scale bits.
    composited: RefCell<HashMap<(String, bool, u32), Option<Image>>>,
    /// The file each path reads with Jewel's `Selected` hint (`Icons::selected_path`).
    selected: RefCell<HashMap<String, String>>,
    /// The missing icons that a debug build has printed a warning about.
    warned: RefCell<HashSet<String>>,
    /// The icons' clock, in ms: the frame clock `Icons::advance` was last given.
    clock: std::cell::Cell<f64>,
    /// When the earliest animation drawn since the last advance wants its next draw, in ms.
    due: std::cell::Cell<Option<f64>>,
    /// Where each animation is, by its frames (as text).
    animations: RefCell<HashMap<String, animation::Clocked>>,
    /// Runs deferred work, and the work waiting for the next poll on the web.
    resolver: deferred::Resolver,
    pending: RefCell<Vec<DeferredIcon>>,
    waker: Waker,
}

/// What [`Icons::advance`] found: whether the window should draw again now, and how long until
/// the next animation step is due.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tick { pub redraw: bool, pub wake_in: Option<std::time::Duration> }

/// The icons' answers for one draw: each animation's step at the icons' clock, which moves the
/// animation on as the platform's renderer does, and each deferred icon as it is now.
struct Now<'a>(&'a Icons);

impl layers::Live for Now<'_> {
    fn animation(&self, frames: &[AnimationFrame]) -> Option<(usize, Option<f32>)> {
        let icons = self.0;
        let key = format!("{frames:?}");
        let steps = animation::steps(frames);
        let state = icons.shared.animations.borrow().get(&key).copied();
        let (state, shown) = animation::draw(state, &steps, icons.shared.clock.get())?;
        icons.shared.animations.borrow_mut().insert(key, state);
        icons.want_draw_at(shown.due);
        Some((shown.frame, shown.alpha))
    }
}

impl Icons {
    /// Embedded icons first, then (natively) the JAR that setup.sh fetched, if it is there.
    pub fn new(waker: Waker) -> Icons { Icons::with_sources(waker, Icons::platform_sources()) }

    /// The sources [`Icons::new`] reads: the embedded icons, then (natively) the JAR that setup.sh
    /// fetched, if it is there.
    pub fn platform_sources() -> Vec<Box<dyn IconSource>> {
        #[cfg(not(target_arch = "wasm32"))]
        if let Ok(jar) = Jar::open(jar_path()) {
            return vec![Box::new(Embedded), Box::new(jar)];
        }
        vec![Box::new(Embedded)]
    }

    /// The app's own sources (a [`Folder`], a [`Bundle`] or any [`IconSource`]), then the
    /// platform's. The first source with a file wins, so an app file at a platform path replaces
    /// the platform icon.
    pub fn with_app_sources(waker: Waker, app: Vec<Box<dyn IconSource>>) -> Icons {
        Icons::with_sources(waker, app.into_iter().chain(Icons::platform_sources()).collect())
    }

    /// Icons read from `sources`, in order.
    pub fn with_sources(waker: Waker, sources: Vec<Box<dyn IconSource>>) -> Icons {
        let resolver = deferred::Resolver { done: Arc::default(), waker: waker.clone(), in_place: cfg!(target_arch = "wasm32") };
        let shared = Shared {
            cache: ImageCache::new(waker.clone()), sources, loaded: RefCell::new(HashMap::new()),
            sizes: RefCell::new(HashMap::new()), fitting: RefCell::new(HashMap::new()), painted: RefCell::new(HashMap::new()), disabled: RefCell::new(HashMap::new()),
            analytic: RefCell::new(HashMap::new()),
            composited: RefCell::new(HashMap::new()), selected: RefCell::new(HashMap::new()), warned: RefCell::new(HashSet::new()),
            clock: std::cell::Cell::new(0.0), due: std::cell::Cell::new(None),
            animations: RefCell::new(HashMap::new()), resolver, pending: RefCell::new(Vec::new()), waker,
        };
        Icons { shared: Rc::new(shared), loaders: Vec::new(), blocking: false }
    }

    /// Moves the icons' clock to `clock` seconds, the frame clock Rune passes to an app's poll
    /// hook (virtual when headless). The window should draw again when an animation step is due
    /// or a deferred icon became ready; otherwise `wake_in` says when the next step is due.
    pub fn advance(&self, clock: f64) -> Tick {
        // In ms, rounded to whole microseconds, so a wake that lands on its due time is due.
        let now = (clock * 1_000_000.0).round() / 1000.0;
        self.shared.clock.set(now);
        let ready = self.shared.resolver.run_pending(&self.shared.pending);
        match self.shared.due.get() {
            Some(due) if due <= now => { self.shared.due.set(None); Tick { redraw: true, wake_in: None } }
            Some(due) => Tick { redraw: ready, wake_in: Some(std::time::Duration::from_secs_f64((due - now) / 1000.0)) },
            None => Tick { redraw: ready, wake_in: None },
        }
    }

    /// [`Icons::advance`] for an app's poll hook (`AppSpec::poll`): asks Rune to wake the poll when
    /// the next animation step is due, and returns whether the window should draw again.
    pub fn poll(&self, clock: f64, tx: &mut rune::Tx) -> bool {
        let tick = self.advance(clock);
        if let Some(wait) = tick.wake_in { tx.wake_after(wait) }
        tick.redraw
    }

    /// Records that an animation wants a draw at `at` ms. An earlier time than any recorded wakes
    /// the window, so that its next poll can schedule it.
    fn want_draw_at(&self, at: f64) {
        if self.shared.due.get().is_none_or(|d| at < d) {
            self.shared.due.set(Some(at));
            (self.shared.waker)();
        }
    }

    /// Makes every draw wait until its icon is decoded, so a headless frame (a parity fixture,
    /// a test) shows the icon in its first frame. Native only; apps rely on the waker instead.
    pub fn blocking(mut self) -> Icons { self.blocking = true; self }

    /// Adds a loader for a format Ruwel does not decode itself. Loaders are tried in the order they
    /// were added, before the built-in SVG and PNG decoders.
    pub fn with_loader(mut self, loader: impl IconLoader + 'static) -> Icons { self.loaders.push(Rc::new(loader)); self }

    fn loader(&self, path: &str) -> Option<&dyn IconLoader> { self.loaders.iter().find(|l| l.reads(path)).map(|l| &**l) }

    /// A resolved file decoded to straight-alpha RGBA8, `px` device pixels on its longer side for
    /// an SVG: by the first loader that reads it, else as an SVG or a PNG.
    fn decode(&self, r: &Resolved, px: u32) -> Option<(u32, u32, Vec<u8>)> {
        if let Some(l) = self.loader(&r.path) { return l.decode(&r.bytes, px) }
        if r.path.ends_with(".svg") { svg_rgba(&r.bytes, px) } else { png_rgba(&r.bytes) }
    }

    fn read(&self, path: &str) -> Option<Arc<[u8]>> { self.shared.sources.iter().find_map(|s| s.bytes(path)) }

    /// The file a request reads, or None when no candidate exists. With `sized`, an SVG drawn at
    /// a size other than its own first tries the variant made for that size.
    pub fn resolve(&self, path: &str, dark: bool, size: f32, scale: f32, sized: bool) -> Option<Resolved> {
        self.resolve_with(path, dark, size, scale, Variant::for_size(sized), false)
    }

    fn resolve_with(&self, path: &str, dark: bool, size: f32, scale: f32, sized: Variant, stroked: bool) -> Option<Resolved> {
        if let Variant::Exact(w, h) = sized && let Some(r) = self.size_file(path, dark, scale, stroked, (w, h)) { return Some(r) }
        let custom = if sized == Variant::ForSize && path.ends_with(".svg") {
            self.read(path).as_deref().and_then(svg_size).and_then(|(w, h)| {
                let k = size / w;
                (k != 1.0).then_some(((w * k) as u32, (h * k) as u32))
            })
        } else { None };
        let list = if stroked { stroke_candidates(path, scale, custom) } else { candidates(path, dark, scale, custom) };
        self.first_of(&list)
    }

    /// The file of `path` drawn for `w` by `h` points: its stroke version (`run@20x20_stroke.svg`) for
    /// a stroked icon, its dark one in a dark theme, else the plain one, as
    /// `ComposeImageResourceProvider` reads it. There is none without the plain file, and only a file
    /// that really has that size counts. It comes from the source that has the icon, as in `first_of`.
    fn size_file(&self, path: &str, dark: bool, scale: f32, stroked: bool, (w, h): (u32, u32)) -> Option<Resolved> {
        let stem = path.strip_suffix(".svg")?;
        let own = candidates(path, dark, scale, None);
        let plain = format!("{stem}@{w}x{h}.svg");
        let source = self.shared.sources.iter().find(|s| s.bytes(&plain).is_some() || own.iter().any(|p| s.bytes(p).is_some()))?;
        let bytes = source.bytes(&plain)?;
        let suffix = if stroked { stroke::SUFFIX } else if dark { "_dark" } else { "" };
        let version = format!("{stem}@{w}x{h}{suffix}.svg");
        let r = match source.bytes(&version) { Some(bytes) => Resolved { path: version, bytes }, None => Resolved { path: plain, bytes } };
        svg_size(&r.bytes).is_some_and(|(rw, rh)| (rw.round() as u32, rh.round() as u32) == (w, h)).then_some(r)
    }

    /// The first file of `list` that exists.
    fn first_of(&self, list: &[String]) -> Option<Resolved> {
        // Each source is searched for every candidate before the next source is tried, as each
        // class loader resolves a key's files in the platform. So an app's light file comes before
        // the platform's dark one, and an app icon never mixes in platform variants.
        self.shared.sources.iter().find_map(|s| list.iter().find_map(|p| s.bytes(p).map(|bytes| Resolved { path: p.clone(), bytes })))
    }

    /// An element `size` points square showing the icon, scaled to that size. Empty while it
    /// decodes, or if missing.
    pub fn icon(&self, path: &str, dark: bool, size: f32, scale: f32) -> El { self.draw(path, dark, size, scale, false, None) }

    /// [`Icons::icon`] for a key: its new-UI path, as Jewel's `Icon(key)` draws it.
    pub fn icon_key(&self, key: IconKey, dark: bool, size: f32, scale: f32) -> El { self.icon(key.new_ui_path(), dark, size, scale) }

    /// Jewel's `Icon(key, contentDescription, tint = tint)`: the icon `key` at `size` points, each
    /// pixel in `tint` with its own coverage (`ColorFilter.tint`, `BlendMode.SrcIn`, #539). `scale`
    /// is the window's device pixels per point; [`Icons::of`] reads it from the window.
    pub fn icon_key_tinted(&self, key: IconKey, dark: bool, size: f32, scale: f32, tint: rune::Color) -> El {
        self.draw_painted(key.new_ui_path(), dark, size, scale, Variant::Never, &IconLayout::new().tint(paint::Tint::color(tint, paint::BlendMode::SrcIn)))
    }

    /// The icon `key`, built step by step and drawn at the window's scale, as Jewel's
    /// `Icon(key, contentDescription, modifier.size(..), tint = ..)` draws it (#539):
    ///
    /// ```ignore
    /// icons.of(AllIconsKeys::Actions::Refresh).size(24.0).tint(Color::WHITE).view(cx, t)
    /// ```
    pub fn of(&self, key: IconKey) -> KeyIcon<'_> { KeyIcon { icons: self, key, size: 16.0, tint: None, description: None } }

    /// Like [`Icons::icon`], but uses the size variant made for `size` when the JAR has one
    /// (`settings@20x20.svg` for `settings.svg` at 20 points), as IntelliJ's toolbars do.
    pub fn icon_sized(&self, path: &str, dark: bool, size: f32, scale: f32) -> El { self.draw(path, dark, size, scale, true, None) }

    /// Like [`Icons::icon`], with `patcher` applied to the SVG before it is rasterized. Bitmaps
    /// are drawn as they are, as in the platform.
    pub fn icon_patched(&self, path: &str, dark: bool, size: f32, scale: f32, patcher: &SvgPatcher) -> El {
        self.draw(path, dark, size, scale, false, Some(patcher))
    }

    /// An icon drawn with layout modifiers, as Jewel's new-API `Icon` draws one layer: the icon
    /// takes the space its margins and scale give it, and the image sits at its margins (see
    /// `icons::layout`). `icon_scale` is the scale passed to the whole icon. The icon is measured
    /// in device pixels and rounded as the platform rounds, then drawn at `scale`.
    pub fn icon_laid_out(&self, path: &str, dark: bool, layout: &IconLayout, icon_scale: Option<IconScale>, scale: f32) -> El {
        self.icon_layered(&[IconLayer::image(path, *layout)], dark, icon_scale, scale)
    }

    /// An icon made of several layers, as Jewel's new-API `Icon` draws one built with `image`,
    /// `icon`, `box`, `row`, `column`, `spacer`, `shape` and `badge` (see `icons::layers`).
    /// Images that reach past the icon's box are cut at its edge, as the platform paints the icon
    /// in a layer of its size. An icon with a shape is painted whole on the CPU, so that a
    /// cutout can clear the layers under it (see `Icons::composited`).
    pub fn icon_layered(&self, layers: &[IconLayer], dark: bool, icon_scale: Option<IconScale>, scale: f32) -> El {
        let c = layers::compose_live(layers, scale, icon_scale, &|path, own| self.intrinsic(path, own.unwrap_or(dark), scale), &Now(self));
        for icon in &c.pending { self.shared.resolver.start(icon, &self.shared.pending) }
        if c.drawn.iter().any(Drawn::needs_canvas) { return self.composited(&c, dark, scale) }
        let pt = |px: i32| px as f32 / scale;
        let overflows = c.drawn.iter().any(|d| d.rect[0] < 0 || d.rect[1] < 0 || d.rect[0] + d.rect[2] > c.width || d.rect[1] + d.rect[3] > c.height);
        let root = el().size(pt(c.width), pt(c.height));
        let root = if c.drawn.is_empty() { root } else { root.role("icon") };
        let root = if overflows { root.clip_rounded(0.0) } else { root };
        root.children(c.drawn.iter().filter_map(|d| {
            let Ink::Image(path) = &d.ink else { return None };
            let [x, y, w, h] = d.rect;
            let size = pt(w.max(h));
            let dark = d.layout.dark.unwrap_or(dark);
            let sized = self.variant(path, d.rect, &d.layout, dark, scale, d.context);
            let image = if d.layout.painted() { self.draw_painted(path, dark, size, scale, sized, &d.layout) }
                else { self.draw_with(path, dark, size, scale, sized, None, None, d.layout.stroke) };
            Some(image.size(pt(w), pt(h)).absolute(pt(x), pt(y)))
        }))
    }

    /// A laid-out icon painted into one raster the size of the icon, as Jewel paints a layered
    /// icon into a save layer: each image rasterized as [`Icons::draw_painted`] rasterizes it and
    /// drawn into its box, each shape filled with antialiasing after clearing its cutout. The
    /// clear reaches only the layers painted before it, so the window behind shows through.
    fn composited(&self, c: &Composed, dark: bool, scale: f32) -> El {
        let (w, h) = (c.width as f32 / scale, c.height as f32 / scale);
        let paint = || {
            let rgba = self.paint_layers(c, dark, scale)?;
            Some(self.shared.cache.rgba(c.width as u32, c.height as u32, rgba))
        };
        // A fade has a new alpha on every step, so its rasters are not kept.
        let image = if c.drawn.iter().any(|d| d.fade.is_some_and(|f| f != 1.0)) { paint() } else {
            self.shared.composited.borrow_mut().entry((format!("{c:?}"), dark, scale.to_bits())).or_insert_with(paint).clone()
        };
        #[cfg(not(target_arch = "wasm32"))]
        if let (true, Some(i)) = (self.blocking, &image) { let _ = i.wait(); }
        match image { Some(i) => el().size(w, h).role("icon").pixels(i.pixels()), None => el().size(w, h) }
    }

    /// The pixels of [`Icons::composited`], as straight-alpha sRGB RGBA8.
    fn paint_layers(&self, c: &Composed, dark: bool, scale: f32) -> Option<Vec<u8>> {
        let mut pixmap = resvg::tiny_skia::Pixmap::new(c.width.max(0) as u32, c.height.max(0) as u32)?;
        let mut canvas = LayerCanvas { pixmap: &mut pixmap, icons: self, dark, scale, context: 1.0, alpha: 1.0, clip: None };
        for d in &c.drawn {
            // The alpha of a nested icon and a fade multiply each drawing call of the layer.
            canvas.alpha = d.opacity();
            canvas.context = d.context;
            // The cutout first: the layer's own fill does not cut it.
            canvas.set_clip(d.clear_clip);
            match &d.ink {
                Ink::Circle { color, center: [x, y], clear: Some(r), .. } => canvas.draw_circle(*color, *x as f32, *y as f32, *r, DrawMode::Clear),
                Ink::Rect { clear: Some(r), .. } => canvas.draw_rect([0; 4], *r, DrawMode::Clear),
                _ => if let Some(r) = d.clear { canvas.draw_rect([0; 4], r, DrawMode::Clear) },
            }
            canvas.set_clip(d.clip);
            match &d.ink {
                Ink::Image(path) => canvas.draw_image(path, d.rect, &d.layout),
                Ink::Circle { color, center: [x, y], radius, .. } => canvas.draw_circle(*color, *x as f32, *y as f32, *radius, DrawMode::Fill),
                Ink::Rect { color, .. } => canvas.draw_rect(*color, d.rect, DrawMode::Fill),
                Ink::Custom(layer) => layer.0.paint(&mut canvas, d.rect, scale),
            }
        }
        Some(pixmap.pixels().iter().flat_map(|p| { let c = p.demultiply(); [c.red(), c.green(), c.blue(), c.alpha()] }).collect())
    }

    /// Draws the file at `path` into `rect` of `canvas`, rasterized as [`Icons::draw_painted`]
    /// rasterizes it, with the tint, alpha and stroke of `layout`, and its alpha multiplied by
    /// `fade`. Jewel draws the raster into the layer's box with bilinear filtering.
    #[allow(clippy::too_many_arguments)]
    fn draw_into(&self, canvas: &mut resvg::tiny_skia::Pixmap, path: &str, rect: [i32; 4], layout: &IconLayout, dark: bool, scale: f32, context: f32, fade: f32, clip: Option<&resvg::tiny_skia::Mask>) {
        let [_, _, w, h] = rect;
        if w <= 0 || h <= 0 { return }
        let dark = layout.dark.unwrap_or(dark);
        let size = w.max(h) as f32 / scale;
        let px = (size * scale).ceil().clamp(1.0, 1024.0) as u32;
        let Some(r) = self.source(path, dark, size, scale, self.variant(path, rect, layout, dark, scale, context), None, None, layout.stroke) else { return };
        let Some((iw, ih, mut rgba)) = self.decode(&r, px) else { return };
        let alpha = layout.alpha.unwrap_or(1.0) * fade;
        if layout.painted() || fade != 1.0 { paint::paint(&mut rgba, layout.tint, alpha) }
        extend::draw_rgba(canvas, iw, ih, &rgba, rect, 1.0, clip);
    }

    /// An image's own size in points: its SVG size, or 16 for bitmaps and files without one
    /// (`BaseImageIconLayerRenderer`). Cached per path, theme and scale, so a redraw does not read
    /// the file again.
    fn intrinsic(&self, path: &str, dark: bool, scale: f32) -> (f64, f64) {
        let (w, h) = *self.shared.sizes.borrow_mut().entry((path.to_string(), dark, scale.to_bits())).or_insert_with(|| {
            self.resolve(path, dark, 16.0, scale, false).and_then(|r| match self.loader(&r.path) {
                Some(l) => l.size(&r.bytes),
                None => r.path.ends_with(".svg").then(|| svg_size(&r.bytes)).flatten(),
            }).unwrap_or((16.0, 16.0))
        });
        (w as f64, h as f64)
    }

    /// The file a layer of the image `path` drawn into `rect` reads.
    #[cfg(test)]
    fn file(&self, path: &str, rect: [i32; 4], layout: &IconLayout, dark: bool, scale: f32, context: f32) -> Option<Resolved> {
        let dark = layout.dark.unwrap_or(dark);
        let sized = self.variant(path, rect, layout, dark, scale, context);
        self.resolve_with(path, dark, rect[2].max(rect[3]) as f32 / scale, scale, sized, layout.stroke.is_some())
    }

    /// The size variant a layer drawn into `rect` reads, as Jewel's new-API `Icon` picks it with the
    /// layer's policy.
    fn variant(&self, path: &str, rect: [i32; 4], layout: &IconLayout, dark: bool, scale: f32, context: f32) -> Variant {
        let base = self.intrinsic(path, dark, scale);
        let size = match layout.size_variants.unwrap_or_default() {
            SizeVariantPolicy::None => None,
            SizeVariantPolicy::Exact => layers::size_variant(base, rect, scale, context),
            SizeVariantPolicy::Fitting => {
                let sizes = layers::fitting_sizes(base, rect, scale, context);
                let stroked = layout.stroke.is_some();
                sizes.first().copied().and_then(|largest| *self.shared.fitting.borrow_mut().entry((path.to_string(), dark, stroked, scale.to_bits(), largest))
                    .or_insert_with(|| sizes.iter().copied().find(|&size| self.size_file(path, dark, scale, stroked, size).is_some())))
            }
        };
        size.map_or(Variant::Never, |(w, h)| Variant::Exact(w, h))
    }

    /// The icon rasterized, tinted and faded on the CPU (`icons::paint`), then drawn as pixels:
    /// SVGs through resvg at the size Rune's image cache would use, bitmaps decoded as they are.
    fn draw_painted(&self, path: &str, dark: bool, size: f32, scale: f32, sized: Variant, layout: &IconLayout) -> El {
        let px = (size * scale).ceil().clamp(1.0, 1024.0) as u32;
        let alpha = layout.alpha.unwrap_or(1.0);
        let key = (path.to_string(), dark, px, scale.to_bits(), sized, layout.tint, alpha.to_bits(), layout.stroke);
        let image = self.shared.painted.borrow_mut().entry(key).or_insert_with(|| {
            let r = self.source(path, dark, size, scale, sized, None, None, layout.stroke)?;
            let (w, h, mut rgba) = self.decode(&r, px)?;
            paint::paint(&mut rgba, layout.tint, alpha);
            Some(self.shared.cache.rgba(w, h, rgba))
        }).clone();
        #[cfg(not(target_arch = "wasm32"))]
        if let (true, Some(i)) = (self.blocking, &image) { let _ = i.wait(); }
        match image { Some(i) => el().size(size, size).role("icon").pixels(i.pixels()), None => el().size(size, size) }
    }

    /// [`Icons::icon_themed`] as Jewel draws a disabled control's content: rasterized on the CPU,
    /// then grayed by `Modifier.disabledAppearance` with the theme's brightness, contrast and alpha
    /// (`paint::disabled_appearance`).
    pub fn icon_disabled(&self, path: &str, hints: &IconHints, size: f32, scale: f32, values: [i32; 3]) -> El {
        let px = (size * scale).ceil().clamp(1.0, 1024.0) as u32;
        let key = (path.to_string(), hints.clone(), px, scale.to_bits(), values);
        let image = self.shared.disabled.borrow_mut().entry(key).or_insert_with(|| {
            let r = self.source(path, hints.is_dark(), size, scale, Variant::Never, None, Some(hints), None)?;
            let (w, h, mut rgba) = self.decode(&r, px)?;
            paint::disabled_appearance(&mut rgba, values[0], values[1], values[2]);
            Some(self.shared.cache.rgba(w, h, rgba))
        }).clone();
        #[cfg(not(target_arch = "wasm32"))]
        if let (true, Some(i)) = (self.blocking, &image) { let _ = i.wait(); }
        match image { Some(i) => el().size(size, size).role("icon").pixels(i.pixels()), None => el().size(size, size) }
    }

    /// The path to draw for `path` with Jewel's `Selected(true)` hint: its `Selected` variant
    /// (`general/pin.svg` reads `general/pinSelected.svg`) when a source has one, else `path`, as
    /// the platform tries the variant first and falls back to the plain file. The answer is cached.
    pub fn selected_path(&self, path: &str) -> String {
        if let Some(p) = self.shared.selected.borrow().get(path) { return p.clone() }
        let p = path.rsplit_once('.').map(|(stem, ext)| format!("{stem}Selected.{ext}"))
            .filter(|p| self.resolve(p, false, 16.0, 1.0, false).is_some())
            .unwrap_or_else(|| path.to_string());
        self.shared.selected.borrow_mut().insert(path.to_string(), p.clone());
        p
    }

    /// [`Icons::icon_themed`] with Jewel's `Stroke(color)` hint: the icon's `_stroke` variant, or
    /// the icon reduced to an outline, in `stroke` (straight-alpha RGBA). The theme's hints apply
    /// first, as in the platform (see [`Icons::icon_laid_out`] for strokes in a layout).
    pub fn icon_themed_stroked(&self, path: &str, hints: &IconHints, size: f32, scale: f32, stroke: [u8; 4]) -> El {
        self.draw_with(path, hints.is_dark(), size, scale, Variant::Never, None, Some(hints), Some(stroke))
    }

    /// An icon as a theme draws it: `hints` (from the theme's icon data) may read another file
    /// for `path` and recolour it with the theme's palette. The cache keeps one rasterization per
    /// set of hints, so switching the theme patches an icon again.
    pub fn icon_themed(&self, path: &str, hints: &IconHints, size: f32, scale: f32) -> El {
        self.draw_with(path, hints.is_dark(), size, scale, Variant::Never, None, Some(hints), None)
    }

    /// [`Icons::icon_themed`] rasterized as Jewel rasterizes it: on the CPU, with Skia's analytic
    /// anti-aliasing (`icons::analytic`), so that curved edges get Jewel's coverage. An SVG the
    /// port cannot draw, and any other format, is rasterized as `icon_themed` rasterizes it. The
    /// on/off button draws its images this way (#505).
    pub fn icon_themed_analytic(&self, path: &str, hints: &IconHints, size: f32, scale: f32) -> El {
        let px = (size * scale).ceil().clamp(1.0, 1024.0) as u32;
        let key = (path.to_string(), hints.clone(), px, scale.to_bits());
        let image = self.shared.analytic.borrow_mut().entry(key).or_insert_with(|| {
            let r = self.source(path, hints.is_dark(), size, scale, Variant::Never, None, Some(hints), None)?;
            let analytic = (r.path.ends_with(".svg") && self.loader(&r.path).is_none()).then(|| analytic::svg_rgba(&r.bytes, px)).flatten();
            let (w, h, rgba) = match analytic { Some(raster) => raster, None => self.decode(&r, px)? };
            Some(self.shared.cache.rgba(w, h, rgba))
        }).clone();
        #[cfg(not(target_arch = "wasm32"))]
        if let (true, Some(i)) = (self.blocking, &image) { let _ = i.wait(); }
        match image { Some(i) => el().size(size, size).role("icon").pixels(i.pixels()), None => el().size(size, size) }
    }

    /// The paths asked for that no source had, plain or disabled, sorted and without repeats. A debug
    /// build also prints a warning for each. For an
    /// app's tests: draw a window with [`Icons::blocking`] icons, then check that this is empty.
    pub fn missing(&self) -> Vec<String> {
        let mut v: Vec<String> = self.shared.loaded.borrow().iter().filter(|(_, i)| i.is_none()).map(|(k, _)| k.0.clone())
            .chain(self.shared.disabled.borrow().iter().filter(|(_, i)| i.is_none()).map(|(k, _)| k.0.clone())).collect();
        v.sort();
        v.dedup();
        v
    }

    /// How many disabled rasters the cache holds.
    #[cfg(test)]
    pub(crate) fn disabled_rasters(&self) -> usize { self.shared.disabled.borrow().len() }

    /// The stroke colours of the cached rasters drawn with a stroke, with their paths. For tests.
    pub fn stroked(&self) -> Vec<(String, [u8; 4])> {
        self.shared.loaded.borrow().keys().filter_map(|k| Some((k.0.clone(), k.7?))).collect()
    }

    /// The cached rasters: each request's path, scale and pixel size, once decoded.
    #[cfg(test)]
    pub(crate) fn rasters(&self) -> Vec<(String, f32, [u32; 2])> {
        self.shared.loaded.borrow().iter().filter_map(|(k, i)| Some((k.0.clone(), f32::from_bits(k.4), i.as_ref()?.size()?))).collect()
    }

    /// The rasters made with Skia's analytic anti-aliasing: each request's path and pixel size.
    #[cfg(test)]
    pub(crate) fn analytic_rasters(&self) -> Vec<(String, [u32; 2])> {
        self.shared.analytic.borrow().iter().filter_map(|(k, i)| Some((k.0.clone(), i.as_ref()?.size()?))).collect()
    }

    fn draw(&self, path: &str, dark: bool, size: f32, scale: f32, sized: bool, patcher: Option<&SvgPatcher>) -> El {
        self.draw_with(path, dark, size, scale, Variant::for_size(sized), patcher, None, None)
    }

    /// The file a request reads, with its SVG patched: the theme's hints first, then `patcher`,
    /// then the stroke patch, in the platform's order. The theme's palette picks by the path asked
    /// for, as Jewel's hints do. A stroke patch follows the file that was read: a hand-drawn stroke
    /// variant is recoloured, a base file reduced to an outline (`icons::stroke`). An SVG that
    /// cannot be parsed is drawn unpatched rather than not at all.
    #[allow(clippy::too_many_arguments)]
    fn source(&self, path: &str, dark: bool, size: f32, scale: f32, sized: Variant, patcher: Option<&SvgPatcher>,
              hints: Option<&IconHints>, stroke: Option<[u8; 4]>) -> Option<Resolved> {
        let read = hints.map_or(path, |h| h.path(path));
        let Some(r) = self.resolve_with(read, dark, size, scale, sized, stroke.is_some()) else { self.warn_missing(path); return None };
        if !r.path.ends_with(".svg") { return Some(r) }
        let bytes = hints.and_then(|h| h.patch(path, &r.bytes)).map_or(r.bytes, Arc::from);
        let bytes = patcher.and_then(|p| p.apply(&bytes)).map_or(bytes, Arc::from);
        let stroker = stroke.map(|c| if stroke::is_variant(&r.path) { stroke::authored(c) } else { stroke::palette(c) });
        let bytes = stroker.and_then(|p| p.apply(&bytes)).map_or(bytes, Arc::from);
        Some(Resolved { path: r.path, bytes })
    }

    /// Prints one warning for each missing icon in a debug build, because its place is only empty. Icons without any
    /// source, as many tests have, are missing on purpose.
    fn warn_missing(&self, path: &str) {
        if cfg!(debug_assertions) && !self.shared.sources.is_empty() && self.shared.warned.borrow_mut().insert(path.to_string()) {
            eprintln!("ruwel: no source has the icon {path}, so its place stays empty. `ruwel::icons::Embedded` has only the icons of rune-intui/icons.txt");
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_with(&self, path: &str, dark: bool, size: f32, scale: f32, sized: Variant, patcher: Option<&SvgPatcher>,
                 hints: Option<&IconHints>, stroke: Option<[u8; 4]>) -> El {
        let key = (path.to_string(), dark, sized, size.to_bits(), scale.to_bits(), patcher.cloned(), hints.cloned(), stroke);
        let image = self.shared.loaded.borrow_mut().entry(key)
            .or_insert_with(|| self.source(path, dark, size, scale, sized, patcher, hints, stroke).and_then(|r| {
                if self.loader(&r.path).is_some() {
                    let px = (size * scale).ceil().clamp(1.0, 1024.0) as u32;
                    let (w, h, rgba) = self.decode(&r, px)?;
                    Some(self.shared.cache.rgba(w, h, rgba))
                } else if r.path.ends_with(".svg") { Some(self.shared.cache.svg(r.bytes, size, scale)) } else { Some(self.shared.cache.load(r.bytes)) }
            }))
            .clone();
        #[cfg(not(target_arch = "wasm32"))]
        if let (true, Some(i)) = (self.blocking, &image) { let _ = i.wait(); }
        match image { Some(i) => el().size(size, size).role("icon").pixels(i.pixels()), None => el().size(size, size) }
    }
}

/// An icon by its key, built by [`Icons::of`]: its size (16 points, as Jewel's `Icon` draws one
/// with no size), its tint and its accessible description.
pub struct KeyIcon<'a> { icons: &'a Icons, key: IconKey, size: f32, tint: Option<rune::Color>, description: Option<String> }

impl KeyIcon<'_> {
    /// The icon's size in points, as `Modifier.size` on Jewel's `Icon`.
    pub fn size(mut self, size: f32) -> Self { self.size = size; self }
    /// Jewel's `tint`: every pixel in `color`, with its own coverage (`BlendMode.SrcIn`).
    pub fn tint(mut self, color: rune::Color) -> Self { self.tint = Some(color); self }
    /// Jewel's `contentDescription`: names the icon as an image to assistive technology. Without
    /// it the icon is decorative, as with a null description.
    pub fn description(mut self, text: impl Into<String>) -> Self { self.description = Some(text.into()); self }
    /// The icon, at the window's scale (`Cx::env`), in `theme`'s light or dark variant. Untinted,
    /// it takes the theme's icon colours, as Jewel's painter hints give them.
    pub fn view<S>(self, cx: &rune::Cx<S>, theme: &super::Theme) -> El {
        let (scale, dark) = (cx.env().scale, theme.is_dark);
        let icon = match self.tint {
            Some(tint) => self.icons.icon_key_tinted(self.key, dark, self.size, scale, tint),
            None => self.icons.icon_themed(self.key.new_ui_path(), &IconHints::int_ui(dark), self.size, scale),
        };
        match self.description {
            Some(d) => icon.role("image").label(d),
            None => icon.a11y_hidden(),
        }
    }
}

#[cfg(test)]
mod tests {
    /// `Icons::of` (#539): a described icon is an image named by its description, an icon with
    /// none is hidden, and the window's scale and the theme's variant come from `Cx` and the theme.
    #[test]
    fn an_icon_by_key_reads_the_scale_from_the_window() {
        struct S { icons: Icons }
        fn view(s: &S, cx: &mut rune::Cx<S>) -> El {
            let t = crate::ruwel::Theme::light();
            rune::col()
                .child(s.icons.of(AllIconsKeys::Actions::Refresh).size(24.0).tint(rune::Color::WHITE).description("Refresh").view(cx, &t).key("named"))
                .child(s.icons.of(AllIconsKeys::General::Add).view(cx, &t).key("plain"))
        }
        let s = S { icons: Icons::new(Arc::new(|| {})).blocking() };
        let mut rt = rune::Runtime::new(s, view, (100.0, 100.0), rune::Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let el = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("{k}"));
        assert_eq!((el("named").role, el("named").label.as_deref()), ("image", Some("Refresh")));
        assert_eq!(el("named").rect[2], 24.0);
        assert_eq!(el("plain").rect[2], 16.0, "16 points with no size, as Jewel's Icon");
        assert_eq!(el("plain").label, None, "an icon with no description has no name");
    }

    use super::*;

    use std::sync::atomic::{AtomicUsize, Ordering};

    fn c(path: &str, dark: bool, scale: f32, sized: Option<(u32, u32)>) -> Vec<String> { candidates(path, dark, scale, sized) }

    /// Two light themes with different icon hints get a disabled raster each: the hints may read
    /// another file or recolour it, so they are part of the cache key, as they are for enabled icons.
    #[test]
    fn a_disabled_icon_is_cached_per_set_of_hints() {
        let icons = Icons::new(Arc::new(|| {})).blocking();
        let plain = IconHints::new(false, &ThemeIconData { overrides: &[], color_palette: &[] }, &crate::ruwel::theme::palette::LIGHT);
        let int_ui = IconHints::int_ui(false);
        assert_ne!(plain, int_ui);
        for hints in [&plain, &int_ui, &plain] {
            let _ = icons.icon_disabled("expui/general/settings.svg", hints, 16.0, 2.0, [33, -35, 100]);
        }
        assert_eq!(icons.disabled_rasters(), 2, "one raster per set of hints, reused for the same hints");
    }

    #[test]
    fn light_prefers_the_plain_file_at_1x_and_at_2x_the_retina_file() {
        assert_eq!(c("a/b.svg", false, 1.0, None), ["a/b.svg", "a/b@2x.svg"]);
        assert_eq!(c("a/b.svg", false, 2.0, None), ["a/b@2x.svg", "a/b.svg"]);
    }

    #[test]
    fn dark_tries_every_dark_spelling_then_falls_back_to_light() {
        assert_eq!(c("b.svg", true, 1.0, None), ["b_dark.svg", "b_dark@2x.svg", "b@2x_dark.svg", "b.svg", "b@2x.svg"]);
        assert_eq!(c("b.svg", true, 2.0, None), ["b@2x_dark.svg", "b_dark@2x.svg", "b_dark.svg", "b@2x.svg", "b.svg"]);
    }

    #[test]
    fn a_stroked_icon_tries_its_stroke_variant_then_light_files_in_every_theme() {
        assert_eq!(stroke_candidates("a/run.svg", 1.0, None), ["a/run_stroke.svg", "a/run.svg", "a/run@2x.svg"]);
        assert_eq!(stroke_candidates("a/run.svg", 2.0, None), ["a/run_stroke.svg", "a/run@2x.svg", "a/run.svg"]);
        assert_eq!(stroke_candidates("a/run.svg", 2.0, Some((20, 20)))[..2], ["a/run@20x20.svg", "a/run_stroke.svg"]);
    }

    #[test]
    fn a_size_variant_comes_first_and_only_for_svg() {
        assert_eq!(c("b.svg", true, 2.0, Some((20, 20)))[..3], ["b@20x20_dark.svg", "b@20x20.svg", "b@2x_dark.svg"]);
        assert_eq!(c("b.svg", false, 1.0, Some((20, 20)))[..2], ["b@20x20.svg", "b.svg"]);
        assert_eq!(c("b.png", false, 1.0, Some((20, 20))), ["b.png", "b@2x.png"]);
    }

    #[test]
    fn reads_the_svg_root_size() {
        assert_eq!(svg_size(br#"<!-- c --><svg width="16" height="20px" viewBox="0 0 16 20">"#), Some((16.0, 20.0)));
        assert_eq!(svg_size(b"<svg viewBox=\"0 0 16 16\">"), None);
    }

    fn waker() -> Waker { Arc::new(|| {}) }

    #[test]
    fn ruwel_icons_jar_overrides_the_jar_path() {
        assert_eq!(jar_path_from(Some("/elsewhere/icons.jar".into())), std::path::PathBuf::from("/elsewhere/icons.jar"));
        assert_eq!(jar_path_from(None), std::path::PathBuf::from(JAR_PATH));
        assert_eq!(jar_path_from(Some("".into())), std::path::PathBuf::from(JAR_PATH));
    }

    fn jar() -> Icons { Icons::with_sources(waker(), vec![Box::new(Jar::open(JAR_PATH).expect("run ./setup.sh first"))]) }

    /// A layered icon at 20 pt reads the variant drawn for it, and only a file of that size counts.
    #[test]
    fn a_layered_icon_reads_the_variant_of_its_exact_size() {
        const SMALL: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"/>"#;
        const LARGE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"/>"#;
        let files = HashMap::from([("a.svg", SMALL), ("a@20x20.svg", LARGE), ("b.svg", SMALL), ("b@20x20.svg", SMALL)]);
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(files, Arc::default()))]).blocking();
        let read = |path: &str, px: i32| i.resolve_with(path, false, px as f32, 1.0, i.variant(path, [0, 0, px, px], &IconLayout::new(), false, 1.0, 1.0), false).unwrap().path;
        assert_eq!(read("a.svg", 20), "a@20x20.svg");
        assert_eq!(read("a.svg", 16), "a.svg");
        assert_eq!(read("a.svg", 24), "a.svg");
        assert_eq!(read("b.svg", 20), "b.svg", "the file named 20x20 is 16 pt");
    }

    /// An icon file `size` points square, for the tests that only ask which file is read.
    const fn square(size: u8) -> &'static [u8] {
        match size {
            14 => br#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14"/>"#,
            16 => br#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"/>"#,
            20 => br#"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="20"/>"#,
            _ => br#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"/>"#,
        }
    }

    /// The file the only image of `layers` reads when the whole icon is `size` points at 1x.
    fn file_at(i: &Icons, layers: &[IconLayer], dark: bool, size: i32) -> String {
        let scale = Some(IconScale::Factor(size as f64 / 16.0));
        let c = layers::compose(layers, 1.0, scale, &|p, own| i.intrinsic(p, own.unwrap_or(dark), 1.0));
        let d = &c.drawn[0];
        let Ink::Image(path) = &d.ink else { panic!("{d:?}") };
        i.file(path, d.rect, &d.layout, dark, 1.0, d.context).unwrap().path
    }

    /// The platform's own cases (`SizeVariantPolicyTest`), and a second variant.
    #[test]
    fn a_size_variant_policy_picks_the_file() {
        use SizeVariantPolicy::{Exact, Fitting, None};
        let files = HashMap::from([("a.svg", square(16)), ("a@14x14.svg", square(14)), ("a@20x20.svg", square(20)), ("a@24x24.svg", square(24))]);
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(files, Arc::default()))]);
        let read = |policy, size| file_at(&i, &[IconLayer::image("a.svg", IconLayout::new().size_variants(policy))], false, size);
        assert_eq!([read(Exact, 20), read(Exact, 22)], ["a@20x20.svg", "a.svg"]);
        assert_eq!([read(None, 20), read(None, 22)], ["a.svg", "a.svg"]);
        assert_eq!([read(Fitting, 20), read(Fitting, 22), read(Fitting, 40)], ["a@20x20.svg", "a@20x20.svg", "a@24x24.svg"]);
        assert_eq!(read(Fitting, 18), "a.svg", "the 14 pt file is smaller than the icon's own");
        assert_eq!(read(Fitting, 24 + 64), "a.svg", "24 is the 65th size below 88");
        assert_eq!(read(Fitting, 24 + 63), "a@24x24.svg");
    }

    #[test]
    fn a_policy_and_a_forced_theme_pass_down_and_the_innermost_wins() {
        let files = HashMap::from([("a.svg", square(16)), ("a_dark.svg", square(16)), ("a@20x20.svg", square(20))]);
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(files, Arc::default()))]);
        let plain = IconLayout::new;
        let inside = |outer: IconLayout, own: IconLayout| {
            let image = || vec![IconLayer::image("a.svg", own)];
            [IconLayer::row(outer, image()), IconLayer::icon(outer, image()), IconLayer::animation(outer, vec![AnimationFrame::new(1000, image())])]
        };
        for l in inside(plain().size_variants(SizeVariantPolicy::None), plain()) { assert_eq!(file_at(&i, &[l], false, 20), "a.svg") }
        for l in inside(plain().size_variants(SizeVariantPolicy::None), plain().size_variants(SizeVariantPolicy::Exact)) { assert_eq!(file_at(&i, &[l], false, 20), "a@20x20.svg") }
        for l in inside(plain().force_dark_variant(), plain()) { assert_eq!(file_at(&i, &[l], false, 16), "a_dark.svg") }
        for l in inside(plain().force_dark_variant(), plain().force_light_variant()) { assert_eq!(file_at(&i, &[l], true, 16), "a.svg") }
        assert_eq!(file_at(&i, &[IconLayer::image("a.svg", plain().force_dark_variant().stroke([0xFF; 4]))], false, 16), "a.svg", "a stroked icon reads light files");
    }

    /// As `PathImageResourceLocation` reads them: a stroke or a dark version of a size counts only
    /// next to the plain file of that size.
    #[test]
    fn a_stroked_icon_reads_the_stroke_version_of_its_size() {
        let files = HashMap::from([
            ("a.svg", square(16)), ("a_stroke.svg", square(16)), ("a@20x20.svg", square(20)), ("a@20x20_stroke.svg", square(20)),
            ("b.svg", square(16)), ("b_stroke.svg", square(16)), ("b@20x20.svg", square(20)),
            ("c.svg", square(16)), ("c_stroke.svg", square(16)), ("c@20x20_stroke.svg", square(20)), ("c@20x20_dark.svg", square(20)),
        ]);
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(files, Arc::default()))]);
        let read = |path, layout, dark| file_at(&i, &[IconLayer::image(path, layout)], dark, 20);
        let stroke = IconLayout::new().stroke([0xFF; 4]);
        assert_eq!(read("a.svg", stroke, false), "a@20x20_stroke.svg");
        assert_eq!(read("b.svg", stroke, false), "b@20x20.svg");
        assert_eq!(read("c.svg", stroke, false), "c_stroke.svg");
        assert_eq!(read("c.svg", IconLayout::new(), true), "c.svg");
    }

    fn resolved(i: &Icons, path: &str, dark: bool, size: f32, scale: f32, sized: bool) -> String {
        i.resolve(path, dark, size, scale, sized).expect("resolves").path
    }

    #[test]
    fn the_official_jar_resolves_size_variants_only_when_asked() {
        let i = jar();
        let p = "expui/general/settings.svg";
        assert_eq!(resolved(&i, p, true, 20.0, 2.0, true), "expui/general/settings@20x20_dark.svg");
        assert_eq!(resolved(&i, p, false, 20.0, 1.0, true), "expui/general/settings@20x20.svg");
        assert_eq!(resolved(&i, p, true, 20.0, 2.0, false), "expui/general/settings_dark.svg");
        // Asked at its own size, there is no size variant to look for.
        assert_eq!(resolved(&i, p, false, 16.0, 2.0, true), "expui/general/settings.svg");
        // No @14x14 file: the icon itself, scaled.
        assert_eq!(resolved(&i, p, false, 14.0, 2.0, true), "expui/general/settings.svg");
    }

    #[test]
    fn the_official_jar_picks_retina_bitmaps_on_hidpi() {
        let i = jar();
        let p = "expui/remoteServers/resumeScaled.png";
        assert_eq!(resolved(&i, p, false, 16.0, 1.0, false), "expui/remoteServers/resumeScaled.png");
        assert_eq!(resolved(&i, p, false, 16.0, 2.0, false), "expui/remoteServers/resumeScaled@2x.png");
        assert_eq!(resolved(&i, p, true, 16.0, 1.0, false), "expui/remoteServers/resumeScaled_dark.png");
        assert_eq!(resolved(&i, p, true, 16.0, 1.5, false), "expui/remoteServers/resumeScaled@2x_dark.png");
    }

    struct Counting(HashMap<&'static str, &'static [u8]>, Arc<AtomicUsize>);
    impl IconSource for Counting {
        fn bytes(&self, path: &str) -> Option<Arc<[u8]>> {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.get(path).map(|b| Arc::from(*b))
        }
    }

    const SVG: &[u8] = br#"<svg width="16" height="16" viewBox="0 0 16 16"><rect width="16" height="16"/></svg>"#;

    #[test]
    fn a_dark_request_without_a_dark_file_uses_the_light_one() {
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(HashMap::from([("x.svg", SVG)]), Arc::default()))]);
        assert_eq!(resolved(&i, "x.svg", true, 16.0, 2.0, false), "x.svg");
        assert!(i.resolve("missing.svg", true, 16.0, 2.0, false).is_none());
    }

    #[test]
    fn a_painted_icon_at_another_display_scale_reads_its_own_file() {
        // The same 32 px size two ways: 16 pt scaled by 2 on a 1x display, and 16 pt on a 2x
        // display. The 2x request must resolve x@2x.svg rather than reuse the 1x raster.
        const SVG2: &[u8] = br#"<svg width="16" height="16" viewBox="0 0 16 16"><circle cx="8" cy="8" r="8"/></svg>"#;
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(HashMap::from([("x.svg", SVG), ("x@2x.svg", SVG2)]), Arc::default()))]).blocking();
        let faded = IconLayout::new().alpha(0.5);
        let _ = i.icon_laid_out("x.svg", false, &faded.scale(IconScale::Factor(2.0)), None, 1.0);
        let _ = i.icon_laid_out("x.svg", false, &faded, None, 2.0);
        let keys: Vec<(u32, u32)> = i.shared.painted.borrow().keys().map(|k| (k.2, k.3)).collect();
        assert_eq!(keys.len(), 2, "one painted raster per display scale: {keys:?}");
        assert!(i.resolve("x.svg", false, 16.0, 2.0, false).is_some_and(|r| r.path == "x@2x.svg"));
    }

    #[test]
    fn a_laid_out_icon_reads_its_file_once() {
        let reads = Arc::new(AtomicUsize::new(0));
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(HashMap::from([("x.svg", SVG)]), reads.clone()))]);
        let n = || reads.load(Ordering::SeqCst);
        let layout = IconLayout::new().scale(IconScale::Factor(1.5));
        let _ = i.icon_laid_out("x.svg", false, &layout, None, 2.0);
        let first = n();
        assert!(first > 0);
        let _ = i.icon_laid_out("x.svg", false, &layout, None, 2.0);
        assert_eq!(n(), first, "a redraw reads nothing: the size and the raster are cached");
        let _ = i.icon_laid_out("x.svg", false, &layout, None, 1.0);
        assert!(n() > first, "a new scale is a new request");
    }

    #[test]
    fn each_request_is_resolved_once_and_a_new_scale_or_theme_resolves_again() {
        let reads = Arc::new(AtomicUsize::new(0));
        let files = HashMap::from([("x.svg", SVG), ("x_dark.svg", SVG)]);
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(files, reads.clone()))]);
        let n = || reads.load(Ordering::SeqCst);
        let _ = i.icon("x.svg", false, 16.0, 2.0);
        let first = n();
        assert!(first > 0);
        let _ = i.icon("x.svg", false, 16.0, 2.0);
        assert_eq!(n(), first, "the second identical request reads nothing");
        let _ = i.icon("x.svg", false, 16.0, 1.0);
        assert!(n() > first, "a new scale is a new request");
        let after_scale = n();
        let _ = i.icon("x.svg", true, 16.0, 1.0);
        assert!(n() > after_scale, "a new theme is a new request");
        // Missing icons are remembered too, so they are not looked up on every frame.
        let _ = i.icon("missing.svg", false, 16.0, 1.0);
        let missed = n();
        let _ = i.icon("missing.svg", false, 16.0, 1.0);
        assert_eq!(n(), missed);
        // One warning for each missing icon, also at another scale, and none in a release build. None for an icon that is there.
        let _ = i.icon("missing.svg", true, 16.0, 2.0);
        let warned = if cfg!(debug_assertions) { HashSet::from(["missing.svg".to_string()]) } else { HashSet::new() };
        assert_eq!(*i.shared.warned.borrow(), warned);
    }

    #[test]
    fn new_theme_hints_resolve_and_patch_a_cached_icon_again() {
        let reads = Arc::new(AtomicUsize::new(0));
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(HashMap::from([("x.svg", SVG)]), reads.clone()))]);
        let n = || reads.load(Ordering::SeqCst);
        const RED: ThemeIconData = ThemeIconData { overrides: &[], color_palette: &[("Actions.Red", "#FF0000")] };
        let (plain, red) = (IconHints::int_ui(false), IconHints::new(false, &RED, &crate::ruwel::theme::palette::LIGHT));
        let _ = i.icon_themed("x.svg", &plain, 16.0, 1.0);
        let first = n();
        let _ = i.icon_themed("x.svg", &plain, 16.0, 1.0);
        assert_eq!(n(), first, "the same hints reuse the cached icon");
        let _ = i.icon_themed("x.svg", &red, 16.0, 1.0);
        assert!(n() > first, "other hints with the same darkness are a new request");
    }

    #[test]
    fn a_key_draws_its_new_ui_path_from_the_platform_jar() {
        let i = jar();
        let key = AllIconsKeys::General::Settings;
        assert_eq!(resolved(&i, key.new_ui_path(), true, 16.0, 2.0, false), "expui/general/settings_dark.svg");
        let layers = [IconLayer::key(key, IconLayout::new())];
        let c = layers::compose(&layers, 1.0, None, &|p, _| i.intrinsic(p, false, 1.0));
        assert_eq!(c.drawn[0].ink, Ink::Image("expui/general/settings.svg".into()));
    }

    #[test]
    fn app_sources_come_before_the_platform_and_bring_their_own_variants() {
        const DARK: &[u8] = br#"<svg width="20" height="20" viewBox="0 0 20 20"><rect width="20" height="20"/></svg>"#;
        static APP: &[(&str, &[u8])] = &[("app/logo.svg", SVG), ("app/logo_dark.svg", DARK), ("expui/general/settings.svg", SVG)];
        let i = Icons::with_sources(waker(), vec![Box::new(Bundle::new(APP)), Box::new(Jar::open(JAR_PATH).expect("run ./setup.sh first"))]);
        assert_eq!(resolved(&i, "app/logo.svg", true, 16.0, 1.0, false), "app/logo_dark.svg");
        assert_eq!(i.intrinsic("app/logo.svg", true, 1.0), (20.0, 20.0));
        // The app's file at a platform path replaces the platform icon; its missing dark file falls
        // back to the app's light one before any platform file.
        for (dark, scale) in [(false, 1.0), (true, 1.0), (false, 2.0), (true, 2.0)] {
            let r = i.resolve("expui/general/settings.svg", dark, 16.0, scale, false).unwrap();
            assert_eq!((r.path.as_str(), &*r.bytes), ("expui/general/settings.svg", SVG), "dark {dark}, scale {scale}");
        }
        // The size variant the JAR has is not mixed in either.
        assert_eq!(i.resolve("expui/general/settings.svg", true, 20.0, 2.0, true).unwrap().path, "expui/general/settings.svg");
        // Platform icons the app does not have still come from the JAR.
        assert!(i.resolve("expui/general/chevronDown.svg", false, 16.0, 1.0, false).is_some());
    }

    #[test]
    fn with_app_sources_puts_the_app_first() {
        static APP: &[(&str, &[u8])] = &[("expui/general/settings.svg", SVG)];
        let i = Icons::with_app_sources(waker(), vec![Box::new(Bundle::new(APP))]);
        assert_eq!(&*i.resolve("expui/general/settings.svg", false, 16.0, 1.0, false).unwrap().bytes, SVG);
    }

    /// Decodes `.box` files: two bytes, width and height in points, drawn as a solid red block.
    struct BoxLoader;
    impl IconLoader for BoxLoader {
        fn reads(&self, path: &str) -> bool { path.ends_with(".box") }
        fn size(&self, bytes: &[u8]) -> Option<(f32, f32)> { Some((*bytes.first()? as f32, *bytes.get(1)? as f32)) }
        fn decode(&self, bytes: &[u8], _px: u32) -> Option<(u32, u32, Vec<u8>)> {
            let (w, h) = (*bytes.first()? as u32, *bytes.get(1)? as u32);
            Some((w, h, [0xFF, 0, 0, 0xFF].repeat((w * h) as usize)))
        }
    }

    #[test]
    fn a_custom_loader_sizes_and_decodes_its_format_and_svg_still_decodes() {
        static FILES: &[(&str, &[u8])] = &[("a.box", &[4, 2]), ("a.svg", SVG)];
        let i = Icons::with_sources(waker(), vec![Box::new(Bundle::new(FILES))]).with_loader(BoxLoader).blocking();
        assert_eq!(i.intrinsic("a.box", false, 1.0), (4.0, 2.0));
        let _ = i.icon("a.box", false, 16.0, 1.0);
        assert_eq!(i.rasters().iter().find(|r| r.0 == "a.box").map(|r| r.2), Some([4, 2]));
        let layers = [IconLayer::image("a.box", IconLayout::new()), IconLayer::shape([0, 0, 0xFF, 0xFF], Shape::rectangle(IconUnit::Px(1), IconUnit::Px(1)), IconLayout::new())];
        let c = layers::compose(&layers, 1.0, None, &|p, _| i.intrinsic(p, false, 1.0));
        let px = i.paint_layers(&c, false, 1.0).unwrap();
        assert_eq!((c.width, c.height), (4, 2));
        assert_eq!(&px[4..8], [0xFF, 0, 0, 0xFF], "the decoded pixels are drawn");
        assert_eq!(&px[0..4], [0, 0, 0xFF, 0xFF], "the shape on top");
        // Without the loader the file is not an SVG or a PNG and draws nothing.
        let plain = Icons::with_sources(waker(), vec![Box::new(Bundle::new(FILES))]);
        assert!(plain.paint_layers(&c, false, 1.0).unwrap()[4..8] == [0, 0, 0, 0]);
        assert_eq!(i.intrinsic("a.svg", false, 1.0), (16.0, 16.0));
    }

    /// Paints a cross: the canvas cleared, then two filled bars, and an icon file in one corner.
    struct Cross;
    impl CustomLayer for Cross {
        fn id(&self) -> String { "cross".into() }
        fn size(&self) -> (IconUnit, IconUnit) { (IconUnit::Dp(6.0), IconUnit::Dp(6.0)) }
        fn paint(&self, canvas: &mut LayerCanvas, [x, y, w, h]: [i32; 4], scale: f32) {
            let t = scale.round() as i32;
            canvas.draw_rect([0, 0, 0, 0], [0, 0, 1000, 1000], DrawMode::Clear);
            canvas.draw_rect([0xFF, 0, 0, 0xFF], [x, y + h / 2 - t / 2, w, t], DrawMode::Fill);
            canvas.draw_rect([0xFF, 0, 0, 0xFF], [x + w / 2 - t / 2, y, t, h], DrawMode::Fill);
            canvas.draw_image("x.svg", [x, y, t, t], &IconLayout::new());
        }
    }

    #[test]
    fn a_custom_layer_takes_its_own_space_and_paints_into_its_box() {
        let i = Icons::with_sources(waker(), vec![Box::new(Counting(HashMap::from([("x.svg", SVG), ("b.svg", SVG)]), Arc::default()))]);
        let m = IconLayout::new().margin(IconUnit::Dp(1.0), IconUnit::Dp(1.0), IconUnit::Dp(0.0), IconUnit::Dp(0.0));
        let layers = [IconLayer::row(IconLayout::new(), vec![IconLayer::image("b.svg", IconLayout::new()), IconLayer::custom(Cross, m)])];
        let c = layers::compose(&layers, 2.0, None, &|p, _| i.intrinsic(p, false, 2.0));
        // 16 + 1 + 6 points at 2x; the cross's box starts after the image and its margin.
        assert_eq!((c.width, c.height), (46, 32));
        assert_eq!(c.drawn[1].rect, [34, 2, 12, 12]);
        assert!(c.drawn[1].needs_canvas() && !c.drawn[1].ink.is_shape());
        let px = i.paint_layers(&c, false, 2.0).unwrap();
        let at = |x: usize, y: usize| &px[(y * 46 + x) * 4..][..4];
        assert_eq!(at(10, 10), [0, 0, 0, 0], "the layer cleared what was under it");
        assert_eq!(at(45, 8), [0xFF, 0, 0, 0xFF], "the horizontal bar");
        assert_eq!(at(40, 13), [0xFF, 0, 0, 0xFF], "the vertical bar");
        assert_eq!(at(34, 2)[3], 0xFF, "the icon file in the corner");
        assert_eq!(at(44, 3), [0, 0, 0, 0]);
    }

    const RED: [u8; 4] = [0xFF, 0, 0, 0xFF];
    const BLUE: [u8; 4] = [0, 0, 0xFF, 0xFF];

    fn rect(color: [u8; 4], side: i32) -> IconLayer { IconLayer::shape(color, Shape::rectangle(IconUnit::Px(side), IconUnit::Px(side)), IconLayout::new()) }

    /// Draws `layers` at the icons' clock, as `icon_layered` would, and returns the composed icon
    /// and its pixels.
    fn draw_now(i: &Icons, layers: &[IconLayer]) -> (Composed, Vec<u8>) {
        let c = layers::compose_live(layers, 1.0, None, &|p, _| i.intrinsic(p, false, 1.0), &Now(i));
        for icon in &c.pending { i.shared.resolver.start(icon, &i.shared.pending) }
        let px = i.paint_layers(&c, false, 1.0).unwrap_or_default();
        (c, px)
    }
    fn pixel(px: &[u8], width: i32, x: i32, y: i32) -> [u8; 4] { px[((y * width + x) * 4) as usize..][..4].try_into().unwrap() }

    #[test]
    fn an_animation_shows_each_frame_on_the_virtual_clock_and_asks_for_its_next_draw() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        let i = Icons::with_sources(Arc::new(move || { w.fetch_add(1, Ordering::SeqCst); }), vec![]);
        let anim = [IconLayer::animation(IconLayout::new(), vec![AnimationFrame::new(1000, vec![rect(RED, 4)]), AnimationFrame::new(500, vec![rect(BLUE, 4)])])];
        let at = |t: f64| { let tick = i.advance(t); let (_, px) = draw_now(&i, &anim); (tick, pixel(&px, 4, 1, 1)) };
        // The first draw shows frame 0 and wakes the window once, for a draw just after 1 s.
        let (tick, color) = at(0.0);
        assert_eq!((tick.redraw, color), (false, RED));
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert_eq!(i.advance(0.5), Tick { redraw: false, wake_in: Some(std::time::Duration::from_millis(501)) });
        // Exactly 1 s after it started, frame 0 still shows; just after, frame 1.
        assert_eq!(draw_now(&i, &anim).1[4..8], RED);
        let (tick, color) = at(1.001);
        assert_eq!((tick.redraw, color), (true, BLUE));
        // Frame 1 started at 1.001 s and lasts 500 ms: the next draw is due at 1.502 s.
        assert_eq!(i.advance(1.2).wake_in, Some(std::time::Duration::from_millis(302)));
        let (tick, color) = at(1.502);
        assert_eq!((tick.redraw, color), (true, RED), "the last frame wraps to the first");
    }

    #[test]
    fn a_fade_multiplies_the_alpha_of_each_layer_of_the_frame() {
        let i = Icons::with_sources(waker(), vec![]);
        // Two overlapping rectangles, each drawn at the fade's alpha, as the platform draws each
        // call: at alpha 0.5 the overlap is 0.75. A layer in a row takes the fade too.
        let frame = vec![rect(RED, 4), rect(RED, 4)];
        let anim = [IconLayer::animation(IconLayout::new(), vec![AnimationFrame::fading(100, 1000, 0, frame)])];
        let nested = [IconLayer::animation(IconLayout::new(), vec![AnimationFrame::fading(100, 1000, 0, vec![IconLayer::row(IconLayout::new(), vec![rect(RED, 4)])])])];
        i.advance(0.0);
        assert_eq!(pixel(&draw_now(&i, &anim).1, 4, 1, 1), [0, 0, 0, 0], "a fade in starts at alpha 0");
        assert_eq!(pixel(&draw_now(&i, &nested).1, 4, 1, 1), [0, 0, 0, 0]);
        i.advance(0.05);
        let both = pixel(&draw_now(&i, &anim).1, 4, 1, 1);
        assert_eq!(both[0], 0xFF);
        assert!((both[3] as i32 - 191).abs() <= 1, "two draws at alpha 0.5: {both:?}");
        let inside = pixel(&draw_now(&i, &nested).1, 4, 1, 1);
        assert_eq!(inside[0], 0xFF);
        assert!((inside[3] as i32 - 128).abs() <= 1, "a layer inside a row fades: {inside:?}");
        assert!(i.advance(0.101).redraw);
        assert_eq!(pixel(&draw_now(&i, &anim).1, 4, 1, 1), RED, "then the frame stays at full alpha");
    }

    #[test]
    fn a_deferred_icon_draws_its_placeholder_then_its_result_after_one_more_draw() {
        let (release, gate) = std::sync::mpsc::channel::<()>();
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), move || { gate.recv().unwrap(); vec![rect(BLUE, 6)] });
        let i = Icons::with_sources(waker(), vec![]);
        let layers = [IconLayer::deferred(&icon, IconLayout::new())];
        i.advance(0.0);
        let (c, px) = draw_now(&i, &layers);
        assert_eq!(((c.width, c.height), pixel(&px, 2, 0, 0)), ((2, 2), RED), "the placeholder, at its own size");
        assert_eq!(c.pending, std::slice::from_ref(&icon));
        // The first draw started the work; later draws start nothing more.
        assert!(icon.take_work().is_none());
        let _ = draw_now(&i, &layers);
        assert!(!i.advance(0.1).redraw, "nothing is ready yet");
        release.send(()).unwrap();
        let start = std::time::Instant::now();
        while !icon.is_done() { assert!(start.elapsed().as_secs() < 5, "the work never finished"); std::thread::yield_now() }
        while !i.shared.resolver.done.load(Ordering::SeqCst) { std::thread::yield_now() }
        assert!(i.advance(0.2).redraw, "a ready result asks for one more draw");
        assert!(!i.advance(0.3).redraw);
        let (c, px) = draw_now(&i, &layers);
        assert_eq!(((c.width, c.height), pixel(&px, 6, 5, 5)), ((6, 6), BLUE));
        assert!(c.pending.is_empty());
    }

    #[test]
    fn a_deferred_icon_without_a_placeholder_takes_no_space_until_it_is_ready() {
        let icon = DeferredIcon::new(None, || vec![rect(BLUE, 3)]);
        let c = layers::compose(&[IconLayer::deferred(&icon, IconLayout::new())], 1.0, None, &|_, _| (16.0, 16.0));
        assert_eq!((c.width, c.height, c.drawn.len()), (0, 0, 0));
        icon.finish(vec![rect(BLUE, 3)]);
        let c = layers::compose(&[IconLayer::deferred(&icon, IconLayout::new())], 1.0, None, &|_, _| (16.0, 16.0));
        assert_eq!((c.width, c.height), (3, 3));
    }

    #[test]
    fn an_animation_keeps_its_place_when_a_deferred_icon_in_it_is_ready() {
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), || vec![rect(BLUE, 2)]);
        let anim = [IconLayer::animation(IconLayout::new(), vec![
            AnimationFrame::new(1000, vec![IconLayer::deferred(&icon, IconLayout::new())]),
            AnimationFrame::new(1000, vec![rect(RED, 2)]),
        ])];
        let i = Icons::with_sources(waker(), vec![]);
        i.advance(0.0);
        let _ = draw_now(&i, &anim);
        icon.finish(vec![rect(BLUE, 2)]);
        i.advance(0.5);
        let (_, px) = draw_now(&i, &anim);
        assert_eq!(pixel(&px, 2, 0, 0), BLUE, "the result shows");
        let states: Vec<animation::Clocked> = i.shared.animations.borrow().values().copied().collect();
        assert_eq!(states, [animation::Clocked { step: 0, since: 0.0 }], "one animation, still in the step it started at 0 ms");
    }

    #[test]
    fn a_deferred_icon_shared_by_two_windows_tells_both_when_it_is_ready() {
        let (release, gate) = std::sync::mpsc::channel::<()>();
        let runs = Arc::new(AtomicUsize::new(0));
        let r = runs.clone();
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), move || { r.fetch_add(1, Ordering::SeqCst); gate.recv().unwrap(); vec![rect(BLUE, 2)] });
        let window = || {
            let wakes = Arc::new(AtomicUsize::new(0));
            let w = wakes.clone();
            (Icons::with_sources(Arc::new(move || { w.fetch_add(1, Ordering::SeqCst); }), vec![]), wakes)
        };
        let ((a, a_wakes), (b, b_wakes)) = (window(), window());
        let layers = [IconLayer::deferred(&icon, IconLayout::new())];
        let _ = draw_now(&a, &layers);
        let _ = draw_now(&b, &layers);
        release.send(()).unwrap();
        let start = std::time::Instant::now();
        while !(a.shared.resolver.done.load(Ordering::SeqCst) && b.shared.resolver.done.load(Ordering::SeqCst)) {
            assert!(start.elapsed().as_secs() < 5, "a window was never told the result is ready");
            std::thread::yield_now();
        }
        assert_eq!(runs.load(Ordering::SeqCst), 1, "the work runs once");
        assert!(a.advance(0.1).redraw && b.advance(0.1).redraw, "both windows draw again");
        assert!(a_wakes.load(Ordering::SeqCst) >= 1 && b_wakes.load(Ordering::SeqCst) >= 1, "both windows were woken");
        assert_eq!(pixel(&draw_now(&b, &layers).1, 2, 0, 0), BLUE);
    }

    /// Reads a deferred icon as a draw does, then lets its work finish, as when a window that
    /// shares the icon finishes it between this draw's read and the end of the draw.
    struct FinishesAfterRead;
    impl layers::Live for FinishesAfterRead {
        fn animation(&self, _: &[AnimationFrame]) -> Option<(usize, Option<f32>)> { None }
        fn deferred(&self, icon: &DeferredIcon) -> (Option<Vec<IconLayer>>, bool) {
            let read = icon.read();
            icon.finish(vec![rect(BLUE, 2)]);
            read
        }
    }

    #[test]
    fn a_draw_that_read_the_placeholder_hears_of_a_result_that_lands_during_it() {
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), || vec![rect(BLUE, 2)]);
        let i = Icons::with_sources(waker(), vec![]);
        let c = layers::compose_live(&[IconLayer::deferred(&icon, IconLayout::new())], 1.0, None, &|_, _| (16.0, 16.0), &FinishesAfterRead);
        assert_eq!(pixel(&i.paint_layers(&c, false, 1.0).unwrap(), 2, 0, 0), RED, "this draw shows the placeholder it read");
        assert_eq!(c.pending, std::slice::from_ref(&icon), "so it still waits for the result");
        for icon in &c.pending { i.shared.resolver.start(icon, &i.shared.pending) }
        assert!(i.advance(0.0).redraw, "and the window draws again with the result");
    }

    /// Icons whose waker counts its calls.
    fn counted() -> (Icons, Arc<AtomicUsize>) {
        let wakes = Arc::new(AtomicUsize::new(0));
        let w = wakes.clone();
        (Icons::with_sources(Arc::new(move || { w.fetch_add(1, Ordering::SeqCst); }), vec![]), wakes)
    }

    #[test]
    fn on_the_web_the_first_draw_queues_the_work_once_and_wakes_the_window_to_run_it() {
        let runs = Arc::new(AtomicUsize::new(0));
        let r = runs.clone();
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), move || { r.fetch_add(1, Ordering::SeqCst); vec![rect(BLUE, 2)] });
        let (mut i, wakes) = counted();
        Rc::get_mut(&mut i.shared).unwrap().resolver.in_place = true;
        let layers = [IconLayer::deferred(&icon, IconLayout::new())];
        let _ = draw_now(&i, &layers);
        assert_eq!(wakes.load(Ordering::SeqCst), 1, "queuing the work wakes the window");
        let _ = draw_now(&i, &layers);
        assert_eq!((i.shared.pending.borrow().len(), wakes.load(Ordering::SeqCst)), (1, 1), "a second draw queues and wakes nothing more");
        assert_eq!(runs.load(Ordering::SeqCst), 0, "nothing runs during a draw");
        assert!(i.advance(0.0).redraw, "the poll runs the work and asks for a draw");
        assert_eq!((runs.load(Ordering::SeqCst), pixel(&draw_now(&i, &layers).1, 2, 0, 0)), (1, BLUE));
    }

    #[test]
    fn on_the_web_two_windows_run_shared_work_once_and_both_hear_of_it() {
        let runs = Arc::new(AtomicUsize::new(0));
        let r = runs.clone();
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), move || { r.fetch_add(1, Ordering::SeqCst); vec![rect(BLUE, 2)] });
        let ((mut a, _), (mut b, b_wakes)) = (counted(), counted());
        for icons in [&mut a, &mut b] { Rc::get_mut(&mut icons.shared).unwrap().resolver.in_place = true }
        let layers = [IconLayer::deferred(&icon, IconLayout::new())];
        let (_, _) = (draw_now(&a, &layers), draw_now(&b, &layers));
        assert!(a.advance(0.0).redraw, "the first window's poll runs the work");
        assert!(b_wakes.load(Ordering::SeqCst) >= 2, "the second window was woken by the result");
        assert!(b.advance(0.0).redraw, "and draws again");
        assert_eq!(runs.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_result_that_is_there_before_the_draw_needs_no_waiting() {
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), || vec![rect(BLUE, 2)]);
        icon.finish(vec![rect(BLUE, 2)]);
        let (i, wakes) = counted();
        let (c, px) = draw_now(&i, &[IconLayer::deferred(&icon, IconLayout::new())]);
        assert_eq!((pixel(&px, 2, 0, 0), c.pending.len(), wakes.load(Ordering::SeqCst)), (BLUE, 0, 0));
        assert!(icon.take_work().is_some(), "its own work never started");
    }

    #[test]
    fn a_window_that_closes_while_it_waits_does_not_stop_the_others_hearing() {
        let (release, gate) = std::sync::mpsc::channel::<()>();
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), move || { gate.recv().unwrap(); vec![rect(BLUE, 2)] });
        let ((a, _), (b, _)) = (counted(), counted());
        let layers = [IconLayer::deferred(&icon, IconLayout::new())];
        let (_, _) = (draw_now(&a, &layers), draw_now(&b, &layers));
        drop(a);
        release.send(()).unwrap();
        let start = std::time::Instant::now();
        while !b.shared.resolver.done.load(Ordering::SeqCst) {
            assert!(start.elapsed().as_secs() < 5, "the open window was never told");
            std::thread::yield_now();
        }
        assert!(b.advance(0.0).redraw);
    }

    #[test]
    fn a_deferred_icon_in_a_frame_that_does_not_show_starts_nothing() {
        let icon = DeferredIcon::new(Some(vec![rect(RED, 2)]), || vec![rect(BLUE, 2)]);
        let anim = [IconLayer::animation(IconLayout::new(), vec![
            AnimationFrame::new(1000, vec![rect(RED, 2)]),
            AnimationFrame::new(1000, vec![IconLayer::deferred(&icon, IconLayout::new())]),
        ])];
        let (i, _) = counted();
        i.advance(0.0);
        let (c, _) = draw_now(&i, &anim);
        assert!(c.pending.is_empty() && icon.take_work().is_some(), "frame 0 shows: the work does not start");
    }

    #[test]
    fn embedded_icons_are_the_jars_files_with_their_variants() {
        let jar = Jar::open(JAR_PATH).expect("run ./setup.sh first");
        // The checkbox and radio icons come from Jewel's JAR (jewel-icons.txt), not the icons JAR.
        let from_jewel: Vec<&str> = include_str!("../../jewel-icons.txt").lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        for (path, bytes) in embedded::EMBEDDED.iter().filter(|(p, _)| !from_jewel.contains(p)) {
            assert_eq!(jar.bytes(path).as_deref(), Some(*bytes), "{path} is the JAR's file");
        }
        for variant in ["expui/general/settings_dark.svg", "expui/general/settings@20x20.svg", "expui/run/run_stroke.svg", "expui/remoteServers/resumeScaled@2x.png"] {
            assert!(Embedded.bytes(variant).is_some(), "{variant} comes with its icon");
        }
    }

    #[test]
    fn embedded_icons_alone_resolve_the_selected_pin_in_both_themes() {
        // The web and a native build without the icons JAR have only the embedded icons (#654).
        let i = Icons::with_sources(waker(), vec![Box::new(Embedded)]);
        let selected = i.selected_path("expui/general/pin.svg");
        assert_eq!(selected, "expui/general/pinSelected.svg");
        assert_eq!(resolved(&i, &selected, false, 16.0, 1.0, false), "expui/general/pinSelected.svg");
        assert_eq!(resolved(&i, &selected, true, 16.0, 1.0, false), "expui/general/pinSelected_dark.svg");
    }

    #[test]
    fn theme_hints_then_the_patcher_then_the_stroke_patch_an_icon_in_that_order() {
        // Only this order ends blue: the hints turn Actions.Red (#DB5860) red, the patcher turns that
        // red into the palette grey, and the stroke turns the grey into the stroke colour.
        static FILES: &[(&str, &[u8])] = &[("expui/general/add.svg", br##"<svg width="16" height="16"><path fill="#DB5860" d="M0 0h16v16H0z"/></svg>"##)];
        const DATA: ThemeIconData = ThemeIconData { overrides: &[], color_palette: &[("Actions.Red", "#FF0000")] };
        let hints = IconHints::new(false, &DATA, &crate::theme::palette::LIGHT);
        let patcher = SvgPatcher::new().replace_if_matches("fill", "#FF0000", "#6C707E");
        let i = Icons::with_sources(waker(), vec![Box::new(Bundle::new(FILES))]);
        let r = i.source("expui/general/add.svg", false, 16.0, 1.0, Variant::Never, Some(&patcher), Some(&hints), Some([0x35, 0x74, 0xF0, 0xFF])).unwrap();
        let svg = String::from_utf8(r.bytes.to_vec()).unwrap();
        assert!(svg.to_lowercase().contains(r##"fill="#3574f0""##), "{svg}");
    }
}

