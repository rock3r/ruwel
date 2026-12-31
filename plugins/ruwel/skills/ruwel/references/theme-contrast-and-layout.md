# Colours, layout and text

## Colours

- **Make the theme in the view:** `if cx.env().system_dark { Theme::dark() } else { Theme::light() }`. An app with a setting reads
  the setting.
- **Common tokens:** `t.global_colors.panel_background`, `t.global_colors.borders.normal`,
  `t.global_colors.outlines.{focused, error, warning}`, `t.global_colors.text.{normal, info, disabled, selected, error, warning}`,
  `t.content_color`, `t.global_metrics.{row_height, outline_width}`. Each component has its style too, such as `t.button.default.colors`.
- **No fixed colours in a view.** If you need one, `rune::color::hex("#2563EB")` reads it. See
  [../../rune/references/color-and-testing.md](../../rune/references/color-and-testing.md).
- **Prefer an opaque token** to black or white with a low alpha, which is right in only one theme. Colours blend in sRGB, on the screen
  and in tests, as in Jewel.
- **The tokens are Jewel's.** Do not change one because a contrast check fails.
- **An app in another language** gives the components' own texts, such as Cut or "Close tab", to every theme that it makes:
  `Theme::dark().with_texts(texts)`, with a `ruwel::theme::Texts`. A theme without it is in English.
  The texts of `ruwel_app` are in its field `app`: `about`, `tasks`, `notifications`, `command_palette`, `keymap_page`, `shortcut_field`,
  `log_viewer`, `profiler`, `usage`, `settings`, `registry`, `safe_mode`, `updates`, `bug_report`, `screenshot` and `internal_error`.
  `notifications::poll`, `Registry::poll`, `Updates::poll`, `updates::check`, `BugReport::poll`, `caught` and `notify_error` take the same
  ones, for a screen reader.

## Layout

- **One border.** `TextField`, `TextArea`, `segmented_control` and outlined buttons draw their own border and background.
- **A border takes no space.** `.border(..)` paints over the edge of the content, so add `.padding(..)`.
- **A label that can be long** needs `.grow(1.0).min_w(0.0)` in its row. Then it can wrap or end with an ellipsis.
- **A part that scrolls or fills the rest** needs `.grow(1.0).min_h(0.0)`, and each column above it too.

## Text

- **A label:** `text(..).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content)`,
  with a colour. Then its height and place are Jewel's. `text_box_edge` keeps a character that the font lacks, a larger run or
  an inline image inside the label.
- **More than one line:** `ruwel::wrapping::wrapping_text(&t.default_text_style, scale, s)`. To be only as wide as its text, put it in
  `col().key(k).shrink()`.
- **Texts of different sizes in a row:** `row().items_baseline()`, or `.self_baseline()` on some children. A row
  takes its own baseline from its first child. So for an icon at the left of a text, put the text first in a `row_reverse()`.
- **Fonts** are Inter and JetBrains Mono, from `ruwel::fonts`. See [start.md](start.md).

## Icons

`icons.of(AllIconsKeys::General::Settings).size(16.0).view(cx, t)` takes the variant for the theme and the scale of the window. Never
stretch an icon, and never pass a fixed scale.
