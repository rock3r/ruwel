//! TextField (Jewel's `TextField.kt`, styled by `theme.text_field`): a bordered field with a focus
//! outline over the focused border.
use super::Theme;
use rune::{El, TextEdit, row, text_input};

pub fn text_field<S: 'static>(t: &Theme, key: &'static str, edit: &TextEdit, placeholder: &'static str,
                              enabled: bool, access: fn(&mut S) -> &mut TextEdit) -> El {
    let focused = edit.focused && enabled;
    let (c, m) = (&t.text_field.colors, &t.text_field.metrics);
    // TextFieldColors: disabled > focused > normal. Rune's text input has no hover or press state.
    let (bg, border, content, caret) = if !enabled {
        (c.background_disabled, c.border_disabled, c.content_disabled, c.caret_disabled)
    } else if focused {
        (Some(c.background_focused), c.border_focused, c.content_focused, c.caret_focused)
    } else {
        (Some(c.background), c.border, c.content, c.caret)
    };
    // Jewel's disabled background is unspecified. Ruwel keeps the normal background, as the spike
    // did; the text field's own issue checks this against Jewel's pixels.
    let bg = bg.unwrap_or(c.background);
    let input = text_input(edit, t.body()).key(key).on_edit(move |s: &mut S| access(s))
        .placeholder(placeholder, c.placeholder).color(content).caret(caret, t.extras.text_selection_background)
        .disabled(!enabled).w_full();
    let p = &m.content_padding;
    let mut f = row().min_w(m.min_size.width).min_h(m.min_size.height).pl(p.start).pr(p.end).pt(p.top).pb(p.bottom)
        .radius(m.corner_size).fill(bg).border(m.border_width, border).center_y()
        .child(input);
    // The focus outline is centred on the border.
    if focused { let w = t.global_metrics.outline_width; f = f.outline(w, -w / 2.0, t.global_colors.outlines.focused); }
    f
}
