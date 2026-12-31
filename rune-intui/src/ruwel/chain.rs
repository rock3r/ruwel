//! Handlers that add to the one an element already has.
//!
//! In Rune, `El::on_*` replaces the element's handler and `El::chain_on_*` runs the new one after it. Ruwel's controls follow
//! the hover, the focus, the window's activation and the pointer with such handlers. They set them with `chain_on_*`, so a
//! handler that the app set before keeps running. An app that adds its own to an element that Ruwel returned uses `chain_on_*`
//! too: `on_*` there would take Ruwel's away.
//!
//! Rune has some of these setters only for handlers that are made beforehand (`BoolHandler`, `PointerHandler`).
//! [`ChainHandlers`] gives them the shape of `El::chain_on_focus_change`, which is Rune's own.
use rune::{AnyPressHandler, BoolHandler, El, PointerButton, PointerEvent, PointerHandler, Tx};
use std::rc::Rc;

pub trait ChainHandlers: Sized {
    /// `El::on_hover_change`, after the hover handler the element already has.
    #[track_caller]
    fn chain_on_hover_change<S: 'static>(self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self;
    /// `El::on_hover_change_any`, after the hover handler the element already has.
    #[track_caller]
    fn chain_on_hover_change_any(self, f: impl Fn(bool, &mut Tx) + 'static) -> Self;
    /// `El::on_pointer_move_local`, after the pointer move handler the element already has.
    #[track_caller]
    fn chain_on_pointer_move_local<S: 'static>(self, f: impl Fn(&mut S, PointerEvent, &mut Tx) + 'static) -> Self;
    /// `El::on_pointer_move_any`, after the pointer move handler the element already has.
    #[track_caller]
    fn chain_on_pointer_move_any(self, f: impl Fn(PointerEvent, &mut Tx) + 'static) -> Self;
    /// `El::on_window_focus`, after the window focus handler the element already has.
    fn chain_on_window_focus<S: 'static>(self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self;
    /// `El::on_any_press`, after the handler of the presses in the window that the element already has.
    fn chain_on_any_press<S: 'static>(self, f: impl Fn(&mut S, PointerButton, PointerEvent, &mut Tx) + 'static) -> Self;
}

impl ChainHandlers for El {
    fn chain_on_hover_change<S: 'static>(self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self { self.chain_on_hover_change_handler(BoolHandler::new(f)) }
    fn chain_on_hover_change_any(self, f: impl Fn(bool, &mut Tx) + 'static) -> Self { self.chain_on_hover_change_handler(BoolHandler::any(f)) }
    fn chain_on_pointer_move_local<S: 'static>(self, f: impl Fn(&mut S, PointerEvent, &mut Tx) + 'static) -> Self { self.chain_on_pointer_move_local_handler(PointerHandler::new(f)) }
    fn chain_on_pointer_move_any(self, f: impl Fn(PointerEvent, &mut Tx) + 'static) -> Self { self.chain_on_pointer_move_local_handler(PointerHandler::any(f)) }
    fn chain_on_window_focus<S: 'static>(self, f: impl Fn(&mut S, bool, &mut Tx) + 'static) -> Self {
        let f = BoolHandler::new(f);
        // Rune has no `chain_on_window_focus_handler`. Its focus handlers have the same type, so an element that is only here
        // for that chains the two. The handlers of an `El` are public fields that Rune's documentation leaves out.
        let Some(before) = self.handlers.on_window_focus.clone() else { return self.on_window_focus_handler(f) };
        let both = rune::el().on_focus_change_handler(BoolHandler(before)).chain_on_focus_change_handler(f).handlers.on_focus_change.clone();
        self.on_window_focus_handler(BoolHandler(both.expect("the element has the two handlers")))
    }
    fn chain_on_any_press<S: 'static>(self, f: impl Fn(&mut S, PointerButton, PointerEvent, &mut Tx) + 'static) -> Self {
        let AnyPressHandler(f) = AnyPressHandler::new(f);
        // Rune has no `chain_on_any_press` either.
        let Some(before) = self.handlers.on_any_press.clone() else { return self.on_any_press_handler(AnyPressHandler(f)) };
        self.on_any_press_handler(AnyPressHandler(Rc::new(move |mut s, button, p, tx| { before(s.reborrow(), button, p, tx); f(s, button, p, tx) })))
    }
}
