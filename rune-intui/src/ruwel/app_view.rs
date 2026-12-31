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
//!   practice. If it is, the view goes to Rune as it is, and has to call [`run`].
//!
//! With the `hot` feature the app's view goes to Rune as it is, because Rune replaces that function as its code changes. Such
//! an app's view calls [`run`] around what it shows. In the other builds `run` adds nothing, so the call can stay there.
use rune::text::TextSystem;
use rune::{Cx, El, Env, Runtime, Tx, el};
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;

type View<S> = fn(&S, &mut Cx<S>) -> El;

/// How many apps with a view of their own there can be for one type of state.
const SLOTS: usize = 32;

thread_local! {
    /// The apps' views (`Vec<View<S>>`) for each type of state `S`.
    static VIEWS: RefCell<HashMap<TypeId, Box<dyn Any>>> = RefCell::default();
}

/// What `view` shows, with what Ruwel asks of Rune in each run of a view. For the view of an app that is built with the `hot`
/// feature; in the other builds, [`fonts::app`](super::fonts::app) has done it, and this only runs `view`.
pub fn run<S>(s: &S, cx: &mut Cx<S>, view: impl FnOnce(&S, &mut Cx<S>) -> El) -> El {
    if cfg!(feature = "hot") { set_up(s, cx, view) } else { view(s, cx) }
}

fn set_up<S>(s: &S, cx: &mut Cx<S>, view: impl FnOnce(&S, &mut Cx<S>) -> El) -> El {
    cx.no_focus_rescue();
    let root = view(s, cx);
    if cx.is_reduced_motion() { pauses_images(root) } else { root }
}

/// `root` with a child of no size that pauses the app's animated images from the frame it mounts in until it goes.
fn pauses_images(root: El) -> El {
    let pause = |paused: bool| move |tx: &mut Tx| { tx.live_only(); tx.set_animated_images_paused(paused) };
    root.child(el().key("ruwel.reduced_motion").absolute(0.0, 0.0).size(0.0, 0.0).role("none").on_mount_any(pause(true)).on_unmount_any(pause(false)))
}

/// The view that a runtime of [`runtime`] keeps.
struct Kept<S>(View<S>);

/// Runs the view that the runtime keeps.
fn kept<S: 'static>(s: &S, cx: &mut Cx<S>) -> El {
    let view = rune::runtime_slot::<Kept<S>>(|| unreachable!("`runtime` gives the view"), None).borrow().0;
    set_up(s, cx, view)
}

/// `Runtime::with_text`, with [`set_up`] around `view`.
pub(crate) fn runtime<S: 'static>(state: S, view: View<S>, viewport: (f32, f32), env: Env, text: TextSystem) -> Runtime<S> {
    if cfg!(feature = "hot") { return Runtime::with_text(state, view, viewport, env, text) }
    let rt = Runtime::with_text(state, kept::<S>, viewport, env, text);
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
    slots.get(at).copied().unwrap_or(view)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime, col, text};

    struct St { clear: bool }

    fn button(key: &str) -> El { el().key(key).size(30.0, 30.0).focusable(true).role("button") }
    // As the view of an app that can run with the `hot` feature. Without it, `run` adds nothing.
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
}
