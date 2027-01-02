//! Shows what a real keyboard sends, for the keys that a text field and a shortcut could both want: AltGr, dead keys
//! and input methods. See "Keys that a text field keeps" in `docs/actions.md`.
//!
//! `cargo run -p ruwel-app --example key_check -- ctrl+alt+q ctrl+alt+l` opens a window with a text field, and makes an
//! action of each shortcut after `--`. Click the field first. It prints:
//!
//! - `RAW`: what the system sent for the key, also for a dead key and for a modifier alone.
//! - `KEY`: the event that the keymap and the field get.
//! - `RAN <shortcut>`: the action of that shortcut ran.
//! - `TEXT <text>` and `PREEDIT <text>`: what is in the field, and what an input method or a dead key composes there.
use std::cell::RefCell;

use rune::{AppSpec, Cx, El, KeyEvent, TextEdit, WindowEvent, col};
use ruwel::{HasIx, Ix, TextField, Theme};
use ruwel_app_core::actions::{Action, Actions, Os};
use ruwel_app_core::keymap::{Keymap, UserKeymap};
use ruwel_app_core::keys::{Keys, UseKeys};
use ruwel_app_core::scope::{BindAction, Binding};

const OS: Os = if cfg!(target_os = "macos") { Os::MacOs } else if cfg!(windows) { Os::Windows } else { Os::Linux };

struct State { ix: Ix, field: TextEdit, keys: Keys }

impl HasIx for State {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

thread_local! { static FIELD: RefCell<(String, String)> = RefCell::default(); }

fn shortcuts() -> impl Iterator<Item = String> { std::env::args().skip(1) }

fn keys() -> Keys {
    let mut actions = Actions::new();
    for shortcut in shortcuts() {
        actions.register(Action::new(shortcut.clone(), shortcut.clone()).with_shortcuts(&[&shortcut])).expect("a shortcut such as ctrl+alt+q");
    }
    Keys::new(&Keymap::new(&actions, &UserKeymap::new(), OS))
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = &Theme::light();
    let (text, preedit) = (s.field.text.to_string(), s.field.preedit().map_or("", |(text, _)| text).to_string());
    FIELD.with_borrow_mut(|(last_text, last_preedit)| {
        if *last_text != text { println!("TEXT {text}"); }
        if *last_preedit != preedit { println!("PREEDIT {preedit}"); }
        (*last_text, *last_preedit) = (text, preedit);
    });
    let field = TextField::new("field").label("Text").on_edit(|s: &mut State| &mut s.field).view(s, t, &s.field).w(260.0);
    let actions = shortcuts().fold(col().padding(40.0), |el, id| {
        let ran = id.clone();
        el.bind_action(&id, Binding::Enabled, move |_: &mut State, _| println!("RAN {ran}"))
    });
    col().w_full().h_full().fill(t.global_colors.panel_background)
        .on_key_preview(|_: &mut State, ev: &KeyEvent, _| { println!("KEY {ev:?}"); false })
        .child(actions.use_keys::<State>(&s.keys).child(field))
}

fn main() {
    let keymap = keys().rune();
    let app = ruwel::fonts::app(AppSpec::<State> {
        fonts: ruwel::fonts::JEWEL_FONTS,
        families: ruwel::fonts::FAMILIES,
        ..AppSpec::new("key_check", (320.0, 120.0), || State { ix: Ix::default(), field: TextEdit::new(""), keys: keys() }, view)
    }).keymap(keymap);
    ruwel::shared_popup::on_window_event(app, |_, event, _| {
        if let WindowEvent::Key(key) = event { println!("RAW {key:?}"); }
        false
    }).run();
}
