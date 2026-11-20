//! DefaultSplitButton and OutlinedSplitButton (Jewel's `Button.kt`, `SplitButtonImpl` and
//! `SplitButtonChevron`, styled by `theme.split_button`): a button with a chevron at its end that
//! opens a menu (`ruwel::menu`) below it.
//!
//! From Jewel's source:
//! - The button is one focusable control, laid out as `ButtonImpl` with secondary content: its
//!   content, inside the button's padding, then the chevron. The chevron is a box as wide as the
//!   button is tall, with a divider at its start, `dividerPadding` from the top and bottom, and the
//!   `ChevronDown` icon in its middle, which the default kind strokes in `chevronColor`. The chevron
//!   is a button of its own named "Chevron" in the accessibility tree, and takes no focus.
//! - A click on the content runs `on_click`. A click on the chevron runs `on_chevron`, opens the
//!   menu, and focuses the button.
//! - Down on the focused button opens the menu (`onPreviewKeyEvent`); Space and Enter click it, as a
//!   button's do. While the menu is open, the keys go to the menu, and the button looks focused
//!   (`forceFocused = popupVisible`).
//! - The menu is at least as wide as the button (`widthIn(min = buttonWidth)`). A disabled split
//!   button opens no menu and takes no key.
//!
//! From the headless oracle's measurements: a click on the chevron while the menu is open is a
//! press outside the menu, which closes it and runs no `on_chevron`; Escape closes the menu, and
//! choosing an item clicks it and closes the menu, as for any `ruwel::menu`, and the button has the
//! focus again.
use super::activation::{activation_key_down, on_activation_keys};
use super::menu::{InputMode, MenuEntry, MenuProps, MenuStateMut, MenuStateRef, menu_opener_with, popup_menu_at_least};
use super::theme::{SplitButtonStyle, StrokeAlignment};
use super::{HasIx, IconHints, Icons, Theme, interactive};
use rune::{Cx, El, Key, el, row, text};

/// The key of an open split button's menu, Jewel's test tag for it.
pub const POPUP_KEY: &str = "Jewel.SplitButton.Popup";

/// The two kinds of split button.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SplitButtonKind {
    /// `DefaultSplitButton`.
    Default,
    /// `OutlinedSplitButton`.
    Outlined,
}

impl SplitButtonKind {
    /// The style of this kind of split button in `t`.
    pub fn style(self, t: &Theme) -> &SplitButtonStyle {
        match self { SplitButtonKind::Default => &t.split_button.default, SplitButtonKind::Outlined => &t.split_button.outlined }
    }
}

/// A split button: its key, its chevron's key, its label and kind, whether it is enabled, what a
/// click on it and on its chevron does, whether its menu is open, and how the app opens it.
pub struct SplitButton<S> {
    pub key: &'static str,
    pub chevron_key: &'static str,
    pub label: &'static str,
    pub kind: SplitButtonKind,
    pub enabled: bool,
    pub on_click: fn(&mut S),
    pub on_chevron: fn(&mut S),
    pub open: fn(&S) -> bool,
    /// Opens the menu: the app keeps it open, and tells the popup layer (`popup::opened`).
    pub on_open: fn(&mut S),
}

/// The split button `b`, whose menu is `entries` with `menu`'s props. The menu itself goes at the
/// window root, after everything it covers, with [`split_button_menu`].
#[track_caller]
pub fn split_button<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, b: &SplitButton<S>, menu: &MenuProps<S, A, M>,
                              entries: Vec<MenuEntry<S>>) -> El {
    let style = b.kind.style(t);
    let (m, c) = (&style.button.metrics, &style.button.colors);
    let open = b.enabled && (b.open)(s);
    let mut st = s.ix().state(b.key, b.enabled);
    st.focused |= open;
    let content = c.content_for(st);
    let mut r = row().key(b.key).role("button").label(b.label).focusable(b.enabled).disabled(!b.enabled)
        .min_w(m.min_size.width).h(m.min_size.height).radius(m.corner_size).border(m.border_width, c.border_for(st))
        .center().no_focus_ring()
        .child(row().pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
            .child(text(b.label).font(t.body()).rounded_lines().trim_lines().color(content)))
        .child(chevron(cx, t, icons, b, style, menu.state_mut));
    if st.focused && b.enabled {
        // As `button`: an outline of globalMetrics.outlineWidth on the shape grown by
        // focusOutlineExpand, aligned on its edge by focusOutlineAlignment.
        let w = t.global_metrics.outline_width;
        let inside = match style.button.focus_outline_alignment {
            StrokeAlignment::Inside => w, StrokeAlignment::Center => w / 2.0, StrokeAlignment::Outside => 0.0,
        };
        r = r.outline(w, m.focus_outline_expand.unwrap_or(0.0) - inside, t.global_colors.outlines.focused);
    }
    if let Some(bg) = c.background_for(st) { r = r.fill(bg) }
    let r = interactive::<S>(r, b.key, b.enabled);
    if !b.enabled { return r }
    let on_click = b.on_click;
    let r = on_activation_keys::<S>(r.on_press_tx(move |s: &mut S, tx| { tx.instant(); on_click(s) }), b.key, on_click);
    let (key, on_open) = (b.key, b.on_open);
    menu_opener_with(r, b.key, b.open, menu, entries, move |s: &mut S, k, tx| {
        if k.key == Key::Down {
            if !tx.key_repeat() { tx.instant(); on_open(s) }
            return true
        }
        activation_key_down(s, key, k, tx)
    })
}

/// `SplitButtonChevron`: the divider and the chevron icon, in a box as wide as the button is tall.
fn chevron<S: HasIx>(cx: &Cx<S>, t: &Theme, icons: &Icons, b: &SplitButton<S>, style: &SplitButtonStyle,
                     state_mut: impl MenuStateMut<S>) -> El {
    let (sc, sm) = (&style.colors, &style.metrics);
    let scale = cx.env().scale;
    let size = style.button.metrics.min_size.height;
    let path = "expui/general/chevronDown.svg";
    let hints = IconHints::int_ui(t.is_dark);
    let icon = if !b.enabled {
        let d = &t.disabled_appearance_values;
        icons.icon_disabled(path, &hints, 16.0, scale, [d.brightness, d.contrast, d.alpha])
    } else {
        match (b.kind, sc.chevron_color) {
            (SplitButtonKind::Default, Some(stroke)) => icons.icon_themed_stroked(path, &hints, 16.0, scale, super::icon_button::rgba(stroke)),
            _ => icons.icon_themed(path, &hints, 16.0, scale),
        }
    };
    let divider = el().w(sm.divider_metrics.thickness)
        .pin(Some(0.0), Some(sm.divider_padding), None, Some(sm.divider_padding))
        .fill(if b.enabled { sc.divider_color } else { sc.divider_disabled_color });
    let r = row().key(b.chevron_key).role("button").label("Chevron").disabled(!b.enabled).w(size).h(size).center()
        .child(divider).child(icon.a11y_hidden());
    if !b.enabled { return r }
    let (on_chevron, open, on_open, key) = (b.on_chevron, b.open, b.on_open, b.key);
    r.on_press_tx(move |s: &mut S, tx| {
        tx.instant();
        // A press, so the menu opens in `Touch`, as from a press on a menu's opener.
        state_mut(s).input_mode = InputMode::Touch;
        on_chevron(s);
        if !open(s) { on_open(s) }
        if s.ix().focused != Some(key) { tx.focus(key, false) }
    })
}

/// The menu of the split button `b`, below it and at least as wide as it, to attach at the window
/// root while it is open.
pub fn split_button_menu<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, b: &SplitButton<S>, menu: MenuProps<S, A, M>,
                                   entries: Vec<MenuEntry<S>>) -> El {
    let width = cx.layout(b.key).map_or(0.0, |r| r[2]);
    // Jewel tags every split button's menu `Jewel.SplitButton.Popup`; only one is open at a time.
    let menu = MenuProps { container_key: Some(POPUP_KEY), ..menu };
    popup_menu_at_least(cx, s, t, icons, menu, entries, width)
}

