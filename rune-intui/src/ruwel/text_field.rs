//! TextField (Jewel's IntUiTextFieldStyling.kt): 144x28 dp minimum, 4 dp corners, 1 dp border,
//! 9 dp horizontal padding, and a 2 dp focus outline over the focused border.
use super::{BODY, Theme};
use rune::{El, TextEdit, row, text_input};

pub fn text_field<S: 'static>(t: Theme, key: &'static str, edit: &TextEdit, placeholder: &'static str,
                              enabled: bool, access: fn(&mut S) -> &mut TextEdit) -> El {
    let focused = edit.focused && enabled;
    let (bg, border, content, hint) = if t.dark {
        (t.gray(2), if !enabled { t.gray(5) } else if focused { t.blue(6) } else { t.gray(5) },
         if enabled { t.gray(12) } else { t.gray(7) }, t.gray(7))
    } else {
        (t.gray(14), if !enabled { t.gray(11) } else if focused { t.blue(4) } else { t.gray(9) },
         if enabled { t.gray(1) } else { t.gray(8) }, t.gray(8))
    };
    let input = text_input(edit, BODY).key(key).on_edit(move |s: &mut S| access(s))
        .placeholder(placeholder, hint).color(content).caret(content, t.blue(if t.dark { 3 } else { 11 }))
        .disabled(!enabled).w_full();
    let mut f = row().min_w(144.0).min_h(28.0).px(9.0).radius(4.0).fill(bg).border(1.0, border).center_y()
        .child(input);
    if focused { f = f.outline(2.0, -1.0, t.focus()); }
    f
}
