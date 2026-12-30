//! A control that the inspector shows in another state looks as it does in that state (#420).
use super::menu::{MenuItem, MenuState, menu_state, menu_state_mut};
use super::menu_position::HorizontalAlignment;
use super::*;
use rune::{Cx, El, Env, Runtime, col, row};
use std::rc::Rc;

#[derive(Default)]
struct App { ix: Ix, shown: Option<(UiKey, ComponentState)>, disabled: bool, dark: bool, menu: MenuState, open: bool, edit: rune::TextEdit }
impl HasIx for App {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

/// A control of each kind, with its key.
fn controls(s: &App, cx: &Cx<App>, t: &Theme, icons: &Icons) -> Vec<(&'static str, El)> {
    let (scale, on) = (cx.env().scale, !s.disabled);
    let icon = icons::AllIconsKeys::General::Close;
    let split = split_button::SplitButton {
        key: "split".into(), chevron_key: "split_chevron".into(), label: "Run".into(), kind: split_button::SplitButtonKind::Default, enabled: on,
        on_click: Rc::new(|_| {}), on_chevron: Rc::new(|_| {}), open: Rc::new(|s: &App| s.open), on_open: Rc::new(|_| {}),
    };
    let props = menu::MenuProps {
        key: "split_menu".into(), anchor: "split".into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
        state: menu_state(|s: &App| &s.menu), state_mut: menu_state_mut(|s: &mut App| &mut s.menu), on_dismiss: Rc::new(|_: &mut App, _, _| {}),
    };
    let combo = combo_box::ComboBoxProps::new("combo", "combo_popup", on, |_: &App| false, |_: &mut App, _| {}, |_: &mut App| {}, |_: &mut App| {});
    vec![
        ("button", button(s, t, "button", "OK", ButtonKind::Default, on, |_| {})),
        ("outlined", button(s, t, "outlined", "Cancel", ButtonKind::Outlined, on, |_| {})),
        ("split", split_button::split_button(cx, s, t, icons, &split, &props, vec![menu::MenuEntry::Item(MenuItem::new("again", "Again", |_| {}))])),
        ("checkbox", checkbox(s, t, icons, scale, "checkbox", "Check", true, on, |_| {})),
        ("radio", radio(s, t, icons, scale, "radio", "Radio", true, on, |_| {})),
        ("switch", on_off_button(s, t, icons, scale, "switch", true, on, |_, _| {})),
        ("chip", chip::radio_button_chip(s, cx, t, "chip", "Chip", false, on, |_| {})),
        ("badge", badge::clickable_badge(s, cx, t, "badge", "New", &t.badge.blue, on, |_| {})),
        ("link", link(s, t, scale, "link", "Link", on, |_| {})),
        ("external", external_link(s, t, icons, scale, "external", "Docs", on, |_| {})),
        ("dropdown", link::dropdown_link(s, t, icons, scale, "dropdown", "More", on, |s: &App| s.open, |s: &mut App| s.open = true, &props, vec![])),
        ("icon", icon_button::icon_button(s, t, icons, scale, "icon", "Icon", icon, on, |_| {})),
        ("combo", combo_box::combo_box(s, t, Some(icons), scale, combo, "One")),
        ("segments", segmented_control(s, t, "segments", &[("seg_a", "A"), ("seg_b", "B")], 0, on, |_, _| {})),
        ("slider", slider(s, t, "slider", "Volume", 0.5, (0.0, 1.0), 3, on, |_, _| {}, |_| {}).w(200.0)),
        // Read-only, because Rune draws the caret, and only in the field that has the focus.
        ("field", TextField::new("field").enabled(on).read_only(true).on_edit(|s: &mut App| &mut s.edit).view(s, t, &s.edit).w(200.0)),
    ]
}

fn view(s: &App, cx: &mut Cx<App>) -> El {
    thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
    let t = if s.dark { Theme::dark() } else { Theme::light() };
    let all = ICONS.with(|icons| interaction::shown_in(s.shown.clone(), || controls(s, cx, &t, icons)));
    // The room around each control has its focus outline.
    let boxes = all.into_iter().map(|(key, control)| row().key(format!("box_{key}")).padding(6.0).child(control));
    let root = col().fill(t.global_colors.panel_background);
    boxes.fold(root, |root, b| root.child(row().child(b)))
}

fn pixels(rt: &mut Runtime<App>, key: &str) -> Vec<u8> {
    for _ in 0..30 { rt.frame(1.0 / 60.0); }
    rt.capture_subtree_pixels(&format!("box_{key}")).unwrap().to_rgba().unwrap().2
}

const KEYS: [&str; 16] =
    ["dropdown", "button", "outlined", "split", "checkbox", "radio", "switch", "chip", "badge", "link", "external", "icon", "combo", "segments", "slider", "field"];

fn show(rt: &mut Runtime<App>, shown: Option<(&str, ComponentState)>, disabled: bool) {
    let shown = shown.map(|(key, state)| (UiKey::from(key.to_owned()), state));
    rt.update(|s, tx| { tx.instant(); s.shown = shown; s.disabled = disabled });
}

#[test]
fn a_control_shown_as_disabled_looks_like_a_disabled_one() {
    for dark in [false, true] {
        let mut rt = Box::new(fonts::runtime(App { dark, ..App::default() }, view, (400.0, 900.0), Env::new(dark, 2.0)));
        for key in KEYS {
            show(&mut rt, None, false);
            let normal = pixels(&mut rt, key);
            show(&mut rt, None, true);
            let disabled = pixels(&mut rt, key);
            show(&mut rt, Some((key, ComponentState { enabled: false, ..ComponentState::default() })), false);
            let shown = pixels(&mut rt, key);
            assert!(normal != disabled, "{key} has a disabled look, dark: {dark}");
            assert!(shown == disabled, "{key} looks disabled, dark: {dark}");
            // A disabled control has no other look.
            let all = ComponentState { hovered: true, pressed: true, focused: true, ..ComponentState::default() };
            show(&mut rt, Some((key, all)), true);
            assert!(pixels(&mut rt, key) == disabled, "{key} is disabled, dark: {dark}");
        }
    }
}

/// Also a link and a badge, whose focus look is Rune's focus ring.
#[test]
fn a_control_shown_as_focused_looks_like_one_with_the_keyboards_focus() {
    let mut rt = Box::new(fonts::runtime(App::default(), view, (400.0, 900.0), Env::new(false, 2.0)));
    for key in KEYS {
        show(&mut rt, None, false);
        let normal = pixels(&mut rt, key);
        show(&mut rt, Some((key, ComponentState { focused: true, ..ComponentState::default() })), false);
        let shown = pixels(&mut rt, key);
        show(&mut rt, None, false);
        rt.update(|_, tx| tx.focus(key, true));
        let focused = pixels(&mut rt, key);
        assert!(normal != focused, "{key} has a focused look");
        assert!(shown == focused, "{key} looks focused");
        // It still has the focus, but it is shown in a state without it.
        show(&mut rt, Some((key, ComponentState::default())), false);
        assert!(pixels(&mut rt, key) == normal, "{key} looks as without the focus");
    }
}

/// An open menu keeps the button's focus look.
#[test]
fn a_split_button_with_an_open_menu_shows_the_state_that_it_is_shown_in() {
    let mut rt = Box::new(fonts::runtime(App::default(), view, (400.0, 900.0), Env::new(false, 2.0)));
    let hovered = ComponentState { hovered: true, ..ComponentState::default() };
    show(&mut rt, Some(("split", hovered)), false);
    let closed = pixels(&mut rt, "split");
    rt.update(|s, tx| { tx.instant(); s.open = true });
    assert!(pixels(&mut rt, "split") == closed, "hovered, without the focus");
    show(&mut rt, None, false);
    assert!(pixels(&mut rt, "split") != closed, "the open menu gives it the focus look");
}

/// The link draws its halo itself while its open menu has the focus.
#[test]
fn a_dropdown_link_with_an_open_menu_shows_the_halo_only_when_it_is_shown_as_focused() {
    let mut rt = Box::new(fonts::runtime(App::default(), view, (400.0, 900.0), Env::new(false, 2.0)));
    show(&mut rt, None, true);
    let disabled = pixels(&mut rt, "dropdown");
    show(&mut rt, None, false);
    let normal = pixels(&mut rt, "dropdown");
    rt.update(|_, tx| tx.focus("dropdown", true));
    let focused = pixels(&mut rt, "dropdown");
    rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods::default() });
    rt.key_up(rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    // As when the menu's popup takes the focus.
    rt.update(|s, tx| { s.open = true; tx.focus("button", true) });
    rt.frame(1.0 / 60.0);
    rt.update(|s, _| { s.ix.popup = Some("split_menu".into()); s.ix.focused_behind = Some("dropdown".into()) });
    assert!(pixels(&mut rt, "dropdown") == focused, "it keeps its halo behind the menu");
    show(&mut rt, Some(("dropdown", ComponentState { enabled: false, focused: true, ..ComponentState::default() })), false);
    assert!(pixels(&mut rt, "dropdown") == disabled, "disabled");
    show(&mut rt, Some(("dropdown", ComponentState::default())), false);
    assert!(pixels(&mut rt, "dropdown") == normal, "without the focus");
}
