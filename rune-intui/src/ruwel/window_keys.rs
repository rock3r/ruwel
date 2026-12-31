//! Handlers for the keys of a whole window, before the focused control, a popup and a modal get them. The menu bar opens on F10
//! with one, and the inspector takes Escape with one.
//!
//! Such a handler is a Rune key layer (`El::key_layer`) on an element of its own, which a modal leaves alone
//! (`El::modal_exempt`). Rune gives the keys to one layer only: the last one in the tree. So the layer that gets a key runs the
//! handlers of all of them, in the order in which the view made them, until one takes the key.
//!
//! Rune gives no key to a layer in an `El::inert` part. But a handler cannot ask Rune whether its part is inert. So with two
//! layers in a window, the active one also runs the handler of the inert one. An app with a second menu bar in an inert part
//! leaves that bar out of its view, or disables its menus.
//!
//! A key layer of a popup, or of the app, gets no key while one of these comes after it in the tree. So have the layer in the
//! tree only while its handler can take a key.
use super::popup::KeyHandler;
use rune::{El, KeyEvent, Tx, el};
use std::any::Any;
use std::cell::RefCell;
use std::rc::Rc;

/// The handlers that one run of a view made, each a [`KeyHandler`] of the app's state, by key.
pub(crate) type Shared = Rc<RefCell<Vec<(String, Rc<dyn Any>)>>>;

/// An element, to put anywhere in the view, with which `f` hears the keys of the window. No other one in the view has its `key`.
pub(crate) fn layer<S: 'static>(key: &str, f: KeyHandler<S>) -> El {
    let shared = super::app_view::window_keys();
    {
        let mut all = shared.borrow_mut();
        // A view that Ruwel doesn't set up has one list for all its runs.
        all.retain(|(k, _)| k != key);
        all.push((key.to_owned(), Rc::new(f)));
    }
    el().absolute(0.0, 0.0).size(0.0, 0.0).a11y_hidden().modal_exempt(true).key_layer(move |s: &mut S, k: &KeyEvent, tx: &mut Tx| {
        let all: Vec<KeyHandler<S>> = shared.borrow().iter().filter_map(|(_, f)| f.downcast_ref::<KeyHandler<S>>().cloned()).collect();
        all.iter().any(|f| f(s, k, tx))
    })
}
