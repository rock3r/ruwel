//! Subtree memoization with guardrails: [`memo_pure`], [`view_pass`] and the [`Shadow`] check.
//!
//! Rune runs `view` from the root on every commit. `rune::memo::memo(id, version, || ...)` reuses
//! a subtree while `version` stays the same. Used directly, it fails silently in two ways:
//!
//! 1. The closure reads a value that is not in `version`. Rune then reuses a stale subtree.
//! 2. Two memos of one view build share an id. Rune then builds the second one again on every
//!    commit, uncached, and says nothing.
//!
//! Ruwel code calls [`memo_pure`] instead (Clippy rejects a direct `rune::memo::memo` call; see
//! `clippy.toml`). Its `render` is a `fn` pointer, so it can read only `props`, and `props` is
//! the version. In debug builds it panics when an id is used twice in one [`view_pass`].
//! The [`Shadow`] check, in tests, builds the same state again with every memo bypassed and
//! compares the elements and the pixels.
//!
//! See `docs/memo.md` for the guide.
#[cfg(debug_assertions)]
use super::image::async_image_lint as lint;
use rune::El;
use std::cell::Cell;
use std::hash::Hash;

thread_local! {
    /// While true, [`memo_pure`] builds its subtree every time (the [`Shadow`] check).
    static BYPASS: Cell<bool> = const { Cell::new(false) };
}

/// The subtree `render(&props)` returns, keyed `id`, built again only when the hash of `props`
/// (or the window's environment) changes. Otherwise Rune reuses the last build.
///
/// `render` is a function pointer, not a closure, so it cannot read anything outside `props`.
/// Put everything the subtree shows in `props`, the theme included ([`crate::Theme`] hashes its
/// `generation`).
///
/// Handlers inside the subtree are the ones its build made. They must capture only ids or
/// messages, never values that can change, because a reused subtree keeps its old handlers.
///
/// The id must be unique among the `memo_pure` calls of one [`view_pass`]. A `memo_pure` inside
/// another one's `render` is named within it, as in Rune, so the same id under two parents is
/// fine. In debug builds a second use of an id in one pass panics and names this call site.
#[track_caller]
#[allow(clippy::disallowed_methods)]
pub fn memo_pure<P: Hash>(id: impl Into<String>, props: P, render: fn(&P) -> El) -> El {
    let caller = std::panic::Location::caller();
    let id = id.into();
    #[cfg(debug_assertions)]
    let _open = pass::open(&id, caller);
    if BYPASS.get() {
        // What Rune does outside a view: build, then key the root.
        return render(&props).key(id);
    }
    let tracking = super::inspector::is_tracking();
    let visit = super::inspector::note_memo_visit(&id, caller);
    #[cfg(debug_assertions)]
    let (memo, rendered) = ((id.clone(), caller), Cell::new(false));
    let name = super::view_times::measures().then(|| id.clone());
    // A control in the subtree looks different while the inspector shows it in another state.
    let shown = super::interaction::shown();
    let e = rune::memo::memo(id, (&props, tracking, shown), || {
        let _scope = super::inspector::enter_memo_render(visit);
        #[cfg(debug_assertions)]
        {
            rendered.set(true);
            lint::begin();
        }
        let built = match &name {
            Some(name) => super::view_times::timed_at(name, caller, || render(&props)),
            None => render(&props),
        };
        #[cfg(debug_assertions)]
        lint::end(&memo);
        built
    });
    #[cfg(debug_assertions)]
    if !rendered.get() {
        lint::reuse(&memo);
    }
    e
}

/// Runs `build`, the building of one view, as one pass of the duplicate-id check.
///
/// Wrap the body of every `view` function in it. Rows that `El::virtual_rows` builds are built
/// after `view` returns, so wrap each row's build in a pass of its own. Passes nest: an inner
/// pass hides the outer one until it ends. Outside any pass, [`memo_pure`] checks nothing.
/// Release builds check nothing.
pub fn view_pass<R>(build: impl FnOnce() -> R) -> R {
    #[cfg(debug_assertions)]
    let _pass = pass::begin();
    build()
}

/// Runs `f` with every [`memo_pure`] on this thread bypassed: each builds its subtree, uncached.
/// For tests; see [`Shadow`].
pub fn with_memo_bypassed<R>(f: impl FnOnce() -> R) -> R {
    struct Reset(bool);
    impl Drop for Reset {
        fn drop(&mut self) { BYPASS.set(self.0); }
    }
    let _reset = Reset(BYPASS.replace(true));
    f()
}

/// The duplicate-id check: the ids each pass has seen, by full path, and the `memo_pure` calls
/// whose `render` is running, innermost last.
#[cfg(debug_assertions)]
mod pass {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::panic::Location;

    #[derive(Default)]
    pub(super) struct Pass {
        seen: HashMap<String, &'static Location<'static>>,
        open: Vec<String>,
    }

    thread_local! {
        static PASS: RefCell<Option<Pass>> = const { RefCell::new(None) };
    }

    /// Restores the pass that was current before [`begin`].
    pub(super) struct Begun(Option<Pass>);
    impl Drop for Begun {
        fn drop(&mut self) { PASS.set(self.0.take()); }
    }

    pub(super) fn begin() -> Begun { Begun(PASS.replace(Some(Pass::default()))) }

    /// Closes the `memo_pure` that [`open`] opened.
    pub(super) struct Opened(bool);
    impl Drop for Opened {
        fn drop(&mut self) {
            if self.0 {
                PASS.with_borrow_mut(|p| { if let Some(p) = p { p.open.pop(); } });
            }
        }
    }

    /// Records `id`, used at `at`, under the innermost open `memo_pure`, and panics if this pass
    /// has seen that full path before. The panic points at the caller of `memo_pure`.
    #[track_caller]
    pub(super) fn open(id: &str, at: &'static Location<'static>) -> Opened {
        let clash = PASS.with_borrow_mut(|p| {
            let p = p.as_mut()?;
            // Rune's naming: a memo inside another's build is named "parent/id".
            let path = match p.open.last() { Some(parent) => format!("{parent}/{id}"), None => id.to_owned() };
            if let Some(first) = p.seen.get(&path) {
                return Some(Err((path, *first)));
            }
            p.seen.insert(path.clone(), at);
            p.open.push(path);
            Some(Ok(()))
        });
        match clash {
            None => Opened(false),
            Some(Ok(())) => Opened(true),
            Some(Err((path, first))) => panic!(
                "memo_pure id {path:?} is used twice in one view pass: first at {first}, again at {at}. \
                 Rune would build the second one again on every commit, uncached. Give each memo_pure a unique id."
            ),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub use shadow::Shadow;

#[cfg(not(target_arch = "wasm32"))]
mod shadow {
    use super::with_memo_bypassed;
    use rune::Runtime;
    use rune::render::{Gpu, OFFSCREEN_FORMAT, Offscreen, Renderer};
    use rune::wgpu::health::with_error_scopes;

    /// The shadow bypass check, for tests: builds the state a `Runtime` holds a second time with
    /// every [`memo_pure`](super::memo_pure) bypassed, and checks that `Runtime::elements()` and
    /// the rendered pixels are the same as with the memos.
    ///
    /// It catches a memoized subtree whose output is stale: a `props` that leaves out something
    /// the subtree shows, or a `Hash` that leaves out a field. It cannot catch a stale handler:
    /// a handler keeps what it captured when its subtree was built, and the elements and pixels
    /// can match while it still acts on old values. So handlers in memoized subtrees capture only
    /// ids or messages.
    ///
    /// Keep one `Shadow` per `Runtime`: its renderer has uploaded that runtime's glyphs.
    pub struct Shadow {
        gpu: Gpu,
        renderer: Option<(Renderer, Offscreen, bool)>,
    }

    impl Default for Shadow {
        fn default() -> Self { Shadow::new() }
    }

    impl Shadow {
        pub fn new() -> Shadow { Shadow { gpu: Gpu::headless(), renderer: None } }

        /// Checks `rt` as it is now. It commits the view twice, without moving the clock: once
        /// with the memos bypassed, then once more with them, so the runtime carries on as before.
        /// Returns what differs.
        pub fn check<S: 'static>(&mut self, rt: &mut Runtime<S>) -> Result<(), String> {
            check_with(rt, &mut |rt| self.pixels(rt))
        }

        /// The runtime's last frame, drawn headless: tightly packed RGBA8. The popups of Rune's own host follow the window.
        pub(super) fn pixels<S: 'static>(&mut self, rt: &mut Runtime<S>) -> Vec<u8> {
            let (mut pixels, wrong) = self.take(|shadow| shadow.draw(rt));
            if let Some(wrong) = wrong { eprintln!("{wrong}") }
            let popups = crate::ruwel::shared_popup::open(&rt.state);
            if let Some(host) = crate::ruwel::shared_popup::host_in_mut(&mut rt.state) {
                for (key, id) in popups { pixels.extend(host.capture_popup(id).unwrap_or_else(|e| panic!("the popup {key}: {e}")).rgba.iter()) }
            }
            pixels
        }

        /// The picture from `draw`, and what is wrong with it. At times the picture of the window is empty (#881). The text then
        /// has the errors of the graphics device, and what a second copy of the same drawing holds: if that one is right, the
        /// copy failed and not the drawing.
        pub(super) fn take(&mut self, draw: impl FnOnce(&mut Self) -> Vec<u8>) -> (Vec<u8>, Option<String>) {
            let device = self.gpu.device.clone();
            let (pixels, errors) = with_error_scopes(&device, || draw(self));
            let failed = errors.memory.is_some() || errors.internal.is_some() || errors.validation.is_some();
            if !failed && pixels.iter().any(|byte| *byte != 0) { return (pixels, None) }
            let (_, target, _) = self.renderer.as_ref().expect("renderer");
            let mut enc = device.create_command_encoder(&Default::default());
            target.copy(&mut enc);
            self.gpu.queue.submit([enc.finish()]);
            let wrong = format!("the picture of a window: {}; copied again: {}; errors: {errors:?}", colors(&pixels), colors(&target.read(&device)));
            (pixels, Some(wrong))
        }

        /// A drawing that the graphics device refuses.
        #[cfg(test)]
        pub(super) fn refused(&self) {
            use rune::wgpu::{BufferDescriptor, BufferUsages};
            let usage = BufferUsages::MAP_READ | BufferUsages::MAP_WRITE;
            let _ = self.gpu.device.create_buffer(&BufferDescriptor { label: None, size: 4, usage, mapped_at_creation: false });
        }

        pub(super) fn draw<S: 'static>(&mut self, rt: &mut Runtime<S>) -> Vec<u8> {
            let size = ((rt.viewport.0 * rt.env.scale).round() as u32, (rt.viewport.1 * rt.env.scale).round() as u32);
            let format = if rt.srgb_blend() { OFFSCREEN_FORMAT.remove_srgb_suffix() } else { OFFSCREEN_FORMAT };
            let device = &self.gpu.device;
            let stale = self.renderer.as_ref().is_none_or(|(_, t, srgb)| (t.width, t.height) != size || *srgb != rt.srgb_blend());
            if stale {
                let mut renderer = Renderer::new(device, format);
                renderer.set_srgb_blend(rt.srgb_blend());
                self.renderer = Some((renderer, Offscreen::with_format(device, size.0, size.1, format), rt.srgb_blend()));
            }
            let (renderer, target, _) = self.renderer.as_mut().expect("renderer");
            renderer.upload_images(device, &self.gpu.queue, &mut rt.images);
            renderer.set_spatial_nodes(rt.spatial_nodes());
            renderer.prepare(device, &self.gpu.queue, &mut rt.text.atlas, &rt.instances, size);
            let mut enc = device.create_command_encoder(&Default::default());
            renderer.draw(&mut enc, &target.view, rt.clear_color());
            target.copy(&mut enc);
            renderer.submit(&self.gpu.queue, enc);
            target.read(device)
        }
    }

    /// What one comparison found, when the elements are the same.
    enum Same {
        Yes,
        /// Only the pictures differ, and neither is empty. The text says how.
        NotAsDrawn(String),
    }

    /// [`Shadow::check`], with the pictures from `draw`.
    ///
    /// On a busy computer Rune at times draws the same content with a few other pixels (#1124). So
    /// when only the pictures differ, it compares once more. A stale memo is still stale then. An
    /// empty picture is an error at once: why it happens isn't known yet (#881).
    pub(super) fn check_with<S: 'static>(rt: &mut Runtime<S>, draw: &mut dyn FnMut(&mut Runtime<S>) -> Vec<u8>) -> Result<(), String> {
        let Same::NotAsDrawn(_) = compare(rt, draw)? else { return Ok(()) };
        match compare(rt, draw)? { Same::Yes => Ok(()), Same::NotAsDrawn(what) => Err(what) }
    }

    fn compare<S: 'static>(rt: &mut Runtime<S>, draw: &mut dyn FnMut(&mut Runtime<S>) -> Vec<u8>) -> Result<Same, String> {
        // Priming commits first, until the elements stop changing (at most 16): `El::virtual_rows`
        // mounts rows beyond the viewport a part per commit, and can stop a row short until the
        // next one, so both passes start from the same mounted rows. Their number alone can stay
        // the same for a commit in which only the list's height changes. A commit with memos doesn't
        // refresh a stale memo, so this hides nothing the check is for.
        let mut before = elements(rt);
        for _ in 0..16 {
            rt.invalidate();
            rt.frame(0.0);
            let now = elements(rt);
            if now == before { break }
            before = now;
        }
        let (memo_elements, memo_pixels) = (elements(rt), draw(rt));
        rt.invalidate();
        with_memo_bypassed(|| rt.frame(0.0));
        let (fresh_elements, fresh_pixels) = (elements(rt), draw(rt));
        rt.invalidate();
        rt.frame(0.0);
        let mut issues = vec![];
        if memo_elements.len() != fresh_elements.len() {
            issues.push(format!("{} elements with memos, {} without", memo_elements.len(), fresh_elements.len()));
        }
        for (a, b) in memo_elements.iter().zip(&fresh_elements) {
            if a != b {
                issues.push(format!("an element differs.\n  with memos: {a}\n  without:    {b}"));
                break;
            }
        }
        // One level in 255 is not stale. On Linux Rune can draw a text that just changed from its
        // outlines, and draws it from the glyph atlas when it paints it again, which only the pass
        // without memos does. The two differ by one level at the glyphs' edges.
        let far = |(a, b): &(&[u8], &[u8])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 1);
        // Most of a picture is the same, and equal blocks take one memory comparison each. Pixel by
        // pixel, a debug build spent more than half of the check here.
        const BLOCK: usize = 4 * 1024;
        let count = |a: &[u8], b: &[u8]| a.chunks(BLOCK).zip(b.chunks(BLOCK)).filter(|(a, b)| a != b)
            .map(|(a, b)| a.chunks(4).zip(b.chunks(4)).filter(far).count()).sum::<usize>();
        let differ = count(&memo_pixels, &fresh_pixels);
        if differ > 0 || memo_pixels.len() != fresh_pixels.len() {
            // A picture of one colour is a failed drawing, not a stale memo.
            let again = count(&memo_pixels, &draw(rt));
            issues.push(format!("{differ} of {} pixels differ; with memos: {}; without: {}; drawn again with memos, {again} differ from the first time",
                memo_pixels.len() / 4, colors(&memo_pixels), colors(&fresh_pixels)));
        }
        if issues.is_empty() { return Ok(Same::Yes) }
        let empty = |pixels: &[u8]| pixels.chunks(4).all(|p| p == &pixels[..4]);
        let only_drawn = memo_elements == fresh_elements && !empty(&memo_pixels) && !empty(&fresh_pixels);
        let what = format!("a memoized subtree is stale: {}", issues.join("; "));
        if only_drawn { Ok(Same::NotAsDrawn(what)) } else { Err(what) }
    }

    /// How many colours an RGBA8 picture has, and the first one.
    pub(super) fn colors(pixels: &[u8]) -> String {
        let all: std::collections::HashSet<&[u8]> = pixels.chunks(4).collect();
        format!("{} colours from {:?}", all.len(), pixels.get(..4).unwrap_or_default())
    }

    /// Every element as text, in tree order.
    /// The elements as text, without `memo`: Rune reports there the memo an element sits in, which
    /// is `None` when every memo is bypassed, so it differs by design.
    fn elements<S: 'static>(rt: &Runtime<S>) -> Vec<String> {
        let mut all = rt.elements();
        for (key, rect, tree) in crate::ruwel::shared_popup::trees(&rt.state) { crate::ruwel::shared_popup::add_to_window(&mut all, key.as_str(), rect, tree) }
        all.into_iter().map(|e| format!("{:?}", rune::ElementInfo { memo: None, ..e })).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Color, Cx, Env, Runtime, col, el, text};
    use std::hash::Hasher;

    /// The message of the panic `f` raises.
    fn panic_of(f: impl FnOnce() + std::panic::UnwindSafe) -> String {
        let err = std::panic::catch_unwind(f).expect_err("expected a panic");
        err.downcast_ref::<String>().cloned().or_else(|| err.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
    }

    fn leaf(n: &u32) -> El { text(format!("leaf {n}")) }
    fn parent(n: &u32) -> El { col().child(memo_pure("child", *n, leaf)) }

    #[test]
    #[cfg(debug_assertions)]
    fn a_duplicate_id_in_one_pass_panics_and_names_the_call_site() {
        let line = line!() + 4;
        let msg = panic_of(|| {
            view_pass(|| {
                let _a = memo_pure("row", 1u32, leaf);
                let _b = memo_pure("row", 2u32, leaf);
            });
        });
        assert!(msg.contains("\"row\" is used twice in one view pass"), "{msg}");
        assert!(msg.contains(&format!("first at {}:{}:", file!(), line - 1)), "names the first call site: {msg}");
        assert!(msg.contains(&format!("again at {}:{}:", file!(), line)), "names the second call site: {msg}");
    }

    #[test]
    fn the_same_id_under_two_parents_is_fine() {
        view_pass(|| {
            let _a = memo_pure("a", 1u32, parent);
            let _b = memo_pure("b", 2u32, parent);
        });
    }

    #[test]
    fn each_pass_starts_empty_and_passes_nest() {
        for _ in 0..2 { view_pass(|| { let _ = memo_pure("row", 1u32, leaf); }); }
        view_pass(|| {
            let _ = memo_pure("row", 1u32, leaf);
            // A virtual row's own pass, built while the view's pass is open.
            view_pass(|| { let _ = memo_pure("row", 2u32, leaf); });
        });
    }

    #[test]
    fn outside_a_pass_nothing_is_checked() {
        let _a = memo_pure("row", 1u32, leaf);
        let _b = memo_pure("row", 1u32, leaf);
    }

    /// A label whose `Hash` leaves the text out: a deliberate bug the shadow check must catch.
    struct Label { id: u32, text: String }
    impl Hash for Label {
        fn hash<H: Hasher>(&self, h: &mut H) { self.id.hash(h) }
    }

    fn label(l: &Label) -> El { text(l.text.clone()).color(Color::WHITE) }

    struct S { text: String, broken: bool }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        view_pass(|| {
            let shown = if s.broken { Label { id: 1, text: s.text.clone() } } else { Label { id: s.text.len() as u32, text: s.text.clone() } };
            col().w_full().h_full().fill(Color::BLACK).child(memo_pure("label", shown, label)).child(el().size(4.0, 4.0))
        })
    }

    fn runtime(broken: bool) -> Runtime<S> {
        let mut rt = crate::ruwel::fonts::runtime(S { text: "one".into(), broken }, view, (80.0, 24.0), Env::new(false, 1.0));
        rt.frame(0.0);
        rt
    }

    #[test]
    fn the_shadow_check_catches_a_hash_that_leaves_a_field_out() {
        let mut rt = runtime(true);
        let mut shadow = Shadow::new();
        shadow.check(&mut rt).expect("the first build is fresh");
        rt.update(|s, _| s.text = "two".into());
        rt.frame(1.0 / 60.0);
        let err = shadow.check(&mut rt).expect_err("the memo kept \"one\"");
        assert!(err.contains("an element differs") && err.contains("pixels differ") && err.contains("drawn again with memos, 0 differ"), "{err}");
    }

    /// A stale memo whose elements are the same, such as one with an old shape: each picture without memos differs.
    #[test]
    fn a_picture_that_always_differs_without_memos_is_a_stale_memo() {
        let (mut rt, mut pictures, mut drawn) = (runtime(false), Shadow::new(), 0);
        let err = shadow::check_with(&mut rt, &mut |rt| {
            let mut pixels = pictures.pixels(rt);
            // A comparison draws three pictures here, and the second is the one without memos.
            if drawn % 3 == 1 { pixels[..4].fill(99); }
            drawn += 1;
            pixels
        }).expect_err("stale");
        assert!(err.contains("1 of 1920 pixels differ") && !err.contains("an element differs") && drawn == 6, "{err}, {drawn} pictures");
    }

    /// Rune at times draws the same content with a few other pixels (#1124). One such picture is not
    /// a stale memo, wherever it comes. An empty picture still fails (#881).
    #[test]
    fn one_picture_that_differs_is_not_a_stale_memo() {
        for odd in 0..3 {
            for (change, ok) in [(0..4, true), (0..usize::MAX, false)] {
                let (mut rt, mut pictures, mut drawn) = (runtime(false), Shadow::new(), 0);
                let found = shadow::check_with(&mut rt, &mut |rt| {
                    let mut pixels = pictures.pixels(rt);
                    if drawn == odd { let end = change.end.min(pixels.len()); pixels[change.start..end].fill(99); }
                    drawn += 1;
                    pixels
                });
                // The third picture of a comparison is drawn only when the first two differ.
                assert_eq!(found.is_ok(), ok || odd == 2, "picture {odd}, {change:?}: {found:?}");
            }
        }
    }

    /// The next empty picture tells whether the copy, the drawing or the graphics device failed (#881).
    #[test]
    fn an_empty_picture_says_why() {
        let (mut rt, mut shadow) = (runtime(false), Shadow::new());
        let (right, wrong) = shadow.take(|shadow| shadow.draw(&mut rt));
        assert!(right.iter().any(|byte| *byte != 0) && wrong.is_none(), "{wrong:?}");
        let colors = shadow::colors(&right);

        // The drawing is right, and its copy is empty.
        let empty = vec![0; right.len()];
        let (got, wrong) = shadow.take(|shadow| { shadow.draw(&mut rt); empty.clone() });
        let wrong = wrong.expect("an empty picture");
        assert!(got == empty && wrong.starts_with(&format!("the picture of a window: 1 colours from [0, 0, 0, 0]; copied again: {colors}; ")), "{wrong}");

        // The graphics device refuses something, and the picture is right all the same.
        let (got, wrong) = shadow.take(|shadow| { shadow.refused(); shadow.draw(&mut rt) });
        let wrong = wrong.expect("an error of the graphics device");
        assert!(got == right && wrong.contains("validation: Some("), "{wrong}");
    }

    #[test]
    fn the_shadow_check_passes_a_correct_hash() {
        let mut rt = runtime(false);
        let mut shadow = Shadow::new();
        rt.update(|s, _| s.text = "three".into());
        rt.frame(1.0 / 60.0);
        shadow.check(&mut rt).expect("fresh");
        assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("three")));
    }
}
