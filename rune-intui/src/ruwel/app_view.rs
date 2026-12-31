//! What Ruwel asks of Rune in each run of an app's view.
//!
//! - Compose clears the focus when the control that has it leaves. Rune gives the focus to a control near it, unless the view
//!   calls `Cx::no_focus_rescue` each time it runs.
//! - Animated images stand still while the system asks for reduced motion. Rune plays them until something calls
//!   `Tx::set_animated_images_paused`.
//!
//! Rune has no such settings for an app. So [`fonts::app`](super::fonts::app) and [`fonts::runtime`](super::fonts::runtime)
//! give Rune the view through [`with_setup`], which does both.
//!
//! Rune takes the view as a plain function, which can hold no data. So `with_setup` keeps the app's view in a table, and
//! returns one of a fixed number of functions, each of which runs its own place of the table.
//!
//! With the `hot` feature the app's view goes to Rune as it is, because Rune replaces that function as its code changes. Such
//! an app's view calls [`run`] around what it shows. In the other builds `run` adds nothing, so the call can stay there.
use rune::{Cx, El, Tx, el};
use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;

type View<S> = fn(&S, &mut Cx<S>) -> El;

/// How many views there can be for one type of state.
const SLOTS: usize = 32;

thread_local! {
    /// The views (`Vec<View<S>>`) for each type of state `S`.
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

/// The function that runs view `N` for the state `S`.
fn slot<S: 'static, const N: usize>(s: &S, cx: &mut Cx<S>) -> El {
    let view = VIEWS.with_borrow(|all| all.get(&TypeId::of::<S>()).and_then(|v| v.downcast_ref::<Vec<View<S>>>()).and_then(|v| v.get(N).copied()));
    set_up(s, cx, view.expect("Rune runs the view on the thread that made the app"))
}

/// `view`, with [`set_up`] around it.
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
    assert!(at < SLOTS, "one type of state has more than {SLOTS} views");
    slots[at]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, KeyEvent, Mods, Runtime, col, text};

    struct St { clear: bool }

    fn button(key: &str) -> El { el().key(key).size(30.0, 30.0).focusable(true).role("button") }
    fn view(s: &St, _: &mut Cx<St>) -> El { col().size(200.0, 200.0).children(s.clear.then(|| button("clear"))).child(button("next")) }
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
        assert_eq!(focus_after_clear(Runtime::new(St { clear: true }, view, (200.0, 200.0), env())).as_deref(), Some("next"));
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
}
