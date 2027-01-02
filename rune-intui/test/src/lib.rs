//! Tests an app that uses Ruwel, with no window, no display and no GPU. See `docs/testing-apps.md`.
//!
//! ```
//! use rune::{Cx, El, col};
//! use ruwel::{ButtonKind, HasIx, Ix, Theme, button};
//! use ruwel_test::{TestWindow, role};
//!
//! #[derive(Default)]
//! struct App { ix: Ix, saved: bool }
//! impl HasIx for App {
//!     fn ix(&self) -> &Ix { &self.ix }
//!     fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
//! }
//! fn view(app: &App, _: &mut Cx<App>) -> El {
//!     col().w_full().h_full().child(button(app, &Theme::light(), "save", "Save", ButtonKind::Default, !app.saved, |app: &mut App| app.saved = true))
//! }
//!
//! let mut ui = TestWindow::new(400.0, 300.0).open(App::default(), view);
//! ui.click(role("button", "Save"));
//! assert!(ui.rt.state.saved);
//! assert!(ui.get("save").is("disabled"));
//! ```
mod find;
mod keys;
pub mod pictures;
mod popups;
mod snapshot;

pub use find::{Element, Find, key, role, text};

use rune::clipboard::MemoryClipboard;
use rune::{App, AppSpec, Cx, El, ElementInfo, Env, KeyEvent, Mods, PhysicalInput, PointerButton, Runtime, Tx};
use ruwel::layout_lint::{AllowEntry, LintLedger, Scope, Violation, lint_runtime, lint_tree, load_allowances};
use std::any::Any;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const FRAME: f64 = 1.0 / 60.0;
/// The window is still when this many frames in a row had nothing to do.
const STILL_FRAMES: usize = 3;
/// A timer that ends this soon is a part of what happens now, as an animation that draws its own frames is.
const SOON: Duration = Duration::from_millis(100);
/// How long a window may take to come to rest.
const LIMIT: f64 = 10.0;
/// How long an action runs while endless motion is allowed.
const ENDLESS: f64 = 0.5;
/// Two clicks closer than this are a double click.
const CLICK_GAP: f64 = 0.6;
/// The wall clock starts here in each test: 2026-01-01, 00:00 UTC.
const START: Duration = Duration::from_secs(1_767_225_600);

/// The window that a test opens: its size in points, its scale, its theme, and how its layout is checked.
#[derive(Clone, Debug)]
pub struct TestWindow { size: (f32, f32), scale: f32, dark: bool, lint: bool, allowed: Option<PathBuf> }

impl TestWindow {
    /// A window of this size in points, at scale 2, on a system with the light theme.
    pub fn new(width: f32, height: f32) -> Self { Self { size: (width, height), scale: 2.0, dark: false, lint: true, allowed: None } }

    /// The device pixels in a point: 1 or 2 on most displays.
    pub fn scale(mut self, scale: f32) -> Self { self.scale = scale; self }

    /// The system has the dark theme. A view reads this as `cx.env().system_dark`. An app that keeps its theme in
    /// its state gets it from there.
    pub fn dark(mut self) -> Self { self.dark = true; self }

    /// The file of the layout problems that the app allows, from the folder of the package: `tests/allowed_lint.json`.
    pub fn allowed_lint(mut self, file: impl AsRef<Path>) -> Self { self.allowed = Some(package().join(file)); self }

    /// Doesn't check the layout.
    pub fn without_lint(mut self) -> Self { self.lint = false; self }

    /// Opens a view with its state.
    #[track_caller]
    pub fn open<S: 'static>(self, state: S, view: fn(&S, &mut Cx<S>) -> El) -> Ui<S> {
        self.open_with(state, view, |rt| rt)
    }

    /// Opens a view, on a runtime that `set_up` changes before the first frame. For a keymap: `|rt| rt.with_keymap(keys)`.
    #[track_caller]
    pub fn open_with<S: 'static>(self, state: S, view: fn(&S, &mut Cx<S>) -> El, set_up: impl FnOnce(Runtime<S>) -> Runtime<S>) -> Ui<S> {
        // An app makes its state with a plain function, which can hold no data.
        thread_local! { static STATE: RefCell<Option<Box<dyn Any>>> = const { RefCell::new(None) } }
        fn state_of_the_test<S: 'static>() -> S { *STATE.take().and_then(|state| state.downcast().ok()).expect("the state of the test") }
        STATE.set(Some(Box::new(state)));
        let app = ruwel::fonts::app(AppSpec::new("", self.size, state_of_the_test::<S>, view));
        self.open_app_with(app, set_up)
    }

    /// Opens an app, made with `ruwel::fonts::app`: its own state, setup, `poll`, keymap and view. The size is the
    /// test's. `App::on_ready` doesn't run.
    #[track_caller]
    pub fn open_app<S: 'static>(self, app: App<S>) -> Ui<S> { self.open_app_with(app, |rt| rt) }

    #[track_caller]
    fn open_app_with<S: 'static>(self, app: App<S>, set_up: impl FnOnce(Runtime<S>) -> Runtime<S>) -> Ui<S> {
        let mut rt = app.headless_runtime(self.size, Env::new(self.dark, self.scale));
        ruwel::popup::headless_host(&mut rt);
        self.start(set_up(rt))
    }

    #[track_caller]
    fn start<S: 'static>(self, mut rt: Runtime<S>) -> Ui<S> {
        // What differs between computers and between runs.
        ruwel::caret::set_blink(false);
        rt.set_system_caret_blink(None);
        rt.set_languages(["en-US"]);
        rt.set_wall_time(SystemTime::UNIX_EPOCH + START);
        let clipboard = rune::clipboard::memory();
        rt.use_clipboard(&clipboard);
        let allowed = self.lint.then(|| self.allowed.map_or_else(Vec::new, |file| load_allowances(&file).unwrap_or_else(|e| panic!("{e}"))));
        let popups = popups::Popups::new(&rt, &clipboard);
        let mut ui = Ui { rt, popups, clipboard, allowed, endless: false, last_click: None };
        ui.settle();
        ui
    }
}

/// The folder of the package under test. Cargo sets it when it runs the tests.
fn package() -> PathBuf { std::env::var_os("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_default() }

/// An open window. Each action comes to rest before it returns, and then the layout is checked.
///
/// Popups and menus are windows of their own, as in the app, and everything here finds what is in them too.
pub struct Ui<S: 'static> {
    /// Rune's runtime, for all that isn't here: `ui.rt.state` is the app's state. After a direct change, call [`Ui::settle`].
    pub rt: Runtime<S>,
    popups: popups::Popups,
    clipboard: MemoryClipboard,
    /// What the layout check allows. Without a list, there is no check.
    allowed: Option<Vec<AllowEntry>>,
    endless: bool,
    last_click: Option<f64>,
}

impl<S: 'static> Ui<S> {
    // ----- Time -----

    /// Runs frames until nothing moves and nothing is left to do, and checks the layout. A timer that ends later
    /// stays: [`Ui::advance`] gets there. Each action does this, so a test needs it only after a change through `rt`.
    ///
    /// Panics when the window is not at rest after 10 seconds of its clock.
    #[track_caller]
    pub fn settle(&mut self) {
        let start = self.rt.clock();
        let mut still = 0;
        while still < STILL_FRAMES {
            let time = self.rt.clock() - start;
            if self.endless && time >= ENDLESS && (self.popups_fit() || time >= 2.0 * ENDLESS) { break }
            assert!(time < LIMIT, "{}", self.restless());
            self.frame(FRAME);
            still = if self.busy() { 0 } else { still + 1 };
        }
        self.lint();
    }

    fn busy(&self) -> bool { self.rt.animating() || self.rt.stale() || self.next_wake().is_some_and(|wake| wake < SOON) }

    fn next_wake(&self) -> Option<Duration> { self.rt.next_wake().into_iter().chain(self.popups_wait()).min() }

    fn restless(&self) -> String {
        let moving: Vec<String> = popups::elements(&self.rt).iter().filter(|e| e.moving || e.loop_phase.is_some()).map(find::describe).collect();
        let what = if moving.is_empty() { "No element moves, but the app asks for a new frame again and again".to_owned() } else { format!("These still move:\n  {}", moving.join("\n  ")) };
        format!("the window is not at rest after {LIMIT} seconds of its clock. {what}\nFor a motion that has no end, such as a progress spinner, call ui.allow_endless_motion(true)")
    }

    /// While on, an action runs for half a second instead of until nothing moves, and until each popup has the size of
    /// its content. For a window that shows a motion without an end, such as a progress spinner.
    pub fn allow_endless_motion(&mut self, on: bool) { self.endless = on }

    /// Moves the clock on by `seconds`, for a tooltip, a timer or the middle of an animation. It stops there also
    /// when something still moves, and checks the layout only when nothing does.
    #[track_caller]
    pub fn advance(&mut self, seconds: f64) {
        self.pass(seconds);
        if self.endless || !self.busy() { self.lint() }
    }

    fn pass(&mut self, seconds: f64) {
        let end = self.rt.clock() + seconds;
        loop {
            let left = end - self.rt.clock();
            if left <= 1e-9 { return }
            // As a window does, sleep while nothing moves until the next timer. The last frame of the sleep is a short
            // one, because a motion that starts in it moves on by that frame.
            let sleep = if self.busy() { 0.0 } else { self.next_wake().map_or(left, |wake| wake.as_secs_f64().min(left)) - FRAME };
            self.frame(if sleep > FRAME { sleep } else { left.min(FRAME) });
        }
    }

    // ----- The pointer -----

    /// Clicks the middle of the part of an element that is in view. `find` is a key, [`role`], [`text`] or a point.
    #[track_caller]
    pub fn click(&mut self, find: impl Into<Find>) { self.click_with("", find) }

    /// Clicks with modifiers held, such as `"shift"` or `"mod"`. See [`Ui::press`].
    #[track_caller]
    pub fn click_with(&mut self, mods: &str, find: impl Into<Find>) {
        let (at, mods) = (self.point(&find.into()), keys::mods(mods));
        self.button(at, PointerButton::Primary, mods);
    }

    #[track_caller]
    pub fn right_click(&mut self, find: impl Into<Find>) {
        let at = self.point(&find.into());
        self.button(at, PointerButton::Secondary, Mods::NONE);
    }

    #[track_caller]
    pub fn double_click(&mut self, find: impl Into<Find>) {
        let at = self.point(&find.into());
        self.wait_for_a_new_click();
        self.press_and_release(at, PointerButton::Primary);
        self.pass(0.1);
        self.press_and_release(at, PointerButton::Primary);
        self.clicked();
    }

    /// Moves the pointer to an element, and leaves it there. For a tooltip, call [`Ui::advance`] after it.
    #[track_caller]
    pub fn hover(&mut self, find: impl Into<Find>) {
        let at = self.point(&find.into());
        self.pointer_to(at);
        self.settle();
    }

    /// Presses the middle of an element, moves the pointer by `dx` and `dy` points in a few steps, and lets go.
    #[track_caller]
    pub fn drag(&mut self, find: impl Into<Find>, dx: f32, dy: f32) {
        const STEPS: u8 = 8;
        let (x, y) = self.point(&find.into());
        self.wait_for_a_new_click();
        self.pointer_to((x, y));
        self.frame(FRAME);
        self.pointer_button((x, y), PointerButton::Primary, true);
        self.frame(FRAME);
        for step in 1..=STEPS {
            let part = f32::from(step) / f32::from(STEPS);
            self.pointer_to((x + dx * part, y + dy * part));
            self.frame(FRAME);
        }
        self.pointer_button((x + dx, y + dy), PointerButton::Primary, false);
        self.clicked();
    }

    /// Drags files from another app over the middle of an element, and drops them there.
    #[track_caller]
    pub fn drop_files(&mut self, find: impl Into<Find>, files: impl IntoIterator<Item = impl Into<PathBuf>>) {
        let (at, files) = (self.point(&find.into()), files.into_iter().map(Into::into).collect::<Vec<_>>());
        self.files_over(at, files.clone());
        self.frame(FRAME);
        self.files_dropped(at, files);
        self.settle();
    }

    /// Turns the wheel over an element, by points: a positive `dy` shows what is further down, and a positive `dx`
    /// what is further right.
    #[track_caller]
    pub fn wheel(&mut self, find: impl Into<Find>, dx: f32, dy: f32) {
        let at = self.point(&find.into());
        self.pointer_to(at);
        self.pointer_wheel(at, -dx, -dy);
        self.settle();
    }

    #[track_caller]
    fn button(&mut self, at: (f32, f32), button: PointerButton, mods: Mods) {
        self.wait_for_a_new_click();
        self.rt.physical_input(PhysicalInput::Modifiers(mods));
        self.press_and_release(at, button);
        self.rt.physical_input(PhysicalInput::Modifiers(Mods::NONE));
        self.clicked();
    }

    fn press_and_release(&mut self, at: (f32, f32), button: PointerButton) {
        self.pointer_to(at);
        self.frame(FRAME);
        self.pointer_button(at, button, true);
        self.frame(FRAME);
        self.pointer_button(at, button, false);
        self.frame(FRAME);
    }

    /// Two clicks of a test are two single clicks.
    fn wait_for_a_new_click(&mut self) {
        if let Some(last) = self.last_click { self.pass(last + CLICK_GAP - self.rt.clock()) }
    }

    #[track_caller]
    fn clicked(&mut self) {
        self.last_click = Some(self.rt.clock());
        self.settle();
    }

    // ----- The keyboard -----

    /// Presses keys and lets go of them: `"enter"`, `"shift+tab"`, `"mod+c"`. The names are those of an action's
    /// shortcuts. `mod` is ⌘ on macOS and Ctrl elsewhere.
    #[track_caller]
    pub fn press(&mut self, keys: &str) {
        let event = keys::event(keys);
        self.stroke(event);
        self.settle();
    }

    /// Types into what has the focus.
    #[track_caller]
    pub fn type_text(&mut self, text: &str) {
        for c in text.chars() { self.stroke(keys::typed(c)) }
        self.settle();
    }

    fn stroke(&mut self, event: KeyEvent) {
        self.rt.physical_input(PhysicalInput::Modifiers(event.mods));
        self.rt.key(event.clone());
        self.frame(FRAME);
        self.rt.key_up(event);
        self.rt.physical_input(PhysicalInput::Modifiers(Mods::NONE));
        self.frame(FRAME);
    }

    // ----- The app -----

    /// Changes the state as the app itself does: `ui.update(|app, tx| tx.focus("name", false))`.
    #[track_caller]
    pub fn update(&mut self, change: impl FnOnce(&mut S, &mut Tx)) {
        self.rt.update(change);
        self.settle();
    }

    /// The text on the clipboard. Each window has a clipboard of its own, never the one of the computer.
    pub fn clipboard(&self) -> Option<String> { self.clipboard.text().map(|text| text.to_string()) }

    // ----- What the window shows -----

    /// The one element that `find` describes. Panics when there is none, or more than one, and says what there is.
    #[track_caller]
    pub fn get(&self, find: impl Into<Find>) -> Element {
        let find = find.into();
        match find::one(self, &find) { Ok(info) => find::element(self, info), Err(why) => panic!("{why}") }
    }

    /// All the elements that `find` describes, in the order of the tree.
    pub fn all(&self, find: impl Into<Find>) -> Vec<Element> {
        find::all(self, &find.into()).into_iter().map(|info| find::element(self, info)).collect()
    }

    /// The texts that the window and its popups show, in the order of the tree.
    pub fn texts(&self) -> Vec<String> { live(self).into_iter().filter_map(|e| e.text).collect() }

    /// Whether there is such an element.
    pub fn has(&self, find: impl Into<Find>) -> bool { !find::all(self, &find.into()).is_empty() }

    /// The key of the element with the focus, or of the closest element with a key around it. A text field has its
    /// key around the part that takes the focus. The content of a scrollable container is passed over: the container has the key.
    pub fn focused(&self) -> Option<String> {
        let elements = popups::elements(&self.rt);
        let mut at = elements.iter().find(|e| e.focused && !e.exiting);
        while let Some(e) = at {
            if e.key.is_some() && e.role != "presentation" { return e.key.clone() }
            at = e.parent.map(|i| &elements[i]);
        }
        None
    }

    /// What a screen reader gets, as text: one line for each element, with its role, name, key, value and states.
    pub fn tree(&self) -> String { snapshot::tree(&self.accessibility()) }

    /// Compares [`Ui::tree`] with `tests/snapshots/<name>.txt` in the package. With `RUWEL_UPDATE_SNAPSHOTS=1` in
    /// the environment, it writes the file instead. Without it, a file that is not there is a failure.
    #[track_caller]
    pub fn assert_snapshot(&self, name: &str) {
        let update = std::env::var_os("RUWEL_UPDATE_SNAPSHOTS").is_some_and(|on| on == "1");
        if let Err(why) = snapshot::check(&package().join("tests/snapshots").join(format!("{name}.txt")), &self.tree(), update) { panic!("{why}") }
    }

    /// Checks what the window gives to people who use a screen reader or a keyboard, or who need a good contrast.
    /// `docs/testing-apps.md` has the rules. The problems that the app allows are in the file of
    /// [`TestWindow::allowed_lint`]. It presses Tab until the focus comes round, so the focus can be elsewhere afterwards.
    #[track_caller]
    pub fn check_accessibility(&mut self) {
        let problems = self.accessibility_problems();
        self.judge(problems, "the window has accessibility problems (docs/testing-apps.md in Ruwel explains the rules)");
    }

    #[track_caller]
    fn lint(&mut self) {
        if self.allowed.is_none() { return }
        let mut problems = lint_runtime(&self.rt, self.rt.viewport());
        problems.extend(self.popup_problems(lint_tree));
        self.judge(problems, "the layout has problems (docs/LAYOUT_LINT.md in Ruwel explains the rules)")
    }

    /// Fails with the problems that the app doesn't allow.
    #[track_caller]
    fn judge(&self, problems: Vec<Violation>, heading: &str) {
        let mut ledger = LintLedger::new(self.allowed.as_deref().unwrap_or_default(), Scope::App);
        let found: Vec<String> = problems.iter().filter(|v| !ledger.judge(None, "", v).ok)
            .map(|v| format!("{}: {} (path {}, {:.1} pt): {}", v.rule, v.key, v.path, v.overflow_pt, v.detail)).collect();
        assert!(found.is_empty(), "{heading}:\n  {}", found.join("\n  "));
    }

    #[track_caller]
    fn point(&self, find: &Find) -> (f32, f32) {
        match find::point(self, find) { Ok(at) => at, Err(why) => panic!("{why}") }
    }
}

/// Whether a user can point at this place: it is in the window or in one of its popups.
fn on_screen<S: 'static>(rt: &Runtime<S>, (x, y): (f32, f32)) -> bool {
    let (w, h) = rt.viewport();
    let within = |[left, top, width, height]: [f32; 4]| x >= left && y >= top && x < left + width && y < top + height;
    within([0.0, 0.0, w, h]) || rt.popup_paints().iter().any(|popup| !popup.exiting && within(popup.rect)) || popups::at(rt, (x, y))
}

/// The elements that are there: without those that only play the end of their life.
fn live<S: 'static>(ui: &Ui<S>) -> Vec<ElementInfo> { popups::elements(&ui.rt).into_iter().filter(|e| !e.exiting).collect() }
