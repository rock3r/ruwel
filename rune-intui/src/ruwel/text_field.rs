//! TextField (Jewel's `TextField.kt`, styled by `theme.text_field`): a bordered field with a focus
//! outline over the focused border.
use super::text_context_menu::{HasTextMenu, TextMenuKeys, text_menu_area};
use super::{ComponentState, HasIx, Theme};
use rune::{Cx, El, TextEdit, row, text_input};

#[track_caller]
pub fn text_field<S: HasIx>(t: &Theme, key: &'static str, edit: &TextEdit, placeholder: &'static str,
                              enabled: bool, access: fn(&mut S) -> &mut TextEdit) -> El {
    field(t, key, edit, placeholder, enabled, access, false)
}

/// [`text_field`] with Jewel's text context menu (`ruwel::text_context_menu`): a right press opens
/// it, and Rune's own field menu stays shut. The app attaches `text_context_menu` at the window
/// root.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn text_field_with_menu<S: HasTextMenu>(cx: &Cx<S>, s: &S, t: &Theme, keys: TextMenuKeys, edit: &TextEdit, placeholder: &'static str,
                                             enabled: bool, access: fn(&mut S) -> &mut TextEdit) -> El {
    text_menu_area(cx, s, field(t, keys.field, edit, placeholder, enabled, access, true), keys, enabled, access)
}

#[track_caller]
fn field<S: HasIx>(t: &Theme, key: &'static str, edit: &TextEdit, placeholder: &'static str,
                   enabled: bool, access: fn(&mut S) -> &mut TextEdit, own_menu: bool) -> El {
    let caller = std::panic::Location::caller();
    let focused = edit.focused && enabled;
    let (c, m) = (&t.text_field.colors, &t.text_field.metrics);
    // Rune's text input reports focus but not hover or press, so those stay false. Window
    // activation does not change any text field colour in Jewel (every `active` value is the
    // normal one), so it is not read here.
    let st = ComponentState { enabled, focused, ..ComponentState::default() };
    let (border, content, caret) = (c.border_for(st), c.content_for(st), c.caret_for(st));
    // Jewel's disabled background is unspecified. Ruwel keeps the normal background, as the spike
    // did; the text field's own issue checks this against Jewel's pixels.
    let bg = c.background_for(st).unwrap_or(c.background);
    if !key.starts_with("__insp_") {
        super::inspector::record_component(key, "TextField", caller, Some(st), || {
            let sel = edit.range();
            vec![
                ("text_len", format!("{} chars", edit.text.chars().count())),
                ("selection", format!("{}..{}", sel.0, sel.1)),
                ("placeholder", format!("{placeholder:?}")),
            ]
        });
    }
    let input = text_input(edit, t.body()).rounded_lines().trim_lines().single_line().on_edit(move |s: &mut S| access(s))
        .placeholder(placeholder, c.placeholder).color(content).caret(caret, t.extras.text_selection_background)
        .disabled(!enabled).w_full()
        // The field's press, down and up, goes to its drag too (`input_press_drags`, from
        // rune-ruwel-input.patch), which notes it as a control's press is (`note_press`): a press
        // in the field hides a tooltip around it (#285).
        .on_drag(|s: &mut S, d, _| super::interaction::note_press(s, d.phase)).input_press_drags()
        // An empty field focuses when the press comes up inside it, as Jewel's does: Compose's
        // mouse selection has no text to start on, so only its tap focuses the field. A field with
        // text focuses on the press, as Rune's does (#292).
        .input_focus_empty_on_release()
        // Compose's text field draws its selection without the focus too, as after a right press
        // on a field that doesn't take the focus (`ruwel::text_context_menu`).
        .input_selection_unfocused();
    // A field with Jewel's menu takes the secondary press itself, so Rune's field menu, which
    // focuses the field and moves its caret, stays shut; the menu area opens Jewel's as the press
    // goes down.
    let input = if own_menu { input.on_secondary_press(|_: &mut S, _, _| {}) } else { input };
    let p = &m.content_padding;
    // The key is on the field's box, as a test tag on Jewel's TextField marks the whole field: the
    // focus of the input inside is reported under it.
    let mut f = row().key(key).min_w(m.min_size.width).min_h(m.min_size.height).pl(p.start).pr(p.end).pt(p.top).pb(p.bottom)
        .radius(m.corner_size).fill(bg).border(m.border_width, border).center_y()
        .child(input);
    // The focus outline is centred on the border.
    if focused { let w = t.global_metrics.outline_width; f = f.outline(w, -w / 2.0, t.global_colors.outlines.focused); }
    f
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use rune::{Cx, Env, Key, KeyEvent, Mods, col};

    #[derive(Default)]
    struct S { ix: Ix, edit: TextEdit }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        col().padding(8.0).child(text_field(&Theme::light(), "tf", &s.edit, "Name", true, |s: &mut S| &mut s.edit).w(160.0))
    }

    #[test]
    fn text_field_exposes_single_line_role_and_strips_line_breaks() {
        fn collect_roles(node: &serde_json::Value, out: &mut Vec<String>) {
            if let Some(r) = node.get("role").and_then(|v| v.as_str()) { out.push(r.to_owned()); }
            if let Some(cs) = node.get("children").and_then(|v| v.as_array()) {
                for c in cs { collect_roles(c, out); }
            }
        }
        let mut rt = crate::ruwel::fonts::runtime(S::default(), view, (200.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let mut roles = Vec::new();
        collect_roles(&rt.accessibility_json(), &mut roles);
        assert!(roles.iter().any(|r| r == "text-input"), "{roles:?}");
        assert!(!roles.iter().any(|r| r == "multiline-text-input"), "{roles:?}");

        rt.key(KeyEvent { key: Key::Tab, mods: Mods::default() });
        rt.frame(1.0 / 60.0);
        rt.paste("hello\nworld");
        rt.frame(1.0 / 60.0);
        rt.key(KeyEvent { key: Key::Enter, mods: Mods { shift: true, ..Mods::default() } });
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.edit.text, "helloworld");
    }
}
