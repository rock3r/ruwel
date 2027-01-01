//! Jewel's base `ComboBox` (J `ComboBox.kt:336-508`): a field that opens a list in an in-window
//! popup, Jewel's `PopupContainer` (J `PopupContainer.kt`), on Ruwel's popup layer (`ruwel::popup`).
//!
//! The field and its popup are two elements: [`combo_box`] goes where the field sits, and
//! [`combo_box_popup`], while the list is open, at the window root after everything it covers, as
//! every Ruwel popup does. The app keeps whether the list is open, as Jewel's `PopupManager`.
//!
//! Jewel's combo box asks for a popup that isn't focusable (`PopupProperties(focusable = false)`,
//! 250), so the field keeps the focus and the keys while the list is open, and the content behind
//! the list keeps its hover and its presses (`ruwel::popup`, `PopupProperties::NOT_FOCUSABLE`).
//!
//! What the field does, from Jewel's `ComboBoxImpl`:
//! - A press toggles the list, on the press, and focuses the field (`detectPressAndCancel`,
//!   403-413). A press that ends outside the field closes it (`onCancel`).
//! - Space toggles the list. Down opens it, or calls `on_arrow_down` when it is open; Up calls
//!   `on_arrow_up` when it is open; Escape closes it when it is open (415-443).
//! - Losing the focus closes the list (389-396): Tab, or a press on another focusable control.
//! - A click inside the popup that no control in it takes closes it (`onClick`, 482).
//! - A press outside closes it, of any button, unless the field is hovered (488-497), and still
//!   reaches what it lands on. The popup sees each press without taking it (`El::on_any_press`),
//!   and a press on the field is the field's, which toggles the list (#490). Jewel reads the hover
//!   from the last frame, so a press in the same frame as a move off the field leaves its list
//!   open; Ruwel decides by where the press lands, as a person's press after a move does.
//!
//! J is jewel-ui 0.42.0-263.7307.200, the version its line numbers are from.
use super::interaction::track_press;
use super::menu_position::{AnchorVerticalMenuPositionProvider, HorizontalAlignment, Margin};
use super::scrollable_container::{ScrollKeys, popup_content_within};
use super::popup::{self, PopupHandlers, PopupPlacement, PopupProperties};
use super::{HasIx, Icons, Theme, UiKey};
use rune::{Cx, El, Key, KeyEvent, Tx, col, el, row, text};
use std::marker::PhantomData;
use std::rc::Rc;

/// What a combo box needs from the app: its keys, and its open state, which the app keeps. Build it
/// with [`ComboBoxProps::new`], in a `const` with `fn`s, or in the view with closures that capture
/// what they need, such as the row of a table the combo box is in (#442). Its keys may be built at
/// run time ([`ComboBoxProps::keyed`], #584).
pub struct ComboBoxProps<S, O = fn(&S) -> bool, W = fn(&mut S, bool), D = fn(&mut S), U = fn(&mut S)> {
    /// The field's key.
    pub key: UiKey,
    /// The popup's key.
    pub popup_key: UiKey,
    pub enabled: bool,
    /// Whether the list is open.
    pub open: O,
    /// Sets whether the list is open.
    pub set_open: W,
    /// Down and Up while the list is open (`onArrowDownPress`, `onArrowUpPress`): a list moves its
    /// selection.
    pub on_arrow_down: D,
    pub on_arrow_up: U,
    /// How high the popup may be, in points: Jewel's `maxPopupHeight`. None takes the theme's
    /// `combo_box.metrics.max_popup_height`, which has no limit in the built-in themes. Higher content scrolls.
    pub max_popup_height: Option<f32>,
    /// The app's state type, which only the callbacks name.
    _s: PhantomData<fn(&S)>,
}
impl<S, O: Copy, W: Copy, D: Copy, U: Copy> Clone for ComboBoxProps<S, O, W, D, U> {
    fn clone(&self) -> Self {
        ComboBoxProps { key: self.key.clone(), popup_key: self.popup_key.clone(), enabled: self.enabled, open: self.open, set_open: self.set_open,
                        on_arrow_down: self.on_arrow_down, on_arrow_up: self.on_arrow_up, max_popup_height: self.max_popup_height, _s: PhantomData }
    }
}
impl<S, O, W, D, U> ComboBoxProps<S, O, W, D, U>
where O: Fn(&S) -> bool + Copy + 'static, W: Fn(&mut S, bool) + Copy + 'static, D: Fn(&mut S) + Copy + 'static, U: Fn(&mut S) + Copy + 'static {
    /// The combo box keyed `key`, with its popup keyed `popup_key`, its open state read by `open`
    /// and set by `set_open`, and Down and Up while the list is open.
    #[allow(clippy::too_many_arguments)]
    pub const fn new(key: &'static str, popup_key: &'static str, enabled: bool, open: O, set_open: W, on_arrow_down: D, on_arrow_up: U) -> Self {
        ComboBoxProps { key: UiKey::lit(key), popup_key: UiKey::lit(popup_key), enabled, open, set_open, on_arrow_down, on_arrow_up, max_popup_height: None, _s: PhantomData }
    }
    /// [`ComboBoxProps::new`] with keys built at run time, such as a table row's (#584).
    #[allow(clippy::too_many_arguments)]
    pub fn keyed(key: impl Into<UiKey>, popup_key: impl Into<UiKey>, enabled: bool, open: O, set_open: W, on_arrow_down: D, on_arrow_up: U) -> Self {
        ComboBoxProps { key: key.into(), popup_key: popup_key.into(), enabled, open, set_open, on_arrow_down, on_arrow_up, max_popup_height: None, _s: PhantomData }
    }
}
impl<S, O, W, D, U> ComboBoxProps<S, O, W, D, U> {
    /// With a popup at most `points` high, whatever the theme's limit is.
    pub const fn with_max_popup_height(mut self, points: f32) -> Self { self.max_popup_height = Some(points); self }
}

type SetOpen<S> = Rc<dyn Fn(&mut S, bool)>;
type PreviewKey<S> = Rc<dyn Fn(&mut S, &KeyEvent, &mut Tx) -> bool>;

/// What a combo box's field and popup do with the open state and the keys, as closures, so that a
/// combo box built on this one (`list_combo_box`) can keep its own state: the open state, a key
/// handler that runs before the field's own keys (Jewel's `onPreviewKeyEvent` on the outer
/// modifier), and Down and Up while the list is open.
pub(crate) struct Ops<S> {
    pub open: Rc<dyn Fn(&S) -> bool>,
    pub set_open: SetOpen<S>,
    pub preview_key: Option<PreviewKey<S>>,
    pub on_arrow_down: Rc<dyn Fn(&mut S)>,
    pub on_arrow_up: Rc<dyn Fn(&mut S)>,
}
impl<S> Clone for Ops<S> {
    fn clone(&self) -> Self {
        Ops { open: self.open.clone(), set_open: self.set_open.clone(), preview_key: self.preview_key.clone(),
            on_arrow_down: self.on_arrow_down.clone(), on_arrow_up: self.on_arrow_up.clone() }
    }
}
impl<S: HasIx> Ops<S> {
    fn of<O, W, D, U>(p: ComboBoxProps<S, O, W, D, U>) -> Ops<S>
    where O: Fn(&S) -> bool + Copy + 'static, W: Fn(&mut S, bool) + Copy + 'static, D: Fn(&mut S) + Copy + 'static, U: Fn(&mut S) + Copy + 'static {
        Ops { open: Rc::new(p.open), set_open: Rc::new(p.set_open), preview_key: None,
            on_arrow_down: Rc::new(p.on_arrow_down), on_arrow_up: Rc::new(p.on_arrow_up) }
    }
}

/// Opens or closes the list, as Jewel's `PopupManager.setPopupVisible`. A popup that isn't
/// focusable takes nothing from the window, so nothing else changes.
pub(crate) fn set_open<S>(s: &mut S, ops: &Ops<S>, open: bool, tx: &mut Tx) {
    if (ops.open)(s) == open { return }
    tx.instant();
    (ops.set_open)(s, open);
}

/// The popup's handlers: a dismissal, Escape included, and a click inside close the list.
fn handlers<S: HasIx>(ops: &Ops<S>) -> PopupHandlers<S> {
    let (a, b) = (ops.clone(), ops.clone());
    PopupHandlers::dismiss(move |s: &mut S, tx| set_open(s, &a, false, tx)).click(move |s: &mut S, tx| set_open(s, &b, false, tx))
}

/// The popup's properties: not focusable, as Jewel's combo box asks. Its dismissal on a press
/// outside, which the popup layer leaves to a popup that isn't focusable, is the popup's own
/// `on_any_press` in [`popup`].
/// Its content closes the list on a press outside it, but not on the field, whose own press
/// toggles the list (`dismissed_by_content`): on a native host Rune must not dismiss it first.
fn properties() -> PopupProperties { PopupProperties { dismissed_by_content: true, ..PopupProperties::NOT_FOCUSABLE } }

/// The field: `label` at the start, the chevron at the end, in Jewel's `ComboBoxStyle`. Give it a
/// width, as Jewel advises; without one it is as wide as its label, and at least `min_size` wide.
pub fn combo_box<S: HasIx + 'static, O, W, D, U>(s: &S, t: &Theme, icons: Option<&Icons>, scale: f32, p: ComboBoxProps<S, O, W, D, U>, label: &str) -> El
where O: Fn(&S) -> bool + Copy + 'static, W: Fn(&mut S, bool) + Copy + 'static, D: Fn(&mut S) + Copy + 'static, U: Fn(&mut S) + Copy + 'static {
    let (key, enabled) = (p.key.clone(), p.enabled);
    field(s, t, icons, scale, &key, enabled, label, Ops::of(p))
}

/// [`combo_box`] with its behaviour as [`Ops`].
#[allow(clippy::too_many_arguments)]
pub(crate) fn field<S: HasIx + 'static>(s: &S, t: &Theme, icons: Option<&Icons>, scale: f32, key: &UiKey, enabled: bool, label: &str, ops: Ops<S>) -> El {
    let st = s.ix().state(key, enabled);
    let style = &t.combo_box;
    let (m, c) = (&style.metrics, &style.colors);
    let corner = m.corner_size.resolve(m.min_size.width, m.min_size.height);
    // `ComboBoxLabelText`: the content colour, or the disabled border colour when disabled.
    let label_color = if st.enabled { c.content_for(st) } else { c.border_disabled };
    let pad = &m.content_padding;
    let label_box = row().h(m.min_size.height).center_y().shrink().min_w(0.0)
        .child(text(label.to_string()).font(t.body()).rounded_lines().text_box_trim(rune::TextBoxTrim::Both).text_box_edge(rune::TextBoxOver::Content, rune::TextBoxUnder::Content).single_line().truncate().color(label_color)
            .pl(pad.start).pt(pad.top).pr(pad.end).pb(pad.bottom));
    let chevron = match icons {
        Some(i) => i.icon(style.icons.chevron_down.new_ui_path, t.is_dark, 16.0, scale),
        None => el().size(16.0, 16.0),
    };
    let mut field = row().key(key.as_str()).role("combobox").label(label).focusable(enabled).disabled(!enabled).no_focus_ring()
        .min_w(m.min_size.width).h(m.min_size.height).radius(corner)
        .fill(c.background_for(st, false)).border(m.border_width, c.border_for(st)).center_y()
        .child(label_box)
        .child(el().grow(1.0))
        .child(row().size(m.arrow_area_size.width, m.arrow_area_size.height).center().child(chevron));
    if st.focused && st.enabled {
        // Jewel's focus outline, centred on the field's edge (`Stroke.Alignment.Center`).
        // Rune's offset is where the stroke's inner edge sits: half its width inside the field.
        let w = t.global_metrics.outline_width;
        field = field.outline(w, -w / 2.0, t.global_colors.outlines.focused);
    }
    // Jewel's field takes no hover state: it tracks the pointer with its own `onHover` (405), not
    // through the interaction source its colours read, and its hovered colours are its normal ones.
    // So the field records its press and its focus, as `interactive` does, but not its hover.
    // The popup the field is built in, if any, such as a dialog's: its focus is that popup's, as the
    // focus of every control built in a popup is (`interaction::focus_change`).
    let (focus_key, scope) = (key.clone(), super::interaction::current_popup_scope());
    if !enabled { return field.chain_on_focus_change(move |s: &mut S, focused, tx| super::interaction::focus_change(s, &focus_key, scope.as_ref(), focused, tx)) }
    let (on_focus, on_drag, on_key) = (ops.clone(), ops.clone(), ops);
    let drag_key = key.clone();
    field
        .chain_on_focus_change(move |s: &mut S, focused, tx| {
            super::interaction::focus_change(s, &focus_key, scope.as_ref(), focused, tx);
            if !focused { set_open(s, &on_focus, false, tx) }
        })
        .on_drag(move |s: &mut S, d, tx| {
            track_press(s, &drag_key, d, tx);
            match d.phase {
                rune::Phase::Down => {
                    let open = (on_drag.open)(s);
                    set_open(s, &on_drag, !open, tx);
                    tx.focus(drag_key.as_str(), false);
                }
                rune::Phase::Up if !(d.x >= 0.0 && d.y >= 0.0 && d.x <= d.w && d.y <= d.h) => set_open(s, &on_drag, false, tx),
                _ => {}
            }
        })
        .on_key(move |s: &mut S, k: &KeyEvent, tx| {
            let ops = &on_key;
            if let Some(f) = &ops.preview_key && f(s, k, tx) { return true }
            let open = (ops.open)(s);
            match &k.key {
                Key::Text(t) if t == " " => set_open(s, ops, !open, tx),
                Key::Down if open => (ops.on_arrow_down)(s),
                Key::Down => set_open(s, ops, true, tx),
                Key::Up if open => (ops.on_arrow_up)(s),
                Key::Escape if open => set_open(s, ops, false, tx),
                _ => return false,
            }
            true
        })
}

/// The list's popup: Jewel's `PopupContainer` in its `PopupContainerStyle`, at least as wide as
/// the field, placed by Jewel's `AnchorVerticalMenuPositionProvider`. `content` is built inside the
/// popup's scope. It may be as high as [`ComboBoxProps::max_popup_height`] or the theme allows, and scrolls
/// when it is higher.
pub fn combo_box_popup<S: HasIx + 'static, O, W, D, U>(s: &S, cx: &Cx<S>, t: &Theme, p: ComboBoxProps<S, O, W, D, U>, content: impl FnOnce() -> El) -> El
where O: Fn(&S) -> bool + Copy + 'static, W: Fn(&mut S, bool) + Copy + 'static, D: Fn(&mut S) + Copy + 'static, U: Fn(&mut S) + Copy + 'static {
    let (key, popup_key) = (p.key.clone(), p.popup_key.clone());
    let max = p.max_popup_height.or(t.combo_box.metrics.max_popup_height);
    popup(cx, t, &key, &popup_key, &Ops::of(p), None, || {
        let Some(max) = max else { return content() };
        let [content_key, scrollbar] = super::derived_keys::combo_box_popup_scroll(&popup_key);
        let keys = ScrollKeys { container: super::derived_keys::combo_box_popup_viewport(&popup_key).into(), content: content_key.into(), scrollbar: scrollbar.into() };
        popup_content_within(s, cx, cx.env().scale, keys, &t.scrollbar.system_style(cx), max, content())
    })
}

/// [`combo_box_popup`] with its behaviour as [`Ops`], and a fixed width for the popup when
/// `width` is set (a list combo box keeps the width the field had when the list opened).
pub(crate) fn popup<S: HasIx>(cx: &Cx<S>, t: &Theme, key: &UiKey, popup_key: &UiKey, ops: &Ops<S>, width: Option<f32>,
                                 content: impl FnOnce() -> El) -> El {
    let style = &t.popup_container;
    let (m, c) = (&style.metrics, &style.colors);
    let provider = AnchorVerticalMenuPositionProvider {
        offset: (m.offset.x, m.offset.y),
        margin: Margin { start: m.menu_margin.start, top: m.menu_margin.top, end: m.menu_margin.end, bottom: m.menu_margin.bottom },
        alignment: HorizontalAlignment::START,
        scale: cx.env().scale,
    };
    let field_width = popup::control(cx, key).map_or(0.0, |r| r[2]);
    // A press outside the popup closes it, of any button, and still reaches what it lands on, unless
    // it lands on the field (Jewel's `dismissOnClickOutside && !chevronHovered`, 493): the field's
    // own press toggles the list. Rune tells the popup of each press without taking it
    // (`El::on_any_press`), before the press's own actions.
    let field = popup::control(cx, key);
    let outside = ops.clone();
    let on_any_press = move |s: &mut S, _: rune::PointerButton, p: rune::PointerEvent, tx: &mut Tx| {
        // The inspector's pick veil takes every press while it picks, so a press on the list lands
        // outside it then; the pick must find the list open, as the popup layer's observer leaves it.
        if super::inspector::is_picking_active() { return }
        let on_field = field.is_some_and(|r| p.window_x >= r[0] && p.window_x < r[0] + r[2] && p.window_y >= r[1] && p.window_y < r[1] + r[3]);
        let on_popup = p.x >= 0.0 && p.y >= 0.0 && p.x <= p.w && p.y <= p.h;
        if !on_popup && !on_field { set_open(s, &outside, false, tx) }
    };
    let corner = m.corner_size.resolve(field_width, 0.0);
    // `popupShadowAndBorder` draws no shadow in a native popup's content: the popup is a window of
    // its own, whose shadow the system draws outside it (#389). It keeps its border.
    // Keyed from the popup's key (#494): Jewel tags the container of every combo box popup the
    // same, and a Rune key must be unique in a frame.
    let container_key = super::derived_keys::combo_box_popup_container(popup_key);
    // The content is clipped inside the container, and the 1 pt
    // border sits on a pinned overlay after the clipped content so scrolled rows never paint over
    // the border (`PopupContainer.kt:55`, where `Modifier.border` draws after `drawContent()`).
    // The border is the platform's, not Jewel's (`popup::native_border`).
    let border = popup::native_border(t);
    // A popup of Rune's own host hears no press in the window, so an element in the window hears it.
    let in_window = super::popup::shares::<S>().then(|| {
        let heard = on_any_press.clone();
        el().absolute(0.0, 0.0).size(0.0, 0.0).a11y_hidden().on_any_press(heard)
    });
    let container = move || {
        let base = col().key(container_key).min_w(field_width).on_any_press(on_any_press);
        let base = match width { Some(w) => base.w(w), None => base };
        base.fill(c.background).radius(corner)
            .child(col().w_full().clip_rounded(corner)
                .pl(m.content_padding.start).pt(m.content_padding.top).pr(m.content_padding.end).pb(m.content_padding.bottom)
                .child(content()))
            .child(el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).radius(corner).border(border.0, border.1).inert().a11y_hidden())
    };
    popup::shared_layer(cx, popup_key.clone(), properties(), handlers(ops),
        PopupPlacement::Provider { anchor: key.clone(), provider: Rc::new(provider) }, container).children(in_window)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::{Ix, Theme};
    use rune::{Env, KeyEvent, Mods, PointerButton, Runtime};

    #[derive(Default)]
    struct St { ix: Ix, open: [bool; 3], behind: u32, arrows: Vec<&'static str> }
    impl HasIx for St {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    const TOP: ComboBoxProps<St> = ComboBoxProps::new("top", "top_popup", true, |s| s.open[0], |s, o| s.open[0] = o, |s| s.arrows.push("down"), |s| s.arrows.push("up"));
    const OFF: ComboBoxProps<St> = ComboBoxProps::new("off", "off_popup", false, |s| s.open[2], |s, o| s.open[2] = o, |s| s.arrows.push("down"), |s| s.arrows.push("up"));
    const LOW: ComboBoxProps<St> = ComboBoxProps::new("low", "low_popup", true, |s| s.open[1], |s, o| s.open[1] = o, |s| s.arrows.push("down"), |s| s.arrows.push("up"));

    /// Combo boxes built from rows, each reading and setting its open state through closures that
    /// capture the row's index (#442): a click opens its own row's list only.
    #[test]
    fn callbacks_capture_their_row() {
        #[derive(Default)]
        struct Rows { ix: Ix, open: [bool; 2] }
        impl HasIx for Rows {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn rows_view(s: &Rows, cx: &mut rune::Cx<Rows>) -> El {
            let t = &Theme::light();
            let mut root = col().padding(16.0).gap(16.0);
            for (r, (key, popup)) in [("c_0", "c_0_popup"), ("c_1", "c_1_popup")].into_iter().enumerate() {
                let p = ComboBoxProps::new(key, popup, true, move |s: &Rows| s.open[r], move |s: &mut Rows, o| s.open[r] = o, |_: &mut Rows| {}, |_: &mut Rows| {});
                root = root.child(combo_box(s, t, None, 2.0, p.clone(), "Pick").w(160.0));
                if s.open[r] { root = root.child(combo_box_popup(s, cx, t, p, || col().h(24.0))) }
            }
            root
        }
        let mut rt = crate::ruwel::fonts::runtime(Rows::default(), rows_view, (320.0, 240.0), Env::new(false, 2.0));
        for _ in 0..10 { rt.frame(1.0 / 60.0); }
        let (x, y) = rt.find("c_1").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); rt.frame(0.2); rt.pointer_up(x, y);
        for i in 0..10 { rt.frame(0.3 + f64::from(i) / 60.0); }
        assert_eq!(rt.state.open, [false, true]);
    }

    /// A combo box near the top of a 320x240 window, a disabled one beside it, a button behind,
    /// and one near the window's bottom; each list holds three rows of plain text, which take no
    /// press.
    fn view(s: &St, cx: &mut rune::Cx<St>) -> El {
        let t = &Theme::light();
        let rows = |p: &'static str| move || col().pt(8.0).pb(8.0).children(["One", "Two", "Three"].map(|r| text(format!("{p} {r}")).h(24.0).pl(8.0)));
        // As in the fixtures: a press on empty space keeps the focus, as in Compose.
        let mut root = col().w_full().h_full().padding(16.0).gap(16.0).role("none").on_press(|_: &mut St| {}).preserve_focus_on_press(true)
            .child(row().gap(8.0).child(combo_box(s, t, None, 2.0, TOP, "Top").w(160.0)).child(combo_box(s, t, None, 2.0, OFF, "Off").w(100.0)))
            .child(crate::ruwel::button(s, t, "behind", "Behind", crate::ruwel::ButtonKind::Outlined, true, |s: &mut St| s.behind += 1))
            .child(el().grow(1.0))
            .child(combo_box(s, t, None, 2.0, LOW, "Low").w(160.0));
        if s.open[0] { root = root.child(combo_box_popup(s, cx, t, TOP, rows("top"))) }
        if s.open[1] { root = root.child(combo_box_popup(s, cx, t, LOW, rows("low"))) }
        root
    }

    fn runtime() -> Runtime<St> {
        let mut rt = crate::ruwel::fonts::runtime(St::default(), view, (320.0, 240.0), Env::new(false, 2.0));
        settle(&mut rt);
        rt
    }
    fn settle(rt: &mut Runtime<St>) { for _ in 0..10 { rt.frame(1.0 / 60.0); } }
    fn rect(rt: &Runtime<St>, k: &str) -> [f32; 4] {
        rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).unwrap_or_else(|| panic!("no element {k}")).rect
    }
    fn press_at(rt: &mut Runtime<St>, (x, y): (f32, f32)) { rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); settle(rt); }
    fn click(rt: &mut Runtime<St>, k: &str) { let c = rt.find(k).unwrap(); press_at(rt, c); }
    fn key(rt: &mut Runtime<St>, k: Key) { rt.key(KeyEvent { key: k.clone(), mods: Mods::default() }); rt.key_up(KeyEvent { key: k, mods: Mods::default() }); settle(rt); }
    fn focused(rt: &Runtime<St>) -> Option<String> { rt.elements().into_iter().find(|e| e.focused).and_then(|e| e.key) }

    /// A press on the field of an open list closes it, also on a native host, which dismisses the
    /// popups it may on a press in the window before the window handles it
    /// (`Runtime::popup_outside_press`, as `window/events.rs` calls it): the list asks Rune to leave
    /// that press to it, so the field's toggle is not undone (`dismissed_by_content`).
    #[test]
    fn a_press_on_the_field_closes_the_open_list_on_a_native_host() {
        let mut rt = runtime();
        click(&mut rt, "top");
        assert!(rt.state.open[0]);
        rt.popup_turn();
        let (x, y) = rt.find("top").unwrap();
        rt.pointer_move(x, y);
        // The native host's order: the press outside every popup first, then the window's press.
        assert!(!rt.popup_outside_press(), "the press reaches the window");
        rt.deliver_popup_events();
        rt.pointer_down(x, y); rt.pointer_up(x, y); settle(&mut rt);
        assert!(!rt.state.open[0], "closed, not closed and opened again");
    }

    /// #1005: Jewel's popup is at most `maxPopupHeight` high, the caller's or else the theme's. Higher content scrolls
    /// under a scrollbar that takes no room, and starts at its top again when the popup opens again.
    #[test]
    fn a_popup_is_as_high_as_its_limit_and_scrolls_its_content() {
        struct Tall { st: St, theme: Theme, caller: Option<f32>, rows: usize }
        impl HasIx for Tall {
            fn ix(&self) -> &Ix { &self.st.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.st.ix }
        }
        fn tall_view(s: &Tall, cx: &mut rune::Cx<Tall>) -> El {
            let mut p = ComboBoxProps::new("tall", "tall_popup", true, |s: &Tall| s.st.open[0], |s: &mut Tall, o| s.st.open[0] = o, |_: &mut Tall| {}, |_: &mut Tall| {});
            if let Some(h) = s.caller { p = p.with_max_popup_height(h) }
            let root = col().w_full().h_full().padding(16.0).child(combo_box(s, &s.theme, None, 2.0, p.clone(), "Tall").w(160.0));
            if !s.st.open[0] { return root }
            root.child(combo_box_popup(s, cx, &s.theme, p, || col().children((0..s.rows).map(|i| el().key(format!("row_{i}")).w(100.0).h(20.0)))))
        }
        let run = |theme_limit: Option<f32>, caller: Option<f32>, rows: usize| {
            let mut theme = Theme::light();
            theme.combo_box.metrics.max_popup_height = theme_limit;
            theme.touch();
            let mut rt = crate::ruwel::fonts::runtime(Tall { st: St::default(), theme, caller, rows }, tall_view, (320.0, 400.0), Env::new(false, 2.0));
            for _ in 0..10 { rt.frame(1.0 / 60.0); }
            rt.update(|s, _| s.st.open[0] = true);
            for _ in 0..30 { rt.frame(1.0 / 60.0); }
            rt
        };
        let rect = |rt: &Runtime<Tall>, k: &str| rt.elements().into_iter().find(|e| e.key.as_deref() == Some(k)).map(|e| e.rect);
        let height = |rt: &Runtime<Tall>| rect(rt, "tall_popup.container").unwrap()[3];
        assert_eq!(height(&run(None, None, 10)), 200.0, "no limit");
        assert_eq!(height(&run(Some(80.0), None, 10)), 80.0, "the theme's limit");
        assert_eq!(height(&run(Some(80.0), Some(60.0), 10)), 60.0, "the caller's comes first");
        assert_eq!(height(&run(Some(80.0), Some(120.0), 10)), 120.0, "also when it is higher");
        let fits = run(Some(80.0), None, 2);
        assert_eq!((height(&fits), rect(&fits, "tall_popup.scrollbar")), (40.0, None), "content that fits");

        let mut rt = run(Some(80.0), None, 10);
        let (popup, first) = (rect(&rt, "tall_popup.container").unwrap(), rect(&rt, "row_0").unwrap());
        assert_eq!(rect(&rt, "tall_popup.content").unwrap()[2], popup[2], "the scrollbar takes no room");
        assert!(rect(&rt, "tall_popup.scrollbar").is_some());
        let at = (popup[0] + 40.0, popup[1] + 40.0);
        rt.pointer_move(at.0, at.1);
        rt.wheel(at.0, at.1, -50.0);
        for _ in 0..60 { rt.frame(1.0 / 60.0); }
        assert_eq!(rect(&rt, "row_0").unwrap()[1], first[1] - 50.0);
        assert!(rt.state.st.open[0], "the wheel does not close it");
        for open in [false, true] {
            rt.update(|s, _| s.st.open[0] = open);
            for _ in 0..30 { rt.frame(1.0 / 60.0); }
        }
        assert_eq!(rect(&rt, "row_0").unwrap()[1], first[1], "at the top again");
        let scrolls = &rt.state.st.ix.popup_scrolls;
        assert_eq!(scrolls.offset("tall_popup.viewport"), 0.0, "and so is the thumb");
    }

    /// Two combo box popups open in one frame, as when one closes while another opens, each key
    /// their container from their own popup key, so no key repeats (#494): Jewel's test tag,
    /// `Jewel.ComboBox.Popup`, is the same in both, and a Rune key is an element's identity.
    #[test]
    fn two_open_popups_share_no_key() {
        let st = St { open: [true, true, false], ..St::default() };
        let mut rt = crate::ruwel::fonts::runtime(st, view, (320.0, 240.0), Env::new(false, 2.0));
        settle(&mut rt);
        let els = rt.elements();
        let dups: Vec<_> = crate::ruwel::layout_lint::lint(&els, (320.0, 240.0)).into_iter().filter(|v| v.rule == "duplicate-key").collect();
        assert!(dups.is_empty(), "{dups:?}");
        for k in ["top_popup.container", "low_popup.container"] { assert!(els.iter().any(|e| e.key.as_deref() == Some(k)), "{k}") }
    }

    /// A press on the field opens the list and focuses the field; a second one closes it. The list
    /// isn't focusable, so the field stays focused while it is open.
    #[test]
    fn a_press_toggles_the_list_and_focuses_the_field() {
        let mut rt = runtime();
        click(&mut rt, "top");
        assert!(rt.state.open[0]);
        assert_eq!((focused(&rt).as_deref(), rt.state.ix.hovered.as_deref()), (Some("top"), None), "Jewel's field takes no hover state");
        click(&mut rt, "top");
        assert!(!rt.state.open[0]);
    }

    /// A press on another focusable control while the list is open reaches it, and the focus it
    /// takes closes the list, as Jewel's field does when it loses the focus. (The bottom field's
    /// list opens above it, clear of the button.)
    #[test]
    fn a_press_on_another_control_reaches_it_and_closes_the_list() {
        let mut rt = runtime();
        click(&mut rt, "low");
        click(&mut rt, "behind");
        assert_eq!((rt.state.open[1], rt.state.behind), (false, 1));
        assert_eq!(focused(&rt).as_deref(), Some("behind"));
    }

    /// A press outside the list closes it, as Compose's outside listener does (#490): a primary
    /// press on empty space in a window that keeps the focus there, and a secondary or a middle
    /// press anywhere outside, the field keeping the focus.
    #[test]
    fn a_press_outside_the_list_closes_it_with_any_button() {
        let mut rt = runtime();
        click(&mut rt, "top");
        press_at(&mut rt, (300.0, 120.0));
        assert!(!rt.state.open[0], "a primary press on empty space");
        assert_eq!(focused(&rt).as_deref(), Some("top"), "the empty space keeps the focus where it was");
        for button in [PointerButton::Secondary, PointerButton::Middle] {
            click(&mut rt, "top");
            assert!(rt.state.open[0]);
            rt.pointer_move(300.0, 200.0); rt.button_down(300.0, 200.0, button); rt.button_up(300.0, 200.0, button); settle(&mut rt);
            assert!(!rt.state.open[0], "a {button:?} press outside");
            assert_eq!(focused(&rt).as_deref(), Some("top"));
        }
    }

    /// While the inspector picks, its veil takes every press, so a press on the list reads as one
    /// outside it: the list stays open for the pick, as the popup layer's observer leaves it.
    #[test]
    fn a_press_while_the_inspector_picks_leaves_the_list_open() {
        let mut rt = runtime();
        click(&mut rt, "top");
        crate::ruwel::inspector::set_picking_active_for_test(true);
        press_at(&mut rt, (300.0, 120.0));
        crate::ruwel::inspector::set_picking_active_for_test(false);
        assert!(rt.state.open[0], "the pick finds the list open");
    }

    /// A press on the field doesn't count as outside: it toggles the list, as Jewel's
    /// `dismissOnClickOutside && !chevronHovered` keeps it from closing and opening again at once.
    #[test]
    fn a_press_on_the_field_only_toggles_the_list() {
        let mut rt = runtime();
        click(&mut rt, "top");
        assert!(rt.state.open[0]);
        click(&mut rt, "top");
        assert!(!rt.state.open[0]);
        click(&mut rt, "top");
        assert!(rt.state.open[0], "a third press opens it again");
    }

    /// The list is a native popup, placed on the screen as Jewel's `AnchorVerticalMenuPositionProvider`
    /// says: 2 points below the field and as wide as it. Near the window's bottom it still opens below,
    /// past the window's edge, as the screen has room there (#389); it flips above only at the
    /// screen's edge.
    #[test]
    fn the_list_opens_below_or_above_as_jewels_menu_provider_says() {
        let mut rt = runtime();
        click(&mut rt, "top");
        let (f, p) = (rect(&rt, "top"), rect(&rt, "top_popup"));
        assert_eq!((p[0], p[1], p[2]), (f[0], f[1] + f[3] + 2.0, f[2]));
        assert!(rt.popup_paints().iter().any(|n| n.name == "top_popup" && !n.exiting), "a native popup");
        key(&mut rt, Key::Escape);
        click(&mut rt, "low");
        let (f, p) = (rect(&rt, "low"), rect(&rt, "low_popup"));
        assert_eq!(p[1], f[1] + f[3] + 2.0);
        assert!(p[1] + p[3] > 240.0, "past the window's bottom edge: {p:?}");
        key(&mut rt, Key::Escape);
        // A screen that ends at the window's bottom edge: the list flips above, 2 points clear.
        let screen = rune::runtime::popup_api::ScreenGeometry { origin: [0.0, 0.0],
            monitors: vec![rune::runtime::popup_api::Monitor::new([0.0, 0.0, 320.0, 240.0], 2.0)] };
        rt.set_popup_screen(Some(screen), true, false);
        click(&mut rt, "low");
        let (f, p) = (rect(&rt, "low"), rect(&rt, "low_popup"));
        assert_eq!(p[1] + p[3], f[1] - 2.0);
    }

    /// The field keeps the keys while the list is open: Space toggles it, Down opens it and then
    /// moves the list's selection, as Up does, Escape closes it, and Tab moves the focus on, which
    /// closes it.
    #[test]
    fn the_field_takes_the_keys_while_the_list_is_open() {
        let mut rt = runtime();
        key(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), Some("top"));
        key(&mut rt, Key::Text(" ".into()));
        assert!(rt.state.open[0]);
        key(&mut rt, Key::Text(" ".into()));
        assert!(!rt.state.open[0]);
        key(&mut rt, Key::Down);
        assert!(rt.state.open[0]);
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Up);
        assert_eq!(rt.state.arrows, ["down", "up"]);
        key(&mut rt, Key::Escape);
        assert!(!rt.state.open[0]);
        key(&mut rt, Key::Escape);
        key(&mut rt, Key::Up);
        assert_eq!(rt.state.arrows, ["down", "up"], "Up and Escape do nothing while it is closed");
        key(&mut rt, Key::Down);
        key(&mut rt, Key::Tab);
        assert_eq!((rt.state.open[0], focused(&rt).as_deref()), (false, Some("behind")));
    }

    /// A click on the list's content that takes no press closes it, as Jewel's `onClick` on the
    /// popup; a middle click there doesn't.
    #[test]
    fn a_click_inside_the_list_closes_it() {
        let mut rt = runtime();
        click(&mut rt, "top");
        let p = rect(&rt, "top_popup");
        let at = (p[0] + 20.0, p[1] + 20.0);
        rt.button_down(at.0, at.1, PointerButton::Middle); rt.button_up(at.0, at.1, PointerButton::Middle); settle(&mut rt);
        assert!(rt.state.open[0]);
        press_at(&mut rt, at);
        assert!(!rt.state.open[0]);
        assert_eq!(focused(&rt).as_deref(), Some("top"));
    }

    /// A press on the field that ends outside it closes the list it opened (`onCancel`).
    #[test]
    fn a_press_that_ends_outside_the_field_closes_the_list() {
        let mut rt = runtime();
        let (x, y) = rt.find("top").unwrap();
        rt.pointer_move(x, y); rt.pointer_down(x, y); settle(&mut rt);
        assert!(rt.state.open[0]);
        rt.pointer_move(x, y + 200.0); rt.pointer_up(x, y + 200.0); settle(&mut rt);
        assert!(!rt.state.open[0]);
    }

    /// A disabled combo box opens nothing and takes no focus, Tab skips it, and it draws Jewel's
    /// disabled background.
    #[test]
    fn a_disabled_combo_box_does_nothing() {
        let mut rt = runtime();
        click(&mut rt, "off");
        assert_eq!((rt.state.open[2], focused(&rt)), (false, None));
        key(&mut rt, Key::Tab);
        key(&mut rt, Key::Tab);
        assert_eq!(focused(&rt).as_deref(), Some("behind"), "Tab goes from Top to Behind");
        let fill = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("off")).unwrap().fill;
        assert_eq!(fill, Theme::light().palette.gray(13));
    }

    /// Scrolled popup rows cut at the top and bottom edges must paint beneath the popup's 1 pt
    /// border (`PopupContainer.kt:55`), while keeping the popup and row layout bounds unshifted (#312).
    #[test]
    fn a_scrolled_popup_paints_its_border_over_cut_rows_without_shifting_bounds() {
        use crate::ruwel::list_combo_box::{ListComboBoxProps, ListComboState, list_combo_box, list_combo_box_popup};
        #[derive(Default)]
        struct LcbSt { ix: Ix, lcb: ListComboState }
        impl HasIx for LcbSt {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        const ITEMS: &[&str] = &[
            "Row 01", "Row 02", "Row 03", "Row 04", "Row 05",
            "Row 06", "Row 07", "Row 08", "Row 09", "Row 10",
            "Row 11", "Row 12", "Row 13", "Row 14", "Row 15",
        ];
        const P: ListComboBoxProps<LcbSt> = ListComboBoxProps::new("lcb", "lcb_popup", true, ITEMS, |s| &s.lcb, |s| &mut s.lcb);
        fn lcb_view(s: &LcbSt, cx: &mut Cx<LcbSt>) -> El {
            let t = &Theme::light();
            let mut root = col().w_full().h_full().padding(16.0).items_start()
                .child(list_combo_box(s, t, None, cx.env().scale, P).w(120.0));
            if s.lcb.open {
                root = root.child(list_combo_box_popup(s, cx, t, P));
            }
            root
        }
        for scale in [1.0, 2.0] {
            let mut rt = crate::ruwel::fonts::runtime(LcbSt::default(), lcb_view, (320.0, 320.0), Env::new(false, scale));
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
            let (fx, fy) = rt.find("lcb").unwrap();
            rt.pointer_move(fx, fy); rt.pointer_down(fx, fy); rt.pointer_up(fx, fy);
            for _ in 0..5 { rt.frame(1.0 / 60.0); }
            for _ in 0..11 {
                rt.key(KeyEvent { key: Key::Down, mods: Mods::default() });
                rt.key_up(KeyEvent { key: Key::Down, mods: Mods::default() });
                for _ in 0..3 { rt.frame(1.0 / 60.0); }
            }
            let els = rt.elements();
            let field_rect = els.iter().find(|e| e.key.as_deref() == Some("lcb")).unwrap().rect;
            let popup_el = els.iter().find(|e| e.key.as_deref() == Some("lcb_popup.container")).unwrap();
            let item_el = els.iter().find(|e| e.key.as_deref() == Some("lcb_popup_11")).unwrap();
            assert_eq!(popup_el.rect[2], field_rect[2], "popup width matches field without border_layout growth");
            let pad_start = Theme::light().popup_container.metrics.content_padding.start
                + Theme::light().combo_box.metrics.popup_content_padding.start;
            let pad_end = Theme::light().popup_container.metrics.content_padding.end
                + Theme::light().combo_box.metrics.popup_content_padding.end;
            assert!((item_el.rect[0] - (popup_el.rect[0] + pad_start)).abs() < 0.01, "item x is not shifted by border width");
            assert!((item_el.rect[2] - (popup_el.rect[2] - pad_start - pad_end)).abs() < 0.01, "item width is not shrunk by border width");

            // On light macOS the platform's native popup draws no border (`popup::native_border`).
            if crate::ruwel::popup::native_border(&Theme::light()).0 == 0.0 { continue }
            let pr = popup_el.rect.map(|v| v * scale);
            let first_border_idx = rt.instances.iter().enumerate()
                .filter(|(_, i)| i.params[0] > 0.0 && i.border[3] > 0.0
                    && (i.rect[0] - pr[0]).abs() < 0.5 && (i.rect[1] - pr[1]).abs() < 0.5
                    && (i.rect[2] - pr[2]).abs() < 0.5 && (i.rect[3] - pr[3]).abs() < 0.5)
                .map(|(idx, _)| idx)
                .min()
                .expect("popup border instance");
            let popup_glyphs: Vec<(usize, &rune::render::Instance)> = rt.instances.iter().enumerate()
                .filter(|(_, i)| i.params[1] == rune::render::KIND_GLYPH
                    && i.rect[0] >= pr[0] && i.rect[0] < pr[0] + pr[2]
                    && i.rect[1] + i.rect[3] > pr[1] && i.rect[1] < pr[1] + pr[3])
                .collect();
            assert!(!popup_glyphs.is_empty(), "popup paints item glyphs");
            let last_glyph_idx = popup_glyphs.iter().map(|&(idx, _)| idx).max().unwrap();
            assert!(
                first_border_idx > last_glyph_idx,
                "at {scale}x popup border (#{first_border_idx}) must paint after clipped popup glyphs (#{last_glyph_idx})"
            );
        }
    }
}
