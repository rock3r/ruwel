//! Jewel's `PopupMenu` (J `Menu.kt`), in-window as Jewel draws its popups by default, on Ruwel's
//! popup layer (`ruwel::popup`): a focusable `PopupContainer` placed by
//! `AnchorVerticalMenuPositionProvider`, holding the menu's items (#256).
//!
//! The menu and its opener are two elements, as with every Ruwel popup: the opener goes where it
//! sits and hands the keys to the menu while it is open ([`menu_opener`]), and [`popup_menu`], while
//! the menu is open, goes at the window root after everything it covers. The app keeps whether the
//! menu is open; `on_dismiss` closes it and calls `popup::closed`.
//!
//! What the menu does, from Jewel, and as the headless oracle measures it where Jewel leaves it to
//! Compose (scenarios `popup_menus/`):
//! - An item is `MenuItemLayout` (1126-1176): at least `min_height` tall, an icon column when any
//!   item has an icon, the text, and a keybinding column when any item has one, its parts joined
//!   with nothing on macOS (951-956). Its background is a rounded rectangle inset by `outer_padding`
//!   (1178-1194), and its colours come from `MenuItemColors` by state: disabled, then pressed,
//!   hovered, focused, normal. Every item is as wide as the widest (`useIntrinsicWidth`).
//! - A separator is a `Divider` in a box `separator_height` tall (888-898). It takes no focus.
//! - The menu opens with no item focused, unless one is selected: that one takes the focus
//!   (1014-1016).
//! - Down and Tab move the focus to the next item, Up and Shift-Tab to the previous one, past the
//!   separators and the disabled items, and round from the last to the first and back. With no item
//!   focused, Down goes to the first and Up to the last. Home and End do nothing (Popup.kt:492-530,
//!   and Compose's one-dimensional focus search, as measured).
//! - Hovering an enabled item focuses it (991-995), unless a press is held. Hovering a disabled one
//!   leaves the focus where it is. The pointer leaving the items, onto the menu's padding or out of
//!   the menu, clears the focus (519): the opener has it again, and Down starts from the first item.
//! - A click, or Space or Enter on the focused item, runs its `on_click` and closes the menu
//!   (`closeAll(force = true)`, 1005-1008). A press dragged off the item clicks nothing. A disabled
//!   item takes no click, and a press on it leaves the menu open.
//! - Escape closes the menu (Popup.kt:513-517).
//!
//! J is jewel-ui 0.42.0-263.7307.200, the version the oracle runs. Not yet here: submenus (#256
//! step 3), passive items, and the menu's own dismissal rules beyond the popup layer's (step 4).
use super::activation::activation_key_down;
use super::interaction::{focus_change, interactive};
use super::menu_position::{AnchorVerticalMenuPositionProvider, HorizontalAlignment, Margin};
use super::popup::{self, PopupHandlers, PopupPlacement, PopupProperties};
use super::theme::menu::MenuStyle;
use super::{ComponentState, HasIx, Icons, Theme};
use super::icons::IconKey;
use rune::{Cx, El, Key, KeyEvent, Tx, col, el, row, text};
use std::rc::Rc;

/// What closes the menu: `MenuProps::on_dismiss`.
pub type Dismiss<S> = Rc<dyn Fn(&mut S, &mut Tx)>;

/// One of `MenuScope`'s entries.
pub enum MenuEntry<S> {
    /// `selectableItem`.
    Item(MenuItem<S>),
    /// `separator()`.
    Separator,
}

/// `MenuScope.selectableItem(selected, iconKey, keybinding, onClick, enabled, content)`, with its
/// text as the content. `key` names the item in the accessibility tree and for focus.
pub struct MenuItem<S> {
    pub key: &'static str,
    pub text: &'static str,
    pub icon: Option<IconKey>,
    /// The keybinding's parts, such as `["⌘", "X"]`.
    pub keybinding: &'static [&'static str],
    pub enabled: bool,
    /// Whether the item is selected: it takes the focus when the menu opens (1014-1016).
    pub selected: bool,
    pub on_click: fn(&mut S),
}

impl<S> MenuItem<S> {
    /// An enabled item with no icon and no keybinding.
    pub fn new(key: &'static str, text: &'static str, on_click: fn(&mut S)) -> MenuItem<S> {
        MenuItem { key, text, icon: None, keybinding: &[], enabled: true, selected: false, on_click }
    }
    pub fn icon(self, icon: IconKey) -> Self { MenuItem { icon: Some(icon), ..self } }
    pub fn keybinding(self, parts: &'static [&'static str]) -> Self { MenuItem { keybinding: parts, ..self } }
    pub fn enabled(self, enabled: bool) -> Self { MenuItem { enabled, ..self } }
    pub fn selected(self, selected: bool) -> Self { MenuItem { selected, ..self } }
}

/// The keybinding as the item shows it: on macOS Jewel joins its parts with nothing, elsewhere
/// with `+` (951-956). Ruwel follows the platform it runs on, as Jewel's `hostOs` does.
fn keybinding_hint(parts: &[&str]) -> String { parts.join(if cfg!(target_os = "macos") { "" } else { "+" }) }

/// A menu: its key (the popup's), the key of the element it is anchored to, its horizontal
/// alignment on that anchor, the key of its container if it has one (a test tag in the `modifier`
/// Jewel's `PopupMenu` takes), and what closes it. `on_dismiss` runs on Escape, on a press outside,
/// and after an item's `on_click`: it closes the menu and calls `popup::closed`.
pub struct MenuProps<S> {
    pub key: &'static str,
    pub anchor: &'static str,
    pub alignment: HorizontalAlignment,
    pub container_key: Option<&'static str>,
    pub on_dismiss: Dismiss<S>,
}
impl<S> Clone for MenuProps<S> {
    fn clone(&self) -> Self { MenuProps { key: self.key, anchor: self.anchor, alignment: self.alignment, container_key: self.container_key, on_dismiss: self.on_dismiss.clone() } }
}

/// The keys of the items that take the focus, in order: the enabled ones.
fn focusable_keys<S>(entries: &[MenuEntry<S>]) -> Vec<&'static str> {
    entries.iter().filter_map(|e| match e { MenuEntry::Item(i) if i.enabled => Some(i.key), _ => None }).collect()
}

/// Moves the focus one item on (`forward`) or back, round the ends, from the focused item, or from
/// none to the first or the last.
fn move_focus<S: HasIx>(s: &S, keys: &[&'static str], forward: bool, tx: &mut Tx) {
    if keys.is_empty() { return }
    let at = s.ix().focused.and_then(|f| keys.iter().position(|k| *k == f));
    let n = keys.len();
    let next = match (at, forward) {
        (None, true) => 0,
        (None, false) => n - 1,
        (Some(i), true) => (i + 1) % n,
        (Some(i), false) => (i + n - 1) % n,
    };
    tx.instant();
    tx.focus(keys[next], false);
}

/// The menu's key handler (`handlePopupMenuOnKeyEvent`): Down, Up, Tab and Shift-Tab move the focus;
/// every other key is left to the popup layer, which closes the menu on Escape.
fn on_key<S: HasIx>(keys: Rc<Vec<&'static str>>) -> impl Fn(&mut S, &KeyEvent, &mut Tx) -> bool {
    move |s: &mut S, k: &KeyEvent, tx: &mut Tx| match k.key {
        Key::Down => { move_focus(s, &keys, true, tx); true }
        Key::Up => { move_focus(s, &keys, false, tx); true }
        Key::Tab => { move_focus(s, &keys, !k.mods.shift, tx); true }
        _ => false,
    }
}

fn handlers<S: HasIx>(p: &MenuProps<S>, keys: Rc<Vec<&'static str>>) -> PopupHandlers<S> {
    let dismiss = p.on_dismiss.clone();
    PopupHandlers::dismiss(move |s: &mut S, tx| dismiss(s, tx)).key(on_key(keys))
}

/// `el`, the control keyed `key` that opens the menu `entries` builds: while `open(s)` holds, its keys
/// go to the menu; otherwise Space and Enter press it, as a button's do.
pub fn menu_opener<S: HasIx>(el: El, key: &'static str, open: fn(&S) -> bool, p: &MenuProps<S>, entries: &[MenuEntry<S>]) -> El {
    popup::button_opener(el, key, open, PopupProperties::FOCUSABLE, handlers(p, Rc::new(focusable_keys(entries))))
}

/// The menu, to attach at the window root after everything it covers while it is open.
pub fn popup_menu<S: HasIx>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, p: MenuProps<S>, entries: Vec<MenuEntry<S>>) -> El {
    let keys = Rc::new(focusable_keys(&entries));
    let style = &t.popup_container;
    let (m, c) = (&style.metrics, &style.colors);
    let scale = cx.env().scale;
    let provider = AnchorVerticalMenuPositionProvider {
        offset: (m.offset.x, m.offset.y),
        margin: Margin { start: m.menu_margin.start, top: m.menu_margin.top, end: m.menu_margin.end, bottom: m.menu_margin.bottom },
        alignment: p.alignment,
        scale,
    };
    let corner = m.corner_size.resolve(cx.layout(p.key).map_or(0.0, |r| r[2]), 0.0);
    // `popupShadowAndBorder`, as the combo box's popup: a drop shadow of radius `shadow_size`, offset
    // half of it down; Compose blurs with a sigma of 0.57735 × radius + 0.5 device pixels, and
    // Rune's blur is twice the sigma.
    let blur = (0.57735 * m.shadow_size * scale + 0.5) / scale * 2.0;
    let any_icon = entries.iter().any(|e| matches!(e, MenuEntry::Item(i) if i.icon.is_some()));
    let any_keybinding = entries.iter().any(|e| matches!(e, MenuEntry::Item(i) if !i.keybinding.is_empty()));
    let ms = &t.menu;
    let cp = &ms.metrics.content_padding;
    let handlers = handlers(&p, keys.clone());
    let dismiss = p.on_dismiss.clone();
    let container_key = p.container_key;
    // Built inside the popup's scope (`popup_layer`), so its items take hover while it is open.
    let container = move || {
        // The items' column, inside the menu's content padding. Its hover is the menu's (519): the
        // padding is outside it, and the pointer leaving it gives the focus back to the opener.
        let items = col().on_hover_change(clear_focus_on_leave::<S>(keys.clone()))
            .children(entries.iter().map(|e| match e {
                MenuEntry::Item(i) => item(s, t, ms, icons, scale, i, any_icon, any_keybinding, dismiss.clone()),
                MenuEntry::Separator => separator(ms),
            }));
        let frame = col().fill(c.background).border(m.border_width, c.border).radius(corner)
            .shadow(m.shadow_size / 2.0, blur, c.shadow)
            .child(col().clip_rounded(corner).pl(cp.start).pr(cp.end).pt(cp.top).pb(cp.bottom).child(items));
        match container_key { Some(k) => frame.key(k), None => frame }
    };
    popup::popup_layer(cx, p.key, PopupProperties::FOCUSABLE, handlers,
        PopupPlacement::Provider { anchor: p.anchor, provider: Rc::new(provider) }, container)
}

/// The items' column's hover handler: the pointer leaving it, while an item of the menu has the
/// focus, clears that focus, so the opener, which Compose never took it from, has it again.
fn clear_focus_on_leave<S: HasIx>(keys: Rc<Vec<&'static str>>) -> impl Fn(&mut S, bool, &mut Tx) + 'static {
    move |s: &mut S, inside: bool, tx: &mut Tx| {
        if inside { return }
        let ix = s.ix();
        if ix.focused.is_some_and(|f| keys.contains(&f)) && let Some(back) = ix.focused_behind {
            tx.instant();
            tx.focus(back, false);
        }
    }
}

/// `MenuItemBase` and `MenuItemLayout`.
#[allow(clippy::too_many_arguments)]
fn item<S: HasIx>(s: &S, t: &Theme, ms: &MenuStyle, icons: &Icons, scale: f32, i: &MenuItem<S>, any_icon: bool, any_keybinding: bool,
                  dismiss: Dismiss<S>) -> El {
    // While a press is held, Compose sends the pointer to the element that took it, so no other
    // item is hovered: a press on Cut dragged onto Copy leaves Copy as it was.
    let ix = s.ix();
    let st: ComponentState = ix.state(i.key, i.enabled);
    let held = ix.pressed.or(ix.press_left);
    let st = ComponentState { hovered: st.hovered && held.is_none_or(|k| k == i.key), ..st };
    let (c, im) = (&ms.colors.item_colors, &ms.metrics.item_metrics);
    let content = st.choose(c.content, c.content_disabled, c.content_focused, c.content_pressed, c.content_hovered, c.content);
    let background = st.choose(c.background, c.background_disabled, c.background_focused, c.background_pressed, c.background_hovered, c.background);
    let keybinding = st.choose(c.keybinding_tint, c.keybinding_tint_disabled, c.keybinding_tint_focused, c.keybinding_tint_pressed,
        c.keybinding_tint_hovered, c.keybinding_tint);
    let hint = keybinding_hint(i.keybinding);
    // `drawItemBackground`: a rounded rectangle inset by the outer padding, behind the row.
    let op = &im.outer_padding;
    let back = el().pin(Some(op.start), Some(op.top), Some(op.end), Some(op.bottom)).fill(background).radius(im.selection_corner_size).a11y_hidden();
    let cp = &im.content_padding;
    let mut r = row().gap(4.0).center_y().min_h(im.min_height).pl(cp.start).pr(cp.end).pt(cp.top).pb(cp.bottom).child(back);
    if any_icon {
        r = r.child(match i.icon {
            Some(k) if i.enabled => icons.icon_key(k, t.is_dark, im.icon_size, scale),
            Some(k) => {
                let d = &t.disabled_appearance_values;
                icons.icon_disabled(k.new_ui_path(), &super::IconHints::int_ui(t.is_dark), im.icon_size, scale, [d.brightness, d.contrast, d.alpha])
            }
            None => el().size(im.icon_size, im.icon_size),
        }.a11y_hidden());
    }
    // The text and the keybinding are labels inside unkeyed rows, as a button's text is a label:
    // the parity run judges their pixels as text.
    r = r.child(row().grow(1.0).child(text(i.text).font(t.body()).rounded_lines().color(content)));
    if any_keybinding {
        r = r.child(row().pl(im.keybindings_padding.start).child(text(hint.clone()).font(t.body()).rounded_lines().color(keybinding)));
    }
    // One node, named by its text and keybinding, as Compose merges the selectable's descendants.
    // No role, as Jewel's `selectable` sets none: Rune's "group", as a tree's row.
    let r = r.key(i.key).role("group").label(format!("{}{}", i.text, hint)).focusable(i.enabled).disabled(!i.enabled).no_focus_ring();
    let key = i.key;
    let popup = super::interaction::current_popup_scope();
    let r = r.on_focus_change(move |s: &mut S, focused, tx| focus_change(s, key, popup, focused, tx));
    // A selected item takes the focus as the menu opens, when Rune first shows it.
    let r = if i.selected && i.enabled {
        r.on_visible(move |_: &mut S, shown, tx| if shown { tx.instant(); tx.focus(key, false) })
    } else { r };
    if !i.enabled { return r }
    // Rune makes an element with a pointer handler a button, so the item has none, and keeps no
    // role of its own, as a list's row: two children that fill it take the pointer. The first
    // focuses the item when it is hovered (`LaunchedEffect(isHovered) { requestFocus() }`), unless
    // a press is held, as Compose hovers nothing else then. The second, over it, is `interactive`
    // for the item's key, so the item shows its hover and press, and takes its click.
    let hover_focus = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden()
        .on_hover_change(move |s: &mut S, inside, tx| {
            let ix = s.ix();
            if inside && ix.pressed.is_none() && ix.press_left.is_none() && ix.focused != Some(key) { tx.instant(); tx.focus(key, false) }
        });
    let on_click = i.on_click;
    let click = dismiss.clone();
    let press = interactive::<S>(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).a11y_hidden(), key, true)
        .on_press_tx(move |s: &mut S, tx| { tx.instant(); on_click(s); click(s, tx) });
    let r = r.child(hover_focus).child(press);
    // Space and Enter, as `selectable` takes them: the press on the way down, the click on release
    // while the item still has the focus.
    r.on_key(move |s: &mut S, k, tx| {
            if let Some(p) = popup && popup::preview_in_popup(p, s, k, tx) { return true }
            let took = activation_key_down(s, key, k, tx);
            if took { popup::clear_previewed() }
            took
        })
        .on_key_up(move |s: &mut S, k, tx| {
            let activates = matches!(&k.key, Key::Enter) || matches!(&k.key, Key::Text(t) if t == " ");
            if !activates || s.ix().pressed != Some(key) { return false }
            tx.instant();
            s.ix_mut().pressed = None;
            if tx.focused() == Some(key) { on_click(s); dismiss(s, tx) }
            true
        })
}

/// `MenuSeparator`: a divider of `separator_thickness` inside `separator_padding`, in a box
/// `separator_height` tall.
fn separator(ms: &MenuStyle) -> El {
    let im = &ms.metrics.item_metrics;
    let sp = &im.separator_padding;
    col().h(im.separator_height).child(el().h(im.separator_thickness).fill(ms.colors.item_colors.separator)
        .ml(sp.start).mr(sp.end).mt(sp.top).mb(sp.bottom)).a11y_hidden()
}
