//! IconButton, SelectableIconButton and ToggleableIconButton (Jewel's `IconButton.kt`, styled by
//! `theme.icon_button`), and the icon action buttons built on them (`IconActionButton.kt`,
//! `SelectableIconActionButton.kt`, `ToggleableIconActionButton.kt`, the overloads without a
//! tooltip): an icon with no label and no tooltip, which shows its state through its fill and border. It has no focus outline: the focused fill and border show focus. A disabled icon
//! button draws its icon with Jewel's disabled appearance, the theme's gray filter.
use super::UiKey;
use super::activation::on_activation_keys_tx;
use super::content::{Content, Label};
use super::icons::{IconHints, IconKey};
use super::theme::IconButtonStyle;
use super::{HasIx, Icons, Theme, interactive};
use rune::{El, row};
use std::rc::Rc;

/// The size Jewel's `Icon` draws an icon at when nothing sets one.
const ICON_SIZE: f32 = 16.0;

/// A Jewel icon button showing `icon`, as `IconButton(onClick) { Icon(icon, label) }` draws it.
/// `label` names it for accessibility tools, as the icon's content description does in Jewel.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn icon_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                             icon: IconKey, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Plain, enabled, on_click)
}

/// Jewel's `SelectableIconButton`: an icon button that is one option of a group, as a radio button
/// is. Selected, it draws the selected fill and border; in an app that tracks window activation
/// (`Ix::tracking_activation`), while its window is active, it draws the selected-and-activated
/// ones. `on_select` runs on each activation, selected or not, as Jewel's `onClick` does.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn selectable_icon_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                        icon: IconKey, selected: bool, enabled: bool, on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Selectable(selected), enabled, on_select)
}

/// Jewel's `ToggleableIconButton`: an icon button that is on or off, as a checkbox is. On, it draws
/// the colours a selected `SelectableIconButton` draws. `on_toggle` runs on each activation; the app
/// flips its value, as Jewel's `onValueChange` asks it to.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn toggleable_icon_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                        icon: IconKey, on: bool, enabled: bool, on_toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Toggleable(on), enabled, on_toggle)
}

/// Where the tooltip of an icon action button goes: Jewel's `IconActionButton`,
/// `SelectableIconActionButton` and `ToggleableIconActionButton` with a `tooltip` default their
/// `tooltipPlacement` to `FixedCursorPoint(offset = DpOffset(0.dp, 16.dp))`, 16 pt below the pointer,
/// aligned bottom-end and kept 4 pt inside the window, not the tooltip style's placement
/// (vendor/jewel/src/org/jetbrains/jewel/ui/component/IconActionButton.kt:92, 173, 343,
/// SelectableIconActionButton.kt:78, 160, ToggleableIconActionButton.kt:83, 170). Wrap the
/// button in [`super::tooltip_area`] and draw its [`super::tooltip_popup`] with this placement.
pub fn icon_action_tooltip_placement() -> super::theme::FixedCursorPoint {
    use super::theme::{BiasAlignment, FixedCursorPoint, Offset};
    FixedCursorPoint { offset: Offset::new(0.0, 16.0), alignment: BiasAlignment { horizontal_bias: 1.0, vertical_bias: 1.0 }, window_margin: 4.0 }
}

/// Jewel's `IconActionButton` without a tooltip: `IconButton { Icon(key, contentDescription) }`,
/// so it draws exactly what [`icon_button`] draws. Jewel's tooltip overloads need popups (#8).
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn icon_action_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                    icon: IconKey, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::Plain, enabled, on_click)
}

/// Jewel's `SelectableIconActionButton` without a tooltip: [`selectable_icon_button`] whose icon,
/// selected in an active app that tracks activation, is stroked in the selected-and-activated
/// foreground (white on the blue fill), as Jewel adds `Stroke(selectableForegroundFor(state))`.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn selectable_icon_action_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                               icon: IconKey, selected: bool, enabled: bool, on_select: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::SelectableAction(selected), enabled, on_select)
}

/// Jewel's `ToggleableIconActionButton` without a tooltip: [`toggleable_icon_button`] whose icon,
/// on in an active app that tracks activation, is stroked in the selected-and-activated foreground.
#[allow(clippy::too_many_arguments)]
#[track_caller]
pub fn toggleable_icon_action_button<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                                               icon: IconKey, on: bool, enabled: bool, on_toggle: impl Fn(&mut S) + Clone + 'static) -> El {
    icon_button_impl(s, t, icons, scale, key, label, icon, Kind::ToggleableAction(on), enabled, on_toggle)
}

/// Which of Jewel's icon buttons to draw: its role, its colours and, for the action kinds, the
/// stroke of its icon. The action kinds stroke their icon in the foreground colour, which is
/// unspecified, so no stroke, unless the button is selected and active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconButtonKind {
    /// `IconButton` and `IconActionButton`: a button.
    Plain,
    /// `SelectableIconButton`: one option of a group, selected or not.
    Selectable(bool),
    /// `ToggleableIconButton`: on or off.
    Toggleable(bool),
    /// `SelectableIconActionButton`: a selectable one whose icon is stroked when selected and active.
    SelectableAction(bool),
    /// `ToggleableIconActionButton`: a toggleable one whose icon is stroked when on and active.
    ToggleableAction(bool),
}
use IconButtonKind as Kind;

impl Kind {
    /// The selected (or on) state, for the kinds that have one.
    fn selected(self) -> Option<bool> {
        match self {
            Kind::Plain => None,
            Kind::Selectable(on) | Kind::Toggleable(on) | Kind::SelectableAction(on) | Kind::ToggleableAction(on) => Some(on),
        }
    }
    fn strokes(self) -> bool { matches!(self, Kind::SelectableAction(_) | Kind::ToggleableAction(_)) }
}

/// `#RRGGBBAA` as straight-alpha RGBA bytes.
pub(crate) fn rgba(c: rune::Color) -> [u8; 4] {
    let h = c.hex();
    let b = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).unwrap_or(0);
    [b(1), b(3), b(5), b(7)]
}

#[allow(clippy::too_many_arguments)]
#[track_caller]
fn icon_button_impl<S: HasIx>(s: &S, t: &Theme, icons: &Icons, scale: f32, key: impl Into<UiKey>, label: impl Into<Label>,
                              icon: IconKey, kind: Kind, enabled: bool, on_click: impl Fn(&mut S) + Clone + 'static) -> El {
    IconButton::new(key, label).icon(icon).kind(kind).enabled(enabled).on_click(on_click).view(s, t, icons, scale)
}

/// `color` through Jewel's disabled appearance (`icons::paint::disabled_appearance`), as a disabled
/// icon button greys its content.
fn disabled_color(t: &Theme, color: rune::Color) -> rune::Color {
    let d = &t.disabled_appearance_values;
    let mut px = rgba(color);
    super::icons::paint::disabled_appearance(&mut px, d.brightness, d.contrast, d.alpha);
    rune::color::hex(&format!("#{:02x}{:02x}{:02x}{:02x}", px[0], px[1], px[2], px[3])).unwrap_or(color)
}

/// A click handler that gets the transaction.
type OnClickTx<S> = Rc<dyn Fn(&mut S, &mut rune::Tx)>;

/// What an icon button shows: one of the platform's icons, or content of the app's.
enum Body<'a> { Icon(IconKey), Content(Box<dyn FnOnce(&Content) -> El + 'a>) }

/// A Jewel icon button, built step by step (#516): what it shows (`icon`, or `content` in a slot
/// such as an icon beside a text), the icon's size, its style (the theme's `icon_button` by
/// default, or the title bar's or a text field's), its kind, whether it is enabled, and what a click
/// does, with or without the transaction. The setters that choose between options replace each
/// other: the last `icon` or `content`, and the last `kind`, wins.
///
/// ```ignore
/// IconButton::new("run", "Run").icon(AllIconsKeys::Actions::Execute).icon_size(20.0)
///     .kind(IconButtonKind::Toggleable(s.running)).on_click(|s: &mut App| s.running ^= true)
///     .view(s, t, icons, scale)
/// ```
pub struct IconButton<'a, S> {
    key: UiKey,
    label: Label,
    body: Body<'a>,
    icon_size: f32,
    style: Option<&'a IconButtonStyle>,
    kind: Kind,
    enabled: bool,
    on_click: Option<OnClickTx<S>>,
}

impl<'a, S: HasIx> IconButton<'a, S> {
    /// An enabled plain icon button keyed `key` that shows nothing yet. `label` names it for
    /// accessibility, as the icon's content description does in Jewel.
    pub fn new(key: impl Into<UiKey>, label: impl Into<Label>) -> Self {
        IconButton { key: key.into(), label: label.into(), body: Body::Content(Box::new(|_| rune::el())), icon_size: ICON_SIZE, style: None,
                     kind: Kind::Plain, enabled: true, on_click: None }
    }
    /// Shows `icon`, as `IconButton { Icon(icon, label) }`, drawn with the theme's icon data, with
    /// Jewel's disabled appearance when disabled and the action kinds' stroke. Replaces `content`.
    pub fn icon(mut self, icon: IconKey) -> Self { self.body = Body::Icon(icon); self }
    /// Shows `content` in a slot, as `IconButton { content }`: a function of the button's
    /// [`Content`], the theme's content colour, as Jewel's icon button provides none of its own,
    /// and its state. Jewel centres the content in a `Box`; put an icon beside a text in a row.
    /// Replaces `icon`.
    pub fn content(mut self, content: impl FnOnce(&Content) -> El + 'a) -> Self { self.body = Body::Content(Box::new(content)); self }
    /// An icon for the slot of [`IconButton::content`]: the platform icon `icon` at `size`, drawn
    /// with the theme's icon data, and with Jewel's disabled appearance when the button is disabled,
    /// as Jewel greys a disabled icon button's whole content.
    pub fn slot_icon(c: &Content, icons: &Icons, icon: IconKey, size: f32, scale: f32) -> El {
        let hints = IconHints::int_ui(c.theme.is_dark);
        let d = &c.theme.disabled_appearance_values;
        if c.state.enabled { icons.icon_themed(icon.new_ui_path(), &hints, size, scale) }
        else { icons.icon_disabled(icon.new_ui_path(), &hints, size, scale, [d.brightness, d.contrast, d.alpha]) }
    }
    /// An icon for the slot of a selectable or toggleable icon button, as Jewel's sample draws one
    /// (`Icon(key, hints = arrayOf(Selected(selected), Stroke(selectableForegroundFor(state))))`):
    /// the icon's `Selected` variant while the button is selected or on, if it has one
    /// ([`Icons::selected_path`]), stroked in the theme's icon button foreground for the state. That
    /// foreground is white when the button is selected and its window active in an app that tracks
    /// activation, and unspecified otherwise, so the icon is not stroked. Jewel's
    /// `toggleableForegroundFor` gives the same colours as `selectableForegroundFor` for an on
    /// button, so this serves both kinds. A disabled button draws the icon (or its variant) with
    /// Jewel's disabled appearance and without a stroke; Jewel would also stroke a disabled selected
    /// button in an active window, which no Ruwel or Jewel sample draws.
    pub fn slot_icon_selectable(c: &Content, icons: &Icons, icon: IconKey, size: f32, scale: f32) -> El {
        let hints = IconHints::int_ui(c.theme.is_dark);
        let path = if c.state.selected { icons.selected_path(icon.new_ui_path()) } else { icon.new_ui_path().to_string() };
        let glyph = if !c.state.enabled {
            let d = &c.theme.disabled_appearance_values;
            icons.icon_disabled(&path, &hints, size, scale, [d.brightness, d.contrast, d.alpha])
        } else {
            match c.theme.icon_button.colors.selectable_foreground_for(c.state) {
                Some(color) => icons.icon_themed_stroked(&path, &hints, size, scale, rgba(color)),
                None => icons.icon_themed(&path, &hints, size, scale),
            }
        };
        // An image, as Jewel's `Icon` is, and as [`IconButton::icon`] draws one.
        glyph.role("image")
    }
    /// The size `icon` draws at, 16 points by default, as Jewel's `Icon` without a size.
    pub fn icon_size(mut self, size: f32) -> Self { self.icon_size = size; self }
    /// The style instead of the theme's `icon_button`: the title bar's, a text field's, or the app's.
    pub fn style(mut self, style: &'a IconButtonStyle) -> Self { self.style = Some(style); self }
    /// Which of Jewel's icon buttons it is; plain by default.
    pub fn kind(mut self, kind: Kind) -> Self { self.kind = kind; self }
    pub fn enabled(mut self, enabled: bool) -> Self { self.enabled = enabled; self }
    /// What a click, Space or Enter does. It may capture what it needs. Replaces `on_click_tx`.
    pub fn on_click(self, f: impl Fn(&mut S) + 'static) -> Self { self.on_click_tx(move |s: &mut S, _: &mut rune::Tx| f(s)) }
    /// [`IconButton::on_click`] with the transaction. Replaces `on_click`.
    pub fn on_click_tx(mut self, f: impl Fn(&mut S, &mut rune::Tx) + 'static) -> Self { self.on_click = Some(Rc::new(f)); self }

    /// The button.
    #[track_caller]
    pub fn view(self, s: &S, t: &Theme, icons: &Icons, scale: f32) -> El {
        let IconButton { key, label, body, icon_size, style, kind, enabled, on_click } = self;
        let st = s.ix().state(&key, enabled);
        let style = style.unwrap_or(&t.icon_button);
        let (m, c) = (&style.metrics, &style.colors);
        let (background, border, stroke) = match kind.selected() {
            None => (c.background_for(st), c.border_for(st), None),
            Some(on) => {
                let st = st.with_selected(on);
                let stroke = if kind.strokes() { c.selectable_foreground_for(st) } else { None };
                (c.selectable_background_for(st), c.selectable_border_for(st), stroke)
            }
        };
        let child = match body {
            Body::Icon(icon) => {
                let hints = IconHints::int_ui(t.is_dark);
                let glyph = if st.enabled {
                    match stroke {
                        Some(color) => icons.icon_themed_stroked(icon.new_ui_path(), &hints, icon_size, scale, rgba(color)),
                        None => icons.icon_themed(icon.new_ui_path(), &hints, icon_size, scale),
                    }
                } else {
                    let d = &t.disabled_appearance_values;
                    icons.icon_disabled(icon.new_ui_path(), &hints, icon_size, scale, [d.brightness, d.contrast, d.alpha])
                };
                // An image inside the button, as Jewel's `Icon` is: the parity run judges its pixels as an image.
                glyph.role("image")
            }
            // Jewel greys a disabled icon button's whole content (`disabledAppearance`), a filter on
            // each pixel; Rune has no filter for a subtree, so the slot gets the content colour
            // through the same filter, and draws its icons with [`IconButton::slot_icon`].
            Body::Content(content) => {
                let color = if st.enabled { t.content_color } else { disabled_color(t, t.content_color) };
                // The state the slot sees carries the kind's selection, as the colours above do.
                let state = kind.selected().map_or(st, |on| st.with_selected(on));
                content(&Content { color, font: t.body(), state, theme: t })
            }
        };
        // Jewel's roles: `clickable` with the button role, `selectable` with the radio button role and
        // `toggleable` with the checkbox role.
        let b = row().key(key.as_str()).label(label).focusable(enabled).disabled(!enabled);
        let mut b = match kind {
            Kind::Plain => b.role("button"),
            Kind::Selectable(on) | Kind::SelectableAction(on) => b.role("radio").checked(on),
            Kind::Toggleable(on) | Kind::ToggleableAction(on) => b.role("checkbox").checked(on),
        }
            .min_w(m.min_size.width).min_h(m.min_size.height)
            .pl(m.padding.start).pr(m.padding.end).pt(m.padding.top).pb(m.padding.bottom)
            .radius(m.corner_size).center().no_focus_ring()
            .child(child);
        if let Some(bg) = background { b = b.fill(bg); }
        if let Some(border) = border { b = b.border(m.border_width, border); }
        let b = interactive::<S>(b, key.clone(), enabled);
        let Some(on_click) = on_click.filter(|_| enabled) else { return b };
        let press = on_click.clone();
        let b = b.on_press(move |s: &mut S, tx: &mut rune::Tx| { tx.instant(); press(s, tx) });
        // The keyboard, as Compose's `clickable`, `selectable` and `toggleable`: Space and Enter activate
        // the icon button on release.
        on_activation_keys_tx::<S>(b, key, move |s: &mut S, tx: &mut rune::Tx| on_click(s, tx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ruwel::Ix;
    use crate::ruwel::icons::AllIconsKeys;
    use rune::{Cx, Env};
    use std::sync::Arc;

    /// Labels built at run time, from the app's data, name icon buttons (#523): each function and
    /// the builder.
    #[test]
    fn icon_buttons_take_labels_built_at_run_time() {
        #[derive(Default)]
        struct L { ix: Ix }
        impl HasIx for L {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &L, _: &mut Cx<L>) -> El {
            let t = Theme::light();
            let icons = Icons::new(Arc::new(|| {}));
            let name = "notes.md";
            row()
                .child(icon_button(s, &t, &icons, 2.0, "del", format!("Delete {name}"), AllIconsKeys::General::Add, true, |_: &mut L| {}))
                .child(toggleable_icon_action_button(s, &t, &icons, 2.0, "pin", format!("Pin {name}"), AllIconsKeys::General::Add, true, true, |_: &mut L| {}))
                .child(IconButton::new("open", format!("Open {name}")).icon(AllIconsKeys::General::Add).view(s, &t, &icons, 2.0))
        }
        let mut rt = crate::ruwel::fonts::runtime(L::default(), view, (300.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let name = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.label.clone()).expect(k);
        assert_eq!([name("del"), name("pin"), name("open")], ["Delete notes.md", "Pin notes.md", "Open notes.md"]);
    }

    /// A slot sees the selection its kind gives it (Codex on #522): selected for a selected or an on
    /// button of each selectable and toggleable kind, and not for a plain one.
    #[test]
    fn a_slot_sees_the_selection_of_its_kind() {
        use std::cell::RefCell;
        thread_local! { static SEEN: RefCell<Vec<(&'static str, bool)>> = const { RefCell::new(Vec::new()) }; }
        #[derive(Default)]
        struct K { ix: Ix }
        impl HasIx for K {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        fn view(s: &K, _: &mut Cx<K>) -> El {
            let t = Theme::light();
            let icons = Icons::new(Arc::new(|| {}));
            let mut r = row();
            for (key, kind) in [("plain", IconButtonKind::Plain), ("sel", IconButtonKind::Selectable(true)), ("tog", IconButtonKind::Toggleable(true)),
                                ("sel_act", IconButtonKind::SelectableAction(true)), ("tog_act", IconButtonKind::ToggleableAction(true)),
                                ("off", IconButtonKind::Toggleable(false))] {
                r = r.child(IconButton::new(key, key).kind(kind).content(move |c: &Content| {
                    SEEN.with(|v| v.borrow_mut().push((key, c.state.selected)));
                    rune::el()
                }).view(s, &t, &icons, 2.0));
            }
            r
        }
        let mut rt = crate::ruwel::fonts::runtime(K::default(), view, (300.0, 60.0), Env::new(false, 2.0));
        SEEN.with(|v| v.borrow_mut().clear());
        rt.frame(0.0);
        let seen = SEEN.with(|v| v.borrow().clone());
        for (key, selected) in [("plain", false), ("sel", true), ("tog", true), ("sel_act", true), ("tog_act", true), ("off", false)] {
            assert!(seen.contains(&(key, selected)), "{key}: {seen:?}");
        }
    }

    /// The builder's options (#516): a content slot that gets the theme's content colour, greyed
    /// by Jewel's disabled appearance when the button is disabled (black text becomes #AEAEAE in
    /// the light theme, as Jewel draws it); an icon size; a style; and a click with the transaction.
    #[test]
    fn the_builder_takes_a_slot_a_size_a_style_and_a_click_with_its_transaction() {
        #[derive(Default)]
        struct B { ix: Ix, clicks: u32, woke: bool }
        impl HasIx for B {
            fn ix(&self) -> &Ix { &self.ix }
            fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
        }
        thread_local! { static ICONS: Icons = Icons::new(Arc::new(|| {})).blocking(); }
        fn view(s: &B, _: &mut Cx<B>) -> El {
            let t = Theme::light();
            ICONS.with(|i| row().gap(8.0)
                .child(IconButton::new("on", "On").content(|c: &Content| c.text("On").key("on_text")).on_click(|s: &mut B| s.clicks += 1).view(s, &t, i, 2.0))
                .child(IconButton::new("off", "Off").content(|c: &Content| c.text("Off").key("off_text")).enabled(false).view(s, &t, i, 2.0))
                .child(IconButton::new("big", "Big").icon(AllIconsKeys::General::Add).icon_size(20.0)
                    .style(&t.text_field.icon_button_style)
                    .on_click_tx(|s: &mut B, tx: &mut rune::Tx| { s.woke = true; tx.instant() }).view(s, &t, i, 2.0)))
        }
        let t = Theme::light();
        let mut rt = crate::ruwel::fonts::runtime(B::default(), view, (240.0, 60.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let els = rt.elements();
        let color = |k: &str| els.iter().find(|e| e.key.as_deref() == Some(k)).and_then(|e| e.text_color).expect(k);
        assert_eq!(color("on_text"), t.content_color);
        assert_eq!(color("off_text").hex(), "#aeaeaeff", "Jewel's disabled appearance of black text");
        let big = els.iter().find(|e| e.key.as_deref() == Some("big")).unwrap().rect;
        let m = &t.text_field.icon_button_style.metrics;
        assert_eq!(big[2], (20.0 + m.padding.start + m.padding.end).max(m.min_size.width), "a 20-point icon in the text field style's padding");
        for k in ["on", "big"] {
            let (x, y) = rt.find(k).unwrap();
            rt.pointer_move(x, y); rt.pointer_down(x, y); rt.pointer_up(x, y); rt.frame(0.0);
        }
        assert_eq!((rt.state.clicks, rt.state.woke), (1, true));
    }

    /// A selected icon action button, a selected plain selectable icon button, an unselected icon
    /// action button and a toggleable icon action button that is on.
    struct S { ix: Ix, icons: Icons }
    impl HasIx for S {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }
    fn view(s: &S, _: &mut Cx<S>) -> El {
        let t = Theme::light();
        let i = &s.icons;
        row().child(selectable_icon_action_button(s, &t, i, 2.0, "action", "List", AllIconsKeys::Actions::ListFiles, true, true, |_| {}))
            .child(selectable_icon_button(s, &t, i, 2.0, "plain", "Tree", AllIconsKeys::Actions::ShowAsTree, true, true, |_| {}))
            .child(selectable_icon_action_button(s, &t, i, 2.0, "off", "Settings", AllIconsKeys::General::Settings, false, true, |_| {}))
            .child(toggleable_icon_action_button(s, &t, i, 2.0, "on", "Run", AllIconsKeys::Actions::Execute, true, true, |_| {}))
    }
    fn stroked(ix: Ix) -> Vec<(String, [u8; 4])> {
        let mut rt = crate::ruwel::fonts::runtime(S { ix, icons: Icons::new(Arc::new(|| {})).blocking() }, view, (240.0, 48.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let mut v = rt.state.icons.stroked();
        v.sort();
        v
    }

    /// As Jewel's `Stroke(selectableForegroundFor(state))`: in an active app that tracks activation,
    /// a selected icon action button, and a toggleable one that is on, stroke their icon in the
    /// selected-and-activated foreground (white). A plain selectable icon button does not, nor does
    /// an unselected one.
    #[test]
    fn a_selected_icon_action_button_strokes_its_icon_in_white_when_active() {
        let white = [0xFF, 0xFF, 0xFF, 0xFF];
        assert_eq!(stroked(Ix::tracking_activation()),
            vec![("expui/general/listFiles.svg".to_string(), white), ("expui/run/run.svg".to_string(), white)]);
    }

    /// Without activation tracking the foreground is unspecified and Jewel's stroke hint is
    /// `PainterHint.None`: nothing is stroked, so the icon action buttons draw as the icon buttons do.
    #[test]
    fn without_activation_tracking_nothing_is_stroked() {
        assert_eq!(stroked(Ix::default()), vec![]);
    }

    /// The slot icon of Jewel's sample (`Selected(selected)`, `Stroke(selectableForegroundFor(state))`):
    /// a selected selectable icon button and a toggleable one that is on, in an active app that
    /// tracks activation, stroke their icon in white, and the pin draws its `pinSelected` variant.
    /// An unselected one is not stroked and keeps the plain file.
    #[test]
    fn a_selected_slot_icon_is_stroked_in_white_and_reads_its_selected_variant() {
        fn slot_view(s: &S, _: &mut Cx<S>) -> El {
            let t = Theme::light();
            let i = &s.icons;
            let b = |key: &'static str, icon: IconKey, kind: Kind| IconButton::new(key, key).kind(kind)
                .content(move |c| IconButton::<S>::slot_icon_selectable(c, i, icon, 16.0, 2.0)).view(s, &t, i, 2.0);
            row().child(b("sel", AllIconsKeys::Actions::ListFiles, Kind::Selectable(true)))
                .child(b("unsel", AllIconsKeys::Actions::ShowAsTree, Kind::Selectable(false)))
                .child(b("on", AllIconsKeys::General::Pin, Kind::Toggleable(true)))
        }
        let run = |ix: Ix| {
            let mut rt = crate::ruwel::fonts::runtime(S { ix, icons: Icons::new(Arc::new(|| {})).blocking() }, slot_view, (240.0, 48.0),
                Env::new(false, 2.0));
            rt.frame(0.0);
            let mut stroked = rt.state.icons.stroked();
            stroked.sort();
            let mut drawn: Vec<String> = rt.state.icons.rasters().into_iter().map(|r| r.0).collect();
            drawn.sort();
            drawn.dedup();
            (stroked, drawn)
        };
        let white = [0xFF, 0xFF, 0xFF, 0xFF];
        let (stroked, drawn) = run(Ix::tracking_activation());
        let mut want = vec![("expui/general/pinSelected.svg".to_string(), white),
                            (AllIconsKeys::Actions::ListFiles.new_ui_path().to_string(), white)];
        want.sort();
        assert_eq!(stroked, want);
        assert!(drawn.contains(&AllIconsKeys::Actions::ShowAsTree.new_ui_path().to_string()), "{drawn:?}");
        // Without activation tracking nothing is stroked, and the pin still reads its selected variant.
        let (stroked, drawn) = run(Ix::default());
        assert_eq!(stroked, vec![]);
        assert!(drawn.contains(&"expui/general/pinSelected.svg".to_string()), "{drawn:?}");
    }

    struct Rows { ix: Ix, icons: Icons, clicks: [u32; 2], on: [bool; 2] }
    impl HasIx for Rows {
        fn ix(&self) -> &Ix { &self.ix }
        fn ix_mut(&mut self) -> &mut Ix { &mut self.ix }
    }

    /// Icon buttons built from rows, each callback capturing its row's index (#442): a press, and
    /// Space on the focused button, act on its own row only.
    #[test]
    fn callbacks_capture_their_row() {
        fn rows_view(s: &Rows, _: &mut Cx<Rows>) -> El {
            let t = Theme::light();
            let i = &s.icons;
            let mut c = rune::col().padding(8.0).gap(8.0);
            for (row_ix, (plain, toggle)) in [("ib_0", "tb_0"), ("ib_1", "tb_1")].into_iter().enumerate() {
                c = c.child(row().gap(8.0)
                    .child(icon_button(s, &t, i, 2.0, plain, "Run", AllIconsKeys::Actions::Execute, true, move |s: &mut Rows| s.clicks[row_ix] += 1))
                    .child(toggleable_icon_button(s, &t, i, 2.0, toggle, "Tree", AllIconsKeys::Actions::ShowAsTree, s.on[row_ix], true,
                        move |s: &mut Rows| s.on[row_ix] = !s.on[row_ix])));
            }
            c
        }
        let s = Rows { ix: Ix::default(), icons: Icons::new(Arc::new(|| {})).blocking(), clicks: [0; 2], on: [false; 2] };
        let mut rt = crate::ruwel::fonts::runtime(s, rows_view, (200.0, 120.0), Env::new(false, 2.0));
        rt.frame(0.0);
        let (x, y) = rt.find("ib_1").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.1);
        rt.pointer_up(x, y);
        rt.frame(0.2);
        assert_eq!(rt.state.clicks, [0, 1]);
        let (x, y) = rt.find("tb_0").unwrap();
        rt.pointer_move(x, y);
        rt.pointer_down(x, y);
        rt.frame(0.3);
        rt.pointer_up(x, y);
        rt.frame(0.4);
        assert_eq!(rt.state.on, [true, false]);
    }
}
