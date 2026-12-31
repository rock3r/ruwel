//! SegmentedControl (Jewel's `SegmentedControl.kt` and `SegmentedControlButton.kt`, styled by
//! `theme.segmented_control` and `theme.segmented_control_button`): a row of buttons, one of them
//! selected, inside one border.
//!
//! As in Jewel, the control takes focus and the keyboard as a whole; its buttons take the pointer but
//! never focus. When Right comes up the next button is selected, when Left comes up the one before,
//! and at either end nothing changes. A held arrow's repeats are key presses, which the control
//! ignores, so a held arrow selects once, on release. Space and Enter do nothing.
use super::content::Content;
use super::{HasIx, Theme, UiKey, interactive};
use rune::{El, row};

/// A Jewel segmented control keyed `key`, with one button per `(key, label)` in `buttons` and the
/// button at `selected` selected. The keys may be built at run time (`impl Into<UiKey>`), and
/// `buttons` may be a slice the app builds, such as a `Vec` from its data (#526). `on_select` runs with a button's index when the pointer selects it
/// or an arrow key moves the selection to it; the app then selects it, as Jewel's `onSelect` asks.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn segmented_control<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, buttons: &[(impl Into<UiKey> + Clone, impl AsRef<str>)],
                                   selected: usize, enabled: bool, on_select: impl Fn(&mut S, usize) + Clone + 'static) -> El {
    segmented_control_with(s, t, key, buttons, selected, enabled, on_select, |i, c| c.text(buttons[i].1.as_ref()))
}

/// [`segmented_control`] whose buttons' content is a slot, as Jewel's `SegmentedControlButtonData`
/// `content` (#514): `content` gets a button's index in `buttons` and its [`Content`], the content
/// colour and text style for the button's state, and returns the button's content. Each button's
/// label in `buttons` names it for accessibility.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn segmented_control_with<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, buttons: &[(impl Into<UiKey> + Clone, impl AsRef<str>)],
                                        selected: usize, enabled: bool, on_select: impl Fn(&mut S, usize) + Clone + 'static,
                                        content: impl Fn(usize, &Content) -> El) -> El {
    let key: UiKey = key.into();
    let ix = s.ix();
    let st = ix.state(&key, enabled);
    let (cm, cc) = (&t.segmented_control.metrics, &t.segmented_control.colors);
    let (bm, bc) = (&t.segmented_control_button.metrics, &t.segmented_control_button.colors);
    let control_focused = st.focused && st.enabled;

    let mut items = row().center_y();
    for (i, (button_key, label)) in buttons.iter().enumerate() {
        let (button_key, label): (UiKey, &str) = (button_key.clone().into(), label.as_ref());
        let bs = ix.state(&button_key, st.enabled).with_selected(i == selected);
        let content = row().min_h(bm.min_size.height.unwrap_or(0.0))
            .pl(bm.segmented_button_padding.start).pr(bm.segmented_button_padding.end)
            .pt(bm.segmented_button_padding.top).pb(bm.segmented_button_padding.bottom).center()
            .child(content(i, &Content { color: bc.content_for(bs), font: t.body(), state: bs, theme: t }));
        let content = match bm.min_size.width { Some(w) => content.min_w(w), None => content };
        // Jewel's buttons are selectable with the radio button role, and cannot take focus. They have
        // no test tag in Jewel, so the button has no key here: `button_key` names it for hover and
        // press, and keys a box around it that accessibility tools do not see, for its laid-out
        // size. The border is centred on the button's edge (`Stroke.Alignment.Center`).
        let b = row().role("radio").label(label).checked(i == selected).disabled(!enabled)
            .radius(radius(bm.corner_size, &button_key, bm.min_size.height.unwrap_or(0.0))).fill(bc.background_for(bs, control_focused))
            .outline(bm.border_width, -bm.border_width / 2.0, bc.border_for(bs, control_focused))
            .child(content);
        let b = interactive::<S>(b, button_key.clone(), enabled);
        let pick = on_select.clone();
        let b = if enabled { b.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); pick(s, i) }) } else { b };
        items = items.child(row().key(button_key.as_str()).role("none").child(b));
    }

    // The row takes focus and the arrows, as Jewel's `focusable` and `onKeyEvent` row does, and
    // carries the control's key. Jewel's test tag sits on the box around the row; the box and the
    // row have the same bounds, and the oracles name a focused node by its nearest tagged ancestor.
    let n = buttons.len();
    // Before the first layout, a control is at least as tall as a button and its two borders.
    let control_min_h = bm.min_size.height.unwrap_or(0.0) + 2.0 * cm.border_width;
    // Rune makes a node with pointer handlers a button, and Jewel's row is no button, so the row
    // only follows focus here; the box around it takes hover and press for the control's state.
    let focus_row = row().key(key.as_str()).focusable(enabled).no_focus_ring().padding(cm.border_width).center()
        .radius(radius(cm.corner_size, &key, control_min_h)).child(items);
    let focus_row = if !enabled { focus_row } else {
        let focus_key = key.clone();
        focus_row
            .chain_on_focus_change(move |s: &mut S, focused, tx| {
                tx.instant();
                let ix = s.ix_mut();
                let is = |k: &Option<UiKey>| k.as_ref() == Some(&focus_key);
                if focused { ix.focused = Some(focus_key.clone()) } else if is(&ix.focused) { ix.focused = None }
                // As `interactive` does: losing focus ends a press the control holds.
                if !focused {
                    if is(&ix.pressed) { ix.pressed = None }
                    if is(&ix.press_left) { ix.press_left = None }
                }
            })
            // Arrow presses and their repeats are taken, so Rune does not move focus with them.
            .on_key(|_: &mut S, k, _| matches!(k.key, rune::Key::Left | rune::Key::Right))
            .on_key_up(move |s: &mut S, k, tx| match k.key {
                rune::Key::Right => { if selected + 1 < n { tx.instant(); on_select(s, selected + 1) } true }
                rune::Key::Left => { if selected > 0 { tx.instant(); on_select(s, selected - 1) } true }
                _ => false,
            })
    };
    // The box behind the row draws the control's border. Jewel centres it (`Stroke.Alignment.Center`)
    // on the box's shape shrunk by the border width (`expand = -borderWidth`), so its middle runs one
    // border width inside the box, over the buttons' own borders. With focus, Jewel's focus outline
    // goes around the box.
    // Jewel marks the buttons of a disabled control disabled, not the control itself. `role("none")`
    // keeps this pointer-tracking box from becoming an unnamed button around the radio buttons.
    let b = row().role("none").radius(radius(cm.corner_size, &key, control_min_h))
        .outline(cm.border_width, -(cm.border_width + cm.border_width / 2.0), cc.border_for(st)).child(focus_row);
    let b = interactive::<S>(b, key.clone(), enabled);
    // Jewel's focus outline (`Stroke.Alignment.Outside`) also goes around the box's shape shrunk by
    // the border width, so it starts one border width inside the box. Its box is always there, so
    // gaining focus does not move the focused row in the tree; without focus it draws nothing.
    let outline = if control_focused { t.global_metrics.outline_width } else { 0.0 };
    row().radius(radius(cm.corner_size, &key, control_min_h)).outline(outline, -cm.border_width, t.global_colors.outlines.focused).child(b)
}

/// The radius of a corner on the element keyed `key`. Compose takes a percentage corner of the
/// shape's real size, so a percentage is taken of the element's laid-out size; before the first
/// layout, `min_h` stands in for its shorter side, and `layout_size` runs the view again once the
/// size is known, in the same commit. Int UI's segmented controls use 3 dp.
fn radius(size: super::theme::CornerSize, key: &str, min_h: f32) -> f32 {
    let [w, h] = rune::memo::layout_size(key).unwrap_or([f32::MAX, min_h]);
    size.resolve(w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::AccessibilityValue;
    use crate::ruwel::{Ix, theme::CornerSize};
    use rune::{Cx, Env, col};

    struct S { ix: Ix, theme: Theme }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const BUTTONS: [(&str, &str); 2] = [("a", "Alpha"), ("b", "Beta")];
    fn view(s: &S, _: &mut Cx<S>) -> El { col().child(segmented_control(s, &s.theme, "seg", &BUTTONS, 0, true, |_, _| {})) }

    #[derive(Default)]
    struct Rows { ix: Ix, picked: [usize; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    const ROW_BUTTONS: [&[(&str, &str)]; 2] = [&[("r0_a", "Alpha"), ("r0_b", "Beta")], &[("r1_a", "Alpha"), ("r1_b", "Beta")]];

    /// Segmented controls built from rows, each callback capturing its row's index (#442): a press
    /// picks the button in its own row only.
    #[test]
    fn callbacks_capture_their_row() {
        fn rows_view(s: &Rows, _: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let mut c = col().padding(8.0).gap(8.0);
            for (row, key) in ["seg_0", "seg_1"].into_iter().enumerate() {
                c = c.child(segmented_control(s, &t, key, ROW_BUTTONS[row], s.picked[row], true, move |s: &mut Rows, i| s.picked[row] = i));
            }
            c
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (240.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("r1_b").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.1);
        rt.pointer_up(x, y);
        rt.frame(0.2);
        assert_eq!(rt.state.picked, [0, 1]);
    }

    /// A percentage corner is taken of the laid-out size, as Compose does, for the control and for
    /// each button: a control 29.5 pt tall with a 50% corner has 14.75 pt corners, and its 27.5 pt
    /// buttons 13.75 pt ones, not half of the 22 pt minimum.
    #[test]
    fn a_percent_corner_follows_the_laid_out_size() {
        let mut theme = Theme::light();
        theme.segmented_control.metrics.corner_size = CornerSize::Percent(50.0);
        theme.segmented_control_button.metrics.corner_size = CornerSize::Percent(50.0);
        let mut rt = crate::ruwel::fonts::runtime(S { ix: Ix::default(), theme }, view, (240.0, 80.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let control = els.iter().find(|e| e.key.as_deref() == Some("seg")).unwrap();
        assert_eq!((control.rect[3], control.radius), (29.5, 29.5 * 0.5), "{:?}", control.rect);
        for key in ["a", "b"] {
            let wrapper = els.iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
            let button = els.iter().find(|e| e.path.starts_with(&format!("{}/", wrapper.path)) && e.radius > 0.0).unwrap();
            let side = button.rect[2].min(button.rect[3]);
            assert_eq!((side, button.radius), (27.5, 27.5 * 0.5), "{key}: {:?}", button.rect);
        }
    }

    #[test]
    fn the_accessibility_tree_has_no_button_wrapper_around_the_radio_buttons() {
        fn collect(node: &serde_json::Value, roles: &mut Vec<(String, Option<String>, Option<String>)>) {
            if let Some(role) = node.get("role").and_then(|v| v.as_str()) {
                let key = node.get("key").and_then(|v| v.as_str()).map(str::to_owned);
                let name = node.get("name").and_then(|v| v.as_str()).map(str::to_owned);
                roles.push((role.to_owned(), key, name));
            }
            if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
                for c in children { collect(c, roles); }
            }
        }
        let mut rt = crate::ruwel::fonts::runtime(S { ix: Ix::default(), theme: Theme::light() }, view, (240.0, 80.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let mut roles = Vec::new();
        collect(&rt.accessibility_value(), &mut roles);
        assert!(!roles.iter().any(|(r, _, _)| r == "button" || r == "default-button"), "{roles:?}");
        assert!(roles.iter().any(|(r, k, _)| r == "group" && k.as_deref() == Some("seg")), "{roles:?}");
        let radios: Vec<&str> = roles.iter().filter(|(r, _, _)| r == "radio-button").filter_map(|(_, _, l)| l.as_deref()).collect();
        assert_eq!(radios, vec!["Alpha", "Beta"]);
    }

    /// A segmented control built from the app's data (#526): its key and each button's key are
    /// made at run time, and its buttons are a `Vec`. A press picks a button, the arrows move the
    /// selection, and each control keeps its own focus and hover.
    #[test]
    fn keys_and_buttons_built_at_run_time() {
        struct Doc { id: u32, views: Vec<String> }
        struct Docs { ix: Ix, docs: Vec<Doc>, picked: Vec<usize> }
        impl HasIx for Docs {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn docs_view(s: &Docs, _: &mut Cx<Docs>) -> El {
            let t = Theme::light();
            let mut c = col().padding(8.0).gap(8.0);
            for (row, d) in s.docs.iter().enumerate() {
                let buttons: Vec<(String, &str)> = d.views.iter().enumerate().map(|(i, v)| (format!("doc{}_view{i}", d.id), v.as_str())).collect();
                c = c.child(segmented_control(s, &t, format!("doc{}", d.id), &buttons, s.picked[row], true,
                    move |s: &mut Docs, i| s.picked[row] = i));
            }
            c
        }
        let views = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        let docs = vec![Doc { id: 7, views: views(&["Text", "Split", "Preview"]) }, Doc { id: 9, views: views(&["Text", "Preview"]) }];
        let mut rt = crate::ruwel::fonts::runtime(Docs { ix: Ix::default(), docs, picked: vec![0, 0] }, docs_view, (320.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("doc9_view1").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.1);
        rt.pointer_up(x, y);
        rt.frame(0.2);
        assert_eq!(rt.state.picked, [0, 1]);
        // The press focused doc9 only; Left comes up and selects the button before.
        assert_eq!(rt.state.ix.focused.as_deref(), Some("doc9"));
        let left = rune::KeyEvent { key: rune::Key::Left, mods: rune::Mods::default() };
        rt.key(left.clone());
        rt.frame(0.3);
        rt.key_up(left);
        rt.frame(0.4);
        assert_eq!(rt.state.picked, [0, 0]);
        assert_eq!(rt.state.ix.hovered.as_deref(), Some("doc9_view1"));
    }
}
