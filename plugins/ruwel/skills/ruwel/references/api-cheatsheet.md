# Ruwel and Rune API Cheatsheet

## Contents
- [Module Imports and Exports](#module-imports-and-exports)
- [Interaction, State, and Buttons](#interaction-state-and-buttons)
- [Scrollables, Text Fields, Popups, and Inspector](#scrollables-text-fields-popups-and-inspector)
- [Theme Tokens and Color Blending](#theme-tokens-and-color-blending)
- [Rune Element and Headless Test Helpers](#rune-element-and-headless-test-helpers)

---

## Module Imports and Exports

- **Top-level `ruwel::*`**: `Theme`, `ComponentState`, `HasIx`, `Ix`, `interactive`, `track_window_activation`, `button`, `button_with`, `Content`, `ButtonKind`, `segmented_control`, `segmented_control_with`, `chip_with`, `toggleable_chip_with`, `radio_button_chip_with`, `TextField`, `Outline`, `text_field`, `text_field_with_menu`, `circular_progress_indicator`, `indeterminate_horizontal_progress_bar`, `vertically_scrollable_container`, `horizontally_scrollable_container`, `HasScrolls`, `ScrollKeys`, `Scrolls`, `TooltipState`, `tooltip_area`, `tooltip_popup`, `ListComboBoxProps`, `ListComboState`, `list_combo_box`, `list_combo_box_popup`, `IconButton`, `IconButtonKind`, `badge`, `clickable_badge`, `default_banner`, `inline_banner`, `BannerLink`, `BannerIcon`, `BannerMore`, `divider`, `on_off_button`.
- **Submodules**:
  - `ruwel::button::{button_tx, styled_button, button_tx_with, styled_button_with}`
  - `ruwel::banner::{more_entries, MAX_LINK_ACTIONS}`: a banner with more than three link actions takes `Some(&BannerMore::new(key, open, on_open, menu_props))`, and the app shows `menu::popup_menu(cx, s, t, icons, menu_props, more_entries(&links))` at the window root while it is open
  - `ruwel::link::dropdown_link` (a link that opens a menu)
  - `ruwel::menu::{popup_menu, MenuEntry, MenuProps}`
  - `ruwel::text_context_menu::{HasTextMenu, TextMenuKeys, TextMenuState, text_context_menu}`
  - `ruwel::inspector::{enable_in_release, inspector_enabled}`
  - `ruwel::fonts::{FAMILIES, JEWEL_FONTS, text_system, runtime}`
  - `ruwel::popup::{PopupHandlers, PopupProperties, popup_layer}`
  - `ruwel::theme::{ButtonStyle, ScrollbarPlatform, TrackClickBehavior, VisibilityKind}`

## Interaction, State, and Buttons

```rust
// ComponentState token selection (precedence: disabled -> focused/pressed/hovered/active -> normal)
let st: ComponentState = s.ix().state(key, enabled); // optional .with_selected(bool)
st.choose(normal, disabled, focused, pressed, hovered, active) -> T // 6 args
st.choose_border(normal, disabled, focused, pressed, hovered) -> T  // 5 args

Ix::tracking_activation() -> Ix // use in app/test state init instead of Ix::default()
interactive::<S>(el, key: &'static str, enabled: bool) -> El
track_window_activation::<S>(root: El) -> El

// Closure-capable buttons (note module: ruwel::button::*)
button_tx<S: HasIx>(s: &S, t: &Theme, key: &'static str, label: &'static str,
    kind: ButtonKind, enabled: bool, on_click: impl Fn(&mut S, &mut Tx) + Clone + 'static) -> El
styled_button<S: HasIx>(s: &S, t: &Theme, key: &'static str, label: &'static str,
    style: &ButtonStyle, enabled: bool, on_click: impl Fn(&mut S, &mut Tx) + Clone + 'static) -> El
// Content slots (#440): the slot gets the button's Content (color, font, state, theme) for its state;
// `label` names the button for accessibility. c.text(s) draws a label as `button` does.
button_with<S: HasIx>(s, t, key, label, kind, enabled, on_click: impl Fn(&mut S) + Clone + 'static,
    content: impl FnOnce(&Content) -> El) -> El
tooltip_area<S: HasIx>(style: &TooltipStyle,
    state_mut: impl Fn(&mut S) -> &mut TooltipState + Copy + 'static, content: El) -> El
```

## Scrollables, Text Fields, Popups, and Inspector

```rust
// Note: Cx<S> is generic over app state S.
pub struct ScrollKeys { pub container: &'static str, pub content: &'static str, pub scrollbar: &'static str }
pub trait HasScrolls { fn scrolls(&self) -> &Scrolls; } // Note: no scrolls_mut method
let sb_style = t.scrollbar.style(ScrollbarPlatform::host(), VisibilityKind::WhenScrolling, TrackClickBehavior::JumpToSpot);
vertically_scrollable_container(s, cx: &Cx<S>, t, scale, keys, &sb_style, content) // bound height on container

pub struct TextMenuKeys { pub field: &'static str, pub menu: &'static str,
    pub cut: &'static str, pub copy: &'static str, pub paste: &'static str, pub select_all: &'static str }
pub trait HasTextMenu: HasIx + Sized + 'static {
    fn text_menu(&self) -> &TextMenuState<Self>;
    fn text_menu_mut(&mut self) -> &mut TextMenuState<Self>;
}
text_field_with_menu(cx: &Cx<S>, s, t, keys, edit, placeholder, enabled,
    access: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static) -> El
text_context_menu(cx: &Cx<S>, s, t, icons: &Icons) -> Option<El> // attach at root when Some
TextField::new(key).placeholder(p).enabled(b).read_only(b).outline(Outline::of(w, e))
    .on_edit(|s| &mut s.edit).on_submit(|s, tx| ...).leading(el).trailing(el).view(t, &s.edit) -> El

cx.window_layout(anchor_key) -> Option<[f32; 4]> // [x, y, w, h] in window coordinates (for in-window popups)
ruwel::inspector::enable_in_release() // 0-arg startup opt-in before window launch
```

- **Launching an app:** start it with `ruwel::inspector::attach(spec, is_dark)`, or, with `rune::App::new(spec)` directly, call `.skia_pens(true)`. Compose places glyph pens on Skia's quarter pixels, where Rune's CoreText modes floor them to half pixels at Inter 13 and 2x, so without it a glyph after the first draws up to half a pixel left of Jewel's (#449). `ruwel::fonts::text_system` and `runtime` set it for headless tests.

## Theme Tokens and Color Blending

- **Global colors and metrics:** `t.is_dark`, `t.content_color`, `t.body()`, `t.global_colors.panel_background`, `t.global_colors.borders.{normal, focused, disabled}`, `t.global_colors.outlines.{focused, warning, error, focused_warning, focused_error}`, `t.global_colors.text.{normal, selected, disabled, disabled_selected, info, error, warning}`, `t.global_metrics.{outline_width, row_height}`.
- **Accents and selected states:** `t.palette.blue(idx)`, `t.button.default.colors.{background, content}`, `t.horizontal_progress_bar.colors.{track, progress}`, and `t.checkbox`. Derive track, thumb, and disabled tokens from `&Theme` for Light and Dark parity.
- **Buttons and text fields:** `t.button.default.colors` exposes `.background*` (`Option<Color>`), `.content*` (`Color`), `.border`, `.border_focused`, `.border_pressed`, `.border_hovered` (`Color`), and `.border_disabled` (`Option<Color>`). Text field styling lives in `t.text_field.{colors, metrics}`.
- **Linear-light vs. sRGB blending:** `rune::theme::blends_srgb()` returns the active blend mode; `rune::theme::for_blend(color, backdrop)` converts an sRGB translucent color for linear-light headless runs; `rt.set_srgb_blend(true)` matches on-screen sRGB `App` blending in tests.

## Rune Element and Headless Test Helpers

- **Builders:** `col()`, `row()`, `el()`, `text(s)` with `.font(t.body())`, `.color(c)`, `.rounded_lines()`, `.trim_lines()`, `.padding(f32)`, `.pl()`/`.pr()`/`.pt()`/`.pb()`, `.gap()`, `.w()`/`.h()`/`.min_w()`/`.min_h()`/`.w_full()`/`.h_full()`/`.grow(1.0)`, `.center()`, `.center_y()`, `.radius()`, `.fill()`, `.border(w, color)`, `.pin(left: Option<f32>, top, right, bottom)`, `.inert()`, `.a11y_hidden()`, `.role("button" | "switch" | ...)`, `.label(s)`, `.checked(bool)`, `.focusable(bool)`, `.disabled(bool)`, `.no_focus_ring()`, `.motion(rune::Spring::NONE)`, `.on_press_tx(...)`, `.on_key(...)`, `.on_key_up(...)`, `.on_key_preview(...)`.
- **Activation keys:** Space is `Key::Text(t) if t == " "` and Enter is `Key::Enter` (press on key-down, activate on key-up when focused and pressed; ignore repeats with `!tx.key_repeat()`).
- **Headless tests:** `let mut rt = ruwel::fonts::runtime(state, view, (w, h), Env::new(dark, scale));`
  - `rt.frame(1.0 / 60.0) -> bool` (`moving`), `rt.wake_deadline() -> Option<_>`, `rt.find(key) -> Option<(f32, f32)>`, `rt.state.<field>`, `rt.key(KeyEvent { key, mods })`, `rt.key_up(KeyEvent { key, mods })`, `TextEdit::new("")`, `Key::Text("a".to_string())`.
