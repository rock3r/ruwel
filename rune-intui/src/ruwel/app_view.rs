//! What Ruwel asks of Rune in each run of an app's view.
//!
//! - Compose clears the focus when the control that has it leaves. Rune gives the focus to a control near it, unless the view
//!   calls `Cx::no_focus_rescue` each time it runs.
//! - Animated images stand still while the system asks for reduced motion. Rune plays them until something calls
//!   `Tx::set_animated_images_paused`.
//!
//! Rune has no such settings for an app. So [`fonts::app`](super::fonts::app) and [`fonts::runtime`](super::fonts::runtime)
//! give Rune a view of Ruwel's, which does both around the app's own.
//!
//! Rune takes the view as a plain function, which can hold no data, so the app's view is kept elsewhere:
//!
//! - A runtime of `fonts::runtime` keeps it itself, in a [`rune::runtime_slot`]. There can be any number of them.
//! - Rune makes the runtime of an app's window. So [`with_setup`] keeps the app's view in a table, and returns one of
//!   [`SLOTS`] functions, each of which runs its own place of the table. An app has one view, so the table is never full in
//!   practice. If it is, the view goes to Rune as it is, and Ruwel says so on stderr.
//!
//! With the `hot` feature the view of an app's window goes to Rune as it is too, because Rune replaces that function as its
//! code changes. A runtime of `fonts::runtime` has no hot reload, so it is the same in every build.
//!
//! A view that goes to Rune as it is calls [`run`] around what it shows. `run` does the same as Ruwel's view, and adds nothing
//! inside Ruwel's view or another `run`. So the call can stay there in every build.
//!
//! It is also where Ruwel hears that a mouse button went up ([`release`](super::release)).
//!
//! Only a handler can pause the images. So the root that the view returns gets one while the setting and the images differ: a
//! layout handler, which Rune calls after the first layout with it. The root gets no child, as Rune takes none in some
//! elements, and its key and layout stay as they are.
use rune::{App, AppSpec, Cx, El, Env, LayoutHandler, Runtime, Tx};
use std::any::{Any, TypeId};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

type View<S> = fn(&S, &mut Cx<S>) -> El;

/// How many apps with a view of their own there can be for one type of state.
const SLOTS: usize = 32;

thread_local! {
    /// The apps' views (`Vec<View<S>>`) for each type of state `S`.
    static VIEWS: RefCell<HashMap<TypeId, Box<dyn Any>>> = RefCell::default();
}

/// What `view` shows, with what Ruwel asks of Rune in each run of a view. For a view that Rune runs as it is: the view of an app
/// that is built with the `hot` feature, or the view of a runtime that [`fonts::runtime`](super::fonts::runtime) didn't make. Inside a
/// view that has it already, this only runs `view`.
pub fn run<S: 'static>(s: &S, cx: &mut Cx<S>, view: impl FnOnce(&S, &mut Cx<S>) -> El) -> El {
    let inside = setup().borrow().inside;
    if inside { view(s, cx) } else { set_up(s, cx, view) }
}

/// What a runtime knows of the setup of its view.
#[derive(Default)]
struct Setup {
    /// Whether [`set_up`] is running the view.
    inside: bool,
    /// Whether [`set_up`] paused the animated images.
    paused: bool,
    /// Whether the last run of the view, or the one that is running, reduces motion.
    reduced: bool,
    /// Whether a modal popup of Rune's own host is open in this run of the view.
    modal: bool,
    /// What takes the keys of the whole window in this run of the view ([`window_keys`](super::window_keys)).
    window_keys: super::window_keys::Shared,
}

/// How often a tree ran its view. The window and each popup of Rune's own host are trees of their own, and `rune::commit_generation`
/// counts the commits of all of them.
#[derive(Default)]
struct Runs { commit: u64, count: Option<Rc<Cell<u64>>> }

/// Counts this run of the view of a tree, once for each commit.
pub(crate) fn count_run() {
    let runs = rune::runtime_slot(Runs::default, None);
    let mut runs = runs.borrow_mut();
    let commit = rune::commit_generation();
    if runs.count.is_some() && runs.commit == commit { return }
    runs.commit = commit;
    let count = runs.count.get_or_insert_default();
    count.set(count.get() + 1);
}

/// A run of the view of a tree.
#[derive(Debug, Clone)]
pub(crate) struct Run { at: u64, count: Rc<Cell<u64>> }

impl Run {
    /// The run that builds the tree now, or `None` outside a view.
    pub(crate) fn current() -> Option<Run> { rune::runtime_slot(Runs::default, None).borrow().count.clone().map(|count| Run { at: count.get(), count }) }

    /// The last run of the same tree.
    pub(crate) fn last(&self) -> Run { Run { at: self.count.get(), count: self.count.clone() } }

    /// Whether the tree ran its view twice or more since this run.
    pub(crate) fn is_old(&self) -> bool { self.at + 2 <= self.count.get() }
}

/// The [`Setup`] of the runtime whose view is running.
fn setup() -> Rc<RefCell<Setup>> { rune::runtime_slot(Setup::default, None) }

/// Makes the window of the view that is running inert: a modal popup of Rune's own host is open.
pub(crate) fn note_modal() { setup().borrow_mut().modal = true }

/// The [`Setup::window_keys`] of the view that is running.
pub(crate) fn window_keys() -> super::window_keys::Shared { setup().borrow().window_keys.clone() }

/// Whether the view that is running reduces motion, for a component that gets no [`Cx`]. A view that turns
/// it on itself (`Cx::reduced_motion`) counts from its next run.
pub(crate) fn reduced_motion() -> bool { setup().borrow().reduced }

fn set_up<S: 'static>(s: &S, cx: &mut Cx<S>, view: impl FnOnce(&S, &mut Cx<S>) -> El) -> El {
    #[cfg(test)]
    tests::SET_UPS.set(tests::SET_UPS.get() + 1);
    /// Ends `inside`, also when the view panics, as Rune can go on after that.
    struct Inside(Rc<RefCell<Setup>>);
    impl Drop for Inside {
        fn drop(&mut self) { self.0.borrow_mut().inside = false }
    }
    cx.no_focus_rescue();
    count_run();
    super::release::listens::<S>(cx.window_key());
    let setup = setup();
    setup.borrow_mut().inside = true;
    setup.borrow_mut().window_keys = Default::default();
    setup.borrow_mut().modal = false;
    if cx.is_reduced_motion() { setup.borrow_mut().reduced = true }
    let inside = Inside(setup.clone());
    let root = super::shared_popup::named_root::<S>(view(s, cx));
    drop(inside);
    let root = if setup.borrow().modal { root.inert() } else { root };
    super::release::heard::<S>(cx.window_key());
    let reduced = cx.is_reduced_motion();
    setup.borrow_mut().reduced = reduced;
    if reduced == setup.borrow().paused { root } else { pauses_images(root, reduced, setup) }
}

/// `root` with a handler that pauses the animated images, or lets them play. The view runs again after it, and then `root` has
/// no such handler, so the next one is new to Rune and runs too.
fn pauses_images(root: El, paused: bool, setup: Rc<RefCell<Setup>>) -> El {
    let LayoutHandler(pause) = LayoutHandler::any(move |_, tx: &mut Tx| {
        setup.borrow_mut().paused = paused;
        tx.set_animated_images_paused(paused);
    });
    // Rune has three layout handlers for an element. The app's own stay, so this takes one that is free. If the app has all
    // three, the images follow the setting only when the root's layout changes next. The handlers of an `El` are public
    // fields that Rune's documentation leaves out.
    if root.handlers.on_screen_layout.is_none() { return root.on_screen_layout_handler(LayoutHandler(pause)) }
    if root.handlers.on_drawn_layout.is_none() { return root.on_drawn_layout_handler(LayoutHandler(pause)) }
    root.chain_on_layout_handler(LayoutHandler(pause))
}

/// The view that a runtime of [`runtime`] keeps.
struct Kept<S>(View<S>);

/// Runs the view that the runtime keeps.
fn kept<S: 'static>(s: &S, cx: &mut Cx<S>) -> El {
    let view = rune::runtime_slot::<Kept<S>>(|| unreachable!("`runtime` gives the view"), None).borrow().0;
    set_up(s, cx, view)
}

/// The headless runtime of an app that `app` makes of the spec, with [`set_up`] around `view`.
pub(crate) fn runtime<S: 'static>(state: S, view: View<S>, viewport: (f32, f32), env: Env, app: fn(AppSpec<S>) -> App<S>) -> Runtime<S> {
    let mut rt = app(AppSpec::new("", viewport, || unreachable!("`App::init` gives the state"), kept::<S>)).init(move || state).headless_runtime(viewport, env);
    // An app animates only what a handler or a `Tx` asks for. A test also changes the state itself.
    rt.core_mut().motion.motion_needs_cause = false;
    // The runtime's own slots, as in its first commit. Rune's documentation leaves out this way to them.
    let slots = rt.host.companion.scope(0);
    rune::runtime_slot(|| Kept(view), None);
    drop(slots);
    rt
}

/// The function that runs view `N` of the table for the state `S`.
fn slot<S: 'static, const N: usize>(s: &S, cx: &mut Cx<S>) -> El {
    let view = VIEWS.with_borrow(|all| all.get(&TypeId::of::<S>()).and_then(|v| v.downcast_ref::<Vec<View<S>>>()).and_then(|v| v.get(N).copied()));
    set_up(s, cx, view.expect("Rune runs the view on the thread that made the app"))
}

/// The view of an app, with [`set_up`] around it.
pub(crate) fn with_setup<S: 'static>(view: View<S>) -> View<S> {
    if cfg!(feature = "hot") { return view }
    let slots: [View<S>; SLOTS] = [
        slot::<S, 0>, slot::<S, 1>, slot::<S, 2>, slot::<S, 3>, slot::<S, 4>, slot::<S, 5>, slot::<S, 6>, slot::<S, 7>,
        slot::<S, 8>, slot::<S, 9>, slot::<S, 10>, slot::<S, 11>, slot::<S, 12>, slot::<S, 13>, slot::<S, 14>, slot::<S, 15>,
        slot::<S, 16>, slot::<S, 17>, slot::<S, 18>, slot::<S, 19>, slot::<S, 20>, slot::<S, 21>, slot::<S, 22>, slot::<S, 23>,
        slot::<S, 24>, slot::<S, 25>, slot::<S, 26>, slot::<S, 27>, slot::<S, 28>, slot::<S, 29>, slot::<S, 30>, slot::<S, 31>,
    ];
    let at = VIEWS.with_borrow_mut(|all| {
        let views = all.entry(TypeId::of::<S>()).or_insert_with(|| Box::new(Vec::<View<S>>::new())).downcast_mut::<Vec<View<S>>>().expect("the views of S");
        views.iter().position(|v| std::ptr::fn_addr_eq(*v, view)).unwrap_or_else(|| { views.push(view); views.len() - 1 })
    });
    slots.get(at).copied().unwrap_or_else(|| {
        eprintln!("ruwel: more than {SLOTS} apps with a view of their own for {}, so this view has to call ruwel::app_view::run", std::any::type_name::<S>());
        view
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime, VirtualItems, col, el, memo, text};
    use std::cell::Cell;

    thread_local! {
        /// How many times a view was set up on this thread.
        pub(super) static SET_UPS: Cell<usize> = const { Cell::new(0) };
    }

    struct St { clear: bool }

    fn button(key: &str) -> El { el().key(key).size(30.0, 30.0).focusable(true).role("button") }
    // As the view of an app that can run with the `hot` feature.
    fn view(s: &St, cx: &mut Cx<St>) -> El {
        run(s, cx, |s, _| col().size(200.0, 200.0).children(s.clear.then(|| button("clear"))).child(button("next")))
    }
    fn other(_: &St, _: &mut Cx<St>) -> El { text("other").key("other") }

    fn focused(rt: &Runtime<St>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }

    /// Tab to Clear, then Clear goes: where the focus is after.
    fn focus_after_clear(mut rt: Runtime<St>) -> Option<String> {
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(0.0);
        assert_eq!(focused(&rt).as_deref(), Some("clear"));
        rt.update(|s, _| s.clear = false);
        for _ in 0..3 { rt.frame(1.0 / 60.0); }
        focused(&rt)
    }

    /// Focus whose control goes is nowhere after, as in Compose. In a bare Rune runtime it is on the next control.
    #[test]
    fn focus_ends_with_its_control() {
        let env = || Env::new(true, 1.0);
        assert_eq!(focus_after_clear(crate::ruwel::fonts::runtime(St { clear: true }, view, (200.0, 200.0), env())), None);
        // Rune's own view, without `run`.
        let bare = |s: &St, _: &mut Cx<St>| col().size(200.0, 200.0).children(s.clear.then(|| button("clear"))).child(button("next"));
        assert_eq!(focus_after_clear(Runtime::new(St { clear: true }, bare, (200.0, 200.0), env())).as_deref(), Some("next"));
    }

    /// Animated images pause when the system asks for reduced motion, and play again after.
    #[test]
    fn animated_images_pause_under_reduced_motion() {
        let mut rt = crate::ruwel::fonts::runtime(St { clear: true }, view, (200.0, 200.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(!rt.animated_images_paused());
        for reduced in [true, false, true] {
            rt.set_system_reduced_motion(reduced);
            for _ in 0..2 { rt.frame(1.0 / 60.0); }
            assert_eq!(rt.animated_images_paused(), reduced);
        }
    }

    /// Two views for one type of state run side by side, and the same view takes one place however often it is used.
    #[test]
    fn each_view_keeps_its_own_place() {
        let made = [with_setup::<St>(view), with_setup::<St>(other), with_setup::<St>(view)];
        assert!(std::ptr::fn_addr_eq(made[0], made[2]));
        let mut rt = Runtime::new(St { clear: true }, made[1], (200.0, 200.0), Env::new(true, 1.0));
        rt.frame(0.0);
        assert!(rt.find("other").is_some() && rt.find("next").is_none());
    }

    /// A runtime of a view of its own, which shows its number.
    fn numbered<const N: usize>() -> Runtime<St> {
        let mut rt = crate::ruwel::fonts::runtime(St { clear: true }, |_, _| text(N.to_string()).key("number"), (200.0, 200.0), Env::new(true, 1.0));
        rt.frame(0.0);
        rt
    }

    /// 40 runtimes, each with a view of its own.
    fn forty() -> Vec<fn() -> Runtime<St>> {
        macro_rules! all { ($($tens:literal)*) => { vec![$(numbered::<{ $tens }>, numbered::<{ $tens + 1 }>, numbered::<{ $tens + 2 }>, numbered::<{ $tens + 3 }>, numbered::<{ $tens + 4 }>),*] } }
        all!(0 5 10 15 20 25 30 35)
    }

    fn number(rt: &mut Runtime<St>) -> Option<String> {
        rt.update(|s, _| s.clear = !s.clear);
        rt.frame(0.0);
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some("number")).and_then(|e| e.text)
    }

    /// However many views one type of state has, one after the other or at once, each runtime runs its own.
    #[test]
    fn any_number_of_views_run() {
        let mut first = numbered::<99>();
        for (i, make) in forty().into_iter().enumerate() { assert_eq!(number(&mut make()), Some(i.to_string())); }
        let mut at_once: Vec<_> = forty().into_iter().map(|make| make()).collect();
        for (i, rt) in at_once.iter_mut().enumerate() { assert_eq!(number(rt), Some(i.to_string())); }
        assert_eq!(number(&mut first).as_deref(), Some("99"));
    }

    /// The last of 40 runtimes with views of their own has what Ruwel asks of Rune too.
    #[test]
    fn the_last_of_many_views_is_set_up() {
        let _others: Vec<_> = forty().into_iter().map(|make| make()).collect();
        assert_eq!(focus_after_clear(crate::ruwel::fonts::runtime(St { clear: true }, view, (200.0, 200.0), Env::new(true, 1.0))), None);
    }

    /// 40 apps, each with a view of its own: every one runs its own, also when the table is full.
    #[test]
    fn any_number_of_apps_run() {
        fn app_view<const N: usize>(_: &St, _: &mut Cx<St>) -> El { text(N.to_string()).key("number") }
        macro_rules! all { ($($n:literal)*) => { [$(app_view::<$n> as View<St>),*] } }
        let views = all!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39);
        for (i, view) in views.map(with_setup).into_iter().enumerate() {
            let mut rt = Runtime::new(St { clear: true }, view, (200.0, 200.0), Env::new(true, 1.0));
            rt.frame(0.0);
            assert_eq!(number(&mut rt), Some(i.to_string()));
        }
    }

    /// A view that Rune runs as it is, as past the end of the table, is set up by the `run` that it calls.
    #[test]
    fn run_sets_up_a_view_that_nothing_wraps() {
        assert_eq!(focus_after_clear(Runtime::new(St { clear: true }, view, (200.0, 200.0), Env::new(true, 1.0))), None);
        fn app_view<const N: usize>(s: &St, cx: &mut Cx<St>) -> El { run(s, cx, |_, _| text(N.to_string()).key("number")) }
        macro_rules! all { ($($n:literal)*) => { [$(app_view::<$n> as View<St>),*] } }
        let views = all!(0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39);
        for (i, view) in views.map(with_setup).into_iter().enumerate() {
            SET_UPS.set(0);
            let mut rt = Runtime::new(St { clear: true }, view, (200.0, 200.0), Env::new(true, 1.0));
            rt.frame(0.0);
            assert!(SET_UPS.get() > 0, "app {i}");
        }
    }

    /// Each run of a view is set up once, however many `run` calls are in it. A runtime that the view of another runs is set
    /// up too.
    #[test]
    fn a_run_of_a_view_is_set_up_once() {
        thread_local! { static RUNS: Cell<usize> = const { Cell::new(0) }; }
        fn twice(s: &St, cx: &mut Cx<St>) -> El {
            RUNS.set(RUNS.get() + 1);
            run(s, cx, |s, cx| run(s, cx, |_, _| text("twice")))
        }
        let env = || Env::new(true, 1.0);
        let counts = |mut rt: Runtime<St>| {
            for _ in 0..3 { rt.update(|s, _| s.clear = !s.clear); rt.frame(1.0 / 60.0); }
            (SET_UPS.replace(0), RUNS.replace(0))
        };
        SET_UPS.set(0);
        for rt in [Runtime::new(St { clear: true }, twice, (200.0, 200.0), env()), crate::ruwel::fonts::runtime(St { clear: true }, twice, (200.0, 200.0), env()),
                   Runtime::new(St { clear: true }, with_setup::<St>(twice), (200.0, 200.0), env())] {
            let (set_ups, runs) = counts(rt);
            assert!(runs >= 3 && set_ups == runs, "{set_ups} for {runs} runs");
        }
        fn outer(s: &St, cx: &mut Cx<St>) -> El {
            run(s, cx, |_, _| {
                assert_eq!(focus_after_clear(Runtime::new(St { clear: true }, view, (200.0, 200.0), Env::new(true, 1.0))), None);
                text("outer")
            })
        }
        Runtime::new(St { clear: true }, outer, (200.0, 200.0), env()).frame(0.0);
    }

    struct Items;
    impl VirtualItems for Items {
        fn version(&self) -> u64 { 1 }
        fn keys(&self) -> Vec<String> { vec!["one".into(), "two".into()] }
        fn build(&self, key: &str) -> El { text(key.to_owned()).key(key.to_owned()).absolute(0.0, 0.0) }
    }

    /// Whatever root a view returns, animated images pause and play with the setting, and the tree is the one that Rune makes of
    /// the root without Ruwel.
    #[test]
    #[allow(clippy::disallowed_methods)] // An app can use Rune's own `memo`.
    fn every_root_pauses_and_stays_as_it_is() {
        type Roots = [(&'static str, fn() -> El); 7];
        let roots: Roots = [
            ("virtual", || el().key("root").size(200.0, 100.0).virtual_items(Rc::new(Items))),
            ("text", || text("a text").key("root")),
            ("normal", || col().key("root").gap(4.0).child(button("one")).child(button("two"))),
            ("no key", || col().child(button("one"))),
            ("empty", el),
            ("memo", || memo("m", 1, || col().key("root").child(button("one")))),
            ("own handlers", || col().key("root").w_full().h_full().on_layout(|_: &mut usize, _| {}).on_screen_layout(|_: &mut usize, _| {}).child(button("one"))),
        ];
        thread_local! { static ROOT: Cell<fn() -> El> = const { Cell::new(el) }; }
        fn view(s: &usize, cx: &mut Cx<usize>) -> El { run(s, cx, |_, _| ROOT.get()()) }
        fn bare(_: &usize, _: &mut Cx<usize>) -> El { ROOT.get()() }
        let tree = |rt: &Runtime<usize>| rt.elements().into_iter().map(|e| (e.path, e.key, e.role, e.rect)).collect::<Vec<_>>();
        for (name, root) in roots {
            ROOT.set(root);
            let mut rt = crate::ruwel::fonts::runtime(0, view, (200.0, 200.0), Env::new(true, 1.0));
            let mut plain = Runtime::with_text(0, bare, (200.0, 200.0), Env::new(true, 1.0), crate::ruwel::fonts::text_system());
            // Reduced from the start, then off and on, also with nothing but the setting to run the view.
            for (i, reduced) in [true, false, true, true, false, false, true].into_iter().enumerate() {
                for rt in [&mut rt, &mut plain] {
                    rt.set_system_reduced_motion(reduced);
                    for _ in 0..3 { rt.frame(1.0 / 60.0); }
                }
                assert_eq!(rt.animated_images_paused(), reduced, "{name}, step {i}");
                assert_eq!(tree(&rt), tree(&plain), "{name}, step {i}");
            }
        }
    }
}
