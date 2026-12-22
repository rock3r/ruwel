# Ruwel and Rune API Cheatsheet

## Contents
- [Module Imports and Exports](#module-imports-and-exports)
- [Interaction, State, and Buttons](#interaction-state-and-buttons)
- [Scrollables, Text Fields, Popups, and Inspector](#scrollables-text-fields-popups-and-inspector)
- [Theme Tokens and Color Blending](#theme-tokens-and-color-blending)
- [Rune Element and Headless Test Helpers](#rune-element-and-headless-test-helpers)

---

## Module Imports and Exports

- **Top-level `ruwel::*`**: `Theme`, `ComponentState`, `HasIx`, `Ix`, `UiKey`, `interactive`, `track_window_activation`, `Label`, `button`, `button_with`, `Content`, `ButtonKind`, `segmented_control`, `segmented_control_with`, `chip_with`, `toggleable_chip_with`, `radio_button_chip_with`, `TextField`, `Outline`, `text_field`, `text_field_with_menu`, `circular_progress_indicator`, `indeterminate_horizontal_progress_bar`, `indeterminate_horizontal_progress_bar_filling`, `vertically_scrollable_container`, `horizontally_scrollable_container`, `HasScrolls`, `ScrollKeys`, `Scrolls`, `TooltipState`, `tooltip_area`, `tooltip_popup`, `ListComboBoxProps`, `ListComboState`, `list_combo_box`, `list_combo_box_popup`, `IconButton`, `IconButtonKind`, `badge`, `clickable_badge`, `default_banner`, `inline_banner`, `BannerLink`, `BannerIcon`, `BannerMore`, `divider`, `on_off_button`.
- **Submodules**:
  - `ruwel::button::{button_tx, styled_button, button_tx_with, styled_button_with}`
  - `ruwel::banner::{more_entries, MAX_LINK_ACTIONS}`: a banner with more than three link actions takes `Some(&BannerMore::new(key, open, on_open, menu_props))`, and the app shows `menu::popup_menu(cx, s, t, icons, menu_props, more_entries(&links))` at the window root while it is open. Without a `BannerMore`, a banner with more than three links panics. A link or icon action whose callback needs the transaction (clipboard, focus, scrolling, the window) is `BannerLink::new_tx(key, label, |s, tx| ...)` or `BannerIcon::new_tx(key, label, icon, |s, tx| ...)` (#565)
  - `ruwel::link::dropdown_link` (a link that opens a menu)
  - `ruwel::menu::{MenuButton, MenuButtonState}`: a button that opens a menu is one call, `MenuButton::new(key, label, |s: &App| &s.menu, |s: &mut App| &mut s.menu).entries(entries).view(s, cx, t)`, which returns `MenuButtonView { button, menu }`: put `button` where it sits and `root.children(menu)` at the window root. No `Icons` needed (`.icons(&icons)` to use the app's) (#538)
  - `ruwel::menu::{popup_menu, MenuEntry, MenuProps}`, the pieces `MenuButton` is made of, for a menu it can't open; an item's action is `MenuItem::new(key, text, |s| ...)`, or `MenuItem::with_tx(key, text, |s, tx| ...)` when it needs the transaction: the clipboard, `tx.resize_window`, `tx.toggle_full_screen`, focus or scrolling
  - `ruwel::text_context_menu::{HasTextMenu, TextMenuKeys, TextMenuState, text_context_menu}`
  - `ruwel::inspector::{enable_in_release, inspector_enabled}`
  - `ruwel::fonts::{FAMILIES, JEWEL_FONTS, text_system, runtime}`
  - `ruwel::popup::{PopupHandlers, PopupProperties, popup_layer}`
  - `ruwel::theme::{ButtonStyle, ScrollbarPlatform, TrackClickBehavior, VisibilityKind}`

## Interaction, State, and Buttons

- **Labels (#523):** a component's label, title or message is `impl Into<Label>` (`Cow<'static, str>`): a literal or a `String` built at run time (`format!("Open {name}")`). Struct fields such as `BannerLink::label`, `MenuItem::text` and `GotItButton::label` are `Label`; write `"x".into()` in a struct literal. Chips, checkboxes, radio buttons and icon buttons (and `IconButton::new`, `BannerIcon::new`) take `impl Into<Label>` too, and so does `slider(s, t, key, label, value, range, steps, enabled, on_change, on_finished)`, whose `label` names it for accessibility only (Jewel's slider draws none; `.label(..)` on the returned element can't reach the slider's node, #562). The on/off button takes no label: put `.label("Wi-Fi")` on the element it returns; a segmented control's key is `impl Into<UiKey>` and its buttons are `&[(impl Into<UiKey> + Clone, impl AsRef<str>)]`, so `&[("k", "A")]` and a `Vec<(String, String)>` built from the app's data both work (#582). `Ix`, `interactive` and the simple controls take run-time keys, `impl Into<UiKey>` (#524, #525): buttons, icon buttons and `IconButton::new`, links, badges, chips, checkboxes, radio buttons, the on/off button, the slider and the segmented control. Menus, popups, combo boxes, list combo boxes (with run-time items), `dropdown_link`, context menus and split buttons take run-time keys since #584, the tab strip since #585, text fields and their text menus since #583 (`TextMenuKeys::derived(field_key)`), tooltips and Got It tooltips since #586 (`GotItTooltip`'s keys, `GotItContent::body_key`, buttons, links and images are `UiKey`s, its header a `(UiKey, Label)`), and banner links, icon actions and More since #587 (`BannerLink::new(format!("doc{id}_retry"), ...)`); splits keep `&'static str` keys until the rest of #526.

```rust
// ComponentState token selection (precedence: disabled -> focused/pressed/hovered/active -> normal)
let st: ComponentState = s.ix().state(key, enabled); // optional .with_selected(bool)
st.choose(normal, disabled, focused, pressed, hovered, active) -> T // 6 args
st.choose_border(normal, disabled, focused, pressed, hovered) -> T  // 5 args

Ix::tracking_activation() -> Ix // use in app/test state init instead of Ix::default()
interactive::<S>(el, key: impl Into<UiKey>, enabled: bool) -> El // UiKey: literal, String or ("row", i)
ix.state(key: &str, enabled) -> ComponentState; ix.focused.as_deref() -> Option<&str>; Ix::active() -> bool
track_window_activation::<S>(root: El) -> El

// Closure-capable buttons (note module: ruwel::button::*)
button_tx<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>,
    kind: ButtonKind, enabled: bool, on_click: impl Fn(&mut S, &mut Tx) + Clone + 'static) -> El
styled_button<S: HasIx>(s: &S, t: &Theme, key: impl Into<UiKey>, label: impl Into<Label>,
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
    .on_edit(|s| &mut s.edit).on_submit(|s, tx| ...).leading(el).trailing(el).view(t, &s.edit) -> El // .undecorated(b): no box, as Jewel's undecorated
// Search field (ruwel::SearchTextField, #537): undecorated by default, clear button while it holds
// text; keys derive from the field's ("<field>.clear", "<field>.search_history").
// Escape never clears it. With history_open(true), Escape calls on_hide_history. Otherwise, inside a
// Ruwel popup Escape goes on to the popup (it closes); outside a popup the field keeps Escape and the
// focus (#559). on_fallback_key sees keys before the editor: steer a result list with Up/Down/Enter.
SearchTextField::new(SearchKeys { field, clear, history }).placeholder(p).enabled(b).error(b)
    .decorated(b).allow_clear(b).history(b).history_open(b).on_edit(|s| &mut s.query)
    .on_show_history(|s, tx| ...).on_hide_history(|s, tx| ...).on_clear(|s, tx| ...)
    .on_fallback_key(|s, k: &KeyEvent, tx| -> bool { ... }).view(s, t, icons: &Icons, scale, &s.query) -> El

cx.window_layout(anchor_key) -> Option<[f32; 4]> // [x, y, w, h] in window coordinates (post-scroll, for popup anchoring)
ruwel::inspector::enable_in_release() // 0-arg startup opt-in before window launch
```

- **Launching an app:** start it with `ruwel::inspector::attach(spec, is_dark)` or `ruwel::fonts::app(spec)`, not `rune::App::new(spec)`. `ruwel::fonts::app` sets the three settings Ruwel needs to draw and behave as Jewel: `.skia_pens(true)` **(Ruwel patch)**, glyph pens on Skia's quarter pixels (#449); `ruwel::fonts::compose_text()`, text widths in whole device pixels (`rune::text::set_whole_pixel_widths`, **Ruwel patch**) and line breaks by Unicode's rules (`rune::text::set_unicode_line_breaks`, **Ruwel patch**), as Compose has them; and `.focus_fallback(false)` **(Ruwel patch)**, no focus after the focused element leaves, as in Compose. An `App` built another way needs the same three calls. `ruwel::fonts::runtime` sets them for headless tests.

## Theme Tokens and Color Blending

- **Global colors and metrics:** `t.is_dark`, `t.content_color`, `t.body()`, `t.global_colors.panel_background`, `t.global_colors.borders.{normal, focused, disabled}`, `t.global_colors.outlines.{focused, warning, error, focused_warning, focused_error}`, `t.global_colors.text.{normal, selected, disabled, disabled_selected, info, error, warning}`, `t.global_metrics.{outline_width, row_height}`.
- **Accents and selected states:** `t.palette.blue(idx)`, `t.button.default.colors.{background, content}`, `t.horizontal_progress_bar.colors.{track, progress}`, and `t.checkbox`. Derive track, thumb, and disabled tokens from `&Theme` for Light and Dark parity.
- **Buttons and text fields:** `t.button.default.colors` exposes `.background*` (`Option<Color>`), `.content*` (`Color`), `.border`, `.border_focused`, `.border_pressed`, `.border_hovered` (`Color`), and `.border_disabled` (`Option<Color>`). Text field styling lives in `t.text_field.{colors, metrics}`.
- **Matched text (#552):** `ruwel::search::matched_text(t, text, &[range, ..])` draws a label with Jewel's speed search highlight behind each byte range; in a content slot use `c.matched_text(text, &ranges)`, in the slot's content colour.
- **Icons by key (#539):** `icons.of(AllIconsKeys::Actions::Refresh).size(24.0).tint(Color::WHITE).description("Refresh").view(cx, t)` draws Jewel's `Icon(key, tint = ..)` at the window's scale (from `cx.env()`) in the theme's variant; never pass a hard-coded scale of 1.0, which blurs at 2x. Without a `Cx`: `icons.icon_key_tinted(key, t.is_dark, size, scale, color)`.
- **Linear-light vs. sRGB blending:** `rune::theme::blends_srgb()` returns the active blend mode; `rune::theme::for_blend(color, backdrop)` converts an sRGB translucent color for linear-light headless runs; `rt.set_srgb_blend(true)` matches on-screen sRGB `App` blending in tests.

## Rune Element and Headless Test Helpers

See [../../rune/SKILL.md](../../rune/SKILL.md) and [../../rune/references/core-and-layout.md](../../rune/references/core-and-layout.md) for `El` builders, key derivation, `Cx` layout reads, `Tx` actions, and `Runtime` loops. Ruwel-specific glue on `rune`:

- **Jewel text metrics:** `text(s).font(t.body()).rounded_lines().trim_lines()` (`.trim_lines()` is a **Ruwel patch**).
- **Overlay key preview:** `.on_key_preview(...)` intercepts `Key::Escape` outer-to-inner before focused descendants.
- **Headless runtime with Jewel fonts:** `let mut rt = ruwel::fonts::runtime(state, view, (w, h), Env::new(dark, scale));` (configures `JEWEL_FONTS`, `FAMILIES`, `skia_pens`, whole-pixel text widths and no focus fallback **(Ruwel patches)**; call `rt.set_srgb_blend(true)` to match `App` blending).
