//! A window whose dialog, and what opens from the dialog, Rune's own popup host shows (`ruwel::shared_popup`, #762).
//! It prints each change of its state, and the place of each part in window points when it moves.
use rune::{App, AppSpec, Cx, El, Tx, col, el, row};
use ruwel::dialog::{DialogSpec, closed, dialog_popups, opened};
use ruwel::menu::{MenuButton, MenuButtonState, MenuEntry, MenuItem};
use ruwel::{ButtonKind, HasIx, Ix, ListComboBoxProps, ListComboState, TextField, Theme, TooltipState, button, button::button_tx};

#[derive(Default)]
pub struct State { ix: Ix, open: bool, behind: u32, list: ListComboState, menu: MenuButtonState, tip: TooltipState, name: rune::TextEdit, back: rune::TextEdit, picked: Vec<&'static str> }
impl HasIx for State { fn ix(&self) -> &Ix { &self.ix } fn ix_mut(&mut self) -> &mut Ix { &mut self.ix } }

const LIST: ListComboBoxProps<State> = ListComboBoxProps::new("list", "list_popup", true, &["Red", "Green", "Blue"], |s| &s.list, |s| &mut s.list);
thread_local! { static SAID: std::cell::RefCell<std::collections::HashMap<String, String>> = std::cell::RefCell::default(); }
fn say(what: &str, now: String) { SAID.with_borrow_mut(|m| if m.get(what) != Some(&now) { println!("{what} {now}"); m.insert(what.into(), now); }) }

fn poll(s: &mut State, clock: f64, tx: &mut Tx) -> bool {
    let (changed, next) = s.tip.poll(&Theme::light().tooltip, clock, s.ix.presses);
    if let Some(at) = next { tx.wake_at(at) }
    tx.wake_at(clock + 0.1);
    say("STATE", format!("open={} list={}/{} menu={} tip={} focus={:?} behind={} name={:?} back={:?} picked={:?}", s.open, s.list.open, s.list.selected, s.menu.open, s.tip.visible(s.ix.presses), s.ix.focused, s.behind, s.name.text.to_string(), s.back.text.to_string(), s.picked));
    let host = s.ix.popups.host();
    for popup in ["dlg", "list_popup", "menu_popup", "tip"] {
        let Some(id) = ruwel::shared_popup::id::<State>(popup) else { continue };
        let Some(at) = host.root_relative_rect(id) else { continue };
        for e in host.popup_elements(id) { if let Some(k) = e.key.as_deref() { say(&format!("PLACE {k}"), format!("{} {} {} {}", at.x() + e.rect[0], at.y() + e.rect[1], e.rect[2], e.rect[3])) } }
    }
    changed
}
fn close(s: &mut State, tx: &mut Tx) { s.open = false; closed(s, tx) }

fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = &Theme::light();
    for k in ["open", "behind", "back"] { if let Some(r) = cx.window_layout(k) { say(&format!("PLACE {k}"), format!("{} {} {} {}", r[0], r[1], r[2], r[3])) } }
    let mut root = ruwel::track_window_activation::<State>(col().w_full().h_full().padding(16.0).gap(12.0).fill(t.global_colors.panel_background).role("none").on_press(|_: &mut State| {}).preserve_focus_on_press(true))
        .child(row().gap(12.0)
            .child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut State| { s.open = true; opened(s, "dlg") }))
            .child(button(s, t, "behind", "Behind", ButtonKind::Outlined, true, |s: &mut State| s.behind += 1)))
        .child(TextField::new("back").label("Behind").on_edit(|s: &mut State| &mut s.back).view(s, t, &s.back));
    if s.open {
        fn menu_button(s: &State, cx: &Cx<State>) -> ruwel::menu::MenuButtonView {
            let item = |k: &'static str| MenuEntry::Item(MenuItem::new(k, k, move |s: &mut State| s.picked.push(k)));
            ruwel::interaction::in_popup_scope("dlg", || MenuButton::new("menu", "Menu", |s: &State| &s.menu, |s: &mut State| &mut s.menu).menu_key("menu_popup").entries(vec![item("first"), item("second")]).view(s, cx, &Theme::light()))
        }
        let menu = menu_button(s, cx);
        let body = |s: &State, cx: &Cx<State>| { let t = &Theme::light(); ruwel::interaction::in_popup_scope("dlg", || col().gap(8.0)
            .child(TextField::new("name").label("Name").on_edit(|s: &mut State| &mut s.name).view(s, t, &s.name))
            .child(row().gap(8.0).child(ruwel::list_combo_box(s, t, None, cx.env().scale, LIST).w(120.0)).child(menu_button(s, cx).button)
                .child(ruwel::tooltip_area(&t.tooltip, |s: &mut State| &mut s.tip, el().key("tipped").size(60.0, 20.0).fill(t.global_colors.borders.normal))))) };
        root = root.child(ruwel::dialog::dialog_view(s, cx, t, DialogSpec::new("dlg", "A dialog", 320.0), close, body, |s, _| vec![button_tx(s, &Theme::light(), "ok", "OK", ButtonKind::Default, true, close).autofocus().default_button()]))
            .child(dialog_popups(cx, "dlg", || s.list.open.then(|| ruwel::list_combo_box_popup(s, cx, t, LIST)).into_iter().chain(menu.menu)
                .chain(ruwel::tooltip_popup(s, cx, &t.tooltip, &t.tooltip.metrics.placement, "tipped", "tip", &s.tip, || ruwel::tooltip_text(t, &t.tooltip, cx.env().scale, "A tooltip"))).collect()));
    }
    root
}

fn main() {
    let app: App<State> = ruwel::fonts::app(AppSpec { poll: Some(poll), ..AppSpec::new("dialog windows", (420.0, 300.0), State::default, view) });
    if std::env::var_os("PATCHED").is_some() { app.run() } else { ruwel::shared_popup::connect(app).run() }
}
