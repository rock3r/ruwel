//! DefaultSplitButton and OutlinedSplitButton (Jewel's `Button.kt`, `SplitButtonImpl` and
//! `SplitButtonChevron`, styled by `theme.split_button`): a button with a chevron at its end that
//! opens a menu (`ruwel::menu`) below it.
//!
//! From Jewel's source:
//! - The button is one focusable control, laid out as `ButtonImpl` with secondary content: its
//!   content, inside the button's padding, then the chevron. The chevron is a box as wide as the
//!   button is tall, with a divider at its start, `dividerPadding` from the top and bottom, and the
//!   `ChevronDown` icon in its middle, which the default kind strokes in `chevronColor`. The chevron
//!   is a button of its own named "Show menu" in the accessibility tree ("Chevron" in Jewel), and takes no focus.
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
use std::rc::Rc;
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

/// What a split button calls: an `Rc` closure, written `Rc::new(|s: &mut App| ...)` as a menu's
/// `on_dismiss` is, which may capture what it needs, such as the row the button is in (#442).
pub type SplitAction<S> = Rc<dyn Fn(&mut S)>;

/// A split button: its key, its chevron's key, its label and kind, whether it is enabled, what a
/// click on it and on its chevron does, whether its menu is open, and how the app opens it. Every
/// callback is an `Rc` closure, `open` too, though it only reads the app's state: the button holds
/// one kind of callback.
pub struct SplitButton<S> {
    pub key: super::UiKey,
    pub chevron_key: super::UiKey,
    pub label: super::Label,
    pub kind: SplitButtonKind,
    pub enabled: bool,
    pub on_click: SplitAction<S>,
    pub on_chevron: SplitAction<S>,
    pub open: Rc<dyn Fn(&S) -> bool>,
    /// Opens the menu: the app keeps it open, and tells the popup layer (`popup::opened`).
    pub on_open: SplitAction<S>,
}

/// The split button `b`, whose menu is `entries` with `menu`'s props. The menu itself goes at the
/// window root, after everything it covers, with [`split_button_menu`].
#[track_caller]
pub fn split_button<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, b: &SplitButton<S>, menu: &MenuProps<S, A, M>,
                              entries: Vec<MenuEntry<S>>) -> El {
    let style = b.kind.style(t);
    let (m, c) = (&style.button.metrics, &style.button.colors);
    let open = b.enabled && (b.open)(s);
    let mut st = s.ix().state(&b.key, b.enabled);
    st.focused |= open && !super::interaction::is_shown(&b.key);
    let content = c.content_for(st);
    let mut r = row().key(b.key.as_str()).role("button").label(b.label.clone()).focusable(b.enabled).disabled(!b.enabled)
        .min_w(m.min_size.width).h(m.min_size.height).radius(m.corner_size).border(m.border_width, c.border_for(st))
        .center().no_focus_ring()
        .child(row().pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
            .child(text(b.label.clone()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).color(content)))
        .child(chevron(cx, t, icons, b, st.enabled, style, menu.state_mut));
    if st.focused && st.enabled {
        // As `button`: an outline of globalMetrics.outlineWidth on the shape grown by
        // focusOutlineExpand, aligned on its edge by focusOutlineAlignment.
        let w = t.global_metrics.outline_width;
        let inside = match style.button.focus_outline_alignment {
            StrokeAlignment::Inside => w, StrokeAlignment::Center => w / 2.0, StrokeAlignment::Outside => 0.0,
        };
        r = r.outline(w, m.focus_outline_expand.unwrap_or(0.0) - inside, t.global_colors.outlines.focused);
    }
    if let Some(bg) = c.background_for(st) { r = r.fill(bg) }
    let r = interactive::<S>(r, b.key.clone(), b.enabled);
    if !b.enabled { return r }
    let (press, keys) = (b.on_click.clone(), b.on_click.clone());
    let r = on_activation_keys::<S>(r.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s) }), b.key.clone(), move |s: &mut S| keys(s));
    let (key, on_open, open) = (b.key.clone(), b.on_open.clone(), b.open.clone());
    menu_opener_with(r, b.key.clone(), move |s: &S| open(s), menu, entries, move |s: &mut S, k, tx| {
        if k.key == Key::Down {
            if !tx.key_repeat() { tx.instant(); on_open(s) }
            return true
        }
        activation_key_down(s, &key, k, tx)
    })
}

/// `SplitButtonChevron`: the divider and the chevron icon, in a box as wide as the button is tall.
fn chevron<S: HasIx>(cx: &Cx<S>, t: &Theme, icons: &Icons, b: &SplitButton<S>, looks_enabled: bool, style: &SplitButtonStyle,
                     state_mut: impl MenuStateMut<S>) -> El {
    let (sc, sm) = (&style.colors, &style.metrics);
    let scale = cx.env().scale;
    let size = style.button.metrics.min_size.height;
    let path = "expui/general/chevronDown.svg";
    let hints = IconHints::int_ui(t.is_dark);
    let icon = if !looks_enabled {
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
        .fill(if looks_enabled { sc.divider_color } else { sc.divider_disabled_color });
    let r = row().key(b.chevron_key.as_str()).role("button").label(t.texts.show_menu.clone()).disabled(!b.enabled).w(size).h(size).center()
        .child(divider).child(icon.a11y_hidden());
    if !b.enabled { return r }
    let (on_chevron, open, on_open, key) = (b.on_chevron.clone(), b.open.clone(), b.on_open.clone(), b.key.clone());
    r.on_press(move |s: &mut S, tx: &mut rune::Tx| {
        tx.instant();
        // The menu is a native popup, whose input mode starts as `Keyboard` however it opens, as
        // from a press on a menu's opener (`menu::menu_opener_with`).
        state_mut(s).input_mode = InputMode::Keyboard;
        on_chevron(s);
        if !open(s) { on_open(s) }
        if s.ix().focused.as_ref() != Some(&key) { tx.focus(key.as_str(), false) }
    })
}

/// The menu of the split button `b`, below it and at least as wide as it, to attach at the window
/// root while it is open.
pub fn split_button_menu<S: HasIx, A: MenuStateRef<S>, M: MenuStateMut<S>>(cx: &Cx<S>, s: &S, t: &Theme, icons: &Icons, b: &SplitButton<S>, menu: MenuProps<S, A, M>,
                                   entries: Vec<MenuEntry<S>>) -> El {
    let width = cx.layout(&b.key).map_or(0.0, |r| r[2]);
    // Jewel tags every split button's menu `Jewel.SplitButton.Popup`; only one is open at a time.
    let menu = MenuProps { container_key: Some(POPUP_KEY.into()), ..menu };
    popup_menu_at_least(cx, s, t, icons, menu, entries, width)
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use crate::ruwel::menu::{MenuItem, MenuState, menu_state, menu_state_mut};
    use crate::ruwel::menu_position::HorizontalAlignment;
    use rune::{Env, col};

    #[derive(Default)]
    struct Rows { ix: Ix, ran: [u32; 2], chevrons: [u32; 2], open: [bool; 2], menus: [MenuState; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    /// Each row's button, chevron and menu keys.
    const ROWS: [(&str, &str, &str); 2] = [("run_0", "chev_0", "menu_0"), ("run_1", "chev_1", "menu_1")];

    /// Split buttons built from rows, each with callbacks and a menu that capture the row's index
    /// (#442): a click on a button runs its own row's action, and one on a chevron opens its own row's
    /// menu.
    #[test]
    fn callbacks_capture_their_row() {
        fn button(r: usize) -> SplitButton<Rows> {
            let (key, chevron_key, menu) = ROWS[r];
            SplitButton { key: key.into(), chevron_key: chevron_key.into(), label: "Run".into(), kind: SplitButtonKind::Default, enabled: true,
                          on_click: Rc::new(move |s: &mut Rows| s.ran[r] += 1), on_chevron: Rc::new(move |s: &mut Rows| s.chevrons[r] += 1),
                          open: Rc::new(move |s: &Rows| s.open[r]),
                          on_open: Rc::new(move |s: &mut Rows| { s.open[r] = true; super::super::popup::opened(s, menu) }) }
        }
        fn props(r: usize) -> MenuProps<Rows, impl MenuStateRef<Rows>, impl MenuStateMut<Rows>> {
            MenuProps { key: ROWS[r].2.into(), anchor: ROWS[r].0.into(), alignment: HorizontalAlignment::START, focus_anchor_on_close: true, container_key: None,
                        state: menu_state(move |s: &Rows| &s.menus[r]), state_mut: menu_state_mut(move |s: &mut Rows| &mut s.menus[r]),
                        on_dismiss: Rc::new(move |s: &mut Rows, _, tx| { s.open[r] = false; super::super::popup::closed(s, tx) }) }
        }
        fn rows_view(s: &Rows, cx: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            thread_local! { static ICONS: Icons = Icons::new(std::sync::Arc::new(|| {})).blocking(); }
            let mut root = col().padding(8.0).gap(8.0);
            for r in 0..2 {
                let entries = vec![MenuEntry::Item(MenuItem::new(["a_0", "a_1"][r], "Again", |_| {}))];
                root = root.child(ICONS.with(|i| split_button(cx, s, &t, i, &button(r), &props(r), entries)));
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (320.0, 160.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        for (k, t0) in [("run_1", 0.2), ("chev_0", 0.5)] {
            let (x, y) = rt.find(k).unwrap_or_else(|| panic!("no {k}"));
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(t0); rt.pointer_up(x, y);
            for i in 0..6 { rt.frame(t0 + 0.1 + f64::from(i) / 60.0); }
        }
        assert_eq!((rt.state.ran, rt.state.chevrons, rt.state.open), ([0, 1], [1, 0], [true, false]));
    }
}
