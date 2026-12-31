//! Handlers for the keys of a whole window, before anything in it gets them.
//!
//! [`on_window_key`] gives an element a handler that hears each key that goes down in its window: before a popup that takes
//! the keys, a modal's Escape and the control with the focus, and also behind a modal. The menu bar opens on F10 with it, and
//! the inspector takes Escape. Rune has one such hook for a window (`App::on_key_capture`), not one for an element. So
//! [`fonts::app`](super::fonts::app) and [`fonts::runtime`](super::fonts::runtime) set that hook to [`capture`], which calls
//! the handlers of the elements in the window. An app that sets an `on_key_capture` of its own calls [`capture`] from it.
use rune::{Cx, El, KeyEvent, Tx};
use std::any::Any;
use std::cell::RefCell;
use std::rc::{Rc, Weak};

type Handler<S> = Box<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;

/// The handler of an element in the window `window`. The element owns it, so it ends with the element.
struct Entry { window: Option<String>, handler: Weak<dyn Any> }

thread_local! { static HANDLERS: RefCell<Vec<Entry>> = const { RefCell::new(Vec::new()) }; }

/// `el`, with `f` for each key that goes down in its window, wherever the focus is. `f` returns true to take the key: nothing
/// else gets it then. A key that an input method uses doesn't come here.
pub fn on_window_key<S: 'static>(cx: &Cx<S>, el: El, f: impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool + 'static) -> El {
    let handler: Rc<dyn Any> = Rc::new(Box::new(f) as Handler<S>);
    HANDLERS.with_borrow_mut(|all| {
        all.retain(|e| e.handler.strong_count() > 0);
        all.push(Entry { window: cx.window_key().map(str::to_owned), handler: Rc::downgrade(&handler) });
    });
    // Rune drops the element's handlers when the element goes or the view gives it new ones.
    el.on_unmount_any(move |tx| { let _owned = &handler; tx.live_only() })
}

/// Gives the key `ev` to the [`on_window_key`] handlers of the window: `App::on_key_capture` of an app that shows Ruwel's
/// controls. True when one took it.
pub fn capture<S: 'static>(s: &mut S, ev: &KeyEvent, tx: &mut Tx) -> bool {
    let handlers: Vec<_> = HANDLERS.with_borrow(|all| all.iter().filter(|e| e.window.as_deref() == tx.window_key()).filter_map(|e| e.handler.upgrade()).collect());
    handlers.iter().filter_map(|h| h.downcast_ref::<Handler<S>>()).any(|f| f(s, ev, tx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Key, Mods, Runtime, col, el, text_input};

    #[derive(Default)]
    struct St { edit: rune::TextEdit, listens: bool, modal: bool, heard: Vec<Key> }

    fn view(s: &St, cx: &mut Cx<St>) -> El {
        let field = text_input(&s.edit, rune::TextStyle::new(13.0, 400.0)).key("field").w(100.0).on_edit(|s: &mut St| &mut s.edit);
        let mut root = col().w_full().h_full().child(field);
        if s.listens {
            root = root.child(on_window_key(cx, el(), |s: &mut St, k, _| { s.heard.push(k.key.clone()); k.key == Key::Escape }));
        }
        if s.modal { root = root.child(el().key("modal").size(50.0, 50.0).modal(true, |s: &mut St| s.modal = false)) }
        root
    }

    fn escape(rt: &mut Runtime<St>) {
        rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
        rt.frame(0.1);
    }

    /// The element takes Escape before the field with the focus and before an open modal, as long as it is in the window.
    #[test]
    fn an_element_hears_a_key_before_the_focus_and_a_modal_until_it_goes() {
        let mut rt = crate::ruwel::fonts::runtime(St { listens: true, ..St::default() }, view, (200.0, 200.0), Env::new(false, 2.0));
        for _ in 0..3 { rt.frame(0.0); }
        let field = rt.find("field").unwrap();
        rt.pointer_down(field.0, field.1);
        rt.pointer_up(field.0, field.1);
        rt.frame(0.0);
        rt.key(KeyEvent { key: Key::Text("a".into()), mods: Mods::default() });
        escape(&mut rt);
        assert_eq!((rt.state.heard.len(), rt.state.edit.text.as_str(), rt.state.edit.focused), (2, "a", true), "only Escape stops at the element");
        rt.update(|s, _| s.modal = true);
        rt.frame(0.2);
        escape(&mut rt);
        assert_eq!((rt.state.heard.len(), rt.state.modal), (3, true), "the modal stays open");
        rt.update(|s, _| s.listens = false);
        for _ in 0..3 { rt.frame(0.3); }
        escape(&mut rt);
        assert_eq!((rt.state.heard.len(), rt.state.modal), (3, false), "the element is gone, and the modal gets the key");
    }
}
