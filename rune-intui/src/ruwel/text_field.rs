//! TextField (Jewel's `TextField.kt`, styled by `theme.text_field`): a bordered field with a focus
//! outline over the focused border.
use super::{ComponentState, Theme};
use rune::{El, TextEdit, row, text_input};

pub fn text_field<S: 'static>(t: &Theme, key: &'static str, edit: &TextEdit, placeholder: &'static str,
                              enabled: bool, access: fn(&mut S) -> &mut TextEdit) -> El {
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
