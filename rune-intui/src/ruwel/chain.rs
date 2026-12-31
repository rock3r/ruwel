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
        self.on_any_press_handler(AnyPressHandler(Rc::new(move |mut s, button, p, tx| {
            before(s.reborrow(), button, p, tx);
            // As in Rune's own chains: `Tx::live_only` and `Tx::local_only` hold only when both handlers ask for them. Rune's
            // documentation leaves out these two functions.
            let flags = rune::el::take_chain_flags(tx);
            f(s, button, p, tx);
            rune::el::merge_chain_flags(tx, flags);
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime, el};
    use std::cell::Cell;

    #[derive(Clone, Copy, PartialEq)]
    enum Order { LiveOnly, CountThenLive, LiveThenCount }

    struct St { n: usize, order: Order }

    thread_local! { static RUNS: Cell<usize> = const { Cell::new(0) }; }

    /// An element with two handlers of each kind: one that only says `Tx::live_only`, and one that changes what the view shows.
    /// With `Order::LiveOnly`, both are of the first sort.
    fn view(s: &St, _: &mut Cx<St>) -> El {
        RUNS.set(RUNS.get() + 1);
        let order = s.order;
        // The first handler of a pair, then the second.
        let run = move |second: bool| move |s: &mut St, tx: &mut Tx| if order == Order::LiveOnly || second == (order == Order::CountThenLive) { tx.live_only() } else { s.n += 1 };
        let (a, b) = (run(false), run(true));
        el().size(200.0, 200.0).child(el().key("e").size(50.0, 50.0)
            .chain_on_any_press(move |s: &mut St, _, _, tx| a(s, tx)).chain_on_any_press(move |s: &mut St, _, _, tx| b(s, tx))
            .chain_on_hover_change(move |s: &mut St, _, tx| a(s, tx)).chain_on_hover_change(move |s: &mut St, _, tx| b(s, tx))
            .chain_on_pointer_move_local(move |s: &mut St, _, tx| a(s, tx)).chain_on_pointer_move_local(move |s: &mut St, _, tx| b(s, tx)))
            // Rune calls the root's only.
            .chain_on_window_focus(move |s: &mut St, _, tx| a(s, tx)).chain_on_window_focus(move |s: &mut St, _, tx| b(s, tx))
    }

    /// When one of the two handlers changes the state, the view runs again, in either order. When both say `Tx::live_only`, it
    /// doesn't.
    #[test]
    fn a_live_handler_does_not_keep_the_view_from_running_for_another() {
        type Act = fn(&mut Runtime<St>);
        let acts: [(&str, Act); 4] = [
            ("press", |rt| { rt.button_down(150.0, 150.0, PointerButton::Middle); rt.button_up(150.0, 150.0, PointerButton::Middle) }),
            ("window focus", |rt| rt.window_focus(!rt.window_focused())),
            ("hover", |rt| rt.pointer_move(20.0, 20.0)),
            ("move", |rt| rt.pointer_move(30.0, 30.0)),
        ];
        for order in [Order::LiveOnly, Order::CountThenLive, Order::LiveThenCount] {
            let mut rt = Runtime::new(St { n: 0, order }, view, (200.0, 200.0), Env::new(true, 1.0));
            // In a debug build Rune runs the view after `Tx::live_only` too, to check it.
            rt.check_live_only(false);
            rt.frame(0.0);
            // The first use of each may run the view for a reason of its own.
            for (_, act) in acts.into_iter().chain(acts) { act(&mut rt); rt.frame(0.1); }
            rt.pointer_move(150.0, 150.0);
            rt.frame(0.1);
            for (name, act) in acts {
                let (n, runs) = (rt.state.n, RUNS.get());
                act(&mut rt);
                for _ in 0..3 { rt.frame(0.1); }
                assert_eq!((rt.state.n > n, RUNS.get() > runs), (order != Order::LiveOnly, order != Order::LiveOnly), "{name}, live handlers: {}", ["both", "second", "first"][order as usize]);
            }
        }
    }
}
