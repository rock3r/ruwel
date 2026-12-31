//! The showcase's Typography page, as Jewel's showcase has it (`components/Typography.kt`, #569): a
//! "Long text" checkbox, a divider, then one row per text style of the theme's typography, with the
//! style's name in a 64-point column in the info colour, aligned to its end, beside a sample in that
//! style, both on the first baseline (#556); a divider, and an info text. The `typography` parity
//! fixture draws the same page. Each name is keyed `ty_<style>_name` and each sample `ty_<style>`.
use crate::ruwel::{HasIx, Icons, Orientation, Theme, checkbox, divider, info_text, wrapping::wrapping_text};
use rune::{Align, El, col, row, text};

pub const SHORT_TEXT: &str = "The quick brown fox jumps over the lazy dog";
pub const LONG_TEXT: &str = "Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor \
    incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco \
    laboris nisi ut aliquip ex ea commodo consequat.";

/// One row of the page: the style's name, 64 points wide and aligned to its end in the info colour,
/// beside `sample`, which takes the rest of the row. Both sit on the first baseline, as Jewel's
/// `alignByBaseline()` puts them; the sample's box takes its text's baseline.
fn text_showcase(t: &Theme, key: &str, name: &'static str, blurb: &'static str, sample: El) -> El {
    let label = row().key(format!("{key}_name")).label(name).w(64.0)
        .child(text(name).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).align(Align::End).w_full().color(t.global_colors.text.info));
    // The sample is keyed and named as Jewel's Text is: as wide as its text, or, when the text is
    // wider than the rest of the row, as wide as the row and wrapped. A row item that starts at its
    // text's width and shrinks to fit does that; its box takes the rest of the row.
    row().w_full().gap(8.0).items_baseline()
        .child(label)
        .child(row().grow(1.0).min_w(0.0).child(col().key(key.to_owned()).label(blurb).shrink().child(sample)))
}

/// The page: `long` picks the paragraph that wraps, and `toggle` flips it.
pub fn page<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, long: bool, toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    let ty = &t.typography;
    let blurb = if long { LONG_TEXT } else { SHORT_TEXT };
    let styles = [
        ("ty_h0", "H0", &ty.h0_text_style), ("ty_h1", "H1", &ty.h1_text_style), ("ty_h2", "H2", &ty.h2_text_style),
        ("ty_h3", "H3", &ty.h3_text_style), ("ty_h4", "H4", &ty.h4_text_style), ("ty_label", "Label", &ty.label_text_style),
        ("ty_regular", "Regular", &ty.regular), ("ty_medium", "Medium", &ty.medium), ("ty_small", "Small", &ty.small),
        ("ty_editor", "Editor", &ty.editor_text_style), ("ty_console", "Console", &ty.console_text_style),
    ];
    let rows = col().w_full().py(16.0).gap(8.0)
        .children(styles.into_iter().map(|(key, name, style)| {
            text_showcase(t, key, name, blurb, wrapping_text(style, scale, blurb).color(t.content_color))
        }))
        .child(divider(t, Orientation::Horizontal).w_full())
        .child(text_showcase(t, "ty_info", "Info", blurb, info_text(t, scale, blurb)));
    col().w_full().items_start()
        .child(checkbox(s, t, icons, scale, "ty_long", "Long text", long, true, toggle))
        .child(divider(t, Orientation::Horizontal).w_full())
        .child(rows)
}
