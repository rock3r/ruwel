//! The presses that land on an element, told as the button goes down, without taking them.
//!
//! Jewel opens a context menu, selects a row and focuses a field as a button goes down. Rune's `El::on_secondary_press` runs
//! as the button comes up, and `El::on_any_press` hears every press in the window as it goes down. So [`on_landed_press`]
//! asks Rune, in `El::on_any_press`, what is under the press (`Tx::element_at_with`, `Tx::elements_at`), and calls its
//! handler only when the press lands on the element. Rune answers right after the handler, before the view runs again.
use super::ChainHandlers;
use rune::{El, Pick, PointerButton, TextHit, Tx};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// A press that landed on the element.
pub(crate) struct Landed {
    /// Where, in window points.
    pub at: (f32, f32),
    /// The text of the element under the press, if any: a text, or the text of a text input.
    pub text: Option<TextHit>,
    /// Whether a text input takes the press: one that [`TextInput`] marks, or, in [`on_landed_press_in_field`], any.
    pub on_input: bool,
}

/// The `El::data` of a text input, by which [`on_landed_press`] knows it: Rune does not say what sort of element is under a press.
pub(crate) struct TextInput;

/// Marks each text input in `el` with [`TextInput`]: `rune::text_input`s that an app made, also with a role of their own. The
/// content of an `El` and its input are public fields that Rune's documentation leaves out.
fn mark_inputs(mut el: El) -> El {
    el.children = std::mem::take(&mut el.children).into_iter().map(mark_inputs).collect();
    if el.cold.input.is_some() { el.data(TextInput) } else { el }
}

impl Landed {
    /// The byte offset in the text of the text input that takes the press, or None when something else takes it.
    pub fn input_offset(&self) -> Option<usize> { self.text.as_ref().filter(|_| self.on_input).map(TextHit::offset) }
}

/// Whether the element at `path` is the one at `of`, or in it.
fn is_in(path: &str, of: &str) -> bool { path.strip_prefix(of).is_some_and(|rest| rest.is_empty() || rest.starts_with('/')) }

/// `el`, whose key is `key`, with `f` for each press of `button` that lands on it: on the part of it that its ancestors' clips
/// leave visible, and not on something over it that takes presses itself. A press on content of `el` lands on `el` too.
pub(crate) fn on_landed_press<S: 'static>(el: El, key: impl Into<String>, button: PointerButton, f: impl Fn(&mut S, Landed, &mut Tx) + 'static) -> El {
    landed_press(el, key.into(), button, false, f)
}

/// [`on_landed_press`] for an element that can hold an app's own `rune::text_input`, which has no mark of Ruwel's.
pub(crate) fn on_landed_press_in_field<S: 'static>(el: El, key: impl Into<String>, button: PointerButton, f: impl Fn(&mut S, Landed, &mut Tx) + 'static) -> El {
    landed_press(mark_inputs(el), key.into(), button, true, f)
}

/// With `by_role`, an element whose role is a text input's counts as one too. That finds the input in a `rune::memo`, whose
/// content [`mark_inputs`] can't reach, but it reads every element of the window.
fn landed_press<S: 'static>(el: El, key: String, button: PointerButton, by_role: bool, f: impl Fn(&mut S, Landed, &mut Tx) + 'static) -> El {
    let f = Rc::new(f);
    el.chain_on_any_press(move |_: &mut S, pressed: PointerButton, p: rune::PointerEvent, tx: &mut Tx| {
        if pressed != button || p.x < 0.0 || p.y < 0.0 || p.x > p.w || p.y > p.h { return }
        let at = (p.window_x, p.window_y);
        let (key, f) = (key.clone(), f.clone());
        // Rune answers these in this order.
        let target: Rc<RefCell<Option<(String, bool)>>> = Rc::default();
        let (found, lands) = (target.clone(), Rc::new(Cell::new(false)));
        tx.element_at_with(at.0, at.1, Pick::new().interactive(true), move |_: &mut S, top, tx| {
            tx.live_only();
            *found.borrow_mut() = top.map(|t| (t.path().to_owned(), t.data::<TextInput>().is_some()));
        });
        if by_role {
            let found = target.clone();
            tx.read_elements(move |_: &mut S, elements, tx| {
                tx.live_only();
                if let Some((top, on_input)) = found.borrow_mut().as_mut() {
                    let top = elements.iter().find(|e| e.path == *top);
                    *on_input |= std::iter::successors(top, |e| e.parent.and_then(|p| elements.get(p))).any(|e| matches!(e.role, "textbox" | "searchbox"));
                }
            });
        }
        let (top, landed, own) = (target.clone(), lands.clone(), key.clone());
        tx.elements_at(at.0, at.1, move |_: &mut S, stack, tx| {
            tx.live_only();
            // The topmost element is first.
            let Some(at) = stack.iter().position(|e| e.key() == Some(own.as_str())) else { return };
            landed.set(match top.borrow().as_ref() {
                None => true,
                Some((top, _)) => is_in(top, stack[at].path()) || stack.iter().position(|e| e.path() == top.as_str()).is_some_and(|top| top > at),
            });
        });
        tx.text_at_in(key, at.0, at.1, false, move |s: &mut S, text, tx| {
            if lands.get() { f(s, Landed { at, text, on_input: target.take().is_some_and(|t| t.1) }, tx) } else { tx.live_only() }
        });
    })
}

/// The word of `text` around the byte `offset`, as a double-click selects it in a text input. On a space or punctuation it is
/// that run, and at the end of the text the word before it.
pub(crate) fn word_at(text: &str, offset: usize) -> std::ops::Range<usize> {
    // Rune's documentation leaves this function out.
    let (start, end) = rune::runtime::selectable::unit_at(text, offset.min(text.len()), rune::runtime::selectable::Unit::Word);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime, col, el};

    #[derive(Default)]
    struct St { log: Vec<String>, over: bool, over_takes: bool }

    /// An area of 100 by 100 in a view of 60 points, on a pane that takes presses, with a button in it. `over` lies on it.
    fn view(s: &St, _: &mut Cx<St>) -> El {
        let area = el().key("area").min_h(100.0).size(100.0, 100.0)
            .child(el().key("button").size(20.0, 20.0).on_press(|s: &mut St| s.log.push("click".into())));
        let area = on_landed_press(area, "area", PointerButton::Secondary, |s: &mut St, p, _| s.log.push(format!("{:?}", p.at)));
        let mut root = col().w_full().h_full()
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).on_press(|_: &mut St| {}))
            .child(col().size(100.0, 60.0).clip_rounded(0.0).child(area));
        if s.over {
            let over = el().absolute(40.0, 0.0).size(20.0, 20.0);
            root = root.child(if s.over_takes { over.on_press(|_: &mut St| {}) } else { over });
        }
        root
    }

    fn press(s: St, (x, y): (f32, f32), button: PointerButton) -> Vec<String> {
        let mut rt = Runtime::new(s, view, (200.0, 200.0), Env::new(true, 2.0));
        rt.frame(0.0);
        rt.pointer_move(x, y);
        rt.button_down(x, y, button);
        rt.frame(0.016);
        let log = std::mem::take(&mut rt.state.log);
        rt.button_up(x, y, button);
        rt.frame(0.032);
        log
    }

    /// The handler runs as the button goes down, with the window point, on the area and on what is in it.
    #[test]
    fn a_press_on_the_element_or_its_content_lands_as_it_goes_down() {
        assert_eq!(press(St::default(), (50.0, 10.0), PointerButton::Secondary), ["(50.0, 10.0)"]);
        assert_eq!(press(St::default(), (10.0, 10.0), PointerButton::Secondary), ["(10.0, 10.0)"], "on the button in it");
        assert!(press(St::default(), (50.0, 10.0), PointerButton::Primary).is_empty(), "another button");
    }

    /// A press beside the element, on the part a clip hides, or on something over it that takes presses doesn't land on it.
    /// One on something over it that takes none does.
    #[test]
    fn a_press_beside_the_element_or_on_something_over_it_does_not_land() {
        assert!(press(St::default(), (150.0, 10.0), PointerButton::Secondary).is_empty(), "beside it");
        assert!(press(St::default(), (50.0, 80.0), PointerButton::Secondary).is_empty(), "on the clipped part");
        assert!(press(St { over: true, over_takes: true, ..St::default() }, (50.0, 10.0), PointerButton::Secondary).is_empty(), "on a button over it");
        assert_eq!(press(St { over: true, ..St::default() }, (50.0, 10.0), PointerButton::Secondary), ["(50.0, 10.0)"], "on a picture over it");
    }

    /// A word, the space between two, the end of the text, and an offset past it.
    #[test]
    fn word_at_takes_the_word_a_double_click_selects() {
        let t = "hello brave world";
        assert_eq!([8, 6, 5, 17, 99].map(|at| word_at(t, at)), [6..11, 6..11, 5..6, 12..17, 12..17]);
        assert_eq!(word_at("", 0), 0..0);
    }
}
