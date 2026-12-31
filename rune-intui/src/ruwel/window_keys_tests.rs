//! `window_keys::layer`: handlers for the keys of a whole window, before anything in it gets them.
//! The menu bar opens on F10 with one, and the inspector takes Escape.
use super::window_keys::layer;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, el, text_input};
use std::rc::Rc;

#[derive(Default)]
struct St { edit: rune::TextEdit, listens: bool, modal: bool, heard: Vec<Key> }

fn view(s: &St, _: &mut Cx<St>) -> El {
    let field = text_input(&s.edit, rune::TextStyle::new(13.0, 400.0)).key("field").w(100.0).on_edit(|s: &mut St| &mut s.edit);
    let mut root = col().w_full().h_full().child(field);
    if s.listens {
        root = root.child(layer("tool", Rc::new(|s: &mut St, k: &KeyEvent, _: &mut rune::Tx| { s.heard.push(k.key.clone()); k.key == Key::Escape })));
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

/// Two layers that log `Escape` by name. The view makes `first` first, and it is the last one in the tree.
#[derive(Default)]
struct Two { listens: bool, takes: &'static str, heard: Vec<&'static str> }

fn two(s: &Two, _: &mut Cx<Two>) -> El {
    let root = col().w_full().h_full();
    if !s.listens { return root }
    let hears = |name: &'static str| layer(name, Rc::new(move |s: &mut Two, _: &KeyEvent, _: &mut rune::Tx| { s.heard.push(name); s.takes == name }));
    let first = hears("first");
    root.child(col().child(hears("second"))).child(first)
}

fn two_runtime(s: Two) -> Runtime<Two> {
    let mut rt = crate::ruwel::fonts::runtime(s, two, (200.0, 200.0), Env::new(false, 2.0));
    for _ in 0..3 { rt.frame(0.0); }
    rt
}

fn heard(rt: &mut Runtime<Two>) -> Vec<&'static str> {
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(0.1);
    std::mem::take(&mut rt.state.heard)
}

/// Rune gives a key to one key layer. The handlers of the others run too, in the order in which the view made them, until one
/// takes the key. They run once, however often the view ran.
#[test]
fn every_handler_hears_the_key_until_one_takes_it() {
    let mut rt = two_runtime(Two { listens: true, ..Two::default() });
    for _ in 0..3 {
        assert_eq!(heard(&mut rt), ["first", "second"]);
        rt.update(|_, _| {});
        rt.frame(0.1);
    }
    assert_eq!(heard(&mut two_runtime(Two { listens: true, takes: "first", ..Two::default() })), ["first"]);
}

/// A handler of one runtime hears no key of another one with the same state type.
#[test]
fn a_key_stays_in_its_runtime() {
    let (mut listens, mut other) = (two_runtime(Two { listens: true, ..Two::default() }), two_runtime(Two::default()));
    assert!(heard(&mut other).is_empty());
    assert_eq!(heard(&mut listens), ["first", "second"]);
}

/// A handler that the view no longer makes hears no key, also while its element fades out.
#[test]
fn a_leaving_part_hears_no_key() {
    let mut rt = two_runtime(Two { listens: true, ..Two::default() });
    rt.update(|s, _| s.listens = false);
    rt.frame(0.0);
    assert_eq!(heard(&mut rt), [""; 0]);
}

/// A layer in an inert part hears no key, when it is the only one in the window.
#[test]
fn an_inert_part_hears_no_key() {
    fn view(s: &St, _: &mut Cx<St>) -> El {
        let tool = layer("tool", Rc::new(|s: &mut St, k: &KeyEvent, _: &mut rune::Tx| { s.heard.push(k.key.clone()); true }));
        let part = col().child(tool);
        col().w_full().h_full().child(if s.listens { part } else { part.inert() })
    }
    for (listens, heard) in [(true, 1), (false, 0)] {
        let mut rt = crate::ruwel::fonts::runtime(St { listens, ..St::default() }, view, (200.0, 200.0), Env::new(false, 2.0));
        for _ in 0..3 { rt.frame(0.0); }
        escape(&mut rt);
        assert_eq!(rt.state.heard.len(), heard, "listens: {listens}");
    }
}
