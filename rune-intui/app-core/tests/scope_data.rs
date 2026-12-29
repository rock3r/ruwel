//! What an action knows about the part of the window with the focus: a file in a window, and a line in the file.
use ruwel_app_core::scope::{BindAction, Binding, CanRun, DataKey, ProvideData, ReadData};
use rune::{Cx, El, Env, Runtime, col, el};
use std::cell::Cell;

struct App { files: Vec<&'static str>, asked: Cell<u32>, reads_in_view: bool, shown: Cell<Option<&'static str>>, can_rename: Cell<bool>, log: Vec<String> }

const FILE: DataKey<App, &'static str> = DataKey::new("file", |s, id| {
    s.asked.set(s.asked.get() + 1);
    s.files.get(id.parse::<usize>().ok()?).copied()
});
const PLACE: DataKey<App, String> = DataKey::new("place", |_, place| Some(place.to_owned()));

fn view(s: &App, cx: &mut Cx<App>) -> El {
    let file = if s.reads_in_view { cx.data(&FILE, s) } else { None };
    s.shown.set(file);
    s.can_rename.set(cx.can_run("rename"));
    let field = |key: &'static str| el().key(key).size(50.0, 20.0).focusable(true);
    col().size(200.0, 100.0).provide_data(&PLACE, "window")
        .bind_action("rename", if file.is_some() { Binding::Enabled } else { Binding::Disabled }, |s: &mut App, tx| {
            let line = format!("{:?} in {:?}", tx.data(&FILE, s), tx.data(&PLACE, s));
            s.log.push(line);
        })
        .child(field("beside"))
        .child(col().provide_data(&FILE, 0).child(field("first"))
            .child(col().provide_data(&FILE, 1).provide_data(&PLACE, "second pane").child(field("second"))))
        .child(col().provide_data(&FILE, 7).child(field("gone")))
        .child(col().aria_disabled(true).provide_data(&FILE, 1).child(field("disabled")))
}

fn open(reads_in_view: bool) -> Runtime<App> {
    let app = App { files: vec!["a.txt", "b.txt"], asked: Cell::new(0), reads_in_view, shown: Cell::new(None), can_rename: Cell::new(false), log: Vec::new() };
    let mut rt = Runtime::new(app, view, (200.0, 100.0), Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn focus(rt: &mut Runtime<App>, key: &'static str) {
    rt.update(move |_, tx| tx.focus(key, false));
    for _ in 0..3 { rt.frame(0.01); }
}

fn rename(rt: &mut Runtime<App>) -> Vec<String> {
    rt.update(|_, tx| tx.dispatch_action("rename"));
    rt.frame(0.01);
    std::mem::take(&mut rt.state.log)
}

#[test]
fn the_nearest_provider_wins_for_each_key() {
    let mut rt = open(true);
    for (key, file, ran) in [
        ("first", Some("a.txt"), vec![r#"Some("a.txt") in Some("window")"#]),
        ("second", Some("b.txt"), vec![r#"Some("b.txt") in Some("second pane")"#]),
        ("beside", None, vec![]),
        // Rune skips the bindings of a disabled element, and not its data.
        ("disabled", Some("b.txt"), vec![r#"Some("b.txt") in Some("window")"#]),
        // Its file isn't in the state any more.
        ("gone", None, vec![]),
    ] {
        focus(&mut rt, key);
        // The view, the state of the action and the action itself.
        assert_eq!((rt.state.shown.get(), rt.state.can_rename.get()), (file, file.is_some()), "{key}");
        assert_eq!(rename(&mut rt), ran, "{key}");
    }
}

#[test]
fn data_is_only_looked_up_when_something_asks() {
    let mut rt = open(false);
    for key in ["first", "second", "beside"] { focus(&mut rt, key); }
    assert_eq!(rt.state.asked.get(), 0);
    let asked = std::rc::Rc::new(Cell::new(None));
    let out = asked.clone();
    focus(&mut rt, "second");
    rt.update(move |s, tx| out.set(tx.data(&FILE, s)));
    assert_eq!((asked.get(), rt.state.asked.get()), (Some("b.txt"), 1));
}

/// The data comes from the state as it is now, and not as it was when the element was drawn.
#[test]
fn data_follows_the_state() {
    let mut rt = open(true);
    focus(&mut rt, "first");
    rt.update(|s, _| s.files[0] = "c.txt");
    rt.frame(0.01);
    assert_eq!(rt.state.shown.get(), Some("c.txt"));
    rt.update(|s, _| s.files.clear());
    rt.frame(0.01);
    assert_eq!((rt.state.shown.get(), rt.state.can_rename.get()), (None, false));
}
