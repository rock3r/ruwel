//! `El::on_window_key` (rune-input-requests.patch): handlers for the keys of a whole window, before anything in it gets them.
//! The menu bar opens on F10 with it, and the inspector takes Escape.
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, col, el, text_input};

#[derive(Default)]
struct St { edit: rune::TextEdit, listens: bool, modal: bool, heard: Vec<Key> }

fn view(s: &St, _: &mut Cx<St>) -> El {
    let field = text_input(&s.edit, rune::TextStyle::new(13.0, 400.0)).key("field").w(100.0).on_edit(|s: &mut St| &mut s.edit);
    let mut root = col().w_full().h_full().child(field);
    if s.listens {
        root = root.child(el().on_window_key(|s: &mut St, k, _| { s.heard.push(k.key.clone()); k.key == Key::Escape }));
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

/// Elements that log `Escape` by name: `outer`, a control in it, and one in an inert part. `cleanup` sets an unmount
/// handler too, before or after the key handler.
#[derive(Default)]
struct Tree { listens: bool, inert: bool, cleanup: Option<bool>, takes: &'static str, heard: Vec<&'static str>, cleaned: usize }

fn tree(s: &Tree, _: &mut Cx<Tree>) -> El {
    let hears = |e: El, name: &'static str| e.on_window_key(move |s: &mut Tree, _, _| { s.heard.push(name); s.takes == name });
    let root = col().w_full().h_full();
    if !s.listens { return root }
    // The view makes the inner element first.
    let inner = hears(el(), "inner");
    let inert = if s.inert { col().inert() } else { col() }.child(hears(el(), "inert"));
    let outer = hears(col(), "outer").child(inner).child(inert);
    let cleans = |e: El| e.on_unmount(|s: &mut Tree, _| s.cleaned += 1);
    root.child(outer).children(s.cleanup.map(|first| if first { hears(cleans(el()), "cleans") } else { cleans(hears(el(), "cleans")) }))
}

fn tree_runtime(s: Tree) -> Runtime<Tree> {
    let mut rt = crate::ruwel::fonts::runtime(s, tree, (200.0, 200.0), Env::new(false, 2.0));
    for _ in 0..3 { rt.frame(0.0); }
    rt
}

fn heard(rt: &mut Runtime<Tree>) -> Vec<&'static str> {
    rt.key(KeyEvent { key: Key::Escape, mods: Mods::default() });
    rt.frame(0.1);
    std::mem::take(&mut rt.state.heard)
}

/// An element of one runtime hears no key of another one with the same state type.
#[test]
fn a_key_stays_in_its_runtime() {
    let (mut listens, mut other) = (tree_runtime(Tree { listens: true, ..Tree::default() }), tree_runtime(Tree::default()));
    assert!(heard(&mut other).is_empty());
    assert_eq!(heard(&mut listens), ["outer", "inner", "inert"]);
}

/// Handlers run in the order of the tree, until one takes the key.
#[test]
fn handlers_run_in_the_order_of_the_tree() {
    assert_eq!(heard(&mut tree_runtime(Tree { listens: true, takes: "outer", ..Tree::default() })), ["outer"]);
    assert_eq!(heard(&mut tree_runtime(Tree { listens: true, ..Tree::default() })), ["outer", "inner", "inert"]);
}

/// An inert part has no handlers.
#[test]
fn an_inert_part_hears_no_key() {
    let heard = heard(&mut tree_runtime(Tree { listens: true, inert: true, ..Tree::default() }));
    assert!(!heard.contains(&"inert"), "{heard:?}");
}

/// An element that fades out hears no key.
#[test]
fn a_leaving_part_hears_no_key() {
    let mut rt = tree_runtime(Tree { listens: true, ..Tree::default() });
    rt.update(|s, _| s.listens = false);
    rt.frame(0.0);
    assert_eq!(heard(&mut rt), [""; 0]);
}

/// An unmount handler of the element stays, whether it is set before or after the key handler.
#[test]
fn an_unmount_handler_of_the_element_stays() {
    for first in [true, false] {
        let mut rt = tree_runtime(Tree { listens: true, cleanup: Some(first), ..Tree::default() });
        let heard = heard(&mut rt);
        rt.update(|s, _| s.listens = false);
        for _ in 0..3 { rt.frame(0.1); }
        assert_eq!((heard.last(), rt.state.cleaned), (Some(&"cleans"), 1), "set first: {first}");
    }
}
