//! What `Ix` holds for controls in Rune's own popups (#1161). The window and each popup are trees of their own, and Rune counts the commits of all
//! of them together, so with a dialog and a popup open one change takes three commits or more.
use rune::{Color, Cx, El, Tx, col, row};
use ruwel::dialog::{DialogSpec, closed, dialog, dialog_popups, opened};
use ruwel::icons::AllIconsKeys;
use ruwel::{ButtonKind, ComboBoxProps, HasIx, Icons, Ix, Theme, button, combo_box, combo_box_popup};
use ruwel_test::{TestWindow, Ui};

struct St { ix: Ix, icons: Icons, open: bool, base: bool, without_link: bool }
impl Default for St {
    fn default() -> Self { St { ix: Ix::default(), icons: Icons::new(std::sync::Arc::new(|| {})).blocking(), open: false, base: false, without_link: false } }
}
impl HasIx for St {
    fn ix(&self) -> &Ix { &self.ix }
    fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
}

const BASE: ComboBoxProps<St> = ComboBoxProps::new("base", "base_popup", true, |s| s.base, |s, o| s.base = o, |_| {}, |_| {});

const VISITED: Color = Color { r: 1.0, g: 0.0, b: 0.0, a: 1.0 };

/// An Open button, and a dialog with a link and a base combo box whose popup holds an Apply button and a Settings icon button.
fn view(s: &St, cx: &mut Cx<St>) -> El {
    fn close(s: &mut St, tx: &mut Tx) { s.open = false; closed(s, tx) }
    let mut t = Theme::light();
    t.link.colors.content_visited = VISITED;
    let t = &t;
    let root = col().w_full().h_full().padding(16.0).fill(t.global_colors.panel_background)
        .child(row().child(button(s, t, "open", "Open", ButtonKind::Outlined, true, |s: &mut St| { s.open = true; opened(s, "dlg") })));
    if !s.open { return root }
    let scale = cx.env().scale;
    let base = ruwel::interaction::in_popup_scope("dlg", || combo_box(s, t, None, scale, BASE, "Base").w(80.0));
    let apply = || col().child(button(s, t, "apply", "Apply", ButtonKind::Outlined, true, |_: &mut St| {}))
        .child(ruwel::icon_button(s, t, &s.icons, scale, "settings", "Settings", AllIconsKeys::General::Settings, true, |_: &mut St| {}));
    let link = || (!s.without_link).then(|| ruwel::link(s, t, scale, "link", "Website", true, |_: &mut St| {}));
    root.child(dialog(cx, t, DialogSpec::new("dlg", "Options", 300.0), close, || row().gap(8.0).child(base).children(link()),
        || vec![ruwel::button::button_tx(s, t, "dlg_ok", "OK", ButtonKind::Default, true, close).autofocus()]))
        .child(dialog_popups(cx, "dlg", || s.base.then(|| combo_box_popup(s, cx, t, BASE, apply)).into_iter().collect()))
}

#[test]
fn a_control_in_a_popup_over_a_dialog_keeps_its_hover() {
    let mut ui = TestWindow::new(500.0, 300.0).open(St::default(), view);
    ui.click("open");
    ui.click("base");
    ui.hover("apply");
    assert!(ui.rt.state.ix.state("apply", true).hovered, "the button in the popup");
    ui.hover("dlg_ok");
    assert!(ui.rt.state.ix.state("dlg_ok", true).hovered, "and then the button of the dialog");
    assert!(!ui.rt.state.ix.state("apply", true).hovered);
}

/// The popup draws the hover: the icon button gets its background while the pointer is on it.
#[test]
fn a_popup_over_a_dialog_draws_the_hover() {
    let mut ui = TestWindow::new(500.0, 300.0).open(St::default(), view);
    ui.click("open");
    ui.click("base");
    // A point of the button beside its icon.
    let pixel = |ui: &mut Ui<St>| {
        let [x, y, _, h] = ui.get("settings").bounds;
        let host = ruwel::shared_popup::host_in(&ui.rt.state).unwrap();
        let popup = host.root_relative_rect(ruwel::shared_popup::id(&ui.rt.state, "base_popup").unwrap()).unwrap();
        let (x, y) = (((x + 2.0 - popup.x()) * 2.0) as usize, ((y + h / 2.0 - popup.y()) * 2.0) as usize);
        let (width, _, pixels) = ui.popup_pictures().remove("base_popup").unwrap();
        let at = (y * width as usize + x) * 4;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    };
    assert_eq!(pixel(&mut ui), [0xFF, 0xFF, 0xFF], "the popup's own background");
    ui.hover("settings");
    assert_eq!(pixel(&mut ui), [0xEB, 0xEC, 0xF0], "Int UI's background of a hovered icon button, Gray 12");
}

/// A link in a dialog that was activated is visited as long as it stays there, and no more when it goes and comes back, as in the window.
#[test]
fn a_link_in_a_dialog_forgets_its_visit_only_when_it_goes() {
    let mut ui = TestWindow::new(500.0, 300.0).open(St::default(), view);
    ui.click("open");
    ui.click("base");
    let visited = |ui: &Ui<St>| {
        let dialog = ruwel::shared_popup::id(&ui.rt.state, "dlg").unwrap();
        let elements = ruwel::shared_popup::host_in(&ui.rt.state).unwrap().popup_elements(dialog);
        elements.iter().find(|e| e.text.as_deref() == Some("Website")).unwrap().text_color == Some(VISITED)
    };
    assert!(!visited(&ui));
    ui.click("link");
    ui.hover("dlg_ok");
    for _ in 0..3 {
        ui.update(|_, _| {});
        ui.settle();
    }
    assert!(visited(&ui), "the link is still there");
    for without_link in [true, false] {
        ui.update(|s, _| s.without_link = without_link);
        ui.settle();
        assert_eq!(ui.has("link"), !without_link);
    }
    assert!(!visited(&ui), "the link went and came back");
}
